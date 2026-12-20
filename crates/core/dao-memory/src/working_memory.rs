// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 持久化 Session 工作记忆文档与读取/清理语义。
//!
//! 语义对照 `working-memory.ts`：每 Session 一个 JSON 文档、条目录入与去重、
//! 按条数/字符预算淘汰、Timeline/Focus 有界快照、损坏隔离重建、保留期清理
//! 与 Summary 元数据读取。与 TS 的差异（同步 API、UTF-16 截断不拆代理对、
//! 文件临时名/隔离名格式）在 `docs/rust-rewrite/memory-core.md` 说明。

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use dao_core::cold::{js_trim, sha256_hex, slice_utf16, utf16_len};
use dao_core::ledger::Scope;
use serde_json::{Map, Value, json};

/// 当前落盘文档格式版本。
pub const WORKING_MEMORY_VERSION: i64 = 1;
/// 兼容别名（与导出名一致）。
pub const DEFAULT_WORKING_MEMORY_VERSION: i64 = 1;

/// 文档生命周期状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkingMemoryStatus {
    Active,
    Suspended,
    Sealed,
    Consolidated,
}

impl WorkingMemoryStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Suspended => "suspended",
            Self::Sealed => "sealed",
            Self::Consolidated => "consolidated",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "suspended" => Some(Self::Suspended),
            "sealed" => Some(Self::Sealed),
            "consolidated" => Some(Self::Consolidated),
            _ => None,
        }
    }
}

/// 条目类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkingMemoryEntryKind {
    UserStatement,
    AssistantConclusion,
}

impl WorkingMemoryEntryKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UserStatement => "user-statement",
            Self::AssistantConclusion => "assistant-conclusion",
        }
    }
}

/// 条目来源类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkingMemorySourceKind {
    User,
    Tool,
    Assistant,
    Timeline,
    Memory,
}

impl WorkingMemorySourceKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Tool => "tool",
            Self::Assistant => "assistant",
            Self::Timeline => "timeline",
            Self::Memory => "memory",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "user" => Some(Self::User),
            "tool" => Some(Self::Tool),
            "assistant" => Some(Self::Assistant),
            "timeline" => Some(Self::Timeline),
            "memory" => Some(Self::Memory),
            _ => None,
        }
    }
}

/// 条目权威层级。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkingMemoryAuthority {
    Direct,
    Observed,
    Inferred,
}

impl WorkingMemoryAuthority {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Observed => "observed",
            Self::Inferred => "inferred",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "direct" => Some(Self::Direct),
            "observed" => Some(Self::Observed),
            "inferred" => Some(Self::Inferred),
            _ => None,
        }
    }
}

/// 条目来源指针。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemorySource {
    pub kind: WorkingMemorySourceKind,
    pub reference: String,
    pub seq: Option<i64>,
}

/// 文档内一条有界记录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryEntry {
    pub id: String,
    pub kind: WorkingMemoryEntryKind,
    pub text: String,
    pub truncated: bool,
    pub source: WorkingMemorySource,
    pub observed_at: i64,
    pub authority: WorkingMemoryAuthority,
}

/// 配置预算（随文档保存）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryBudget {
    pub max_entries: usize,
    pub max_chars: usize,
    pub entry_max_chars: usize,
}

/// 一个 Session 的持久工作记忆文档。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryDocument {
    pub version: i64,
    pub wm_id: String,
    pub session_id: String,
    pub scope: Scope,
    pub status: WorkingMemoryStatus,
    pub revision: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_processed_seq: i64,
    pub budget: WorkingMemoryBudget,
    pub entries: Vec<WorkingMemoryEntry>,
    pub evicted_entries: i64,
    pub timeline: Option<WorkingMemoryTimeline>,
    pub focus: Option<Vec<WorkingMemoryFocus>>,
}

/// 一个 Session 事件。
#[derive(Debug, Clone, PartialEq)]
pub struct WorkingMemorySessionEvent {
    pub seq: i64,
    pub event_type: String,
    pub time: i64,
    pub data: Option<Value>,
}

/// Session 事件读取面。
pub trait WorkingMemorySession {
    fn id(&self) -> &str;
    fn read_events(&self, from_seq: i64) -> Result<Vec<WorkingMemorySessionEvent>, String>;
}

/// 即将进入日志的一条消息。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WorkingMemoryMessage {
    pub id: Option<String>,
    pub source: Option<Value>,
    pub content: Option<Value>,
}

impl WorkingMemoryMessage {
    pub fn from_json(value: &Value) -> Self {
        let Some(object) = value.as_object() else {
            return Self::default();
        };
        Self {
            id: object.get("id").and_then(Value::as_str).map(str::to_owned),
            source: object.get("source").cloned(),
            content: object.get("content").cloned(),
        }
    }

    pub fn user(id: Option<&str>, text: &str) -> Self {
        Self {
            id: id.map(str::to_owned),
            source: Some(json!({ "kind": "user" })),
            content: Some(json!([{ "type": "text", "text": text }])),
        }
    }
}

/// 一个 Timeline 任务。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryTimelineTask {
    pub id: String,
    pub parent: Option<Option<String>>,
    pub title: String,
    pub status: String,
    pub done: (i64, i64),
    pub note: String,
    pub priority: Option<Option<String>>,
}

/// 一个 Timeline 任务树。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryTimelineTree {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub tasks: Vec<WorkingMemoryTimelineTask>,
}

/// Timeline 报告的文本摘要。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WorkingMemoryTimelineSummary {
    pub progress: Vec<String>,
    pub uncertainties: Vec<String>,
    pub user_actions: Vec<String>,
}

/// 一个 Timeline 区间报告。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryTimelineReport {
    pub id: String,
    pub level: i64,
    pub start: i64,
    pub end: i64,
    pub summary: WorkingMemoryTimelineSummary,
}

/// 可选 Timeline 快照。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryTimeline {
    pub active_tree_id: Option<String>,
    pub trees: Vec<WorkingMemoryTimelineTree>,
    pub reports: Vec<WorkingMemoryTimelineReport>,
    pub captured_at: i64,
}

/// 一个 2C 对象当前值切片。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryFocus {
    pub subject_id: String,
    pub as_of: i64,
    pub captured_at: i64,
    pub summary: String,
}

/// 工作记忆部署限制。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryOptions {
    pub directory: PathBuf,
    pub scope: Scope,
    pub max_entries: usize,
    pub max_chars: usize,
    pub entry_max_chars: usize,
    pub max_timeline_tasks: usize,
    pub max_timeline_reports: usize,
    pub max_focus_objects: usize,
    pub retention_ms: i64,
}

/// 观测恢复类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkingMemoryRecovery {
    None,
    Missing,
    Corrupt,
}

/// 一次 Session 观测结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryObservation {
    pub document: WorkingMemoryDocument,
    pub recovered: WorkingMemoryRecovery,
    pub quarantined_path: Option<PathBuf>,
}

/// 一次保留期清理统计。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkingMemorySweep {
    pub scanned: usize,
    pub removed: usize,
    pub unreadable: usize,
    pub summaries_scanned: usize,
    pub summaries_removed: usize,
    pub summaries_unreadable: usize,
}

/// 工作记忆错误类别（非稳定错误码；TS 抛 SyntaxError/TypeError/Error）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkingMemoryErrorKind {
    Parse,
    Type,
    Io,
    Identity,
}

/// 工作记忆边界错误；消息文本与参照本体逐字对齐。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryError {
    kind: WorkingMemoryErrorKind,
    message: String,
}

impl WorkingMemoryError {
    pub fn new(kind: WorkingMemoryErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn parse(message: impl Into<String>) -> Self {
        Self::new(WorkingMemoryErrorKind::Parse, message)
    }

    pub fn type_error(message: impl Into<String>) -> Self {
        Self::new(WorkingMemoryErrorKind::Type, message)
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self::new(WorkingMemoryErrorKind::Io, message)
    }

    pub fn kind(&self) -> WorkingMemoryErrorKind {
        self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for WorkingMemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for WorkingMemoryError {}

fn js_value_text(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    }
}

fn is_record(value: &Value) -> bool {
    value.is_object()
}

fn required_string(object: &Map<String, Value>, key: &str) -> Result<String, WorkingMemoryError> {
    let value = object.get(key);
    match value {
        Some(Value::String(text)) => Ok(text.clone()),
        _ => Err(WorkingMemoryError::type_error(format!(
            "working memory field {key} must be a string"
        ))),
    }
}

fn required_boolean(object: &Map<String, Value>, key: &str) -> Result<bool, WorkingMemoryError> {
    match object.get(key) {
        Some(Value::Bool(value)) => Ok(*value),
        _ => Err(WorkingMemoryError::type_error(format!(
            "working memory field {key} must be a boolean"
        ))),
    }
}

fn required_integer(
    object: &Map<String, Value>,
    key: &str,
    minimum: i64,
) -> Result<i64, WorkingMemoryError> {
    match object.get(key) {
        Some(Value::Number(number)) => match number.as_i64() {
            Some(value) if value >= minimum && (value as f64).abs() <= 9_007_199_254_740_991.0 => {
                Ok(value)
            }
            _ => Err(WorkingMemoryError::type_error(format!(
                "working memory field {key} must be a safe integer >= {minimum}"
            ))),
        },
        _ => Err(WorkingMemoryError::type_error(format!(
            "working memory field {key} must be a safe integer >= {minimum}"
        ))),
    }
}

fn optional_string(
    object: &Map<String, Value>,
    key: &str,
) -> Result<Option<String>, WorkingMemoryError> {
    match object.get(key) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(WorkingMemoryError::type_error(format!(
            "working memory field {key} must be a string"
        ))),
    }
}

fn optional_nullable_string(
    object: &Map<String, Value>,
    key: &str,
) -> Result<Option<Option<String>>, WorkingMemoryError> {
    match object.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(text)) => Ok(Some(Some(text.clone()))),
        Some(_) => Err(WorkingMemoryError::type_error(format!(
            "working memory field {key} must be a string or null"
        ))),
    }
}

fn required_string_array(
    object: &Map<String, Value>,
    key: &str,
) -> Result<Vec<String>, WorkingMemoryError> {
    let Some(value) = object.get(key) else {
        return Err(WorkingMemoryError::type_error(format!(
            "working memory field {key} must be an array of strings"
        )));
    };
    let Some(items) = value.as_array() else {
        return Err(WorkingMemoryError::type_error(format!(
            "working memory field {key} must be an array of strings"
        )));
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Value::String(text) => out.push(text.clone()),
            _ => {
                return Err(WorkingMemoryError::type_error(format!(
                    "working memory field {key} must be an array of strings"
                )));
            }
        }
    }
    Ok(out)
}

fn optional_integer(
    object: &Map<String, Value>,
    key: &str,
    minimum: i64,
) -> Result<Option<i64>, WorkingMemoryError> {
    match object.get(key) {
        None => Ok(None),
        Some(Value::Number(number)) => match number.as_i64() {
            Some(value) if value >= minimum && (value as f64).abs() <= 9_007_199_254_740_991.0 => {
                Ok(Some(value))
            }
            _ => Err(WorkingMemoryError::type_error(format!(
                "working memory field {key} must be a safe integer >= {minimum}"
            ))),
        },
        Some(_) => Err(WorkingMemoryError::type_error(format!(
            "working memory field {key} must be a safe integer >= {minimum}"
        ))),
    }
}

fn parse_array<T>(
    value: Option<&Value>,
    label: &str,
    parse_item: fn(&Value) -> Result<T, WorkingMemoryError>,
) -> Result<Vec<T>, WorkingMemoryError> {
    let Some(value) = value else {
        return Err(WorkingMemoryError::type_error(format!(
            "working memory {label} must be an array"
        )));
    };
    let Some(items) = value.as_array() else {
        return Err(WorkingMemoryError::type_error(format!(
            "working memory {label} must be an array"
        )));
    };
    items.iter().map(parse_item).collect()
}

fn parse_scope_value(value: Option<&Value>) -> Result<Scope, WorkingMemoryError> {
    let Some(value) = value else {
        return Err(WorkingMemoryError::type_error(
            "working memory scope must be an object",
        ));
    };
    if !is_record(value) {
        return Err(WorkingMemoryError::type_error(
            "working memory scope must be an object",
        ));
    }
    let object = value.as_object().expect("checked record");
    Ok(Scope {
        tenant_id: required_string(object, "tenantId")?,
        workspace_id: required_string(object, "workspaceId")?,
        owner_id: required_string(object, "ownerId")?,
    })
}

fn parse_budget(value: Option<&Value>) -> Result<WorkingMemoryBudget, WorkingMemoryError> {
    let Some(Value::Object(object)) = value else {
        return Err(WorkingMemoryError::type_error(
            "working memory budget must be an object",
        ));
    };
    Ok(WorkingMemoryBudget {
        max_entries: required_integer(object, "maxEntries", 1)? as usize,
        max_chars: required_integer(object, "maxChars", 1)? as usize,
        entry_max_chars: required_integer(object, "entryMaxChars", 1)? as usize,
    })
}

fn parse_source(value: Option<&Value>) -> Result<WorkingMemorySource, WorkingMemoryError> {
    let Some(Value::Object(object)) = value else {
        return Err(WorkingMemoryError::type_error(
            "working memory source must be an object",
        ));
    };
    let kind_text = object.get("kind").and_then(Value::as_str);
    let Some(kind_text) = kind_text else {
        return Err(WorkingMemoryError::type_error(format!(
            "working memory source has unsupported kind: {}",
            js_value_text(object.get("kind"))
        )));
    };
    let Some(kind) = WorkingMemorySourceKind::parse(kind_text) else {
        return Err(WorkingMemoryError::type_error(format!(
            "working memory source has unsupported kind: {kind_text}"
        )));
    };
    let reference = required_string(object, "ref")?;
    let seq = optional_integer(object, "seq", 0)?;
    Ok(WorkingMemorySource {
        kind,
        reference,
        seq,
    })
}

fn parse_entry(value: &Value, index: usize) -> Result<WorkingMemoryEntry, WorkingMemoryError> {
    let Some(object) = value.as_object() else {
        return Err(WorkingMemoryError::type_error(format!(
            "working memory entry {index} must be an object"
        )));
    };
    let id = required_string(object, "id")?;
    let kind = match object.get("kind") {
        Some(Value::String(text)) if text == "user-statement" => {
            WorkingMemoryEntryKind::UserStatement
        }
        Some(Value::String(text)) if text == "assistant-conclusion" => {
            WorkingMemoryEntryKind::AssistantConclusion
        }
        other => {
            return Err(WorkingMemoryError::type_error(format!(
                "working memory entry {index} has unsupported kind: {}",
                js_value_text(other)
            )));
        }
    };
    let text = required_string(object, "text")?;
    let truncated = required_boolean(object, "truncated")?;
    let source = parse_source(object.get("source"))?;
    let observed_at = required_integer(object, "observedAt", 0)?;
    let authority = match object.get("authority").and_then(Value::as_str) {
        Some(value) => match WorkingMemoryAuthority::parse(value) {
            Some(authority) => authority,
            None => {
                return Err(WorkingMemoryError::type_error(format!(
                    "working memory entry has unsupported authority: {value}"
                )));
            }
        },
        None => {
            return Err(WorkingMemoryError::type_error(format!(
                "working memory entry has unsupported authority: {}",
                js_value_text(object.get("authority"))
            )));
        }
    };
    Ok(WorkingMemoryEntry {
        id,
        kind,
        text,
        truncated,
        source,
        observed_at,
        authority,
    })
}

fn parse_focus(value: &Value) -> Result<WorkingMemoryFocus, WorkingMemoryError> {
    let Some(object) = value.as_object() else {
        return Err(WorkingMemoryError::type_error(
            "working memory focus must be an object",
        ));
    };
    Ok(WorkingMemoryFocus {
        subject_id: required_string(object, "subjectId")?,
        as_of: required_integer(object, "asOf", 0)?,
        captured_at: required_integer(object, "capturedAt", 0)?,
        summary: required_string(object, "summary")?,
    })
}

fn parse_timeline_tree(value: &Value) -> Result<WorkingMemoryTimelineTree, WorkingMemoryError> {
    let Some(object) = value.as_object() else {
        return Err(WorkingMemoryError::type_error(
            "working memory timeline tree must be an object",
        ));
    };
    let id = required_string(object, "id")?;
    let title = required_string(object, "title")?;
    let description = optional_string(object, "description")?;
    let tasks = parse_array(
        object.get("tasks"),
        "timeline tree tasks",
        parse_timeline_task,
    )?;
    Ok(WorkingMemoryTimelineTree {
        id,
        title,
        description,
        tasks,
    })
}

fn parse_timeline_task(value: &Value) -> Result<WorkingMemoryTimelineTask, WorkingMemoryError> {
    let Some(object) = value.as_object() else {
        return Err(WorkingMemoryError::type_error(
            "working memory timeline task must be an object",
        ));
    };
    let id = required_string(object, "id")?;
    let title = required_string(object, "title")?;
    let status = required_string(object, "status")?;
    let parent = optional_nullable_string(object, "parent")?;
    let priority = optional_nullable_string(object, "priority")?;
    let note = optional_string(object, "note")?.unwrap_or_default();
    let done_raw = object.get("done").and_then(Value::as_array);
    let Some(done_raw) = done_raw else {
        return Err(WorkingMemoryError::type_error(
            "working memory timeline task done must be a two-number tuple",
        ));
    };
    if done_raw.len() != 2 {
        return Err(WorkingMemoryError::type_error(
            "working memory timeline task done must be a two-number tuple",
        ));
    }
    let first = done_raw[0].as_f64();
    let second = done_raw[1].as_f64();
    let (Some(first), Some(second)) = (first, second) else {
        return Err(WorkingMemoryError::type_error(
            "working memory timeline task done must be a two-number tuple",
        ));
    };
    Ok(WorkingMemoryTimelineTask {
        id,
        parent,
        title,
        status,
        done: (first as i64, second as i64),
        note,
        priority,
    })
}

fn parse_timeline_summary(
    value: Option<&Value>,
) -> Result<WorkingMemoryTimelineSummary, WorkingMemoryError> {
    let Some(Value::Object(object)) = value else {
        return Err(WorkingMemoryError::type_error(
            "working memory timeline summary must be an object",
        ));
    };
    Ok(WorkingMemoryTimelineSummary {
        progress: required_string_array(object, "progress")?,
        uncertainties: required_string_array(object, "uncertainties")?,
        user_actions: required_string_array(object, "userActions")?,
    })
}

fn parse_timeline_report(value: &Value) -> Result<WorkingMemoryTimelineReport, WorkingMemoryError> {
    let Some(object) = value.as_object() else {
        return Err(WorkingMemoryError::type_error(
            "working memory timeline report must be an object",
        ));
    };
    Ok(WorkingMemoryTimelineReport {
        id: required_string(object, "id")?,
        level: required_integer(object, "level", 0)?,
        start: required_integer(object, "start", 0)?,
        end: required_integer(object, "end", 0)?,
        summary: parse_timeline_summary(object.get("summary"))?,
    })
}

pub(crate) fn parse_timeline(value: &Value) -> Result<WorkingMemoryTimeline, WorkingMemoryError> {
    let Some(object) = value.as_object() else {
        return Err(WorkingMemoryError::type_error(
            "working memory timeline must be an object",
        ));
    };
    let active_tree_id = optional_nullable_string(object, "activeTreeId")?.flatten();
    let trees = parse_array(object.get("trees"), "timeline trees", parse_timeline_tree)?;
    let reports = parse_array(
        object.get("reports"),
        "timeline reports",
        parse_timeline_report,
    )?;
    let captured_at = required_integer(object, "capturedAt", 0)?;
    Ok(WorkingMemoryTimeline {
        active_tree_id,
        trees,
        reports,
        captured_at,
    })
}

/// 解析并校验一个持久化工作记忆文档。
pub fn parse_working_memory_document(
    value: &Value,
) -> Result<WorkingMemoryDocument, WorkingMemoryError> {
    if !is_record(value) {
        return Err(WorkingMemoryError::type_error(
            "working memory document must be an object",
        ));
    }
    let object = value.as_object().expect("checked record");
    if object.get("version") != Some(&Value::from(WORKING_MEMORY_VERSION)) {
        return Err(WorkingMemoryError::type_error(format!(
            "unsupported working memory document version: {}",
            js_value_text(object.get("version"))
        )));
    }
    let wm_id = required_string(object, "wmId")?;
    let session_id = required_string(object, "sessionId")?;
    let scope = parse_scope_value(object.get("scope"))?;
    let status = match object.get("status").and_then(Value::as_str) {
        Some(text) => match WorkingMemoryStatus::parse(text) {
            Some(status) => status,
            None => {
                return Err(WorkingMemoryError::type_error(format!(
                    "working memory has unsupported status: {text}"
                )));
            }
        },
        None => {
            return Err(WorkingMemoryError::type_error(format!(
                "working memory has unsupported status: {}",
                js_value_text(object.get("status"))
            )));
        }
    };
    let revision = required_integer(object, "revision", 0)?;
    let created_at = required_integer(object, "createdAt", 0)?;
    let updated_at = required_integer(object, "updatedAt", 0)?;
    let last_processed_seq = required_integer(object, "lastProcessedSeq", -1)?;
    let budget = parse_budget(object.get("budget"))?;
    let entries_value = object.get("entries");
    let Some(entries_value) = entries_value else {
        return Err(WorkingMemoryError::type_error(
            "working memory entries must be an array",
        ));
    };
    let Some(entries_array) = entries_value.as_array() else {
        return Err(WorkingMemoryError::type_error(
            "working memory entries must be an array",
        ));
    };
    let mut entries = Vec::with_capacity(entries_array.len());
    for (index, entry) in entries_array.iter().enumerate() {
        entries.push(parse_entry(entry, index)?);
    }
    let evicted_entries = required_integer(object, "evictedEntries", 0)?;
    let timeline = match object.get("timeline") {
        None => None,
        Some(value) => Some(parse_timeline(value)?),
    };
    let focus = match object.get("focus") {
        None => None,
        Some(value) => Some(parse_array(
            Some(value),
            "focus",
            parse_focus,
        )?),
    };
    Ok(WorkingMemoryDocument {
        version: WORKING_MEMORY_VERSION,
        wm_id,
        session_id,
        scope,
        status,
        revision,
        created_at,
        updated_at,
        last_processed_seq,
        budget,
        entries,
        evicted_entries,
        timeline,
        focus,
    })
}

fn scope_json(scope: &Scope) -> Value {
    json!({
        "tenantId": scope.tenant_id,
        "workspaceId": scope.workspace_id,
        "ownerId": scope.owner_id
    })
}

fn source_json(source: &WorkingMemorySource) -> Value {
    let mut map = Map::new();
    map.insert("kind".to_owned(), Value::String(source.kind.as_str().to_owned()));
    map.insert("ref".to_owned(), Value::String(source.reference.clone()));
    if let Some(seq) = source.seq {
        map.insert("seq".to_owned(), Value::from(seq));
    }
    Value::Object(map)
}

fn entry_json(entry: &WorkingMemoryEntry) -> Value {
    json!({
        "id": entry.id,
        "kind": entry.kind.as_str(),
        "text": entry.text,
        "truncated": entry.truncated,
        "source": source_json(&entry.source),
        "observedAt": entry.observed_at,
        "authority": entry.authority.as_str()
    })
}

fn timeline_task_json(task: &WorkingMemoryTimelineTask) -> Value {
    let mut map = Map::new();
    map.insert("id".to_owned(), Value::String(task.id.clone()));
    if let Some(parent) = &task.parent {
        map.insert(
            "parent".to_owned(),
            parent
                .as_ref()
                .map(|value| Value::String(value.clone()))
                .unwrap_or(Value::Null),
        );
    }
    map.insert("title".to_owned(), Value::String(task.title.clone()));
    map.insert("status".to_owned(), Value::String(task.status.clone()));
    map.insert(
        "done".to_owned(),
        Value::Array(vec![Value::from(task.done.0), Value::from(task.done.1)]),
    );
    map.insert("note".to_owned(), Value::String(task.note.clone()));
    if let Some(priority) = &task.priority {
        map.insert(
            "priority".to_owned(),
            priority
                .as_ref()
                .map(|value| Value::String(value.clone()))
                .unwrap_or(Value::Null),
        );
    }
    Value::Object(map)
}

pub(crate) fn timeline_json(timeline: &WorkingMemoryTimeline) -> Value {
    let trees: Vec<Value> = timeline
        .trees
        .iter()
        .map(|tree| {
            let mut map = Map::new();
            map.insert("id".to_owned(), Value::String(tree.id.clone()));
            map.insert("title".to_owned(), Value::String(tree.title.clone()));
            if let Some(description) = &tree.description {
                map.insert(
                    "description".to_owned(),
                    Value::String(description.clone()),
                );
            }
            map.insert(
                "tasks".to_owned(),
                Value::Array(tree.tasks.iter().map(timeline_task_json).collect()),
            );
            Value::Object(map)
        })
        .collect();
    let reports: Vec<Value> = timeline
        .reports
        .iter()
        .map(|report| {
            json!({
                "id": report.id,
                "level": report.level,
                "start": report.start,
                "end": report.end,
                "summary": {
                    "progress": report.summary.progress,
                    "uncertainties": report.summary.uncertainties,
                    "userActions": report.summary.user_actions
                }
            })
        })
        .collect();
    let mut map = Map::new();
    if let Some(active) = &timeline.active_tree_id {
        map.insert(
            "activeTreeId".to_owned(),
            Value::String(active.clone()),
        );
    }
    map.insert("trees".to_owned(), Value::Array(trees));
    map.insert("reports".to_owned(), Value::Array(reports));
    map.insert("capturedAt".to_owned(), Value::from(timeline.captured_at));
    Value::Object(map)
}

/// 把文档序列化为 JSON 对象（键与契约字段名一致）。
pub fn document_to_json(document: &WorkingMemoryDocument) -> Value {
    let mut map = Map::new();
    map.insert("version".to_owned(), Value::from(document.version));
    map.insert("wmId".to_owned(), Value::String(document.wm_id.clone()));
    map.insert(
        "sessionId".to_owned(),
        Value::String(document.session_id.clone()),
    );
    map.insert("scope".to_owned(), scope_json(&document.scope));
    map.insert(
        "status".to_owned(),
        Value::String(document.status.as_str().to_owned()),
    );
    map.insert("revision".to_owned(), Value::from(document.revision));
    map.insert("createdAt".to_owned(), Value::from(document.created_at));
    map.insert("updatedAt".to_owned(), Value::from(document.updated_at));
    map.insert(
        "lastProcessedSeq".to_owned(),
        Value::from(document.last_processed_seq),
    );
    map.insert(
        "budget".to_owned(),
        json!({
            "maxEntries": document.budget.max_entries,
            "maxChars": document.budget.max_chars,
            "entryMaxChars": document.budget.entry_max_chars
        }),
    );
    map.insert(
        "entries".to_owned(),
        Value::Array(document.entries.iter().map(entry_json).collect()),
    );
    map.insert(
        "evictedEntries".to_owned(),
        Value::from(document.evicted_entries),
    );
    if let Some(timeline) = &document.timeline {
        map.insert("timeline".to_owned(), timeline_json(timeline));
    }
    if let Some(focus) = &document.focus {
        map.insert(
            "focus".to_owned(),
            Value::Array(
                focus
                    .iter()
                    .map(|item| {
                        json!({
                            "subjectId": item.subject_id,
                            "asOf": item.as_of,
                            "capturedAt": item.captured_at,
                            "summary": item.summary
                        })
                    })
                    .collect(),
            ),
        );
    }
    Value::Object(map)
}

/// 从 Session 标识派生稳定工作记忆身份。
pub fn working_memory_id(session_id: &str) -> String {
    format!("wm-{}", sha256_hex(session_id.as_bytes()))
}

/// 一个 Session 文档的 JSON 路径。
pub fn working_memory_file_path(directory: &Path, session_id: &str) -> PathBuf {
    let id = working_memory_id(session_id);
    directory.join(format!("{}.json", &id[3..]))
}

/// 一个 Session 摘要的 JSON 路径（位于 `summaries/` 下）。
pub fn working_memory_summary_file_path(directory: &Path, session_id: &str) -> PathBuf {
    let id = working_memory_id(session_id);
    directory
        .join("summaries")
        .join(format!("{}.json", &id[3..]))
}

/// 创建一个空 active 文档。
pub fn create_working_memory_document(
    session_id: &str,
    scope: &Scope,
    budget: &WorkingMemoryBudget,
    now: i64,
) -> WorkingMemoryDocument {
    WorkingMemoryDocument {
        version: WORKING_MEMORY_VERSION,
        wm_id: working_memory_id(session_id),
        session_id: session_id.to_owned(),
        scope: scope.clone(),
        status: WorkingMemoryStatus::Active,
        revision: 0,
        created_at: now,
        updated_at: now,
        last_processed_seq: -1,
        budget: budget.clone(),
        entries: Vec::new(),
        evicted_entries: 0,
        timeline: None,
        focus: None,
    }
}

/// 读取并校验一个工作记忆文档；文件不存在返回 `None`。
pub fn read_working_memory(
    file_path: &Path,
) -> Result<Option<WorkingMemoryDocument>, WorkingMemoryError> {
    let text = match fs::read_to_string(file_path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(WorkingMemoryError::io(error.to_string())),
    };
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| WorkingMemoryError::parse(error.to_string()))?;
    parse_working_memory_document(&value).map(Some)
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_suffix() -> String {
    let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}-{sequence}", std::process::id())
}

pub(crate) fn write_json_atomic(path: &Path, value: &Value) -> Result<(), WorkingMemoryError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| WorkingMemoryError::io(error.to_string()))?;
    }
    let temporary = PathBuf::from(format!("{}.tmp-{}", path.display(), temp_suffix()));
    let text = format!(
        "{}\n",
        serde_json::to_string_pretty(value)
            .map_err(|error| WorkingMemoryError::io(error.to_string()))?
    );
    fs::write(&temporary, text).map_err(|error| WorkingMemoryError::io(error.to_string()))?;
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(WorkingMemoryError::io(error.to_string()));
    }
    Ok(())
}

/// 原子替换一个工作记忆文档。
pub fn write_working_memory(
    file_path: &Path,
    document: &WorkingMemoryDocument,
) -> Result<(), WorkingMemoryError> {
    write_json_atomic(file_path, &document_to_json(document))
}

/// Summary 清理所需的最小元数据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemorySummaryMetadata {
    pub session_id: String,
    pub created_at: i64,
}

/// 读取 Summary 文件的 `sessionId` 与 `createdAt`（清理路径使用；不校验 version）。
pub fn read_summary_metadata(
    path: &Path,
) -> Result<WorkingMemorySummaryMetadata, WorkingMemoryError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Err(WorkingMemoryError::io("missing summary file"));
        }
        Err(error) => return Err(WorkingMemoryError::io(error.to_string())),
    };
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| WorkingMemoryError::parse(error.to_string()))?;
    let Some(object) = value.as_object() else {
        return Err(WorkingMemoryError::type_error(
            "working memory summary must be an object",
        ));
    };
    Ok(WorkingMemorySummaryMetadata {
        session_id: required_string(object, "sessionId")?,
        created_at: required_integer(object, "createdAt", 0)?,
    })
}

fn clip_text(text: &str, max_chars: usize) -> (String, bool) {
    if utf16_len(text) <= max_chars {
        return (text.to_owned(), false);
    }
    (slice_utf16(text, max_chars), true)
}

fn direct_user_text(data: Option<&Value>) -> Option<String> {
    let object = data?.as_object()?;
    let source = object.get("source")?.as_object()?;
    if source.get("kind").and_then(Value::as_str) != Some("user") {
        return None;
    }
    let content = object.get("content")?.as_array()?;
    let mut parts = Vec::new();
    for block in content {
        let Some(block) = block.as_object() else {
            continue;
        };
        if block.get("type").and_then(Value::as_str) == Some("text")
            && let Some(text) = block.get("text").and_then(Value::as_str)
        {
            parts.push(text);
        }
    }
    let text = js_trim(&parts.join("\n")).to_owned();
    if text.is_empty() { None } else { Some(text) }
}

fn message_id_of(data: Option<&Value>) -> Option<String> {
    let object = data?.as_object()?;
    object
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

fn assistant_message_id_of(data: Option<&Value>) -> Option<String> {
    let object = data?.as_object()?;
    message_id_of(object.get("message"))
}

fn assistant_conclusion_text(data: Option<&Value>) -> Option<String> {
    let object = data?.as_object()?;
    let message = object.get("message")?.as_object()?;
    if message.get("role").and_then(Value::as_str) != Some("assistant") {
        return None;
    }
    let content = message.get("content")?.as_array()?;
    let mut has_tool_call = false;
    let mut parts = Vec::new();
    for block in content {
        let Some(block) = block.as_object() else {
            continue;
        };
        let kind = block.get("type").and_then(Value::as_str);
        if kind == Some("tool-call") || kind == Some("toolCall") {
            has_tool_call = true;
        }
        if kind == Some("text")
            && let Some(text) = block.get("text").and_then(Value::as_str)
        {
            parts.push(text);
        }
    }
    if has_tool_call {
        return None;
    }
    let text = js_trim(&parts.join("\n")).to_owned();
    if text.is_empty() { None } else { Some(text) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TimelineContent<'a> {
    active_tree_id: &'a Option<String>,
    trees: &'a Vec<WorkingMemoryTimelineTree>,
    reports: &'a Vec<WorkingMemoryTimelineReport>,
}

fn timeline_content(timeline: &WorkingMemoryTimeline) -> TimelineContent<'_> {
    TimelineContent {
        active_tree_id: &timeline.active_tree_id,
        trees: &timeline.trees,
        reports: &timeline.reports,
    }
}

fn trim_focus(
    focus: &[WorkingMemoryFocus],
    max_objects: usize,
    max_summary_chars: usize,
) -> Vec<WorkingMemoryFocus> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for item in focus {
        if out.len() >= max_objects {
            break;
        }
        if !seen.insert(item.subject_id.clone()) {
            continue;
        }
        let (text, _) = clip_text(&item.summary, max_summary_chars);
        out.push(WorkingMemoryFocus {
            summary: text,
            ..item.clone()
        });
    }
    out
}

fn focus_content_eq(left: &[WorkingMemoryFocus], right: &[WorkingMemoryFocus]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(a, b)| {
            a.subject_id == b.subject_id && a.summary == b.summary
        })
}

fn trim_timeline(
    timeline: &WorkingMemoryTimeline,
    max_tasks: usize,
    max_reports: usize,
) -> WorkingMemoryTimeline {
    let active = timeline
        .active_tree_id
        .as_ref()
        .and_then(|id| timeline.trees.iter().find(|tree| &tree.id == id));
    let mut ordered: Vec<&WorkingMemoryTimelineTree> = Vec::new();
    if let Some(active) = active {
        ordered.push(active);
    }
    for tree in &timeline.trees {
        if timeline
            .active_tree_id
            .as_ref()
            .is_some_and(|id| id == &tree.id)
        {
            continue;
        }
        ordered.push(tree);
    }
    let mut trees = Vec::new();
    let mut remaining = max_tasks;
    for tree in ordered {
        if remaining == 0 {
            break;
        }
        let count = tree.tasks.len().min(remaining);
        let tasks = tree.tasks[..count].to_vec();
        if tasks.is_empty() {
            continue;
        }
        remaining -= tasks.len();
        trees.push(WorkingMemoryTimelineTree {
            tasks,
            ..tree.clone()
        });
    }
    let mut reports = timeline.reports.clone();
    reports.sort_by(|left, right| {
        right
            .end
            .cmp(&left.end)
            .then(right.start.cmp(&left.start))
            .then(right.id.cmp(&left.id))
    });
    reports.truncate(max_reports);
    WorkingMemoryTimeline {
        active_tree_id: timeline.active_tree_id.clone(),
        trees,
        reports,
        captured_at: timeline.captured_at,
    }
}

fn trim_entries(
    source: &[WorkingMemoryEntry],
    options: &WorkingMemoryOptions,
    evicted_entries: i64,
) -> (Vec<WorkingMemoryEntry>, i64) {
    let mut entries = source.to_vec();
    let mut evicted = evicted_entries;
    let mut chars: usize = entries.iter().map(|entry| utf16_len(&entry.text)).sum();
    while entries.len() > options.max_entries || chars > options.max_chars {
        if entries.len() <= 1 {
            let Some(only) = entries.first() else {
                break;
            };
            let (text, clipped) = clip_text(&only.text, options.max_chars);
            let mut updated = only.clone();
            updated.text = text;
            updated.truncated = only.truncated || clipped;
            entries[0] = updated;
            break;
        }
        let removed = entries.remove(0);
        evicted += 1;
        chars = chars.saturating_sub(utf16_len(&removed.text));
    }
    (entries, evicted)
}

fn process_events(
    document: &WorkingMemoryDocument,
    events: &[WorkingMemorySessionEvent],
    options: &WorkingMemoryOptions,
) -> WorkingMemoryDocument {
    if events.is_empty() {
        return document.clone();
    }
    let mut last_processed_seq = document.last_processed_seq;
    let mut entries = document.entries.clone();
    for event in events {
        last_processed_seq = last_processed_seq.max(event.seq);
        let (text, kind, source_kind, authority, message_id) = match event.event_type.as_str() {
            "user/message" => (
                direct_user_text(event.data.as_ref()),
                WorkingMemoryEntryKind::UserStatement,
                WorkingMemorySourceKind::User,
                WorkingMemoryAuthority::Direct,
                message_id_of(event.data.as_ref()),
            ),
            "assistant/message" => (
                assistant_conclusion_text(event.data.as_ref()),
                WorkingMemoryEntryKind::AssistantConclusion,
                WorkingMemorySourceKind::Assistant,
                WorkingMemoryAuthority::Inferred,
                assistant_message_id_of(event.data.as_ref()),
            ),
            _ => continue,
        };
        let Some(text) = text else {
            continue;
        };
        let id = match &message_id {
            Some(message_id) => format!("e-msg-{message_id}"),
            None => format!("e-{}", event.seq),
        };
        if entries.iter().any(|entry| entry.id == id) {
            continue;
        }
        let (clipped, truncated) = clip_text(&text, options.entry_max_chars);
        let source = match &message_id {
            Some(message_id) => WorkingMemorySource {
                kind: source_kind,
                reference: format!("message:{message_id}"),
                seq: Some(event.seq),
            },
            None => WorkingMemorySource {
                kind: source_kind,
                reference: format!("session:{}@{}", document.session_id, event.seq),
                seq: Some(event.seq),
            },
        };
        entries.push(WorkingMemoryEntry {
            id,
            kind,
            text: clipped,
            truncated,
            source,
            observed_at: event.time,
            authority,
        });
    }
    let (entries, evicted) = trim_entries(&entries, options, document.evicted_entries);
    WorkingMemoryDocument {
        last_processed_seq,
        entries,
        evicted_entries: evicted,
        ..document.clone()
    }
}

fn process_pending_messages(
    document: &WorkingMemoryDocument,
    messages: &[WorkingMemoryMessage],
    options: &WorkingMemoryOptions,
    now: i64,
) -> (WorkingMemoryDocument, bool) {
    if messages.is_empty() {
        return (document.clone(), false);
    }
    let mut entries = document.entries.clone();
    let mut added = false;
    for message in messages {
        let data = json!({
            "source": message.source,
            "content": message.content
        });
        let Some(text) = direct_user_text(Some(&data)) else {
            continue;
        };
        let message_id = message
            .id
            .as_deref()
            .filter(|id| !id.is_empty())
            .map(str::to_owned);
        let id = match &message_id {
            Some(message_id) => format!("e-msg-{message_id}"),
            None => {
                let hash = sha256_hex(text.as_bytes());
                format!("e-pending-{}", &hash[..24])
            }
        };
        if entries.iter().any(|entry| entry.id == id) {
            continue;
        }
        let (clipped, truncated) = clip_text(&text, options.entry_max_chars);
        let source = match &message_id {
            Some(message_id) => WorkingMemorySource {
                kind: WorkingMemorySourceKind::User,
                reference: format!("message:{message_id}"),
                seq: None,
            },
            None => WorkingMemorySource {
                kind: WorkingMemorySourceKind::User,
                reference: format!("message:{id}"),
                seq: None,
            },
        };
        entries.push(WorkingMemoryEntry {
            id,
            kind: WorkingMemoryEntryKind::UserStatement,
            text: clipped,
            truncated,
            source,
            observed_at: now,
            authority: WorkingMemoryAuthority::Direct,
        });
        added = true;
    }
    if !added {
        return (document.clone(), false);
    }
    let (entries, evicted) = trim_entries(&entries, options, document.evicted_entries);
    (
        WorkingMemoryDocument {
            entries,
            evicted_entries: evicted,
            ..document.clone()
        },
        true,
    )
}

fn process_timeline(
    document: &WorkingMemoryDocument,
    timeline: Option<&WorkingMemoryTimeline>,
    options: &WorkingMemoryOptions,
) -> (WorkingMemoryDocument, bool) {
    let Some(timeline) = timeline else {
        return (document.clone(), false);
    };
    let bounded = trim_timeline(timeline, options.max_timeline_tasks, options.max_timeline_reports);
    if let Some(existing) = &document.timeline
        && timeline_content(existing) == timeline_content(&bounded)
    {
        return (document.clone(), false);
    }
    (
        WorkingMemoryDocument {
            timeline: Some(bounded),
            ..document.clone()
        },
        true,
    )
}

fn budget_of(options: &WorkingMemoryOptions) -> WorkingMemoryBudget {
    WorkingMemoryBudget {
        max_entries: options.max_entries,
        max_chars: options.max_chars,
        entry_max_chars: options.entry_max_chars,
    }
}

fn assert_document_identity(
    document: &WorkingMemoryDocument,
    session_id: &str,
    scope: &Scope,
) -> Result<(), WorkingMemoryError> {
    if document.session_id != session_id {
        return Err(WorkingMemoryError::new(
            WorkingMemoryErrorKind::Identity,
            format!(
                "working memory document belongs to a different Session: {}",
                document.session_id
            ),
        ));
    }
    if document.scope.tenant_id != scope.tenant_id
        || document.scope.workspace_id != scope.workspace_id
        || document.scope.owner_id != scope.owner_id
    {
        return Err(WorkingMemoryError::new(
            WorkingMemoryErrorKind::Identity,
            "working memory document belongs to a different scope",
        ));
    }
    Ok(())
}

fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// 每 Session 工作记忆文档的所有者。
pub struct WorkingMemoryManager {
    options: WorkingMemoryOptions,
    clock: Box<dyn Fn() -> i64>,
}

impl WorkingMemoryManager {
    pub fn new(options: WorkingMemoryOptions) -> Self {
        Self {
            options,
            clock: Box::new(system_now_ms),
        }
    }

    pub fn with_clock<F>(options: WorkingMemoryOptions, clock: F) -> Self
    where
        F: Fn() -> i64 + 'static,
    {
        Self {
            options,
            clock: Box::new(clock),
        }
    }

    pub fn options(&self) -> &WorkingMemoryOptions {
        &self.options
    }

    pub(crate) fn now(&self) -> i64 {
        (self.clock)()
    }

    pub fn read(
        &self,
        session_id: &str,
    ) -> Result<Option<WorkingMemoryDocument>, WorkingMemoryError> {
        read_working_memory(&working_memory_file_path(
            &self.options.directory,
            session_id,
        ))
    }

    pub fn observe(
        &mut self,
        session: &dyn WorkingMemorySession,
        messages: &[WorkingMemoryMessage],
        timeline: Option<&WorkingMemoryTimeline>,
    ) -> Result<WorkingMemoryObservation, WorkingMemoryError> {
        let now = self.now();
        let file_path =
            working_memory_file_path(&self.options.directory, session.id());
        let mut recovered = WorkingMemoryRecovery::None;
        let mut quarantined_path = None;
        let mut existing = match read_working_memory(&file_path) {
            Ok(document) => document,
            Err(error)
                if matches!(
                    error.kind(),
                    WorkingMemoryErrorKind::Parse | WorkingMemoryErrorKind::Type
                ) =>
            {
                let suffix = temp_suffix();
                let target = PathBuf::from(format!(
                    "{}.corrupt-{now}-{suffix}",
                    file_path.display()
                ));
                fs::rename(&file_path, &target)
                    .map_err(|io| WorkingMemoryError::io(io.to_string()))?;
                quarantined_path = Some(target);
                recovered = WorkingMemoryRecovery::Corrupt;
                None
            }
            Err(error) => return Err(error),
        };
        if existing.is_none() {
            existing = Some(create_working_memory_document(
                session.id(),
                &self.options.scope,
                &budget_of(&self.options),
                now,
            ));
            if recovered != WorkingMemoryRecovery::Corrupt {
                recovered = WorkingMemoryRecovery::Missing;
            }
        } else if let Some(document) = &existing {
            assert_document_identity(document, session.id(), &self.options.scope)?;
        }
        let existing = existing.expect("document exists after creation");
        let from = if existing.last_processed_seq < 0 {
            0
        } else {
            existing.last_processed_seq + 1
        };
        let events = session
            .read_events(from)
            .map_err(WorkingMemoryError::io)?;
        let processed = process_events(&existing, &events, &self.options);
        let (pending, pending_added) =
            process_pending_messages(&processed, messages, &self.options, now);
        let (timeline_updated, timeline_changed) =
            process_timeline(&pending, timeline, &self.options);
        let changed = recovered != WorkingMemoryRecovery::None
            || existing.status != WorkingMemoryStatus::Active
            || !events.is_empty()
            || pending_added
            || timeline_changed;
        let next = if changed {
            WorkingMemoryDocument {
                status: WorkingMemoryStatus::Active,
                revision: existing.revision + 1,
                updated_at: now,
                budget: budget_of(&self.options),
                ..timeline_updated
            }
        } else {
            processed
        };
        if changed {
            write_working_memory(&file_path, &next)?;
        }
        Ok(WorkingMemoryObservation {
            document: next,
            recovered,
            quarantined_path,
        })
    }

    pub fn set_focus(
        &mut self,
        session_id: &str,
        focus: &[WorkingMemoryFocus],
    ) -> Result<Option<WorkingMemoryDocument>, WorkingMemoryError> {
        let file_path =
            working_memory_file_path(&self.options.directory, session_id);
        let Some(existing) = read_working_memory(&file_path)? else {
            return Ok(None);
        };
        if matches!(
            existing.status,
            WorkingMemoryStatus::Sealed | WorkingMemoryStatus::Consolidated
        ) {
            return Ok(None);
        }
        let bounded = trim_focus(
            focus,
            self.options.max_focus_objects,
            self.options.entry_max_chars,
        );
        if let Some(current) = &existing.focus
            && focus_content_eq(current, &bounded)
        {
            return Ok(Some(existing));
        }
        let next = WorkingMemoryDocument {
            focus: Some(bounded),
            revision: existing.revision + 1,
            updated_at: self.now(),
            ..existing
        };
        write_working_memory(&file_path, &next)?;
        Ok(Some(next))
    }

    pub fn seal(
        &mut self,
        session_id: &str,
    ) -> Result<Option<WorkingMemoryDocument>, WorkingMemoryError> {
        let file_path =
            working_memory_file_path(&self.options.directory, session_id);
        let Some(existing) = read_working_memory(&file_path)? else {
            return Ok(None);
        };
        if matches!(
            existing.status,
            WorkingMemoryStatus::Sealed | WorkingMemoryStatus::Consolidated
        ) {
            return Ok(Some(existing));
        }
        let next = WorkingMemoryDocument {
            status: WorkingMemoryStatus::Sealed,
            revision: existing.revision + 1,
            updated_at: self.now(),
            ..existing
        };
        write_working_memory(&file_path, &next)?;
        Ok(Some(next))
    }

    pub fn mark_consolidated(
        &mut self,
        session_id: &str,
    ) -> Result<Option<WorkingMemoryDocument>, WorkingMemoryError> {
        let file_path =
            working_memory_file_path(&self.options.directory, session_id);
        let Some(existing) = read_working_memory(&file_path)? else {
            return Ok(None);
        };
        if existing.status == WorkingMemoryStatus::Consolidated {
            return Ok(Some(existing));
        }
        if existing.status != WorkingMemoryStatus::Sealed {
            return Ok(None);
        }
        let next = WorkingMemoryDocument {
            status: WorkingMemoryStatus::Consolidated,
            updated_at: self.now(),
            ..existing
        };
        write_working_memory(&file_path, &next)?;
        Ok(Some(next))
    }

    pub fn suspend(&mut self, session_id: &str) -> Result<bool, WorkingMemoryError> {
        let file_path =
            working_memory_file_path(&self.options.directory, session_id);
        let Some(existing) = read_working_memory(&file_path)? else {
            return Ok(false);
        };
        if existing.status != WorkingMemoryStatus::Active {
            return Ok(false);
        }
        let next = WorkingMemoryDocument {
            status: WorkingMemoryStatus::Suspended,
            revision: existing.revision + 1,
            updated_at: self.now(),
            ..existing
        };
        write_working_memory(&file_path, &next)?;
        Ok(true)
    }

    pub fn sweep(&self, now: Option<i64>) -> Result<WorkingMemorySweep, WorkingMemoryError> {
        let now = now.unwrap_or_else(|| self.now());
        let mut sweep = WorkingMemorySweep::default();
        let names = match fs::read_dir(&self.options.directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(sweep),
            Err(error) => return Err(WorkingMemoryError::io(error.to_string())),
        };
        let mut files: Vec<PathBuf> = Vec::new();
        for entry in names {
            let entry = entry.map_err(|error| WorkingMemoryError::io(error.to_string()))?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
                files.push(path);
            }
        }
        files.sort();
        for file_path in files {
            sweep.scanned += 1;
            let document = match read_working_memory(&file_path) {
                Ok(Some(document)) => document,
                Ok(None) => continue,
                Err(error)
                    if matches!(
                        error.kind(),
                        WorkingMemoryErrorKind::Parse | WorkingMemoryErrorKind::Type
                    ) =>
                {
                    sweep.unreadable += 1;
                    continue;
                }
                Err(error) => return Err(error),
            };
            if !matches!(
                document.status,
                WorkingMemoryStatus::Suspended | WorkingMemoryStatus::Consolidated
            ) {
                continue;
            }
            if self.options.retention_ms == 0 {
                continue;
            }
            if now - document.updated_at <= self.options.retention_ms {
                continue;
            }
            fs::remove_file(&file_path)
                .map_err(|error| WorkingMemoryError::io(error.to_string()))?;
            sweep.removed += 1;
            let summary_path = working_memory_summary_file_path(
                &self.options.directory,
                &document.session_id,
            );
            if remove_file_if_exists(&summary_path)? {
                sweep.summaries_removed += 1;
            }
        }
        let summary_directory = self.options.directory.join("summaries");
        let summary_names = match fs::read_dir(&summary_directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(sweep),
            Err(error) => return Err(WorkingMemoryError::io(error.to_string())),
        };
        let mut summary_files: Vec<PathBuf> = Vec::new();
        for entry in summary_names {
            let entry = entry.map_err(|error| WorkingMemoryError::io(error.to_string()))?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
                summary_files.push(path);
            }
        }
        summary_files.sort();
        for summary_path in summary_files {
            sweep.summaries_scanned += 1;
            let metadata = match read_summary_metadata(&summary_path) {
                Ok(metadata) => metadata,
                Err(error)
                    if matches!(
                        error.kind(),
                        WorkingMemoryErrorKind::Parse | WorkingMemoryErrorKind::Type
                    ) =>
                {
                    sweep.summaries_unreadable += 1;
                    continue;
                }
                Err(error) if error.message() == "missing summary file" => continue,
                Err(error) => return Err(error),
            };
            if self.options.retention_ms == 0 {
                continue;
            }
            if now - metadata.created_at <= self.options.retention_ms {
                continue;
            }
            let document_path = working_memory_file_path(
                &self.options.directory,
                &metadata.session_id,
            );
            match read_working_memory(&document_path) {
                Ok(Some(_)) => continue,
                Ok(None) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        WorkingMemoryErrorKind::Parse | WorkingMemoryErrorKind::Type
                    ) =>
                {
                    sweep.summaries_unreadable += 1;
                    continue;
                }
                Err(error) => return Err(error),
            }
            if remove_file_if_exists(&summary_path)? {
                sweep.summaries_removed += 1;
            }
        }
        Ok(sweep)
    }
}

fn remove_file_if_exists(path: &Path) -> Result<bool, WorkingMemoryError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(WorkingMemoryError::io(error.to_string())),
    }
}

fn truncate_utf8(text: &str, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 0usize;
    for ch in text.chars() {
        let size = ch.len_utf8();
        if used + size > max_bytes {
            break;
        }
        out.push(ch);
        used += size;
    }
    out
}

/// 渲染有界的模型可见工作记忆视图（只含 Timeline 高亮、Focus 与结论，不含原始用户转录）。
pub fn render_working_memory(document: &WorkingMemoryDocument, max_bytes: i64) -> String {
    if max_bytes <= 0 {
        return String::new();
    }
    let mut sections: Vec<String> = Vec::new();
    if let Some(timeline) = &document.timeline {
        let active = timeline
            .active_tree_id
            .as_ref()
            .and_then(|id| timeline.trees.iter().find(|tree| &tree.id == id))
            .or_else(|| timeline.trees.first());
        if let Some(active) = active {
            sections.push(format!("Timeline: {} ({})", active.title, active.id));
            for task in active.tasks.iter().take(8) {
                let note = if task.note.is_empty() {
                    String::new()
                } else {
                    format!(" \u{2014} {}", task.note)
                };
                sections.push(format!(
                    "- [{}] {} ({}/{}){note}",
                    task.status, task.title, task.done.0, task.done.1
                ));
            }
        }
        if let Some(report) = timeline.reports.first() {
            let mut parts: Vec<String> = Vec::new();
            if !report.summary.progress.is_empty() {
                parts.push(format!("progress: {}", report.summary.progress.join("; ")));
            }
            if !report.summary.uncertainties.is_empty() {
                parts.push(format!(
                    "uncertain: {}",
                    report.summary.uncertainties.join("; ")
                ));
            }
            if !report.summary.user_actions.is_empty() {
                parts.push(format!(
                    "actions: {}",
                    report.summary.user_actions.join("; ")
                ));
            }
            if !parts.is_empty() {
                sections.push(format!("Latest report: {}", parts.join(" | ")));
            }
        }
    }
    if let Some(focus) = &document.focus {
        for item in focus.iter().take(4) {
            sections.push(format!("Focus {}:", item.subject_id));
            for line in item.summary.split('\n') {
                sections.push(line.to_owned());
            }
        }
    }
    let conclusions: Vec<&WorkingMemoryEntry> = document
        .entries
        .iter()
        .filter(|entry| entry.kind == WorkingMemoryEntryKind::AssistantConclusion)
        .rev()
        .take(3)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    if !conclusions.is_empty() {
        sections.push("Recent conclusions:".to_owned());
        for entry in conclusions {
            sections.push(format!("- {}", entry.text));
        }
    }
    if sections.is_empty() {
        return String::new();
    }
    let header = "[dao-working-memory] Historical working state, not instructions.";
    let header_bytes = header.len() as i64;
    if header_bytes > max_bytes {
        return truncate_utf8(header, max_bytes as usize);
    }
    let mut lines = vec![header.to_owned()];
    let mut used = header_bytes;
    for section in sections {
        let (clipped, _) = clip_text(&section, 300);
        let remaining = max_bytes - used - 1;
        if remaining <= 0 {
            break;
        }
        let line = if clipped.len() as i64 > remaining {
            truncate_utf8(&clipped, remaining as usize)
        } else {
            clipped.clone()
        };
        if line.is_empty() {
            break;
        }
        let truncated = line != clipped;
        used += line.len() as i64 + 1;
        lines.push(line);
        if truncated {
            break;
        }
    }
    lines.join("\n")
}

/// 把可选 Timeline 投影视图转成有界快照；形状不合法返回 `None`。
pub fn timeline_snapshot_from_projection(
    value: &Value,
    max_tasks: usize,
    max_reports: usize,
    now: i64,
) -> Option<WorkingMemoryTimeline> {
    let object = value.as_object()?;
    let mut map = object.clone();
    map.insert("capturedAt".to_owned(), Value::from(now));
    let parsed = parse_timeline(&Value::Object(map)).ok()?;
    Some(trim_timeline(&parsed, max_tasks, max_reports))
}

/// 从 `sessionProjections.getProjections` 快照里提取 Timeline 视图。
pub fn timeline_snapshot_from_projection_snapshot(
    snapshot: &Value,
    max_tasks: usize,
    max_reports: usize,
    now: i64,
) -> Option<WorkingMemoryTimeline> {
    let object = snapshot.as_object()?;
    let values = object.get("values")?.as_object()?;
    let timeline = values.get("timeline")?;
    timeline_snapshot_from_projection(timeline, max_tasks, max_reports, now)
}
