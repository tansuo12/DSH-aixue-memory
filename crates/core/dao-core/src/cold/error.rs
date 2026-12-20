// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Stable failure classes of the cold retrieval service.
//!
//! `code` is the contract: every failure surfaced by the cold service carries
//! one of the five `MEMORY_COLD_*` codes from `contract-baseline.md` §6.1
//! (`dao-memory-cold/src/errors.ts`). Diagnostics live only in `detail`.

use std::fmt;

/// Stable cold retrieval error code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColdErrorCode {
    /// `MEMORY_COLD_DISABLED`: `openAt: never` disables the service.
    Disabled,
    /// `MEMORY_COLD_INDEX_STALE`: open/reconcile failed; never an empty result.
    IndexStale,
    /// `MEMORY_COLD_INDEX_CORRUPT`: a persisted record violates its contract.
    IndexCorrupt,
    /// `MEMORY_COLD_CAPACITY_EXCEEDED`: resident document capacity reached.
    CapacityExceeded,
    /// `MEMORY_COLD_QUEUE_FULL`: pending/claimed review queue limit reached.
    QueueFull,
}

impl ColdErrorCode {
    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "MEMORY_COLD_DISABLED",
            Self::IndexStale => "MEMORY_COLD_INDEX_STALE",
            Self::IndexCorrupt => "MEMORY_COLD_INDEX_CORRUPT",
            Self::CapacityExceeded => "MEMORY_COLD_CAPACITY_EXCEEDED",
            Self::QueueFull => "MEMORY_COLD_QUEUE_FULL",
        }
    }

    /// The five `ColdErrorCode` values from `dao-memory-cold/src/errors.ts`.
    pub const ALL: &'static [Self] = &[
        Self::Disabled,
        Self::IndexStale,
        Self::IndexCorrupt,
        Self::CapacityExceeded,
        Self::QueueFull,
    ];
}

impl fmt::Display for ColdErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One cold retrieval failure carrying a stable [`ColdErrorCode`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColdError {
    code: ColdErrorCode,
    detail: String,
}

impl ColdError {
    /// Construct a coded failure.
    pub fn new(code: ColdErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    /// `MEMORY_COLD_DISABLED`.
    pub fn disabled(detail: impl Into<String>) -> Self {
        Self::new(ColdErrorCode::Disabled, detail)
    }

    /// `MEMORY_COLD_INDEX_STALE`.
    pub fn index_stale(detail: impl Into<String>) -> Self {
        Self::new(ColdErrorCode::IndexStale, detail)
    }

    /// `MEMORY_COLD_INDEX_CORRUPT`.
    pub fn index_corrupt(detail: impl Into<String>) -> Self {
        Self::new(ColdErrorCode::IndexCorrupt, detail)
    }

    /// `MEMORY_COLD_CAPACITY_EXCEEDED`.
    pub fn capacity_exceeded(detail: impl Into<String>) -> Self {
        Self::new(ColdErrorCode::CapacityExceeded, detail)
    }

    /// `MEMORY_COLD_QUEUE_FULL`.
    pub fn queue_full(detail: impl Into<String>) -> Self {
        Self::new(ColdErrorCode::QueueFull, detail)
    }

    /// Stable error code.
    pub const fn code(&self) -> ColdErrorCode {
        self.code
    }

    /// Stable wire string.
    pub const fn code_str(&self) -> &'static str {
        self.code.as_str()
    }

    /// Diagnostic detail; never branch on this text.
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

impl fmt::Display for ColdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for ColdError {}

/// Result alias used throughout the cold module.
pub type ColdResult<T> = Result<T, ColdError>;
