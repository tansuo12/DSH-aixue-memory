// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 去重键与近似判重（语义对照 `outbox.ts` 的候选去重与 `duplicate-clusters.ts`）。

use std::collections::HashMap;

use dao_core::cold::js_trim;
use dao_core::ledger::FacetValue;
use serde_json::Value;

use crate::wake_event::is_han_char;

/// 可见值文本：text 直接取正文，其他值取 JSON 文本；去首尾空白、折叠空白、小写。
pub fn candidate_text(value: &FacetValue) -> String {
    let text = match value {
        FacetValue::Text { text } => text.clone(),
        other => serde_json::to_string(&other.to_json()).unwrap_or_default(),
    };
    let collapsed = dao_core::cold::collapse_whitespace(js_trim(&text));
    collapsed.to_lowercase()
}

/// 候选去重键：`subjectId\0facetId\0candidateText(value)`。
pub fn candidate_key(subject_id: &str, facet_id: &str, value: &FacetValue) -> String {
    format!(
        "{subject_id}\u{0000}{facet_id}\u{0000}{}",
        candidate_text(value)
    )
}

/// CJK 感知词项集合：拉丁/数字串整词；含 Han 的 run 取单字与相邻双字。
pub fn candidate_tokens(text: &str) -> std::collections::HashSet<String> {
    let normalized = dao_core::ledger::normalize_alias_text(text);
    let mut out = std::collections::HashSet::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut std::collections::HashSet<String>| {
        if run.is_empty() {
            return;
        }
        let chars: Vec<char> = run.chars().collect();
        let han_run = chars.iter().any(|ch| is_han_char(*ch));
        if !han_run {
            out.insert(run.clone());
            run.clear();
            return;
        }
        for ch in &chars {
            out.insert(ch.to_string());
        }
        for pair in chars.windows(2) {
            out.insert(pair.iter().collect());
        }
        run.clear();
    };
    for ch in normalized.chars() {
        if ch.is_alphabetic() || ch.is_numeric() {
            run.push(ch);
        } else {
            flush(&mut run, &mut out);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// 两个候选文本的 Jaccard 相似度，范围 `[0, 1]`。
pub fn similarity(left: &str, right: &str) -> f64 {
    let a = candidate_tokens(left);
    let b = candidate_tokens(right);
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let shared = a.iter().filter(|token| b.contains(*token)).count();
    shared as f64 / (a.len() + b.len() - shared) as f64
}

/// 判断一个候选正文是否与已知文本重复（exact 或 lexical）。
pub fn duplicate(body: &str, known: &[String], lexical: bool, threshold: f64) -> bool {
    let text = dao_core::ledger::normalize_alias_text(body);
    let candidate_set = candidate_tokens(&text);
    for item in known {
        let normalized = dao_core::ledger::normalize_alias_text(item);
        if normalized == text {
            return true;
        }
        if lexical {
            let item_tokens = candidate_tokens(&normalized);
            if !candidate_set.is_empty() && !item_tokens.is_empty() {
                let shared = candidate_set
                    .iter()
                    .filter(|token| item_tokens.contains(*token))
                    .count();
                let score = shared as f64
                    / (candidate_set.len() + item_tokens.len() - shared) as f64;
                if score >= threshold {
                    return true;
                }
            }
        }
    }
    false
}

/// 一个参与重复聚类的活跃/候选事实。
#[derive(Debug, Clone, PartialEq)]
pub struct DuplicateFact {
    pub memory_id: String,
    pub status: String,
    pub subject_id: String,
    pub facet_id: String,
    pub kind: Option<String>,
    pub value: Value,
    pub source_refs: Vec<String>,
    pub observed_at: i64,
}

/// 重复聚类成员。
#[derive(Debug, Clone, PartialEq)]
pub struct DuplicateClusterMember {
    pub memory_id: String,
    pub status: String,
    pub subject_id: String,
    pub facet_id: String,
    pub kind: String,
    pub body: String,
    pub source_refs: Vec<String>,
    pub observed_at: i64,
}

/// 一个重复聚类建议（只读，不修改任何成员）。
#[derive(Debug, Clone, PartialEq)]
pub struct DuplicateCluster {
    pub canonical_memory_id: String,
    pub members: Vec<DuplicateClusterMember>,
    pub reason: String,
    pub similarity: f64,
}

/// 重复扫描选项。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DuplicateClusterOptions {
    pub similarity: f64,
    pub max_clusters: i64,
}

fn fact_body(value: &Value) -> String {
    let kind = value.get("type").and_then(Value::as_str).unwrap_or("");
    match kind {
        "text" => dao_core::ledger::normalize_alias_text(
            value.get("text").and_then(Value::as_str).unwrap_or(""),
        ),
        "number" => {
            let number = value
                .get("number")
                .map(|number| match number.as_f64() {
                    Some(inner) if inner.fract() == 0.0 => format!("{}", inner as i64),
                    Some(inner) => format!("{inner}"),
                    None => String::new(),
                })
                .unwrap_or_default();
            let unit = value.get("unit").and_then(Value::as_str).unwrap_or("");
            format!("{number} {unit}").trim().to_lowercase()
        }
        "boolean" => {
            if value.get("boolean").and_then(Value::as_bool) == Some(true) {
                "true".to_owned()
            } else {
                "false".to_owned()
            }
        }
        "enum" => value
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase(),
        "ref" => format!(
            "ref:{}",
            value.get("ref").and_then(Value::as_str).unwrap_or("")
        )
        .to_lowercase(),
        _ => String::new(),
    }
}

fn member(fact: &DuplicateFact, body: String) -> DuplicateClusterMember {
    DuplicateClusterMember {
        memory_id: fact.memory_id.clone(),
        status: fact.status.clone(),
        subject_id: fact.subject_id.clone(),
        facet_id: fact.facet_id.clone(),
        kind: fact
            .kind
            .clone()
            .unwrap_or_else(|| "observation".to_owned()),
        body,
        source_refs: fact.source_refs.clone(),
        observed_at: fact.observed_at,
    }
}

fn related(left: &DuplicateFact, right: &DuplicateFact) -> bool {
    (left.subject_id == right.subject_id && left.facet_id == right.facet_id)
        || left
            .source_refs
            .iter()
            .any(|reference| right.source_refs.contains(reference))
}

/// 只读重复聚类：只考虑 observation，支持传递闭包与 canonical 推荐。
pub fn find_duplicate_clusters(
    facts: &[DuplicateFact],
    options: &DuplicateClusterOptions,
) -> Vec<DuplicateCluster> {
    let max_clusters = options.max_clusters.max(0) as usize;
    if max_clusters == 0 || !(0.0..=1.0).contains(&options.similarity) {
        return Vec::new();
    }
    let usable: Vec<&DuplicateFact> = facts
        .iter()
        .filter(|fact| fact.kind.as_deref() == Some("observation"))
        .collect();
    let bodies: Vec<String> = usable.iter().map(|fact| fact_body(&fact.value)).collect();
    let tokens: Vec<std::collections::HashSet<String>> =
        bodies.iter().map(|body| candidate_tokens(body)).collect();
    let mut parent: Vec<usize> = (0..usable.len()).collect();
    fn find(parent: &mut [usize], index: usize) -> usize {
        let mut root = index;
        while parent[root] != root {
            root = parent[root];
        }
        let mut current = index;
        while parent[current] != current {
            let next = parent[current];
            parent[current] = root;
            current = next;
        }
        root
    }
    let mut edges: HashMap<(usize, usize), (f64, bool)> = HashMap::new();
    for left in 0..usable.len() {
        for right in (left + 1)..usable.len() {
            if !related(usable[left], usable[right]) {
                continue;
            }
            let exact = bodies[left] == bodies[right];
            let score = if exact {
                1.0
            } else {
                let a = &tokens[left];
                let b = &tokens[right];
                if a.is_empty() || b.is_empty() {
                    0.0
                } else {
                    let shared = a.iter().filter(|token| b.contains(*token)).count();
                    shared as f64 / (a.len() + b.len() - shared) as f64
                }
            };
            if exact || score >= options.similarity {
                edges.insert((left, right), (score, exact));
                let root_left = find(&mut parent, left);
                let root_right = find(&mut parent, right);
                if root_left != root_right {
                    parent[root_right] = root_left;
                }
            }
        }
    }
    let mut groups: HashMap<usize, Vec<usize>> = HashMap::new();
    for index in 0..usable.len() {
        let root = find(&mut parent, index);
        groups.entry(root).or_default().push(index);
    }
    let mut clusters: Vec<DuplicateCluster> = Vec::new();
    for members in groups.into_values() {
        if members.len() < 2 {
            continue;
        }
        let mut sorted = members.clone();
        sorted.sort_by(|left, right| {
            let left_fact = usable[*left];
            let right_fact = usable[*right];
            let left_active = left_fact.status == "active";
            let right_active = right_fact.status == "active";
            if left_active != right_active {
                return if left_active {
                    std::cmp::Ordering::Less
                } else {
                    std::cmp::Ordering::Greater
                };
            }
            right_fact
                .source_refs
                .len()
                .cmp(&left_fact.source_refs.len())
                .then(left_fact.observed_at.cmp(&right_fact.observed_at))
                .then(left_fact.memory_id.cmp(&right_fact.memory_id))
        });
        let canonical = usable[sorted[0]];
        let mut best_similarity = 0.0f64;
        let mut exact = false;
        for left in 0..sorted.len() {
            for right in (left + 1)..sorted.len() {
                let a = sorted[left];
                let b = sorted[right];
                let key = if a < b { (a, b) } else { (b, a) };
                if let Some((score, is_exact)) = edges.get(&key) {
                    if *score > best_similarity {
                        best_similarity = *score;
                    }
                    if *is_exact {
                        exact = true;
                    }
                }
            }
        }
        clusters.push(DuplicateCluster {
            canonical_memory_id: canonical.memory_id.clone(),
            members: sorted
                .iter()
                .map(|index| member(usable[*index], bodies[*index].clone()))
                .collect(),
            reason: if exact { "exact" } else { "lexical" }.to_owned(),
            similarity: best_similarity,
        });
    }
    clusters.sort_by(|left, right| {
        right.similarity.total_cmp(&left.similarity).then_with(|| {
            left.canonical_memory_id.cmp(&right.canonical_memory_id)
        })
    });
    clusters.truncate(max_clusters);
    clusters
}
