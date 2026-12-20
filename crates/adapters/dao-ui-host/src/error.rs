// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! UI 宿主错误码：4 个 UI 本地拒绝码落为类型，其余透传既有 `MEMORY_*` / `EMBEDDING_*` 稳定码。

use std::fmt;

use dao_memory::error::{MemoryError, MemoryErrorCode};
use dao_memory::embedding::{EmbeddingError, EmbeddingErrorCode};

/// 4 个 UI 本地错误码（T-C01 §6.1 公开词汇，T-C02 §10）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiLocalErrorCode {
    /// `MEMORY_SCOPE_UNBOUND`：26 个需 scope 方法未绑定 scope。
    ScopeUnbound,
    /// `MEMORY_PANEL_UNAVAILABLE`：未声明异常/传输失败兜底。
    PanelUnavailable,
    /// `MEMORY_TELEMETRY_DISABLED`：未接线唤醒计数器。
    TelemetryDisabled,
    /// `MEMORY_VECTOR_INDEX_UNAVAILABLE`：部署向量索引句柄缺失。
    VectorIndexUnavailable,
}

impl UiLocalErrorCode {
    /// 契约稳定字符串。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ScopeUnbound => "MEMORY_SCOPE_UNBOUND",
            Self::PanelUnavailable => "MEMORY_PANEL_UNAVAILABLE",
            Self::TelemetryDisabled => "MEMORY_TELEMETRY_DISABLED",
            Self::VectorIndexUnavailable => "MEMORY_VECTOR_INDEX_UNAVAILABLE",
        }
    }

    /// 4 个 UI 本地错误码全集。
    pub const ALL: [Self; 4] = [
        Self::ScopeUnbound,
        Self::PanelUnavailable,
        Self::TelemetryDisabled,
        Self::VectorIndexUnavailable,
    ];
}

impl fmt::Display for UiLocalErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// UI 宿主使用的错误码：本地码、既有记忆码、既有 embedding 码与既有词汇表透传码。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiErrorCode {
    /// 4 个 UI 本地码之一。
    Local(UiLocalErrorCode),
    /// 既有 `MEMORY_*` 码。
    Memory(MemoryErrorCode),
    /// 既有 `EMBEDDING_*` 码。
    Embedding(EmbeddingErrorCode),
    /// 既有契约词汇中的其他码（不新增稳定码）。
    Raw(&'static str),
}

impl UiErrorCode {
    /// 契约稳定字符串。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Local(code) => code.as_str(),
            Self::Memory(code) => code.as_str(),
            Self::Embedding(code) => code.as_str(),
            Self::Raw(code) => code,
        }
    }
}

impl fmt::Display for UiErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 结构化 UI 宿主错误；`code` 是对外契约，`detail` 仅诊断。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiError {
    code: UiErrorCode,
    violations: Vec<String>,
    detail: String,
}

impl UiError {
    pub fn new(code: UiErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            violations: Vec::new(),
            detail: detail.into(),
        }
    }

    pub fn with_violations(
        code: UiErrorCode,
        violations: Vec<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            code,
            violations,
            detail: detail.into(),
        }
    }

    pub fn local(code: UiLocalErrorCode, detail: impl Into<String>) -> Self {
        Self::new(UiErrorCode::Local(code), detail)
    }

    pub fn scope_unbound() -> Self {
        Self::local(UiLocalErrorCode::ScopeUnbound, "memory scope is not bound")
    }

    pub fn panel_unavailable(detail: impl Into<String>) -> Self {
        Self::local(UiLocalErrorCode::PanelUnavailable, detail)
    }

    pub fn input_invalid(detail: impl Into<String>) -> Self {
        Self::new(UiErrorCode::Memory(MemoryErrorCode::InputInvalid), detail)
    }

    pub fn not_found(detail: impl Into<String>) -> Self {
        Self::new(UiErrorCode::Memory(MemoryErrorCode::NotFound), detail)
    }

    pub fn conflict(detail: impl Into<String>) -> Self {
        Self::new(UiErrorCode::Memory(MemoryErrorCode::Conflict), detail)
    }

    pub fn disabled(detail: impl Into<String>) -> Self {
        Self::new(UiErrorCode::Memory(MemoryErrorCode::Disabled), detail)
    }

    pub fn code(&self) -> UiErrorCode {
        self.code
    }

    pub fn code_str(&self) -> &'static str {
        self.code.as_str()
    }

    pub fn violations(&self) -> &[String] {
        &self.violations
    }

    pub fn detail(&self) -> &str {
        &self.detail
    }
}

impl fmt::Display for UiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for UiError {}

impl From<MemoryError> for UiError {
    fn from(error: MemoryError) -> Self {
        let violations = error
            .violations()
            .iter()
            .map(|violation| violation.as_str().to_owned())
            .collect();
        Self::with_violations(
            UiErrorCode::Memory(error.code()),
            violations,
            error.detail().to_owned(),
        )
    }
}

impl From<EmbeddingError> for UiError {
    fn from(error: EmbeddingError) -> Self {
        Self::new(
            UiErrorCode::Embedding(error.code()),
            error.message().to_owned(),
        )
    }
}

/// UI 管理面结果别名。
pub type UiResult<T> = Result<T, UiError>;
