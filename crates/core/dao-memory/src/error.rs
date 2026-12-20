// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 记忆核心错误类型：只使用契约基线 §6.1 已有的 `MEMORY_*` 稳定码。
//!
//! T-I14 不新增稳定错误码（新格式/新能力新增码为 0）；这里声明的每个变体
//! 都对应 `contract-baseline.md` §6.1 的既有码，字符串与基线逐字一致。

use std::fmt;

use dao_core::cold::{ColdError, ColdErrorCode};
use dao_core::ledger::{LedgerError, LedgerErrorCode, ViolationCode};

/// 记忆核心使用的既有稳定错误码（全部来自契约基线 §6.1）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MemoryErrorCode {
    /// `MEMORY_INPUT_INVALID`
    InputInvalid,
    /// `MEMORY_NOT_FOUND`
    NotFound,
    /// `MEMORY_CONFLICT`
    Conflict,
    /// `MEMORY_DISABLED`
    Disabled,
    /// `MEMORY_CONSENT_REQUIRED`（契约基线 §6.1 既有码；T-I15 复用，非新增码）
    ConsentRequired,
    /// `MEMORY_CAPACITY_EXCEEDED`
    CapacityExceeded,
    /// `MEMORY_QUEUE_FULL`
    QueueFull,
    /// `MEMORY_EXPANSION_LIMIT`
    ExpansionLimit,
    /// `MEMORY_EXPANSION_INVALID`
    ExpansionInvalid,
    /// `MEMORY_NODE_UNGROUNDED`
    NodeUngrounded,
    /// `MEMORY_EVIDENCE_UNAVAILABLE`
    EvidenceUnavailable,
    /// `MEMORY_TRACE_UNAVAILABLE`
    TraceUnavailable,
    /// `MEMORY_COLD_SEARCH_DISABLED`
    ColdSearchDisabled,
    /// `MEMORY_COLD_SEARCH_FAILED`
    ColdSearchFailed,
    /// `MEMORY_CAPABILITY_DENIED`（契约基线 §6.1 既有码；T-I24 能力守卫复用）
    CapabilityDenied,
    /// `MEMORY_SCOPE_DENIED`
    ScopeDenied,
    /// `MEMORY_STORE_QUARANTINED`
    StoreQuarantined,
    /// `MEMORY_ERROR`
    Error,
}

impl MemoryErrorCode {
    /// 契约基线 §6.1 的稳定字符串。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InputInvalid => "MEMORY_INPUT_INVALID",
            Self::NotFound => "MEMORY_NOT_FOUND",
            Self::Conflict => "MEMORY_CONFLICT",
            Self::Disabled => "MEMORY_DISABLED",
            Self::ConsentRequired => "MEMORY_CONSENT_REQUIRED",
            Self::CapacityExceeded => "MEMORY_CAPACITY_EXCEEDED",
            Self::QueueFull => "MEMORY_QUEUE_FULL",
            Self::ExpansionLimit => "MEMORY_EXPANSION_LIMIT",
            Self::ExpansionInvalid => "MEMORY_EXPANSION_INVALID",
            Self::NodeUngrounded => "MEMORY_NODE_UNGROUNDED",
            Self::EvidenceUnavailable => "MEMORY_EVIDENCE_UNAVAILABLE",
            Self::TraceUnavailable => "MEMORY_TRACE_UNAVAILABLE",
            Self::ColdSearchDisabled => "MEMORY_COLD_SEARCH_DISABLED",
            Self::ColdSearchFailed => "MEMORY_COLD_SEARCH_FAILED",
            Self::CapabilityDenied => "MEMORY_CAPABILITY_DENIED",
            Self::ScopeDenied => "MEMORY_SCOPE_DENIED",
            Self::StoreQuarantined => "MEMORY_STORE_QUARANTINED",
            Self::Error => "MEMORY_ERROR",
        }
    }

    /// 是否属于契约基线 §6.1 的 40 个 `MEMORY_*`（本卡全部是）。
    pub const fn is_baseline(self) -> bool {
        true
    }
}

impl fmt::Display for MemoryErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 一条治理拒绝码的轻量表示（保持与账本 `ViolationCode` 字符串一致）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViolationSummary(pub String);

impl ViolationSummary {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 结构化记忆核心错误：调用方按 `code` 分支，`detail` 仅用于诊断。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryError {
    code: MemoryErrorCode,
    violations: Vec<ViolationSummary>,
    detail: String,
}

impl MemoryError {
    pub fn new(code: MemoryErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            violations: Vec::new(),
            detail: detail.into(),
        }
    }

    pub fn with_violations(
        code: MemoryErrorCode,
        violations: Vec<ViolationSummary>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            code,
            violations,
            detail: detail.into(),
        }
    }

    pub fn input_invalid(detail: impl Into<String>) -> Self {
        Self::new(MemoryErrorCode::InputInvalid, detail)
    }

    pub fn not_found(detail: impl Into<String>) -> Self {
        Self::new(MemoryErrorCode::NotFound, detail)
    }

    pub fn conflict(detail: impl Into<String>) -> Self {
        Self::new(MemoryErrorCode::Conflict, detail)
    }

    pub fn disabled(detail: impl Into<String>) -> Self {
        Self::new(MemoryErrorCode::Disabled, detail)
    }

    pub fn consent_required(detail: impl Into<String>) -> Self {
        Self::new(MemoryErrorCode::ConsentRequired, detail)
    }

    pub fn queue_full(detail: impl Into<String>) -> Self {
        Self::new(MemoryErrorCode::QueueFull, detail)
    }

    pub fn capacity_exceeded(detail: impl Into<String>) -> Self {
        Self::new(MemoryErrorCode::CapacityExceeded, detail)
    }

    pub fn expansion_limit(detail: impl Into<String>) -> Self {
        Self::new(MemoryErrorCode::ExpansionLimit, detail)
    }

    pub fn cold_search_disabled(detail: impl Into<String>) -> Self {
        Self::new(MemoryErrorCode::ColdSearchDisabled, detail)
    }

    pub fn cold_search_failed(detail: impl Into<String>) -> Self {
        Self::new(MemoryErrorCode::ColdSearchFailed, detail)
    }

    pub fn capability_denied(detail: impl Into<String>) -> Self {
        Self::new(MemoryErrorCode::CapabilityDenied, detail)
    }

    pub fn store_quarantined(detail: impl Into<String>) -> Self {
        Self::new(MemoryErrorCode::StoreQuarantined, detail)
    }

    pub fn code(&self) -> MemoryErrorCode {
        self.code
    }

    pub fn code_str(&self) -> &'static str {
        self.code.as_str()
    }

    pub fn violations(&self) -> &[ViolationSummary] {
        &self.violations
    }

    pub fn detail(&self) -> &str {
        &self.detail
    }
}

impl fmt::Display for MemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for MemoryError {}

/// Result alias used throughout the memory core.
pub type MemoryResult<T> = Result<T, MemoryError>;

fn map_ledger_code(code: LedgerErrorCode) -> MemoryErrorCode {
    match code {
        LedgerErrorCode::MemoryInputInvalid => MemoryErrorCode::InputInvalid,
        LedgerErrorCode::MemoryNotFound => MemoryErrorCode::NotFound,
        LedgerErrorCode::MemoryConflict => MemoryErrorCode::Conflict,
        LedgerErrorCode::MemoryStoreQuarantined => MemoryErrorCode::StoreQuarantined,
        LedgerErrorCode::MemoryCapacityExceeded => MemoryErrorCode::CapacityExceeded,
        LedgerErrorCode::MemoryQueueFull => MemoryErrorCode::QueueFull,
        LedgerErrorCode::MemoryScopeDenied => MemoryErrorCode::ScopeDenied,
        LedgerErrorCode::MemoryPurgeIncomplete => MemoryErrorCode::Error,
        LedgerErrorCode::LedgerFormatVersionUnsupported
        | LedgerErrorCode::LedgerOutboxTransitionInvalid
        | LedgerErrorCode::LedgerPurgeAlreadyCompleted
        | LedgerErrorCode::LedgerErasureRollbackUnavailable
        | LedgerErrorCode::LedgerWriterLocked => MemoryErrorCode::Error,
    }
}

impl From<LedgerError> for MemoryError {
    fn from(error: LedgerError) -> Self {
        let violations = error
            .violations()
            .iter()
            .map(|code: &ViolationCode| ViolationSummary(code.as_str().to_owned()))
            .collect();
        Self {
            code: map_ledger_code(error.code()),
            violations,
            detail: error.detail().to_owned(),
        }
    }
}

impl From<ColdError> for MemoryError {
    fn from(error: ColdError) -> Self {
        let code = match error.code() {
            ColdErrorCode::Disabled => MemoryErrorCode::ColdSearchDisabled,
            _ => MemoryErrorCode::ColdSearchFailed,
        };
        Self::new(code, error.detail().to_owned())
    }
}
