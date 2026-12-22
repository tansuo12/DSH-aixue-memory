// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

#![allow(dead_code)]

#[path = "../tool_support/mod.rs"]
pub mod tool_support;

pub use tool_support::*;

use std::cell::RefCell;
use std::rc::Rc;

use dao_core::cold::{
    ColdDocType, ColdEvidence, ColdHit, ColdRootStatus, ColdSearchRequest, ColdSearchResult,
};
use dao_memory::mcp::{
    CLIENT_CAPABILITIES_META_KEY, CLIENT_INFO_META_KEY, MCP_TOOL_NAMES, MODERN_PROTOCOL_VERSION,
    McpConfig, McpScope, McpServerOptions, MemoryMcpServer, PROTOCOL_VERSION_META_KEY,
};
use dao_memory::{ColdIndexSearch, ToolDependencies, ToolSession};
use serde_json::{Value, json};

pub const TEST_VERSION: &str = "0.3.0-rc.2";

pub fn mcp_config() -> McpConfig {
    McpConfig {
        scope: McpScope {
            tenant_id: "t".to_owned(),
            workspace_id: "w".to_owned(),
            owner_id: "o".to_owned(),
        },
        hot_limit: 5,
        max_expanded_bytes: 8192,
        vector_index_path: String::new(),
        query_instruction: String::new(),
        p2_enabled: true,
        p2_expansion_tools: true,
    }
}

pub fn mcp_server(
    store: TestStore,
    config: &McpConfig,
    dependencies: ToolDependencies,
) -> MemoryMcpServer {
    let registry = config
        .build_registry(Box::new(store), dependencies)
        .expect("build mcp registry");
    MemoryMcpServer::with_options(
        registry,
        McpServerOptions {
            version: TEST_VERSION.to_owned(),
            ..McpServerOptions::default()
        },
    )
}

pub fn initialize_params(version: &str) -> Value {
    json!({
        "protocolVersion": version,
        "capabilities": {},
        "clientInfo": { "name": "dao-memory-mcp-test", "version": "1" },
    })
}

pub fn initialize_request(id: i64, version: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "initialize",
        "params": initialize_params(version),
    })
}

pub fn rpc_request(id: Value, method: &str, params: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params,
    })
}

pub fn modern_meta() -> Value {
    json!({
        PROTOCOL_VERSION_META_KEY: MODERN_PROTOCOL_VERSION,
        CLIENT_CAPABILITIES_META_KEY: {},
        CLIENT_INFO_META_KEY: { "name": "dao-memory-mcp-test", "version": "1" },
    })
}

pub fn modern_request(id: i64, method: &str, mut params: Value) -> Value {
    let object = params
        .as_object_mut()
        .expect("modern params must be an object");
    object.insert("_meta".to_owned(), modern_meta());
    rpc_request(Value::from(id), method, params)
}

pub fn modern_discover_request(id: i64) -> Value {
    modern_request(id, "server/discover", json!({}))
}

pub fn modern_call_tool_request(id: i64, name: &str, arguments: Value) -> Value {
    modern_request(
        id,
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    )
}

pub fn initialize(server: &mut MemoryMcpServer) -> Value {
    server
        .handle_message(&initialize_request(1, "2025-06-18"))
        .expect("initialize response")
}

pub fn initialized(server: &mut MemoryMcpServer) {
    let response = initialize(server);
    assert_eq!(response["result"]["protocolVersion"], "2025-06-18");
}

pub fn call_tool_request(id: i64, name: &str, arguments: Value) -> Value {
    rpc_request(
        Value::from(id),
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    )
}

pub fn call_tool(server: &mut MemoryMcpServer, name: &str, arguments: Value) -> Value {
    initialize(server);
    let response = server
        .handle_message(&call_tool_request(9, name, arguments))
        .expect("tools/call response");
    response["result"].clone()
}

pub fn result_text(result: &Value) -> String {
    result["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

pub fn response_result_text(response: &Value) -> String {
    response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

pub fn error_code(response: &Value) -> Option<i64> {
    response["error"]["code"].as_i64()
}

pub fn memory_hit() -> ColdHit {
    ColdHit {
        doc_key: "mem:rev-2".to_owned(),
        doc_type: ColdDocType::Memory,
        score: 1.5,
        generation: 3,
        memory_id: Some("mem-2".to_owned()),
        revision_id: Some("rev-2".to_owned()),
        root_status: Some(ColdRootStatus::Active),
        kind: Some("observation".to_owned()),
        authority: Some("authoritative".to_owned()),
        subject_id: Some("desk".to_owned()),
        facet_id: Some("color".to_owned()),
        object_type: None,
        observed_at: Some(1000),
        session_id: None,
        seq: None,
        event_type: None,
        event_time: None,
        excerpt: "black desk".to_owned(),
        evidence: ColdEvidence::NotSession,
    }
}

pub fn session_hit() -> ColdHit {
    ColdHit {
        doc_key: "evt:s1:2".to_owned(),
        doc_type: ColdDocType::Session,
        score: 1.0,
        generation: 3,
        memory_id: None,
        revision_id: None,
        root_status: None,
        kind: None,
        authority: None,
        subject_id: None,
        facet_id: None,
        object_type: None,
        observed_at: None,
        session_id: Some("s1".to_owned()),
        seq: Some(2),
        event_type: Some("message".to_owned()),
        event_time: Some(1000),
        excerpt: "session secret".to_owned(),
        evidence: ColdEvidence::Unavailable,
    }
}

pub fn cold_result(hits: Vec<ColdHit>) -> ColdSearchResult {
    let total = hits.len();
    ColdSearchResult {
        hits,
        generation: 3,
        total,
        took_ms: 1,
    }
}

pub struct RecordingCold {
    pub requests: Rc<RefCell<Vec<ColdSearchRequest>>>,
    pub result: Result<ColdSearchResult, String>,
}

impl RecordingCold {
    pub fn ok(hits: Vec<ColdHit>) -> (Self, Rc<RefCell<Vec<ColdSearchRequest>>>) {
        let requests = Rc::new(RefCell::new(Vec::new()));
        (
            Self {
                requests: requests.clone(),
                result: Ok(cold_result(hits)),
            },
            requests,
        )
    }

    pub fn error(code: &str) -> (Self, Rc<RefCell<Vec<ColdSearchRequest>>>) {
        let requests = Rc::new(RefCell::new(Vec::new()));
        (
            Self {
                requests: requests.clone(),
                result: Err(code.to_owned()),
            },
            requests,
        )
    }
}

impl ColdIndexSearch for RecordingCold {
    fn search(&mut self, request: &ColdSearchRequest) -> Result<ColdSearchResult, String> {
        self.requests.borrow_mut().push(request.clone());
        self.result.clone()
    }
}

pub fn cold_dependencies(cold: RecordingCold) -> ToolDependencies {
    ToolDependencies::default().with_cold_index(Box::new(cold))
}

pub fn tool_names() -> Vec<&'static str> {
    MCP_TOOL_NAMES.to_vec()
}

pub fn default_session() -> ToolSession {
    ToolSession::default()
}
