// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! MCP stdio server: modern `2026-07-28` per-request envelope and legacy
//! `initialize` handshake, tools/list, tools/call and lifecycle.
//!
//! 传输层只负责把共享 T-I24 工具注册表投影成 MCP 协议帧：stdout 只写协议
//! JSON-RPC 帧，诊断只走 stderr；请求帧大小有界，畸形帧返回规范 JSON-RPC
//! 错误且不 panic、不中断连接；stdin EOF 正常结束循环。
//!
//! 首次带合法现代 `_meta` 信封的请求（如 `server/discover`）或 legacy
//! `initialize` 会把连接固定为对应协议时代；固定为 modern 后不再要求
//! `initialize`，且所有请求都必须携带合法信封。

use std::io::{self, BufRead, Write};

use serde_json::{Value, json};

use crate::tool_registry::MemoryToolRegistry;
use crate::tools::{ToolSession, ToolSpec};

use super::config::{MCP_INSTRUCTIONS, MCP_SERVER_NAME};
use super::protocol::{
    EnvelopeClassification, EnvelopeClassificationError, JSONRPC_INVALID_PARAMS,
    JSONRPC_INVALID_REQUEST, JSONRPC_METHOD_NOT_FOUND, JSONRPC_PARSE_ERROR,
    JSONRPC_SERVER_NOT_INITIALIZED, JSONRPC_VERSION, MODERN_PROTOCOL_VERSIONS,
    classify_modern_envelope, failure_result, invalid_envelope_error,
    invalid_modern_envelope_schema_error, is_mcp_tool, is_valid_request_id, json_quoted,
    jsonrpc_error, jsonrpc_result, missing_modern_envelope_error, modern_result,
    negotiate_protocol_version, project_tool_arguments, text_result,
    unsupported_protocol_version_error, validate_tool_arguments, with_modern_cache_fields,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProtocolEra {
    Undecided,
    Legacy,
    Modern,
}

/// Default maximum accepted request frame size (1 MiB).
pub const DEFAULT_MAX_REQUEST_BYTES: usize = 1_048_576;

/// Server options (reported version and request size bound).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerOptions {
    /// Version reported in `initialize` (`serverInfo.version`).
    pub version: String,
    /// Maximum UTF-8 request frame size in bytes.
    pub max_request_bytes: usize,
}

impl Default for McpServerOptions {
    fn default() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            max_request_bytes: DEFAULT_MAX_REQUEST_BYTES,
        }
    }
}

/// One MCP stdio connection state machine over a shared tool registry.
pub struct MemoryMcpServer {
    registry: MemoryToolRegistry,
    options: McpServerOptions,
    initialized: bool,
    era: ProtocolEra,
}

impl MemoryMcpServer {
    /// Build a server with the default options.
    pub fn new(registry: MemoryToolRegistry) -> Self {
        Self::with_options(registry, McpServerOptions::default())
    }

    /// Build a server with explicit options.
    pub fn with_options(registry: MemoryToolRegistry, options: McpServerOptions) -> Self {
        Self {
            registry,
            options,
            initialized: false,
            era: ProtocolEra::Undecided,
        }
    }

    /// Shared registry backing this connection.
    pub fn registry(&self) -> &MemoryToolRegistry {
        &self.registry
    }

    /// Whether the connection is ready for tool traffic: legacy `initialize`
    /// completed, or the connection negotiated the modern protocol era.
    pub fn is_initialized(&self) -> bool {
        self.initialized || self.era == ProtocolEra::Modern
    }

    /// Reported server version.
    pub fn server_version(&self) -> &str {
        &self.options.version
    }

    /// Shared tool specs exposed by `tools/list` (same source as T-I24).
    pub fn tool_specs(&self) -> Vec<ToolSpec> {
        self.registry.exposed_tool_specs()
    }

    /// `tools/list` result array (`ToolSpec::to_json()` per exposed tool).
    pub fn tools_list(&self) -> Vec<Value> {
        self.registry.exposed_tool_schemas()
    }

    /// Parse one newline-delimited JSON request and return its response frame.
    pub fn handle_json_line(&mut self, line: &str) -> Option<Value> {
        let message: Value = match serde_json::from_str(line) {
            Ok(message) => message,
            Err(_) => {
                return Some(jsonrpc_error(
                    Value::Null,
                    JSONRPC_PARSE_ERROR,
                    "Parse error",
                ));
            }
        };
        self.handle_message(&message)
    }

    /// Handle one parsed JSON-RPC message; notifications return `None`.
    pub fn handle_message(&mut self, message: &Value) -> Option<Value> {
        let Some(object) = message.as_object() else {
            return Some(jsonrpc_error(
                Value::Null,
                JSONRPC_INVALID_REQUEST,
                "Invalid Request",
            ));
        };
        let id = object.get("id").cloned();
        if let Some(id_value) = &id
            && !is_valid_request_id(id_value)
        {
            return Some(jsonrpc_error(
                Value::Null,
                JSONRPC_INVALID_REQUEST,
                "Invalid Request",
            ));
        }
        let response_id = id.clone().unwrap_or(Value::Null);
        if object.get("jsonrpc").and_then(Value::as_str) != Some(JSONRPC_VERSION) {
            return Some(jsonrpc_error(
                response_id,
                JSONRPC_INVALID_REQUEST,
                "Invalid Request",
            ));
        }
        let Some(method) = object.get("method").and_then(Value::as_str) else {
            return Some(jsonrpc_error(
                if id.is_some() {
                    response_id
                } else {
                    Value::Null
                },
                JSONRPC_INVALID_REQUEST,
                "Invalid Request",
            ));
        };
        let params = object.get("params");
        let envelope = classify_modern_envelope(params);

        if id.is_none() {
            // `notifications/initialized` never advances the handshake by itself.
            // Before a successful legacy `initialize` it is rejected with `-32002`
            // and leaves the server uninitialized; on a modern connection and
            // after initialize it is a no-op (modern notifications without a
            // valid envelope are discarded).
            if method == "notifications/initialized"
                && !self.initialized
                && self.era != ProtocolEra::Modern
                && matches!(envelope, Ok(EnvelopeClassification::LegacyNoClaim))
            {
                return Some(jsonrpc_error(
                    Value::Null,
                    JSONRPC_SERVER_NOT_INITIALIZED,
                    "Server not initialized",
                ));
            }
            return None;
        }

        match envelope {
            Err(EnvelopeClassificationError::Invalid(issue)) => {
                // A malformed modern envelope never pins the era.
                if self.era == ProtocolEra::Modern {
                    return Some(invalid_modern_envelope_schema_error(response_id, &issue));
                }
                return Some(invalid_envelope_error(response_id, &issue));
            }
            Err(EnvelopeClassificationError::UnsupportedVersion { requested }) => {
                return Some(unsupported_protocol_version_error(
                    response_id,
                    Some(&requested),
                ));
            }
            Ok(EnvelopeClassification::Modern) if self.era != ProtocolEra::Legacy => {
                self.era = ProtocolEra::Modern;
                return self.handle_modern_request(response_id, method, params);
            }
            Ok(EnvelopeClassification::Modern | EnvelopeClassification::LegacyNoClaim) => {}
        }

        if self.era == ProtocolEra::Modern {
            if method == "initialize" {
                let requested = params
                    .and_then(Value::as_object)
                    .and_then(|object| object.get("protocolVersion"))
                    .and_then(Value::as_str);
                return Some(unsupported_protocol_version_error(response_id, requested));
            }
            return Some(missing_modern_envelope_error(response_id));
        }

        if !self.initialized && method != "initialize" && method != "ping" {
            return Some(jsonrpc_error(
                response_id,
                JSONRPC_SERVER_NOT_INITIALIZED,
                "Server not initialized",
            ));
        }

        match method {
            "initialize" => self.handle_initialize(response_id, params),
            "ping" => Some(jsonrpc_result(response_id, json!({}))),
            "tools/list" => {
                if let Some(params) = params
                    && !params.is_null()
                    && !params.is_object()
                {
                    return Some(jsonrpc_error(
                        response_id,
                        JSONRPC_INVALID_PARAMS,
                        "Invalid params",
                    ));
                }
                Some(jsonrpc_result(
                    response_id,
                    json!({ "tools": self.tools_list() }),
                ))
            }
            "tools/call" => self.handle_tools_call(response_id, params, false),
            _ => Some(jsonrpc_error(
                response_id,
                JSONRPC_METHOD_NOT_FOUND,
                "Method not found",
            )),
        }
    }

    fn wrap_modern(&self, result: Value) -> Value {
        modern_result(result, MCP_SERVER_NAME, &self.options.version)
    }

    fn handle_modern_request(
        &mut self,
        id: Value,
        method: &str,
        params: Option<&Value>,
    ) -> Option<Value> {
        // Modern request arrival is validated by `classify_modern_envelope`, so
        // params (which carried the `_meta` envelope) are always an object here.
        match method {
            "server/discover" => {
                let result = self.wrap_modern(with_modern_cache_fields(json!({
                    "supportedVersions": MODERN_PROTOCOL_VERSIONS,
                    "capabilities": { "tools": { "listChanged": false } },
                    "instructions": MCP_INSTRUCTIONS,
                })));
                Some(jsonrpc_result(id, result))
            }
            "ping" => Some(jsonrpc_result(id, self.wrap_modern(json!({})))),
            "tools/list" => {
                let result = self.wrap_modern(with_modern_cache_fields(
                    json!({ "tools": self.tools_list() }),
                ));
                Some(jsonrpc_result(id, result))
            }
            "tools/call" => self.handle_tools_call(id, params, true),
            _ => Some(jsonrpc_error(
                id,
                JSONRPC_METHOD_NOT_FOUND,
                "Method not found",
            )),
        }
    }

    fn handle_initialize(&mut self, id: Value, params: Option<&Value>) -> Option<Value> {
        if self.initialized {
            return Some(jsonrpc_error(
                id,
                JSONRPC_INVALID_REQUEST,
                "Server already initialized",
            ));
        }
        let Some(protocol_version) = params
            .and_then(Value::as_object)
            .and_then(|object| object.get("protocolVersion"))
            .and_then(Value::as_str)
        else {
            return Some(jsonrpc_error(
                id,
                JSONRPC_INVALID_PARAMS,
                "Invalid params: initialize requires protocolVersion",
            ));
        };
        let negotiated = negotiate_protocol_version(protocol_version);
        self.initialized = true;
        self.era = ProtocolEra::Legacy;
        Some(jsonrpc_result(
            id,
            json!({
                "protocolVersion": negotiated,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": {
                    "name": MCP_SERVER_NAME,
                    "version": self.options.version,
                },
                "instructions": MCP_INSTRUCTIONS,
            }),
        ))
    }

    fn handle_tools_call(
        &mut self,
        id: Value,
        params: Option<&Value>,
        modern: bool,
    ) -> Option<Value> {
        let Some(params) = params.and_then(Value::as_object) else {
            return Some(jsonrpc_error(
                id,
                JSONRPC_INVALID_PARAMS,
                "Invalid params: tools/call requires an object",
            ));
        };
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return Some(jsonrpc_error(
                id,
                JSONRPC_INVALID_PARAMS,
                "Invalid params: tool name must be a string",
            ));
        };
        let arguments = match params.get("arguments") {
            None => json!({}),
            Some(Value::Object(_)) => params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({})),
            Some(_) => {
                return Some(jsonrpc_error(
                    id,
                    JSONRPC_INVALID_PARAMS,
                    "Invalid params: arguments must be an object",
                ));
            }
        };
        let result = self.call_tool(name, &arguments);
        let result = if modern {
            self.wrap_modern(result)
        } else {
            result
        };
        Some(jsonrpc_result(id, result))
    }

    /// Validate and invoke one MCP tool against the shared registry.
    ///
    /// Any registered shared tool is resolvable; the shared registry enforces
    /// `toolsEnabled`, scope, P2 and capability gates, so a known-but-disabled
    /// tool returns its `MEMORY_DISABLED`/gate error while unknown names return
    /// `unknown tool "..."`. `tools/list` separately lists only exposed tools.
    pub fn call_tool(&mut self, name: &str, arguments: &Value) -> Value {
        if !is_mcp_tool(name) {
            return failure_result(format!("unknown tool {}", json_quoted(name)));
        }
        let Some(spec) = self.registry.tool_spec(name) else {
            return failure_result(format!("unknown tool {}", json_quoted(name)));
        };
        let Some(args) = arguments.as_object() else {
            return failure_result("invalid arguments: arguments must be an object");
        };
        if let Some(message) = validate_tool_arguments(spec, args) {
            return failure_result(message);
        }
        let projected = project_tool_arguments(name, args);
        let session = ToolSession::default();
        match self.registry.invoke(name, &projected, &session) {
            Ok(result) => text_result(result.text),
            Err(error) => failure_result(error.to_string()),
        }
    }

    /// Serve newline-delimited JSON-RPC frames until stdin EOF.
    ///
    /// The writer receives protocol frames only; malformed or oversized frames
    /// produce a JSON-RPC error frame and keep the connection alive.
    pub fn serve<R: BufRead, W: Write, E: Write>(
        &mut self,
        mut reader: R,
        mut writer: W,
        mut diagnostics: E,
    ) -> io::Result<()> {
        let limit = self.options.max_request_bytes.max(1);
        loop {
            match read_bounded_line(&mut reader, limit)? {
                IncomingFrame::Eof => break,
                IncomingFrame::TooLarge => {
                    let response =
                        jsonrpc_error(Value::Null, JSONRPC_INVALID_REQUEST, "Request too large");
                    write_frame(&mut writer, &response)?;
                    let _ = writeln!(diagnostics, "mcp: request frame exceeds {limit} bytes");
                    let _ = diagnostics.flush();
                }
                IncomingFrame::Line(bytes) => {
                    let response = match std::str::from_utf8(&bytes) {
                        Ok(line) => {
                            let response = self.handle_json_line(line);
                            if let Some(response) = &response
                                && response
                                    .get("error")
                                    .and_then(|error| error.get("code"))
                                    .and_then(Value::as_i64)
                                    == Some(JSONRPC_PARSE_ERROR)
                            {
                                let _ = writeln!(diagnostics, "mcp: malformed JSON-RPC frame");
                                let _ = diagnostics.flush();
                            }
                            response
                        }
                        Err(_) => {
                            let _ = writeln!(diagnostics, "mcp: request frame is not valid UTF-8");
                            let _ = diagnostics.flush();
                            Some(jsonrpc_error(
                                Value::Null,
                                JSONRPC_PARSE_ERROR,
                                "Parse error",
                            ))
                        }
                    };
                    if let Some(response) = response {
                        write_frame(&mut writer, &response)?;
                    }
                }
            }
        }
        writer.flush()
    }
}

enum IncomingFrame {
    Eof,
    TooLarge,
    Line(Vec<u8>),
}

fn drain_until_newline<R: BufRead>(reader: &mut R) -> io::Result<()> {
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return Ok(());
        }
        let length = available.len();
        if let Some(position) = available.iter().position(|byte| *byte == b'\n') {
            reader.consume(position + 1);
            return Ok(());
        }
        reader.consume(length);
    }
}

fn read_bounded_line<R: BufRead>(reader: &mut R, max_bytes: usize) -> io::Result<IncomingFrame> {
    let mut buffer = Vec::new();
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            if buffer.is_empty() {
                return Ok(IncomingFrame::Eof);
            }
            if buffer.last() == Some(&b'\r') {
                buffer.pop();
            }
            return Ok(IncomingFrame::Line(buffer));
        }
        if let Some(position) = available.iter().position(|byte| *byte == b'\n') {
            if buffer.len().saturating_add(position) > max_bytes {
                reader.consume(position + 1);
                return Ok(IncomingFrame::TooLarge);
            }
            buffer.extend_from_slice(&available[..position]);
            reader.consume(position + 1);
            if buffer.last() == Some(&b'\r') {
                buffer.pop();
            }
            return Ok(IncomingFrame::Line(buffer));
        }
        let length = available.len();
        if buffer.len().saturating_add(length) > max_bytes {
            reader.consume(length);
            drain_until_newline(reader)?;
            return Ok(IncomingFrame::TooLarge);
        }
        buffer.extend_from_slice(available);
        reader.consume(length);
    }
}

fn write_frame<W: Write>(writer: &mut W, frame: &Value) -> io::Result<()> {
    let encoded = serde_json::to_string(frame).map_err(io::Error::other)?;
    writer.write_all(encoded.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()
}
