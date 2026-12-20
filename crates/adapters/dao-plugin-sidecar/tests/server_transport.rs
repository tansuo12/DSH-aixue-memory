// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

#![cfg(unix)]

mod support;

use std::io::{BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use dao_ipc_protocol::frame::{FrameOutcome, read_frame, write_frame};
use dao_plugin_sidecar::server::{
    HandlerOutcome, MemoryHandler, RequestHandler, RpcRequest, ServerControl, ServerOptions, serve,
};
use dao_plugin_sidecar::service::SidecarMetrics;
use dao_plugin_sidecar::transport::BoundListener;
use serde_json::{Value, json};

use support::*;

struct FakeHandler {
    slow_calls: Arc<AtomicUsize>,
    slow_ms: u64,
}

impl FakeHandler {
    fn new(slow_ms: u64) -> (Self, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        (
            Self {
                slow_calls: calls.clone(),
                slow_ms,
            },
            calls,
        )
    }
}

impl RequestHandler for FakeHandler {
    fn handle(&mut self, request: RpcRequest, _cancel: &Arc<std::sync::atomic::AtomicBool>) -> HandlerOutcome {
        match request.method.as_str() {
            "shutdown" => HandlerOutcome::Shutdown(Ok(json!({"ok": true}))),
            "slow" => {
                self.slow_calls.fetch_add(1, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(self.slow_ms));
                HandlerOutcome::Response(Ok(json!({"id": request.id, "slow": true})))
            }
            "huge" => HandlerOutcome::Response(Ok(json!({"blob": "x".repeat(4096)}))),
            _ => HandlerOutcome::Response(Ok(json!({"echo": request.method, "id": request.id}))),
        }
    }
}

fn options() -> ServerOptions {
    ServerOptions {
        queue_capacity: 16,
        max_connections: 8,
        max_request_bytes: 1024,
        max_response_bytes: 8192,
        default_timeout_ms: 5_000,
        graceful_timeout_ms: 2_000,
        idle_timeout_ms: None,
    }
}

fn send_raw(reader: &mut BufReader<UnixStream>, frame: &Value) {
    write_frame(reader.get_mut(), frame).expect("write frame");
}

fn recv_raw(reader: &mut BufReader<UnixStream>) -> Option<Value> {
    match read_frame(reader, 1_048_576).expect("read frame") {
        FrameOutcome::Eof => None,
        FrameOutcome::TooLarge => panic!("unexpected too large response"),
        FrameOutcome::Line(bytes) => Some(serde_json::from_slice(&bytes).expect("response json")),
    }
}

fn start_server<H: RequestHandler + Send + 'static>(
    dir_label: &str,
    handler: H,
    options: ServerOptions,
) -> (std::path::PathBuf, thread::JoinHandle<()>, Arc<SidecarMetrics>) {
    let dir = temp_dir(dir_label);
    let socket = unix_listener_path(&dir);
    let listener = BoundListener::bind_unix(&socket).expect("bind unix");
    let control = ServerControl::new();
    let metrics = Arc::new(SidecarMetrics::default());
    let metrics_clone = metrics.clone();
    let handle = thread::spawn(move || {
        serve(listener, None, handler, options, control, metrics_clone).expect("serve");
    });
    // Accept loop needs a moment to start; connection backlog tolerates early connects.
    thread::sleep(Duration::from_millis(30));
    (socket, handle, metrics)
}

#[test]
fn unix_roundtrip_with_real_memory_service_and_notifications() {
    let (service, store) = build_default_service();
    let enqueue_calls = store.enqueue_calls.clone();
    let enqueue_commands = store.enqueue_commands.clone();
    let next_id = store.next_id.clone();
    let _keep_store = (enqueue_calls, enqueue_commands, next_id);
    let dir = temp_dir("real");
    let socket = unix_listener_path(&dir);
    let listener = BoundListener::bind_unix(&socket).expect("bind unix");
    let control = ServerControl::new();
    let metrics = Arc::new(SidecarMetrics::default());
    let client_socket = socket.clone();
    let client = thread::spawn(move || {
        let mut client = connect_unix(&client_socket);
        let initialized = client.initialize().unwrap();
        assert_eq!(initialized["result"]["protocolVersion"], "1.0");
        let ping = client.request("ping", Some(json!({}))).unwrap();
        assert_eq!(ping["result"]["pong"], true);
        let status = client.request("status/get", Some(json!({}))).unwrap();
        assert_eq!(status["result"]["status"], "ready");
        let tools = client.request("tools/list", Some(json!({}))).unwrap();
        assert_eq!(tools["result"]["exposedCount"], 7);
        let remember = client
            .request(
                "tools/call",
                Some(json!({
                    "name": "dao_memory_remember",
                    "arguments": {
                        "body": "candidate",
                        "subjectId": "desk",
                        "facetId": "color",
                        "sourceRef": "s1",
                        "changeReason": "observed",
                    },
                })),
            )
            .unwrap();
        assert_eq!(remember["result"]["isError"], false);

        // Notification frames never produce a response.
        let mut raw = connect_unix_raw(&client_socket);
        let init = json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {"protocolVersion": "1.0"}
        });
        send_raw(&mut raw.1, &init);
        assert_eq!(recv_raw(&mut raw.1).unwrap()["id"], 1);
        send_raw(
            &mut raw.1,
            &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        );
        send_raw(
            &mut raw.1,
            &json!({"jsonrpc": "2.0", "id": 2, "method": "status/get", "params": {}}),
        );
        let next = recv_raw(&mut raw.1).unwrap();
        assert_eq!(next["id"], 2);
        assert!(next.get("result").is_some());

        // Unknown method and id correlation.
        let unknown = client.request("no/such/method", Some(json!({}))).unwrap();
        assert_eq!(unknown["error"]["code"], -32601);

        let shutdown = client.shutdown().unwrap();
        assert_eq!(shutdown["result"]["ok"], true);
    });
    serve(
        listener,
        None,
        MemoryHandler::new(service),
        options(),
        control,
        metrics.clone(),
    )
    .expect("serve");
    client.join().unwrap();
    assert!(metrics.completed_requests.load(Ordering::Relaxed) >= 5);
}

fn connect_unix_raw(path: &std::path::Path) -> (UnixStream, BufReader<UnixStream>) {
    let stream = UnixStream::connect(path).expect("connect raw");
    let reader_stream = stream.try_clone().expect("clone stream");
    (stream, BufReader::new(reader_stream))
}

#[test]
fn half_and_sticky_packets_dirty_frames_and_oversize_disconnect() {
    let (handler, _) = FakeHandler::new(0);
    let mut server_options = options();
    server_options.max_request_bytes = 200;
    let (socket, server_handle, _) = start_server("framing", handler, server_options);

    let client_socket = socket.clone();
    let client = thread::spawn(move || {
        // Half packet.
        {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            let full = b"{\"jsonrpc\":\"2.0\",\"id\":10,\"method\":\"echo\",\"params\":{}}\n";
            let split = 20;
            writer.write_all(&full[..split]).unwrap();
            writer.flush().unwrap();
            thread::sleep(Duration::from_millis(30));
            writer.write_all(&full[split..]).unwrap();
            writer.flush().unwrap();
            let response = recv_raw(&mut reader).unwrap();
            assert_eq!(response["id"], 10);
            assert_eq!(response["result"]["echo"], "echo");
        }
        // Sticky packets: two frames in one write.
        {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            let frames = b"{\"jsonrpc\":\"2.0\",\"id\":11,\"method\":\"echo\"}\n{\"jsonrpc\":\"2.0\",\"id\":12,\"method\":\"echo\"}\n";
            writer.write_all(frames).unwrap();
            writer.flush().unwrap();
            let first = recv_raw(&mut reader).unwrap();
            let second = recv_raw(&mut reader).unwrap();
            assert_eq!(first["id"], 11);
            assert_eq!(second["id"], 12);
        }
        // Notification produces no response frame.
        {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            let frames = b"{\"jsonrpc\":\"2.0\",\"method\":\"note\"}\n{\"jsonrpc\":\"2.0\",\"id\":13,\"method\":\"echo\"}\n";
            writer.write_all(frames).unwrap();
            writer.flush().unwrap();
            let response = recv_raw(&mut reader).unwrap();
            assert_eq!(response["id"], 13);
        }
        // Malformed notifications never produce response frames (only stderr).
        {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            let frames = b"{\"jsonrpc\":\"2.0\",\"method\":\"note\",\"timeoutMs\":0}\n{\"jsonrpc\":\"2.0\",\"method\":\"note\",\"protocolVersion\":5}\n{\"jsonrpc\":\"2.0\",\"id\":14,\"method\":\"echo\"}\n";
            writer.write_all(frames).unwrap();
            writer.flush().unwrap();
            let response = recv_raw(&mut reader).unwrap();
            assert_eq!(response["id"], 14);
            assert!(response.get("result").is_some());
        }
        // Dirty JSON closes the connection after parse error.
        {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            writer.write_all(b"{not-json\n").unwrap();
            writer.flush().unwrap();
            let error = recv_raw(&mut reader).unwrap();
            assert_eq!(error["error"]["code"], -32700);
            assert_eq!(error["id"], Value::Null);
            assert!(recv_raw(&mut reader).is_none(), "connection must close after dirty frame");
        }
        // Non-UTF-8 closes after parse error.
        {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            writer.write_all(&[0xff, 0xfe, b'\n']).unwrap();
            writer.flush().unwrap();
            let error = recv_raw(&mut reader).unwrap();
            assert_eq!(error["error"]["code"], -32700);
            assert!(recv_raw(&mut reader).is_none());
        }
        // Oversized frame rejects and disconnects.
        {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            let mut oversized = vec![b' '; 400];
            oversized.push(b'\n');
            writer.write_all(&oversized).unwrap();
            writer.flush().unwrap();
            let error = recv_raw(&mut reader).unwrap();
            assert_eq!(error["error"]["code"], -32600);
            assert_eq!(error["error"]["message"], "Request too large");
            assert!(recv_raw(&mut reader).is_none());
        }
        // Graceful shutdown.
        {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            send_raw(
                &mut reader,
                &json!({"jsonrpc":"2.0","id":99,"method":"shutdown","params":{}}),
            );
            // write via reader.get_mut path above used reader; keep writer alive.
            let _ = writer.flush();
            let response = recv_raw(&mut reader).unwrap();
            assert_eq!(response["id"], 99);
        }
    });
    client.join().unwrap();
    server_handle.join().unwrap();
}

#[test]
fn bounded_queue_rejects_with_existing_queue_full_code() {
    let (handler, slow_calls) = FakeHandler::new(150);
    let mut server_options = options();
    server_options.queue_capacity = 1;
    let (socket, server_handle, metrics) = start_server("queue", handler, server_options);

    let client_socket = socket.clone();
    let client = thread::spawn(move || {
        let (mut writer, mut reader) = connect_unix_raw(&client_socket);
        let mut burst = Vec::new();
        for id in 1..=4 {
            burst.extend_from_slice(
                format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"slow\",\"params\":{{}}}}\n")
                    .as_bytes(),
            );
        }
        writer.write_all(&burst).unwrap();
        writer.flush().unwrap();
        let mut ids = Vec::new();
        let mut queue_full = 0;
        let mut ok = 0;
        for _ in 0..4 {
            let response = recv_raw(&mut reader).unwrap();
            ids.push(response["id"].as_u64().unwrap());
            if response["error"]["data"]["code"] == "MEMORY_QUEUE_FULL" {
                queue_full += 1;
            } else if response.get("result").is_some() {
                ok += 1;
            }
        }
        ids.sort_unstable();
        assert_eq!(ids, vec![1, 2, 3, 4]);
        assert!(queue_full >= 1, "expected at least one queue-full response");
        assert!(ok >= 1, "expected at least one served request");
        send_raw(
            &mut reader,
            &json!({"jsonrpc":"2.0","id":9,"method":"shutdown","params":{}}),
        );
        let shutdown = recv_raw(&mut reader).unwrap();
        assert_eq!(shutdown["id"], 9);
    });
    client.join().unwrap();
    server_handle.join().unwrap();
    assert!(metrics.rejected_queue_full.load(Ordering::Relaxed) >= 1);
    assert!(slow_calls.load(Ordering::SeqCst) <= 2);
}

#[test]
fn request_timeout_and_queued_cancellation_do_not_run_handler() {
    // Timeout test.
    {
        let (handler, slow_calls) = FakeHandler::new(150);
        let (socket, server_handle, metrics) = start_server("timeout", handler, options());
        let client_socket = socket.clone();
        let client = thread::spawn(move || {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            let frames = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"slow\",\"params\":{}}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"slow\",\"params\":{},\"timeoutMs\":1}\n";
            writer.write_all(frames).unwrap();
            writer.flush().unwrap();
            let first = recv_raw(&mut reader).unwrap();
            let second = recv_raw(&mut reader).unwrap();
            assert_eq!(first["id"], 1);
            assert!(first.get("result").is_some());
            assert_eq!(second["id"], 2);
            assert_eq!(second["error"]["message"], "Request timed out");
            send_raw(
                &mut reader,
                &json!({"jsonrpc":"2.0","id":3,"method":"shutdown","params":{}}),
            );
            let shutdown = recv_raw(&mut reader).unwrap();
            assert_eq!(shutdown["id"], 3);
        });
        client.join().unwrap();
        server_handle.join().unwrap();
        assert_eq!(slow_calls.load(Ordering::SeqCst), 1);
        assert!(metrics.rejected_timeout.load(Ordering::Relaxed) >= 1);
    }
    // Cancellation of a queued request.
    {
        let (handler, slow_calls) = FakeHandler::new(150);
        let (socket, server_handle, metrics) = start_server("cancel", handler, options());
        let client_socket = socket.clone();
        let client = thread::spawn(move || {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            let frames = b"{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"slow\",\"params\":{}}\n{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"slow\",\"params\":{}}\n{\"jsonrpc\":\"2.0\",\"method\":\"$/cancelRequest\",\"params\":{\"id\":5}}\n";
            writer.write_all(frames).unwrap();
            writer.flush().unwrap();
            let first = recv_raw(&mut reader).unwrap();
            let second = recv_raw(&mut reader).unwrap();
            assert_eq!(first["id"], 4);
            assert!(first.get("result").is_some());
            assert_eq!(second["id"], 5);
            assert_eq!(second["error"]["data"]["code"], "CALL_CANCELLED");
            send_raw(
                &mut reader,
                &json!({"jsonrpc":"2.0","id":6,"method":"shutdown","params":{}}),
            );
            let shutdown = recv_raw(&mut reader).unwrap();
            assert_eq!(shutdown["id"], 6);
        });
        client.join().unwrap();
        server_handle.join().unwrap();
        assert_eq!(slow_calls.load(Ordering::SeqCst), 1);
        assert!(metrics.cancelled_requests.load(Ordering::Relaxed) >= 1);
    }
}

#[test]
fn max_connections_and_response_size_bound_are_enforced() {
    // Max connections.
    {
        let (handler, _) = FakeHandler::new(0);
        let mut server_options = options();
        server_options.max_connections = 1;
        let (socket, server_handle, _) = start_server("maxconn", handler, server_options);
        let client_socket = socket.clone();
        let client = thread::spawn(move || {
            let (mut writer1, mut reader1) = connect_unix_raw(&client_socket);
            thread::sleep(Duration::from_millis(50));
            let (mut writer2, mut reader2) = connect_unix_raw(&client_socket);
            // The second connection must be closed immediately.
            reader2.get_ref().set_read_timeout(Some(Duration::from_millis(300))).unwrap();
            let frame = b"{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"echo\"}\n";
            let _ = writer2.write_all(frame);
            let _ = writer2.flush();
            let result = read_frame(&mut reader2, 4096);
            assert!(
                match result {
                    Ok(FrameOutcome::Eof) => true,
                    Err(error) => matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::BrokenPipe),
                    _ => false,
                },
                "second connection should be rejected"
            );
            let _ = writer1.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"shutdown\",\"params\":{}}\n");
            let _ = writer1.flush();
            let shutdown = recv_raw(&mut reader1).unwrap();
            assert_eq!(shutdown["id"], 1);
        });
        client.join().unwrap();
        server_handle.join().unwrap();
    }
    // Response too large becomes an error envelope with the same id.
    {
        let (handler, _) = FakeHandler::new(0);
        let mut server_options = options();
        server_options.max_response_bytes = 512;
        let (socket, server_handle, _) = start_server("maxresp", handler, server_options);
        let client_socket = socket.clone();
        let client = thread::spawn(move || {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            writer
                .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"huge\",\"params\":{}}\n")
                .unwrap();
            writer.flush().unwrap();
            let response = recv_raw(&mut reader).unwrap();
            assert_eq!(response["id"], 8);
            assert_eq!(response["error"]["code"], -32603);
            assert_eq!(response["error"]["message"], "Response too large");
            send_raw(
                &mut reader,
                &json!({"jsonrpc":"2.0","id":9,"method":"shutdown","params":{}}),
            );
            let shutdown = recv_raw(&mut reader).unwrap();
            assert_eq!(shutdown["id"], 9);
        });
        client.join().unwrap();
        server_handle.join().unwrap();
    }
}

#[test]
fn serve_returns_after_shutdown_and_stops_accepting() {
    let (handler, _) = FakeHandler::new(0);
    let (socket, server_handle, _) = start_server("shutdown", handler, options());
    let client_socket = socket.clone();
    let client = thread::spawn(move || {
        let mut client = connect_unix(&client_socket);
        let response = client.shutdown().unwrap();
        assert_eq!(response["result"]["ok"], true);
    });
    client.join().unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while !server_handle.is_finished() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    assert!(server_handle.is_finished(), "serve must return after shutdown");
    server_handle.join().unwrap();
    assert!(UnixStream::connect(&socket).is_err());
}

#[test]
fn concurrent_clients_get_correlated_responses() {
    let (handler, _) = FakeHandler::new(0);
    let (socket, server_handle, metrics) = start_server("concurrent", handler, options());
    let barrier = Arc::new(std::sync::Barrier::new(6));
    let mut clients = Vec::new();
    for _ in 0..6 {
        let path = socket.clone();
        let barrier = barrier.clone();
        clients.push(thread::spawn(move || {
            let (mut writer, mut reader) = connect_unix_raw(&path);
            let mut burst = Vec::new();
            for id in 1..=5 {
                burst.extend_from_slice(
                    format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"echo\",\"params\":{{}}}}\n")
                        .as_bytes(),
                );
            }
            writer.write_all(&burst).unwrap();
            writer.flush().unwrap();
            barrier.wait();
            let mut ids = Vec::new();
            for _ in 0..5 {
                let response = recv_raw(&mut reader).unwrap();
                ids.push(response["id"].as_u64().unwrap());
            }
            ids.sort_unstable();
            assert_eq!(ids, vec![1, 2, 3, 4, 5]);
        }));
    }
    for handle in clients {
        handle.join().unwrap();
    }
    let mut client = connect_unix(&socket);
    let shutdown = client.shutdown().unwrap();
    assert_eq!(shutdown["result"]["ok"], true);
    drop(client);
    server_handle.join().unwrap();
    let completed = metrics.completed_requests.load(Ordering::Relaxed);
    let rejected = metrics.rejected_queue_full.load(Ordering::Relaxed);
    assert!(completed >= 1);
    assert!(completed + rejected >= 30);
}

#[test]
fn idle_timeout_stops_server_without_connections() {
    let (handler, _) = FakeHandler::new(0);
    let mut server_options = options();
    server_options.idle_timeout_ms = Some(80);
    let dir = temp_dir("idle");
    let socket = unix_listener_path(&dir);
    let listener = BoundListener::bind_unix(&socket).expect("bind unix");
    let control = ServerControl::new();
    let metrics = Arc::new(SidecarMetrics::default());
    let started = Instant::now();
    let handle = thread::spawn(move || {
        serve(listener, None, handler, server_options, control, metrics).expect("serve");
    });
    let deadline = Instant::now() + Duration::from_secs(3);
    while !handle.is_finished() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(20));
    }
    assert!(handle.is_finished(), "idle timeout should stop the server");
    assert!(started.elapsed() < Duration::from_secs(2));
    handle.join().unwrap();
}

#[test]
fn complete_frame_with_partial_next_frame_responds_and_eof_closes() {
    let (handler, _) = FakeHandler::new(0);
    let (socket, server_handle, _) = start_server("r01", handler, options());
    let client_socket = socket.clone();
    let client = thread::spawn(move || {
        // ①② 完整帧 + 下一帧 1 字节：第一帧响应必须在有界时间内返回；
        // 补齐第二帧后第二帧响应正常。
        {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            reader
                .get_ref()
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let first = b"{\"jsonrpc\":\"2.0\",\"id\":20,\"method\":\"echo\",\"params\":{}}\n";
            writer.write_all(first).unwrap();
            writer.write_all(b"{").unwrap();
            writer.flush().unwrap();
            let started = Instant::now();
            let response = recv_raw(&mut reader).unwrap();
            assert_eq!(response["id"], 20);
            assert!(response.get("result").is_some());
            assert!(
                started.elapsed() < Duration::from_secs(1),
                "first response must not wait for partial next frame"
            );
            writer
                .write_all(b"\"jsonrpc\":\"2.0\",\"id\":21,\"method\":\"echo\",\"params\":{}}\n")
                .unwrap();
            writer.flush().unwrap();
            let second = recv_raw(&mut reader).unwrap();
            assert_eq!(second["id"], 21);
            assert!(second.get("result").is_some());
        }
        // ③ 完整帧 + 半帧：第一帧响应返回后 EOF，未完成尾帧丢弃，连接按声明关闭。
        {
            let (mut writer, mut reader) = connect_unix_raw(&client_socket);
            reader
                .get_ref()
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            writer
                .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":22,\"method\":\"echo\",\"params\":{}}\n{\"jsonrpc\":")
                .unwrap();
            writer.flush().unwrap();
            let started = Instant::now();
            let response = recv_raw(&mut reader).unwrap();
            assert_eq!(response["id"], 22);
            assert!(response.get("result").is_some());
            assert!(started.elapsed() < Duration::from_secs(1));
            writer.shutdown(std::net::Shutdown::Write).unwrap();
            assert!(
                recv_raw(&mut reader).is_none(),
                "connection must close after EOF discards the incomplete tail"
            );
        }
        let mut client = connect_unix(&client_socket);
        let shutdown = client.shutdown().unwrap();
        assert_eq!(shutdown["result"]["ok"], true);
    });
    client.join().unwrap();
    server_handle.join().unwrap();
}
