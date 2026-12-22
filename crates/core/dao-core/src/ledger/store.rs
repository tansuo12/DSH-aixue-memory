// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! New-format SQLite ledger: schema/version checks, serialized transactions,
//! and read/write APIs for the six contract tables.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use rusqlite::types::Type;
use rusqlite::{
    Connection, Error as SqliteError, ErrorCode as SqliteErrorCode, OptionalExtension, Row, params,
};
use serde_json::{Map, Value};

use super::error::{LedgerError, LedgerResult};
use super::governance::{check_alias_write, check_candidate_write, check_revision_write};
use super::lock::WriterLock;
use super::model::{
    AliasKind, AliasRecord, ErasureRule, ErasureTargetType, FacetSchemaRecord, IngestRecord,
    LedgerBatch, MemoryStatus, RevisionRecord, RootRecord, Scope,
};
use super::schema::{DOMAIN_VERSION, LEDGER_FORMAT_VERSION, LEDGER_TABLES, SCHEMA_SQL};

/// Default lock wait before SQLite reports SQLITE_BUSY (matches cold sqlite-store).
pub const DEFAULT_BUSY_TIMEOUT_MS: u64 = 5_000;
/// Default retry count for transient SQLITE_BUSY after busy_timeout expires.
pub const DEFAULT_MAX_BUSY_RETRIES: u32 = 3;
/// Default delay between busy retries.
pub const DEFAULT_RETRY_BACKOFF_MS: u64 = 100;
/// Default attempts before an ingest operation is dead-lettered.
pub const DEFAULT_MAX_ATTEMPTS: i64 = 3;
/// Default first retry backoff for failed ingest operations.
pub const DEFAULT_BASE_BACKOFF_MS: i64 = 1_000;

/// Hard capacity per resident table (defaults from contract baseline §5.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreCapacity {
    pub max_roots: i64,
    pub max_revisions: i64,
    pub max_ingest: i64,
    pub max_erasure_rules: i64,
    pub max_facet_schemas: i64,
    pub max_aliases: i64,
    pub max_aliases_per_facet: i64,
}

impl Default for StoreCapacity {
    fn default() -> Self {
        Self {
            max_roots: 10_000,
            max_revisions: 50_000,
            max_ingest: 10_000,
            max_erasure_rules: 10_000,
            max_facet_schemas: 1_000,
            max_aliases: 50_000,
            max_aliases_per_facet: 16,
        }
    }
}

/// Outbox retry bounds (defaults match `dao-memory-store` `DEFAULT_STORE_LIMITS`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboxLimits {
    pub max_attempts: i64,
    pub base_backoff_ms: i64,
}

impl Default for OutboxLimits {
    fn default() -> Self {
        Self {
            max_attempts: DEFAULT_MAX_ATTEMPTS,
            base_backoff_ms: DEFAULT_BASE_BACKOFF_MS,
        }
    }
}

/// Ledger connection options.
#[derive(Debug, Clone)]
pub struct LedgerOptions {
    pub busy_timeout_ms: u64,
    pub max_busy_retries: u32,
    pub retry_backoff_ms: u64,
    pub capacity: StoreCapacity,
    pub outbox: OutboxLimits,
}

impl Default for LedgerOptions {
    fn default() -> Self {
        Self {
            busy_timeout_ms: DEFAULT_BUSY_TIMEOUT_MS,
            max_busy_retries: DEFAULT_MAX_BUSY_RETRIES,
            retry_backoff_ms: DEFAULT_RETRY_BACKOFF_MS,
            capacity: StoreCapacity::default(),
            outbox: OutboxLimits::default(),
        }
    }
}

/// Read-only snapshot of the connection's effective PRAGMAs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerPragmaState {
    pub journal_mode: String,
    pub synchronous: i64,
    pub busy_timeout_ms: i64,
    pub foreign_keys: i64,
    pub user_version: i64,
}

/// Explicit format metadata stored in `ledger_meta` and `PRAGMA user_version`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerFormatInfo {
    pub format_version: i64,
    pub domain_version: i64,
    pub user_version: i64,
}

/// Single-connection SQLite ledger.
pub struct Ledger {
    pub(crate) conn: Connection,
    pub(crate) path: Option<PathBuf>,
    pub(crate) options: LedgerOptions,
    writer_lock: Option<WriterLock>,
}

pub(crate) const ROOT_COLUMNS: &str = "memoryId, tenantId, workspaceId, ownerId, generation, headRevisionId, status, schemaVersion, erasureReceipt";

pub(crate) const REVISION_COLUMNS: &str = "revisionId, memoryId, generation, schemaVersion, kind, authority, value, subjectId, facetId, objectType, space, knower, observer, sourceRefs, producer, producerVersion, derivation, comparabilityKey, fusionPolicyVersion, scaleVersion, computedAt, observedAt, validFrom, validTo, recordedAt, relationType, relationRefs, supersedesRevisionId, confidence, allowedUses, forbiddenUses, retentionClass, expiresAt, erasureRuleId, changeReason, tags, contentHash, evidenceSnapshot, sources, disagreement, minorityViews";

pub(crate) const INGEST_COLUMNS: &str = "operationId, tenantId, sourceRef, extractorVersion, changeReason, candidate, candidates, dedupe, status, leaseUntil, attempt, nextAttemptAt, resultRevisionId, error";

pub(crate) const ERASURE_COLUMNS: &str = "ruleId, targetType, targetId, reason, createdAt";

const FACET_COLUMNS: &str = "objectType, facetId, dataType, unit, sensitivity, visibilityLayer, defaultVisible, version";

pub(crate) const ALIAS_COLUMNS: &str = "tenantId, workspaceId, ownerId, subjectKey, facetKey, text, lang, kind, normalized, sourceRef, changeReason, status, createdAt, retiredAt";

pub(crate) fn map_busy_or(error: &SqliteError, busy: impl FnOnce(&SqliteError) -> LedgerError) -> Option<LedgerError> {
    if let SqliteError::SqliteFailure(failure, _) = error
        && matches!(
            failure.code,
            SqliteErrorCode::DatabaseBusy | SqliteErrorCode::DatabaseLocked
        )
    {
        return Some(busy(error));
    }
    None
}

pub(crate) fn map_read_error(error: SqliteError) -> LedgerError {
    if let Some(mapped) = map_busy_or(&error, |err| LedgerError::busy(err.to_string())) {
        return mapped;
    }
    if let SqliteError::SqliteFailure(failure, _) = &error
        && matches!(
            failure.code,
            SqliteErrorCode::DatabaseCorrupt | SqliteErrorCode::NotADatabase
        )
    {
        return LedgerError::quarantined(error.to_string());
    }
    LedgerError::quarantined(error.to_string())
}

pub(crate) fn map_write_error(error: SqliteError) -> LedgerError {
    if let Some(mapped) = map_busy_or(&error, |err| LedgerError::busy(err.to_string())) {
        return mapped;
    }
    if let SqliteError::SqliteFailure(failure, _) = &error {
        match failure.code {
            SqliteErrorCode::ConstraintViolation => {
                let extended = failure.extended_code.get();
                if extended == rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY
                    || extended == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
                {
                    return LedgerError::conflict(format!("duplicate key: {error}"));
                }
                return LedgerError::input_invalid(format!("constraint violation: {error}"));
            }
            SqliteErrorCode::DatabaseCorrupt | SqliteErrorCode::NotADatabase => {
                return LedgerError::quarantined(error.to_string());
            }
            _ => return LedgerError::quarantined(error.to_string()),
        }
    }
    LedgerError::quarantined(error.to_string())
}

fn json_text(value: &Value) -> LedgerResult<String> {
    serde_json::to_string(value)
        .map_err(|error| LedgerError::input_invalid(format!("cannot serialize JSON: {error}")))
}

fn json_cell(row: &Row<'_>, index: usize) -> rusqlite::Result<Value> {
    let text: String = row.get(index)?;
    serde_json::from_str(&text).map_err(|error| {
        SqliteError::FromSqlConversionFailure(index, Type::Text, Box::new(error))
    })
}

fn opt_json_cell(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<Value>> {
    let text: Option<String> = row.get(index)?;
    match text {
        None => Ok(None),
        Some(text) => serde_json::from_str(&text).map(Some).map_err(|error| {
            SqliteError::FromSqlConversionFailure(index, Type::Text, Box::new(error))
        }),
    }
}

fn bool_cell(row: &Row<'_>, index: usize) -> rusqlite::Result<bool> {
    let value: i64 = row.get(index)?;
    match value {
        0 => Ok(false),
        1 => Ok(true),
        other => Err(SqliteError::InvalidColumnType(
            index,
            format!("expected 0/1 boolean, got {other}"),
            Type::Integer,
        )),
    }
}

fn insert_string(map: &mut Map<String, Value>, key: &str, value: String) {
    map.insert(key.to_owned(), Value::String(value));
}

fn insert_opt_string(map: &mut Map<String, Value>, key: &str, value: Option<String>) {
    if let Some(value) = value {
        insert_string(map, key, value);
    }
}

fn insert_opt_json(map: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    if let Some(value) = value {
        map.insert(key.to_owned(), value);
    }
}

fn parse_root_row(row: &Row<'_>) -> rusqlite::Result<Value> {
    let mut map = Map::new();
    insert_string(&mut map, "memoryId", row.get(0)?);
    insert_string(&mut map, "tenantId", row.get(1)?);
    insert_string(&mut map, "workspaceId", row.get(2)?);
    insert_string(&mut map, "ownerId", row.get(3)?);
    map.insert("generation".to_owned(), Value::from(row.get::<_, i64>(4)?));
    insert_string(&mut map, "headRevisionId", row.get(5)?);
    insert_string(&mut map, "status", row.get(6)?);
    map.insert(
        "schemaVersion".to_owned(),
        Value::from(row.get::<_, i64>(7)?),
    );
    insert_opt_string(&mut map, "erasureReceipt", row.get(8)?);
    Ok(Value::Object(map))
}

fn parse_revision_row(row: &Row<'_>) -> rusqlite::Result<Value> {
    let mut map = Map::new();
    insert_string(&mut map, "revisionId", row.get(0)?);
    insert_string(&mut map, "memoryId", row.get(1)?);
    map.insert("generation".to_owned(), Value::from(row.get::<_, i64>(2)?));
    map.insert(
        "schemaVersion".to_owned(),
        Value::from(row.get::<_, i64>(3)?),
    );
    insert_string(&mut map, "kind", row.get(4)?);
    insert_string(&mut map, "authority", row.get(5)?);
    map.insert("value".to_owned(), json_cell(row, 6)?);
    insert_string(&mut map, "subjectId", row.get(7)?);
    insert_string(&mut map, "facetId", row.get(8)?);
    insert_opt_string(&mut map, "objectType", row.get(9)?);
    insert_opt_string(&mut map, "space", row.get(10)?);
    insert_opt_json(&mut map, "knower", opt_json_cell(row, 11)?);
    insert_opt_json(&mut map, "observer", opt_json_cell(row, 12)?);
    map.insert("sourceRefs".to_owned(), json_cell(row, 13)?);
    insert_opt_string(&mut map, "producer", row.get(14)?);
    insert_opt_string(&mut map, "producerVersion", row.get(15)?);
    insert_opt_json(&mut map, "derivation", opt_json_cell(row, 16)?);
    insert_opt_string(&mut map, "comparabilityKey", row.get(17)?);
    insert_opt_string(&mut map, "fusionPolicyVersion", row.get(18)?);
    insert_opt_string(&mut map, "scaleVersion", row.get(19)?);
    if let Some(value) = row.get::<_, Option<i64>>(20)? {
        map.insert("computedAt".to_owned(), Value::from(value));
    }
    map.insert("observedAt".to_owned(), Value::from(row.get::<_, i64>(21)?));
    if let Some(value) = row.get::<_, Option<i64>>(22)? {
        map.insert("validFrom".to_owned(), Value::from(value));
    }
    if let Some(value) = row.get::<_, Option<i64>>(23)? {
        map.insert("validTo".to_owned(), Value::from(value));
    }
    map.insert("recordedAt".to_owned(), Value::from(row.get::<_, i64>(24)?));
    insert_opt_string(&mut map, "relationType", row.get(25)?);
    insert_opt_json(&mut map, "relationRefs", opt_json_cell(row, 26)?);
    insert_opt_string(&mut map, "supersedesRevisionId", row.get(27)?);
    insert_opt_json(&mut map, "confidence", opt_json_cell(row, 28)?);
    insert_opt_json(&mut map, "allowedUses", opt_json_cell(row, 29)?);
    insert_opt_json(&mut map, "forbiddenUses", opt_json_cell(row, 30)?);
    insert_opt_string(&mut map, "retentionClass", row.get(31)?);
    if let Some(value) = row.get::<_, Option<i64>>(32)? {
        map.insert("expiresAt".to_owned(), Value::from(value));
    }
    insert_opt_string(&mut map, "erasureRuleId", row.get(33)?);
    insert_string(&mut map, "changeReason", row.get(34)?);
    insert_opt_json(&mut map, "tags", opt_json_cell(row, 35)?);
    insert_string(&mut map, "contentHash", row.get(36)?);
    insert_opt_json(&mut map, "evidenceSnapshot", opt_json_cell(row, 37)?);
    insert_opt_json(&mut map, "sources", opt_json_cell(row, 38)?);
    insert_opt_json(&mut map, "disagreement", opt_json_cell(row, 39)?);
    insert_opt_json(&mut map, "minorityViews", opt_json_cell(row, 40)?);
    Ok(Value::Object(map))
}

fn parse_ingest_row(row: &Row<'_>) -> rusqlite::Result<Value> {
    let mut map = Map::new();
    insert_string(&mut map, "operationId", row.get(0)?);
    insert_string(&mut map, "tenantId", row.get(1)?);
    insert_string(&mut map, "sourceRef", row.get(2)?);
    insert_string(&mut map, "extractorVersion", row.get(3)?);
    insert_string(&mut map, "changeReason", row.get(4)?);
    insert_opt_json(&mut map, "candidate", opt_json_cell(row, 5)?);
    insert_opt_json(&mut map, "candidates", opt_json_cell(row, 6)?);
    insert_opt_json(&mut map, "dedupe", opt_json_cell(row, 7)?);
    insert_string(&mut map, "status", row.get(8)?);
    if let Some(value) = row.get::<_, Option<i64>>(9)? {
        map.insert("leaseUntil".to_owned(), Value::from(value));
    }
    map.insert("attempt".to_owned(), Value::from(row.get::<_, i64>(10)?));
    if let Some(value) = row.get::<_, Option<i64>>(11)? {
        map.insert("nextAttemptAt".to_owned(), Value::from(value));
    }
    insert_opt_string(&mut map, "resultRevisionId", row.get(12)?);
    insert_opt_string(&mut map, "error", row.get(13)?);
    Ok(Value::Object(map))
}

fn parse_erasure_row(row: &Row<'_>) -> rusqlite::Result<Value> {
    let mut map = Map::new();
    insert_string(&mut map, "ruleId", row.get(0)?);
    insert_string(&mut map, "targetType", row.get(1)?);
    insert_string(&mut map, "targetId", row.get(2)?);
    insert_string(&mut map, "reason", row.get(3)?);
    map.insert("createdAt".to_owned(), Value::from(row.get::<_, i64>(4)?));
    Ok(Value::Object(map))
}

fn parse_facet_row(row: &Row<'_>) -> rusqlite::Result<Value> {
    let mut map = Map::new();
    insert_string(&mut map, "objectType", row.get(0)?);
    insert_string(&mut map, "facetId", row.get(1)?);
    insert_string(&mut map, "dataType", row.get(2)?);
    insert_opt_string(&mut map, "unit", row.get(3)?);
    insert_string(&mut map, "sensitivity", row.get(4)?);
    insert_string(&mut map, "visibilityLayer", row.get(5)?);
    map.insert("defaultVisible".to_owned(), Value::Bool(bool_cell(row, 6)?));
    map.insert("version".to_owned(), Value::from(row.get::<_, i64>(7)?));
    Ok(Value::Object(map))
}

fn parse_alias_row(row: &Row<'_>) -> rusqlite::Result<Value> {
    let mut map = Map::new();
    insert_string(&mut map, "tenantId", row.get(0)?);
    insert_string(&mut map, "workspaceId", row.get(1)?);
    insert_string(&mut map, "ownerId", row.get(2)?);
    insert_string(&mut map, "subjectKey", row.get(3)?);
    insert_string(&mut map, "facetKey", row.get(4)?);
    insert_string(&mut map, "text", row.get(5)?);
    insert_string(&mut map, "lang", row.get(6)?);
    insert_string(&mut map, "kind", row.get(7)?);
    insert_string(&mut map, "normalized", row.get(8)?);
    insert_string(&mut map, "sourceRef", row.get(9)?);
    insert_string(&mut map, "changeReason", row.get(10)?);
    insert_string(&mut map, "status", row.get(11)?);
    map.insert("createdAt".to_owned(), Value::from(row.get::<_, i64>(12)?));
    if let Some(value) = row.get::<_, Option<i64>>(13)? {
        map.insert("retiredAt".to_owned(), Value::from(value));
    }
    Ok(Value::Object(map))
}

pub(crate) fn corrupt<T>(table: &str, result: LedgerResult<T>) -> LedgerResult<T> {
    result.map_err(|error| {
        LedgerError::quarantined(format!("corrupt {table} record: {}", error.detail()))
    })
}

const BASE64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn base64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    let mut index = 0;
    while index + 3 <= bytes.len() {
        let block = ((bytes[index] as u32) << 16)
            | ((bytes[index + 1] as u32) << 8)
            | (bytes[index + 2] as u32);
        out.push(BASE64URL[((block >> 18) & 0x3f) as usize] as char);
        out.push(BASE64URL[((block >> 12) & 0x3f) as usize] as char);
        out.push(BASE64URL[((block >> 6) & 0x3f) as usize] as char);
        out.push(BASE64URL[(block & 0x3f) as usize] as char);
        index += 3;
    }
    match bytes.len() - index {
        1 => {
            let block = (bytes[index] as u32) << 16;
            out.push(BASE64URL[((block >> 18) & 0x3f) as usize] as char);
            out.push(BASE64URL[((block >> 12) & 0x3f) as usize] as char);
        }
        2 => {
            let block = ((bytes[index] as u32) << 16) | ((bytes[index + 1] as u32) << 8);
            out.push(BASE64URL[((block >> 18) & 0x3f) as usize] as char);
            out.push(BASE64URL[((block >> 12) & 0x3f) as usize] as char);
            out.push(BASE64URL[((block >> 6) & 0x3f) as usize] as char);
        }
        _ => {}
    }
    out
}

fn key_segment(value: &str) -> String {
    let encoded = base64url(value.as_bytes());
    format!("{}-{encoded}", encoded.len())
}

fn scope_segment(scope: &Scope) -> String {
    format!(
        "{}{}{}",
        key_segment(&scope.tenant_id),
        key_segment(&scope.workspace_id),
        key_segment(&scope.owner_id)
    )
}

impl Ledger {
    /// Open or create a file-backed ledger with default options.
    pub fn open(path: impl AsRef<Path>) -> LedgerResult<Self> {
        Self::open_with_options(path, LedgerOptions::default())
    }

    /// Open or create a file-backed ledger with explicit options.
    pub fn open_with_options(
        path: impl AsRef<Path>,
        options: LedgerOptions,
    ) -> LedgerResult<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|error| LedgerError::quarantined(format!("create ledger directory: {error}")))?;
        }
        let writer_lock = WriterLock::acquire(&path)?;
        let conn = Connection::open(&path).map_err(map_read_error)?;
        let mut ledger = Self {
            conn,
            path: Some(path),
            options,
            writer_lock: Some(writer_lock),
        };
        ledger.configure()?;
        ledger.initialize()?;
        Ok(ledger)
    }

    /// Open an in-memory ledger (tests / ephemeral use) with default options.
    pub fn open_in_memory() -> LedgerResult<Self> {
        Self::open_in_memory_with_options(LedgerOptions::default())
    }

    /// Open an in-memory ledger with explicit options.
    pub fn open_in_memory_with_options(options: LedgerOptions) -> LedgerResult<Self> {
        let conn = Connection::open_in_memory().map_err(map_read_error)?;
        let mut ledger = Self {
            conn,
            path: None,
            options,
            writer_lock: None,
        };
        ledger.configure()?;
        ledger.initialize()?;
        Ok(ledger)
    }

    /// Path of a file-backed ledger; `None` for an in-memory ledger.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Whether this ledger holds the exclusive directory writer lock.
    pub fn has_writer_lock(&self) -> bool {
        self.writer_lock.is_some()
    }

    /// Snapshot the connection's effective PRAGMA values.
    pub fn pragma_state(&self) -> LedgerResult<LedgerPragmaState> {
        let journal_mode: String = self
            .conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .map_err(map_read_error)?;
        let synchronous: i64 = self
            .conn
            .query_row("PRAGMA synchronous", [], |row| row.get(0))
            .map_err(map_read_error)?;
        let busy_timeout_ms: i64 = self
            .conn
            .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
            .map_err(map_read_error)?;
        let foreign_keys: i64 = self
            .conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .map_err(map_read_error)?;
        let user_version: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(map_read_error)?;
        Ok(LedgerPragmaState {
            journal_mode,
            synchronous,
            busy_timeout_ms,
            foreign_keys,
            user_version,
        })
    }

    /// Read the persisted format metadata (`ledger_meta` + `user_version`).
    pub fn format_info(&self) -> LedgerResult<LedgerFormatInfo> {
        let (format_version, domain_version): (i64, i64) = self
            .conn
            .query_row(
                "SELECT formatVersion, domainVersion FROM ledger_meta WHERE singleton = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(map_read_error)?;
        let user_version: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(map_read_error)?;
        Ok(LedgerFormatInfo {
            format_version,
            domain_version,
            user_version,
        })
    }

    fn configure(&self) -> LedgerResult<()> {
        let pragmas = format!(
            "PRAGMA busy_timeout = {}; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;",
            self.options.busy_timeout_ms
        );
        self.conn.execute_batch(&pragmas).map_err(map_read_error)?;
        if self.path.is_some() {
            self.conn
                .execute_batch("PRAGMA journal_mode = WAL;")
                .map_err(map_read_error)?;
        }
        let check: String = self
            .conn
            .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
            .map_err(map_read_error)?;
        if check != "ok" {
            return Err(LedgerError::quarantined(format!(
                "ledger quick_check failed: {check}"
            )));
        }
        Ok(())
    }

    fn initialize(&mut self) -> LedgerResult<()> {
        let user_version: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .map_err(map_read_error)?;
        let meta_exists: i64 = self
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'ledger_meta')",
                [],
                |row| row.get(0),
            )
            .map_err(map_read_error)?;
        let table_count: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
                [],
                |row| row.get(0),
            )
            .map_err(map_read_error)?;

        if meta_exists != 0 {
            let meta: Option<(i64, i64)> = self
                .conn
                .query_row(
                    "SELECT formatVersion, domainVersion FROM ledger_meta WHERE singleton = 1",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()
                .map_err(map_read_error)?;
            let Some((format_version, domain_version)) = meta else {
                return Err(LedgerError::format_version_unsupported(
                    "ledger_meta has no singleton row",
                ));
            };
            if format_version != LEDGER_FORMAT_VERSION || domain_version != DOMAIN_VERSION {
                return Err(LedgerError::format_version_unsupported(format!(
                    "unsupported ledger formatVersion={format_version} domainVersion={domain_version}; expected formatVersion={LEDGER_FORMAT_VERSION} domainVersion={DOMAIN_VERSION}"
                )));
            }
            if user_version != 0 && user_version != LEDGER_FORMAT_VERSION {
                return Err(LedgerError::format_version_unsupported(format!(
                    "unsupported PRAGMA user_version={user_version}; expected {LEDGER_FORMAT_VERSION}"
                )));
            }
            for table in LEDGER_TABLES {
                let exists: i64 = self
                    .conn
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                        params![table],
                        |row| row.get(0),
                    )
                    .map_err(map_read_error)?;
                if exists == 0 {
                    return Err(LedgerError::quarantined(format!(
                        "ledger schema is missing table '{table}'"
                    )));
                }
            }
            return Ok(());
        }

        if user_version != 0 || table_count != 0 {
            return Err(LedgerError::format_version_unsupported(
                "database is not a new-format ledger (missing ledger_meta)",
            ));
        }

        self.with_write_tx(|conn| {
            conn.execute_batch(SCHEMA_SQL).map_err(map_write_error)?;
            conn.execute(
                "INSERT INTO ledger_meta (singleton, formatVersion, domainVersion) VALUES (1, ?1, ?2)",
                params![LEDGER_FORMAT_VERSION, DOMAIN_VERSION],
            )
            .map_err(map_write_error)?;
            conn.execute_batch(&format!("PRAGMA user_version = {LEDGER_FORMAT_VERSION}"))
                .map_err(map_write_error)?;
            Ok(())
        })
    }

    fn retry_sleep(&self) {
        if self.options.retry_backoff_ms > 0 {
            thread::sleep(Duration::from_millis(self.options.retry_backoff_ms));
        }
    }

    pub(crate) fn with_write_tx<T>(
        &mut self,
        mut job: impl FnMut(&Connection) -> LedgerResult<T>,
    ) -> LedgerResult<T> {
        let mut attempt: u32 = 0;
        loop {
            match self.conn.execute_batch("BEGIN IMMEDIATE") {
                Ok(()) => {}
                Err(error) => {
                    let mapped = map_write_error(error);
                    if mapped.is_retryable_busy()
                        && attempt < self.options.max_busy_retries
                    {
                        attempt += 1;
                        self.retry_sleep();
                        continue;
                    }
                    return Err(mapped);
                }
            }
            let outcome = job(&self.conn);
            match outcome {
                Ok(value) => match self.conn.execute_batch("COMMIT") {
                    Ok(()) => return Ok(value),
                    Err(error) => {
                        let _ = self.conn.execute_batch("ROLLBACK");
                        let mapped = map_write_error(error);
                        if mapped.is_retryable_busy()
                            && attempt < self.options.max_busy_retries
                        {
                            attempt += 1;
                            self.retry_sleep();
                            continue;
                        }
                        return Err(mapped);
                    }
                },
                Err(error) => {
                    let _ = self.conn.execute_batch("ROLLBACK");
                    if error.is_retryable_busy()
                        && attempt < self.options.max_busy_retries
                    {
                        attempt += 1;
                        self.retry_sleep();
                        continue;
                    }
                    return Err(error);
                }
            }
        }
    }

    pub(crate) fn table_count(conn: &Connection, table: &str) -> LedgerResult<i64> {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row.get(0))
            .map_err(map_write_error)
    }

    pub(crate) fn root_row_value(row: &Row<'_>) -> rusqlite::Result<Value> {
        parse_root_row(row)
    }

    pub(crate) fn revision_row_value(row: &Row<'_>) -> rusqlite::Result<Value> {
        parse_revision_row(row)
    }

    pub(crate) fn ingest_row_value(row: &Row<'_>) -> rusqlite::Result<Value> {
        parse_ingest_row(row)
    }

    pub(crate) fn erasure_row_value(row: &Row<'_>) -> rusqlite::Result<Value> {
        parse_erasure_row(row)
    }

    pub(crate) fn facet_row_value(row: &Row<'_>) -> rusqlite::Result<Value> {
        parse_facet_row(row)
    }

    pub(crate) fn alias_row_value(row: &Row<'_>) -> rusqlite::Result<Value> {
        parse_alias_row(row)
    }

    pub(crate) fn query_optional_root(
        conn: &Connection,
        tenant: &str,
        workspace: &str,
        owner: &str,
        memory_id: &str,
    ) -> LedgerResult<Option<RootRecord>> {
        let sql = format!(
            "SELECT {ROOT_COLUMNS} FROM roots WHERE tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3 AND memoryId = ?4"
        );
        let mut stmt = conn.prepare(&sql).map_err(map_read_error)?;
        let mut rows = stmt
            .query(params![tenant, workspace, owner, memory_id])
            .map_err(map_read_error)?;
        match rows.next().map_err(map_read_error)? {
            None => Ok(None),
            Some(row) => {
                let value = Self::root_row_value(row).map_err(map_read_error)?;
                corrupt("roots", RootRecord::from_json(&value)).map(Some)
            }
        }
    }

    pub(crate) fn query_optional_revision(
        conn: &Connection,
        revision_id: &str,
    ) -> LedgerResult<Option<RevisionRecord>> {
        let sql = format!("SELECT {REVISION_COLUMNS} FROM revisions WHERE revisionId = ?1");
        let mut stmt = conn.prepare(&sql).map_err(map_read_error)?;
        let mut rows = stmt.query(params![revision_id]).map_err(map_read_error)?;
        match rows.next().map_err(map_read_error)? {
            None => Ok(None),
            Some(row) => {
                let value = Self::revision_row_value(row).map_err(map_read_error)?;
                corrupt("revisions", RevisionRecord::from_json(&value)).map(Some)
            }
        }
    }

    pub(crate) fn query_optional_erasure(
        conn: &Connection,
        target_type: ErasureTargetType,
        target_id: &str,
    ) -> LedgerResult<Option<ErasureRule>> {
        let sql = format!(
            "SELECT {ERASURE_COLUMNS} FROM erasure_rules WHERE targetType = ?1 AND targetId = ?2"
        );
        let mut stmt = conn.prepare(&sql).map_err(map_read_error)?;
        let mut rows = stmt
            .query(params![target_type.as_str(), target_id])
            .map_err(map_read_error)?;
        match rows.next().map_err(map_read_error)? {
            None => Ok(None),
            Some(row) => {
                let value = Self::erasure_row_value(row).map_err(map_read_error)?;
                corrupt("erasure_rules", ErasureRule::from_json(&value)).map(Some)
            }
        }
    }

    fn erased(&self, scope: &Scope, memory_id: &str) -> LedgerResult<bool> {
        if Self::query_optional_erasure(&self.conn, ErasureTargetType::Memory, memory_id)?.is_some() {
            return Ok(true);
        }
        let scope_key = scope_segment(scope);
        Ok(
            Self::query_optional_erasure(&self.conn, ErasureTargetType::Scope, &scope_key)?
                .is_some(),
        )
    }

    /// Read one root by scope and memory id.
    pub fn get_root(&self, scope: &Scope, memory_id: &str) -> LedgerResult<Option<RootRecord>> {
        scope.validate()?;
        Self::query_optional_root(
            &self.conn,
            &scope.tenant_id,
            &scope.workspace_id,
            &scope.owner_id,
            memory_id,
        )
    }

    /// List roots in one scope (insertion order).
    pub fn list_roots_in_scope(&self, scope: &Scope) -> LedgerResult<Vec<RootRecord>> {
        scope.validate()?;
        let sql = format!(
            "SELECT {ROOT_COLUMNS} FROM roots WHERE tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3 ORDER BY rowid"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(map_read_error)?;
        let rows = stmt
            .query_map(
                params![scope.tenant_id, scope.workspace_id, scope.owner_id],
                Self::root_row_value,
            )
            .map_err(map_read_error)?;
        let mut out = Vec::new();
        for row in rows {
            let value = row.map_err(map_read_error)?;
            out.push(corrupt("roots", RootRecord::from_json(&value))?);
        }
        Ok(out)
    }

    /// Read one revision by revision id.
    pub fn get_revision(&self, revision_id: &str) -> LedgerResult<Option<RevisionRecord>> {
        Self::query_optional_revision(&self.conn, revision_id)
    }

    /// Read the current non-erased, non-deleted memory head.
    pub fn read_memory(
        &self,
        scope: &Scope,
        memory_id: &str,
    ) -> LedgerResult<(RootRecord, RevisionRecord)> {
        scope.validate()?;
        if self.erased(scope, memory_id)? {
            return Err(LedgerError::not_found(format!(
                "memory '{memory_id}' is erased"
            )));
        }
        let Some(root) = Self::query_optional_root(
            &self.conn,
            &scope.tenant_id,
            &scope.workspace_id,
            &scope.owner_id,
            memory_id,
        )?
        else {
            return Err(LedgerError::not_found(format!(
                "memory '{memory_id}' not found"
            )));
        };
        if root.status == MemoryStatus::Deleted {
            return Err(LedgerError::not_found(format!(
                "memory '{memory_id}' is deleted"
            )));
        }
        let Some(revision) = Self::query_optional_revision(&self.conn, &root.head_revision_id)?
        else {
            return Err(LedgerError::quarantined(format!(
                "root '{memory_id}' head revision '{}' is missing",
                root.head_revision_id
            )));
        };
        if revision.memory_id != root.memory_id {
            return Err(LedgerError::quarantined(format!(
                "root '{memory_id}' head revision '{}' belongs to memory '{}'",
                revision.revision_id, revision.memory_id
            )));
        }
        Ok((root, revision))
    }

    /// Read the full supersession history of one memory, oldest observation first.
    pub fn read_history(
        &self,
        scope: &Scope,
        memory_id: &str,
    ) -> LedgerResult<Vec<RevisionRecord>> {
        scope.validate()?;
        if self.erased(scope, memory_id)? {
            return Err(LedgerError::not_found(format!(
                "memory '{memory_id}' is erased"
            )));
        }
        let Some(root) = Self::query_optional_root(
            &self.conn,
            &scope.tenant_id,
            &scope.workspace_id,
            &scope.owner_id,
            memory_id,
        )?
        else {
            return Err(LedgerError::not_found(format!(
                "memory '{memory_id}' not found"
            )));
        };
        if super::erasure::is_purge_tombstone(&root.head_revision_id) {
            return Ok(Vec::new());
        }
        let mut revisions = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut cursor = Some(root.head_revision_id.clone());
        while let Some(revision_id) = cursor {
            if !seen.insert(revision_id.clone()) {
                return Err(LedgerError::quarantined(format!(
                    "revision chain for memory '{memory_id}' contains a cycle at '{revision_id}'"
                )));
            }
            let Some(revision) = Self::query_optional_revision(&self.conn, &revision_id)? else {
                return Err(LedgerError::quarantined(format!(
                    "revision '{revision_id}' referenced by memory '{memory_id}' is missing"
                )));
            };
            cursor = revision.supersedes_revision_id.clone();
            if cursor.as_deref() == Some("") {
                cursor = None;
            }
            revisions.push(revision);
        }
        revisions.sort_by(|left, right| {
            left.observed_at
                .cmp(&right.observed_at)
                .then(left.generation.cmp(&right.generation))
        });
        Ok(revisions)
    }

    /// Look up an erasure rule by target type and target id.
    pub fn get_erasure_rule(
        &self,
        target_type: ErasureTargetType,
        target_id: &str,
    ) -> LedgerResult<Option<ErasureRule>> {
        Self::query_optional_erasure(&self.conn, target_type, target_id)
    }

    /// Check whether a memory is erased by a memory or scope rule.
    pub fn check_erasure(&self, scope: &Scope, memory_id: &str) -> LedgerResult<Option<ErasureRule>> {
        scope.validate()?;
        if let Some(rule) =
            Self::query_optional_erasure(&self.conn, ErasureTargetType::Memory, memory_id)?
        {
            return Ok(Some(rule));
        }
        let scope_key = scope_segment(scope);
        Self::query_optional_erasure(&self.conn, ErasureTargetType::Scope, &scope_key)
    }

    /// Check whether a source reference is erased by a source or scope rule.
    pub fn check_source_erasure(
        &self,
        scope: &Scope,
        source_ref: &str,
    ) -> LedgerResult<Option<ErasureRule>> {
        scope.validate()?;
        if let Some(rule) = Self::query_optional_erasure(
            &self.conn,
            ErasureTargetType::SourceFingerprint,
            source_ref,
        )? {
            return Ok(Some(rule));
        }
        let scope_key = scope_segment(scope);
        Self::query_optional_erasure(&self.conn, ErasureTargetType::Scope, &scope_key)
    }

    /// List every erasure rule (insertion order).
    pub fn list_erasure_rules(&self) -> LedgerResult<Vec<ErasureRule>> {
        let sql = format!("SELECT {ERASURE_COLUMNS} FROM erasure_rules ORDER BY rowid");
        let mut stmt = self.conn.prepare(&sql).map_err(map_read_error)?;
        let rows = stmt
            .query_map([], Self::erasure_row_value)
            .map_err(map_read_error)?;
        let mut out = Vec::new();
        for row in rows {
            let value = row.map_err(map_read_error)?;
            out.push(corrupt("erasure_rules", ErasureRule::from_json(&value))?);
        }
        Ok(out)
    }

    pub(crate) fn validate_root(root: &RootRecord) -> LedgerResult<()> {
        root.validate()
    }

    fn validate_revision(revision: &RevisionRecord) -> LedgerResult<()> {
        let violations = check_revision_write(revision);
        if !violations.is_empty() {
            return Err(LedgerError::input_invalid_violations(
                violations,
                "revision violates write governance",
            ));
        }
        revision.validate()
    }

    fn insert_root_plain(conn: &Connection, root: &RootRecord) -> LedgerResult<()> {
        conn.execute(
            "INSERT INTO roots (memoryId, tenantId, workspaceId, ownerId, generation, headRevisionId, status, schemaVersion, erasureReceipt) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                root.memory_id,
                root.tenant_id,
                root.workspace_id,
                root.owner_id,
                root.generation,
                root.head_revision_id,
                root.status.as_str(),
                root.schema_version,
                root.erasure_receipt,
            ],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    pub(crate) fn upsert_root(conn: &Connection, root: &RootRecord) -> LedgerResult<()> {
        conn.execute(
            "INSERT INTO roots (memoryId, tenantId, workspaceId, ownerId, generation, headRevisionId, status, schemaVersion, erasureReceipt) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT(tenantId, workspaceId, ownerId, memoryId) DO UPDATE SET generation = excluded.generation, headRevisionId = excluded.headRevisionId, status = excluded.status, schemaVersion = excluded.schemaVersion, erasureReceipt = excluded.erasureReceipt",
            params![
                root.memory_id,
                root.tenant_id,
                root.workspace_id,
                root.owner_id,
                root.generation,
                root.head_revision_id,
                root.status.as_str(),
                root.schema_version,
                root.erasure_receipt,
            ],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    pub(crate) fn insert_revision(conn: &Connection, revision: &RevisionRecord) -> LedgerResult<()> {
        let value = json_text(&revision.value.to_json())?;
        let knower = revision
            .knower
            .as_ref()
            .map(|item| json_text(&item.to_json()))
            .transpose()?;
        let observer = revision
            .observer
            .as_ref()
            .map(|item| json_text(&item.to_json()))
            .transpose()?;
        let source_refs = json_text(&Value::Array(
            revision
                .source_refs
                .iter()
                .map(|item| Value::String(item.clone()))
                .collect(),
        ))?;
        let derivation = revision
            .derivation
            .as_ref()
            .map(|item| json_text(&item.to_json()))
            .transpose()?;
        let relation_refs = revision
            .relation_refs
            .as_ref()
            .map(|values| {
                json_text(&Value::Array(
                    values.iter().map(|item| Value::String(item.clone())).collect(),
                ))
            })
            .transpose()?;
        let confidence = revision
            .confidence
            .as_ref()
            .map(|item| json_text(&item.to_json()))
            .transpose()?;
        let allowed_uses = revision
            .allowed_uses
            .as_ref()
            .map(|values| {
                json_text(&Value::Array(
                    values
                        .iter()
                        .map(|item| Value::String(item.as_str().to_owned()))
                        .collect(),
                ))
            })
            .transpose()?;
        let forbidden_uses = revision
            .forbidden_uses
            .as_ref()
            .map(|values| {
                json_text(&Value::Array(
                    values
                        .iter()
                        .map(|item| Value::String(item.as_str().to_owned()))
                        .collect(),
                ))
            })
            .transpose()?;
        let tags = revision
            .tags
            .as_ref()
            .map(|values| {
                json_text(&Value::Array(
                    values.iter().map(|item| Value::String(item.clone())).collect(),
                ))
            })
            .transpose()?;
        let evidence_snapshot = revision
            .evidence_snapshot
            .as_ref()
            .map(|item| json_text(&item.to_json()))
            .transpose()?;
        let sources = revision
            .sources
            .as_ref()
            .map(|values| {
                json_text(&Value::Array(
                    values.iter().map(|item| item.to_json()).collect(),
                ))
            })
            .transpose()?;
        let disagreement = revision
            .disagreement
            .as_ref()
            .map(|item| json_text(&item.to_json()))
            .transpose()?;
        let minority_views = revision
            .minority_views
            .as_ref()
            .map(|values| {
                json_text(&Value::Array(
                    values.iter().map(|item| item.to_json()).collect(),
                ))
            })
            .transpose()?;
        conn.execute(
            "INSERT INTO revisions (revisionId, memoryId, generation, schemaVersion, kind, authority, value, subjectId, facetId, objectType, space, knower, observer, sourceRefs, producer, producerVersion, derivation, comparabilityKey, fusionPolicyVersion, scaleVersion, computedAt, observedAt, validFrom, validTo, recordedAt, relationType, relationRefs, supersedesRevisionId, confidence, allowedUses, forbiddenUses, retentionClass, expiresAt, erasureRuleId, changeReason, tags, contentHash, evidenceSnapshot, sources, disagreement, minorityViews) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36, ?37, ?38, ?39, ?40, ?41)",
            params![
                revision.revision_id,
                revision.memory_id,
                revision.generation,
                revision.schema_version,
                revision.kind.as_str(),
                revision.authority.as_str(),
                value,
                revision.subject_id,
                revision.facet_id,
                revision.object_type,
                revision.space,
                knower,
                observer,
                source_refs,
                revision.producer,
                revision.producer_version,
                derivation,
                revision.comparability_key,
                revision.fusion_policy_version,
                revision.scale_version,
                revision.computed_at,
                revision.observed_at,
                revision.valid_from,
                revision.valid_to,
                revision.recorded_at,
                revision.relation_type.map(|item| item.as_str()),
                relation_refs,
                revision.supersedes_revision_id,
                confidence,
                allowed_uses,
                forbidden_uses,
                revision.retention_class.map(|item| item.as_str()),
                revision.expires_at,
                revision.erasure_rule_id,
                revision.change_reason,
                tags,
                revision.content_hash,
                evidence_snapshot,
                sources,
                disagreement,
                minority_views,
            ],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    pub(crate) fn insert_ingest_plain(conn: &Connection, record: &IngestRecord) -> LedgerResult<()> {
        let candidate = record
            .candidate
            .as_ref()
            .map(|item| json_text(&item.to_json()))
            .transpose()?;
        let candidates = record
            .candidates
            .as_ref()
            .map(|values| {
                json_text(&Value::Array(
                    values.iter().map(|item| item.to_json()).collect(),
                ))
            })
            .transpose()?;
        let dedupe = record
            .dedupe
            .as_ref()
            .map(|item| json_text(&item.to_json()))
            .transpose()?;
        conn.execute(
            "INSERT INTO ingest (operationId, tenantId, sourceRef, extractorVersion, changeReason, candidate, candidates, dedupe, status, leaseUntil, attempt, nextAttemptAt, resultRevisionId, error) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                record.operation_id,
                record.tenant_id,
                record.source_ref,
                record.extractor_version,
                record.change_reason,
                candidate,
                candidates,
                dedupe,
                record.status.as_str(),
                record.lease_until,
                record.attempt,
                record.next_attempt_at,
                record.result_revision_id,
                record.error,
            ],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    pub(crate) fn upsert_ingest(conn: &Connection, record: &IngestRecord) -> LedgerResult<()> {
        let candidate = record
            .candidate
            .as_ref()
            .map(|item| json_text(&item.to_json()))
            .transpose()?;
        let candidates = record
            .candidates
            .as_ref()
            .map(|values| {
                json_text(&Value::Array(
                    values.iter().map(|item| item.to_json()).collect(),
                ))
            })
            .transpose()?;
        let dedupe = record
            .dedupe
            .as_ref()
            .map(|item| json_text(&item.to_json()))
            .transpose()?;
        conn.execute(
            "INSERT INTO ingest (operationId, tenantId, sourceRef, extractorVersion, changeReason, candidate, candidates, dedupe, status, leaseUntil, attempt, nextAttemptAt, resultRevisionId, error) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14) ON CONFLICT(operationId) DO UPDATE SET tenantId = excluded.tenantId, sourceRef = excluded.sourceRef, extractorVersion = excluded.extractorVersion, changeReason = excluded.changeReason, candidate = excluded.candidate, candidates = excluded.candidates, dedupe = excluded.dedupe, status = excluded.status, leaseUntil = excluded.leaseUntil, attempt = excluded.attempt, nextAttemptAt = excluded.nextAttemptAt, resultRevisionId = excluded.resultRevisionId, error = excluded.error",
            params![
                record.operation_id,
                record.tenant_id,
                record.source_ref,
                record.extractor_version,
                record.change_reason,
                candidate,
                candidates,
                dedupe,
                record.status.as_str(),
                record.lease_until,
                record.attempt,
                record.next_attempt_at,
                record.result_revision_id,
                record.error,
            ],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    pub(crate) fn insert_erasure_plain(conn: &Connection, rule: &ErasureRule) -> LedgerResult<()> {
        conn.execute(
            "INSERT INTO erasure_rules (ruleId, targetType, targetId, reason, createdAt) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                rule.rule_id,
                rule.target_type.as_str(),
                rule.target_id,
                rule.reason,
                rule.created_at,
            ],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    pub(crate) fn upsert_erasure(conn: &Connection, rule: &ErasureRule) -> LedgerResult<()> {
        conn.execute(
            "INSERT INTO erasure_rules (ruleId, targetType, targetId, reason, createdAt) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(targetType, targetId) DO UPDATE SET ruleId = excluded.ruleId, reason = excluded.reason, createdAt = excluded.createdAt",
            params![
                rule.rule_id,
                rule.target_type.as_str(),
                rule.target_id,
                rule.reason,
                rule.created_at,
            ],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    pub(crate) fn insert_facet_plain(conn: &Connection, schema: &FacetSchemaRecord) -> LedgerResult<()> {
        conn.execute(
            "INSERT INTO facet_schemas (objectType, facetId, dataType, unit, sensitivity, visibilityLayer, defaultVisible, version) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                schema.object_type,
                schema.facet_id,
                schema.data_type.as_str(),
                schema.unit,
                schema.sensitivity.as_str(),
                schema.visibility_layer.as_str(),
                i64::from(schema.default_visible),
                schema.version,
            ],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    pub(crate) fn upsert_facet(conn: &Connection, schema: &FacetSchemaRecord) -> LedgerResult<()> {
        conn.execute(
            "INSERT INTO facet_schemas (objectType, facetId, dataType, unit, sensitivity, visibilityLayer, defaultVisible, version) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT(objectType, facetId, version) DO UPDATE SET dataType = excluded.dataType, unit = excluded.unit, sensitivity = excluded.sensitivity, visibilityLayer = excluded.visibilityLayer, defaultVisible = excluded.defaultVisible",
            params![
                schema.object_type,
                schema.facet_id,
                schema.data_type.as_str(),
                schema.unit,
                schema.sensitivity.as_str(),
                schema.visibility_layer.as_str(),
                i64::from(schema.default_visible),
                schema.version,
            ],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    pub(crate) fn insert_alias_plain(conn: &Connection, alias: &AliasRecord) -> LedgerResult<()> {
        conn.execute(
            "INSERT INTO aliases (tenantId, workspaceId, ownerId, subjectKey, facetKey, text, lang, kind, normalized, sourceRef, changeReason, status, createdAt, retiredAt) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                alias.tenant_id,
                alias.workspace_id,
                alias.owner_id,
                alias.subject_key,
                alias.facet_key,
                alias.text,
                alias.lang,
                alias.kind.as_str(),
                alias.normalized,
                alias.source_ref,
                alias.change_reason,
                alias.status.as_str(),
                alias.created_at,
                alias.retired_at,
            ],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    pub(crate) fn upsert_alias(conn: &Connection, alias: &AliasRecord) -> LedgerResult<()> {
        conn.execute(
            "INSERT OR REPLACE INTO aliases (tenantId, workspaceId, ownerId, subjectKey, facetKey, text, lang, kind, normalized, sourceRef, changeReason, status, createdAt, retiredAt) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                alias.tenant_id,
                alias.workspace_id,
                alias.owner_id,
                alias.subject_key,
                alias.facet_key,
                alias.text,
                alias.lang,
                alias.kind.as_str(),
                alias.normalized,
                alias.source_ref,
                alias.change_reason,
                alias.status.as_str(),
                alias.created_at,
                alias.retired_at,
            ],
        )
        .map_err(map_write_error)?;
        Ok(())
    }

    fn alias_exists(conn: &Connection, alias: &AliasRecord) -> LedgerResult<bool> {
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM aliases WHERE tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3 AND subjectKey = ?4 AND facetKey = ?5 AND lower(lang) = lower(?6) AND kind = ?7 AND normalized = ?8",
                params![
                    alias.tenant_id,
                    alias.workspace_id,
                    alias.owner_id,
                    alias.subject_key,
                    alias.facet_key,
                    alias.lang,
                    alias.kind.as_str(),
                    alias.normalized,
                ],
                |row| row.get(0),
            )
            .map_err(map_read_error)?;
        Ok(count > 0)
    }

    /// Commit one immutable revision and advance/replace its root atomically.
    pub fn commit_revision(
        &mut self,
        scope: &Scope,
        revision: &RevisionRecord,
        expected_generation: i64,
        root_status: Option<MemoryStatus>,
    ) -> LedgerResult<i64> {
        scope.validate()?;
        Self::validate_revision(revision)?;
        let scope_tenant = scope.tenant_id.clone();
        let scope_workspace = scope.workspace_id.clone();
        let scope_owner = scope.owner_id.clone();
        let status = root_status.unwrap_or(MemoryStatus::Active);
        let capacity = self.options.capacity.clone();
        self.with_write_tx(|conn| {
            let scope = Scope {
                tenant_id: scope_tenant.clone(),
                workspace_id: scope_workspace.clone(),
                owner_id: scope_owner.clone(),
            };
            let memory_erased = Self::query_optional_erasure(
                conn,
                ErasureTargetType::Memory,
                &revision.memory_id,
            )?
            .is_some()
                || Self::query_optional_erasure(
                    conn,
                    ErasureTargetType::Scope,
                    &scope_segment(&scope),
                )?
                .is_some();
            if memory_erased {
                return Err(LedgerError::not_found(format!(
                    "memory '{}' is erased",
                    revision.memory_id
                )));
            }
            let current = Self::query_optional_root(
                conn,
                &scope.tenant_id,
                &scope.workspace_id,
                &scope.owner_id,
                &revision.memory_id,
            )?;
            let generation = current.as_ref().map_or(0, |root| root.generation) + 1;
            if generation != expected_generation
                || current
                    .as_ref()
                    .is_some_and(|root| root.generation >= expected_generation)
            {
                return Err(LedgerError::conflict(format!(
                    "expected generation {expected_generation}, current generation {}",
                    current.as_ref().map_or(0, |root| root.generation)
                )));
            }
            if let Some(root) = &current
                && revision.supersedes_revision_id.as_deref() != Some(root.head_revision_id.as_str())
            {
                return Err(LedgerError::input_invalid_violations(
                    vec![super::error::ViolationCode::SupersedesMismatch],
                    "revision of an existing memory must supersede its current head",
                ));
            }
            if current.is_none() && Self::table_count(conn, "roots")? >= capacity.max_roots {
                return Err(LedgerError::capacity_exceeded("roots table capacity reached"));
            }
            if Self::table_count(conn, "revisions")? >= capacity.max_revisions {
                return Err(LedgerError::capacity_exceeded(
                    "revisions table capacity reached",
                ));
            }
            if Self::query_optional_revision(conn, &revision.revision_id)?.is_some() {
                return Err(LedgerError::conflict(format!(
                    "revision '{}' already exists",
                    revision.revision_id
                )));
            }
            let next_root = RootRecord {
                memory_id: revision.memory_id.clone(),
                tenant_id: scope.tenant_id.clone(),
                workspace_id: scope.workspace_id.clone(),
                owner_id: scope.owner_id.clone(),
                generation,
                head_revision_id: revision.revision_id.clone(),
                status,
                schema_version: current.as_ref().map_or(1, |root| root.schema_version),
                erasure_receipt: None,
            };
            Self::validate_root(&next_root)?;
            Self::upsert_root(conn, &next_root)?;
            Self::insert_revision(conn, revision)?;
            Ok(generation)
        })
    }

    /// Compare-and-set a root generation (used by reconciliation).
    pub fn compare_and_set_root(
        &mut self,
        scope: &Scope,
        memory_id: &str,
        expected_generation: i64,
        status: MemoryStatus,
    ) -> LedgerResult<i64> {
        scope.validate()?;
        let tenant = scope.tenant_id.clone();
        let workspace = scope.workspace_id.clone();
        let owner = scope.owner_id.clone();
        let memory = memory_id.to_owned();
        self.with_write_tx(|conn| {
            let current = Self::query_optional_root(conn, &tenant, &workspace, &owner, &memory)?;
            let Some(current) = current else {
                return Err(LedgerError::conflict(format!(
                    "root '{memory}' does not exist"
                )));
            };
            if current.generation != expected_generation {
                return Err(LedgerError::conflict(format!(
                    "root '{memory}' generation {} != expected {expected_generation}",
                    current.generation
                )));
            }
            let next_generation = current.generation + 1;
            conn.execute(
                "UPDATE roots SET status = ?1, generation = ?2 WHERE tenantId = ?3 AND workspaceId = ?4 AND ownerId = ?5 AND memoryId = ?6",
                params![
                    status.as_str(),
                    next_generation,
                    tenant,
                    workspace,
                    owner,
                    memory
                ],
            )
            .map_err(map_write_error)?;
            Ok(next_generation)
        })
    }

    /// Persist one erasure rule (replaces the same target key).
    pub fn apply_erasure(&mut self, rule: &ErasureRule) -> LedgerResult<String> {
        rule.validate()?;
        let capacity = self.options.capacity.clone();
        self.with_write_tx(|conn| {
            let existing = Self::query_optional_erasure(conn, rule.target_type, &rule.target_id)?;
            if existing.is_none()
                && Self::table_count(conn, "erasure_rules")? >= capacity.max_erasure_rules
            {
                return Err(LedgerError::capacity_exceeded(
                    "erasure_rules table capacity reached",
                ));
            }
            Self::upsert_erasure(conn, rule)?;
            Ok(rule.rule_id.clone())
        })
    }

    /// Persist one alias row (idempotent replacement of its identity key).
    pub fn put_alias(&mut self, alias: &AliasRecord) -> LedgerResult<()> {
        let violations = check_alias_write(alias);
        if !violations.is_empty() {
            return Err(LedgerError::input_invalid_violations(
                violations,
                "alias violates write governance",
            ));
        }
        alias.validate()?;
        let capacity = self.options.capacity.clone();
        let scope = Scope {
            tenant_id: alias.tenant_id.clone(),
            workspace_id: alias.workspace_id.clone(),
            owner_id: alias.owner_id.clone(),
        };
        self.with_write_tx(|conn| {
            let scope_key = scope_segment(&scope);
            if Self::query_optional_erasure(conn, ErasureTargetType::Scope, &scope_key)?.is_some() {
                return Err(LedgerError::not_found("scope is erased"));
            }
            let exists = Self::alias_exists(conn, alias)?;
            if !exists {
                if Self::table_count(conn, "aliases")? >= capacity.max_aliases {
                    return Err(LedgerError::capacity_exceeded(
                        "aliases table capacity reached",
                    ));
                }
                let siblings: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM aliases WHERE tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3 AND subjectKey = ?4 AND facetKey = ?5 AND lower(lang) = lower(?6)",
                        params![
                            alias.tenant_id,
                            alias.workspace_id,
                            alias.owner_id,
                            alias.subject_key,
                            alias.facet_key,
                            alias.lang,
                        ],
                        |row| row.get(0),
                    )
                    .map_err(map_read_error)?;
                if siblings >= capacity.max_aliases_per_facet {
                    return Err(LedgerError::capacity_exceeded(
                        "alias facet/language capacity reached",
                    ));
                }
            }
            Self::upsert_alias(conn, alias)?;
            Ok(())
        })
    }

    /// Read one alias by its identity key (scope, subject, facet, language, kind, normalized).
    pub fn get_alias(
        &self,
        scope: &Scope,
        subject_key: &str,
        facet_key: &str,
        lang: &str,
        kind: AliasKind,
        normalized: &str,
    ) -> LedgerResult<Option<AliasRecord>> {
        scope.validate()?;
        let sql = format!(
            "SELECT {ALIAS_COLUMNS} FROM aliases WHERE tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3 AND subjectKey = ?4 AND facetKey = ?5 AND lower(lang) = lower(?6) AND kind = ?7 AND normalized = ?8"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(map_read_error)?;
        let mut rows = stmt
            .query(params![
                scope.tenant_id,
                scope.workspace_id,
                scope.owner_id,
                subject_key,
                facet_key,
                lang,
                kind.as_str(),
                normalized
            ])
            .map_err(map_read_error)?;
        match rows.next().map_err(map_read_error)? {
            None => Ok(None),
            Some(row) => {
                let value = Self::alias_row_value(row).map_err(map_read_error)?;
                corrupt("aliases", AliasRecord::from_json(&value)).map(Some)
            }
        }
    }

    /// List live (candidate/active) aliases of one subject, optionally one facet.
    pub fn list_aliases(
        &self,
        scope: &Scope,
        subject_key: &str,
        facet_key: Option<&str>,
    ) -> LedgerResult<Vec<AliasRecord>> {
        scope.validate()?;
        let sql = format!(
            "SELECT {ALIAS_COLUMNS} FROM aliases WHERE tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3 AND subjectKey = ?4 AND status <> 'retired' ORDER BY rowid"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(map_read_error)?;
        let rows = stmt
            .query_map(
                params![
                    scope.tenant_id,
                    scope.workspace_id,
                    scope.owner_id,
                    subject_key
                ],
                Self::alias_row_value,
            )
            .map_err(map_read_error)?;
        let mut out = Vec::new();
        for row in rows {
            let value = row.map_err(map_read_error)?;
            let alias = corrupt("aliases", AliasRecord::from_json(&value))?;
            if let Some(expected) = facet_key
                && alias.facet_key != expected
            {
                continue;
            }
            out.push(alias);
        }
        Ok(out)
    }

    /// Persist one ingest record (replaces the same operation id).
    pub fn put_ingest(&mut self, record: &IngestRecord) -> LedgerResult<String> {
        let violations = check_candidate_write(&record.source_ref, &record.change_reason);
        if !violations.is_empty() {
            return Err(LedgerError::input_invalid_violations(
                violations,
                "ingest record violates write governance",
            ));
        }
        record.validate()?;
        let capacity = self.options.capacity.clone();
        self.with_write_tx(|conn| {
            let exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM ingest WHERE operationId = ?1",
                    params![record.operation_id],
                    |row| row.get(0),
                )
                .map_err(map_read_error)?;
            if exists == 0 && Self::table_count(conn, "ingest")? >= capacity.max_ingest {
                return Err(LedgerError::queue_full("ingest queue capacity reached"));
            }
            Self::upsert_ingest(conn, record)?;
            Ok(record.operation_id.clone())
        })
    }

    /// Read one ingest record.
    pub fn get_ingest(&self, operation_id: &str) -> LedgerResult<Option<IngestRecord>> {
        let sql = format!("SELECT {INGEST_COLUMNS} FROM ingest WHERE operationId = ?1");
        let mut stmt = self.conn.prepare(&sql).map_err(map_read_error)?;
        let mut rows = stmt
            .query(params![operation_id])
            .map_err(map_read_error)?;
        match rows.next().map_err(map_read_error)? {
            None => Ok(None),
            Some(row) => {
                let value = Self::ingest_row_value(row).map_err(map_read_error)?;
                corrupt("ingest", IngestRecord::from_json(&value)).map(Some)
            }
        }
    }

    /// List ingest records for one tenant whose sourceRef starts with `prefix`.
    pub fn list_ingest(
        &self,
        tenant_id: &str,
        source_ref_prefix: &str,
        limit: usize,
    ) -> LedgerResult<Vec<IngestRecord>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let sql = format!("SELECT {INGEST_COLUMNS} FROM ingest WHERE tenantId = ?1 ORDER BY rowid");
        let mut stmt = self.conn.prepare(&sql).map_err(map_read_error)?;
        let rows = stmt
            .query_map(params![tenant_id], Self::ingest_row_value)
            .map_err(map_read_error)?;
        let mut out = Vec::new();
        for row in rows {
            let value = row.map_err(map_read_error)?;
            let record = corrupt("ingest", IngestRecord::from_json(&value))?;
            if record.source_ref.starts_with(source_ref_prefix) {
                out.push(record);
                if out.len() >= limit {
                    break;
                }
            }
        }
        Ok(out)
    }

    /// Register one facet schema version (replaces the same object/facet/version).
    pub fn put_facet_schema(&mut self, schema: &FacetSchemaRecord) -> LedgerResult<()> {
        schema.validate()?;
        let capacity = self.options.capacity.clone();
        self.with_write_tx(|conn| {
            let existing: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM facet_schemas WHERE objectType = ?1 AND facetId = ?2 AND version = ?3",
                    params![schema.object_type, schema.facet_id, schema.version],
                    |row| row.get(0),
                )
                .map_err(map_read_error)?;
            if existing == 0
                && Self::table_count(conn, "facet_schemas")? >= capacity.max_facet_schemas
            {
                return Err(LedgerError::capacity_exceeded(
                    "facet_schemas table capacity reached",
                ));
            }
            Self::upsert_facet(conn, schema)?;
            Ok(())
        })
    }

    /// Read one facet schema version.
    pub fn get_facet_schema(
        &self,
        object_type: &str,
        facet_id: &str,
        version: i64,
    ) -> LedgerResult<Option<FacetSchemaRecord>> {
        let sql = format!(
            "SELECT {FACET_COLUMNS} FROM facet_schemas WHERE objectType = ?1 AND facetId = ?2 AND version = ?3"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(map_read_error)?;
        let mut rows = stmt
            .query(params![object_type, facet_id, version])
            .map_err(map_read_error)?;
        match rows.next().map_err(map_read_error)? {
            None => Ok(None),
            Some(row) => {
                let value = Self::facet_row_value(row).map_err(map_read_error)?;
                corrupt("facet_schemas", FacetSchemaRecord::from_json(&value)).map(Some)
            }
        }
    }

    /// List all versions of one object/facet schema in ascending version order.
    pub fn list_facet_schemas(
        &self,
        object_type: &str,
        facet_id: &str,
    ) -> LedgerResult<Vec<FacetSchemaRecord>> {
        let sql = format!(
            "SELECT {FACET_COLUMNS} FROM facet_schemas WHERE objectType = ?1 AND facetId = ?2 ORDER BY version"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(map_read_error)?;
        let rows = stmt
            .query_map(params![object_type, facet_id], Self::facet_row_value)
            .map_err(map_read_error)?;
        let mut out = Vec::new();
        for row in rows {
            let value = row.map_err(map_read_error)?;
            out.push(corrupt("facet_schemas", FacetSchemaRecord::from_json(&value))?);
        }
        Ok(out)
    }

    /// List every registered facet schema version of one object type in
    /// insertion order (Node `DaoMemoryStore.listFacetSchemas(objectType)`).
    pub fn list_facet_schemas_for_object(
        &self,
        object_type: &str,
    ) -> LedgerResult<Vec<FacetSchemaRecord>> {
        let sql = format!(
            "SELECT {FACET_COLUMNS} FROM facet_schemas WHERE objectType = ?1 ORDER BY rowid"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(map_read_error)?;
        let rows = stmt
            .query_map(params![object_type], Self::facet_row_value)
            .map_err(map_read_error)?;
        let mut out = Vec::new();
        for row in rows {
            let value = row.map_err(map_read_error)?;
            out.push(corrupt("facet_schemas", FacetSchemaRecord::from_json(&value))?);
        }
        Ok(out)
    }

    /// Write a batch of validated records in one `BEGIN IMMEDIATE` transaction.
    pub fn write_batch(&mut self, batch: &LedgerBatch) -> LedgerResult<()> {
        for root in &batch.roots {
            Self::validate_root(root)?;
        }
        for revision in &batch.revisions {
            Self::validate_revision(revision)?;
        }
        for record in &batch.ingest {
            let violations = check_candidate_write(&record.source_ref, &record.change_reason);
            if !violations.is_empty() {
                return Err(LedgerError::input_invalid_violations(
                    violations,
                    "ingest record violates write governance",
                ));
            }
            record.validate()?;
        }
        for rule in &batch.erasure_rules {
            rule.validate()?;
        }
        for schema in &batch.facet_schemas {
            schema.validate()?;
        }
        for alias in &batch.aliases {
            let violations = check_alias_write(alias);
            if !violations.is_empty() {
                return Err(LedgerError::input_invalid_violations(
                    violations,
                    "alias violates write governance",
                ));
            }
            alias.validate()?;
        }
        let capacity = self.options.capacity.clone();
        let root_count = batch.roots.len() as i64;
        let revision_count = batch.revisions.len() as i64;
        let ingest_count = batch.ingest.len() as i64;
        let erasure_count = batch.erasure_rules.len() as i64;
        let facet_count = batch.facet_schemas.len() as i64;
        let alias_count = batch.aliases.len() as i64;
        self.with_write_tx(|conn| {
            if Self::table_count(conn, "roots")? + root_count > capacity.max_roots {
                return Err(LedgerError::capacity_exceeded("roots table capacity reached"));
            }
            if Self::table_count(conn, "revisions")? + revision_count > capacity.max_revisions {
                return Err(LedgerError::capacity_exceeded(
                    "revisions table capacity reached",
                ));
            }
            if Self::table_count(conn, "ingest")? + ingest_count > capacity.max_ingest {
                return Err(LedgerError::queue_full("ingest queue capacity reached"));
            }
            if Self::table_count(conn, "erasure_rules")? + erasure_count
                > capacity.max_erasure_rules
            {
                return Err(LedgerError::capacity_exceeded(
                    "erasure_rules table capacity reached",
                ));
            }
            if Self::table_count(conn, "facet_schemas")? + facet_count
                > capacity.max_facet_schemas
            {
                return Err(LedgerError::capacity_exceeded(
                    "facet_schemas table capacity reached",
                ));
            }
            if Self::table_count(conn, "aliases")? + alias_count > capacity.max_aliases {
                return Err(LedgerError::capacity_exceeded(
                    "aliases table capacity reached",
                ));
            }
            for root in &batch.roots {
                Self::insert_root_plain(conn, root)?;
            }
            for revision in &batch.revisions {
                Self::insert_revision(conn, revision)?;
            }
            for record in &batch.ingest {
                Self::insert_ingest_plain(conn, record)?;
            }
            for rule in &batch.erasure_rules {
                Self::insert_erasure_plain(conn, rule)?;
            }
            for schema in &batch.facet_schemas {
                Self::insert_facet_plain(conn, schema)?;
            }
            for alias in &batch.aliases {
                let exists = Self::alias_exists(conn, alias)?;
                if !exists {
                    let total = Self::table_count(conn, "aliases")?;
                    if total >= capacity.max_aliases {
                        return Err(LedgerError::capacity_exceeded(
                            "aliases table capacity reached",
                        ));
                    }
                    let siblings: i64 = conn
                        .query_row(
                            "SELECT COUNT(*) FROM aliases WHERE tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3 AND subjectKey = ?4 AND facetKey = ?5 AND lower(lang) = lower(?6)",
                            params![
                                alias.tenant_id,
                                alias.workspace_id,
                                alias.owner_id,
                                alias.subject_key,
                                alias.facet_key,
                                alias.lang,
                            ],
                            |row| row.get(0),
                        )
                        .map_err(map_read_error)?;
                    if siblings >= capacity.max_aliases_per_facet {
                        return Err(LedgerError::capacity_exceeded(
                            "alias facet/language capacity reached",
                        ));
                    }
                }
                Self::insert_alias_plain(conn, alias)?;
            }
            Ok(())
        })
    }
}
