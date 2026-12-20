// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

const TENANT: &str = "tenant-synth-001";
const WORKSPACE: &str = "workspace-synth-001";
const OWNER: &str = "owner-synth-001";

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "dao-migrate-cli-{}-{label}-{sequence}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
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

fn minimal_ledger(domain_version: i64) -> Value {
    let scope = format!(
        "{}{}{}",
        key_segment(TENANT),
        key_segment(WORKSPACE),
        key_segment(OWNER)
    );
    let root_key = format!("{}{}", scope, key_segment("mem-cli-1"));
    let revision_key = key_segment("rev-cli-1");
    json!({
        "fixture": "cli-minimal",
        "source": "synthetic",
        "domain": "dao_memory_store",
        "format": "logical-tables-v1",
        "domainVersion": domain_version,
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
                    "memoryId": "mem-cli-1",
                    "tenantId": TENANT,
                    "workspaceId": WORKSPACE,
                    "ownerId": OWNER,
                    "generation": 1,
                    "headRevisionId": "rev-cli-1",
                    "status": "active",
                    "schemaVersion": 1
                }
            },
            "revisions": {
                revision_key: {
                    "revisionId": "rev-cli-1",
                    "memoryId": "mem-cli-1",
                    "generation": 1,
                    "schemaVersion": 1,
                    "kind": "observation",
                    "authority": "inferred",
                    "value": {"type": "text", "text": "cli migration body"},
                    "subjectId": "desk",
                    "facetId": "color",
                    "sourceRefs": ["session:cli#0"],
                    "observedAt": 1000,
                    "recordedAt": 1000,
                    "changeReason": "cli synthetic migration",
                    "contentHash": "sha256:cli-minimal"
                }
            },
            "ingest": {},
            "erasure_rules": {},
            "facet_schemas": {},
            "aliases": {}
        }
    })
}

fn write_old(root: &Path, domain_version: i64) {
    fs::create_dir_all(root.join("ledger")).expect("ledger dir");
    fs::write(
        root.join("ledger/ledger.json"),
        serde_json::to_string_pretty(&minimal_ledger(domain_version)).expect("json"),
    )
    .expect("write ledger");
}

fn run(args: &[&str]) -> (i32, Value, String) {
    let binary = env!("CARGO_BIN_EXE_dao-migrate");
    let output = Command::new(binary)
        .args(args)
        .output()
        .expect("run dao-migrate");
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    let stderr = String::from_utf8(output.stderr).expect("stderr utf8");
    let parsed: Value = if !stdout.trim().is_empty() {
        serde_json::from_str(&stdout).unwrap_or_else(|_| json!({"raw": stdout}))
    } else {
        json!({})
    };
    if code != 0 {
        assert!(!stderr.trim().is_empty(), "coded errors go to stderr");
    }
    (code, parsed, stderr)
}

#[test]
fn cli_end_to_end_dry_run_apply_verify_export_rollback() {
    let temp = TempDir::new("e2e");
    let old = temp.path.join("old");
    let new = temp.path.join("new");
    let backup = temp.path.join("backup");
    write_old(&old, 12);
    fs::write(
        old.join("vector-index.json"),
        r#"{"version":2,"model":"m","dimensions":1,"entries":[]}"#,
    )
    .expect("aux");

    let (code, report, _) = run(&[
        "migrate",
        "--source",
        old.to_str().expect("path"),
        "--target",
        new.to_str().expect("path"),
        "--backup",
        backup.to_str().expect("path"),
    ]);
    assert_eq!(code, 0);
    assert_eq!(report["status"], "planned");
    assert_eq!(report["writesPerformed"], false);
    assert!(!new.exists());
    assert!(!backup.exists());

    let (code, report, _) = run(&[
        "migrate",
        "--source",
        old.to_str().expect("path"),
        "--target",
        new.to_str().expect("path"),
        "--backup",
        backup.to_str().expect("path"),
        "--confirm",
    ]);
    assert_eq!(code, 0);
    assert_eq!(report["status"], "migrated");
    assert_eq!(report["writesPerformed"], true);
    assert_eq!(report["counts"]["ledger"]["roots"], 1);

    let (code, report, _) = run(&[
        "verify",
        "--target",
        new.to_str().expect("path"),
        "--source",
        old.to_str().expect("path"),
        "--sample",
        "10",
    ]);
    assert_eq!(code, 0);
    assert_eq!(report["ok"], true);
    assert_eq!(report["countsMatch"], true);
    assert_eq!(report["hashesMatch"], true);

    let (code, report, _) = run(&["status", "--target", new.to_str().expect("path")]);
    assert_eq!(code, 0);
    assert_eq!(report["state"], "complete");

    // idempotent rerun
    let (code, report, _) = run(&[
        "migrate",
        "--source",
        old.to_str().expect("path"),
        "--target",
        new.to_str().expect("path"),
        "--backup",
        backup.to_str().expect("path"),
        "--confirm",
    ]);
    assert_eq!(code, 0);
    assert_eq!(report["status"], "already_migrated");
    assert_eq!(report["writesPerformed"], false);

    let exported = temp.path.join("exported");
    let (code, report, _) = run(&[
        "export",
        "--target",
        new.to_str().expect("path"),
        "--out",
        exported.to_str().expect("path"),
    ]);
    assert_eq!(code, 0);
    assert_eq!(report["status"], "planned");
    assert!(!exported.exists());
    let (code, report, _) = run(&[
        "export",
        "--target",
        new.to_str().expect("path"),
        "--out",
        exported.to_str().expect("path"),
        "--confirm",
    ]);
    assert_eq!(code, 0);
    assert_eq!(report["status"], "exported");
    assert!(exported.join("ledger/ledger.json").is_file());
    assert!(exported.join("vector-index.json").is_file());

    let (code, report, _) = run(&[
        "rollback",
        "--target",
        new.to_str().expect("path"),
        "--backup",
        backup.to_str().expect("path"),
    ]);
    assert_eq!(code, 0);
    assert_eq!(report["status"], "rollback_planned");
    assert!(new.exists());

    let (code, report, _) = run(&[
        "rollback",
        "--target",
        new.to_str().expect("path"),
        "--backup",
        backup.to_str().expect("path"),
        "--confirm",
    ]);
    assert_eq!(code, 0);
    assert_eq!(report["status"], "rolled_back");
    assert!(!new.exists());
}

#[test]
fn cli_input_override_and_coded_errors() {
    let temp = TempDir::new("errors");
    let old = temp.path.join("old");
    write_old(&old, 12);
    // Move ledger to a non-canonical path and select via --input.
    fs::create_dir_all(old.join("custom")).expect("custom dir");
    fs::rename(old.join("ledger/ledger.json"), old.join("custom/data.json")).expect("move");
    let new = temp.path.join("new");
    let ledger_arg = format!("ledger={}", old.join("custom/data.json").display());
    let (code, report, _) = run(&[
        "migrate",
        "--source",
        old.to_str().expect("path"),
        "--target",
        new.to_str().expect("path"),
        "--input",
        &ledger_arg,
        "--confirm",
    ]);
    assert_eq!(code, 0);
    assert_eq!(report["status"], "migrated");

    // Unsupported version yields coded error on stderr with exit 1, no target.
    let old_bad = temp.path.join("old-bad");
    let new_bad = temp.path.join("new-bad");
    write_old(&old_bad, 8);
    let (code, report, stderr) = run(&[
        "migrate",
        "--source",
        old_bad.to_str().expect("path"),
        "--target",
        new_bad.to_str().expect("path"),
        "--confirm",
    ]);
    assert_eq!(code, 1);
    assert!(report.get("raw").is_none(), "stdout must stay empty on error");
    let error: Value = serde_json::from_str(&stderr).expect("stderr json");
    assert_eq!(error["error"]["code"], "MIGRATION_VERSION_UNSUPPORTED");
    assert!(!new_bad.exists());

    // Partial target recognized by status; verify returns error exit 1.
    let partial = temp.path.join("partial");
    let backup = temp.path.join("backup");
    let old_ok = temp.path.join("old-ok");
    write_old(&old_ok, 12);
    let (code, _, _) = run(&[
        "migrate",
        "--source",
        old_ok.to_str().expect("path"),
        "--target",
        partial.to_str().expect("path"),
        "--backup",
        backup.to_str().expect("path"),
        "--confirm",
    ]);
    assert_eq!(code, 0);
    fs::remove_file(partial.join("migration-manifest.json")).expect("remove manifest");
    let (code, report, _) = run(&["status", "--target", partial.to_str().expect("path")]);
    assert_eq!(code, 0);
    assert_eq!(report["state"], "partial");
    let (code, _, stderr) = run(&["verify", "--target", partial.to_str().expect("path")]);
    assert_eq!(code, 1);
    let error: Value = serde_json::from_str(&stderr).expect("stderr json");
    assert_eq!(error["error"]["code"], "MIGRATION_PARTIAL_STATE");

    // Corrupt manifest: status reports state=invalid with detail, exit 0.
    let corrupt = temp.path.join("corrupt-manifest");
    let backup_corrupt = temp.path.join("backup-corrupt");
    let (code, _, _) = run(&[
        "migrate",
        "--source",
        old_ok.to_str().expect("path"),
        "--target",
        corrupt.to_str().expect("path"),
        "--backup",
        backup_corrupt.to_str().expect("path"),
        "--confirm",
    ]);
    assert_eq!(code, 0);
    fs::write(corrupt.join("migration-manifest.json"), b"{broken").expect("corrupt manifest");
    let (code, report, _) = run(&["status", "--target", corrupt.to_str().expect("path")]);
    assert_eq!(code, 0, "status must report invalid instead of failing");
    assert_eq!(report["state"], "invalid");
    assert!(
        report["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("migration-manifest.json")),
        "status keeps error detail: {report}"
    );

    // Tampered manifest hash: confirmed export exits 1 with MIGRATION_VERIFY_FAILED and no output.
    let tampered = temp.path.join("tampered");
    let backup_tampered = temp.path.join("backup-tampered");
    let (code, _, _) = run(&[
        "migrate",
        "--source",
        old_ok.to_str().expect("path"),
        "--target",
        tampered.to_str().expect("path"),
        "--backup",
        backup_tampered.to_str().expect("path"),
        "--confirm",
    ]);
    assert_eq!(code, 0);
    let mut manifest = serde_json::from_str::<Value>(
        &fs::read_to_string(tampered.join("migration-manifest.json")).expect("manifest"),
    )
    .expect("manifest json");
    manifest["tableHashes"]["roots"] = json!("sha256:0000000000000000000000000000000000000000000000000000000000000000");
    fs::write(
        tampered.join("migration-manifest.json"),
        serde_json::to_string_pretty(&manifest).expect("json"),
    )
    .expect("write manifest");
    let export_out = temp.path.join("export-refused");
    fs::create_dir_all(&export_out).expect("pre-create export dir");
    let (code, _, stderr) = run(&[
        "export",
        "--target",
        tampered.to_str().expect("path"),
        "--out",
        export_out.to_str().expect("path"),
        "--confirm",
    ]);
    assert_eq!(code, 1);
    let error: Value = serde_json::from_str(&stderr).expect("stderr json");
    assert_eq!(error["error"]["code"], "MIGRATION_VERIFY_FAILED");
    assert_eq!(
        fs::read_dir(&export_out).expect("read export dir").count(),
        0,
        "refused export must leave output empty"
    );

    // Help output.
    let (code, _, _) = run(&["--help"]);
    assert_eq!(code, 0);
}
