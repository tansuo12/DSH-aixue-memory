// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 活跃记忆服务核心：安装源、打分、渲染、上下文装配与热/冷注入闸门。
//!
//! 纯内存/只读接缝，热路径不写盘；语义对照 `service.ts` 与 `index.ts` 的
//! pre-step 召回控制（每轮热/冷注入上限、同一步去重）。

use std::cell::RefCell;
use std::rc::Rc;

use dao_core::ledger::Scope;

use crate::config::{ColdRecallTrigger, MemoryCoreConfig};
use crate::context::{
    ContextAssemblyRequest, ContextAssemblyResult, HandoffPayload, assemble_context,
    render_handoff_payload,
};
use crate::cold_block::cold_needed;
use crate::recall::render_recall_block;
use crate::telemetry::{WakeHitSource, WakeTelemetry};
use crate::types::{
    AwakenedItem, StepContext, UsageBoost, WakeTrigger,
};
use crate::wake_scoring::wake;
use crate::wake_semantic::{SemanticChannel, SemanticWakeOptions, SharedWakeTelemetry};

pub use crate::wake_scoring::DEFAULT_HALF_LIFE_MS;

/// 默认记忆配置（构造器）。
pub fn default_memory_config() -> MemoryCoreConfig {
    MemoryCoreConfig::default()
}

/// 提供唤醒触发器与候选 facet 的源。
pub trait DaoMemorySource {
    fn wake(&self, step: &StepContext) -> Option<WakeTrigger>;
}

/// 一次 pre-step 热召回的完整结果。
#[derive(Debug, Clone, PartialEq)]
pub struct RecallOutcome {
    pub trigger: WakeTrigger,
    pub items: Vec<AwakenedItem>,
    pub recall_block: String,
    pub context_text: String,
}

/// 热/冷注入的每轮闸门与同一步去重。
#[derive(Debug, Clone)]
pub struct RecallGate {
    pub max_hot_per_turn: usize,
    pub max_cold_per_turn: usize,
    turn: Option<i64>,
    step_key: Option<String>,
    hot_count: usize,
    cold_count: usize,
}

impl RecallGate {
    pub fn new(max_hot_per_turn: usize, max_cold_per_turn: usize) -> Self {
        Self {
            max_hot_per_turn,
            max_cold_per_turn,
            turn: None,
            step_key: None,
            hot_count: 0,
            cold_count: 0,
        }
    }

    /// 开始一个步骤；同一步重复调用返回 `false`（本步不再注入）。
    pub fn begin_step(&mut self, turn: i64, step: i64) -> bool {
        let key = format!("{turn}:{step}");
        if self.turn != Some(turn) {
            self.turn = Some(turn);
            self.hot_count = 0;
            self.cold_count = 0;
        }
        if self.step_key.as_deref() == Some(key.as_str()) {
            return false;
        }
        self.step_key = Some(key);
        true
    }

    pub fn can_hot(&self) -> bool {
        self.hot_count < self.max_hot_per_turn
    }

    pub fn record_hot(&mut self) {
        self.hot_count += 1;
    }

    pub fn can_cold(&self) -> bool {
        self.cold_count < self.max_cold_per_turn
    }

    pub fn record_cold(&mut self) {
        self.cold_count += 1;
    }

    pub fn hot_count(&self) -> usize {
        self.hot_count
    }

    pub fn cold_count(&self) -> usize {
        self.cold_count
    }

    pub fn should_run_cold(
        &self,
        config: &MemoryCoreConfig,
        hot_items: &[AwakenedItem],
    ) -> bool {
        if !config.cold_enabled || !config.cold_recall_enabled || !self.can_cold() {
            return false;
        }
        match config.cold_recall_trigger {
            ColdRecallTrigger::Always => true,
            ColdRecallTrigger::HotEmptyOrWeak => {
                cold_needed(hot_items, config.cold_recall_min_score)
            }
        }
    }
}

/// 活跃记忆服务实现（无 Cordis 依赖，同步）。
pub struct MemoryService {
    config: MemoryCoreConfig,
    scope: Option<Scope>,
    telemetry: RefCell<Option<SharedWakeTelemetry>>,
    source: Option<Box<dyn DaoMemorySource>>,
    semantic: Option<SemanticChannel>,
}

impl MemoryService {
    pub fn new(
        config: MemoryCoreConfig,
        scope: Option<Scope>,
        telemetry: Option<WakeTelemetry>,
    ) -> Self {
        Self {
            config,
            scope,
            telemetry: RefCell::new(telemetry.map(|value| Rc::new(RefCell::new(value)))),
            source: None,
            semantic: None,
        }
    }

    /// 构造带语义唤醒通道的服务；服务与通道共享同一遥测句柄。
    pub fn with_semantic(
        config: MemoryCoreConfig,
        scope: Option<Scope>,
        telemetry: Option<WakeTelemetry>,
        mut semantic: SemanticWakeOptions,
    ) -> Self {
        let shared = match (telemetry, semantic.telemetry.clone()) {
            (Some(value), _) => Some(Rc::new(RefCell::new(value))),
            (None, Some(existing)) => Some(existing),
            (None, None) => None,
        };
        semantic.telemetry = shared.clone();
        // 语义通道由配置开关强制门控：关闭时不安装，也不保留可误触发的 embedder。
        let semantic = if config.wake_semantic && config.enabled {
            Some(SemanticChannel::new(semantic))
        } else {
            None
        };
        Self {
            config,
            scope,
            telemetry: RefCell::new(shared),
            source: None,
            semantic,
        }
    }

    /// 安装或移除语义通道（通道的遥测句柄由调用方通过 [`Self::telemetry_handle`] 绑定）。
    pub fn set_semantic_channel(&mut self, channel: Option<SemanticChannel>) {
        self.semantic = channel;
    }

    pub fn has_semantic_channel(&self) -> bool {
        self.semantic.is_some()
    }

    /// 共享遥测句柄；可用于构造与服务工作在同一计数上的语义通道。
    pub fn telemetry_handle(&self) -> Option<SharedWakeTelemetry> {
        self.telemetry.borrow().clone()
    }

    pub fn config(&self) -> &MemoryCoreConfig {
        &self.config
    }

    pub fn scope(&self) -> Option<&Scope> {
        self.scope.as_ref()
    }

    /// 安装唤醒源。
    pub fn set_source(&mut self, source: Option<Box<dyn DaoMemorySource>>) {
        self.source = source;
    }

    pub fn source(&self) -> Option<&dyn DaoMemorySource> {
        self.source.as_deref()
    }

    /// 对外暴露的共享遥测读句柄（用后可 `take_telemetry` 取回）。
    pub fn snapshot_telemetry(&self) -> Option<crate::telemetry::WakeTelemetrySnapshot> {
        let handle = self.telemetry.borrow().clone()?;
        let snapshot = handle.borrow().snapshot();
        Some(snapshot)
    }

    fn record_usage_reorder(&self, changed: bool) {
        if !changed {
            return;
        }
        if let Some(handle) = self.telemetry.borrow().clone() {
            handle.borrow_mut().record_usage_reorder();
        }
    }

    fn record_wake(&self, source: WakeHitSource) {
        if let Some(handle) = self.telemetry.borrow().clone() {
            handle.borrow_mut().record_wake(source);
        }
    }

    /// 打分入口：返回按 rank 降序的前 `topK` 项；空动作词使该信号中性。
    pub fn awaken(&self, trigger: &WakeTrigger) -> Vec<AwakenedItem> {
        self.awaken_with_usage(trigger, None)
    }

    /// 带用法计数的打分入口（计数提升只影响排序，不改信号）。
    pub fn awaken_with_usage(
        &self,
        trigger: &WakeTrigger,
        usage: Option<&UsageBoost<'_>>,
    ) -> Vec<AwakenedItem> {
        let weights = crate::types::WakeWeights {
            now: trigger.event.at,
            half_life_ms: self.config.half_life_ms,
            action_terms: trigger.action_terms.clone(),
            alias_weights: None,
        };
        let lexical = wake(
            &trigger.candidates,
            &trigger.event,
            &weights,
            Some(self.config.top_k),
            usage,
        );
        if let Some(boost) = usage
            && boost.weight > 0.0
        {
            let plain = wake(
                &trigger.candidates,
                &trigger.event,
                &weights,
                Some(self.config.top_k),
                None,
            );
            let changed = plain.len() != lexical.len()
                || plain
                    .iter()
                    .zip(lexical.iter())
                    .any(|(left, right)| left.memory_id != right.memory_id);
            self.record_usage_reorder(changed);
        }
        // 即使通道被外部安装，也必须由配置门控，关闭时只走关键词通道。
        if self.config.wake_semantic
            && self.config.enabled
            && let Some(channel) = self.semantic.as_ref()
        {
            return channel.awaken(&lexical, trigger, self.config.top_k);
        }
        self.record_wake(WakeHitSource::Lexical);
        lexical
    }

    /// 渲染模型可见的有界召回块。
    pub fn render(&self, items: &[AwakenedItem]) -> String {
        render_recall_block(
            items,
            self.config.max_recall_items as i64,
            self.config.max_recall_bytes as i64,
        )
    }

    /// 装配 P0–P4 上下文分区。
    pub fn assemble(&self, request: &ContextAssemblyRequest) -> ContextAssemblyResult {
        assemble_context(request)
    }

    /// 渲染交接载荷为 P2 文本。
    pub fn render_handoff(&self, payload: &HandoffPayload) -> String {
        render_handoff_payload(payload)
    }

    /// 一个 pre-step 热召回：源 → 打分 → 渲染 → 包装 P3。只读、不写盘。
    pub fn recall_step(&mut self, step: &StepContext) -> Option<RecallOutcome> {
        if !self.config.enabled || !self.config.auto_recall {
            return None;
        }
        let source = self.source.as_deref()?;
        let trigger = source.wake(step)?;
        let items = self.awaken(&trigger);
        let recall_block = self.render(&items);
        if recall_block.is_empty() {
            return None;
        }
        let context_text = self
            .assemble(&ContextAssemblyRequest {
                zones: crate::context::ContextZones {
                    p3: Some(vec![recall_block.clone()]),
                    ..Default::default()
                },
                ..Default::default()
            })
            .text;
        if let Some(handle) = self.telemetry.borrow().clone() {
            handle
                .borrow_mut()
                .record_injection(true, items.len() as u64);
        }
        Some(RecallOutcome {
            trigger,
            items,
            recall_block,
            context_text,
        })
    }
}

/// 空实现占位：便于测试和模块装配。
pub struct NoopMemorySource;

impl DaoMemorySource for NoopMemorySource {
    fn wake(&self, _step: &StepContext) -> Option<WakeTrigger> {
        None
    }
}

/// 便捷：把 `RecallGate` 与 `MemoryService` 组合成带轮次闸门的 pre-step。
pub fn recall_with_gate(
    service: &mut MemoryService,
    gate: &mut RecallGate,
    step: &StepContext,
) -> Option<RecallOutcome> {
    if !gate.begin_step(step.turn, step.step) {
        return None;
    }
    if !gate.can_hot() {
        return None;
    }
    let outcome = service.recall_step(step)?;
    gate.record_hot();
    Some(outcome)
}
