// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Single-writer guard for one ledger directory.
//!
//! A file-backed ledger acquires an exclusive OS file lock on
//! `<ledger-dir>/.dao-ledger.writer.lock` before opening SQLite. A second
//! writer in the same process or another process is refused immediately with
//! `LEDGER_WRITER_LOCKED` instead of queueing behind `busy_timeout`. The OS
//! releases the lock automatically when the process exits or crashes, so no
//! stale lock can deadlock a recovery open; the lock file itself is left in
//! place to avoid unlink races.

use std::collections::HashSet;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use super::error::{LedgerError, LedgerResult};

/// Lock file name created inside the ledger directory.
pub const WRITER_LOCK_FILE: &str = ".dao-ledger.writer.lock";

static ACTIVE_DIRS: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();

fn registry() -> &'static Mutex<HashSet<PathBuf>> {
    ACTIVE_DIRS.get_or_init(|| Mutex::new(HashSet::new()))
}

fn lock_registry() -> std::sync::MutexGuard<'static, HashSet<PathBuf>> {
    registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn canonical_dir(ledger_path: &Path) -> LedgerResult<PathBuf> {
    let raw_parent = ledger_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(raw_parent).map_err(|error| {
        LedgerError::quarantined(format!("create ledger directory: {error}"))
    })?;
    std::fs::canonicalize(raw_parent).or_else(|_| {
        std::env::current_dir()
            .map(|cwd| cwd.join(raw_parent))
            .map_err(|cwd_error| std::io::Error::new(cwd_error.kind(), cwd_error.to_string()))
    })
    .map_err(|error| {
        LedgerError::quarantined(format!(
            "resolve ledger directory '{}': {error}",
            raw_parent.display()
        ))
    })
}

/// Exclusive writer lock guard held by a file-backed `Ledger`.
pub(crate) struct WriterLock {
    key: PathBuf,
    file: Option<File>,
}

impl WriterLock {
    /// Acquire the exclusive directory writer lock or fail with
    /// `LEDGER_WRITER_LOCKED`; never waits for another writer.
    pub(crate) fn acquire(ledger_path: &Path) -> LedgerResult<Self> {
        let dir = canonical_dir(ledger_path)?;
        {
            let active = lock_registry();
            if active.contains(&dir) {
                return Err(LedgerError::writer_locked(format!(
                    "ledger directory '{}' already has an active writer",
                    dir.display()
                )));
            }
        }
        let lock_path = dir.join(WRITER_LOCK_FILE);
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&lock_path)
            .map_err(|error| {
                LedgerError::quarantined(format!(
                    "open ledger writer lock '{}': {error}",
                    lock_path.display()
                ))
            })?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(LedgerError::writer_locked(format!(
                    "ledger directory '{}' is locked by another writer",
                    dir.display()
                )));
            }
            Err(TryLockError::Error(error)) => {
                return Err(LedgerError::quarantined(format!(
                    "acquire ledger writer lock '{}': {error}",
                    lock_path.display()
                )));
            }
        }
        {
            let mut active = lock_registry();
            if !active.insert(dir.clone()) {
                let _ = file.unlock();
                return Err(LedgerError::writer_locked(format!(
                    "ledger directory '{}' already has an active writer",
                    dir.display()
                )));
            }
        }
        Ok(Self {
            key: dir,
            file: Some(file),
        })
    }
}

impl Drop for WriterLock {
    fn drop(&mut self) {
        {
            let mut active = lock_registry();
            active.remove(&self.key);
        }
        if let Some(file) = self.file.take() {
            let _ = file.unlock();
            drop(file);
        }
    }
}
