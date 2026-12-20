// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! New-format ledger/cold reading (strictly read-only snapshots) and staging
//! writers used by the migration engine.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use rusqlite::{Connection, Error as SqliteError, OpenFlags};
use serde_json::Value;

use super::error::{MigrationError, MigrationErrorCode, MigrationResult};
use super::keys::{
    alias_key, aliases_map, batch_hashes, erasure_key, erasure_map, facet_map, facet_schema_key,
    hash_records, ingest_key, ingest_map, revision_key, revisions_map, root_key, roots_map,
};
use super::legacy::LegacyCold;
use crate::cold::contracts::{ColdDocument, ColdReview, ColdState};
use crate::cold::{ColdSqliteStore, ColdStorage};
use crate::ledger::store::{
    ALIAS_COLUMNS, ERASURE_COLUMNS, INGEST_COLUMNS, REVISION_COLUMNS, ROOT_COLUMNS,
};

const FACET_COLUMNS: &str =
    "objectType, facetId, dataType, unit, sensitivity, visibilityLayer, defaultVisible, version";
use crate::ledger::{
    AliasRecord, ErasureRule, ErasureTargetType, FacetSchemaRecord, IngestRecord, Ledger,
    LedgerBatch, MemoryStatus, RevisionRecord, RootRecord, Scope,
};

/// Read-only content snapshot of a new-format ledger.
#[derive(Debug, Clone)]
pub(crate) struct LedgerSnapshot {
    pub counts: BTreeMap<String, i64>,
    pub records: BTreeMap<String, BTreeMap<String, Value>>,
    pub hashes: BTreeMap<String, String>,
}

/// Read-only content snapshot of a new-format cold store.
#[derive(Debug, Clone)]
pub(crate) struct ColdSnapshot {
    pub counts: BTreeMap<String, i64>,
    pub records: BTreeMap<String, BTreeMap<String, Value>>,
    pub hashes: BTreeMap<String, String>,
}

fn invalid_target(detail: impl Into<String>) -> MigrationError {
    MigrationError::new(MigrationErrorCode::TargetInvalid, detail)
}

fn sqlite_target_error(context: &str, error: SqliteError) -> MigrationError {
    invalid_target(format!("{context}: {error}"))
}

fn insert_unique(
    map: &mut BTreeMap<String, Value>,
    key: String,
    value: Value,
    table: &str,
) -> MigrationResult<()> {
    if map.insert(key.clone(), value).is_some() {
        return Err(invalid_target(format!(
            "ledger table '{table}' contains duplicate identity key '{key}'"
        )));
    }
    Ok(())
}

/// Read and validate a new-format ledger without opening the writer lock.
pub(crate) fn read_ledger_snapshot(path: &Path) -> MigrationResult<LedgerSnapshot> {
    if !path.is_file() {
        return Err(invalid_target(format!(
            "ledger '{}' does not exist",
            path.display()
        )));
    }
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| sqlite_target_error("open new ledger", error))?;
    let quick: String = conn
        .query_row("PRAGMA quick_check(1)", [], |row| row.get(0))
        .map_err(|error| sqlite_target_error("ledger quick_check", error))?;
    if quick != "ok" {
        return Err(invalid_target(format!("ledger quick_check failed: {quick}")));
    }
    let meta: Option<(i64, i64)> = conn
        .query_row(
            "SELECT formatVersion, domainVersion FROM ledger_meta WHERE singleton = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .ok();
    let Some((format_version, domain_version)) = meta else {
        return Err(invalid_target("ledger_meta singleton row is missing"));
    };
    if format_version != 1 || domain_version != 12 {
        return Err(invalid_target(format!(
            "unsupported new ledger formatVersion={format_version} domainVersion={domain_version}"
        )));
    }
    let user_version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| sqlite_target_error("read user_version", error))?;
    if user_version != 0 && user_version != 1 {
        return Err(invalid_target(format!(
            "unexpected PRAGMA user_version={user_version}"
        )));
    }

    let mut records: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
    let mut counts = BTreeMap::new();
    let mut hashes = BTreeMap::new();

    // roots
    let mut root_map = BTreeMap::new();
    {
        let sql = format!("SELECT {ROOT_COLUMNS} FROM roots ORDER BY rowid");
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|error| sqlite_target_error("query roots", error))?;
        let rows = stmt
            .query_map([], |row| Ledger::root_row_value(row))
            .map_err(|error| sqlite_target_error("query roots", error))?;
        for row in rows {
            let value = row.map_err(|error| sqlite_target_error("read root row", error))?;
            let record = RootRecord::from_json(&value)
                .map_err(|error| invalid_target(format!("stored root violates contract: {error}")))?;
            insert_unique(&mut root_map, root_key(&record), record.to_json(), "roots")?;
        }
    }
    counts.insert("roots".to_owned(), root_map.len() as i64);
    hashes.insert("roots".to_owned(), hash_records(&root_map));
    records.insert("roots".to_owned(), root_map);

    // revisions
    let mut revision_map = BTreeMap::new();
    {
        let sql = format!("SELECT {REVISION_COLUMNS} FROM revisions ORDER BY rowid");
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|error| sqlite_target_error("query revisions", error))?;
        let rows = stmt
            .query_map([], |row| Ledger::revision_row_value(row))
            .map_err(|error| sqlite_target_error("query revisions", error))?;
        for row in rows {
            let value = row.map_err(|error| sqlite_target_error("read revision row", error))?;
            let record = RevisionRecord::from_json(&value).map_err(|error| {
                invalid_target(format!("stored revision violates contract: {error}"))
            })?;
            insert_unique(
                &mut revision_map,
                revision_key(&record),
                record.to_json(),
                "revisions",
            )?;
        }
    }
    counts.insert("revisions".to_owned(), revision_map.len() as i64);
    hashes.insert("revisions".to_owned(), hash_records(&revision_map));
    records.insert("revisions".to_owned(), revision_map);

    // ingest
    let mut ingest_map_out = BTreeMap::new();
    {
        let sql = format!("SELECT {INGEST_COLUMNS} FROM ingest ORDER BY rowid");
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|error| sqlite_target_error("query ingest", error))?;
        let rows = stmt
            .query_map([], |row| Ledger::ingest_row_value(row))
            .map_err(|error| sqlite_target_error("query ingest", error))?;
        for row in rows {
            let value = row.map_err(|error| sqlite_target_error("read ingest row", error))?;
            let record = IngestRecord::from_json(&value)
                .map_err(|error| invalid_target(format!("stored ingest violates contract: {error}")))?;
            insert_unique(
                &mut ingest_map_out,
                ingest_key(&record),
                record.to_json(),
                "ingest",
            )?;
        }
    }
    counts.insert("ingest".to_owned(), ingest_map_out.len() as i64);
    hashes.insert("ingest".to_owned(), hash_records(&ingest_map_out));
    records.insert("ingest".to_owned(), ingest_map_out);

    // erasure_rules
    let mut erasure_map_out = BTreeMap::new();
    {
        let sql = format!("SELECT {ERASURE_COLUMNS} FROM erasure_rules ORDER BY rowid");
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|error| sqlite_target_error("query erasure_rules", error))?;
        let rows = stmt
            .query_map([], |row| Ledger::erasure_row_value(row))
            .map_err(|error| sqlite_target_error("query erasure_rules", error))?;
        for row in rows {
            let value = row.map_err(|error| sqlite_target_error("read erasure row", error))?;
            let record = ErasureRule::from_json(&value).map_err(|error| {
                invalid_target(format!("stored erasure rule violates contract: {error}"))
            })?;
            insert_unique(
                &mut erasure_map_out,
                erasure_key(&record),
                record.to_json(),
                "erasure_rules",
            )?;
        }
    }
    counts.insert("erasure_rules".to_owned(), erasure_map_out.len() as i64);
    hashes.insert("erasure_rules".to_owned(), hash_records(&erasure_map_out));
    records.insert("erasure_rules".to_owned(), erasure_map_out);

    // facet_schemas
    let mut facet_map_out = BTreeMap::new();
    {
        let sql = format!("SELECT {FACET_COLUMNS} FROM facet_schemas ORDER BY rowid");
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|error| sqlite_target_error("query facet_schemas", error))?;
        let rows = stmt
            .query_map([], |row| Ledger::facet_row_value(row))
            .map_err(|error| sqlite_target_error("query facet_schemas", error))?;
        for row in rows {
            let value = row.map_err(|error| sqlite_target_error("read facet row", error))?;
            let record = FacetSchemaRecord::from_json(&value).map_err(|error| {
                invalid_target(format!("stored facet schema violates contract: {error}"))
            })?;
            insert_unique(
                &mut facet_map_out,
                facet_schema_key(&record),
                record.to_json(),
                "facet_schemas",
            )?;
        }
    }
    counts.insert("facet_schemas".to_owned(), facet_map_out.len() as i64);
    hashes.insert("facet_schemas".to_owned(), hash_records(&facet_map_out));
    records.insert("facet_schemas".to_owned(), facet_map_out);

    // aliases
    let mut alias_map_out = BTreeMap::new();
    {
        let sql = format!("SELECT {ALIAS_COLUMNS} FROM aliases ORDER BY rowid");
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|error| sqlite_target_error("query aliases", error))?;
        let rows = stmt
            .query_map([], |row| Ledger::alias_row_value(row))
            .map_err(|error| sqlite_target_error("query aliases", error))?;
        for row in rows {
            let value = row.map_err(|error| sqlite_target_error("read alias row", error))?;
            let record = AliasRecord::from_json(&value)
                .map_err(|error| invalid_target(format!("stored alias violates contract: {error}")))?;
            insert_unique(
                &mut alias_map_out,
                alias_key(&record),
                record.to_json(),
                "aliases",
            )?;
        }
    }
    counts.insert("aliases".to_owned(), alias_map_out.len() as i64);
    hashes.insert("aliases".to_owned(), hash_records(&alias_map_out));
    records.insert("aliases".to_owned(), alias_map_out);

    Ok(LedgerSnapshot {
        counts,
        records,
        hashes,
    })
}

fn finalize_sqlite_file(path: &Path) -> MigrationResult<()> {
    let conn = Connection::open(path)
        .map_err(|error| sqlite_target_error("open staging sqlite for finalize", error))?;
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA journal_mode = DELETE;")
        .map_err(|error| sqlite_target_error("finalize staging sqlite", error))?;
    conn.close()
        .map_err(|(_, error)| sqlite_target_error("close staging sqlite", error))?;
    for suffix in ["-wal", "-shm"] {
        let companion = format!("{}{suffix}", path.display());
        let companion = Path::new(&companion);
        if companion.exists() {
            fs::remove_file(companion).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::IoError,
                    format!("remove sqlite companion '{}': {error}", companion.display()),
                )
            })?;
        }
    }
    Ok(())
}

fn map_ledger_write_error(error: crate::ledger::LedgerError) -> MigrationError {
    match error.code() {
        crate::ledger::LedgerErrorCode::MemoryCapacityExceeded
        | crate::ledger::LedgerErrorCode::MemoryQueueFull => MigrationError::new(
            MigrationErrorCode::CapacityExceeded,
            format!("new ledger capacity rejected migration: {error}"),
        ),
        crate::ledger::LedgerErrorCode::LedgerWriterLocked => MigrationError::new(
            MigrationErrorCode::TargetNotEmpty,
            format!("target ledger is locked by another writer: {error}"),
        ),
        crate::ledger::LedgerErrorCode::MemoryInputInvalid => MigrationError::new(
            MigrationErrorCode::SourceInvalid,
            format!("new ledger rejected legacy record: {error}"),
        ),
        _ => MigrationError::new(
            MigrationErrorCode::IoError,
            format!("write new ledger failed: {error}"),
        ),
    }
}

/// Build the new ledger in a staging path: erasure rules first, then the rest
/// of the batch, then assert erased roots are unreadable.
pub(crate) fn write_new_ledger(
    path: &Path,
    batch: &LedgerBatch,
) -> MigrationResult<LedgerSnapshot> {
    let mut ledger = Ledger::open(path).map_err(map_ledger_write_error)?;
    // Erasure rules are persisted before any root/revision/ingest/alias row.
    for rule in &batch.erasure_rules {
        ledger
            .apply_erasure(rule)
            .map_err(map_ledger_write_error)?;
    }
    let mut rest = batch.clone();
    rest.erasure_rules.clear();
    ledger.write_batch(&rest).map_err(map_ledger_write_error)?;

    // Every memory hidden by a memory/scope erasure rule must be unreadable.
    for root in &batch.roots {
        let scope = Scope {
            tenant_id: root.tenant_id.clone(),
            workspace_id: root.workspace_id.clone(),
            owner_id: root.owner_id.clone(),
        };
        if ledger
            .check_erasure(&scope, &root.memory_id)
            .map_err(map_ledger_write_error)?
            .is_some()
        {
            match ledger.read_memory(&scope, &root.memory_id) {
                Ok(_) => {
                    return Err(MigrationError::new(
                        MigrationErrorCode::VerifyFailed,
                        format!(
                            "erasure rule present but memory '{}' remained readable after migration",
                            root.memory_id
                        ),
                    ));
                }
                Err(error) if error.code() == crate::ledger::LedgerErrorCode::MemoryNotFound => {}
                Err(error) => return Err(map_ledger_write_error(error)),
            }
        }
    }
    // Source-fingerprint rules must also be queryable after migration.
    let fallback_scope = batch
        .roots
        .first()
        .map(|root| Scope {
            tenant_id: root.tenant_id.clone(),
            workspace_id: root.workspace_id.clone(),
            owner_id: root.owner_id.clone(),
        })
        .unwrap_or_else(|| Scope {
            tenant_id: "migration-probe".to_owned(),
            workspace_id: "migration-probe".to_owned(),
            owner_id: "migration-probe".to_owned(),
        });
    for rule in &batch.erasure_rules {
        if rule.target_type == ErasureTargetType::SourceFingerprint {
            let found = ledger
                .check_source_erasure(&fallback_scope, &rule.target_id)
                .map_err(map_ledger_write_error)?;
            if found.is_none() {
                return Err(MigrationError::new(
                    MigrationErrorCode::VerifyFailed,
                    format!(
                        "source erasure rule '{}' not visible after migration",
                        rule.rule_id
                    ),
                ));
            }
        }
    }
    // Sanity: roots/revisions can still be stored without status corruption.
    for root in &batch.roots {
        if root.status == MemoryStatus::Review {
            let scope = Scope {
                tenant_id: root.tenant_id.clone(),
                workspace_id: root.workspace_id.clone(),
                owner_id: root.owner_id.clone(),
            };
            let stored = ledger
                .get_root(&scope, &root.memory_id)
                .map_err(map_ledger_write_error)?
                .ok_or_else(|| {
                    MigrationError::new(
                        MigrationErrorCode::IoError,
                        format!("root '{}' missing after write", root.memory_id),
                    )
                })?;
            if stored.status != root.status {
                return Err(MigrationError::new(
                    MigrationErrorCode::IoError,
                    format!("root '{}' status changed after write", root.memory_id),
                ));
            }
        }
    }
    drop(ledger);
    finalize_sqlite_file(path)?;
    read_ledger_snapshot(path)
}

/// Build the new cold SQLite file in a staging path.
pub(crate) fn write_new_cold(path: &Path, cold: &LegacyCold) -> MigrationResult<ColdSnapshot> {
    let path_text = path.to_str().ok_or_else(|| {
        MigrationError::new(
            MigrationErrorCode::IoError,
            "staging cold path is not valid UTF-8",
        )
    })?;
    let mut storage = ColdSqliteStore::new(path_text);
    storage.open().map_err(|error| {
        MigrationError::new(
            MigrationErrorCode::IoError,
            format!("create new cold store: {error}"),
        )
    })?;
    for (key, document) in &cold.documents {
        storage.document_put(key, document).map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::IoError,
                format!("write cold document '{key}': {error}"),
            )
        })?;
    }
    for (key, review) in &cold.reviews {
        storage.review_put(key, review).map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::IoError,
                format!("write cold review '{key}': {error}"),
            )
        })?;
    }
    for (key, state) in &cold.states {
        storage.state_put(key, state).map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::IoError,
                format!("write cold state '{key}': {error}"),
            )
        })?;
    }
    storage.close().map_err(|error| {
        MigrationError::new(
            MigrationErrorCode::IoError,
            format!("close new cold store: {error}"),
        )
    })?;
    finalize_sqlite_file(path)?;
    read_cold_snapshot(path)
}

/// Read and validate a new-format cold SQLite file without writing it.
pub(crate) fn read_cold_snapshot(path: &Path) -> MigrationResult<ColdSnapshot> {
    if !path.is_file() {
        return Err(invalid_target(format!(
            "cold store '{}' does not exist",
            path.display()
        )));
    }
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| sqlite_target_error("open new cold store", error))?;
    let mut documents = BTreeMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT key, value FROM documents ORDER BY rowid")
            .map_err(|error| sqlite_target_error("query cold documents", error))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|error| sqlite_target_error("query cold documents", error))?;
        for row in rows {
            let (key, text) = row.map_err(|error| sqlite_target_error("read cold doc", error))?;
            let raw: Value = serde_json::from_str(&text).map_err(|error| {
                invalid_target(format!("cold document '{key}' JSON: {error}"))
            })?;
            let document = ColdDocument::from_json(&raw).map_err(|error| {
                invalid_target(format!("cold document '{key}' contract: {error}"))
            })?;
            if document.doc_key != key {
                return Err(invalid_target(format!(
                    "cold document key '{key}' != docKey '{}'",
                    document.doc_key
                )));
            }
            insert_unique(&mut documents, key, document.to_json(), "cold.documents")?;
        }
    }
    let mut reviews = BTreeMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT key, value FROM reviews ORDER BY rowid")
            .map_err(|error| sqlite_target_error("query cold reviews", error))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|error| sqlite_target_error("query cold reviews", error))?;
        for row in rows {
            let (key, text) = row.map_err(|error| sqlite_target_error("read cold review", error))?;
            let raw: Value = serde_json::from_str(&text).map_err(|error| {
                invalid_target(format!("cold review '{key}' JSON: {error}"))
            })?;
            let review = ColdReview::from_json(&raw).map_err(|error| {
                invalid_target(format!("cold review '{key}' contract: {error}"))
            })?;
            if review.review_id != key {
                return Err(invalid_target(format!(
                    "cold review key '{key}' != reviewId '{}'",
                    review.review_id
                )));
            }
            insert_unique(&mut reviews, key, review.to_json(), "cold.reviews")?;
        }
    }
    let mut states = BTreeMap::new();
    {
        let mut stmt = conn
            .prepare("SELECT key, value FROM state ORDER BY rowid")
            .map_err(|error| sqlite_target_error("query cold state", error))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
            .map_err(|error| sqlite_target_error("query cold state", error))?;
        for row in rows {
            let (key, text) = row.map_err(|error| sqlite_target_error("read cold state", error))?;
            let raw: Value = serde_json::from_str(&text).map_err(|error| {
                invalid_target(format!("cold state '{key}' JSON: {error}"))
            })?;
            let state = ColdState::from_json(&raw).map_err(|error| {
                invalid_target(format!("cold state '{key}' contract: {error}"))
            })?;
            insert_unique(&mut states, key, state.to_json(), "cold.state")?;
        }
    }
    let mut counts = BTreeMap::new();
    counts.insert("documents".to_owned(), documents.len() as i64);
    counts.insert("reviews".to_owned(), reviews.len() as i64);
    counts.insert("state".to_owned(), states.len() as i64);
    let mut hashes = BTreeMap::new();
    hashes.insert("documents".to_owned(), hash_records(&documents));
    hashes.insert("reviews".to_owned(), hash_records(&reviews));
    hashes.insert("state".to_owned(), hash_records(&states));
    let mut records = BTreeMap::new();
    records.insert("documents".to_owned(), documents);
    records.insert("reviews".to_owned(), reviews);
    records.insert("state".to_owned(), states);
    Ok(ColdSnapshot {
        counts,
        records,
        hashes,
    })
}

#[allow(dead_code)]
fn _unused() {
    let _ = (
        batch_hashes,
        roots_map,
        revisions_map,
        ingest_map,
        erasure_map,
        facet_map,
        aliases_map,
    );
}
