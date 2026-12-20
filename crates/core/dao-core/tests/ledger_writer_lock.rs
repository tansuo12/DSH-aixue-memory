// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
mod common;

use std::fs;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use common::{TempDir, scope, valid_revision};
use dao_core::ledger::{
    Ledger, LedgerErrorCode, LedgerOptions, WRITER_LOCK_FILE,
};
use rusqlite::Connection;

fn write_one(ledger: &mut Ledger, revision_id: &str, memory_id: &str) {
    let revision = valid_revision(revision_id, memory_id, None);
    ledger
        .commit_revision(&scope(), &revision, 1, None)
        .expect("commit");
}

#[test]
fn single_process_second_writer_is_rejected_and_drop_releases_lock() {
    let temp = TempDir::new("lock-same-process");
    let path = temp.ledger_path();
    let mut first = Ledger::open(&path).expect("open first");
    assert!(first.has_writer_lock());
    write_one(&mut first, "rev-first", "mem-first");

    let error = Ledger::open(&path).err().expect("second writer must be rejected");
    assert_eq!(error.code(), LedgerErrorCode::LedgerWriterLocked);
    assert_eq!(error.code().as_str(), "LEDGER_WRITER_LOCKED");
    // The rejected opener did not disturb the active writer.
    let (root, revision) = first.read_memory(&scope(), "mem-first").expect("first still works");
    assert_eq!(root.head_revision_id, "rev-first");
    assert_eq!(revision.revision_id, "rev-first");

    drop(first);
    let mut second = Ledger::open(&path).expect("reopen after drop");
    write_one(&mut second, "rev-second", "mem-second");
    assert!(temp.path.join(WRITER_LOCK_FILE).is_file());
}

#[test]
fn lock_is_directory_scoped_and_in_memory_ledgers_do_not_conflict() {
    let temp = TempDir::new("lock-directory");
    let path = temp.ledger_path();
    let _first = Ledger::open(&path).expect("open first");

    // Same ledger via a different lexical spelling resolves to the same directory.
    let subdir = temp.path.join("nested");
    fs::create_dir_all(&subdir).expect("create nested dir");
    let spelled = subdir.join("..").join("ledger.sqlite");
    let error = Ledger::open(&spelled).err().expect("alternate spelling in same directory rejected");
    assert_eq!(error.code(), LedgerErrorCode::LedgerWriterLocked);

    // A different ledger file in the same ledger directory is also one writer.
    let sibling = temp.path.join("other.sqlite");
    let error = Ledger::open(&sibling).err().expect("sibling ledger in same directory rejected");
    assert_eq!(error.code(), LedgerErrorCode::LedgerWriterLocked);

    // In-memory ledgers are independent and do not take the directory lock.
    let mut memory_a = Ledger::open_in_memory().expect("memory a");
    let mut memory_b = Ledger::open_in_memory().expect("memory b");
    assert!(!memory_a.has_writer_lock());
    assert!(!memory_b.has_writer_lock());
    write_one(&mut memory_a, "rev-mem-a", "mem-a");
    write_one(&mut memory_b, "rev-mem-b", "mem-b");

    drop(_first);
    let _reopened = Ledger::open(&path).expect("reopen after release");
}

#[test]
fn writer_lock_rejection_is_immediate_not_busy_wait() {
    let temp = TempDir::new("lock-immediate");
    let path = temp.ledger_path();
    let options = LedgerOptions {
        busy_timeout_ms: 5_000,
        max_busy_retries: 10,
        retry_backoff_ms: 100,
        ..Default::default()
    };
    let _first = Ledger::open_with_options(&path, options.clone()).expect("open first");
    for _ in 0..3 {
        let started = Instant::now();
        let error = Ledger::open_with_options(&path, options.clone())
            .err()
            .expect("second writer rejected");
        let elapsed = started.elapsed();
        assert_eq!(error.code(), LedgerErrorCode::LedgerWriterLocked);
        assert!(
            elapsed < Duration::from_millis(500),
            "rejection must not wait for busy_timeout, elapsed={elapsed:?}"
        );
    }
}

#[test]
fn failed_open_releases_the_writer_lock() {
    let temp = TempDir::new("lock-failed-open");
    let foreign = temp.ledger_path();
    {
        let conn = Connection::open(&foreign).expect("raw open");
        conn.execute_batch("CREATE TABLE not_a_ledger (id INTEGER PRIMARY KEY);")
            .expect("create foreign table");
    }
    let error = Ledger::open(&foreign).err().expect("foreign database rejected");
    assert_eq!(error.code(), LedgerErrorCode::LedgerFormatVersionUnsupported);
    // The lock acquired before initialize failed must already be released.
    let second_path = temp.path.join("valid.sqlite");
    let mut ledger = Ledger::open(&second_path).expect("valid ledger opens in same dir");
    write_one(&mut ledger, "rev-valid", "mem-valid");
    drop(ledger);
    let reopened = Ledger::open(&second_path).expect("reopen valid ledger");
    assert!(reopened.has_writer_lock());
}

#[test]
fn second_process_writer_is_rejected_and_lock_recovers_after_crash_exit() {
    let temp = TempDir::new("lock-child");
    let path = temp.ledger_path();
    let marker = temp.path.join("child-ready");
    {
        let mut ledger = Ledger::open(&path).expect("initialize ledger");
        write_one(&mut ledger, "rev-existing", "mem-existing");
    }
    let mut child = Command::new(std::env::current_exe().expect("test exe"))
        .arg("--exact")
        .arg("writer_lock_child_helper")
        .arg("--nocapture")
        .env("DAO_LOCK_CHILD_DB", &path)
        .env("DAO_LOCK_CHILD_READY", &marker)
        .spawn()
        .expect("spawn child");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !marker.is_file() {
        assert!(Instant::now() < deadline, "child did not signal readiness");
        thread::sleep(Duration::from_millis(10));
    }
    let error = Ledger::open(&path).err().expect("parent rejected while child holds lock");
    assert_eq!(error.code(), LedgerErrorCode::LedgerWriterLocked);

    let status = child.wait().expect("wait child");
    assert!(status.success(), "child exits cleanly after simulated crash");
    // The OS released the dead process's lock; the lock file may remain.
    assert!(temp.path.join(WRITER_LOCK_FILE).is_file());
    let mut recovered = Ledger::open(&path).expect("lock recovers after child exit");
    let (root, _) = recovered
        .read_memory(&scope(), "mem-existing")
        .expect("committed data survives");
    assert_eq!(root.head_revision_id, "rev-existing");
    write_one(&mut recovered, "rev-recovered", "mem-recovered");
}

/// Child helper: acquires the ledger writer lock, signals the parent, then
/// exits without running `Ledger` drop to simulate a crashed writer process.
#[test]
fn writer_lock_child_helper() {
    let Some(path) = std::env::var_os("DAO_LOCK_CHILD_DB") else {
        return;
    };
    let ready = std::env::var_os("DAO_LOCK_CHILD_READY").expect("ready marker path");
    let _ledger = Ledger::open(&path).expect("child opens ledger");
    fs::write(ready, b"ready").expect("write ready marker");
    thread::sleep(Duration::from_millis(400));
    std::process::exit(0);
}
