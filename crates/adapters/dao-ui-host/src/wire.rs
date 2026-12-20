// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! T-C02 冻结的 47 个 wire 类型（22 interface + 25 type），逐字段对齐 §3.2。
//!
//! 所有类型均为具名 Rust 类型；序列化形状与契约 camelCase 字段一致。

use dao_core::cold::{sha256_hex, utf16_len};
use dao_core::ledger::{AliasKind, FacetValue};
use serde_json::{Map, Value, json};

use crate::constants::{TAG_LIMIT, TAG_MAX_CHARS};
use crate::error::{UiError, UiLocalErrorCode, UiResult};

/// 47 个 wire 类型的名称全集（顺序与 T-C02 §3.1 表格一致）。
pub const WIRE_TYPE_NAMES: [&str; 47] = [
    "WakeTelemetryView",
    "MemoryValue",
    "CandidateView",
    "MemoryView",
    "MemoryDraft",
    "PanelRefusal",
    "CandidateList",
    "ConfirmResult",
    "VectorIndexRebuildResult",
    "RuntimeEmbedding",
    "RuntimeInfoResult",
    "MemoryPage",
    "MemoryList",
    "MemoryMutation",
    "MemoryMutationResult",
    "EmbeddingTestResult",
    "EmbeddingTestDraft",
    "BatchItemResult",
    "BatchResult",
    "TagCount",
    "TagList",
    "TagMutationOutcome",
    "AliasView",
    "AliasList",
    "AliasRetireResult",
    "AliasBackfillResult",
    "ReviewAlert",
    "ReviewAlertResult",
    "WakeTelemetryResult",
    "ForgettingProposalView",
    "ForgettingProposalList",
    "ForgettingConfirmationValue",
    "ForgettingConfirmResult",
    "ForgettingDismissResult",
    "P2StatusView",
    "P2StatusResult",
    "DreamProposalView",
    "P2DreamList",
    "P2DreamResult",
    "P2DreamDraft",
    "ExperienceFeedbackKindView",
    "P2FeedbackDraft",
    "ExperienceFeedbackView",
    "P2FeedbackResult",
    "P2MaintenanceOutcomeView",
    "P2MaintenanceResult",
    "TagMutationResult",
];

fn input_invalid(detail: impl Into<String>) -> UiError {
    UiError::input_invalid(detail)
}

fn object<'a>(value: &'a Value, path: &str) -> UiResult<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| input_invalid(format!("{path} must be an object")))
}

fn string_in(value: &Value, path: &str) -> UiResult<String> {
    value
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| input_invalid(format!("{path} must be a string")))
}

fn need_string(object: &Map<String, Value>, key: &str, path: &str) -> UiResult<String> {
    let value = object
        .get(key)
        .ok_or_else(|| input_invalid(format!("{path}.{key} is required")))?;
    string_in(value, &format!("{path}.{key}"))
}

fn opt_string(object: &Map<String, Value>, key: &str, path: &str) -> UiResult<Option<String>> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => Ok(Some(string_in(value, &format!("{path}.{key}"))?)),
    }
}

fn need_bool(object: &Map<String, Value>, key: &str, path: &str) -> UiResult<bool> {
    object
        .get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| input_invalid(format!("{path}.{key} must be a boolean")))
}

fn need_f64(object: &Map<String, Value>, key: &str, path: &str) -> UiResult<f64> {
    object
        .get(key)
        .and_then(Value::as_f64)
        .filter(|number| number.is_finite())
        .ok_or_else(|| input_invalid(format!("{path}.{key} must be a finite number")))
}

fn string_array(value: &Value, path: &str) -> UiResult<Vec<String>> {
    let items = value
        .as_array()
        .ok_or_else(|| input_invalid(format!("{path} must be an array")))?;
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        out.push(string_in(item, &format!("{path}[{index}]"))?);
    }
    Ok(out)
}

fn string_list_json(values: &[String]) -> Value {
    Value::Array(values.iter().map(|item| Value::String(item.clone())).collect())
}

fn put_str(map: &mut Map<String, Value>, key: &str, value: &str) {
    map.insert(key.to_owned(), Value::String(value.to_owned()));
}

fn put_opt_str(map: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        put_str(map, key, value);
    }
}

/// JS 风格数值：整数值输出为整数，其余输出为浮点。
pub fn json_number(number: f64) -> Value {
    if !number.is_finite() {
        return Value::Null;
    }
    if number.fract() == 0.0
        && number >= i64::MIN as f64
        && number <= i64::MAX as f64
        && number.abs() < 9.0e15
    {
        Value::from(number as i64)
    } else {
        Value::from(number)
    }
}

/// JS 风格数字文本（用于 `JSON.stringify(value)` 规范化）。
pub fn js_number_text(number: f64) -> String {
    if number == 0.0 {
        return "0".to_owned();
    }
    if number.fract() == 0.0 && number.abs() < 9.0e15 {
        return (number as i64).to_string();
    }
    format!("{number}")
}

// ---------------------------------------------------------------------------
// PanelRefusal（47 类型之一）
// ---------------------------------------------------------------------------

/// 负载层拒绝信封：`{"ok":false,"code":"..."}`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelRefusal {
    pub code: String,
}

impl PanelRefusal {
    pub fn new(code: impl Into<String>) -> Self {
        Self { code: code.into() }
    }

    pub fn from_error(error: &UiError) -> Self {
        Self::new(error.code_str())
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("ok".to_owned(), Value::Bool(false));
        put_str(&mut map, "code", &self.code);
        Value::Object(map)
    }

    pub fn from_json(value: &Value) -> UiResult<Self> {
        let object = object(value, "PanelRefusal")?;
        if object.get("ok").and_then(Value::as_bool) != Some(false) {
            return Err(input_invalid("PanelRefusal.ok must be false"));
        }
        Ok(Self {
            code: need_string(object, "code", "PanelRefusal")?,
        })
    }
}

// ---------------------------------------------------------------------------
// MemoryValue
// ---------------------------------------------------------------------------

/// 可编辑值形状（5 分支判别联合，T-C02 §3.2）。
#[derive(Debug, Clone, PartialEq)]
pub enum MemoryValue {
    Text { text: String },
    Number { number: f64, unit: String },
    Boolean { boolean: bool },
    Enum { value: String },
    Ref { reference: String },
}

impl MemoryValue {
    /// 解析并校验 UI 边界：text 1–4096、number 有限、unit 1–64、enum 1–128、ref 1–512。
    pub fn from_json(value: &Value) -> UiResult<Self> {
        let object = object(value, "value")?;
        let tag = need_string(object, "type", "value")?;
        match tag.as_str() {
            "text" => {
                let text = need_string(object, "text", "value")?;
                let length = utf16_len(&text);
                if !(1..=4096).contains(&length) {
                    return Err(input_invalid("value.text must have length 1..=4096"));
                }
                Ok(Self::Text { text })
            }
            "number" => {
                let number = need_f64(object, "number", "value")?;
                let unit = need_string(object, "unit", "value")?;
                let length = utf16_len(&unit);
                if !(1..=64).contains(&length) {
                    return Err(input_invalid("value.unit must have length 1..=64"));
                }
                Ok(Self::Number { number, unit })
            }
            "boolean" => Ok(Self::Boolean {
                boolean: need_bool(object, "boolean", "value")?,
            }),
            "enum" => {
                let enum_value = need_string(object, "value", "value")?;
                let length = utf16_len(&enum_value);
                if !(1..=128).contains(&length) {
                    return Err(input_invalid("value.value must have length 1..=128"));
                }
                Ok(Self::Enum { value: enum_value })
            }
            "ref" => {
                let reference = need_string(object, "ref", "value")?;
                let length = utf16_len(&reference);
                if !(1..=512).contains(&length) {
                    return Err(input_invalid("value.ref must have length 1..=512"));
                }
                Ok(Self::Ref { reference })
            }
            _ => Err(input_invalid("value.type must be text, number, boolean, enum or ref")),
        }
    }

    /// 从账本 `FacetValue` 投影。
    pub fn from_facet_value(value: &FacetValue) -> Self {
        match value {
            FacetValue::Text { text } => Self::Text { text: text.clone() },
            FacetValue::Number { number, unit } => Self::Number {
                number: *number,
                unit: unit.clone(),
            },
            FacetValue::Boolean { boolean } => Self::Boolean { boolean: *boolean },
            FacetValue::Enum { value } => Self::Enum { value: value.clone() },
            FacetValue::Ref { reference } => Self::Ref {
                reference: reference.clone(),
            },
        }
    }

    /// 转回账本 `FacetValue`。
    pub fn to_facet_value(&self) -> FacetValue {
        match self {
            Self::Text { text } => FacetValue::Text { text: text.clone() },
            Self::Number { number, unit } => FacetValue::Number {
                number: *number,
                unit: unit.clone(),
            },
            Self::Boolean { boolean } => FacetValue::Boolean { boolean: *boolean },
            Self::Enum { value } => FacetValue::Enum { value: value.clone() },
            Self::Ref { reference } => FacetValue::Ref {
                reference: reference.clone(),
            },
        }
    }

    /// 契约 camelCase 判别联合 JSON。
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        match self {
            Self::Text { text } => {
                put_str(&mut map, "type", "text");
                put_str(&mut map, "text", text);
            }
            Self::Number { number, unit } => {
                put_str(&mut map, "type", "number");
                map.insert("number".to_owned(), json_number(*number));
                put_str(&mut map, "unit", unit);
            }
            Self::Boolean { boolean } => {
                put_str(&mut map, "type", "boolean");
                map.insert("boolean".to_owned(), Value::Bool(*boolean));
            }
            Self::Enum { value } => {
                put_str(&mut map, "type", "enum");
                put_str(&mut map, "value", value);
            }
            Self::Ref { reference } => {
                put_str(&mut map, "type", "ref");
                put_str(&mut map, "ref", reference);
            }
        }
        Value::Object(map)
    }

    /// 固定字段顺序的 `JSON.stringify(value)` 等价文本（GAP-08 / DEC-09 待裁定）。
    pub fn canonical_json(&self) -> String {
        match self {
            Self::Text { text } => format!(
                "{{\"type\":\"text\",\"text\":{}}}",
                serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_owned())
            ),
            Self::Number { number, unit } => format!(
                "{{\"type\":\"number\",\"number\":{},\"unit\":{}}}",
                js_number_text(*number),
                serde_json::to_string(unit).unwrap_or_else(|_| "\"\"".to_owned())
            ),
            Self::Boolean { boolean } => {
                format!("{{\"type\":\"boolean\",\"boolean\":{boolean}}}")
            }
            Self::Enum { value } => format!(
                "{{\"type\":\"enum\",\"value\":{}}}",
                serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_owned())
            ),
            Self::Ref { reference } => format!(
                "{{\"type\":\"ref\",\"ref\":{}}}",
                serde_json::to_string(reference).unwrap_or_else(|_| "\"\"".to_owned())
            ),
        }
    }

    /// `sha256(JSON.stringify(value))`。
    pub fn content_hash(&self) -> String {
        sha256_hex(self.canonical_json().as_bytes())
    }
}

// ---------------------------------------------------------------------------
// 视图类型
// ---------------------------------------------------------------------------

/// 唤醒计数器投影（只投影 3 项）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WakeTelemetryView {
    pub wakes: u64,
    pub fallback_rate: f64,
    pub embedding_calls: u64,
}

impl WakeTelemetryView {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("wakes".to_owned(), Value::from(self.wakes));
        map.insert("fallbackRate".to_owned(), json_number(self.fallback_rate));
        map.insert("embeddingCalls".to_owned(), Value::from(self.embedding_calls));
        Value::Object(map)
    }
}

/// 候选项行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateView {
    pub status: String,
    pub memory_id: String,
    pub revision_id: String,
    pub generation: i64,
    pub subject_id: String,
    pub facet_id: String,
    pub kind: String,
    pub authority: String,
    pub preview: String,
    pub change_reason: String,
    pub source_refs: Vec<String>,
    pub observed_at: i64,
    pub recorded_at: i64,
    pub tags: Vec<String>,
}

impl CandidateView {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "status", &self.status);
        put_str(&mut map, "memoryId", &self.memory_id);
        put_str(&mut map, "revisionId", &self.revision_id);
        map.insert("generation".to_owned(), Value::from(self.generation));
        put_str(&mut map, "subjectId", &self.subject_id);
        put_str(&mut map, "facetId", &self.facet_id);
        put_str(&mut map, "kind", &self.kind);
        put_str(&mut map, "authority", &self.authority);
        put_str(&mut map, "preview", &self.preview);
        put_str(&mut map, "changeReason", &self.change_reason);
        map.insert("sourceRefs".to_owned(), string_list_json(&self.source_refs));
        map.insert("observedAt".to_owned(), Value::from(self.observed_at));
        map.insert("recordedAt".to_owned(), Value::from(self.recorded_at));
        map.insert("tags".to_owned(), string_list_json(&self.tags));
        Value::Object(map)
    }
}

/// 活动记忆行。
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryView {
    pub memory_id: String,
    pub revision_id: String,
    pub generation: i64,
    pub status: String,
    pub subject_id: String,
    pub facet_id: String,
    pub kind: String,
    pub authority: String,
    pub value: MemoryValue,
    pub preview: String,
    pub change_reason: String,
    pub observed_at: i64,
    pub recorded_at: i64,
    pub tags: Vec<String>,
}

impl MemoryView {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "memoryId", &self.memory_id);
        put_str(&mut map, "revisionId", &self.revision_id);
        map.insert("generation".to_owned(), Value::from(self.generation));
        put_str(&mut map, "status", &self.status);
        put_str(&mut map, "subjectId", &self.subject_id);
        put_str(&mut map, "facetId", &self.facet_id);
        put_str(&mut map, "kind", &self.kind);
        put_str(&mut map, "authority", &self.authority);
        map.insert("value".to_owned(), self.value.to_json());
        put_str(&mut map, "preview", &self.preview);
        put_str(&mut map, "changeReason", &self.change_reason);
        map.insert("observedAt".to_owned(), Value::from(self.observed_at));
        map.insert("recordedAt".to_owned(), Value::from(self.recorded_at));
        map.insert("tags".to_owned(), string_list_json(&self.tags));
        Value::Object(map)
    }
}

/// 新建/编辑入参。
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryDraft {
    pub subject_id: String,
    pub facet_id: String,
    pub kind: String,
    pub value: MemoryValue,
    pub change_reason: String,
    pub tags: Vec<String>,
}

fn normalize_tags(value: &Value) -> UiResult<Vec<String>> {
    let raw = string_array(value, "draft.tags")?;
    if raw.len() > TAG_LIMIT {
        return Err(input_invalid("draft.tags must have at most 8 items"));
    }
    let mut normalized: Vec<String> = Vec::new();
    for item in raw {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        if utf16_len(trimmed) > TAG_MAX_CHARS {
            return Err(input_invalid("draft tag must have at most 32 characters"));
        }
        if !normalized.iter().any(|existing| existing == trimmed) {
            normalized.push(trimmed.to_owned());
        }
    }
    Ok(normalized)
}

impl MemoryDraft {
    /// 解析并校验 `MemoryDraft`（trim 后 subjectId/facetId 1–128、changeReason 1–256、tags ≤8 且 ≤32）。
    pub fn from_json(value: &Value) -> UiResult<Self> {
        let object = object(value, "draft")?;
        let subject_id = need_string(object, "subjectId", "draft")?;
        let subject_id = subject_id.trim().to_owned();
        if subject_id.is_empty() || utf16_len(&subject_id) > 128 {
            return Err(input_invalid("draft.subjectId must have length 1..=128"));
        }
        let facet_id = need_string(object, "facetId", "draft")?;
        let facet_id = facet_id.trim().to_owned();
        if facet_id.is_empty() || utf16_len(&facet_id) > 128 {
            return Err(input_invalid("draft.facetId must have length 1..=128"));
        }
        let kind = need_string(object, "kind", "draft")?;
        if !matches!(kind.as_str(), "observation" | "claim") {
            return Err(input_invalid("draft.kind must be observation or claim"));
        }
        let value = MemoryValue::from_json(
            object
                .get("value")
                .ok_or_else(|| input_invalid("draft.value is required"))?,
        )?;
        let change_reason = need_string(object, "changeReason", "draft")?;
        let change_reason = change_reason.trim().to_owned();
        if change_reason.is_empty() || utf16_len(&change_reason) > 256 {
            return Err(input_invalid("draft.changeReason must have length 1..=256"));
        }
        let tags = match object.get("tags") {
            None => Vec::new(),
            Some(value) => normalize_tags(value)?,
        };
        Ok(Self {
            subject_id,
            facet_id,
            kind,
            value,
            change_reason,
            tags,
        })
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "subjectId", &self.subject_id);
        put_str(&mut map, "facetId", &self.facet_id);
        put_str(&mut map, "kind", &self.kind);
        map.insert("value".to_owned(), self.value.to_json());
        put_str(&mut map, "changeReason", &self.change_reason);
        map.insert("tags".to_owned(), string_list_json(&self.tags));
        Value::Object(map)
    }
}

/// 已生效 embedding 路由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeEmbedding {
    pub enabled: bool,
    pub provider: String,
    pub model: String,
    pub dimensions: i64,
    pub base_url: String,
}

impl RuntimeEmbedding {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            provider: String::new(),
            model: String::new(),
            dimensions: 0,
            base_url: String::new(),
        }
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("enabled".to_owned(), Value::Bool(self.enabled));
        put_str(&mut map, "provider", &self.provider);
        put_str(&mut map, "model", &self.model);
        map.insert("dimensions".to_owned(), Value::from(self.dimensions));
        put_str(&mut map, "baseUrl", &self.base_url);
        Value::Object(map)
    }
}

/// 一页活动记忆。
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryPage {
    pub memories: Vec<MemoryView>,
    pub total: usize,
    pub has_more: Option<bool>,
}

impl MemoryPage {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert(
            "memories".to_owned(),
            Value::Array(self.memories.iter().map(MemoryView::to_json).collect()),
        );
        map.insert("total".to_owned(), Value::from(self.total));
        if let Some(has_more) = self.has_more {
            map.insert("hasMore".to_owned(), Value::Bool(has_more));
        }
        Value::Object(map)
    }
}

/// 写入身份。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryMutation {
    pub memory_id: String,
    pub revision_id: String,
    pub generation: i64,
}

impl MemoryMutation {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "memoryId", &self.memory_id);
        put_str(&mut map, "revisionId", &self.revision_id);
        map.insert("generation".to_owned(), Value::from(self.generation));
        Value::Object(map)
    }
}

/// 批量单项结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchItemResult {
    pub memory_id: String,
    pub ok: bool,
    pub code: Option<String>,
}

impl BatchItemResult {
    pub fn success(memory_id: impl Into<String>) -> Self {
        Self {
            memory_id: memory_id.into(),
            ok: true,
            code: None,
        }
    }

    pub fn failure(memory_id: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            memory_id: memory_id.into(),
            ok: false,
            code: Some(code.into()),
        }
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "memoryId", &self.memory_id);
        map.insert("ok".to_owned(), Value::Bool(self.ok));
        put_opt_str(&mut map, "code", self.code.as_deref());
        Value::Object(map)
    }
}

/// 标签及计数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagCount {
    pub tag: String,
    pub count: usize,
}

impl TagCount {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "tag", &self.tag);
        map.insert("count".to_owned(), Value::from(self.count));
        Value::Object(map)
    }
}

/// 标签改写结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagMutationOutcome {
    pub updated: usize,
    pub failed: Vec<BatchItemResult>,
}

impl TagMutationOutcome {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("updated".to_owned(), Value::from(self.updated));
        map.insert(
            "failed".to_owned(),
            Value::Array(self.failed.iter().map(BatchItemResult::to_json).collect()),
        );
        Value::Object(map)
    }
}

/// 一个 facet 的唤醒名。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasView {
    pub subject_id: String,
    pub facet_id: String,
    pub text: String,
    pub lang: String,
    pub kind: String,
    pub status: String,
    pub change_reason: String,
    pub created_at: i64,
}

impl AliasView {
    pub fn kind_of(kind: AliasKind) -> &'static str {
        match kind {
            AliasKind::Pref => "preferred",
            AliasKind::Alt => "alternative",
            AliasKind::Translit => "transliteration",
            AliasKind::Hidden => "hidden",
        }
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "subjectId", &self.subject_id);
        put_str(&mut map, "facetId", &self.facet_id);
        put_str(&mut map, "text", &self.text);
        put_str(&mut map, "lang", &self.lang);
        put_str(&mut map, "kind", &self.kind);
        put_str(&mut map, "status", &self.status);
        put_str(&mut map, "changeReason", &self.change_reason);
        map.insert("createdAt".to_owned(), Value::from(self.created_at));
        Value::Object(map)
    }
}

/// 评审队列告警。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReviewAlert {
    pub count: usize,
    pub threshold: i64,
    pub alert: bool,
}

impl ReviewAlert {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("count".to_owned(), Value::from(self.count));
        map.insert("threshold".to_owned(), Value::from(self.threshold));
        map.insert("alert".to_owned(), Value::Bool(self.alert));
        Value::Object(map)
    }
}

/// 遗忘提议视图。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgettingProposalView {
    pub proposal_id: String,
    pub memory_id: String,
    pub revision_id: String,
    pub subject_id: String,
    pub facet_id: String,
    pub kind: String,
    pub action: String,
    pub reason: String,
    pub requires_consent: bool,
    pub created_at: i64,
}

impl ForgettingProposalView {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "proposalId", &self.proposal_id);
        put_str(&mut map, "memoryId", &self.memory_id);
        put_str(&mut map, "revisionId", &self.revision_id);
        put_str(&mut map, "subjectId", &self.subject_id);
        put_str(&mut map, "facetId", &self.facet_id);
        put_str(&mut map, "kind", &self.kind);
        put_str(&mut map, "action", &self.action);
        put_str(&mut map, "reason", &self.reason);
        map.insert("requiresConsent".to_owned(), Value::Bool(self.requires_consent));
        map.insert("createdAt".to_owned(), Value::from(self.created_at));
        Value::Object(map)
    }
}

/// 遗忘执行结果值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgettingConfirmationValue {
    pub proposal_id: String,
    pub action: String,
    pub memory_id: String,
    pub revision_id: Option<String>,
    pub purged: Option<usize>,
}

impl ForgettingConfirmationValue {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "proposalId", &self.proposal_id);
        put_str(&mut map, "action", &self.action);
        put_str(&mut map, "memoryId", &self.memory_id);
        put_opt_str(&mut map, "revisionId", self.revision_id.as_deref());
        if let Some(purged) = self.purged {
            map.insert("purged".to_owned(), Value::from(purged));
        }
        Value::Object(map)
    }
}

/// P2 可计数状态（10 项）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct P2StatusView {
    pub context_nodes: usize,
    pub semantic_nodes: usize,
    pub measures: usize,
    pub score_history: usize,
    pub score_distributions: usize,
    pub cognition_profiles: usize,
    pub decision_steps: usize,
    pub feedback: usize,
    pub pending_dreams: usize,
    pub approved_dreams: usize,
}

impl P2StatusView {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("contextNodes".to_owned(), Value::from(self.context_nodes));
        map.insert("semanticNodes".to_owned(), Value::from(self.semantic_nodes));
        map.insert("measures".to_owned(), Value::from(self.measures));
        map.insert("scoreHistory".to_owned(), Value::from(self.score_history));
        map.insert(
            "scoreDistributions".to_owned(),
            Value::from(self.score_distributions),
        );
        map.insert(
            "cognitionProfiles".to_owned(),
            Value::from(self.cognition_profiles),
        );
        map.insert("decisionSteps".to_owned(), Value::from(self.decision_steps));
        map.insert("feedback".to_owned(), Value::from(self.feedback));
        map.insert("pendingDreams".to_owned(), Value::from(self.pending_dreams));
        map.insert("approvedDreams".to_owned(), Value::from(self.approved_dreams));
        Value::Object(map)
    }
}

/// 梦提议视图。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DreamProposalView {
    pub proposal_id: String,
    pub summary: String,
    pub source_revisions: Vec<String>,
    pub status: String,
    pub created_at: i64,
}

impl DreamProposalView {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "proposalId", &self.proposal_id);
        put_str(&mut map, "summary", &self.summary);
        map.insert(
            "sourceRevisions".to_owned(),
            string_list_json(&self.source_revisions),
        );
        put_str(&mut map, "status", &self.status);
        map.insert("createdAt".to_owned(), Value::from(self.created_at));
        Value::Object(map)
    }
}

/// 经验反馈类别（5 字面量）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExperienceFeedbackKindView {
    Correction,
    Reinforcement,
    Preference,
    Warning,
    Procedure,
}

impl ExperienceFeedbackKindView {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Correction => "correction",
            Self::Reinforcement => "reinforcement",
            Self::Preference => "preference",
            Self::Warning => "warning",
            Self::Procedure => "procedure",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "correction" => Some(Self::Correction),
            "reinforcement" => Some(Self::Reinforcement),
            "preference" => Some(Self::Preference),
            "warning" => Some(Self::Warning),
            "procedure" => Some(Self::Procedure),
            _ => None,
        }
    }

    pub fn to_json(self) -> Value {
        Value::String(self.as_str().to_owned())
    }
}

/// 已记录反馈。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExperienceFeedbackView {
    pub kind: ExperienceFeedbackKindView,
    pub subject_id: String,
    pub body: String,
    pub created_at: i64,
}

impl ExperienceFeedbackView {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "kind", self.kind.as_str());
        put_str(&mut map, "subjectId", &self.subject_id);
        put_str(&mut map, "body", &self.body);
        map.insert("createdAt".to_owned(), Value::from(self.created_at));
        Value::Object(map)
    }
}

/// 维护结果（ran/skipped/failed）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct P2MaintenanceOutcomeView {
    pub ran: Vec<String>,
    pub skipped: Vec<String>,
    pub failed: Vec<(String, String)>,
}

impl P2MaintenanceOutcomeView {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("ran".to_owned(), string_list_json(&self.ran));
        map.insert("skipped".to_owned(), string_list_json(&self.skipped));
        let failed = self
            .failed
            .iter()
            .map(|(kind, error)| {
                let mut entry = Map::new();
                put_str(&mut entry, "kind", kind);
                put_str(&mut entry, "error", error);
                Value::Object(entry)
            })
            .collect();
        map.insert("failed".to_owned(), Value::Array(failed));
        Value::Object(map)
    }
}

// ---------------------------------------------------------------------------
// 入参类型
// ---------------------------------------------------------------------------

/// 未保存的探针草稿（16 字段全可选）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmbeddingTestDraft {
    pub provider: Option<String>,
    pub model: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub api_key_env: Option<String>,
    pub dimensions: Option<i64>,
    pub batch_size: Option<i64>,
    pub timeout_ms: Option<i64>,
    pub max_retries: Option<i64>,
    pub retry_base_delay_ms: Option<f64>,
    pub cache_max_entries: Option<i64>,
    pub cache_ttl_ms: Option<f64>,
    pub normalize: Option<bool>,
    pub truncate: Option<String>,
    pub azure_deployment: Option<String>,
    pub azure_api_version: Option<String>,
}

const EMBEDDING_DRAFT_KEYS: [&str; 16] = [
    "provider",
    "model",
    "baseUrl",
    "apiKey",
    "apiKeyEnv",
    "dimensions",
    "batchSize",
    "timeoutMs",
    "maxRetries",
    "retryBaseDelayMs",
    "cacheMaxEntries",
    "cacheTtlMs",
    "normalize",
    "truncate",
    "azureDeployment",
    "azureApiVersion",
];

fn opt_i64(object: &Map<String, Value>, key: &str, path: &str) -> UiResult<Option<i64>> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => {
            if let Some(value) = number.as_i64() {
                Ok(Some(value))
            } else if let Some(value) = number.as_u64() {
                i64::try_from(value)
                    .map(Some)
                    .map_err(|_| input_invalid(format!("{path}.{key} is too large")))
            } else {
                Err(input_invalid(format!("{path}.{key} must be an integer")))
            }
        }
        Some(_) => Err(input_invalid(format!("{path}.{key} must be an integer"))),
    }
}

fn opt_f64(object: &Map<String, Value>, key: &str, path: &str) -> UiResult<Option<f64>> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_f64()
            .filter(|number| number.is_finite())
            .map(Some)
            .ok_or_else(|| input_invalid(format!("{path}.{key} must be a finite number"))),
    }
}

impl EmbeddingTestDraft {
    /// 解析 16 个全可选字段（拒绝未知键）。
    pub fn from_json(value: &Value) -> UiResult<Self> {
        let object = object(value, "draft")?;
        for key in object.keys() {
            if !EMBEDDING_DRAFT_KEYS.contains(&key.as_str()) {
                return Err(input_invalid(format!("draft.{key} is not an embedding draft field")));
            }
        }
        Ok(Self {
            provider: opt_string(object, "provider", "draft")?,
            model: opt_string(object, "model", "draft")?,
            base_url: opt_string(object, "baseUrl", "draft")?,
            api_key: opt_string(object, "apiKey", "draft")?,
            api_key_env: opt_string(object, "apiKeyEnv", "draft")?,
            dimensions: opt_i64(object, "dimensions", "draft")?,
            batch_size: opt_i64(object, "batchSize", "draft")?,
            timeout_ms: opt_i64(object, "timeoutMs", "draft")?,
            max_retries: opt_i64(object, "maxRetries", "draft")?,
            retry_base_delay_ms: opt_f64(object, "retryBaseDelayMs", "draft")?,
            cache_max_entries: opt_i64(object, "cacheMaxEntries", "draft")?,
            cache_ttl_ms: opt_f64(object, "cacheTtlMs", "draft")?,
            normalize: match object.get("normalize") {
                None | Some(Value::Null) => None,
                Some(Value::Bool(value)) => Some(*value),
                Some(_) => return Err(input_invalid("draft.normalize must be a boolean")),
            },
            truncate: opt_string(object, "truncate", "draft")?,
            azure_deployment: opt_string(object, "azureDeployment", "draft")?,
            azure_api_version: opt_string(object, "azureApiVersion", "draft")?,
        })
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_opt_str(&mut map, "provider", self.provider.as_deref());
        put_opt_str(&mut map, "model", self.model.as_deref());
        put_opt_str(&mut map, "baseUrl", self.base_url.as_deref());
        put_opt_str(&mut map, "apiKey", self.api_key.as_deref());
        put_opt_str(&mut map, "apiKeyEnv", self.api_key_env.as_deref());
        if let Some(value) = self.dimensions {
            map.insert("dimensions".to_owned(), Value::from(value));
        }
        if let Some(value) = self.batch_size {
            map.insert("batchSize".to_owned(), Value::from(value));
        }
        if let Some(value) = self.timeout_ms {
            map.insert("timeoutMs".to_owned(), Value::from(value));
        }
        if let Some(value) = self.max_retries {
            map.insert("maxRetries".to_owned(), Value::from(value));
        }
        if let Some(value) = self.retry_base_delay_ms {
            map.insert("retryBaseDelayMs".to_owned(), json_number(value));
        }
        if let Some(value) = self.cache_max_entries {
            map.insert("cacheMaxEntries".to_owned(), Value::from(value));
        }
        if let Some(value) = self.cache_ttl_ms {
            map.insert("cacheTtlMs".to_owned(), json_number(value));
        }
        if let Some(value) = self.normalize {
            map.insert("normalize".to_owned(), Value::Bool(value));
        }
        put_opt_str(&mut map, "truncate", self.truncate.as_deref());
        put_opt_str(&mut map, "azureDeployment", self.azure_deployment.as_deref());
        put_opt_str(&mut map, "azureApiVersion", self.azure_api_version.as_deref());
        Value::Object(map)
    }

    /// 转为 `resolve_embedding_config` 接受的草稿对象（探针隐式启用）。
    pub fn to_embedding_raw(&self) -> Value {
        let mut map = match self.to_json() {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        map.insert("enabled".to_owned(), Value::Bool(true));
        Value::Object(map)
    }
}

/// 梦提议入参。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct P2DreamDraft {
    pub summary: String,
    pub source_revisions: Vec<String>,
}

impl P2DreamDraft {
    pub fn from_json(value: &Value) -> UiResult<Self> {
        let object = object(value, "input")?;
        let summary = need_string(object, "summary", "input")?;
        let source_revisions = match object.get("sourceRevisions") {
            Some(value) => string_array(value, "input.sourceRevisions")?,
            None => return Err(input_invalid("input.sourceRevisions is required")),
        };
        Ok(Self {
            summary,
            source_revisions,
        })
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "summary", &self.summary);
        map.insert(
            "sourceRevisions".to_owned(),
            string_list_json(&self.source_revisions),
        );
        Value::Object(map)
    }
}

/// 反馈入参。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct P2FeedbackDraft {
    pub kind: ExperienceFeedbackKindView,
    pub subject_id: String,
    pub body: String,
}

impl P2FeedbackDraft {
    pub fn from_json(value: &Value) -> UiResult<Self> {
        let object = object(value, "input")?;
        let kind_text = need_string(object, "kind", "input")?;
        let kind = ExperienceFeedbackKindView::parse(&kind_text)
            .ok_or_else(|| input_invalid("input.kind is not a supported feedback kind"))?;
        Ok(Self {
            kind,
            subject_id: need_string(object, "subjectId", "input")?,
            body: need_string(object, "body", "input")?,
        })
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        put_str(&mut map, "kind", self.kind.as_str());
        put_str(&mut map, "subjectId", &self.subject_id);
        put_str(&mut map, "body", &self.body);
        Value::Object(map)
    }
}

// ---------------------------------------------------------------------------
// 结果联合类型（type 形态，25 个 type 中的 19 个）
// ---------------------------------------------------------------------------

macro_rules! value_result {
    ($(#[$meta:meta])* pub enum $name:ident : $inner:ty) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        pub enum $name {
            Ok($inner),
            Refused(PanelRefusal),
        }

        impl $name {
            pub fn to_json(&self) -> Value {
                match self {
                    Self::Ok(value) => {
                        let mut map = Map::new();
                        map.insert("ok".to_owned(), Value::Bool(true));
                        map.insert("value".to_owned(), value_json(value));
                        Value::Object(map)
                    }
                    Self::Refused(refusal) => refusal.to_json(),
                }
            }
        }
    };
}

fn value_json<T: ToWireJson>(value: &T) -> Value {
    value.to_wire_json()
}

trait ToWireJson {
    fn to_wire_json(&self) -> Value;
}

impl ToWireJson for Vec<CandidateView> {
    fn to_wire_json(&self) -> Value {
        Value::Array(self.iter().map(CandidateView::to_json).collect())
    }
}

impl ToWireJson for Vec<BatchItemResult> {
    fn to_wire_json(&self) -> Value {
        Value::Array(self.iter().map(BatchItemResult::to_json).collect())
    }
}

impl ToWireJson for Vec<TagCount> {
    fn to_wire_json(&self) -> Value {
        Value::Array(self.iter().map(TagCount::to_json).collect())
    }
}

impl ToWireJson for Vec<AliasView> {
    fn to_wire_json(&self) -> Value {
        Value::Array(self.iter().map(AliasView::to_json).collect())
    }
}

impl ToWireJson for Vec<ForgettingProposalView> {
    fn to_wire_json(&self) -> Value {
        Value::Array(self.iter().map(ForgettingProposalView::to_json).collect())
    }
}

impl ToWireJson for Vec<DreamProposalView> {
    fn to_wire_json(&self) -> Value {
        Value::Array(self.iter().map(DreamProposalView::to_json).collect())
    }
}

impl ToWireJson for MemoryPage {
    fn to_wire_json(&self) -> Value {
        self.to_json()
    }
}

impl ToWireJson for MemoryMutation {
    fn to_wire_json(&self) -> Value {
        self.to_json()
    }
}

impl ToWireJson for TagMutationOutcome {
    fn to_wire_json(&self) -> Value {
        self.to_json()
    }
}

impl ToWireJson for ReviewAlert {
    fn to_wire_json(&self) -> Value {
        self.to_json()
    }
}

impl ToWireJson for WakeTelemetryView {
    fn to_wire_json(&self) -> Value {
        self.to_json()
    }
}

impl ToWireJson for ForgettingConfirmationValue {
    fn to_wire_json(&self) -> Value {
        self.to_json()
    }
}

impl ToWireJson for P2StatusView {
    fn to_wire_json(&self) -> Value {
        self.to_json()
    }
}

impl ToWireJson for DreamProposalView {
    fn to_wire_json(&self) -> Value {
        self.to_json()
    }
}

impl ToWireJson for ExperienceFeedbackView {
    fn to_wire_json(&self) -> Value {
        self.to_json()
    }
}

impl ToWireJson for P2MaintenanceOutcomeView {
    fn to_wire_json(&self) -> Value {
        self.to_json()
    }
}

impl ToWireJson for usize {
    fn to_wire_json(&self) -> Value {
        Value::from(*self as u64)
    }
}

value_result!(
    /// `list` 结果。
    pub enum CandidateList: Vec<CandidateView>
);
value_result!(
    /// `memories` 结果。
    pub enum MemoryList: MemoryPage
);
value_result!(
    /// `create`/`update` 结果。
    pub enum MemoryMutationResult: MemoryMutation
);
value_result!(
    /// 批量结果。
    pub enum BatchResult: Vec<BatchItemResult>
);
value_result!(
    /// `tags` 结果。
    pub enum TagList: Vec<TagCount>
);
value_result!(
    /// `aliases` 结果。
    pub enum AliasList: Vec<AliasView>
);
value_result!(
    /// `retireAlias` 结果。
    pub enum AliasRetireResult: usize
);
value_result!(
    /// `reviewAlert` 结果。
    pub enum ReviewAlertResult: ReviewAlert
);
value_result!(
    /// `wakeTelemetry` 结果。
    pub enum WakeTelemetryResult: WakeTelemetryView
);
value_result!(
    /// `forgettingProposals` 结果。
    pub enum ForgettingProposalList: Vec<ForgettingProposalView>
);
value_result!(
    /// `confirmForgetting` 结果。
    pub enum ForgettingConfirmResult: ForgettingConfirmationValue
);
value_result!(
    /// `p2Status` 结果。
    pub enum P2StatusResult: P2StatusView
);
value_result!(
    /// `p2DreamProposals` 结果。
    pub enum P2DreamList: Vec<DreamProposalView>
);
value_result!(
    /// `proposeP2Dream`/`decideP2Dream` 结果。
    pub enum P2DreamResult: DreamProposalView
);
value_result!(
    /// `recordP2Feedback` 结果。
    pub enum P2FeedbackResult: ExperienceFeedbackView
);
value_result!(
    /// `runP2Maintenance` 结果。
    pub enum P2MaintenanceResult: P2MaintenanceOutcomeView
);
value_result!(
    /// `renameTag`/`deleteTag` 结果。
    pub enum TagMutationResult: TagMutationOutcome
);

/// 单条确认/驳回/删除结果：`{ok:true}` 或 `PanelRefusal`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmResult {
    Ok,
    Refused(PanelRefusal),
}

impl ConfirmResult {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Ok => json!({ "ok": true }),
            Self::Refused(refusal) => refusal.to_json(),
        }
    }
}

/// 忽略结果：`{ok:true}` 或 `PanelRefusal`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgettingDismissResult {
    Ok,
    Refused(PanelRefusal),
}

impl ForgettingDismissResult {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Ok => json!({ "ok": true }),
            Self::Refused(refusal) => refusal.to_json(),
        }
    }
}

/// 向量索引重建结果：`{ok:true,cleared,clearedAliasVectors}` 或 `PanelRefusal`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VectorIndexRebuildResult {
    Ok {
        cleared: usize,
        cleared_alias_vectors: usize,
    },
    Refused(PanelRefusal),
}

impl VectorIndexRebuildResult {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Ok {
                cleared,
                cleared_alias_vectors,
            } => {
                let mut map = Map::new();
                map.insert("ok".to_owned(), Value::Bool(true));
                map.insert("cleared".to_owned(), Value::from(*cleared as u64));
                map.insert(
                    "clearedAliasVectors".to_owned(),
                    Value::from(*cleared_alias_vectors as u64),
                );
                Value::Object(map)
            }
            Self::Refused(refusal) => refusal.to_json(),
        }
    }
}

/// 已生效实例身份：`{ok:true,startedAt,embedding}` 或 `PanelRefusal`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeInfoResult {
    Ok {
        started_at: i64,
        embedding: RuntimeEmbedding,
    },
    Refused(PanelRefusal),
}

impl RuntimeInfoResult {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Ok {
                started_at,
                embedding,
            } => {
                let mut map = Map::new();
                map.insert("ok".to_owned(), Value::Bool(true));
                map.insert("startedAt".to_owned(), Value::from(*started_at));
                map.insert("embedding".to_owned(), embedding.to_json());
                Value::Object(map)
            }
            Self::Refused(refusal) => refusal.to_json(),
        }
    }
}

/// 探针结果：成功分支 `{ok:true,dimensions,model,models}`；失败分支 `{ok:false,code,message?}`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbeddingTestResult {
    Ok {
        dimensions: usize,
        model: String,
        models: Vec<String>,
    },
    Failure {
        code: String,
        message: Option<String>,
    },
}

impl EmbeddingTestResult {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Ok {
                dimensions,
                model,
                models,
            } => {
                let mut map = Map::new();
                map.insert("ok".to_owned(), Value::Bool(true));
                map.insert("dimensions".to_owned(), Value::from(*dimensions as u64));
                put_str(&mut map, "model", model);
                map.insert("models".to_owned(), string_list_json(models));
                Value::Object(map)
            }
            Self::Failure { code, message } => {
                let mut map = Map::new();
                map.insert("ok".to_owned(), Value::Bool(false));
                put_str(&mut map, "code", code);
                put_opt_str(&mut map, "message", message.as_deref());
                Value::Object(map)
            }
        }
    }
}

/// 别名补齐计数：`{ok:true,examined,proposed,skipped,failed}` 或 `PanelRefusal`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AliasBackfillResult {
    Ok {
        examined: usize,
        proposed: usize,
        skipped: usize,
        failed: usize,
    },
    Refused(PanelRefusal),
}

impl AliasBackfillResult {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Ok {
                examined,
                proposed,
                skipped,
                failed,
            } => {
                let mut map = Map::new();
                map.insert("ok".to_owned(), Value::Bool(true));
                map.insert("examined".to_owned(), Value::from(*examined as u64));
                map.insert("proposed".to_owned(), Value::from(*proposed as u64));
                map.insert("skipped".to_owned(), Value::from(*skipped as u64));
                map.insert("failed".to_owned(), Value::from(*failed as u64));
                Value::Object(map)
            }
            Self::Refused(refusal) => refusal.to_json(),
        }
    }
}

/// 把 `UiError` 转为负载层拒绝 JSON。
pub fn refusal_json(error: &UiError) -> Value {
    PanelRefusal::from_error(error).to_json()
}

/// 把 `UiLocalErrorCode` 转为负载层拒绝 JSON。
pub fn local_refusal_json(code: UiLocalErrorCode) -> Value {
    PanelRefusal::new(code.as_str()).to_json()
}

/// `UiResult<T>` 映射为 `Result<T, PanelRefusal>`（诊断用）。
pub fn into_refusal<T>(result: UiResult<T>) -> Result<T, PanelRefusal> {
    result.map_err(|error| PanelRefusal::from_error(&error))
}
