// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! DSH profile patch 的整行替换覆写语义（不是深合并）与必保字段检查。
//!
//! 交接包 README 明确：对 `dao-memory` 的覆写会整行替换原配置，覆写者必须显式保留
//! 关键字段，否则 bundle 默认值不会到达。本模块把该注意项变成可执行检查。

use serde_json::Value;

use crate::bundles::BundleKind;
use crate::document::canonical_plugin_id;
use crate::error::{ConfigError, ConfigErrorCode, ConfigIssue};

/// 全形态（`dao-agent-bundle`）整行覆写时必须保留的字段。
pub const AGENT_OVERRIDE_PRESERVE_KEYS: &[&str] = &[
    "p2StatePath",
    "forgettingProposalPath",
    "workingMemoryPath",
    "capabilityMode",
    "capabilityDefaultActions",
    "metabolismIntervalMs",
];

/// 记忆插件形态（`dao-bundle`）整行覆写时必须保留的字段。
pub const MEMORY_OVERRIDE_PRESERVE_KEYS: &[&str] =
    &["p2StatePath", "workingMemoryPath", "metabolismIntervalMs"];

/// 整行替换（shallow replace）某个插件的配置块；不会继承旧配置的任何键。
pub fn replace_plugin_config(
    document: &mut Value,
    plugin: &str,
    replacement: Value,
) -> Result<(), ConfigError> {
    let Some(root) = document.as_object_mut() else {
        return Err(ConfigError::single(
            ConfigErrorCode::ConfigRootType,
            "$",
            "configuration root must be a JSON object",
        ));
    };
    let Some(plugins) = root.get_mut("plugins").and_then(Value::as_object_mut) else {
        return Err(ConfigError::single(
            ConfigErrorCode::ConfigFieldType,
            "plugins",
            "expected a JSON object keyed by plugin id",
        ));
    };
    if !replacement.is_object() {
        return Err(ConfigError::single(
            ConfigErrorCode::ConfigFieldType,
            format!("plugins.{}", canonical_plugin_id(plugin)),
            "plugin replacement must be a JSON object",
        ));
    }
    let canonical = canonical_plugin_id(plugin);
    plugins.retain(|key, _| canonical_plugin_id(key) != canonical);
    plugins.insert(canonical.to_string(), replacement);
    Ok(())
}

/// 检查整行覆写后的 `dao-memory` 配置是否保留了 bundle 关键字段。
pub fn inspect_whole_line_override(
    kind: BundleKind,
    replacement: &Value,
) -> Result<(), ConfigError> {
    let Some(object) = replacement.as_object() else {
        return Err(ConfigError::single(
            ConfigErrorCode::ConfigFieldType,
            "plugins.dao-memory",
            "plugin replacement must be a JSON object",
        ));
    };
    let required = match kind {
        BundleKind::Agent => AGENT_OVERRIDE_PRESERVE_KEYS,
        BundleKind::Memory => MEMORY_OVERRIDE_PRESERVE_KEYS,
    };
    let mut issues = Vec::new();
    for key in required {
        if !object.contains_key(*key) {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigOverridePreserveMissing,
                format!("plugins.dao-memory.{key}"),
                format!(
                    "whole-line replacement must preserve {key} for {}",
                    kind.as_str()
                ),
            ));
        }
    }
    if issues.is_empty() {
        Ok(())
    } else {
        Err(ConfigError::from_issues(issues))
    }
}
