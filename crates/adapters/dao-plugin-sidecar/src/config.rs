// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! sidecar 配置：Unix 文件系统 socket 主用，Windows/跨平台回退为 127.0.0.1
//! 回环 TCP + 一次性令牌。路径/上限由 CLI 参数或环境变量给定。

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use crate::error::SidecarError;

/// 传输选择。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    Unix,
    Tcp,
}

impl TransportKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unix => "unix",
            Self::Tcp => "tcp",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "unix" => Some(Self::Unix),
            "tcp" => Some(Self::Tcp),
            _ => None,
        }
    }

    /// 当前平台默认传输：Unix 主用文件系统 socket，其余回退 TCP。
    pub const fn platform_default() -> Self {
        if cfg!(unix) { Self::Unix } else { Self::Tcp }
    }
}

/// sidecar 运行配置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidecarConfig {
    pub transport: TransportKind,
    pub socket_path: Option<PathBuf>,
    pub tcp_listen: String,
    pub token_file: Option<PathBuf>,
    pub lock_file: PathBuf,
    pub memory_config_path: Option<PathBuf>,
    pub ledger_path: Option<PathBuf>,
    pub queue_capacity: usize,
    pub max_connections: usize,
    pub max_request_bytes: usize,
    pub max_response_bytes: usize,
    pub request_timeout_ms: u64,
    pub graceful_timeout_ms: u64,
    pub parent_poll_ms: u64,
    pub idle_timeout_ms: Option<u64>,
    pub watch_stdin: bool,
    pub parent_pid: Option<u32>,
}

/// 默认队列/并发/帧上限。
pub const DEFAULT_QUEUE_CAPACITY: usize = 64;
pub const DEFAULT_MAX_CONNECTIONS: usize = 16;
pub const DEFAULT_MAX_REQUEST_BYTES: usize = 1_048_576;
pub const DEFAULT_MAX_RESPONSE_BYTES: usize = 4_194_304;
pub const DEFAULT_REQUEST_TIMEOUT_MS: u64 = 30_000;
pub const DEFAULT_GRACEFUL_TIMEOUT_MS: u64 = 5_000;
pub const DEFAULT_PARENT_POLL_MS: u64 = 200;

fn dsh_home<F: Fn(&str) -> Option<String>>(lookup: &F) -> PathBuf {
    if let Some(home) = lookup("DSH_HOME")
        && !home.is_empty()
    {
        return PathBuf::from(home);
    }
    if let Some(home) = lookup("HOME")
        && !home.is_empty()
    {
        return PathBuf::from(home).join(".dsh");
    }
    PathBuf::from(".dsh")
}

fn default_runtime_dir<F: Fn(&str) -> Option<String>>(lookup: &F) -> PathBuf {
    dsh_home(lookup).join("run")
}

fn parse_usize(value: &str, flag: &str) -> Result<usize, SidecarError> {
    value
        .parse::<usize>()
        .ok()
        .filter(|number| *number >= 1)
        .ok_or_else(|| SidecarError::Config(format!("{flag} must be a positive integer")))
}

fn parse_u64(value: &str, flag: &str) -> Result<u64, SidecarError> {
    value
        .parse::<u64>()
        .ok()
        .filter(|number| *number >= 1)
        .ok_or_else(|| SidecarError::Config(format!("{flag} must be a positive integer")))
}

impl SidecarConfig {
    /// 基于环境变量的默认配置。
    pub fn from_env_with<F: Fn(&str) -> Option<String>>(lookup: &F) -> Self {
        let transport = lookup("DSH_DAO_SIDECAR_TRANSPORT")
            .and_then(|value| TransportKind::parse(&value))
            .unwrap_or_else(TransportKind::platform_default);
        let runtime_dir = default_runtime_dir(lookup);
        let socket_path = lookup("DSH_DAO_SIDECAR_SOCKET")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                (transport == TransportKind::Unix)
                    .then(|| runtime_dir.join("dao-sidecar.sock"))
            });
        let tcp_listen = lookup("DSH_DAO_SIDECAR_LISTEN")
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "127.0.0.1:0".to_owned());
        let token_file = lookup("DSH_DAO_SIDECAR_TOKEN_FILE")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                (transport == TransportKind::Tcp)
                    .then(|| runtime_dir.join("dao-sidecar.token"))
            });
        let lock_file = lookup("DSH_DAO_SIDECAR_LOCK_FILE")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| runtime_dir.join("dao-sidecar.lock"));
        let memory_config_path = lookup("DSH_DAO_SIDECAR_CONFIG")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let ledger_path = lookup("DSH_DAO_SIDECAR_LEDGER")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let watch_stdin = matches!(
            lookup("DSH_DAO_SIDECAR_WATCH_STDIN").as_deref(),
            Some("1") | Some("true") | Some("yes")
        );
        let parent_pid = lookup("DSH_DAO_SIDECAR_PARENT_PID").and_then(|value| value.parse().ok());
        let idle_timeout_ms = lookup("DSH_DAO_SIDECAR_IDLE_TIMEOUT_MS").and_then(|value| value.parse().ok());
        Self {
            transport,
            socket_path,
            tcp_listen,
            token_file,
            lock_file,
            memory_config_path,
            ledger_path,
            queue_capacity: DEFAULT_QUEUE_CAPACITY,
            max_connections: DEFAULT_MAX_CONNECTIONS,
            max_request_bytes: DEFAULT_MAX_REQUEST_BYTES,
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
            request_timeout_ms: DEFAULT_REQUEST_TIMEOUT_MS,
            graceful_timeout_ms: DEFAULT_GRACEFUL_TIMEOUT_MS,
            parent_poll_ms: DEFAULT_PARENT_POLL_MS,
            idle_timeout_ms,
            watch_stdin,
            parent_pid,
        }
    }

    pub fn from_env() -> Self {
        Self::from_env_with(&|key| std::env::var(key).ok())
    }

    /// 解析 CLI 参数（在环境默认值之上覆盖）。
    pub fn parse_args<I>(args: I) -> Result<Self, SidecarError>
    where
        I: IntoIterator<Item = String>,
    {
        let mut config = Self::from_env();
        let args: Vec<String> = args.into_iter().collect();
        let mut index = 0;
        while index < args.len() {
            let flag = args[index].as_str();
            let next = |index: &mut usize, flag: &str| -> Result<String, SidecarError> {
                *index += 1;
                args.get(*index)
                    .cloned()
                    .ok_or_else(|| SidecarError::Config(format!("{flag} requires a value")))
            };
            match flag {
                "--config" => {
                    config.memory_config_path = Some(PathBuf::from(next(&mut index, flag)?));
                }
                "--transport" => {
                    let value = next(&mut index, flag)?;
                    config.transport = TransportKind::parse(&value)
                        .ok_or_else(|| SidecarError::Config("--transport must be unix or tcp".to_owned()))?;
                }
                "--socket" => {
                    config.socket_path = Some(PathBuf::from(next(&mut index, flag)?));
                }
                "--listen" => {
                    config.tcp_listen = next(&mut index, flag)?;
                }
                "--token-file" => {
                    config.token_file = Some(PathBuf::from(next(&mut index, flag)?));
                }
                "--lock-file" => {
                    config.lock_file = PathBuf::from(next(&mut index, flag)?);
                }
                "--ledger" => {
                    config.ledger_path = Some(PathBuf::from(next(&mut index, flag)?));
                }
                "--queue-capacity" => {
                    let value = next(&mut index, flag)?;
                    config.queue_capacity = parse_usize(&value, flag)?;
                }
                "--max-connections" => {
                    let value = next(&mut index, flag)?;
                    config.max_connections = parse_usize(&value, flag)?;
                }
                "--max-request-bytes" => {
                    let value = next(&mut index, flag)?;
                    config.max_request_bytes = parse_usize(&value, flag)?;
                }
                "--max-response-bytes" => {
                    let value = next(&mut index, flag)?;
                    config.max_response_bytes = parse_usize(&value, flag)?;
                }
                "--timeout-ms" => {
                    let value = next(&mut index, flag)?;
                    config.request_timeout_ms = parse_u64(&value, flag)?;
                }
                "--graceful-timeout-ms" => {
                    let value = next(&mut index, flag)?;
                    config.graceful_timeout_ms = parse_u64(&value, flag)?;
                }
                "--parent-poll-ms" => {
                    let value = next(&mut index, flag)?;
                    config.parent_poll_ms = parse_u64(&value, flag)?;
                }
                "--idle-timeout-ms" => {
                    let value = next(&mut index, flag)?;
                    config.idle_timeout_ms = Some(parse_u64(&value, flag)?);
                }
                "--parent-pid" => {
                    let value = next(&mut index, flag)?;
                    config.parent_pid = Some(
                        value
                            .parse::<u32>()
                            .ok()
                            .filter(|pid| *pid > 0)
                            .ok_or_else(|| SidecarError::Config("--parent-pid must be a positive integer".to_owned()))?,
                    );
                }
                "--watch-stdin" => {
                    config.watch_stdin = true;
                }
                "--help" | "-h" => {
                    return Err(SidecarError::Config(
                        "usage: dao-plugin-sidecar [--config PATH] [--transport unix|tcp] [--socket PATH] [--listen 127.0.0.1:PORT] [--token-file PATH] [--lock-file PATH] [--ledger PATH] [--queue-capacity N] [--max-connections N] [--max-request-bytes N] [--max-response-bytes N] [--timeout-ms N] [--graceful-timeout-ms N] [--parent-poll-ms N] [--parent-pid PID] [--watch-stdin] [--idle-timeout-ms N]".to_owned(),
                    ));
                }
                other => {
                    return Err(SidecarError::Config(format!(
                        "unknown argument {other}"
                    )));
                }
            }
            index += 1;
        }
        config.validate()?;
        Ok(config)
    }

    /// 校验传输路径/上限；TCP 只允许 127.0.0.1 回环地址。
    pub fn validate(&self) -> Result<(), SidecarError> {
        if self.queue_capacity < 1 {
            return Err(SidecarError::Config("queue capacity must be >= 1".to_owned()));
        }
        if self.max_connections < 1 {
            return Err(SidecarError::Config("max connections must be >= 1".to_owned()));
        }
        if self.max_request_bytes < 1 || self.max_response_bytes < 1 {
            return Err(SidecarError::Config("frame limits must be >= 1".to_owned()));
        }
        if self.request_timeout_ms < 1 {
            return Err(SidecarError::Config("request timeout must be >= 1".to_owned()));
        }
        match self.transport {
            TransportKind::Unix => {
                if self.socket_path.as_ref().is_none_or(|path| path.as_os_str().is_empty()) {
                    return Err(SidecarError::Config(
                        "unix transport requires --socket or DSH_DAO_SIDECAR_SOCKET".to_owned(),
                    ));
                }
            }
            TransportKind::Tcp => {
                let address: SocketAddr = self.tcp_listen.parse().map_err(|_| {
                    SidecarError::Config("--listen must be 127.0.0.1:PORT".to_owned())
                })?;
                if !address.ip().is_loopback() || address.ip().to_string() != "127.0.0.1" {
                    return Err(SidecarError::Config(
                        "tcp transport must bind 127.0.0.1 only".to_owned(),
                    ));
                }
                if self.token_file.as_ref().is_none_or(|path| path.as_os_str().is_empty()) {
                    return Err(SidecarError::Config(
                        "tcp transport requires a token file path".to_owned(),
                    ));
                }
            }
        }
        Ok(())
    }

    /// 运行时目录（socket 或 token 文件所在目录）。
    pub fn runtime_dir(&self) -> PathBuf {
        let path = match self.transport {
            TransportKind::Unix => self.socket_path.as_deref(),
            TransportKind::Tcp => self.token_file.as_deref(),
        };
        path.and_then(Path::parent)
            .filter(|parent| !parent.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.lock_file.parent().map(Path::to_path_buf).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> SidecarConfig {
        SidecarConfig {
            transport: TransportKind::Unix,
            socket_path: Some(PathBuf::from("/tmp/dao-sidecar-test.sock")),
            tcp_listen: "127.0.0.1:0".to_owned(),
            token_file: None,
            lock_file: PathBuf::from("/tmp/dao-sidecar-test.lock"),
            memory_config_path: None,
            ledger_path: None,
            queue_capacity: 4,
            max_connections: 4,
            max_request_bytes: 1024,
            max_response_bytes: 2048,
            request_timeout_ms: 1000,
            graceful_timeout_ms: 1000,
            parent_poll_ms: 100,
            idle_timeout_ms: None,
            watch_stdin: false,
            parent_pid: None,
        }
    }

    #[test]
    fn rejects_non_loopback_tcp() {
        let mut config = base();
        config.transport = TransportKind::Tcp;
        config.socket_path = None;
        config.token_file = Some(PathBuf::from("/tmp/dao-sidecar-test.token"));
        config.tcp_listen = "0.0.0.0:0".to_owned();
        assert!(config.validate().is_err());
        config.tcp_listen = "192.168.1.10:0".to_owned();
        assert!(config.validate().is_err());
        config.tcp_listen = "127.0.0.1:0".to_owned();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn parses_cli_overrides_and_rejects_unknown() {
        let config = SidecarConfig::parse_args([
            "--transport".to_owned(),
            "unix".to_owned(),
            "--socket".to_owned(),
            "/tmp/x.sock".to_owned(),
            "--lock-file".to_owned(),
            "/tmp/x.lock".to_owned(),
            "--queue-capacity".to_owned(),
            "8".to_owned(),
            "--watch-stdin".to_owned(),
        ])
        .unwrap();
        assert_eq!(config.queue_capacity, 8);
        assert!(config.watch_stdin);
        assert!(SidecarConfig::parse_args(["--nope".to_owned()]).is_err());
    }
}
