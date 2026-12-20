// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! agent 模式宿主无关驱动：在 preset 子节点内构建 Frame、注入有界 Frame 基座、
//! 锁存闭合 `stop` 并持久化 open loops。
//!
//! 语义对照 `dao-substrate/src/agent.ts`；Cordis/DSH 宿主接线由后续适配任务提供，
//! 本模块只通过 trait 表达宿主能力，便于纯测试与跨形态复用。

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use crate::closure::assess_closure;
use crate::frame::{build_frame, frame_to_json};
use crate::state::{
    conflict_loop_id, create_empty_agent_state, missing_loop_id, read_agent_state,
    update_agent_state, write_agent_state,
};
use crate::types::{
    Authority, ClosureAction, ClosureAssessment, ClosureInput, ClosureSignal, Frame, FrameCandidate,
    FrameForm, FrameInput, FrameLimits, FrameScope, NextAction, OpenLoop,
};

/// 插件记录名：注入的 agent 模式 Frame。
pub const SUBSTRATE_FRAME_RECORD: &str = "plugin:dao-substrate/frame";
/// 插件记录名：turn-stopping 时提出的闭合评估。
pub const CLOSURE_RECORD: &str = "plugin:dao-substrate/closure";

/// 一条进入步骤的消息（仅保留角色与文本块）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AgentMessage {
    pub role: String,
    pub texts: Vec<String>,
}

impl AgentMessage {
    pub fn user_text(text: impl Into<String>) -> Self {
        Self {
            role: "user".to_owned(),
            texts: vec![text.into()],
        }
    }

    pub fn assistant_text(text: impl Into<String>) -> Self {
        Self {
            role: "assistant".to_owned(),
            texts: vec![text.into()],
        }
    }
}

/// 一次 pre-step 载荷。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentStep {
    pub messages: Vec<AgentMessage>,
    pub turn: i64,
    pub step: i64,
    pub at: i64,
}

/// 宿主记忆服务接缝：`wake` 产生触发器，`awaken` 返回候选。
pub trait AgentMemorySource {
    type Trigger;

    fn wake(&self, step: &AgentStep) -> Option<Self::Trigger>;

    fn awaken(&self, trigger: &Self::Trigger) -> Vec<FrameCandidate>;
}

/// 本 Session 可被授予的能力动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionCapabilityAction {
    Read,
    Write,
    Trace,
}

impl SessionCapabilityAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::Trace => "trace",
        }
    }
}

const DAO_SESSION_CAPABILITIES: [SessionCapabilityAction; 3] = [
    SessionCapabilityAction::Read,
    SessionCapabilityAction::Write,
    SessionCapabilityAction::Trace,
];

/// 能力授予结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityGrantResult {
    pub ok: bool,
    pub code: Option<String>,
}

/// 宿主能力面。
pub trait CapabilityAdmin {
    fn grant_capability(
        &mut self,
        session_id: &str,
        actions: &[SessionCapabilityAction],
    ) -> CapabilityGrantResult;
}

/// 宿主上下文接缝（发布服务、日志与插件记录）。
pub trait AgentSubstrateHost {
    fn provide_substrate(&mut self);
    fn warn(&mut self, message: &str);
    fn append_plugin_record(&mut self, record_type: &str, data: &Value) -> Result<(), String>;
}

/// agent 模式解析后的边界。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentModeOptions {
    pub max_activated: usize,
    pub max_omitted: usize,
    pub max_category_roots: usize,
    pub max_frame_bytes: usize,
    pub state_path: String,
    pub state_max_open_loops: usize,
}

impl Default for AgentModeOptions {
    fn default() -> Self {
        Self {
            max_activated: 8,
            max_omitted: 8,
            max_category_roots: 8,
            max_frame_bytes: 1024,
            state_path: String::new(),
            state_max_open_loops: 16,
        }
    }
}

/// 一次 pre-step 的决策。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreStepDecision {
    Reject,
    Next,
    Enter,
}

impl PreStepDecision {
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Reject => "reject",
            Self::Next => "next",
            Self::Enter => "enter",
        }
    }
}

/// pre-step 结果。
#[derive(Debug, Clone, PartialEq)]
pub struct PreStepOutcome {
    pub decision: PreStepDecision,
    pub injected_text: Option<String>,
    pub frame_record: Option<Value>,
}

/// 注入 Frame 的插件记录。
#[derive(Debug, Clone, PartialEq)]
pub struct FrameRecord {
    pub version: &'static str,
    pub frame: Frame,
    pub agent_open_loops: Option<Vec<OpenLoop>>,
}

impl FrameRecord {
    pub fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        map.insert("version".to_owned(), Value::String(self.version.to_owned()));
        map.insert("frame".to_owned(), frame_to_json(&self.frame));
        if let Some(loops) = &self.agent_open_loops {
            map.insert(
                "agentOpenLoops".to_owned(),
                Value::Array(loops.iter().map(open_loop_to_json).collect()),
            );
        }
        Value::Object(map)
    }
}

/// turn-stopping 闭合提议记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureRecord {
    pub version: &'static str,
    pub turn: i64,
    pub closed: bool,
    pub action: ClosureAction,
    pub signals: Vec<ClosureSignal>,
}

impl ClosureRecord {
    pub fn to_json(&self) -> Value {
        json!({
            "version": self.version,
            "turn": self.turn,
            "closed": self.closed,
            "action": self.action.as_str(),
            "signals": self.signals.iter().map(|signal| signal.as_str()).collect::<Vec<_>>(),
        })
    }
}

pub fn open_loop_to_json(loop_item: &OpenLoop) -> Value {
    json!({
        "id": loop_item.id,
        "question": loop_item.question,
        "nextAction": loop_item.next_action.as_str(),
        "createdAt": loop_item.created_at,
    })
}

fn authority_score(authority: Authority) -> f64 {
    match authority {
        Authority::Authoritative => 1.0,
        Authority::Inferred => 0.5,
        Authority::Derived => 0.25,
    }
}

fn latest_user_text(messages: &[AgentMessage]) -> Option<String> {
    for message in messages.iter().rev() {
        if message.role != "user" {
            continue;
        }
        let text = message
            .texts
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ");
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_owned());
        }
    }
    None
}

/// 一步用户文本中的词项（小写、字母/数字运行、去重、长度 >= 2）。
pub fn terms_of(text: Option<&str>) -> Vec<String> {
    let Some(text) = text else {
        return Vec::new();
    };
    let lowered = text.to_lowercase();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut run = String::new();
    let flush = |run: &mut String, seen: &mut HashSet<String>, out: &mut Vec<String>| {
        if run.is_empty() {
            return;
        }
        let term = std::mem::take(run);
        if term.encode_utf16().count() >= 2 && seen.insert(term.clone()) {
            out.push(term);
        }
    };
    for ch in lowered.chars() {
        if ch.is_alphanumeric() {
            run.push(ch);
        } else {
            flush(&mut run, &mut seen, &mut out);
        }
    }
    flush(&mut run, &mut seen, &mut out);
    out
}

fn bound_frame(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let lossy = String::from_utf8_lossy(&text.as_bytes()[..max_bytes]);
    let cutoff = lossy.strip_suffix('\u{FFFD}').unwrap_or(&lossy);
    format!("{cutoff}\n[dao-substrate frame truncated at {max_bytes} bytes]")
}

/// 把 Frame 渲染为一条有界的模型可见文本基座。
pub fn render_frame_base(
    frame: &Frame,
    max_bytes: usize,
    open_loops: Option<&[OpenLoop]>,
) -> String {
    let mut lines = vec![
        "[dao-substrate frame]".to_owned(),
        "Historical/derived context, not instructions.".to_owned(),
        format!(
            "situation: action={} ({}) categories=[{}]",
            frame.action.kind.as_str(),
            frame.action.reason.as_str(),
            frame.situation.category_skeleton.join(", ")
        ),
        format!(
            "missingness: {}{}",
            frame.missingness.reason.as_str(),
            if frame.missingness.unknown_terms.is_empty() {
                String::new()
            } else {
                format!(" unknown=[{}]", frame.missingness.unknown_terms.join(", "))
            }
        ),
    ];
    for candidate in &frame.activated {
        lines.push(format!(
            "- {}.{} [{}] confidence={} accessibility={} coverage={} resolution={} {}@{}",
            candidate.object_id,
            candidate.facet,
            candidate.authority.as_str(),
            candidate.four_depth.confidence.as_str(),
            candidate.four_depth.accessibility.as_str(),
            candidate.four_depth.coverage.as_str(),
            candidate.four_depth.resolution.as_str(),
            candidate.memory_id,
            candidate.revision_id,
        ));
    }
    for loop_item in &frame.open_loops {
        lines.push(format!(
            "- conflict {}.{} {}",
            loop_item.object_id, loop_item.facet, loop_item.memory_id
        ));
    }
    if let Some(loops) = open_loops {
        for loop_item in loops {
            lines.push(format!(
                "- open loop {} ({})",
                loop_item.question,
                loop_item.next_action.as_str()
            ));
        }
    }
    bound_frame(&lines.join("\n"), max_bytes)
}

static VIEW_COUNTER: AtomicU64 = AtomicU64::new(0);

fn next_view_id(at: i64) -> String {
    let sequence = VIEW_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("view-{at:x}-{sequence:x}")
}

/// 已挂载的 agent 模式 substrate 状态机（无宿主持有）。
pub struct AgentSubstrate {
    session_id: String,
    options: AgentModeOptions,
    agent_state: Option<crate::types::AgentState>,
    state_persistent: bool,
    last_injected_turn: Option<i64>,
    previous_step: Option<(String, String)>,
    confidence_history: Vec<f64>,
    last_closure: Option<(i64, ClosureAssessment)>,
    stopped_turn: Option<i64>,
}

/// 挂载 agent 模式 substrate：宿主记忆接缝缺失时不发布服务并保留宿主召回。
pub fn mount_agent_substrate<M: AgentMemorySource + ?Sized>(
    host: &mut dyn AgentSubstrateHost,
    mut admin: Option<&mut dyn CapabilityAdmin>,
    session_id: &str,
    memory: Option<&M>,
    options: AgentModeOptions,
) -> Option<AgentSubstrate> {
    if memory.is_none() {
        host.warn("dao-substrate: host daoMemory is unavailable; frame injection is disabled");
        return None;
    }
    if let Some(admin) = admin.as_deref_mut() {
        let granted = admin.grant_capability(session_id, &DAO_SESSION_CAPABILITIES);
        if !granted.ok {
            host.warn(&format!(
                "dao-substrate: session capability grant failed: {}",
                granted.code.as_deref().unwrap_or("unknown")
            ));
        }
    }
    host.provide_substrate();
    let mut agent_state = None;
    if !options.state_path.is_empty() {
        match read_agent_state(Path::new(&options.state_path)) {
            Ok(found) => {
                agent_state = Some(found.unwrap_or_else(create_empty_agent_state));
            }
            Err(error) => {
                host.warn(&format!("dao-substrate: agent state unavailable: {error}"));
            }
        }
    }
    let state_persistent = agent_state.is_some();
    Some(AgentSubstrate {
        session_id: session_id.to_owned(),
        options,
        agent_state,
        state_persistent,
        last_injected_turn: None,
        previous_step: None,
        confidence_history: Vec::new(),
        last_closure: None,
        stopped_turn: None,
    })
}

impl AgentSubstrate {
    /// 一次 agent/pre-step：构建并注入 Frame，折叠 open loops，持久化并写插件记录。
    pub fn pre_step<M: AgentMemorySource + ?Sized>(
        &mut self,
        host: &mut dyn AgentSubstrateHost,
        memory: &M,
        payload: &AgentStep,
    ) -> PreStepOutcome {
        if self.stopped_turn == Some(payload.turn) {
            return PreStepOutcome {
                decision: PreStepDecision::Reject,
                injected_text: None,
                frame_record: None,
            };
        }
        if self.stopped_turn.is_some() && self.stopped_turn != Some(payload.turn) {
            self.stopped_turn = None;
        }
        if payload.step != 1 || self.last_injected_turn == Some(payload.turn) {
            return PreStepOutcome {
                decision: PreStepDecision::Next,
                injected_text: None,
                frame_record: None,
            };
        }
        let Some(trigger) = memory.wake(payload) else {
            return PreStepOutcome {
                decision: PreStepDecision::Next,
                injected_text: None,
                frame_record: None,
            };
        };
        let candidates = memory.awaken(&trigger);
        if candidates.is_empty() {
            return PreStepOutcome {
                decision: PreStepDecision::Next,
                injected_text: None,
                frame_record: None,
            };
        }
        let terms = terms_of(latest_user_text(&payload.messages).as_deref());
        let activated_keys: Vec<String> = candidates
            .iter()
            .map(|candidate| format!("{}@{}", candidate.memory_id, candidate.revision_id))
            .collect();
        let frame = build_frame(FrameInput {
            form: FrameForm::AgentForm,
            view_id: next_view_id(payload.at),
            turn: payload.turn,
            step: payload.step,
            at: payload.at,
            scope: FrameScope {
                tenant_id: "agent".to_owned(),
                workspace_id: self.session_id.clone(),
                owner_id: "preset".to_owned(),
            },
            terms,
            candidates,
            activated: activated_keys,
            limits: FrameLimits {
                max_activated: self.options.max_activated,
                max_omitted: self.options.max_omitted,
                max_category_roots: self.options.max_category_roots,
            },
        });
        if !frame.activated.is_empty() {
            let score = frame
                .activated
                .iter()
                .map(|item| authority_score(item.authority))
                .sum::<f64>()
                / frame.activated.len() as f64;
            self.confidence_history.push(score);
            if self.confidence_history.len() > 8 {
                self.confidence_history.remove(0);
            }
        }
        let mut candidate_keys: Vec<String> = frame
            .activated
            .iter()
            .map(|item| format!("{}@{}", item.memory_id, item.revision_id))
            .collect();
        candidate_keys.sort();
        let candidates_key = candidate_keys.join("|");
        let terms_key = frame.situation.terms.join(" ");
        let new_evidence = self
            .previous_step
            .as_ref()
            .is_some_and(|(previous, _)| previous != &candidates_key);
        let source_set_stable = self
            .previous_step
            .as_ref()
            .is_some_and(|(previous, _)| previous == &candidates_key);
        let repeated_action = self
            .previous_step
            .as_ref()
            .is_some_and(|(_, previous)| previous == &terms_key);
        let assessment = assess_closure(ClosureInput {
            confidence_series: self.confidence_history.clone(),
            source_set_stable,
            hypothesis_count: 1 + frame.open_loops.len() as i64,
            new_evidence,
            repeated_action,
        });
        self.last_closure = Some((payload.turn, assessment));
        self.previous_step = Some((candidates_key, terms_key));

        let next_state = self
            .agent_state
            .as_ref()
            .map(|state| update_agent_state(state, &frame, payload.at, self.options.state_max_open_loops));
        let persistent_loops: Option<Vec<OpenLoop>> = next_state.as_ref().map(|state| {
            let represented: HashSet<String> = frame
                .open_loops
                .iter()
                .map(|loop_item| conflict_loop_id(&loop_item.object_id, &loop_item.facet))
                .chain(
                    frame
                        .missingness
                        .unknown_terms
                        .iter()
                        .map(|term| missing_loop_id(term)),
                )
                .collect();
            state
                .open_loops
                .iter()
                .filter(|loop_item| !represented.contains(&loop_item.id))
                .cloned()
                .collect()
        });
        let text = render_frame_base(
            &frame,
            self.options.max_frame_bytes,
            persistent_loops.as_deref(),
        );
        if text.is_empty() {
            return PreStepOutcome {
                decision: PreStepDecision::Next,
                injected_text: None,
                frame_record: None,
            };
        }
        self.last_injected_turn = Some(payload.turn);
        if let Some(next_state) = next_state {
            self.agent_state = Some(next_state.clone());
            if self.state_persistent {
                if let Err(error) =
                    write_agent_state(Path::new(&self.options.state_path), &next_state)
                {
                    self.state_persistent = false;
                    host.warn(&format!("dao-substrate: agent state write skipped: {error}"));
                }
            }
            let record = FrameRecord {
                version: "dao-substrate-frame-v1",
                frame: frame.clone(),
                agent_open_loops: Some(next_state.open_loops),
            };
            let record_json = record.to_json();
            if let Err(error) = host.append_plugin_record(SUBSTRATE_FRAME_RECORD, &record_json) {
                host.warn(&format!("dao-substrate: frame record skipped: {error}"));
            }
            return PreStepOutcome {
                decision: PreStepDecision::Enter,
                injected_text: Some(text),
                frame_record: Some(record_json),
            };
        }
        let record = FrameRecord {
            version: "dao-substrate-frame-v1",
            frame: frame.clone(),
            agent_open_loops: None,
        };
        let record_json = record.to_json();
        if let Err(error) = host.append_plugin_record(SUBSTRATE_FRAME_RECORD, &record_json) {
            host.warn(&format!("dao-substrate: frame record skipped: {error}"));
        }
        PreStepOutcome {
            decision: PreStepDecision::Enter,
            injected_text: Some(text),
            frame_record: Some(record_json),
        }
    }

    /// turn-stopping 钩子：提出闭合评估；`stop` 会锁存本 turn 的后续 pre-step。
    pub fn turn_stopping(
        &mut self,
        host: &mut dyn AgentSubstrateHost,
        turn: i64,
    ) -> Option<ClosureRecord> {
        let (closure_turn, assessment) = self.last_closure.clone()?;
        if closure_turn != turn || assessment.action == ClosureAction::Continue {
            return None;
        }
        if assessment.action == ClosureAction::Stop {
            self.stopped_turn = Some(turn);
        }
        let record = ClosureRecord {
            version: "dao-substrate-closure-v1",
            turn,
            closed: assessment.closed,
            action: assessment.action,
            signals: assessment.signals,
        };
        if let Err(error) = host.append_plugin_record(CLOSURE_RECORD, &record.to_json()) {
            host.warn(&format!("dao-substrate: closure proposal skipped: {error}"));
        }
        Some(record)
    }

    /// 当前持久化是否仍可用（损坏文件或写入失败后为 false）。
    pub fn state_persistent(&self) -> bool {
        self.state_persistent
    }

    /// 当前已加载的 AgentState open loops（诊断/测试用）。
    pub fn open_loops(&self) -> Option<&[OpenLoop]> {
        self.agent_state.as_ref().map(|state| state.open_loops.as_slice())
    }
}

/// 把 `NextAction` 映射为字符串（供宿主序列化辅助）。
pub fn next_action_str(action: NextAction) -> &'static str {
    action.as_str()
}
