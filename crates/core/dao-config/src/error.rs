// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 配置错误模型：稳定错误码、字段路径定位与可组合的多问题聚合。
//!
//! 错误消息只描述期望形态与字段路径，不回显原始配置值（尤其是凭据）。

use std::fmt;

/// 稳定错误码。对应文档 `docs/rust-rewrite/config-extensions.md` §4。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigErrorCode {
    ConfigParseError,
    ConfigRootType,
    ConfigVersionInvalid,
    ConfigVersionUnsupported,
    ConfigMigrationFailed,
    ConfigFieldUnknown,
    ConfigFieldType,
    ConfigFieldRequired,
    ConfigFieldRange,
    ConfigFieldStep,
    ConfigFieldEnum,
    ConfigPluginUnknown,
    ConfigSecretReferenceInvalid,
    ConfigOverridePreserveMissing,
    ConfigInvariantViolation,
    PersonaConfigInvalid,
    SkillConfigInvalid,
    SkillLoadFailed,
    ExtensionConfigInvalid,
    ExtensionVersionIncompatible,
    ExtensionAlreadyRegistered,
    ExtensionPointUnknown,
    EmbeddingConfigInvalid,
    EmbeddingCredentialMissing,
}

impl ConfigErrorCode {
    /// 全部稳定错误码（枚举与文档/测试一致性检查使用）。
    pub const ALL: [Self; 24] = [
        Self::ConfigParseError,
        Self::ConfigRootType,
        Self::ConfigVersionInvalid,
        Self::ConfigVersionUnsupported,
        Self::ConfigMigrationFailed,
        Self::ConfigFieldUnknown,
        Self::ConfigFieldType,
        Self::ConfigFieldRequired,
        Self::ConfigFieldRange,
        Self::ConfigFieldStep,
        Self::ConfigFieldEnum,
        Self::ConfigPluginUnknown,
        Self::ConfigSecretReferenceInvalid,
        Self::ConfigOverridePreserveMissing,
        Self::ConfigInvariantViolation,
        Self::PersonaConfigInvalid,
        Self::SkillConfigInvalid,
        Self::SkillLoadFailed,
        Self::ExtensionConfigInvalid,
        Self::ExtensionVersionIncompatible,
        Self::ExtensionAlreadyRegistered,
        Self::ExtensionPointUnknown,
        Self::EmbeddingConfigInvalid,
        Self::EmbeddingCredentialMissing,
    ];

    /// 稳定字符串形式（文档、日志与测试断言使用）。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ConfigParseError => "CONFIG_PARSE_ERROR",
            Self::ConfigRootType => "CONFIG_ROOT_TYPE",
            Self::ConfigVersionInvalid => "CONFIG_VERSION_INVALID",
            Self::ConfigVersionUnsupported => "CONFIG_VERSION_UNSUPPORTED",
            Self::ConfigMigrationFailed => "CONFIG_MIGRATION_FAILED",
            Self::ConfigFieldUnknown => "CONFIG_FIELD_UNKNOWN",
            Self::ConfigFieldType => "CONFIG_FIELD_TYPE",
            Self::ConfigFieldRequired => "CONFIG_FIELD_REQUIRED",
            Self::ConfigFieldRange => "CONFIG_FIELD_RANGE",
            Self::ConfigFieldStep => "CONFIG_FIELD_STEP",
            Self::ConfigFieldEnum => "CONFIG_FIELD_ENUM",
            Self::ConfigPluginUnknown => "CONFIG_PLUGIN_UNKNOWN",
            Self::ConfigSecretReferenceInvalid => "CONFIG_SECRET_REFERENCE_INVALID",
            Self::ConfigOverridePreserveMissing => "CONFIG_OVERRIDE_PRESERVE_MISSING",
            Self::ConfigInvariantViolation => "CONFIG_INVARIANT_VIOLATION",
            Self::PersonaConfigInvalid => "PERSONA_CONFIG_INVALID",
            Self::SkillConfigInvalid => "SKILL_CONFIG_INVALID",
            Self::SkillLoadFailed => "SKILL_LOAD_FAILED",
            Self::ExtensionConfigInvalid => "EXTENSION_CONFIG_INVALID",
            Self::ExtensionVersionIncompatible => "EXTENSION_VERSION_INCOMPATIBLE",
            Self::ExtensionAlreadyRegistered => "EXTENSION_ALREADY_REGISTERED",
            Self::ExtensionPointUnknown => "EXTENSION_POINT_UNKNOWN",
            Self::EmbeddingConfigInvalid => "EMBEDDING_CONFIG_INVALID",
            Self::EmbeddingCredentialMissing => "EMBEDDING_CREDENTIAL_MISSING",
        }
    }
}

impl fmt::Display for ConfigErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 单条配置问题：错误码 + 可定位的字段路径 + 不含原始值的说明。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigIssue {
    pub code: ConfigErrorCode,
    pub path: String,
    pub message: String,
}

impl ConfigIssue {
    pub fn new(code: ConfigErrorCode, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code,
            path: path.into(),
            message: message.into(),
        }
    }
}

/// 聚合配置错误。验证阶段尽量收集同一次加载中的多个问题。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub issues: Vec<ConfigIssue>,
}

impl ConfigError {
    pub fn single(code: ConfigErrorCode, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            issues: vec![ConfigIssue::new(code, path, message)],
        }
    }

    pub fn from_issues(mut issues: Vec<ConfigIssue>) -> Self {
        if issues.is_empty() {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                "$",
                "configuration validation failed without a specific issue",
            ));
        }
        Self { issues }
    }

    pub fn push(&mut self, issue: ConfigIssue) {
        self.issues.push(issue);
    }

    pub fn extend(&mut self, other: ConfigError) {
        self.issues.extend(other.issues);
    }

    pub fn has_code(&self, code: ConfigErrorCode) -> bool {
        self.issues.iter().any(|issue| issue.code == code)
    }

    pub fn has_issue_at(&self, code: ConfigErrorCode, path: &str) -> bool {
        self.issues
            .iter()
            .any(|issue| issue.code == code && issue.path == path)
    }

    pub fn paths(&self) -> Vec<&str> {
        self.issues.iter().map(|issue| issue.path.as_str()).collect()
    }

    pub fn into_result(self) -> Result<(), Self> {
        Err(self)
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for issue in &self.issues {
            if !first {
                f.write_str("; ")?;
            }
            first = false;
            write!(f, "{} at {}: {}", issue.code, issue.path, issue.message)?;
        }
        Ok(())
    }
}

impl std::error::Error for ConfigError {}

/// 汇总多个可选问题的辅助收集器。
#[derive(Debug, Default)]
pub struct IssueCollector {
    issues: Vec<ConfigIssue>,
}

impl IssueCollector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, issue: ConfigIssue) {
        self.issues.push(issue);
    }

    pub fn add(
        &mut self,
        code: ConfigErrorCode,
        path: impl Into<String>,
        message: impl Into<String>,
    ) {
        self.issues.push(ConfigIssue::new(code, path, message));
    }

    pub fn extend(&mut self, other: ConfigError) {
        self.issues.extend(other.issues);
    }

    pub fn is_empty(&self) -> bool {
        self.issues.is_empty()
    }

    pub fn finish(self) -> Result<(), ConfigError> {
        if self.issues.is_empty() {
            Ok(())
        } else {
            Err(ConfigError::from_issues(self.issues))
        }
    }
}
