// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 独立形态本地 RPC 服务入口（复用 T-I17 sidecar 传输/协议/服务循环）。

use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use dao_ipc_protocol::PROTOCOL_VERSION;
use dao_ipc_protocol::capability::CapabilityIssuer;
use dao_memory::assembly::{
    AssemblyError, AssemblyProfile, PathOverrides, assemble, dsh_home, prepare_assembly_with,
    validate_dependencies,
};
use dao_plugin_sidecar::auth::TcpAuthGate;
use dao_plugin_sidecar::config::TransportKind;
use dao_plugin_sidecar::error::SidecarError;
use dao_plugin_sidecar::runtime::{RuntimeFiles, SidecarLock, write_token_file};
use dao_plugin_sidecar::server::{
    MemoryHandler, ServerControl, ServerOptions, serve,
};
use dao_plugin_sidecar::service::{SidecarMetrics, SidecarService, ServiceLimits};
use dao_plugin_sidecar::transport::BoundListener;

/// 本地 RPC 服务启动配置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServeConfig {
    pub overrides: PathOverrides,
    pub transport: TransportKind,
    pub socket_path: PathBuf,
    pub tcp_listen: String,
    pub token_file: PathBuf,
    pub lock_file: PathBuf,
    pub queue_capacity: usize,
    pub max_connections: usize,
    pub max_request_bytes: usize,
    pub max_response_bytes: usize,
    pub request_timeout_ms: u64,
    pub graceful_timeout_ms: u64,
    pub idle_timeout_ms: Option<u64>,
    pub watch_stdin: bool,
}

fn parse_positive(value: &str, flag: &str) -> Result<u64, String> {
    value
        .parse::<u64>()
        .ok()
        .filter(|number| *number >= 1)
        .ok_or_else(|| format!("{flag} must be a positive integer"))
}

fn env_value<F: Fn(&str) -> Option<String>>(lookup: &F, key: &str) -> Option<String> {
    lookup(key).filter(|value| !value.trim().is_empty())
}

fn take_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("{flag} requires a value"))
}

impl ServeConfig {
    /// 解析参数（在环境默认值之上覆盖）；`Ok(None)` 表示帮助。
    pub fn parse<F: Fn(&str) -> Option<String>>(
        args: &[String],
        lookup: &F,
    ) -> Result<Option<Self>, String> {
        let mut overrides = PathOverrides::default();
        let mut transport_raw = env_value(lookup, "DSH_DAO_STANDALONE_TRANSPORT");
        let mut socket: Option<PathBuf> = env_value(lookup, "DSH_DAO_STANDALONE_SOCKET")
            .map(PathBuf::from);
        let mut listen = env_value(lookup, "DSH_DAO_STANDALONE_LISTEN");
        let mut token_file: Option<PathBuf> =
            env_value(lookup, "DSH_DAO_STANDALONE_TOKEN_FILE").map(PathBuf::from);
        let mut lock_file: Option<PathBuf> =
            env_value(lookup, "DSH_DAO_STANDALONE_LOCK_FILE").map(PathBuf::from);
        let mut queue_capacity = 64usize;
        let mut max_connections = 16usize;
        let mut max_request_bytes = 1_048_576usize;
        let mut max_response_bytes = 4_194_304usize;
        let mut request_timeout_ms = 30_000u64;
        let mut graceful_timeout_ms = 5_000u64;
        let mut idle_timeout_ms: Option<u64> = None;
        let mut watch_stdin = false;

        let mut index = 0usize;
        while index < args.len() {
            let flag = args[index].as_str();
            match flag {
                "--help" | "-h" => return Ok(None),
                "--config" => overrides.config = Some(PathBuf::from(take_value(args, &mut index, flag)?)),
                "--ledger" => overrides.ledger = Some(PathBuf::from(take_value(args, &mut index, flag)?)),
                "--cold" => overrides.cold = Some(PathBuf::from(take_value(args, &mut index, flag)?)),
                "--vector-index" => {
                    overrides.vector_index =
                        Some(PathBuf::from(take_value(args, &mut index, flag)?))
                }
                "--alias-vector-index" => {
                    overrides.alias_vector_index =
                        Some(PathBuf::from(take_value(args, &mut index, flag)?))
                }
                "--p2-state" => {
                    overrides.p2_state = Some(PathBuf::from(take_value(args, &mut index, flag)?))
                }
                "--working-memory" => {
                    overrides.working_memory =
                        Some(PathBuf::from(take_value(args, &mut index, flag)?))
                }
                "--transport" => transport_raw = Some(take_value(args, &mut index, flag)?),
                "--socket" => {
                    socket = Some(PathBuf::from(take_value(args, &mut index, flag)?));
                }
                "--listen" => listen = Some(take_value(args, &mut index, flag)?),
                "--token-file" => {
                    token_file = Some(PathBuf::from(take_value(args, &mut index, flag)?));
                }
                "--lock-file" => {
                    lock_file = Some(PathBuf::from(take_value(args, &mut index, flag)?));
                }
                "--queue-capacity" => {
                    queue_capacity = parse_positive(&take_value(args, &mut index, flag)?, flag)?
                        as usize;
                }
                "--max-connections" => {
                    max_connections = parse_positive(&take_value(args, &mut index, flag)?, flag)?
                        as usize;
                }
                "--max-request-bytes" => {
                    max_request_bytes = parse_positive(&take_value(args, &mut index, flag)?, flag)?
                        as usize;
                }
                "--max-response-bytes" => {
                    max_response_bytes =
                        parse_positive(&take_value(args, &mut index, flag)?, flag)? as usize;
                }
                "--timeout-ms" => {
                    request_timeout_ms = parse_positive(&take_value(args, &mut index, flag)?, flag)?;
                }
                "--graceful-timeout-ms" => {
                    graceful_timeout_ms =
                        parse_positive(&take_value(args, &mut index, flag)?, flag)?;
                }
                "--idle-timeout-ms" => {
                    idle_timeout_ms =
                        Some(parse_positive(&take_value(args, &mut index, flag)?, flag)?);
                }
                "--watch-stdin" => watch_stdin = true,
                other => return Err(format!("unknown argument {other}")),
            }
            index += 1;
        }

        let transport = match transport_raw {
            Some(value) => TransportKind::parse(&value)
                .ok_or_else(|| "--transport must be unix or tcp".to_owned())?,
            None => TransportKind::platform_default(),
        };
        let runtime_dir = dsh_home(&|key| lookup(key)).join("run");
        let socket_path = socket.unwrap_or_else(|| runtime_dir.join("dao-standalone.sock"));
        let token_file = token_file.unwrap_or_else(|| runtime_dir.join("dao-standalone.token"));
        let lock_file = lock_file.unwrap_or_else(|| runtime_dir.join("dao-standalone.lock"));
        let tcp_listen = listen.unwrap_or_else(|| "127.0.0.1:0".to_owned());
        match transport {
            TransportKind::Unix => {
                if socket_path.as_os_str().is_empty() {
                    return Err("unix transport requires --socket or DSH_DAO_STANDALONE_SOCKET".to_owned());
                }
            }
            TransportKind::Tcp => {
                let address: std::net::SocketAddr = tcp_listen
                    .parse()
                    .map_err(|_| "--listen must be 127.0.0.1:PORT".to_owned())?;
                if !address.ip().is_loopback() || address.ip().to_string() != "127.0.0.1" {
                    return Err("tcp transport must bind 127.0.0.1 only".to_owned());
                }
                if token_file.as_os_str().is_empty() {
                    return Err("tcp transport requires a token file path".to_owned());
                }
            }
        }
        Ok(Some(Self {
            overrides,
            transport,
            socket_path,
            tcp_listen,
            token_file,
            lock_file,
            queue_capacity,
            max_connections,
            max_request_bytes,
            max_response_bytes,
            request_timeout_ms,
            graceful_timeout_ms,
            idle_timeout_ms,
            watch_stdin,
        }))
    }
}

/// 把 sidecar 错误映射成安全的装配错误（不泄露绝对路径/凭据/正文）。
pub fn map_sidecar_error(error: SidecarError) -> AssemblyError {
    match error {
        SidecarError::AlreadyRunning => AssemblyError::new(
            "MEMORY_CONFLICT",
            "already_running",
            "standalone server is already running (single instance lock held)",
        ),
        SidecarError::Config(message) => {
            AssemblyError::new("MEMORY_INPUT_INVALID", "config", message)
        }
        SidecarError::Memory(error) => AssemblyError::new(
            error.code_str(),
            "dependency_unavailable",
            "memory initialization failed",
        ),
        SidecarError::Io(_) => AssemblyError::new(
            "MEMORY_INPUT_INVALID",
            "io",
            "local RPC I/O failed",
        ),
        SidecarError::Runtime(message) => {
            AssemblyError::new("MEMORY_INPUT_INVALID", "rpc_startup", message)
        }
    }
}

fn spawn_stdin_watcher(control: ServerControl) {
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
                Ok(_) => {}
            }
        }
    });
}

/// 启动本地 RPC 服务（Unix socket 或 127.0.0.1 TCP + 一次性令牌）。
pub fn serve_local_rpc<F: Fn(&str) -> Option<String>>(
    config: ServeConfig,
    lookup: &F,
) -> Result<(), AssemblyError> {
    // 先完成配置解析/依赖校验，再获取单实例锁；配置失败不残留 lock 文件。
    let inputs = prepare_assembly_with(lookup, AssemblyProfile::Standalone, &config.overrides)?;
    let _ = validate_dependencies(
        &inputs.document,
        inputs.profile,
        &inputs.embedding_env,
        inputs.credentials.as_deref(),
        inputs.embedding_transport.is_some(),
    )?;
    let _lock = SidecarLock::acquire(&config.lock_file).map_err(map_sidecar_error)?;
    let mut runtime_files = RuntimeFiles::new();
    let runtime = assemble(inputs)?;
    let issuer = CapabilityIssuer::from_random().map_err(|error| {
        map_sidecar_error(SidecarError::Io(error))
    })?;
    let metrics = Arc::new(SidecarMetrics::default());
    let limits = ServiceLimits {
        max_request_bytes: config.max_request_bytes,
        max_response_bytes: config.max_response_bytes,
        queue_capacity: config.queue_capacity,
        max_connections: config.max_connections,
        request_timeout_ms: config.request_timeout_ms,
    };
    let service = SidecarService::from_parts(
        runtime.config.clone(),
        runtime.registry,
        runtime.memory_service,
        Some(runtime.document.clone()),
        issuer,
        config.transport,
        limits,
        metrics.clone(),
    );
    let handler = MemoryHandler::new(service);

    let (listener, auth): (BoundListener, Option<Arc<TcpAuthGate>>) = match config.transport {
        TransportKind::Unix => {
            #[cfg(unix)]
            {
                let listener = BoundListener::bind_unix(&config.socket_path)
                    .map_err(map_sidecar_error)?;
                runtime_files.set_socket(config.socket_path.clone());
                (listener, None)
            }
            #[cfg(not(unix))]
            {
                return Err(AssemblyError::new(
                    "MEMORY_INPUT_INVALID",
                    "rpc_startup",
                    "unix socket transport is unavailable on this platform",
                ));
            }
        }
        TransportKind::Tcp => {
            let listener =
                BoundListener::bind_tcp(&config.tcp_listen).map_err(map_sidecar_error)?;
            let address = listener
                .local_addr()
                .map_err(|error| map_sidecar_error(SidecarError::Io(error)))?;
            let gate = TcpAuthGate::from_random()
                .map_err(|error| map_sidecar_error(SidecarError::Io(error)))?;
            write_token_file(&config.token_file, gate.token(), &address, PROTOCOL_VERSION)
                .map_err(map_sidecar_error)?;
            runtime_files.set_token(config.token_file.clone());
            (listener, Some(Arc::new(gate)))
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
    if config.watch_stdin {
        spawn_stdin_watcher(control.clone());
    }
    let outcome = serve(listener, auth, handler, options, control, metrics);
    runtime_files.cleanup();
    outcome.map_err(map_sidecar_error)
}
