// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod support;

use std::io::BufReader;
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::Duration;

use dao_ipc_protocol::frame::{FrameOutcome, read_frame, write_frame};
use dao_plugin_sidecar::auth::{
    HANDSHAKE_TYPE, TcpAuthGate, handshake_proof, read_token_file,
};
use dao_plugin_sidecar::runtime::write_token_file;
use dao_plugin_sidecar::server::{
    HandlerOutcome, RequestHandler, RpcRequest, ServerControl, ServerOptions, serve,
};
use dao_plugin_sidecar::service::SidecarMetrics;
use dao_plugin_sidecar::transport::BoundListener;
use serde_json::{Value, json};

use support::*;

struct PingHandler;

impl RequestHandler for PingHandler {
    fn handle(&mut self, request: RpcRequest, _cancel: &Arc<AtomicBool>) -> HandlerOutcome {
        match request.method.as_str() {
            "shutdown" => HandlerOutcome::Shutdown(Ok(json!({"ok": true}))),
            _ => HandlerOutcome::Response(Ok(json!({
                "echo": request.method,
                "id": request.id,
                "protocolVersion": dao_ipc_protocol::PROTOCOL_VERSION,
            }))),
        }
    }
}

fn send_handshake(reader: &mut BufReader<TcpStream>, frame: &Value) {
    write_frame(reader.get_mut(), frame).expect("write handshake");
}

fn recv_handshake(reader: &mut BufReader<TcpStream>) -> Value {
    match read_frame(reader, 4096).expect("read handshake") {
        FrameOutcome::Line(bytes) => serde_json::from_slice(&bytes).expect("handshake json"),
        other => panic!("unexpected handshake frame: {other:?}"),
    }
}

#[test]
fn tcp_token_handshake_rejects_missing_wrong_and_replay() {
    let dir = temp_dir("tcp-auth");
    let token = "a".repeat(64);
    let gate = Arc::new(TcpAuthGate::with_token(token.clone()));
    let listener = BoundListener::bind_tcp("127.0.0.1:0").expect("bind tcp");
    let address = listener.local_addr().unwrap();
    assert_eq!(address.ip().to_string(), "127.0.0.1");
    let token_file = dir.join("run").join("sidecar.token");
    write_token_file(&token_file, gate.token(), &address, "1.0").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&token_file).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let parsed = read_token_file(&token_file).unwrap();
    assert_eq!(parsed.token, token);
    assert_eq!(parsed.address, address.to_string());
    assert_eq!(parsed.protocol_version.as_deref(), Some("1.0"));

    let control = ServerControl::new();
    let metrics = Arc::new(SidecarMetrics::default());
    let metrics_clone = metrics.clone();
    let server_address = address;
    let gate_clone = gate.clone();
    let server = thread::spawn(move || {
        serve(
            listener,
            Some(gate_clone),
            PingHandler,
            ServerOptions::default(),
            control,
            metrics_clone,
        )
        .expect("serve");
    });
    thread::sleep(Duration::from_millis(30));

    // Missing token.
    {
        let stream = TcpStream::connect(server_address).unwrap();
        let mut reader = BufReader::new(stream);
        send_handshake(
            &mut reader,
            &json!({"type": HANDSHAKE_TYPE, "nonce": "0123456789abcdef"}),
        );
        let response = recv_handshake(&mut reader);
        assert_eq!(response["ok"], false);
        assert_eq!(response["error"], "authentication failed");
    }
    // Wrong token.
    {
        let stream = TcpStream::connect(server_address).unwrap();
        let mut reader = BufReader::new(stream);
        send_handshake(
            &mut reader,
            &json!({"type": HANDSHAKE_TYPE, "token": "b".repeat(64), "nonce": "0123456789abcdef"}),
        );
        let response = recv_handshake(&mut reader);
        assert_eq!(response["ok"], false);
        assert_eq!(response["error"], "authentication failed");
    }
    // Malformed nonce.
    {
        let stream = TcpStream::connect(server_address).unwrap();
        let mut reader = BufReader::new(stream);
        send_handshake(
            &mut reader,
            &json!({"type": HANDSHAKE_TYPE, "token": token, "nonce": "x"}),
        );
        let response = recv_handshake(&mut reader);
        assert_eq!(response["ok"], false);
        assert_eq!(response["error"], "invalid handshake");
    }
    // Valid token via client (verifies server proof), then JSON-RPC works.
    let mut client =
        dao_plugin_sidecar::SidecarClient::connect_tcp_with_token_file(&token_file).unwrap();
    let ping = client.request("ping", Some(json!({}))).unwrap();
    assert_eq!(ping["result"]["echo"], "ping");
    assert_eq!(ping["result"]["protocolVersion"], "1.0");

    // Replay of the same token on a new connection must fail.
    {
        let stream = TcpStream::connect(server_address).unwrap();
        let mut reader = BufReader::new(stream);
        send_handshake(
            &mut reader,
            &json!({"type": HANDSHAKE_TYPE, "token": token, "nonce": "0123456789abcdef"}),
        );
        let response = recv_handshake(&mut reader);
        assert_eq!(response["ok"], false);
        assert_eq!(response["error"], "token already used");
    }
    // Independent proof check for the same inputs.
    assert_eq!(
        handshake_proof(&token, "client", "server"),
        handshake_proof(&token, "client", "server")
    );
    assert_ne!(
        handshake_proof(&token, "client", "server"),
        handshake_proof(&token, "client", "server2")
    );

    let shutdown = client.shutdown().unwrap();
    assert_eq!(shutdown["result"]["ok"], true);
    server.join().unwrap();
    assert!(metrics.rejected_auth.load(std::sync::atomic::Ordering::Relaxed) >= 3);
}

#[test]
fn random_gate_token_is_256_bits_hex() {
    let gate = TcpAuthGate::from_random().unwrap();
    assert_eq!(gate.token().len(), 64);
    assert!(gate.token().chars().all(|ch| ch.is_ascii_hexdigit()));
    assert!(!gate.is_consumed());
    let other = TcpAuthGate::from_random().unwrap();
    assert_ne!(gate.token(), other.token());
}

#[test]
fn token_file_without_token_is_rejected() {
    let dir = temp_dir("bad-token-file");
    let path = dir.join("bad.token");
    std::fs::write(&path, b"{\"address\":\"127.0.0.1:1\"}").unwrap();
    assert!(read_token_file(&path).is_err());
    std::fs::write(&path, b"not json").unwrap();
    assert!(read_token_file(&path).is_err());
}
