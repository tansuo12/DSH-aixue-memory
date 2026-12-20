// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! Read-only loader for the legacy store layout and production of the
//! validated `domainVersion = 12` ledger batch + cold rows + preserved auxiliary
//! files. The source tree is never modified.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use serde_json::{Map, Value, json};

use super::error::{MigrationError, MigrationErrorCode, MigrationResult};
use super::keys::{
    alias_key, batch_hashes, batch_record_maps, ensure_known_fields, erasure_key,
    facet_schema_key, hash_bytes, hash_records, ingest_key, revision_key, root_key,
};
use crate::cold::contracts::{ColdDocument, ColdReview, ColdState};
use crate::ledger::{
    AliasRecord, ErasureRule, FacetSchemaRecord, IngestRecord, LedgerBatch, RevisionRecord,
    RootRecord, Scope, StoreCapacity,
    governance::{check_alias_write, check_candidate_write, check_revision_write},
};

/// Categories accepted by `--input <category>=<path>`.
pub const INPUT_CATEGORIES: &[&str] = &[
    "ledger",
    "erasure",
    "outbox",
    "cold",
    "working-memory-documents",
    "working-memory-summaries",
    "vector-index",
    "alias-vector",
    "usage-counter",
    "p2",
    "agent-state",
    "forgetting-proposals",
];

/// One raw auxiliary file preserved byte-for-byte (no destination table yet).
#[derive(Debug, Clone)]
pub(crate) struct PreservedFile {
    pub category: String,
    pub relative_path: String,
    pub bytes: Vec<u8>,
    pub sha256: String,
    pub legacy_version: Value,
    pub record_count: u64,
}

/// A legacy `ledger-table-dump-v1` wrapper kept for reverse export.
#[derive(Debug, Clone)]
pub(crate) struct LegacyEnvelope {
    pub metadata: Map<String, Value>,
    pub keys: Vec<String>,
}

/// Parsed cold tables (validated through the cold contracts).
#[derive(Debug, Clone)]
pub(crate) struct LegacyCold {
    pub documents: Vec<(String, ColdDocument)>,
    pub reviews: Vec<(String, ColdReview)>,
    pub states: Vec<(String, ColdState)>,
    pub counts: BTreeMap<String, i64>,
    pub hashes: BTreeMap<String, String>,
}

/// Fully validated read-only view of one legacy store.
#[derive(Debug, Clone)]
pub(crate) struct LegacyBundle {
    pub source_fingerprint: String,
    pub source_files: BTreeMap<String, String>,
    pub file_sources: BTreeMap<String, PathBuf>,
    pub domain_version: i64,
    pub batch: LedgerBatch,
    pub ledger_keys: BTreeMap<String, Vec<String>>,
    pub separate: BTreeMap<String, Option<LegacyEnvelope>>,
    pub cold: Option<LegacyCold>,
    pub preserved_files: Vec<PreservedFile>,
    pub aux_summary: Value,
    pub counts: Value,
    pub table_hashes: BTreeMap<String, String>,
    pub cold_hashes: Option<Value>,
    pub mappings: Vec<Value>,
    pub unrecognized: Vec<Value>,
    pub warnings: Vec<String>,
}

struct FileCollector<'a> {
    root: &'a Path,
    files: BTreeMap<String, (PathBuf, String)>,
    unrecognized: Vec<Value>,
}

impl<'a> FileCollector<'a> {
    fn new(root: &'a Path) -> Self {
        Self {
            root,
            files: BTreeMap::new(),
            unrecognized: Vec::new(),
        }
    }

    fn relative_path(&self, category: &str, path: &Path) -> String {
        match path.strip_prefix(self.root) {
            Ok(relative) => relative
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/"),
            Err(_) => {
                let name = path
                    .file_name()
                    .map(|value| value.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "unnamed".to_owned());
                format!("{category}/{name}")
            }
        }
    }

    fn consume_bytes(&mut self, category: &str, path: &Path, bytes: &[u8]) -> (String, String) {
        let relative = self.relative_path(category, path);
        let digest = hash_bytes(bytes);
        self.files
            .insert(relative.clone(), (path.to_path_buf(), digest.clone()));
        (relative, digest)
    }
}

fn io_error(path: &Path, operation: &str, error: std::io::Error) -> MigrationError {
    MigrationError::new(
        MigrationErrorCode::IoError,
        format!("{operation} '{}': {error}", path.display()),
    )
}

fn read_file(path: &Path) -> MigrationResult<Vec<u8>> {
    fs::read(path).map_err(|error| io_error(path, "read", error))
}

fn list_json_files(dir: &Path) -> MigrationResult<Vec<PathBuf>> {
    let mut out = Vec::new();
    let entries = fs::read_dir(dir).map_err(|error| io_error(dir, "list directory", error))?;
    for entry in entries {
        let entry = entry.map_err(|error| io_error(dir, "read directory entry", error))?;
        let path = entry.path();
        if path.is_file()
            && path
                .extension()
                .is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case("json"))
        {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

fn resolve_single_file(
    root: &Path,
    inputs: &BTreeMap<String, PathBuf>,
    category: &str,
    canonical_files: &[&str],
    directory: Option<&str>,
    extension: &str,
) -> MigrationResult<Option<PathBuf>> {
    if let Some(path) = inputs.get(category) {
        if !path.is_file() {
            return Err(MigrationError::new(
                MigrationErrorCode::InputInvalid,
                format!("--input {category}={} is not a readable file", path.display()),
            ));
        }
        return Ok(Some(path.clone()));
    }
    for candidate in canonical_files {
        let path = root.join(candidate);
        if path.is_file() {
            return Ok(Some(path));
        }
    }
    if let Some(directory) = directory {
        let dir = root.join(directory);
        if dir.is_dir() {
            let mut matches = Vec::new();
            let entries =
                fs::read_dir(&dir).map_err(|error| io_error(&dir, "list directory", error))?;
            for entry in entries {
                let entry =
                    entry.map_err(|error| io_error(&dir, "read directory entry", error))?;
                let path = entry.path();
                if path.is_file()
                    && path
                        .extension()
                        .is_some_and(|ext| ext.to_string_lossy().eq_ignore_ascii_case(extension))
                {
                    matches.push(path);
                }
            }
            matches.sort();
            match matches.len() {
                0 => return Ok(None),
                1 => return Ok(Some(matches.remove(0))),
                _ => {
                    let names: Vec<String> = matches
                        .iter()
                        .map(|path| path.display().to_string())
                        .collect();
                    return Err(MigrationError::new(
                        MigrationErrorCode::InputInvalid,
                        format!(
                            "category '{category}' is ambiguous; candidates: {}; pass --input {category}=<path>",
                            names.join(", ")
                        ),
                    ));
                }
            }
        }
    }
    Ok(None)
}

fn resolve_dir(
    root: &Path,
    inputs: &BTreeMap<String, PathBuf>,
    category: &str,
    canonical: &str,
    nested: &str,
) -> MigrationResult<Option<PathBuf>> {
    if let Some(path) = inputs.get(category) {
        if !path.is_dir() {
            return Err(MigrationError::new(
                MigrationErrorCode::InputInvalid,
                format!("--input {category}={} is not a directory", path.display()),
            ));
        }
        return Ok(Some(path.clone()));
    }
    let direct = root.join(canonical);
    if direct.is_dir() {
        return Ok(Some(direct));
    }
    let base = root.join("working-memory");
    if !base.is_dir() {
        return Ok(None);
    }
    let mut matches = Vec::new();
    let entries = fs::read_dir(&base).map_err(|error| io_error(&base, "list directory", error))?;
    for entry in entries {
        let entry = entry.map_err(|error| io_error(&base, "read directory entry", error))?;
        let path = entry.path();
        if path.is_dir() && path.join(nested).is_dir() {
            matches.push(path.join(nested));
        }
    }
    matches.sort();
    match matches.len() {
        0 => Ok(None),
        1 => Ok(Some(matches.remove(0))),
        _ => Err(MigrationError::new(
            MigrationErrorCode::InputInvalid,
            format!(
                "category '{category}' is ambiguous; pass --input {category}=<directory>"
            ),
        )),
    }
}

fn json_object<'a>(value: &'a Value, path: &str) -> MigrationResult<&'a Map<String, Value>> {
    value.as_object().ok_or_else(|| {
        MigrationError::new(
            MigrationErrorCode::SourceInvalid,
            format!("{path} must be a JSON object"),
        )
    })
}

fn parse_legacy_version(value: &Value, path: &str) -> MigrationResult<i64> {
    let version = value.as_i64().ok_or_else(|| {
        MigrationError::new(
            MigrationErrorCode::SourceCorrupt,
            format!("{path}.domainVersion must be an integer"),
        )
    })?;
    if !(9..=12).contains(&version) {
        return Err(MigrationError::new(
            MigrationErrorCode::VersionUnsupported,
            format!(
                "{path}.domainVersion={version} is outside the supported legacy range 9..=12"
            ),
        ));
    }
    Ok(version)
}

const ROOT_FIELDS: &[&str] = &[
    "memoryId",
    "tenantId",
    "workspaceId",
    "ownerId",
    "generation",
    "headRevisionId",
    "status",
    "schemaVersion",
    "erasureReceipt",
];

const REVISION_FIELDS: &[&str] = &[
    "revisionId",
    "memoryId",
    "generation",
    "schemaVersion",
    "kind",
    "authority",
    "value",
    "subjectId",
    "facetId",
    "objectType",
    "space",
    "knower",
    "observer",
    "sourceRefs",
    "producer",
    "producerVersion",
    "derivation",
    "comparabilityKey",
    "fusionPolicyVersion",
    "scaleVersion",
    "computedAt",
    "observedAt",
    "validFrom",
    "validTo",
    "recordedAt",
    "relationType",
    "relationRefs",
    "supersedesRevisionId",
    "confidence",
    "allowedUses",
    "forbiddenUses",
    "retentionClass",
    "expiresAt",
    "erasureRuleId",
    "changeReason",
    "tags",
    "contentHash",
    "evidenceSnapshot",
    "sources",
    "disagreement",
    "minorityViews",
];

const INGEST_FIELDS: &[&str] = &[
    "operationId",
    "tenantId",
    "sourceRef",
    "extractorVersion",
    "changeReason",
    "candidate",
    "candidates",
    "dedupe",
    "status",
    "leaseUntil",
    "attempt",
    "nextAttemptAt",
    "resultRevisionId",
    "error",
];

const ERASURE_FIELDS: &[&str] = &["ruleId", "targetType", "targetId", "reason", "createdAt"];

const FACET_FIELDS: &[&str] = &[
    "objectType",
    "facetId",
    "dataType",
    "unit",
    "sensitivity",
    "visibilityLayer",
    "defaultVisible",
    "version",
];

const ALIAS_FIELDS: &[&str] = &[
    "tenantId",
    "workspaceId",
    "ownerId",
    "subjectKey",
    "facetKey",
    "text",
    "lang",
    "kind",
    "normalized",
    "sourceRef",
    "changeReason",
    "status",
    "createdAt",
    "retiredAt",
];

const COLD_DOCUMENT_FIELDS: &[&str] = &[
    "docKey",
    "docType",
    "tenantId",
    "workspaceId",
    "ownerId",
    "text",
    "termsVersion",
    "generation",
    "recordedAt",
    "memoryId",
    "revisionId",
    "rootStatus",
    "kind",
    "authority",
    "subjectId",
    "facetId",
    "objectType",
    "observedAt",
    "sourceRefs",
    "relationRefs",
    "sessionId",
    "seq",
    "eventType",
    "eventTime",
    "contentHash",
    "memoryRefs",
];

const COLD_REVIEW_FIELDS: &[&str] = &[
    "reviewId",
    "docKey",
    "score",
    "state",
    "createdAt",
    "claimedAt",
    "attempt",
    "error",
];

const COLD_STATE_FIELDS: &[&str] = &[
    "id",
    "lastRecordedAt",
    "lastRevisionId",
    "generation",
    "builtAt",
    "docCount",
    "lastReconcileAt",
];

struct ParsedLedger {
    domain_version: i64,
    batch: LedgerBatch,
    ledger_keys: BTreeMap<String, Vec<String>>,
    warnings: Vec<String>,
    mappings: Vec<Value>,
    duplicate_deduped: u64,
}

fn parse_ledger_file(
    path: &Path,
    bytes: &[u8],
) -> MigrationResult<ParsedLedger> {
    let value: Value = serde_json::from_slice(bytes).map_err(|error| {
        MigrationError::new(
            MigrationErrorCode::SourceCorrupt,
            format!("ledger file '{}' is not valid JSON: {error}", path.display()),
        )
    })?;
    let object = json_object(&value, "ledger")?;
    if let Some(format) = object.get("format") {
        match format.as_str() {
            Some("logical-tables-v1") => {}
            _ => {
                return Err(MigrationError::new(
                    MigrationErrorCode::VersionUnsupported,
                    format!(
                        "ledger format {} is not supported; expected logical-tables-v1",
                        format
                    ),
                ));
            }
        }
    }
    if let Some(domain) = object.get("domain")
        && domain.as_str() != Some("dao_memory_store")
    {
        return Err(MigrationError::new(
            MigrationErrorCode::SourceInvalid,
            format!("ledger domain {domain} is not dao_memory_store"),
        ));
    }
    let version_value = object.get("domainVersion").ok_or_else(|| {
        MigrationError::new(
            MigrationErrorCode::SourceInvalid,
            "ledger file is missing domainVersion",
        )
    })?;
    let domain_version = parse_legacy_version(version_value, "ledger")?;
    let tables = object
        .get("tables")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                "ledger file is missing the tables object",
            )
        })?;

    let mut batch = LedgerBatch::default();
    let mut ledger_keys: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut warnings = Vec::new();
    let mut mappings = Vec::new();
    let duplicate_deduped = 0u64;
    let mut facet_defaults = 0u64;

    // roots
    let mut root_keys = Vec::new();
    if let Some(records) = tables.get("roots") {
        let map = records.as_object().ok_or_else(|| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                "ledger.tables.roots must be an object",
            )
        })?;
        for (key, record) in map {
            let object = json_object(record, &format!("roots[{key}]"))?;
            ensure_known_fields(object, ROOT_FIELDS, &format!("roots[{key}]"))?;
            if domain_version < 11 && object.get("status").and_then(Value::as_str) == Some("review")
            {
                return Err(MigrationError::new(
                    MigrationErrorCode::SourceInvalid,
                    format!(
                        "roots[{key}] uses status 'review' which was introduced in domain v11 (source is v{domain_version})"
                    ),
                ));
            }
            let parsed = RootRecord::from_json(record).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceInvalid,
                    format!("roots[{key}] violates v12 contract: {error}"),
                )
            })?;
            let expected_key = root_key(&parsed);
            if expected_key != *key {
                return Err(MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("roots key '{key}' does not match derived key '{expected_key}'"),
                ));
            }
            root_keys.push(key.clone());
            batch.roots.push(parsed);
        }
    } else {
        warnings.push("ledger.tables.roots missing; treated as empty".to_owned());
    }
    ledger_keys.insert("roots".to_owned(), root_keys);

    // revisions
    let mut revision_keys = Vec::new();
    if let Some(records) = tables.get("revisions") {
        let map = records.as_object().ok_or_else(|| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                "ledger.tables.revisions must be an object",
            )
        })?;
        for (key, record) in map {
            let object = json_object(record, &format!("revisions[{key}]"))?;
            ensure_known_fields(object, REVISION_FIELDS, &format!("revisions[{key}]"))?;
            let parsed = RevisionRecord::from_json(record).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceInvalid,
                    format!("revisions[{key}] violates v12 contract: {error}"),
                )
            })?;
            let expected_key = revision_key(&parsed);
            if expected_key != *key {
                return Err(MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("revisions key '{key}' does not match derived key '{expected_key}'"),
                ));
            }
            revision_keys.push(key.clone());
            batch.revisions.push(parsed);
        }
    } else {
        warnings.push("ledger.tables.revisions missing; treated as empty".to_owned());
    }
    ledger_keys.insert("revisions".to_owned(), revision_keys);

    // ingest
    let mut ingest_keys = Vec::new();
    if let Some(records) = tables.get("ingest") {
        let map = records.as_object().ok_or_else(|| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                "ledger.tables.ingest must be an object",
            )
        })?;
        for (key, record) in map {
            let object = json_object(record, &format!("ingest[{key}]"))?;
            ensure_known_fields(object, INGEST_FIELDS, &format!("ingest[{key}]"))?;
            let parsed = IngestRecord::from_json(record).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceInvalid,
                    format!("ingest[{key}] violates v12 contract: {error}"),
                )
            })?;
            if ingest_key(&parsed) != *key {
                return Err(MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("ingest key '{key}' does not match operationId"),
                ));
            }
            ingest_keys.push(key.clone());
            batch.ingest.push(parsed);
        }
    } else {
        warnings.push("ledger.tables.ingest missing; treated as empty".to_owned());
    }
    ledger_keys.insert("ingest".to_owned(), ingest_keys);

    // erasure_rules
    let mut erasure_keys = Vec::new();
    if let Some(records) = tables.get("erasure_rules") {
        let map = records.as_object().ok_or_else(|| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                "ledger.tables.erasure_rules must be an object",
            )
        })?;
        for (key, record) in map {
            let object = json_object(record, &format!("erasure_rules[{key}]"))?;
            ensure_known_fields(object, ERASURE_FIELDS, &format!("erasure_rules[{key}]"))?;
            let parsed = ErasureRule::from_json(record).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceInvalid,
                    format!("erasure_rules[{key}] violates v12 contract: {error}"),
                )
            })?;
            if erasure_key(&parsed) != *key {
                return Err(MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("erasure_rules key '{key}' does not match derived key"),
                ));
            }
            erasure_keys.push(key.clone());
            batch.erasure_rules.push(parsed);
        }
    } else {
        warnings.push("ledger.tables.erasure_rules missing; treated as empty".to_owned());
    }
    ledger_keys.insert("erasure_rules".to_owned(), erasure_keys);

    // facet_schemas (v9–v11 default missing visibility projection)
    let mut facet_keys = Vec::new();
    if let Some(records) = tables.get("facet_schemas") {
        let map = records.as_object().ok_or_else(|| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                "ledger.tables.facet_schemas must be an object",
            )
        })?;
        for (key, record) in map {
            let object = json_object(record, &format!("facet_schemas[{key}]"))?;
            ensure_known_fields(object, FACET_FIELDS, &format!("facet_schemas[{key}]"))?;
            let mut normalized = record.clone();
            if domain_version < 12 {
                if let Some(map) = normalized.as_object_mut() {
                    if !map.contains_key("visibilityLayer") {
                        map.insert(
                            "visibilityLayer".to_owned(),
                            Value::String("default".to_owned()),
                        );
                        facet_defaults += 1;
                    }
                    if !map.contains_key("defaultVisible") {
                        map.insert("defaultVisible".to_owned(), Value::Bool(true));
                        facet_defaults += 1;
                    }
                }
            }
            let parsed = FacetSchemaRecord::from_json(&normalized).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceInvalid,
                    format!("facet_schemas[{key}] violates v12 contract: {error}"),
                )
            })?;
            if facet_schema_key(&parsed) != *key {
                return Err(MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("facet_schemas key '{key}' does not match derived key"),
                ));
            }
            facet_keys.push(key.clone());
            batch.facet_schemas.push(parsed);
        }
    } else {
        warnings.push("ledger.tables.facet_schemas missing; treated as empty".to_owned());
    }
    ledger_keys.insert("facet_schemas".to_owned(), facet_keys);

    // aliases (v10+)
    let mut alias_keys = Vec::new();
    if let Some(records) = tables.get("aliases") {
        let map = records.as_object().ok_or_else(|| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                "ledger.tables.aliases must be an object",
            )
        })?;
        if domain_version < 10 && !map.is_empty() {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!(
                    "aliases table is non-empty but aliases were introduced in domain v10 (source is v{domain_version})"
                ),
            ));
        }
        for (key, record) in map {
            let object = json_object(record, &format!("aliases[{key}]"))?;
            ensure_known_fields(object, ALIAS_FIELDS, &format!("aliases[{key}]"))?;
            let parsed = AliasRecord::from_json(record).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceInvalid,
                    format!("aliases[{key}] violates v12 contract: {error}"),
                )
            })?;
            if alias_key(&parsed) != *key {
                return Err(MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("aliases key '{key}' does not match derived key"),
                ));
            }
            alias_keys.push(key.clone());
            batch.aliases.push(parsed);
        }
    } else {
        warnings.push("ledger.tables.aliases missing; treated as empty".to_owned());
    }
    ledger_keys.insert("aliases".to_owned(), alias_keys);

    mappings.push(json!({
        "source": "ledger.tables (v9..v12 logical-tables-v1)",
        "target": "ledger.sqlite six contract tables",
        "rule": "direct field map; domainVersion normalized to 12; legacy keys verified and recomputed for reverse export",
        "fieldLoss": "none",
        "notes": [
            format!("sourceDomainVersion={domain_version}"),
            format!("facetVisibilityDefaultsApplied={facet_defaults}")
        ]
    }));

    Ok(ParsedLedger {
        domain_version,
        batch,
        ledger_keys,
        warnings,
        mappings,
        duplicate_deduped,
    })
}

struct ParsedTableDump {
    metadata: Map<String, Value>,
    records: Vec<(String, Value)>,
    domain_version: i64,
    duplicate_deduped: u64,
}

fn parse_table_dump_file(
    path: &Path,
    bytes: &[u8],
    expected_table: &str,
) -> MigrationResult<ParsedTableDump> {
    let value: Value = serde_json::from_slice(bytes).map_err(|error| {
        MigrationError::new(
            MigrationErrorCode::SourceCorrupt,
            format!("table dump '{}' is not valid JSON: {error}", path.display()),
        )
    })?;
    let object = json_object(&value, "table dump")?;
    if let Some(format) = object.get("format") {
        match format.as_str() {
            Some("ledger-table-dump-v1") => {}
            _ => {
                return Err(MigrationError::new(
                    MigrationErrorCode::VersionUnsupported,
                    format!("table dump format {format} is not supported"),
                ));
            }
        }
    }
    if let Some(table) = object.get("table")
        && table.as_str() != Some(expected_table)
    {
        return Err(MigrationError::new(
            MigrationErrorCode::SourceInvalid,
            format!("table dump table {table} does not match expected '{expected_table}'"),
        ));
    }
    let version_value = object.get("domainVersion").ok_or_else(|| {
        MigrationError::new(
            MigrationErrorCode::SourceInvalid,
            "table dump is missing domainVersion",
        )
    })?;
    let domain_version = parse_legacy_version(version_value, "table dump")?;
    if let Some(scope) = object.get("scope") {
        Scope::from_json(scope).map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("table dump scope violates contract: {error}"),
            )
        })?;
    }
    let records = object
        .get("records")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                "table dump is missing the records object",
            )
        })?;
    let mut metadata = object.clone();
    metadata.remove("records");
    let mut parsed = Vec::with_capacity(records.len());
    for (key, record) in records {
        json_object(record, &format!("records[{key}]"))?;
        parsed.push((key.clone(), record.clone()));
    }
    Ok(ParsedTableDump {
        metadata,
        records: parsed,
        domain_version,
        duplicate_deduped: 0,
    })
}

fn merge_erasure(
    batch: &mut LedgerBatch,
    dump: ParsedTableDump,
) -> MigrationResult<u64> {
    let mut map: BTreeMap<String, ErasureRule> = BTreeMap::new();
    for record in &batch.erasure_rules {
        map.insert(erasure_key(record), record.clone());
    }
    let mut deduped = dump.duplicate_deduped;
    for (key, record) in dump.records {
        let object = record.as_object().ok_or_else(|| {
            MigrationError::new(MigrationErrorCode::SourceInvalid, "erasure record must be object")
        })?;
        ensure_known_fields(object, ERASURE_FIELDS, &format!("erasure.rules[{key}]"))?;
        let parsed = ErasureRule::from_json(&record).map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("erasure record '{key}' violates v12 contract: {error}"),
            )
        })?;
        if erasure_key(&parsed) != key {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceCorrupt,
                format!("erasure record key '{key}' does not match derived key"),
            ));
        }
        if let Some(existing) = map.get(&key) {
            if existing == &parsed {
                deduped += 1;
            } else {
                return Err(MigrationError::new(
                    MigrationErrorCode::Conflict,
                    format!(
                        "erasure rule '{key}' exists in both ledger and erasure dump with different content"
                    ),
                ));
            }
        } else {
            map.insert(key, parsed);
        }
    }
    batch.erasure_rules = map.into_values().collect();
    Ok(deduped)
}

fn merge_outbox(
    batch: &mut LedgerBatch,
    dump: ParsedTableDump,
) -> MigrationResult<u64> {
    let mut map: BTreeMap<String, IngestRecord> = BTreeMap::new();
    for record in &batch.ingest {
        map.insert(ingest_key(record), record.clone());
    }
    let mut deduped = dump.duplicate_deduped;
    for (key, record) in dump.records {
        let object = record.as_object().ok_or_else(|| {
            MigrationError::new(MigrationErrorCode::SourceInvalid, "outbox record must be object")
        })?;
        ensure_known_fields(object, INGEST_FIELDS, &format!("outbox.records[{key}]"))?;
        let parsed = IngestRecord::from_json(&record).map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("outbox record '{key}' violates v12 contract: {error}"),
            )
        })?;
        if ingest_key(&parsed) != key {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceCorrupt,
                format!("outbox record key '{key}' does not match operationId"),
            ));
        }
        if let Some(existing) = map.get(&key) {
            if existing == &parsed {
                deduped += 1;
            } else {
                return Err(MigrationError::new(
                    MigrationErrorCode::Conflict,
                    format!(
                        "ingest record '{key}' exists in both ledger and outbox dump with different content"
                    ),
                ));
            }
        } else {
            map.insert(key, parsed);
        }
    }
    batch.ingest = map.into_values().collect();
    Ok(deduped)
}

fn validate_batch(batch: &LedgerBatch) -> MigrationResult<()> {
    let mut root_ids: BTreeSet<(String, String, String, String)> = BTreeSet::new();
    let mut revision_ids: BTreeSet<String> = BTreeSet::new();
    for root in &batch.roots {
        root.validate().map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("root '{}' violates contract: {error}", root.memory_id),
            )
        })?;
        if !root_ids.insert((
            root.tenant_id.clone(),
            root.workspace_id.clone(),
            root.owner_id.clone(),
            root.memory_id.clone(),
        )) {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("duplicate root identity '{}'", root.memory_id),
            ));
        }
    }
    for revision in &batch.revisions {
        revision.validate().map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("revision '{}' violates contract: {error}", revision.revision_id),
            )
        })?;
        let violations = check_revision_write(revision);
        if !violations.is_empty() {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!(
                    "revision '{}' violates write governance: {:?}",
                    revision.revision_id, violations
                ),
            ));
        }
        if !revision_ids.insert(revision.revision_id.clone()) {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("duplicate revision id '{}'", revision.revision_id),
            ));
        }
    }
    // Reference integrity: roots point at an existing revision of the memory,
    // every revision belongs to a stored root, supersedes targets exist.
    let root_by_memory: BTreeMap<&str, &RootRecord> = batch
        .roots
        .iter()
        .map(|root| (root.memory_id.as_str(), root))
        .collect();
    let revision_by_id: BTreeMap<&str, &RevisionRecord> = batch
        .revisions
        .iter()
        .map(|revision| (revision.revision_id.as_str(), revision))
        .collect();
    for root in &batch.roots {
        let Some(head) = revision_by_id.get(root.head_revision_id.as_str()) else {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!(
                    "root '{}' points at missing head revision '{}'",
                    root.memory_id, root.head_revision_id
                ),
            ));
        };
        if head.memory_id != root.memory_id {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!(
                    "root '{}' head revision '{}' belongs to '{}'",
                    root.memory_id, root.head_revision_id, head.memory_id
                ),
            ));
        }
    }
    for revision in &batch.revisions {
        if !root_by_memory.contains_key(revision.memory_id.as_str()) {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!(
                    "revision '{}' belongs to memory '{}' with no root",
                    revision.revision_id, revision.memory_id
                ),
            ));
        }
        if let Some(supersedes) = revision.supersedes_revision_id.as_deref()
            && !supersedes.is_empty()
            && !revision_ids.contains(supersedes)
        {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!(
                    "revision '{}' supersedes missing revision '{supersedes}'",
                    revision.revision_id
                ),
            ));
        }
    }
    let mut ingest_ids = BTreeSet::new();
    for record in &batch.ingest {
        record.validate().map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("ingest '{}' violates contract: {error}", record.operation_id),
            )
        })?;
        let violations = check_candidate_write(&record.source_ref, &record.change_reason);
        if !violations.is_empty() {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!(
                    "ingest '{}' violates write governance: {:?}",
                    record.operation_id, violations
                ),
            ));
        }
        if !ingest_ids.insert(record.operation_id.clone()) {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("duplicate ingest operation '{}'", record.operation_id),
            ));
        }
    }
    let mut erasure_targets = BTreeSet::new();
    for rule in &batch.erasure_rules {
        rule.validate().map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("erasure rule '{}' violates contract: {error}", rule.rule_id),
            )
        })?;
        if !erasure_targets.insert((rule.target_type.as_str(), rule.target_id.clone())) {
            return Err(MigrationError::new(
                MigrationErrorCode::Conflict,
                format!(
                    "duplicate erasure target {}:'{}'",
                    rule.target_type.as_str(),
                    rule.target_id
                ),
            ));
        }
    }
    let mut facet_ids = BTreeSet::new();
    for schema in &batch.facet_schemas {
        schema.validate().map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!(
                    "facet schema {}/{} v{} violates contract: {error}",
                    schema.object_type, schema.facet_id, schema.version
                ),
            )
        })?;
        if !facet_ids.insert((
            schema.object_type.clone(),
            schema.facet_id.clone(),
            schema.version,
        )) {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!(
                    "duplicate facet schema {}/{} v{}",
                    schema.object_type, schema.facet_id, schema.version
                ),
            ));
        }
    }
    let mut alias_ids = BTreeSet::new();
    let mut alias_siblings: BTreeMap<(String, String, String, String, String, String), i64> =
        BTreeMap::new();
    for alias in &batch.aliases {
        alias.validate().map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("alias '{}' violates contract: {error}", alias.text),
            )
        })?;
        let violations = check_alias_write(alias);
        if !violations.is_empty() {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("alias '{}' violates write governance: {:?}", alias.text, violations),
            ));
        }
        let identity = (
            alias.tenant_id.clone(),
            alias.workspace_id.clone(),
            alias.owner_id.clone(),
            alias.subject_key.clone(),
            alias.facet_key.clone(),
            alias.lang.to_lowercase(),
            alias.kind.as_str().to_owned(),
            alias.normalized.clone(),
        );
        if !alias_ids.insert(identity.clone()) {
            return Err(MigrationError::new(
                MigrationErrorCode::Conflict,
                format!("duplicate alias identity for '{}'", alias.normalized),
            ));
        }
        let sibling_key = (
            alias.tenant_id.clone(),
            alias.workspace_id.clone(),
            alias.owner_id.clone(),
            alias.subject_key.clone(),
            alias.facet_key.clone(),
            alias.lang.to_lowercase(),
        );
        let count = alias_siblings.entry(sibling_key).or_insert(0);
        *count += 1;
    }
    let capacity = StoreCapacity::default();
    if batch.roots.len() as i64 > capacity.max_roots
        || batch.revisions.len() as i64 > capacity.max_revisions
        || batch.ingest.len() as i64 > capacity.max_ingest
        || batch.erasure_rules.len() as i64 > capacity.max_erasure_rules
        || batch.facet_schemas.len() as i64 > capacity.max_facet_schemas
        || batch.aliases.len() as i64 > capacity.max_aliases
    {
        return Err(MigrationError::new(
            MigrationErrorCode::CapacityExceeded,
            "legacy record counts exceed the new ledger capacity bounds",
        ));
    }
    if alias_siblings.values().any(|count| *count > capacity.max_aliases_per_facet) {
        return Err(MigrationError::new(
            MigrationErrorCode::CapacityExceeded,
            "legacy alias siblings exceed maxAliasesPerFacet (16)",
        ));
    }
    Ok(())
}

fn read_cold_file(path: &Path, bytes: &[u8]) -> MigrationResult<LegacyCold> {
    if bytes.is_empty() {
        return Err(MigrationError::new(
            MigrationErrorCode::SourceCorrupt,
            "cold sqlite file is empty",
        ));
    }
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| {
        MigrationError::new(
            MigrationErrorCode::SourceCorrupt,
            format!("open legacy cold sqlite '{}': {error}", path.display()),
        )
    })?;
    let mut table_names = BTreeSet::new();
    {
        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("inspect legacy cold sqlite: {error}"),
                )
            })?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("inspect legacy cold tables: {error}"),
                )
            })?;
        for row in rows {
            table_names.insert(row.map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("read legacy cold table name: {error}"),
                )
            })?);
        }
    }
    for required in ["documents", "reviews", "state"] {
        if !table_names.contains(required) {
            return Err(MigrationError::new(
                MigrationErrorCode::VersionUnsupported,
                format!(
                    "legacy cold sqlite '{}' lacks required table '{required}' (unsupported cold layout)",
                    path.display()
                ),
            ));
        }
    }

    let mut documents = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT key, value FROM documents ORDER BY rowid")
            .map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("read legacy cold documents: {error}"),
                )
            })?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("read legacy cold documents: {error}"),
                )
            })?;
        for row in rows {
            let (key, text) = row.map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("read legacy cold document row: {error}"),
                )
            })?;
            let raw: Value = serde_json::from_str(&text).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("cold document '{key}' holds invalid JSON: {error}"),
                )
            })?;
            let object = json_object(&raw, &format!("cold.documents[{key}]"))?;
            ensure_known_fields(object, COLD_DOCUMENT_FIELDS, &format!("cold.documents[{key}]"))?;
            let document = ColdDocument::from_json(&raw).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceInvalid,
                    format!("cold document '{key}' violates contract: {error}"),
                )
            })?;
            if document.doc_key != key {
                return Err(MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("cold document key '{key}' does not match docKey '{}'", document.doc_key),
                ));
            }
            documents.push((key, document));
        }
    }
    let mut reviews = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT key, value FROM reviews ORDER BY rowid")
            .map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("read legacy cold reviews: {error}"),
                )
            })?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("read legacy cold reviews: {error}"),
                )
            })?;
        for row in rows {
            let (key, text) = row.map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("read legacy cold review row: {error}"),
                )
            })?;
            let raw: Value = serde_json::from_str(&text).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("cold review '{key}' holds invalid JSON: {error}"),
                )
            })?;
            let object = json_object(&raw, &format!("cold.reviews[{key}]"))?;
            ensure_known_fields(object, COLD_REVIEW_FIELDS, &format!("cold.reviews[{key}]"))?;
            let review = ColdReview::from_json(&raw).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceInvalid,
                    format!("cold review '{key}' violates contract: {error}"),
                )
            })?;
            if review.review_id != key {
                return Err(MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("cold review key '{key}' does not match reviewId '{}'", review.review_id),
                ));
            }
            reviews.push((key, review));
        }
    }
    let mut states = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT key, value FROM state ORDER BY rowid")
            .map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("read legacy cold state: {error}"),
                )
            })?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("read legacy cold state: {error}"),
                )
            })?;
        for row in rows {
            let (key, text) = row.map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("read legacy cold state row: {error}"),
                )
            })?;
            let raw: Value = serde_json::from_str(&text).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceCorrupt,
                    format!("cold state '{key}' holds invalid JSON: {error}"),
                )
            })?;
            let object = json_object(&raw, &format!("cold.state[{key}]"))?;
            ensure_known_fields(object, COLD_STATE_FIELDS, &format!("cold.state[{key}]"))?;
            let state = ColdState::from_json(&raw).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::SourceInvalid,
                    format!("cold state '{key}' violates contract: {error}"),
                )
            })?;
            if key != "singleton" {
                return Err(MigrationError::new(
                    MigrationErrorCode::VersionUnsupported,
                    format!("cold state key '{key}' is not the singleton watermark"),
                ));
            }
            states.push((key, state));
        }
    }

    let mut counts = BTreeMap::new();
    counts.insert("documents".to_owned(), documents.len() as i64);
    counts.insert("reviews".to_owned(), reviews.len() as i64);
    counts.insert("state".to_owned(), states.len() as i64);

    let doc_map: BTreeMap<String, Value> = documents
        .iter()
        .map(|(key, doc)| (key.clone(), doc.to_json()))
        .collect();
    let review_map: BTreeMap<String, Value> = reviews
        .iter()
        .map(|(key, review)| (key.clone(), review.to_json()))
        .collect();
    let state_map: BTreeMap<String, Value> = states
        .iter()
        .map(|(key, state)| (key.clone(), state.to_json()))
        .collect();
    let mut hashes = BTreeMap::new();
    hashes.insert("documents".to_owned(), hash_records(&doc_map));
    hashes.insert("reviews".to_owned(), hash_records(&review_map));
    hashes.insert("state".to_owned(), hash_records(&state_map));

    Ok(LegacyCold {
        documents,
        reviews,
        states,
        counts,
        hashes,
    })
}

fn validate_auxiliary(
    category: &str,
    value: &Value,
    path: &str,
) -> MigrationResult<(Value, u64)> {
    let object = value.as_object().ok_or_else(|| {
        MigrationError::new(
            MigrationErrorCode::SourceInvalid,
            format!("{path} must be a JSON object"),
        )
    })?;
    let version = object.get("version").cloned().ok_or_else(|| {
        MigrationError::new(
            MigrationErrorCode::VersionUnsupported,
            format!("{path} is missing legacy version"),
        )
    })?;
    let require_int_one = |_field: &str| -> MigrationResult<()> {
        if version.as_i64() != Some(1) {
            return Err(MigrationError::new(
                MigrationErrorCode::VersionUnsupported,
                format!("{path} version {version} is not supported (expected 1 for {category})"),
            ));
        }
        Ok(())
    };
    let records = match category {
        "working-memory-documents" => {
            require_int_one("version")?;
            for field in ["wmId", "sessionId", "scope", "status", "revision", "entries"] {
                if !object.contains_key(field) {
                    return Err(MigrationError::new(
                        MigrationErrorCode::SourceInvalid,
                        format!("{path} is missing working-memory field '{field}'"),
                    ));
                }
            }
            1
        }
        "working-memory-summaries" => {
            require_int_one("version")?;
            for field in ["summaryId", "sessionId", "wmId", "sourceRevision"] {
                if !object.contains_key(field) {
                    return Err(MigrationError::new(
                        MigrationErrorCode::SourceInvalid,
                        format!("{path} is missing summary field '{field}'"),
                    ));
                }
            }
            1
        }
        "vector-index" => {
            if !matches!(version.as_i64(), Some(1 | 2)) {
                return Err(MigrationError::new(
                    MigrationErrorCode::VersionUnsupported,
                    format!("{path} vector-index version {version} is not supported (expected 1 or 2)"),
                ));
            }
            let entries = object
                .get("entries")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    MigrationError::new(
                        MigrationErrorCode::SourceInvalid,
                        format!("{path} is missing entries array"),
                    )
                })?;
            entries.len() as u64
        }
        "alias-vector" => {
            require_int_one("version")?;
            let entries = object
                .get("entries")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    MigrationError::new(
                        MigrationErrorCode::SourceInvalid,
                        format!("{path} is missing entries array"),
                    )
                })?;
            entries.len() as u64
        }
        "usage-counter" => {
            require_int_one("version")?;
            let scopes = object
                .get("scopes")
                .and_then(Value::as_object)
                .ok_or_else(|| {
                    MigrationError::new(
                        MigrationErrorCode::SourceInvalid,
                        format!("{path} is missing scopes object"),
                    )
                })?;
            scopes.len() as u64
        }
        "p2" => {
            require_int_one("version")?;
            let context = object
                .get("contextTree")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            let semantic = object
                .get("semanticTree")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            (context + semantic) as u64
        }
        "agent-state" => {
            if version.as_str() != Some("dao-agent-state-v1") {
                return Err(MigrationError::new(
                    MigrationErrorCode::VersionUnsupported,
                    format!(
                        "{path} agent-state version {version} is not supported (expected dao-agent-state-v1)"
                    ),
                ));
            }
            object
                .get("openLoops")
                .and_then(Value::as_array)
                .map_or(0, Vec::len) as u64
        }
        "forgetting-proposals" => {
            require_int_one("version")?;
            let proposals = object
                .get("proposals")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    MigrationError::new(
                        MigrationErrorCode::SourceInvalid,
                        format!("{path} is missing proposals array"),
                    )
                })?;
            proposals.len() as u64
        }
        other => {
            return Err(MigrationError::new(
                MigrationErrorCode::InputInvalid,
                format!("unknown auxiliary category '{other}'"),
            ));
        }
    };
    Ok((version, records))
}

fn collect_preserved_dir(
    collector: &mut FileCollector<'_>,
    category: &str,
    dir: &Path,
    preserved: &mut Vec<PreservedFile>,
    summary: &mut Value,
) -> MigrationResult<()> {
    let files = list_json_files(dir)?;
    let mut records_total = 0u64;
    let mut bytes_total = 0u64;
    let mut versions: BTreeSet<String> = BTreeSet::new();
    for path in &files {
        let bytes = read_file(path)?;
        let value: Value = serde_json::from_slice(&bytes).map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::SourceCorrupt,
                format!("'{}' is not valid JSON: {error}", path.display()),
            )
        })?;
        let (version, records) =
            validate_auxiliary(category, &value, &path.display().to_string())?;
        let (relative, digest) = collector.consume_bytes(category, path, &bytes);
        versions.insert(
            version
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| version.to_string()),
        );
        records_total += records;
        bytes_total += bytes.len() as u64;
        preserved.push(PreservedFile {
            category: category.to_owned(),
            relative_path: relative,
            bytes,
            sha256: digest,
            legacy_version: version,
            record_count: records,
        });
    }
    if let Some(map) = summary.as_object_mut() {
        map.insert(
            category.to_owned(),
            json!({
                "files": files.len(),
                "records": records_total,
                "bytes": bytes_total,
                "versions": versions.into_iter().collect::<Vec<_>>()
            }),
        );
    }
    Ok(())
}

fn collect_preserved_file(
    collector: &mut FileCollector<'_>,
    category: &str,
    path: &Path,
    preserved: &mut Vec<PreservedFile>,
    summary: &mut Value,
) -> MigrationResult<()> {
    let bytes = read_file(path)?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|error| {
        MigrationError::new(
            MigrationErrorCode::SourceCorrupt,
            format!("'{}' is not valid JSON: {error}", path.display()),
        )
    })?;
    let (version, records) = validate_auxiliary(category, &value, &path.display().to_string())?;
    let (relative, digest) = collector.consume_bytes(category, path, &bytes);
    let bytes_len = bytes.len() as u64;
    preserved.push(PreservedFile {
        category: category.to_owned(),
        relative_path: relative,
        bytes,
        sha256: digest,
        legacy_version: version.clone(),
        record_count: records,
    });
    if let Some(map) = summary.as_object_mut() {
        map.insert(
            category.to_owned(),
            json!({
                "files": 1,
                "records": records,
                "bytes": bytes_len,
                "versions": [version.as_str().map(str::to_owned).unwrap_or_else(|| version.to_string())]
            }),
        );
    }
    Ok(())
}

/// Load and validate a legacy source root without writing anything.
pub(crate) fn load_legacy(
    source: &Path,
    inputs: &BTreeMap<String, PathBuf>,
) -> MigrationResult<LegacyBundle> {
    if !source.is_dir() {
        return Err(MigrationError::new(
            MigrationErrorCode::InputInvalid,
            format!("source '{}' is not a directory", source.display()),
        ));
    }
    for key in inputs.keys() {
        if !INPUT_CATEGORIES.contains(&key.as_str()) {
            return Err(MigrationError::new(
                MigrationErrorCode::InputInvalid,
                format!(
                    "unknown --input category '{key}'; supported: {}",
                    INPUT_CATEGORIES.join(", ")
                ),
            ));
        }
    }
    let mut collector = FileCollector::new(source);

    // Ledger logical dump.
    let ledger_path = resolve_single_file(
        source,
        inputs,
        "ledger",
        &["ledger/ledger.json", "ledger.json"],
        Some("ledger"),
        "json",
    )?
    .ok_or_else(|| {
        MigrationError::new(
            MigrationErrorCode::InputInvalid,
            "no legacy ledger file found (expected ledger/ledger.json or --input ledger=<path>)",
        )
    })?;
    let ledger_bytes = read_file(&ledger_path)?;
    let (_, ledger_digest) = collector.consume_bytes("ledger", &ledger_path, &ledger_bytes);
    let _ = ledger_digest;
    let parsed_ledger = parse_ledger_file(&ledger_path, &ledger_bytes)?;
    let domain_version = parsed_ledger.domain_version;
    let mut batch = parsed_ledger.batch;
    let mut duplicate_deduped = parsed_ledger.duplicate_deduped;
    let mut warnings = parsed_ledger.warnings;
    let mut mappings = parsed_ledger.mappings;
    let ledger_keys = parsed_ledger.ledger_keys;

    // Separate erasure dump (optional).
    let mut separate: BTreeMap<String, Option<LegacyEnvelope>> = BTreeMap::new();
    if let Some(path) = resolve_single_file(
        source,
        inputs,
        "erasure",
        &["erasure/erasure.json", "erasure.json"],
        Some("erasure"),
        "json",
    )? {
        let bytes = read_file(&path)?;
        collector.consume_bytes("erasure", &path, &bytes);
        let dump = parse_table_dump_file(&path, &bytes, "erasure_rules")?;
        let keys: Vec<String> = dump.records.iter().map(|(key, _)| key.clone()).collect();
        let metadata = dump.metadata.clone();
        if dump.domain_version != domain_version {
            warnings.push(format!(
                "erasure dump domainVersion {} differs from ledger domainVersion {domain_version}; both are in supported range",
                dump.domain_version
            ));
        }
        duplicate_deduped += merge_erasure(&mut batch, dump)?;
        separate.insert(
            "erasure".to_owned(),
            Some(LegacyEnvelope { metadata, keys }),
        );
    } else {
        separate.insert("erasure".to_owned(), None);
    }

    // Separate outbox dump (optional).
    if let Some(path) = resolve_single_file(
        source,
        inputs,
        "outbox",
        &["outbox/outbox.json", "outbox.json"],
        Some("outbox"),
        "json",
    )? {
        let bytes = read_file(&path)?;
        collector.consume_bytes("outbox", &path, &bytes);
        let dump = parse_table_dump_file(&path, &bytes, "ingest")?;
        let keys: Vec<String> = dump.records.iter().map(|(key, _)| key.clone()).collect();
        let metadata = dump.metadata.clone();
        if dump.domain_version != domain_version {
            warnings.push(format!(
                "outbox dump domainVersion {} differs from ledger domainVersion {domain_version}; both are in supported range",
                dump.domain_version
            ));
        }
        duplicate_deduped += merge_outbox(&mut batch, dump)?;
        separate.insert("outbox".to_owned(), Some(LegacyEnvelope { metadata, keys }));
    } else {
        separate.insert("outbox".to_owned(), None);
    }

    validate_batch(&batch)?;

    if duplicate_deduped > 0 {
        mappings.push(json!({
            "source": "erasure/outbox table dumps merged with ledger tables",
            "target": "erasure_rules/ingest",
            "rule": "identical duplicate records deduplicated; differing duplicates rejected",
            "fieldLoss": "none",
            "notes": [format!("duplicateRecordsDeduplicated={duplicate_deduped}")]
        }));
    } else {
        mappings.push(json!({
            "source": "erasure/outbox table dumps (optional) merged with ledger tables",
            "target": "erasure_rules/ingest",
            "rule": "identity-key union; identical duplicates deduplicated; differing duplicates rejected",
            "fieldLoss": "none",
            "notes": []
        }));
    }

    // Cold index (optional legacy SQLite, read-only).
    let cold = if let Some(path) = resolve_single_file(
        source,
        inputs,
        "cold",
        &["cold/cold.sqlite", "cold.sqlite"],
        Some("cold"),
        "sqlite",
    )? {
        let bytes = read_file(&path)?;
        collector.consume_bytes("cold", &path, &bytes);
        let parsed = read_cold_file(&path, &bytes)?;
        mappings.push(json!({
            "source": "cold legacy three-table SQLite (documents/reviews/state)",
            "target": "cold.sqlite three-table SQLite",
            "rule": "row copy after contract validation; state watermark preserved; canonical JSON reserialization",
            "fieldLoss": "none",
            "notes": [
                format!("documents={}", parsed.documents.len()),
                format!("reviews={}", parsed.reviews.len()),
                format!("state={}", parsed.states.len())
            ]
        }));
        Some(parsed)
    } else {
        None
    };

    // Preserved auxiliary files (no destination tables in the new schemas).
    let mut preserved_files = Vec::new();
    let mut aux_summary = json!({});

    if let Some(dir) = resolve_dir(
        source,
        inputs,
        "working-memory-documents",
        "working-memory/documents",
        "documents",
    )? {
        collect_preserved_dir(
            &mut collector,
            "working-memory-documents",
            &dir,
            &mut preserved_files,
            &mut aux_summary,
        )?;
    }
    if let Some(dir) = resolve_dir(
        source,
        inputs,
        "working-memory-summaries",
        "working-memory/summaries",
        "summaries",
    )? {
        collect_preserved_dir(
            &mut collector,
            "working-memory-summaries",
            &dir,
            &mut preserved_files,
            &mut aux_summary,
        )?;
    }
    let file_categories = [
        (
            "vector-index",
            &["vector-index.json", "vector-index/vector-index.json"][..],
            Some("vector-index"),
        ),
        (
            "alias-vector",
            &["alias-vector.json", "alias-vector/alias-vector.json"][..],
            Some("alias-vector"),
        ),
        (
            "usage-counter",
            &["usage-counter.json", "usage-counter/usage-counter.json"][..],
            Some("usage-counter"),
        ),
        ("p2", &["p2.json", "p2/p2.json"][..], Some("p2")),
        (
            "agent-state",
            &["agent-state.json", "agent-state/agent-state.json"][..],
            Some("agent-state"),
        ),
        (
            "forgetting-proposals",
            &["forgetting-proposals.json", "forgetting-proposals/forgetting-proposals.json"][..],
            Some("forgetting-proposals"),
        ),
    ];
    for (category, canonical, directory) in file_categories {
        if let Some(path) = resolve_single_file(
            source, inputs, category, canonical, directory, "json",
        )? {
            collect_preserved_file(
                &mut collector,
                category,
                &path,
                &mut preserved_files,
                &mut aux_summary,
            )?;
        }
    }

    if !preserved_files.is_empty() {
        mappings.push(json!({
            "source": "working-memory/summaries/vector-index/alias-vector/usage-counter/p2/agent-state/forgetting-proposals",
            "target": "legacy-preserved/ (byte-identical archive)",
            "rule": "no destination table exists in T-I11/T-I22/T-I12 schemas; files validated for supported legacy version then preserved byte-for-byte and listed in manifest",
            "fieldLoss": "none (opaque preservation; not transformed into SQLite tables)",
            "notes": [format!("preservedFiles={}", preserved_files.len())]
        }));
    }

    // Unrecognized top-level entries: report, never silently ignore.
    let recognized_top: BTreeSet<String> = collector
        .files
        .keys()
        .filter_map(|relative| relative.split('/').next().map(str::to_owned))
        .chain(
            [
                "ledger",
                "erasure",
                "outbox",
                "cold",
                "working-memory",
                "vector-index",
                "alias-vector",
                "usage-counter",
                "p2",
                "agent-state",
                "forgetting-proposals",
            ]
            .into_iter()
            .map(str::to_owned),
        )
        .collect();
    let entries = fs::read_dir(source).map_err(|error| io_error(source, "list source", error))?;
    for entry in entries {
        let entry = entry.map_err(|error| io_error(source, "read source entry", error))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if recognized_top.contains(&name) {
            continue;
        }
        let path = entry.path();
        if path.is_file() {
            let bytes = read_file(&path)?;
            let mut object = Map::new();
            object.insert("path".to_owned(), Value::String(name));
            object.insert("kind".to_owned(), Value::String("file".to_owned()));
            object.insert("bytes".to_owned(), Value::from(bytes.len() as u64));
            object.insert("sha256".to_owned(), Value::String(hash_bytes(&bytes)));
            collector.unrecognized.push(Value::Object(object));
        } else {
            collector.unrecognized.push(json!({
                "path": name,
                "kind": if path.is_dir() { "directory" } else { "other" }
            }));
        }
    }
    collector.unrecognized.sort_by(|a, b| {
        a.get("path")
            .and_then(Value::as_str)
            .cmp(&b.get("path").and_then(Value::as_str))
    });
    if !collector.unrecognized.is_empty() {
        warnings.push(format!(
            "{} unrecognized source entries were not consumed (listed in manifest.unrecognizedEntries)",
            collector.unrecognized.len()
        ));
    }

    if collector.files.is_empty() {
        return Err(MigrationError::new(
            MigrationErrorCode::InputInvalid,
            "legacy source contains no recognized migration inputs",
        ));
    }

    // Fingerprint over consumed files only, sorted by relative path.
    let mut fingerprint_lines = String::new();
    for (relative, (_, digest)) in &collector.files {
        fingerprint_lines.push_str(relative);
        fingerprint_lines.push('\t');
        fingerprint_lines.push_str(digest);
        fingerprint_lines.push('\n');
    }
    let source_fingerprint = hash_bytes(fingerprint_lines.as_bytes());

    let source_files: BTreeMap<String, String> = collector
        .files
        .iter()
        .map(|(relative, (_, digest))| (relative.clone(), digest.clone()))
        .collect();
    let file_sources = collector
        .files
        .into_iter()
        .map(|(relative, (path, _))| (relative, path))
        .collect();

    let table_hashes = batch_hashes(&batch);
    let batch_maps = batch_record_maps(&batch);
    let mut ledger_counts = Map::new();
    for table in [
        "roots",
        "revisions",
        "ingest",
        "erasure_rules",
        "facet_schemas",
        "aliases",
    ] {
        ledger_counts.insert(
            table.to_owned(),
            Value::from(batch_maps.get(table).map_or(0, BTreeMap::len) as u64),
        );
    }
    let cold_counts = cold.as_ref().map(|cold| {
        let mut map = Map::new();
        for (key, value) in &cold.counts {
            map.insert(key.clone(), Value::from(*value));
        }
        Value::Object(map)
    });
    let cold_hashes = cold.as_ref().map(|cold| {
        let mut map = Map::new();
        for (key, value) in &cold.hashes {
            map.insert(key.clone(), Value::String(value.clone()));
        }
        Value::Object(map)
    });
    let counts = json!({
        "ledger": Value::Object(ledger_counts),
        "cold": cold_counts.unwrap_or(Value::Null),
        "auxiliary": aux_summary
    });

    Ok(LegacyBundle {
        source_fingerprint,
        source_files,
        file_sources,
        domain_version,
        batch,
        ledger_keys,
        separate,
        cold,
        preserved_files,
        aux_summary,
        counts,
        table_hashes,
        cold_hashes,
        mappings,
        unrecognized: collector.unrecognized,
        warnings,
    })
}

/// Convenience for callers that need the expected record maps of a bundle.
pub(crate) fn bundle_record_maps(bundle: &LegacyBundle) -> BTreeMap<&'static str, BTreeMap<String, Value>> {
    batch_record_maps(&bundle.batch)
}
