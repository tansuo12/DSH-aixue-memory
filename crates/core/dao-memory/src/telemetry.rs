// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 唤醒路径进程内计数器与派生率（语义对照 `wake-telemetry.ts`）。

/// 一次唤醒决策最终由哪个通道产生。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeHitSource {
    Lexical,
    Fused,
    Semantic,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct WakeCounters {
    wakes: u64,
    hot_injections: u64,
    cold_injections: u64,
    recall_lines: u64,
    expansions: u64,
    lexical_wakes: u64,
    fused_wakes: u64,
    semantic_wakes: u64,
    semantic_attempts: u64,
    semantic_fallbacks: u64,
    embedding_calls: u64,
    embedding_texts: u64,
    usage_reorders: u64,
}

/// 一次一致的计数快照及派生率。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WakeTelemetrySnapshot {
    pub wakes: u64,
    pub hot_injections: u64,
    pub cold_injections: u64,
    pub recall_lines: u64,
    pub expansions: u64,
    pub lexical_wakes: u64,
    pub fused_wakes: u64,
    pub semantic_wakes: u64,
    pub semantic_attempts: u64,
    pub semantic_fallbacks: u64,
    pub embedding_calls: u64,
    pub embedding_texts: u64,
    pub usage_reorders: u64,
    pub fallback_rate: f64,
    pub embedding_calls_per_wake: f64,
    pub embedding_texts_per_call: f64,
    pub expansion_rate: f64,
}

/// 唤醒路径计数器所有者。
#[derive(Debug, Default, Clone)]
pub struct WakeTelemetry {
    counters: WakeCounters,
}

impl WakeTelemetry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_wake(&mut self, source: WakeHitSource) {
        self.counters.wakes += 1;
        match source {
            WakeHitSource::Lexical => self.counters.lexical_wakes += 1,
            WakeHitSource::Fused => self.counters.fused_wakes += 1,
            WakeHitSource::Semantic => self.counters.semantic_wakes += 1,
        }
    }

    pub fn record_injection(&mut self, hot: bool, lines: u64) {
        if hot {
            self.counters.hot_injections += 1;
        } else {
            self.counters.cold_injections += 1;
        }
        self.counters.recall_lines += lines;
    }

    pub fn record_expansion(&mut self) {
        self.counters.expansions += 1;
    }

    pub fn record_usage_reorder(&mut self) {
        self.counters.usage_reorders += 1;
    }

    pub fn record_semantic_attempt(&mut self) {
        self.counters.semantic_attempts += 1;
    }

    pub fn record_semantic_fallback(&mut self) {
        self.counters.semantic_fallbacks += 1;
    }

    pub fn record_embedding(&mut self, texts: u64) {
        self.counters.embedding_calls += 1;
        self.counters.embedding_texts += texts;
    }

    pub fn snapshot(&self) -> WakeTelemetrySnapshot {
        let counters = self.counters;
        WakeTelemetrySnapshot {
            wakes: counters.wakes,
            hot_injections: counters.hot_injections,
            cold_injections: counters.cold_injections,
            recall_lines: counters.recall_lines,
            expansions: counters.expansions,
            lexical_wakes: counters.lexical_wakes,
            fused_wakes: counters.fused_wakes,
            semantic_wakes: counters.semantic_wakes,
            semantic_attempts: counters.semantic_attempts,
            semantic_fallbacks: counters.semantic_fallbacks,
            embedding_calls: counters.embedding_calls,
            embedding_texts: counters.embedding_texts,
            usage_reorders: counters.usage_reorders,
            fallback_rate: if counters.semantic_attempts == 0 {
                0.0
            } else {
                counters.semantic_fallbacks as f64 / counters.semantic_attempts as f64
            },
            embedding_calls_per_wake: if counters.wakes == 0 {
                0.0
            } else {
                counters.embedding_calls as f64 / counters.wakes as f64
            },
            embedding_texts_per_call: if counters.embedding_calls == 0 {
                0.0
            } else {
                counters.embedding_texts as f64 / counters.embedding_calls as f64
            },
            expansion_rate: if counters.recall_lines == 0 {
                0.0
            } else {
                counters.expansions as f64 / counters.recall_lines as f64
            },
        }
    }
}
