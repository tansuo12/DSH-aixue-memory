// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 影子召回诊断与基底 Frame 记录的模型可见渲染（`dao_memory_trace`）。
//!
//! 语义对照 `dao-memory/src/trace.ts`：读取本 Session 最新的
//! `plugin:dao-memory/trace` 与 `plugin:dao-substrate/frame` 记录（最新在前、
//! 上限 20、默认 1），按固定行格式渲染并以 UTF-8 字节上限截断；记录本身只含
//! 句柄、信号、预算与决策标签，不复制记忆正文。

use dao_core::cold::js_number_to_string;
use serde_json::Value;

/// 影子召回诊断的插件记录名。
pub const TRACE_RECORD: &str = "plugin:dao-memory/trace";
/// 每条影子诊断记录携带的版本标记。
pub const TRACE_VERSION: &str = "dao-memory-trace-v1";
/// 基底 Frame 的插件记录名（与 `dao-substrate` 共用）。
pub const SUBSTRATE_FRAME_RECORD: &str = "plugin:dao-substrate/frame";
/// 基底 Frame 记录的版本标记。
pub const SUBSTRATE_FRAME_VERSION: &str = "dao-substrate-frame-v1";

/// 空记录时的固定模型可见文本。
pub const EMPTY_TRACE_TEXT: &str = "No DAO memory trace or substrate frame is recorded in this session. A trace is written only after a recall decision enters; a substrate frame is recorded when the DAO preset injects one.";

/// 一条 Session 日志事件的最小投影（仅插件记录类型与数据）。
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSessionEvent {
    pub event_type: String,
    pub data: Value,
}

/// 工具读取 Session 插件记录的宿主接缝。
pub trait ToolTraceSource {
    /// 按顺序返回一个 Session 的记录事件；实现方不必过滤插件类型。
    fn read_events(&self, session_id: &str) -> Result<Vec<ToolSessionEvent>, String>;
}

/// 一条可渲染的决策记录。
#[derive(Debug, Clone, PartialEq)]
pub enum TraceEntry {
    Trace(Value),
    SubstrateFrame(Value),
}

/// 从 Session 事件中筛选并取最新 `limit` 条记录（范围 1..=20，最新在前）。
pub fn read_trace_entries(events: &[ToolSessionEvent], limit: i64) -> Vec<TraceEntry> {
    let mut entries = Vec::new();
    for event in events {
        if event.event_type == TRACE_RECORD {
            entries.push(TraceEntry::Trace(event.data.clone()));
            continue;
        }
        if event.event_type == SUBSTRATE_FRAME_RECORD {
            let valid = event
                .data
                .as_object()
                .is_some_and(|object| {
                    object.get("version").and_then(Value::as_str) == Some(SUBSTRATE_FRAME_VERSION)
                        && object.contains_key("frame")
                });
            if valid {
                entries.push(TraceEntry::SubstrateFrame(event.data.clone()));
            }
        }
    }
    let bound = limit.clamp(1, 20) as usize;
    let start = entries.len().saturating_sub(bound);
    entries[start..].iter().cloned().rev().collect()
}

fn value_text(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::Null) => "null".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Number(number)) => {
            if let Some(integer) = number.as_i64() {
                integer.to_string()
            } else if let Some(unsigned) = number.as_u64() {
                unsigned.to_string()
            } else {
                js_number_to_string(number.as_f64().unwrap_or(0.0))
            }
        }
        Some(Value::Array(_)) | Some(Value::Object(_)) => {
            serde_json::to_string(value.expect("present")).unwrap_or_else(|_| "null".to_owned())
        }
    }
}

fn field<'a>(value: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    value?.as_object()?.get(key)
}

fn field_text(value: Option<&Value>, key: &str) -> String {
    value_text(field(value, key))
}

fn field_or(value: Option<&Value>, key: &str, fallback: &str) -> String {
    match field(value, key) {
        None | Some(Value::Null) => fallback.to_owned(),
        _ => field_text(value, key),
    }
}

fn fixed3(value: Option<&Value>) -> String {
    match value.and_then(Value::as_f64) {
        Some(number) => format!("{number:.3}"),
        None => "NaN".to_owned(),
    }
}

fn joined(value: Option<&Value>) -> String {
    match value.and_then(Value::as_array) {
        Some(items) => items
            .iter()
            .map(|item| value_text(Some(item)))
            .collect::<Vec<_>>()
            .join(", "),
        None => "undefined".to_owned(),
    }
}

fn boolean_text(value: Option<&Value>, key: &str) -> String {
    match field(value, key).and_then(Value::as_bool) {
        Some(flag) => flag.to_string(),
        None => "undefined".to_owned(),
    }
}

fn array_len(value: Option<&Value>, key: &str) -> usize {
    field(value, key)
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}

fn trace_signals(candidate: &Value) -> String {
    let signals = match field(Some(candidate), "signals") {
        None | Some(Value::Null) => return String::new(),
        Some(value) => value,
    };
    format!(
        " recency={} relevance={} action={}",
        fixed3(field(Some(signals), "recency")),
        fixed3(field(Some(signals), "relevance")),
        fixed3(field(Some(signals), "actionability"))
    )
}

fn trace_frame_action(frame: Option<&Value>) -> String {
    let Some(frame) = frame else {
        return " action=unavailable coverage=unavailable".to_owned();
    };
    let Some(coverage) = field(Some(frame), "coverage").filter(|value| !value.is_null()) else {
        return " action=unavailable coverage=unavailable".to_owned();
    };
    let Some(action) = field(Some(frame), "action").filter(|value| !value.is_null()) else {
        return " action=unavailable coverage=unavailable".to_owned();
    };
    format!(
        " action={} ({}) coverage={}/{}",
        value_text(Some(action)),
        field_or(Some(frame), "reason", "unknown"),
        field_text(Some(coverage), "covered"),
        field_text(Some(coverage), "terms")
    )
}

/// 渲染一条影子召回诊断记录（`index` 为从 1 开始的展示序号）。
pub fn render_trace(trace: &Value, index: usize) -> String {
    let trace_value = Some(trace);
    let frame = field(trace_value, "frame").filter(|value| !value.is_null());
    let event = field(trace_value, "event");
    let hot = field(trace_value, "hot");
    let cold = field(trace_value, "cold");
    let budget = field(trace_value, "budget");
    let capabilities = field(trace_value, "capabilities");

    let mut lines = Vec::new();
    lines.push(format!(
        "#{index} turn={} step={} origin={} channel={}",
        field_or(trace_value, "turn", "0"),
        field_or(trace_value, "step", "0"),
        field_or(trace_value, "origin", "user"),
        field_or(event, "channel", "undefined")
    ));
    let text_length = field(event, "textLength").filter(|value| !value.is_null());
    lines.push(format!(
        "  terms=[{}] objects=[{}]{}",
        joined(field(event, "terms")),
        joined(field(event, "objectIds")),
        match text_length {
            Some(value) => format!(" textLength={}", value_text(Some(value))),
            None => String::new(),
        }
    ));
    match frame {
        None => lines.push("  frame: unavailable (record predates the frame field)".to_owned()),
        Some(frame_value) => {
            let frame_value_opt = Some(frame_value);
            lines.push(format!(
                "  frame: categories=[{}] surfaced={} omitted={} (rank-cutoff){} openLoops=not-evaluated missingness=not-evaluated",
                joined(field(frame_value_opt, "categorySkeleton")),
                field_or(frame_value_opt, "surfacedCount", "0"),
                field_or(frame_value_opt, "omittedCount", "0"),
                trace_frame_action(frame_value_opt)
            ));
        }
    }
    if let Some(substrate) = field(trace_value, "substrateFrame").filter(|value| !value.is_null()) {
        let substrate_opt = Some(substrate);
        let action = field(substrate_opt, "action");
        let situation = field(substrate_opt, "situation");
        let missingness = field(substrate_opt, "missingness");
        lines.push(format!(
            "  substrate: action={} ({}) categories=[{}] openLoops={} missingness={} unknown=[{}]",
            field_or(action, "kind", "undefined"),
            field_or(action, "reason", "undefined"),
            joined(field(situation, "categorySkeleton")),
            array_len(substrate_opt, "openLoops"),
            field_or(missingness, "reason", "undefined"),
            joined(field(missingness, "unknownTerms"))
        ));
        if let Some(activated) = field(substrate_opt, "activated").and_then(Value::as_array) {
            for candidate in activated.iter().take(3) {
                let candidate_opt = Some(candidate);
                let four = field(candidate_opt, "fourDepth");
                lines.push(format!(
                    "    - {}.{} depths confidence={} accessibility={} coverage={} resolution={}",
                    field_or(candidate_opt, "objectId", "undefined"),
                    field_or(candidate_opt, "facet", "undefined"),
                    field_or(four, "confidence", "undefined"),
                    field_or(four, "accessibility", "undefined"),
                    field_or(four, "coverage", "undefined"),
                    field_or(four, "resolution", "undefined")
                ));
            }
        }
    }
    lines.push(format!(
        "  hot: rendered={} bytes={} items={} | cold: attempted={} rendered={} hits={} bytes={}",
        boolean_text(hot, "rendered"),
        field_or(hot, "bytes", "0"),
        field_or(hot, "items", "0"),
        boolean_text(cold, "attempted"),
        boolean_text(cold, "rendered"),
        field_or(cold, "hits", "0"),
        field_or(cold, "bytes", "0")
    ));
    lines.push(format!(
        "  pendingCandidates={} (candidate roots are not recallable until confirmed)",
        field_or(trace_value, "pendingCandidates", "unknown")
    ));
    lines.push(format!(
        "  budget: hot={}/{} cold={}/{}",
        field_or(budget, "recallCount", "0"),
        field_or(budget, "maxRecallPerTurn", "0"),
        field_or(budget, "coldCount", "0"),
        field_or(budget, "coldRecallPerTurn", "0")
    ));
    lines.push(format!(
        "  capabilities: substrate={} writeGate={} closure={} missingness={}",
        field_or(capabilities, "substrate", "undefined"),
        field_or(capabilities, "writeGate", "undefined"),
        field_or(capabilities, "closure", "undefined"),
        field_or(capabilities, "missingness", "undefined")
    ));
    if let Some(candidates) = field(trace_value, "candidates").and_then(Value::as_array) {
        for candidate in candidates {
            let candidate_opt = Some(candidate);
            lines.push(format!(
                "  - {}.{} {}/{} rank={}{} {}@{}",
                field_or(candidate_opt, "objectId", "undefined"),
                field_or(candidate_opt, "facet", "undefined"),
                field_or(candidate_opt, "kind", "undefined"),
                field_or(candidate_opt, "authority", "undefined"),
                fixed3(field(candidate_opt, "rank")),
                trace_signals(candidate),
                field_or(candidate_opt, "memoryId", "undefined"),
                field_or(candidate_opt, "revisionId", "undefined")
            ));
        }
    }
    lines.join("\n")
}

/// 渲染一条 agent 模式基底 Frame 记录（`index` 为从 1 开始的展示序号）。
pub fn render_substrate_frame(record: &Value, index: usize) -> String {
    let record_opt = Some(record);
    let frame = field(record_opt, "frame");
    let frame_opt = frame;
    let action = field(frame_opt, "action");
    let coverage = field(action, "coverage");
    let situation = field(frame_opt, "situation");
    let missingness = field(frame_opt, "missingness");
    let capabilities = field(frame_opt, "capabilities");

    let mut lines = Vec::new();
    lines.push(format!(
        "#{index} substrate turn={} step={} view={}",
        field_or(frame_opt, "turn", "0"),
        field_or(frame_opt, "step", "0"),
        field_or(frame_opt, "viewId", "undefined")
    ));
    lines.push(format!(
        "  action={} ({}) coverage={}/{}",
        field_or(action, "kind", "undefined"),
        field_or(action, "reason", "undefined"),
        field_or(coverage, "covered", "0"),
        field_or(coverage, "terms", "0")
    ));
    lines.push(format!(
        "  categories=[{}] activated={} omitted={} openLoops={}",
        joined(field(situation, "categorySkeleton")),
        array_len(frame_opt, "activated"),
        field_or(frame_opt, "omittedCount", "0"),
        array_len(frame_opt, "openLoops")
    ));
    lines.push(format!(
        "  missingness={} unknown=[{}]",
        field_or(missingness, "reason", "undefined"),
        joined(field(missingness, "unknownTerms"))
    ));
    lines.push(format!(
        "  capabilities: substrate={} writeGate={} closure={}",
        field_or(capabilities, "substrate", "undefined"),
        field_or(capabilities, "writeGate", "undefined"),
        field_or(capabilities, "closure", "undefined")
    ));
    if let Some(loops) = field(record_opt, "agentOpenLoops").and_then(Value::as_array)
        && !loops.is_empty()
    {
        lines.push(format!("  durable open loops={}", loops.len()));
        for loop_item in loops {
            let loop_opt = Some(loop_item);
            lines.push(format!(
                "    - {} ({})",
                field_or(loop_opt, "question", "undefined"),
                field_or(loop_opt, "nextAction", "undefined")
            ));
        }
    }
    if let Some(activated) = field(frame_opt, "activated").and_then(Value::as_array) {
        for candidate in activated {
            let candidate_opt = Some(candidate);
            let four = field(candidate_opt, "fourDepth");
            lines.push(format!(
                "  - {}.{} [{}] confidence={} accessibility={} coverage={} resolution={} {}@{}",
                field_or(candidate_opt, "objectId", "undefined"),
                field_or(candidate_opt, "facet", "undefined"),
                field_or(candidate_opt, "authority", "undefined"),
                field_or(four, "confidence", "undefined"),
                field_or(four, "accessibility", "undefined"),
                field_or(four, "coverage", "undefined"),
                field_or(four, "resolution", "undefined"),
                field_or(candidate_opt, "memoryId", "undefined"),
                field_or(candidate_opt, "revisionId", "undefined")
            ));
        }
    }
    lines.join("\n")
}

fn utf8_prefix_bytes(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = max_bytes.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// 渲染最新诊断条目；空列表返回明确空态，超限按 UTF-8 字节截断并追加标记。
pub fn render_trace_entries(entries: &[TraceEntry], max_bytes: usize) -> String {
    if entries.is_empty() {
        return EMPTY_TRACE_TEXT.to_owned();
    }
    let text = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| match entry {
            TraceEntry::Trace(trace) => render_trace(trace, index + 1),
            TraceEntry::SubstrateFrame(record) => render_substrate_frame(record, index + 1),
        })
        .collect::<Vec<_>>()
        .join("\n");
    if text.len() <= max_bytes {
        return text;
    }
    format!(
        "{}\n[dao-memory trace truncated at {max_bytes} bytes]",
        utf8_prefix_bytes(&text, max_bytes)
    )
}
