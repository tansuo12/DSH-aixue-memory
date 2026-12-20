// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! `dao-memory` — DSH-DAO 记忆核心（T-I14）。
//!
//! 本 crate 对照交接包 `dao-memory` 参照本体实现记忆核心的纯逻辑与接缝：
//! - 唤醒与召回：分词、打分、别名去重与退化门槛、有界召回块与冷召回块、
//!   P0–P4 上下文装配（`assemble_context`）、展开次数上限、热路径只读不写盘；
//! - 别名与去重：候选别名规范化与 64/256 上限、别名行去重键与写入、
//!   候选去重键与近似判重；别名向量缓存仅保留接口与调用点（由 T-I23 实现）；
//! - 工作记忆与摘要：每 Session 文档条目录入/读取/淘汰、`summaries/` 摘要
//!   生成与读取、容量上限与保留期淘汰语义；
//! - 工具侧预留：12 个模型工具（7 核心 + 5 P2 展开）的参数与语义契约骨架，
//!   明确由 T-I24 实现工具注册，本卡不注册；
//! - 接缝：账本读写走 `dao_core::ledger`（T-I11/T-I22）、冷检索走
//!   `dao_core::cold`（T-I12）、配置读取走 `dao_config`（T-I16）。
//!
//! 设计说明与已知差异见 `docs/rust-rewrite/memory-core.md`。
#![forbid(unsafe_code)]

pub mod alias;
pub mod assembly;
pub mod alias_vector_index;
pub mod capability;
pub mod cold_block;
pub mod config;
pub mod context;
pub mod dedupe;
pub mod embedding;
#[cfg(feature = "embedding")]
pub mod embedding_http;
pub mod error;
pub mod forgetting_proposals;
pub mod idgen;
pub mod mcp;
pub mod object_vector;
pub mod p2_adapters;
pub mod p2_runtime;
pub mod p2_surface;
pub mod p2_terminal;
pub mod p2_tools;
pub mod recall;
pub mod seams;
pub mod service;
pub mod source;
pub mod telemetry;
pub mod tool_handlers;
pub mod tool_registry;
pub mod tools;
pub mod trace;
pub mod types;
pub mod vector_index;
pub mod visibility;
pub mod wake_event;
pub mod wake_scoring;
pub mod wake_semantic;
pub mod working_memory;
pub mod working_memory_consolidation;

pub use alias::{
    ALIAS_BACKFILL_REASON, ALIAS_BACKFILL_SYSTEM, AliasBackfillInput, AliasBackfillOutcome,
    AliasBackfillStore, AliasProposal, AliasVectorCache, AliasWriteStore, CandidateAliasContext,
    MAX_ALIAS_LABEL_CHARS, MAX_ALIAS_ROWS_PER_CANDIDATE, MAX_ALIAS_TEXT_CHARS,
    NoopAliasVectorCache, alias_label_of, backfill_facet_aliases, cache_alias_vector,
    candidate_alias_rows, parse_alias_proposal, remove_alias_vector_on_retire,
    valid_backfill_langs, validate_alias_surface_text, write_candidate_aliases,
};
pub use alias_vector_index::{
    ALIAS_VECTOR_INDEX_VERSION, DEFAULT_ALIAS_VECTOR_CAPACITY, AliasVectorEntry, AliasVectorIndex,
    ScopedAliasVectorCache,
};
pub use cold_block::{
    COLD_HEADER, ColdBlockHit, ColdMemoryHit, ColdSessionHit, MAX_COLD_BYTES, MAX_COLD_ITEMS,
    cold_needed, dedupe_cold_hits, render_cold_block,
};
pub use embedding::{
    CancelToken, CredentialMap, CredentialResolver, EmbeddingCacheStats, EmbeddingClient,
    EmbeddingClientOptions, EmbeddingEnv, EmbeddingError, EmbeddingErrorCode, EmbeddingHttpRequest,
    EmbeddingHttpResponse, EmbeddingProbe, EmbeddingProvider, EmbeddingResult, EmbeddingTransport,
    EmbeddingTransportError, EmbeddingTransportErrorKind, EmbeddingTruncate, HttpMethod,
    ResolvedEmbeddingConfig, SecretReference, credential_map, embedding_env_new,
    resolve_embedding_config, safe_embedding_base_url, truncate_as_str, validate_embedding,
};
pub use config::{
    CapabilityAction, ColdConsolidationDedupe, ColdConsolidationPolicy, ColdRecallTrigger,
    MemoryCoreConfig, RelationExpansion, TraceMode, WriteConfirmation,
};
pub use context::{
    CONTEXT_ZONE_BUDGETS, ContextAssemblyRequest, ContextAssemblyResult, ContextAssemblySection,
    ContextBudgets, ContextZoneId, ContextZones, DAO_POINTER_ORDER, DAO_POINTER_TEXT,
    DAO_STABLE_CONTEXT_TEXT, DAO_TOOL_CONTRACT_TEXT, DAO_P2_TOOL_CONTRACT_TEXT,
    HandoffCapabilityCheck, HandoffPayload, P3_CONTEXT_BUDGET_TOKENS, STABLE_CONTEXT_ZONES,
    StableContextOptions, VOLATILE_CONTEXT_ZONES, assemble_context, check_handoff_capabilities,
    estimate_context_tokens, render_handoff_payload, stable_context_text,
};
pub use dedupe::{
    DuplicateCluster, DuplicateClusterMember, DuplicateClusterOptions, DuplicateFact,
    candidate_key, candidate_text, candidate_tokens, duplicate, find_duplicate_clusters,
    similarity,
};
pub use error::{MemoryError, MemoryErrorCode, MemoryResult, ViolationSummary};
pub use forgetting_proposals::{
    FileForgettingProposalStore, ForgettingConfirmationOutcome, ForgettingLedger,
    ForgettingProposal, ForgettingProposalAction, ForgettingProposalAdmin,
    ForgettingProposalRequest, ForgettingProposalStore, PersistedForgettingProposal,
    create_file_forgetting_proposal_store, proposal_to_json,
};
pub use object_vector::{
    ObjectFacetVector, ObjectMeasureObservation, ObjectMeasureTrack, ObjectMemoryView,
    ObjectScoreDistribution, ObjectScoreObservation, ObjectScoreTrack, ObjectVectorStore,
    ObjectVectorView, read_object_vector, working_memory_focus_from_vector,
};
pub use p2_runtime::{
    FileP2StateStore, P2ActiveMemory, P2CognitionState, P2MemoryStore, P2Runtime, P2RuntimeOptions,
    P2StateSnapshot, P2StateStore, P2Status, RuntimeDreamInput, create_empty_p2_state,
    create_file_p2_state_store, create_p2_runtime, p2_state_to_json, read_snapshot,
};
pub use p2_surface::P2Gate;
pub use p2_terminal::{
    DEFAULT_FIVE_FACTOR_WEIGHTS, DreamDecision, DreamProposal, DreamProposalInput, DreamSandbox,
    DreamStatus, ExperienceFeedback, ExperienceFeedbackKind, ExpansionToolSpec, FiveFactorInput,
    FiveFactorWeights, GravityResult, MeasureKvRow, P2RunOutcome, P2Task, P2TaskFailure, P2TaskKind,
    P2_BACKGROUND_TASKS, P2_EXPANSION_TOOLS, PprEdge, PprGraph, PprOptions, RecallMode,
    ScoreChangeReason, ScoreDistributionRow, ScoreHistoryRow, TwoCTables, ContextExpansion,
    ContextNodeKind, ContextTreeNode, ContextTreeRecord, CognitionDecisionStep, CognitionProfile,
    SemanticTreeInput, SemanticTreeNode, append_score_history, build_context_tree,
    build_semantic_tree, compute_five_factor_gravity, compute_usage_ppr, context_node_to_json,
    create_dream_sandbox, decide_dream, expand_context_node, navigate_semantic_tree,
    preemptable_task, project_cognition_profile, propose_dream, recallable_dreams, recency_factor,
    recompute_score_distribution, run_p2_tasks, semantic_node_to_json, should_apply_feedback,
    two_c_measure_key, two_c_score_key, upsert_measure_kv,
};
pub use p2_tools::{bound_text as p2_bound_text, description_of as p2_description_of, expand_p2_node};
pub use recall::{
    MAX_RECALL_BYTES, RECALL_HEADER, RECALL_RULES_VERSION, RECALL_WARNING, RecallValidation,
    RecallZone, classify_recall_kind, recall_label_len, render_recall_block, safe_label,
    validate_recall_block,
};
pub use seams::{
    LedgerSource, cold_hits_to_block_hits, search_cold, search_cold_block,
};
pub use vector_index::{
    LEGACY_VECTOR_INDEX_VERSION, VECTOR_INDEX_VERSION, VectorEntry, VectorIndex, VectorIndexHit,
    cosine_similarity, scope_key,
};
pub use wake_semantic::{
    ChannelHit, DurableAliasVectors, FusedHit, Script, SemanticChannel, SemanticEmbedder,
    SemanticSurface, SemanticWakeOptions, SharedWakeTelemetry, fuse_rankings, normalize_input,
    script_of, semantic_ranking, shared_telemetry,
};
pub use service::{
    DaoMemorySource, MemoryService, NoopMemorySource, RecallGate, RecallOutcome, default_memory_config,
    recall_with_gate,
};
pub use source::{
    KnowerBrief, Message, MessageContent, MessageSource, SessionSource, SessionSourceOptions,
    SourceAlias, SourceEntry, SourceRevision, SourceStore, WakeText, create_session_source,
    is_use_allowed, latest_user_text, latest_wake_text, preview_of_value, project_candidates,
};
pub use telemetry::{WakeHitSource, WakeTelemetry, WakeTelemetrySnapshot};
pub use capability::{
    CapabilityDenial, CapabilityDeniedInfo, MEMORY_CAPABILITY_ACTIONS, MemoryCapabilityAction,
    MemoryCapabilityGrant, MemoryCapabilityRegistry, MemoryToolGuard, capability_action_for_tool,
    capability_denied_error, create_memory_tool_guard,
};
pub use tool_handlers::{
    COLD_DISABLED_LINE, COLD_INDEX_DISABLED, ColdAcrossHit, ColdEventHit, ColdEventPage,
    ColdIndexSearch, ColdSearch, ColdSessionSummary, DEFAULT_EXTRACTOR_VERSION, EpisodeEvent,
    EpisodeRef, EvidenceFailure, EvidenceSession, EvidenceSource, EvidenceWindow,
    MAX_EVIDENCE_CHARS, MAX_REFS_CHARS, MemoryHandle, MemoryToolHandlers, NO_ACTIVE_OBJECT_MEMORY,
    NO_MATCHING_MEMORY, NO_REGISTERED_FACETS, SESSION_QUERY_SEARCH_DISABLED, SessionPointer,
    StoreRead, StoreRefusal, ToolEnqueueCommand, ToolHandlerConfig, ToolHotFilter,
    ToolMemory, ToolObjectMemory, ToolStore, ToolVectorIndex, excerpt_of, format_value,
    parse_episode_ref, parse_memory_handle, parse_session_pointer,
};
pub use tool_registry::{
    CORE_TOOL_COUNT, MemoryToolRegistry, P2_TOOL_COUNT, RegisteredTool, TOTAL_TOOL_COUNT,
    ToolDependencies, ToolResult,
};
pub use tools::{
    ExpansionBudget, HANDLER_STATUS, MEMORY_TOOL_DESCRIPTION, TEXT_OUTPUT_SCHEMA,
    TOOL_IMPLEMENTATION_OWNER, ToolCapability, ToolContract, ToolParameter, ToolSession, ToolSpec,
    all_twelve_tool_specs, core_tool_specs, expansion_limit_message, p2_expansion_tool_specs,
    registration_deferred_to_t24, render_text_output, tool_capability, tool_contracts,
    trace_tool_spec,
};
pub use trace::{
    EMPTY_TRACE_TEXT, SUBSTRATE_FRAME_RECORD, SUBSTRATE_FRAME_VERSION, TRACE_RECORD, TRACE_VERSION,
    ToolSessionEvent, ToolTraceSource, TraceEntry, read_trace_entries, render_substrate_frame,
    render_trace, render_trace_entries,
};
pub use types::{
    AliasSide, AwakenedItem, CandidateAlias, CandidateAuthority, CandidateFacet, ColdRecallSignal,
    ColdRecallSignalHit, ObjectId, RawSignal, RecallSignal, RecallSignalCandidate, RecallSignals,
    StepContext, UsageBoost, UsageCounts, WakeEvent, WakeSignals, WakeTrigger, WakeWeights,
};
pub use visibility::{
    VisibilityFacetSchema, VisibilityProjector, VisibilityRevision, VisibilitySchemaLookup,
    create_visibility_projector, is_default_visible_revision, latest_facet_schemas,
    visibility_suffix,
};
pub use wake_event::{is_han_char, terms_from_text, wake_event};
pub use wake_scoring::{
    AliasWeights, DEFAULT_ALIAS_WEIGHTS, DEFAULT_HALF_LIFE_MS, MIN_RECENCY,
    USAGE_BOOST_HALF_COUNT, alias_facet_counts, awakened_item, combine_signals, recency_score,
    score_candidate, term_overlap, wake,
};
pub use working_memory::{
    DEFAULT_WORKING_MEMORY_VERSION, WORKING_MEMORY_VERSION, WorkingMemoryAuthority,
    WorkingMemoryBudget, WorkingMemoryDocument, WorkingMemoryEntry, WorkingMemoryEntryKind,
    WorkingMemoryError, WorkingMemoryErrorKind, WorkingMemoryFocus, WorkingMemoryManager,
    WorkingMemoryMessage, WorkingMemoryObservation, WorkingMemoryOptions, WorkingMemoryRecovery,
    WorkingMemorySession, WorkingMemorySessionEvent, WorkingMemorySource, WorkingMemorySourceKind,
    WorkingMemoryStatus, WorkingMemorySummaryMetadata, WorkingMemorySweep, WorkingMemoryTimeline,
    WorkingMemoryTimelineReport, WorkingMemoryTimelineSummary, WorkingMemoryTimelineTask,
    WorkingMemoryTimelineTree, create_working_memory_document, parse_working_memory_document,
    read_summary_metadata, read_working_memory, render_working_memory,
    timeline_snapshot_from_projection, timeline_snapshot_from_projection_snapshot,
    working_memory_file_path, working_memory_id, working_memory_summary_file_path,
    write_working_memory,
};
pub use working_memory_consolidation::{
    DaoWorkingMemoryService, EnqueueCommand, ObjectRevisionEntry, WorkingMemoryCandidateStore,
    WorkingMemoryConsolidation, WorkingMemoryConsolidationCandidate,
    WorkingMemoryConsolidationResult, WorkingMemoryConsolidationStore, WorkingMemoryService,
    WorkingMemoryServiceOptions, WorkingMemorySummary, build_working_memory_summary,
    create_working_memory_service, parse_working_memory_summary, read_working_memory_summary,
    write_summary,
};

/// 当前 crate 名称（骨架/治理自检用）。
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");
