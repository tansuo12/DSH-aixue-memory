// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod mcp_support;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use dao_memory::ToolDependencies;
use dao_memory::mcp::{
    CLIENT_CAPABILITIES_META_KEY, CLIENT_INFO_META_KEY, JSONRPC_INVALID_PARAMS,
    JSONRPC_INVALID_REQUEST, JSONRPC_METHOD_NOT_FOUND, JSONRPC_PARSE_ERROR,
    JSONRPC_SERVER_NOT_INITIALIZED, JSONRPC_UNSUPPORTED_PROTOCOL_VERSION, LATEST_PROTOCOL_VERSION,
    MCP_INSTRUCTIONS, MCP_SERVER_NAME, MCP_TOOL_NAMES, MODERN_PROTOCOL_VERSION,
    MODERN_PROTOCOL_VERSIONS, McpServerOptions, MemoryMcpServer, PROTOCOL_VERSION_META_KEY,
    SERVER_INFO_META_KEY,
};
use serde_json::{Value, json};

use mcp_support::*;

fn serve_input(
    server: &mut MemoryMcpServer,
    input: &str,
) -> (Vec<Value>, Vec<u8>, Vec<u8>, io::Result<()>) {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let result = server.serve(
        io::Cursor::new(input.as_bytes().to_vec()),
        &mut out,
        &mut err,
    );
    let text = String::from_utf8(out.clone()).expect("stdout utf-8");
    let lines = text
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("stdout frame must be json"))
        .collect();
    (lines, out, err, result)
}

fn server_with_limit(max_request_bytes: usize) -> MemoryMcpServer {
    let (store, _state) = TestStore::new();
    let registry = mcp_config()
        .build_registry(Box::new(store), ToolDependencies::default())
        .expect("registry");
    MemoryMcpServer::with_options(
        registry,
        McpServerOptions {
            version: TEST_VERSION.to_owned(),
            max_request_bytes,
        },
    )
}

#[test]
fn initialize_negotiates_versions_and_reports_capabilities() {
    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());

    let before = server
        .handle_message(&rpc_request(Value::from(1), "tools/list", json!({})))
        .expect("pre-init error");
    assert_eq!(error_code(&before), Some(JSONRPC_SERVER_NOT_INITIALIZED));
    assert_eq!(server.is_initialized(), false);

    let ping = server
        .handle_message(&rpc_request(Value::from(2), "ping", json!({})))
        .expect("ping before initialize");
    assert_eq!(ping["result"], json!({}));

    let response = server
        .handle_message(&initialize_request(3, "2024-11-05"))
        .expect("initialize response");
    assert_eq!(response["jsonrpc"], "2.0");
    assert_eq!(response["id"], 3);
    assert_eq!(response["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(
        response["result"]["capabilities"],
        json!({ "tools": { "listChanged": false } })
    );
    assert_eq!(response["result"]["serverInfo"]["name"], MCP_SERVER_NAME);
    assert_eq!(response["result"]["serverInfo"]["version"], TEST_VERSION);
    assert_eq!(response["result"]["instructions"], MCP_INSTRUCTIONS);
    assert_eq!(server.is_initialized(), true);

    let notification = server.handle_message(&json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized",
    }));
    assert!(notification.is_none());
    assert!(server.is_initialized());

    let (store, _state) = TestStore::new();
    let mut unknown = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let future = unknown
        .handle_message(&initialize_request(1, "2099-01-01"))
        .expect("future version response");
    assert_eq!(future["result"]["protocolVersion"], LATEST_PROTOCOL_VERSION);

    let (store, _state) = TestStore::new();
    let mut missing = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let invalid = missing
        .handle_message(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        }))
        .expect("invalid initialize");
    assert_eq!(error_code(&invalid), Some(JSONRPC_INVALID_PARAMS));
    let non_object = missing
        .handle_message(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "initialize",
            "params": []
        }))
        .expect("invalid initialize params");
    assert_eq!(error_code(&non_object), Some(JSONRPC_INVALID_PARAMS));
    let wrong_type = missing
        .handle_message(&json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "initialize",
            "params": { "protocolVersion": 7 }
        }))
        .expect("invalid protocolVersion");
    assert_eq!(error_code(&wrong_type), Some(JSONRPC_INVALID_PARAMS));
    assert_eq!(missing.is_initialized(), false);
    assert!(
        missing
            .handle_message(&rpc_request(Value::from(4), "tools/list", json!({})))
            .is_some_and(|response| error_code(&response) == Some(JSONRPC_SERVER_NOT_INITIALIZED))
    );
}

#[test]
fn handshake_state_machine_requires_successful_initialize() {
    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());

    let early_notification = server
        .handle_message(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized",
        }))
        .expect("pre-init notification must be rejected");
    assert_eq!(
        error_code(&early_notification),
        Some(JSONRPC_SERVER_NOT_INITIALIZED)
    );
    assert_eq!(early_notification["id"], Value::Null);
    assert!(!server.is_initialized());

    let listed = server
        .handle_message(&rpc_request(Value::from(1), "tools/list", json!({})))
        .expect("pre-init tools/list error");
    assert_eq!(error_code(&listed), Some(JSONRPC_SERVER_NOT_INITIALIZED));
    let call = server
        .handle_message(&call_tool_request(
            2,
            "dao_memory_search",
            json!({"query": "desk"}),
        ))
        .expect("pre-init tools/call error");
    assert_eq!(error_code(&call), Some(JSONRPC_SERVER_NOT_INITIALIZED));
    assert!(!server.is_initialized());

    let initialized = server
        .handle_message(&initialize_request(3, "2025-06-18"))
        .expect("initialize result");
    assert_eq!(initialized["result"]["protocolVersion"], "2025-06-18");
    assert!(server.is_initialized());
    assert!(
        server
            .handle_message(&json!({
                "jsonrpc": "2.0",
                "method": "notifications/initialized",
            }))
            .is_none()
    );
    assert!(server.is_initialized());

    let listed = server
        .handle_message(&rpc_request(Value::from(4), "tools/list", json!({})))
        .expect("tools/list after handshake");
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 12);
    let call = server
        .handle_message(&call_tool_request(
            5,
            "dao_memory_search",
            json!({"query": "desk"}),
        ))
        .expect("tools/call after handshake");
    assert_eq!(response_result_text(&call), "no matching memory");

    let duplicate = server
        .handle_message(&initialize_request(6, "2024-11-05"))
        .expect("duplicate initialize error");
    assert_eq!(error_code(&duplicate), Some(JSONRPC_INVALID_REQUEST));
    assert_eq!(duplicate["error"]["message"], "Server already initialized");
    assert!(server.is_initialized());
    let listed = server
        .handle_message(&rpc_request(Value::from(7), "tools/list", json!({})))
        .expect("tools/list after duplicate initialize");
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 12);

    let (store, _state) = TestStore::new();
    let mut retry = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let failed = retry
        .handle_message(&json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "initialize",
            "params": {},
        }))
        .expect("failed initialize");
    assert_eq!(error_code(&failed), Some(JSONRPC_INVALID_PARAMS));
    assert!(!retry.is_initialized());
    let still_early = retry
        .handle_message(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized",
        }))
        .expect("notification after failed initialize");
    assert_eq!(
        error_code(&still_early),
        Some(JSONRPC_SERVER_NOT_INITIALIZED)
    );
    assert!(!retry.is_initialized());
    let retried = retry
        .handle_message(&initialize_request(11, "2024-11-05"))
        .expect("retry initialize result");
    assert_eq!(retried["result"]["protocolVersion"], "2024-11-05");
    assert!(retry.is_initialized());

    let (store, _state) = TestStore::new();
    let mut notification_initialize = mcp_server(store, &mcp_config(), ToolDependencies::default());
    assert!(
        notification_initialize
            .handle_message(&json!({
                "jsonrpc": "2.0",
                "method": "initialize",
                "params": { "protocolVersion": "2025-06-18" },
            }))
            .is_none()
    );
    assert!(!notification_initialize.is_initialized());
    let request_initialize = notification_initialize
        .handle_message(&initialize_request(1, "2025-06-18"))
        .expect("request initialize after notification initialize");
    assert_eq!(
        request_initialize["result"]["protocolVersion"],
        "2025-06-18"
    );

    let (store, _state) = TestStore::new();
    let mut negotiated = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let future = negotiated
        .handle_message(&initialize_request(1, "2099-01-01"))
        .expect("negotiated initialize result");
    assert_eq!(future["result"]["protocolVersion"], LATEST_PROTOCOL_VERSION);
    assert!(negotiated.is_initialized());
    let listed = negotiated
        .handle_message(&rpc_request(Value::from(2), "tools/list", json!({})))
        .expect("tools/list after negotiated initialize");
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 12);
}

#[test]
fn malformed_frames_and_unknown_methods_keep_connection_alive() {
    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let mut input = String::new();
    input.push_str("{not json\n");
    input.push_str("[]\n");
    input.push_str("{\"id\":\"missing-jsonrpc\",\"method\":\"initialize\"}\n");
    input.push_str("{\"jsonrpc\":\"2.0\",\"id\":{},\"method\":\"ping\"}\n");
    input.push_str("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n");
    input.push_str(&initialize_request(2, "2025-03-26").to_string());
    input.push('\n');
    input.push_str("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n");
    input.push_str(&rpc_request(Value::from(3), "tools/list", json!({})).to_string());
    input.push('\n');
    input.push_str(&rpc_request(Value::from(4), "nope/method", json!({})).to_string());
    input.push('\n');
    input.push_str(&rpc_request(Value::from(5), "tools/call", json!([])).to_string());
    input.push('\n');
    input.push_str(&rpc_request(Value::from(6), "tools/call", json!({})).to_string());
    input.push('\n');
    input.push_str(
        &rpc_request(
            Value::from(7),
            "tools/call",
            json!({ "name": "dao_memory_search", "arguments": [] }),
        )
        .to_string(),
    );
    input.push('\n');
    input.push_str(
        &rpc_request(
            Value::from(8),
            "tools/call",
            json!({ "name": "dao_memory_search", "arguments": { "query": "desk" } }),
        )
        .to_string(),
    );
    input.push('\n');

    let (responses, out, err, result) = serve_input(&mut server, &input);
    result.expect("serve succeeds");
    assert_eq!(responses.len(), 12);
    assert_eq!(error_code(&responses[0]), Some(JSONRPC_PARSE_ERROR));
    assert_eq!(responses[0]["id"], Value::Null);
    assert_eq!(error_code(&responses[1]), Some(JSONRPC_INVALID_REQUEST));
    assert_eq!(error_code(&responses[2]), Some(JSONRPC_INVALID_REQUEST));
    assert_eq!(responses[2]["id"], "missing-jsonrpc");
    assert_eq!(error_code(&responses[3]), Some(JSONRPC_INVALID_REQUEST));
    assert_eq!(responses[3]["id"], Value::Null);
    assert_eq!(error_code(&responses[4]), Some(JSONRPC_INVALID_PARAMS));
    assert_eq!(responses[5]["id"], 2);
    assert_eq!(responses[5]["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(responses[6]["id"], 3);
    assert_eq!(
        responses[6]["result"]["tools"].as_array().unwrap().len(),
        12
    );
    assert_eq!(error_code(&responses[7]), Some(JSONRPC_METHOD_NOT_FOUND));
    assert_eq!(error_code(&responses[8]), Some(JSONRPC_INVALID_PARAMS));
    assert_eq!(error_code(&responses[9]), Some(JSONRPC_INVALID_PARAMS));
    assert_eq!(error_code(&responses[10]), Some(JSONRPC_INVALID_PARAMS));
    assert_eq!(responses[11]["id"], 8);
    assert_eq!(response_result_text(&responses[11]), "no matching memory");
    let stderr = String::from_utf8(err).unwrap();
    assert!(stderr.contains("malformed JSON-RPC frame"));
    assert!(!stderr.contains("not valid UTF-8"));
    let stdout = String::from_utf8(out).unwrap();
    assert!(stdout.lines().all(|line| line.starts_with('{')));
    assert!(!stdout.contains("mcp:"));
}

#[test]
fn non_utf8_frame_returns_parse_error_without_panicking() {
    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let mut input = Vec::new();
    input.extend_from_slice(&[0xff, 0xfe, b'\n']);
    input.extend_from_slice(initialize_request(1, "2025-06-18").to_string().as_bytes());
    input.push(b'\n');
    let mut out = Vec::new();
    let mut err = Vec::new();
    server
        .serve(io::Cursor::new(input), &mut out, &mut err)
        .expect("serve succeeds");
    let lines: Vec<Value> = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(error_code(&lines[0]), Some(JSONRPC_PARSE_ERROR));
    assert_eq!(lines[1]["id"], 1);
    assert!(String::from_utf8(err).unwrap().contains("not valid UTF-8"));
}

#[test]
fn oversized_frame_is_bounded_drained_and_connection_survives() {
    let mut server = server_with_limit(160);
    let mut long_query = String::new();
    long_query.push_str(&"x".repeat(300));
    let oversized = rpc_request(
        Value::from(1),
        "tools/call",
        json!({
            "name": "dao_memory_search",
            "arguments": { "query": long_query, "secret": "SECRET_TOKEN_OVERSIZE" }
        }),
    )
    .to_string();
    assert!(oversized.len() > 160);
    let initialize = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "initialize",
        "params": { "protocolVersion": "2025-06-18" }
    })
    .to_string();
    let call = rpc_request(
        Value::from(3),
        "tools/call",
        json!({ "name": "dao_memory_search", "arguments": { "query": "x" } }),
    )
    .to_string();
    assert!(initialize.len() <= 160);
    assert!(call.len() <= 160);
    let input = format!("{oversized}\n{initialize}\n{call}\n");
    let (responses, out, err, result) = serve_input(&mut server, &input);
    result.expect("serve succeeds");
    assert_eq!(responses.len(), 3);
    assert_eq!(error_code(&responses[0]), Some(JSONRPC_INVALID_REQUEST));
    assert_eq!(responses[0]["id"], Value::Null);
    assert_eq!(responses[0]["error"]["message"], "Request too large");
    assert_eq!(responses[1]["id"], 2);
    assert_eq!(response_result_text(&responses[2]), "no matching memory");
    let stderr = String::from_utf8(err).unwrap();
    assert!(stderr.contains("exceeds 160 bytes"));
    assert!(!stderr.contains("SECRET_TOKEN_OVERSIZE"));
    assert!(
        !String::from_utf8(out)
            .unwrap()
            .contains("SECRET_TOKEN_OVERSIZE")
    );
}

#[test]
fn serve_accepts_crlf_and_eof_without_trailing_newline() {
    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let request = initialize_request(1, "2025-06-18").to_string();
    let input = format!("{request}\r\n");
    let (responses, _out, _err, result) = serve_input(&mut server, &input);
    result.expect("serve succeeds");
    assert_eq!(responses.len(), 1);
    assert_eq!(responses[0]["id"], 1);

    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let request = initialize_request(2, "2025-06-18").to_string();
    let (responses, _out, _err, result) = serve_input(&mut server, &request);
    result.expect("serve succeeds");
    assert_eq!(responses.len(), 1);
    assert_eq!(responses[0]["id"], 2);

    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let (responses, out, err, result) = serve_input(&mut server, "");
    result.expect("empty input EOF");
    assert!(responses.is_empty());
    assert!(out.is_empty());
    assert!(err.is_empty());
}

#[test]
fn pipelined_frames_and_concurrent_servers_stay_consistent() {
    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let mut input = format!("{}\n", initialize_request(1, "2025-06-18"));
    for id in 2..=21 {
        input.push_str(&format!(
            "{}\n",
            call_tool_request(id, "dao_memory_search", json!({"query": "desk"}))
        ));
    }
    for _ in 0..5 {
        input.push_str("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n");
    }
    for id in 22..=26 {
        input.push_str(&format!(
            "{}\n",
            rpc_request(Value::from(id), "tools/list", json!({}))
        ));
    }
    let (responses, _out, _err, result) = serve_input(&mut server, &input);
    result.expect("pipelined serve");
    assert_eq!(responses.len(), 26);
    for (index, response) in responses.iter().enumerate() {
        let expected_id = index + 1;
        assert_eq!(response["id"], expected_id);
        if index == 0 {
            assert_eq!(response["result"]["protocolVersion"], "2025-06-18");
        } else if index < 21 {
            assert_eq!(response_result_text(response), "no matching memory");
        } else {
            assert_eq!(response["result"]["tools"].as_array().unwrap().len(), 12);
        }
    }

    let handles: Vec<_> = (0..4)
        .map(|_| {
            thread::spawn(|| {
                let (store, _state) = TestStore::new();
                let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());
                let mut input = format!("{}\n", initialize_request(1, "2025-06-18"));
                for id in 2..=21 {
                    input.push_str(&format!(
                        "{}\n",
                        call_tool_request(id, "dao_memory_search", json!({"query": "desk"}))
                    ));
                }
                let (responses, _out, _err, result) = serve_input(&mut server, &input);
                result.expect("thread serve");
                responses
                    .into_iter()
                    .map(|response| {
                        (
                            response["id"].as_i64().unwrap_or(-1),
                            response_result_text(&response),
                        )
                    })
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    for handle in handles {
        let responses = handle.join().expect("thread join");
        assert_eq!(responses.len(), 21);
        for (index, (id, text)) in responses.into_iter().enumerate() {
            assert_eq!(id, (index + 1) as i64);
            if index > 0 {
                assert_eq!(text, "no matching memory");
            }
        }
    }
}

fn write_binary_config(root: &Path) -> PathBuf {
    let cold = root.join("cold.sqlite");
    let config = json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "toolsEnabled": true,
                "scope": {
                    "tenantId": "local",
                    "workspaceId": "workspace",
                    "ownerId": "host"
                }
            },
            "dao-memory-cold": { "path": cold.to_string_lossy() },
            "dao-memory-mcp": {
                "scope": {
                    "tenantId": "local",
                    "workspaceId": "workspace",
                    "ownerId": "host"
                }
            }
        }
    });
    let path = root.join("config.json");
    fs::write(&path, config.to_string()).expect("write config");
    path
}

fn binary_args(config: &Path, root: &Path) -> Vec<String> {
    vec![
        "--config".to_owned(),
        config.to_string_lossy().into_owned(),
        "--ledger".to_owned(),
        root.join("ledger.sqlite").to_string_lossy().into_owned(),
        "--cold".to_owned(),
        root.join("cold.sqlite").to_string_lossy().into_owned(),
        "--vector-index".to_owned(),
        root.join("vectors.json").to_string_lossy().into_owned(),
        "--alias-vector-index".to_owned(),
        root.join("alias-vectors.json")
            .to_string_lossy()
            .into_owned(),
    ]
}

#[test]
fn binary_dao_mcp_keeps_stdout_pure_and_exits_on_eof() {
    let binary = env!("CARGO_BIN_EXE_dao-mcp");
    let root = temp_dir("binary-mcp-stdio");
    let config = write_binary_config(&root);
    let args = binary_args(&config, &root);
    let mut input = String::new();
    input.push_str(&initialize_request(1, "2025-06-18").to_string());
    input.push('\n');
    input.push_str(&rpc_request(Value::from(2), "tools/list", json!({})).to_string());
    input.push('\n');
    input
        .push_str(&call_tool_request(3, "dao_memory_search", json!({"query": "desk"})).to_string());
    input.push('\n');
    input.push_str("{not json SECRET_TOKEN_BINARY\n");
    let oversized = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":99,\"method\":\"tools/list\",\"params\":{{\"pad\":\"{}\"}}}}\n",
        "x".repeat(1_048_600)
    );
    input.push_str(&oversized);
    input.push_str(
        &call_tool_request(4, "dao_memory_search", json!({"query": "after"})).to_string(),
    );
    input.push('\n');

    let mut child = Command::new(binary)
        .args(&args)
        .env("DSH_MEMORY_TENANT", "local")
        .env("DSH_MEMORY_WORKSPACE", "workspace")
        .env("DSH_MEMORY_OWNER", "host")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn dao-mcp");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait dao-mcp");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout utf-8");
    let stderr = String::from_utf8(output.stderr).expect("stderr utf-8");
    assert!(!stdout.contains("SECRET_TOKEN_BINARY"));
    assert!(!stdout.contains("mcp:"));
    assert!(!stderr.contains("SECRET_TOKEN_BINARY"));
    let responses: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("stdout frame json"))
        .collect();
    assert_eq!(responses.len(), 6);
    for response in &responses {
        assert_eq!(response["jsonrpc"], "2.0");
    }
    assert_eq!(responses[0]["id"], 1);
    assert_eq!(responses[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(responses[1]["id"], 2);
    assert_eq!(
        responses[1]["result"]["tools"].as_array().unwrap().len(),
        12
    );
    assert_eq!(responses[2]["id"], 3);
    assert_eq!(response_result_text(&responses[2]), "no matching memory");
    assert_eq!(error_code(&responses[3]), Some(JSONRPC_PARSE_ERROR));
    assert_eq!(error_code(&responses[4]), Some(JSONRPC_INVALID_REQUEST));
    assert_eq!(responses[4]["error"]["message"], "Request too large");
    assert_eq!(responses[5]["id"], 4);
    assert_eq!(response_result_text(&responses[5]), "no matching memory");
    assert!(stderr.contains("malformed JSON-RPC frame"));
    assert!(stderr.contains("exceeds 1048576 bytes"));

    let empty = Command::new(binary)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn empty dao-mcp");
    let mut empty = empty;
    drop(empty.stdin.take());
    let output = empty.wait_with_output().expect("wait empty dao-mcp");
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn binary_reports_startup_failure_on_stderr_only() {
    let binary = env!("CARGO_BIN_EXE_dao-mcp");
    let root = temp_dir("binary-startup");
    let config = write_binary_config(&root);
    let cold = root.join("cold.sqlite");
    let vectors = root.join("vectors.json");
    let alias_vectors = root.join("alias-vectors.json");
    let blocker = root.join("not-a-directory");
    std::fs::write(&blocker, b"x").expect("write blocker");
    let ledger_path = blocker.join("nested").join("ledger.sqlite");
    let ledger_path_text = ledger_path.to_string_lossy().into_owned();
    let output = Command::new(binary)
        .arg("--config")
        .arg(&config)
        .arg("--ledger")
        .arg(&ledger_path)
        .arg("--cold")
        .arg(&cold)
        .arg("--vector-index")
        .arg(&vectors)
        .arg("--alias-vector-index")
        .arg(&alias_vectors)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run dao-mcp");
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("dsh: MCP startup failed:"));
    assert!(stderr.contains("configured ledger path is not an openable database file"));
    assert!(!stderr.contains(&ledger_path_text));
    assert!(!stderr.contains(&blocker.to_string_lossy().into_owned()));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn binary_directory_ledger_path_does_not_echo_absolute_path() {
    let binary = env!("CARGO_BIN_EXE_dao-mcp");
    let root = temp_dir("binary-directory-ledger");
    let config = write_binary_config(&root);
    let cold = root.join("cold.sqlite");
    let vectors = root.join("vectors.json");
    let alias_vectors = root.join("alias-vectors.json");
    let directory_path = root.to_string_lossy().into_owned();
    assert!(root.is_dir());
    let output = Command::new(binary)
        .arg("--config")
        .arg(&config)
        .arg("--ledger")
        .arg(&root)
        .arg("--cold")
        .arg(&cold)
        .arg("--vector-index")
        .arg(&vectors)
        .arg("--alias-vector-index")
        .arg(&alias_vectors)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run dao-mcp");
    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("dsh: MCP startup failed:"));
    assert!(stderr.contains("configured ledger path is not an openable database file"));
    assert!(!stderr.contains(&directory_path));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn modern_discover_lists_full_registry_with_envelope_result_and_cache_fields() {
    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());
    assert!(!server.is_initialized());

    let discover = server
        .handle_message(&modern_discover_request(1))
        .expect("discover response");
    assert_eq!(error_code(&discover), None);
    let result = &discover["result"];
    assert_eq!(result["resultType"], "complete");
    assert_eq!(
        result["_meta"][SERVER_INFO_META_KEY]["name"],
        MCP_SERVER_NAME
    );
    assert_eq!(
        result["_meta"][SERVER_INFO_META_KEY]["version"],
        TEST_VERSION
    );
    assert_eq!(result["supportedVersions"], json!(MODERN_PROTOCOL_VERSIONS));
    assert_eq!(result["capabilities"]["tools"]["listChanged"], false);
    assert_eq!(result["instructions"], MCP_INSTRUCTIONS);
    assert_eq!(result["ttlMs"], 0);
    assert_eq!(result["cacheScope"], "private");
    assert!(server.is_initialized());

    let listed = server
        .handle_message(&modern_request(2, "tools/list", json!({})))
        .expect("modern tools/list");
    assert_eq!(error_code(&listed), None);
    assert_eq!(listed["result"]["resultType"], "complete");
    assert_eq!(
        listed["result"]["_meta"][SERVER_INFO_META_KEY]["name"],
        MCP_SERVER_NAME
    );
    assert_eq!(listed["result"]["ttlMs"], 0);
    assert_eq!(listed["result"]["cacheScope"], "private");
    let tools = listed["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), MCP_TOOL_NAMES.len());
    let mut names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().expect("tool name"))
        .collect();
    names.sort_unstable();
    let mut expected = MCP_TOOL_NAMES.to_vec();
    expected.sort_unstable();
    assert_eq!(names, expected);

    let ping = server
        .handle_message(&modern_request(3, "ping", json!({})))
        .expect("modern ping");
    assert_eq!(error_code(&ping), None);
    assert_eq!(ping["result"]["resultType"], "complete");
    assert!(ping["result"].get("ttlMs").is_none());
    assert!(ping["result"].get("cacheScope").is_none());

    let call = server
        .handle_message(&modern_call_tool_request(
            4,
            "dao_memory_search",
            json!({"query": "desk"}),
        ))
        .expect("modern tools/call");
    assert_eq!(error_code(&call), None);
    assert_eq!(call["result"]["resultType"], "complete");
    assert_eq!(
        call["result"]["_meta"][SERVER_INFO_META_KEY]["name"],
        MCP_SERVER_NAME
    );
    assert!(call["result"].get("ttlMs").is_none());
    assert_eq!(response_result_text(&call), "no matching memory");

    let unknown = server
        .handle_message(&modern_request(5, "does/not/exist", json!({})))
        .expect("unknown modern method");
    assert_eq!(error_code(&unknown), Some(JSONRPC_METHOD_NOT_FOUND));
}

#[test]
fn modern_envelope_validation_and_protocol_pinning() {
    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());

    let invalid_cases = [
        (
            json!({ PROTOCOL_VERSION_META_KEY: MODERN_PROTOCOL_VERSION }),
            CLIENT_CAPABILITIES_META_KEY,
            "missing",
        ),
        (
            json!({
                PROTOCOL_VERSION_META_KEY: 1,
                CLIENT_CAPABILITIES_META_KEY: {},
            }),
            PROTOCOL_VERSION_META_KEY,
            "expected string",
        ),
        (
            json!({
                PROTOCOL_VERSION_META_KEY: MODERN_PROTOCOL_VERSION,
                CLIENT_CAPABILITIES_META_KEY: [],
            }),
            CLIENT_CAPABILITIES_META_KEY,
            "expected object",
        ),
        (
            json!({
                PROTOCOL_VERSION_META_KEY: MODERN_PROTOCOL_VERSION,
                CLIENT_CAPABILITIES_META_KEY: {},
                "progressToken": {},
            }),
            "progressToken",
            "expected string or number",
        ),
        (
            json!({
                PROTOCOL_VERSION_META_KEY: MODERN_PROTOCOL_VERSION,
                CLIENT_CAPABILITIES_META_KEY: {},
                CLIENT_INFO_META_KEY: {},
            }),
            "clientInfo.name",
            "missing",
        ),
        (
            json!({
                PROTOCOL_VERSION_META_KEY: MODERN_PROTOCOL_VERSION,
                CLIENT_CAPABILITIES_META_KEY: {},
                CLIENT_INFO_META_KEY: { "name": "client" },
            }),
            "clientInfo.version",
            "missing",
        ),
        (
            json!({
                PROTOCOL_VERSION_META_KEY: MODERN_PROTOCOL_VERSION,
                CLIENT_CAPABILITIES_META_KEY: {},
                "io.modelcontextprotocol/logLevel": 3,
            }),
            "logLevel",
            "expected string",
        ),
    ];
    for (index, (meta, key, problem)) in invalid_cases.iter().enumerate() {
        let response = server
            .handle_message(&rpc_request(
                Value::from(index as i64),
                "tools/list",
                json!({ "_meta": meta }),
            ))
            .expect("invalid envelope response");
        assert_eq!(error_code(&response), Some(JSONRPC_INVALID_PARAMS));
        assert_eq!(response["error"]["data"]["envelope"]["key"], *key);
        assert_eq!(response["error"]["data"]["envelope"]["problem"], *problem);
        let message = response["error"]["message"].as_str().unwrap();
        assert!(message.contains(&format!(
            "Invalid _meta envelope for protocol revision {MODERN_PROTOCOL_VERSION}: {key}: {problem}"
        )));
        assert!(
            !server.is_initialized(),
            "invalid envelope must not pin modern era"
        );
    }

    let mut future_meta = modern_meta();
    future_meta[PROTOCOL_VERSION_META_KEY] = json!("2099-01-01");
    let future = server
        .handle_message(&rpc_request(
            Value::from(20),
            "tools/list",
            json!({ "_meta": future_meta }),
        ))
        .expect("unsupported version response");
    assert_eq!(
        error_code(&future),
        Some(JSONRPC_UNSUPPORTED_PROTOCOL_VERSION)
    );
    assert_eq!(
        future["error"]["message"],
        "Unsupported protocol version: 2099-01-01"
    );
    assert_eq!(future["error"]["data"]["requested"], "2099-01-01");
    assert_eq!(
        future["error"]["data"]["supported"],
        json!(MODERN_PROTOCOL_VERSIONS)
    );
    assert!(!server.is_initialized());
    let still_legacy = server
        .handle_message(&rpc_request(Value::from(21), "tools/list", json!({})))
        .expect("uninitialized legacy request");
    assert_eq!(
        error_code(&still_legacy),
        Some(JSONRPC_SERVER_NOT_INITIALIZED)
    );

    let discover = server
        .handle_message(&modern_discover_request(22))
        .expect("discover response");
    assert_eq!(error_code(&discover), None);
    assert!(server.is_initialized());

    let missing = server
        .handle_message(&rpc_request(Value::from(23), "tools/list", json!({})))
        .expect("missing envelope response");
    assert_eq!(error_code(&missing), Some(JSONRPC_INVALID_PARAMS));
    assert_eq!(
        missing["error"]["message"],
        format!(
            "Request is missing the required _meta envelope for protocol revision {MODERN_PROTOCOL_VERSION} ({PROTOCOL_VERSION_META_KEY}, {CLIENT_CAPABILITIES_META_KEY})"
        )
    );
    assert!(missing["error"].get("data").is_none());

    let malformed = server
        .handle_message(&rpc_request(
            Value::from(24),
            "tools/list",
            json!({ "_meta": { PROTOCOL_VERSION_META_KEY: MODERN_PROTOCOL_VERSION } }),
        ))
        .expect("malformed envelope response");
    assert_eq!(error_code(&malformed), Some(JSONRPC_INVALID_PARAMS));
    assert_eq!(
        malformed["error"]["message"],
        format!(
            "Invalid _meta envelope for protocol revision {MODERN_PROTOCOL_VERSION}: {CLIENT_CAPABILITIES_META_KEY}: missing"
        )
    );
    assert!(malformed["error"].get("data").is_none());

    let legacy_initialize = server
        .handle_message(&initialize_request(25, "2025-06-18"))
        .expect("modern-pinned initialize response");
    assert_eq!(
        error_code(&legacy_initialize),
        Some(JSONRPC_UNSUPPORTED_PROTOCOL_VERSION)
    );
    assert_eq!(
        legacy_initialize["error"]["message"],
        "Unsupported protocol version: 2025-06-18"
    );
    assert_eq!(
        legacy_initialize["error"]["data"]["requested"],
        "2025-06-18"
    );

    let bare_initialize = server
        .handle_message(&rpc_request(
            Value::from(26),
            "initialize",
            json!({ "capabilities": {}, "clientInfo": { "name": "c", "version": "1" } }),
        ))
        .expect("bare initialize response");
    assert_eq!(
        error_code(&bare_initialize),
        Some(JSONRPC_UNSUPPORTED_PROTOCOL_VERSION)
    );
    assert!(
        bare_initialize["error"]["message"]
            .as_str()
            .unwrap()
            .contains("did not name a protocol version")
    );
    assert_eq!(
        bare_initialize["error"]["data"]["supported"],
        json!(MODERN_PROTOCOL_VERSIONS)
    );

    let initialized_notification = json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized",
        "params": { "_meta": modern_meta() },
    });
    assert!(server.handle_message(&initialized_notification).is_none());
    let notification_without_envelope = json!({
        "jsonrpc": "2.0",
        "method": "notifications/progress",
        "params": {},
    });
    assert!(
        server
            .handle_message(&notification_without_envelope)
            .is_none()
    );
}

#[test]
fn legacy_and_modern_eras_negotiate_per_connection() {
    let (store, _state) = TestStore::new();
    let mut legacy = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let initialize = legacy
        .handle_message(&initialize_request(1, "2025-06-18"))
        .expect("legacy initialize");
    assert_eq!(initialize["result"]["protocolVersion"], "2025-06-18");
    assert!(initialize["result"].get("resultType").is_none());
    assert!(initialize["result"].get("ttlMs").is_none());
    let listed = legacy
        .handle_message(&rpc_request(Value::from(2), "tools/list", json!({})))
        .expect("legacy tools/list");
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 12);
    assert!(listed["result"].get("resultType").is_none());
    assert!(listed["result"].get("cacheScope").is_none());
    let modern_on_legacy = legacy
        .handle_message(&modern_discover_request(3))
        .expect("modern discover on legacy connection");
    assert_eq!(
        error_code(&modern_on_legacy),
        Some(JSONRPC_METHOD_NOT_FOUND)
    );

    let (store, _state) = TestStore::new();
    let mut modern = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let discover = modern
        .handle_message(&modern_discover_request(1))
        .expect("modern discover");
    assert_eq!(
        discover["result"]["supportedVersions"],
        json!([MODERN_PROTOCOL_VERSION])
    );
    let ping = modern
        .handle_message(&modern_request(2, "ping", json!({})))
        .expect("modern ping");
    assert_eq!(ping["result"]["resultType"], "complete");
}

#[test]
fn binary_dao_mcp_serves_modern_discover_without_initialize() {
    let binary = env!("CARGO_BIN_EXE_dao-mcp");
    let root = temp_dir("binary-mcp-modern");
    let config = write_binary_config(&root);
    let args = binary_args(&config, &root);
    let mut input = String::new();
    input.push_str(&modern_discover_request(1).to_string());
    input.push('\n');
    input.push_str(&modern_request(2, "tools/list", json!({})).to_string());
    input.push('\n');
    input.push_str(
        &modern_call_tool_request(3, "expand_summary", json!({"nodeId": "missing-node"}))
            .to_string(),
    );
    input.push('\n');
    input.push_str(&rpc_request(Value::from(4), "tools/list", json!({})).to_string());
    input.push('\n');

    let mut child = Command::new(binary)
        .args(&args)
        .env("DSH_MEMORY_TENANT", "local")
        .env("DSH_MEMORY_WORKSPACE", "workspace")
        .env("DSH_MEMORY_OWNER", "host")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn dao-mcp");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait dao-mcp");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout utf-8");
    let responses: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("stdout frame json"))
        .collect();
    assert_eq!(responses.len(), 4);
    assert_eq!(responses[0]["result"]["resultType"], "complete");
    assert_eq!(
        responses[0]["result"]["supportedVersions"],
        json!(MODERN_PROTOCOL_VERSIONS)
    );
    assert_eq!(
        responses[1]["result"]["tools"].as_array().unwrap().len(),
        12
    );
    assert_eq!(responses[2]["result"]["resultType"], "complete");
    assert!(response_result_text(&responses[2]).contains("MEMORY_NOT_FOUND"));
    assert_eq!(error_code(&responses[3]), Some(JSONRPC_INVALID_PARAMS));
    let _ = fs::remove_dir_all(root);
}
