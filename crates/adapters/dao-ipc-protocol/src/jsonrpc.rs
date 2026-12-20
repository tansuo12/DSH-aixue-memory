// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! JSON-RPC 2.0 信封解析与构造（sidecar 版本化协议）。
//!
//! 请求扩展字段（可选）：顶层 `protocolVersion` 与 `timeoutMs`。通知为省略 `id`
//! 的请求，永不产生响应帧。批量数组（batch）不支持并显式拒绝。

use serde_json::{Map, Value, json};

use crate::error::{JSONRPC_INVALID_REQUEST, JSONRPC_VERSION, RpcError};

/// 解析后的请求信封。
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedRequest {
    pub id: Value,
    pub method: String,
    pub params: Option<Value>,
    pub protocol_version: Option<String>,
    pub timeout_ms: Option<u64>,
}

/// 解析后的消息。
#[derive(Debug, Clone, PartialEq)]
pub enum ParsedMessage {
    /// 带 `id` 的请求。
    Request(ParsedRequest),
    /// 省略 `id` 的通知（无响应）。
    Notification {
        method: String,
        params: Option<Value>,
        protocol_version: Option<String>,
    },
    /// 信封非法（`fatal` 表示脏帧，应断连；`is_notification` 表示原消息无 `id`，
    /// 一律不返回响应帧，只由服务端记录 stderr）。
    Invalid {
        id: Option<Value>,
        error: RpcError,
        fatal: bool,
        is_notification: bool,
    },
}

fn valid_id(value: &Value) -> bool {
    matches!(value, Value::String(_) | Value::Number(_) | Value::Null)
}

fn parse_timeout(object: &Map<String, Value>) -> Result<Option<u64>, RpcError> {
    match object.get("timeoutMs") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => {
            let Some(number) = value.as_u64() else {
                return Err(RpcError::invalid_params(
                    "timeoutMs must be a positive integer",
                ));
            };
            if number == 0 {
                return Err(RpcError::invalid_params(
                    "timeoutMs must be a positive integer",
                ));
            }
            Ok(Some(number))
        }
    }
}

fn parse_protocol_version(object: &Map<String, Value>) -> Result<Option<String>, RpcError> {
    match object.get("protocolVersion") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(version)) => Ok(Some(version.clone())),
        Some(_) => Err(RpcError::invalid_params(
            "protocolVersion must be a string",
        )),
    }
}

/// 解析一个已解码的 JSON 值。
pub fn parse_message(value: Value) -> ParsedMessage {
    let Some(object) = value.as_object() else {
        return ParsedMessage::Invalid {
            id: None,
            error: RpcError::invalid_request("Request must be a JSON object"),
            fatal: true,
            is_notification: false,
        };
    };
    let raw_id = object.get("id").cloned();
    let id_for_error = raw_id.clone().filter(valid_id);
    if let Some(id) = &raw_id
        && !valid_id(id)
    {
        return ParsedMessage::Invalid {
            id: None,
            error: RpcError::invalid_request("Request id must be a string, number or null"),
            fatal: true,
            is_notification: false,
        };
    }
    if object.get("jsonrpc").and_then(Value::as_str) != Some(JSONRPC_VERSION) {
        return ParsedMessage::Invalid {
            id: id_for_error,
            error: RpcError::invalid_request("jsonrpc must be \"2.0\""),
            fatal: true,
            is_notification: !object.contains_key("id"),
        };
    }
    let Some(method) = object.get("method").and_then(Value::as_str) else {
        return ParsedMessage::Invalid {
            id: id_for_error,
            error: RpcError::invalid_request("method must be a non-empty string"),
            fatal: true,
            is_notification: !object.contains_key("id"),
        };
    };
    if method.is_empty() {
        return ParsedMessage::Invalid {
            id: id_for_error,
            error: RpcError::invalid_request("method must be a non-empty string"),
            fatal: true,
            is_notification: !object.contains_key("id"),
        };
    }
    let params = match object.get("params") {
        None => None,
        Some(value) if value.is_null() => None,
        Some(value) => Some(value.clone()),
    };
    let protocol_version = match parse_protocol_version(object) {
        Ok(version) => version,
        Err(error) => {
            return ParsedMessage::Invalid {
                id: id_for_error,
                error,
                fatal: false,
                is_notification: !object.contains_key("id"),
            };
        }
    };
    let timeout_ms = match parse_timeout(object) {
        Ok(timeout) => timeout,
        Err(error) => {
            return ParsedMessage::Invalid {
                id: id_for_error,
                error,
                fatal: false,
                is_notification: !object.contains_key("id"),
            };
        }
    };
    match raw_id {
        Some(id) => ParsedMessage::Request(ParsedRequest {
            id,
            method: method.to_owned(),
            params,
            protocol_version,
            timeout_ms,
        }),
        None => ParsedMessage::Notification {
            method: method.to_owned(),
            params,
            protocol_version,
        },
    }
}

/// 构造成功响应信封。
pub fn result_response(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": JSONRPC_VERSION,
        "id": id,
        "result": result,
    })
}

/// 构造错误响应信封。
pub fn error_response(id: Value, error: &RpcError) -> Value {
    json!({
        "jsonrpc": JSONRPC_VERSION,
        "id": id,
        "error": error.to_json(),
    })
}

/// 判定一个错误是否为致命解析错误（服务器据此断开脏帧连接）。
pub fn is_parse_error(error: &RpcError) -> bool {
    error.code == crate::error::JSONRPC_PARSE_ERROR
}

/// 判定错误是否为不可恢复的请求信封错误。
pub fn is_fatal_request_error(error: &RpcError) -> bool {
    error.code == JSONRPC_INVALID_REQUEST
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_request_and_notification() {
        let ParsedMessage::Request(request) = parse_message(json!({
            "jsonrpc": "2.0",
            "id": "req-1",
            "method": "status/get",
            "params": {},
            "protocolVersion": "1.0",
            "timeoutMs": 500,
        })) else {
            panic!("expected request");
        };
        assert_eq!(request.id, json!("req-1"));
        assert_eq!(request.method, "status/get");
        assert_eq!(request.protocol_version.as_deref(), Some("1.0"));
        assert_eq!(request.timeout_ms, Some(500));

        let ParsedMessage::Notification { method, .. } = parse_message(json!({
            "jsonrpc": "2.0",
            "method": "$/cancelRequest",
            "params": { "id": 1 },
        })) else {
            panic!("expected notification");
        };
        assert_eq!(method, "$/cancelRequest");
    }

    #[test]
    fn rejects_batch_and_bad_envelope_as_fatal() {
        let ParsedMessage::Invalid { fatal, error, .. } =
            parse_message(json!([{"jsonrpc":"2.0","id":1,"method":"ping"}]))
        else {
            panic!("expected invalid");
        };
        assert!(fatal);
        assert_eq!(error.code, JSONRPC_INVALID_REQUEST);

        let ParsedMessage::Invalid { fatal, .. } =
            parse_message(json!({"jsonrpc":"1.0","id":1,"method":"ping"}))
        else {
            panic!("expected invalid");
        };
        assert!(fatal);
    }

    #[test]
    fn invalid_timeout_is_non_fatal_and_keeps_id() {
        let ParsedMessage::Invalid { id, error, fatal, is_notification } = parse_message(json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "ping",
            "timeoutMs": 0,
        })) else {
            panic!("expected invalid");
        };
        assert_eq!(id, Some(json!(4)));
        assert!(!fatal);
        assert!(!is_notification);

        let ParsedMessage::Invalid { id, fatal, is_notification, .. } = parse_message(json!({
            "jsonrpc": "2.0",
            "method": "ping",
            "protocolVersion": 5,
        })) else {
            panic!("expected invalid notification");
        };
        assert_eq!(id, None);
        assert!(!fatal);
        assert!(is_notification);
        assert_eq!(error.code, crate::error::JSONRPC_INVALID_PARAMS);
    }

    #[test]
    fn response_envelopes_preserve_id() {
        let ok = result_response(json!(7), json!({"ok": true}));
        assert_eq!(ok["id"], 7);
        assert_eq!(ok["result"]["ok"], true);
        let error = error_response(json!("x"), &RpcError::parse_error());
        assert_eq!(error["id"], "x");
        assert_eq!(error["error"]["code"], -32700);
    }
}
