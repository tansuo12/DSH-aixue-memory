// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use dao_core::ledger::{
    AuthorityTier, FacetValue, Knower, KnowerType, RecordKind, RevisionRecord, Scope,
};
use dao_memory::*;
use serde_json::{Value, json};

const NOW: i64 = 1_800_000_000_000;

fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "dao-memory-p2-t15-{}-{label}-{sequence}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn scope() -> Scope {
    Scope {
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
    }
}

fn base_revision(
    revision_id: &str,
    subject_id: &str,
    facet_id: &str,
    kind: RecordKind,
    value: FacetValue,
) -> RevisionRecord {
    RevisionRecord {
        revision_id: revision_id.to_owned(),
        memory_id: format!("mem-{revision_id}"),
        generation: 1,
        schema_version: 1,
        kind,
        authority: AuthorityTier::Authoritative,
        value,
        subject_id: subject_id.to_owned(),
        facet_id: facet_id.to_owned(),
        object_type: None,
        space: None,
        knower: None,
        observer: None,
        source_refs: vec!["session:seed".to_owned()],
        producer: None,
        producer_version: None,
        derivation: None,
        comparability_key: None,
        fusion_policy_version: None,
        scale_version: None,
        computed_at: None,
        observed_at: NOW,
        valid_from: None,
        valid_to: None,
        recorded_at: NOW,
        relation_type: None,
        relation_refs: None,
        supersedes_revision_id: None,
        confidence: None,
        allowed_uses: None,
        forbidden_uses: None,
        retention_class: None,
        expires_at: None,
        erasure_rule_id: None,
        change_reason: "observed".to_owned(),
        tags: None,
        content_hash: format!("hash-{revision_id}"),
        evidence_snapshot: None,
        sources: None,
        disagreement: None,
        minority_views: None,
    }
}

#[derive(Clone)]
struct FakeStore {
    heads: Vec<(String, RevisionRecord)>,
    histories: HashMap<String, Vec<RevisionRecord>>,
}

impl FakeStore {
    fn new(heads: Vec<(&str, RevisionRecord)>, histories: &[(&str, Vec<RevisionRecord>)]) -> Self {
        Self {
            heads: heads
                .into_iter()
                .map(|(memory_id, revision)| (memory_id.to_owned(), revision))
                .collect(),
            histories: histories
                .iter()
                .map(|(memory_id, history)| ((*memory_id).to_owned(), history.clone()))
                .collect(),
        }
    }
}

impl P2MemoryStore for FakeStore {
    fn query_hot(
        &self,
        _scope: &Scope,
        subject_id: Option<&str>,
        limit: usize,
    ) -> MemoryResult<Vec<P2ActiveMemory>> {
        Ok(self
            .heads
            .iter()
            .filter(|(_, revision)| subject_id.is_none_or(|id| revision.subject_id == id))
            .take(limit)
            .map(|(memory_id, revision)| P2ActiveMemory {
                root_memory_id: memory_id.clone(),
                revision: revision.clone(),
            })
            .collect())
    }

    fn read_history(&self, _scope: &Scope, memory_id: &str) -> MemoryResult<Vec<RevisionRecord>> {
        if let Some(history) = self.histories.get(memory_id) {
            return Ok(history.clone());
        }
        self.heads
            .iter()
            .find(|(id, _)| id == memory_id)
            .map(|(_, revision)| vec![revision.clone()])
            .ok_or_else(|| MemoryError::not_found("memory not found"))
    }
}

impl ObjectVectorStore for FakeStore {
    fn read_object(
        &self,
        _scope: &Scope,
        subject_id: &str,
        _as_of: Option<i64>,
    ) -> MemoryResult<Vec<ObjectMemoryView>> {
        Ok(self
            .heads
            .iter()
            .filter(|(_, revision)| revision.subject_id == subject_id)
            .map(|(memory_id, revision)| ObjectMemoryView {
                memory_id: memory_id.clone(),
                revision: revision.clone(),
                conflict: false,
            })
            .collect())
    }

    fn read_history(&self, _scope: &Scope, memory_id: &str) -> MemoryResult<Vec<RevisionRecord>> {
        <Self as P2MemoryStore>::read_history(self, &scope(), memory_id)
    }
}

fn options(store: Arc<FakeStore>, state_store: Option<Arc<dyn P2StateStore>>) -> P2RuntimeOptions {
    P2RuntimeOptions {
        store: Some(Arc::new((*store).clone())),
        vector_store: Some(Arc::new((*store).clone())),
        scope: Some(scope()),
        max_memories: 32,
        half_life_ms: 30.0 * 24.0 * 3_600_000.0,
        weights: DEFAULT_FIVE_FACTOR_WEIGHTS,
        ppr_damping: 0.85,
        ppr_reverse_weight: 0.5,
        dream_enabled: true,
        usage_count: None,
        state_store,
    }
}

fn default_store() -> FakeStore {
    let desk = base_revision(
        "rev-desk",
        "desk",
        "color",
        RecordKind::Observation,
        FacetValue::Text {
            text: "The desk is black.".to_owned(),
        },
    );
    FakeStore::new(
        vec![("mem-desk", desk.clone())],
        &[("mem-desk", vec![desk])],
    )
}

fn item(memory_id: &str, revision_id: &str, facet: &str, authority: &str) -> AwakenedItem {
    AwakenedItem {
        memory_id: memory_id.to_owned(),
        revision_id: revision_id.to_owned(),
        kind: RecordKind::Observation,
        object_id: "desk".to_owned(),
        facet: facet.to_owned(),
        rank: 0.5,
        authority: authority.to_owned(),
        conflict: false,
        knower_id: None,
        knower_type: None,
        source_refs: None,
        observed_at: NOW,
        valid_from: None,
        valid_to: None,
        preview: None,
        signals: Some(RecallSignals {
            recency: 0.5,
            relevance: 0.2,
            actionability: 0.2,
        }),
    }
}

fn trigger(terms: &[&str]) -> WakeTrigger {
    WakeTrigger {
        event: WakeEvent {
            channel: "test".to_owned(),
            origin: None,
            object_ids: Vec::new(),
            terms: terms.iter().map(|term| (*term).to_owned()).collect(),
            text: None,
            at: NOW,
        },
        action_terms: Vec::new(),
        candidates: Vec::new(),
    }
}

#[test]
fn derives_grounded_context_semantic_trees_2c_tables_and_cognition_profiles() {
    let mut desk = base_revision(
        "rev-desk",
        "desk",
        "color",
        RecordKind::Observation,
        FacetValue::Text {
            text: "The desk is black.".to_owned(),
        },
    );
    desk.relation_refs = Some(vec!["rev-score".to_owned()]);
    let mut score = base_revision(
        "rev-score",
        "desk",
        "trust",
        RecordKind::Score,
        FacetValue::Number {
            number: 7.0,
            unit: "score".to_owned(),
        },
    );
    score.knower = Some(Knower {
        knower_id: "u".to_owned(),
        knower_type: KnowerType::Person,
        scale_version: Some("v1".to_owned()),
        reference_frame: None,
    });
    score.change_reason = "calibration".to_owned();
    let metric = base_revision(
        "rev-width",
        "room",
        "width",
        RecordKind::Measure,
        FacetValue::Number {
            number: 3.0,
            unit: "m".to_owned(),
        },
    );
    let store = FakeStore::new(
        vec![
            ("mem-desk", desk.clone()),
            ("mem-score", score.clone()),
            ("mem-width", metric.clone()),
        ],
        &[
            ("mem-desk", vec![desk]),
            ("mem-score", vec![score]),
            ("mem-width", vec![metric]),
        ],
    );
    let store = Arc::new(store);
    let mut runtime = create_p2_runtime(options(store, None)).unwrap();
    runtime.refresh(NOW).unwrap();

    let state = runtime.state();
    let root = state
        .context_tree
        .iter()
        .find(|node| node.id == "context:mem-desk")
        .unwrap();
    assert!(root.expandable);
    assert_eq!(root.kind, ContextNodeKind::Summary);
    assert!(state
        .context_tree
        .iter()
        .any(|node| node.id == "segment:mem-desk:0" && node.pointer == "source:session:seed"));
    assert!(state
        .context_tree
        .iter()
        .any(|node| node.id == "related:mem-desk:mem-score" && node.expandable));
    assert_eq!(
        state
            .semantic_tree
            .iter()
            .find(|node| node.id == "semantic:mem-desk")
            .unwrap()
            .recall_mode,
        RecallMode::Preload
    );
    assert!(state
        .semantic_tree
        .iter()
        .find(|node| node.id == "semantic-subject:room")
        .unwrap()
        .grounded);
    assert!(runtime
        .navigate(&["desk".to_owned()])
        .iter()
        .any(|node| node.pointer == "memory:mem-desk"));
    let measure_keys: Vec<&str> = state
        .tables
        .measures
        .iter()
        .map(|row| row.key.as_str())
        .collect();
    assert_eq!(
        measure_keys,
        vec!["room\u{0000}width\u{0000}measure\u{0000}rev-width"]
    );
    let history = &state.tables.score_history[0];
    assert_eq!(history.scale_version, "v1");
    assert_eq!(history.change_reason, ScoreChangeReason::Calibration);
    assert_eq!(history.key, "desk\u{0000}trust\u{0000}score\u{0000}u\u{0000}v1\u{0000}");
    let profile_subjects: Vec<&str> = state
        .cognition
        .profiles
        .iter()
        .map(|profile| profile.subject_id.as_str())
        .collect();
    assert_eq!(profile_subjects, vec!["desk", "room"]);
    let status = runtime.status();
    assert_eq!(status.context_nodes, state.context_tree.len());
    assert_eq!(status.semantic_nodes, state.semantic_tree.len());
    assert_eq!(status.measures, 1);
    assert_eq!(status.score_history, 1);
    assert_eq!(status.cognition_profiles, 2);
}

#[test]
fn reranks_with_semantic_selection_usage_ppr_and_five_factor_weights() {
    let desk_a = base_revision(
        "rev-a",
        "desk",
        "color",
        RecordKind::Observation,
        FacetValue::Text {
            text: "The desk is black.".to_owned(),
        },
    );
    let mut desk_b = base_revision(
        "rev-b",
        "desk",
        "material",
        RecordKind::Observation,
        FacetValue::Text {
            text: "The desk is metal.".to_owned(),
        },
    );
    desk_b.authority = AuthorityTier::Derived;
    desk_b.observed_at = NOW - 365 * 24 * 3_600_000;
    desk_b.recorded_at = desk_b.observed_at;
    let store = Arc::new(FakeStore::new(
        vec![("mem-a", desk_a.clone()), ("mem-b", desk_b.clone())],
        &[("mem-a", vec![desk_a]), ("mem-b", vec![desk_b])],
    ));
    let mut opts = options(store, None);
    opts.usage_count = Some(Arc::new(|_subject: &str, _facet: &str| 0.0));
    let mut runtime = create_p2_runtime(opts).unwrap();
    runtime.refresh(NOW).unwrap();
    let items = vec![
        item("mem-b", "rev-b", "material", "derived"),
        item("mem-a", "rev-a", "color", "authoritative"),
    ];
    let ranked = runtime.rerank(&items, &trigger(&["desk"]), NOW).unwrap();
    let ids: Vec<&str> = ranked.iter().map(|entry| entry.memory_id.as_str()).collect();
    assert_eq!(ids, vec!["mem-a", "mem-b"]);
    assert!(ranked[0].rank > ranked[1].rank);
}

#[test]
fn keeps_parallel_score_knowers_and_conflicting_measure_currents_in_separate_rows() {
    let alice = {
        let mut rev = base_revision(
            "rev-alice",
            "desk",
            "trust",
            RecordKind::Score,
            FacetValue::Number {
                number: 0.8,
                unit: "score".to_owned(),
            },
        );
        rev.knower = Some(Knower {
            knower_id: "alice".to_owned(),
            knower_type: KnowerType::Person,
            scale_version: Some("v1".to_owned()),
            reference_frame: Some("team".to_owned()),
        });
        rev.change_reason = "new_observation".to_owned();
        rev
    };
    let bob = {
        let mut rev = base_revision(
            "rev-bob",
            "desk",
            "trust",
            RecordKind::Score,
            FacetValue::Number {
                number: 0.3,
                unit: "score".to_owned(),
            },
        );
        rev.knower = Some(Knower {
            knower_id: "bob".to_owned(),
            knower_type: KnowerType::Person,
            scale_version: Some("v1".to_owned()),
            reference_frame: Some("team".to_owned()),
        });
        rev.change_reason = "new_observation".to_owned();
        rev
    };
    let weight_a = base_revision(
        "rev-weight-a",
        "desk",
        "weight",
        RecordKind::Measure,
        FacetValue::Number {
            number: 4.0,
            unit: "kg".to_owned(),
        },
    );
    let mut weight_b = base_revision(
        "rev-weight-b",
        "desk",
        "weight",
        RecordKind::Measure,
        FacetValue::Number {
            number: 5.0,
            unit: "kg".to_owned(),
        },
    );
    weight_b.observed_at = NOW + 1;
    weight_b.recorded_at = NOW + 1;
    let store = Arc::new(FakeStore::new(
        vec![
            ("mem-alice", alice.clone()),
            ("mem-bob", bob.clone()),
            ("mem-weight-a", weight_a.clone()),
            ("mem-weight-b", weight_b.clone()),
        ],
        &[
            ("mem-alice", vec![alice]),
            ("mem-bob", vec![bob]),
            ("mem-weight-a", vec![weight_a]),
            ("mem-weight-b", vec![weight_b]),
        ],
    ));
    let mut runtime = create_p2_runtime(options(store, None)).unwrap();
    runtime.refresh(NOW + 1).unwrap();
    let state = runtime.state();
    assert_eq!(state.tables.measures.len(), 2);
    let keys: std::collections::HashSet<&str> = state
        .tables
        .measures
        .iter()
        .map(|row| row.key.as_str())
        .collect();
    assert_eq!(keys.len(), 2);
    let mut knowers: Vec<&str> = state
        .tables
        .score_history
        .iter()
        .map(|row| row.knower_id.as_deref().unwrap_or(""))
        .collect();
    knowers.sort();
    assert_eq!(knowers, vec!["alice", "bob"]);
    assert_eq!(state.tables.score_distributions.len(), 2);
}

#[test]
fn recomputes_score_distributions_and_applies_rate_gated_feedback_once_per_row() {
    let store = Arc::new(default_store());
    let mut runtime = create_p2_runtime(options(store, None)).unwrap();
    runtime
        .record_feedback(
            ExperienceFeedbackKind::Reinforcement,
            "desk",
            "keep dark",
            Some(NOW),
        )
        .unwrap();
    runtime
        .record_feedback(
            ExperienceFeedbackKind::Reinforcement,
            "desk",
            "second",
            Some(NOW + 1_000),
        )
        .unwrap();
    runtime
        .record_feedback(
            ExperienceFeedbackKind::Correction,
            "desk",
            "fix color",
            Some(NOW),
        )
        .unwrap();
    assert_eq!(runtime.apply_feedback(NOW).unwrap(), 2);
    assert_eq!(runtime.apply_feedback(NOW + 1_000).unwrap(), 0);
    assert_eq!(runtime.apply_feedback(NOW + 60_001).unwrap(), 1);
    assert_eq!(runtime.apply_feedback(NOW + 60_002).unwrap(), 0);
    assert!(runtime
        .state()
        .cognition
        .decisions
        .iter()
        .any(|step| step.action == "feedback:correction"));
    assert_eq!(runtime.recalc_distributions(NOW).unwrap(), 0);
}

#[test]
fn runs_all_five_background_jobs_when_cold_maintenance_is_available() {
    let store = Arc::new(default_store());
    let mut runtime = create_p2_runtime(options(store, None)).unwrap();
    let maintain_calls = Arc::new(Mutex::new(0usize));
    let maintain_calls_clone = maintain_calls.clone();
    let mut maintain = move || {
        *maintain_calls_clone.lock().unwrap() += 1;
    };
    let outcome = runtime.run_background(Some(&mut maintain));
    assert_eq!(
        outcome.ran,
        vec![
            P2TaskKind::TreeRebuild,
            P2TaskKind::DistributionRecalc,
            P2TaskKind::CalibrationUpdate,
            P2TaskKind::FeedbackApply,
            P2TaskKind::HotColdMigration,
        ]
    );
    assert!(outcome.failed.is_empty());
    assert_eq!(*maintain_calls.lock().unwrap(), 1);
    let without_cold = runtime.run_background(None);
    assert_eq!(without_cold.skipped, vec![P2TaskKind::HotColdMigration]);
}

#[test]
fn persists_and_reloads_trees_tables_dreams_and_feedback_across_runtimes() {
    let root = temp_dir("persist");
    let path = root.join("p2.json");
    let store = Arc::new(default_store());
    let state_store: Arc<dyn P2StateStore> = Arc::new(create_file_p2_state_store(path.clone()));
    let mut first = create_p2_runtime(options(store.clone(), Some(state_store))).unwrap();
    first.refresh(NOW).unwrap();
    let proposed = first
        .propose_dream(RuntimeDreamInput {
            summary: "The desk changed color".to_owned(),
            source_revisions: vec!["rev-desk".to_owned()],
            created_at: Some(NOW),
        })
        .unwrap();
    assert_eq!(proposed.status, DreamStatus::PendingApproval);
    let duplicate = first
        .propose_dream(RuntimeDreamInput {
            summary: "The desk changed color".to_owned(),
            source_revisions: vec!["rev-desk".to_owned()],
            created_at: Some(NOW + 1),
        })
        .unwrap();
    assert_eq!(duplicate.proposal_id, proposed.proposal_id);
    assert_eq!(
        first
            .decide_dream(&proposed.proposal_id, DreamDecision::Approved)
            .unwrap()
            .unwrap()
            .status,
        DreamStatus::Approved
    );
    first.refresh(NOW + 1).unwrap();
    assert!(first
        .state()
        .context_tree
        .iter()
        .any(|node| node.id == format!("dream-view:{}", proposed.proposal_id)));
    assert!(first
        .state()
        .semantic_tree
        .iter()
        .any(|node| node.id == format!("semantic-dream:{}", proposed.proposal_id)));
    first
        .record_feedback(
            ExperienceFeedbackKind::Preference,
            "desk",
            "prefer black",
            Some(NOW),
        )
        .unwrap();
    assert_eq!(first.apply_feedback(NOW).unwrap(), 1);

    let raw_text = fs::read_to_string(&path).unwrap();
    let raw: Value = serde_json::from_str(&raw_text).unwrap();
    assert_eq!(
        read_snapshot(&raw).unwrap().dreams.proposals[0].status,
        DreamStatus::Approved
    );

    let state_store: Arc<dyn P2StateStore> = Arc::new(create_file_p2_state_store(path.clone()));
    let mut second = create_p2_runtime(options(store, Some(state_store))).unwrap();
    assert_eq!(second.state().dreams.proposals.len(), 1);
    assert_eq!(second.status().context_nodes, first.status().context_nodes);
    assert_eq!(second.status().feedback, 1);
    assert_eq!(second.apply_feedback(NOW + 300_000).unwrap(), 0);
    second.refresh(NOW + 2).unwrap();
    assert!(second
        .decide_dream(&proposed.proposal_id, DreamDecision::Rejected)
        .unwrap()
        .is_none());
    let rejected = second
        .propose_dream(RuntimeDreamInput {
            summary: "Rejected proposal".to_owned(),
            source_revisions: vec!["rev-desk".to_owned()],
            created_at: Some(NOW),
        })
        .unwrap();
    assert_eq!(rejected.status, DreamStatus::PendingApproval);
    second
        .decide_dream(&rejected.proposal_id, DreamDecision::Rejected)
        .unwrap();
    second.refresh(NOW + 3).unwrap();
    assert!(!second
        .state()
        .semantic_tree
        .iter()
        .any(|node| node.id == format!("semantic-dream:{}", rejected.proposal_id)));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn fails_loud_on_a_corrupt_persisted_snapshot() {
    let root = temp_dir("corrupt");
    let path = root.join("p2.json");
    fs::write(&path, "{\"version\":1,\"contextTree\":\"bad\"}\n").unwrap();
    let store = Arc::new(default_store());
    let state_store: Arc<dyn P2StateStore> = Arc::new(create_file_p2_state_store(path));
    let error = create_p2_runtime(options(store, Some(state_store)))
        .err()
        .expect("corrupt snapshot must fail");
    assert!(error.detail().contains("P2 snapshot"), "{}", error.detail());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn bounds_tree_children_trigger_terms_decisions_and_feedback() {
    let main_text = (0..30)
        .map(|index| format!("word{index}"))
        .collect::<Vec<_>>()
        .join(" ");
    let mut main = base_revision(
        "rev-main",
        "desk",
        "main",
        RecordKind::Observation,
        FacetValue::Text { text: main_text },
    );
    main.source_refs = (0..6).map(|index| format!("src:{index}")).collect();
    main.relation_refs = Some((1..=5).map(|index| format!("rev-{index}")).collect());
    let mut heads = vec![("mem-main".to_owned(), main.clone())];
    let mut histories = vec![("mem-main".to_owned(), vec![main])];
    for index in 1..=5 {
        let revision = base_revision(
            &format!("rev-{index}"),
            "desk",
            &format!("facet{index}"),
            RecordKind::Observation,
            FacetValue::Text {
                text: format!("other {index}"),
            },
        );
        let memory_id = format!("mem-{index}");
        heads.push((memory_id.clone(), revision.clone()));
        histories.push((memory_id, vec![revision]));
    }
    let store = Arc::new(FakeStore::new(
        heads.iter().map(|(id, rev)| (id.as_str(), rev.clone())).collect(),
        &histories
            .iter()
            .map(|(id, revs)| (id.as_str(), revs.clone()))
            .collect::<Vec<_>>(),
    ));
    let mut runtime = create_p2_runtime(options(store, None)).unwrap();
    runtime.refresh(NOW).unwrap();
    let state = runtime.state();
    let related_children = state
        .context_tree
        .iter()
        .filter(|node| node.parent_id.as_deref() == Some("related:mem-main"))
        .count();
    assert_eq!(related_children, 3);
    let segment_children = state
        .context_tree
        .iter()
        .filter(|node| node.parent_id.as_deref() == Some("evidence:mem-main"))
        .count();
    assert_eq!(segment_children, 4);
    for node in &state.semantic_tree {
        assert!(node.trigger_terms.len() <= 16);
    }
    let semantic_main = state
        .semantic_tree
        .iter()
        .find(|node| node.id == "semantic:mem-main")
        .unwrap();
    assert_eq!(semantic_main.trigger_terms.len(), 16);
    for index in 0..300 {
        runtime
            .record_decision(CognitionDecisionStep {
                decision_id: format!("d{index}"),
                subject_id: "desk".to_owned(),
                action: "step".to_owned(),
                evidence: Vec::new(),
                at: NOW,
            })
            .unwrap();
        runtime
            .record_feedback(
                ExperienceFeedbackKind::Correction,
                "desk",
                &format!("body {index}"),
                Some(NOW + index),
            )
            .unwrap();
    }
    let state = runtime.state();
    assert_eq!(state.cognition.decisions.len(), 256);
    assert_eq!(state.cognition.decisions[0].decision_id, "d44");
    assert_eq!(state.cognition.feedback.len(), 256);
    assert_eq!(state.cognition.feedback[0].body, "body 44");
}

#[test]
fn refuses_mismatched_missing_and_ungrounded_expansion_nodes() {
    let store = Arc::new(default_store());
    let mut runtime = create_p2_runtime(options(store, None)).unwrap();
    runtime.refresh(NOW).unwrap();
    let summary_tool = P2_EXPANSION_TOOLS[0];
    let evidence_tool = P2_EXPANSION_TOOLS[1];
    let expanded = expand_p2_node(&runtime, &summary_tool, "context:mem-desk", 8192);
    assert!(expanded.contains("\"id\":\"evidence:mem-desk\""), "{expanded}");
    assert!(expand_p2_node(&runtime, &summary_tool, "context:missing", 8192)
        .contains("MEMORY_NOT_FOUND"));
    assert!(expand_p2_node(&runtime, &evidence_tool, "context:mem-desk", 8192)
        .contains("MEMORY_EXPANSION_INVALID"));
    assert!(expand_p2_node(&runtime, &summary_tool, "   ", 8192)
        .contains("MEMORY_INPUT_INVALID"));

    struct StaticStore(Value);
    impl P2StateStore for StaticStore {
        fn load(&self) -> MemoryResult<Option<Value>> {
            Ok(Some(self.0.clone()))
        }
        fn save(&self, _snapshot: &Value) -> MemoryResult<()> {
            Ok(())
        }
    }
    let raw = json!({
        "version": 1,
        "contextTree": [{
            "id": "context:red",
            "kind": "summary",
            "summary": "red",
            "pointer": "memory:missing",
            "depth": 0,
            "expandable": false,
            "ungrounded": true
        }],
        "semanticTree": [],
        "tables": { "measures": [], "scoreHistory": [], "scoreDistributions": [] },
        "cognition": {
            "profiles": [],
            "decisions": [],
            "feedback": [],
            "feedbackAppliedAt": {},
            "appliedFeedbackKeys": []
        },
        "dreams": { "proposals": [] }
    });
    let mut opts = options(Arc::new(default_store()), None);
    opts.state_store = Some(Arc::new(StaticStore(raw)));
    let ungrounded = create_p2_runtime(opts).unwrap();
    assert!(expand_p2_node(&ungrounded, &summary_tool, "context:red", 8192)
        .contains("MEMORY_NODE_UNGROUNDED"));
}
