// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! MCP JSON-RPC protocol projection over the shared T-I24 tool specs.
//!
//! 本模块支持 MCP 现代协议 `2026-07-28`（逐请求 `_meta` 信封、`server/discover`、
//! `resultType`、缓存字段）与 legacy `initialize` 握手；工具定义不另立事实：
//! `tools/list` 直接使用 `MemoryToolRegistry` 暴露的共享 `ToolSpec::to_json()`，
//! 参数校验与 `callsOf` 投影差异对照 `dao-memory-mcp/src/server.ts` 与
//! `contract-baseline.md` §3.2/§10.1。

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
/// MCP error code for an unsupported claimed protocol version.
pub const JSONRPC_UNSUPPORTED_PROTOCOL_VERSION: i64 = -32022;

/// Modern MCP protocol revision served in addition to legacy handshake versions.
pub const MODERN_PROTOCOL_VERSION: &str = "2026-07-28";
/// Modern protocol versions this server accepts, newest first.
pub const MODERN_PROTOCOL_VERSIONS: [&str; 1] = [MODERN_PROTOCOL_VERSION];

/// Legacy protocol versions negotiated through `initialize`, newest first.
pub const SUPPORTED_PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
/// Version returned when the client proposes an unknown legacy version.
pub const LATEST_PROTOCOL_VERSION: &str = SUPPORTED_PROTOCOL_VERSIONS[0];

/// Reserved `_meta` envelope keys for modern protocol `2026-07-28`.
pub const PROTOCOL_VERSION_META_KEY: &str = "io.modelcontextprotocol/protocolVersion";
/// Client implementation info `_meta` key.
pub const CLIENT_INFO_META_KEY: &str = "io.modelcontextprotocol/clientInfo";
/// Client capabilities `_meta` key (required on every modern request).
pub const CLIENT_CAPABILITIES_META_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
/// Server implementation info `_meta` key stamped on every modern result.
pub const SERVER_INFO_META_KEY: &str = "io.modelcontextprotocol/serverInfo";
/// Optional log-level opt-in `_meta` key.
pub const LOG_LEVEL_META_KEY: &str = "io.modelcontextprotocol/logLevel";

/// MCP tool surface: the complete shared 12-tool registry (core + trace + P2 expansions).
///
/// Exposure still follows the shared registry gates (`toolsEnabled`, scope and P2
/// switches); `tools/list` lists only exposed specs while `tools/call` resolves any
/// registered tool and reports the shared gate error for known-but-disabled tools.
pub const MCP_TOOL_NAMES: [&str; 12] = [
    "dao_memory_search",
    "dao_memory_get",
    "dao_memory_object",
    "dao_memory_facets",
    "dao_memory_remember",
    "dao_memory_forget",
    "dao_memory_trace",
    "expand_summary",
    "expand_evidence",
    "expand_evidence_segment",
    "expand_trajectory",
    "expand_related",
];

/// Whether a name belongs to the full shared MCP tool registry.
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

/// Build a JSON-RPC error envelope carrying structured `error.data`.
pub fn jsonrpc_error_with_data(
    id: Value,
    code: i64,
    message: impl Into<String>,
    data: Value,
) -> Value {
    json!({
        "jsonrpc": JSONRPC_VERSION,
        "id": id,
        "error": {
            "code": code,
            "message": message.into(),
            "data": data,
        },
    })
}

/// One modern envelope validation issue (`key` is the offending key or path).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvelopeIssue {
    pub key: String,
    pub problem: String,
}

/// How an inbound request's params classify under the modern `_meta` envelope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvelopeClassification {
    /// No `io.modelcontextprotocol/protocolVersion` claim: legacy handshake path.
    LegacyNoClaim,
    /// A valid modern envelope claiming a supported modern revision.
    Modern,
}

/// Why a claimed modern envelope was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvelopeClassificationError {
    Invalid(EnvelopeIssue),
    UnsupportedVersion { requested: String },
}

/// Validate `_meta` like the SDK `validateEnvelopeMeta`: missing required keys
/// first, then schema/type issues.
pub fn validate_envelope_meta(meta: &Map<String, Value>) -> Option<EnvelopeIssue> {
    for key in [PROTOCOL_VERSION_META_KEY, CLIENT_CAPABILITIES_META_KEY] {
        if !meta.contains_key(key) {
            return Some(EnvelopeIssue {
                key: key.to_owned(),
                problem: "missing".to_owned(),
            });
        }
    }
    if !meta
        .get(PROTOCOL_VERSION_META_KEY)
        .is_some_and(Value::is_string)
    {
        return Some(EnvelopeIssue {
            key: PROTOCOL_VERSION_META_KEY.to_owned(),
            problem: "expected string".to_owned(),
        });
    }
    if !meta
        .get(CLIENT_CAPABILITIES_META_KEY)
        .is_some_and(Value::is_object)
    {
        return Some(EnvelopeIssue {
            key: CLIENT_CAPABILITIES_META_KEY.to_owned(),
            problem: "expected object".to_owned(),
        });
    }
    if let Some(token) = meta.get("progressToken")
        && !(token.is_string() || token.is_number())
    {
        return Some(EnvelopeIssue {
            key: "progressToken".to_owned(),
            problem: "expected string or number".to_owned(),
        });
    }
    if let Some(client_info) = meta.get(CLIENT_INFO_META_KEY) {
        let Some(info) = client_info.as_object() else {
            return Some(EnvelopeIssue {
                key: "clientInfo".to_owned(),
                problem: "expected object".to_owned(),
            });
        };
        for field in ["name", "version"] {
            match info.get(field) {
                None => {
                    return Some(EnvelopeIssue {
                        key: format!("clientInfo.{field}"),
                        problem: "missing".to_owned(),
                    });
                }
                Some(value) if !value.is_string() => {
                    return Some(EnvelopeIssue {
                        key: format!("clientInfo.{field}"),
                        problem: "expected string".to_owned(),
                    });
                }
                Some(_) => {}
            }
        }
    }
    if let Some(level) = meta.get(LOG_LEVEL_META_KEY)
        && !level.is_string()
    {
        return Some(EnvelopeIssue {
            key: "logLevel".to_owned(),
            problem: "expected string".to_owned(),
        });
    }
    None
}

/// Classify inbound params by presence and validity of the modern envelope claim.
///
/// Malformed claims are errors and never classify as modern; params without a
/// `io.modelcontextprotocol/protocolVersion` key are legacy no-claim requests.
pub fn classify_modern_envelope(
    params: Option<&Value>,
) -> Result<EnvelopeClassification, EnvelopeClassificationError> {
    let Some(meta) = params
        .and_then(Value::as_object)
        .and_then(|params| params.get("_meta"))
        .and_then(Value::as_object)
    else {
        return Ok(EnvelopeClassification::LegacyNoClaim);
    };
    if !meta.contains_key(PROTOCOL_VERSION_META_KEY) {
        return Ok(EnvelopeClassification::LegacyNoClaim);
    }
    if let Some(issue) = validate_envelope_meta(meta) {
        return Err(EnvelopeClassificationError::Invalid(issue));
    }
    let requested = meta
        .get(PROTOCOL_VERSION_META_KEY)
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !MODERN_PROTOCOL_VERSIONS.contains(&requested) {
        return Err(EnvelopeClassificationError::UnsupportedVersion {
            requested: requested.to_owned(),
        });
    }
    Ok(EnvelopeClassification::Modern)
}

/// Error for a claimed modern envelope with missing/invalid fields.
pub fn invalid_envelope_error(id: Value, issue: &EnvelopeIssue) -> Value {
    jsonrpc_error_with_data(
        id,
        JSONRPC_INVALID_PARAMS,
        format!(
            "Invalid _meta envelope for protocol revision {MODERN_PROTOCOL_VERSION}: {}: {}",
            issue.key, issue.problem
        ),
        json!({
            "envelope": {
                "key": issue.key,
                "problem": issue.problem,
            }
        }),
    )
}

/// Error for an unsupported claimed protocol version. `None` means the request
/// did not name a version (modern-only handshake without envelope).
pub fn unsupported_protocol_version_error(id: Value, requested: Option<&str>) -> Value {
    match requested {
        Some(requested) => jsonrpc_error_with_data(
            id,
            JSONRPC_UNSUPPORTED_PROTOCOL_VERSION,
            format!("Unsupported protocol version: {requested}"),
            json!({
                "supported": MODERN_PROTOCOL_VERSIONS,
                "requested": requested,
            }),
        ),
        None => jsonrpc_error_with_data(
            id,
            JSONRPC_UNSUPPORTED_PROTOCOL_VERSION,
            "Unsupported protocol version: the request did not name a protocol version",
            json!({ "supported": MODERN_PROTOCOL_VERSIONS }),
        ),
    }
}

/// Error for a modern-pinned request that is missing the required `_meta` envelope.
pub fn missing_modern_envelope_error(id: Value) -> Value {
    jsonrpc_error(
        id,
        JSONRPC_INVALID_PARAMS,
        format!(
            "Request is missing the required _meta envelope for protocol revision {MODERN_PROTOCOL_VERSION} ({PROTOCOL_VERSION_META_KEY}, {CLIENT_CAPABILITIES_META_KEY})"
        ),
    )
}

/// Error for a modern-pinned request whose `_meta` envelope fails schema validation.
pub fn invalid_modern_envelope_schema_error(id: Value, issue: &EnvelopeIssue) -> Value {
    jsonrpc_error(
        id,
        JSONRPC_INVALID_PARAMS,
        format!(
            "Invalid _meta envelope for protocol revision {MODERN_PROTOCOL_VERSION}: {}: {}",
            issue.key, issue.problem
        ),
    )
}

/// Stamp a modern result with `resultType` and `_meta["io.modelcontextprotocol/serverInfo"]`.
pub fn modern_result(mut result: Value, server_name: &str, server_version: &str) -> Value {
    if let Some(object) = result.as_object_mut() {
        object.insert("resultType".to_owned(), json!("complete"));
        match object.get_mut("_meta") {
            Some(Value::Object(meta)) => {
                meta.insert(
                    SERVER_INFO_META_KEY.to_owned(),
                    json!({ "name": server_name, "version": server_version }),
                );
            }
            _ => {
                object.insert(
                    "_meta".to_owned(),
                    json!({
                        SERVER_INFO_META_KEY: {
                            "name": server_name,
                            "version": server_version,
                        }
                    }),
                );
            }
        }
    }
    result
}

/// Add required modern cacheability fields to discover / list results.
pub fn with_modern_cache_fields(mut result: Value) -> Value {
    if let Some(object) = result.as_object_mut() {
        object.insert("ttlMs".to_owned(), json!(0));
        object.insert("cacheScope".to_owned(), json!("private"));
    }
    result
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
    value.as_i64().is_some()
        || value
            .as_u64()
            .is_some_and(|number| i64::try_from(number).is_ok())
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

/// Project validated client arguments onto the parameters forwarded to each
/// shared handler.
///
/// Validation has already rejected undeclared keys (including `scope`) and
/// checked every declared type, so every declared parameter is forwarded as-is.
/// Earlier revisions mirrored the legacy Node MCP `callsOf` table, which
/// silently dropped declared filters and labels (`facetPrefix`, `space`,
/// `lang`, labels, `objectType`); that made the schema promise more than the
/// handler received. The shared handlers already accept these arguments, and
/// the Node native tools forward them, so the MCP transport now forwards them
/// too instead of discarding user input.
pub fn project_tool_arguments(_name: &str, args: &Map<String, Value>) -> Value {
    Value::Object(args.clone())
}
