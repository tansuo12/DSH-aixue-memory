// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 纯 `Frame` 装配：不读取 session、store 或 prompt，只消费调用方输入。
//!
//! 语义对照 `dao-substrate/src/frame.ts`。

use std::collections::HashSet;

use serde_json::{Map, Value, json};

use crate::types::{
    ClosureCapability, DepthLevel, FourDepth, FourDepthSource, Frame, FrameAction, FrameActionKind,
    FrameActionReason, FrameActivated, FrameBudget, FrameCandidate, FrameCapabilities,
    FrameCoverage, FrameInput, FrameMissingness, FrameOmitted, FrameOpenLoop, FrameOpenLoopReason,
    FrameSituation, MissingnessReason, OmittedReason, WriteGateCapability,
};

fn js_len(value: &str) -> usize {
    value.encode_utf16().count()
}

/// 权威层映射到置信度标签；不是校准分数。
fn confidence_of(candidate: &FrameCandidate) -> DepthLevel {
    match candidate.authority {
        crate::types::Authority::Authoritative => DepthLevel::High,
        crate::types::Authority::Inferred => DepthLevel::Medium,
        crate::types::Authority::Derived => DepthLevel::Low,
    }
}

/// 时效映射到可访问性；缺省信号保持 unknown。
fn accessibility_of(candidate: &FrameCandidate) -> DepthLevel {
    let Some(signals) = candidate.signals else {
        return DepthLevel::Unknown;
    };
    if signals.recency >= 0.9 {
        DepthLevel::High
    } else if signals.recency >= 0.5 {
        DepthLevel::Medium
    } else {
        DepthLevel::Low
    }
}

/// 证据数映射到覆盖度；零来源保持 unknown。
fn coverage_of(candidate: &FrameCandidate) -> DepthLevel {
    let sources = candidate.source_refs.as_ref().map_or(0, Vec::len);
    if sources == 0 {
        DepthLevel::Unknown
    } else if sources >= 3 {
        DepthLevel::High
    } else if sources >= 2 {
        DepthLevel::Medium
    } else {
        DepthLevel::Low
    }
}

/// facet 段数映射到分辨率；裸句柄为 low。
fn resolution_of(candidate: &FrameCandidate) -> DepthLevel {
    let segments = candidate.facet.split('.').count();
    if segments >= 4 {
        DepthLevel::High
    } else if segments >= 3 {
        DepthLevel::Medium
    } else {
        DepthLevel::Low
    }
}

/// 独立派生四维深度。
pub fn four_depth_of(candidate: &FrameCandidate) -> FourDepth {
    FourDepth {
        confidence: confidence_of(candidate),
        accessibility: accessibility_of(candidate),
        coverage: coverage_of(candidate),
        resolution: resolution_of(candidate),
        source: FourDepthSource::Derived,
    }
}

/// 活跃候选的唯一顶层对象根。
fn category_skeleton(activated: &[FrameActivated], max_roots: usize) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut roots = Vec::new();
    for candidate in activated {
        let first = candidate.object_id.split('.').next().unwrap_or("");
        let root = if first.is_empty() {
            candidate.object_id.clone()
        } else {
            first.to_owned()
        };
        if seen.insert(root.clone()) {
            roots.push(root);
            if roots.len() >= max_roots {
                break;
            }
        }
    }
    roots
}

/// 步骤词项被候选句柄的词面覆盖诊断（不含未知词项）。
pub fn coverage(terms: &[String], candidates: &[FrameCandidate]) -> FrameCoverage {
    coverage_with_unknown(terms, candidates).0
}

fn coverage_with_unknown(
    terms: &[String],
    candidates: &[FrameCandidate],
) -> (FrameCoverage, Vec<String>) {
    let mut seen = HashSet::new();
    let mut meaningful = Vec::new();
    for term in terms {
        let lowered = term.to_lowercase();
        if js_len(&lowered) >= 2 && seen.insert(lowered.clone()) {
            meaningful.push(lowered);
        }
    }
    let handles: Vec<String> = candidates
        .iter()
        .map(|candidate| format!("{}.{}", candidate.object_id, candidate.facet).to_lowercase())
        .collect();
    let unknown_terms: Vec<String> = meaningful
        .iter()
        .filter(|term| !handles.iter().any(|handle| handle.contains(term.as_str())))
        .cloned()
        .collect();
    let covered = meaningful.len() - unknown_terms.len();
    let ratio = if meaningful.is_empty() {
        0.0
    } else {
        covered as f64 / meaningful.len() as f64
    };
    (
        FrameCoverage {
            terms: meaningful.len(),
            covered,
            ratio,
        },
        unknown_terms,
    )
}

/// 从步骤候选与选中句柄组装一个 `Frame`。
pub fn build_frame(input: FrameInput) -> Frame {
    let activated_keys: HashSet<String> = input.activated.iter().cloned().collect();
    let selected: Vec<FrameCandidate> = input
        .candidates
        .iter()
        .filter(|candidate| {
            activated_keys.contains(&format!(
                "{}@{}",
                candidate.memory_id, candidate.revision_id
            ))
        })
        .cloned()
        .collect();
    let activated: Vec<FrameActivated> = selected
        .iter()
        .take(input.limits.max_activated)
        .map(|candidate| FrameActivated {
            candidate: candidate.clone(),
            four_depth: four_depth_of(candidate),
        })
        .collect();
    let mut omitted: Vec<FrameOmitted> = input
        .candidates
        .iter()
        .filter(|candidate| {
            !selected.iter().any(|item| {
                item.memory_id == candidate.memory_id && item.revision_id == candidate.revision_id
            })
        })
        .map(|candidate| FrameOmitted {
            memory_id: candidate.memory_id.clone(),
            object_id: candidate.object_id.clone(),
            facet: candidate.facet.clone(),
            reason: OmittedReason::RankCutoff,
        })
        .collect();
    let omitted_count = omitted.len();
    omitted.truncate(input.limits.max_omitted);
    let open_loops: Vec<FrameOpenLoop> = activated
        .iter()
        .filter(|candidate| candidate.conflict)
        .map(|candidate| FrameOpenLoop {
            memory_id: candidate.memory_id.clone(),
            object_id: candidate.object_id.clone(),
            facet: candidate.facet.clone(),
            reason: FrameOpenLoopReason::Conflict,
        })
        .collect();
    let (lexical, unknown_terms) = coverage_with_unknown(&input.terms, &input.candidates);
    let (kind, reason) = if !open_loops.is_empty() {
        (FrameActionKind::Ask, FrameActionReason::Conflict)
    } else if lexical.terms == 0 {
        (FrameActionKind::Search, FrameActionReason::NoTerms)
    } else if !unknown_terms.is_empty() {
        (FrameActionKind::Search, FrameActionReason::MemoryMissing)
    } else {
        (FrameActionKind::Recall, FrameActionReason::MemoryCovered)
    };
    let missingness = FrameMissingness {
        evaluated: true,
        reason: if unknown_terms.is_empty() {
            MissingnessReason::None
        } else {
            MissingnessReason::NoHandleCoverage
        },
        unknown_terms,
    };
    let capabilities = if input.form == crate::types::FrameForm::AgentForm {
        FrameCapabilities {
            substrate: input.form,
            write_gate: WriteGateCapability::ExplicitStatement,
            closure: ClosureCapability::EnforcedStop,
        }
    } else {
        FrameCapabilities {
            substrate: input.form,
            write_gate: WriteGateCapability::NotImplemented,
            closure: ClosureCapability::NotEvaluated,
        }
    };
    Frame {
        version: "dao-frame-v1",
        view_id: input.view_id,
        turn: input.turn,
        step: input.step,
        at: input.at,
        scope: input.scope,
        situation: FrameSituation {
            terms: input.terms,
            category_skeleton: category_skeleton(&activated, input.limits.max_category_roots),
            depth: 1,
        },
        activated,
        omitted,
        omitted_count,
        open_loops,
        missingness,
        action: FrameAction {
            kind,
            reason,
            coverage: lexical,
        },
        budget: FrameBudget {
            max_activated: input.limits.max_activated,
            max_omitted: input.limits.max_omitted,
            max_category_roots: input.limits.max_category_roots,
        },
        capabilities,
    }
}

fn four_depth_to_json(depth: &FourDepth) -> Value {
    json!({
        "confidence": depth.confidence.as_str(),
        "accessibility": depth.accessibility.as_str(),
        "coverage": depth.coverage.as_str(),
        "resolution": depth.resolution.as_str(),
        "source": depth.source.as_str(),
    })
}

fn signals_to_json(signals: &crate::types::FrameSignals) -> Value {
    json!({
        "recency": signals.recency,
        "relevance": signals.relevance,
        "actionability": signals.actionability,
    })
}

fn candidate_fields(candidate: &FrameCandidate) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("memoryId".to_owned(), Value::String(candidate.memory_id.clone()));
    map.insert("revisionId".to_owned(), Value::String(candidate.revision_id.clone()));
    map.insert("objectId".to_owned(), Value::String(candidate.object_id.clone()));
    map.insert("facet".to_owned(), Value::String(candidate.facet.clone()));
    map.insert("kind".to_owned(), Value::String(candidate.kind.clone()));
    map.insert("authority".to_owned(), Value::String(candidate.authority.as_str().to_owned()));
    map.insert("rank".to_owned(), Value::from(candidate.rank));
    map.insert("conflict".to_owned(), Value::Bool(candidate.conflict));
    map.insert("observedAt".to_owned(), Value::from(candidate.observed_at));
    if let Some(refs) = &candidate.source_refs {
        map.insert(
            "sourceRefs".to_owned(),
            Value::Array(refs.iter().cloned().map(Value::String).collect()),
        );
    }
    if let Some(signals) = &candidate.signals {
        map.insert("signals".to_owned(), signals_to_json(signals));
    }
    map
}

/// 输出与参照 `Frame` 同名的 camelCase JSON（用于插件记录与 trace）。
pub fn frame_to_json(frame: &Frame) -> Value {
    let activated: Vec<Value> = frame
        .activated
        .iter()
        .map(|item| {
            let mut map = candidate_fields(&item.candidate);
            map.insert("fourDepth".to_owned(), four_depth_to_json(&item.four_depth));
            Value::Object(map)
        })
        .collect();
    let omitted: Vec<Value> = frame
        .omitted
        .iter()
        .map(|item| {
            json!({
                "memoryId": item.memory_id,
                "objectId": item.object_id,
                "facet": item.facet,
                "reason": item.reason.as_str(),
            })
        })
        .collect();
    let open_loops: Vec<Value> = frame
        .open_loops
        .iter()
        .map(|item| {
            json!({
                "memoryId": item.memory_id,
                "objectId": item.object_id,
                "facet": item.facet,
                "reason": item.reason.as_str(),
            })
        })
        .collect();
    json!({
        "version": frame.version,
        "viewId": frame.view_id,
        "turn": frame.turn,
        "step": frame.step,
        "at": frame.at,
        "scope": {
            "tenantId": frame.scope.tenant_id,
            "workspaceId": frame.scope.workspace_id,
            "ownerId": frame.scope.owner_id,
        },
        "situation": {
            "terms": frame.situation.terms,
            "categorySkeleton": frame.situation.category_skeleton,
            "depth": frame.situation.depth,
        },
        "activated": activated,
        "omitted": omitted,
        "omittedCount": frame.omitted_count,
        "openLoops": open_loops,
        "missingness": {
            "evaluated": frame.missingness.evaluated,
            "unknownTerms": frame.missingness.unknown_terms,
            "reason": frame.missingness.reason.as_str(),
        },
        "action": {
            "kind": frame.action.kind.as_str(),
            "reason": frame.action.reason.as_str(),
            "coverage": {
                "terms": frame.action.coverage.terms,
                "covered": frame.action.coverage.covered,
                "ratio": frame.action.coverage.ratio,
            },
        },
        "budget": {
            "maxActivated": frame.budget.max_activated,
            "maxOmitted": frame.budget.max_omitted,
            "maxCategoryRoots": frame.budget.max_category_roots,
        },
        "capabilities": {
            "substrate": frame.capabilities.substrate.as_str(),
            "writeGate": frame.capabilities.write_gate.as_str(),
            "closure": frame.capabilities.closure.as_str(),
        },
    })
}
