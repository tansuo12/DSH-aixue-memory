// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Cold retrieval data contracts: persisted documents, review queue records,
//! the index watermark and search request/response shapes
//! (`dao-memory-cold/src/contracts.ts`).
//!
//! Parsing mirrors `parseColdDocument` and the zod schemas: unknown keys are
//! ignored, known keys with the wrong type or out-of-range values are rejected,
//! and required fields missing from the JSON are rejected.

use serde_json::{Map, Value, json};

use super::text::utf16_len;

fn type_error(path: &str, message: &str) -> String {
    format!("cold document field '{path}' {message}")
}

fn non_empty_string(object: &Map<String, Value>, key: &str) -> Result<String, String> {
    match object.get(key) {
        None => Err(format!("cold document field '{key}' is missing")),
        Some(Value::String(text)) if !text.is_empty() => Ok(text.clone()),
        Some(_) => Err(type_error(key, "must be a non-empty string")),
    }
}

fn required_string(object: &Map<String, Value>, key: &str) -> Result<String, String> {
    match object.get(key) {
        None => Err(format!("cold document field '{key}' is missing")),
        Some(Value::String(text)) => Ok(text.clone()),
        Some(_) => Err(type_error(key, "must be a string")),
    }
}

fn optional_string(object: &Map<String, Value>, key: &str) -> Result<Option<String>, String> {
    match object.get(key) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(type_error(key, "must be a string")),
    }
}

fn integer_at_least(value: &Value, key: &str, minimum: i64) -> Result<i64, String> {
    let parsed = if let Some(number) = value.as_number() {
        if let Some(int) = number.as_i64() {
            int
        } else if let Some(int) = number.as_u64() {
            i64::try_from(int).map_err(|_| type_error(key, "is outside the supported integer range"))?
        } else if let Some(float) = number.as_f64() {
            if !float.is_finite() || float.fract() != 0.0 {
                return Err(type_error(key, "must be an integer"));
            }
            if float < i64::MIN as f64 || float > i64::MAX as f64 {
                return Err(type_error(key, "is outside the supported integer range"));
            }
            float as i64
        } else {
            return Err(type_error(key, "must be an integer"));
        }
    } else {
        return Err(type_error(key, "must be an integer"));
    };
    if parsed >= minimum {
        Ok(parsed)
    } else {
        Err(type_error(key, "has an invalid range"))
    }
}

fn required_int_at_least(
    object: &Map<String, Value>,
    key: &str,
    minimum: i64,
) -> Result<i64, String> {
    match object.get(key) {
        None => Err(format!("cold document field '{key}' is missing")),
        Some(value) => integer_at_least(value, key, minimum),
    }
}

fn optional_int_at_least(
    object: &Map<String, Value>,
    key: &str,
    minimum: i64,
) -> Result<Option<i64>, String> {
    match object.get(key) {
        None => Ok(None),
        Some(value) => integer_at_least(value, key, minimum).map(Some),
    }
}

fn optional_string_list(
    object: &Map<String, Value>,
    key: &str,
) -> Result<Option<Vec<String>>, String> {
    match object.get(key) {
        None => Ok(None),
        Some(Value::Array(values)) => {
            let mut out = Vec::with_capacity(values.len());
            for value in values {
                match value {
                    Value::String(text) => out.push(text.clone()),
                    _ => return Err(type_error(key, "must be an array of strings")),
                }
            }
            Ok(Some(out))
        }
        Some(_) => Err(type_error(key, "must be an array of strings")),
    }
}

/// Host-bound scope tuple.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ColdScope {
    pub tenant_id: String,
    pub workspace_id: String,
    pub owner_id: String,
}

impl ColdScope {
    /// Construct a scope from its three identities.
    pub fn new(
        tenant_id: impl Into<String>,
        workspace_id: impl Into<String>,
        owner_id: impl Into<String>,
    ) -> Self {
        Self {
            tenant_id: tenant_id.into(),
            workspace_id: workspace_id.into(),
            owner_id: owner_id.into(),
        }
    }

    /// Validate the three scope fields are non-empty.
    pub fn validate(&self) -> Result<(), String> {
        for (name, value) in [
            ("tenantId", &self.tenant_id),
            ("workspaceId", &self.workspace_id),
            ("ownerId", &self.owner_id),
        ] {
            if value.is_empty() {
                return Err(format!("cold scope field '{name}' must be non-empty"));
            }
        }
        Ok(())
    }
}

/// Kind of a cold document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColdDocType {
    Memory,
    Session,
}

impl ColdDocType {
    /// Parse the wire string.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "memory" => Some(Self::Memory),
            "session" => Some(Self::Session),
            _ => None,
        }
    }

    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Session => "session",
        }
    }
}

/// Root lifecycle status a memory document inherits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColdRootStatus {
    Candidate,
    Review,
    Active,
    Superseded,
    Retracted,
    Deleted,
}

impl ColdRootStatus {
    /// Parse the wire string.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "candidate" => Some(Self::Candidate),
            "review" => Some(Self::Review),
            "active" => Some(Self::Active),
            "superseded" => Some(Self::Superseded),
            "retracted" => Some(Self::Retracted),
            "deleted" => Some(Self::Deleted),
            _ => None,
        }
    }

    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Candidate => "candidate",
            Self::Review => "review",
            Self::Active => "active",
            Self::Superseded => "superseded",
            Self::Retracted => "retracted",
            Self::Deleted => "deleted",
        }
    }
}

/// One persisted cold document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColdDocument {
    pub doc_key: String,
    pub doc_type: ColdDocType,
    pub tenant_id: String,
    pub workspace_id: String,
    pub owner_id: String,
    pub text: String,
    pub terms_version: i64,
    pub generation: i64,
    pub recorded_at: i64,
    pub memory_id: Option<String>,
    pub revision_id: Option<String>,
    pub root_status: Option<ColdRootStatus>,
    pub kind: Option<String>,
    pub authority: Option<String>,
    pub subject_id: Option<String>,
    pub facet_id: Option<String>,
    pub object_type: Option<String>,
    pub observed_at: Option<i64>,
    pub source_refs: Option<Vec<String>>,
    pub relation_refs: Option<Vec<String>>,
    pub session_id: Option<String>,
    pub seq: Option<i64>,
    pub event_type: Option<String>,
    pub event_time: Option<i64>,
    pub content_hash: Option<String>,
    pub memory_refs: Option<Vec<String>>,
}

fn insert_opt_string(map: &mut Map<String, Value>, key: &str, value: &Option<String>) {
    if let Some(text) = value {
        map.insert(key.to_owned(), Value::String(text.clone()));
    }
}

fn insert_opt_int(map: &mut Map<String, Value>, key: &str, value: Option<i64>) {
    if let Some(number) = value {
        map.insert(key.to_owned(), Value::from(number));
    }
}

fn insert_opt_list(map: &mut Map<String, Value>, key: &str, value: &Option<Vec<String>>) {
    if let Some(values) = value {
        map.insert(
            key.to_owned(),
            Value::Array(values.iter().cloned().map(Value::String).collect()),
        );
    }
}

impl ColdDocument {
    /// Parse and validate one decoded cold document.
    pub fn from_json(raw: &Value) -> Result<Self, String> {
        let object = raw
            .as_object()
            .ok_or_else(|| "cold document must be a JSON object".to_owned())?;
        let doc_key = non_empty_string(object, "docKey")?;
        let doc_type_text = match object.get("docType") {
            None => return Err("cold document field 'docType' is missing".to_owned()),
            Some(Value::String(text)) => text.clone(),
            Some(_) => return Err(type_error("docType", "must be 'memory' or 'session'")),
        };
        let doc_type = ColdDocType::parse(&doc_type_text)
            .ok_or_else(|| type_error("docType", "must be 'memory' or 'session'"))?;
        let tenant_id = non_empty_string(object, "tenantId")?;
        let workspace_id = non_empty_string(object, "workspaceId")?;
        let owner_id = non_empty_string(object, "ownerId")?;
        let text = required_string(object, "text")?;
        let terms_version = required_int_at_least(object, "termsVersion", 1)?;
        let generation = required_int_at_least(object, "generation", 0)?;
        let recorded_at = required_int_at_least(object, "recordedAt", 0)?;
        let root_status = match object.get("rootStatus") {
            None => None,
            Some(Value::String(status)) => Some(
                ColdRootStatus::parse(status)
                    .ok_or_else(|| type_error("rootStatus", "is not a known root status"))?,
            ),
            Some(_) => return Err(type_error("rootStatus", "is not a known root status")),
        };
        Ok(Self {
            doc_key,
            doc_type,
            tenant_id,
            workspace_id,
            owner_id,
            text,
            terms_version,
            generation,
            recorded_at,
            memory_id: optional_string(object, "memoryId")?,
            revision_id: optional_string(object, "revisionId")?,
            root_status,
            kind: optional_string(object, "kind")?,
            authority: optional_string(object, "authority")?,
            subject_id: optional_string(object, "subjectId")?,
            facet_id: optional_string(object, "facetId")?,
            object_type: optional_string(object, "objectType")?,
            observed_at: optional_int_at_least(object, "observedAt", 0)?,
            source_refs: optional_string_list(object, "sourceRefs")?,
            relation_refs: optional_string_list(object, "relationRefs")?,
            session_id: optional_string(object, "sessionId")?,
            seq: optional_int_at_least(object, "seq", 0)?,
            event_type: optional_string(object, "eventType")?,
            event_time: optional_int_at_least(object, "eventTime", 0)?,
            content_hash: optional_string(object, "contentHash")?,
            memory_refs: optional_string_list(object, "memoryRefs")?,
        })
    }

    /// Serialize with the contract's camelCase shape, omitting absent fields.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("docKey".to_owned(), Value::String(self.doc_key.clone()));
        map.insert(
            "docType".to_owned(),
            Value::String(self.doc_type.as_str().to_owned()),
        );
        map.insert(
            "tenantId".to_owned(),
            Value::String(self.tenant_id.clone()),
        );
        map.insert(
            "workspaceId".to_owned(),
            Value::String(self.workspace_id.clone()),
        );
        map.insert("ownerId".to_owned(), Value::String(self.owner_id.clone()));
        map.insert("text".to_owned(), Value::String(self.text.clone()));
        map.insert("termsVersion".to_owned(), Value::from(self.terms_version));
        map.insert("generation".to_owned(), Value::from(self.generation));
        map.insert("recordedAt".to_owned(), Value::from(self.recorded_at));
        insert_opt_string(&mut map, "memoryId", &self.memory_id);
        insert_opt_string(&mut map, "revisionId", &self.revision_id);
        if let Some(status) = self.root_status {
            map.insert(
                "rootStatus".to_owned(),
                Value::String(status.as_str().to_owned()),
            );
        }
        insert_opt_string(&mut map, "kind", &self.kind);
        insert_opt_string(&mut map, "authority", &self.authority);
        insert_opt_string(&mut map, "subjectId", &self.subject_id);
        insert_opt_string(&mut map, "facetId", &self.facet_id);
        insert_opt_string(&mut map, "objectType", &self.object_type);
        insert_opt_int(&mut map, "observedAt", self.observed_at);
        insert_opt_list(&mut map, "sourceRefs", &self.source_refs);
        insert_opt_list(&mut map, "relationRefs", &self.relation_refs);
        insert_opt_string(&mut map, "sessionId", &self.session_id);
        insert_opt_int(&mut map, "seq", self.seq);
        insert_opt_string(&mut map, "eventType", &self.event_type);
        insert_opt_int(&mut map, "eventTime", self.event_time);
        insert_opt_string(&mut map, "contentHash", &self.content_hash);
        insert_opt_list(&mut map, "memoryRefs", &self.memory_refs);
        Value::Object(map)
    }

    /// Re-validate the document against its contract.
    pub fn validate(&self) -> Result<(), String> {
        Self::from_json(&self.to_json()).map(|_| ())
    }
}

/// Lifecycle state of one consolidation review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColdReviewState {
    Pending,
    Claimed,
    Done,
    Failed,
}

impl ColdReviewState {
    /// Parse the wire string.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "claimed" => Some(Self::Claimed),
            "done" => Some(Self::Done),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }

    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Claimed => "claimed",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }
}

/// One consolidation review queue entry.
#[derive(Debug, Clone, PartialEq)]
pub struct ColdReview {
    pub review_id: String,
    pub doc_key: String,
    pub score: f64,
    pub state: ColdReviewState,
    pub created_at: i64,
    pub claimed_at: Option<i64>,
    pub attempt: i64,
    pub error: Option<String>,
}

impl ColdReview {
    /// Parse and validate one review record.
    pub fn from_json(raw: &Value) -> Result<Self, String> {
        let object = raw
            .as_object()
            .ok_or_else(|| "cold review must be a JSON object".to_owned())?;
        let review_id = match object.get("reviewId") {
            Some(Value::String(text)) if !text.is_empty() => text.clone(),
            _ => return Err("cold review field 'reviewId' must be a non-empty string".to_owned()),
        };
        let doc_key = match object.get("docKey") {
            Some(Value::String(text)) if !text.is_empty() => text.clone(),
            _ => return Err("cold review field 'docKey' must be a non-empty string".to_owned()),
        };
        let score = object
            .get("score")
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite())
            .ok_or_else(|| "cold review field 'score' must be a finite number".to_owned())?;
        let state = object
            .get("state")
            .and_then(Value::as_str)
            .and_then(ColdReviewState::parse)
            .ok_or_else(|| "cold review field 'state' is invalid".to_owned())?;
        let created_at = match object.get("createdAt") {
            Some(value) => integer_at_least(value, "createdAt", 0)?,
            None => return Err("cold review field 'createdAt' is missing".to_owned()),
        };
        let claimed_at = match object.get("claimedAt") {
            None => None,
            Some(value) => Some(integer_at_least(value, "claimedAt", 0)?),
        };
        let attempt = match object.get("attempt") {
            Some(value) => integer_at_least(value, "attempt", 0)?,
            None => return Err("cold review field 'attempt' is missing".to_owned()),
        };
        let error = match object.get("error") {
            None => None,
            Some(Value::String(text)) => {
                if utf16_len(text) > 512 {
                    return Err("cold review field 'error' must have length <= 512".to_owned());
                }
                Some(text.clone())
            }
            Some(_) => return Err("cold review field 'error' must be a string".to_owned()),
        };
        Ok(Self {
            review_id,
            doc_key,
            score,
            state,
            created_at,
            claimed_at,
            attempt,
            error,
        })
    }

    /// Serialize with the contract's camelCase shape, omitting absent fields.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert(
            "reviewId".to_owned(),
            Value::String(self.review_id.clone()),
        );
        map.insert("docKey".to_owned(), Value::String(self.doc_key.clone()));
        map.insert("score".to_owned(), json!(self.score));
        map.insert(
            "state".to_owned(),
            Value::String(self.state.as_str().to_owned()),
        );
        map.insert("createdAt".to_owned(), Value::from(self.created_at));
        insert_opt_int(&mut map, "claimedAt", self.claimed_at);
        map.insert("attempt".to_owned(), Value::from(self.attempt));
        insert_opt_string(&mut map, "error", &self.error);
        Value::Object(map)
    }

    /// Re-validate the review against its contract.
    pub fn validate(&self) -> Result<(), String> {
        Self::from_json(&self.to_json()).map(|_| ())
    }
}

/// Singleton index watermark and document counters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColdState {
    pub last_recorded_at: i64,
    pub last_revision_id: Option<String>,
    pub generation: i64,
    pub built_at: i64,
    pub doc_count: i64,
    pub last_reconcile_at: i64,
}

impl ColdState {
    /// Parse and validate one singleton state record.
    pub fn from_json(raw: &Value) -> Result<Self, String> {
        let object = raw
            .as_object()
            .ok_or_else(|| "cold state must be a JSON object".to_owned())?;
        match object.get("id") {
            Some(Value::String(id)) if id == "singleton" => {}
            _ => return Err("cold state field 'id' must be 'singleton'".to_owned()),
        }
        let last_recorded_at = match object.get("lastRecordedAt") {
            Some(value) => integer_at_least(value, "lastRecordedAt", 0)?,
            None => return Err("cold state field 'lastRecordedAt' is missing".to_owned()),
        };
        let last_revision_id = match object.get("lastRevisionId") {
            None => None,
            Some(Value::String(text)) => Some(text.clone()),
            Some(_) => return Err("cold state field 'lastRevisionId' must be a string".to_owned()),
        };
        let generation = match object.get("generation") {
            Some(value) => integer_at_least(value, "generation", 0)?,
            None => return Err("cold state field 'generation' is missing".to_owned()),
        };
        let built_at = match object.get("builtAt") {
            Some(value) => integer_at_least(value, "builtAt", 0)?,
            None => return Err("cold state field 'builtAt' is missing".to_owned()),
        };
        let doc_count = match object.get("docCount") {
            Some(value) => integer_at_least(value, "docCount", 0)?,
            None => return Err("cold state field 'docCount' is missing".to_owned()),
        };
        let last_reconcile_at = match object.get("lastReconcileAt") {
            Some(value) => integer_at_least(value, "lastReconcileAt", 0)?,
            None => return Err("cold state field 'lastReconcileAt' is missing".to_owned()),
        };
        Ok(Self {
            last_recorded_at,
            last_revision_id,
            generation,
            built_at,
            doc_count,
            last_reconcile_at,
        })
    }

    /// Serialize with the contract's camelCase shape.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".to_owned(), Value::String("singleton".to_owned()));
        map.insert(
            "lastRecordedAt".to_owned(),
            Value::from(self.last_recorded_at),
        );
        insert_opt_string(&mut map, "lastRevisionId", &self.last_revision_id);
        map.insert("generation".to_owned(), Value::from(self.generation));
        map.insert("builtAt".to_owned(), Value::from(self.built_at));
        map.insert("docCount".to_owned(), Value::from(self.doc_count));
        map.insert(
            "lastReconcileAt".to_owned(),
            Value::from(self.last_reconcile_at),
        );
        Value::Object(map)
    }

    /// Re-validate the state against its contract.
    pub fn validate(&self) -> Result<(), String> {
        Self::from_json(&self.to_json()).map(|_| ())
    }
}

/// One cold search request: scope-bound, bounded and abortable.
#[derive(Debug, Clone, PartialEq)]
pub struct ColdSearchRequest {
    pub scope: ColdScope,
    pub query: String,
    pub limit: Option<i64>,
    pub doc_types: Option<Vec<ColdDocType>>,
    pub statuses: Option<Vec<ColdRootStatus>>,
    pub min_score: Option<f64>,
    pub as_of: Option<i64>,
    /// Rust synchronous equivalent of `AbortSignal.aborted`; checked before
    /// opening the store and after reconcile.
    pub aborted: bool,
}

impl ColdSearchRequest {
    /// Build a scope-bound query with service defaults.
    pub fn new(scope: ColdScope, query: impl Into<String>) -> Self {
        Self {
            scope,
            query: query.into(),
            limit: None,
            doc_types: None,
            statuses: None,
            min_score: None,
            as_of: None,
            aborted: false,
        }
    }
}

/// Whether a session hit's evidence could be verified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColdEvidence {
    Verified,
    Unavailable,
    NotSession,
}

impl ColdEvidence {
    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Unavailable => "unavailable",
            Self::NotSession => "not-session",
        }
    }
}

/// One ranked cold search hit with bounded excerpt and evidence state.
#[derive(Debug, Clone, PartialEq)]
pub struct ColdHit {
    pub doc_key: String,
    pub doc_type: ColdDocType,
    pub score: f64,
    pub generation: i64,
    pub memory_id: Option<String>,
    pub revision_id: Option<String>,
    pub root_status: Option<ColdRootStatus>,
    pub kind: Option<String>,
    pub authority: Option<String>,
    pub subject_id: Option<String>,
    pub facet_id: Option<String>,
    pub object_type: Option<String>,
    pub observed_at: Option<i64>,
    pub session_id: Option<String>,
    pub seq: Option<i64>,
    pub event_type: Option<String>,
    pub event_time: Option<i64>,
    pub excerpt: String,
    pub evidence: ColdEvidence,
}

impl ColdHit {
    /// Serialize with the contract's camelCase shape, omitting absent fields.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("docKey".to_owned(), Value::String(self.doc_key.clone()));
        map.insert(
            "docType".to_owned(),
            Value::String(self.doc_type.as_str().to_owned()),
        );
        map.insert("score".to_owned(), json!(self.score));
        map.insert("generation".to_owned(), Value::from(self.generation));
        insert_opt_string(&mut map, "memoryId", &self.memory_id);
        insert_opt_string(&mut map, "revisionId", &self.revision_id);
        if let Some(status) = self.root_status {
            map.insert(
                "rootStatus".to_owned(),
                Value::String(status.as_str().to_owned()),
            );
        }
        insert_opt_string(&mut map, "kind", &self.kind);
        insert_opt_string(&mut map, "authority", &self.authority);
        insert_opt_string(&mut map, "subjectId", &self.subject_id);
        insert_opt_string(&mut map, "facetId", &self.facet_id);
        insert_opt_string(&mut map, "objectType", &self.object_type);
        insert_opt_int(&mut map, "observedAt", self.observed_at);
        insert_opt_string(&mut map, "sessionId", &self.session_id);
        insert_opt_int(&mut map, "seq", self.seq);
        insert_opt_string(&mut map, "eventType", &self.event_type);
        insert_opt_int(&mut map, "eventTime", self.event_time);
        map.insert("excerpt".to_owned(), Value::String(self.excerpt.clone()));
        map.insert(
            "evidence".to_owned(),
            Value::String(self.evidence.as_str().to_owned()),
        );
        Value::Object(map)
    }
}

/// One cold search response with the generation and cost that produced it.
#[derive(Debug, Clone, PartialEq)]
pub struct ColdSearchResult {
    pub hits: Vec<ColdHit>,
    pub generation: i64,
    pub total: usize,
    pub took_ms: i64,
}
