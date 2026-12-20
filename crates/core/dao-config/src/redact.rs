// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 凭据与脱敏：密钥包装类型、递归脱敏、安全 baseUrl 展示。
//!
//! 凭据值只能通过显式引用（`env:<VAR>` / `credential:<name>` 或 `apiKeyEnv`）解析；
//! 内联字面量在 schema 校验阶段即被拒绝，日志与导出走脱敏路径。

use std::fmt;

use serde_json::{Map, Value};

/// 已解析的凭据值。`Debug`/`Display` 固定输出脱敏占位符，只有显式调用
/// [`SecretString::expose`] 才能取得原值。
#[derive(Clone, PartialEq, Eq)]
pub struct SecretString(String);

impl SecretString {
    pub fn new(value: String) -> Self {
        Self(value)
    }

    /// 显式读取原值，仅用于构造网络客户端等调用边界。
    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("\"[REDACTED]\"")
    }
}

impl fmt::Display for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

/// 脱敏占位符。
pub const REDACTED: &str = "[REDACTED]";

/// 判断字段名是否属于凭据类键。仅用于导出/日志脱敏，不改变配置键契约。
pub fn is_secret_key(key: &str) -> bool {
    let normalized: String = key
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect();
    matches!(
        normalized.as_str(),
        "apikey"
            | "token"
            | "secret"
            | "password"
            | "passwd"
            | "authorization"
            | "cookie"
            | "credential"
            | "privatekey"
    ) || normalized.ends_with("apikey")
        || normalized.ends_with("token")
        || normalized.ends_with("secret")
        || normalized.ends_with("password")
        || normalized.ends_with("credential")
        || normalized.ends_with("privatekey")
}

/// 递归脱敏任意 JSON：凭据键的值替换为 `[REDACTED]`，数组与嵌套对象保留结构。
pub fn redact_value(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = Map::new();
            for (key, child) in map {
                if is_secret_key(key) {
                    out.insert(key.clone(), Value::String(REDACTED.to_string()));
                } else {
                    out.insert(key.clone(), redact_value(child));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(redact_value).collect()),
        other => other.clone(),
    }
}

/// 去掉 baseUrl 中的 userinfo、查询串、片段与尾部斜杠，供展示/日志使用。
/// 无法解析为绝对 URL 时返回空串（与 TS `safeBaseUrl` 语义一致）。
pub fn safe_base_url(raw: &str) -> String {
    let trimmed = raw.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return String::new();
    };
    if !valid_scheme(scheme) {
        return String::new();
    }
    let without_query = match rest.find(['?', '#']) {
        Some(index) => &rest[..index],
        None => rest,
    };
    let (authority, path) = match without_query.find('/') {
        Some(index) => (&without_query[..index], &without_query[index..]),
        None => (without_query, ""),
    };
    let host = match authority.rsplit_once('@') {
        Some((_, host)) => host,
        None => authority,
    };
    if host.is_empty() {
        return String::new();
    }
    let path = path.trim_end_matches('/');
    format!("{scheme}://{host}{path}")
}

/// 去掉配置中 baseUrl 的尾部斜杠，保留请求所需完整 URL（含 userinfo，仅运行时使用）。
pub fn trim_trailing_slashes(raw: &str) -> String {
    raw.trim_end_matches('/').to_string()
}

fn valid_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'))
}
