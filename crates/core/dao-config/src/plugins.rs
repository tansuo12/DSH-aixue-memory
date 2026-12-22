// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 9 包配置字段与默认值的声明式 schema（来源：T-C01 契约基线 §5）。
//!
//! 纯数据模块：字段默认值/边界与交接包 Schemastery 保持一致；
//! `embedding.truncate` 作为显式口径纳入统一 embedding 子 schema（见文档 §3.3）。

use crate::schema::{
    FieldSpec, NestedSpec, bool_field, enum_array_field, enum_field, int_field, number_field,
    required_string_field, secret_string_field, string_field,
};

const EMBEDDING_PROVIDERS: &[&str] = &["openai", "azure-openai", "ollama", "cohere"];
const TRUNCATE_MODES: &[&str] = &["left", "right"];
const CAPABILITY_ACTIONS: &[&str] = &["read", "write", "trace"];
const CAPABILITY_DEFAULT_ACTIONS: &[&str] = &["read", "trace"];

const COLD_RECALL_TRIGGERS: &[&str] = &["hot-empty-or-weak", "always"];
const RELATION_EXPANSION_MODES: &[&str] = &["off", "one-hop"];
const WRITE_CONFIRMATIONS: &[&str] = &["auto", "confirm", "review"];
const COLD_SESSION_SCOPES: &[&str] = &["current", "workspace", "all"];
const COLD_CONSOLIDATION_POLICIES: &[&str] = &["off", "review", "candidate"];
const COLD_CONSOLIDATION_DEDUPES: &[&str] = &["exact", "lexical"];
const STRATEGIES: &[&str] = &["performance", "balanced", "conservative", "custom"];
const CAPABILITY_MODES: &[&str] = &["off", "enforced"];
const TRACE_MODES: &[&str] = &["off", "shadow"];
const COLD_OPEN_AT: &[&str] = &["startup", "first-search", "never"];
const SUBSTRATE_MODES: &[&str] = &["host", "agent"];

/// `scope` 嵌套对象：宿主机绑定 `{tenantId, workspaceId, ownerId}`。
pub const SCOPE_FIELDS: &[FieldSpec] = &[
    required_string_field("tenantId"),
    required_string_field("workspaceId"),
    required_string_field("ownerId"),
];

/// `embedding` 子字段（16 个经验证子字段 + 明确纳入的 `truncate`，共 17 个）。
///
/// 原始配置阶段不应用默认值：解析器按“显式配置 > 环境变量 > provider 默认”填充。
pub const EMBEDDING_FIELDS: &[FieldSpec] = &[
    bool_field("enabled", None),
    enum_field("provider", EMBEDDING_PROVIDERS, None),
    string_field("model", None),
    string_field("baseUrl", None),
    secret_string_field("apiKey"),
    string_field("apiKeyEnv", None),
    int_field("batchSize", None, Some(1.0), None),
    int_field("dimensions", None, Some(1.0), None),
    int_field("timeoutMs", None, Some(1.0), None),
    int_field("maxRetries", None, Some(0.0), None),
    number_field("retryBaseDelayMs", None, Some(0.0), None),
    int_field("cacheMaxEntries", None, Some(0.0), None),
    number_field("cacheTtlMs", None, Some(0.0), None),
    bool_field("normalize", None),
    enum_field("truncate", TRUNCATE_MODES, None),
    string_field("azureDeployment", None),
    string_field("azureApiVersion", None),
];

pub const DAO_MEMORY_SCOPE_NESTED: NestedSpec = NestedSpec {
    name: "scope",
    required: false,
    fields: SCOPE_FIELDS,
};

pub const EMBEDDING_NESTED: NestedSpec = NestedSpec {
    name: "embedding",
    required: false,
    fields: EMBEDDING_FIELDS,
};

pub const REQUIRED_SCOPE_NESTED: NestedSpec = NestedSpec {
    name: "scope",
    required: true,
    fields: SCOPE_FIELDS,
};

const DEFAULT_HALF_LIFE_MS: f64 = 2_592_000_000.0;
const DEFAULT_FORGETTING_COMPRESS_AFTER_MS: f64 = 2_592_000_000.0;
const DEFAULT_WORKING_MEMORY_RETENTION_MS: f64 = 2_592_000_000.0;

/// `dao-memory` 顶层 101 个标量/枚举/数组字段；另加 `scope` 与 `embedding` 两个嵌套对象，
/// 合计 103 个顶层字段（与契约 §5.1 一致）。
pub const DAO_MEMORY_FIELDS: &[FieldSpec] = &[
    int_field("topK", Some(5), Some(1.0), None),
    number_field("halfLifeMs", Some(DEFAULT_HALF_LIFE_MS), Some(1.0), None),
    int_field("hotLimit", Some(128), Some(1.0), None),
    int_field("maxRecallItems", Some(5), Some(1.0), None),
    int_field("maxRecallBytes", Some(1024), Some(1.0), None),
    int_field("maxRecallPerTurn", Some(1), Some(0.0), None),
    int_field("maxExpandedBytes", Some(8192), Some(1.0), None),
    int_field("maxEvidenceHits", Some(3), Some(0.0), None),
    int_field("maxExpansionsPerStage", Some(3), Some(0.0), None),
    bool_field("coldEnabled", Some(true)),
    bool_field("coldRecallEnabled", Some(true)),
    int_field("coldRecallMaxItems", Some(3), Some(1.0), None),
    int_field("coldRecallMaxBytes", Some(512), Some(1.0), None),
    number_field("coldRecallMinScore", Some(0.35), Some(0.0), Some(1.0)),
    int_field("coldRecallPerTurn", Some(1), Some(0.0), None),
    bool_field("usageSignals", Some(true)),
    enum_field(
        "coldRecallTrigger",
        COLD_RECALL_TRIGGERS,
        Some("hot-empty-or-weak"),
    ),
    enum_field("relationExpansion", RELATION_EXPANSION_MODES, Some("off")),
    bool_field("enabled", Some(true)),
    bool_field("autoRecall", Some(true)),
    bool_field("wakeOnToolResults", Some(false)),
    enum_field("writeConfirmation", WRITE_CONFIRMATIONS, Some("auto")),
    bool_field("wakeSemantic", Some(false)),
    number_field("wakeSemanticGateRank", Some(0.25), Some(0.0), Some(1.0)),
    number_field(
        "wakeSemanticMinSimilarity",
        Some(0.3),
        Some(-1.0),
        Some(1.0),
    ),
    number_field(
        "wakeSemanticCrossScriptMinSimilarity",
        Some(0.6),
        Some(-1.0),
        Some(1.0),
    ),
    int_field("wakeSemanticRrfK", Some(60), Some(1.0), None),
    int_field("wakeSemanticTimeoutMs", Some(1500), Some(1.0), None),
    int_field("wakeSemanticMaxAliases", Some(32), Some(1.0), None),
    int_field("wakeSemanticCacheEntries", Some(256), Some(1.0), None),
    string_field("vectorIndexPath", Some("")),
    string_field("aliasVectorIndexPath", Some("")),
    int_field("aliasVectorCacheEntries", Some(20_000), Some(1.0), None),
    string_field("usageCounterPath", Some("")),
    number_field("usageWeight", Some(0.3), Some(0.0), Some(2.0)),
    string_field("queryInstruction", Some("")),
    bool_field("pointerEnabled", Some(true)),
    number_field("metabolismIntervalMs", Some(0.0), Some(0.0), None),
    bool_field("forgettingEnabled", Some(false)),
    number_field(
        "forgettingCompressAfterMs",
        Some(DEFAULT_FORGETTING_COMPRESS_AFTER_MS),
        Some(0.0),
        None,
    ),
    string_field("forgettingProposalPath", Some("")),
    bool_field("p2Enabled", Some(false)),
    bool_field("p2ExpansionTools", Some(true)),
    bool_field("p2Attention", Some(true)),
    bool_field("p2DreamEnabled", Some(true)),
    string_field("p2StatePath", Some("")),
    int_field("p2MaxMemories", Some(128), Some(1.0), None),
    number_field("p2RefreshIntervalMs", Some(60_000.0), Some(0.0), None),
    number_field("p2BackgroundIntervalMs", Some(300_000.0), Some(0.0), None),
    number_field("p2PprDamping", Some(0.85), Some(0.0), Some(1.0)),
    number_field("p2PprReverseWeight", Some(0.5), Some(0.0), Some(10.0)),
    number_field("p2SemanticWeight", Some(0.35), Some(0.0), Some(1.0)),
    number_field("p2CooccurrenceWeight", Some(0.15), Some(0.0), Some(1.0)),
    number_field("p2RecencyWeight", Some(0.2), Some(0.0), Some(1.0)),
    number_field("p2SourceTrustWeight", Some(0.15), Some(0.0), Some(1.0)),
    number_field("p2TaskRelevanceWeight", Some(0.15), Some(0.0), Some(1.0)),
    string_field("workingMemoryPath", Some("")),
    int_field("workingMemoryMaxEntries", Some(64), Some(1.0), None),
    int_field("workingMemoryMaxChars", Some(12_000), Some(1.0), None),
    int_field("workingMemoryEntryMaxChars", Some(1024), Some(1.0), None),
    int_field("workingMemoryMaxTimelineTasks", Some(64), Some(0.0), None),
    int_field("workingMemoryMaxTimelineReports", Some(8), Some(0.0), None),
    bool_field("workingMemoryInjectionEnabled", Some(true)),
    int_field("workingMemoryMaxInjectBytes", Some(768), Some(64.0), None),
    int_field(
        "workingMemoryMaxConsolidationCandidates",
        Some(0),
        Some(0.0),
        None,
    ),
    int_field("workingMemoryMaxFocusObjects", Some(8), Some(0.0), None),
    int_field("workingMemoryMax2cCandidates", Some(8), Some(0.0), None),
    number_field(
        "workingMemoryRetentionMs",
        Some(DEFAULT_WORKING_MEMORY_RETENTION_MS),
        Some(0.0),
        None,
    ),
    bool_field("autoWrite", Some(true)),
    number_field("workerIntervalMs", Some(30_000.0), Some(0.0), None),
    int_field("workerBatchSize", Some(8), Some(1.0), None),
    int_field("workerLeaseMs", Some(30_000), Some(1.0), None),
    bool_field("extractFromSession", Some(true)),
    number_field("suffixIdleMs", Some(30_000.0), Some(0.0), None),
    int_field("suffixMaxMessages", Some(20), Some(1.0), None),
    int_field("suffixMaxChars", Some(8000), Some(1.0), None),
    int_field("extractionTimeoutMs", Some(60_000), Some(1.0), None),
    int_field("knownFactsLimit", Some(8), Some(0.0), None),
    int_field("knownFactsMaxChars", Some(1200), Some(0.0), None),
    string_field("modelProvider", None),
    string_field("modelModel", None),
    string_field("extractionProvider", None),
    string_field("extractionModel", None),
    string_field("consolidationProvider", None),
    string_field("consolidationModel", None),
    bool_field("coldConsolidationEnabled", Some(true)),
    enum_field("coldSessionScope", COLD_SESSION_SCOPES, Some("current")),
    int_field("coldSessionLimit", Some(8), Some(1.0), None),
    enum_field(
        "coldConsolidationPolicy",
        COLD_CONSOLIDATION_POLICIES,
        Some("candidate"),
    ),
    number_field("coldConsolidationMinScore", Some(0.6), Some(0.0), Some(1.0)),
    int_field("coldConsolidationMaxCandidates", Some(3), Some(1.0), None),
    enum_field(
        "coldConsolidationDedupe",
        COLD_CONSOLIDATION_DEDUPES,
        Some("lexical"),
    ),
    number_field(
        "coldConsolidationDedupeThreshold",
        Some(0.8),
        Some(0.0),
        Some(1.0),
    ),
    number_field("candidateDedupeSimilarity", Some(0.9), Some(0.0), Some(1.0)),
    bool_field("candidateDedupeSemantic", Some(true)),
    number_field(
        "candidateDedupeSemanticThreshold",
        Some(0.92),
        Some(0.0),
        Some(1.0),
    ),
    enum_field("strategy", STRATEGIES, Some("balanced")),
    bool_field("toolsEnabled", Some(false)),
    enum_field("capabilityMode", CAPABILITY_MODES, Some("off")),
    enum_array_field(
        "capabilityDefaultActions",
        CAPABILITY_ACTIONS,
        CAPABILITY_DEFAULT_ACTIONS,
    ),
    enum_field("trace", TRACE_MODES, Some("off")),
];

pub const DAO_MEMORY_NESTED: &[NestedSpec] = &[DAO_MEMORY_SCOPE_NESTED, EMBEDDING_NESTED];

/// `dao-memory-mcp` 顶层字段（6 个标量；scope 必填、embedding 可选）。
///
/// `p2Enabled`/`p2ExpansionTools` 默认开启，使 MCP 暴露共享注册表完整的
/// 12 个工具；显式设 `p2Enabled: false` 可退回 7 个核心+轨迹工具。
pub const DAO_MEMORY_MCP_FIELDS: &[FieldSpec] = &[
    int_field("hotLimit", Some(128), Some(1.0), None),
    int_field("maxExpandedBytes", Some(8192), Some(1.0), None),
    string_field("vectorIndexPath", Some("")),
    string_field("queryInstruction", Some("")),
    bool_field("p2Enabled", Some(true)),
    bool_field("p2ExpansionTools", Some(true)),
];

pub const DAO_MEMORY_MCP_NESTED: &[NestedSpec] = &[REQUIRED_SCOPE_NESTED, EMBEDDING_NESTED];

/// `dao-memory-store` 9 个容量/重试字段。
pub const DAO_MEMORY_STORE_FIELDS: &[FieldSpec] = &[
    int_field("maxAttempts", Some(3), Some(1.0), None),
    int_field("baseBackoffMs", Some(1000), Some(0.0), None),
    int_field("maxRoots", Some(10_000), Some(1.0), None),
    int_field("maxRevisions", Some(50_000), Some(1.0), None),
    int_field("maxIngest", Some(10_000), Some(1.0), None),
    int_field("maxErasureRules", Some(10_000), Some(1.0), None),
    int_field("maxFacetSchemas", Some(1000), Some(1.0), None),
    int_field("maxAliases", Some(50_000), Some(1.0), None),
    int_field("maxAliasesPerFacet", Some(16), Some(1.0), None),
];

/// `dao-memory-cold` 6 个字段（`path` 必填）。
pub const DAO_MEMORY_COLD_FIELDS: &[FieldSpec] = &[
    required_string_field("path"),
    enum_field("openAt", COLD_OPEN_AT, Some("first-search")),
    int_field("maxDocs", Some(100_000), Some(1.0), None),
    int_field("reconcileBatch", Some(500), Some(1.0), None),
    int_field("queueLimit", Some(1000), Some(1.0), None),
    enum_field("relationExpansion", RELATION_EXPANSION_MODES, Some("off")),
];

/// `dao-substrate` 7 个字段。
pub const DAO_SUBSTRATE_FIELDS: &[FieldSpec] = &[
    enum_field("mode", SUBSTRATE_MODES, Some("host")),
    int_field("maxActivated", Some(8), Some(1.0), None),
    int_field("maxOmitted", Some(8), Some(0.0), None),
    int_field("maxCategoryRoots", Some(8), Some(1.0), None),
    int_field("maxFrameBytes", Some(1024), Some(1.0), None),
    string_field("statePath", Some("")),
    int_field("stateMaxOpenLoops", Some(16), Some(0.0), None),
];

/// `client-ui-dao-memory` 4 个配置字段（正整数校验在加载时执行）。
pub const CLIENT_UI_DAO_MEMORY_FIELDS: &[FieldSpec] = &[
    int_field("maxCandidates", Some(20), Some(1.0), None),
    int_field("maxMemories", Some(500), Some(1.0), None),
    int_field("maxBackfillFacets", Some(20), Some(1.0), None),
    int_field("reviewAlertThreshold", Some(5), Some(1.0), None),
];

/// `dao-tier-b-preview` 无配置字段：任何键都会被拒绝。
pub const DAO_TIER_B_PREVIEW_FIELDS: &[FieldSpec] = &[];

/// 已知可配置插件（规范名）。`dao-memory-ui` 作为 `client-ui-dao-memory` 的挂载别名在文档层归一。
pub const KNOWN_PLUGINS: &[&str] = &[
    "dao-memory",
    "dao-memory-store",
    "dao-memory-cold",
    "dao-substrate",
    "client-ui-dao-memory",
    "dao-memory-mcp",
    "dao-tier-b-preview",
];

pub fn plugin_fields(plugin: &str) -> Option<(&'static [FieldSpec], &'static [NestedSpec])> {
    match plugin {
        "dao-memory" => Some((DAO_MEMORY_FIELDS, DAO_MEMORY_NESTED)),
        "dao-memory-store" => Some((DAO_MEMORY_STORE_FIELDS, &[])),
        "dao-memory-cold" => Some((DAO_MEMORY_COLD_FIELDS, &[])),
        "dao-substrate" => Some((DAO_SUBSTRATE_FIELDS, &[])),
        "client-ui-dao-memory" => Some((CLIENT_UI_DAO_MEMORY_FIELDS, &[])),
        "dao-memory-mcp" => Some((DAO_MEMORY_MCP_FIELDS, DAO_MEMORY_MCP_NESTED)),
        "dao-tier-b-preview" => Some((DAO_TIER_B_PREVIEW_FIELDS, &[])),
        _ => None,
    }
}
