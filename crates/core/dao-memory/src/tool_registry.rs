// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 12 个模型工具的注册、门控与调用入口（核心 7 + P2 展开 5）。
//!
//! 契约对照 `contract-baseline.md` §3.1/§6.4/§8.3 与 `dao-memory/src/index.ts`：
//! - 全部 12 个工具都有稳定注册项（名称、描述、参数 schema、能力映射）；
//! - 核心 7 个受 `toolsEnabled` 与配置 `scope` 约束；P2 5 个还受
//!   `p2Enabled` 与 `p2ExpansionTools` 门控，默认不暴露；
//! - `p2Enabled=false` 时不创建 P2 运行时、不触碰 `p2StatePath`，P2 工具调用
//!   返回既有 `MEMORY_DISABLED`；
//! - `capabilityMode: enforced` 时在参数校验与处理器之前执行能力守卫；
//! - 参数在处理器前经 `ToolSpec::validate_arguments` 校验（拒绝未声明参数含
//!   `scope`、缺失必填与类型错误）。

use std::sync::Arc;

use serde_json::Value;

use crate::capability::{
    CapabilityDenial, MemoryCapabilityRegistry, MemoryToolGuard, capability_denied_error,
};
use crate::config::MemoryCoreConfig;
use crate::error::{MemoryError, MemoryResult};
use crate::object_vector::ObjectVectorStore;
use crate::p2_runtime::P2MemoryStore;
use crate::p2_surface::P2Gate;
use crate::tool_handlers::{
    ColdIndexSearch, ColdSearch, EvidenceSource, MemoryToolHandlers, ToolHandlerConfig, ToolStore,
    ToolVectorIndex,
};
use crate::tools::{
    ToolCapability, ToolSession, ToolSpec, all_twelve_tool_specs, render_text_output,
    tool_capability,
};
use crate::trace::ToolTraceSource;
use crate::wake_semantic::SemanticEmbedder;

/// 核心工具数量。
pub const CORE_TOOL_COUNT: usize = 7;
/// P2 展开工具数量。
pub const P2_TOOL_COUNT: usize = 5;
/// 模型可见工具总数（T-C01 §3.1）。
pub const TOTAL_TOOL_COUNT: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResult {
    pub text: String,
}

impl ToolResult {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// 固定文本输出形态：`[{ "type": "text", "text": ... }]`。
    pub fn render(&self) -> Value {
        render_text_output(&self.text)
    }
}

/// 一条工具注册项（含门控后的暴露状态）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredTool {
    pub spec: ToolSpec,
    pub capability: ToolCapability,
    pub p2_expansion: bool,
    pub exposed: bool,
}

/// 注册表可选接缝集合。
#[derive(Default)]
pub struct ToolDependencies {
    pub cold: Option<Box<dyn ColdSearch>>,
    pub evidence: Option<Box<dyn EvidenceSource>>,
    pub cold_index: Option<Box<dyn ColdIndexSearch>>,
    pub semantic: Option<Box<dyn SemanticEmbedder>>,
    pub vector_index: Option<Box<dyn ToolVectorIndex>>,
    pub trace_source: Option<Box<dyn ToolTraceSource>>,
    pub p2_memory_store: Option<Arc<dyn P2MemoryStore>>,
    pub p2_vector_store: Option<Arc<dyn ObjectVectorStore>>,
    pub on_expansion: Option<Box<dyn FnMut(&str)>>,
    pub capability_registry: Option<MemoryCapabilityRegistry>,
}

impl ToolDependencies {
    pub fn with_cold(mut self, cold: Box<dyn ColdSearch>) -> Self {
        self.cold = Some(cold);
        self
    }

    pub fn with_evidence(mut self, evidence: Box<dyn EvidenceSource>) -> Self {
        self.evidence = Some(evidence);
        self
    }

    pub fn with_cold_index(mut self, cold_index: Box<dyn ColdIndexSearch>) -> Self {
        self.cold_index = Some(cold_index);
        self
    }

    pub fn with_semantic(mut self, semantic: Box<dyn SemanticEmbedder>) -> Self {
        self.semantic = Some(semantic);
        self
    }

    pub fn with_vector_index(mut self, vector_index: Box<dyn ToolVectorIndex>) -> Self {
        self.vector_index = Some(vector_index);
        self
    }

    pub fn with_trace_source(mut self, trace_source: Box<dyn ToolTraceSource>) -> Self {
        self.trace_source = Some(trace_source);
        self
    }

    pub fn with_p2_stores(
        mut self,
        memory_store: Option<Arc<dyn P2MemoryStore>>,
        vector_store: Option<Arc<dyn ObjectVectorStore>>,
    ) -> Self {
        self.p2_memory_store = memory_store;
        self.p2_vector_store = vector_store;
        self
    }

    pub fn with_on_expansion<F>(mut self, callback: F) -> Self
    where
        F: FnMut(&str) + 'static,
    {
        self.on_expansion = Some(Box::new(callback));
        self
    }

    pub fn with_capability_registry(mut self, registry: MemoryCapabilityRegistry) -> Self {
        self.capability_registry = Some(registry);
        self
    }
}

fn is_p2_tool_name(name: &str) -> bool {
    crate::p2_terminal::P2_EXPANSION_TOOLS
        .iter()
        .any(|spec| spec.name == name)
}

/// 12 个模型工具的注册表与调用入口。
pub struct MemoryToolRegistry {
    specs: Vec<ToolSpec>,
    handlers: Option<MemoryToolHandlers>,
    capability_registry: MemoryCapabilityRegistry,
    tools_enabled: bool,
    has_scope: bool,
    p2_enabled: bool,
    p2_expansion_tools: bool,
    capability_enforced: bool,
}

impl std::fmt::Debug for MemoryToolRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemoryToolRegistry")
            .field("tools_enabled", &self.tools_enabled)
            .field("p2_enabled", &self.p2_enabled)
            .field("p2_expansion_tools", &self.p2_expansion_tools)
            .field("capability_enforced", &self.capability_enforced)
            .field("registered_tools", &self.specs.len())
            .field("exposed_tools", &self.exposed_tool_count())
            .finish()
    }
}

impl MemoryToolRegistry {
    /// 按记忆核心配置与依赖构建注册表。
    ///
    /// `toolsEnabled=false` 时不构造处理器与 P2 运行时；`toolsEnabled=true` 但缺
    /// `scope` 时拒绝；`p2Enabled=false` 时不创建 `P2Gate`，保证不触碰状态文件。
    pub fn from_config(
        config: &MemoryCoreConfig,
        store: Box<dyn ToolStore>,
        dependencies: ToolDependencies,
    ) -> MemoryResult<Self> {
        let ToolDependencies {
            cold,
            evidence,
            cold_index,
            semantic,
            vector_index,
            trace_source,
            p2_memory_store,
            p2_vector_store,
            on_expansion,
            capability_registry,
        } = dependencies;
        if config.tools_enabled && config.scope.is_none() {
            return Err(MemoryError::input_invalid(
                "dao-memory config requires scope when toolsEnabled is true",
            ));
        }
        let handlers = if config.tools_enabled {
            let scope = config.scope.clone().expect("scope checked above");
            let handler_config = ToolHandlerConfig::from_memory_config(config)?;
            let mut built = MemoryToolHandlers::new(store, handler_config);
            if let Some(cold) = cold {
                built = built.with_cold(cold);
            }
            if let Some(evidence) = evidence {
                built = built.with_evidence(evidence);
            }
            if let Some(cold_index) = cold_index {
                built = built.with_cold_index(cold_index);
            }
            if let Some(semantic) = semantic {
                built = built.with_semantic(semantic);
            }
            if let Some(vector_index) = vector_index {
                built = built.with_vector_index(vector_index);
            }
            if let Some(trace_source) = trace_source {
                built = built.with_trace_source(trace_source);
            }
            if let Some(on_expansion) = on_expansion {
                built = built.with_on_expansion(on_expansion);
            }
            if config.p2_enabled {
                let gate = P2Gate::from_config(
                    config,
                    p2_memory_store,
                    p2_vector_store,
                    Some(scope),
                    None,
                )?;
                built = built.with_p2_gate(gate);
            }
            Some(built)
        } else {
            None
        };
        let capability_registry = capability_registry
            .unwrap_or_else(|| MemoryCapabilityRegistry::new(&config.capability_default_actions));
        Ok(Self {
            specs: all_twelve_tool_specs(),
            handlers,
            capability_registry,
            tools_enabled: config.tools_enabled,
            has_scope: config.scope.is_some(),
            p2_enabled: config.p2_enabled,
            p2_expansion_tools: config.p2_expansion_tools,
            capability_enforced: config.capability_mode_enforced,
        })
    }

    /// 全部 12 个工具规格（无论当前是否暴露）。
    pub fn all_specs(&self) -> &[ToolSpec] {
        &self.specs
    }

    /// 按名称取一份工具规格（用于共享 schema）。
    pub fn tool_spec(&self, name: &str) -> Option<&ToolSpec> {
        self.specs.iter().find(|spec| spec.name == name)
    }

    pub fn tool_schema(&self, name: &str) -> Option<Value> {
        self.tool_spec(name).map(ToolSpec::to_json)
    }

    pub fn registered_tool_count(&self) -> usize {
        self.specs.len()
    }

    fn core_exposed(&self) -> bool {
        self.tools_enabled && self.has_scope
    }

    fn p2_expansion_exposed(&self) -> bool {
        self.core_exposed()
            && self.p2_enabled
            && self.p2_expansion_tools
            && self
                .handlers
                .as_ref()
                .and_then(MemoryToolHandlers::p2_gate)
                .is_some_and(P2Gate::expansion_tools_enabled)
    }

    fn exposed_for(&self, name: &str) -> bool {
        if is_p2_tool_name(name) {
            self.p2_expansion_exposed()
        } else {
            self.core_exposed()
        }
    }

    /// 全部 12 条注册项及其当前暴露状态。
    pub fn registered_tools(&self) -> Vec<RegisteredTool> {
        self.specs
            .iter()
            .filter_map(|spec| {
                let capability = tool_capability(spec.name)?;
                Some(RegisteredTool {
                    spec: spec.clone(),
                    capability,
                    p2_expansion: is_p2_tool_name(spec.name),
                    exposed: self.exposed_for(spec.name),
                })
            })
            .collect()
    }

    /// 当前暴露给模型的工具（核心受 toolsEnabled/scope，P2 受三重门控）。
    pub fn exposed_tools(&self) -> Vec<RegisteredTool> {
        self.registered_tools()
            .into_iter()
            .filter(|tool| tool.exposed)
            .collect()
    }

    /// 当前暴露工具的规格副本。
    pub fn exposed_tool_specs(&self) -> Vec<ToolSpec> {
        self.exposed_tools()
            .into_iter()
            .map(|tool| tool.spec)
            .collect()
    }

    /// 当前暴露工具的 JSON Schema 列表（与 MCP 共享同源规格）。
    pub fn exposed_tool_schemas(&self) -> Vec<Value> {
        self.exposed_tools()
            .into_iter()
            .map(|tool| tool.spec.to_json())
            .collect()
    }

    pub fn exposed_tool_count(&self) -> usize {
        self.exposed_tools().len()
    }

    pub fn is_tools_enabled(&self) -> bool {
        self.tools_enabled
    }

    pub fn is_p2_enabled(&self) -> bool {
        self.p2_enabled
    }

    pub fn is_capability_enforced(&self) -> bool {
        self.capability_enforced
    }

    pub fn capability_registry(&self) -> &MemoryCapabilityRegistry {
        &self.capability_registry
    }

    pub fn capability_registry_mut(&mut self) -> &mut MemoryCapabilityRegistry {
        &mut self.capability_registry
    }

    pub fn handlers(&self) -> Option<&MemoryToolHandlers> {
        self.handlers.as_ref()
    }

    pub fn handlers_mut(&mut self) -> Option<&mut MemoryToolHandlers> {
        self.handlers.as_mut()
    }

    /// 直接检查能力守卫（`capabilityMode: enforced` 外恒为 `None`）。
    pub fn capability_denial(&self, tool_name: &str, session_id: Option<&str>) -> Option<CapabilityDenial> {
        if !self.capability_enforced {
            return None;
        }
        MemoryToolGuard::new(&self.capability_registry).check(tool_name, session_id)
    }

    /// 调用一个工具：门控 → 能力守卫 → 参数 schema 校验 → 处理器 → 文本结果。
    pub fn invoke(
        &mut self,
        tool_name: &str,
        args: &Value,
        session: &ToolSession,
    ) -> MemoryResult<ToolResult> {
        let Some(spec) = self.specs.iter().find(|spec| spec.name == tool_name) else {
            return Err(MemoryError::input_invalid(format!(
                "unknown memory tool: {tool_name}"
            )));
        };
        let p2_tool = is_p2_tool_name(tool_name);
        if !self.tools_enabled || !self.has_scope {
            return Err(MemoryError::disabled("memory tools are disabled"));
        }
        if p2_tool {
            if !self.p2_enabled {
                return Err(MemoryError::disabled("P2 is disabled"));
            }
            if !self.p2_expansion_tools {
                return Err(MemoryError::disabled("P2 expansion tools are disabled"));
            }
            let gate_ready = self
                .handlers
                .as_ref()
                .and_then(MemoryToolHandlers::p2_gate)
                .is_some_and(|gate| gate.is_enabled() && gate.expansion_tools_enabled());
            if !gate_ready {
                return Err(MemoryError::disabled("P2 is disabled"));
            }
        }
        if let Some(denial) =
            self.capability_denial(tool_name, session.session_id.as_deref())
        {
            return Err(capability_denied_error(denial));
        }
        spec.validate_arguments(args)?;
        let handlers = self
            .handlers
            .as_mut()
            .ok_or_else(|| MemoryError::disabled("memory tools are disabled"))?;
        let text = match tool_name {
            "dao_memory_search" => handlers.search(args, session)?,
            "dao_memory_get" => handlers.get(args, session)?,
            "dao_memory_object" => handlers.object(args, session)?,
            "dao_memory_facets" => handlers.facets(args, session)?,
            "dao_memory_remember" => handlers.remember(args, session)?,
            "dao_memory_forget" => handlers.forget(args, session)?,
            "dao_memory_trace" => handlers.trace(args, session)?,
            "expand_summary"
            | "expand_evidence"
            | "expand_evidence_segment"
            | "expand_trajectory"
            | "expand_related" => handlers.expand(tool_name, args)?,
            _ => {
                return Err(MemoryError::input_invalid(format!(
                    "unknown memory tool: {tool_name}"
                )));
            }
        };
        Ok(ToolResult::new(text))
    }

    /// 调用工具并直接返回 `[{ type: "text", text }]` 渲染结果。
    pub fn invoke_rendered(
        &mut self,
        tool_name: &str,
        args: &Value,
        session: &ToolSession,
    ) -> MemoryResult<Value> {
        self.invoke(tool_name, args, session).map(|result| result.render())
    }
}
