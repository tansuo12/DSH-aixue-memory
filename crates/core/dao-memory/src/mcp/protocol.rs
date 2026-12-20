// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! MCP JSON-RPC protocol projection over the shared T-I24 tool specs.
//!
//! 本模块不另立工具事实：`tools/list` 直接使用 `MemoryToolRegistry` 中的共享
//! `ToolSpec::to_json()`；参数校验与 `callsOf` 投影差异对照
//! `dao-memory-mcp/src/server.ts` 与 `contract-baseline.md` §3.2/§10.1。

use serde_json::{Map, Value, json};

use crate::tools::ToolSpec;

/// JSON-RPC 2.0 version string.
pub const JSONRPC_VERSION: &str = "2.0";
/// JSON-RPC parse error.
pub const JSONRPC_PARSE_ERROR: i64 = -32700;
/// JSON-RPC invalid request.
pub const JSONRPC_INVALID_REQUEST: i64 = -32600;
/// JSON-RPC method not found.
pub const JSONRPC_METHOD_NOT_FOUND: i64 = -32601;
/// JSON-RPC invalid params.
pub const JSONRPC_INVALID_PARAMS: i64 = -32602;
/// JSON-RPC internal error.
pub const JSONRPC_INTERNAL_ERROR: i64 = -32603;
/// Implementation-defined JSON-RPC error for requests before `initialize`.
pub const JSONRPC_SERVER_NOT_INITIALIZED: i64 = -32002;

/// Protocol versions this server accepts, newest first.
pub const SUPPORTED_PROTOCOL_VERSIONS: [&str; 3] =
    ["2025-06-18", "2025-03-26", "2024-11-05"];
/// Version returned when the client proposes an unknown version.
pub const LATEST_PROTOCOL_VERSION: &str = SUPPORTED_PROTOCOL_VERSIONS[0];

/// MCP tool surface: the six shared core tools (no trace, no P2).
pub const MCP_TOOL_NAMES: [&str; 6] = [
    "dao_memory_search",
    "dao_memory_get",
    "dao_memory_object",
    "dao_memory_facets",
    "dao_memory_remember",
    "dao_memory_forget",
];

/// Whether a name belongs to the MCP six-tool projection.
pub fn is_mcp_tool(name: &str) -> bool {
    MCP_TOOL_NAMES.contains(&name)
}

/// Negotiate the protocol version: echo a supported version, else return the
/// newest supported version (MCP version negotiation rule).
pub fn negotiate_protocol_version(requested: &str) -> &'static str {
    for version in SUPPORTED_PROTOCOL_VERSIONS {
        if version == requested {
            return version;
        }
    }
    LATEST_PROTOCOL_VERSION
}

/// Whether a JSON value is a valid JSON-RPC request id (string, number or null).
pub fn is_valid_request_id(value: &Value) -> bool {
    matches!(value, Value::String(_) | Value::Number(_) | Value::Null)
}

/// Build a JSON-RPC success envelope.
pub fn jsonrpc_result(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": JSONRPC_VERSION,
        "id": id,
        "result": result,
    })
}

/// Build a JSON-RPC error envelope.
pub fn jsonrpc_error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": JSONRPC_VERSION,
        "id": id,
        "error": {
            "code": code,
            "message": message.into(),
        },
    })
}

/// One MCP text result.
pub fn text_result(text: impl Into<String>) -> Value {
    json!({
        "content": [{
            "type": "text",
            "text": text.into(),
        }],
    })
}

/// One MCP failed result (`isError: true`).
pub fn failure_result(text: impl Into<String>) -> Value {
    json!({
        "content": [{
            "type": "text",
            "text": text.into(),
        }],
        "isError": true,
    })
}

/// JSON quoting equivalent to `JSON.stringify(name)`.
pub fn json_quoted(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

fn is_json_integer(value: &Value) -> bool {
    value.as_i64().is_some() || value.as_u64().is_some_and(|number| i64::try_from(number).is_ok())
}

/// Validate tool arguments exactly like the MCP reference `invalidArguments`:
/// undeclared keys (including `scope`), missing required keys and wrong types
/// fail before any handler runs.
pub fn validate_tool_arguments(spec: &ToolSpec, args: &Map<String, Value>) -> Option<String> {
    let undeclared: Vec<&str> = args
        .keys()
        .filter(|name| spec.parameter(name).is_none())
        .map(String::as_str)
        .collect();
    if !undeclared.is_empty() {
        return Some(format!("unknown argument(s): {}", undeclared.join(", ")));
    }
    for (name, parameter) in &spec.parameters {
        let Some(value) = args.get(*name) else {
            if parameter.required {
                return Some(format!(
                    "invalid arguments: missing required property \"{name}\""
                ));
            }
            continue;
        };
        let valid = match parameter.type_name {
            "integer" => is_json_integer(value),
            "string" => value.is_string(),
            "boolean" => value.is_boolean(),
            _ => false,
        };
        if !valid {
            return Some(format!(
                "invalid arguments: \"{name}\" must be a {}",
                parameter.type_name
            ));
        }
    }
    None
}

fn pick(args: &Map<String, Value>, keys: &[&str]) -> Value {
    let mut projected = Map::new();
    for key in keys {
        if let Some(value) = args.get(*key) {
            projected.insert((*key).to_owned(), value.clone());
        }
    }
    Value::Object(projected)
}

/// Project validated client arguments onto the parameters the baseline
/// `callsOf` forwards to each shared handler (contract-baseline §3.2/§10.1).
///
/// Declared-but-unforwarded parameters stay accepted by schema validation and
/// are intentionally dropped here; fixing that projection is a separate
/// interface task, not part of this transport.
pub fn project_tool_arguments(name: &str, args: &Map<String, Value>) -> Value {
    let keys: &[&str] = match name {
        "dao_memory_search" => &["query", "subjectId", "limit"],
        "dao_memory_get" => &["memoryId", "includeHistory"],
        "dao_memory_object" => &["subjectId", "asOf"],
        "dao_memory_facets" => &["objectType"],
        "dao_memory_remember" => &[
            "body",
            "subjectId",
            "facetId",
            "sourceRef",
            "changeReason",
        ],
        "dao_memory_forget" => &["operationId"],
        _ => &[],
    };
    pick(args, keys)
}
