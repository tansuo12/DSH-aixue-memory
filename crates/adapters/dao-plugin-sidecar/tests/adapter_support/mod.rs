// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use dao_plugin_sidecar::adapter::{AdapterOptions, AdapterTick, PluginAdapter, SupervisorPolicy};
use dao_plugin_sidecar::config::{SidecarConfig, TransportKind};
use serde_json::{Value, json};

pub fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "dao-adapter-test-{}-{label}-{sequence}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("create temp dir");
    path
}

pub fn sidecar_bin() -> &'static str {
    env!("CARGO_BIN_EXE_dao-plugin-sidecar")
}

pub fn base_config_value() -> Value {
    json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "toolsEnabled": true,
                "scope": { "tenantId": "t", "workspaceId": "w", "ownerId": "o" },
                "capabilityMode": "off",
                "p2Enabled": false
            }
        }
    })
}

pub fn write_config(dir: &Path, value: &Value) -> PathBuf {
    let path = dir.join("config.json");
    std::fs::write(&path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
    path
}

pub fn sidecar_config(dir: &Path, config_path: Option<&Path>) -> SidecarConfig {
    let mut config = SidecarConfig::from_env_with(&|_| None);
    config.transport = TransportKind::Unix;
    config.socket_path = Some(dir.join("run").join("sidecar.sock"));
    config.lock_file = dir.join("run").join("sidecar.lock");
    config.ledger_path = Some(dir.join("ledger.sqlite"));
    config.memory_config_path = config_path.map(Path::to_path_buf);
    config.queue_capacity = 8;
    config.max_connections = 4;
    config.max_request_bytes = 1_048_576;
    config.max_response_bytes = 4_194_304;
    config.request_timeout_ms = 5_000;
    config.graceful_timeout_ms = 2_000;
    config.parent_poll_ms = 50;
    config.idle_timeout_ms = None;
    config.watch_stdin = false;
    config.parent_pid = None;
    config
}

pub fn adapter_options(dir: &Path, config_path: &Path) -> AdapterOptions {
    let mut options = AdapterOptions::new(
        PathBuf::from(sidecar_bin()),
        sidecar_config(dir, Some(config_path)),
    );
    options.policy = SupervisorPolicy {
        startup_timeout_ms: 5_000,
        shutdown_timeout_ms: 2_000,
        max_restarts: 1,
        restart_backoff_ms: 0,
        poll_interval_ms: 10,
    };
    options
}

pub fn wait_until<F: FnMut() -> bool>(mut check: F, timeout: Duration, label: &str) {
    let deadline = Instant::now() + timeout;
    loop {
        if check() {
            return;
        }
        if Instant::now() >= deadline {
            panic!("timed out waiting for {label}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn poll_until<F: FnMut(&AdapterTick) -> bool>(
    adapter: &mut PluginAdapter,
    now_ms: u64,
    timeout: Duration,
    label: &str,
    mut check: F,
) -> AdapterTick {
    let deadline = Instant::now() + timeout;
    loop {
        let tick = adapter.poll(now_ms);
        if check(&tick) {
            return tick;
        }
        if Instant::now() >= deadline {
            panic!("timed out waiting for {label}; last tick={tick:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn new_started_adapter(options: AdapterOptions) -> PluginAdapter {
    let mut adapter = PluginAdapter::new(options).expect("build adapter");
    adapter.apply().expect("apply adapter");
    adapter.start().expect("start adapter");
    adapter
}
