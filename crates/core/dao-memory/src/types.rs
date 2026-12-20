// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 记忆核心的数据类型：唤醒事件、候选、唤醒项与召回快照。

use dao_core::ledger::{AliasKind, RecordKind};
use crate::wake_scoring::AliasWeights;

/// 记忆对象的开放标识（仅为类型别名，行为与字符串一致）。
pub type ObjectId = String;

/// 原候选权层级（账本 `AuthorityTier` 的字符串投影）。
pub type CandidateAuthority = String;

/// 一个读源给出的原始信号。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawSignal {
    pub channel: String,
    pub object_ids: Vec<String>,
    pub text: Option<String>,
    pub at: i64,
}

/// 一种带语言标签的候选名称。名称只是匹配面，不进入召回行或模型提示。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateAlias {
    pub text: String,
    pub lang: String,
    pub kind: AliasKind,
    pub side: AliasSide,
}

/// 别名属于主体侧还是 facet 侧。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AliasSide {
    Object,
    Facet,
}

impl AliasSide {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Object => "object",
            Self::Facet => "facet",
        }
    }
}

/// 排序用的检索信号分解；只用于决策快照。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecallSignals {
    /// 指数衰减的时效性，范围 `[MIN_RECENCY, 1]`。
    pub recency: f64,
    /// 事件词在 facet 中的覆盖率，范围 `[0, 1]`；为 0 时丢弃。
    pub relevance: f64,
    /// 动作词覆盖率；无动作词时为 1。
    pub actionability: f64,
}

/// 决策快照中的一条候选排序项。
#[derive(Debug, Clone, PartialEq)]
pub struct RecallSignalCandidate {
    pub memory_id: String,
    pub revision_id: String,
    pub rank: Option<f64>,
    pub signals: Option<RecallSignals>,
}

/// 冷召回决策快照中的一条命中。
#[derive(Debug, Clone, PartialEq)]
pub struct ColdRecallSignalHit {
    pub doc_key: String,
    pub score: f64,
    pub doc_type: String,
}

/// 一条冷召回块背后的持久决策快照。
#[derive(Debug, Clone, PartialEq)]
pub struct ColdRecallSignal {
    pub origin: String,
    pub hits: Vec<ColdRecallSignalHit>,
}

/// 一次召回注入背后的输入快照。
#[derive(Debug, Clone, PartialEq)]
pub struct RecallSignal {
    pub origin: String,
    pub candidates: Vec<RecallSignalCandidate>,
}

/// 可能唤醒记忆的信号。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeEvent {
    pub channel: String,
    pub origin: Option<String>,
    pub object_ids: Vec<ObjectId>,
    pub terms: Vec<String>,
    pub text: Option<String>,
    pub at: i64,
}

/// 投影到注意力层的存储 facet。
#[derive(Debug, Clone, PartialEq)]
pub struct CandidateFacet {
    pub memory_id: String,
    pub revision_id: String,
    pub kind: RecordKind,
    pub object_id: String,
    pub facet: String,
    pub observed_at: i64,
    pub valid_from: Option<i64>,
    pub valid_to: Option<i64>,
    pub authority: CandidateAuthority,
    pub conflict: Option<bool>,
    pub knower_id: Option<String>,
    pub knower_type: Option<String>,
    pub source_refs: Option<Vec<String>>,
    pub preview: Option<String>,
    pub aliases: Option<Vec<CandidateAlias>>,
    pub signals: Option<RecallSignals>,
}

impl CandidateFacet {
    /// 最小必填字段构造器，便于测试与外部投影。
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        memory_id: impl Into<String>,
        revision_id: impl Into<String>,
        kind: RecordKind,
        object_id: impl Into<String>,
        facet: impl Into<String>,
        observed_at: i64,
        authority: impl Into<String>,
    ) -> Self {
        Self {
            memory_id: memory_id.into(),
            revision_id: revision_id.into(),
            kind,
            object_id: object_id.into(),
            facet: facet.into(),
            observed_at,
            valid_from: None,
            valid_to: None,
            authority: authority.into(),
            conflict: None,
            knower_id: None,
            knower_type: None,
            source_refs: None,
            preview: None,
            aliases: None,
            signals: None,
        }
    }
}

/// 被唤醒的一条记忆项；`rank` 只用于排序，不是概率。
#[derive(Debug, Clone, PartialEq)]
pub struct AwakenedItem {
    pub memory_id: String,
    pub revision_id: String,
    pub kind: RecordKind,
    pub object_id: ObjectId,
    pub facet: String,
    pub rank: f64,
    pub authority: CandidateAuthority,
    pub conflict: bool,
    pub knower_id: Option<String>,
    pub knower_type: Option<String>,
    pub source_refs: Option<Vec<String>>,
    pub observed_at: i64,
    pub valid_from: Option<i64>,
    pub valid_to: Option<i64>,
    pub preview: Option<String>,
    pub signals: Option<RecallSignals>,
}

/// 唤醒打分信号（字段与 `RecallSignals` 相同）。
pub type WakeSignals = RecallSignals;

/// 排序权重与时间/动作上下文。
#[derive(Debug, Clone, PartialEq)]
pub struct WakeWeights {
    pub half_life_ms: f64,
    pub now: i64,
    pub action_terms: Vec<String>,
    pub alias_weights: Option<AliasWeights>,
}

/// 唤醒用法的记录计数接口。
pub trait UsageCounts {
    fn count(&self, subject_id: &str, facet_id: &str) -> i64;
}

/// 记录的使用频次对 rank 的饱和提升；`weight = 0` 不改顺序。
pub struct UsageBoost<'a> {
    pub counts: &'a dyn UsageCounts,
    pub weight: f64,
}

/// 注意力所需的全部唤醒输入。
#[derive(Debug, Clone, PartialEq)]
pub struct WakeTrigger {
    pub event: WakeEvent,
    pub action_terms: Vec<String>,
    pub candidates: Vec<CandidateFacet>,
}

/// 一步的上下文（消息、轮次、步号、时间）。
#[derive(Debug, Clone, PartialEq)]
pub struct StepContext {
    pub messages: Vec<crate::source::Message>,
    pub turn: i64,
    pub step: i64,
    pub at: i64,
}
