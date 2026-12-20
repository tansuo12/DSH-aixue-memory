// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 记忆工具处理器（核心 7 个 + P2 展开 5 个的语义执行面）。
//!
//! 语义对照 `dao-memory/src/tool-handlers.ts`、`p2-tools.ts` 与 `trace.ts`：
//! - `search/get/object/facets/remember/forget/trace` 绑定宿主 scope 与账本接缝；
//!   热路径只读，`remember` 只入队候选，`forget` 只撤回本会话未确认候选；
//! - 冷会话检索、冷索引检索、证据读取、语义重排与向量索引全部通过接缝注入，
//!   默认无后端时保持显式禁用/降级语义，不发起网络 I/O；
//! - P2 展开工具经 `P2Gate` 执行；`p2Enabled=false` 时不创建运行时、不触碰状态
//!   文件，调用返回 `MEMORY_DISABLED`；
//! - 所有工具文本输出保持 `[{ type: "text", text }]` 渲染契约。

use std::collections::{HashMap, HashSet};

use dao_core::cold::{
    ColdDocType, ColdEvidence, ColdHit, ColdRootStatus, ColdScope, ColdSearchRequest,
    ColdSearchResult, ColdService, episode_content_hash, js_number_to_string, js_trim, utf16_len,
    utf16_prefix,
};
use dao_core::ledger::{
    FacetSchemaRecord, IngestCandidate, Ledger, LedgerError, MemoryStatus, RecordKind,
    RevisionRecord, RootRecord, Scope, UsePurpose, is_alias_language_tag,
};
use serde_json::Value;

use crate::alias::alias_label_of;
use crate::config::MemoryCoreConfig;
use crate::error::{MemoryError, MemoryResult};
use crate::p2_surface::P2Gate;
use crate::tools::{ExpansionBudget, ToolSession, expansion_limit_message};
use crate::trace::{
    ToolTraceSource, read_trace_entries, render_trace_entries,
};
use crate::vector_index::{VectorIndex, VectorIndexHit, cosine_similarity};
use crate::visibility::{
    VisibilityFacetSchema, VisibilityRevision, VisibilitySchemaLookup,
    is_default_visible_revision, latest_facet_schemas, visibility_suffix,
};
use crate::wake_semantic::SemanticEmbedder;

/// 候选入队使用的固定抽取器版本。
pub const DEFAULT_EXTRACTOR_VERSION: &str = "dao-memory-v1";
/// 冷搜索不可用时的固定行。
pub const COLD_DISABLED_LINE: &str =
    "MEMORY_COLD_SEARCH_DISABLED: cold search is not enabled in this profile";
/// 一条来源引用列表最多展示的字符数。
pub const MAX_REFS_CHARS: usize = 200;
/// 证据摘要的固定字符上限。
pub const MAX_EVIDENCE_CHARS: usize = 240;
/// 空搜索结果文本。
pub const NO_MATCHING_MEMORY: &str = "no matching memory";
/// 空对象读取文本。
pub const NO_ACTIVE_OBJECT_MEMORY: &str = "no active memory for this object";
/// 空 facet 注册表文本。
pub const NO_REGISTERED_FACETS: &str = "no registered facets";
/// 会话级搜索被禁用时的错误码（宿主 session-query 后端）。
pub const SESSION_QUERY_SEARCH_DISABLED: &str = "SESSION_QUERY_SEARCH_DISABLED";
/// 冷索引服务被禁用时的错误码。
pub const COLD_INDEX_DISABLED: &str = "MEMORY_COLD_DISABLED";

const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// 工具处理器运行时配置（由 `MemoryCoreConfig` 映射而来）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolHandlerConfig {
    pub scope: Scope,
    pub hot_limit: i64,
    pub extractor_version: String,
    pub max_expanded_bytes: usize,
    pub max_evidence_hits: usize,
    pub max_expansions_per_stage: i64,
    pub query_instruction: Option<String>,
}

impl ToolHandlerConfig {
    /// 从已解析的记忆核心配置映射工具处理器配置；缺 scope 时拒绝。
    pub fn from_memory_config(config: &MemoryCoreConfig) -> MemoryResult<Self> {
        let scope = config.scope.clone().ok_or_else(|| {
            MemoryError::input_invalid("dao-memory config requires scope when toolsEnabled is true")
        })?;
        Ok(Self {
            scope,
            hot_limit: config.top_k.max(1),
            extractor_version: DEFAULT_EXTRACTOR_VERSION.to_owned(),
            max_expanded_bytes: config.max_expanded_bytes.max(1),
            max_evidence_hits: config.max_evidence_hits,
            max_expansions_per_stage: config.max_expansions_per_stage,
            query_instruction: if config.query_instruction.trim().is_empty() {
                None
            } else {
                Some(config.query_instruction.clone())
            },
        })
    }
}

/// 一条已读取的记忆根与当前/指定修订。
#[derive(Debug, Clone, PartialEq)]
pub struct ToolMemory {
    pub root: RootRecord,
    pub revision: RevisionRecord,
}

/// 对象读取选中的一条记忆及同 facet 冲突标记。
#[derive(Debug, Clone, PartialEq)]
pub struct ToolObjectMemory {
    pub root: RootRecord,
    pub revision: RevisionRecord,
    pub conflict: bool,
}

/// 热查询过滤条件（仅包含调用方给出的字段）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolHotFilter {
    pub facet_prefix: Option<String>,
    pub observed_after: Option<i64>,
    pub observed_before: Option<i64>,
    pub space: Option<String>,
}

/// 一次存储拒绝：稳定码 + 可选的治理拒绝码列表。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreRefusal {
    pub code: String,
    pub violations: Vec<String>,
}

impl StoreRefusal {
    pub fn new(code: impl Into<String>, violations: Vec<String>) -> Self {
        Self {
            code: code.into(),
            violations,
        }
    }

    pub fn code_only(code: impl Into<String>) -> Self {
        Self::new(code, Vec::new())
    }
}

/// 存储读取结果。
pub type StoreRead<T> = Result<T, StoreRefusal>;

/// 候选入队命令。
#[derive(Debug, Clone, PartialEq)]
pub struct ToolEnqueueCommand {
    pub scope: Scope,
    pub source_ref: String,
    pub extractor_version: String,
    pub change_reason: String,
    pub candidate: Option<IngestCandidate>,
}

/// 工具所需的最小存储接缝（由账本或测试替身实现）。
pub trait ToolStore {
    fn read(&self, scope: &Scope, memory_id: &str) -> StoreRead<ToolMemory>;
    fn read_history(&self, scope: &Scope, memory_id: &str) -> StoreRead<Vec<RevisionRecord>>;
    fn query_hot(
        &self,
        scope: &Scope,
        subject_id: Option<&str>,
        limit: i64,
        filter: Option<&ToolHotFilter>,
    ) -> StoreRead<Vec<ToolMemory>>;
    fn read_object(
        &self,
        scope: &Scope,
        subject_id: &str,
        as_of: Option<i64>,
    ) -> StoreRead<Vec<ToolObjectMemory>>;
    fn enqueue(&mut self, command: &ToolEnqueueCommand) -> StoreRead<String>;
    fn list_facet_schemas(
        &self,
        scope: &Scope,
        object_type: &str,
    ) -> StoreRead<Vec<FacetSchemaRecord>>;
}

fn ledger_refusal(error: &LedgerError) -> StoreRefusal {
    StoreRefusal::new(
        error.code().as_str(),
        error
            .violations()
            .iter()
            .map(|violation| violation.as_str().to_owned())
            .collect(),
    )
}

fn is_live_record(record: &RevisionRecord, at: i64) -> bool {
    let start = record.valid_from.unwrap_or(record.observed_at);
    if start > at {
        return false;
    }
    if record.valid_to.is_some_and(|valid_to| valid_to <= at) {
        return false;
    }
    if record.expires_at.is_some_and(|expires_at| expires_at <= at) {
        return false;
    }
    true
}

fn revision_at(
    ledger: &Ledger,
    head_revision_id: &str,
    subject_id: &str,
    at: i64,
) -> StoreRead<Option<RevisionRecord>> {
    let mut cursor = Some(head_revision_id.to_owned());
    let mut seen: HashSet<String> = HashSet::new();
    while let Some(revision_id) = cursor {
        if !seen.insert(revision_id.clone()) {
            return Ok(None);
        }
        let record = ledger
            .get_revision(&revision_id)
            .map_err(|error| ledger_refusal(&error))?;
        let Some(record) = record else {
            return Ok(None);
        };
        if record.subject_id == subject_id && is_live_record(&record, at) {
            return Ok(Some(record));
        }
        cursor = record
            .supersedes_revision_id
            .filter(|previous| !previous.is_empty());
    }
    Ok(None)
}

impl ToolStore for Ledger {
    fn read(&self, scope: &Scope, memory_id: &str) -> StoreRead<ToolMemory> {
        let (root, revision) = self
            .read_memory(scope, memory_id)
            .map_err(|error| ledger_refusal(&error))?;
        Ok(ToolMemory { root, revision })
    }

    fn read_history(&self, scope: &Scope, memory_id: &str) -> StoreRead<Vec<RevisionRecord>> {
        self.read_history(scope, memory_id)
            .map_err(|error| ledger_refusal(&error))
    }

    fn query_hot(
        &self,
        scope: &Scope,
        subject_id: Option<&str>,
        limit: i64,
        filter: Option<&ToolHotFilter>,
    ) -> StoreRead<Vec<ToolMemory>> {
        if limit <= 0 {
            return Ok(Vec::new());
        }
        let now = system_now_ms();
        let roots = self
            .list_roots_in_scope(scope)
            .map_err(|error| ledger_refusal(&error))?;
        let mut out = Vec::new();
        for root in roots {
            if root.status != MemoryStatus::Active {
                continue;
            }
            if self
                .check_erasure(scope, &root.memory_id)
                .map_err(|error| ledger_refusal(&error))?
                .is_some()
            {
                continue;
            }
            let Ok((root, revision)) = self.read_memory(scope, &root.memory_id) else {
                continue;
            };
            if subject_id.is_some_and(|subject| revision.subject_id != subject) {
                continue;
            }
            if let Some(filter) = filter {
                if let Some(prefix) = filter.facet_prefix.as_deref()
                    && revision.facet_id != prefix
                    && !revision.facet_id.starts_with(&format!("{prefix}."))
                {
                    continue;
                }
                if let Some(space) = filter.space.as_deref()
                    && revision.space.as_deref() != Some(space)
                {
                    continue;
                }
                if let Some(after) = filter.observed_after
                    && revision.observed_at < after
                {
                    continue;
                }
                if let Some(before) = filter.observed_before
                    && revision.observed_at > before
                {
                    continue;
                }
            }
            if !is_live_record(&revision, now) {
                continue;
            }
            out.push(ToolMemory { root, revision });
            if out.len() >= limit as usize {
                break;
            }
        }
        Ok(out)
    }

    fn read_object(
        &self,
        scope: &Scope,
        subject_id: &str,
        as_of: Option<i64>,
    ) -> StoreRead<Vec<ToolObjectMemory>> {
        let at = as_of.unwrap_or_else(system_now_ms);
        let roots = self
            .list_roots_in_scope(scope)
            .map_err(|error| ledger_refusal(&error))?;
        let mut selected = Vec::new();
        for root in roots {
            if root.status != MemoryStatus::Active {
                continue;
            }
            if self
                .check_erasure(scope, &root.memory_id)
                .map_err(|error| ledger_refusal(&error))?
                .is_some()
            {
                continue;
            }
            let Some(revision) = revision_at(self, &root.head_revision_id, subject_id, at)? else {
                continue;
            };
            selected.push((root, revision));
        }
        let mut seen = HashSet::new();
        let mut duplicated = HashSet::new();
        for (_, revision) in &selected {
            if !seen.insert(revision.facet_id.clone()) {
                duplicated.insert(revision.facet_id.clone());
            }
        }
        Ok(selected
            .into_iter()
            .map(|(root, revision)| ToolObjectMemory {
                conflict: duplicated.contains(&revision.facet_id),
                root,
                revision,
            })
            .collect())
    }

    fn enqueue(&mut self, command: &ToolEnqueueCommand) -> StoreRead<String> {
        Ledger::enqueue(
            self,
            &command.scope,
            &command.source_ref,
            &command.extractor_version,
            &command.change_reason,
            command.candidate.as_ref(),
        )
        .map_err(|error| ledger_refusal(&error))
    }

    fn list_facet_schemas(
        &self,
        scope: &Scope,
        object_type: &str,
    ) -> StoreRead<Vec<FacetSchemaRecord>> {
        let roots = self
            .list_roots_in_scope(scope)
            .map_err(|error| ledger_refusal(&error))?;
        let mut facet_ids: Vec<String> = Vec::new();
        for root in roots {
            if root.status != MemoryStatus::Active {
                continue;
            }
            if self
                .check_erasure(scope, &root.memory_id)
                .map_err(|error| ledger_refusal(&error))?
                .is_some()
            {
                continue;
            }
            let Ok((_root, revision)) = self.read_memory(scope, &root.memory_id) else {
                continue;
            };
            if revision.object_type.as_deref() == Some(object_type)
                && !facet_ids.contains(&revision.facet_id)
            {
                facet_ids.push(revision.facet_id.clone());
            }
        }
        let mut schemas = Vec::new();
        for facet_id in facet_ids {
            let records = Ledger::list_facet_schemas(self, object_type, &facet_id)
                .map_err(|error| ledger_refusal(&error))?;
            schemas.extend(records);
        }
        Ok(schemas)
    }
}

/// 一次会话级冷检索的事件命中。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColdEventHit {
    pub seq: i64,
    pub snippet: String,
}

/// 会话级冷检索的一页结果。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ColdEventPage {
    pub items: Vec<ColdEventHit>,
}

/// 跨会话摘要命中（携带懒加载 Session 指针）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColdSessionSummary {
    pub session_id: String,
    pub seq: Option<i64>,
    pub title: Option<String>,
    pub snippet: String,
}

/// 跨会话事件命中。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColdAcrossHit {
    pub session_id: String,
    pub seq: i64,
    pub snippet: String,
}

/// 宿主会话查询后端接缝（失败携带稳定子码字符串）。
pub trait ColdSearch {
    fn search_events(
        &mut self,
        session_id: &str,
        query: &str,
    ) -> Result<ColdEventPage, String>;
    fn search_session_summaries(
        &mut self,
        _query: &str,
        _limit: i64,
        _current_session_id: &str,
    ) -> Option<Result<Vec<ColdSessionSummary>, String>> {
        None
    }
    fn search_across_sessions(
        &mut self,
        _query: &str,
        _limit: i64,
        _current_session_id: &str,
    ) -> Option<Result<Vec<ColdAcrossHit>, String>> {
        None
    }
}

/// 冷索引检索接缝；实现返回 T-I12 稳定子码字符串（如 `MEMORY_COLD_DISABLED`）。
pub trait ColdIndexSearch {
    fn search(&mut self, request: &ColdSearchRequest) -> Result<ColdSearchResult, String>;
}

impl ColdIndexSearch for ColdService {
    fn search(&mut self, request: &ColdSearchRequest) -> Result<ColdSearchResult, String> {
        ColdService::search(self, request).map_err(|error| error.code_str().to_owned())
    }
}

/// 会话事件快照（证据面最小投影）。
#[derive(Debug, Clone, PartialEq)]
pub struct EpisodeEvent {
    pub session_id: String,
    pub seq: i64,
    pub event_type: String,
    pub time: i64,
    pub data: Option<Value>,
}

/// 一次事件读取的窗口。
#[derive(Debug, Clone, PartialEq)]
pub struct EvidenceWindow {
    pub target: EpisodeEvent,
}

/// 一次会话日志读取。
#[derive(Debug, Clone, PartialEq)]
pub struct EvidenceSession {
    pub events: Vec<EpisodeEvent>,
}

/// 证据读取失败（携带稳定子码；空串映射为 unknown error）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceFailure {
    pub code: String,
}

impl EvidenceFailure {
    pub fn new(code: impl Into<String>) -> Self {
        Self { code: code.into() }
    }

    pub fn code(&self) -> &str {
        &self.code
    }
}

/// 会话事件证据接缝。
pub trait EvidenceSource {
    fn read_event(
        &self,
        session_id: &str,
        seq: i64,
    ) -> Result<EvidenceWindow, EvidenceFailure>;
    fn read_session(&self, session_id: &str) -> Result<EvidenceSession, EvidenceFailure>;
}

/// 向量索引接缝（T-I23 `VectorIndex` 已提供实现）。
pub trait ToolVectorIndex {
    fn get(&self, scope: &Scope, revision_id: &str) -> Option<Vec<f64>>;
    fn put(
        &mut self,
        scope: &Scope,
        memory_id: &str,
        revision_id: &str,
        vector: &[f64],
    ) -> bool;
    fn search(&self, scope: &Scope, query: &[f64], limit: i64) -> Vec<VectorIndexHit>;
}

impl ToolVectorIndex for VectorIndex {
    fn get(&self, scope: &Scope, revision_id: &str) -> Option<Vec<f64>> {
        VectorIndex::get(self, scope, revision_id).map(<[f64]>::to_vec)
    }

    fn put(
        &mut self,
        scope: &Scope,
        memory_id: &str,
        revision_id: &str,
        vector: &[f64],
    ) -> bool {
        VectorIndex::put(self, scope, memory_id, revision_id, vector)
    }

    fn search(&self, scope: &Scope, query: &[f64], limit: i64) -> Vec<VectorIndexHit> {
        VectorIndex::search(self, scope, query, limit)
    }
}

/// 解析后的记忆句柄（`memoryId` 或 `memoryId@revisionId`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryHandle {
    pub memory_id: String,
    pub revision_id: Option<String>,
}

/// 解析后的 Session 懒加载指针。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionPointer {
    pub session_id: String,
    pub seq: Option<i64>,
}

/// 解析后的 episode 引用。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpisodeRef {
    pub session_id: String,
    pub seq: i64,
}

/// 在最后一个 `@` 处拆分记忆句柄；首尾缺省时保持整体。
pub fn parse_memory_handle(handle: &str) -> MemoryHandle {
    let Some(at) = handle.rfind('@') else {
        return MemoryHandle {
            memory_id: handle.to_owned(),
            revision_id: None,
        };
    };
    if at == 0 || at + 1 == handle.len() {
        return MemoryHandle {
            memory_id: handle.to_owned(),
            revision_id: None,
        };
    }
    MemoryHandle {
        memory_id: handle[..at].to_owned(),
        revision_id: Some(handle[at + 1..].to_owned()),
    }
}

fn js_safe_non_negative_integer(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Some(0);
    }
    let value: f64 = trimmed.parse().ok()?;
    if !value.is_finite() || value.fract() != 0.0 {
        return None;
    }
    if value < 0.0 || value > MAX_SAFE_INTEGER as f64 {
        return None;
    }
    Some(value as i64)
}

/// 解析 `session:<id>` 或 `session:<id>#<seq>` 指针。
pub fn parse_session_pointer(handle: &str) -> Option<SessionPointer> {
    let body = handle.strip_prefix("session:")?;
    match body.find('#') {
        None => {
            if body.is_empty() {
                None
            } else {
                Some(SessionPointer {
                    session_id: body.to_owned(),
                    seq: None,
                })
            }
        }
        Some(hash) => {
            let session_id = &body[..hash];
            if session_id.is_empty() {
                return None;
            }
            let seq = js_safe_non_negative_integer(&body[hash + 1..])?;
            Some(SessionPointer {
                session_id: session_id.to_owned(),
                seq: Some(seq),
            })
        }
    }
}

/// 解析存储的 `<sessionId>#<seq>` 引用。
pub fn parse_episode_ref(reference: &str) -> Option<EpisodeRef> {
    let Some(separator) = reference.rfind('#') else {
        return None;
    };
    if separator == 0 || separator + 1 >= reference.len() {
        return None;
    }
    let seq = js_safe_non_negative_integer(&reference[separator + 1..])?;
    Some(EpisodeRef {
        session_id: reference[..separator].to_owned(),
        seq,
    })
}

fn error_code_text(error: &EvidenceFailure) -> String {
    if error.code.trim().is_empty() {
        "unknown error".to_owned()
    } else {
        error.code.clone()
    }
}

fn message_text(data: Option<&Value>) -> Option<String> {
    let data = data?;
    let data_object = data.as_object()?;
    let message = data_object
        .get("message")
        .filter(|value| value.is_object())
        .unwrap_or(data);
    let content = message.get("content")?.as_array()?;
    let mut texts = Vec::new();
    for block in content {
        let Some(object) = block.as_object() else {
            continue;
        };
        if object.get("type").and_then(Value::as_str) != Some("text") {
            continue;
        }
        if let Some(text) = object.get("text").and_then(Value::as_str) {
            texts.push(text.to_owned());
        }
    }
    if texts.is_empty() {
        None
    } else {
        Some(texts.join(" "))
    }
}

/// 将一段文本折叠空白并按 UTF-16 字符上限截断（证据摘录格式）。
fn bound_excerpt(text: &str, max_chars: usize) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut in_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !in_space {
                collapsed.push(' ');
                in_space = true;
            }
        } else {
            collapsed.push(ch);
            in_space = false;
        }
    }
    let compact = js_trim(&collapsed).to_owned();
    if utf16_len(&compact) <= max_chars {
        return compact;
    }
    if max_chars == 0 {
        return String::new();
    }
    format!("{}…", utf16_prefix(&compact, max_chars - 1))
}

/// 渲染一条事件的单行有界证据摘录。
pub fn excerpt_of(event: &EpisodeEvent) -> String {
    let text = match message_text(event.data.as_ref()) {
        Some(text) => text,
        None => match &event.data {
            Some(value) => serde_json::to_string(value).unwrap_or_else(|_| "null".to_owned()),
            None => "null".to_owned(),
        },
    };
    bound_excerpt(&text, MAX_EVIDENCE_CHARS)
}

fn required_string(args: &Value, key: &str) -> MemoryResult<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| {
            MemoryError::input_invalid(format!("MEMORY_INPUT_INVALID: argument {key} must be a string"))
        })
}

fn optional_string(args: &Value, key: &str) -> MemoryResult<Option<String>> {
    match args.get(key) {
        None => Ok(None),
        Some(value) => value.as_str().map(|text| Some(text.to_owned())).ok_or_else(|| {
            MemoryError::input_invalid(format!("MEMORY_INPUT_INVALID: argument {key} must be a string"))
        }),
    }
}

fn optional_i64(args: &Value, key: &str) -> MemoryResult<Option<i64>> {
    match args.get(key) {
        None => Ok(None),
        Some(value) => value.as_i64().map(Some).ok_or_else(|| {
            MemoryError::input_invalid(format!("MEMORY_INPUT_INVALID: argument {key} must be an integer"))
        }),
    }
}

/// 渲染一个存储值的紧凑文本形式。
pub fn format_value(value: &dao_core::ledger::FacetValue) -> String {
    use dao_core::ledger::FacetValue;
    match value {
        FacetValue::Text { text } => text.clone(),
        FacetValue::Number { number, unit } => format!("{} {unit}", js_number_to_string(*number)),
        FacetValue::Boolean { boolean } => boolean.to_string(),
        FacetValue::Enum { value } => value.clone(),
        FacetValue::Ref { reference } => format!("ref:{reference}"),
    }
}

fn window_of(revision: &RevisionRecord) -> String {
    if revision.valid_from.is_none() && revision.valid_to.is_none() {
        return String::new();
    }
    let from = revision
        .valid_from
        .map(|value| value.to_string())
        .unwrap_or_default();
    let to = revision
        .valid_to
        .map(|value| value.to_string())
        .unwrap_or_default();
    format!(" valid={from}..{to}")
}

fn detail_of(revision: &RevisionRecord) -> String {
    let mut parts = Vec::new();
    if let Some(confidence) = &revision.confidence {
        parts.push(format!(
            "confidence={} ({})",
            js_number_to_string(confidence.value),
            confidence.method
        ));
    }
    if let Some(knower) = &revision.knower {
        let scale = knower
            .scale_version
            .as_deref()
            .map(|value| format!(" scale={value}"))
            .unwrap_or_default();
        let frame = knower
            .reference_frame
            .as_deref()
            .map(|value| format!(" frame={value}"))
            .unwrap_or_default();
        parts.push(format!(
            "knower={} ({}){scale}{frame}",
            knower.knower_id,
            knower.knower_type.as_str()
        ));
    }
    if let Some(sources) = &revision.sources {
        parts.push(format!("sources={}", sources.len()));
    }
    if revision
        .disagreement
        .as_ref()
        .is_some_and(|disagreement| disagreement.present)
    {
        parts.push("disagreement=true".to_owned());
    }
    if let Some(relation) = revision.relation_type {
        parts.push(format!("relation={}", relation.as_str()));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" {}", parts.join(" "))
    }
}

fn refs_of(revision: &RevisionRecord) -> String {
    let joined = revision.source_refs.join(",");
    if utf16_len(&joined) <= MAX_REFS_CHARS {
        joined
    } else {
        format!("{}…", utf16_prefix(&joined, MAX_REFS_CHARS))
    }
}

fn is_revision_use_allowed(revision: &RevisionRecord, purpose: UsePurpose) -> bool {
    if revision
        .forbidden_uses
        .as_ref()
        .is_some_and(|uses| uses.contains(&purpose))
    {
        return false;
    }
    if let Some(allowed) = &revision.allowed_uses
        && !allowed.contains(&purpose)
    {
        return false;
    }
    if revision.kind == RecordKind::Score {
        return purpose == UsePurpose::Recall;
    }
    true
}

fn bound_tool_text(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let marker = "…";
    if marker.len() > max_bytes {
        return String::new();
    }
    let mut out = String::new();
    for character in text.chars() {
        if out.len() + character.len_utf8() + marker.len() > max_bytes {
            break;
        }
        out.push(character);
    }
    out.push_str(marker);
    out
}

fn visibility_records(records: &[FacetSchemaRecord]) -> Vec<VisibilityFacetSchema> {
    records
        .iter()
        .map(|record| VisibilityFacetSchema {
            facet_id: record.facet_id.clone(),
            visibility_layer: record.visibility_layer.as_str().to_owned(),
            default_visible: record.default_visible,
            sensitivity: Some(record.sensitivity.as_str().to_owned()),
            version: Some(record.version),
        })
        .collect()
}

fn schema_lookup(
    store: &dyn ToolStore,
    scope: &Scope,
    object_type: &str,
) -> VisibilitySchemaLookup {
    match store.list_facet_schemas(scope, object_type) {
        Ok(records) => VisibilitySchemaLookup {
            ok: true,
            value: Some(visibility_records(&records)),
        },
        Err(_) => VisibilitySchemaLookup {
            ok: false,
            value: None,
        },
    }
}

fn revision_visible_for(
    store: &dyn ToolStore,
    scope: &Scope,
    facet_id: &str,
    object_type: Option<&str>,
) -> bool {
    let Some(object_type) = object_type else {
        return true;
    };
    let listed = schema_lookup(store, scope, object_type);
    if !listed.ok {
        return false;
    }
    let Some(schemas) = listed.value else {
        return false;
    };
    let latest = latest_facet_schemas(&schemas);
    is_default_visible_revision(
        &VisibilityRevision {
            facet_id: facet_id.to_owned(),
            object_type: Some(object_type.to_owned()),
        },
        Some(&latest),
    )
}

fn revision_visible(store: &dyn ToolStore, scope: &Scope, revision: &RevisionRecord) -> bool {
    revision_visible_for(
        store,
        scope,
        &revision.facet_id,
        revision.object_type.as_deref(),
    )
}

fn revision_visibility_suffix(
    store: &dyn ToolStore,
    scope: &Scope,
    revision: &RevisionRecord,
) -> String {
    let visibility = VisibilityRevision {
        facet_id: revision.facet_id.clone(),
        object_type: revision.object_type.clone(),
    };
    let lookup = |object_type: &str| schema_lookup(store, scope, object_type);
    visibility_suffix(&visibility, &lookup)
}

fn cold_failure_line(code: &str) -> String {
    if code == SESSION_QUERY_SEARCH_DISABLED
        || code == COLD_INDEX_DISABLED
        || code == "MEMORY_COLD_SEARCH_DISABLED"
    {
        return COLD_DISABLED_LINE.to_owned();
    }
    let shown = if code.trim().is_empty() {
        "unknown error"
    } else {
        code
    };
    format!("MEMORY_COLD_SEARCH_FAILED: cold search failed ({shown})")
}

fn opt_text(value: Option<&str>) -> &str {
    value.unwrap_or("unknown")
}

fn opt_i64(value: Option<i64>) -> String {
    value
        .map(|number| number.to_string())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn cold_hit_line(hit: &ColdHit) -> String {
    if hit.doc_type == ColdDocType::Session {
        format!(
            "cold evidence {}#{} {} [evidence={}]: {}",
            opt_text(hit.session_id.as_deref()),
            opt_i64(hit.seq),
            opt_text(hit.event_type.as_deref()),
            if hit.evidence == ColdEvidence::Verified {
                "verified"
            } else {
                "unavailable"
            },
            hit.excerpt
        )
    } else {
        format!(
            "cold memory {}@{} {} {}.{} [authority={} status={} generation={}]",
            opt_text(hit.memory_id.as_deref()),
            opt_text(hit.revision_id.as_deref()),
            opt_text(hit.kind.as_deref()),
            opt_text(hit.subject_id.as_deref()),
            opt_text(hit.facet_id.as_deref()),
            opt_text(hit.authority.as_deref()),
            hit.root_status
                .map(|status| status.as_str())
                .unwrap_or("unknown"),
            hit.generation
        )
    }
}

fn cold_evidence_line(
    session_id: &str,
    seq: i64,
    evidence: Option<&dyn EvidenceSource>,
    excerpt: &str,
) -> String {
    let Some(evidence) = evidence else {
        return format!("cold {session_id}#{seq} preview: {excerpt}");
    };
    match evidence.read_event(session_id, seq) {
        Ok(window) => {
            let target = &window.target;
            format!(
                "cold {session_id}#{seq} {} @{}: {}",
                target.event_type,
                target.time,
                excerpt_of(target)
            )
        }
        Err(error) => format!(
            "cold {session_id}#{seq} unavailable ({})",
            error_code_text(&error)
        ),
    }
}

fn episode_evidence_line(
    memory_id: &str,
    revision: &RevisionRecord,
    evidence: Option<&dyn EvidenceSource>,
) -> String {
    let dao_core::ledger::FacetValue::Ref { reference } = &revision.value else {
        return String::new();
    };
    let Some(evidence) = evidence else {
        if let Some(snapshot) = &revision.evidence_snapshot {
            return format!(
                "  evidence=snapshot @{}: {}",
                snapshot.captured_at,
                bound_tool_text(&snapshot.text, 256)
            );
        }
        return "  evidence=unavailable".to_owned();
    };
    let Some(parsed) = parse_episode_ref(reference) else {
        return format!("MEMORY_STALE_REFERENCE: {memory_id}@{}", revision.revision_id);
    };
    match evidence.read_event(&parsed.session_id, parsed.seq) {
        Ok(window) => {
            let target = &window.target;
            let hash = episode_content_hash(&target.event_type, target.data.as_ref());
            if hash != revision.content_hash {
                return format!(
                    "MEMORY_STALE_REFERENCE: {memory_id}@{}",
                    revision.revision_id
                );
            }
            format!(
                "  evidence={reference} {} @{}: {}",
                target.event_type,
                target.time,
                excerpt_of(target)
            )
        }
        Err(error) => format!("  evidence=unavailable ({})", error_code_text(&error)),
    }
}

fn expand_session_pointer(
    pointer: &SessionPointer,
    evidence: Option<&dyn EvidenceSource>,
    max_bytes: usize,
) -> String {
    let Some(evidence) = evidence else {
        return format!("MEMORY_EVIDENCE_UNAVAILABLE: session:{}", pointer.session_id);
    };
    if let Some(seq) = pointer.seq {
        return match evidence.read_event(&pointer.session_id, seq) {
            Ok(window) => {
                let target = &window.target;
                bound_tool_text(
                    &format!(
                        "{}#{} {} @{}: {}",
                        pointer.session_id,
                        target.seq,
                        target.event_type,
                        target.time,
                        excerpt_of(target)
                    ),
                    max_bytes,
                )
            }
            Err(error) => format!("MEMORY_EVIDENCE_UNAVAILABLE: {}", error_code_text(&error)),
        };
    }
    match evidence.read_session(&pointer.session_id) {
        Ok(session) => {
            let user: Vec<&EpisodeEvent> = session
                .events
                .iter()
                .filter(|event| event.event_type == "user/message")
                .collect();
            let start = user.len().saturating_sub(5);
            let digest = user[start..]
                .iter()
                .map(|event| format!("- {}", excerpt_of(event)))
                .collect::<Vec<_>>()
                .join("\n");
            let text = format!(
                "session {} events={}{}",
                pointer.session_id,
                session.events.len(),
                if digest.is_empty() {
                    "\n(no direct user text)".to_owned()
                } else {
                    format!("\n{digest}")
                }
            );
            bound_tool_text(&text, max_bytes)
        }
        Err(error) => format!("MEMORY_EVIDENCE_UNAVAILABLE: {}", error_code_text(&error)),
    }
}

struct RememberLabels {
    lang: Option<String>,
    subject_label: Option<String>,
    facet_label: Option<String>,
}

fn remember_labels_of(args: &Value) -> MemoryResult<Result<RememberLabels, String>> {
    let subject_label = optional_string(args, "subjectLabel")?;
    let facet_label = optional_string(args, "facetLabel")?;
    if subject_label.is_none() && facet_label.is_none() {
        return Ok(Ok(RememberLabels {
            lang: None,
            subject_label: None,
            facet_label: None,
        }));
    }
    let Some(lang) = optional_string(args, "lang")? else {
        return Ok(Err("MEMORY_INPUT_INVALID: labels require a lang".to_owned()));
    };
    let lang = js_trim(&lang).to_owned();
    if lang.is_empty() {
        return Ok(Err("MEMORY_INPUT_INVALID: labels require a lang".to_owned()));
    }
    if !is_alias_language_tag(&lang) {
        return Ok(Err("MEMORY_INPUT_INVALID: invalid lang".to_owned()));
    }
    let subject_label = match subject_label {
        None => None,
        Some(text) => match alias_label_of(&Value::String(text)) {
            Some(label) => Some(label),
            None => return Ok(Err("MEMORY_INPUT_INVALID: invalid label".to_owned())),
        },
    };
    let facet_label = match facet_label {
        None => None,
        Some(text) => match alias_label_of(&Value::String(text)) {
            Some(label) => Some(label),
            None => return Ok(Err("MEMORY_INPUT_INVALID: invalid label".to_owned())),
        },
    };
    Ok(Ok(RememberLabels {
        lang: Some(lang),
        subject_label,
        facet_label,
    }))
}

fn semantic_score(left: &[f64], right: &[f64]) -> f64 {
    cosine_similarity(left, right)
}

fn rerank_score(query: &[f64], vectors: &[Option<Vec<f64>>]) -> Vec<(usize, f64)> {
    vectors
        .iter()
        .enumerate()
        .map(|(index, vector)| {
            (
                index,
                match vector {
                    Some(vector) => semantic_score(query, vector),
                    None => -1.0,
                },
            )
        })
        .collect()
}

fn apply_scores(items: &mut Vec<ToolMemory>, mut scored: Vec<(usize, f64)>) {
    scored.sort_by(|left, right| {
        right
            .1
            .total_cmp(&left.1)
            .then(left.0.cmp(&right.0))
    });
    let old = std::mem::take(items);
    *items = scored
        .into_iter()
        .filter_map(|(index, _)| old.get(index).cloned())
        .collect();
}

/// 七个核心工具 + 五个 P2 展开工具的处理器。
pub struct MemoryToolHandlers {
    store: Box<dyn ToolStore>,
    config: ToolHandlerConfig,
    cold: Option<Box<dyn ColdSearch>>,
    evidence: Option<Box<dyn EvidenceSource>>,
    cold_index: Option<Box<dyn ColdIndexSearch>>,
    semantic: Option<Box<dyn SemanticEmbedder>>,
    vector_index: Option<Box<dyn ToolVectorIndex>>,
    trace_source: Option<Box<dyn ToolTraceSource>>,
    p2_gate: Option<P2Gate>,
    expansion_budget: ExpansionBudget,
    candidates: HashMap<String, String>,
    on_expansion: Option<Box<dyn FnMut(&str)>>,
}

impl MemoryToolHandlers {
    pub fn new(store: Box<dyn ToolStore>, config: ToolHandlerConfig) -> Self {
        let expansion_budget = ExpansionBudget::new(config.max_expansions_per_stage);
        Self {
            store,
            config,
            cold: None,
            evidence: None,
            cold_index: None,
            semantic: None,
            vector_index: None,
            trace_source: None,
            p2_gate: None,
            expansion_budget,
            candidates: HashMap::new(),
            on_expansion: None,
        }
    }

    pub fn with_cold(mut self, cold: Box<dyn ColdSearch>) -> Self {
        self.cold = Some(cold);
        self
    }

    pub fn with_evidence(mut self, evidence: Box<dyn EvidenceSource>) -> Self {
        self.evidence = Some(evidence);
        self
    }

    pub fn with_cold_index(mut self, cold_index: Box<dyn ColdIndexSearch>) -> Self {
        self.cold_index = Some(cold_index);
        self
    }

    pub fn with_semantic(mut self, semantic: Box<dyn SemanticEmbedder>) -> Self {
        self.semantic = Some(semantic);
        self
    }

    pub fn with_vector_index(mut self, vector_index: Box<dyn ToolVectorIndex>) -> Self {
        self.vector_index = Some(vector_index);
        self
    }

    pub fn with_trace_source(mut self, trace_source: Box<dyn ToolTraceSource>) -> Self {
        self.trace_source = Some(trace_source);
        self
    }

    pub fn with_p2_gate(mut self, p2_gate: P2Gate) -> Self {
        self.p2_gate = Some(p2_gate);
        self
    }

    pub fn with_on_expansion<F>(mut self, callback: F) -> Self
    where
        F: FnMut(&str) + 'static,
    {
        self.on_expansion = Some(Box::new(callback));
        self
    }

    pub fn config(&self) -> &ToolHandlerConfig {
        &self.config
    }

    pub fn p2_gate(&self) -> Option<&P2Gate> {
        self.p2_gate.as_ref()
    }

    /// `dao_memory_search`：热记忆 + 本会话早期事件 + 冷索引，统一按句柄去重。
    pub fn search(&mut self, args: &Value, session: &ToolSession) -> MemoryResult<String> {
        let query = required_string(args, "query")?;
        let subject_id = optional_string(args, "subjectId")?;
        let facet_prefix = optional_string(args, "facetPrefix")?;
        let observed_after = optional_i64(args, "observedAfter")?;
        let observed_before = optional_i64(args, "observedBefore")?;
        let space = optional_string(args, "space")?;
        let requested_limit = optional_i64(args, "limit")?;

        let Self {
            store,
            config,
            cold,
            evidence,
            cold_index,
            semantic,
            vector_index,
            ..
        } = self;
        let store_ref: &dyn ToolStore = store.as_ref();
        let hot_limit = config.hot_limit.max(1);
        let limit = requested_limit.unwrap_or(hot_limit).clamp(1, hot_limit);
        let request_limit = if semantic.is_some() {
            hot_limit.min(limit.saturating_mul(4).max(limit))
        } else {
            limit
        };
        let filter = if facet_prefix.is_none()
            && observed_after.is_none()
            && observed_before.is_none()
            && space.is_none()
        {
            None
        } else {
            Some(ToolHotFilter {
                facet_prefix: facet_prefix.clone(),
                observed_after,
                observed_before,
                space: space.clone(),
            })
        };
        let hot = store_ref.query_hot(
            &config.scope,
            subject_id.as_deref(),
            request_limit,
            filter.as_ref(),
        );
        let (hot_ok, mut hot_items) = match hot {
            Ok(items) => (
                true,
                items
                    .into_iter()
                    .filter(|item| {
                        is_revision_use_allowed(&item.revision, UsePurpose::Recall)
                            && revision_visible(store_ref, &config.scope, &item.revision)
                    })
                    .collect::<Vec<_>>(),
            ),
            Err(_) => (false, Vec::new()),
        };
        let query_text = match config.query_instruction.as_deref() {
            Some(instruction) if !instruction.trim().is_empty() => {
                format!("{instruction}\n{query}")
            }
            _ => query.clone(),
        };
        let mut query_vector: Option<Vec<f64>> = None;
        if semantic.is_some() && hot_items.len() > 1 {
            let semantic_ref = semantic.as_deref();
            let vector_ref = vector_index.as_deref_mut();
            if let Some(semantic_ref) = semantic_ref {
                if let Some(vector_ref) = vector_ref {
                    if let Ok(vectors) =
                        semantic_ref.embed_texts(std::slice::from_ref(&query_text))
                        && let Some(first) = vectors.first()
                    {
                        query_vector = Some(first.clone());
                        let eligible: Vec<bool> = hot_items
                            .iter()
                            .map(|item| {
                                is_revision_use_allowed(&item.revision, UsePurpose::VectorText)
                            })
                            .collect();
                        let texts: Vec<String> = hot_items
                            .iter()
                            .map(|item| {
                                format!(
                                    "{}.{} {}",
                                    item.revision.subject_id,
                                    item.revision.facet_id,
                                    format_value(&item.revision.value)
                                )
                            })
                            .collect();
                        let mut vectors_by_item: Vec<Option<Vec<f64>>> = hot_items
                            .iter()
                            .enumerate()
                            .map(|(index, item)| {
                                if eligible[index] {
                                    vector_ref.get(&config.scope, &item.revision.revision_id)
                                } else {
                                    None
                                }
                            })
                            .collect();
                        let missing: Vec<usize> = (0..hot_items.len())
                            .filter(|&index| eligible[index] && vectors_by_item[index].is_none())
                            .collect();
                        let missing_vectors = if missing.is_empty() {
                            Some(Vec::new())
                        } else {
                            let texts_to_embed = missing
                                .iter()
                                .map(|&index| texts[index].clone())
                                .collect::<Vec<_>>();
                            semantic_ref.embed_texts(&texts_to_embed).ok()
                        };
                        if let Some(missing_vectors) = missing_vectors {
                            for (position, &index) in missing.iter().enumerate() {
                                if let Some(vector) = missing_vectors.get(position) {
                                    let item = &hot_items[index];
                                    vector_ref.put(
                                        &config.scope,
                                        &item.root.memory_id,
                                        &item.revision.revision_id,
                                        vector,
                                    );
                                    vectors_by_item[index] = Some(vector.clone());
                                }
                            }
                            let scored: Vec<(usize, f64)> = (0..hot_items.len())
                                .map(|index| {
                                    let score = if eligible[index] {
                                        vectors_by_item[index]
                                            .as_deref()
                                            .map(|vector| semantic_score(first, vector))
                                            .unwrap_or(-1.0)
                                    } else {
                                        -1.0
                                    };
                                    (index, score)
                                })
                                .collect();
                            apply_scores(&mut hot_items, scored);
                        }
                    }
                } else {
                    let eligible: Vec<bool> = hot_items
                        .iter()
                        .map(|item| {
                            is_revision_use_allowed(&item.revision, UsePurpose::VectorText)
                        })
                        .collect();
                    let indexes: Vec<usize> = (0..hot_items.len())
                        .filter(|&index| eligible[index])
                        .collect();
                    if !indexes.is_empty() {
                        let mut texts = vec![query_text.clone()];
                        for &index in &indexes {
                            texts.push(format!(
                                "{}.{} {}",
                                hot_items[index].revision.subject_id,
                                hot_items[index].revision.facet_id,
                                format_value(&hot_items[index].revision.value)
                            ));
                        }
                        if let Ok(vectors) = semantic_ref.embed_texts(&texts)
                            && vectors.len() == texts.len()
                            && let Some(query_vec) = vectors.first()
                        {
                            let mut vectors_by_item: Vec<Option<Vec<f64>>> =
                                vec![None; hot_items.len()];
                            for (position, &index) in indexes.iter().enumerate() {
                                vectors_by_item[index] = vectors.get(position + 1).cloned();
                            }
                            let scored = rerank_score(query_vec, &vectors_by_item);
                            apply_scores(&mut hot_items, scored);
                        }
                    }
                }
            }
        }
        hot_items.truncate(limit.max(0) as usize);

        let mut lines: Vec<String> = Vec::new();
        let mut hot_handles: HashSet<String> = HashSet::new();
        let mut session_hits: HashSet<String> = HashSet::new();
        if hot_ok {
            for item in &hot_items {
                hot_handles.insert(format!(
                    "{}@{}",
                    item.root.memory_id, item.revision.revision_id
                ));
                lines.push(format!(
                    "hot {}.{}={} [{}]{}",
                    item.root.memory_id,
                    item.revision.facet_id,
                    format_value(&item.revision.value),
                    item.revision.authority.as_str(),
                    window_of(&item.revision)
                ));
            }
        }
        if let (Some(vector_ref), Some(query_vector)) =
            (vector_index.as_deref(), query_vector.as_deref())
        {
            let hits = vector_ref.search(&config.scope, query_vector, request_limit);
            for hit in hits {
                let key = format!("{}@{}", hit.memory_id, hit.revision_id);
                if hot_handles.contains(&key) {
                    continue;
                }
                let Ok(read) = store_ref.read(&config.scope, &hit.memory_id) else {
                    continue;
                };
                let revision = read.revision;
                if !is_revision_use_allowed(&revision, UsePurpose::Recall)
                    || !is_revision_use_allowed(&revision, UsePurpose::VectorText)
                {
                    continue;
                }
                if !revision_visible(store_ref, &config.scope, &revision) {
                    continue;
                }
                hot_handles.insert(key);
                lines.push(format!(
                    "vector {}.{}={} [{}]{}",
                    hit.memory_id,
                    revision.facet_id,
                    format_value(&revision.value),
                    revision.authority.as_str(),
                    window_of(&revision)
                ));
            }
        }
        let max_evidence_hits = config.max_evidence_hits;
        let max_expanded_bytes = config.max_expanded_bytes;
        if let Some(session_id) = session.session_id.as_deref()
            && let Some(cold) = cold.as_deref_mut()
        {
            match cold.search_events(session_id, &query) {
                Ok(page) => {
                    for (index, hit) in page.items.into_iter().enumerate() {
                        session_hits.insert(format!("{session_id}#{}", hit.seq));
                        if index < max_evidence_hits {
                            lines.push(cold_evidence_line(
                                session_id,
                                hit.seq,
                                evidence.as_deref(),
                                &hit.snippet,
                            ));
                        } else {
                            lines.push(format!("cold seq {} preview: {}", hit.seq, hit.snippet));
                        }
                    }
                }
                Err(code) => lines.push(cold_failure_line(&code)),
            }
            let summaries = cold.search_session_summaries(&query, limit, session_id);
            if let Some(result) = summaries {
                match result {
                    Ok(summaries) => {
                        let mut bytes = lines.join("\n").len();
                        for summary in summaries {
                            let pointer = match summary.seq {
                                Some(seq) => format!("session:{}#{seq}", summary.session_id),
                                None => format!("session:{}", summary.session_id),
                            };
                            let line = format!(
                                "cold session {} — {} [ptr={pointer}]",
                                summary.session_id, summary.snippet
                            );
                            let cost = line.len() + 1;
                            if bytes + cost > max_expanded_bytes {
                                break;
                            }
                            lines.push(line);
                            bytes += cost;
                        }
                    }
                    Err(code) => lines.push(cold_failure_line(&code)),
                }
            } else if let Some(result) = cold.search_across_sessions(&query, limit, session_id) {
                match result {
                    Ok(hits) => {
                        let mut bytes = lines.join("\n").len();
                        for (index, hit) in hits.into_iter().enumerate() {
                            let key = format!("{}#{}", hit.session_id, hit.seq);
                            if session_hits.contains(&key) {
                                continue;
                            }
                            session_hits.insert(key);
                            let line = if index < max_evidence_hits {
                                cold_evidence_line(
                                    hit.session_id.as_str(),
                                    hit.seq,
                                    evidence.as_deref(),
                                    &hit.snippet,
                                )
                            } else {
                                format!(
                                    "cold {}#{} preview: {}",
                                    hit.session_id, hit.seq, hit.snippet
                                )
                            };
                            let cost = line.len() + 1;
                            if bytes + cost > max_expanded_bytes {
                                break;
                            }
                            lines.push(line);
                            bytes += cost;
                        }
                    }
                    Err(code) => lines.push(cold_failure_line(&code)),
                }
            }
        }
        if let Some(cold_index) = cold_index.as_deref_mut() {
            let mut request = ColdSearchRequest::new(
                ColdScope::new(
                    config.scope.tenant_id.clone(),
                    config.scope.workspace_id.clone(),
                    config.scope.owner_id.clone(),
                ),
                query.clone(),
            );
            request.limit = Some(limit);
            request.statuses = Some(vec![ColdRootStatus::Active, ColdRootStatus::Superseded]);
            match cold_index.search(&request) {
                Ok(result) => {
                    let mut bytes = lines.join("\n").len();
                    for hit in result.hits {
                        let session_hit = hit.doc_type == ColdDocType::Session;
                        if !session_hit
                            && let Some(object_type) = hit.object_type.as_deref()
                            && !revision_visible_for(
                                store_ref,
                                &config.scope,
                                hit.facet_id.as_deref().unwrap_or(""),
                                Some(object_type),
                            )
                        {
                            continue;
                        }
                        let key = if session_hit {
                            format!(
                                "{}#{}",
                                opt_text(hit.session_id.as_deref()),
                                opt_i64(hit.seq)
                            )
                        } else {
                            format!(
                                "{}@{}",
                                opt_text(hit.memory_id.as_deref()),
                                opt_text(hit.revision_id.as_deref())
                            )
                        };
                        let seen = if session_hit {
                            &mut session_hits
                        } else {
                            &mut hot_handles
                        };
                        if seen.contains(&key) {
                            continue;
                        }
                        seen.insert(key);
                        let line = cold_hit_line(&hit);
                        let cost = line.len() + 1;
                        if bytes + cost > max_expanded_bytes {
                            break;
                        }
                        lines.push(line);
                        bytes += cost;
                    }
                }
                Err(code) => lines.push(cold_failure_line(&code)),
            }
        }
        Ok(if lines.is_empty() {
            NO_MATCHING_MEMORY.to_owned()
        } else {
            lines.join("\n")
        })
    }

    /// `dao_memory_get`：展开一个记忆/修订句柄或 Session 懒加载指针。
    pub fn get(&mut self, args: &Value, session: &ToolSession) -> MemoryResult<String> {
        let memory_arg = required_string(args, "memoryId")?;
        let include_history = match args.get("includeHistory") {
            None => false,
            Some(value) => value.as_bool().ok_or_else(|| {
                MemoryError::input_invalid(
                    "MEMORY_INPUT_INVALID: argument includeHistory must be a boolean",
                )
            })?,
        };
        let Self {
            store,
            config,
            evidence,
            expansion_budget,
            on_expansion,
            ..
        } = self;
        let store_ref: &dyn ToolStore = store.as_ref();
        let cap = expansion_budget.cap();
        if cap >= 0 && expansion_budget.count(session) >= cap {
            return Ok(format!(
                "{} {}",
                expansion_limit_message(cap),
                bound_tool_text(&memory_arg, 128)
            ));
        }
        let direct = store_ref.read(&config.scope, &memory_arg);
        if let Err(refusal) = &direct
            && refusal.code == "MEMORY_NOT_FOUND"
            && let Some(pointer) = parse_session_pointer(&memory_arg)
        {
            return Ok(expand_session_pointer(
                &pointer,
                evidence.as_deref(),
                config.max_expanded_bytes,
            ));
        }
        let handle = match &direct {
            Ok(_) => MemoryHandle {
                memory_id: memory_arg.clone(),
                revision_id: None,
            },
            Err(refusal) if refusal.code != "MEMORY_NOT_FOUND" => MemoryHandle {
                memory_id: memory_arg.clone(),
                revision_id: None,
            },
            Err(_) => parse_memory_handle(&memory_arg),
        };
        let mut read = match direct {
            Ok(memory) => Ok(memory),
            Err(refusal) => Err(refusal),
        };
        if read.is_err() && handle.revision_id.is_some() {
            read = store_ref.read(&config.scope, &handle.memory_id);
        }
        let read = match read {
            Ok(memory) => memory,
            Err(refusal) => return Ok(format!("MEMORY_NOT_FOUND: {}", refusal.code)),
        };
        let memory_id = handle.memory_id.clone();
        let head = read.revision;
        let mut revision = head.clone();
        if let Some(revision_id) = handle.revision_id.as_deref()
            && revision_id != head.revision_id
        {
            let history = match store_ref.read_history(&config.scope, &memory_id) {
                Ok(history) => history,
                Err(refusal) => return Ok(format!("MEMORY_NOT_FOUND: {}", refusal.code)),
            };
            let Some(found) = history
                .into_iter()
                .find(|item| item.revision_id == revision_id)
            else {
                return Ok("MEMORY_NOT_FOUND: MEMORY_NOT_FOUND".to_owned());
            };
            revision = found;
        }
        if !is_revision_use_allowed(&revision, UsePurpose::Recall) {
            return Ok("MEMORY_SCOPE_DENIED: recall use is forbidden for this memory".to_owned());
        }
        let mut lines = vec![
            format!(
                "{memory_id}@{} {} [{}] {}.{}={}{}{}{}",
                revision.revision_id,
                revision.kind.as_str(),
                revision.authority.as_str(),
                revision.subject_id,
                revision.facet_id,
                format_value(&revision.value),
                window_of(&revision),
                detail_of(&revision),
                revision_visibility_suffix(store_ref, &config.scope, &revision)
            ),
            format!(
                "  reason={} refs={}",
                revision.change_reason,
                refs_of(&revision)
            ),
        ];
        if revision.revision_id != head.revision_id {
            lines.push(format!("  head={}", head.revision_id));
        }
        if revision.kind == RecordKind::EpisodeRef {
            let evidence_line =
                episode_evidence_line(&memory_id, &revision, evidence.as_deref());
            if evidence_line.starts_with("MEMORY_STALE_REFERENCE:") {
                return Ok(evidence_line);
            }
            if !evidence_line.is_empty() {
                lines.push(evidence_line);
            }
        }
        if include_history {
            if let Ok(history) = store_ref.read_history(&config.scope, &memory_id) {
                for item in history {
                    if !is_revision_use_allowed(&item, UsePurpose::Recall) {
                        continue;
                    }
                    lines.push(format!(
                        "  rev {} @{} [{}] {}{}",
                        item.revision_id,
                        item.observed_at,
                        item.authority.as_str(),
                        format_value(&item.value),
                        window_of(&item)
                    ));
                }
            }
        }
        expansion_budget.record_success(session);
        if let Some(callback) = on_expansion.as_mut() {
            callback(&memory_id);
        }
        Ok(bound_tool_text(
            &lines.join("\n"),
            config.max_expanded_bytes,
        ))
    }

    /// `dao_memory_object`：列出一个对象在指定时刻的活跃 facet 与冲突。
    pub fn object(&mut self, args: &Value, session: &ToolSession) -> MemoryResult<String> {
        let _ = session;
        let subject_id = required_string(args, "subjectId")?;
        let facet_prefix = optional_string(args, "facetPrefix")?;
        let space = optional_string(args, "space")?;
        let as_of = optional_i64(args, "asOf")?;
        let Self { store, config, .. } = self;
        let store_ref: &dyn ToolStore = store.as_ref();
        let read = match store_ref.read_object(&config.scope, &subject_id, as_of) {
            Ok(value) => value,
            Err(refusal) => return Ok(format!("MEMORY_ERROR: {}", refusal.code)),
        };
        let value: Vec<ToolObjectMemory> = read
            .into_iter()
            .filter(|item| {
                if let Some(prefix) = facet_prefix.as_deref()
                    && item.revision.facet_id != prefix
                    && !item.revision.facet_id.starts_with(&format!("{prefix}."))
                {
                    return false;
                }
                if let Some(expected_space) = space.as_deref()
                    && item.revision.space.as_deref() != Some(expected_space)
                {
                    return false;
                }
                true
            })
            .collect();
        let visible: Vec<ToolObjectMemory> = value
            .into_iter()
            .filter(|item| {
                is_revision_use_allowed(&item.revision, UsePurpose::Fact)
                    && revision_visible(store_ref, &config.scope, &item.revision)
            })
            .collect();
        if visible.is_empty() {
            return Ok(NO_ACTIVE_OBJECT_MEMORY.to_owned());
        }
        Ok(visible
            .into_iter()
            .map(|item| {
                let revision = &item.revision;
                let facts = [
                    revision.authority.as_str().to_owned(),
                    revision
                        .confidence
                        .as_ref()
                        .map(|confidence| {
                            format!("confidence={}", js_number_to_string(confidence.value))
                        })
                        .unwrap_or_default(),
                    revision
                        .sources
                        .as_ref()
                        .map(|sources| format!("sources={}", sources.len()))
                        .unwrap_or_default(),
                ]
                .into_iter()
                .filter(|fact| !fact.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
                format!(
                    "- {}.{} {}={} [{} {}@{}{}{}]",
                    revision.subject_id,
                    revision.facet_id,
                    revision.kind.as_str(),
                    format_value(&revision.value),
                    facts,
                    item.root.memory_id,
                    revision.revision_id,
                    window_of(revision),
                    if item.conflict { " conflict" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// `dao_memory_facets`：列出对象类型已注册的 facet schema。
    pub fn facets(&mut self, args: &Value, session: &ToolSession) -> MemoryResult<String> {
        let _ = session;
        let object_type = required_string(args, "objectType")?;
        let Self { store, config, .. } = self;
        let store_ref: &dyn ToolStore = store.as_ref();
        let listed = match store_ref.list_facet_schemas(&config.scope, &object_type) {
            Ok(value) => value,
            Err(refusal) => return Ok(format!("MEMORY_ERROR: {}", refusal.code)),
        };
        if listed.is_empty() {
            return Ok(NO_REGISTERED_FACETS.to_owned());
        }
        Ok(listed
            .into_iter()
            .map(|facet| {
                format!(
                    "{} [{}/{}{}]",
                    facet.facet_id,
                    facet.visibility_layer.as_str(),
                    facet.data_type.as_str(),
                    if facet.default_visible { ",default" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// `dao_memory_remember`：仅产生候选入队，永不直接写入活跃记忆。
    pub fn remember(&mut self, args: &Value, session: &ToolSession) -> MemoryResult<String> {
        let body = required_string(args, "body")?;
        let body = js_trim(&body).to_owned();
        if body.is_empty() {
            return Ok("MEMORY_INPUT_INVALID: empty memory body".to_owned());
        }
        let labels = match remember_labels_of(args)? {
            Ok(labels) => labels,
            Err(text) => return Ok(text),
        };
        let subject_id = required_string(args, "subjectId")?;
        let facet_id = required_string(args, "facetId")?;
        let object_type = optional_string(args, "objectType")?;
        let space = optional_string(args, "space")?;
        let source_ref = required_string(args, "sourceRef")?;
        let change_reason = required_string(args, "changeReason")?;
        let command = ToolEnqueueCommand {
            scope: self.config.scope.clone(),
            source_ref,
            extractor_version: self.config.extractor_version.clone(),
            change_reason,
            candidate: Some(IngestCandidate {
                subject_id,
                facet_id,
                object_type,
                space,
                body,
                subject_label: labels.subject_label,
                facet_label: labels.facet_label,
                lang: labels.lang,
                aliases: None,
            }),
        };
        let result = self.store.as_mut().enqueue(&command);
        match result {
            Ok(operation_id) => {
                self.candidates.insert(
                    operation_id.clone(),
                    session.session_id.clone().unwrap_or_default(),
                );
                Ok(format!(
                    "candidate queued: {operation_id} (candidate only; not active memory)"
                ))
            }
            Err(refusal) => {
                let refused = if refusal.violations.is_empty() {
                    refusal.code
                } else {
                    refusal.violations.join(", ")
                };
                Ok(format!("MEMORY_INPUT_INVALID: {refused}"))
            }
        }
    }

    /// `dao_memory_forget`：只撤回本 Session 提出且尚未确认的候选。
    pub fn forget(&mut self, args: &Value, session: &ToolSession) -> MemoryResult<String> {
        let operation_id = required_string(args, "operationId")?;
        let session_key = session.session_id.clone().unwrap_or_default();
        if self.candidates.get(&operation_id) != Some(&session_key) {
            return Ok(
                "MEMORY_NOT_FOUND: no unconfirmed candidate with that id in this session"
                    .to_owned(),
            );
        }
        self.candidates.remove(&operation_id);
        Ok(format!(
            "candidate withdrawn: {operation_id} (no active memory was deleted)"
        ))
    }

    /// `dao_memory_trace`：读取本 Session 最新的召回诊断/基底 Frame 记录。
    pub fn trace(&mut self, args: &Value, session: &ToolSession) -> MemoryResult<String> {
        let requested_limit = optional_i64(args, "limit")?.unwrap_or(1);
        let limit = requested_limit.clamp(1, 20);
        let Some(session_id) = session.session_id.as_deref() else {
            return Ok("MEMORY_TRACE_UNAVAILABLE: this tool call has no Session".to_owned());
        };
        let events = match self.trace_source.as_ref() {
            None => Vec::new(),
            Some(source) => match source.read_events(session_id) {
                Ok(events) => events,
                Err(detail) => {
                    let shown = if detail.trim().is_empty() {
                        "unknown error"
                    } else {
                        detail.as_str()
                    };
                    return Ok(format!("MEMORY_TRACE_UNAVAILABLE: {shown}"));
                }
            },
        };
        let entries = read_trace_entries(&events, limit);
        Ok(render_trace_entries(&entries, self.config.max_expanded_bytes))
    }

    /// 五个 P2 展开工具：经 `P2Gate` 校验门控并展开一个节点。
    pub fn expand(&mut self, tool_name: &str, args: &Value) -> MemoryResult<String> {
        let Some(gate) = self.p2_gate.as_ref() else {
            return Err(MemoryError::disabled("P2 is disabled"));
        };
        if !gate.is_enabled() {
            return Err(MemoryError::disabled("P2 is disabled"));
        }
        if !gate.expansion_tools_enabled() {
            return Err(MemoryError::disabled("P2 expansion tools are disabled"));
        }
        let node_id = required_string(args, "nodeId")?;
        gate.expand_tool(tool_name, &node_id, self.config.max_expanded_bytes)
    }
}
