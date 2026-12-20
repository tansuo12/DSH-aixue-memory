// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 动态对象向量（2C 读侧）：按 `asOf` 从不可变 revision 账本派生 measure 历史与
//! 按 knower/scale/referenceFrame 隔离的 score 轨道；分布永不跨轨道混合。
//!
//! 语义对照 `dao-memory/src/object-vector.ts`。

use std::collections::{BTreeMap, HashSet};

use dao_core::cold::js_number_to_string;
use dao_core::ledger::{
    AuthorityTier, Confidence, Disagreement, FacetValue, MeasureSource, RecordKind,
    RevisionRecord, Scope,
};

use crate::error::MemoryResult;
use crate::working_memory::WorkingMemoryFocus;

/// 账本读侧返回的一条对象当前记忆。
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectMemoryView {
    pub memory_id: String,
    pub revision: RevisionRecord,
    pub conflict: bool,
}

/// 对象向量读所需的账本表面。
pub trait ObjectVectorStore {
    fn read_object(
        &self,
        scope: &Scope,
        subject_id: &str,
        as_of: Option<i64>,
    ) -> MemoryResult<Vec<ObjectMemoryView>>;

    fn read_history(&self, scope: &Scope, memory_id: &str) -> MemoryResult<Vec<RevisionRecord>>;
}

/// 一条 measured 观察。
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectMeasureObservation {
    pub revision_id: String,
    pub memory_id: String,
    pub facet_id: String,
    pub measure: String,
    pub value: f64,
    pub unit: String,
    pub observed_at: i64,
    pub recorded_at: i64,
    pub authority: AuthorityTier,
    pub source_refs: Vec<String>,
    pub confidence: Option<Confidence>,
    pub valid_from: Option<i64>,
    pub valid_to: Option<i64>,
    pub expires_at: Option<i64>,
    pub fusion_policy_version: Option<String>,
    pub scale_version: Option<String>,
    pub sources: Option<Vec<MeasureSource>>,
    pub disagreement: Option<Disagreement>,
    pub minority_views: Option<Vec<MeasureSource>>,
}

/// 一条 measure 当前值与完整历史。
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectMeasureTrack {
    pub facet_id: String,
    pub measure: String,
    pub currents: Vec<ObjectMeasureObservation>,
    pub history: Vec<ObjectMeasureObservation>,
}

/// 一个 knower 在一条 scale/referenceFrame 下的 score 观察。
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectScoreObservation {
    pub revision_id: String,
    pub memory_id: String,
    pub facet_id: String,
    pub score: f64,
    pub knower_id: String,
    pub knower_type: Option<String>,
    pub scale_version: String,
    pub reference_frame: Option<String>,
    pub observed_at: i64,
    pub computed_at: Option<i64>,
    pub recorded_at: i64,
    pub change_reason: String,
    pub authority: AuthorityTier,
    pub source_refs: Vec<String>,
    pub confidence: Option<Confidence>,
}

/// 一条 score 轨道的分布。
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectScoreDistribution {
    pub count: usize,
    pub mean: f64,
    pub std_dev: f64,
    pub min: f64,
    pub max: f64,
    pub p25: f64,
    pub median: f64,
    pub p75: f64,
    pub updated_at: i64,
}

/// 一个 knower 的 score 轨道。
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectScoreTrack {
    pub facet_id: String,
    pub knower_id: String,
    pub knower_type: Option<String>,
    pub scale_version: String,
    pub reference_frame: Option<String>,
    pub currents: Vec<ObjectScoreObservation>,
    pub history: Vec<ObjectScoreObservation>,
    pub distribution: ObjectScoreDistribution,
}

/// 一个 facet 的动态属性向量。
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectFacetVector {
    pub facet_id: String,
    pub object_type: Option<String>,
    pub space: Option<String>,
    pub conflicts: bool,
    pub currents: Vec<RevisionRecord>,
    pub history: Vec<RevisionRecord>,
    pub measures: Vec<ObjectMeasureTrack>,
    pub scores: Vec<ObjectScoreTrack>,
}

/// 一个对象在某一时刻的动态向量。
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectVectorView {
    pub subject_id: String,
    pub as_of: i64,
    pub computed_at: i64,
    pub facets: Vec<ObjectFacetVector>,
    pub conflict_facets: Vec<String>,
}

fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn compare_revisions(left: &RevisionRecord, right: &RevisionRecord) -> std::cmp::Ordering {
    left.observed_at
        .cmp(&right.observed_at)
        .then(left.recorded_at.cmp(&right.recorded_at))
        .then(left.revision_id.cmp(&right.revision_id))
}

fn dedupe_revisions(revisions: Vec<RevisionRecord>) -> Vec<RevisionRecord> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for revision in revisions {
        if seen.insert(revision.revision_id.clone()) {
            out.push(revision);
        }
    }
    out
}

fn measure_observation(revision: &RevisionRecord) -> Option<ObjectMeasureObservation> {
    if revision.kind != RecordKind::Measure {
        return None;
    }
    let FacetValue::Number { number, unit } = &revision.value else {
        return None;
    };
    Some(ObjectMeasureObservation {
        revision_id: revision.revision_id.clone(),
        memory_id: revision.memory_id.clone(),
        facet_id: revision.facet_id.clone(),
        measure: revision
            .comparability_key
            .clone()
            .unwrap_or_else(|| "measure".to_owned()),
        value: *number,
        unit: unit.clone(),
        observed_at: revision.observed_at,
        recorded_at: revision.recorded_at,
        authority: revision.authority,
        source_refs: revision.source_refs.clone(),
        confidence: revision.confidence.clone(),
        valid_from: revision.valid_from,
        valid_to: revision.valid_to,
        expires_at: revision.expires_at,
        fusion_policy_version: revision.fusion_policy_version.clone(),
        scale_version: revision.scale_version.clone(),
        sources: revision.sources.clone(),
        disagreement: revision.disagreement.clone(),
        minority_views: revision.minority_views.clone(),
    })
}

fn score_observation(revision: &RevisionRecord) -> Option<ObjectScoreObservation> {
    if revision.kind != RecordKind::Score {
        return None;
    }
    let FacetValue::Number { number, .. } = &revision.value else {
        return None;
    };
    let knower = revision.knower.as_ref();
    Some(ObjectScoreObservation {
        revision_id: revision.revision_id.clone(),
        memory_id: revision.memory_id.clone(),
        facet_id: revision.facet_id.clone(),
        score: *number,
        knower_id: knower
            .map(|item| item.knower_id.clone())
            .unwrap_or_else(|| "unknown".to_owned()),
        knower_type: knower.map(|item| item.knower_type.as_str().to_owned()),
        scale_version: knower
            .and_then(|item| item.scale_version.clone())
            .unwrap_or_else(|| "unknown".to_owned()),
        reference_frame: knower.and_then(|item| item.reference_frame.clone()),
        observed_at: revision.observed_at,
        computed_at: revision.computed_at,
        recorded_at: revision.recorded_at,
        change_reason: revision.change_reason.clone(),
        authority: revision.authority,
        source_refs: revision.source_refs.clone(),
        confidence: revision.confidence.clone(),
    })
}

fn sort_by_observation<T: HasObservation>(items: &mut [T]) {
    items.sort_by(|left, right| {
        left.observed_at()
            .cmp(&right.observed_at())
            .then(left.recorded_at().cmp(&right.recorded_at()))
            .then(left.revision_id().cmp(right.revision_id()))
    });
}

trait HasObservation {
    fn observed_at(&self) -> i64;
    fn recorded_at(&self) -> i64;
    fn revision_id(&self) -> &str;
}

impl HasObservation for ObjectMeasureObservation {
    fn observed_at(&self) -> i64 {
        self.observed_at
    }
    fn recorded_at(&self) -> i64 {
        self.recorded_at
    }
    fn revision_id(&self) -> &str {
        &self.revision_id
    }
}

impl HasObservation for ObjectScoreObservation {
    fn observed_at(&self) -> i64 {
        self.observed_at
    }
    fn recorded_at(&self) -> i64 {
        self.recorded_at
    }
    fn revision_id(&self) -> &str {
        &self.revision_id
    }
}

fn quantile(sorted: &[f64], fraction: f64) -> f64 {
    let position = (sorted.len() - 1) as f64 * fraction;
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    let low = sorted[lower];
    let high = sorted.get(upper).copied().unwrap_or(low);
    low + (high - low) * (position - lower as f64)
}

fn score_distribution(
    history: &[ObjectScoreObservation],
    updated_at: i64,
) -> ObjectScoreDistribution {
    let mut scores: Vec<f64> = history.iter().map(|item| item.score).collect();
    scores.sort_by(|left, right| left.total_cmp(right));
    if scores.is_empty() {
        return ObjectScoreDistribution {
            count: 0,
            mean: 0.0,
            std_dev: 0.0,
            min: 0.0,
            max: 0.0,
            p25: 0.0,
            median: 0.0,
            p75: 0.0,
            updated_at,
        };
    }
    let count = scores.len() as f64;
    let mean = scores.iter().sum::<f64>() / count;
    let variance = scores
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / count;
    ObjectScoreDistribution {
        count: scores.len(),
        mean,
        std_dev: variance.sqrt(),
        min: scores[0],
        max: scores[scores.len() - 1],
        p25: quantile(&scores, 0.25),
        median: quantile(&scores, 0.5),
        p75: quantile(&scores, 0.75),
        updated_at,
    }
}

fn build_measure_tracks(
    facet_id: &str,
    history: &[RevisionRecord],
    currents: &[RevisionRecord],
) -> Vec<ObjectMeasureTrack> {
    let mut tracks: BTreeMap<String, (Vec<ObjectMeasureObservation>, Vec<ObjectMeasureObservation>)> =
        BTreeMap::new();
    for revision in history {
        if let Some(observation) = measure_observation(revision) {
            let entry = tracks
                .entry(observation.measure.clone())
                .or_insert_with(|| (Vec::new(), Vec::new()));
            entry.0.push(observation);
        }
    }
    for revision in currents {
        if let Some(observation) = measure_observation(revision) {
            let entry = tracks
                .entry(observation.measure.clone())
                .or_insert_with(|| (Vec::new(), Vec::new()));
            entry.1.push(observation);
        }
    }
    tracks
        .into_iter()
        .map(|(measure, (mut history, mut currents))| {
            sort_by_observation(&mut history);
            sort_by_observation(&mut currents);
            ObjectMeasureTrack {
                facet_id: facet_id.to_owned(),
                measure,
                currents,
                history,
            }
        })
        .collect()
}

fn build_score_tracks(
    facet_id: &str,
    history: &[RevisionRecord],
    currents: &[RevisionRecord],
    computed_at: i64,
) -> Vec<ObjectScoreTrack> {
    struct Track {
        knower_id: String,
        knower_type: Option<String>,
        scale_version: String,
        reference_frame: Option<String>,
        history: Vec<ObjectScoreObservation>,
        current: Vec<ObjectScoreObservation>,
    }
    let mut tracks: BTreeMap<String, Track> = BTreeMap::new();
    let mut add = |revision: &RevisionRecord, to_current: bool| {
        let Some(observation) = score_observation(revision) else {
            return;
        };
        let key = format!(
            "{}\u{0000}{}\u{0000}{}",
            observation.knower_id,
            observation.scale_version,
            observation.reference_frame.clone().unwrap_or_default()
        );
        let track = tracks.entry(key).or_insert_with(|| Track {
            knower_id: observation.knower_id.clone(),
            knower_type: observation.knower_type.clone(),
            scale_version: observation.scale_version.clone(),
            reference_frame: observation.reference_frame.clone(),
            history: Vec::new(),
            current: Vec::new(),
        });
        if to_current {
            track.current.push(observation.clone());
        }
        if !track
            .history
            .iter()
            .any(|existing| existing.revision_id == observation.revision_id)
        {
            track.history.push(observation);
        }
    };
    for revision in history {
        add(revision, false);
    }
    for revision in currents {
        add(revision, true);
    }
    let mut out: Vec<ObjectScoreTrack> = tracks
        .into_values()
        .map(|track| {
            let mut currents = track.current;
            let mut history = track.history;
            sort_by_observation(&mut currents);
            sort_by_observation(&mut history);
            let distribution = score_distribution(&history, computed_at);
            ObjectScoreTrack {
                facet_id: facet_id.to_owned(),
                knower_id: track.knower_id,
                knower_type: track.knower_type,
                scale_version: track.scale_version,
                reference_frame: track.reference_frame,
                currents,
                history,
                distribution,
            }
        })
        .collect();
    out.sort_by(|left, right| {
        left.knower_id
            .cmp(&right.knower_id)
            .then(left.scale_version.cmp(&right.scale_version))
            .then(
                left.reference_frame
                    .as_deref()
                    .unwrap_or("")
                    .cmp(right.reference_frame.as_deref().unwrap_or("")),
            )
    });
    out
}

fn current_conflict_key(revision: &RevisionRecord) -> String {
    if revision.kind != RecordKind::Score {
        return revision.facet_id.clone();
    }
    let knower = revision.knower.as_ref();
    format!(
        "{}\u{0000}score\u{0000}{}\u{0000}{}\u{0000}{}\u{0000}{}",
        revision.facet_id,
        knower.map(|item| item.knower_id.as_str()).unwrap_or(""),
        knower
            .map(|item| item.knower_type.as_str())
            .unwrap_or(""),
        knower
            .and_then(|item| item.scale_version.as_deref())
            .unwrap_or(""),
        knower
            .and_then(|item| item.reference_frame.as_deref())
            .unwrap_or(""),
    )
}

fn has_conflicts(currents: &[RevisionRecord]) -> bool {
    let mut seen = HashSet::new();
    for revision in currents {
        let key = current_conflict_key(revision);
        if !seen.insert(key) {
            return true;
        }
    }
    false
}

/// 读取一个对象在某一时刻的动态 2C 向量。
pub fn read_object_vector(
    store: &dyn ObjectVectorStore,
    scope: &Scope,
    subject_id: &str,
    as_of: Option<i64>,
) -> MemoryResult<ObjectVectorView> {
    let at = as_of.unwrap_or_else(system_now_ms);
    let computed_at = system_now_ms();
    let current = store.read_object(scope, subject_id, Some(at))?;
    struct FacetEntry {
        currents: Vec<RevisionRecord>,
        histories: Vec<RevisionRecord>,
        object_type: Option<String>,
        space: Option<String>,
    }
    let mut facets: BTreeMap<String, FacetEntry> = BTreeMap::new();
    for memory in current {
        let facet_id = memory.revision.facet_id.clone();
        let entry = facets.entry(facet_id).or_insert_with(|| FacetEntry {
            currents: Vec::new(),
            histories: Vec::new(),
            object_type: None,
            space: None,
        });
        entry.currents.push(memory.revision.clone());
        if entry.object_type.is_none() && memory.revision.object_type.is_some() {
            entry.object_type = memory.revision.object_type.clone();
        }
        if entry.space.is_none() && memory.revision.space.is_some() {
            entry.space = memory.revision.space.clone();
        }
        let history = store.read_history(scope, &memory.memory_id)?;
        for revision in history {
            if revision.observed_at > at {
                continue;
            }
            if !entry
                .histories
                .iter()
                .any(|existing| existing.revision_id == revision.revision_id)
            {
                entry.histories.push(revision);
            }
        }
    }
    let vectors: Vec<ObjectFacetVector> = facets
        .into_iter()
        .map(|(facet_id, entry)| {
            let mut currents = dedupe_revisions(entry.currents);
            currents.sort_by(compare_revisions);
            let mut history = dedupe_revisions(entry.histories);
            history.sort_by(compare_revisions);
            let conflicts = has_conflicts(&currents);
            let measures = build_measure_tracks(&facet_id, &history, &currents);
            let scores = build_score_tracks(&facet_id, &history, &currents, computed_at);
            ObjectFacetVector {
                facet_id,
                object_type: entry.object_type,
                space: entry.space,
                conflicts,
                currents,
                history,
                measures,
                scores,
            }
        })
        .collect();
    let conflict_facets = vectors
        .iter()
        .filter(|facet| facet.conflicts)
        .map(|facet| facet.facet_id.clone())
        .collect();
    Ok(ObjectVectorView {
        subject_id: subject_id.to_owned(),
        as_of: at,
        computed_at,
        facets: vectors,
        conflict_facets,
    })
}

/// 从对象向量派生工作记忆 Focus 摘要（有界模型可见文本）。
pub fn working_memory_focus_from_vector(
    view: &ObjectVectorView,
    captured_at: i64,
) -> Option<WorkingMemoryFocus> {
    let mut lines = Vec::new();
    for facet in &view.facets {
        let mut parts = Vec::new();
        for measure in &facet.measures {
            for current in &measure.currents {
                parts.push(format!(
                    "{}={} {} [{}{}]",
                    measure.measure,
                    js_number_to_string(current.value),
                    current.unit,
                    current.authority.as_str(),
                    if facet.conflicts { " conflict" } else { "" }
                ));
            }
        }
        for score in &facet.scores {
            for current in &score.currents {
                let frame = score
                    .reference_frame
                    .as_ref()
                    .map(|value| format!("/{value}"))
                    .unwrap_or_default();
                parts.push(format!(
                    "{} score={} ({}{}; mean={}, n={})",
                    score.knower_id,
                    js_number_to_string(current.score),
                    score.scale_version,
                    frame,
                    js_number_to_string(score.distribution.mean),
                    score.distribution.count
                ));
            }
        }
        if !parts.is_empty() {
            lines.push(format!("{}: {}", facet.facet_id, parts.join("; ")));
        }
    }
    if lines.is_empty() {
        return None;
    }
    Some(WorkingMemoryFocus {
        subject_id: view.subject_id.clone(),
        as_of: view.as_of,
        captured_at,
        summary: lines.join("\n"),
    })
}
