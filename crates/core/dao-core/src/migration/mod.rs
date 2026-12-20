// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! One-shot legacy store migration (`T-I13`).
//!
//! Converts a legacy domain v9–v12 logical ledger dump plus optional cold
//! SQLite index into the new SQLite ledger (`formatVersion = 1`,
//! `domainVersion = 12`) and cold store, preserving auxiliary legacy files
//! byte-for-byte. `migrate` is dry-run by default, requires explicit
//! confirmation to write, backs up the source first, stages atomically,
//! supports idempotent re-runs, verification, rollback and reverse export.

pub mod engine;
pub mod error;
mod keys;
mod ledger_io;
mod legacy;

pub use engine::{
    MigrateOptions, export, inspect_status, migrate, rollback, verify,
    verify_with_input_overrides,
};
pub use error::{MigrationError, MigrationErrorCode, MigrationResult};
pub use legacy::INPUT_CATEGORIES;
