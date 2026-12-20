// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! P2 运行时：可选启用的上下文/语义树、2C 表、认知画像、梦沙盒与反馈门控；
//! 拥有可变快照、原子文件持久化、记忆派生刷新、注意力重排与背景维护。
//!
//! 语义对照 `dao-memory/src/p2-runtime.ts`。

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use dao_core::cold::{js_number_to_string, sha256_hex, utf16_prefix};
use dao_core::ledger::{
    AuthorityTier, FacetValue, RevisionRecord, Scope,
};
use serde_json::{Map, Value, json};

use crate::error::{MemoryError, MemoryResult};
use crate::idgen::random_uuid;
use crate::object_vector::{
    ObjectVectorStore, ObjectVectorView, read_object_vector,
};
use crate::p2_terminal::{
    CognitionDecisionStep, CognitionProfile, ContextExpansion, ContextNodeKind, ContextTreeNode,
    ContextTreeRecord, DreamDecision, DreamProposal, DreamSandbox, DreamStatus, ExperienceFeedback,
    ExperienceFeedbackKind, FiveFactorInput, FiveFactorWeights, MeasureKvRow, P2RunOutcome,
    P2TaskKind, P2TaskFailure, PprEdge, PprGraph, PprOptions, RecallMode, ScoreChangeReason,
    ScoreDistributionRow, ScoreHistoryRow, SemanticTreeInput, SemanticTreeNode, TwoCTables,
    append_score_history, build_context_tree, build_semantic_tree, compute_five_factor_gravity,
    compute_usage_ppr, context_node_to_json, create_dream_sandbox, decide_dream as decide_dream_sandbox,
    expand_context_node, navigate_semantic_tree, project_cognition_profile, propose_dream as propose_dream_sandbox,
    recallable_dreams, recency_factor, recompute_score_distribution, semantic_node_to_json,
    should_apply_feedback, two_c_measure_key, two_c_score_key, upsert_measure_kv,
};
use crate::types::{AwakenedItem, WakeTrigger};
use crate::wake_event::terms_from_text;

const MAX_DECISIONS: usize = 256;
const MAX_FEEDBACK: usize = 256;
const MAX_APPLIED_KEYS: usize = 256;
const MAX_RELATED_CHILDREN: usize = 3;
const MAX_SEGMENT_CHILDREN: usize = 4;
const MAX_TRIGGER_TERMS: usize = 16;

fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// 持久 P2 快照。
#[derive(Debug, Clone, PartialEq)]
pub struct P2StateSnapshot {
    pub version: i64,
    pub context_tree: Vec<ContextTreeNode>,
    pub semantic_tree: Vec<SemanticTreeNode>,
    pub tables: TwoCTables,
    pub cognition: P2CognitionState,
    pub dreams: DreamSandbox,
}

/// 快照内的认知状态。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct P2CognitionState {
    pub profiles: Vec<CognitionProfile>,
    pub decisions: Vec<CognitionDecisionStep>,
    pub feedback: Vec<ExperienceFeedback>,
    pub feedback_applied_at: std::collections::BTreeMap<String, i64>,
    pub applied_feedback_keys: Vec<String>,
}

/// 可计数运行时状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct P2Status {
    pub context_nodes: usize,
    pub semantic_nodes: usize,
    pub measures: usize,
    pub score_history: usize,
    pub score_distributions: usize,
    pub cognition_profiles: usize,
    pub decision_steps: usize,
    pub feedback: usize,
    pub pending_dreams: usize,
    pub approved_dreams: usize,
}

/// 持久快照存储。
pub trait P2StateStore {
    fn load(&self) -> MemoryResult<Option<Value>>;
    fn save(&self, snapshot: &Value) -> MemoryResult<()>;
}

/// 原子 JSON 文件快照存储：缺失为 `None`，损坏显式报错。
#[derive(Debug, Clone)]
pub struct FileP2StateStore {
    path: std::path::PathBuf,
}

impl FileP2StateStore {
    pub fn new(path: impl Into<std::path::PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

impl P2StateStore for FileP2StateStore {
    fn load(&self) -> MemoryResult<Option<Value>> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(MemoryError::store_quarantined(format!(
                    "dao-memory: failed to read P2 snapshot at {}: {error}",
                    self.path.display()
                )));
            }
        };
        let parsed: Value = serde_json::from_str(&text).map_err(|error| {
            MemoryError::store_quarantined(format!(
                "dao-memory: P2 snapshot file {} is not valid JSON: {error}",
                self.path.display()
            ))
        })?;
        Ok(Some(parsed))
    }

    fn save(&self, snapshot: &Value) -> MemoryResult<()> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|error| {
                MemoryError::store_quarantined(format!(
                    "dao-memory: failed to save P2 snapshot at {}: {error}",
                    self.path.display()
                ))
            })?;
        }
        let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temporary = format!(
            "{}.tmp-{}-{sequence}",
            self.path.display(),
            std::process::id()
        );
        let text = format!(
            "{}\n",
            serde_json::to_string_pretty(snapshot).map_err(|error| {
                MemoryError::store_quarantined(format!(
                    "dao-memory: failed to serialize P2 snapshot: {error}"
                ))
            })?
        );
        fs::write(&temporary, text).map_err(|error| {
            MemoryError::store_quarantined(format!(
                "dao-memory: failed to save P2 snapshot at {}: {error}",
                self.path.display()
            ))
        })?;
        if let Err(error) = fs::rename(&temporary, &self.path) {
            let _ = fs::remove_file(&temporary);
            return Err(MemoryError::store_quarantined(format!(
                "dao-memory: failed to save P2 snapshot at {}: {error}",
                self.path.display()
            )));
        }
        Ok(())
    }
}

/// 创建原子 JSON 文件快照存储。
pub fn create_file_p2_state_store(path: impl Into<std::path::PathBuf>) -> FileP2StateStore {
    FileP2StateStore::new(path)
}

/// 创建空 P2 快照。
pub fn create_empty_p2_state() -> P2StateSnapshot {
    P2StateSnapshot {
        version: 1,
        context_tree: Vec::new(),
        semantic_tree: Vec::new(),
        tables: TwoCTables::default(),
        cognition: P2CognitionState::default(),
        dreams: create_dream_sandbox(),
    }
}

/// 一条活跃记忆。
#[derive(Debug, Clone, PartialEq)]
pub struct P2ActiveMemory {
    pub root_memory_id: String,
    pub revision: RevisionRecord,
}

/// P2 运行时读取的最小存储表面。
pub trait P2MemoryStore {
    fn query_hot(
        &self,
        scope: &Scope,
        subject_id: Option<&str>,
        limit: usize,
    ) -> MemoryResult<Vec<P2ActiveMemory>>;

    fn read_history(&self, scope: &Scope, memory_id: &str) -> MemoryResult<Vec<RevisionRecord>>;
}

/// 创建 P2 运行时的选项。
#[derive(Clone)]
pub struct P2RuntimeOptions {
    pub store: Option<Arc<dyn P2MemoryStore>>,
    pub vector_store: Option<Arc<dyn ObjectVectorStore>>,
    pub scope: Option<Scope>,
    pub max_memories: usize,
    pub half_life_ms: f64,
    pub weights: FiveFactorWeights,
    pub ppr_damping: f64,
    pub ppr_reverse_weight: f64,
    pub dream_enabled: bool,
    pub usage_count: Option<Arc<dyn Fn(&str, &str) -> f64>>,
    pub state_store: Option<Arc<dyn P2StateStore>>,
}

impl Default for P2RuntimeOptions {
    fn default() -> Self {
        Self {
            store: None,
            vector_store: None,
            scope: None,
            max_memories: 128,
            half_life_ms: 2_592_000_000.0,
            weights: crate::p2_terminal::DEFAULT_FIVE_FACTOR_WEIGHTS,
            ppr_damping: 0.85,
            ppr_reverse_weight: 0.5,
            dream_enabled: true,
            usage_count: None,
            state_store: None,
        }
    }
}

/// 一次梦提案输入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeDreamInput {
    pub summary: String,
    pub source_revisions: Vec<String>,
    pub created_at: Option<i64>,
}

struct ActiveMemory {
    memory_id: String,
    revision: RevisionRecord,
    history: Vec<RevisionRecord>,
}

fn preview_of(value: &FacetValue) -> String {
    let formatted = match value {
        FacetValue::Text { text } => text.clone(),
        FacetValue::Number { number, unit } => {
            format!("{} {unit}", js_number_to_string(*number))
        }
        FacetValue::Boolean { boolean } => boolean.to_string(),
        FacetValue::Enum { value } => value.clone(),
        FacetValue::Ref { reference } => format!("ref:{reference}"),
    };
    let mut collapsed = String::with_capacity(formatted.len());
    let mut in_space = false;
    for ch in formatted.chars() {
        if ch.is_whitespace() {
            if !in_space {
                collapsed.push(' ');
                in_space = true;
            }
        } else {
            collapsed.push(ch);
            in_space = false;
        }
    }
    utf16_prefix(&collapsed, 120).to_owned()
}

fn trigger_terms_of(parts: &[&str]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut unique = Vec::new();
    for part in parts {
        let trimmed = part.trim();
        if !trimmed.is_empty() {
            let lowered = trimmed.to_lowercase();
            if seen.insert(lowered.clone()) {
                unique.push(lowered);
            }
        }
        for term in terms_from_text(part) {
            if seen.insert(term.clone()) {
                unique.push(term);
            }
        }
        if unique.len() >= MAX_TRIGGER_TERMS {
            break;
        }
    }
    unique.truncate(MAX_TRIGGER_TERMS);
    unique
}

fn score_change_reason_of(reason: &str) -> ScoreChangeReason {
    ScoreChangeReason::parse(reason).unwrap_or(ScoreChangeReason::NewObservation)
}

fn read_vectors(
    vector_store: Option<&dyn ObjectVectorStore>,
    scope: Option<&Scope>,
    subjects: &[String],
    now: i64,
) -> Vec<(String, ObjectVectorView)> {
    let mut vectors = Vec::new();
    let (Some(store), Some(scope)) = (vector_store, scope) else {
        return vectors;
    };
    for subject_id in subjects {
        if let Ok(view) = read_object_vector(store, scope, subject_id, Some(now)) {
            vectors.push((subject_id.clone(), view));
        }
    }
    vectors
}

fn build_two_c_tables(vectors: &[(String, ObjectVectorView)], now: i64) -> TwoCTables {
    let mut tables = TwoCTables::default();
    for (subject_id, vector) in vectors {
        for facet in &vector.facets {
            for measure in &facet.measures {
                for current in &measure.currents {
                    let row = MeasureKvRow {
                        key: two_c_measure_key(
                            subject_id,
                            &facet.facet_id,
                            &measure.measure,
                            Some(&current.revision_id),
                        ),
                        subject_id: subject_id.clone(),
                        facet_id: facet.facet_id.clone(),
                        value: current.value,
                        unit: current.unit.clone(),
                        observed_at: current.observed_at,
                        authority: current.authority.as_str().to_owned(),
                        source_refs: current.source_refs.clone(),
                        memory_id: Some(current.memory_id.clone()),
                        revision_id: Some(current.revision_id.clone()),
                    };
                    tables = upsert_measure_kv(&tables, row);
                }
            }
            for track in &facet.scores {
                let key = two_c_score_key(
                    subject_id,
                    &facet.facet_id,
                    &track.knower_id,
                    &track.scale_version,
                    track.reference_frame.as_deref().unwrap_or(""),
                );
                for observation in &track.history {
                    let row = ScoreHistoryRow {
                        key: key.clone(),
                        score: observation.score,
                        scale_version: track.scale_version.clone(),
                        computed_at: observation.computed_at.unwrap_or(observation.observed_at),
                        change_reason: score_change_reason_of(&observation.change_reason),
                        knower_id: Some(track.knower_id.clone()),
                        knower_type: track.knower_type.clone(),
                        reference_frame: track.reference_frame.clone(),
                        memory_id: Some(observation.memory_id.clone()),
                        revision_id: Some(observation.revision_id.clone()),
                        authority: Some(observation.authority.as_str().to_owned()),
                        source_refs: Some(observation.source_refs.clone()),
                    };
                    tables = append_score_history(&tables, row);
                }
            }
        }
    }
    let mut seen = HashSet::new();
    let keys: Vec<String> = tables
        .score_history
        .iter()
        .map(|row| row.key.clone())
        .filter(|key| seen.insert(key.clone()))
        .collect();
    for key in keys {
        tables = recompute_score_distribution(&tables, &key, now);
    }
    tables
}

fn source_trust_of(authority: &str) -> f64 {
    match authority {
        "authoritative" => 1.0,
        "inferred" => 0.6,
        "derived" => 0.3,
        _ => 0.0,
    }
}

fn same_profiles(left: &[CognitionProfile], right: &[CognitionProfile]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter().zip(right.iter()).all(|(profile, other)| {
        other.subject_id == profile.subject_id
            && other.facet_count == profile.facet_count
            && other.facets == profile.facets
    })
}

fn unit(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// 可变的 P2 运行时。
pub struct P2Runtime {
    options: P2RuntimeOptions,
    snapshot: P2StateSnapshot,
    last_refresh_at: i64,
    last_persisted: String,
}

impl P2Runtime {
    pub fn dream_enabled(&self) -> bool {
        self.options.dream_enabled
    }

    pub fn state(&self) -> &P2StateSnapshot {
        &self.snapshot
    }

    pub fn status(&self) -> P2Status {
        let approved_dreams = if self.options.dream_enabled {
            self.snapshot
                .dreams
                .proposals
                .iter()
                .filter(|item| item.status == DreamStatus::Approved)
                .count()
        } else {
            0
        };
        P2Status {
            context_nodes: self.snapshot.context_tree.len(),
            semantic_nodes: self.snapshot.semantic_tree.len(),
            measures: self.snapshot.tables.measures.len(),
            score_history: self.snapshot.tables.score_history.len(),
            score_distributions: self.snapshot.tables.score_distributions.len(),
            cognition_profiles: self.snapshot.cognition.profiles.len(),
            decision_steps: self.snapshot.cognition.decisions.len(),
            feedback: self.snapshot.cognition.feedback.len(),
            pending_dreams: self
                .snapshot
                .dreams
                .proposals
                .iter()
                .filter(|item| item.status == DreamStatus::PendingApproval)
                .count(),
            approved_dreams,
        }
    }

    fn persist(&mut self) -> MemoryResult<()> {
        let value = p2_state_to_json(&self.snapshot);
        let next = serde_json::to_string(&value).map_err(|error| {
            MemoryError::store_quarantined(format!("dao-memory: P2 snapshot serialize failed: {error}"))
        })?;
        if next == self.last_persisted {
            return Ok(());
        }
        if let Some(store) = &self.options.state_store {
            store.save(&value)?;
        }
        self.last_persisted = next;
        Ok(())
    }

    fn collect_active(&self) -> MemoryResult<Option<Vec<ActiveMemory>>> {
        let (Some(store), Some(scope)) = (&self.options.store, &self.options.scope) else {
            return Ok(None);
        };
        let listed = store
            .query_hot(scope, None, self.options.max_memories)
            .map_err(|error| {
                MemoryError::store_quarantined(format!(
                    "dao-memory: P2 refresh failed: {}",
                    error.code_str()
                ))
            })?;
        let mut entries = Vec::with_capacity(listed.len());
        for item in listed {
            let history = store
                .read_history(scope, &item.root_memory_id)
                .unwrap_or_else(|_| vec![item.revision.clone()]);
            entries.push(ActiveMemory {
                memory_id: item.root_memory_id,
                revision: item.revision,
                history,
            });
        }
        Ok(Some(entries))
    }

    fn profiles_of(
        vectors: &[(String, ObjectVectorView)],
        now: i64,
    ) -> Vec<CognitionProfile> {
        let mut profiles: Vec<CognitionProfile> = vectors
            .iter()
            .map(|(subject_id, vector)| {
                let facets: Vec<String> = vector
                    .facets
                    .iter()
                    .map(|facet| facet.facet_id.clone())
                    .collect();
                project_cognition_profile(subject_id, &facets, now)
            })
            .collect();
        profiles.sort_by(|left, right| left.subject_id.cmp(&right.subject_id));
        profiles
    }

    fn approved_dreams(&self) -> Vec<DreamProposal> {
        if self.options.dream_enabled {
            recallable_dreams(&self.snapshot.dreams)
        } else {
            Vec::new()
        }
    }

    /// 从活跃记忆重建树、2C 表与认知画像。
    pub fn refresh(&mut self, now: i64) -> MemoryResult<()> {
        let entries = self.collect_active()?;
        self.last_refresh_at = now;
        let Some(entries) = entries else {
            return Ok(());
        };
        let mut revision_to_memory: HashMap<String, String> = HashMap::new();
        let mut revision_ids: HashSet<String> = HashSet::new();
        let mut source_refs: HashSet<String> = HashSet::new();
        let mut subjects: Vec<String> = Vec::new();
        let mut subject_seen: HashSet<String> = HashSet::new();
        for entry in &entries {
            if subject_seen.insert(entry.revision.subject_id.clone()) {
                subjects.push(entry.revision.subject_id.clone());
            }
            for revision in &entry.history {
                revision_ids.insert(revision.revision_id.clone());
                revision_to_memory.insert(revision.revision_id.clone(), entry.memory_id.clone());
                for reference in &revision.source_refs {
                    source_refs.insert(reference.clone());
                }
            }
        }
        let memory_ids: HashSet<String> = entries.iter().map(|entry| entry.memory_id.clone()).collect();
        let approved = self.approved_dreams();
        let dream_ids: HashSet<String> = approved.iter().map(|item| item.proposal_id.clone()).collect();
        let pointer_exists = |pointer: &str| -> bool {
            if let Some(rest) = pointer.strip_prefix("memory:") {
                return memory_ids.contains(rest);
            }
            if let Some(rest) = pointer.strip_prefix("revision:") {
                return revision_ids.contains(rest);
            }
            if let Some(rest) = pointer.strip_prefix("source:") {
                return source_refs.contains(rest);
            }
            if let Some(rest) = pointer.strip_prefix("subject:") {
                return subject_seen.contains(rest);
            }
            if let Some(rest) = pointer.strip_prefix("dream:") {
                return dream_ids.contains(rest);
            }
            false
        };
        let mut records: Vec<ContextTreeRecord> = Vec::new();
        let mut semantic_inputs: Vec<SemanticTreeInput> = Vec::new();
        let mut semantic_roots: Vec<String> = Vec::new();
        for entry in &entries {
            let memory_id = &entry.memory_id;
            let revision = &entry.revision;
            let history = &entry.history;
            let preview = preview_of(&revision.value);
            let mut related: Vec<String> = Vec::new();
            for item in history {
                if let Some(refs) = &item.relation_refs {
                    for reference in refs {
                        if let Some(target) = revision_to_memory.get(reference)
                            && target != memory_id
                            && !related.contains(target)
                        {
                            related.push(target.clone());
                        }
                    }
                }
            }
            if related.is_empty() {
                for other in &entries {
                    if other.memory_id != *memory_id
                        && other.revision.subject_id == revision.subject_id
                        && !related.contains(&other.memory_id)
                    {
                        related.push(other.memory_id.clone());
                    }
                }
            }
            let related_ids: Vec<String> = related.into_iter().take(MAX_RELATED_CHILDREN).collect();
            records.push(ContextTreeRecord {
                id: format!("context:{memory_id}"),
                kind: ContextNodeKind::Summary,
                parent_id: None,
                summary: preview.clone(),
                pointer: format!("memory:{memory_id}"),
            });
            records.push(ContextTreeRecord {
                id: format!("evidence:{memory_id}"),
                kind: ContextNodeKind::Evidence,
                parent_id: Some(format!("context:{memory_id}")),
                summary: format!(
                    "{} revision(s), {} source ref(s)",
                    history.len(),
                    revision.source_refs.len()
                ),
                pointer: format!("revision:{}", revision.revision_id),
            });
            records.push(ContextTreeRecord {
                id: format!("trajectory:{memory_id}"),
                kind: ContextNodeKind::Trajectory,
                parent_id: Some(format!("context:{memory_id}")),
                summary: format!(
                    "{} revision(s) from {}",
                    history.len(),
                    history
                        .first()
                        .map(|item| item.revision_id.clone())
                        .unwrap_or_else(|| revision.revision_id.clone())
                ),
                pointer: format!("memory:{memory_id}"),
            });
            records.push(ContextTreeRecord {
                id: format!("related:{memory_id}"),
                kind: ContextNodeKind::Related,
                parent_id: Some(format!("context:{memory_id}")),
                summary: format!("{} related memory(ies)", related_ids.len()),
                pointer: format!("memory:{memory_id}"),
            });
            let mut refs_seen = HashSet::new();
            let mut refs: Vec<String> = Vec::new();
            for item in history {
                for reference in &item.source_refs {
                    if refs_seen.insert(reference.clone()) {
                        refs.push(reference.clone());
                    }
                }
            }
            for (index, reference) in refs.iter().take(MAX_SEGMENT_CHILDREN).enumerate() {
                records.push(ContextTreeRecord {
                    id: format!("segment:{memory_id}:{index}"),
                    kind: ContextNodeKind::EvidenceSegment,
                    parent_id: Some(format!("evidence:{memory_id}")),
                    summary: format!("source {}", utf16_prefix(reference, 96)),
                    pointer: format!("source:{reference}"),
                });
            }
            for target in &related_ids {
                let summary = entries
                    .iter()
                    .find(|item| item.memory_id == *target)
                    .map(|item| preview_of(&item.revision.value))
                    .unwrap_or_else(|| format!("related {target}"));
                records.push(ContextTreeRecord {
                    id: format!("related:{memory_id}:{target}"),
                    kind: ContextNodeKind::Summary,
                    parent_id: Some(format!("related:{memory_id}")),
                    summary,
                    pointer: format!("memory:{target}"),
                });
            }
            if !semantic_roots.contains(&revision.subject_id) {
                semantic_roots.push(revision.subject_id.clone());
            }
            semantic_inputs.push(SemanticTreeInput {
                id: format!("semantic:{memory_id}"),
                summary: preview.clone(),
                trigger_terms: trigger_terms_of(&[
                    revision.subject_id.as_str(),
                    revision.facet_id.as_str(),
                    preview.as_str(),
                ]),
                pointer: format!("memory:{memory_id}"),
                recall_mode: if revision.authority == AuthorityTier::Authoritative {
                    RecallMode::Preload
                } else {
                    RecallMode::Jit
                },
                authority_tier: revision.authority.as_str().to_owned(),
                parent_id: Some(format!("semantic-subject:{}", revision.subject_id)),
            });
        }
        let vectors = read_vectors(
            self.options.vector_store.as_deref(),
            self.options.scope.as_ref(),
            &subjects,
            now,
        );
        let tables = build_two_c_tables(&vectors, now);
        for subject_id in &semantic_roots {
            semantic_inputs.push(SemanticTreeInput {
                id: format!("semantic-subject:{subject_id}"),
                summary: format!("subject {subject_id}"),
                trigger_terms: trigger_terms_of(&[subject_id.as_str()]),
                pointer: format!("subject:{subject_id}"),
                recall_mode: RecallMode::Jit,
                authority_tier: "derived".to_owned(),
                parent_id: None,
            });
        }
        for dream in &approved {
            records.push(ContextTreeRecord {
                id: format!("dream-view:{}", dream.proposal_id),
                kind: ContextNodeKind::Related,
                parent_id: None,
                summary: utf16_prefix(&dream.summary, 120).to_owned(),
                pointer: format!("dream:{}", dream.proposal_id),
            });
            for (index, revision_id) in dream
                .source_revisions
                .iter()
                .take(MAX_SEGMENT_CHILDREN)
                .enumerate()
            {
                if !revision_ids.contains(revision_id) {
                    continue;
                }
                records.push(ContextTreeRecord {
                    id: format!("dream-source:{}:{index}", dream.proposal_id),
                    kind: ContextNodeKind::EvidenceSegment,
                    parent_id: Some(format!("dream-view:{}", dream.proposal_id)),
                    summary: format!("source revision {revision_id}"),
                    pointer: format!("revision:{revision_id}"),
                });
            }
            semantic_inputs.push(SemanticTreeInput {
                id: format!("semantic-dream:{}", dream.proposal_id),
                summary: utf16_prefix(&dream.summary, 120).to_owned(),
                trigger_terms: trigger_terms_of(&[dream.summary.as_str()]),
                pointer: format!("dream:{}", dream.proposal_id),
                recall_mode: RecallMode::Jit,
                authority_tier: "inferred".to_owned(),
                parent_id: None,
            });
        }
        let next_profiles = Self::profiles_of(&vectors, now);
        let profiles = if same_profiles(&self.snapshot.cognition.profiles, &next_profiles) {
            self.snapshot.cognition.profiles.clone()
        } else {
            next_profiles
        };
        let context_tree =
            build_context_tree(&records, &pointer_exists).map_err(MemoryError::store_quarantined)?;
        let semantic_tree = build_semantic_tree(&semantic_inputs, &pointer_exists)
            .map_err(MemoryError::store_quarantined)?;
        let cognition = P2CognitionState {
            profiles,
            ..self.snapshot.cognition.clone()
        };
        self.snapshot = P2StateSnapshot {
            version: 1,
            context_tree,
            semantic_tree,
            tables,
            cognition,
            dreams: self.snapshot.dreams.clone(),
        };
        self.persist()
    }

    /// 仅在超过 `max_age_ms` 时刷新。
    pub fn ensure_fresh(&mut self, now: i64, max_age_ms: i64) -> MemoryResult<()> {
        if self.last_refresh_at == 0 || max_age_ms <= 0 || now - self.last_refresh_at >= max_age_ms {
            self.refresh(now)?;
        }
        Ok(())
    }

    /// 重算全部 2C score 分布。
    pub fn recalc_distributions(&mut self, now: i64) -> MemoryResult<usize> {
        let mut keys: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        for row in &self.snapshot.tables.score_history {
            if seen.insert(row.key.clone()) {
                keys.push(row.key.clone());
            }
        }
        for row in &self.snapshot.tables.score_distributions {
            if seen.insert(row.key.clone()) {
                keys.push(row.key.clone());
            }
        }
        let mut tables = self.snapshot.tables.clone();
        for key in &keys {
            tables = recompute_score_distribution(&tables, key, now);
        }
        self.snapshot.tables = tables;
        self.persist()?;
        Ok(keys.len())
    }

    /// 只重建认知画像。
    pub fn update_cognition(&mut self, now: i64) -> MemoryResult<usize> {
        let Some(entries) = self.collect_active()? else {
            return Ok(0);
        };
        let mut subjects = Vec::new();
        let mut seen = HashSet::new();
        for entry in entries {
            if seen.insert(entry.revision.subject_id.clone()) {
                subjects.push(entry.revision.subject_id.clone());
            }
        }
        let vectors = read_vectors(
            self.options.vector_store.as_deref(),
            self.options.scope.as_ref(),
            &subjects,
            now,
        );
        let profiles = Self::profiles_of(&vectors, now);
        let count = profiles.len();
        self.snapshot.cognition.profiles = profiles;
        self.persist()?;
        Ok(count)
    }

    /// 应用受速率门控的反馈行一次。
    pub fn apply_feedback(&mut self, now: i64) -> MemoryResult<usize> {
        let mut applied_keys: Vec<String> = self.snapshot.cognition.applied_feedback_keys.clone();
        let mut applied_at = self.snapshot.cognition.feedback_applied_at.clone();
        let mut decisions = self.snapshot.cognition.decisions.clone();
        let mut applied = 0usize;
        for feedback in &self.snapshot.cognition.feedback {
            let gate_key = format!("{}\u{0000}{}", feedback.kind.as_str(), feedback.subject_id);
            let row_key = format!(
                "{gate_key}\u{0000}{}\u{0000}{}",
                feedback.created_at, feedback.body
            );
            if applied_keys.contains(&row_key) {
                continue;
            }
            if !should_apply_feedback(feedback.kind, applied_at.get(&gate_key).copied(), now) {
                continue;
            }
            applied_at.insert(gate_key, now);
            applied_keys.push(row_key);
            decisions.push(CognitionDecisionStep {
                decision_id: random_uuid(),
                subject_id: feedback.subject_id.clone(),
                action: format!("feedback:{}", feedback.kind.as_str()),
                evidence: vec![format!(
                    "feedback:{}:{}",
                    feedback.kind.as_str(),
                    feedback.subject_id
                )],
                at: now,
            });
            applied += 1;
        }
        if applied > 0 {
            if decisions.len() > MAX_DECISIONS {
                decisions.drain(0..decisions.len() - MAX_DECISIONS);
            }
            if applied_keys.len() > MAX_APPLIED_KEYS {
                applied_keys.drain(0..applied_keys.len() - MAX_APPLIED_KEYS);
            }
            self.snapshot.cognition.decisions = decisions;
            self.snapshot.cognition.feedback_applied_at = applied_at;
            self.snapshot.cognition.applied_feedback_keys = applied_keys;
            self.persist()?;
        }
        Ok(applied)
    }

    /// 按优先级执行五个 P2 背景任务；没有优雅冷维护时跳过迁移任务。
    pub fn run_background(
        &mut self,
        mut cold_maintain: Option<&mut dyn FnMut()>,
    ) -> P2RunOutcome {
        let mut tasks: Vec<crate::p2_terminal::P2Task> =
            crate::p2_terminal::P2_BACKGROUND_TASKS.to_vec();
        tasks.sort_by_key(|task| -task.priority);
        let mut ran = Vec::new();
        let mut skipped = Vec::new();
        let mut failed = Vec::new();
        let mut remaining = i64::MAX;
        for task in tasks {
            let available = !(task.kind == P2TaskKind::HotColdMigration && cold_maintain.is_none());
            if !available || task.budget_ms > remaining {
                skipped.push(task.kind);
                continue;
            }
            remaining -= task.budget_ms;
            let outcome: Result<(), String> = match task.kind {
                P2TaskKind::TreeRebuild => self.refresh(system_now_ms()).map_err(|e| e.to_string()),
                P2TaskKind::DistributionRecalc => self
                    .recalc_distributions(system_now_ms())
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                P2TaskKind::CalibrationUpdate => self
                    .update_cognition(system_now_ms())
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                P2TaskKind::FeedbackApply => self
                    .apply_feedback(system_now_ms())
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                P2TaskKind::HotColdMigration => {
                    if let Some(callback) = cold_maintain.as_deref_mut() {
                        callback();
                    }
                    Ok(())
                }
            };
            match outcome {
                Ok(()) => ran.push(task.kind),
                Err(error) => failed.push(P2TaskFailure {
                    kind: task.kind,
                    error: utf16_prefix(&error, 200).to_owned(),
                }),
            }
        }
        P2RunOutcome {
            ran,
            skipped,
            failed,
        }
    }

    /// 展开一个上下文节点。
    pub fn expand(&self, node_id: &str) -> Option<ContextExpansion> {
        expand_context_node(&self.snapshot.context_tree, node_id)
    }

    /// 按触发词选择已 ground 的语义树节点（默认上限 8）。
    pub fn navigate(&self, terms: &[String]) -> Vec<SemanticTreeNode> {
        navigate_semantic_tree(&self.snapshot.semantic_tree, terms, 8)
    }

    /// 用语义选择、usage 加权 PPR 与五因子重力重排唤醒项。
    pub fn rerank(
        &self,
        items: &[AwakenedItem],
        trigger: &WakeTrigger,
        now: i64,
    ) -> MemoryResult<Vec<AwakenedItem>> {
        if items.is_empty() {
            return Ok(Vec::new());
        }
        let selected = self.navigate(&trigger.event.terms);
        let selected_memory_ids: HashSet<String> = selected
            .iter()
            .filter_map(|node| node.pointer.strip_prefix("memory:").map(str::to_owned))
            .collect();
        let memory_nodes: Vec<&SemanticTreeNode> = self
            .snapshot
            .semantic_tree
            .iter()
            .filter(|node| node.pointer.starts_with("memory:"))
            .collect();
        let mut groups: std::collections::BTreeMap<String, Vec<String>> =
            std::collections::BTreeMap::new();
        for node in &memory_nodes {
            let parent = node.parent_id.clone().unwrap_or_default();
            if let Some(memory_id) = node.pointer.strip_prefix("memory:") {
                groups
                    .entry(parent)
                    .or_default()
                    .push(memory_id.to_owned());
            }
        }
        let mut edges = Vec::new();
        for group in groups.values() {
            for index in 1..group.len() {
                edges.push(PprEdge {
                    from: group[index - 1].clone(),
                    to: group[index].clone(),
                    weight: Some(1.0),
                });
            }
        }
        let mut usage = std::collections::BTreeMap::new();
        for item in items {
            let count = self
                .options
                .usage_count
                .as_ref()
                .map(|callback| callback(item.object_id.as_str(), item.facet.as_str()))
                .unwrap_or(0.0);
            usage.insert(item.memory_id.clone(), count.max(0.0));
        }
        let ranks = compute_usage_ppr(
            &PprGraph { edges, usage },
            &PprOptions {
                damping: self.options.ppr_damping,
                reverse_weight: self.options.ppr_reverse_weight,
                ..PprOptions::default()
            },
        )
        .map_err(MemoryError::input_invalid)?;
        let node_count = memory_nodes.len().max(1) as f64;
        let mut scored: Vec<(usize, AwakenedItem)> = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let selected_by_semantic = selected_memory_ids.contains(&item.memory_id);
                let relevance = item.signals.map(|signals| signals.relevance).unwrap_or(0.0);
                let gravity = compute_five_factor_gravity(
                    FiveFactorInput {
                        semantic: if selected_by_semantic {
                            relevance.max(0.5)
                        } else {
                            relevance
                        },
                        cooccurrence: unit(
                            ranks.get(&item.memory_id).copied().unwrap_or(0.0) * node_count,
                        ),
                        recency: recency_factor(item.observed_at, now, self.options.half_life_ms)
                            .map_err(MemoryError::input_invalid)?,
                        source_trust: source_trust_of(&item.authority),
                        task_relevance: if selected_by_semantic {
                            1.0
                        } else {
                            item.signals
                                .map(|signals| signals.actionability)
                                .unwrap_or(relevance)
                        },
                    },
                    self.options.weights,
                )
                .map_err(MemoryError::input_invalid)?;
                let mut updated = item.clone();
                updated.rank = gravity.total;
                Ok((index, updated))
            })
            .collect::<MemoryResult<Vec<_>>>()?;
        scored.sort_by(|(left_index, left), (right_index, right)| {
            right
                .rank
                .total_cmp(&left.rank)
                .then(left_index.cmp(right_index))
        });
        Ok(scored.into_iter().map(|(_, item)| item).collect())
    }

    /// 追加一条有界决策链步骤。
    pub fn record_decision(&mut self, step: CognitionDecisionStep) -> MemoryResult<()> {
        self.snapshot.cognition.decisions.push(step);
        if self.snapshot.cognition.decisions.len() > MAX_DECISIONS {
            let overflow = self.snapshot.cognition.decisions.len() - MAX_DECISIONS;
            self.snapshot.cognition.decisions.drain(0..overflow);
        }
        self.persist()
    }

    /// 提出一个待批准梦候选；同摘要映射为同一 proposalId。
    pub fn propose_dream(&mut self, input: RuntimeDreamInput) -> MemoryResult<DreamProposal> {
        let proposal_id = format!("dream-{}", &sha256_hex(input.summary.as_bytes())[..16]);
        let (sandbox, proposal) = propose_dream_sandbox(
            &self.snapshot.dreams,
            crate::p2_terminal::DreamProposalInput {
                proposal_id,
                summary: input.summary,
                source_revisions: input.source_revisions,
                created_at: input.created_at.unwrap_or_else(system_now_ms),
            },
        );
        if sandbox != self.snapshot.dreams {
            self.snapshot.dreams = sandbox;
            self.persist()?;
        }
        Ok(proposal)
    }

    /// 按创建顺序列出全部梦候选。
    pub fn list_dreams(&self) -> Vec<DreamProposal> {
        self.snapshot.dreams.proposals.clone()
    }

    /// 批准或驳回一条待批准梦候选；未知/非 pending 返回 `None`。
    pub fn decide_dream(
        &mut self,
        proposal_id: &str,
        decision: DreamDecision,
    ) -> MemoryResult<Option<DreamProposal>> {
        let next = decide_dream_sandbox(&self.snapshot.dreams, proposal_id, decision);
        if next == self.snapshot.dreams {
            return Ok(None);
        }
        self.snapshot.dreams = next;
        self.persist()?;
        if decision == DreamDecision::Approved {
            self.last_refresh_at = 0;
        }
        Ok(self
            .snapshot
            .dreams
            .proposals
            .iter()
            .find(|item| item.proposal_id == proposal_id)
            .cloned())
    }

    /// 追加一条经验反馈行。
    pub fn record_feedback(
        &mut self,
        kind: ExperienceFeedbackKind,
        subject_id: &str,
        body: &str,
        created_at: Option<i64>,
    ) -> MemoryResult<ExperienceFeedback> {
        let feedback = ExperienceFeedback {
            kind,
            subject_id: subject_id.to_owned(),
            body: body.to_owned(),
            created_at: created_at.unwrap_or_else(system_now_ms),
        };
        self.snapshot.cognition.feedback.push(feedback.clone());
        if self.snapshot.cognition.feedback.len() > MAX_FEEDBACK {
            let overflow = self.snapshot.cognition.feedback.len() - MAX_FEEDBACK;
            self.snapshot.cognition.feedback.drain(0..overflow);
        }
        self.persist()?;
        Ok(feedback)
    }
}

/// 创建 P2 运行时；持久快照损坏时立即显式失败。
pub fn create_p2_runtime(options: P2RuntimeOptions) -> MemoryResult<P2Runtime> {
    let weight_sum = options.weights.semantic
        + options.weights.cooccurrence
        + options.weights.recency
        + options.weights.source_trust
        + options.weights.task_relevance;
    if !weight_sum.is_finite() || weight_sum <= 0.0 {
        return Err(MemoryError::input_invalid(
            "dao-memory: P2 five-factor weights must have a positive sum",
        ));
    }
    let loaded = match &options.state_store {
        Some(store) => store.load()?,
        None => None,
    };
    let snapshot = match loaded {
        Some(raw) => read_snapshot(&raw)?,
        None => create_empty_p2_state(),
    };
    let last_persisted = serde_json::to_string(&p2_state_to_json(&snapshot))
        .map_err(|error| MemoryError::store_quarantined(error.to_string()))?;
    Ok(P2Runtime {
        options,
        snapshot,
        last_refresh_at: 0,
        last_persisted,
    })
}

fn opt_str_value(map: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        map.insert(key.to_owned(), Value::String(value.to_owned()));
    }
}

/// 把 P2 快照输出为参照同名 camelCase JSON。
pub fn p2_state_to_json(snapshot: &P2StateSnapshot) -> Value {
    let measures: Vec<Value> = snapshot
        .tables
        .measures
        .iter()
        .map(|row| {
            let mut map = Map::new();
            map.insert("key".to_owned(), Value::String(row.key.clone()));
            map.insert("subjectId".to_owned(), Value::String(row.subject_id.clone()));
            map.insert("facetId".to_owned(), Value::String(row.facet_id.clone()));
            map.insert("value".to_owned(), Value::from(row.value));
            map.insert("unit".to_owned(), Value::String(row.unit.clone()));
            map.insert("observedAt".to_owned(), Value::from(row.observed_at));
            map.insert("authority".to_owned(), Value::String(row.authority.clone()));
            map.insert(
                "sourceRefs".to_owned(),
                Value::Array(row.source_refs.iter().cloned().map(Value::String).collect()),
            );
            opt_str_value(&mut map, "memoryId", row.memory_id.as_deref());
            opt_str_value(&mut map, "revisionId", row.revision_id.as_deref());
            Value::Object(map)
        })
        .collect();
    let score_history: Vec<Value> = snapshot
        .tables
        .score_history
        .iter()
        .map(|row| {
            let mut map = Map::new();
            map.insert("key".to_owned(), Value::String(row.key.clone()));
            map.insert("score".to_owned(), Value::from(row.score));
            map.insert(
                "scaleVersion".to_owned(),
                Value::String(row.scale_version.clone()),
            );
            map.insert("computedAt".to_owned(), Value::from(row.computed_at));
            map.insert(
                "changeReason".to_owned(),
                Value::String(row.change_reason.as_str().to_owned()),
            );
            opt_str_value(&mut map, "knowerId", row.knower_id.as_deref());
            opt_str_value(&mut map, "knowerType", row.knower_type.as_deref());
            opt_str_value(&mut map, "referenceFrame", row.reference_frame.as_deref());
            opt_str_value(&mut map, "memoryId", row.memory_id.as_deref());
            opt_str_value(&mut map, "revisionId", row.revision_id.as_deref());
            opt_str_value(&mut map, "authority", row.authority.as_deref());
            if let Some(refs) = &row.source_refs {
                map.insert(
                    "sourceRefs".to_owned(),
                    Value::Array(refs.iter().cloned().map(Value::String).collect()),
                );
            }
            Value::Object(map)
        })
        .collect();
    let score_distributions: Vec<Value> = snapshot
        .tables
        .score_distributions
        .iter()
        .map(|row| {
            let mut map = Map::new();
            map.insert("key".to_owned(), Value::String(row.key.clone()));
            map.insert("count".to_owned(), Value::from(row.count));
            map.insert("mean".to_owned(), Value::from(row.mean));
            map.insert("stdDev".to_owned(), Value::from(row.std_dev));
            map.insert("min".to_owned(), Value::from(row.min));
            map.insert("max".to_owned(), Value::from(row.max));
            map.insert("updatedAt".to_owned(), Value::from(row.updated_at));
            opt_str_value(&mut map, "knowerId", row.knower_id.as_deref());
            opt_str_value(&mut map, "knowerType", row.knower_type.as_deref());
            opt_str_value(&mut map, "scaleVersion", row.scale_version.as_deref());
            opt_str_value(&mut map, "referenceFrame", row.reference_frame.as_deref());
            if let Some(value) = row.p25 {
                map.insert("p25".to_owned(), Value::from(value));
            }
            if let Some(value) = row.median {
                map.insert("median".to_owned(), Value::from(value));
            }
            if let Some(value) = row.p75 {
                map.insert("p75".to_owned(), Value::from(value));
            }
            Value::Object(map)
        })
        .collect();
    let profiles: Vec<Value> = snapshot
        .cognition
        .profiles
        .iter()
        .map(|profile| {
            json!({
                "subjectId": profile.subject_id,
                "facetCount": profile.facet_count,
                "facets": profile.facets,
                "updatedAt": profile.updated_at,
            })
        })
        .collect();
    let decisions: Vec<Value> = snapshot
        .cognition
        .decisions
        .iter()
        .map(|step| {
            json!({
                "decisionId": step.decision_id,
                "subjectId": step.subject_id,
                "action": step.action,
                "evidence": step.evidence,
                "at": step.at,
            })
        })
        .collect();
    let feedback: Vec<Value> = snapshot
        .cognition
        .feedback
        .iter()
        .map(|row| {
            json!({
                "kind": row.kind.as_str(),
                "subjectId": row.subject_id,
                "body": row.body,
                "createdAt": row.created_at,
            })
        })
        .collect();
    let feedback_applied_at: Map<String, Value> = snapshot
        .cognition
        .feedback_applied_at
        .iter()
        .map(|(key, value)| (key.clone(), Value::from(*value)))
        .collect();
    let dreams: Vec<Value> = snapshot
        .dreams
        .proposals
        .iter()
        .map(|dream| {
            json!({
                "proposalId": dream.proposal_id,
                "summary": dream.summary,
                "sourceRevisions": dream.source_revisions,
                "status": dream.status.as_str(),
                "createdAt": dream.created_at,
            })
        })
        .collect();
    json!({
        "version": snapshot.version,
        "contextTree": snapshot.context_tree.iter().map(context_node_to_json).collect::<Vec<_>>(),
        "semanticTree": snapshot.semantic_tree.iter().map(semantic_node_to_json).collect::<Vec<_>>(),
        "tables": {
            "measures": measures,
            "scoreHistory": score_history,
            "scoreDistributions": score_distributions,
        },
        "cognition": {
            "profiles": profiles,
            "decisions": decisions,
            "feedback": feedback,
            "feedbackAppliedAt": Value::Object(feedback_applied_at),
            "appliedFeedbackKeys": snapshot.cognition.applied_feedback_keys,
        },
        "dreams": { "proposals": dreams },
    })
}

fn snapshot_err(message: &str) -> MemoryError {
    MemoryError::store_quarantined(format!("dao-memory: P2 snapshot {message}"))
}

fn is_record(value: &Value) -> bool {
    value.is_object()
}

fn req_str(object: &Map<String, Value>, key: &str) -> MemoryResult<String> {
    object
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| snapshot_err("contains a non-string field"))
}

fn opt_str(object: &Map<String, Value>, key: &str) -> MemoryResult<Option<String>> {
    match object.get(key) {
        None => Ok(None),
        Some(value) => value
            .as_str()
            .map(|text| Some(text.to_owned()))
            .ok_or_else(|| snapshot_err("contains a non-string field")),
    }
}

fn num_f64(value: &Value) -> MemoryResult<f64> {
    value
        .as_f64()
        .filter(|number| number.is_finite())
        .ok_or_else(|| snapshot_err("contains a non-finite number"))
}

fn int_i64(value: &Value) -> MemoryResult<i64> {
    if let Some(value) = value.as_i64() {
        return Ok(value);
    }
    let number = value
        .as_f64()
        .filter(|number| number.is_finite())
        .ok_or_else(|| snapshot_err("contains a non-finite number"))?;
    if number.fract() != 0.0 {
        return Err(snapshot_err("contains a non-integer number"));
    }
    Ok(number as i64)
}

fn req_num(object: &Map<String, Value>, key: &str) -> MemoryResult<f64> {
    let value = object
        .get(key)
        .ok_or_else(|| snapshot_err("contains a non-finite number"))?;
    num_f64(value)
}

fn req_int(object: &Map<String, Value>, key: &str) -> MemoryResult<i64> {
    let value = object
        .get(key)
        .ok_or_else(|| snapshot_err("contains a non-finite number"))?;
    int_i64(value)
}

fn opt_num(object: &Map<String, Value>, key: &str) -> MemoryResult<Option<f64>> {
    match object.get(key) {
        None => Ok(None),
        Some(value) => num_f64(value).map(Some),
    }
}

fn req_bool(object: &Map<String, Value>, key: &str) -> MemoryResult<bool> {
    object
        .get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| snapshot_err("contains a non-boolean field"))
}

fn list<'a>(value: Option<&'a Value>, label: &str) -> MemoryResult<&'a Vec<Value>> {
    value
        .and_then(Value::as_array)
        .ok_or_else(|| snapshot_err(&format!("{label} is not an array")))
}

fn assert_one_of(value: &str, options: &[&str], label: &str) -> MemoryResult<String> {
    if options.contains(&value) {
        Ok(value.to_owned())
    } else {
        Err(snapshot_err(&format!("{label} is invalid")))
    }
}

fn read_context_node(value: &Value) -> MemoryResult<ContextTreeNode> {
    let object = value
        .as_object()
        .ok_or_else(|| snapshot_err("context node is not an object"))?;
    let parent_id = opt_str(object, "parentId")?;
    let kind_text = req_str(object, "kind")?;
    let kind = assert_one_of(
        &kind_text,
        &["summary", "evidence", "evidence_segment", "trajectory", "related"],
        "context kind",
    )?;
    Ok(ContextTreeNode {
        id: req_str(object, "id")?,
        kind: ContextNodeKind::parse(&kind).unwrap_or(ContextNodeKind::Summary),
        parent_id,
        summary: req_str(object, "summary")?,
        pointer: req_str(object, "pointer")?,
        depth: req_int(object, "depth")?,
        expandable: req_bool(object, "expandable")?,
        ungrounded: req_bool(object, "ungrounded")?,
    })
}

fn read_semantic_node(value: &Value) -> MemoryResult<SemanticTreeNode> {
    let object = value
        .as_object()
        .ok_or_else(|| snapshot_err("semantic node is not an object"))?;
    let parent_id = opt_str(object, "parentId")?;
    let recall_mode_text = req_str(object, "recallMode")?;
    let recall_mode_text = assert_one_of(&recall_mode_text, &["preload", "jit"], "recallMode")?;
    let trigger_terms: Vec<String> = list(object.get("triggerTerms"), "triggerTerms")?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| snapshot_err("contains a non-string field"))
        })
        .collect::<MemoryResult<Vec<_>>>()?;
    let children: Vec<String> = list(object.get("children"), "children")?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| snapshot_err("contains a non-string field"))
        })
        .collect::<MemoryResult<Vec<_>>>()?;
    Ok(SemanticTreeNode {
        id: req_str(object, "id")?,
        summary: req_str(object, "summary")?,
        trigger_terms,
        pointer: req_str(object, "pointer")?,
        recall_mode: RecallMode::parse(&recall_mode_text).unwrap_or(RecallMode::Jit),
        authority_tier: req_str(object, "authorityTier")?,
        parent_id,
        depth: req_int(object, "depth")?,
        grounded: req_bool(object, "grounded")?,
        children,
    })
}

fn read_measure(value: &Value) -> MemoryResult<MeasureKvRow> {
    let object = value
        .as_object()
        .ok_or_else(|| snapshot_err("measure is not an object"))?;
    let source_refs: Vec<String> = list(object.get("sourceRefs"), "sourceRefs")?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| snapshot_err("contains a non-string field"))
        })
        .collect::<MemoryResult<Vec<_>>>()?;
    Ok(MeasureKvRow {
        key: req_str(object, "key")?,
        subject_id: req_str(object, "subjectId")?,
        facet_id: req_str(object, "facetId")?,
        value: req_num(object, "value")?,
        unit: req_str(object, "unit")?,
        observed_at: req_int(object, "observedAt")?,
        authority: req_str(object, "authority")?,
        source_refs,
        memory_id: opt_str(object, "memoryId")?,
        revision_id: opt_str(object, "revisionId")?,
    })
}

fn read_score_history(value: &Value) -> MemoryResult<ScoreHistoryRow> {
    let object = value
        .as_object()
        .ok_or_else(|| snapshot_err("score history is not an object"))?;
    let change_text = req_str(object, "changeReason")?;
    let change_text = assert_one_of(
        &change_text,
        &["new_observation", "calibration", "attitude_shift", "correction"],
        "changeReason",
    )?;
    let source_refs = match object.get("sourceRefs") {
        None => None,
        Some(_) => Some(
            list(object.get("sourceRefs"), "sourceRefs")?
                .iter()
                .map(|item| {
                    item.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| snapshot_err("contains a non-string field"))
                })
                .collect::<MemoryResult<Vec<_>>>()?,
        ),
    };
    Ok(ScoreHistoryRow {
        key: req_str(object, "key")?,
        score: req_num(object, "score")?,
        scale_version: req_str(object, "scaleVersion")?,
        computed_at: req_int(object, "computedAt")?,
        change_reason: ScoreChangeReason::parse(&change_text)
            .unwrap_or(ScoreChangeReason::NewObservation),
        knower_id: opt_str(object, "knowerId")?,
        knower_type: opt_str(object, "knowerType")?,
        reference_frame: opt_str(object, "referenceFrame")?,
        memory_id: opt_str(object, "memoryId")?,
        revision_id: opt_str(object, "revisionId")?,
        authority: opt_str(object, "authority")?,
        source_refs,
    })
}

fn read_distribution(value: &Value) -> MemoryResult<ScoreDistributionRow> {
    let object = value
        .as_object()
        .ok_or_else(|| snapshot_err("distribution is not an object"))?;
    Ok(ScoreDistributionRow {
        key: req_str(object, "key")?,
        count: req_int(object, "count")?,
        mean: req_num(object, "mean")?,
        std_dev: req_num(object, "stdDev")?,
        min: req_num(object, "min")?,
        max: req_num(object, "max")?,
        updated_at: req_int(object, "updatedAt")?,
        knower_id: opt_str(object, "knowerId")?,
        knower_type: opt_str(object, "knowerType")?,
        scale_version: opt_str(object, "scaleVersion")?,
        reference_frame: opt_str(object, "referenceFrame")?,
        p25: opt_num(object, "p25")?,
        median: opt_num(object, "median")?,
        p75: opt_num(object, "p75")?,
    })
}

fn read_profile(value: &Value) -> MemoryResult<CognitionProfile> {
    let object = value
        .as_object()
        .ok_or_else(|| snapshot_err("profile is not an object"))?;
    let facets: Vec<String> = list(object.get("facets"), "facets")?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| snapshot_err("contains a non-string field"))
        })
        .collect::<MemoryResult<Vec<_>>>()?;
    Ok(CognitionProfile {
        subject_id: req_str(object, "subjectId")?,
        facet_count: req_int(object, "facetCount")?,
        facets,
        updated_at: req_int(object, "updatedAt")?,
    })
}

fn read_decision(value: &Value) -> MemoryResult<CognitionDecisionStep> {
    let object = value
        .as_object()
        .ok_or_else(|| snapshot_err("decision is not an object"))?;
    let evidence: Vec<String> = list(object.get("evidence"), "evidence")?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| snapshot_err("contains a non-string field"))
        })
        .collect::<MemoryResult<Vec<_>>>()?;
    Ok(CognitionDecisionStep {
        decision_id: req_str(object, "decisionId")?,
        subject_id: req_str(object, "subjectId")?,
        action: req_str(object, "action")?,
        evidence,
        at: req_int(object, "at")?,
    })
}

fn read_feedback(value: &Value) -> MemoryResult<ExperienceFeedback> {
    let object = value
        .as_object()
        .ok_or_else(|| snapshot_err("feedback is not an object"))?;
    let kind_text = req_str(object, "kind")?;
    let kind_text = assert_one_of(
        &kind_text,
        &["correction", "reinforcement", "preference", "warning", "procedure"],
        "feedback kind",
    )?;
    Ok(ExperienceFeedback {
        kind: ExperienceFeedbackKind::parse(&kind_text)
            .unwrap_or(ExperienceFeedbackKind::Correction),
        subject_id: req_str(object, "subjectId")?,
        body: req_str(object, "body")?,
        created_at: req_int(object, "createdAt")?,
    })
}

fn read_dream(value: &Value) -> MemoryResult<DreamProposal> {
    let object = value
        .as_object()
        .ok_or_else(|| snapshot_err("dream is not an object"))?;
    let status_text = req_str(object, "status")?;
    let status_text = assert_one_of(
        &status_text,
        &["pending_approval", "approved", "rejected"],
        "dream status",
    )?;
    let source_revisions: Vec<String> = list(object.get("sourceRevisions"), "sourceRevisions")?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| snapshot_err("contains a non-string field"))
        })
        .collect::<MemoryResult<Vec<_>>>()?;
    Ok(DreamProposal {
        proposal_id: req_str(object, "proposalId")?,
        summary: req_str(object, "summary")?,
        source_revisions,
        status: DreamStatus::parse(&status_text).unwrap_or(DreamStatus::PendingApproval),
        created_at: req_int(object, "createdAt")?,
    })
}

/// 校验并规范化一个持久 P2 快照；损坏显式报错。
pub fn read_snapshot(raw: &Value) -> MemoryResult<P2StateSnapshot> {
    let Some(object) = raw.as_object() else {
        return Err(MemoryError::store_quarantined(
            "dao-memory: P2 snapshot must be version 1",
        ));
    };
    if object.get("version").and_then(Value::as_f64) != Some(1.0) {
        return Err(MemoryError::store_quarantined(
            "dao-memory: P2 snapshot must be version 1",
        ));
    }
    let tables = object.get("tables").filter(|value| is_record(value));
    let cognition = object.get("cognition").filter(|value| is_record(value));
    let dreams = object.get("dreams").filter(|value| is_record(value));
    let (Some(tables), Some(cognition), Some(dreams)) = (tables, cognition, dreams) else {
        return Err(MemoryError::store_quarantined(
            "dao-memory: P2 snapshot tables, cognition or dreams are missing",
        ));
    };
    let tables = tables.as_object().expect("record");
    let cognition = cognition.as_object().expect("record");
    let dreams = dreams.as_object().expect("record");
    let feedback_applied_raw = cognition
        .get("feedbackAppliedAt")
        .and_then(Value::as_object)
        .ok_or_else(|| snapshot_err("feedbackAppliedAt is not an object"))?;
    let mut feedback_applied_at = std::collections::BTreeMap::new();
    for (key, value) in feedback_applied_raw {
        feedback_applied_at.insert(key.clone(), int_i64(value)?);
    }
    let context_tree: Vec<ContextTreeNode> =
        list(object.get("contextTree"), "contextTree")?
            .iter()
            .map(read_context_node)
            .collect::<MemoryResult<Vec<_>>>()?;
    let semantic_tree: Vec<SemanticTreeNode> =
        list(object.get("semanticTree"), "semanticTree")?
            .iter()
            .map(read_semantic_node)
            .collect::<MemoryResult<Vec<_>>>()?;
    let measures: Vec<MeasureKvRow> = list(tables.get("measures"), "measures")?
        .iter()
        .map(read_measure)
        .collect::<MemoryResult<Vec<_>>>()?;
    let score_history: Vec<ScoreHistoryRow> =
        list(tables.get("scoreHistory"), "scoreHistory")?
            .iter()
            .map(read_score_history)
            .collect::<MemoryResult<Vec<_>>>()?;
    let score_distributions: Vec<ScoreDistributionRow> = list(
        tables.get("scoreDistributions"),
        "scoreDistributions",
    )?
    .iter()
    .map(read_distribution)
    .collect::<MemoryResult<Vec<_>>>()?;
    let profiles: Vec<CognitionProfile> = list(cognition.get("profiles"), "profiles")?
        .iter()
        .map(read_profile)
        .collect::<MemoryResult<Vec<_>>>()?;
    let decisions: Vec<CognitionDecisionStep> = list(cognition.get("decisions"), "decisions")?
        .iter()
        .map(read_decision)
        .collect::<MemoryResult<Vec<_>>>()?;
    let feedback: Vec<ExperienceFeedback> = list(cognition.get("feedback"), "feedback")?
        .iter()
        .map(read_feedback)
        .collect::<MemoryResult<Vec<_>>>()?;
    let applied_feedback_keys: Vec<String> =
        list(cognition.get("appliedFeedbackKeys"), "appliedFeedbackKeys")?
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| snapshot_err("contains a non-string field"))
            })
            .collect::<MemoryResult<Vec<_>>>()?;
    let proposals: Vec<DreamProposal> = list(dreams.get("proposals"), "dream proposals")?
        .iter()
        .map(read_dream)
        .collect::<MemoryResult<Vec<_>>>()?;
    Ok(P2StateSnapshot {
        version: 1,
        context_tree,
        semantic_tree,
        tables: TwoCTables {
            measures,
            score_history,
            score_distributions,
        },
        cognition: P2CognitionState {
            profiles,
            decisions,
            feedback,
            feedback_applied_at,
            applied_feedback_keys,
        },
        dreams: DreamSandbox { proposals },
    })
}
