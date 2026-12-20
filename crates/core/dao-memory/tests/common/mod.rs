// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use dao_core::ledger::Scope;
use serde_json::Value;

pub struct TempDir {
    pub path: PathBuf,
}

impl TempDir {
    pub fn new(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "dao-memory-t14-{}-{}-{}",
            std::process::id(),
            label,
            sequence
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

pub fn fixture_path(relative: &str) -> PathBuf {
    fixture_root().join(relative)
}

pub fn load_fixture(relative: &str) -> Value {
    let path = fixture_path(relative);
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

pub fn copy_file(source: &Path, destination: &Path) {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::copy(source, destination).expect("copy fixture");
}
