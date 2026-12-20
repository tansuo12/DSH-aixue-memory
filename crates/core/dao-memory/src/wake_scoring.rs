// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 唤醒打分：对事件命中的候选 facet 排序。
//!
//! 语义对照 `wake-scoring.ts`：时效性只参与排序并保留正下限；权威层级不进
//! rank；别名按 kind 加权并按共享 facet 数折减，共享过多的名称不能单独唤醒。

use std::collections::{HashMap, HashSet};

use dao_core::ledger::{normalize_alias_text, AliasKind};

use crate::types::{
    AwakenedItem, CandidateFacet, UsageBoost, WakeEvent, WakeSignals, WakeWeights,
};
use crate::wake_event::{is_han_char, terms_from_text};

/// 默认时效半衰期：30 天。
pub const DEFAULT_HALF_LIFE_MS: i64 = 30 * 24 * 3_600_000;

/// 价值下限：32 个半衰期后仍保留 `2^-32`。
pub const MIN_RECENCY: f64 = 2.3283064365386963e-10;

/// 别名权重与退化门槛。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AliasWeights {
    pub pref: f64,
    pub alt: f64,
    pub translit: f64,
    pub hidden: f64,
    pub degenerate_facets: usize,
}

/// 默认别名权重：pref=1、alt=0.8、translit=0.7、hidden=0.5，≥4 个 facet 共享即退化。
pub const DEFAULT_ALIAS_WEIGHTS: AliasWeights = AliasWeights {
    pref: 1.0,
    alt: 0.8,
    translit: 0.7,
    hidden: 0.5,
    degenerate_facets: 4,
};

const EMPTY_SIGNALS: WakeSignals = WakeSignals {
    recency: 0.0,
    relevance: 0.0,
    actionability: 0.0,
};

/// 指数时效衰减，结果在 `[MIN_RECENCY, 1]`；非正半衰期不衰减。
pub fn recency_score(at: i64, now: i64, half_life_ms: f64) -> f64 {
    if half_life_ms <= 0.0 {
        return 1.0;
    }
    let age = (now - at).max(0) as f64 / half_life_ms;
    (0.5f64.powf(age)).max(MIN_RECENCY)
}

fn is_han_character(term: &str) -> bool {
    let mut chars = term.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) => is_han_char(ch),
        _ => false,
    }
}

fn term_matches(stored: &str, event: &str) -> bool {
    stored == event
        || (is_han_character(stored) && event.contains(stored))
        || (is_han_character(event) && stored.contains(event))
}

/// 查询词项在存储词项中的覆盖率；空查询返回 0。
pub fn term_overlap(haystack: &[String], query: &[String]) -> f64 {
    if query.is_empty() {
        return 0.0;
    }
    let mut stored: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for term in haystack {
        for part in terms_from_text(term) {
            if seen.insert(part.clone()) {
                stored.push(part);
            }
        }
    }
    let mut hits = 0usize;
    for term in query {
        if stored.iter().any(|candidate| term_matches(candidate, term)) {
            hits += 1;
        }
    }
    hits as f64 / query.len() as f64
}

struct SurfaceTerm {
    term: String,
    weight: f64,
    side: AliasSide,
    degenerate: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AliasSide {
    Object,
    Facet,
}

fn alias_weight(kind: AliasKind, weights: AliasWeights) -> f64 {
    match kind {
        AliasKind::Pref => weights.pref,
        AliasKind::Alt => weights.alt,
        AliasKind::Translit => weights.translit,
        AliasKind::Hidden => weights.hidden,
    }
}

/// 统计每个归一化别名被多少个不同 facet 携带（在一次唤醒决策的候选集内）。
pub fn alias_facet_counts(candidates: &[CandidateFacet]) -> HashMap<String, usize> {
    let mut owners: HashMap<String, HashSet<String>> = HashMap::new();
    for candidate in candidates {
        for alias in candidate.aliases.iter().flatten() {
            let normalized = normalize_alias_text(&alias.text);
            if normalized.is_empty() {
                continue;
            }
            let facet_key = format!("{}\u{0000}{}", candidate.object_id, candidate.facet);
            owners.entry(normalized).or_default().insert(facet_key);
        }
    }
    owners
        .into_iter()
        .map(|(name, facets)| (name, facets.len()))
        .collect()
}

fn aliases_of(
    candidate: &CandidateFacet,
    weights: AliasWeights,
    shared_facets: Option<&HashMap<String, usize>>,
) -> Vec<SurfaceTerm> {
    let mut out = Vec::new();
    let mut push = |text: &str, weight: f64, side: AliasSide, degenerate: bool| {
        for term in terms_from_text(text) {
            out.push(SurfaceTerm {
                term,
                weight,
                side,
                degenerate,
            });
        }
    };
    push(&candidate.object_id, 1.0, AliasSide::Object, false);
    push(&candidate.facet, 1.0, AliasSide::Facet, false);
    for alias in candidate.aliases.iter().flatten() {
        let normalized = normalize_alias_text(&alias.text);
        if normalized.is_empty() {
            continue;
        }
        let facets = shared_facets
            .and_then(|map| map.get(&normalized).copied())
            .unwrap_or(1);
        let weight = alias_weight(alias.kind, weights) / (1.0 + (facets.max(1) as f64).log2());
        let side = match alias.side {
            crate::types::AliasSide::Object => AliasSide::Object,
            crate::types::AliasSide::Facet => AliasSide::Facet,
        };
        push(
            &alias.text,
            weight,
            side,
            facets >= weights.degenerate_facets,
        );
    }
    out
}

struct MatchOutcome {
    overlap: f64,
    object_hit: bool,
    specific_hit: bool,
}

fn match_surfaces(surfaces: &[SurfaceTerm], query: &[String]) -> MatchOutcome {
    if query.is_empty() {
        return MatchOutcome {
            overlap: 0.0,
            object_hit: false,
            specific_hit: false,
        };
    }
    let mut sum = 0.0;
    let mut object_hit = false;
    let mut specific_hit = false;
    for term in query {
        let mut best: f64 = 0.0;
        for surface in surfaces {
            if !term_matches(&surface.term, term) {
                continue;
            }
            if surface.weight > best {
                best = surface.weight;
            }
            if surface.side == AliasSide::Object {
                object_hit = true;
            }
            if !surface.degenerate {
                specific_hit = true;
            }
        }
        sum += best;
    }
    MatchOutcome {
        overlap: sum / query.len() as f64,
        object_hit,
        specific_hit,
    }
}

/// 计算一个候选对唤醒事件的检索信号。
pub fn score_candidate(
    candidate: &CandidateFacet,
    event: &WakeEvent,
    weights: &WakeWeights,
    shared_facets: Option<&HashMap<String, usize>>,
) -> WakeSignals {
    let alias_weights = weights.alias_weights.unwrap_or(DEFAULT_ALIAS_WEIGHTS);
    let surfaces = aliases_of(candidate, alias_weights, shared_facets);
    let matched = match_surfaces(&surfaces, &event.terms);
    if matched.overlap == 0.0 || (!matched.object_hit && !matched.specific_hit) {
        return EMPTY_SIGNALS;
    }
    let actionability = if weights.action_terms.is_empty() {
        1.0
    } else {
        match_surfaces(&surfaces, &weights.action_terms).overlap
    };
    WakeSignals {
        recency: recency_score(candidate.observed_at, weights.now, weights.half_life_ms),
        relevance: matched.overlap,
        actionability,
    }
}

/// 把检索信号合并成排序键；任一信号为 0 即否决。
pub fn combine_signals(signals: &WakeSignals) -> f64 {
    signals.recency * signals.relevance * signals.actionability
}

/// 把一个候选投影为唤醒项。
pub fn awakened_item(
    candidate: &CandidateFacet,
    rank: f64,
    signals: Option<WakeSignals>,
) -> AwakenedItem {
    AwakenedItem {
        memory_id: candidate.memory_id.clone(),
        revision_id: candidate.revision_id.clone(),
        kind: candidate.kind,
        object_id: candidate.object_id.clone(),
        facet: candidate.facet.clone(),
        rank,
        authority: candidate.authority.clone(),
        conflict: candidate.conflict.unwrap_or(false),
        knower_id: candidate.knower_id.clone(),
        knower_type: candidate.knower_type.clone(),
        source_refs: candidate.source_refs.clone(),
        observed_at: candidate.observed_at,
        valid_from: candidate.valid_from,
        valid_to: candidate.valid_to,
        preview: candidate.preview.clone(),
        signals,
    }
}

/// 用法计数提升强度：计数达到 5 时提升因子处于 1 与 `1 + weight` 中点。
pub const USAGE_BOOST_HALF_COUNT: f64 = 5.0;

/// 无需查询的唤醒入口：按 rank 降序取前 `top_k` 条。
pub fn wake(
    candidates: &[CandidateFacet],
    event: &WakeEvent,
    weights: &WakeWeights,
    top_k: Option<i64>,
    usage: Option<&UsageBoost<'_>>,
) -> Vec<AwakenedItem> {
    let shared_facets = alias_facet_counts(candidates);
    let weight = usage.map(|boost| boost.weight).unwrap_or(0.0);
    let mut scored: Vec<(AwakenedItem, WakeSignals, i64)> = candidates
        .iter()
        .map(|candidate| {
            let signals = score_candidate(candidate, event, weights, Some(&shared_facets));
            let count = usage
                .map(|boost| (boost.counts.count(&candidate.object_id, &candidate.facet)).max(0))
                .unwrap_or(0);
            let rank = combine_signals(&signals)
                * (1.0 + weight * (count as f64 / (count as f64 + USAGE_BOOST_HALF_COUNT)));
            (awakened_item(candidate, rank, Some(signals)), signals, count)
        })
        .collect();
    // Rust 的 sort_by 是稳定排序：rank 与 usage 相同则保留候选输入顺序。
    scored.sort_by(|left, right| {
        right
            .0
            .rank
            .total_cmp(&left.0.rank)
            .then(right.2.cmp(&left.2))
    });
    let limit = match top_k {
        Some(value) => value.max(0) as usize,
        None => 5,
    };
    scored
        .into_iter()
        .filter(|(_, signals, _)| signals.relevance > 0.0 && signals.actionability > 0.0)
        .take(limit)
        .map(|(item, _, _)| item)
        .collect()
}
