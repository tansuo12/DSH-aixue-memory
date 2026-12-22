// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

#![cfg(unix)]

mod adapter_support;

use dao_plugin_sidecar::adapter::{PluginAdapter, RemoteBridge, SidecarSupervisor, SupervisorPolicy};
use serde_json::json;

use adapter_support::*;

#[cfg(unix)]
#[test]
fn remote_bridge_initializes_and_maps_sidecar_responses_and_errors() {
    let dir = temp_dir("bridge-real");
    let config_path = write_config(&dir, &base_config_value());
    let config = sidecar_config(&dir, Some(&config_path));
    let policy = SupervisorPolicy {
        startup_timeout_ms: 5_000,
        shutdown_timeout_ms: 2_000,
        max_restarts: 0,
        restart_backoff_ms: 0,
        poll_interval_ms: 10,
    };
    let mut supervisor = SidecarSupervisor::new(sidecar_bin().into(), config, policy).unwrap();
    let mut bridge = supervisor.start().unwrap();
    let info = bridge.initialize_info().unwrap();
    assert_eq!(info.protocol_version, "1.0");
    assert!(bridge.is_initialized());

    let ping = bridge.call("ping", None);
    assert!(ping.is_ok());
    assert_eq!(ping.value().unwrap()["pong"], true);
    assert_eq!(
        ping.to_remote_result_json(),
        json!({"ok": true, "value": {"pong": true, "protocolVersion": "1.0"}})
    );

    let status = bridge.call("status/get", Some(json!({})));
    let status_value = status.value().expect("status/get ok");
    assert_eq!(status_value["protocol"], "dsh-dao-sidecar");
    assert_eq!(status_value["protocolVersion"], "1.0");
    assert_eq!(status_value["transport"], "unix");

    let tools = bridge.call("tools/list", Some(json!({})));
    assert_eq!(tools.value().unwrap()["registeredCount"], 12);
    assert_eq!(tools.value().unwrap()["exposedCount"], 7);

    // 未在 SIDECAR_METHODS 中的 UI 方法由桥本地拒绝（不发送到 sidecar）。
    let unsupported = bridge.call("daoMemoryPanel.list", None);
    assert_eq!(unsupported.code(), Some("MEMORY_INPUT_INVALID"));
    assert_eq!(
        unsupported.to_remote_result_json(),
        json!({"ok": false, "error": {"code": "MEMORY_INPUT_INVALID"}})
    );
    assert_eq!(
        unsupported.to_panel_json(),
        json!({"ok": false, "code": "MEMORY_INPUT_INVALID"})
    );

    // 领域错误保留 error.data.code（既有稳定码）。
    let unknown_tool = bridge.call(
        "tools/call",
        Some(json!({"name": "no_such_tool", "arguments": {}})),
    );
    assert_eq!(unknown_tool.code(), Some("MEMORY_INPUT_INVALID"));
    let p2_disabled = bridge.call("admin/p2/status", Some(json!({})));
    assert_eq!(p2_disabled.code(), Some("MEMORY_DISABLED"));
    assert_eq!(
        p2_disabled.to_panel_json(),
        json!({"ok": false, "code": "MEMORY_DISABLED"})
    );

    bridge.shutdown().unwrap();
    let exit = supervisor.stop_child(3_000).unwrap();
    assert!(exit.success);
    assert_eq!(exit.stdout_bytes, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn adapter_remote_call_returns_panel_unavailable_before_start_and_after_degrade() {
    let dir = temp_dir("bridge-adapter-refusal");
    let config_path = write_config(&dir, &base_config_value());
    let mut options = adapter_options(&dir, &config_path);
    options.policy = SupervisorPolicy {
        startup_timeout_ms: 5_000,
        shutdown_timeout_ms: 2_000,
        max_restarts: 0,
        restart_backoff_ms: 0,
        poll_interval_ms: 10,
    };
    let mut adapter = PluginAdapter::new(options).unwrap();
    adapter.apply().unwrap();
    let before = adapter.remote_call("ping", None);
    assert_eq!(before.code(), Some("MEMORY_PANEL_UNAVAILABLE"));

    adapter.start().unwrap();
    assert!(adapter.remote_call("ping", None).is_ok());
    adapter.force_kill_sidecar();
    let tick = poll_until(
        &mut adapter,
        1_000,
        std::time::Duration::from_secs(3),
        "degradation after kill",
        |tick| tick.degraded.is_some(),
    );
    assert_eq!(
        tick.degraded,
        Some(dao_plugin_sidecar::adapter::DegradeReason::SidecarRestartExhausted)
    );
    let after = adapter.remote_call("ping", None);
    assert_eq!(after.code(), Some("MEMORY_PANEL_UNAVAILABLE"));
    adapter.stop().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
mod fake_server {
    use std::io::BufReader;
    use std::os::unix::net::UnixListener;
    use std::path::PathBuf;
    use std::thread::{self, JoinHandle};

    use dao_ipc_protocol::frame::{FrameOutcome, read_frame, write_frame};
    use serde_json::Value;

    pub fn spawn(path: PathBuf, responses: Vec<Value>) -> JoinHandle<()> {
        let listener = UnixListener::bind(&path).expect("bind fake socket");
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept fake client");
            let mut reader = BufReader::new(stream.try_clone().expect("clone stream"));
            for response in responses {
                match read_frame(&mut reader, 1_048_576).expect("read request") {
                    FrameOutcome::Line(_) => {
                        write_frame(&mut stream, &response).expect("write response");
                    }
                    _ => break,
                }
            }
        })
    }

    pub fn spawn_closing_after_initialize(path: PathBuf) -> JoinHandle<()> {
        let listener = UnixListener::bind(&path).expect("bind fake socket");
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept fake client");
            let mut reader = BufReader::new(stream.try_clone().expect("clone stream"));
            let _ = read_frame(&mut reader, 1_048_576).expect("read initialize");
            let response = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "result": {
                    "protocol": "dsh-dao-sidecar",
                    "protocolVersion": "1.0",
                    "serverVersion": "0.1.0",
                    "methods": ["ping"],
                    "adrEntries": []
                }
            });
            write_frame(&mut stream, &response).expect("write initialize response");
            // 关闭连接，模拟传输中断。
        })
    }
}

#[cfg(unix)]
#[test]
fn bridge_rejects_protocol_mismatch_and_version_rejection() {
    use dao_plugin_sidecar::adapter::AdapterError;

    let dir = temp_dir("bridge-mismatch");
    let socket = dir.join("fake.sock");
    let handle = fake_server::spawn(
        socket.clone(),
        vec![json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": {
                "protocol": "dsh-dao-sidecar",
                "protocolVersion": "9.9",
                "serverVersion": "0.1.0",
                "methods": [],
                "adrEntries": []
            }
        })],
    );
    let mut bridge = RemoteBridge::connect_unix(&socket).unwrap();
    let error = bridge.initialize().unwrap_err();
    assert!(matches!(
        error,
        AdapterError::ProtocolMismatch {
            expected: "1.0",
            actual: _
        }
    ));
    assert_eq!(error.code(), "MEMORY_PANEL_UNAVAILABLE");
    assert!(error.to_string().contains("9.9"));
    handle.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    let dir = temp_dir("bridge-rejected");
    let socket = dir.join("fake.sock");
    let handle = fake_server::spawn(
        socket.clone(),
        vec![json!({
            "jsonrpc": "2.0",
            "id": 1,
            "error": {
                "code": -32602,
                "message": "Unsupported protocol version",
                "data": { "supportedProtocolVersions": ["1.0"] }
            }
        })],
    );
    let mut bridge = RemoteBridge::connect_unix(&socket).unwrap();
    let error = bridge.initialize().unwrap_err();
    assert!(matches!(
        error,
        AdapterError::ProtocolRejected {
            rpc_code: Some(-32602),
            supported
        } if supported == vec!["1.0".to_owned()]
    ));
    handle.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn bridge_handles_uninitialized_transport_failure_and_malformed_envelope() {
    let dir = temp_dir("bridge-uninit");
    let socket = dir.join("fake.sock");
    let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    let handle = std::thread::spawn(move || {
        let _ = listener.accept();
    });
    let mut bridge = RemoteBridge::connect_unix(&socket).unwrap();
    let uninitialized = bridge.call("ping", None);
    assert_eq!(uninitialized.code(), Some("MEMORY_PANEL_UNAVAILABLE"));
    drop(bridge);
    handle.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    let dir = temp_dir("bridge-drop");
    let socket = dir.join("fake.sock");
    let handle = fake_server::spawn_closing_after_initialize(socket.clone());
    let mut bridge = RemoteBridge::connect_unix(&socket).unwrap();
    bridge.initialize().unwrap();
    let dropped = bridge.call("ping", None);
    assert_eq!(dropped.code(), Some("MEMORY_PANEL_UNAVAILABLE"));
    handle.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    let dir = temp_dir("bridge-malformed");
    let socket = dir.join("fake.sock");
    let handle = fake_server::spawn(
        socket.clone(),
        vec![
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "result": {
                    "protocol": "dsh-dao-sidecar",
                    "protocolVersion": "1.0",
                    "serverVersion": "0.1.0",
                    "methods": ["ping"],
                    "adrEntries": []
                }
            }),
            json!({"jsonrpc": "2.0", "id": 2}),
        ],
    );
    let mut bridge = RemoteBridge::connect_unix(&socket).unwrap();
    bridge.initialize().unwrap();
    let malformed = bridge.call("ping", None);
    assert_eq!(malformed.code(), Some("MEMORY_PANEL_UNAVAILABLE"));
    handle.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
