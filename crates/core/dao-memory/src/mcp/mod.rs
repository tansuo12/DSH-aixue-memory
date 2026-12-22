// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! MCP stdio frontend for the shared memory tools (T-I25).
//!
//! 复用 T-I24 `MemoryToolRegistry` 与共享 `ToolSpec`/schema/处理器接缝：
//! - 支持现代 MCP `2026-07-28`（逐请求 `_meta` 信封、`server/discover`、
//!   `resultType`/缓存字段）并兼容 legacy `initialize` 握手；
//! - 启动时固定单 scope，工具参数不可覆盖；
//! - `tools/list`/`tools/call` 投影共享注册表的完整 12 个工具（core + trace +
//!   P2 展开），由注册表门控决定暴露与 `MEMORY_DISABLED`，不另立工具定义；
//! - 冷索引适配器只查 memory 文档、过滤 Session 证据；
//! - stdout 只输出协议 JSON-RPC 帧，日志/诊断走 stderr。

pub mod cold;
pub mod config;
pub mod protocol;
pub mod server;

pub use cold::MemoryOnlyColdIndex;
pub use config::{
    DEFAULT_MCP_HOT_LIMIT, DEFAULT_MCP_MAX_EXPANDED_BYTES, DEFAULT_MCP_OWNER_ID,
    DEFAULT_MCP_TENANT_ID, DEFAULT_MCP_WORKSPACE_ID, MCP_BUNDLE_COLD_OPEN_AT,
    MCP_BUNDLE_COLD_RELATION_EXPANSION, MCP_BUNDLE_ROWS, MCP_INSTRUCTIONS, MCP_SERVER_NAME,
    McpBundlePaths, McpConfig, McpScope, default_dsh_home,
};
pub use protocol::{
    CLIENT_CAPABILITIES_META_KEY, CLIENT_INFO_META_KEY, EnvelopeClassification,
    EnvelopeClassificationError, EnvelopeIssue, JSONRPC_INTERNAL_ERROR, JSONRPC_INVALID_PARAMS,
    JSONRPC_INVALID_REQUEST, JSONRPC_METHOD_NOT_FOUND, JSONRPC_PARSE_ERROR,
    JSONRPC_SERVER_NOT_INITIALIZED, JSONRPC_UNSUPPORTED_PROTOCOL_VERSION, JSONRPC_VERSION,
    LATEST_PROTOCOL_VERSION, LOG_LEVEL_META_KEY, MCP_TOOL_NAMES, MODERN_PROTOCOL_VERSION,
    MODERN_PROTOCOL_VERSIONS, PROTOCOL_VERSION_META_KEY, SERVER_INFO_META_KEY,
    SUPPORTED_PROTOCOL_VERSIONS, classify_modern_envelope, failure_result, invalid_envelope_error,
    invalid_modern_envelope_schema_error, is_mcp_tool, is_valid_request_id, json_quoted,
    jsonrpc_error, jsonrpc_error_with_data, jsonrpc_result, missing_modern_envelope_error,
    modern_result, negotiate_protocol_version, project_tool_arguments, text_result,
    unsupported_protocol_version_error, validate_envelope_meta, validate_tool_arguments,
    with_modern_cache_fields,
};
pub use server::{DEFAULT_MAX_REQUEST_BYTES, McpServerOptions, MemoryMcpServer};
