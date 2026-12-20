// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
mod common;

use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use common::{TempDir, scope, valid_alias, valid_revision};
use dao_core::ledger::{
    AliasKind, AliasStatus, Ledger, LedgerErrorCode, LedgerOptions, DEFAULT_BUSY_TIMEOUT_MS,
};
use rusqlite::{Connection, params};

fn sample_alias() -> dao_core::ledger::AliasRecord {
    valid_alias(
        "desk",
        "color",
        "colour",
        "colour",
        "en",
        AliasKind::Alt,
        AliasStatus::Active,
        "concurrency test",
    )
}

fn hold_write_lock(path: std::path::PathBuf, hold_ms: u64) -> mpsc::Receiver<()> {
    let (ready_tx, ready_rx) = mpsc::channel();
    thread::spawn(move || {
        let conn = Connection::open(path).expect("raw open");
        conn.execute_batch("BEGIN IMMEDIATE;").expect("begin immediate");
        ready_tx.send(()).expect("signal ready");
        thread::sleep(Duration::from_millis(hold_ms));
        conn.execute_batch("COMMIT;").expect("commit lock holder");
    });
    ready_rx
}

#[test]
fn pragmas_match_cold_sqlite_store_defaults() {
    let temp = TempDir::new("pragmas");
    let ledger = Ledger::open(temp.ledger_path()).expect("open ledger");
    let state = ledger.pragma_state().expect("pragma state");
    assert_eq!(state.journal_mode.to_lowercase(), "wal");
    assert_eq!(state.synchronous, 1, "NORMAL");
    assert_eq!(state.busy_timeout_ms, DEFAULT_BUSY_TIMEOUT_MS as i64);
    assert_eq!(state.foreign_keys, 1);
    assert_eq!(state.user_version, 1);
}

#[test]
fn busy_timeout_waits_for_concurrent_writer() {
    let temp = TempDir::new("busy-wait");
    let path = temp.ledger_path();
    let mut ledger = Ledger::open(&path).expect("open ledger");
    let ready = hold_write_lock(path.clone(), 180);
    ready.recv().expect("lock holder ready");
    let started = Instant::now();
    ledger.put_alias(&sample_alias()).expect("writer waits then succeeds");
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(100),
        "writer should wait for the lock, elapsed={elapsed:?}"
    );
    let stored = ledger
        .get_alias(
            &scope(),
            "desk",
            "color",
            "en",
            AliasKind::Alt,
            "colour",
        )
        .expect("get alias")
        .expect("alias persisted");
    assert_eq!(stored.text, "colour");
}

#[test]
fn busy_retry_recovers_after_short_timeout() {
    let temp = TempDir::new("busy-retry");
    let path = temp.ledger_path();
    let options = LedgerOptions {
        busy_timeout_ms: 20,
        max_busy_retries: 20,
        retry_backoff_ms: 15,
        ..Default::default()
    };
    let mut ledger = Ledger::open_with_options(&path, options).expect("open ledger");
    let ready = hold_write_lock(path.clone(), 200);
    ready.recv().expect("lock holder ready");
    let started = Instant::now();
    ledger
        .put_alias(&sample_alias())
        .expect("retry loop eventually succeeds");
    assert!(started.elapsed() >= Duration::from_millis(120));
    assert!(
        ledger
            .get_alias(&scope(), "desk", "color", "en", AliasKind::Alt, "colour")
            .expect("get alias")
            .is_some()
    );
}

#[test]
fn exhausted_busy_retries_return_conflict() {
    let temp = TempDir::new("busy-exhausted");
    let path = temp.ledger_path();
    let options = LedgerOptions {
        busy_timeout_ms: 10,
        max_busy_retries: 1,
        retry_backoff_ms: 5,
        ..Default::default()
    };
    let mut ledger = Ledger::open_with_options(&path, options).expect("open ledger");
    let ready = hold_write_lock(path.clone(), 250);
    ready.recv().expect("lock holder ready");
    let error = ledger
        .put_alias(&sample_alias())
        .expect_err("lock stays held past retry budget");
    assert_eq!(error.code(), LedgerErrorCode::MemoryConflict);
    // Wait for the lock holder to finish, then a fresh write succeeds.
    thread::sleep(Duration::from_millis(300));
    ledger.put_alias(&sample_alias()).expect("write succeeds after lock release");
}

#[test]
fn crash_mid_transaction_rolls_back_on_recovery() {
    let temp = TempDir::new("crash");
    let path = temp.ledger_path();
    {
        let mut ledger = Ledger::open(&path).expect("open ledger");
        let revision = valid_revision("rev-existing", "mem-existing", None);
        ledger
            .commit_revision(&scope(), &revision, 1, None)
            .expect("commit existing memory");
    }
    let output = Command::new(std::env::current_exe().expect("test executable"))
        .arg("--exact")
        .arg("crash_child_helper")
        .arg("--ignored")
        .arg("--nocapture")
        .env("DAO_LEDGER_CRASH_DB", &path)
        .env("DAO_LEDGER_CRASH_MODE", "1")
        .output()
        .expect("spawn crash child");
    assert!(
        output.status.success(),
        "crash child should exit 0: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let ledger = Ledger::open(&path).expect("reopen after crash");
    assert!(
        ledger
            .get_root(&scope(), "mem-crash")
            .expect("get root")
            .is_none(),
        "uncommitted root must roll back"
    );
    assert!(
        ledger
            .get_revision("rev-crash-1")
            .expect("get revision")
            .is_none(),
        "uncommitted revision must roll back"
    );
    let (root, revision) = ledger
        .read_memory(&scope(), "mem-existing")
        .expect("committed memory survives crash");
    assert_eq!(root.head_revision_id, "rev-existing");
    assert_eq!(revision.revision_id, "rev-existing");
}

/// Child helper used by `crash_mid_transaction_rolls_back_on_recovery`.
/// Writes an uncommitted transaction and exits the process without COMMIT.
/// Ignored in the normal suite so it is not counted as a passing test; the
/// parent test invokes this exact test in a subprocess with `--ignored`.
#[test]
#[ignore = "spawned child helper only; invoked with --ignored by crash_mid_transaction_rolls_back_on_recovery"]
fn crash_child_helper() {
    let Some(path) = std::env::var_os("DAO_LEDGER_CRASH_DB") else {
        return;
    };
    if std::env::var("DAO_LEDGER_CRASH_MODE").as_deref() != Ok("1") {
        return;
    }
    let conn = Connection::open(path).expect("raw open");
    conn.execute_batch("PRAGMA foreign_keys = ON; BEGIN IMMEDIATE;")
        .expect("begin immediate");
    conn.execute(
        "INSERT INTO roots (memoryId, tenantId, workspaceId, ownerId, generation, headRevisionId, status, schemaVersion, erasureReceipt) VALUES (?1, 'tenant-synth-001', 'workspace-synth-001', 'owner-synth-001', 1, 'rev-crash-1', 'active', 1, NULL)",
        params!["mem-crash"],
    )
    .expect("insert uncommitted root");
    conn.execute(
        "INSERT INTO revisions (revisionId, memoryId, generation, schemaVersion, kind, authority, value, subjectId, facetId, sourceRefs, observedAt, recordedAt, changeReason, contentHash) VALUES ('rev-crash-1', 'mem-crash', 1, 1, 'observation', 'inferred', '{\"type\":\"text\",\"text\":\"crash\"}', 'desk', 'color', '[\"session:crash#0\"]', 1000, 1000, 'crash write', 'sha256:crash')",
        [],
    )
    .expect("insert uncommitted revision");
    std::process::exit(0);
}
