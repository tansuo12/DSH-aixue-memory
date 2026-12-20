// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 持久 `AgentState`：把未解决冲突与缺失词项折叠为有界 open loops，跨 Session 保留。
//!
//! 语义对照 `dao-substrate/src/state.ts`：缺失文件为 `None`；损坏文件显式报错，
//! 调用方据此停用持久化而不是静默覆盖；写入走临时文件 + 原子 rename。

use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, Value, json};

use crate::types::{
    AgentState, Frame, NextAction, OpenLoop, PersonalityShape,
};

const STATE_VERSION: &str = "dao-agent-state-v1";
const CONFLICT_PREFIX: &str = "conflict:";
const MISSING_PREFIX: &str = "missing:";

/// 状态读取/解析/写入错误，消息前缀与参照本体一致。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentStateError {
    message: String,
}

impl AgentStateError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for AgentStateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for AgentStateError {}

/// 创建空的持久 AgentState。
pub fn create_empty_agent_state() -> AgentState {
    AgentState {
        version: STATE_VERSION,
        identity: json!({}),
        values: Vec::new(),
        uncertainty: Vec::new(),
        open_loops: Vec::new(),
        personality: PersonalityShape {
            attention: Vec::new(),
            caution: Vec::new(),
        },
    }
}

/// 一条未解决冲突 loop 的稳定 id。
pub fn conflict_loop_id(object_id: &str, facet: &str) -> String {
    let pair = serde_json::to_string(&[object_id, facet]).unwrap_or_else(|_| "[]".to_owned());
    format!("{CONFLICT_PREFIX}{pair}")
}

/// 一条缺失词项 loop 的稳定 id。
pub fn missing_loop_id(term: &str) -> String {
    let encoded = serde_json::to_string(term).unwrap_or_else(|_| "\"\"".to_owned());
    format!("{MISSING_PREFIX}{encoded}")
}

fn parse_conflict_loop_id(id: &str) -> Option<(String, String)> {
    let rest = id.strip_prefix(CONFLICT_PREFIX)?;
    let value: Value = serde_json::from_str(rest).ok()?;
    let array = value.as_array()?;
    if array.len() != 2 {
        return None;
    }
    let object_id = array[0].as_str()?;
    let facet = array[1].as_str()?;
    Some((object_id.to_owned(), facet.to_owned()))
}

fn parse_missing_loop_id(id: &str) -> Option<String> {
    let rest = id.strip_prefix(MISSING_PREFIX)?;
    let value: Value = serde_json::from_str(rest).ok()?;
    value.as_str().map(str::to_owned)
}

/// 一条上一轮 loop 是否已被本 Frame 解决。
pub fn loop_id_is_resolved(loop_id: &str, frame: &Frame) -> bool {
    if let Some((object_id, facet)) = parse_conflict_loop_id(loop_id) {
        return frame.activated.iter().any(|candidate| {
            candidate.object_id == object_id
                && candidate.facet == facet
                && !candidate.conflict
        });
    }
    if let Some(term) = parse_missing_loop_id(loop_id) {
        return frame.situation.terms.contains(&term)
            && !frame.missingness.unknown_terms.contains(&term);
    }
    false
}

/// 把本 Frame 折叠进 AgentState open loops：新冲突与未覆盖词项加入/刷新，
/// 已解决项丢弃，未解决旧项保留，按创建时间裁剪到上限。
pub fn update_agent_state(
    state: &AgentState,
    frame: &Frame,
    now: i64,
    max_open_loops: usize,
) -> AgentState {
    let existing: std::collections::HashMap<&str, &OpenLoop> = state
        .open_loops
        .iter()
        .map(|item| (item.id.as_str(), item))
        .collect();
    let mut active: Vec<OpenLoop> = Vec::new();
    let set_active = |active: &mut Vec<OpenLoop>, loop_value: OpenLoop| {
        if let Some(position) = active.iter().position(|item| item.id == loop_value.id) {
            active[position] = loop_value;
        } else {
            active.push(loop_value);
        }
    };
    for loop_item in &frame.open_loops {
        let id = conflict_loop_id(&loop_item.object_id, &loop_item.facet);
        let value = match existing.get(id.as_str()) {
            Some(previous) => (*previous).clone(),
            None => OpenLoop {
                id: id.clone(),
                question: format!(
                    "Resolve conflicting values for {}.{}",
                    loop_item.object_id, loop_item.facet
                ),
                next_action: NextAction::Ask,
                created_at: now,
            },
        };
        set_active(&mut active, value);
    }
    for term in &frame.missingness.unknown_terms {
        let id = missing_loop_id(term);
        let value = match existing.get(id.as_str()) {
            Some(previous) => (*previous).clone(),
            None => OpenLoop {
                id: id.clone(),
                question: format!("Find a memory for \"{term}\""),
                next_action: NextAction::Search,
                created_at: now,
            },
        };
        set_active(&mut active, value);
    }
    for loop_item in &state.open_loops {
        if active.iter().any(|item| item.id == loop_item.id)
            || loop_id_is_resolved(&loop_item.id, frame)
        {
            continue;
        }
        active.push(loop_item.clone());
    }
    let open_loops = if max_open_loops == 0 {
        Vec::new()
    } else {
        active.sort_by_key(|item| item.created_at);
        if active.len() > max_open_loops {
            active.split_off(active.len() - max_open_loops)
        } else {
            active
        }
    };
    AgentState {
        version: state.version,
        identity: state.identity.clone(),
        values: state.values.clone(),
        uncertainty: state.uncertainty.clone(),
        open_loops,
        personality: state.personality.clone(),
    }
}

fn is_record(value: &Value) -> bool {
    value.is_object()
}

fn parse_open_loops(value: &[Value]) -> Result<Vec<OpenLoop>, AgentStateError> {
    let mut loops = Vec::with_capacity(value.len());
    for entry in value {
        let malformed = || AgentStateError::new("open loop entry is malformed");
        let object = entry.as_object().ok_or_else(malformed)?;
        let id = object
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(malformed)?;
        let question = object
            .get("question")
            .and_then(Value::as_str)
            .ok_or_else(malformed)?;
        let next_action = object
            .get("nextAction")
            .and_then(Value::as_str)
            .and_then(NextAction::parse)
            .ok_or_else(malformed)?;
        let created_at = object
            .get("createdAt")
            .and_then(Value::as_f64)
            .filter(|number| number.is_finite())
            .map(|number| number as i64)
            .ok_or_else(malformed)?;
        loops.push(OpenLoop {
            id: id.to_owned(),
            question: question.to_owned(),
            next_action,
            created_at,
        });
    }
    Ok(loops)
}

fn parse_agent_state(value: &Value) -> Result<AgentState, AgentStateError> {
    let malformed = || AgentStateError::new("agent state file is malformed");
    let object = value.as_object().ok_or_else(malformed)?;
    if object.get("version").and_then(Value::as_str) != Some(STATE_VERSION) {
        return Err(malformed());
    }
    let identity = object.get("identity").cloned().ok_or_else(malformed)?;
    if !is_record(&identity) {
        return Err(malformed());
    }
    let values = object
        .get("values")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(malformed)?;
    let uncertainty = object
        .get("uncertainty")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(malformed)?;
    let open_loops_values = object
        .get("openLoops")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(malformed)?;
    let personality = object
        .get("personality")
        .and_then(Value::as_object)
        .ok_or_else(malformed)?;
    let attention = personality
        .get("attention")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(malformed)?;
    let caution = personality
        .get("caution")
        .and_then(Value::as_array)
        .cloned()
        .ok_or_else(malformed)?;
    let open_loops = parse_open_loops(&open_loops_values)?;
    Ok(AgentState {
        version: STATE_VERSION,
        identity,
        values,
        uncertainty,
        open_loops,
        personality: PersonalityShape { attention, caution },
    })
}

/// 从已解析 JSON 值校验并解码一个 AgentState。
pub fn parse_agent_state_json(value: &Value) -> Result<AgentState, AgentStateError> {
    parse_agent_state(value)
}

/// 把 AgentState 输出为参照同名 camelCase JSON。
pub fn agent_state_to_json(state: &AgentState) -> Value {
    let loops: Vec<Value> = state
        .open_loops
        .iter()
        .map(|item| {
            json!({
                "id": item.id,
                "question": item.question,
                "nextAction": item.next_action.as_str(),
                "createdAt": item.created_at,
            })
        })
        .collect();
    let mut personality = Map::new();
    personality.insert("attention".to_owned(), Value::Array(state.personality.attention.clone()));
    personality.insert("caution".to_owned(), Value::Array(state.personality.caution.clone()));
    json!({
        "version": state.version,
        "identity": state.identity,
        "values": state.values,
        "uncertainty": state.uncertainty,
        "openLoops": loops,
        "personality": Value::Object(personality),
    })
}

/// 读取一个持久 AgentState 文件：缺失返回 `None`，损坏显式报错。
pub fn read_agent_state(path: &Path) -> Result<Option<AgentState>, AgentStateError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(AgentStateError::new(format!(
                "dao-substrate: failed to read agent state at {}: {error}",
                path.display()
            )));
        }
    };
    let parsed: Value = serde_json::from_str(&text).map_err(|error| {
        AgentStateError::new(format!(
            "dao-substrate: invalid agent state at {}: {error}",
            path.display()
        ))
    })?;
    parse_agent_state(&parsed)
        .map(Some)
        .map_err(|error| {
            AgentStateError::new(format!(
                "dao-substrate: invalid agent state at {}: {}",
                path.display(),
                error.message()
            ))
        })
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// 原子替换一个持久 AgentState 文件（临时文件 + rename）。
pub fn write_agent_state(path: &Path, state: &AgentState) -> Result<(), AgentStateError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|error| {
            AgentStateError::new(format!(
                "dao-substrate: failed to write agent state at {}: {error}",
                path.display()
            ))
        })?;
    }
    let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temporary = format!("{}.tmp-{}-{sequence}", path.display(), std::process::id());
    let text = format!(
        "{}\n",
        serde_json::to_string_pretty(&agent_state_to_json(state)).map_err(|error| {
            AgentStateError::new(format!(
                "dao-substrate: failed to write agent state at {}: {error}",
                path.display()
            ))
        })?
    );
    fs::write(&temporary, text).map_err(|error| {
        AgentStateError::new(format!(
            "dao-substrate: failed to write agent state at {}: {error}",
            path.display()
        ))
    })?;
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(AgentStateError::new(format!(
            "dao-substrate: failed to write agent state at {}: {error}",
            path.display()
        )));
    }
    Ok(())
}
