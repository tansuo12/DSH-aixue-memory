// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! `dao-config` — DSH-DAO 配置体系与个性化扩展（T-I16）。
//!
//! - 统一配置文档：严格 JSON、`configVersion` 与 v0→v1 迁移、9 包字段 schema/默认值/边界；
//! - 策略预设、embedding 解析（显式配置 > 环境变量 > provider 默认）与凭据引用脱敏；
//! - persona / 工具预设、skill 声明式配置与失败回退、扩展点契约与可组合注册表；
//! - 程序固化的安全不变量不可被配置旁路；独立形态不做 JS/YAML 求值。
//!
//! 说明文档：`docs/rust-rewrite/config-extensions.md`。
#![forbid(unsafe_code)]

pub mod bundles;
pub mod document;
pub mod embedding;
pub mod error;
pub mod extensions;
pub mod invariants;
pub mod json;
pub mod override_semantics;
pub mod persona;
pub mod plugins;
pub mod redact;
pub mod schema;
pub mod skills;
pub mod strategy;

pub use bundles::{BundleInputs, BundleKind, Platform, bundle_document, dao_preset_value, resolve_bundle};
pub use document::{
    CONFIG_FORMAT_VERSION, LoadedConfig, MemoryScope, MigrationReport, ResolvedConfigDocument,
    ResolvedPluginConfig, load_config_file, load_config_str, load_config_value, migrate_document,
};
pub use embedding::{
    CredentialMap, CredentialResolver, EmbeddingEnv, EmbeddingProvider, EmbeddingTruncate,
    ResolvedEmbeddingConfig, SecretReference, resolve_embedding, validate_embedding_raw,
};
pub use error::{ConfigError, ConfigErrorCode, ConfigIssue};
pub use extensions::{
    CURRENT_EXTENSION_CONTRACT_VERSION, DeclarativeExtension, EXTENSION_POINTS, Extension,
    ExtensionConfig, ExtensionEntry, ExtensionPoint, ExtensionRegistry, extension_point,
    extension_points,
};
pub use json::parse_strict_json;
pub use override_semantics::{
    AGENT_OVERRIDE_PRESERVE_KEYS, MEMORY_OVERRIDE_PRESERVE_KEYS, inspect_whole_line_override,
    replace_plugin_config,
};
pub use persona::{PersonaConfig, PersonaRegistry, ToolPreset};
pub use redact::{REDACTED, SecretString, redact_value, safe_base_url};
pub use skills::{
    SkillCatalog, SkillConfig, SkillDiagnostic, SkillEntry, SkillFallbackMode, SkillLoadOutcome,
    SkillOverride, load_skill_catalog,
};

/// 骨架自检常量：当前 crate 名。
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");
