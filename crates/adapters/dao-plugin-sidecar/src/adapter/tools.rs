// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 12 工具宿主接线（T-I19）：门控矩阵、宿主注册、能力守卫与 P2 后台定时器。
//!
//! 复用 T-I24 `MemoryToolRegistry` 与既有接缝（`sessionQuery` 冷搜索/证据/trace），
//! 不改工具契约、不新增工具名或参数、不新增稳定错误码。

use dao_memory::config::MemoryCoreConfig;
use dao_memory::error::MemoryResult;
use dao_memory::tool_handlers::{
    ColdIndexSearch, ColdSearch, EvidenceSource, ToolStore, ToolVectorIndex,
};
use dao_memory::tool_registry::{
    MemoryToolRegistry, RegisteredTool, ToolDependencies, ToolResult,
};
use dao_memory::tools::ToolSession;
use dao_memory::trace::ToolTraceSource;
use dao_memory::wake_semantic::SemanticEmbedder;
use serde_json::Value;

/// 宿主可注入的工具接缝（`sessionQuery`/证据/冷索引/语义/向量/trace）。
#[derive(Default)]
pub struct HostToolSeams {
    pub cold: Option<Box<dyn ColdSearch>>,
    pub evidence: Option<Box<dyn EvidenceSource>>,
    pub cold_index: Option<Box<dyn ColdIndexSearch>>,
    pub semantic: Option<Box<dyn SemanticEmbedder>>,
    pub vector_index: Option<Box<dyn ToolVectorIndex>>,
    pub trace_source: Option<Box<dyn ToolTraceSource>>,
}

impl HostToolSeams {
    pub fn into_dependencies(self) -> ToolDependencies {
        let mut dependencies = ToolDependencies::default();
        if let Some(cold) = self.cold {
            dependencies = dependencies.with_cold(cold);
        }
        if let Some(evidence) = self.evidence {
            dependencies = dependencies.with_evidence(evidence);
        }
        if let Some(cold_index) = self.cold_index {
            dependencies = dependencies.with_cold_index(cold_index);
        }
        if let Some(semantic) = self.semantic {
            dependencies = dependencies.with_semantic(semantic);
        }
        if let Some(vector_index) = self.vector_index {
            dependencies = dependencies.with_vector_index(vector_index);
        }
        if let Some(trace_source) = self.trace_source {
            dependencies = dependencies.with_trace_source(trace_source);
        }
        dependencies
    }
}

/// 宿主工具注册面（对应 Cordis `ctx.tools.register` 的最小抽象）。
pub trait HostToolRegistrar {
    /// 注册一条暴露工具；返回是否注册成功。
    fn register_tool(&mut self, tool: &RegisteredTool, schema: Value) -> bool;
}

/// P2 后台维护定时器（仅调度，不直接访问核心运行时）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct P2BackgroundTimer {
    enabled: bool,
    interval_ms: u64,
    next_due_ms: Option<u64>,
}

impl P2BackgroundTimer {
    /// `p2_enabled=false` 或间隔 <=0 时禁用，禁用态不产生任何到期信号。
    pub fn new(p2_enabled: bool, interval_ms: i64) -> Self {
        let enabled = p2_enabled && interval_ms > 0;
        Self {
            enabled,
            interval_ms: if enabled { interval_ms as u64 } else { 0 },
            next_due_ms: None,
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn interval_ms(&self) -> Option<u64> {
        self.enabled.then_some(self.interval_ms)
    }

    pub fn next_due_ms(&self) -> Option<u64> {
        self.next_due_ms
    }

    /// 推进时钟；到期返回 `true` 并推进到下一周期。首次调用只建立基线。
    pub fn poll(&mut self, now_ms: u64) -> bool {
        if !self.enabled {
            return false;
        }
        match self.next_due_ms {
            None => {
                self.next_due_ms = Some(now_ms.saturating_add(self.interval_ms));
                false
            }
            Some(due) if now_ms >= due => {
                let mut next = due.saturating_add(self.interval_ms);
                if next <= now_ms {
                    next = now_ms.saturating_add(self.interval_ms);
                }
                self.next_due_ms = Some(next);
                true
            }
            Some(_) => false,
        }
    }

    /// 暂停/禁用定时器（降级或停止时调用）。
    pub fn disable(&mut self) {
        self.enabled = false;
        self.next_due_ms = None;
    }
}

/// 12 工具宿主适配：注册表 + 能力守卫 + P2 后台定时器。
pub struct ToolHost {
    registry: MemoryToolRegistry,
    p2_timer: P2BackgroundTimer,
}

impl ToolHost {
    /// 按记忆配置与宿主接缝构建注册表；门控与 P2 禁用零副作用由 T-I24 保证。
    pub fn from_config(
        config: &MemoryCoreConfig,
        store: Box<dyn ToolStore>,
        seams: HostToolSeams,
    ) -> MemoryResult<Self> {
        let registry = MemoryToolRegistry::from_config(config, store, seams.into_dependencies())?;
        let p2_timer = P2BackgroundTimer::new(config.p2_enabled, config.p2_background_interval_ms);
        Ok(Self { registry, p2_timer })
    }

    pub fn exposed(&self) -> Vec<RegisteredTool> {
        self.registry.exposed_tools()
    }

    pub fn exposed_names(&self) -> Vec<String> {
        self.registry
            .exposed_tools()
            .into_iter()
            .map(|tool| tool.spec.name.to_owned())
            .collect()
    }

    /// 把当前暴露工具注册到宿主；返回成功注册数量。
    pub fn register_into<R: HostToolRegistrar>(&self, registrar: &mut R) -> usize {
        let mut registered = 0;
        for tool in self.registry.exposed_tools() {
            let schema = self
                .registry
                .tool_schema(tool.spec.name)
                .unwrap_or(Value::Null);
            if registrar.register_tool(&tool, schema) {
                registered += 1;
            }
        }
        registered
    }

    pub fn invoke(
        &mut self,
        tool_name: &str,
        args: &Value,
        session: &ToolSession,
    ) -> MemoryResult<ToolResult> {
        self.registry.invoke(tool_name, args, session)
    }

    pub fn invoke_rendered(
        &mut self,
        tool_name: &str,
        args: &Value,
        session: &ToolSession,
    ) -> MemoryResult<Value> {
        self.registry.invoke_rendered(tool_name, args, session)
    }

    pub fn registry(&self) -> &MemoryToolRegistry {
        &self.registry
    }

    pub fn registry_mut(&mut self) -> &mut MemoryToolRegistry {
        &mut self.registry
    }

    pub fn p2_timer(&self) -> &P2BackgroundTimer {
        &self.p2_timer
    }

    pub fn p2_timer_mut(&mut self) -> &mut P2BackgroundTimer {
        &mut self.p2_timer
    }

    /// 到期时调用宿主注入的维护执行器；禁用态不调用。
    pub fn poll_p2_maintenance(&mut self, now_ms: u64, runner: &mut dyn FnMut() -> bool) -> bool {
        if self.p2_timer.poll(now_ms) {
            runner();
            true
        } else {
            false
        }
    }
}
