// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! P2 可选启用门控与管理面：`p2Enabled=false` 时 P2 工具、后台任务与管理面
//! 一律返回既有的 `MEMORY_DISABLED`；启用后暴露树/2C/认知/注意力/梦/反馈/维护。
//!
//! 语义对照 `dao-memory/src/index.ts` 的 P2 接线与 `admin.ts` 的 P2 管理方法。

use std::sync::Arc;

use dao_core::cold::utf16_len;
use dao_core::ledger::Scope;

use crate::config::MemoryCoreConfig;
use crate::error::{MemoryError, MemoryResult};
use crate::object_vector::ObjectVectorStore;
use crate::p2_runtime::{
    FileP2StateStore, P2MemoryStore, P2Runtime, P2RuntimeOptions, P2Status,
    RuntimeDreamInput, create_p2_runtime,
};
use crate::p2_terminal::{
    DreamDecision, DreamProposal, ExperienceFeedback, ExperienceFeedbackKind,
    P2RunOutcome, P2_EXPANSION_TOOLS, FiveFactorWeights,
};
use crate::p2_tools::expand_p2_node;
use crate::types::{AwakenedItem, WakeTrigger};

/// P2 门控与管理面。
pub struct P2Gate {
    runtime: Option<P2Runtime>,
    expansion_tools_enabled: bool,
    attention_enabled: bool,
    background_interval_ms: i64,
}

impl P2Gate {
    /// 按配置构建门控：`p2Enabled=false` 时不创建运行时、不触碰状态文件。
    pub fn from_config(
        config: &MemoryCoreConfig,
        store: Option<Arc<dyn P2MemoryStore>>,
        vector_store: Option<Arc<dyn ObjectVectorStore>>,
        scope: Option<Scope>,
        usage_count: Option<Arc<dyn Fn(&str, &str) -> f64>>,
    ) -> MemoryResult<Self> {
        if !config.p2_enabled {
            return Ok(Self {
                runtime: None,
                expansion_tools_enabled: config.p2_expansion_tools,
                attention_enabled: config.p2_attention,
                background_interval_ms: config.p2_background_interval_ms,
            });
        }
        let has_source = store.is_some() && scope.is_some();
        let state_store = if config.p2_state_path.is_empty() {
            None
        } else {
            Some(Arc::new(FileP2StateStore::new(
                config.p2_state_path.clone(),
            )) as Arc<dyn crate::p2_runtime::P2StateStore>)
        };
        let options = P2RuntimeOptions {
            store,
            vector_store,
            scope,
            max_memories: config.p2_max_memories,
            half_life_ms: config.half_life_ms,
            weights: FiveFactorWeights {
                semantic: config.p2_semantic_weight,
                cooccurrence: config.p2_cooccurrence_weight,
                recency: config.p2_recency_weight,
                source_trust: config.p2_source_trust_weight,
                task_relevance: config.p2_task_relevance_weight,
            },
            ppr_damping: config.p2_ppr_damping,
            ppr_reverse_weight: config.p2_ppr_reverse_weight,
            dream_enabled: config.p2_dream_enabled,
            usage_count,
            state_store,
        };
        let mut runtime = create_p2_runtime(options)?;
        if has_source {
            // 与参照 index.ts 一致：启用后立即尝试一次初始刷新；失败只降级不阻断启用。
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_millis() as i64)
                .unwrap_or(0);
            let _ = runtime.refresh(now);
        }
        Ok(Self {
            runtime: Some(runtime),
            expansion_tools_enabled: config.p2_expansion_tools,
            attention_enabled: config.p2_attention,
            background_interval_ms: config.p2_background_interval_ms,
        })
    }

    pub fn is_enabled(&self) -> bool {
        self.runtime.is_some()
    }

    pub fn expansion_tools_enabled(&self) -> bool {
        self.runtime.is_some() && self.expansion_tools_enabled
    }

    pub fn attention_enabled(&self) -> bool {
        self.runtime.is_some() && self.attention_enabled
    }

    /// 是否应启动后台 P2 定时器（启用且间隔 > 0）。
    pub fn background_timer_enabled(&self) -> bool {
        self.runtime.is_some() && self.background_interval_ms > 0
    }

    pub fn background_interval_ms(&self) -> i64 {
        self.background_interval_ms
    }

    pub fn runtime(&self) -> Option<&P2Runtime> {
        self.runtime.as_ref()
    }

    pub fn runtime_mut(&mut self) -> Option<&mut P2Runtime> {
        self.runtime.as_mut()
    }

    fn require_runtime(&self) -> MemoryResult<&P2Runtime> {
        self.runtime
            .as_ref()
            .ok_or_else(|| MemoryError::disabled("P2 is disabled"))
    }

    fn require_runtime_mut(&mut self) -> MemoryResult<&mut P2Runtime> {
        self.runtime
            .as_mut()
            .ok_or_else(|| MemoryError::disabled("P2 is disabled"))
    }

    /// P2 状态计数；未启用返回 `MEMORY_DISABLED`。
    pub fn read_p2_status(&self) -> MemoryResult<P2Status> {
        Ok(self.require_runtime()?.status())
    }

    /// 执行一个 P2 展开工具；未启用或未启用展开工具返回 `MEMORY_DISABLED`。
    pub fn expand_tool(
        &self,
        tool_name: &str,
        node_id: &str,
        max_bytes: usize,
    ) -> MemoryResult<String> {
        let runtime = self.require_runtime()?;
        if !self.expansion_tools_enabled {
            return Err(MemoryError::disabled("P2 expansion tools are disabled"));
        }
        let spec = P2_EXPANSION_TOOLS
            .iter()
            .find(|spec| spec.name == tool_name)
            .ok_or_else(|| MemoryError::input_invalid(format!("unknown P2 tool: {tool_name}")))?;
        Ok(expand_p2_node(runtime, spec, node_id, max_bytes))
    }

    /// 执行一次 P2 背景维护；未启用返回 `MEMORY_DISABLED`。
    pub fn run_p2_maintenance(
        &mut self,
        cold_maintain: Option<&mut dyn FnMut()>,
    ) -> MemoryResult<P2RunOutcome> {
        let runtime = self.require_runtime_mut()?;
        Ok(runtime.run_background(cold_maintain))
    }

    /// 提出梦候选；未启用或梦沙盒关闭返回 `MEMORY_DISABLED`。
    pub fn propose_dream(
        &mut self,
        summary: &str,
        source_revisions: &[String],
    ) -> MemoryResult<DreamProposal> {
        let runtime = self.require_runtime_mut()?;
        if !runtime.dream_enabled() {
            return Err(MemoryError::disabled("P2 dream sandbox is disabled"));
        }
        let summary = summary.trim().to_owned();
        if summary.is_empty() || utf16_len(&summary) > 512 {
            return Err(MemoryError::input_invalid("dream summary is invalid"));
        }
        if source_revisions.is_empty() || source_revisions.len() > 32 {
            return Err(MemoryError::input_invalid(
                "dream sourceRevisions must contain 1..=32 items",
            ));
        }
        let mut seen = std::collections::HashSet::new();
        let mut unique = Vec::new();
        for item in source_revisions {
            let trimmed = item.trim();
            if trimmed.is_empty() || utf16_len(trimmed) > 256 {
                return Err(MemoryError::input_invalid(
                    "dream source revision is invalid",
                ));
            }
            if seen.insert(trimmed.to_owned()) {
                unique.push(trimmed.to_owned());
            }
        }
        runtime.propose_dream(RuntimeDreamInput {
            summary,
            source_revisions: unique,
            created_at: None,
        })
    }

    /// 列出梦候选；未启用返回 `MEMORY_DISABLED`。
    pub fn list_dream_proposals(&self) -> MemoryResult<Vec<DreamProposal>> {
        Ok(self.require_runtime()?.list_dreams())
    }

    /// 决策一条梦候选；未启用或梦沙盒关闭返回 `MEMORY_DISABLED`。
    pub fn decide_dream_proposal(
        &mut self,
        proposal_id: &str,
        decision: DreamDecision,
    ) -> MemoryResult<DreamProposal> {
        let runtime = self.require_runtime_mut()?;
        if !runtime.dream_enabled() {
            return Err(MemoryError::disabled("P2 dream sandbox is disabled"));
        }
        let proposal_id = proposal_id.trim();
        if proposal_id.is_empty() {
            return Err(MemoryError::input_invalid("proposalId must not be empty"));
        }
        runtime
            .decide_dream(proposal_id, decision)?
            .ok_or_else(|| MemoryError::not_found("dream proposal not found"))
    }

    /// 记录一条经验反馈；未启用返回 `MEMORY_DISABLED`。
    pub fn record_experience_feedback(
        &mut self,
        kind: ExperienceFeedbackKind,
        subject_id: &str,
        body: &str,
    ) -> MemoryResult<ExperienceFeedback> {
        let runtime = self.require_runtime_mut()?;
        let subject_id = subject_id.trim();
        let body = body.trim();
        if subject_id.is_empty()
            || utf16_len(subject_id) > 128
            || body.is_empty()
            || utf16_len(body) > 1024
        {
            return Err(MemoryError::input_invalid(
                "experience feedback is invalid",
            ));
        }
        runtime.record_feedback(kind, subject_id, body, None)
    }

    /// 召回路径的可选注意力重排；未启用或关闭注意力时原样返回。
    pub fn maybe_rerank(
        &self,
        items: &[AwakenedItem],
        trigger: &WakeTrigger,
        now: i64,
    ) -> MemoryResult<Vec<AwakenedItem>> {
        if let Some(runtime) = &self.runtime
            && self.attention_enabled
        {
            return runtime.rerank(items, trigger, now);
        }
        Ok(items.to_vec())
    }
}
