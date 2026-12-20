// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 冷召回渲染：把排好序的冷索引命中渲染成有界、可展开的句柄块。
//!
//! 语义对照 `cold-block.ts`：固定头与警告、每命中一行、条数/UTF-8 字节双上限、
//! score 只映射为 high/mid/low 桶、与热召回按 `memoryId@revisionId` 去重。

use crate::recall::{RECALL_WARNING, safe_label};
use crate::types::AwakenedItem;

/// 每个冷块固定头。
pub const COLD_HEADER: &str = "[dao-memory cold]";

/// 默认最大命中条数。
pub const MAX_COLD_ITEMS: i64 = 3;

/// 默认硬字节上限（含头与警告）。
pub const MAX_COLD_BYTES: i64 = 512;

const HIGH_SCORE: f64 = 2.0;
const MID_SCORE: f64 = 0.5;

/// 由记忆 revision 支撑的冷命中。
#[derive(Debug, Clone, PartialEq)]
pub struct ColdMemoryHit {
    pub doc_key: Option<String>,
    pub score: f64,
    pub memory_id: String,
    pub revision_id: String,
    pub kind: String,
    pub authority: String,
    pub subject_id: String,
    pub facet_id: String,
    pub root_status: Option<String>,
}

/// 由 Session 事件支撑的冷命中。
#[derive(Debug, Clone, PartialEq)]
pub struct ColdSessionHit {
    pub doc_key: Option<String>,
    pub score: f64,
    pub session_id: String,
    pub seq: i64,
    pub event_type: String,
}

/// 冷块可渲染的命中。
#[derive(Debug, Clone, PartialEq)]
pub enum ColdBlockHit {
    Memory(ColdMemoryHit),
    Session(ColdSessionHit),
}

impl ColdBlockHit {
    pub fn score(&self) -> f64 {
        match self {
            Self::Memory(hit) => hit.score,
            Self::Session(hit) => hit.score,
        }
    }

    pub fn doc_key(&self) -> Option<&str> {
        match self {
            Self::Memory(hit) => hit.doc_key.as_deref(),
            Self::Session(hit) => hit.doc_key.as_deref(),
        }
    }

    pub fn doc_type(&self) -> &'static str {
        match self {
            Self::Memory(_) => "memory",
            Self::Session(_) => "session",
        }
    }
}

fn score_bucket(score: f64) -> &'static str {
    if !score.is_finite() {
        return "low";
    }
    if score >= HIGH_SCORE {
        "high"
    } else if score >= MID_SCORE {
        "mid"
    } else {
        "low"
    }
}

fn cold_line(hit: &ColdBlockHit) -> String {
    let bucket = score_bucket(hit.score());
    match hit {
        ColdBlockHit::Session(session) => format!(
            "- {}#{} {} [cold=1 score={bucket}]",
            safe_label(&session.session_id),
            session.seq,
            safe_label(&session.event_type)
        ),
        ColdBlockHit::Memory(memory) => {
            let status = memory
                .root_status
                .as_deref()
                .map(safe_label)
                .unwrap_or_else(|| "unknown".to_owned());
            format!(
                "- {}@{} {} {}.{} [cold=1 authority={} status={} score={bucket}]",
                safe_label(&memory.memory_id),
                safe_label(&memory.revision_id),
                safe_label(&memory.kind),
                safe_label(&memory.subject_id),
                safe_label(&memory.facet_id),
                safe_label(&memory.authority),
                status
            )
        }
    }
}

/// 渲染确定性、有界的冷召回块；超出预算或空命中返回空串。
pub fn render_cold_block(hits: &[ColdBlockHit], max_items: i64, max_bytes: i64) -> String {
    let intro = format!("{COLD_HEADER}\n{RECALL_WARNING}");
    let mut bytes = intro.len() as i64;
    if bytes > max_bytes {
        return String::new();
    }
    let mut lines: Vec<String> = Vec::new();
    for hit in hits.iter().take(max_items.max(0) as usize) {
        let line = cold_line(hit);
        let cost = line.len() as i64 + 1;
        if bytes + cost > max_bytes {
            break;
        }
        lines.push(line);
        bytes += cost;
    }
    if lines.is_empty() {
        return String::new();
    }
    let mut out = vec![COLD_HEADER.to_owned(), RECALL_WARNING.to_owned()];
    out.extend(lines);
    out.join("\n")
}

/// `hot-empty-or-weak` 策略：无热命中或最高 rank 低于门槛时需要冷召回。
pub fn cold_needed(items: &[AwakenedItem], min_score: f64) -> bool {
    if items.is_empty() {
        return true;
    }
    let best = items
        .iter()
        .map(|item| item.rank.max(0.0))
        .fold(0.0_f64, f64::max);
    best < min_score
}

/// 丢掉已在热召回中注入的同 `memoryId@revisionId` 记忆命中；Session 命中保留。
pub fn dedupe_cold_hits(hits: &[ColdBlockHit], items: &[AwakenedItem]) -> Vec<ColdBlockHit> {
    hits.iter()
        .filter(|hit| match hit {
            ColdBlockHit::Session(_) => true,
            ColdBlockHit::Memory(memory) => !items.iter().any(|item| {
                item.memory_id == memory.memory_id && item.revision_id == memory.revision_id
            }),
        })
        .cloned()
        .collect()
}
