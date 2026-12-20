// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! T-I19 DSH 插件适配薄层（宿主无关 Rust 实现）。
//!
//! 覆盖：Cordis 风格生命周期、sidecar 启动/监督/重启/优雅停止与孤儿回收、
//! 严格配置桥（含 `client-ui-dao-memory` 4 键）、召回让出（全形态 agent 模式）、
//! 降级与恢复、版本化 Remote 桥接、12 工具宿主接线与 P2 后台定时器。
//!
//! 边界：不改既有 Rust 业务语义与对外协议（增量模块）；不实现 T-I20 的 30 个 UI
//! Remote 方法与 React UI；不新增稳定错误码；不引入外部 crate 或异步运行时。

pub mod config_bridge;
pub mod lifecycle;
pub mod remote_bridge;
pub mod supervisor;
pub mod tools;

use std::fmt;
use std::path::PathBuf;

use dao_config::ConfigError;
use dao_config::error::ConfigErrorCode;
use dao_ipc_protocol::PROTOCOL_VERSION;
use dao_memory::config::MemoryCoreConfig;
use dao_memory::error::MemoryError;
use serde_json::{Value, json};

use crate::config::SidecarConfig;
use crate::error::SidecarError;

pub use config_bridge::{
    BridgedConfig, MAX_BACKFILL_FACETS_KEY, MAX_CANDIDATES_KEY, MAX_MEMORIES_KEY, PanelLimits,
    REVIEW_ALERT_THRESHOLD_KEY, UI_PLUGIN_NAME, sidecar_args,
};
pub use lifecycle::{
    CordisLifecycle, DegradeReason, LifecycleError, LifecycleEvent, LifecycleState, RecallOwner,
    resolve_recall_owner,
};
pub use remote_bridge::{
    CODE_INPUT_INVALID, CODE_PANEL_UNAVAILABLE, InitializeInfo, RemoteBridge, RemoteFailure,
    RemoteResponse,
};
pub use supervisor::{ChildExit, SidecarSupervisor, StartupCategory, SupervisorPolicy};
pub use tools::{
    HostToolRegistrar, HostToolSeams, P2BackgroundTimer, ToolHost,
};

/// 适配层错误（不新增稳定错误码；不包含绝对私有路径、凭据或正文）。
#[derive(Debug)]
pub enum AdapterError {
    Config(ConfigError),
    Sidecar(SidecarError),
    Memory(MemoryError),
    Lifecycle(LifecycleError),
    Io {
        kind: std::io::ErrorKind,
    },
    AlreadyRunning,
    AlreadyStarted,
    Startup {
        category: StartupCategory,
        detail: Option<std::io::ErrorKind>,
    },
    ProtocolRejected {
        rpc_code: Option<i64>,
        supported: Vec<String>,
    },
    ProtocolMismatch {
        expected: &'static str,
        actual: String,
    },
    NotRunning,
}

impl AdapterError {
    /// 稳定错误码（全部复用既有 `CONFIG_*` / `MEMORY_*` 词汇）。
    pub fn code(&self) -> &'static str {
        match self {
            Self::Config(error) => error
                .issues
                .first()
                .map(|issue| issue.code.as_str())
                .unwrap_or(ConfigErrorCode::ConfigParseError.as_str()),
            Self::Sidecar(SidecarError::AlreadyRunning) | Self::AlreadyRunning => "MEMORY_CONFLICT",
            Self::Sidecar(_) | Self::Io { .. } | Self::ProtocolRejected { .. } | Self::ProtocolMismatch { .. } => {
                CODE_PANEL_UNAVAILABLE
            }
            Self::Memory(error) => error.code_str(),
            Self::Lifecycle(_) => "MEMORY_CONFLICT",
            Self::AlreadyStarted => "MEMORY_CONFLICT",
            Self::Startup { category, .. } => match category {
                StartupCategory::AlreadyRunning => "MEMORY_CONFLICT",
                StartupCategory::ConfigRejected => CODE_INPUT_INVALID,
                _ => CODE_PANEL_UNAVAILABLE,
            },
            Self::NotRunning => CODE_PANEL_UNAVAILABLE,
        }
    }
}

impl fmt::Display for AdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(error) => write!(f, "configuration error: {error}"),
            Self::Sidecar(error) => write!(f, "sidecar error: {error}"),
            Self::Memory(error) => write!(f, "memory error: {}", error.code_str()),
            Self::Lifecycle(error) => write!(f, "lifecycle error: {error}"),
            Self::Io { kind } => write!(f, "io error: {kind}"),
            Self::AlreadyRunning => f.write_str("sidecar is already running"),
            Self::AlreadyStarted => f.write_str("supervisor already has a child process"),
            Self::Startup { category, detail } => match detail {
                Some(kind) => write!(f, "sidecar startup failed: {} ({kind})", category.as_str()),
                None => write!(f, "sidecar startup failed: {}", category.as_str()),
            },
            Self::ProtocolRejected { rpc_code, supported } => write!(
                f,
                "sidecar rejected initialize (rpc_code={:?}, supported={:?})",
                rpc_code, supported
            ),
            Self::ProtocolMismatch { expected, actual } => write!(
                f,
                "sidecar protocol mismatch: expected {expected}, got {actual}"
            ),
            Self::NotRunning => f.write_str("adapter is not running"),
        }
    }
}

impl std::error::Error for AdapterError {}

impl From<ConfigError> for AdapterError {
    fn from(error: ConfigError) -> Self {
        Self::Config(error)
    }
}

impl From<SidecarError> for AdapterError {
    fn from(error: SidecarError) -> Self {
        Self::Sidecar(error)
    }
}

impl From<MemoryError> for AdapterError {
    fn from(error: MemoryError) -> Self {
        Self::Memory(error)
    }
}

impl From<LifecycleError> for AdapterError {
    fn from(error: LifecycleError) -> Self {
        Self::Lifecycle(error)
    }
}

/// 适配层配置选项。
#[derive(Debug, Clone)]
pub struct AdapterOptions {
    pub sidecar_binary: PathBuf,
    pub sidecar_config: SidecarConfig,
    pub policy: SupervisorPolicy,
    pub panel_limits: PanelLimits,
    pub memory_enabled: bool,
    pub auto_recall: bool,
    pub pointer_enabled: bool,
    pub telemetry_enabled: bool,
    pub p2_enabled: bool,
    pub p2_background_interval_ms: i64,
    pub substrate_present: bool,
    pub substrate_scope: Option<String>,
}

impl AdapterOptions {
    /// 最小默认选项：记忆开启/自动召回/pointer 保留，P2 与遥测默认关闭，宿主召回不yield。
    pub fn new(sidecar_binary: PathBuf, sidecar_config: SidecarConfig) -> Self {
        Self {
            sidecar_binary,
            sidecar_config,
            policy: SupervisorPolicy::default(),
            panel_limits: PanelLimits::default(),
            memory_enabled: true,
            auto_recall: true,
            pointer_enabled: true,
            telemetry_enabled: false,
            p2_enabled: false,
            p2_background_interval_ms: 0,
            substrate_present: false,
            substrate_scope: None,
        }
    }

    /// 从配置桥结果构建选项（4 键上限与 dao-memory 开关取自已解析配置）。
    pub fn from_bridged(
        sidecar_binary: PathBuf,
        sidecar_config: SidecarConfig,
        bridged: &BridgedConfig,
    ) -> Result<Self, AdapterError> {
        let memory = MemoryCoreConfig::from_resolved_document(bridged.document())?;
        let mut options = Self::new(sidecar_binary, sidecar_config);
        options.panel_limits = bridged.panel_limits;
        options.memory_enabled = memory.enabled;
        options.auto_recall = memory.auto_recall;
        options.pointer_enabled = memory.pointer_enabled;
        options.p2_enabled = memory.p2_enabled;
        options.p2_background_interval_ms = memory.p2_background_interval_ms;
        Ok(options)
    }
}

/// 一次轮询（`PluginAdapter::poll`）的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdapterTick {
    pub state: LifecycleState,
    pub restarted: bool,
    pub degraded: Option<DegradeReason>,
    pub p2_maintenance_due: bool,
}

/// DSH 插件适配薄层门面。
pub struct PluginAdapter {
    options: AdapterOptions,
    lifecycle: CordisLifecycle,
    supervisor: SidecarSupervisor,
    remote: Option<RemoteBridge>,
    degrade: Option<DegradeReason>,
    restarts: u32,
    next_restart_at_ms: Option<u64>,
    p2_timer: P2BackgroundTimer,
}

impl PluginAdapter {
    pub fn new(options: AdapterOptions) -> Result<Self, AdapterError> {
        validate_panel_limits(&options.panel_limits)?;
        let supervisor = SidecarSupervisor::new(
            options.sidecar_binary.clone(),
            options.sidecar_config.clone(),
            options.policy,
        )?;
        let mut lifecycle = CordisLifecycle::new();
        let owner = resolve_recall_owner(
            options.substrate_present,
            options.substrate_scope.as_deref(),
        );
        lifecycle.set_recall_owner(owner)?;
        let p2_timer = P2BackgroundTimer::new(
            options.p2_enabled,
            options.p2_background_interval_ms,
        );
        Ok(Self {
            options,
            lifecycle,
            supervisor,
            remote: None,
            degrade: None,
            restarts: 0,
            next_restart_at_ms: None,
            p2_timer,
        })
    }

    pub fn state(&self) -> LifecycleState {
        self.lifecycle.state()
    }

    pub fn lifecycle(&self) -> &CordisLifecycle {
        &self.lifecycle
    }

    pub fn panel_limits(&self) -> PanelLimits {
        self.options.panel_limits
    }

    pub fn recall_owner(&self) -> RecallOwner {
        self.lifecycle.recall_owner()
    }

    pub fn p2_timer(&self) -> &P2BackgroundTimer {
        &self.p2_timer
    }

    pub fn restarts(&self) -> u32 {
        self.restarts
    }

    pub fn degrade_reason(&self) -> Option<DegradeReason> {
        self.degrade
    }

    pub fn sidecar_pid(&self) -> Option<u32> {
        self.supervisor.pid()
    }

    /// Cordis `apply`：仅迁移状态并立即返回，不阻塞宿主启动。
    pub fn apply(&mut self) -> Result<(), AdapterError> {
        self.lifecycle.apply()?;
        Ok(())
    }

    /// 启动 sidecar、等待就绪并 `initialize 1.0`；失败时进入 `Degraded`。
    pub fn start(&mut self) -> Result<(), AdapterError> {
        let state = self.lifecycle.state();
        if matches!(state, LifecycleState::Created | LifecycleState::Stopped) {
            self.lifecycle.apply()?;
        } else if !matches!(state, LifecycleState::Starting) {
            return Err(AdapterError::Lifecycle(LifecycleError {
                state,
                action: "start",
            }));
        }
        match self.supervisor.start() {
            Ok(bridge) => {
                self.remote = Some(bridge);
                self.degrade = None;
                self.next_restart_at_ms = None;
                self.lifecycle.mark_running()?;
                Ok(())
            }
            Err(error) => {
                self.remote = None;
                self.degrade = Some(DegradeReason::SidecarUnavailable);
                let _ = self.lifecycle.degrade(DegradeReason::SidecarUnavailable);
                Err(error)
            }
        }
    }

    /// 让出 agent/pre-step 召回给 substrate agent（仅保留工具与 pointer）。
    pub fn yield_recall(&mut self) -> Result<bool, AdapterError> {
        Ok(self.lifecycle.set_recall_owner(RecallOwner::SubstrateAgent)?)
    }

    /// 恢复宿主 pre-step 召回注入。
    pub fn resume_recall(&mut self) -> Result<bool, AdapterError> {
        Ok(self.lifecycle.set_recall_owner(RecallOwner::HostMemory)?)
    }

    pub fn set_recall_owner(&mut self, owner: RecallOwner) -> Result<bool, AdapterError> {
        Ok(self.lifecycle.set_recall_owner(owner)?)
    }

    pub fn should_inject_pre_step_recall(&self) -> bool {
        self.lifecycle
            .injects_pre_step_recall(self.options.memory_enabled, self.options.auto_recall)
    }

    pub fn tools_available(&self) -> bool {
        self.lifecycle.tools_available()
    }

    pub fn pointer_enabled(&self) -> bool {
        self.options.pointer_enabled
    }

    /// 强制终止当前 sidecar 子进程（模拟崩溃/宿主主动重启），由下一次 `poll` 观察并处理。
    pub fn force_kill_sidecar(&mut self) -> bool {
        self.supervisor.kill_child_process()
    }

    /// 手动降级（例如宿主侧依赖不可用）。
    pub fn degrade(&mut self, reason: DegradeReason) -> Result<(), AdapterError> {
        self.lifecycle.degrade(reason)?;
        self.degrade = Some(reason);
        Ok(())
    }

    /// 从降级恢复（要求 sidecar 桥仍可用）。
    pub fn recover(&mut self) -> Result<(), AdapterError> {
        if self.remote.is_none() {
            return Err(AdapterError::NotRunning);
        }
        self.lifecycle.recover()?;
        self.degrade = None;
        Ok(())
    }

    /// 监督轮询：检测退出、按退避重启或降级、推进 P2 后台定时器。
    pub fn poll(&mut self, now_ms: u64) -> AdapterTick {
        let mut tick = AdapterTick {
            state: self.lifecycle.state(),
            restarted: false,
            degraded: None,
            p2_maintenance_due: false,
        };
        if matches!(
            self.lifecycle.state(),
            LifecycleState::Stopping | LifecycleState::Stopped | LifecycleState::Failed
        ) {
            return tick;
        }
        // 先处理上一轮已排期的重启（避免同一轮检测到崩溃后立即重启，保持可观察的降级态）。
        if let Some(due) = self.next_restart_at_ms
            && now_ms >= due
            && self.lifecycle.state() == LifecycleState::Degraded
            && self.restarts < self.supervisor.policy().max_restarts
        {
            self.next_restart_at_ms = None;
            match self.supervisor.start() {
                Ok(bridge) => {
                    self.remote = Some(bridge);
                    self.restarts = self.restarts.saturating_add(1);
                    self.degrade = None;
                    let _ = self.lifecycle.recover();
                    tick.restarted = true;
                }
                Err(_) => {
                    self.restarts = self.restarts.saturating_add(1);
                    let policy = self.supervisor.policy();
                    if self.restarts >= policy.max_restarts {
                        self.degrade = Some(DegradeReason::SidecarRestartExhausted);
                        let _ = self.lifecycle.degrade(DegradeReason::SidecarRestartExhausted);
                        tick.degraded = Some(DegradeReason::SidecarRestartExhausted);
                    } else {
                        self.next_restart_at_ms =
                            Some(now_ms.saturating_add(policy.restart_backoff_ms));
                    }
                }
            }
        }
        if let Some(_exit) = self.supervisor.poll_exit() {
            self.remote = None;
            let policy = self.supervisor.policy();
            if self.restarts < policy.max_restarts {
                self.next_restart_at_ms = Some(now_ms.saturating_add(policy.restart_backoff_ms));
                self.degrade = Some(DegradeReason::SidecarUnavailable);
                let _ = self.lifecycle.degrade(DegradeReason::SidecarUnavailable);
                tick.degraded = Some(DegradeReason::SidecarUnavailable);
            } else {
                self.next_restart_at_ms = None;
                self.degrade = Some(DegradeReason::SidecarRestartExhausted);
                let _ = self.lifecycle.degrade(DegradeReason::SidecarRestartExhausted);
                tick.degraded = Some(DegradeReason::SidecarRestartExhausted);
            }
        }
        if matches!(
            self.lifecycle.state(),
            LifecycleState::Running | LifecycleState::Yielding
        ) && self.degrade.is_none()
        {
            tick.p2_maintenance_due = self.p2_timer.poll(now_ms);
        }
        tick.state = self.lifecycle.state();
        tick
    }

    /// Remote 桥调用：未运行/降级时返回 `MEMORY_PANEL_UNAVAILABLE`，传输失败触发降级。
    pub fn remote_call(&mut self, method: &str, params: Option<Value>) -> RemoteResponse {
        let state = self.lifecycle.state();
        if !matches!(state, LifecycleState::Running | LifecycleState::Yielding) {
            return RemoteResponse::Err(RemoteFailure {
                code: CODE_PANEL_UNAVAILABLE.to_owned(),
                rpc_code: None,
                message: "adapter is not running".to_owned(),
            });
        }
        let Some(bridge) = self.remote.as_mut() else {
            return RemoteResponse::Err(RemoteFailure {
                code: CODE_PANEL_UNAVAILABLE.to_owned(),
                rpc_code: None,
                message: "sidecar bridge is unavailable".to_owned(),
            });
        };
        let response = bridge.call(method, params);
        if let RemoteResponse::Err(failure) = &response
            && failure.rpc_code.is_none()
            && failure.code == CODE_PANEL_UNAVAILABLE
            && failure.message == "sidecar transport unavailable"
        {
            self.remote = None;
            let _ = self.supervisor.kill_child_now();
            if self.restarts < self.supervisor.policy().max_restarts {
                self.degrade = Some(DegradeReason::SidecarUnavailable);
                let _ = self.lifecycle.degrade(DegradeReason::SidecarUnavailable);
                self.next_restart_at_ms = Some(0);
            } else {
                self.degrade = Some(DegradeReason::SidecarRestartExhausted);
                let _ = self
                    .lifecycle
                    .degrade(DegradeReason::SidecarRestartExhausted);
                self.next_restart_at_ms = None;
            }
        }
        response
    }

    /// 优雅停止：请求 `shutdown`、关闭 stdin、等待退出（超时强杀）并进入 `Stopped`。
    pub fn stop(&mut self) -> Result<(), AdapterError> {
        if self.lifecycle.state() == LifecycleState::Stopped {
            return Ok(());
        }
        if self.lifecycle.state() != LifecycleState::Stopping {
            self.lifecycle.request_stop()?;
        }
        if let Some(mut bridge) = self.remote.take() {
            let _ = bridge.shutdown();
        }
        let timeout = self.supervisor.policy().shutdown_timeout_ms;
        let _ = self.supervisor.stop_child(timeout);
        self.p2_timer.disable();
        self.next_restart_at_ms = None;
        if self.lifecycle.state() == LifecycleState::Stopping {
            self.lifecycle.mark_stopped()?;
        }
        Ok(())
    }

    /// 安全状态摘要（不含路径、凭据、正文）。
    pub fn status(&self) -> Value {
        let telemetry = if self.options.telemetry_enabled {
            json!({ "enabled": true })
        } else {
            json!({
                "enabled": false,
                "code": DegradeReason::TelemetryDisabled.code(),
            })
        };
        json!({
            "ok": true,
            "state": self.lifecycle.state().as_str(),
            "protocolVersion": PROTOCOL_VERSION,
            "panelLimits": self.options.panel_limits.to_json(),
            "recallOwner": self.lifecycle.recall_owner().as_str(),
            "preStepRecallInjected": self.should_inject_pre_step_recall(),
            "toolsAvailable": self.tools_available(),
            "pointerEnabled": self.options.pointer_enabled,
            "degraded": self.degrade.map(|reason| json!({
                "reason": reason.as_str(),
                "code": reason.code(),
            })),
            "restarts": self.restarts,
            "p2": {
                "enabled": self.options.p2_enabled,
                "timerEnabled": self.p2_timer.enabled(),
                "intervalMs": self.p2_timer.interval_ms(),
                "code": if self.options.p2_enabled { Value::Null } else { json!(DegradeReason::P2Disabled.code()) },
            },
            "telemetry": telemetry,
        })
    }
}

fn validate_panel_limits(limits: &PanelLimits) -> Result<(), ConfigError> {
    let entries = [
        (MAX_CANDIDATES_KEY, limits.max_candidates),
        (MAX_MEMORIES_KEY, limits.max_memories),
        (MAX_BACKFILL_FACETS_KEY, limits.max_backfill_facets),
        (REVIEW_ALERT_THRESHOLD_KEY, limits.review_alert_threshold),
    ];
    for (key, value) in entries {
        if value == 0 {
            return Err(ConfigError::single(
                ConfigErrorCode::ConfigFieldRange,
                format!("plugins.{UI_PLUGIN_NAME}.{key}"),
                "must be a positive integer",
            ));
        }
    }
    Ok(())
}

