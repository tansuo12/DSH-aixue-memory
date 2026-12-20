// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 基底 schema 类型：`AgentState`、每步 `Frame`、四维深度、写门、闭合与遗忘输入输出。
//!
//! 四维深度是粗粒度派生标签，不是校准分数，也不会合并成单一重要性标量。

use serde_json::Value;

/// 粗粒度、独立上报的深度标签。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DepthLevel {
    High,
    Medium,
    Low,
    Unknown,
}

impl DepthLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::Unknown => "unknown",
        }
    }
}

/// 四维深度来源标记：所有标签均为派生。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FourDepthSource {
    Derived,
}

impl FourDepthSource {
    pub const fn as_str(self) -> &'static str {
        "derived"
    }
}

/// 一个活跃属性的四个独立深度维度。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FourDepth {
    pub confidence: DepthLevel,
    pub accessibility: DepthLevel,
    pub coverage: DepthLevel,
    pub resolution: DepthLevel,
    pub source: FourDepthSource,
}

/// Frame 可携带的检索信号；缺省时对应深度保持 unknown。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameSignals {
    pub recency: f64,
    pub relevance: f64,
    pub actionability: f64,
}

/// 候选权威层。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Authority {
    Authoritative,
    Inferred,
    Derived,
}

impl Authority {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Authoritative => "authoritative",
            Self::Inferred => "inferred",
            Self::Derived => "derived",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "authoritative" => Some(Self::Authoritative),
            "inferred" => Some(Self::Inferred),
            "derived" => Some(Self::Derived),
            _ => None,
        }
    }
}

/// Frame 考虑过的一条活跃候选。
#[derive(Debug, Clone, PartialEq)]
pub struct FrameCandidate {
    pub memory_id: String,
    pub revision_id: String,
    pub object_id: String,
    pub facet: String,
    pub kind: String,
    pub authority: Authority,
    pub rank: f64,
    pub conflict: bool,
    pub observed_at: i64,
    pub source_refs: Option<Vec<String>>,
    pub signals: Option<FrameSignals>,
}

/// 进入 Frame 并带四维深度的候选。
#[derive(Debug, Clone, PartialEq)]
pub struct FrameActivated {
    pub candidate: FrameCandidate,
    pub four_depth: FourDepth,
}

impl std::ops::Deref for FrameActivated {
    type Target = FrameCandidate;

    fn deref(&self) -> &Self::Target {
        &self.candidate
    }
}

/// 被看到但未进入 Frame 的候选。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameOmitted {
    pub memory_id: String,
    pub object_id: String,
    pub facet: String,
    pub reason: OmittedReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OmittedReason {
    RankCutoff,
}

impl OmittedReason {
    pub const fn as_str(self) -> &'static str {
        "rank-cutoff"
    }
}

/// 阻止隐式胜出的已知冲突。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameOpenLoop {
    pub memory_id: String,
    pub object_id: String,
    pub facet: String,
    pub reason: FrameOpenLoopReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOpenLoopReason {
    Conflict,
}

impl FrameOpenLoopReason {
    pub const fn as_str(self) -> &'static str {
        "conflict"
    }
}

/// 词项缺失评估（诊断，不是分数）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameMissingness {
    pub evaluated: bool,
    pub unknown_terms: Vec<String>,
    pub reason: MissingnessReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingnessReason {
    NoHandleCoverage,
    None,
}

impl MissingnessReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoHandleCoverage => "no-handle-coverage",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameActionKind {
    Recall,
    Search,
    Ask,
}

impl FrameActionKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Recall => "recall",
            Self::Search => "search",
            Self::Ask => "ask",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameActionReason {
    MemoryCovered,
    MemoryMissing,
    Conflict,
    NoTerms,
}

impl FrameActionReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MemoryCovered => "memory-covered",
            Self::MemoryMissing => "memory-missing",
            Self::Conflict => "conflict",
            Self::NoTerms => "no-terms",
        }
    }
}

/// 词项句柄覆盖诊断。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameCoverage {
    pub terms: usize,
    pub covered: usize,
    pub ratio: f64,
}

/// 本步动作提议。
#[derive(Debug, Clone, PartialEq)]
pub struct FrameAction {
    pub kind: FrameActionKind,
    pub reason: FrameActionReason,
    pub coverage: FrameCoverage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameForm {
    PluginForm,
    AgentForm,
}

impl FrameForm {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PluginForm => "plugin-form",
            Self::AgentForm => "agent-form",
        }
    }
}

/// Frame 运行能力声明。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameCapabilities {
    pub substrate: FrameForm,
    pub write_gate: WriteGateCapability,
    pub closure: ClosureCapability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteGateCapability {
    NotImplemented,
    ExplicitStatement,
}

impl WriteGateCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotImplemented => "not-implemented",
            Self::ExplicitStatement => "explicit-statement",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosureCapability {
    NotEvaluated,
    EnforcedStop,
}

impl ClosureCapability {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotEvaluated => "not-evaluated",
            Self::EnforcedStop => "enforced-stop",
        }
    }
}

/// 绑定作用域。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameScope {
    pub tenant_id: String,
    pub workspace_id: String,
    pub owner_id: String,
}

/// 组装一个 Frame 的边界。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameLimits {
    pub max_activated: usize,
    pub max_omitted: usize,
    pub max_category_roots: usize,
}

/// 组装一个 Frame 的输入。
#[derive(Debug, Clone, PartialEq)]
pub struct FrameInput {
    pub form: FrameForm,
    pub view_id: String,
    pub turn: i64,
    pub step: i64,
    pub at: i64,
    pub scope: FrameScope,
    pub terms: Vec<String>,
    pub candidates: Vec<FrameCandidate>,
    pub activated: Vec<String>,
    pub limits: FrameLimits,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameSituation {
    pub terms: Vec<String>,
    pub category_skeleton: Vec<String>,
    pub depth: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameBudget {
    pub max_activated: usize,
    pub max_omitted: usize,
    pub max_category_roots: usize,
}

/// 每步 Frame：上下文基座与决策记录，不含记忆正文。
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub version: &'static str,
    pub view_id: String,
    pub turn: i64,
    pub step: i64,
    pub at: i64,
    pub scope: FrameScope,
    pub situation: FrameSituation,
    pub activated: Vec<FrameActivated>,
    pub omitted: Vec<FrameOmitted>,
    pub omitted_count: usize,
    pub open_loops: Vec<FrameOpenLoop>,
    pub missingness: FrameMissingness,
    pub action: FrameAction,
    pub budget: FrameBudget,
    pub capabilities: FrameCapabilities,
}

/// 写触发原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteTrigger {
    ExplicitStatement,
    PredictionError,
    Contradiction,
    OutcomeFeedback,
    NewEvidence,
    TaskRequirement,
}

impl WriteTrigger {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExplicitStatement => "explicit-statement",
            Self::PredictionError => "prediction-error",
            Self::Contradiction => "contradiction",
            Self::OutcomeFeedback => "outcome-feedback",
            Self::NewEvidence => "new-evidence",
            Self::TaskRequirement => "task-requirement",
        }
    }
}

/// 写门输入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteGateInput {
    pub trigger: Option<WriteTrigger>,
    pub direct_user_statement: bool,
    pub task_requires: bool,
    pub conflict: bool,
    pub sources: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteGateAction {
    Write,
    Candidate,
    Review,
    Reject,
}

impl WriteGateAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Write => "write",
            Self::Candidate => "candidate",
            Self::Review => "review",
            Self::Reject => "reject",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteGateReason {
    ExplicitUserFact,
    NeedsConfirmation,
    Conflict,
    NoTrigger,
    TaskRequires,
}

impl WriteGateReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExplicitUserFact => "explicit-user-fact",
            Self::NeedsConfirmation => "needs-confirmation",
            Self::Conflict => "conflict",
            Self::NoTrigger => "no-trigger",
            Self::TaskRequires => "task-requires",
        }
    }
}

/// 写门提议。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteGateDecision {
    pub action: WriteGateAction,
    pub reason: WriteGateReason,
    pub trigger: Option<WriteTrigger>,
}

/// 闭合评估输入。
#[derive(Debug, Clone, PartialEq)]
pub struct ClosureInput {
    pub confidence_series: Vec<f64>,
    pub source_set_stable: bool,
    pub hypothesis_count: i64,
    pub new_evidence: bool,
    pub repeated_action: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClosureSignal {
    ConfidenceMonotonic,
    SourcesStable,
    SingleHypothesis,
    RepeatedAction,
    NoNewEvidence,
}

impl ClosureSignal {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ConfidenceMonotonic => "confidence-monotonic",
            Self::SourcesStable => "sources-stable",
            Self::SingleHypothesis => "single-hypothesis",
            Self::RepeatedAction => "repeated-action",
            Self::NoNewEvidence => "no-new-evidence",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosureAction {
    Continue,
    Ask,
    Stop,
}

impl ClosureAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Continue => "continue",
            Self::Ask => "ask",
            Self::Stop => "stop",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureAssessment {
    pub closed: bool,
    pub signals: Vec<ClosureSignal>,
    pub action: ClosureAction,
}

/// 被考虑遗忘的记忆类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MemoryKind {
    Observation,
    Identity,
    Preference,
    Relationship,
}

impl MemoryKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Observation => "observation",
            Self::Identity => "identity",
            Self::Preference => "preference",
            Self::Relationship => "relationship",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "observation" => Some(Self::Observation),
            "identity" => Some(Self::Identity),
            "preference" => Some(Self::Preference),
            "relationship" => Some(Self::Relationship),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgettingInput {
    pub kind: MemoryKind,
    pub age_ms: i64,
    pub compress_after_ms: i64,
    pub access_count: i64,
    pub has_sources: bool,
    pub consent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgettingAction {
    Keep,
    Compress,
    Retire,
    AskConsent,
}

impl ForgettingAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Compress => "compress",
            Self::Retire => "retire",
            Self::AskConsent => "ask-consent",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgettingReason {
    ActiveUse,
    Sourced,
    LowAccess,
    IdentityNeedsConsent,
}

impl ForgettingReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ActiveUse => "active-use",
            Self::Sourced => "sourced",
            Self::LowAccess => "low-access",
            Self::IdentityNeedsConsent => "identity-needs-consent",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgettingDecision {
    pub action: ForgettingAction,
    pub reason: ForgettingReason,
}

/// 持久 open loop 的下一步动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextAction {
    Ask,
    Search,
    Wait,
}

impl NextAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Search => "search",
            Self::Wait => "wait",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ask" => Some(Self::Ask),
            "search" => Some(Self::Search),
            "wait" => Some(Self::Wait),
            _ => None,
        }
    }
}

/// 一条持久 open loop。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenLoop {
    pub id: String,
    pub question: String,
    pub next_action: NextAction,
    pub created_at: i64,
}

/// `AgentState` 的 personality 形状（当前只做 schema 校验）。
#[derive(Debug, Clone, PartialEq)]
pub struct PersonalityShape {
    pub attention: Vec<Value>,
    pub caution: Vec<Value>,
}

/// 跨 Session 的持久 AgentState；`statePath` 当前只持久化 open loops。
#[derive(Debug, Clone, PartialEq)]
pub struct AgentState {
    pub version: &'static str,
    pub identity: Value,
    pub values: Vec<Value>,
    pub uncertainty: Vec<Value>,
    pub open_loops: Vec<OpenLoop>,
    pub personality: PersonalityShape,
}
