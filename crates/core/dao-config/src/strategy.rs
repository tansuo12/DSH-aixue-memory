// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! `dao-memory` 策略预设：显式配置字段优先，`custom` 不套预设。
//!
//! 数据与交接包 `dao-memory/src/strategy.ts` 逐字段一致（37 个字段，3 个非 custom 预设）。

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::schema::default_to_value;
use crate::schema::DefaultSpec;

/// 预设值类型。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PresetValue {
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(&'static str),
}

impl PresetValue {
    pub fn to_json(self) -> Value {
        match self {
            Self::Bool(value) => default_to_value(DefaultSpec::Bool(value)).unwrap_or(Value::Null),
            Self::Int(value) => default_to_value(DefaultSpec::Int(value)).unwrap_or(Value::Null),
            Self::Num(value) => default_to_value(DefaultSpec::Number(value)).unwrap_or(Value::Null),
            Self::Str(value) => Value::String(value.to_string()),
        }
    }
}

/// 策略名集合（与 `dao-memory.strategy` schema 一致）。
pub const STRATEGY_NAMES: &[&str] = &["performance", "balanced", "conservative", "custom"];

pub const PERFORMANCE_PRESET: &[(&str, PresetValue)] = &[
    ("topK", PresetValue::Int(8)),
    ("hotLimit", PresetValue::Int(256)),
    ("maxRecallItems", PresetValue::Int(8)),
    ("maxRecallBytes", PresetValue::Int(2048)),
    ("maxRecallPerTurn", PresetValue::Int(2)),
    ("maxExpandedBytes", PresetValue::Int(16384)),
    ("maxEvidenceHits", PresetValue::Int(5)),
    ("coldEnabled", PresetValue::Bool(true)),
    ("coldRecallEnabled", PresetValue::Bool(true)),
    ("coldRecallMaxItems", PresetValue::Int(5)),
    ("coldRecallMaxBytes", PresetValue::Int(1024)),
    ("coldRecallMinScore", PresetValue::Num(0.3)),
    ("coldRecallPerTurn", PresetValue::Int(2)),
    ("coldRecallTrigger", PresetValue::Str("always")),
    ("relationExpansion", PresetValue::Str("one-hop")),
    ("coldSessionScope", PresetValue::Str("workspace")),
    ("coldSessionLimit", PresetValue::Int(12)),
    ("coldConsolidationEnabled", PresetValue::Bool(true)),
    ("coldConsolidationPolicy", PresetValue::Str("candidate")),
    ("coldConsolidationMinScore", PresetValue::Num(0.55)),
    ("coldConsolidationMaxCandidates", PresetValue::Int(4)),
    ("coldConsolidationDedupe", PresetValue::Str("lexical")),
    ("coldConsolidationDedupeThreshold", PresetValue::Num(0.8)),
    ("candidateDedupeSimilarity", PresetValue::Num(0.9)),
    ("candidateDedupeSemantic", PresetValue::Bool(true)),
    ("candidateDedupeSemanticThreshold", PresetValue::Num(0.9)),
    ("workerIntervalMs", PresetValue::Int(15000)),
    ("workerBatchSize", PresetValue::Int(16)),
    ("suffixIdleMs", PresetValue::Int(15000)),
    ("suffixMaxMessages", PresetValue::Int(20)),
    ("suffixMaxChars", PresetValue::Int(8000)),
    ("pointerEnabled", PresetValue::Bool(true)),
    ("toolsEnabled", PresetValue::Bool(true)),
    ("autoRecall", PresetValue::Bool(true)),
    ("wakeOnToolResults", PresetValue::Bool(true)),
    ("autoWrite", PresetValue::Bool(true)),
    ("extractFromSession", PresetValue::Bool(true)),
];

pub const BALANCED_PRESET: &[(&str, PresetValue)] = &[
    ("topK", PresetValue::Int(5)),
    ("hotLimit", PresetValue::Int(128)),
    ("maxRecallItems", PresetValue::Int(5)),
    ("maxRecallBytes", PresetValue::Int(1024)),
    ("maxRecallPerTurn", PresetValue::Int(1)),
    ("maxExpandedBytes", PresetValue::Int(8192)),
    ("maxEvidenceHits", PresetValue::Int(3)),
    ("coldEnabled", PresetValue::Bool(true)),
    ("coldRecallEnabled", PresetValue::Bool(true)),
    ("coldRecallMaxItems", PresetValue::Int(3)),
    ("coldRecallMaxBytes", PresetValue::Int(512)),
    ("coldRecallMinScore", PresetValue::Num(0.35)),
    ("coldRecallPerTurn", PresetValue::Int(1)),
    ("coldRecallTrigger", PresetValue::Str("hot-empty-or-weak")),
    ("relationExpansion", PresetValue::Str("off")),
    ("coldSessionScope", PresetValue::Str("current")),
    ("coldSessionLimit", PresetValue::Int(8)),
    ("coldConsolidationEnabled", PresetValue::Bool(true)),
    ("coldConsolidationPolicy", PresetValue::Str("candidate")),
    ("coldConsolidationMinScore", PresetValue::Num(0.6)),
    ("coldConsolidationMaxCandidates", PresetValue::Int(3)),
    ("coldConsolidationDedupe", PresetValue::Str("lexical")),
    ("coldConsolidationDedupeThreshold", PresetValue::Num(0.8)),
    ("candidateDedupeSimilarity", PresetValue::Num(0.9)),
    ("candidateDedupeSemantic", PresetValue::Bool(true)),
    ("candidateDedupeSemanticThreshold", PresetValue::Num(0.92)),
    ("workerIntervalMs", PresetValue::Int(30000)),
    ("workerBatchSize", PresetValue::Int(8)),
    ("suffixIdleMs", PresetValue::Int(30000)),
    ("suffixMaxMessages", PresetValue::Int(20)),
    ("suffixMaxChars", PresetValue::Int(8000)),
    ("pointerEnabled", PresetValue::Bool(true)),
    ("toolsEnabled", PresetValue::Bool(false)),
    ("autoRecall", PresetValue::Bool(true)),
    ("wakeOnToolResults", PresetValue::Bool(false)),
    ("autoWrite", PresetValue::Bool(true)),
    ("extractFromSession", PresetValue::Bool(true)),
];

pub const CONSERVATIVE_PRESET: &[(&str, PresetValue)] = &[
    ("topK", PresetValue::Int(3)),
    ("hotLimit", PresetValue::Int(64)),
    ("maxRecallItems", PresetValue::Int(3)),
    ("maxRecallBytes", PresetValue::Int(512)),
    ("maxRecallPerTurn", PresetValue::Int(1)),
    ("maxExpandedBytes", PresetValue::Int(4096)),
    ("maxEvidenceHits", PresetValue::Int(1)),
    ("coldEnabled", PresetValue::Bool(false)),
    ("coldRecallEnabled", PresetValue::Bool(false)),
    ("coldRecallMaxItems", PresetValue::Int(3)),
    ("coldRecallMaxBytes", PresetValue::Int(512)),
    ("coldRecallMinScore", PresetValue::Num(0.35)),
    ("coldRecallPerTurn", PresetValue::Int(0)),
    ("coldRecallTrigger", PresetValue::Str("hot-empty-or-weak")),
    ("relationExpansion", PresetValue::Str("off")),
    ("coldSessionScope", PresetValue::Str("current")),
    ("coldSessionLimit", PresetValue::Int(4)),
    ("coldConsolidationEnabled", PresetValue::Bool(false)),
    ("coldConsolidationPolicy", PresetValue::Str("off")),
    ("coldConsolidationMinScore", PresetValue::Num(0.6)),
    ("coldConsolidationMaxCandidates", PresetValue::Int(1)),
    ("coldConsolidationDedupe", PresetValue::Str("exact")),
    ("coldConsolidationDedupeThreshold", PresetValue::Num(0.8)),
    ("candidateDedupeSimilarity", PresetValue::Num(0.9)),
    ("candidateDedupeSemantic", PresetValue::Bool(false)),
    ("candidateDedupeSemanticThreshold", PresetValue::Num(0.92)),
    ("workerIntervalMs", PresetValue::Int(60000)),
    ("workerBatchSize", PresetValue::Int(4)),
    ("suffixIdleMs", PresetValue::Int(60000)),
    ("suffixMaxMessages", PresetValue::Int(10)),
    ("suffixMaxChars", PresetValue::Int(4000)),
    ("pointerEnabled", PresetValue::Bool(true)),
    ("toolsEnabled", PresetValue::Bool(false)),
    ("autoRecall", PresetValue::Bool(true)),
    ("wakeOnToolResults", PresetValue::Bool(false)),
    ("autoWrite", PresetValue::Bool(true)),
    ("extractFromSession", PresetValue::Bool(false)),
];

/// 返回指定预设的字段表；`custom` 与未知值返回 `None`。
pub fn preset_rows(strategy: &str) -> Option<&'static [(&'static str, PresetValue)]> {
    match strategy {
        "performance" => Some(PERFORMANCE_PRESET),
        "balanced" => Some(BALANCED_PRESET),
        "conservative" => Some(CONSERVATIVE_PRESET),
        "custom" => None,
        _ => None,
    }
}

/// 对已通过 schema 校验的配置应用策略预设：只填充未显式配置的字段。
///
/// `explicit` 是调用方原始配置对象中出现过的顶层键集合。`custom` 不修改任何字段。
/// 返回是否实际应用了非 custom 预设。
pub fn apply_strategy_preset(
    resolved: &mut Map<String, Value>,
    strategy: &str,
    explicit: &BTreeSet<String>,
) -> bool {
    let Some(rows) = preset_rows(strategy) else {
        return false;
    };
    for (field, value) in rows {
        if !explicit.contains(*field) {
            resolved.insert((*field).to_string(), value.to_json());
        }
    }
    true
}
