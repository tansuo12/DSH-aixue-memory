// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! Migration engine: plan/dry-run, backup, staged atomic apply, verification,
//! rollback and reverse export.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rusqlite::{Connection, params};
use serde_json::{Map, Value, json};

use super::error::{MigrationError, MigrationErrorCode, MigrationResult};
use super::keys::{
    canonical_json, ensure_known_fields, hash_bytes, hash_records,
};
use super::ledger_io::{
    ColdSnapshot, LedgerSnapshot, read_cold_snapshot, read_ledger_snapshot, write_new_cold,
    write_new_ledger,
};
use super::legacy::{LegacyBundle, load_legacy};
use crate::ledger::WRITER_LOCK_FILE;

const MANIFEST_FILE: &str = "migration-manifest.json";
const LEDGER_FILE: &str = "ledger.sqlite";
const COLD_FILE: &str = "cold.sqlite";
const PRESERVED_DIR: &str = "legacy-preserved";
const BACKUP_MANIFEST_FILE: &str = "backup-manifest.json";
const BACKUP_VERSION: i64 = 1;
const MANIFEST_VERSION: i64 = 1;

/// Options for one migration run.
#[derive(Debug, Clone, Default)]
pub struct MigrateOptions {
    /// Legacy source root directory (never modified).
    pub source: PathBuf,
    /// New store target directory (created atomically on confirm).
    pub target: PathBuf,
    /// Backup directory; default `<target>.backup`.
    pub backup: Option<PathBuf>,
    /// Category overrides equivalent to repeated `--input category=path`.
    pub inputs: BTreeMap<String, PathBuf>,
    /// Dry-run unless true.
    pub confirm: bool,
}

static STAGING_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn io_err(detail: impl Into<String>) -> MigrationError {
    MigrationError::new(MigrationErrorCode::IoError, detail)
}

fn export_err(detail: impl Into<String>) -> MigrationError {
    MigrationError::new(MigrationErrorCode::ExportFailed, detail)
}

fn target_invalid(detail: impl Into<String>) -> MigrationError {
    MigrationError::new(MigrationErrorCode::TargetInvalid, detail)
}

fn default_backup_path(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "dao-migration".to_owned());
    target.with_file_name(format!("{name}.backup"))
}

fn staging_sibling(path: &Path, suffix: &str) -> MigrationResult<PathBuf> {
    let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let name = path
        .file_name()
        .map(|value| value.to_string_lossy().into_owned())
        .ok_or_else(|| io_err(format!("path '{}' has no file name", path.display())))?;
    let seq = STAGING_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let staging = parent.join(format!(".{name}.{suffix}-{}-{seq}", std::process::id()));
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    Ok(staging)
}

fn path_text(path: &Path) -> String {
    path.display().to_string()
}

fn read_json_file(path: &Path, code: MigrationErrorCode, label: &str) -> MigrationResult<Value> {
    let bytes = fs::read(path)
        .map_err(|error| MigrationError::new(code, format!("read {label} '{}': {error}", path.display())))?;
    serde_json::from_slice(&bytes)
        .map_err(|error| MigrationError::new(code, format!("parse {label} '{}': {error}", path.display())))
}

fn write_json_file(path: &Path, value: &Value, code: MigrationErrorCode) -> MigrationResult<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|error| {
            MigrationError::new(code, format!("create directory '{}': {error}", parent.display()))
        })?;
    }
    let mut text = serde_json::to_string_pretty(value)
        .map_err(|error| MigrationError::new(code, format!("serialize JSON: {error}")))?;
    text.push('\n');
    fs::write(path, text)
        .map_err(|error| MigrationError::new(code, format!("write '{}': {error}", path.display())))
}

fn validate_relative_path(relative: &str) -> MigrationResult<()> {
    if relative.is_empty()
        || relative.starts_with('/')
        || relative.contains('\\')
        || relative
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(export_err(format!(
            "manifest contains invalid relative path '{relative}'"
        )));
    }
    Ok(())
}

fn collect_relative_files(root: &Path, prefix: &str) -> MigrationResult<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, relative_prefix)) = stack.pop() {
        let entries = fs::read_dir(&dir)
            .map_err(|error| io_err(format!("list directory '{}': {error}", dir.display())))?;
        for entry in entries {
            let entry = entry
                .map_err(|error| io_err(format!("read directory entry '{}': {error}", dir.display())))?;
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let relative = if relative_prefix.is_empty() {
                name
            } else {
                format!("{relative_prefix}/{name}")
            };
            if path.is_dir() {
                stack.push((path, relative));
            } else if path.is_file() {
                let bytes = fs::read(&path)
                    .map_err(|error| io_err(format!("read '{}': {error}", path.display())))?;
                out.insert(relative, hash_bytes(&bytes));
            }
        }
    }
    let mut prefixed = BTreeMap::new();
    for (relative, digest) in out {
        prefixed.insert(format!("{prefix}/{relative}"), digest);
    }
    Ok(prefixed)
}

/// Inspected state of a target directory.
#[derive(Debug, Clone)]
pub(crate) enum TargetState {
    Absent,
    Empty,
    Complete(Value),
    Partial(String),
    Invalid(String),
}

pub(crate) fn inspect_target_state(target: &Path) -> MigrationResult<TargetState> {
    if !target.exists() {
        return Ok(TargetState::Absent);
    }
    if !target.is_dir() {
        return Ok(TargetState::Invalid(format!(
            "target '{}' exists and is not a directory",
            target.display()
        )));
    }
    let entries = fs::read_dir(target)
        .map_err(|error| io_err(format!("list target '{}': {error}", target.display())))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry =
            entry.map_err(|error| io_err(format!("read target entry '{}': {error}", target.display())))?;
        names.push(entry.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    if names.is_empty() {
        return Ok(TargetState::Empty);
    }
    let manifest_path = target.join(MANIFEST_FILE);
    if manifest_path.is_file() {
        let value = match read_json_file(&manifest_path, MigrationErrorCode::TargetInvalid, "manifest") {
            Ok(value) => value,
            Err(error) => {
                return Ok(TargetState::Invalid(format!(
                    "migration-manifest.json is unreadable or corrupt: {}",
                    error.detail()
                )));
            }
        };
        let Some(object) = value.as_object() else {
            return Ok(TargetState::Invalid(
                "migration-manifest.json root is not a JSON object".to_owned(),
            ));
        };
        if object.get("status").and_then(Value::as_str) == Some("complete")
            && object.get("manifestVersion").and_then(Value::as_i64) == Some(MANIFEST_VERSION)
        {
            return Ok(TargetState::Complete(value));
        }
        return Ok(TargetState::Partial(format!(
            "manifest present with status {:?}",
            object.get("status")
        )));
    }
    let known = [
        LEDGER_FILE,
        COLD_FILE,
        PRESERVED_DIR,
        WRITER_LOCK_FILE,
        "ledger.sqlite-wal",
        "ledger.sqlite-shm",
        "cold.sqlite-wal",
        "cold.sqlite-shm",
    ];
    if names.iter().any(|name| known.contains(&name.as_str())) {
        return Ok(TargetState::Partial(format!(
            "migration artifacts present without complete manifest: {}",
            names.join(", ")
        )));
    }
    Ok(TargetState::Invalid(format!(
        "target '{}' is non-empty and unrecognized: {}",
        target.display(),
        names.join(", ")
    )))
}

/// Inspect target state for CLI `status`.
pub fn inspect_status(target: &Path) -> MigrationResult<Value> {
    match inspect_target_state(target)? {
        TargetState::Absent => Ok(json!({
            "command": "status",
            "target": path_text(target),
            "state": "absent"
        })),
        TargetState::Empty => Ok(json!({
            "command": "status",
            "target": path_text(target),
            "state": "empty"
        })),
        TargetState::Complete(manifest) => Ok(json!({
            "command": "status",
            "target": path_text(target),
            "state": "complete",
            "sourceFingerprint": manifest["source"]["fingerprint"],
            "counts": manifest["counts"],
            "migrationWatermark": manifest["migrationWatermark"]
        })),
        TargetState::Partial(detail) => Ok(json!({
            "command": "status",
            "target": path_text(target),
            "state": "partial",
            "detail": detail
        })),
        TargetState::Invalid(detail) => Ok(json!({
            "command": "status",
            "target": path_text(target),
            "state": "invalid",
            "detail": detail
        })),
    }
}

fn preserved_entries_json(bundle: &LegacyBundle) -> Vec<Value> {
    bundle
        .preserved_files
        .iter()
        .map(|file| {
            let preserved_path = format!("{PRESERVED_DIR}/{}", file.relative_path);
            json!({
                "category": file.category,
                "sourcePath": file.relative_path,
                "preservedPath": preserved_path,
                "bytes": file.bytes.len() as u64,
                "sha256": file.sha256,
                "legacyVersion": file.legacy_version,
                "recordCount": file.record_count
            })
        })
        .collect()
}

fn separate_envelopes_json(bundle: &LegacyBundle) -> Value {
    let mut map = Map::new();
    for category in ["erasure", "outbox"] {
        match bundle.separate.get(category) {
            Some(Some(envelope)) => {
                map.insert(
                    category.to_owned(),
                    json!({
                        "present": true,
                        "metadata": Value::Object(envelope.metadata.clone()),
                        "keys": envelope.keys
                    }),
                );
            }
            _ => {
                map.insert(category.to_owned(), Value::Null);
            }
        }
    }
    Value::Object(map)
}

fn ledger_keys_json(bundle: &LegacyBundle) -> Value {
    let mut map = Map::new();
    for (table, keys) in &bundle.ledger_keys {
        map.insert(table.clone(), json!(keys));
    }
    Value::Object(map)
}

fn build_manifest(
    bundle: &LegacyBundle,
    ledger: &LedgerSnapshot,
    cold: Option<&ColdSnapshot>,
    source: &Path,
    target_existed: bool,
) -> Value {
    let mut cold_counts = Map::new();
    let mut cold_hashes = Map::new();
    if let Some(cold) = cold {
        for (key, value) in &cold.counts {
            cold_counts.insert(key.clone(), Value::from(*value));
        }
        for (key, value) in &cold.hashes {
            cold_hashes.insert(key.clone(), Value::String(value.clone()));
        }
    }
    let mut table_counts = Map::new();
    let mut table_hashes = Map::new();
    for table in [
        "roots",
        "revisions",
        "ingest",
        "erasure_rules",
        "facet_schemas",
        "aliases",
    ] {
        table_counts.insert(
            table.to_owned(),
            Value::from(ledger.counts.get(table).copied().unwrap_or(0)),
        );
        table_hashes.insert(
            table.to_owned(),
            Value::String(ledger.hashes.get(table).cloned().unwrap_or_default()),
        );
    }
    json!({
        "manifestVersion": MANIFEST_VERSION,
        "tool": "dao-migrate (T-I13)",
        "status": "complete",
        "migrationWatermark": bundle.source_fingerprint,
        "source": {
            "root": path_text(source),
            "fingerprint": bundle.source_fingerprint,
            "legacyDomainVersion": bundle.domain_version
        },
        "domainVersion": 12,
        "ledgerFormatVersion": 1,
        "targetExistedBeforeMigration": target_existed,
        "erasurePriority": "erasure_rules persisted before roots/revisions/ingest/aliases",
        "counts": {
            "ledger": Value::Object(table_counts),
            "cold": if cold.is_some() { Value::Object(cold_counts) } else { Value::Null },
            "auxiliary": bundle.aux_summary.clone()
        },
        "tableHashes": Value::Object(table_hashes),
        "coldHashes": if cold.is_some() { Value::Object(cold_hashes) } else { Value::Null },
        "preserved": preserved_entries_json(bundle),
        "ledgerKeys": ledger_keys_json(bundle),
        "separateEnvelopes": separate_envelopes_json(bundle),
        "mappings": bundle.mappings,
        "unrecognizedEntries": bundle.unrecognized,
        "warnings": bundle.warnings
    })
}

fn create_backup(
    backup: &Path,
    bundle: &LegacyBundle,
    target_existed: bool,
) -> MigrationResult<()> {
    if backup.exists() {
        return Err(MigrationError::new(
            MigrationErrorCode::BackupConflict,
            format!(
                "backup path '{}' already exists; choose a fresh --backup directory",
                backup.display()
            ),
        ));
    }
    let staging = staging_sibling(backup, "backup-staging")?;
    let outcome = (|| -> MigrationResult<()> {
        fs::create_dir_all(staging.join("source")).map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::BackupFailed,
                format!("create backup staging '{}': {error}", staging.display()),
            )
        })?;
        for (relative, digest) in &bundle.source_files {
            validate_relative_path(relative)?;
            let source_path = bundle.file_sources.get(relative).ok_or_else(|| {
                MigrationError::new(
                    MigrationErrorCode::BackupFailed,
                    format!("missing source mapping for '{relative}'"),
                )
            })?;
            let bytes = fs::read(source_path).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::BackupFailed,
                    format!("read '{}' for backup: {error}", source_path.display()),
                )
            })?;
            if hash_bytes(&bytes) != *digest {
                return Err(MigrationError::new(
                    MigrationErrorCode::BackupFailed,
                    format!("source '{}' changed while backing up", source_path.display()),
                ));
            }
            let dest = staging.join("source").join(relative);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(|error| {
                    MigrationError::new(
                        MigrationErrorCode::BackupFailed,
                        format!("create backup dir '{}': {error}", parent.display()),
                    )
                })?;
            }
            fs::write(&dest, &bytes).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::BackupFailed,
                    format!("write backup '{}': {error}", dest.display()),
                )
            })?;
        }
        let manifest = json!({
            "backupVersion": BACKUP_VERSION,
            "sourceFingerprint": bundle.source_fingerprint,
            "sourceDomainVersion": bundle.domain_version,
            "sourceFiles": bundle.source_files,
            "targetSnapshot": {"existed": target_existed}
        });
        write_json_file(
            &staging.join(BACKUP_MANIFEST_FILE),
            &manifest,
            MigrationErrorCode::BackupFailed,
        )?;
        if let Some(parent) = backup.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::BackupFailed,
                    format!("create backup parent '{}': {error}", parent.display()),
                )
            })?;
        }
        fs::rename(&staging, backup).map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::BackupFailed,
                format!("commit backup '{}': {error}", backup.display()),
            )
        })?;
        Ok(())
    })();
    if outcome.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    outcome
}

fn planned_report(
    source: &Path,
    target: &Path,
    backup: &Path,
    bundle: &LegacyBundle,
    dry_run: bool,
) -> Value {
    json!({
        "command": "migrate",
        "status": "planned",
        "dryRun": dry_run,
        "writesPerformed": false,
        "source": path_text(source),
        "target": path_text(target),
        "backup": path_text(backup),
        "sourceFingerprint": bundle.source_fingerprint,
        "legacyDomainVersion": bundle.domain_version,
        "domainVersion": 12,
        "ledgerFormatVersion": 1,
        "counts": bundle.counts,
        "tableHashes": bundle.table_hashes,
        "coldHashes": bundle.cold_hashes,
        "preserved": preserved_entries_json(bundle),
        "mappings": bundle.mappings,
        "warnings": bundle.warnings,
        "unrecognizedEntries": bundle.unrecognized
    })
}

/// Migrate a legacy store into a new-format store. Dry-run unless `confirm`.
pub fn migrate(options: &MigrateOptions) -> MigrationResult<Value> {
    let bundle = load_legacy(&options.source, &options.inputs)?;
    let backup = options
        .backup
        .clone()
        .unwrap_or_else(|| default_backup_path(&options.target));

    let target_existed;
    match inspect_target_state(&options.target)? {
        TargetState::Absent => target_existed = false,
        TargetState::Empty => target_existed = true,
        TargetState::Complete(existing) => {
            let existing_fingerprint = existing["source"]["fingerprint"].as_str().unwrap_or("");
            if existing_fingerprint != bundle.source_fingerprint {
                return Err(MigrationError::new(
                    MigrationErrorCode::Conflict,
                    format!(
                        "target '{}' already holds a complete migration from a different source ({existing_fingerprint})",
                        options.target.display()
                    ),
                ));
            }
            let integrity = verify_impl(Some((&options.source, &bundle)), &options.target, 0)?;
            if integrity["ok"].as_bool() != Some(true) {
                return Err(MigrationError::new(
                    MigrationErrorCode::Conflict,
                    format!(
                        "target '{}' matches source fingerprint but failed integrity verification: {}",
                        options.target.display(),
                        canonical_json(&integrity["errors"])
                    ),
                ));
            }
            return Ok(json!({
                "command": "migrate",
                "status": "already_migrated",
                "idempotent": true,
                "dryRun": !options.confirm,
                "writesPerformed": false,
                "source": path_text(&options.source),
                "target": path_text(&options.target),
                "backup": path_text(&backup),
                "sourceFingerprint": bundle.source_fingerprint,
                "counts": bundle.counts,
                "tableHashes": bundle.table_hashes,
                "coldHashes": bundle.cold_hashes,
                "warnings": bundle.warnings
            }));
        }
        TargetState::Partial(detail) => {
            return Err(MigrationError::new(
                MigrationErrorCode::PartialState,
                format!(
                    "target '{}' is in a half-migrated state ({detail}); run `dao-migrate rollback --target {} --backup <dir> --confirm` before retrying",
                    options.target.display(),
                    options.target.display()
                ),
            ));
        }
        TargetState::Invalid(detail) => {
            return Err(MigrationError::new(
                MigrationErrorCode::TargetNotEmpty,
                detail,
            ));
        }
    }

    if !options.confirm {
        return Ok(planned_report(
            &options.source,
            &options.target,
            &backup,
            &bundle,
            true,
        ));
    }

    // Apply: backup first, then staged target build, then atomic rename.
    create_backup(&backup, &bundle, target_existed)?;
    let staging = staging_sibling(&options.target, "staging")?;
    let apply_result = (|| -> MigrationResult<Value> {
        fs::create_dir_all(&staging).map_err(|error| {
            io_err(format!("create staging '{}': {error}", staging.display()))
        })?;
        let ledger = write_new_ledger(&staging.join(LEDGER_FILE), &bundle.batch)?;
        if ledger.hashes != bundle.table_hashes {
            return Err(MigrationError::new(
                MigrationErrorCode::VerifyFailed,
                "migrated ledger table hashes differ from the validated legacy plan",
            ));
        }
        let cold = match &bundle.cold {
            Some(cold) => {
                let snapshot = write_new_cold(&staging.join(COLD_FILE), cold)?;
                let expected_hashes: BTreeMap<String, String> = cold.hashes.clone();
                if snapshot.hashes != expected_hashes {
                    return Err(MigrationError::new(
                        MigrationErrorCode::VerifyFailed,
                        "migrated cold hashes differ from the validated legacy plan",
                    ));
                }
                Some(snapshot)
            }
            None => None,
        };
        for file in &bundle.preserved_files {
            validate_relative_path(&file.relative_path)?;
            let dest = staging.join(PRESERVED_DIR).join(&file.relative_path);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(|error| {
                    io_err(format!("create preserved dir '{}': {error}", parent.display()))
                })?;
            }
            fs::write(&dest, &file.bytes).map_err(|error| {
                io_err(format!("write preserved '{}': {error}", dest.display()))
            })?;
            let written = fs::read(&dest).map_err(|error| {
                io_err(format!("read back preserved '{}': {error}", dest.display()))
            })?;
            if hash_bytes(&written) != file.sha256 {
                return Err(MigrationError::new(
                    MigrationErrorCode::VerifyFailed,
                    format!("preserved file '{}' hash mismatch", file.relative_path),
                ));
            }
        }
        let manifest = build_manifest(
            &bundle,
            &ledger,
            cold.as_ref(),
            &options.source,
            target_existed,
        );
        write_json_file(&staging.join(MANIFEST_FILE), &manifest, MigrationErrorCode::IoError)?;

        // Commit: replace an empty target dir or create a new one atomically.
        if options.target.exists() {
            let entries = fs::read_dir(&options.target).map_err(|error| {
                io_err(format!("recheck target '{}': {error}", options.target.display()))
            })?;
            if entries.into_iter().next().is_some() {
                return Err(MigrationError::new(
                    MigrationErrorCode::TargetNotEmpty,
                    format!("target '{}' became non-empty during migration", options.target.display()),
                ));
            }
            fs::remove_dir(&options.target).map_err(|error| {
                io_err(format!("remove empty target '{}': {error}", options.target.display()))
            })?;
        }
        fs::rename(&staging, &options.target).map_err(|error| {
            io_err(format!("commit staging to '{}': {error}", options.target.display()))
        })?;
        Ok(json!({
            "command": "migrate",
            "status": "migrated",
            "dryRun": false,
            "writesPerformed": true,
            "source": path_text(&options.source),
            "target": path_text(&options.target),
            "backup": path_text(&backup),
            "manifest": path_text(&options.target.join(MANIFEST_FILE)),
            "sourceFingerprint": bundle.source_fingerprint,
            "legacyDomainVersion": bundle.domain_version,
            "domainVersion": 12,
            "ledgerFormatVersion": 1,
            "counts": manifest["counts"].clone(),
            "tableHashes": manifest["tableHashes"].clone(),
            "coldHashes": manifest["coldHashes"].clone(),
            "preserved": manifest["preserved"].clone(),
            "erasurePriority": "rules-first",
            "warnings": bundle.warnings
        }))
    })();

    match apply_result {
        Ok(report) => Ok(report),
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            let _ = fs::remove_dir_all(&backup);
            Err(error)
        }
    }
}

fn manifest_ledger_counts(manifest: &Value) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    if let Some(map) = manifest["counts"]["ledger"].as_object() {
        for (key, value) in map {
            if let Some(number) = value.as_i64() {
                out.insert(key.clone(), number);
            }
        }
    }
    out
}

fn manifest_hash_map(manifest: &Value, pointer: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(value) = manifest.pointer(pointer)
        && let Some(map) = value.as_object()
    {
        for (key, value) in map {
            if let Some(text) = value.as_str() {
                out.insert(key.clone(), text.to_owned());
            }
        }
    }
    out
}

fn manifest_cold_present(manifest: &Value) -> bool {
    manifest["counts"]["cold"].is_object()
}

struct ManifestIntegrity {
    counts_match: bool,
    hashes_match: bool,
    errors: Vec<String>,
}

/// Shared manifest-vs-target integrity check used by both `verify` and
/// `export` (fingerprint, ledger counts/table hashes, cold counts/hashes).
fn manifest_integrity(
    manifest: &Value,
    ledger: &LedgerSnapshot,
    cold: Option<&ColdSnapshot>,
    cold_file_present: bool,
) -> ManifestIntegrity {
    let mut counts_match = true;
    let mut hashes_match = true;
    let mut errors: Vec<String> = Vec::new();

    let source_fingerprint = manifest["source"]["fingerprint"].as_str().unwrap_or("");
    let watermark = manifest["migrationWatermark"].as_str().unwrap_or("");
    if source_fingerprint.is_empty() || watermark != source_fingerprint {
        hashes_match = false;
        errors.push(format!(
            "manifest fingerprint/watermark mismatch: source={source_fingerprint} watermark={watermark}"
        ));
    }

    let expected_counts = manifest_ledger_counts(manifest);
    if expected_counts != ledger.counts {
        counts_match = false;
        errors.push(format!(
            "ledger counts mismatch: manifest={expected_counts:?} actual={:?}",
            ledger.counts
        ));
    }
    let expected_hashes = manifest_hash_map(manifest, "/tableHashes");
    if expected_hashes != ledger.hashes {
        hashes_match = false;
        errors.push("ledger table hashes differ from manifest".to_owned());
    }

    if manifest_cold_present(manifest) {
        match cold {
            Some(snapshot) => {
                let mut expected_cold_counts = BTreeMap::new();
                if let Some(map) = manifest["counts"]["cold"].as_object() {
                    for (key, value) in map {
                        if let Some(number) = value.as_i64() {
                            expected_cold_counts.insert(key.clone(), number);
                        }
                    }
                }
                if expected_cold_counts != snapshot.counts {
                    counts_match = false;
                    errors.push(format!(
                        "cold counts mismatch: manifest={expected_cold_counts:?} actual={:?}",
                        snapshot.counts
                    ));
                }
                let expected_cold_hashes = manifest_hash_map(manifest, "/coldHashes");
                if expected_cold_hashes != snapshot.hashes {
                    hashes_match = false;
                    errors.push("cold table hashes differ from manifest".to_owned());
                }
            }
            None => {
                counts_match = false;
                hashes_match = false;
                errors.push("manifest declares cold store but cold.sqlite is missing".to_owned());
            }
        }
    } else if cold_file_present {
        counts_match = false;
        errors.push("manifest declares no cold store but cold.sqlite exists".to_owned());
    }

    ManifestIntegrity {
        counts_match,
        hashes_match,
        errors,
    }
}

fn verify_impl(
    source_bundle: Option<(&Path, &LegacyBundle)>,
    target: &Path,
    sample: usize,
) -> MigrationResult<Value> {
    let manifest_path = target.join(MANIFEST_FILE);
    if !manifest_path.is_file() {
        match inspect_target_state(target)? {
            TargetState::Partial(detail) => {
                return Err(MigrationError::new(
                    MigrationErrorCode::PartialState,
                    format!("target is half-migrated: {detail}"),
                ));
            }
            TargetState::Absent | TargetState::Empty => {
                return Err(target_invalid(format!(
                    "target '{}' has no migration-manifest.json",
                    target.display()
                )));
            }
            TargetState::Invalid(detail) => return Err(target_invalid(detail)),
            TargetState::Complete(_) => {}
        }
    }
    let manifest = read_json_file(
        &manifest_path,
        MigrationErrorCode::TargetInvalid,
        "manifest",
    )?;
    if manifest["manifestVersion"].as_i64() != Some(MANIFEST_VERSION)
        || manifest["status"].as_str() != Some("complete")
    {
        return Err(MigrationError::new(
            MigrationErrorCode::PartialState,
            "migration-manifest.json is not a complete manifest v1",
        ));
    }

    let ledger = read_ledger_snapshot(&target.join(LEDGER_FILE))?;
    let cold_path = target.join(COLD_FILE);
    let cold_file_present = cold_path.exists();
    let cold_snapshot = if manifest_cold_present(&manifest) && cold_path.is_file() {
        Some(read_cold_snapshot(&cold_path)?)
    } else {
        None
    };
    let integrity = manifest_integrity(
        &manifest,
        &ledger,
        cold_snapshot.as_ref(),
        cold_file_present,
    );
    let mut errors: Vec<String> = integrity.errors;
    let mut counts_match = integrity.counts_match;
    let mut hashes_match = integrity.hashes_match;

    // Preserved files: hashes + exact file set under legacy-preserved.
    let mut expected_preserved = BTreeMap::new();
    if let Some(entries) = manifest["preserved"].as_array() {
        for entry in entries {
            let preserved_path = entry["preservedPath"].as_str().unwrap_or("");
            let sha = entry["sha256"].as_str().unwrap_or("");
            let bytes = entry["bytes"].as_u64().unwrap_or(0);
            validate_relative_path(preserved_path)?;
            expected_preserved.insert(preserved_path.to_owned(), (sha.to_owned(), bytes));
            let path = target.join(preserved_path);
            match fs::read(&path) {
                Ok(actual) => {
                    if hash_bytes(&actual) != sha || actual.len() as u64 != bytes {
                        hashes_match = false;
                        errors.push(format!("preserved file hash/size mismatch: {preserved_path}"));
                    }
                }
                Err(error) => {
                    hashes_match = false;
                    errors.push(format!("preserved file missing ({preserved_path}): {error}"));
                }
            }
        }
    }
    let preserved_dir = target.join(PRESERVED_DIR);
    if preserved_dir.is_dir() {
        let actual = collect_relative_files(&preserved_dir, PRESERVED_DIR)?;
        if actual.len() != expected_preserved.len()
            || actual
                .iter()
                .any(|(path, hash)| expected_preserved.get(path).map(|item| &item.0) != Some(hash))
        {
            hashes_match = false;
            errors.push("legacy-preserved file set differs from manifest".to_owned());
        }
    } else if !expected_preserved.is_empty() {
        hashes_match = false;
        errors.push("legacy-preserved directory is missing".to_owned());
    }

    let mut samples = Map::new();
    let mut source_checked = false;
    if let Some((source, bundle)) = source_bundle {
        source_checked = true;
        let manifest_fingerprint = manifest["source"]["fingerprint"].as_str().unwrap_or("");
        if manifest_fingerprint != bundle.source_fingerprint {
            errors.push(format!(
                "source fingerprint changed since migration: manifest={manifest_fingerprint} current={}",
                bundle.source_fingerprint
            ));
        }
        if manifest["counts"] != bundle.counts {
            counts_match = false;
            errors.push("legacy counts differ from manifest counts".to_owned());
        }
        if manifest["tableHashes"].as_object().map(|map| {
            map.iter()
                .filter_map(|(key, value)| {
                    value.as_str().map(|text| (key.clone(), text.to_owned()))
                })
                .collect::<BTreeMap<_, _>>()
        }) != Some(bundle.table_hashes.clone())
        {
            hashes_match = false;
            errors.push("legacy table hashes differ from manifest".to_owned());
        }
        if let Some(cold) = &bundle.cold {
            let manifest_cold_hashes = manifest["coldHashes"]
                .as_object()
                .map(|map| {
                    map.iter()
                        .filter_map(|(key, value)| {
                            value.as_str().map(|text| (key.clone(), text.to_owned()))
                        })
                        .collect::<BTreeMap<_, _>>()
                });
            if manifest_cold_hashes != Some(cold.hashes.clone()) {
                hashes_match = false;
                errors.push("legacy cold hashes differ from manifest".to_owned());
            }
        }
        let legacy_maps = super::legacy::bundle_record_maps(bundle);
        for table in [
            "roots",
            "revisions",
            "ingest",
            "erasure_rules",
            "facet_schemas",
            "aliases",
        ] {
            let legacy = &legacy_maps[table];
            let stored = &ledger.records[table];
            let limit = if sample == 0 {
                0
            } else {
                sample.min(legacy.len())
            };
            let mut checked = 0u64;
            for (key, value) in legacy.iter().take(limit) {
                checked += 1;
                match stored.get(key) {
                    Some(actual) if actual == value => {}
                    Some(actual) => errors.push(format!(
                        "sample mismatch in {table} key '{key}': expected {} got {}",
                        canonical_json(value),
                        canonical_json(actual)
                    )),
                    None => errors.push(format!("sample missing in {table} key '{key}'")),
                }
            }
            samples.insert(format!("ledger.{table}"), Value::from(checked));
        }
        if let (Some(cold), Some(snapshot)) = (&bundle.cold, &cold_snapshot) {
            let cold_tables = [
                ("documents", cold.documents.iter().map(|(k, v)| (k.clone(), v.to_json())).collect::<BTreeMap<_, _>>()),
                ("reviews", cold.reviews.iter().map(|(k, v)| (k.clone(), v.to_json())).collect::<BTreeMap<_, _>>()),
                ("state", cold.states.iter().map(|(k, v)| (k.clone(), v.to_json())).collect::<BTreeMap<_, _>>()),
            ];
            for (table, legacy) in cold_tables {
                let stored = &snapshot.records[table];
                let limit = if sample == 0 {
                    0
                } else {
                    sample.min(legacy.len())
                };
                let mut checked = 0u64;
                for (key, value) in legacy.iter().take(limit) {
                    checked += 1;
                    match stored.get(key) {
                        Some(actual) if actual == value => {}
                        Some(actual) => errors.push(format!(
                            "sample mismatch in cold.{table} key '{key}': expected {} got {}",
                            canonical_json(&value),
                            canonical_json(actual)
                        )),
                        None => errors.push(format!("sample missing in cold.{table} key '{key}'")),
                    }
                }
                samples.insert(format!("cold.{table}"), Value::from(checked));
            }
        }
        for file in &bundle.preserved_files {
            let preserved_path = format!("{PRESERVED_DIR}/{}", file.relative_path);
            match expected_preserved.get(&preserved_path) {
                Some((sha, bytes)) if *sha == file.sha256 && *bytes == file.bytes.len() as u64 => {}
                _ => errors.push(format!(
                    "legacy preserved file '{}' not matched in manifest",
                    file.relative_path
                )),
            }
        }
        if source.as_os_str().is_empty() {
            // unreachable: source path is always non-empty from CLI/library call
        }
    }

    let ok = errors.is_empty();
    Ok(json!({
        "command": "verify",
        "target": path_text(target),
        "ok": ok,
        "countsMatch": counts_match,
        "hashesMatch": hashes_match,
        "sourceChecked": source_checked,
        "sourceFingerprint": manifest["source"]["fingerprint"],
        "manifestFingerprint": manifest["migrationWatermark"],
        "counts": {
            "ledger": ledger.counts,
            "cold": cold_snapshot.as_ref().map(|cold| cold.counts.clone())
        },
        "samples": Value::Object(samples),
        "errors": errors
    }))
}

/// Verify a migrated target (counts + hashes + preserved files + optional
/// source comparison with deterministic sampling).
pub fn verify(source: Option<&Path>, target: &Path, sample: usize) -> MigrationResult<Value> {
    let bundle = match source {
        Some(source) => Some(load_legacy(source, &BTreeMap::new())?),
        None => None,
    };
    let source_ref = source.zip(bundle.as_ref());
    verify_impl(source_ref.map(|(path, bundle)| (path, bundle)), target, sample)
}

fn verify_with_inputs(
    source: &Path,
    inputs: &BTreeMap<String, PathBuf>,
    target: &Path,
    sample: usize,
) -> MigrationResult<Value> {
    let bundle = load_legacy(source, inputs)?;
    verify_impl(Some((source, &bundle)), target, sample)
}

fn backup_manifest_source_files(manifest: &Value) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(map) = manifest["sourceFiles"].as_object() {
        for (key, value) in map {
            if let Some(text) = value.as_str() {
                out.insert(key.clone(), text.to_owned());
            }
        }
    }
    out
}

/// Roll back a migration target using its pre-migration backup. Dry-run unless
/// `confirm`. The legacy source itself is never modified.
pub fn rollback(target: &Path, backup: &Path, confirm: bool) -> MigrationResult<Value> {
    let backup_manifest_path = backup.join(BACKUP_MANIFEST_FILE);
    let backup_manifest = read_json_file(
        &backup_manifest_path,
        MigrationErrorCode::RollbackUnavailable,
        "backup manifest",
    )?;
    if backup_manifest["backupVersion"].as_i64() != Some(BACKUP_VERSION) {
        return Err(MigrationError::new(
            MigrationErrorCode::RollbackUnavailable,
            "backup manifest version is not 1",
        ));
    }
    let source_files = backup_manifest_source_files(&backup_manifest);
    for (relative, expected_hash) in &source_files {
        validate_relative_path(relative)?;
        let path = backup.join("source").join(relative);
        let bytes = fs::read(&path).map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::RollbackUnavailable,
                format!("backup file '{}' missing: {error}", path.display()),
            )
        })?;
        if hash_bytes(&bytes) != *expected_hash {
            return Err(MigrationError::new(
                MigrationErrorCode::RollbackUnavailable,
                format!("backup file '{}' hash mismatch", path.display()),
            ));
        }
    }
    let backup_fingerprint = backup_manifest["sourceFingerprint"].as_str().ok_or_else(|| {
        MigrationError::new(
            MigrationErrorCode::RollbackUnavailable,
            "backup manifest is missing sourceFingerprint",
        )
    })?;
    let target_existed = backup_manifest["targetSnapshot"]["existed"]
        .as_bool()
        .ok_or_else(|| {
            MigrationError::new(
                MigrationErrorCode::RollbackUnavailable,
                "backup manifest is missing targetSnapshot.existed",
            )
        })?;

    let state = inspect_target_state(target)?;
    let (state_name, manifest_fingerprint) = match &state {
        TargetState::Absent => {
            return Ok(json!({
                "command": "rollback",
                "status": "already_rolled_back",
                "dryRun": !confirm,
                "writesPerformed": false,
                "target": path_text(target),
                "backup": path_text(backup),
                "backupSourceFingerprint": backup_fingerprint
            }));
        }
        TargetState::Empty => ("empty", None),
        TargetState::Complete(manifest) => (
            "complete",
            manifest["source"]["fingerprint"].as_str().map(str::to_owned),
        ),
        TargetState::Partial(_detail) => ("partial", None),
        TargetState::Invalid(detail) => {
            return Err(MigrationError::new(
                MigrationErrorCode::RollbackUnavailable,
                format!("target is not a migration store: {detail}"),
            ));
        }
    };
    if let Some(fingerprint) = &manifest_fingerprint
        && fingerprint != backup_fingerprint
    {
        return Err(MigrationError::new(
            MigrationErrorCode::RollbackUnavailable,
            format!(
                "target was migrated from a different source ({fingerprint}) than the backup ({backup_fingerprint})"
            ),
        ));
    }
    let allowed = [
        LEDGER_FILE,
        COLD_FILE,
        PRESERVED_DIR,
        MANIFEST_FILE,
        WRITER_LOCK_FILE,
        "ledger.sqlite-wal",
        "ledger.sqlite-shm",
        "cold.sqlite-wal",
        "cold.sqlite-shm",
    ];
    if let Ok(entries) = fs::read_dir(target) {
        for entry in entries {
            let entry = entry
                .map_err(|error| io_err(format!("read target entry '{}': {error}", target.display())))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if !allowed.contains(&name.as_str()) {
                return Err(MigrationError::new(
                    MigrationErrorCode::RollbackUnavailable,
                    format!("target contains unrecognized entry '{name}'; refusing rollback"),
                ));
            }
        }
    }
    if state_name == "empty" {
        return Ok(json!({
            "command": "rollback",
            "status": "already_rolled_back",
            "dryRun": !confirm,
            "writesPerformed": false,
            "target": path_text(target),
            "backup": path_text(backup),
            "backupSourceFingerprint": backup_fingerprint
        }));
    }
    if !confirm {
        return Ok(json!({
            "command": "rollback",
            "status": "rollback_planned",
            "dryRun": true,
            "writesPerformed": false,
            "target": path_text(target),
            "targetState": state_name,
            "backup": path_text(backup),
            "backupSourceFingerprint": backup_fingerprint
        }));
    }
    for entry in fs::read_dir(target)
        .map_err(|error| io_err(format!("list target '{}': {error}", target.display())))?
    {
        let entry =
            entry.map_err(|error| io_err(format!("read target entry '{}': {error}", target.display())))?;
        let path = entry.path();
        if path.is_dir() {
            fs::remove_dir_all(&path)
                .map_err(|error| io_err(format!("remove '{}': {error}", path.display())))?;
        } else {
            fs::remove_file(&path)
                .map_err(|error| io_err(format!("remove '{}': {error}", path.display())))?;
        }
    }
    if !target_existed {
        let _ = fs::remove_dir(target);
    }
    Ok(json!({
        "command": "rollback",
        "status": "rolled_back",
        "dryRun": false,
        "writesPerformed": true,
        "target": path_text(target),
        "targetStateBefore": state_name,
        "backup": path_text(backup),
        "backupRetained": true,
        "legacySourceUnmodified": true
    }))
}

fn build_export_ledger(
    snapshot: &LedgerSnapshot,
    manifest: &Value,
) -> MigrationResult<Value> {
    let ledger_keys: BTreeMap<String, BTreeSet<String>> = manifest["ledgerKeys"]
        .as_object()
        .map(|map| {
            map.iter()
                .map(|(table, values)| {
                    let keys = values
                        .as_array()
                        .map(|items| {
                            items
                                .iter()
                                .filter_map(Value::as_str)
                                .map(str::to_owned)
                                .collect()
                        })
                        .unwrap_or_default();
                    (table.clone(), keys)
                })
                .collect()
        })
        .unwrap_or_default();
    let mut separate_keys: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (category, table) in [("erasure", "erasure_rules"), ("outbox", "ingest")] {
        if let Some(envelope) = manifest["separateEnvelopes"][category].as_object() {
            let keys = envelope
                .get("keys")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            separate_keys.insert(table.to_owned(), keys);
        }
    }
    let mut tables = Map::new();
    for table in [
        "roots",
        "revisions",
        "ingest",
        "erasure_rules",
        "facet_schemas",
        "aliases",
    ] {
        let mut table_map = Map::new();
        if let Some(records) = snapshot.records.get(table) {
            for (key, value) in records {
                let include = if let Some(separate) = separate_keys.get(table) {
                    ledger_keys
                        .get(table)
                        .is_some_and(|keys| keys.contains(key))
                        || !separate.contains(key)
                } else {
                    true
                };
                if include {
                    table_map.insert(key.clone(), value.clone());
                }
            }
        }
        tables.insert(table.to_owned(), Value::Object(table_map));
    }
    Ok(json!({
        "fixture": "dao-migrate-export",
        "source": "reverse-export",
        "domain": "dao_memory_store",
        "format": "logical-tables-v1",
        "domainVersion": 12,
        "compatibleVersions": [11, 10, 9],
        "layout": "per-record",
        "tablePresence": {
            "roots": true,
            "revisions": true,
            "ingest": true,
            "erasure_rules": true,
            "facet_schemas": true,
            "aliases": true
        },
        "note": "Reverse export generated by T-I13 dao-migrate from the new ledger; equivalent legacy logical-tables-v1 structure.",
        "tables": Value::Object(tables)
    }))
}

fn write_export_cold(path: &Path, snapshot: &ColdSnapshot) -> MigrationResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            export_err(format!("create cold export dir '{}': {error}", parent.display()))
        })?;
    }
    let conn = Connection::open(path)
        .map_err(|error| export_err(format!("open export cold sqlite: {error}")))?;
    conn.execute_batch(
        "PRAGMA journal_mode = DELETE;
         CREATE TABLE IF NOT EXISTS documents (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS reviews (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS state (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )
    .map_err(|error| export_err(format!("create export cold schema: {error}")))?;
    for table in ["documents", "reviews", "state"] {
        if let Some(records) = snapshot.records.get(table) {
            let sql = format!("INSERT INTO {table} (key, value) VALUES (?1, ?2)");
            for (key, value) in records {
                let text = serde_json::to_string(value)
                    .map_err(|error| export_err(format!("serialize cold {table}: {error}")))?;
                conn.execute(&sql, params![key, text])
                    .map_err(|error| export_err(format!("insert export cold {table}: {error}")))?;
            }
        }
    }
    conn.close()
        .map_err(|(_, error)| export_err(format!("close export cold sqlite: {error}")))?;
    Ok(())
}

/// Reverse export a new store back into an equivalent legacy layout directory.
/// Dry-run unless `confirm`.
pub fn export(target: &Path, output: &Path, confirm: bool) -> MigrationResult<Value> {
    let manifest_path = target.join(MANIFEST_FILE);
    let manifest = read_json_file(
        &manifest_path,
        MigrationErrorCode::TargetInvalid,
        "manifest",
    )?;
    if manifest["manifestVersion"].as_i64() != Some(MANIFEST_VERSION)
        || manifest["status"].as_str() != Some("complete")
    {
        return Err(MigrationError::new(
            MigrationErrorCode::PartialState,
            "cannot export: target manifest is not complete",
        ));
    }
    let ledger = read_ledger_snapshot(&target.join(LEDGER_FILE)).map_err(|error| {
        MigrationError::new(
            MigrationErrorCode::VerifyFailed,
            format!("export integrity check failed: {}", error.detail()),
        )
    })?;
    let cold_path = target.join(COLD_FILE);
    let cold_file_present = cold_path.exists();
    let cold = if manifest_cold_present(&manifest) && cold_path.is_file() {
        Some(read_cold_snapshot(&cold_path).map_err(|error| {
            MigrationError::new(
                MigrationErrorCode::VerifyFailed,
                format!("export integrity check failed: {}", error.detail()),
            )
        })?)
    } else {
        None
    };
    let integrity = manifest_integrity(&manifest, &ledger, cold.as_ref(), cold_file_present);
    if !integrity.errors.is_empty() {
        return Err(MigrationError::new(
            MigrationErrorCode::VerifyFailed,
            format!(
                "export refused: target integrity check failed: {}",
                integrity.errors.join("; ")
            ),
        ));
    }
    let ledger_json = build_export_ledger(&ledger, &manifest)?;

    // Validate preserved source files before planning/writing.
    let mut preserved: Vec<(String, String, Vec<u8>)> = Vec::new();
    if let Some(entries) = manifest["preserved"].as_array() {
        for entry in entries {
            let source_path = entry["sourcePath"].as_str().unwrap_or("");
            let preserved_path = entry["preservedPath"].as_str().unwrap_or("");
            let sha = entry["sha256"].as_str().unwrap_or("");
            validate_relative_path(source_path)?;
            validate_relative_path(preserved_path)?;
            let path = target.join(preserved_path);
            let bytes = fs::read(&path).map_err(|error| {
                MigrationError::new(
                    MigrationErrorCode::VerifyFailed,
                    format!("preserved file '{}' missing: {error}", path.display()),
                )
            })?;
            if hash_bytes(&bytes) != sha {
                return Err(MigrationError::new(
                    MigrationErrorCode::VerifyFailed,
                    format!("preserved file '{}' hash mismatch", path.display()),
                ));
            }
            preserved.push((source_path.to_owned(), preserved_path.to_owned(), bytes));
        }
    }

    let output_exists = output.exists();
    if output_exists {
        if !output.is_dir() {
            return Err(export_err(format!(
                "export output '{}' exists and is not a directory",
                output.display()
            )));
        }
        let mut entries = fs::read_dir(output)
            .map_err(|error| export_err(format!("list output '{}': {error}", output.display())))?;
        if entries.next().is_some() {
            return Err(export_err(format!(
                "export output '{}' is not empty",
                output.display()
            )));
        }
    }
    if !confirm {
        return Ok(json!({
            "command": "export",
            "status": "planned",
            "dryRun": true,
            "writesPerformed": false,
            "target": path_text(output),
            "ledgerFile": "ledger/ledger.json",
            "coldFile": if cold.is_some() { Some("cold/cold.sqlite") } else { None },
            "preservedFiles": preserved.len(),
            "counts": {
                "ledger": ledger.counts,
                "cold": cold.as_ref().map(|item| item.counts.clone())
            }
        }));
    }

    let staging = staging_sibling(output, "export-staging")?;
    let write_result = (|| -> MigrationResult<()> {
        fs::create_dir_all(staging.join("ledger"))
            .map_err(|error| export_err(format!("create export staging: {error}")))?;
        write_json_file(
            &staging.join("ledger").join("ledger.json"),
            &ledger_json,
            MigrationErrorCode::ExportFailed,
        )?;
        for (category, table, default_name) in [
            ("erasure", "erasure_rules", "erasure/erasure.json"),
            ("outbox", "ingest", "outbox/outbox.json"),
        ] {
            if let Some(envelope) = manifest["separateEnvelopes"][category].as_object() {
                let metadata = envelope
                    .get("metadata")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                let mut out_object = metadata;
                let keys = envelope
                    .get("keys")
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let mut records = Map::new();
                if let Some(stored) = ledger.records.get(table) {
                    for key in keys {
                        if let Some(value) = stored.get(key) {
                            records.insert(key.to_owned(), value.clone());
                        } else {
                            return Err(export_err(format!(
                                "separate {table} record '{key}' missing from new ledger"
                            )));
                        }
                    }
                }
                out_object.insert("records".to_owned(), Value::Object(records));
                let path = staging.join(default_name);
                write_json_file(&path, &Value::Object(out_object), MigrationErrorCode::ExportFailed)?;
            }
        }
        if let Some(cold) = &cold {
            write_export_cold(&staging.join("cold").join("cold.sqlite"), cold)?;
        }
        for (source_path, _preserved_path, bytes) in &preserved {
            let dest = staging.join(source_path);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent).map_err(|error| {
                    export_err(format!("create export preserved dir '{}': {error}", parent.display()))
                })?;
            }
            fs::write(&dest, bytes)
                .map_err(|error| export_err(format!("write export '{}': {error}", dest.display())))?;
        }
        if output_exists {
            fs::remove_dir(output)
                .map_err(|error| export_err(format!("remove empty output dir: {error}")))?;
        }
        fs::rename(&staging, output)
            .map_err(|error| export_err(format!("commit export '{}': {error}", output.display())))?;
        Ok(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    Ok(json!({
        "command": "export",
        "status": "exported",
        "dryRun": false,
        "writesPerformed": true,
        "target": path_text(output),
        "ledgerFile": "ledger/ledger.json",
        "coldFile": if cold.is_some() { Some("cold/cold.sqlite") } else { None },
        "preservedFiles": preserved.len(),
        "counts": {
            "ledger": ledger.counts,
            "cold": cold.as_ref().map(|item| item.counts.clone())
        }
    }))
}

/// Verify with explicit `--input` overrides for non-canonical legacy roots.
pub fn verify_with_input_overrides(
    source: &Path,
    inputs: &BTreeMap<String, PathBuf>,
    target: &Path,
    sample: usize,
) -> MigrationResult<Value> {
    verify_with_inputs(source, inputs, target, sample)
}

#[allow(dead_code)]
fn _unused_helpers() {
    let _ = (
        ensure_known_fields,
        hash_records,
        write_json_file,
        MigrationErrorCode::VerifyFailed,
    );
}
