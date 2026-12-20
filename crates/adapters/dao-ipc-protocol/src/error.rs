// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! JSON-RPC 2.0 错误信封与稳定错误映射。
//!
//! 本模块不新增稳定错误码：协议层只使用 JSON-RPC 2.0 标准错误码、实现定义
//! 的 `-32000` 服务错误与 `-32002` 未初始化，以及契约基线 §6.3 的 ADR-001
//! 四个拒绝码与 §6.1 既有 `MEMORY_*` 码（放在 `error.data.code`）。

use serde_json::{Value, json};

/// JSON-RPC 2.0 版本字符串。
pub const JSONRPC_VERSION: &str = "2.0";
/// JSON-RPC 2.0 Parse error。
pub const JSONRPC_PARSE_ERROR: i64 = -32700;
/// JSON-RPC 2.0 Invalid Request。
pub const JSONRPC_INVALID_REQUEST: i64 = -32600;
/// JSON-RPC 2.0 Method not found。
pub const JSONRPC_METHOD_NOT_FOUND: i64 = -32601;
/// JSON-RPC 2.0 Invalid params。
pub const JSONRPC_INVALID_PARAMS: i64 = -32602;
/// JSON-RPC 2.0 Internal error。
pub const JSONRPC_INTERNAL_ERROR: i64 = -32603;
/// 实现定义的服务器错误（JSON-RPC 2.0 保留区间 -32000..-32099）。
pub const JSONRPC_SERVER_ERROR: i64 = -32000;
/// 请求在 `initialize` 之前到达。
pub const JSONRPC_SERVER_NOT_INITIALIZED: i64 = -32002;

/// 契约基线 §6.1 中已有的队列满码（不新增码）。
pub const MEMORY_QUEUE_FULL: &str = "MEMORY_QUEUE_FULL";
/// 契约基线 §6.1 中已有的输入非法码（不新增码）。
pub const MEMORY_INPUT_INVALID: &str = "MEMORY_INPUT_INVALID";
/// 契约基线 §6.1 中已有的 scope 拒绝码（不新增码）。
pub const MEMORY_SCOPE_DENIED: &str = "MEMORY_SCOPE_DENIED";

/// 统一错误信封体：`{"code":..,"message":"..","data":..}`。
#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl RpcError {
    pub fn new(code: i64, message: impl Into<String>, data: Option<Value>) -> Self {
        Self {
            code,
            message: message.into(),
            data,
        }
    }

    pub fn parse_error() -> Self {
        Self::new(JSONRPC_PARSE_ERROR, "Parse error", None)
    }

    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self::new(JSONRPC_INVALID_REQUEST, message, None)
    }

    pub fn method_not_found(_method: &str) -> Self {
        Self::new(JSONRPC_METHOD_NOT_FOUND, "Method not found", None)
    }

    pub fn invalid_params(message: impl Into<String>) -> Self {
        Self::new(
            JSONRPC_INVALID_PARAMS,
            message,
            Some(json!({ "code": MEMORY_INPUT_INVALID })),
        )
    }

    pub fn not_initialized() -> Self {
        Self::new(
            JSONRPC_SERVER_NOT_INITIALIZED,
            "Server not initialized",
            None,
        )
    }

    pub fn internal_error() -> Self {
        Self::new(JSONRPC_INTERNAL_ERROR, "Internal error", None)
    }

    pub fn queue_full() -> Self {
        Self::new(
            JSONRPC_SERVER_ERROR,
            "Request queue is full",
            Some(json!({ "code": MEMORY_QUEUE_FULL })),
        )
    }

    pub fn timeout() -> Self {
        Self::new(JSONRPC_SERVER_ERROR, "Request timed out", None)
    }

    pub fn request_too_large() -> Self {
        Self::new(JSONRPC_INVALID_REQUEST, "Request too large", None)
    }

    pub fn response_too_large() -> Self {
        Self::new(JSONRPC_INTERNAL_ERROR, "Response too large", None)
    }

    pub fn unsupported_protocol_version() -> Self {
        Self::new(
            JSONRPC_INVALID_PARAMS,
            "Unsupported protocol version",
            Some(json!({
                "supportedProtocolVersions": crate::SUPPORTED_PROTOCOL_VERSIONS,
            })),
        )
    }

    /// ADR-001 拒绝（§6.3）：`error.code = -32000`，`error.data.code` 为固定拒绝码。
    pub fn refusal(refusal: crate::capability::RefusalCode) -> Self {
        let code = refusal.as_str();
        Self::new(
            JSONRPC_SERVER_ERROR,
            code,
            Some(json!({ "code": code, "refusal": code })),
        )
    }

    /// 既有领域错误映射：只暴露稳定码与可选治理拒绝码，不回显 detail/正文/路径。
    pub fn domain(code: &str, violations: &[String]) -> Self {
        let data = if violations.is_empty() {
            json!({ "code": code })
        } else {
            json!({ "code": code, "violations": violations })
        };
        Self::new(JSONRPC_SERVER_ERROR, code, Some(data))
    }

    pub fn scope_denied() -> Self {
        Self::domain(MEMORY_SCOPE_DENIED, &[])
    }

    pub fn to_json(&self) -> Value {
        let mut object = serde_json::Map::new();
        object.insert("code".to_owned(), json!(self.code));
        object.insert("message".to_owned(), json!(self.message));
        if let Some(data) = &self.data {
            object.insert("data".to_owned(), data.clone());
        }
        Value::Object(object)
    }
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (code {})", self.message, self.code)
    }
}

impl std::error::Error for RpcError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capability::RefusalCode;

    #[test]
    fn refusal_uses_contract_strings_without_new_codes() {
        for (refusal, expected) in [
            (RefusalCode::CallCancelled, "CALL_CANCELLED"),
            (RefusalCode::CapabilityMissing, "CAPABILITY_MISSING"),
            (RefusalCode::CapabilityExpired, "CAPABILITY_EXPIRED"),
            (RefusalCode::CapabilityScopeDenied, "CAPABILITY_SCOPE_DENIED"),
        ] {
            let error = RpcError::refusal(refusal);
            assert_eq!(error.code, JSONRPC_SERVER_ERROR);
            assert_eq!(error.data.as_ref().unwrap()["code"], expected);
        }
    }

    #[test]
    fn queue_full_uses_existing_memory_code() {
        let error = RpcError::queue_full();
        assert_eq!(error.code, JSONRPC_SERVER_ERROR);
        assert_eq!(error.data.unwrap()["code"], "MEMORY_QUEUE_FULL");
    }

    #[test]
    fn domain_error_does_not_echo_detail() {
        let error = RpcError::domain("MEMORY_INPUT_INVALID", &["SCORE_AGGREGATION_FORBIDDEN".to_owned()]);
        let payload = error.to_json();
        let text = payload.to_string();
        assert!(text.contains("SCORE_AGGREGATION_FORBIDDEN"));
        assert!(!text.contains("detail"));
        assert_eq!(payload["data"]["code"], "MEMORY_INPUT_INVALID");
    }
}
