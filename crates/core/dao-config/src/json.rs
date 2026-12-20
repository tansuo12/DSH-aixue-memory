// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 严格 JSON 解析入口：只接受标准 JSON，不执行 JS/YAML，不读注释与尾逗号。

use serde_json::Value;

use crate::error::{ConfigError, ConfigErrorCode};

/// 解析严格 JSON。解析失败时定位到 `$` 并附行列信息（不回显输入内容）。
pub fn parse_strict_json(input: &str) -> Result<Value, ConfigError> {
    serde_json::from_str::<Value>(input).map_err(|error| {
        ConfigError::single(
            ConfigErrorCode::ConfigParseError,
            "$",
            format!(
                "strict JSON parse failed at line {} column {}",
                error.line(),
                error.column()
            ),
        )
    })
}
