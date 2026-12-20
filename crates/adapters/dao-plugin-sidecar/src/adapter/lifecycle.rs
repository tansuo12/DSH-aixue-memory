// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 宿主无关的 Cordis 风格生命周期状态机（T-I19）。
//!
//! 只表达插件应用、启动、召回让出、降级/恢复与停止的状态迁移；
//! 不执行 I/O，`apply` 立即返回，不阻塞宿主启动。

use std::fmt;

/// 适配层生命周期状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleState {
    Created,
    Starting,
    Running,
    Yielding,
    Degraded,
    Stopping,
    Stopped,
    Failed,
}

impl LifecycleState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Yielding => "yielding",
            Self::Degraded => "degraded",
            Self::Stopping => "stopping",
            Self::Stopped => "stopped",
            Self::Failed => "failed",
        }
    }

    pub const fn is_running(self) -> bool {
        matches!(self, Self::Running | Self::Yielding)
    }
}

/// agent/pre-step 召回注入归属。
///
/// 全形态下宿主 `daoSubstrate` 存在且 `scope === "agent"` 时，
/// 宿主 `dao-memory` 让出自己的 pre-step 召回注入，仅保留工具与 pointer。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecallOwner {
    HostMemory,
    SubstrateAgent,
}

impl RecallOwner {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::HostMemory => "host-memory",
            Self::SubstrateAgent => "substrate-agent",
        }
    }
}

/// 让出判定：`substratePresent && substrateScope == Some("agent")`。
pub fn resolve_recall_owner(substrate_present: bool, substrate_scope: Option<&str>) -> RecallOwner {
    if substrate_present && substrate_scope == Some("agent") {
        RecallOwner::SubstrateAgent
    } else {
        RecallOwner::HostMemory
    }
}

/// 降级原因（只使用既有稳定码词汇，不新增稳定错误码）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DegradeReason {
    SidecarUnavailable,
    SidecarRestartExhausted,
    TelemetryDisabled,
    P2Disabled,
}

impl DegradeReason {
    /// 对应既有稳定错误码（T-C01 §6.1 / T-C02 §10 词汇）。
    pub const fn code(self) -> &'static str {
        match self {
            Self::SidecarUnavailable | Self::SidecarRestartExhausted => "MEMORY_PANEL_UNAVAILABLE",
            Self::TelemetryDisabled => "MEMORY_TELEMETRY_DISABLED",
            Self::P2Disabled => "MEMORY_DISABLED",
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SidecarUnavailable => "sidecar_unavailable",
            Self::SidecarRestartExhausted => "sidecar_restart_exhausted",
            Self::TelemetryDisabled => "telemetry_disabled",
            Self::P2Disabled => "p2_disabled",
        }
    }
}

/// 生命周期事件（按发生顺序保留，供宿主观察）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LifecycleEvent {
    Applied,
    Started,
    Yielded { to: RecallOwner },
    Resumed,
    Degraded { reason: DegradeReason },
    Recovered,
    StopRequested,
    Stopped,
    Failed { category: &'static str },
}

/// 生命周期迁移错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifecycleError {
    pub state: LifecycleState,
    pub action: &'static str,
}

impl fmt::Display for LifecycleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "lifecycle action '{}' is not allowed in state '{}'", self.action, self.state.as_str())
    }
}

impl std::error::Error for LifecycleError {}

/// Cordis 风格生命周期状态机。
#[derive(Debug, Clone)]
pub struct CordisLifecycle {
    state: LifecycleState,
    owner: RecallOwner,
    history: Vec<LifecycleEvent>,
}

impl Default for CordisLifecycle {
    fn default() -> Self {
        Self::new()
    }
}

impl CordisLifecycle {
    pub fn new() -> Self {
        Self {
            state: LifecycleState::Created,
            owner: RecallOwner::HostMemory,
            history: Vec::new(),
        }
    }

    pub fn state(&self) -> LifecycleState {
        self.state
    }

    pub fn recall_owner(&self) -> RecallOwner {
        self.owner
    }

    pub fn history(&self) -> &[LifecycleEvent] {
        &self.history
    }

    fn reject(&self, action: &'static str) -> LifecycleError {
        LifecycleError {
            state: self.state,
            action,
        }
    }

    /// 应用插件：`Created`/`Stopped` → `Starting`，立即返回（不等待 sidecar 启动）。
    pub fn apply(&mut self) -> Result<(), LifecycleError> {
        match self.state {
            LifecycleState::Created | LifecycleState::Stopped => {
                self.state = LifecycleState::Starting;
                self.history.push(LifecycleEvent::Applied);
                Ok(())
            }
            _ => Err(self.reject("apply")),
        }
    }

    /// sidecar 已就绪并完成 `initialize`：`Starting` → `Running`/`Yielding`。
    pub fn mark_running(&mut self) -> Result<(), LifecycleError> {
        if self.state != LifecycleState::Starting {
            return Err(self.reject("mark_running"));
        }
        self.history.push(LifecycleEvent::Started);
        if self.owner == RecallOwner::SubstrateAgent {
            self.state = LifecycleState::Yielding;
            self.history.push(LifecycleEvent::Yielded {
                to: RecallOwner::SubstrateAgent,
            });
        } else {
            self.state = LifecycleState::Running;
        }
        Ok(())
    }

    /// 切换召回归属；在 `Running`/`Yielding` 下立即触发让出或恢复事件。
    pub fn set_recall_owner(&mut self, owner: RecallOwner) -> Result<bool, LifecycleError> {
        if self.owner == owner {
            return Ok(false);
        }
        match self.state {
            LifecycleState::Running | LifecycleState::Yielding => {
                self.owner = owner;
                match owner {
                    RecallOwner::SubstrateAgent => {
                        self.state = LifecycleState::Yielding;
                        self.history.push(LifecycleEvent::Yielded { to: owner });
                    }
                    RecallOwner::HostMemory => {
                        self.state = LifecycleState::Running;
                        self.history.push(LifecycleEvent::Resumed);
                    }
                }
                Ok(true)
            }
            LifecycleState::Created
            | LifecycleState::Starting
            | LifecycleState::Degraded
            | LifecycleState::Stopping
            | LifecycleState::Stopped
            | LifecycleState::Failed => {
                self.owner = owner;
                Ok(true)
            }
        }
    }

    /// 降级；`Degraded` 下允许更新原因。
    pub fn degrade(&mut self, reason: DegradeReason) -> Result<(), LifecycleError> {
        match self.state {
            LifecycleState::Starting
            | LifecycleState::Running
            | LifecycleState::Yielding
            | LifecycleState::Degraded => {
                self.state = LifecycleState::Degraded;
                self.history.push(LifecycleEvent::Degraded { reason });
                Ok(())
            }
            _ => Err(self.reject("degrade")),
        }
    }

    /// 从降级恢复：`Degraded` → `Running`/`Yielding`（由当前召回归属决定）。
    pub fn recover(&mut self) -> Result<(), LifecycleError> {
        if self.state != LifecycleState::Degraded {
            return Err(self.reject("recover"));
        }
        self.state = if self.owner == RecallOwner::SubstrateAgent {
            LifecycleState::Yielding
        } else {
            LifecycleState::Running
        };
        self.history.push(LifecycleEvent::Recovered);
        Ok(())
    }

    /// 请求停止：`Created`/`Starting`/`Running`/`Yielding`/`Degraded`/`Failed` → `Stopping`。
    pub fn request_stop(&mut self) -> Result<(), LifecycleError> {
        match self.state {
            LifecycleState::Created
            | LifecycleState::Starting
            | LifecycleState::Running
            | LifecycleState::Yielding
            | LifecycleState::Degraded
            | LifecycleState::Failed => {
                self.state = LifecycleState::Stopping;
                self.history.push(LifecycleEvent::StopRequested);
                Ok(())
            }
            _ => Err(self.reject("request_stop")),
        }
    }

    /// 完成停止：`Stopping` → `Stopped`。
    pub fn mark_stopped(&mut self) -> Result<(), LifecycleError> {
        if self.state != LifecycleState::Stopping {
            return Err(self.reject("mark_stopped"));
        }
        self.state = LifecycleState::Stopped;
        self.history.push(LifecycleEvent::Stopped);
        Ok(())
    }

    /// 不可恢复失败：`Starting`/`Running`/`Yielding`/`Degraded`/`Stopping` → `Failed`。
    pub fn fail(&mut self, category: &'static str) -> Result<(), LifecycleError> {
        match self.state {
            LifecycleState::Starting
            | LifecycleState::Running
            | LifecycleState::Yielding
            | LifecycleState::Degraded
            | LifecycleState::Stopping => {
                self.state = LifecycleState::Failed;
                self.history.push(LifecycleEvent::Failed { category });
                Ok(())
            }
            _ => Err(self.reject("fail")),
        }
    }

    /// 当前是否应执行宿主 pre-step 召回注入：仅宿主拥有召回且处于运行态。
    pub fn injects_pre_step_recall(&self, memory_enabled: bool, auto_recall: bool) -> bool {
        self.owner == RecallOwner::HostMemory
            && matches!(self.state, LifecycleState::Running)
            && memory_enabled
            && auto_recall
    }

    /// 让出后工具与 pointer 仍保留（与召回注入归属无关）。
    pub fn tools_available(&self) -> bool {
        matches!(
            self.state,
            LifecycleState::Starting
                | LifecycleState::Running
                | LifecycleState::Yielding
                | LifecycleState::Degraded
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yield_policy_matches_contract() {
        assert_eq!(resolve_recall_owner(false, Some("agent")), RecallOwner::HostMemory);
        assert_eq!(resolve_recall_owner(true, Some("host")), RecallOwner::HostMemory);
        assert_eq!(resolve_recall_owner(true, None), RecallOwner::HostMemory);
        assert_eq!(resolve_recall_owner(true, Some("agent")), RecallOwner::SubstrateAgent);
    }

    #[test]
    fn invalid_transitions_are_rejected() {
        let mut lifecycle = CordisLifecycle::new();
        assert!(lifecycle.mark_running().is_err());
        assert!(lifecycle.mark_stopped().is_err());
        lifecycle.apply().unwrap();
        assert!(lifecycle.apply().is_err());
        lifecycle.mark_running().unwrap();
        assert!(lifecycle.mark_running().is_err());
        assert!(lifecycle.recover().is_err());
    }
}
