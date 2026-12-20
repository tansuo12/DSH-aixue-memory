// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 记忆核心配置读取：通过 T-I16 `dao-config` 的已解析配置接口取值。
//!
//! 默认值与边界逐项对照 `contract-baseline.md` §5.1（`dao-memory`）；
//! 本模块不重复实现 JSON schema 校验——加载/校验/迁移由 `dao-config` 负责，
//! 这里只把已解析字段映射为运行时结构并做防御性范围检查。

use std::path::PathBuf;

use dao_config::document::{MemoryScope as ConfigScope, ResolvedConfigDocument, ResolvedPluginConfig};
use dao_core::ledger::Scope;

use crate::error::{MemoryError, MemoryResult};
use crate::wake_scoring::DEFAULT_HALF_LIFE_MS;

/// 冷召回触发策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColdRecallTrigger {
    HotEmptyOrWeak,
    Always,
}

/// 关系扩展策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelationExpansion {
    Off,
    OneHop,
}

/// 写入确认策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteConfirmation {
    Auto,
    Confirm,
    Review,
}

/// 追踪模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceMode {
    Off,
    Shadow,
}

/// 冷整理候选策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColdConsolidationPolicy {
    Off,
    Review,
    Candidate,
}

/// 冷整理去重模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColdConsolidationDedupe {
    Exact,
    Lexical,
}

/// 能力动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapabilityAction {
    Read,
    Write,
    Trace,
}

impl CapabilityAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::Trace => "trace",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "read" => Some(Self::Read),
            "write" => Some(Self::Write),
            "trace" => Some(Self::Trace),
            _ => None,
        }
    }
}

/// 记忆核心运行时配置（`dao-memory` 配置子集；默认值来自 T-C01 §5.1）。
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryCoreConfig {
    pub top_k: i64,
    pub half_life_ms: f64,
    pub hot_limit: usize,
    pub max_recall_items: usize,
    pub max_recall_bytes: usize,
    pub max_recall_per_turn: usize,
    pub max_expanded_bytes: usize,
    pub max_evidence_hits: usize,
    pub max_expansions_per_stage: i64,
    pub cold_enabled: bool,
    pub cold_recall_enabled: bool,
    pub cold_recall_max_items: usize,
    pub cold_recall_max_bytes: usize,
    pub cold_recall_min_score: f64,
    pub cold_recall_per_turn: usize,
    pub usage_signals: bool,
    pub usage_weight: f64,
    pub cold_recall_trigger: ColdRecallTrigger,
    pub relation_expansion: RelationExpansion,
    pub enabled: bool,
    pub auto_recall: bool,
    pub wake_on_tool_results: bool,
    pub write_confirmation: WriteConfirmation,
    pub wake_semantic: bool,
    pub wake_semantic_gate_rank: f64,
    pub wake_semantic_min_similarity: f64,
    pub wake_semantic_cross_script_min_similarity: f64,
    pub wake_semantic_rrf_k: i64,
    pub wake_semantic_timeout_ms: i64,
    pub wake_semantic_max_aliases: usize,
    pub wake_semantic_cache_entries: usize,
    pub vector_index_path: String,
    pub alias_vector_index_path: String,
    pub alias_vector_cache_entries: usize,
    pub usage_counter_path: String,
    pub query_instruction: String,
    pub pointer_enabled: bool,
    pub metabolism_interval_ms: i64,
    pub forgetting_enabled: bool,
    pub forgetting_compress_after_ms: i64,
    pub forgetting_proposal_path: String,
    pub p2_enabled: bool,
    pub p2_expansion_tools: bool,
    pub p2_attention: bool,
    pub p2_dream_enabled: bool,
    pub p2_state_path: String,
    pub p2_max_memories: usize,
    pub p2_refresh_interval_ms: i64,
    pub p2_background_interval_ms: i64,
    pub p2_ppr_damping: f64,
    pub p2_ppr_reverse_weight: f64,
    pub p2_semantic_weight: f64,
    pub p2_cooccurrence_weight: f64,
    pub p2_recency_weight: f64,
    pub p2_source_trust_weight: f64,
    pub p2_task_relevance_weight: f64,
    pub working_memory_path: String,
    pub working_memory_max_entries: usize,
    pub working_memory_max_chars: usize,
    pub working_memory_entry_max_chars: usize,
    pub working_memory_max_timeline_tasks: usize,
    pub working_memory_max_timeline_reports: usize,
    pub working_memory_injection_enabled: bool,
    pub working_memory_max_inject_bytes: usize,
    pub working_memory_max_consolidation_candidates: usize,
    pub working_memory_max_focus_objects: usize,
    pub working_memory_max_2c_candidates: usize,
    pub working_memory_retention_ms: i64,
    pub suffix_max_messages: usize,
    pub suffix_max_chars: usize,
    pub cold_consolidation_enabled: bool,
    pub cold_consolidation_policy: ColdConsolidationPolicy,
    pub cold_consolidation_min_score: f64,
    pub cold_consolidation_max_candidates: usize,
    pub cold_consolidation_dedupe: ColdConsolidationDedupe,
    pub cold_consolidation_dedupe_threshold: f64,
    pub candidate_dedupe_similarity: f64,
    pub candidate_dedupe_semantic: bool,
    pub candidate_dedupe_semantic_threshold: f64,
    pub tools_enabled: bool,
    pub capability_mode_enforced: bool,
    pub capability_default_actions: Vec<CapabilityAction>,
    pub trace: TraceMode,
    pub scope: Option<Scope>,
}

impl Default for MemoryCoreConfig {
    fn default() -> Self {
        Self {
            top_k: 5,
            half_life_ms: DEFAULT_HALF_LIFE_MS as f64,
            hot_limit: 128,
            max_recall_items: 5,
            max_recall_bytes: 1024,
            max_recall_per_turn: 1,
            max_expanded_bytes: 8192,
            max_evidence_hits: 3,
            max_expansions_per_stage: 3,
            cold_enabled: true,
            cold_recall_enabled: true,
            cold_recall_max_items: 3,
            cold_recall_max_bytes: 512,
            cold_recall_min_score: 0.35,
            cold_recall_per_turn: 1,
            usage_signals: true,
            usage_weight: 0.3,
            cold_recall_trigger: ColdRecallTrigger::HotEmptyOrWeak,
            relation_expansion: RelationExpansion::Off,
            enabled: true,
            auto_recall: true,
            wake_on_tool_results: false,
            write_confirmation: WriteConfirmation::Auto,
            wake_semantic: false,
            wake_semantic_gate_rank: 0.25,
            wake_semantic_min_similarity: 0.3,
            wake_semantic_cross_script_min_similarity: 0.6,
            wake_semantic_rrf_k: 60,
            wake_semantic_timeout_ms: 1500,
            wake_semantic_max_aliases: 32,
            wake_semantic_cache_entries: 256,
            vector_index_path: String::new(),
            alias_vector_index_path: String::new(),
            alias_vector_cache_entries: 20_000,
            usage_counter_path: String::new(),
            query_instruction: String::new(),
            pointer_enabled: true,
            metabolism_interval_ms: 0,
            forgetting_enabled: false,
            forgetting_compress_after_ms: 2_592_000_000,
            forgetting_proposal_path: String::new(),
            p2_enabled: false,
            p2_expansion_tools: true,
            p2_attention: true,
            p2_dream_enabled: true,
            p2_state_path: String::new(),
            p2_max_memories: 128,
            p2_refresh_interval_ms: 60_000,
            p2_background_interval_ms: 300_000,
            p2_ppr_damping: 0.85,
            p2_ppr_reverse_weight: 0.5,
            p2_semantic_weight: 0.35,
            p2_cooccurrence_weight: 0.15,
            p2_recency_weight: 0.2,
            p2_source_trust_weight: 0.15,
            p2_task_relevance_weight: 0.15,
            working_memory_path: String::new(),
            working_memory_max_entries: 64,
            working_memory_max_chars: 12_000,
            working_memory_entry_max_chars: 1024,
            working_memory_max_timeline_tasks: 64,
            working_memory_max_timeline_reports: 8,
            working_memory_injection_enabled: true,
            working_memory_max_inject_bytes: 768,
            working_memory_max_consolidation_candidates: 0,
            working_memory_max_focus_objects: 8,
            working_memory_max_2c_candidates: 8,
            working_memory_retention_ms: 2_592_000_000,
            suffix_max_messages: 20,
            suffix_max_chars: 8000,
            cold_consolidation_enabled: true,
            cold_consolidation_policy: ColdConsolidationPolicy::Candidate,
            cold_consolidation_min_score: 0.6,
            cold_consolidation_max_candidates: 3,
            cold_consolidation_dedupe: ColdConsolidationDedupe::Lexical,
            cold_consolidation_dedupe_threshold: 0.8,
            candidate_dedupe_similarity: 0.9,
            candidate_dedupe_semantic: true,
            candidate_dedupe_semantic_threshold: 0.92,
            tools_enabled: false,
            capability_mode_enforced: false,
            capability_default_actions: vec![CapabilityAction::Read, CapabilityAction::Trace],
            trace: TraceMode::Off,
            scope: None,
        }
    }
}

fn type_error(key: &str, expected: &str) -> MemoryError {
    MemoryError::input_invalid(format!("dao-memory config field {key} must be {expected}"))
}

fn read_i64(plugin: &ResolvedPluginConfig, key: &str, default: i64) -> MemoryResult<i64> {
    match plugin.get(key) {
        None => Ok(default),
        Some(value) => value
            .as_i64()
            .ok_or_else(|| type_error(key, "an integer")),
    }
}

fn read_f64(plugin: &ResolvedPluginConfig, key: &str, default: f64) -> MemoryResult<f64> {
    match plugin.get(key) {
        None => Ok(default),
        Some(value) => value
            .as_f64()
            .filter(|number| number.is_finite())
            .ok_or_else(|| type_error(key, "a finite number")),
    }
}

fn read_bool(plugin: &ResolvedPluginConfig, key: &str, default: bool) -> MemoryResult<bool> {
    match plugin.get(key) {
        None => Ok(default),
        Some(value) => value.as_bool().ok_or_else(|| type_error(key, "a boolean")),
    }
}

fn read_string(plugin: &ResolvedPluginConfig, key: &str, default: &str) -> MemoryResult<String> {
    match plugin.get(key) {
        None => Ok(default.to_owned()),
        Some(value) => value
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| type_error(key, "a string")),
    }
}

fn read_enum<T>(
    plugin: &ResolvedPluginConfig,
    key: &str,
    default: T,
    parse: fn(&str) -> Option<T>,
) -> MemoryResult<T> {
    match plugin.get(key) {
        None => Ok(default),
        Some(value) => {
            let text = value
                .as_str()
                .ok_or_else(|| type_error(key, "a string enum"))?;
            parse(text).ok_or_else(|| MemoryError::input_invalid(format!("unsupported {key}: {text}")))
        }
    }
}

fn read_actions(plugin: &ResolvedPluginConfig) -> MemoryResult<Vec<CapabilityAction>> {
    let Some(value) = plugin.get("capabilityDefaultActions") else {
        return Ok(vec![CapabilityAction::Read, CapabilityAction::Trace]);
    };
    let items = value
        .as_array()
        .ok_or_else(|| type_error("capabilityDefaultActions", "an array"))?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| type_error("capabilityDefaultActions", "an array of strings"))?;
        out.push(
            CapabilityAction::parse(text)
                .ok_or_else(|| MemoryError::input_invalid(format!("unsupported capability action: {text}")))?,
        );
    }
    Ok(out)
}

fn scope_from_config(scope: ConfigScope) -> Scope {
    Scope {
        tenant_id: scope.tenant_id,
        workspace_id: scope.workspace_id,
        owner_id: scope.owner_id,
    }
}

impl MemoryCoreConfig {
    /// 从 T-I16 已解析的配置文档读取 `dao-memory` 插件配置。
    ///
    /// 文档中缺少 `dao-memory` 时全部使用契约默认值（与 TS `resolveConfig({})` 一致）。
    pub fn from_resolved_document(document: &ResolvedConfigDocument) -> MemoryResult<Self> {
        match document.dao_memory() {
            Some(plugin) => Self::from_plugin_config(plugin),
            None => Ok(Self::default()),
        }
    }

    /// 从 T-I16 已解析的单个插件配置读取。
    pub fn from_plugin_config(plugin: &ResolvedPluginConfig) -> MemoryResult<Self> {
        let defaults = Self::default();
        let scope = match plugin.get("scope") {
            Some(value) => {
                let parsed = ConfigScope::from_value(value)
                    .map_err(|error| MemoryError::input_invalid(error.to_string()))?;
                Some(scope_from_config(parsed))
            }
            None => None,
        };
        let config = Self {
            top_k: read_i64(plugin, "topK", defaults.top_k)?,
            half_life_ms: read_f64(plugin, "halfLifeMs", defaults.half_life_ms)?,
            hot_limit: read_i64(plugin, "hotLimit", defaults.hot_limit as i64)?.max(1) as usize,
            max_recall_items: read_i64(plugin, "maxRecallItems", defaults.max_recall_items as i64)?
                .max(1) as usize,
            max_recall_bytes: read_i64(plugin, "maxRecallBytes", defaults.max_recall_bytes as i64)?
                .max(1) as usize,
            max_recall_per_turn: read_i64(
                plugin,
                "maxRecallPerTurn",
                defaults.max_recall_per_turn as i64,
            )?
            .max(0) as usize,
            max_expanded_bytes: read_i64(
                plugin,
                "maxExpandedBytes",
                defaults.max_expanded_bytes as i64,
            )?
            .max(1) as usize,
            max_evidence_hits: read_i64(
                plugin,
                "maxEvidenceHits",
                defaults.max_evidence_hits as i64,
            )?
            .max(0) as usize,
            max_expansions_per_stage: read_i64(
                plugin,
                "maxExpansionsPerStage",
                defaults.max_expansions_per_stage,
            )?
            .max(0),
            cold_enabled: read_bool(plugin, "coldEnabled", defaults.cold_enabled)?,
            cold_recall_enabled: read_bool(plugin, "coldRecallEnabled", defaults.cold_recall_enabled)?,
            cold_recall_max_items: read_i64(
                plugin,
                "coldRecallMaxItems",
                defaults.cold_recall_max_items as i64,
            )?
            .max(1) as usize,
            cold_recall_max_bytes: read_i64(
                plugin,
                "coldRecallMaxBytes",
                defaults.cold_recall_max_bytes as i64,
            )?
            .max(1) as usize,
            cold_recall_min_score: read_f64(
                plugin,
                "coldRecallMinScore",
                defaults.cold_recall_min_score,
            )?
            .clamp(0.0, 1.0),
            cold_recall_per_turn: read_i64(
                plugin,
                "coldRecallPerTurn",
                defaults.cold_recall_per_turn as i64,
            )?
            .max(0) as usize,
            usage_signals: read_bool(plugin, "usageSignals", defaults.usage_signals)?,
            usage_weight: read_f64(plugin, "usageWeight", defaults.usage_weight)?.clamp(0.0, 2.0),
            cold_recall_trigger: read_enum(
                plugin,
                "coldRecallTrigger",
                defaults.cold_recall_trigger,
                |value| match value {
                    "hot-empty-or-weak" => Some(ColdRecallTrigger::HotEmptyOrWeak),
                    "always" => Some(ColdRecallTrigger::Always),
                    _ => None,
                },
            )?,
            relation_expansion: read_enum(
                plugin,
                "relationExpansion",
                defaults.relation_expansion,
                |value| match value {
                    "off" => Some(RelationExpansion::Off),
                    "one-hop" => Some(RelationExpansion::OneHop),
                    _ => None,
                },
            )?,
            enabled: read_bool(plugin, "enabled", defaults.enabled)?,
            auto_recall: read_bool(plugin, "autoRecall", defaults.auto_recall)?,
            wake_on_tool_results: read_bool(
                plugin,
                "wakeOnToolResults",
                defaults.wake_on_tool_results,
            )?,
            write_confirmation: read_enum(
                plugin,
                "writeConfirmation",
                defaults.write_confirmation,
                |value| match value {
                    "auto" => Some(WriteConfirmation::Auto),
                    "confirm" => Some(WriteConfirmation::Confirm),
                    "review" => Some(WriteConfirmation::Review),
                    _ => None,
                },
            )?,
            wake_semantic: read_bool(plugin, "wakeSemantic", defaults.wake_semantic)?,
            wake_semantic_gate_rank: read_f64(
                plugin,
                "wakeSemanticGateRank",
                defaults.wake_semantic_gate_rank,
            )?
            .clamp(0.0, 1.0),
            wake_semantic_min_similarity: read_f64(
                plugin,
                "wakeSemanticMinSimilarity",
                defaults.wake_semantic_min_similarity,
            )?
            .clamp(-1.0, 1.0),
            wake_semantic_cross_script_min_similarity: read_f64(
                plugin,
                "wakeSemanticCrossScriptMinSimilarity",
                defaults.wake_semantic_cross_script_min_similarity,
            )?
            .clamp(-1.0, 1.0),
            wake_semantic_rrf_k: read_i64(
                plugin,
                "wakeSemanticRrfK",
                defaults.wake_semantic_rrf_k,
            )?
            .max(1),
            wake_semantic_timeout_ms: read_i64(
                plugin,
                "wakeSemanticTimeoutMs",
                defaults.wake_semantic_timeout_ms,
            )?
            .max(1),
            wake_semantic_max_aliases: read_i64(
                plugin,
                "wakeSemanticMaxAliases",
                defaults.wake_semantic_max_aliases as i64,
            )?
            .max(1) as usize,
            wake_semantic_cache_entries: read_i64(
                plugin,
                "wakeSemanticCacheEntries",
                defaults.wake_semantic_cache_entries as i64,
            )?
            .max(1) as usize,
            vector_index_path: read_string(plugin, "vectorIndexPath", &defaults.vector_index_path)?,
            alias_vector_index_path: read_string(
                plugin,
                "aliasVectorIndexPath",
                &defaults.alias_vector_index_path,
            )?,
            alias_vector_cache_entries: read_i64(
                plugin,
                "aliasVectorCacheEntries",
                defaults.alias_vector_cache_entries as i64,
            )?
            .max(1) as usize,
            usage_counter_path: read_string(
                plugin,
                "usageCounterPath",
                &defaults.usage_counter_path,
            )?,
            query_instruction: read_string(plugin, "queryInstruction", &defaults.query_instruction)?,
            pointer_enabled: read_bool(plugin, "pointerEnabled", defaults.pointer_enabled)?,
            metabolism_interval_ms: read_i64(
                plugin,
                "metabolismIntervalMs",
                defaults.metabolism_interval_ms,
            )?
            .max(0),
            forgetting_enabled: read_bool(
                plugin,
                "forgettingEnabled",
                defaults.forgetting_enabled,
            )?,
            forgetting_compress_after_ms: read_i64(
                plugin,
                "forgettingCompressAfterMs",
                defaults.forgetting_compress_after_ms,
            )?
            .max(0),
            forgetting_proposal_path: read_string(
                plugin,
                "forgettingProposalPath",
                &defaults.forgetting_proposal_path,
            )?,
            p2_enabled: read_bool(plugin, "p2Enabled", defaults.p2_enabled)?,
            p2_expansion_tools: read_bool(plugin, "p2ExpansionTools", defaults.p2_expansion_tools)?,
            p2_attention: read_bool(plugin, "p2Attention", defaults.p2_attention)?,
            p2_dream_enabled: read_bool(plugin, "p2DreamEnabled", defaults.p2_dream_enabled)?,
            p2_state_path: read_string(plugin, "p2StatePath", &defaults.p2_state_path)?,
            p2_max_memories: read_i64(plugin, "p2MaxMemories", defaults.p2_max_memories as i64)?
                .max(1) as usize,
            p2_refresh_interval_ms: read_i64(
                plugin,
                "p2RefreshIntervalMs",
                defaults.p2_refresh_interval_ms,
            )?
            .max(0),
            p2_background_interval_ms: read_i64(
                plugin,
                "p2BackgroundIntervalMs",
                defaults.p2_background_interval_ms,
            )?
            .max(0),
            p2_ppr_damping: read_f64(plugin, "p2PprDamping", defaults.p2_ppr_damping)?
                .clamp(0.0, 1.0),
            p2_ppr_reverse_weight: read_f64(
                plugin,
                "p2PprReverseWeight",
                defaults.p2_ppr_reverse_weight,
            )?
            .clamp(0.0, 10.0),
            p2_semantic_weight: read_f64(
                plugin,
                "p2SemanticWeight",
                defaults.p2_semantic_weight,
            )?
            .clamp(0.0, 1.0),
            p2_cooccurrence_weight: read_f64(
                plugin,
                "p2CooccurrenceWeight",
                defaults.p2_cooccurrence_weight,
            )?
            .clamp(0.0, 1.0),
            p2_recency_weight: read_f64(plugin, "p2RecencyWeight", defaults.p2_recency_weight)?
                .clamp(0.0, 1.0),
            p2_source_trust_weight: read_f64(
                plugin,
                "p2SourceTrustWeight",
                defaults.p2_source_trust_weight,
            )?
            .clamp(0.0, 1.0),
            p2_task_relevance_weight: read_f64(
                plugin,
                "p2TaskRelevanceWeight",
                defaults.p2_task_relevance_weight,
            )?
            .clamp(0.0, 1.0),
            working_memory_path: read_string(
                plugin,
                "workingMemoryPath",
                &defaults.working_memory_path,
            )?,
            working_memory_max_entries: read_i64(
                plugin,
                "workingMemoryMaxEntries",
                defaults.working_memory_max_entries as i64,
            )?
            .max(1) as usize,
            working_memory_max_chars: read_i64(
                plugin,
                "workingMemoryMaxChars",
                defaults.working_memory_max_chars as i64,
            )?
            .max(1) as usize,
            working_memory_entry_max_chars: read_i64(
                plugin,
                "workingMemoryEntryMaxChars",
                defaults.working_memory_entry_max_chars as i64,
            )?
            .max(1) as usize,
            working_memory_max_timeline_tasks: read_i64(
                plugin,
                "workingMemoryMaxTimelineTasks",
                defaults.working_memory_max_timeline_tasks as i64,
            )?
            .max(0) as usize,
            working_memory_max_timeline_reports: read_i64(
                plugin,
                "workingMemoryMaxTimelineReports",
                defaults.working_memory_max_timeline_reports as i64,
            )?
            .max(0) as usize,
            working_memory_injection_enabled: read_bool(
                plugin,
                "workingMemoryInjectionEnabled",
                defaults.working_memory_injection_enabled,
            )?,
            working_memory_max_inject_bytes: read_i64(
                plugin,
                "workingMemoryMaxInjectBytes",
                defaults.working_memory_max_inject_bytes as i64,
            )?
            .max(64) as usize,
            working_memory_max_consolidation_candidates: read_i64(
                plugin,
                "workingMemoryMaxConsolidationCandidates",
                defaults.working_memory_max_consolidation_candidates as i64,
            )?
            .max(0) as usize,
            working_memory_max_focus_objects: read_i64(
                plugin,
                "workingMemoryMaxFocusObjects",
                defaults.working_memory_max_focus_objects as i64,
            )?
            .max(0) as usize,
            working_memory_max_2c_candidates: read_i64(
                plugin,
                "workingMemoryMax2cCandidates",
                defaults.working_memory_max_2c_candidates as i64,
            )?
            .max(0) as usize,
            working_memory_retention_ms: read_i64(
                plugin,
                "workingMemoryRetentionMs",
                defaults.working_memory_retention_ms,
            )?
            .max(0),
            suffix_max_messages: read_i64(
                plugin,
                "suffixMaxMessages",
                defaults.suffix_max_messages as i64,
            )?
            .max(1) as usize,
            suffix_max_chars: read_i64(plugin, "suffixMaxChars", defaults.suffix_max_chars as i64)?
                .max(1) as usize,
            cold_consolidation_enabled: read_bool(
                plugin,
                "coldConsolidationEnabled",
                defaults.cold_consolidation_enabled,
            )?,
            cold_consolidation_policy: read_enum(
                plugin,
                "coldConsolidationPolicy",
                defaults.cold_consolidation_policy,
                |value| match value {
                    "off" => Some(ColdConsolidationPolicy::Off),
                    "review" => Some(ColdConsolidationPolicy::Review),
                    "candidate" => Some(ColdConsolidationPolicy::Candidate),
                    _ => None,
                },
            )?,
            cold_consolidation_min_score: read_f64(
                plugin,
                "coldConsolidationMinScore",
                defaults.cold_consolidation_min_score,
            )?
            .clamp(0.0, 1.0),
            cold_consolidation_max_candidates: read_i64(
                plugin,
                "coldConsolidationMaxCandidates",
                defaults.cold_consolidation_max_candidates as i64,
            )?
            .max(1) as usize,
            cold_consolidation_dedupe: read_enum(
                plugin,
                "coldConsolidationDedupe",
                defaults.cold_consolidation_dedupe,
                |value| match value {
                    "exact" => Some(ColdConsolidationDedupe::Exact),
                    "lexical" => Some(ColdConsolidationDedupe::Lexical),
                    _ => None,
                },
            )?,
            cold_consolidation_dedupe_threshold: read_f64(
                plugin,
                "coldConsolidationDedupeThreshold",
                defaults.cold_consolidation_dedupe_threshold,
            )?
            .clamp(0.0, 1.0),
            candidate_dedupe_similarity: read_f64(
                plugin,
                "candidateDedupeSimilarity",
                defaults.candidate_dedupe_similarity,
            )?
            .clamp(0.0, 1.0),
            candidate_dedupe_semantic: read_bool(
                plugin,
                "candidateDedupeSemantic",
                defaults.candidate_dedupe_semantic,
            )?,
            candidate_dedupe_semantic_threshold: read_f64(
                plugin,
                "candidateDedupeSemanticThreshold",
                defaults.candidate_dedupe_semantic_threshold,
            )?
            .clamp(0.0, 1.0),
            tools_enabled: read_bool(plugin, "toolsEnabled", defaults.tools_enabled)?,
            capability_mode_enforced: read_enum(
                plugin,
                "capabilityMode",
                defaults.capability_mode_enforced,
                |value| match value {
                    "off" => Some(false),
                    "enforced" => Some(true),
                    _ => None,
                },
            )?,
            capability_default_actions: read_actions(plugin)?,
            trace: read_enum(plugin, "trace", defaults.trace, |value| match value {
                "off" => Some(TraceMode::Off),
                "shadow" => Some(TraceMode::Shadow),
                _ => None,
            })?,
            scope,
        };
        if config.tools_enabled && config.scope.is_none() {
            return Err(MemoryError::input_invalid(
                "dao-memory config requires scope when toolsEnabled is true",
            ));
        }
        Ok(config)
    }

    /// 按 TS `resolveConfig` 语义构造工作记忆选项；路径为空或缺少 scope 时返回 `None`。
    pub fn working_memory_options(&self) -> Option<crate::working_memory::WorkingMemoryOptions> {
        if self.working_memory_path.is_empty() {
            return None;
        }
        let scope = self.scope.clone()?;
        Some(crate::working_memory::WorkingMemoryOptions {
            directory: PathBuf::from(&self.working_memory_path),
            scope,
            max_entries: self.working_memory_max_entries,
            max_chars: self.working_memory_max_chars,
            entry_max_chars: self.working_memory_entry_max_chars,
            max_timeline_tasks: self.working_memory_max_timeline_tasks,
            max_timeline_reports: self.working_memory_max_timeline_reports,
            max_focus_objects: self.working_memory_max_focus_objects,
            retention_ms: self.working_memory_retention_ms,
        })
    }
}
