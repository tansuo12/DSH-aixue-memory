#![allow(dead_code)]
// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use dao_core::ledger::{
    AliasKind, AliasRecord, AliasStatus, ErasureRule, FacetSchemaRecord, IngestRecord, LedgerBatch,
    LedgerResult, RevisionRecord, RootRecord, Scope,
};
use serde_json::{Value, json};

pub struct TempDir {
    pub path: PathBuf,
}

impl TempDir {
    pub fn new(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "dao-core-t11-{}-{}-{}",
            std::process::id(),
            label,
            sequence
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    pub fn ledger_path(&self) -> PathBuf {
        self.path.join("ledger.sqlite")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

const SYNTHETIC_GENERATOR: &str = "fixtures/rust-rewrite-synthetic/generate.py";
const SYNTHETIC_SENTINEL: &str = "ledger/ledger-v12-natural.json";
const SYNTHETIC_MARKER: &str = ".synthetic-fixtures.json";

fn repo_root() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .ancestors()
        .nth(3)
        .expect("crate must live three levels below repository root")
        .to_path_buf()
}

fn fixtures_ready(dir: &Path) -> bool {
    dir.join(SYNTHETIC_SENTINEL).is_file() && dir.join(SYNTHETIC_MARKER).is_file()
}

fn run_generator(script: &Path, out: &Path) -> std::process::Output {
    let mut last_error = String::new();
    for python in ["python3", "python"] {
        match Command::new(python)
            .arg(script)
            .arg("--out")
            .arg(out)
            .output()
        {
            Ok(output) => return output,
            Err(error) => last_error = format!("{python}: {error}"),
        }
    }
    panic!(
        "failed to launch Python for synthetic fixture generation ({}): {last_error}",
        script.display()
    );
}

fn generate_fixtures() -> PathBuf {
    let script = repo_root().join(SYNTHETIC_GENERATOR);
    assert!(
        script.is_file(),
        "synthetic fixture generator missing: {}",
        script.display()
    );
    let cache_parent = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("dao-synthetic-fixtures");
    let final_dir = cache_parent.join("synthetic");
    if fixtures_ready(&final_dir) {
        return final_dir;
    }
    fs::create_dir_all(&cache_parent).expect("create synthetic fixture cache directory");
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let staging_root = cache_parent.join(format!(
        "stage-{}-{}-{}",
        std::process::id(),
        stamp,
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let staging_out = staging_root.join("synthetic");
    let output = run_generator(&script, &staging_out);
    assert!(
        output.status.success(),
        "synthetic fixture generation failed (status {:?})\nstdout:\n{}\nstderr:\n{}\nscript: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
        script.display()
    );
    assert!(
        fixtures_ready(&staging_out),
        "generator produced an incomplete fixture tree at {}",
        staging_out.display()
    );
    match fs::rename(&staging_out, &final_dir) {
        Ok(()) => {}
        Err(error) => {
            if !fixtures_ready(&final_dir) {
                panic!(
                    "failed to install generated fixtures at {}: {error}",
                    final_dir.display()
                );
            }
        }
    }
    let _ = fs::remove_dir_all(&staging_root);
    assert!(
        fixtures_ready(&final_dir),
        "generated fixture tree is incomplete: {}",
        final_dir.display()
    );
    final_dir
}

/// Locate (or deterministically generate under `target/tmp/`) the T-B02 synthetic fixtures.
///
/// No environment variable or external checkout is required: the generator script in
/// `fixtures/rust-rewrite-synthetic/generate.py` is used to build the fixtures on demand.
pub fn fixture_root() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let checked_in = repo_root().join("fixtures/rust-rewrite-synthetic/synthetic");
        if fixtures_ready(&checked_in) {
            return checked_in;
        }
        generate_fixtures()
    })
    .clone()
}

pub fn load_fixture(relative: &str) -> Value {
    let path = fixture_root().join(relative);
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read fixture {}: {error}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("parse fixture {}: {error}", path.display()))
}

pub fn scope() -> Scope {
    Scope {
        tenant_id: "tenant-synth-001".to_owned(),
        workspace_id: "workspace-synth-001".to_owned(),
        owner_id: "owner-synth-001".to_owned(),
    }
}

/// Parse one `logical-tables-v1` table dump into a validated batch.
pub fn parse_fixture_tables(tables: &Value) -> LedgerResult<LedgerBatch> {
    let object = tables.as_object().expect("tables must be an object");
    let mut batch = LedgerBatch::default();
    if let Some(records) = object.get("roots").and_then(Value::as_object) {
        for record in records.values() {
            batch.roots.push(RootRecord::from_json(record)?);
        }
    }
    if let Some(records) = object.get("revisions").and_then(Value::as_object) {
        for record in records.values() {
            batch.revisions.push(RevisionRecord::from_json(record)?);
        }
    }
    if let Some(records) = object.get("ingest").and_then(Value::as_object) {
        for record in records.values() {
            batch.ingest.push(IngestRecord::from_json(record)?);
        }
    }
    if let Some(records) = object.get("erasure_rules").and_then(Value::as_object) {
        for record in records.values() {
            batch.erasure_rules.push(ErasureRule::from_json(record)?);
        }
    }
    if let Some(records) = object.get("facet_schemas").and_then(Value::as_object) {
        for record in records.values() {
            batch.facet_schemas.push(FacetSchemaRecord::from_json(record)?);
        }
    }
    if let Some(records) = object.get("aliases").and_then(Value::as_object) {
        for record in records.values() {
            batch.aliases.push(AliasRecord::from_json(record)?);
        }
    }
    Ok(batch)
}

pub fn revision_json(revision_id: &str, memory_id: &str, supersedes: Option<&str>) -> Value {
    let mut value = json!({
        "revisionId": revision_id,
        "memoryId": memory_id,
        "generation": 1,
        "schemaVersion": 1,
        "kind": "observation",
        "authority": "inferred",
        "value": { "type": "text", "text": "synthetic test body" },
        "subjectId": "desk",
        "facetId": "color",
        "sourceRefs": ["session:test#0"],
        "observedAt": 1_000,
        "recordedAt": 1_000,
        "changeReason": "synthetic test write",
        "contentHash": "sha256:test"
    });
    if let Some(supersedes) = supersedes {
        value
            .as_object_mut()
            .expect("object")
            .insert("supersedesRevisionId".to_owned(), Value::String(supersedes.to_owned()));
    }
    value
}

pub fn valid_revision(revision_id: &str, memory_id: &str, supersedes: Option<&str>) -> RevisionRecord {
    RevisionRecord::from_json(&revision_json(revision_id, memory_id, supersedes)).expect("valid revision")
}

pub fn valid_root(memory_id: &str, head_revision_id: &str) -> RootRecord {
    RootRecord::from_json(&json!({
        "memoryId": memory_id,
        "tenantId": "tenant-synth-001",
        "workspaceId": "workspace-synth-001",
        "ownerId": "owner-synth-001",
        "generation": 1,
        "headRevisionId": head_revision_id,
        "status": "active",
        "schemaVersion": 1
    }))
    .expect("valid root")
}

#[allow(clippy::too_many_arguments)]
pub fn valid_alias(
    subject_key: &str,
    facet_key: &str,
    text: &str,
    normalized: &str,
    lang: &str,
    kind: AliasKind,
    status: AliasStatus,
    change_reason: &str,
) -> AliasRecord {
    AliasRecord::from_json(&json!({
        "tenantId": "tenant-synth-001",
        "workspaceId": "workspace-synth-001",
        "ownerId": "owner-synth-001",
        "subjectKey": subject_key,
        "facetKey": facet_key,
        "text": text,
        "lang": lang,
        "kind": kind.as_str(),
        "normalized": normalized,
        "sourceRef": "session:test#0",
        "changeReason": change_reason,
        "status": status.as_str(),
        "createdAt": 1_000
    }))
    .expect("valid alias")
}
