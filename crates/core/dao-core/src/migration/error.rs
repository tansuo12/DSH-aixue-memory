// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! Stable error codes of the one-shot legacy migration tool (T-I13).
//!
//! These codes are deliberately independent from business `MEMORY_*`,
//! `MEMORY_COLD_*` and configuration `CONFIG_*` codes: migration failures
//! describe the migration run itself, never memory semantics. All codes are
//! new capabilities (non-baseline) and are proposed for registration in
//! `contract-baseline.md` §6.6; see `docs/rust-rewrite/migration.md`.

use std::fmt;

/// Stable migration error code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MigrationErrorCode {
    /// CLI arguments or source/target layout selection are invalid/ambiguous.
    InputInvalid,
    /// Legacy source could not be parsed (JSON/SQLite read or syntax failure).
    SourceCorrupt,
    /// Legacy format/domain/auxiliary version is outside the supported set.
    VersionUnsupported,
    /// Legacy source is structurally valid but violates the v12 contract,
    /// governance rules, key derivation or reference integrity.
    SourceInvalid,
    /// Two legacy sources carry the same identity with different content, or
    /// the target already holds a different/complete migration.
    Conflict,
    /// New ledger/cold capacity bounds would be exceeded by the migration.
    CapacityExceeded,
    /// Target path exists and is not an empty directory/matching migration.
    TargetNotEmpty,
    /// Target contains recognizable migration artifacts but no complete
    /// manifest (half-migrated state).
    PartialState,
    /// Backup path already exists (fresh migration never overwrites backups).
    BackupConflict,
    /// Creating or verifying the pre-migration backup failed.
    BackupFailed,
    /// Filesystem or SQLite operation failed while reading/writing.
    IoError,
    /// Target is missing or is not a valid complete migration store.
    TargetInvalid,
    /// Verification found count/hash/sample mismatches or a changed source.
    VerifyFailed,
    /// Rollback precondition failed (missing backup, mismatching target, or
    /// unrecognized files in target).
    RollbackUnavailable,
    /// Reverse export precondition or write failed.
    ExportFailed,
}

impl MigrationErrorCode {
    /// Stable wire string for diagnostics and structured error envelopes.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InputInvalid => "MIGRATION_INPUT_INVALID",
            Self::SourceCorrupt => "MIGRATION_SOURCE_CORRUPT",
            Self::VersionUnsupported => "MIGRATION_VERSION_UNSUPPORTED",
            Self::SourceInvalid => "MIGRATION_SOURCE_INVALID",
            Self::Conflict => "MIGRATION_CONFLICT",
            Self::CapacityExceeded => "MIGRATION_CAPACITY_EXCEEDED",
            Self::TargetNotEmpty => "MIGRATION_TARGET_NOT_EMPTY",
            Self::PartialState => "MIGRATION_PARTIAL_STATE",
            Self::BackupConflict => "MIGRATION_BACKUP_CONFLICT",
            Self::BackupFailed => "MIGRATION_BACKUP_FAILED",
            Self::IoError => "MIGRATION_IO_ERROR",
            Self::TargetInvalid => "MIGRATION_TARGET_INVALID",
            Self::VerifyFailed => "MIGRATION_VERIFY_FAILED",
            Self::RollbackUnavailable => "MIGRATION_ROLLBACK_UNAVAILABLE",
            Self::ExportFailed => "MIGRATION_EXPORT_FAILED",
        }
    }

    /// Every migration code, in declaration order.
    pub const ALL: &'static [Self] = &[
        Self::InputInvalid,
        Self::SourceCorrupt,
        Self::VersionUnsupported,
        Self::SourceInvalid,
        Self::Conflict,
        Self::CapacityExceeded,
        Self::TargetNotEmpty,
        Self::PartialState,
        Self::BackupConflict,
        Self::BackupFailed,
        Self::IoError,
        Self::TargetInvalid,
        Self::VerifyFailed,
        Self::RollbackUnavailable,
        Self::ExportFailed,
    ];
}

impl fmt::Display for MigrationErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Structured migration error; branch on `code`, `detail` is diagnostic only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationError {
    code: MigrationErrorCode,
    detail: String,
}

impl MigrationError {
    /// Construct a coded migration error.
    pub fn new(code: MigrationErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    /// Stable error code.
    pub const fn code(&self) -> MigrationErrorCode {
        self.code
    }

    /// Stable error code wire string.
    pub const fn code_str(&self) -> &'static str {
        self.code.as_str()
    }

    /// Diagnostic detail; never use it for branching.
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

impl fmt::Display for MigrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for MigrationError {}

/// Result alias used throughout the migration module.
pub type MigrationResult<T> = Result<T, MigrationError>;
