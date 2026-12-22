// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod support;

use std::io::{BufReader, Read};
#[cfg(unix)]
use std::io::Write;
use std::net::TcpStream;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use dao_ipc_protocol::frame::{FrameOutcome, read_frame, write_frame};
use dao_plugin_sidecar::SidecarClient;
use dao_plugin_sidecar::auth::{HANDSHAKE_TYPE, read_token_file};
use serde_json::{Value, json};

use support::*;

fn sidecar_bin() -> &'static str {
    env!("CARGO_BIN_EXE_dao-plugin-sidecar")
}

fn write_config(dir: &Path) -> PathBuf {
    let path = dir.join("config.json");
    let config = json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "toolsEnabled": true,
                "scope": { "tenantId": "t", "workspaceId": "w", "ownerId": "o" },
                "capabilityMode": "off",
                "capabilityDefaultActions": ["read", "trace"],
                "p2Enabled": false
            }
        }
    });
    std::fs::write(&path, serde_json::to_vec_pretty(&config).unwrap()).unwrap();
    path
}

fn spawn_sidecar(args: &[String]) -> Child {
    Command::new(sidecar_bin())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn sidecar")
}

fn wait_for_path(path: &Path, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if path.exists() {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out waiting for runtime file {}", path.file_name().unwrap_or_default().to_string_lossy());
}

fn wait_child(child: &mut Child, timeout: Duration) -> ExitStatus {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait().expect("try_wait") {
            Some(status) => return status,
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                panic!("child did not exit within timeout");
            }
            None => thread::sleep(Duration::from_millis(20)),
        }
    }
}

fn collect_output(child: &mut Child) -> (String, String) {
    let mut stdout = String::new();
    let mut stderr = String::new();
    if let Some(mut pipe) = child.stdout.take() {
        let _ = pipe.read_to_string(&mut stdout);
    }
    if let Some(mut pipe) = child.stderr.take() {
        let _ = pipe.read_to_string(&mut stderr);
    }
    (stdout, stderr)
}

#[cfg(unix)]
fn connect_unix_retry(path: &Path, timeout: Duration) -> SidecarClient {
    let deadline = Instant::now() + timeout;
    loop {
        match SidecarClient::connect_unix(path) {
            Ok(client) => return client,
            Err(error) => {
                if Instant::now() >= deadline {
                    panic!("timed out connecting to sidecar socket: {error}");
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

#[cfg(unix)]
fn raw_send(stream: &mut UnixStream, frame: &Value) {
    write_frame(stream, frame).expect("write raw frame");
}

#[cfg(unix)]
fn raw_recv(reader: &mut BufReader<UnixStream>) -> Value {
    match read_frame(reader, 1_048_576).expect("read raw frame") {
        FrameOutcome::Line(bytes) => serde_json::from_slice(&bytes).expect("raw frame json"),
        other => panic!("unexpected raw frame: {other:?}"),
    }
}

fn string_args(args: &[&str]) -> Vec<String> {
    args.iter().map(|item| (*item).to_owned()).collect()
}

fn tcp_raw_handshake(address: &str, frame: &Value) -> Value {
    let stream = TcpStream::connect(address).expect("connect tcp");
    stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut reader = BufReader::new(stream);
    write_frame(reader.get_mut(), frame).expect("write handshake");
    match read_frame(&mut reader, 4096).expect("read handshake") {
        FrameOutcome::Line(bytes) => serde_json::from_slice(&bytes).expect("handshake json"),
        other => panic!("unexpected handshake response: {other:?}"),
    }
}

#[allow(dead_code)]
fn error_code(response: &Value) -> Option<&str> {
    response["error"]["data"]["code"].as_str()
}

#[cfg(unix)]
#[test]
fn unix_binary_full_protocol_permissions_and_ledger_commit_semantics() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir("bin-unix");
    let config = write_config(&dir);
    let ledger = dir.join("ledger.sqlite");
    let socket = dir.join("run").join("sidecar.sock");
    let lock = dir.join("run").join("sidecar.lock");
    let args = string_args(&[
        "--config",
        config.to_str().unwrap(),
        "--ledger",
        ledger.to_str().unwrap(),
        "--socket",
        socket.to_str().unwrap(),
        "--lock-file",
        lock.to_str().unwrap(),
    ]);
    let mut child = spawn_sidecar(&args);
    wait_for_path(&socket, Duration::from_secs(5));
    thread::sleep(Duration::from_millis(30));

    let socket_mode = std::fs::metadata(&socket).unwrap().permissions().mode() & 0o777;
    assert_eq!(socket_mode, 0o600, "socket must be 0600");
    let dir_mode = std::fs::metadata(socket.parent().unwrap())
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(dir_mode, 0o700, "runtime directory must be owner-only");
    assert_eq!(
        std::fs::metadata(&lock).unwrap().permissions().mode() & 0o777,
        0o600
    );

    let mut client = SidecarClient::connect_unix(&socket).unwrap();
    // Version rejection then valid initialize.
    let rejected = client
        .request("initialize", Some(json!({"protocolVersion": "9.9"})))
        .unwrap();
    assert_eq!(rejected["error"]["code"], -32602);
    assert_eq!(
        rejected["error"]["data"]["supportedProtocolVersions"],
        json!(["1.0"])
    );
    let initialized = client.initialize().unwrap();
    assert_eq!(initialized["result"]["protocolVersion"], "1.0");
    let ping = client.request("ping", Some(json!({}))).unwrap();
    assert_eq!(ping["result"]["pong"], true);

    let status = client.request("status/get", Some(json!({}))).unwrap();
    assert_eq!(status["result"]["status"], "ready");
    let config_summary = client.request("config/get", Some(json!({}))).unwrap();
    assert_eq!(config_summary["result"]["loaded"], true);
    let dir_text = dir.to_string_lossy().to_string();
    assert!(!config_summary.to_string().contains(&dir_text));
    assert!(!config_summary.to_string().contains("ledger.sqlite"));

    // Issue capability token bound to configured scope.
    let issued = client
        .request(
            "capability/issue",
            Some(json!({
                "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"},
                "expiresInMs": 60000
            })),
        )
        .unwrap();
    let token = issued["result"]["token"].as_str().unwrap().to_owned();
    assert_eq!(issued["result"]["scope"], "tenant:t/workspace:w/owner:o");
    let scope_ok = "tenant:t/workspace:w/owner:o";
    let write_base = json!({
        "body": "SECRET-BODY-marker",
        "subjectId": "desk",
        "facetId": "color",
        "sourceRef": "src-1",
        "changeReason": "observed",
    });

    // Rejection order and no commit.
    let mut missing = write_base.clone();
    missing["scope"] = json!(scope_ok);
    let response = client.request("write_facet", Some(missing)).unwrap();
    assert_eq!(error_code(&response), Some("CAPABILITY_MISSING"));

    let mut cancelled = write_base.clone();
    cancelled["scope"] = json!(scope_ok);
    cancelled["cancelled"] = json!(true);
    let response = client.request("write_facet", Some(cancelled)).unwrap();
    assert_eq!(error_code(&response), Some("CALL_CANCELLED"));

    let mut tampered = write_base.clone();
    let mut bytes = token.clone().into_bytes();
    let last = bytes.len() - 1;
    bytes[last] = if bytes[last] == b'0' { b'1' } else { b'0' };
    tampered["token"] = json!(String::from_utf8(bytes).unwrap());
    tampered["scope"] = json!(scope_ok);
    let response = client.request("write_facet", Some(tampered)).unwrap();
    assert_eq!(error_code(&response), Some("CAPABILITY_MISSING"));

    let mut wrong_scope = write_base.clone();
    wrong_scope["token"] = json!(token);
    wrong_scope["scope"] = json!("other");
    let response = client.request("write_facet", Some(wrong_scope)).unwrap();
    assert_eq!(error_code(&response), Some("CAPABILITY_SCOPE_DENIED"));

    let short = client
        .request("capability/issue", Some(json!({"expiresInMs": 1})))
        .unwrap();
    let expired_token = short["result"]["token"].as_str().unwrap().to_owned();
    thread::sleep(Duration::from_millis(30));
    let mut expired = write_base.clone();
    expired["token"] = json!(expired_token);
    expired["scope"] = json!(scope_ok);
    let response = client.request("write_facet", Some(expired)).unwrap();
    assert_eq!(error_code(&response), Some("CAPABILITY_EXPIRED"));

    // Accepted call commits exactly once and never echoes body.
    let mut accepted = write_base.clone();
    accepted["token"] = json!(token);
    accepted["scope"] = json!(scope_ok);
    let response = client.request("write_facet", Some(accepted)).unwrap();
    assert_eq!(response["result"]["ok"], true);
    assert!(!response.to_string().contains("SECRET-BODY-marker"));

    // Tools/admin/status surface.
    let tools = client.request("tools/list", Some(json!({}))).unwrap();
    assert_eq!(tools["result"]["exposedCount"], 7);
    let call = client
        .request(
            "tools/call",
            Some(json!({"name": "dao_memory_search", "arguments": {"query": "desk"}})),
        )
        .unwrap();
    assert_eq!(call["result"]["isError"], false);
    let grant = client
        .request(
            "admin/capability/grant",
            Some(json!({"sessionId": "s1", "actions": ["read"]})),
        )
        .unwrap();
    assert_eq!(grant["result"]["grant"]["sessionId"], "s1");
    let check = client
        .request(
            "admin/capability/check",
            Some(json!({"sessionId": "s1", "action": "read"})),
        )
        .unwrap();
    assert_eq!(check["result"]["allowed"], true);
    let p2 = client.request("admin/p2/status", Some(json!({}))).unwrap();
    assert_eq!(error_code(&p2), Some("MEMORY_DISABLED"));

    let shutdown = client.shutdown().unwrap();
    assert_eq!(shutdown["result"]["ok"], true);
    drop(client);
    let status = wait_child(&mut child, Duration::from_secs(5));
    assert!(status.success());
    let (stdout, stderr) = collect_output(&mut child);
    assert!(stdout.is_empty(), "stdout must stay empty, got {stdout}");
    assert!(!stderr.contains(&dir_text), "stderr leaked path: {stderr}");
    assert!(!stderr.contains("SECRET-BODY-marker"), "stderr leaked body: {stderr}");
    assert!(!stderr.contains(&token), "stderr leaked token");
    assert!(!socket.exists(), "socket must be removed on graceful shutdown");

    // Only the accepted write_facet produced an ingest record.
    let ledger = dao_core::ledger::Ledger::open(&ledger).unwrap();
    let ingests = ledger.list_ingest("t", "", 20).unwrap();
    assert_eq!(ingests.len(), 1);
}

#[cfg(unix)]
#[test]
fn dual_instance_rejected_and_crashed_instance_lock_released() {
    let dir = temp_dir("bin-dual");
    let config = write_config(&dir);
    let socket = dir.join("run").join("sidecar.sock");
    let lock = dir.join("run").join("sidecar.lock");
    let args = string_args(&[
        "--config",
        config.to_str().unwrap(),
        "--socket",
        socket.to_str().unwrap(),
        "--lock-file",
        lock.to_str().unwrap(),
    ]);
    let mut first = spawn_sidecar(&args);
    wait_for_path(&socket, Duration::from_secs(5));
    thread::sleep(Duration::from_millis(30));

    // Second instance must fail fast with non-zero exit and no private path.
    let second = Command::new(sidecar_bin())
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .expect("run second sidecar");
    assert!(!second.status.success());
    let stderr = String::from_utf8_lossy(&second.stderr);
    assert!(stderr.contains("already running"), "stderr: {stderr}");
    assert!(!stderr.contains(&dir.to_string_lossy().to_string()));

    // First instance still serves.
    let mut client = connect_unix_retry(&socket, Duration::from_secs(5));
    assert_eq!(client.initialize().unwrap()["result"]["protocolVersion"], "1.0");
    drop(client);

    // Hard kill leaves stale socket/lock files; lock must be released by OS.
    let _ = first.kill();
    let _ = first.wait();
    let mut third = spawn_sidecar(&args);
    wait_for_path(&socket, Duration::from_secs(5));
    let mut client = connect_unix_retry(&socket, Duration::from_secs(5));
    assert_eq!(client.initialize().unwrap()["result"]["protocolVersion"], "1.0");
    let shutdown = client.shutdown().unwrap();
    assert_eq!(shutdown["result"]["ok"], true);
    drop(client);
    let status = wait_child(&mut third, Duration::from_secs(5));
    assert!(status.success());
    let (stdout, stderr) = collect_output(&mut third);
    assert!(stdout.is_empty());
    assert!(!stderr.contains(&dir.to_string_lossy().to_string()));
}

#[cfg(unix)]
#[test]
fn stdin_eof_shuts_down_cleanly_and_parent_pid_is_watched() {
    let dir = temp_dir("bin-stdin");
    let config = write_config(&dir);
    let socket = dir.join("run").join("sidecar.sock");
    let lock = dir.join("run").join("sidecar.lock");
    let args = string_args(&[
        "--config",
        config.to_str().unwrap(),
        "--socket",
        socket.to_str().unwrap(),
        "--lock-file",
        lock.to_str().unwrap(),
        "--watch-stdin",
    ]);
    let mut child = spawn_sidecar(&args);
    wait_for_path(&socket, Duration::from_secs(5));
    thread::sleep(Duration::from_millis(30));
    drop(child.stdin.take());
    let status = wait_child(&mut child, Duration::from_secs(5));
    assert!(status.success());
    let (stdout, stderr) = collect_output(&mut child);
    assert!(stdout.is_empty());
    assert!(!stderr.contains(&dir.to_string_lossy().to_string()));
    assert!(!socket.exists());

    // Parent PID already gone: sidecar must exit on its own.
    let mut dead = Command::new("/bin/true").spawn().unwrap();
    let dead_pid = dead.id();
    dead.wait().unwrap();
    let parent_socket = dir.join("run").join("parent.sock");
    let parent_args = string_args(&[
        "--config",
        config.to_str().unwrap(),
        "--socket",
        parent_socket.to_str().unwrap(),
        "--lock-file",
        lock.to_str().unwrap(),
        "--parent-pid",
        &dead_pid.to_string(),
        "--parent-poll-ms",
        "50",
    ]);
    let mut child = spawn_sidecar(&parent_args);
    let status = wait_child(&mut child, Duration::from_secs(5));
    assert!(status.success());
    let (stdout, _stderr) = collect_output(&mut child);
    assert!(stdout.is_empty());
    assert!(!parent_socket.exists());
}

#[test]
fn tcp_binary_token_file_auth_and_replay() {
    let dir = temp_dir("bin-tcp");
    let config = write_config(&dir);
    let token_file = dir.join("run").join("sidecar.token");
    let lock = dir.join("run").join("sidecar.lock");
    let args = string_args(&[
        "--config",
        config.to_str().unwrap(),
        "--transport",
        "tcp",
        "--listen",
        "127.0.0.1:0",
        "--token-file",
        token_file.to_str().unwrap(),
        "--lock-file",
        lock.to_str().unwrap(),
    ]);
    let mut child = spawn_sidecar(&args);
    wait_for_path(&token_file, Duration::from_secs(5));
    // Token file may be mid-write; retry parsing briefly.
    let mut token_info = None;
    for _ in 0..50 {
        if let Ok(info) = read_token_file(&token_file) {
            token_info = Some(info);
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let token_info = token_info.expect("read token file");
    assert!(token_info.address.starts_with("127.0.0.1:"));
    assert_eq!(token_info.token.len(), 64);
    assert!(token_info.token.chars().all(|ch| ch.is_ascii_hexdigit()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&token_file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    // Wrong token is rejected without consuming the valid token.
    let wrong = tcp_raw_handshake(
        &token_info.address,
        &json!({
            "type": HANDSHAKE_TYPE,
            "token": "f".repeat(64),
            "nonce": "0123456789abcdef",
        }),
    );
    assert_eq!(wrong["ok"], false);

    // Windows loopback can transiently reset a freshly accepted socket while
    // the previous rejected handshake worker is still closing; retry briefly.
    let mut client = None;
    for _ in 0..100 {
        match SidecarClient::connect_tcp_with_token_file(&token_file) {
            Ok(connected) => {
                client = Some(connected);
                break;
            }
            Err(_) => thread::sleep(Duration::from_millis(20)),
        }
    }
    let mut client = client.expect("connect tcp after rejected handshake");
    assert_eq!(client.initialize().unwrap()["result"]["protocolVersion"], "1.0");
    let ping = client.request("ping", Some(json!({}))).unwrap();
    assert_eq!(ping["result"]["pong"], true);

    // Replay of the same token is rejected even while first connection is open.
    let replay = tcp_raw_handshake(
        &token_info.address,
        &json!({
            "type": HANDSHAKE_TYPE,
            "token": token_info.token,
            "nonce": "0123456789abcdef",
        }),
    );
    assert_eq!(replay["ok"], false);
    assert_eq!(replay["error"], "token already used");

    let shutdown = client.shutdown().unwrap();
    assert_eq!(shutdown["result"]["ok"], true);
    drop(client);
    let status = wait_child(&mut child, Duration::from_secs(5));
    assert!(status.success());
    let (stdout, stderr) = collect_output(&mut child);
    assert!(stdout.is_empty());
    assert!(!stderr.contains(&dir.to_string_lossy().to_string()));
    assert!(!token_file.exists(), "token file must be removed on shutdown");
}

#[cfg(unix)]
#[test]
fn disconnect_cancels_queued_writes_without_ledger_commit() {
    let dir = temp_dir("bin-disconnect");
    let config = write_config(&dir);
    let ledger_path = dir.join("ledger.sqlite");
    let socket = dir.join("run").join("sidecar.sock");
    let lock = dir.join("run").join("sidecar.lock");
    let args = string_args(&[
        "--config",
        config.to_str().unwrap(),
        "--ledger",
        ledger_path.to_str().unwrap(),
        "--socket",
        socket.to_str().unwrap(),
        "--lock-file",
        lock.to_str().unwrap(),
    ]);
    let mut child = spawn_sidecar(&args);
    wait_for_path(&socket, Duration::from_secs(5));
    let mut setup = connect_unix_retry(&socket, Duration::from_secs(5));
    assert_eq!(setup.initialize().unwrap()["result"]["protocolVersion"], "1.0");
    let issued = setup
        .request(
            "capability/issue",
            Some(json!({
                "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"},
                "expiresInMs": 60000
            })),
        )
        .unwrap();
    let token = issued["result"]["token"].as_str().unwrap().to_owned();
    drop(setup);

    // Two batches (5 and 20) of valid write_facet frames sent then abruptly disconnected.
    for (round, count) in [(0u64, 5usize), (1u64, 20usize)] {
        let stream = UnixStream::connect(&socket).unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut reader = BufReader::new(stream);
        let init_id = 1 + round * 1000;
        raw_send(
            &mut writer,
            &json!({
                "jsonrpc": "2.0",
                "id": init_id,
                "method": "initialize",
                "params": {"protocolVersion": "1.0"}
            }),
        );
        assert_eq!(raw_recv(&mut reader)["id"], init_id);
        let mut batch = Vec::new();
        for index in 0..count {
            let id = init_id + 1 + index as u64;
            let frame = json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "write_facet",
                "params": {
                    "token": token,
                    "scope": "tenant:t/workspace:w/owner:o",
                    "body": format!("DISCONNECT-BODY-{round}-{index}"),
                    "subjectId": "desk",
                    "facetId": "color",
                    "sourceRef": format!("disconnect-{round}-{index}"),
                    "changeReason": "observed"
                }
            });
            batch.extend_from_slice(&serde_json::to_vec(&frame).unwrap());
            batch.push(b'\n');
        }
        writer.write_all(&batch).unwrap();
        writer.flush().unwrap();
        // Abruptly drop the connection without reading responses.
        drop(reader);
        drop(writer);
        thread::sleep(Duration::from_millis(150));
    }

    let mut closer = connect_unix_retry(&socket, Duration::from_secs(5));
    assert_eq!(closer.initialize().unwrap()["result"]["protocolVersion"], "1.0");
    assert_eq!(closer.shutdown().unwrap()["result"]["ok"], true);
    drop(closer);
    let status = wait_child(&mut child, Duration::from_secs(5));
    assert!(status.success());
    let (stdout, stderr) = collect_output(&mut child);
    assert!(stdout.is_empty());
    assert!(!stderr.contains(&dir.to_string_lossy().to_string()));
    assert!(!stderr.contains("DISCONNECT-BODY"));

    let ledger = dao_core::ledger::Ledger::open(&ledger_path).unwrap();
    let ingests = ledger.list_ingest("t", "", 100).unwrap();
    assert_eq!(ingests.len(), 0, "disconnected queued writes must not commit");
}

#[cfg(unix)]
#[test]
fn malformed_notifications_only_log_to_stderr_without_reply() {
    let dir = temp_dir("bin-malformed-note");
    let config = write_config(&dir);
    let socket = dir.join("run").join("sidecar.sock");
    let lock = dir.join("run").join("sidecar.lock");
    let args = string_args(&[
        "--config",
        config.to_str().unwrap(),
        "--socket",
        socket.to_str().unwrap(),
        "--lock-file",
        lock.to_str().unwrap(),
    ]);
    let mut child = spawn_sidecar(&args);
    wait_for_path(&socket, Duration::from_secs(5));
    let stream = UnixStream::connect(&socket).unwrap();
    let mut writer = stream.try_clone().unwrap();
    let mut reader = BufReader::new(stream);
    raw_send(
        &mut writer,
        &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"1.0"}}),
    );
    assert_eq!(raw_recv(&mut reader)["id"], 1);
    raw_send(
        &mut writer,
        &json!({"jsonrpc":"2.0","method":"note","timeoutMs":0}),
    );
    raw_send(
        &mut writer,
        &json!({"jsonrpc":"2.0","method":"note","protocolVersion":5}),
    );
    raw_send(
        &mut writer,
        &json!({"jsonrpc":"2.0","id":2,"method":"ping","params":{}}),
    );
    let response = raw_recv(&mut reader);
    assert_eq!(response["id"], 2);
    assert_eq!(response["result"]["pong"], true);
    drop(reader);
    drop(writer);

    let mut closer = connect_unix_retry(&socket, Duration::from_secs(5));
    assert_eq!(closer.initialize().unwrap()["result"]["protocolVersion"], "1.0");
    assert_eq!(closer.shutdown().unwrap()["result"]["ok"], true);
    drop(closer);
    let status = wait_child(&mut child, Duration::from_secs(5));
    assert!(status.success());
    let (stdout, stderr) = collect_output(&mut child);
    assert!(stdout.is_empty());
    assert!(stderr.contains("ignored malformed notification"), "stderr: {stderr}");
    assert!(!stderr.contains(&dir.to_string_lossy().to_string()));
}

#[cfg(target_os = "linux")]
fn proc_cpu_ticks(pid: u32) -> u64 {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).expect("read /proc stat");
    let after_comm = stat.rsplit_once(')').expect("stat comm terminator").1;
    let fields: Vec<&str> = after_comm.split_whitespace().collect();
    let utime: u64 = fields[11].parse().expect("utime");
    let stime: u64 = fields[12].parse().expect("stime");
    utime + stime
}

#[cfg(target_os = "linux")]
#[test]
fn idle_server_cpu_does_not_spin() {
    let dir = temp_dir("bin-idle-cpu");
    let config = write_config(&dir);
    let socket = dir.join("run").join("sidecar.sock");
    let lock = dir.join("run").join("sidecar.lock");
    let args = string_args(&[
        "--config",
        config.to_str().unwrap(),
        "--socket",
        socket.to_str().unwrap(),
        "--lock-file",
        lock.to_str().unwrap(),
    ]);
    let mut child = spawn_sidecar(&args);
    wait_for_path(&socket, Duration::from_secs(5));
    // Keep one idle connection open to cover the blocking connection read path too.
    let idle_reader = UnixStream::connect(&socket).expect("idle connect");
    thread::sleep(Duration::from_millis(100));
    let ticks_before = proc_cpu_ticks(child.id());
    thread::sleep(Duration::from_millis(400));
    let ticks_after = proc_cpu_ticks(child.id());
    let delta = ticks_after.saturating_sub(ticks_before);
    println!("idle_cpu_delta_ticks={delta} window_ms=400");
    assert!(
        delta <= 10,
        "idle sidecar burned {delta} CPU ticks in 400ms; must block instead of busy-looping"
    );
    drop(idle_reader);
    let mut client = connect_unix_retry(&socket, Duration::from_secs(5));
    assert_eq!(client.initialize().unwrap()["result"]["protocolVersion"], "1.0");
    assert_eq!(client.shutdown().unwrap()["result"]["ok"], true);
    drop(client);
    let status = wait_child(&mut child, Duration::from_secs(5));
    assert!(status.success());
    let (stdout, _stderr) = collect_output(&mut child);
    assert!(stdout.is_empty());
}
