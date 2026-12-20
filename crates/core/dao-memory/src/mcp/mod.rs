// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! MCP stdio frontend for the six shared core tools (T-I25).
//!
//! 复用 T-I24 `MemoryToolRegistry` 与共享 `ToolSpec`/schema/处理器接缝：
//! - 启动时固定单 scope，工具参数不可覆盖；
//! - `tools/list` 与 `tools/call` 只投影六个核心工具，不另立工具定义；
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
    JSONRPC_INTERNAL_ERROR, JSONRPC_INVALID_PARAMS, JSONRPC_INVALID_REQUEST,
    JSONRPC_METHOD_NOT_FOUND, JSONRPC_PARSE_ERROR, JSONRPC_SERVER_NOT_INITIALIZED,
    JSONRPC_VERSION, LATEST_PROTOCOL_VERSION, MCP_TOOL_NAMES, SUPPORTED_PROTOCOL_VERSIONS,
    failure_result, is_mcp_tool, is_valid_request_id, json_quoted, jsonrpc_error, jsonrpc_result,
    negotiate_protocol_version, project_tool_arguments, text_result, validate_tool_arguments,
};
pub use server::{
    DEFAULT_MAX_REQUEST_BYTES, MemoryMcpServer, McpServerOptions,
};
