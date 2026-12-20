// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use common::{TempDir, fixture_root, scope};
use dao_core::ledger::{Ledger, LedgerErrorCode, MemoryStatus, Scope};
use dao_core::migration::{
    MigrateOptions, MigrationErrorCode, export, inspect_status, migrate, rollback, verify,
};
use rusqlite::Connection;
use serde_json::{Value, json};

const TENANT: &str = "tenant-synth-001";
const WORKSPACE: &str = "workspace-synth-001";
const OWNER: &str = "owner-synth-001";

fn copy_file(src: &Path, dst: &Path) {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).expect("create copy dir");
    }
    fs::copy(src, dst).unwrap_or_else(|error| {
        panic!("copy {} -> {}: {error}", src.display(), dst.display())
    });
}

fn copy_dir_files(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create dir");
    let mut entries: Vec<PathBuf> = fs::read_dir(src)
        .expect("read dir")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.is_file())
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().expect("name");
        copy_file(&path, &dst.join(name));
    }
}

/// Build a canonical legacy store from T-B02 synthetic natural fixtures.
fn build_natural_store(root: &Path) {
    let fx = fixture_root();
    copy_file(
        &fx.join("ledger/ledger-v12-natural.json"),
        &root.join("ledger/ledger.json"),
    );
    copy_file(
        &fx.join("erasure/erasure-natural.json"),
        &root.join("erasure/erasure.json"),
    );
    copy_file(
        &fx.join("outbox/outbox-natural.json"),
        &root.join("outbox/outbox.json"),
    );
    copy_file(
        &fx.join("cold/cold-natural.sqlite"),
        &root.join("cold/cold.sqlite"),
    );
    copy_dir_files(
        &fx.join("working-memory/natural/documents"),
        &root.join("working-memory/documents"),
    );
    copy_dir_files(
        &fx.join("working-memory/natural/summaries"),
        &root.join("working-memory/summaries"),
    );
    copy_file(
        &fx.join("vector-index/vector-index-natural.json"),
        &root.join("vector-index.json"),
    );
    copy_file(
        &fx.join("alias-vector/alias-vector-natural.json"),
        &root.join("alias-vector.json"),
    );
    copy_file(
        &fx.join("usage-counter/usage-counter-natural.json"),
        &root.join("usage-counter.json"),
    );
    copy_file(&fx.join("p2/p2-natural.json"), &root.join("p2.json"));
    copy_file(
        &fx.join("agent-state/agent-state-natural.json"),
        &root.join("agent-state.json"),
    );
    copy_file(
        &fx.join("forgetting-proposals/forgetting-proposals-natural.json"),
        &root.join("forgetting-proposals.json"),
    );
}

/// Build a canonical legacy store from T-B02 synthetic boundary fixtures.
fn build_boundary_store(root: &Path) {
    let fx = fixture_root();
    copy_file(
        &fx.join("ledger/ledger-v12-boundary.json"),
        &root.join("ledger/ledger.json"),
    );
    copy_file(
        &fx.join("erasure/erasure-boundary.json"),
        &root.join("erasure/erasure.json"),
    );
    copy_file(
        &fx.join("outbox/outbox-boundary.json"),
        &root.join("outbox/outbox.json"),
    );
    copy_file(
        &fx.join("cold/cold-boundary.sqlite"),
        &root.join("cold/cold.sqlite"),
    );
    copy_dir_files(
        &fx.join("working-memory/boundary/documents"),
        &root.join("working-memory/documents"),
    );
    copy_dir_files(
        &fx.join("working-memory/boundary/summaries"),
        &root.join("working-memory/summaries"),
    );
    copy_file(
        &fx.join("vector-index/vector-index-boundary.json"),
        &root.join("vector-index.json"),
    );
    copy_file(
        &fx.join("alias-vector/alias-vector-boundary.json"),
        &root.join("alias-vector.json"),
    );
    copy_file(
        &fx.join("usage-counter/usage-counter-boundary.json"),
        &root.join("usage-counter.json"),
    );
    copy_file(
        &fx.join("p2/p2-boundary-minimal.json"),
        &root.join("p2.json"),
    );
    copy_file(
        &fx.join("agent-state/agent-state-boundary.json"),
        &root.join("agent-state.json"),
    );
    copy_file(
        &fx.join("forgetting-proposals/forgetting-proposals-boundary.json"),
        &root.join("forgetting-proposals.json"),
    );
}

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    let mut index = 0;
    while index < bytes.len() {
        let b0 = bytes[index] as u32;
        let b1 = bytes.get(index + 1).copied();
        let b2 = bytes.get(index + 2).copied();
        let triple = (b0 << 16) | ((b1.unwrap_or(0) as u32) << 8) | (b2.unwrap_or(0) as u32);
        out.push(ALPHABET[((triple >> 18) & 0x3f) as usize] as char);
        out.push(ALPHABET[((triple >> 12) & 0x3f) as usize] as char);
        if b1.is_some() {
            out.push(ALPHABET[((triple >> 6) & 0x3f) as usize] as char);
        }
        if b2.is_some() {
            out.push(ALPHABET[(triple & 0x3f) as usize] as char);
        }
        index += 3;
    }
    out
}

fn key_segment(value: &str) -> String {
    let encoded = base64url(value.as_bytes());
    format!("{}-{encoded}", encoded.len())
}

fn scope_segment() -> String {
    format!(
        "{}{}{}",
        key_segment(TENANT),
        key_segment(WORKSPACE),
        key_segment(OWNER)
    )
}

fn minimal_ledger() -> Value {
    let memory_id = "mem-mig-1";
    let revision_id = "rev-mig-1";
    let root_key = format!("{}{}", scope_segment(), key_segment(memory_id));
    let revision_key = key_segment(revision_id);
    json!({
        "fixture": "minimal-migration-test",
        "source": "synthetic",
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
        "tables": {
            "roots": {
                root_key: {
                    "memoryId": memory_id,
                    "tenantId": TENANT,
                    "workspaceId": WORKSPACE,
                    "ownerId": OWNER,
                    "generation": 1,
                    "headRevisionId": revision_id,
                    "status": "active",
                    "schemaVersion": 1
                }
            },
            "revisions": {
                revision_key: {
                    "revisionId": revision_id,
                    "memoryId": memory_id,
                    "generation": 1,
                    "schemaVersion": 1,
                    "kind": "observation",
                    "authority": "inferred",
                    "value": {"type": "text", "text": "minimal migration body"},
                    "subjectId": "desk",
                    "facetId": "color",
                    "sourceRefs": ["session:mig#0"],
                    "observedAt": 1000,
                    "recordedAt": 1000,
                    "changeReason": "synthetic migration test",
                    "contentHash": "sha256:minimal-migration"
                }
            },
            "ingest": {},
            "erasure_rules": {},
            "facet_schemas": {},
            "aliases": {}
        }
    })
}

fn write_old_ledger_only(root: &Path, ledger: &Value) {
    fs::create_dir_all(root.join("ledger")).expect("create ledger dir");
    fs::write(
        root.join("ledger/ledger.json"),
        serde_json::to_string_pretty(ledger).expect("ledger json"),
    )
    .expect("write ledger");
}

fn write_minimal_old(root: &Path) {
    write_old_ledger_only(root, &minimal_ledger());
}

fn read_json(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|error| {
        panic!("read {}: {error}", path.display())
    });
    serde_json::from_str(&text).expect("parse json")
}

fn options(source: &Path, target: &Path, backup: Option<&Path>, confirm: bool) -> MigrateOptions {
    MigrateOptions {
        source: source.to_path_buf(),
        target: target.to_path_buf(),
        backup: backup.map(Path::to_path_buf),
        inputs: BTreeMap::new(),
        confirm,
    }
}

fn tree_hashes(root: &Path) -> BTreeMap<String, String> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
        let mut entries: Vec<PathBuf> = fs::read_dir(dir)
            .expect("read dir")
            .map(|entry| entry.expect("entry").path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(root, &path, out);
            } else if path.is_file() {
                let relative = path
                    .strip_prefix(root)
                    .expect("relative")
                    .to_string_lossy()
                    .into_owned();
                let bytes = fs::read(&path).expect("read file");
                out.insert(
                    relative,
                    dao_core::cold::sha256_hex(&bytes),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn mtime_nanos(path: &Path) -> u128 {
    fs::metadata(path)
        .expect("metadata")
        .modified()
        .expect("modified")
        .duration_since(UNIX_EPOCH)
        .expect("epoch")
        .as_nanos()
}

fn assert_error_code<T: std::fmt::Debug>(
    result: Result<T, dao_core::migration::MigrationError>,
    code: MigrationErrorCode,
) {
    let error = result.expect_err("expected migration error");
    assert_eq!(error.code(), code, "detail: {}", error.detail());
}

#[test]
fn natural_t02_fixture_migrate_verify_export_remigrate_rollback() {
    let temp = TempDir::new("mig-natural");
    let old = temp.path.join("old");
    let new = temp.path.join("new");
    let backup = temp.path.join("backup");
    build_natural_store(&old);
    let source_before = tree_hashes(&old);

    // dry-run default: no target/backup created
    let planned = migrate(&options(&old, &new, Some(&backup), false)).expect("dry-run");
    assert_eq!(planned["status"], "planned");
    assert_eq!(planned["dryRun"], true);
    assert_eq!(planned["writesPerformed"], false);
    assert!(!new.exists(), "dry-run must not create target");
    assert!(!backup.exists(), "dry-run must not create backup");

    let applied = migrate(&options(&old, &new, Some(&backup), true)).expect("apply");
    assert_eq!(applied["status"], "migrated");
    assert_eq!(applied["writesPerformed"], true);
    assert_eq!(applied["counts"]["ledger"]["roots"], 6);
    assert_eq!(applied["counts"]["ledger"]["revisions"], 6);
    assert_eq!(applied["counts"]["ledger"]["ingest"], 5);
    assert_eq!(applied["counts"]["ledger"]["erasure_rules"], 4);
    assert_eq!(applied["counts"]["ledger"]["facet_schemas"], 3);
    assert_eq!(applied["counts"]["ledger"]["aliases"], 3);
    assert_eq!(applied["counts"]["cold"]["documents"], 2);
    assert_eq!(applied["counts"]["cold"]["reviews"], 2);
    let manifest = read_json(&new.join("migration-manifest.json"));
    assert_eq!(
        manifest["preserved"].as_array().expect("preserved").len(),
        8
    );
    let mappings = serde_json::to_string(&manifest["mappings"]).expect("mappings");
    assert!(mappings.contains("legacy-preserved/"), "{mappings}");
    assert!(new.join("ledger.sqlite").is_file());
    assert!(new.join("cold.sqlite").is_file());
    assert!(new.join("migration-manifest.json").is_file());
    assert!(backup.join("backup-manifest.json").is_file());
    assert!(backup.join("source/ledger/ledger.json").is_file());

    // verify against source and against manifest only
    let verified = verify(Some(&old), &new, 100).expect("verify source");
    assert_eq!(verified["ok"], true, "verify errors: {}", verified["errors"]);
    assert_eq!(verified["countsMatch"], true);
    assert_eq!(verified["hashesMatch"], true);
    assert_eq!(verified["sourceChecked"], true);
    assert_eq!(verified["samples"]["ledger.roots"], 6);
    assert_eq!(verified["samples"]["cold.documents"], 2);
    let verified_manifest = verify(None, &new, 10).expect("verify manifest");
    assert_eq!(verified_manifest["ok"], true);
    assert_eq!(verified_manifest["sourceChecked"], false);

    // Open migrated ledger and check semantics (erasure hidden, merged tables).
    let ledger = Ledger::open(new.join("ledger.sqlite")).expect("open migrated ledger");
    let info = ledger.format_info().expect("format info");
    assert_eq!(info.format_version, 1);
    assert_eq!(info.domain_version, 12);
    let sc = scope();
    let (root, revision) = ledger.read_memory(&sc, "mem-desk-color").expect("read root");
    assert_eq!(root.status, MemoryStatus::Active);
    assert_eq!(revision.revision_id, "rev-desk-color-1");
    assert!(ledger.get_erasure_rule(
        dao_core::ledger::ErasureTargetType::Memory,
        "mem-desk-noise"
    ).expect("rule query").is_some());
    assert!(ledger.get_ingest("e59d5c41130f0f73f0bcd8b1f536332ab36d37ad948c3ada3a1db44eb7125c1e")
        .expect("ingest query").is_some());
    drop(ledger);

    // idempotent rerun
    let again = migrate(&options(&old, &new, Some(&backup), true)).expect("idempotent");
    assert_eq!(again["status"], "already_migrated");
    assert_eq!(again["idempotent"], true);
    assert_eq!(again["writesPerformed"], false);

    // export dry-run then apply
    let exported_dir = temp.path.join("exported");
    let eager = export(&new, &exported_dir, false).expect("export dry-run");
    assert_eq!(eager["status"], "planned");
    assert!(!exported_dir.exists());
    let exported = export(&new, &exported_dir, true).expect("export");
    assert_eq!(exported["status"], "exported");
    assert_eq!(exported["preservedFiles"], 8);
    let original_ledger = read_json(&old.join("ledger/ledger.json"));
    let exported_ledger = read_json(&exported_dir.join("ledger/ledger.json"));
    assert_eq!(original_ledger["tables"], exported_ledger["tables"]);
    assert_eq!(
        read_json(&old.join("erasure/erasure.json")),
        read_json(&exported_dir.join("erasure/erasure.json"))
    );
    assert_eq!(
        read_json(&old.join("outbox/outbox.json")),
        read_json(&exported_dir.join("outbox/outbox.json"))
    );
    for relative in [
        "vector-index.json",
        "alias-vector.json",
        "usage-counter.json",
        "p2.json",
        "agent-state.json",
        "forgetting-proposals.json",
    ] {
        assert_eq!(
            fs::read(old.join(relative)).expect("old aux"),
            fs::read(exported_dir.join(relative)).expect("export aux"),
            "{relative} preserved byte-identical"
        );
    }
    for doc in fs::read_dir(old.join("working-memory/documents")).expect("docs") {
        let name = doc.expect("doc").file_name();
        assert_eq!(
            fs::read(old.join("working-memory/documents").join(&name)).unwrap(),
            fs::read(exported_dir.join("working-memory/documents").join(&name)).unwrap()
        );
    }
    // Cold rows semantically equal.
    let read_cold_rows = |path: &Path| -> BTreeMap<String, Value> {
        let conn = Connection::open(path).expect("open cold");
        let mut out = BTreeMap::new();
        for table in ["documents", "reviews", "state"] {
            let mut stmt = conn
                .prepare(&format!("SELECT key, value FROM {table} ORDER BY key"))
                .expect("prepare");
            let rows = stmt
                .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
                .expect("query");
            for row in rows {
                let (key, text) = row.expect("row");
                out.insert(
                    format!("{table}/{key}"),
                    serde_json::from_str(&text).expect("cold json"),
                );
            }
        }
        out
    };
    assert_eq!(
        read_cold_rows(&old.join("cold/cold.sqlite")),
        read_cold_rows(&exported_dir.join("cold/cold.sqlite"))
    );

    // re-migrate exported store: identical data hashes/counts
    let new2 = temp.path.join("new2");
    let backup2 = temp.path.join("backup2");
    let remigrated = migrate(&options(&exported_dir, &new2, Some(&backup2), true))
        .expect("re-migrate exported");
    assert_eq!(remigrated["status"], "migrated");
    assert_eq!(applied["tableHashes"], remigrated["tableHashes"]);
    assert_eq!(applied["coldHashes"], remigrated["coldHashes"]);
    assert_eq!(applied["counts"]["ledger"], remigrated["counts"]["ledger"]);
    let reverify = verify(Some(&exported_dir), &new2, 100).expect("verify re-migrated");
    assert_eq!(reverify["ok"], true, "{}", reverify["errors"]);

    // rollback the first target (dry-run then apply)
    let rb_plan = rollback(&new, &backup, false).expect("rollback dry-run");
    assert_eq!(rb_plan["status"], "rollback_planned");
    assert!(new.exists());
    let rb = rollback(&new, &backup, true).expect("rollback");
    assert_eq!(rb["status"], "rolled_back");
    assert_eq!(rb["writesPerformed"], true);
    assert!(!new.exists(), "target removed on rollback");
    let rb_again = rollback(&new, &backup, true).expect("rollback again");
    assert_eq!(rb_again["status"], "already_rolled_back");
    assert_eq!(tree_hashes(&old), source_before, "legacy source untouched");
}

#[test]
fn boundary_t02_fixture_migrates_verify_and_exports() {
    let temp = TempDir::new("mig-boundary");
    let old = temp.path.join("old");
    let new = temp.path.join("new");
    let backup = temp.path.join("backup");
    build_boundary_store(&old);
    let applied = migrate(&options(&old, &new, Some(&backup), true)).expect("apply boundary");
    assert_eq!(applied["status"], "migrated");
    assert_eq!(applied["counts"]["ledger"]["roots"], 10);
    assert_eq!(applied["counts"]["ledger"]["aliases"], 4);
    assert_eq!(applied["counts"]["ledger"]["ingest"], 11);
    assert_eq!(applied["counts"]["ledger"]["erasure_rules"], 5);
    assert_eq!(applied["counts"]["cold"]["documents"], 3);
    let verified = verify(Some(&old), &new, 100).expect("verify boundary");
    assert_eq!(verified["ok"], true, "{}", verified["errors"]);
    assert_eq!(verified["samples"]["ledger.roots"], 10);
    assert_eq!(verified["samples"]["cold.documents"], 3);

    // Boundary erasure carries a scope rule: every root in that scope is hidden.
    let ledger = Ledger::open(new.join("ledger.sqlite")).expect("open");
    let sc = scope();
    for root in ledger.list_roots_in_scope(&sc).expect("roots") {
        assert!(
            ledger.check_erasure(&sc, &root.memory_id).expect("check").is_some(),
            "scope erasure rule must cover every root"
        );
        let error = ledger
            .read_memory(&sc, &root.memory_id)
            .expect_err("erased root must be unreadable");
        assert_eq!(error.code(), LedgerErrorCode::MemoryNotFound);
    }
    drop(ledger);

    let exported = temp.path.join("exported");
    export(&new, &exported, true).expect("export boundary");
    let new2 = temp.path.join("new2");
    let backup2 = temp.path.join("backup2");
    let remigrated =
        migrate(&options(&exported, &new2, Some(&backup2), true)).expect("re-migrate boundary");
    assert_eq!(applied["tableHashes"], remigrated["tableHashes"]);
    assert_eq!(applied["coldHashes"], remigrated["coldHashes"]);
}

#[test]
fn v9_v12_ledger_fixtures_and_version_gates() {
    let temp = TempDir::new("mig-versions");
    for version in 9..=12 {
        for kind in ["natural", "boundary"] {
            let label = format!("v{version}-{kind}");
            let old = temp.path.join(format!("old-{label}"));
            let new = temp.path.join(format!("new-{label}"));
            let backup = temp.path.join(format!("backup-{label}"));
            let fx = fixture_root().join(format!("ledger/ledger-v{version}-{kind}.json"));
            let ledger = read_json(&fx);
            write_old_ledger_only(&old, &ledger);
            let applied = migrate(&options(&old, &new, Some(&backup), true))
                .unwrap_or_else(|error| panic!("{label}: {error}"));
            assert_eq!(applied["status"], "migrated", "{label}");
            assert_eq!(applied["legacyDomainVersion"], version, "{label}");
            let verified = verify(Some(&old), &new, 100)
                .unwrap_or_else(|error| panic!("{label} verify: {error}"));
            assert_eq!(verified["ok"], true, "{label}: {}", verified["errors"]);
        }
    }

    // v9 without facet visibility fields gets explicit defaults.
    let fx = fixture_root().join("ledger/ledger-v9-natural.json");
    let mut v9 = read_json(&fx);
    for record in v9["tables"]["facet_schemas"]
        .as_object_mut()
        .expect("facets")
        .values_mut()
    {
        let object = record.as_object_mut().expect("facet object");
        object.remove("visibilityLayer");
        object.remove("defaultVisible");
    }
    let old = temp.path.join("old-defaults");
    let new = temp.path.join("new-defaults");
    write_old_ledger_only(&old, &v9);
    let applied = migrate(&options(&old, &new, None, true)).expect("v9 defaults apply");
    assert_eq!(applied["status"], "migrated");
    let manifest = read_json(&new.join("migration-manifest.json"));
    let mappings = serde_json::to_string(&manifest["mappings"]).expect("mappings");
    assert!(mappings.contains("facetVisibilityDefaultsApplied="), "{mappings}");
    let ledger_conn = Connection::open(new.join("ledger.sqlite")).expect("open");
    let (visibility, default_visible): (String, i64) = ledger_conn
        .query_row(
            "SELECT visibilityLayer, defaultVisible FROM facet_schemas LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("facet row");
    assert_eq!(visibility, "default");
    assert_eq!(default_visible, 1);

    // Unsupported domain versions.
    for bad_version in [8, 13] {
        let mut bad = minimal_ledger();
        bad["domainVersion"] = json!(bad_version);
        let old_bad = temp.path.join(format!("old-v{bad_version}"));
        let new_bad = temp.path.join(format!("new-v{bad_version}"));
        write_old_ledger_only(&old_bad, &bad);
        assert_error_code(
            migrate(&options(&old_bad, &new_bad, None, true)),
            MigrationErrorCode::VersionUnsupported,
        );
        assert!(!new_bad.exists());
    }

    // v10 review root rejected (review introduced in v11).
    let mut review_v10 = read_json(&fixture_root().join("ledger/ledger-v10-natural.json"));
    for root in review_v10["tables"]["roots"]
        .as_object_mut()
        .expect("roots")
        .values_mut()
    {
        root["status"] = json!("review");
        break;
    }
    let old_review = temp.path.join("old-review-v10");
    write_old_ledger_only(&old_review, &review_v10);
    assert_error_code(
        migrate(&options(&old_review, &temp.path.join("new-review-v10"), None, true)),
        MigrationErrorCode::SourceInvalid,
    );

    // Unsupported auxiliary version.
    let old_aux = temp.path.join("old-aux-version");
    write_minimal_old(&old_aux);
    fs::write(old_aux.join("vector-index.json"), r#"{"version":3,"entries":[]}"#).expect("aux");
    assert_error_code(
        migrate(&options(&old_aux, &temp.path.join("new-aux-version"), None, true)),
        MigrationErrorCode::VersionUnsupported,
    );

    // Unsupported cold layout (missing three-table schema).
    let old_cold = temp.path.join("old-cold-layout");
    write_minimal_old(&old_cold);
    fs::create_dir_all(old_cold.join("cold")).expect("cold dir");
    {
        let conn = Connection::open(old_cold.join("cold/cold.sqlite")).expect("cold db");
        conn.execute_batch("CREATE TABLE other (x TEXT)").expect("other table");
    }
    assert_error_code(
        migrate(&options(&old_cold, &temp.path.join("new-cold-layout"), None, true)),
        MigrationErrorCode::VersionUnsupported,
    );

    // Corrupt JSON.
    let old_corrupt = temp.path.join("old-corrupt");
    fs::create_dir_all(old_corrupt.join("ledger")).expect("dir");
    fs::write(old_corrupt.join("ledger/ledger.json"), b"{not json").expect("corrupt");
    assert_error_code(
        migrate(&options(&old_corrupt, &temp.path.join("new-corrupt"), None, true)),
        MigrationErrorCode::SourceCorrupt,
    );

    // Unknown field rejected (no silent field loss).
    let mut unknown = minimal_ledger();
    let root_key = unknown["tables"]["roots"]
        .as_object()
        .expect("roots")
        .keys()
        .next()
        .expect("root key")
        .clone();
    unknown["tables"]["roots"][&root_key]["futureField"] = json!("unmapped");
    let old_unknown = temp.path.join("old-unknown");
    write_old_ledger_only(&old_unknown, &unknown);
    assert_error_code(
        migrate(&options(&old_unknown, &temp.path.join("new-unknown"), None, true)),
        MigrationErrorCode::SourceInvalid,
    );
}

#[test]
fn erasure_rules_migrate_first_and_hide_records() {
    let temp = TempDir::new("mig-erasure");
    let old = temp.path.join("old");
    let new = temp.path.join("new");
    let backup = temp.path.join("backup");
    build_natural_store(&old);
    // Add erasure rules targeting a real root and a real source fingerprint.
    let memory_rule_key = format!("memory-{}", key_segment("mem-desk-color"));
    let source_rule_key = format!("sourceFingerprint-{}", key_segment("session:synth-alpha#0"));
    let erasure = json!({
        "fixture": "custom-erasure-test",
        "source": "synthetic",
        "table": "erasure_rules",
        "domainVersion": 12,
        "format": "ledger-table-dump-v1",
        "scope": {"tenantId": TENANT, "workspaceId": WORKSPACE, "ownerId": OWNER},
        "records": {
            memory_rule_key: {
                "ruleId": "rule-mig-hide-color",
                "targetType": "memory",
                "targetId": "mem-desk-color",
                "reason": "synthetic erasure during migration",
                "createdAt": 1800000000000i64
            },
            source_rule_key: {
                "ruleId": "rule-mig-hide-source",
                "targetType": "sourceFingerprint",
                "targetId": "session:synth-alpha#0",
                "reason": "synthetic source erasure",
                "createdAt": 1800000000001i64
            }
        }
    });
    fs::write(
        old.join("erasure/erasure.json"),
        serde_json::to_string_pretty(&erasure).expect("erasure json"),
    )
    .expect("write erasure");

    let applied = migrate(&options(&old, &new, Some(&backup), true)).expect("apply erasure");
    assert_eq!(applied["erasurePriority"], "rules-first");
    let ledger = Ledger::open(new.join("ledger.sqlite")).expect("open");
    let sc = scope();
    let rule = ledger
        .check_erasure(&sc, "mem-desk-color")
        .expect("check memory")
        .expect("memory rule migrated");
    assert_eq!(rule.rule_id, "rule-mig-hide-color");
    assert_eq!(
        ledger
            .read_memory(&sc, "mem-desk-color")
            .expect_err("hidden memory must be unreadable")
            .code(),
        LedgerErrorCode::MemoryNotFound
    );
    assert!(ledger.read_memory(&sc, "mem-desk-weight").is_ok());
    let source_rule = ledger
        .check_source_erasure(&sc, "session:synth-alpha#0")
        .expect("check source")
        .expect("source rule migrated");
    assert_eq!(source_rule.rule_id, "rule-mig-hide-source");
    drop(ledger);

    let verified = verify(Some(&old), &new, 100).expect("verify erased migration");
    assert_eq!(verified["ok"], true, "{}", verified["errors"]);
    let exported = temp.path.join("exported");
    export(&new, &exported, true).expect("export erased");
    let exported_erasure = read_json(&exported.join("erasure/erasure.json"));
    assert_eq!(exported_erasure, erasure);
    let manifest = read_json(&new.join("migration-manifest.json"));
    assert_eq!(manifest["erasurePriority"], "erasure_rules persisted before roots/revisions/ingest/aliases");
}

#[test]
fn dry_run_never_writes_and_source_is_read_only() {
    let temp = TempDir::new("mig-dryrun");
    let old = temp.path.join("old");
    write_minimal_old(&old);
    // Mark source files read-only; migration must succeed reading only.
    set_readonly_files(&old);

    let new = temp.path.join("new");
    let backup = temp.path.join("backup");
    let planned = migrate(&options(&old, &new, Some(&backup), false)).expect("dry-run");
    assert_eq!(planned["status"], "planned");
    assert!(!new.exists());
    assert!(!backup.exists());

    // Existing empty target: mtime and entries unchanged by dry-run.
    let target = temp.path.join("existing-target");
    fs::create_dir_all(&target).expect("target dir");
    let before_mtime = mtime_nanos(&target);
    let before_entries: Vec<_> = fs::read_dir(&target)
        .expect("entries")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    let planned2 = migrate(&options(&old, &target, Some(&backup), false)).expect("dry-run 2");
    assert_eq!(planned2["status"], "planned");
    assert_eq!(mtime_nanos(&target), before_mtime, "dry-run must not touch target");
    let after_entries: Vec<_> = fs::read_dir(&target)
        .expect("entries")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert_eq!(before_entries, after_entries);
    assert!(!backup.exists());

    // Read-only parent: dry-run still succeeds and creates nothing.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let parent = temp.path.join("ro-parent");
        fs::create_dir_all(&parent).expect("parent");
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o555)).expect("chmod");
        let planned3 = migrate(&options(
            &old,
            &parent.join("new"),
            Some(&temp.path.join("ro-backup")),
            false,
        ))
        .expect("dry-run under read-only parent");
        assert_eq!(planned3["status"], "planned");
        assert!(!parent.join("new").exists());
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o755)).expect("restore");
    }

    // Confirmed migration also leaves read-only source untouched.
    let source_before = tree_hashes(&old);
    let applied = migrate(&options(&old, &new, Some(&backup), true)).expect("apply with ro source");
    assert_eq!(applied["status"], "migrated");
    assert_eq!(tree_hashes(&old), source_before);
}

#[cfg(unix)]
fn set_readonly_files(root: &Path) {
    use std::os::unix::fs::PermissionsExt;
    for entry in fs::read_dir(root).expect("read") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            set_readonly_files(&path);
        } else if path.is_file() {
            fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).expect("chmod file");
        }
    }
}

#[cfg(not(unix))]
fn set_readonly_files(_root: &Path) {}

#[test]
fn failure_paths_conflicts_partial_state_and_rollback() {
    let temp = TempDir::new("mig-fail");
    // Duplicate ingest id with differing content -> conflict, no target/backup.
    let old_conflict = temp.path.join("old-conflict");
    build_natural_store(&old_conflict);
    let ledger = read_json(&old_conflict.join("ledger/ledger.json"));
    let (op_id, ingest_record) = ledger["tables"]["ingest"]
        .as_object()
        .expect("ingest")
        .iter()
        .next()
        .expect("one ingest");
    let mut record = ingest_record.clone();
    record["changeReason"] = json!("conflicting change reason for same operation id");
    let mut records = serde_json::Map::new();
    records.insert(op_id.clone(), record);
    let conflicting = json!({
        "fixture": "conflict-outbox",
        "source": "synthetic",
        "table": "ingest",
        "domainVersion": 12,
        "format": "ledger-table-dump-v1",
        "records": Value::Object(records)
    });
    fs::write(
        old_conflict.join("outbox/outbox.json"),
        serde_json::to_string_pretty(&conflicting).expect("json"),
    )
    .expect("write");
    let new_conflict = temp.path.join("new-conflict");
    let backup_conflict = temp.path.join("backup-conflict");
    assert_error_code(
        migrate(&options(
            &old_conflict,
            &new_conflict,
            Some(&backup_conflict),
            true,
        )),
        MigrationErrorCode::Conflict,
    );
    assert!(!new_conflict.exists());
    assert!(!backup_conflict.exists());

    // Backup path already exists -> BackupConflict, target untouched.
    let old_ok = temp.path.join("old-ok");
    write_minimal_old(&old_ok);
    let existing_backup = temp.path.join("existing-backup");
    fs::create_dir_all(&existing_backup).expect("existing backup");
    fs::write(existing_backup.join("keep.txt"), b"keep").expect("keep");
    let new_ok = temp.path.join("new-ok");
    assert_error_code(
        migrate(&options(&old_ok, &new_ok, Some(&existing_backup), true)),
        MigrationErrorCode::BackupConflict,
    );
    assert!(!new_ok.exists());
    assert!(existing_backup.join("keep.txt").is_file(), "backup conflict must not clobber");

    // Partial target (manifest removed) is recognized and rollback cleans it.
    let new_partial = temp.path.join("new-partial");
    let backup_partial = temp.path.join("backup-partial");
    migrate(&options(&old_ok, &new_partial, Some(&backup_partial), true)).expect("migrate ok");
    fs::remove_file(new_partial.join("migration-manifest.json")).expect("remove manifest");
    let status = inspect_status(&new_partial).expect("status partial");
    assert_eq!(status["state"], "partial");
    assert_error_code(
        migrate(&options(&old_ok, &new_partial, Some(&backup_partial), true)),
        MigrationErrorCode::PartialState,
    );
    assert_error_code(
        verify(None, &new_partial, 5),
        MigrationErrorCode::PartialState,
    );
    let rb = rollback(&new_partial, &backup_partial, true).expect("rollback partial");
    assert_eq!(rb["status"], "rolled_back");
    assert!(!new_partial.exists());

    // Rollback without a valid backup is refused.
    let new_valid = temp.path.join("new-valid");
    let backup_valid = temp.path.join("backup-valid");
    migrate(&options(&old_ok, &new_valid, Some(&backup_valid), true)).expect("migrate valid");
    assert_error_code(
        rollback(&new_valid, &temp.path.join("missing-backup"), true),
        MigrationErrorCode::RollbackUnavailable,
    );

    // Failure after backup creation (read-only target parent) cleans staging and backup.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let parent = temp.path.join("ro-target-parent");
        fs::create_dir_all(&parent).expect("parent");
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o555)).expect("chmod");
        let readable = fs::create_dir(parent.join("probe")).is_ok();
        if !readable {
            let backup_after = temp.path.join("backup-after-failure");
            let result = migrate(&options(
                &old_ok,
                &parent.join("new"),
                Some(&backup_after),
                true,
            ));
            let error = result.expect_err("staging under read-only parent must fail");
            assert_eq!(error.code(), MigrationErrorCode::IoError);
            assert!(!parent.join("new").exists());
            assert!(
                !backup_after.exists(),
                "backup must be cleaned up on failed apply"
            );
        } else {
            let _ = fs::remove_dir(parent.join("probe"));
        }
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o755)).expect("restore");
    }
}

#[test]
fn verify_detects_tampered_target_and_preserved_files() {
    let temp = TempDir::new("mig-tamper");
    let old = temp.path.join("old");
    let new = temp.path.join("new");
    let backup = temp.path.join("backup");
    write_minimal_old(&old);
    migrate(&options(&old, &new, Some(&backup), true)).expect("migrate");
    // Tamper: drop FK guard on this direct connection and delete rows.
    {
        let conn = Connection::open(new.join("ledger.sqlite")).expect("open");
        conn.execute_batch("PRAGMA foreign_keys = OFF; DELETE FROM revisions; DELETE FROM roots;")
            .expect("tamper");
    }
    let report = verify(Some(&old), &new, 5).expect("verify returns report");
    assert_eq!(report["ok"], false);
    assert_eq!(report["countsMatch"], false);
    assert_eq!(report["hashesMatch"], false);
    assert!(!report["errors"].as_array().expect("errors").is_empty());
    let manifest_only = verify(None, &new, 5).expect("verify manifest only");
    assert_eq!(manifest_only["ok"], false);

    // Preserved file tamper when one exists.
    let temp2 = TempDir::new("mig-tamper-preserved");
    let old2 = temp2.path.join("old");
    let new2 = temp2.path.join("new");
    build_natural_store(&old2);
    migrate(&options(&old2, &new2, Some(&temp2.path.join("backup")), true)).expect("migrate2");
    let preserved = new2.join("legacy-preserved/vector-index.json");
    fs::write(&preserved, b"{\"version\":2,\"entries\":[]}").expect("tamper preserved");
    let report2 = verify(None, &new2, 5).expect("verify preserved");
    assert_eq!(report2["ok"], false);
    assert_eq!(report2["hashesMatch"], false);
}

#[test]
fn capacity_exceeded_rejects_without_creating_target() {
    let temp = TempDir::new("mig-capacity");
    let mut ledger = minimal_ledger();
    let mut aliases = serde_json::Map::new();
    for index in 0..17 {
        let text = format!("alias{index}");
        let key = format!(
            "{}{}{}{}{}{}",
            scope_segment(),
            key_segment("desk"),
            key_segment("color"),
            key_segment("en"),
            key_segment("pref"),
            key_segment(&text)
        );
        aliases.insert(
            key,
            json!({
                "tenantId": TENANT,
                "workspaceId": WORKSPACE,
                "ownerId": OWNER,
                "subjectKey": "desk",
                "facetKey": "color",
                "text": text,
                "lang": "en",
                "kind": "pref",
                "normalized": text,
                "sourceRef": "session:test#0",
                "changeReason": "capacity boundary test",
                "status": "active",
                "createdAt": 1000
            }),
        );
    }
    ledger["tables"]["aliases"] = Value::Object(aliases);
    let old = temp.path.join("old");
    let new = temp.path.join("new");
    let backup = temp.path.join("backup");
    write_old_ledger_only(&old, &ledger);
    assert_error_code(
        migrate(&options(&old, &new, Some(&backup), true)),
        MigrationErrorCode::CapacityExceeded,
    );
    assert!(!new.exists(), "capacity failure must not create target");
    assert!(!backup.exists(), "capacity failure must not create backup");
}

#[test]
fn export_refuses_tampered_ledger_and_leaves_output_empty() {
    let temp = TempDir::new("mig-export-tamper");
    let old = temp.path.join("old");
    let new = temp.path.join("new");
    let backup = temp.path.join("backup");
    write_minimal_old(&old);
    migrate(&options(&old, &new, Some(&backup), true)).expect("migrate");

    let output = temp.path.join("export-out");
    fs::create_dir_all(&output).expect("pre-create empty output dir");

    // Same row count, different content: manifest table hash must reject export.
    {
        let conn = Connection::open(new.join("ledger.sqlite")).expect("open ledger");
        conn.execute(
            "UPDATE revisions SET changeReason = 'tampered after migration'",
            [],
        )
        .expect("tamper row");
    }
    assert_error_code(
        export(&new, &output, true),
        MigrationErrorCode::VerifyFailed,
    );
    assert!(output.is_dir(), "pre-existing output dir must remain");
    assert_eq!(
        fs::read_dir(&output).expect("read output").count(),
        0,
        "failed export must leave output empty"
    );
    let staging_leftovers: Vec<String> = fs::read_dir(&temp.path)
        .expect("read temp")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains("export-staging"))
        .collect();
    assert!(
        staging_leftovers.is_empty(),
        "no export staging leftovers: {staging_leftovers:?}"
    );
    // Dry-run export must refuse the same tampered target (no writes either).
    let output2 = temp.path.join("export-out-2");
    assert_error_code(
        export(&new, &output2, false),
        MigrationErrorCode::VerifyFailed,
    );
    assert!(!output2.exists());

    // Different row count: manifest counts must also reject export.
    let new_counts = temp.path.join("new-counts");
    let backup_counts = temp.path.join("backup-counts");
    migrate(&options(&old, &new_counts, Some(&backup_counts), true)).expect("migrate counts");
    {
        let conn = Connection::open(new_counts.join("ledger.sqlite")).expect("open ledger");
        conn.execute_batch("PRAGMA foreign_keys = OFF; DELETE FROM revisions; DELETE FROM roots;")
            .expect("delete rows");
    }
    let output3 = temp.path.join("export-out-3");
    fs::create_dir_all(&output3).expect("pre-create output3");
    assert_error_code(
        export(&new_counts, &output3, true),
        MigrationErrorCode::VerifyFailed,
    );
    assert_eq!(
        fs::read_dir(&output3).expect("read output3").count(),
        0,
        "count-mismatch export must leave output empty"
    );
}

#[test]
fn status_reports_invalid_for_corrupt_manifest() {
    let temp = TempDir::new("mig-corrupt-manifest");
    let old = temp.path.join("old");
    let new = temp.path.join("new");
    let backup = temp.path.join("backup");
    write_minimal_old(&old);
    migrate(&options(&old, &new, Some(&backup), true)).expect("migrate");

    fs::write(new.join("migration-manifest.json"), b"{not valid json").expect("corrupt manifest");
    let status = inspect_status(&new).expect("status must not fail on corrupt manifest");
    assert_eq!(status["state"], "invalid");
    let detail = status["detail"].as_str().expect("detail field");
    assert!(
        detail.contains("migration-manifest.json"),
        "detail keeps error context: {detail}"
    );
    assert_error_code(
        verify(None, &new, 5),
        MigrationErrorCode::TargetInvalid,
    );
}

#[test]
fn t02_direct_overrides_list_unrecognized_and_migrate() {
    let temp = TempDir::new("mig-t02-overrides");
    let new = temp.path.join("new");
    let backup = temp.path.join("backup");
    let fx = fixture_root();
    let mut inputs = BTreeMap::new();
    inputs.insert("ledger".to_owned(), fx.join("ledger/ledger-v12-natural.json"));
    inputs.insert("erasure".to_owned(), fx.join("erasure/erasure-natural.json"));
    inputs.insert("outbox".to_owned(), fx.join("outbox/outbox-natural.json"));
    inputs.insert("cold".to_owned(), fx.join("cold/cold-natural.sqlite"));
    inputs.insert(
        "working-memory-documents".to_owned(),
        fx.join("working-memory/natural/documents"),
    );
    inputs.insert(
        "working-memory-summaries".to_owned(),
        fx.join("working-memory/natural/summaries"),
    );
    inputs.insert(
        "vector-index".to_owned(),
        fx.join("vector-index/vector-index-natural.json"),
    );
    inputs.insert(
        "alias-vector".to_owned(),
        fx.join("alias-vector/alias-vector-natural.json"),
    );
    inputs.insert(
        "usage-counter".to_owned(),
        fx.join("usage-counter/usage-counter-natural.json"),
    );
    inputs.insert("p2".to_owned(), fx.join("p2/p2-natural.json"));
    inputs.insert(
        "agent-state".to_owned(),
        fx.join("agent-state/agent-state-natural.json"),
    );
    inputs.insert(
        "forgetting-proposals".to_owned(),
        fx.join("forgetting-proposals/forgetting-proposals-natural.json"),
    );
    let applied = migrate(&MigrateOptions {
        source: fx.clone(),
        target: new.clone(),
        backup: Some(backup),
        inputs,
        confirm: true,
    })
    .expect("migrate T-B02 direct with overrides");
    assert_eq!(applied["status"], "migrated");
    let manifest = read_json(&new.join("migration-manifest.json"));
    assert!(
        !manifest["unrecognizedEntries"]
            .as_array()
            .expect("unrecognized")
            .is_empty(),
        "unrecognized T-B02 root entries must be listed, not silently ignored"
    );
    let verified = verify(None, &new, 5).expect("verify");
    assert_eq!(verified["ok"], true);
    // Avoid unused import warning on non-assert path; scope helper still used elsewhere.
    let _ = Scope {
        tenant_id: TENANT.to_owned(),
        workspace_id: WORKSPACE.to_owned(),
        owner_id: OWNER.to_owned(),
    };
}
