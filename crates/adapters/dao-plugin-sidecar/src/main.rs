// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! `dao-plugin-sidecar` — DSH-DAO sidecar 可执行体（T-I17）。
//!
//! stdout 始终为空；所有诊断只写 stderr，且不包含请求正文、凭据或绝对私有路径。
//! 生命周期：单实例锁 → 装配记忆服务 → 绑定传输 → 服务循环 → 优雅清理。
#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use dao_config::document::load_config_file;
use dao_core::ledger::{Ledger, Scope};
use dao_ipc_protocol::capability::CapabilityIssuer;
use dao_ipc_protocol::PROTOCOL_VERSION;
use dao_plugin_sidecar::auth::TcpAuthGate;
use dao_plugin_sidecar::config::{SidecarConfig, TransportKind};
use dao_plugin_sidecar::error::SidecarError;
use dao_plugin_sidecar::runtime::{RuntimeFiles, SidecarLock, write_token_file};
use dao_plugin_sidecar::server::{
    MemoryHandler, ServerControl, ServerOptions, serve,
};
use dao_plugin_sidecar::service::{SidecarMetrics, SidecarService, ServiceLimits};
use dao_plugin_sidecar::transport::BoundListener;
use dao_memory::config::MemoryCoreConfig;
use dao_memory::tool_handlers::ToolStore;


const LEDGER_OPEN_ERROR: &str = "configured ledger could not be opened";
const LEDGER_IN_MEMORY_ERROR: &str = "in-memory ledger could not be opened";

fn configured_scope() -> Scope {
    let read = |key: &str, default: &str| {
        std::env::var(key)
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| default.to_owned())
    };
    Scope {
        tenant_id: read("DSH_MEMORY_TENANT", "local"),
        workspace_id: read("DSH_MEMORY_WORKSPACE", "workspace"),
        owner_id: read("DSH_MEMORY_OWNER", "host"),
    }
}

fn load_memory_config(
    config: &SidecarConfig,
) -> Result<(MemoryCoreConfig, Option<dao_config::ResolvedConfigDocument>), SidecarError> {
    if let Some(path) = &config.memory_config_path {
        let loaded = load_config_file(path)
            .map_err(|error| SidecarError::Config(error.to_string()))?;
        let memory = MemoryCoreConfig::from_resolved_document(&loaded.document)?;
        Ok((memory, Some(loaded.document)))
    } else {
        let mut memory = MemoryCoreConfig::default();
        memory.tools_enabled = true;
        memory.scope = Some(configured_scope());
        Ok((memory, None))
    }
}

fn spawn_control_watchers(config: &SidecarConfig, control: &ServerControl) {
    if config.watch_stdin {
        let control = control.clone();
        thread::spawn(move || {
            let mut stdin = std::io::stdin();
            let mut buffer = [0u8; 64];
            loop {
                if control.is_shutdown() {
                    break;
                }
                match stdin.read(&mut buffer) {
                    Ok(0) | Err(_) => {
                        control.request_shutdown();
                        break;
                    }
                    Ok(_) => {
                        // 输入内容被丢弃，不进入日志或协议。
                    }
                }
            }
        });
    }
    if let Some(parent_pid) = config.parent_pid {
        let control = control.clone();
        let poll = Duration::from_millis(config.parent_poll_ms.max(10));
        thread::spawn(move || {
            loop {
                if control.is_shutdown() {
                    break;
                }
                if !parent_alive(parent_pid) {
                    control.request_shutdown();
                    break;
                }
                thread::sleep(poll);
            }
        });
    }
}

#[cfg(target_os = "linux")]
fn parent_alive(pid: u32) -> bool {
    std::path::Path::new("/proc").join(pid.to_string()).exists()
}

#[cfg(not(target_os = "linux"))]
fn parent_alive(_pid: u32) -> bool {
    // 非 Linux 平台不引入 FFI/不安全代码；由 stdin EOF 与父进程关闭管道触发关停，
    // Windows 实机验证归 T-V30（见 docs/rust-rewrite/sidecar-ipc.md）。
    true
}

fn run() -> Result<(), SidecarError> {
    let config = SidecarConfig::parse_args(std::env::args().skip(1))?;
    config.validate()?;
    let _lock = SidecarLock::acquire(&config.lock_file)?;
    let mut runtime_files = RuntimeFiles::new();

    let (memory_config, document) = load_memory_config(&config)?;
    let store: Box<dyn ToolStore> = match &config.ledger_path {
        Some(path) => Box::new(
            Ledger::open(path)
                .map_err(|error| SidecarError::runtime(format!("{LEDGER_OPEN_ERROR}: {}", error.code().as_str())))?,
        ),
        None => Box::new(
            Ledger::open_in_memory()
                .map_err(|error| SidecarError::runtime(format!("{LEDGER_IN_MEMORY_ERROR}: {}", error.code().as_str())))?,
        ),
    };
    let issuer = CapabilityIssuer::from_random().map_err(SidecarError::Io)?;
    let metrics = Arc::new(SidecarMetrics::default());
    let limits = ServiceLimits {
        max_request_bytes: config.max_request_bytes,
        max_response_bytes: config.max_response_bytes,
        queue_capacity: config.queue_capacity,
        max_connections: config.max_connections,
        request_timeout_ms: config.request_timeout_ms,
    };
    let service = SidecarService::new(
        memory_config,
        store,
        document,
        issuer,
        config.transport,
        limits,
        metrics.clone(),
    )?;
    let handler = MemoryHandler::new(service);

    let (listener, auth) = match config.transport {
        TransportKind::Unix => {
            #[cfg(unix)]
            {
                let socket = config
                    .socket_path
                    .clone()
                    .ok_or_else(|| SidecarError::Config("unix socket path missing".to_owned()))?;
                let listener = BoundListener::bind_unix(&socket)?;
                runtime_files.set_socket(socket);
                (listener, None)
            }
            #[cfg(not(unix))]
            {
                return Err(SidecarError::Config(
                    "unix socket transport is unavailable on this platform".to_owned(),
                ));
            }
        }
        TransportKind::Tcp => {
            let token_path = config
                .token_file
                .clone()
                .ok_or_else(|| SidecarError::Config("token file path missing".to_owned()))?;
            let listener = BoundListener::bind_tcp(&config.tcp_listen)?;
            let address = listener.local_addr().map_err(SidecarError::Io)?;
            let gate = TcpAuthGate::from_random().map_err(SidecarError::Io)?;
            write_token_file(&token_path, gate.token(), &address, PROTOCOL_VERSION)?;
            runtime_files.set_token(token_path);
            (listener, Some(Arc::new(gate) as Arc<TcpAuthGate>))
        }
    };

    let options = ServerOptions {
        queue_capacity: config.queue_capacity,
        max_connections: config.max_connections,
        max_request_bytes: config.max_request_bytes,
        max_response_bytes: config.max_response_bytes,
        default_timeout_ms: config.request_timeout_ms,
        graceful_timeout_ms: config.graceful_timeout_ms,
        idle_timeout_ms: config.idle_timeout_ms,
    };
    let control = ServerControl::new();
    spawn_control_watchers(&config, &control);
    serve(listener, auth, handler, options, control, metrics)?;
    runtime_files.cleanup();
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let mut stderr = std::io::stderr();
            let _ = writeln!(stderr, "sidecar: startup failed: {error}");
            let _ = stderr.flush();
            ExitCode::from(1)
        }
    }
}
