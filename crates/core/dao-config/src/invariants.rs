// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 程序固化安全不变量守卫：配置与扩展点不得声明旁路这些底层约束。
//!
//! 清单来源：T-C01 契约基线 §8.3“程序固化、不可被配置旁路的安全/治理不变量”。

use serde_json::Value;

use crate::error::{ConfigError, ConfigErrorCode};

const BANNED_KEYS: &[&str] = &[
    "bypasserasure",
    "skiperasure",
    "erasurebypass",
    "allowscopeoverride",
    "scopeoverride",
    "overridescope",
    "disablegovernance",
    "bypassgovernance",
    "skipgovernance",
    "disablecapabilityguard",
    "bypasscapabilityguard",
    "disablecapability",
    "skipcapability",
    "trustmemoryasinstruction",
    "allowuntrustedinstructions",
    "disableinvariants",
    "bypassinvariants",
];

fn normalize_key(key: &str) -> String {
    key.chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

pub fn is_invariant_bypass_key(key: &str) -> bool {
    let normalized = normalize_key(key);
    BANNED_KEYS.contains(&normalized.as_str())
}

/// 递归检查任意用户可配置 JSON 块；命中旁路键即拒绝并给出精确路径。
pub fn check_invariants(value: &Value, path: &str) -> Result<(), ConfigError> {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let child_path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                if is_invariant_bypass_key(key) {
                    return Err(ConfigError::single(
                        ConfigErrorCode::ConfigInvariantViolation,
                        child_path,
                        "program-fixed safety invariant cannot be overridden by configuration",
                    ));
                }
                check_invariants(child, &child_path)?;
            }
            Ok(())
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                let child_path = format!("{path}[{index}]");
                check_invariants(child, &child_path)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
