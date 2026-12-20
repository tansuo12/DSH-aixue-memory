// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 内置 Session 源：从即将进入步骤的消息派生唤醒事件，并把活跃 facet 投影为
//! 注意力候选。语义对照 `source.ts`。

use std::collections::HashMap;

use dao_core::cold::{collapse_whitespace, js_trim, utf16_len, utf16_prefix};
use dao_core::ledger::{
    AliasKind, FacetValue, RecordKind, RevisionRecord, Scope, UsePurpose,
};
use serde_json::Value;

use crate::error::MemoryResult;
use crate::types::{CandidateAlias, CandidateFacet, RawSignal, StepContext, WakeTrigger};
use crate::visibility::{
    VisibilityFacetSchema, VisibilityRevision, is_default_visible_revision, latest_facet_schemas,
};
use crate::wake_event::wake_event;

const MAX_PREVIEW_CHARS: usize = 32;

/// 一条消息的来源标记。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MessageSource {
    pub kind: String,
}

/// 消息内容块（本层只区分文本与其他）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageContent {
    Text(String),
    Other,
}

/// 进入步骤的一条消息。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Message {
    pub role: String,
    pub source: MessageSource,
    pub content: Vec<MessageContent>,
}

impl Message {
    pub fn from_json(value: &Value) -> Self {
        let object = match value.as_object() {
            Some(object) => object,
            None => return Self::default(),
        };
        let role = object
            .get("role")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let kind = object
            .get("source")
            .and_then(Value::as_object)
            .and_then(|source| source.get("kind"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let mut content = Vec::new();
        if let Some(blocks) = object.get("content").and_then(Value::as_array) {
            for block in blocks {
                let is_text = block
                    .as_object()
                    .and_then(|map| map.get("type"))
                    .and_then(Value::as_str)
                    == Some("text");
                let text = block
                    .as_object()
                    .and_then(|map| map.get("text"))
                    .and_then(Value::as_str);
                match (is_text, text) {
                    (true, Some(text)) => content.push(MessageContent::Text(text.to_owned())),
                    _ => content.push(MessageContent::Other),
                }
            }
        }
        Self {
            role,
            source: MessageSource { kind },
            content,
        }
    }

    pub fn user_text(text: impl Into<String>) -> Self {
        Self {
            role: "user".to_owned(),
            source: MessageSource {
                kind: "user".to_owned(),
            },
            content: vec![MessageContent::Text(text.into())],
        }
    }

    pub fn tool_text(text: impl Into<String>) -> Self {
        Self {
            role: "tool".to_owned(),
            source: MessageSource {
                kind: "tool".to_owned(),
            },
            content: vec![MessageContent::Text(text.into())],
        }
    }

    pub fn assistant_text(text: impl Into<String>) -> Self {
        Self {
            role: "assistant".to_owned(),
            source: MessageSource {
                kind: "assistant".to_owned(),
            },
            content: vec![MessageContent::Text(text.into())],
        }
    }

    pub fn recall(text: impl Into<String>) -> Self {
        Self {
            role: "user".to_owned(),
            source: MessageSource {
                kind: "dao-memory".to_owned(),
            },
            content: vec![MessageContent::Text(text.into())],
        }
    }
}

fn message_text(message: &Message) -> String {
    let joined = message
        .content
        .iter()
        .filter_map(|block| match block {
            MessageContent::Text(text) => Some(text.as_str()),
            MessageContent::Other => None,
        })
        .collect::<Vec<_>>()
        .join(" ");
    js_trim(&joined).to_owned()
}

/// 一步中选出用于唤醒的文本与来源。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeText {
    pub text: String,
    pub origin: String,
}

/// 选出最新用户文本，可选地允许工具结果文本（仅当没有更晚用户文本）。
pub fn latest_wake_text(messages: &[Message], include_tool_results: bool) -> Option<WakeText> {
    for message in messages.iter().rev() {
        if message.source.kind == "dao-memory" {
            continue;
        }
        if message.role != "user" && message.role != "tool" {
            continue;
        }
        if message.role == "tool" && !include_tool_results {
            continue;
        }
        let text = message_text(message);
        if !text.is_empty() {
            return Some(WakeText {
                origin: if message.role == "tool" {
                    "tool".to_owned()
                } else {
                    "user".to_owned()
                },
                text,
            });
        }
    }
    None
}

/// 选出最新用户撰写文本（跳过 DAO 自己注入的召回消息）。
pub fn latest_user_text(messages: &[Message]) -> Option<String> {
    latest_wake_text(messages, false).map(|selected| selected.text)
}

/// 读源给出的存储 revision 投影字段。
#[derive(Debug, Clone, PartialEq)]
pub struct SourceRevision {
    pub memory_id: String,
    pub revision_id: String,
    pub kind: RecordKind,
    pub subject_id: String,
    pub facet_id: String,
    pub object_type: Option<String>,
    pub authority: String,
    pub observed_at: i64,
    pub knower: Option<KnowerBrief>,
    pub value: Option<FacetValue>,
    pub source_refs: Option<Vec<String>>,
    pub allowed_uses: Option<Vec<UsePurpose>>,
    pub forbidden_uses: Option<Vec<UsePurpose>>,
    pub valid_from: Option<i64>,
    pub valid_to: Option<i64>,
    pub expires_at: Option<i64>,
}

/// 读源投影的 knower 摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowerBrief {
    pub knower_id: String,
    pub knower_type: String,
}

impl SourceRevision {
    /// 从账本 revision 构造投影（用于 `LedgerSource` 与测试）。
    pub fn from_record(record: &RevisionRecord, authority: &str) -> Self {
        Self {
            memory_id: record.memory_id.clone(),
            revision_id: record.revision_id.clone(),
            kind: record.kind,
            subject_id: record.subject_id.clone(),
            facet_id: record.facet_id.clone(),
            object_type: record.object_type.clone(),
            authority: authority.to_owned(),
            observed_at: record.observed_at,
            knower: record.knower.as_ref().map(|knower| KnowerBrief {
                knower_id: knower.knower_id.clone(),
                knower_type: knower.knower_type.as_str().to_owned(),
            }),
            value: Some(record.value.clone()),
            source_refs: Some(record.source_refs.clone()),
            allowed_uses: record.allowed_uses.clone(),
            forbidden_uses: record.forbidden_uses.clone(),
            valid_from: record.valid_from,
            valid_to: record.valid_to,
            expires_at: record.expires_at,
        }
    }
}

/// 读源给出的别名投影。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceAlias {
    pub text: String,
    pub lang: String,
    pub kind: AliasKind,
    pub facet_key: String,
}

/// 一条活跃条目及其活跃名称。
#[derive(Debug, Clone, PartialEq)]
pub struct SourceEntry {
    pub revision: SourceRevision,
    pub aliases: Option<Vec<SourceAlias>>,
}

/// 内置源需要的只读存储接口。
pub trait SourceStore {
    fn list_active(&self, scope: &Scope, limit: usize) -> MemoryResult<Vec<SourceEntry>>;

    /// 返回 `None` 表示读源不提供 facet-schema 表面；`Some(Err(_))` 表示查询失败
    /// （带类型 revision 按 fail-closed 隐藏）。
    fn list_facet_schemas(
        &self,
        _scope: &Scope,
        _object_type: &str,
    ) -> Option<MemoryResult<Vec<VisibilityFacetSchema>>> {
        None
    }

    /// 读源是否暴露 facet-schema 表面（默认 `false`，与 TS 可选方法缺失等价）。
    fn has_facet_schemas(&self) -> bool {
        false
    }
}

impl SourceRevision {
    /// 一个 revision 是否可以在给定时刻被读取（与 store `isLiveAt` 一致）。
    pub fn is_live_at(&self, at: i64) -> bool {
        let start = self.valid_from.unwrap_or(self.observed_at);
        if start > at {
            return false;
        }
        if let Some(valid_to) = self.valid_to
            && valid_to <= at
        {
            return false;
        }
        if let Some(expires_at) = self.expires_at
            && expires_at <= at
        {
            return false;
        }
        true
    }
}

/// 一条 revision 是否可服务指定用途（对照 store `isUseAllowed`）。
pub fn is_use_allowed(revision: &SourceRevision, purpose: UsePurpose) -> bool {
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

fn js_number_text(number: f64) -> String {
    if number == 0.0 {
        return "0".to_owned();
    }
    if number.fract() == 0.0 && number.abs() < 9.0e15 {
        return (number as i64).to_string();
    }
    format!("{number}")
}

/// 把一个存储值格式化为有界单行预览（语义对照 `source.ts::previewOfValue`）。
pub fn preview_of_value(value: &FacetValue) -> Option<String> {
    let (text, abbreviate) = match value {
        FacetValue::Text { text } => (text.clone(), true),
        FacetValue::Number { number, unit } => {
            (format!("{} {}", js_number_text(*number), unit), false)
        }
        FacetValue::Boolean { boolean } => (boolean.to_string(), false),
        FacetValue::Enum { value } => (value.clone(), false),
        FacetValue::Ref { reference } => {
            let segment = reference
                .split(['\\', '/', ':'])
                .filter(|part| !part.is_empty())
                .next_back()
                .unwrap_or(reference.as_str());
            (segment.to_owned(), true)
        }
    };
    let collapsed = collapse_whitespace(&text)
        .chars()
        .map(|ch| match ch {
            '<' | '>' | '[' | ']' => ' ',
            other => other,
        })
        .collect::<String>();
    let collapsed = js_trim(&collapsed).to_owned();
    if collapsed.is_empty() {
        return None;
    }
    let clipped = if utf16_len(&collapsed) <= MAX_PREVIEW_CHARS - 1 {
        collapsed
    } else {
        utf16_prefix(&collapsed, MAX_PREVIEW_CHARS - 1).to_owned()
    };
    Some(if abbreviate {
        format!("{clipped}\u{2026}")
    } else {
        clipped
    })
}

fn conflict_key(revision: &SourceRevision) -> String {
    let base = format!(
        "{}\u{0000}{}",
        revision.subject_id, revision.facet_id
    );
    if revision.kind != RecordKind::Score {
        return base;
    }
    let knower_id = revision
        .knower
        .as_ref()
        .map(|knower| knower.knower_id.as_str())
        .unwrap_or("");
    let knower_type = revision
        .knower
        .as_ref()
        .map(|knower| knower.knower_type.as_str())
        .unwrap_or("");
    format!("{base}\u{0000}score\u{0000}{knower_id}\u{0000}{knower_type}")
}

/// 把活跃条目投影成候选 facet，并标记同冲突键的并行视图。
pub fn project_candidates(entries: &[SourceEntry]) -> Vec<CandidateFacet> {
    let mut conflicts: HashMap<String, bool> = HashMap::new();
    for entry in entries {
        let key = conflict_key(&entry.revision);
        let existed = conflicts.contains_key(&key);
        conflicts.insert(key, existed);
    }
    entries
        .iter()
        .map(|entry| {
            let revision = &entry.revision;
            let conflict = conflicts
                .get(&conflict_key(revision))
                .copied()
                .unwrap_or(false);
            let preview = match revision.kind {
                RecordKind::Score | RecordKind::Derived => None,
                _ => revision.value.as_ref().and_then(preview_of_value),
            };
            let aliases: Vec<CandidateAlias> = entry
                .aliases
                .iter()
                .flatten()
                .map(|alias| CandidateAlias {
                    text: alias.text.clone(),
                    lang: alias.lang.clone(),
                    kind: alias.kind,
                    side: if alias.facet_key.is_empty() {
                        crate::types::AliasSide::Object
                    } else {
                        crate::types::AliasSide::Facet
                    },
                })
                .collect();
            CandidateFacet {
                memory_id: revision.memory_id.clone(),
                revision_id: revision.revision_id.clone(),
                kind: revision.kind,
                object_id: revision.subject_id.clone(),
                facet: revision.facet_id.clone(),
                observed_at: revision.observed_at,
                valid_from: revision.valid_from,
                valid_to: revision.valid_to,
                authority: revision.authority.clone(),
                conflict: Some(conflict),
                knower_id: revision.knower.as_ref().map(|k| k.knower_id.clone()),
                knower_type: revision.knower.as_ref().map(|k| k.knower_type.clone()),
                source_refs: revision.source_refs.clone(),
                preview,
                aliases: if aliases.is_empty() {
                    None
                } else {
                    Some(aliases)
                },
                signals: None,
            }
        })
        .collect()
}

/// 内置 Session 源的构造选项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSourceOptions {
    pub scope: Scope,
    pub hot_limit: usize,
    pub include_tool_results: bool,
}

impl SessionSourceOptions {
    pub fn new(scope: Scope, hot_limit: usize) -> Self {
        Self {
            scope,
            hot_limit,
            include_tool_results: false,
        }
    }
}

/// 内置 Session 源。
pub struct SessionSource<'a, S: SourceStore + ?Sized> {
    store: &'a S,
    options: SessionSourceOptions,
}

/// 创建一个从步骤文本唤醒的内置源（只读；不写盘）。
pub fn create_session_source<'a, S: SourceStore + ?Sized>(
    store: &'a S,
    options: SessionSourceOptions,
) -> SessionSource<'a, S> {
    SessionSource { store, options }
}

impl<S: SourceStore + ?Sized> SessionSource<'_, S> {
    pub fn wake(&self, step: &StepContext) -> Option<WakeTrigger> {
        let selected = latest_wake_text(&step.messages, self.options.include_tool_results)?;
        let mut event = wake_event(RawSignal {
            channel: if selected.origin == "tool" {
                "tools/result".to_owned()
            } else {
                "agent/pre-step".to_owned()
            },
            object_ids: Vec::new(),
            text: Some(selected.text.clone()),
            at: step.at,
        });
        if event.terms.is_empty() {
            return None;
        }
        event.origin = Some(selected.origin.clone());
        let listed = self
            .store
            .list_active(&self.options.scope, self.options.hot_limit);
        let entries = match listed {
            Ok(entries) => entries,
            Err(_) => Vec::new(),
        };
        let schema_surface = self.store.has_facet_schemas();
        let mut schemas_by_type: HashMap<String, Option<HashMap<String, VisibilityFacetSchema>>> =
            HashMap::new();
        let mut visible_entries = Vec::new();
        for entry in entries {
            if !is_use_allowed(&entry.revision, UsePurpose::Recall) {
                continue;
            }
            let visible = match (schema_surface, entry.revision.object_type.as_deref()) {
                (false, _) | (_, None) => true,
                (true, Some(object_type)) => {
                    if !schemas_by_type.contains_key(object_type) {
                        let listed = self
                            .store
                            .list_facet_schemas(&self.options.scope, object_type);
                        let schemas = match listed {
                            Some(Ok(values)) => Some(latest_facet_schemas(&values)),
                            Some(Err(_)) | None => None,
                        };
                        schemas_by_type.insert(object_type.to_owned(), schemas);
                    }
                    let revision = VisibilityRevision {
                        facet_id: entry.revision.facet_id.clone(),
                        object_type: entry.revision.object_type.clone(),
                    };
                    is_default_visible_revision(
                        &revision,
                        schemas_by_type
                            .get(object_type)
                            .and_then(Option::as_ref),
                    )
                }
            };
            if visible {
                visible_entries.push(entry);
            }
        }
        Some(WakeTrigger {
            event,
            action_terms: Vec::new(),
            candidates: project_candidates(&visible_entries),
        })
    }
}



impl<S: SourceStore + ?Sized> crate::service::DaoMemorySource for SessionSource<'_, S> {
    fn wake(&self, step: &StepContext) -> Option<WakeTrigger> {
        SessionSource::wake(self, step)
    }
}
