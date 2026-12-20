// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! sidecar 进程启动与监督（T-I19）。
//!
//! - 按 `SidecarConfig` 生成参数并启动 `dao-plugin-sidecar`；
//! - 持有子进程 stdin 管道（`--watch-stdin`）并在停止/丢弃时关闭，配合
//!   `--parent-pid` 完成孤儿回收；不创建后台守护进程；
//! - 等待 socket/令牌就绪后连接并严格 `initialize` 协议 `1.0`；
//! - 捕获 stdout（应为空）与 stderr 尾部（仅用于分类，不含路径/凭据）；
//! - 监督逻辑（重启/退避/降级）由 `PluginAdapter::poll` 驱动，保持同步、无异步运行时。

use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::config::{SidecarConfig, TransportKind};

use super::AdapterError;
use super::config_bridge::sidecar_args;
use super::remote_bridge::RemoteBridge;

/// 监督策略（同步、由宿主轮询驱动）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SupervisorPolicy {
    pub startup_timeout_ms: u64,
    pub shutdown_timeout_ms: u64,
    pub max_restarts: u32,
    pub restart_backoff_ms: u64,
    pub poll_interval_ms: u64,
}

impl Default for SupervisorPolicy {
    fn default() -> Self {
        Self {
            startup_timeout_ms: 5_000,
            shutdown_timeout_ms: 3_000,
            max_restarts: 3,
            restart_backoff_ms: 100,
            poll_interval_ms: 20,
        }
    }
}

/// 启动失败分类（诊断用，不新增稳定错误码）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupCategory {
    SpawnFailed,
    ExitedEarly,
    AlreadyRunning,
    ConfigRejected,
    ConnectTimeout,
    ProtocolRejected,
}

impl StartupCategory {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SpawnFailed => "spawn_failed",
            Self::ExitedEarly => "exited_early",
            Self::AlreadyRunning => "already_running",
            Self::ConfigRejected => "config_rejected",
            Self::ConnectTimeout => "connect_timeout",
            Self::ProtocolRejected => "protocol_rejected",
        }
    }
}

/// 子进程退出信息。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildExit {
    pub success: bool,
    pub code: Option<i32>,
    pub category: Option<StartupCategory>,
    pub stdout_bytes: usize,
    pub stderr_tail: Vec<String>,
}

struct ManagedChild {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout_handle: Option<JoinHandle<()>>,
    stderr_handle: Option<JoinHandle<()>>,
    stdout_bytes: Arc<AtomicUsize>,
    stderr_lines: Arc<Mutex<Vec<String>>>,
}

const STDERR_TAIL_LIMIT: usize = 16;

fn truncate_line(line: &str) -> String {
    line.chars().take(256).collect()
}

impl ManagedChild {
    fn spawn(binary: &PathBuf, config: &SidecarConfig) -> Result<Self, AdapterError> {
        let mut command = Command::new(binary);
        command
            .args(sidecar_args(config))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|error| AdapterError::Startup {
            category: StartupCategory::SpawnFailed,
            detail: Some(error.kind()),
        })?;
        let stdin = child.stdin.take();
        let stdout_bytes = Arc::new(AtomicUsize::new(0));
        let stderr_lines = Arc::new(Mutex::new(Vec::new()));
        let stdout_handle = child.stdout.take().map(|mut pipe| {
            let counter = Arc::clone(&stdout_bytes);
            thread::spawn(move || {
                let mut buffer = [0u8; 1024];
                loop {
                    match pipe.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(read) => {
                            counter.fetch_add(read, Ordering::Relaxed);
                        }
                    }
                }
            })
        });
        let stderr_handle = child.stderr.take().map(|pipe| {
            let lines = Arc::clone(&stderr_lines);
            thread::spawn(move || {
                let reader = BufReader::new(pipe);
                for line in reader.lines().map_while(Result::ok) {
                    let mut guard = lines.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                    if guard.len() >= STDERR_TAIL_LIMIT {
                        guard.remove(0);
                    }
                    guard.push(truncate_line(&line));
                }
            })
        });
        Ok(Self {
            child,
            stdin,
            stdout_handle,
            stderr_handle,
            stdout_bytes,
            stderr_lines,
        })
    }

    fn close_stdin(&mut self) {
        self.stdin.take();
    }

    fn try_wait(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().ok().flatten()
    }

    fn finish(&mut self, status: Option<ExitStatus>) -> ChildExit {
        self.close_stdin();
        if let Some(handle) = self.stdout_handle.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.stderr_handle.take() {
            let _ = handle.join();
        }
        let stderr_tail = self
            .stderr_lines
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        let category = classify_stderr(&stderr_tail);
        let stdout_bytes = self.stdout_bytes.load(Ordering::Relaxed);
        let success = status.is_some_and(|status| status.success());
        ChildExit {
            success,
            code: status.and_then(|status| status.code()),
            category: Some(category),
            stdout_bytes,
            stderr_tail,
        }
    }
}

fn classify_stderr(lines: &[String]) -> StartupCategory {
    if lines.iter().any(|line| line.contains("already running")) {
        StartupCategory::AlreadyRunning
    } else if lines.iter().any(|line| line.contains("configuration error")) {
        StartupCategory::ConfigRejected
    } else {
        StartupCategory::ExitedEarly
    }
}

/// sidecar 进程监督器。
pub struct SidecarSupervisor {
    binary: PathBuf,
    config: SidecarConfig,
    policy: SupervisorPolicy,
    child: Option<ManagedChild>,
    spawn_count: u32,
}

impl SidecarSupervisor {
    /// 校验配置并构造监督器；强制启用 `--watch-stdin` 并在未指定时绑定当前父 PID。
    pub fn new(
        binary: PathBuf,
        mut config: SidecarConfig,
        policy: SupervisorPolicy,
    ) -> Result<Self, AdapterError> {
        config.watch_stdin = true;
        if config.parent_pid.is_none() {
            config.parent_pid = Some(std::process::id());
        }
        config.validate()?;
        Ok(Self {
            binary,
            config,
            policy,
            child: None,
            spawn_count: 0,
        })
    }

    pub fn policy(&self) -> SupervisorPolicy {
        self.policy
    }

    pub fn config(&self) -> &SidecarConfig {
        &self.config
    }

    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(|child| child.child.id())
    }

    pub fn spawn_count(&self) -> u32 {
        self.spawn_count
    }

    pub fn is_child_running(&mut self) -> bool {
        self.child
            .as_mut()
            .map(|child| child.try_wait().is_none())
            .unwrap_or(false)
    }

    /// 启动 sidecar、等待传输就绪并完成 `initialize 1.0`。
    pub fn start(&mut self) -> Result<RemoteBridge, AdapterError> {
        if self.child.is_some() {
            return Err(AdapterError::AlreadyStarted);
        }
        let child = ManagedChild::spawn(&self.binary, &self.config)?;
        self.child = Some(child);
        self.spawn_count = self.spawn_count.saturating_add(1);

        let poll = Duration::from_millis(self.policy.poll_interval_ms.clamp(5, 500));
        let deadline = Instant::now() + Duration::from_millis(self.policy.startup_timeout_ms.max(1));
        loop {
            if let Some(status) = self.child.as_mut().and_then(ManagedChild::try_wait) {
                let mut child = self.child.take().expect("child checked above");
                let exit = child.finish(Some(status));
                return Err(AdapterError::Startup {
                    category: exit.category.unwrap_or(StartupCategory::ExitedEarly),
                    detail: None,
                });
            }
            if let Ok(bridge) = self.try_connect() {
                let mut bridge = bridge;
                match bridge.initialize() {
                    Ok(_) => {
                        // 确认连接的 sidecar 确实是本次启动的子进程（防止连到其他实例的 socket）。
                        let expected_pid = self.pid();
                        let actual_pid = bridge
                            .call("status/get", Some(json!({})))
                            .value()
                            .and_then(|value| value.get("pid"))
                            .and_then(Value::as_u64)
                            .and_then(|pid| u32::try_from(pid).ok());
                        if expected_pid.is_some() && expected_pid == actual_pid {
                            return Ok(bridge);
                        }
                        drop(bridge);
                        let exit = self.kill_child_now();
                        let category = exit
                            .as_ref()
                            .and_then(|exit| exit.category)
                            .filter(|category| *category != StartupCategory::ExitedEarly)
                            .unwrap_or(StartupCategory::AlreadyRunning);
                        return Err(AdapterError::Startup {
                            category,
                            detail: None,
                        });
                    }
                    Err(error) => {
                        let exit = self.kill_child_now();
                        if let Some(exit) = exit
                            && !exit.success
                        {
                            return Err(AdapterError::Startup {
                                category: exit.category.unwrap_or(StartupCategory::ExitedEarly),
                                detail: None,
                            });
                        }
                        return Err(error);
                    }
                }
            }
            if Instant::now() >= deadline {
                self.kill_child_now();
                return Err(AdapterError::Startup {
                    category: StartupCategory::ConnectTimeout,
                    detail: None,
                });
            }
            thread::sleep(poll);
        }
    }

    fn try_connect(&self) -> Result<RemoteBridge, AdapterError> {
        match self.config.transport {
            TransportKind::Unix => {
                #[cfg(unix)]
                {
                    let socket = self
                        .config
                        .socket_path
                        .as_deref()
                        .ok_or(AdapterError::Io {
                            kind: std::io::ErrorKind::NotFound,
                        })?;
                    RemoteBridge::connect_unix(socket)
                }
                #[cfg(not(unix))]
                {
                    Err(AdapterError::Io {
                        kind: std::io::ErrorKind::Unsupported,
                    })
                }
            }
            TransportKind::Tcp => {
                let token = self
                    .config
                    .token_file
                    .as_deref()
                    .ok_or(AdapterError::Io {
                        kind: std::io::ErrorKind::NotFound,
                    })?;
                RemoteBridge::connect_tcp_with_token_file(token)
            }
        }
    }

    /// 非阻塞检查子进程是否已退出；退出时回收线程并返回退出信息。
    pub fn poll_exit(&mut self) -> Option<ChildExit> {
        let status = self.child.as_mut()?.try_wait()?;
        let mut child = self.child.take()?;
        Some(child.finish(Some(status)))
    }

    /// 请求停止后的等待：关闭 stdin（触发 EOF）、等待退出，超时则强杀。
    pub fn stop_child(&mut self, timeout_ms: u64) -> Option<ChildExit> {
        let mut child = self.child.take()?;
        child.close_stdin();
        let deadline = Instant::now() + Duration::from_millis(timeout_ms.max(1));
        loop {
            if let Some(status) = child.try_wait() {
                return Some(child.finish(Some(status)));
            }
            if Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = child.child.kill();
        let status = child.child.wait().ok();
        Some(child.finish(status))
    }

    /// 仅终止子进程但保留句柄，供下一次 `poll_exit` 观察到退出状态。
    pub fn kill_child_process(&mut self) -> bool {
        let Some(child) = self.child.as_mut() else {
            return false;
        };
        child.close_stdin();
        child.child.kill().is_ok()
    }

    /// 立即强杀子进程并回收（用于监督/测试模拟崩溃与超时兜底）。
    pub fn kill_child_now(&mut self) -> Option<ChildExit> {
        let mut child = self.child.take()?;
        child.close_stdin();
        let _ = child.child.kill();
        let status = child.child.wait().ok();
        Some(child.finish(status))
    }
}

impl Drop for SidecarSupervisor {
    fn drop(&mut self) {
        let _ = self.kill_child_now();
    }
}


