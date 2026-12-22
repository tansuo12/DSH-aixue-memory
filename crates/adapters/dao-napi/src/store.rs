// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! N-API `NativeMemoryStore`: the Rust SQLite ledger exposed with the exact
//! `DaoMemoryStore` method surface and camelCase JSON contracts used by the
//! DSH Node.js DAO memory packages (`@deepseek-ai/dsh-dao-memory-store`).
//!
//! The JavaScript adapter in `js/dsh-dao-memory-napi` wraps this class with
//! Promise/undefined semantics so the existing Cordis packages can run
//! unchanged on top of the Rust ledger.

use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use dao_core::ledger::{
    AliasRecord, AliasStatus, ErasureRule, FacetSchemaRecord, IngestCandidate, IngestRecord,
    Ledger, LedgerBatch, LedgerError, LedgerErrorCode, LedgerOptions, MemoryStatus, OutboxLimits,
    RevisionRecord, RootRecord, Scope, SettleReason, StoreCapacity,
};
use napi::bindgen_prelude::*;
use napi_derive::napi;
use serde_json::{Map, Value, json};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

/// Map a Rust ledger error code onto the Node `MemoryErrorCode` vocabulary.
fn node_code(code: LedgerErrorCode) -> &'static str {
    match code {
        LedgerErrorCode::MemoryInputInvalid => "MEMORY_INPUT_INVALID",
        LedgerErrorCode::MemoryNotFound => "MEMORY_NOT_FOUND",
        LedgerErrorCode::MemoryConflict => "MEMORY_CONFLICT",
        LedgerErrorCode::MemoryStoreQuarantined => "MEMORY_STORE_QUARANTINED",
        LedgerErrorCode::MemoryCapacityExceeded => "MEMORY_CAPACITY_EXCEEDED",
        LedgerErrorCode::MemoryQueueFull => "MEMORY_QUEUE_FULL",
        LedgerErrorCode::MemoryPurgeIncomplete => "MEMORY_PURGE_INCOMPLETE",
        LedgerErrorCode::MemoryScopeDenied => "MEMORY_SCOPE_DENIED",
        // Codes that exist only in the Rust ledger lifecycle contract are
        // folded into the closest Node baseline code the host already handles.
        LedgerErrorCode::LedgerOutboxTransitionInvalid => "MEMORY_CONFLICT",
        LedgerErrorCode::LedgerPurgeAlreadyCompleted => "MEMORY_NOT_FOUND",
        LedgerErrorCode::LedgerErasureRollbackUnavailable => "MEMORY_CONFLICT",
        LedgerErrorCode::LedgerWriterLocked => "MEMORY_STORE_QUARANTINED",
        LedgerErrorCode::LedgerFormatVersionUnsupported => "MEMORY_STORE_QUARANTINED",
    }
}

fn failure(code: &str) -> Value {
    json!({ "ok": false, "code": code })
}

fn failure_from_error(error: &LedgerError) -> Value {
    let mut object = Map::new();
    object.insert("ok".to_owned(), Value::Bool(false));
    object.insert(
        "code".to_owned(),
        Value::String(node_code(error.code()).to_owned()),
    );
    if !error.violations().is_empty() {
        object.insert(
            "violations".to_owned(),
            Value::Array(
                error
                    .violations()
                    .iter()
                    .map(|violation| Value::String(violation.as_str().to_owned()))
                    .collect(),
            ),
        );
    }
    if std::env::var_os("DSH_DAO_NAPI_DEBUG").is_some() {
        object.insert("detail".to_owned(), Value::String(error.detail().to_owned()));
    }
    Value::Object(object)
}

fn ok_value(value: Value) -> Value {
    json!({ "ok": true, "value": value })
}

fn parse_scope(value: &Value) -> std::result::Result<Scope, String> {
    let object = value
        .as_object()
        .ok_or_else(|| "scope must be an object".to_owned())?;
    let component = |key: &str| -> std::result::Result<String, String> {
        object
            .get(key)
            .and_then(Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| format!("scope.{key} must be a non-empty string"))
    };
    Ok(Scope {
        tenant_id: component("tenantId")?,
        workspace_id: component("workspaceId")?,
        owner_id: component("ownerId")?,
    })
}

fn input_invalid_result(message: &str) -> Value {
    let _ = message;
    failure("MEMORY_INPUT_INVALID")
}

fn parse_error_result(error: LedgerError) -> Value {
    failure_from_error(&error)
}

fn is_live_at(revision: &RevisionRecord, at: i64) -> bool {
    let start = revision.valid_from.unwrap_or(revision.observed_at);
    if start > at {
        return false;
    }
    if revision.valid_to.is_some_and(|value| value <= at) {
        return false;
    }
    if revision.expires_at.is_some_and(|value| value <= at) {
        return false;
    }
    true
}

fn object_i64(object: &Map<String, Value>, key: &str) -> Option<i64> {
    object.get(key).and_then(Value::as_i64)
}

fn apply_options(options: &Value, ledger_options: &mut LedgerOptions) -> std::result::Result<(), String> {
    let Some(object) = options.as_object() else {
        if options.is_null() {
            return Ok(());
        }
        return Err("options must be an object".to_owned());
    };
    let positive = |key: &str, default: i64| -> std::result::Result<i64, String> {
        match object.get(key) {
            None | Some(Value::Null) => Ok(default),
            Some(value) => value
                .as_i64()
                .filter(|number| *number >= 1)
                .ok_or_else(|| format!("options.{key} must be a positive integer")),
        }
    };
    ledger_options.capacity = StoreCapacity {
        max_roots: positive("maxRoots", 10_000)?,
        max_revisions: positive("maxRevisions", 50_000)?,
        max_ingest: positive("maxIngest", 10_000)?,
        max_erasure_rules: positive("maxErasureRules", 10_000)?,
        max_facet_schemas: positive("maxFacetSchemas", 1_000)?,
        max_aliases: positive("maxAliases", 50_000)?,
        max_aliases_per_facet: positive("maxAliasesPerFacet", 16)?,
    };
    let max_attempts = positive("maxAttempts", 3)?;
    let base_backoff_ms = match object.get("baseBackoffMs") {
        None | Some(Value::Null) => 1_000,
        Some(value) => value
            .as_i64()
            .filter(|number| *number >= 0)
            .ok_or_else(|| "options.baseBackoffMs must be a non-negative integer".to_owned())?,
    };
    ledger_options.outbox = OutboxLimits {
        max_attempts,
        base_backoff_ms,
    };
    Ok(())
}

/// N-API handle over one Rust SQLite ledger. All methods are synchronous and
/// return Node `StoreResult` shaped JSON values; the JS wrapper adds the async
/// and `undefined` semantics expected by the Cordis packages.
#[napi]
pub struct NativeMemoryStore {
    ledger: Option<Ledger>,
}

#[napi]
impl NativeMemoryStore {
    #[napi(constructor)]
    pub fn new(path: Option<String>, options: Option<Value>) -> Result<Self> {
        let mut ledger_options = LedgerOptions::default();
        if let Some(options) = options.as_ref() {
            apply_options(options, &mut ledger_options).map_err(Error::from_reason)?;
        }
        let ledger = match path.as_deref() {
            Some(path) if !path.is_empty() => Ledger::open_with_options(path, ledger_options),
            _ => Ledger::open_in_memory_with_options(ledger_options),
        }
        .map_err(|error| Error::from_reason(format!("dao-napi: {error}")))?;
        Ok(Self {
            ledger: Some(ledger),
        })
    }

    /// Release the SQLite connection and writer lock immediately.
    #[napi]
    pub fn close(&mut self) -> bool {
        self.ledger.take().is_some()
    }

    /// Whether the underlying ledger handle is still open.
    #[napi]
    pub fn is_open(&self) -> bool {
        self.ledger.is_some()
    }

    fn ledger_ref(&self) -> std::result::Result<&Ledger, Value> {
        self.ledger
            .as_ref()
            .ok_or_else(|| failure("MEMORY_STORE_QUARANTINED"))
    }

    fn ledger_mut(&mut self) -> std::result::Result<&mut Ledger, Value> {
        self.ledger
            .as_mut()
            .ok_or_else(|| failure("MEMORY_STORE_QUARANTINED"))
    }

    #[napi]
    pub fn check_erasure(&self, scope: Value, memory_id: String) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(Value::Null),
        };
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(_) => return Ok(Value::Null),
        };
        match ledger.check_erasure(&scope, &memory_id) {
            Ok(Some(rule)) => Ok(rule.to_json()),
            _ => Ok(Value::Null),
        }
    }

    #[napi]
    pub fn check_source_erasure(&self, scope: Value, source_ref: String) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(Value::Null),
        };
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(_) => return Ok(Value::Null),
        };
        match ledger.check_source_erasure(&scope, &source_ref) {
            Ok(Some(rule)) => Ok(rule.to_json()),
            _ => Ok(Value::Null),
        }
    }

    #[napi]
    pub fn read(&self, scope: Value, memory_id: String) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(input_invalid_result("scope")),
        };
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.read_memory(&scope, &memory_id) {
            Ok((root, revision)) => ok_value(json!({
                "root": root.to_json(),
                "revision": revision.to_json(),
            })),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn read_history(&self, scope: Value, memory_id: String) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(input_invalid_result("scope")),
        };
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.read_history(&scope, &memory_id) {
            Ok(revisions) => ok_value(Value::Array(
                revisions.iter().map(RevisionRecord::to_json).collect(),
            )),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn read_object(&self, scope: Value, subject_id: String, as_of: Option<i64>) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(input_invalid_result("scope")),
        };
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        let at = as_of.unwrap_or_else(now_ms);
        let roots = match ledger.list_roots_in_scope(&scope) {
            Ok(roots) => roots,
            Err(error) => return Ok(failure_from_error(&error)),
        };
        let mut selected: Vec<(RootRecord, RevisionRecord)> = Vec::new();
        for root in roots {
            if root.status != MemoryStatus::Active {
                continue;
            }
            match ledger.check_erasure(&scope, &root.memory_id) {
                Ok(Some(_)) => continue,
                Ok(None) => {}
                Err(error) => return Ok(failure_from_error(&error)),
            }
            let mut cursor = Some(root.head_revision_id.clone());
            let mut seen = HashSet::new();
            let mut found: Option<RevisionRecord> = None;
            while let Some(revision_id) = cursor {
                if !seen.insert(revision_id.clone()) {
                    break;
                }
                let revision = match ledger.get_revision(&revision_id) {
                    Ok(Some(revision)) => revision,
                    Ok(None) => break,
                    Err(error) => return Ok(failure_from_error(&error)),
                };
                if revision.memory_id != root.memory_id {
                    break;
                }
                if revision.subject_id == subject_id && is_live_at(&revision, at) {
                    found = Some(revision);
                    break;
                }
                cursor = revision
                    .supersedes_revision_id
                    .filter(|value| !value.is_empty());
            }
            if let Some(revision) = found {
                selected.push((root, revision));
            }
        }
        let mut seen_facets = HashSet::new();
        let mut duplicated = HashSet::new();
        for (_, revision) in &selected {
            if !seen_facets.insert(revision.facet_id.clone()) {
                duplicated.insert(revision.facet_id.clone());
            }
        }
        let value = selected
            .into_iter()
            .map(|(root, revision)| {
                let conflict = duplicated.contains(&revision.facet_id);
                json!({
                    "root": root.to_json(),
                    "revision": revision.to_json(),
                    "conflict": conflict,
                })
            })
            .collect();
        Ok(ok_value(Value::Array(value)))
    }

    #[napi]
    pub fn query_hot(
        &self,
        scope: Value,
        subject_id: Option<String>,
        limit: i64,
        filter: Option<Value>,
    ) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(input_invalid_result("scope")),
        };
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        let filter = filter.unwrap_or(Value::Null);
        let filter_object = filter.as_object();
        let facet_prefix = filter_object
            .and_then(|object| object.get("facetPrefix"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        let observed_after = filter_object.and_then(|object| object_i64(object, "observedAfter"));
        let observed_before = filter_object.and_then(|object| object_i64(object, "observedBefore"));
        let space = filter_object
            .and_then(|object| object.get("space"))
            .and_then(Value::as_str)
            .map(str::to_owned);
        Ok(active_roots(
            ledger,
            &scope,
            limit,
            subject_id.as_deref(),
            facet_prefix.as_deref(),
            observed_after,
            observed_before,
            space.as_deref(),
            0,
        ))
    }

    #[napi]
    pub fn list_active(&self, scope: Value, limit: i64, offset: Option<i64>) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(input_invalid_result("scope")),
        };
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(active_roots(
            ledger,
            &scope,
            limit,
            None,
            None,
            None,
            None,
            None,
            offset.unwrap_or(0).max(0),
        ))
    }

    #[napi]
    pub fn list_review(&self, scope: Value, limit: i64) -> Result<Value> {
        self.by_status(scope, "review", limit)
    }

    #[napi]
    pub fn list_candidates(&self, scope: Value, limit: i64) -> Result<Value> {
        self.by_status(scope, "candidate", limit)
    }

    fn by_status(&self, scope: Value, status: &str, limit: i64) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(input_invalid_result("scope")),
        };
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        let Some(wanted) = MemoryStatus::parse(status) else {
            return Ok(input_invalid_result("status"));
        };
        if limit <= 0 {
            return Ok(ok_value(Value::Array(Vec::new())));
        }
        let roots = match ledger.list_roots_in_scope(&scope) {
            Ok(roots) => roots,
            Err(error) => return Ok(failure_from_error(&error)),
        };
        let mut out = Vec::new();
        for root in roots {
            if root.status != wanted {
                continue;
            }
            match ledger.check_erasure(&scope, &root.memory_id) {
                Ok(Some(_)) => continue,
                Ok(None) => {}
                Err(error) => return Ok(failure_from_error(&error)),
            }
            let revision = match ledger.get_revision(&root.head_revision_id) {
                Ok(Some(revision)) => revision,
                Ok(None) => continue,
                Err(error) => return Ok(failure_from_error(&error)),
            };
            out.push(json!({
                "root": root.to_json(),
                "revision": revision.to_json(),
            }));
            if out.len() as i64 >= limit {
                break;
            }
        }
        Ok(ok_value(Value::Array(out)))
    }

    #[napi]
    pub fn list_ingest(&self, tenant_id: String, prefix: String, limit: i64) -> Result<Value> {
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(_) => return Ok(Value::Array(Vec::new())),
        };
        if limit <= 0 {
            return Ok(Value::Array(Vec::new()));
        }
        Ok(match ledger.list_ingest(&tenant_id, &prefix, limit as usize) {
            Ok(records) => Value::Array(records.iter().map(IngestRecord::to_json).collect()),
            Err(_) => Value::Array(Vec::new()),
        })
    }

    #[napi]
    pub fn list_dedupe(&self, tenant_id: String, limit: i64) -> Result<Value> {
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(_) => return Ok(Value::Array(Vec::new())),
        };
        if limit <= 0 {
            return Ok(Value::Array(Vec::new()));
        }
        let records = match ledger.list_ingest(&tenant_id, "", usize::MAX) {
            Ok(records) => records,
            Err(_) => return Ok(Value::Array(Vec::new())),
        };
        let out: Vec<Value> = records
            .into_iter()
            .filter(|record| record.dedupe.is_some())
            .take(limit as usize)
            .map(|record| record.to_json())
            .collect();
        Ok(Value::Array(out))
    }

    #[napi]
    pub fn scan_revisions(&self, scope: Value, options: Value) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(Value::Array(Vec::new())),
        };
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(_) => return Ok(Value::Array(Vec::new())),
        };
        let limit = options
            .get("limit")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        if limit <= 0 {
            return Ok(Value::Array(Vec::new()));
        }
        let after_recorded_at = options
            .get("afterRecordedAt")
            .and_then(Value::as_i64)
            .unwrap_or(-1);
        let after_revision_id = options
            .get("afterRevisionId")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let roots = match ledger.list_roots_in_scope(&scope) {
            Ok(roots) => roots,
            Err(_) => return Ok(Value::Array(Vec::new())),
        };
        let mut status_by_memory: HashMap<String, MemoryStatus> = HashMap::new();
        for root in &roots {
            status_by_memory.insert(root.memory_id.clone(), root.status);
        }
        let mut seen: HashSet<String> = HashSet::new();
        let mut timeline: Vec<RevisionRecord> = Vec::new();
        for root in &roots {
            if root.status == MemoryStatus::Deleted {
                continue;
            }
            let mut cursor = Some(root.head_revision_id.clone());
            while let Some(revision_id) = cursor {
                if !seen.insert(revision_id.clone()) {
                    break;
                }
                let revision = match ledger.get_revision(&revision_id) {
                    Ok(Some(revision)) => revision,
                    Ok(None) => break,
                    Err(_) => break,
                };
                cursor = revision
                    .supersedes_revision_id
                    .clone()
                    .filter(|value| !value.is_empty());
                timeline.push(revision);
            }
        }
        timeline.sort_by(|left, right| {
            left.recorded_at
                .cmp(&right.recorded_at)
                .then_with(|| left.revision_id.cmp(&right.revision_id))
        });
        let start = timeline.partition_point(|revision| {
            !is_after_cursor(revision, after_recorded_at, after_revision_id.as_deref())
        });
        let mut erased_cache: HashMap<String, bool> = HashMap::new();
        let mut out: Vec<Value> = Vec::new();
        for revision in timeline.into_iter().skip(start) {
            if out.len() as i64 >= limit {
                break;
            }
            let Some(status) = status_by_memory.get(&revision.memory_id).copied() else {
                continue;
            };
            if status == MemoryStatus::Deleted {
                continue;
            }
            let erased = match erased_cache.get(&revision.memory_id) {
                Some(value) => *value,
                None => {
                    let value = ledger
                        .check_erasure(&scope, &revision.memory_id)
                        .map(|rule| rule.is_some())
                        .unwrap_or(true);
                    erased_cache.insert(revision.memory_id.clone(), value);
                    value
                }
            };
            if erased {
                continue;
            }
            let names = active_alias_texts(ledger, &scope, &revision.subject_id, &revision.facet_id);
            out.push(json!({
                "revision": revision.to_json(),
                "rootStatus": status.as_str(),
                "names": names,
            }));
        }
        Ok(Value::Array(out))
    }

    #[napi]
    pub fn commit_revision(&mut self, command: Value) -> Result<Value> {
        let Some(object) = command.as_object() else {
            return Ok(input_invalid_result("command"));
        };
        let scope = match object.get("scope").map(parse_scope) {
            Some(Ok(scope)) => scope,
            _ => return Ok(input_invalid_result("scope")),
        };
        let Some(revision_value) = object.get("revision") else {
            return Ok(input_invalid_result("revision"));
        };
        let revision = match RevisionRecord::from_json(revision_value) {
            Ok(revision) => revision,
            Err(error) => return Ok(parse_error_result(error)),
        };
        let expected_generation = match object.get("expectedGeneration").and_then(Value::as_i64) {
            Some(generation) => generation,
            None => return Ok(input_invalid_result("expectedGeneration")),
        };
        let root_status = match object.get("rootStatus") {
            None | Some(Value::Null) => None,
            Some(value) => match value.as_str().and_then(MemoryStatus::parse) {
                Some(status) => Some(status),
                None => return Ok(input_invalid_result("rootStatus")),
            },
        };
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.commit_revision(
            &scope,
            &revision,
            expected_generation,
            root_status,
        ) {
            Ok(generation) => ok_value(json!(generation)),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn compare_and_set_root(
        &mut self,
        scope: Value,
        memory_id: String,
        expected_generation: i64,
        status: String,
    ) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(input_invalid_result("scope")),
        };
        let Some(status) = MemoryStatus::parse(&status) else {
            return Ok(input_invalid_result("status"));
        };
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(
            match ledger.compare_and_set_root(&scope, &memory_id, expected_generation, status) {
                Ok(generation) => ok_value(json!(generation)),
                Err(error) => failure_from_error(&error),
            },
        )
    }

    #[napi]
    pub fn enqueue(&mut self, command: Value) -> Result<Value> {
        let Some(object) = command.as_object() else {
            return Ok(input_invalid_result("command"));
        };
        let scope = match object.get("scope").map(parse_scope) {
            Some(Ok(scope)) => scope,
            _ => return Ok(input_invalid_result("scope")),
        };
        let source_ref = match object.get("sourceRef").and_then(Value::as_str) {
            Some(value) => value.to_owned(),
            None => return Ok(input_invalid_result("sourceRef")),
        };
        let extractor_version = match object.get("extractorVersion").and_then(Value::as_str) {
            Some(value) => value.to_owned(),
            None => return Ok(input_invalid_result("extractorVersion")),
        };
        let change_reason = match object.get("changeReason").and_then(Value::as_str) {
            Some(value) => value.to_owned(),
            None => return Ok(input_invalid_result("changeReason")),
        };
        let candidate = match object.get("candidate") {
            None | Some(Value::Null) => None,
            Some(value) => match IngestCandidate::from_json(value, "ingest.candidate") {
                Ok(candidate) => Some(candidate),
                Err(error) => return Ok(parse_error_result(error)),
            },
        };
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.enqueue(
            &scope,
            &source_ref,
            &extractor_version,
            &change_reason,
            candidate.as_ref(),
        ) {
            Ok(operation_id) => ok_value(json!(operation_id)),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn lease(&mut self, now: i64, lease_ms: i64) -> Result<Value> {
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.lease(now, lease_ms) {
            Ok(Some(record)) => ok_value(record.to_json()),
            Ok(None) => ok_value(Value::Null),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn extract(&mut self, operation_id: String, result_revision_id: String) -> Result<Value> {
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.extract(&operation_id, &result_revision_id) {
            Ok(record) => ok_value(record.to_json()),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn stage(
        &mut self,
        operation_id: String,
        candidates: Value,
        result_revision_id: String,
    ) -> Result<Value> {
        let Some(array) = candidates.as_array() else {
            return Ok(input_invalid_result("candidates"));
        };
        let mut parsed = Vec::with_capacity(array.len());
        for item in array {
            match IngestCandidate::from_json(item, "ingest.candidates[]") {
                Ok(candidate) => parsed.push(candidate),
                Err(error) => return Ok(parse_error_result(error)),
            }
        }
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.stage(&operation_id, &parsed, &result_revision_id) {
            Ok(record) => ok_value(record.to_json()),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn settle(&mut self, operation_id: String, reason: String) -> Result<Value> {
        let reason = match reason.as_str() {
            "no-candidate" => SettleReason::NoCandidate,
            "erased" => SettleReason::Erased,
            _ => return Ok(input_invalid_result("reason")),
        };
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.settle(&operation_id, reason) {
            Ok(record) => ok_value(record.to_json()),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn complete(&mut self, operation_id: String, result_revision_id: String) -> Result<Value> {
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.complete(&operation_id, &result_revision_id) {
            Ok(record) => ok_value(record.to_json()),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn record_dedupe(
        &mut self,
        operation_id: String,
        canonical_memory_id: String,
        at: i64,
    ) -> Result<Value> {
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(
            match ledger.record_dedupe(&operation_id, &canonical_memory_id, at) {
                Ok(record) => ok_value(record.to_json()),
                Err(error) => failure_from_error(&error),
            },
        )
    }

    #[napi]
    pub fn fail(&mut self, operation_id: String, error: String, now: i64) -> Result<Value> {
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.fail(&operation_id, &error, now) {
            Ok(record) => ok_value(record.to_json()),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn apply_erasure(&mut self, rule: Value) -> Result<Value> {
        let rule = match ErasureRule::from_json(&rule) {
            Ok(rule) => rule,
            Err(error) => return Ok(parse_error_result(error)),
        };
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.apply_erasure(&rule) {
            Ok(rule_id) => ok_value(json!(rule_id)),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn reconcile(&mut self) -> Result<Value> {
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.reconcile() {
            Ok(count) => ok_value(json!(count as i64)),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn put_alias(&mut self, alias: Value) -> Result<Value> {
        let alias = match AliasRecord::from_json(&alias) {
            Ok(alias) => alias,
            Err(error) => return Ok(parse_error_result(error)),
        };
        let key = alias_identity(&alias);
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.put_alias(&alias) {
            Ok(()) => ok_value(json!(key)),
            Err(error) => failure_from_error(&error),
        })
    }

    #[napi]
    pub fn retire_alias(
        &mut self,
        scope: Value,
        subject_key: String,
        facet_key: String,
        normalized: String,
        at: i64,
    ) -> Result<Value> {
        self.rewrite_aliases(scope, subject_key, facet_key, |alias| {
            alias.normalized == normalized && alias.status != AliasStatus::Retired
        }, |alias| {
            alias.status = AliasStatus::Retired;
            alias.retired_at = Some(at);
        })
    }

    #[napi]
    pub fn promote_aliases(
        &mut self,
        scope: Value,
        subject_key: String,
        facet_key: String,
    ) -> Result<Value> {
        self.rewrite_aliases(scope, subject_key, facet_key, |alias| {
            alias.status == AliasStatus::Candidate
        }, |alias| {
            alias.status = AliasStatus::Active;
        })
    }

    fn rewrite_aliases(
        &mut self,
        scope: Value,
        subject_key: String,
        facet_key: String,
        matches: impl Fn(&AliasRecord) -> bool,
        patch: impl Fn(&mut AliasRecord),
    ) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(input_invalid_result("scope")),
        };
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        let aliases = match ledger.list_aliases(&scope, &subject_key, Some(&facet_key)) {
            Ok(aliases) => aliases,
            Err(error) => return Ok(failure_from_error(&error)),
        };
        let pending: Vec<AliasRecord> = aliases
            .into_iter()
            .filter(|alias| matches(alias))
            .map(|mut alias| {
                patch(&mut alias);
                alias
            })
            .collect();
        let count = pending.len() as i64;
        for alias in pending {
            if let Err(error) = ledger.put_alias(&alias) {
                return Ok(failure_from_error(&error));
            }
        }
        Ok(ok_value(json!(count)))
    }

    #[napi]
    pub fn list_aliases(
        &self,
        scope: Value,
        subject_key: String,
        facet_key: Option<String>,
    ) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(input_invalid_result("scope")),
        };
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(
            match ledger.list_aliases(&scope, &subject_key, facet_key.as_deref()) {
                Ok(aliases) => ok_value(Value::Array(
                    aliases.iter().map(AliasRecord::to_json).collect(),
                )),
                Err(error) => failure_from_error(&error),
            },
        )
    }

    #[napi]
    pub fn purge_committed(&mut self, scope: Value, memory_id: String) -> Result<Value> {
        let scope = match parse_scope(&scope) {
            Ok(scope) => scope,
            Err(_) => return Ok(input_invalid_result("scope")),
        };
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        match ledger.purge_erasure(&scope, &memory_id, now_ms()) {
            Ok(report) => Ok(ok_value(json!(report.revisions_purged as i64))),
            // Node's purgeCommitted is idempotent once the chain is gone and
            // returns zero purged revisions.
            Err(error)
                if error.code() == LedgerErrorCode::LedgerPurgeAlreadyCompleted
                    || error.code() == LedgerErrorCode::MemoryNotFound
                        && ledger
                            .get_root(&scope, &memory_id)
                            .ok()
                            .flatten()
                            .is_some() =>
            {
                Ok(ok_value(json!(0)))
            }
            Err(error) => Ok(failure_from_error(&error)),
        }
    }

    #[napi]
    pub fn register_facet_schema(&mut self, schema: Value) -> Result<Value> {
        let schema = match FacetSchemaRecord::from_json(&schema) {
            Ok(schema) => schema,
            Err(error) => return Ok(parse_error_result(error)),
        };
        let key = format!(
            "{}:{}:{}",
            schema.object_type, schema.facet_id, schema.version
        );
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.put_facet_schema(&schema) {
            Ok(()) => ok_value(json!(key)),
            Err(error) => failure_from_error(&error),
        })
    }

    /// Import a validated batch of records (Node storage-domain migration or
    /// fixtures) in one transaction. Every record is parsed with the same
    /// contract validators used by the write APIs.
    #[napi]
    pub fn import_batch(&mut self, batch: Value) -> Result<Value> {
        let Some(object) = batch.as_object() else {
            return Ok(input_invalid_result("batch"));
        };
        let parse_list = |key: &str| -> std::result::Result<Vec<Value>, Value> {
            match object.get(key) {
                None | Some(Value::Null) => Ok(Vec::new()),
                Some(Value::Array(items)) => Ok(items.clone()),
                Some(_) => Err(input_invalid_result(key)),
            }
        };
        let mut ledger_batch = LedgerBatch {
            roots: Vec::new(),
            revisions: Vec::new(),
            ingest: Vec::new(),
            erasure_rules: Vec::new(),
            facet_schemas: Vec::new(),
            aliases: Vec::new(),
        };
        macro_rules! load_records {
            ($key:literal, $target:ident, $parser:path) => {{
                let items = match parse_list($key) {
                    Ok(items) => items,
                    Err(result) => return Ok(result),
                };
                for item in items {
                    match $parser(&item) {
                        Ok(record) => ledger_batch.$target.push(record),
                        Err(error) => return Ok(parse_error_result(error)),
                    }
                }
            }};
        }
        load_records!("roots", roots, RootRecord::from_json);
        load_records!("revisions", revisions, RevisionRecord::from_json);
        load_records!("ingest", ingest, IngestRecord::from_json);
        load_records!("erasureRules", erasure_rules, ErasureRule::from_json);
        load_records!("facetSchemas", facet_schemas, FacetSchemaRecord::from_json);
        load_records!("aliases", aliases, AliasRecord::from_json);
        let counts = json!({
            "roots": ledger_batch.roots.len() as i64,
            "revisions": ledger_batch.revisions.len() as i64,
            "ingest": ledger_batch.ingest.len() as i64,
            "erasureRules": ledger_batch.erasure_rules.len() as i64,
            "facetSchemas": ledger_batch.facet_schemas.len() as i64,
            "aliases": ledger_batch.aliases.len() as i64,
        });
        let ledger = match self.ledger_mut() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(match ledger.write_batch(&ledger_batch) {
            Ok(()) => ok_value(counts),
            Err(error) => {
                let mut result = failure_from_error(&error);
                if std::env::var_os("DSH_DAO_NAPI_DEBUG").is_some()
                    && let Some(object) = result.as_object_mut()
                {
                    object.insert("detail".to_owned(), Value::String(error.detail().to_owned()));
                }
                result
            }
        })
    }

    #[napi]
    pub fn list_facet_schemas(&self, object_type: String) -> Result<Value> {
        let ledger = match self.ledger_ref() {
            Ok(ledger) => ledger,
            Err(result) => return Ok(result),
        };
        Ok(
            match ledger.list_facet_schemas_for_object(&object_type) {
                Ok(schemas) => ok_value(Value::Array(
                    schemas.iter().map(FacetSchemaRecord::to_json).collect(),
                )),
                Err(error) => failure_from_error(&error),
            },
        )
    }
}

fn alias_identity(alias: &AliasRecord) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}",
        alias.tenant_id,
        alias.workspace_id,
        alias.owner_id,
        alias.subject_key,
        alias.facet_key,
        alias.lang.to_lowercase(),
        alias.kind.as_str(),
        alias.normalized
    )
}

fn is_after_cursor(revision: &RevisionRecord, after_recorded_at: i64, after_revision_id: Option<&str>) -> bool {
    if revision.recorded_at != after_recorded_at {
        return revision.recorded_at > after_recorded_at;
    }
    after_revision_id.is_some_and(|after| revision.revision_id.as_str() > after)
}

fn active_alias_texts(ledger: &Ledger, scope: &Scope, subject: &str, facet: &str) -> Vec<String> {
    let Ok(aliases) = ledger.list_aliases(scope, subject, Some(facet)) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    for alias in aliases {
        if alias.status == AliasStatus::Active && !out.contains(&alias.text) {
            out.push(alias.text);
        }
    }
    out
}

fn active_aliases_of(
    ledger: &Ledger,
    scope: &Scope,
    revision: &RevisionRecord,
) -> std::result::Result<Vec<AliasRecord>, LedgerError> {
    let facet = ledger.list_aliases(scope, &revision.subject_id, Some(&revision.facet_id))?;
    let subject = ledger.list_aliases(scope, &revision.subject_id, None)?;
    let mut out: Vec<AliasRecord> = facet
        .into_iter()
        .filter(|alias| alias.status == AliasStatus::Active)
        .collect();
    for alias in subject {
        if alias.status == AliasStatus::Active && alias.facet_key.is_empty() {
            out.push(alias);
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn active_roots(
    ledger: &Ledger,
    scope: &Scope,
    limit: i64,
    subject_id: Option<&str>,
    facet_prefix: Option<&str>,
    observed_after: Option<i64>,
    observed_before: Option<i64>,
    space: Option<&str>,
    offset: i64,
) -> Value {
    if limit <= 0 {
        return ok_value(Value::Array(Vec::new()));
    }
    let roots = match ledger.list_roots_in_scope(scope) {
        Ok(roots) => roots,
        Err(error) => return failure_from_error(&error),
    };
    let now = now_ms();
    let mut skipped = 0i64;
    let mut out: Vec<Value> = Vec::new();
    for root in roots {
        if root.status != MemoryStatus::Active {
            continue;
        }
        match ledger.check_erasure(scope, &root.memory_id) {
            Ok(Some(_)) => continue,
            Ok(None) => {}
            Err(error) => return failure_from_error(&error),
        }
        let revision = match ledger.get_revision(&root.head_revision_id) {
            Ok(Some(revision)) => revision,
            Ok(None) => continue,
            Err(error) => return failure_from_error(&error),
        };
        if let Some(subject_id) = subject_id
            && revision.subject_id != subject_id
        {
            continue;
        }
        if let Some(prefix) = facet_prefix
            && revision.facet_id != prefix
            && !revision.facet_id.starts_with(&format!("{prefix}."))
        {
            continue;
        }
        if let Some(space) = space
            && revision.space.as_deref() != Some(space)
        {
            continue;
        }
        if let Some(after) = observed_after
            && revision.observed_at < after
        {
            continue;
        }
        if let Some(before) = observed_before
            && revision.observed_at > before
        {
            continue;
        }
        if !is_live_at(&revision, now) {
            continue;
        }
        if skipped < offset {
            skipped += 1;
            continue;
        }
        let aliases = match active_aliases_of(ledger, scope, &revision) {
            Ok(aliases) => aliases,
            Err(error) => return failure_from_error(&error),
        };
        let mut item = Map::new();
        item.insert("root".to_owned(), root.to_json());
        item.insert("revision".to_owned(), revision.to_json());
        if !aliases.is_empty() {
            item.insert(
                "aliases".to_owned(),
                Value::Array(aliases.iter().map(AliasRecord::to_json).collect()),
            );
        }
        out.push(Value::Object(item));
        if out.len() as i64 >= limit {
            break;
        }
    }
    ok_value(Value::Array(out))
}
