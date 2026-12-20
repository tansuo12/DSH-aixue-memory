// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Stable error and violation codes for the new-format SQLite ledger.
//!
//! Codes are handwritten enums: callers and tests branch on the enum, never on
//! human-readable error text. `IMPLEMENTED` records the T-I11 base codes;
//! `LIFECYCLE_IMPLEMENTED` records the T-I22 lifecycle extension (two baseline
//! codes plus four new-format ledger codes adjudicated and registered in
//! `contract-baseline.md` §6.6; see the 2026-12-20 adjudication record
//! `docs/dao-rust-adjudication-t-g11-2026-12-20.md` §6.1).

use std::fmt;

/// Stable ledger error code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LedgerErrorCode {
    /// Invalid input record, schema violation, or reference-integrity failure.
    MemoryInputInvalid,
    /// The requested root/revision/record does not exist or is erased/deleted.
    MemoryNotFound,
    /// Duplicate key, optimistic-generation conflict, or lock contention after retries.
    MemoryConflict,
    /// The persisted ledger is corrupt or a root points at a missing head revision.
    MemoryStoreQuarantined,
    /// A resident ledger table reached its configured capacity.
    MemoryCapacityExceeded,
    /// The ingest queue reached its configured capacity.
    MemoryQueueFull,
    /// The SQLite ledger format/domain version is not supported by this build.
    LedgerFormatVersionUnsupported,
    /// Physical purge or its alias cascade failed and was rolled back.
    MemoryPurgeIncomplete,
    /// The requested memory exists outside the host-bound scope.
    MemoryScopeDenied,
    /// Outbox operation transition is not legal for its current state.
    ///
    /// New-format ledger lifecycle code adjudicated and registered in
    /// `contract-baseline.md` §6.6 (2026-12-20 adjudication record §6.1).
    LedgerOutboxTransitionInvalid,
    /// The memory was already physically purged; the operation is irreversible.
    ///
    /// New-format ledger lifecycle code adjudicated and registered in
    /// `contract-baseline.md` §6.6 (2026-12-20 adjudication record §6.1).
    LedgerPurgeAlreadyCompleted,
    /// Erasure mark cannot be rolled back in the current state.
    ///
    /// New-format ledger lifecycle code adjudicated and registered in
    /// `contract-baseline.md` §6.6 (2026-12-20 adjudication record §6.1).
    LedgerErasureRollbackUnavailable,
    /// Another writer already holds the ledger directory lock.
    ///
    /// New-format ledger lifecycle code adjudicated and registered in
    /// `contract-baseline.md` §6.6 (2026-12-20 adjudication record §6.1).
    LedgerWriterLocked,
}

impl LedgerErrorCode {
    /// Stable wire string for diagnostics and structured error envelopes.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MemoryInputInvalid => "MEMORY_INPUT_INVALID",
            Self::MemoryNotFound => "MEMORY_NOT_FOUND",
            Self::MemoryConflict => "MEMORY_CONFLICT",
            Self::MemoryStoreQuarantined => "MEMORY_STORE_QUARANTINED",
            Self::MemoryCapacityExceeded => "MEMORY_CAPACITY_EXCEEDED",
            Self::MemoryQueueFull => "MEMORY_QUEUE_FULL",
            Self::LedgerFormatVersionUnsupported => "LEDGER_FORMAT_VERSION_UNSUPPORTED",
            Self::MemoryPurgeIncomplete => "MEMORY_PURGE_INCOMPLETE",
            Self::MemoryScopeDenied => "MEMORY_SCOPE_DENIED",
            Self::LedgerOutboxTransitionInvalid => "LEDGER_OUTBOX_TRANSITION_INVALID",
            Self::LedgerPurgeAlreadyCompleted => "LEDGER_PURGE_ALREADY_COMPLETED",
            Self::LedgerErasureRollbackUnavailable => "LEDGER_ERASURE_ROLLBACK_UNAVAILABLE",
            Self::LedgerWriterLocked => "LEDGER_WRITER_LOCKED",
        }
    }

    /// Every code implemented in T-I11, in declaration order.
    pub const IMPLEMENTED: &'static [Self] = &[
        Self::MemoryInputInvalid,
        Self::MemoryNotFound,
        Self::MemoryConflict,
        Self::MemoryStoreQuarantined,
        Self::MemoryCapacityExceeded,
        Self::MemoryQueueFull,
        Self::LedgerFormatVersionUnsupported,
    ];

    /// Every code added by the T-I22 lifecycle extension, in declaration order.
    ///
    /// Two baseline codes (`MEMORY_PURGE_INCOMPLETE`, `MEMORY_SCOPE_DENIED`) are
    /// implemented here; four are new-format ledger lifecycle codes adjudicated
    /// and registered in `contract-baseline.md` §6.6 (see
    /// `docs/dao-rust-adjudication-t-g11-2026-12-20.md` §6.1).
    pub const LIFECYCLE_IMPLEMENTED: &'static [Self] = &[
        Self::MemoryPurgeIncomplete,
        Self::MemoryScopeDenied,
        Self::LedgerOutboxTransitionInvalid,
        Self::LedgerPurgeAlreadyCompleted,
        Self::LedgerErasureRollbackUnavailable,
        Self::LedgerWriterLocked,
    ];
}

impl fmt::Display for LedgerErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Stable write-governance violation code (`ViolationCode` in the TS baseline).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ViolationCode {
    /// `MISSING_SOURCE`
    MissingSource,
    /// `MISSING_CHANGE_REASON`
    MissingChangeReason,
    /// `SCORE_INTO_FACT`
    ScoreIntoFact,
    /// `DERIVED_INTO_FACT`
    DerivedIntoFact,
    /// `MISSING_KNOWER`
    MissingKnower,
    /// `MISSING_SCALE`
    MissingScale,
    /// `MISSING_REFERENCE_FRAME`
    MissingReferenceFrame,
    /// `MISSING_SOURCES`
    MissingSources,
    /// `MISSING_DERIVATION`
    MissingDerivation,
    /// `MISSING_COMPARABILITY`
    MissingComparability,
    /// `MISSING_RELATION_REF`
    MissingRelationRef,
    /// `FORBIDDEN_USE`
    ForbiddenUse,
    /// `INVALID_VALUE_TYPE`
    InvalidValueType,
    /// `INVALID_TIME_WINDOW`
    InvalidTimeWindow,
    /// `SUPERSEDES_MISMATCH`
    SupersedesMismatch,
    /// `INVALID_ALIAS_TEXT`
    InvalidAliasText,
    /// `INVALID_LANGUAGE`
    InvalidLanguage,
    /// `INVALID_CHANGE_REASON`
    InvalidChangeReason,
}

impl ViolationCode {
    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingSource => "MISSING_SOURCE",
            Self::MissingChangeReason => "MISSING_CHANGE_REASON",
            Self::ScoreIntoFact => "SCORE_INTO_FACT",
            Self::DerivedIntoFact => "DERIVED_INTO_FACT",
            Self::MissingKnower => "MISSING_KNOWER",
            Self::MissingScale => "MISSING_SCALE",
            Self::MissingReferenceFrame => "MISSING_REFERENCE_FRAME",
            Self::MissingSources => "MISSING_SOURCES",
            Self::MissingDerivation => "MISSING_DERIVATION",
            Self::MissingComparability => "MISSING_COMPARABILITY",
            Self::MissingRelationRef => "MISSING_RELATION_REF",
            Self::ForbiddenUse => "FORBIDDEN_USE",
            Self::InvalidValueType => "INVALID_VALUE_TYPE",
            Self::InvalidTimeWindow => "INVALID_TIME_WINDOW",
            Self::SupersedesMismatch => "SUPERSEDES_MISMATCH",
            Self::InvalidAliasText => "INVALID_ALIAS_TEXT",
            Self::InvalidLanguage => "INVALID_LANGUAGE",
            Self::InvalidChangeReason => "INVALID_CHANGE_REASON",
        }
    }

    /// Write-side codes implemented in T-I11.
    pub const WRITE_SIDE_IMPLEMENTED: &'static [Self] = &[
        Self::MissingSource,
        Self::MissingChangeReason,
        Self::ScoreIntoFact,
        Self::DerivedIntoFact,
        Self::MissingKnower,
        Self::MissingScale,
        Self::MissingReferenceFrame,
        Self::MissingSources,
        Self::MissingDerivation,
        Self::MissingComparability,
        Self::MissingRelationRef,
        Self::ForbiddenUse,
        Self::InvalidValueType,
        Self::InvalidTimeWindow,
        Self::SupersedesMismatch,
        Self::InvalidAliasText,
        Self::InvalidLanguage,
        Self::InvalidChangeReason,
    ];
}

impl fmt::Display for ViolationCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Structured ledger error. Callers branch on `code` (and `violations` for
/// governance refusals); `detail` is diagnostic only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerError {
    code: LedgerErrorCode,
    violations: Vec<ViolationCode>,
    detail: String,
    retryable_busy: bool,
}

impl LedgerError {
    pub(crate) fn new(
        code: LedgerErrorCode,
        violations: Vec<ViolationCode>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            code,
            violations,
            detail: detail.into(),
            retryable_busy: false,
        }
    }

    /// `MEMORY_INPUT_INVALID` without governance violations.
    pub(crate) fn input_invalid(detail: impl Into<String>) -> Self {
        Self::new(LedgerErrorCode::MemoryInputInvalid, Vec::new(), detail)
    }

    /// `MEMORY_INPUT_INVALID` carrying governance violation codes.
    pub(crate) fn input_invalid_violations(
        violations: Vec<ViolationCode>,
        detail: impl Into<String>,
    ) -> Self {
        Self::new(LedgerErrorCode::MemoryInputInvalid, violations, detail)
    }

    /// `MEMORY_NOT_FOUND`.
    pub(crate) fn not_found(detail: impl Into<String>) -> Self {
        Self::new(LedgerErrorCode::MemoryNotFound, Vec::new(), detail)
    }

    /// `MEMORY_CONFLICT`.
    pub(crate) fn conflict(detail: impl Into<String>) -> Self {
        Self::new(LedgerErrorCode::MemoryConflict, Vec::new(), detail)
    }

    /// Transient `SQLITE_BUSY`/`SQLITE_LOCKED`, eligible for transaction retry.
    pub(crate) fn busy(detail: impl Into<String>) -> Self {
        let mut error = Self::new(LedgerErrorCode::MemoryConflict, Vec::new(), detail);
        error.retryable_busy = true;
        error
    }

    /// `MEMORY_STORE_QUARANTINED`.
    pub(crate) fn quarantined(detail: impl Into<String>) -> Self {
        Self::new(LedgerErrorCode::MemoryStoreQuarantined, Vec::new(), detail)
    }

    /// `MEMORY_CAPACITY_EXCEEDED`.
    pub(crate) fn capacity_exceeded(detail: impl Into<String>) -> Self {
        Self::new(LedgerErrorCode::MemoryCapacityExceeded, Vec::new(), detail)
    }

    /// `MEMORY_QUEUE_FULL`.
    pub(crate) fn queue_full(detail: impl Into<String>) -> Self {
        Self::new(LedgerErrorCode::MemoryQueueFull, Vec::new(), detail)
    }

    /// `LEDGER_FORMAT_VERSION_UNSUPPORTED`.
    pub(crate) fn format_version_unsupported(detail: impl Into<String>) -> Self {
        Self::new(
            LedgerErrorCode::LedgerFormatVersionUnsupported,
            Vec::new(),
            detail,
        )
    }

    /// `MEMORY_PURGE_INCOMPLETE`.
    pub(crate) fn purge_incomplete(detail: impl Into<String>) -> Self {
        Self::new(LedgerErrorCode::MemoryPurgeIncomplete, Vec::new(), detail)
    }

    /// `MEMORY_SCOPE_DENIED`.
    pub(crate) fn scope_denied(detail: impl Into<String>) -> Self {
        Self::new(LedgerErrorCode::MemoryScopeDenied, Vec::new(), detail)
    }

    /// `LEDGER_OUTBOX_TRANSITION_INVALID`.
    pub(crate) fn outbox_transition_invalid(detail: impl Into<String>) -> Self {
        Self::new(
            LedgerErrorCode::LedgerOutboxTransitionInvalid,
            Vec::new(),
            detail,
        )
    }

    /// `LEDGER_PURGE_ALREADY_COMPLETED`.
    pub(crate) fn purge_already_completed(detail: impl Into<String>) -> Self {
        Self::new(
            LedgerErrorCode::LedgerPurgeAlreadyCompleted,
            Vec::new(),
            detail,
        )
    }

    /// `LEDGER_ERASURE_ROLLBACK_UNAVAILABLE`.
    pub(crate) fn erasure_rollback_unavailable(detail: impl Into<String>) -> Self {
        Self::new(
            LedgerErrorCode::LedgerErasureRollbackUnavailable,
            Vec::new(),
            detail,
        )
    }

    /// `LEDGER_WRITER_LOCKED`.
    pub(crate) fn writer_locked(detail: impl Into<String>) -> Self {
        Self::new(LedgerErrorCode::LedgerWriterLocked, Vec::new(), detail)
    }

    /// Stable error code.
    pub const fn code(&self) -> LedgerErrorCode {
        self.code
    }

    /// Governance violations, in reporting order; empty for non-governance errors.
    pub fn violations(&self) -> &[ViolationCode] {
        &self.violations
    }

    /// Diagnostic detail; never use this for branching.
    pub fn detail(&self) -> &str {
        &self.detail
    }

    pub(crate) fn is_retryable_busy(&self) -> bool {
        self.retryable_busy
    }
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for LedgerError {}

/// Result alias used throughout the ledger module.
pub type LedgerResult<T> = Result<T, LedgerError>;
