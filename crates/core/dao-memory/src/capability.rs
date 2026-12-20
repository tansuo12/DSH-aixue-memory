// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! Session-bound capabilities for the DAO memory tools (T-I24).
//!
//! 语义对照 `dao-memory/src/capability.ts`：工具名称映射到 `read`/`write`/`trace`
//! 动作；`capabilityMode: enforced` 时由守卫在调用处理器前拒绝未授权 Session；
//! 授权仅为进程内状态，重启即恢复部署默认值；未知工具和无 Session 的宿主调用
//! 直接放行。

use crate::config::CapabilityAction;
use crate::error::{MemoryError, MemoryResult};
use crate::tools::{ToolCapability, tool_capability};

/// 能力动作（复用 T-I16/T-I14 已冻结的 `read`/`write`/`trace` 配置枚举）。
pub type MemoryCapabilityAction = CapabilityAction;

/// 文档顺序的全部能力动作。
pub const MEMORY_CAPABILITY_ACTIONS: [CapabilityAction; 3] = [
    CapabilityAction::Read,
    CapabilityAction::Write,
    CapabilityAction::Trace,
];

/// 一个 Session 的显式能力决定；空动作列表表示完全收回。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryCapabilityGrant {
    pub session_id: String,
    pub actions: Vec<CapabilityAction>,
    pub updated_at: i64,
}

/// 能力守卫拒绝（对照契约基线 §6.4 的 `reason` 与 `info` 结构）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityDeniedInfo {
    pub name: String,
    pub code: String,
    pub reason: String,
}

/// 一次能力守卫拒绝的完整载荷。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityDenial {
    pub reason: String,
    pub info: CapabilityDeniedInfo,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn normalize_actions(actions: &[CapabilityAction]) -> Vec<CapabilityAction> {
    MEMORY_CAPABILITY_ACTIONS
        .iter()
        .copied()
        .filter(|action| actions.contains(action))
        .collect()
}

/// 解析一个工具名需要的动作；非 DAO 记忆工具返回 `None`。
pub fn capability_action_for_tool(tool_name: &str) -> Option<CapabilityAction> {
    match tool_capability(tool_name)? {
        ToolCapability::Read => Some(CapabilityAction::Read),
        ToolCapability::Write => Some(CapabilityAction::Write),
        ToolCapability::Trace => Some(CapabilityAction::Trace),
    }
}

fn action_str(action: CapabilityAction) -> &'static str {
    action.as_str()
}

/// 运行时 Session 能力注册表：显式决定覆盖部署默认动作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryCapabilityRegistry {
    default_actions: Vec<CapabilityAction>,
    decisions: Vec<MemoryCapabilityGrant>,
}

impl MemoryCapabilityRegistry {
    /// 创建空注册表；`default_actions` 是未显式决定 Session 的默认动作。
    pub fn new(default_actions: &[CapabilityAction]) -> Self {
        Self {
            default_actions: normalize_actions(default_actions),
            decisions: Vec::new(),
        }
    }

    pub fn default_actions(&self) -> &[CapabilityAction] {
        &self.default_actions
    }

    /// 允许一个 Session 执行给定动作（替换其先前显式决定；空列表即完全拒绝）。
    pub fn set(
        &mut self,
        session_id: &str,
        actions: &[CapabilityAction],
    ) -> MemoryResult<MemoryCapabilityGrant> {
        if session_id.is_empty() {
            return Err(MemoryError::input_invalid(
                "sessionId must not be empty for a capability decision",
            ));
        }
        let grant = MemoryCapabilityGrant {
            session_id: session_id.to_owned(),
            actions: normalize_actions(actions),
            updated_at: now_ms(),
        };
        if let Some(existing) = self
            .decisions
            .iter_mut()
            .find(|item| item.session_id == session_id)
        {
            *existing = grant.clone();
        } else {
            self.decisions.push(grant.clone());
        }
        Ok(grant)
    }

    /// 收回一个 Session 的全部动作。
    pub fn revoke(&mut self, session_id: &str) -> MemoryResult<MemoryCapabilityGrant> {
        self.set(session_id, &[])
    }

    /// 删除显式决定，使 Session 回落到部署默认动作；返回之前是否存在显式决定。
    pub fn release(&mut self, session_id: &str) -> bool {
        let Some(index) = self
            .decisions
            .iter()
            .position(|item| item.session_id == session_id)
        else {
            return false;
        };
        self.decisions.remove(index);
        true
    }

    /// 按插入顺序列出全部显式决定。
    pub fn list(&self) -> Vec<MemoryCapabilityGrant> {
        self.decisions.clone()
    }

    /// 判断一个 Session 是否持有某个动作。
    pub fn allows(&self, session_id: &str, action: CapabilityAction) -> bool {
        match self
            .decisions
            .iter()
            .find(|item| item.session_id == session_id)
        {
            Some(decision) => decision.actions.contains(&action),
            None => self.default_actions.contains(&action),
        }
    }
}

/// 单调工具守卫：只对 DAO 记忆工具且调用带 Session 时生效。
#[derive(Debug, Clone, Copy)]
pub struct MemoryToolGuard<'a> {
    registry: &'a MemoryCapabilityRegistry,
}

impl<'a> MemoryToolGuard<'a> {
    pub fn new(registry: &'a MemoryCapabilityRegistry) -> Self {
        Self { registry }
    }

    /// 检查一次工具调用；放行返回 `None`，拒绝返回完整的 §6.4 载荷。
    pub fn check(&self, tool_name: &str, session_id: Option<&str>) -> Option<CapabilityDenial> {
        let action = capability_action_for_tool(tool_name)?;
        let session_id = session_id?;
        if self.registry.allows(session_id, action) {
            return None;
        }
        let action_text = action_str(action);
        Some(CapabilityDenial {
            reason: format!(
                "MEMORY_CAPABILITY_DENIED: {action_text} capability is not granted to this Session for {tool_name}"
            ),
            info: CapabilityDeniedInfo {
                name: "MemoryCapabilityDeniedError".to_owned(),
                code: "MEMORY_CAPABILITY_DENIED".to_owned(),
                reason: format!("{action_text} capability is not granted"),
            },
        })
    }
}

/// 创建一个引用注册表的工具守卫。
pub fn create_memory_tool_guard(
    registry: &MemoryCapabilityRegistry,
) -> MemoryToolGuard<'_> {
    MemoryToolGuard::new(registry)
}

/// 把守卫拒绝转换为稳定的 `MEMORY_CAPABILITY_DENIED` 错误（Display 与 `reason` 一致）。
pub fn capability_denied_error(denial: CapabilityDenial) -> MemoryError {
    let detail = denial
        .reason
        .strip_prefix("MEMORY_CAPABILITY_DENIED: ")
        .unwrap_or(&denial.reason)
        .to_owned();
    MemoryError::capability_denied(detail)
}
