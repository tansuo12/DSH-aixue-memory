// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! Session 工作记忆巩固：封存文档、生成确定性 Summary、排队长期记忆候选。
//!
//! 语义对照 `working-memory-consolidation.ts`：`alreadyConsolidated` 幂等、
//! Summary 写入 `summaries/`、按 `maxCandidates` 上限排队结论候选；
//! Focus 派生的 2C measure/score 候选也按确定性键提交（受 `max2cCandidates` 限制）。

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use dao_core::cold::sha256_hex;
use dao_core::ledger::{
    FacetValue, IngestCandidate, MeasureSource, RevisionRecord, RootRecord, Scope,
};
use serde_json::{Map, Value};

use crate::error::{MemoryError, MemoryResult};
use crate::working_memory::{
    WorkingMemoryDocument, WorkingMemoryEntryKind, WorkingMemoryError, WorkingMemoryManager,
    WorkingMemoryTimeline, working_memory_id, working_memory_summary_file_path,
    write_json_atomic,
};

/// 确定性 Session Summary。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemorySummary {
    pub version: i64,
    pub summary_id: String,
    pub session_id: String,
    pub wm_id: String,
    pub source_revision: i64,
    pub created_at: i64,
    pub timeline: Option<WorkingMemoryTimeline>,
    pub progress: Vec<String>,
    pub open_questions: Vec<String>,
    pub user_requests: Vec<String>,
    pub conclusions: Vec<String>,
    pub focus_subjects: Vec<String>,
    pub source_refs: Vec<String>,
}

/// 一条已排队的巩固候选。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryConsolidationCandidate {
    pub source_ref: String,
    pub kind: String,
    pub operation_id: Option<String>,
    pub memory_id: Option<String>,
    pub revision_id: Option<String>,
    pub subject_id: String,
    pub facet_id: String,
}

/// 一次巩固结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingMemoryConsolidation {
    pub summary: WorkingMemorySummary,
    pub summary_path: PathBuf,
    pub candidates: Vec<WorkingMemoryConsolidationCandidate>,
    pub already_consolidated: bool,
}

/// 巩固结果别名。
pub type WorkingMemoryConsolidationResult = MemoryResult<WorkingMemoryConsolidation>;

/// 入队命令。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnqueueCommand {
    pub scope: Scope,
    pub source_ref: String,
    pub extractor_version: String,
    pub change_reason: String,
    pub candidate: IngestCandidate,
}

/// 排队的存储表面。
pub trait WorkingMemoryCandidateStore {
    fn enqueue(&mut self, command: EnqueueCommand) -> MemoryResult<String>;
}

/// 一条读到的对象当前 revision。
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectRevisionEntry {
    pub memory_id: String,
    pub revision: RevisionRecord,
}

/// 巩固所需的账本表面。
pub trait WorkingMemoryConsolidationStore: WorkingMemoryCandidateStore {
    fn read(
        &self,
        scope: &Scope,
        memory_id: &str,
    ) -> MemoryResult<(RootRecord, RevisionRecord)>;

    fn read_object(
        &self,
        scope: &Scope,
        subject_id: &str,
        as_of: Option<i64>,
    ) -> MemoryResult<Vec<ObjectRevisionEntry>>;

    fn commit_candidate_revision(
        &mut self,
        scope: &Scope,
        revision: &RevisionRecord,
        expected_generation: i64,
    ) -> MemoryResult<i64>;
}

/// 宿主面发布的工作记忆服务。
pub trait DaoWorkingMemoryService {
    fn read(
        &self,
        session_id: &str,
    ) -> Result<Option<WorkingMemoryDocument>, WorkingMemoryError>;

    fn consolidate(
        &mut self,
        session_id: &str,
    ) -> WorkingMemoryConsolidationResult;
}

/// 从工作记忆文档推导确定性 Summary。
pub fn build_working_memory_summary(document: &WorkingMemoryDocument, now: i64) -> WorkingMemorySummary {
    let report = document
        .timeline
        .as_ref()
        .and_then(|timeline| timeline.reports.first());
    let active_tree = document.timeline.as_ref().and_then(|timeline| {
        timeline
            .active_tree_id
            .as_ref()
            .and_then(|id| timeline.trees.iter().find(|tree| &tree.id == id))
            .or_else(|| timeline.trees.first())
    });
    let blocked: Vec<String> = active_tree
        .map(|tree| {
            tree.tasks
                .iter()
                .filter(|task| task.status == "blocked" || task.status == "paused")
                .map(|task| format!("Task {} \"{}\" is {}.", task.id, task.title, task.status))
                .collect()
        })
        .unwrap_or_default();
    let mut open_questions: Vec<String> = report
        .map(|report| report.summary.uncertainties.clone())
        .unwrap_or_default();
    open_questions.extend(blocked);
    let mut source_refs: Vec<String> = Vec::new();
    for entry in &document.entries {
        if !source_refs.contains(&entry.source.reference) {
            source_refs.push(entry.source.reference.clone());
        }
    }
    let conclusions: Vec<String> = document
        .entries
        .iter()
        .filter(|entry| entry.kind == WorkingMemoryEntryKind::AssistantConclusion)
        .map(|entry| entry.text.clone())
        .collect();
    let conclusions = conclusions
        .iter()
        .rev()
        .take(8)
        .rev()
        .cloned()
        .collect::<Vec<_>>();
    let user_requests: Vec<String> = document
        .entries
        .iter()
        .filter(|entry| entry.kind == WorkingMemoryEntryKind::UserStatement)
        .map(|entry| entry.text.clone())
        .collect();
    let user_requests = user_requests
        .iter()
        .rev()
        .take(4)
        .rev()
        .cloned()
        .collect::<Vec<_>>();
    WorkingMemorySummary {
        version: 1,
        summary_id: format!("summary-{}", &working_memory_id(&document.session_id)[3..]),
        session_id: document.session_id.clone(),
        wm_id: document.wm_id.clone(),
        source_revision: document.revision,
        created_at: now,
        timeline: document.timeline.clone(),
        progress: report
            .map(|report| report.summary.progress.clone())
            .unwrap_or_default(),
        open_questions,
        user_requests,
        conclusions,
        focus_subjects: document
            .focus
            .as_ref()
            .map(|focus| focus.iter().map(|item| item.subject_id.clone()).collect())
            .unwrap_or_default(),
        source_refs,
    }
}

pub fn summary_to_json(summary: &WorkingMemorySummary) -> Value {
    let mut map = Map::new();
    map.insert("version".to_owned(), Value::from(summary.version));
    map.insert("summaryId".to_owned(), Value::String(summary.summary_id.clone()));
    map.insert("sessionId".to_owned(), Value::String(summary.session_id.clone()));
    map.insert("wmId".to_owned(), Value::String(summary.wm_id.clone()));
    map.insert(
        "sourceRevision".to_owned(),
        Value::from(summary.source_revision),
    );
    map.insert("createdAt".to_owned(), Value::from(summary.created_at));
    if let Some(timeline) = &summary.timeline {
        map.insert(
            "timeline".to_owned(),
            crate::working_memory::timeline_json(timeline),
        );
    }
    map.insert(
        "progress".to_owned(),
        Value::Array(summary.progress.iter().cloned().map(Value::String).collect()),
    );
    map.insert(
        "openQuestions".to_owned(),
        Value::Array(
            summary
                .open_questions
                .iter()
                .cloned()
                .map(Value::String)
                .collect(),
        ),
    );
    map.insert(
        "userRequests".to_owned(),
        Value::Array(
            summary
                .user_requests
                .iter()
                .cloned()
                .map(Value::String)
                .collect(),
        ),
    );
    map.insert(
        "conclusions".to_owned(),
        Value::Array(
            summary
                .conclusions
                .iter()
                .cloned()
                .map(Value::String)
                .collect(),
        ),
    );
    map.insert(
        "focusSubjects".to_owned(),
        Value::Array(
            summary
                .focus_subjects
                .iter()
                .cloned()
                .map(Value::String)
                .collect(),
        ),
    );
    map.insert(
        "sourceRefs".to_owned(),
        Value::Array(summary.source_refs.iter().cloned().map(Value::String).collect()),
    );
    Value::Object(map)
}

fn string_array(object: &Map<String, Value>, key: &str) -> Result<Vec<String>, WorkingMemoryError> {
    let Some(values) = object.get(key).and_then(Value::as_array) else {
        return Err(WorkingMemoryError::type_error(format!(
            "working memory summary field {key} must be an array of strings"
        )));
    };
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        match value {
            Value::String(text) => out.push(text.clone()),
            _ => {
                return Err(WorkingMemoryError::type_error(format!(
                    "working memory summary field {key} must be an array of strings"
                )));
            }
        }
    }
    Ok(out)
}

fn required_string(object: &Map<String, Value>, key: &str) -> Result<String, WorkingMemoryError> {
    match object.get(key) {
        Some(Value::String(text)) => Ok(text.clone()),
        _ => Err(WorkingMemoryError::type_error(format!(
            "working memory summary field {key} must be a string"
        ))),
    }
}

fn required_integer(
    object: &Map<String, Value>,
    key: &str,
    minimum: i64,
) -> Result<i64, WorkingMemoryError> {
    match object.get(key).and_then(Value::as_i64) {
        Some(value) if value >= minimum => Ok(value),
        _ => Err(WorkingMemoryError::type_error(format!(
            "working memory summary field {key} must be an integer >= {minimum}"
        ))),
    }
}

/// 解析一份完整 Summary 文档。
pub fn parse_working_memory_summary(value: &Value) -> Result<WorkingMemorySummary, WorkingMemoryError> {
    let Some(object) = value.as_object() else {
        return Err(WorkingMemoryError::type_error(
            "working memory summary must be an object",
        ));
    };
    if object.get("version").and_then(Value::as_i64) != Some(1) {
        return Err(WorkingMemoryError::type_error(format!(
            "unsupported working memory summary version: {}",
            object
                .get("version")
                .map(Value::to_string)
                .unwrap_or_else(|| "undefined".to_owned())
        )));
    }
    let timeline = match object.get("timeline") {
        None => None,
        Some(value) => Some(crate::working_memory::parse_timeline(value)?),
    };
    Ok(WorkingMemorySummary {
        version: 1,
        summary_id: required_string(object, "summaryId")?,
        session_id: required_string(object, "sessionId")?,
        wm_id: required_string(object, "wmId")?,
        source_revision: required_integer(object, "sourceRevision", 0)?,
        created_at: required_integer(object, "createdAt", 0)?,
        timeline,
        progress: string_array(object, "progress")?,
        open_questions: string_array(object, "openQuestions")?,
        user_requests: string_array(object, "userRequests")?,
        conclusions: string_array(object, "conclusions")?,
        focus_subjects: string_array(object, "focusSubjects")?,
        source_refs: string_array(object, "sourceRefs")?,
    })
}

/// 读取一份完整 Summary；不存在返回 `None`。
pub fn read_working_memory_summary(
    path: &Path,
) -> Result<Option<WorkingMemorySummary>, WorkingMemoryError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(WorkingMemoryError::io(error.to_string())),
    };
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| WorkingMemoryError::parse(error.to_string()))?;
    parse_working_memory_summary(&value).map(Some)
}

/// 原子写入一份 Summary。
pub fn write_summary(path: &Path, summary: &WorkingMemorySummary) -> Result<(), WorkingMemoryError> {
    write_json_atomic(path, &summary_to_json(summary))
}

/// Host 面工作记忆服务实现。
pub struct WorkingMemoryService<S: WorkingMemoryConsolidationStore> {
    pub manager: WorkingMemoryManager,
    pub store: S,
    pub scope: Scope,
    pub storage_directory: PathBuf,
    pub max_candidates: usize,
    pub max_2c_candidates: usize,
}

/// 服务构造选项。
pub struct WorkingMemoryServiceOptions {
    pub manager: WorkingMemoryManager,
    pub scope: Scope,
    pub storage_directory: PathBuf,
    pub max_candidates: usize,
    pub max_2c_candidates: usize,
}

/// 创建工作记忆巩固服务。
pub fn create_working_memory_service<S: WorkingMemoryConsolidationStore>(
    options: WorkingMemoryServiceOptions,
    store: S,
) -> WorkingMemoryService<S> {
    WorkingMemoryService {
        manager: options.manager,
        store,
        scope: options.scope,
        storage_directory: options.storage_directory,
        max_candidates: options.max_candidates,
        max_2c_candidates: options.max_2c_candidates,
    }
}

impl<S: WorkingMemoryConsolidationStore> DaoWorkingMemoryService for WorkingMemoryService<S> {
    fn read(
        &self,
        session_id: &str,
    ) -> Result<Option<WorkingMemoryDocument>, WorkingMemoryError> {
        self.manager.read(session_id)
    }

    fn consolidate(&mut self, session_id: &str) -> WorkingMemoryConsolidationResult {
        let now = self.manager.now();
        let mut document = self
            .manager
            .read(session_id)
            .map_err(|error| MemoryError::input_invalid(error.to_string()))?
            .ok_or_else(|| MemoryError::not_found("working memory document not found"))?;
        let summary_path = working_memory_summary_file_path(&self.storage_directory, session_id);
        if document.status == crate::working_memory::WorkingMemoryStatus::Consolidated {
            let summary = build_working_memory_summary(&document, now);
            write_summary(&summary_path, &summary)
                .map_err(|error| MemoryError::store_quarantined(error.to_string()))?;
            return Ok(WorkingMemoryConsolidation {
                summary,
                summary_path,
                candidates: Vec::new(),
                already_consolidated: true,
            });
        }
        if document.status != crate::working_memory::WorkingMemoryStatus::Sealed {
            document = self
                .manager
                .seal(session_id)
                .map_err(|error| MemoryError::store_quarantined(error.to_string()))?
                .ok_or_else(|| MemoryError::not_found("working memory document not found"))?;
        }
        let summary = build_working_memory_summary(&document, now);
        write_summary(&summary_path, &summary)
            .map_err(|error| MemoryError::store_quarantined(error.to_string()))?;
        let mut candidates = Vec::new();
        let selected: Vec<String> = if self.max_candidates == 0 {
            Vec::new()
        } else {
            let start = summary.conclusions.len().saturating_sub(self.max_candidates);
            summary.conclusions[start..].to_vec()
        };
        let subject_id = format!("session-{}", &working_memory_id(session_id)[3..19]);
        for (index, body) in selected.iter().enumerate() {
            let source_ref = format!(
                "wm:{}@{}#conclusion-{index}",
                document.wm_id, document.revision
            );
            let facet_id = format!("conclusion-{index}");
            let operation_id = self
                .store
                .enqueue(EnqueueCommand {
                    scope: self.scope.clone(),
                    source_ref: source_ref.clone(),
                    extractor_version: "dao-working-memory-v1".to_owned(),
                    change_reason: "working-memory consolidation".to_owned(),
                    candidate: IngestCandidate {
                        subject_id: subject_id.clone(),
                        facet_id: facet_id.clone(),
                        object_type: None,
                        space: None,
                        body: body.clone(),
                        subject_label: None,
                        facet_label: None,
                        lang: None,
                        aliases: None,
                    },
                })?;
            candidates.push(WorkingMemoryConsolidationCandidate {
                source_ref,
                kind: "conclusion".to_owned(),
                operation_id: Some(operation_id),
                memory_id: None,
                revision_id: None,
                subject_id: subject_id.clone(),
                facet_id,
            });
        }
        let structured = self.propose_2c_candidates(&document, &summary, now)?;
        candidates.extend(structured);
        let consolidated = self
            .manager
            .mark_consolidated(session_id)
            .map_err(|error| MemoryError::store_quarantined(error.to_string()))?
            .ok_or_else(|| MemoryError::conflict("working memory document was not sealed"))?;
        debug_assert_eq!(
            consolidated.status,
            crate::working_memory::WorkingMemoryStatus::Consolidated
        );
        Ok(WorkingMemoryConsolidation {
            summary,
            summary_path,
            candidates,
            already_consolidated: false,
        })
    }
}

impl<S: WorkingMemoryConsolidationStore> WorkingMemoryService<S> {
    fn propose_2c_candidates(
        &mut self,
        document: &WorkingMemoryDocument,
        summary: &WorkingMemorySummary,
        now: i64,
    ) -> MemoryResult<Vec<WorkingMemoryConsolidationCandidate>> {
        let mut candidates = Vec::new();
        if self.max_2c_candidates == 0 {
            return Ok(candidates);
        }
        let Some(focus) = document.focus.clone() else {
            return Ok(candidates);
        };
        for item in &focus {
            let Ok(entries) = self
                .store
                .read_object(&self.scope, &item.subject_id, Some(item.as_of))
            else {
                continue;
            };
            for entry in entries {
                if candidates.len() >= self.max_2c_candidates {
                    return Ok(candidates);
                }
                let revision = &entry.revision;
                let plan = match revision.kind {
                    dao_core::ledger::RecordKind::Measure => {
                        Some(self.measure_candidate(document, revision, now))
                    }
                    dao_core::ledger::RecordKind::Score => {
                        let Some(knower) = &revision.knower else {
                            continue;
                        };
                        if knower.reference_frame.is_none() || knower.scale_version.is_none() {
                            continue;
                        }
                        Some(self.score_candidate(document, revision, now))
                    }
                    _ => None,
                };
                let Some((memory_id, revision_record, candidate)) = plan else {
                    continue;
                };
                match self.store.read(&self.scope, &memory_id) {
                    Ok(_) => continue,
                    Err(error) if error.code() == crate::error::MemoryErrorCode::NotFound => {}
                    Err(error) => return Err(error),
                }
                self.store
                    .commit_candidate_revision(&self.scope, &revision_record, 1)?;
                let _ = summary;
                candidates.push(candidate);
            }
        }
        Ok(candidates)
    }

    fn measure_candidate(
        &self,
        document: &WorkingMemoryDocument,
        current: &RevisionRecord,
        now: i64,
    ) -> (String, RevisionRecord, WorkingMemoryConsolidationCandidate) {
        let (memory_id, revision_id, digest) = two_c_ids(
            document,
            &current.subject_id,
            &current.facet_id,
            "measure",
            &current.revision_id,
        );
        let source_ref = two_c_source_ref(
            document,
            &current.subject_id,
            &current.facet_id,
            "measure",
            &current.revision_id,
        );
        let (number, unit) = match &current.value {
            FacetValue::Number { number, unit } => (*number, unit.clone()),
            _ => (0.0, String::new()),
        };
        let value = FacetValue::Number {
            number,
            unit: unit.clone(),
        };
        let measure_name = current
            .comparability_key
            .clone()
            .unwrap_or_else(|| "measure".to_owned());
        let sources = match &current.sources {
            Some(sources) if !sources.is_empty() => sources.clone(),
            _ => vec![MeasureSource {
                knower_id: "working-memory".to_owned(),
                knower_type: dao_core::ledger::KnowerType::Agent,
                value: value.clone(),
                confidence: None,
                observed_at: current.observed_at,
                source_seqs: None,
            }],
        };
        let mut source_refs = vec![source_ref.clone()];
        source_refs.extend(current.source_refs.clone());
        let revision = RevisionRecord {
            revision_id: revision_id.clone(),
            memory_id: memory_id.clone(),
            generation: 1,
            schema_version: 1,
            kind: dao_core::ledger::RecordKind::Measure,
            authority: dao_core::ledger::AuthorityTier::Inferred,
            value,
            subject_id: current.subject_id.clone(),
            facet_id: current.facet_id.clone(),
            object_type: None,
            space: current.space.clone(),
            knower: None,
            observer: None,
            source_refs,
            producer: Some("dao-working-memory-consolidation".to_owned()),
            producer_version: Some("1".to_owned()),
            derivation: Some(dao_core::ledger::Derivation {
                derived_from: vec![current.revision_id.clone()],
                derivator: "dao-working-memory-consolidation".to_owned(),
                derivator_version: "1".to_owned(),
            }),
            comparability_key: Some(measure_name),
            fusion_policy_version: current.fusion_policy_version.clone(),
            scale_version: current.scale_version.clone(),
            computed_at: None,
            observed_at: current.observed_at,
            valid_from: None,
            valid_to: None,
            recorded_at: now,
            relation_type: None,
            relation_refs: None,
            supersedes_revision_id: None,
            confidence: None,
            allowed_uses: None,
            forbidden_uses: None,
            retention_class: None,
            expires_at: None,
            erasure_rule_id: None,
            change_reason: "working-memory consolidation".to_owned(),
            tags: None,
            content_hash: digest,
            evidence_snapshot: None,
            sources: Some(sources),
            disagreement: None,
            minority_views: None,
        };
        let candidate = WorkingMemoryConsolidationCandidate {
            source_ref,
            kind: "measure".to_owned(),
            operation_id: None,
            memory_id: Some(memory_id.clone()),
            revision_id: Some(revision_id),
            subject_id: current.subject_id.clone(),
            facet_id: current.facet_id.clone(),
        };
        (memory_id, revision, candidate)
    }

    fn score_candidate(
        &self,
        document: &WorkingMemoryDocument,
        current: &RevisionRecord,
        now: i64,
    ) -> (String, RevisionRecord, WorkingMemoryConsolidationCandidate) {
        let (memory_id, revision_id, digest) = two_c_ids(
            document,
            &current.subject_id,
            &current.facet_id,
            "score",
            &current.revision_id,
        );
        let source_ref = two_c_source_ref(
            document,
            &current.subject_id,
            &current.facet_id,
            "score",
            &current.revision_id,
        );
        let knower = current.knower.clone().expect("score has knower");
        let score_value = match &current.value {
            FacetValue::Number { number, .. } => *number,
            _ => 0.0,
        };
        let mut source_refs = vec![source_ref.clone()];
        source_refs.extend(current.source_refs.clone());
        let revision = RevisionRecord {
            revision_id: revision_id.clone(),
            memory_id: memory_id.clone(),
            generation: 1,
            schema_version: 1,
            kind: dao_core::ledger::RecordKind::Score,
            authority: dao_core::ledger::AuthorityTier::Inferred,
            value: FacetValue::Number {
                number: score_value,
                unit: "score".to_owned(),
            },
            subject_id: current.subject_id.clone(),
            facet_id: current.facet_id.clone(),
            object_type: current.object_type.clone(),
            space: current.space.clone(),
            knower: Some(knower),
            observer: None,
            source_refs,
            producer: Some("dao-working-memory-consolidation".to_owned()),
            producer_version: Some("1".to_owned()),
            derivation: None,
            comparability_key: None,
            fusion_policy_version: None,
            scale_version: None,
            computed_at: current.computed_at,
            observed_at: current.observed_at,
            valid_from: None,
            valid_to: None,
            recorded_at: now,
            relation_type: None,
            relation_refs: None,
            supersedes_revision_id: None,
            confidence: None,
            allowed_uses: None,
            forbidden_uses: None,
            retention_class: None,
            expires_at: None,
            erasure_rule_id: None,
            change_reason: "new_observation".to_owned(),
            tags: None,
            content_hash: digest,
            evidence_snapshot: None,
            sources: None,
            disagreement: None,
            minority_views: None,
        };
        let candidate = WorkingMemoryConsolidationCandidate {
            source_ref,
            kind: "score".to_owned(),
            operation_id: None,
            memory_id: Some(memory_id.clone()),
            revision_id: Some(revision_id),
            subject_id: current.subject_id.clone(),
            facet_id: current.facet_id.clone(),
        };
        (memory_id, revision, candidate)
    }
}

fn two_c_ids(
    document: &WorkingMemoryDocument,
    subject_id: &str,
    facet_id: &str,
    kind: &str,
    source_revision_id: &str,
) -> (String, String, String) {
    let input = format!(
        "{}@{}|2c|{kind}|{subject_id}|{facet_id}|{source_revision_id}",
        document.wm_id, document.revision
    );
    let digest = sha256_hex(input.as_bytes())[..20].to_owned();
    (
        format!("wm-2c-{digest}"),
        format!("rev-wm-2c-{digest}"),
        digest,
    )
}

fn two_c_source_ref(
    document: &WorkingMemoryDocument,
    subject_id: &str,
    facet_id: &str,
    kind: &str,
    source_revision_id: &str,
) -> String {
    format!(
        "wm:{}@{}#focus:{subject_id}:{facet_id}:{kind}:{source_revision_id}",
        document.wm_id, document.revision
    )
}
