// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::collections::BTreeMap;

use dao_memory::*;

#[test]
fn exposes_five_expansion_tool_contracts() {
    let names: Vec<&str> = P2_EXPANSION_TOOLS.iter().map(|tool| tool.name).collect();
    assert_eq!(
        names,
        vec![
            "expand_summary",
            "expand_evidence",
            "expand_evidence_segment",
            "expand_trajectory",
            "expand_related",
        ]
    );
}

#[test]
fn grounds_context_pointers_and_stops_expansion_at_red_nodes() {
    let tree = build_context_tree(
        &[
            ContextTreeRecord {
                id: "root".to_owned(),
                kind: ContextNodeKind::Summary,
                parent_id: None,
                summary: "root".to_owned(),
                pointer: "mem:root".to_owned(),
            },
            ContextTreeRecord {
                id: "child".to_owned(),
                kind: ContextNodeKind::Evidence,
                parent_id: Some("root".to_owned()),
                summary: "child".to_owned(),
                pointer: "mem:child".to_owned(),
            },
            ContextTreeRecord {
                id: "red".to_owned(),
                kind: ContextNodeKind::Related,
                parent_id: Some("root".to_owned()),
                summary: "red".to_owned(),
                pointer: "mem:missing".to_owned(),
            },
            ContextTreeRecord {
                id: "red-child".to_owned(),
                kind: ContextNodeKind::EvidenceSegment,
                parent_id: Some("red".to_owned()),
                summary: "under red".to_owned(),
                pointer: "mem:child".to_owned(),
            },
        ],
        &|pointer| pointer != "mem:missing",
    )
    .unwrap();
    let shape: Vec<(&str, i64, bool)> = tree
        .iter()
        .map(|node| (node.id.as_str(), node.depth, node.expandable))
        .collect();
    assert_eq!(
        shape,
        vec![
            ("root", 0, true),
            ("child", 1, true),
            ("red", 1, false),
            ("red-child", 2, true),
        ]
    );
    let root_children: Vec<String> = expand_context_node(&tree, "root")
        .unwrap()
        .children
        .iter()
        .map(|node| node.id.clone())
        .collect();
    assert_eq!(root_children, vec!["child", "red"]);
    let red = expand_context_node(&tree, "red").unwrap();
    assert!(red.node.ungrounded);
    assert!(red.children.is_empty());
    assert!(expand_context_node(&tree, "missing").is_none());
}

#[test]
fn rejects_cycles_and_missing_parents_and_duplicates_in_tree_input() {
    let cyclic = build_context_tree(
        &[
            ContextTreeRecord {
                id: "a".to_owned(),
                kind: ContextNodeKind::Summary,
                parent_id: Some("b".to_owned()),
                summary: "a".to_owned(),
                pointer: "p".to_owned(),
            },
            ContextTreeRecord {
                id: "b".to_owned(),
                kind: ContextNodeKind::Summary,
                parent_id: Some("a".to_owned()),
                summary: "b".to_owned(),
                pointer: "p".to_owned(),
            },
        ],
        &|_| true,
    )
    .unwrap_err();
    assert!(cyclic.contains("cyclic"), "{cyclic}");
    let missing = build_context_tree(
        &[ContextTreeRecord {
            id: "a".to_owned(),
            kind: ContextNodeKind::Summary,
            parent_id: Some("none".to_owned()),
            summary: "a".to_owned(),
            pointer: "p".to_owned(),
        }],
        &|_| true,
    )
    .unwrap_err();
    assert!(missing.contains("missing parent"), "{missing}");
    let duplicate = build_context_tree(
        &[
            ContextTreeRecord {
                id: "a".to_owned(),
                kind: ContextNodeKind::Summary,
                parent_id: None,
                summary: "a".to_owned(),
                pointer: "p".to_owned(),
            },
            ContextTreeRecord {
                id: "a".to_owned(),
                kind: ContextNodeKind::Summary,
                parent_id: None,
                summary: "dup".to_owned(),
                pointer: "p".to_owned(),
            },
        ],
        &|_| true,
    )
    .unwrap_err();
    assert!(duplicate.contains("duplicate"), "{duplicate}");
}

#[test]
fn navigates_preloaded_summaries_and_matching_jit_nodes_only_when_grounded() {
    let nodes = build_semantic_tree(
        &[
            SemanticTreeInput {
                id: "root".to_owned(),
                summary: "root".to_owned(),
                trigger_terms: Vec::new(),
                pointer: "mem:root".to_owned(),
                recall_mode: RecallMode::Preload,
                authority_tier: "source".to_owned(),
                parent_id: None,
            },
            SemanticTreeInput {
                id: "coffee".to_owned(),
                summary: "coffee".to_owned(),
                trigger_terms: vec!["Coffee".to_owned()],
                pointer: "mem:coffee".to_owned(),
                recall_mode: RecallMode::Jit,
                authority_tier: "inferred".to_owned(),
                parent_id: Some("root".to_owned()),
            },
            SemanticTreeInput {
                id: "red".to_owned(),
                summary: "red".to_owned(),
                trigger_terms: vec!["coffee".to_owned()],
                pointer: "mem:gone".to_owned(),
                recall_mode: RecallMode::Jit,
                authority_tier: "inferred".to_owned(),
                parent_id: Some("root".to_owned()),
            },
        ],
        &|pointer| pointer != "mem:gone",
    )
    .unwrap();
    let coffee = nodes.iter().find(|node| node.id == "coffee").unwrap();
    assert_eq!(coffee.depth, 1);
    assert!(coffee.grounded);
    assert!(coffee.children.is_empty());
    let root = nodes.iter().find(|node| node.id == "root").unwrap();
    assert_eq!(root.children, vec!["coffee", "red"]);
    let ids = |terms: &[&str]| -> Vec<String> {
        navigate_semantic_tree(
            &nodes,
            &terms.iter().map(|term| (*term).to_owned()).collect::<Vec<_>>(),
            8,
        )
        .into_iter()
        .map(|node| node.id)
        .collect()
    };
    assert_eq!(ids(&["coffee"]), vec!["root", "coffee"]);
    assert_eq!(ids(&[]), vec!["root"]);
    let duplicate = build_semantic_tree(
        &[
            SemanticTreeInput {
                id: "root".to_owned(),
                summary: "r".to_owned(),
                trigger_terms: Vec::new(),
                pointer: "p".to_owned(),
                recall_mode: RecallMode::Preload,
                authority_tier: "a".to_owned(),
                parent_id: None,
            },
            SemanticTreeInput {
                id: "root".to_owned(),
                summary: "r".to_owned(),
                trigger_terms: Vec::new(),
                pointer: "p".to_owned(),
                recall_mode: RecallMode::Preload,
                authority_tier: "a".to_owned(),
                parent_id: None,
            },
        ],
        &|_| true,
    )
    .unwrap_err();
    assert!(duplicate.contains("duplicate"), "{duplicate}");
}

#[test]
fn computes_usage_weighted_ppr_with_reverse_edges_and_normalized_ranks() {
    let graph = PprGraph {
        edges: vec![
            PprEdge {
                from: "a".to_owned(),
                to: "b".to_owned(),
                weight: None,
            },
            PprEdge {
                from: "b".to_owned(),
                to: "c".to_owned(),
                weight: Some(2.0),
            },
        ],
        usage: BTreeMap::from([("a".to_owned(), 10.0), ("b".to_owned(), 0.0), ("c".to_owned(), 0.0)]),
    };
    let ranks = compute_usage_ppr(&graph, &PprOptions::default()).unwrap();
    let uniform_graph = PprGraph {
        edges: graph.edges.clone(),
        usage: BTreeMap::new(),
    };
    let uniform = compute_usage_ppr(&uniform_graph, &PprOptions::default()).unwrap();
    let keys: Vec<&String> = ranks.keys().collect();
    assert_eq!(keys, vec!["a", "b", "c"]);
    assert!(ranks["a"] > uniform["a"]);
    let sum: f64 = ranks.values().sum();
    assert!((sum - 1.0).abs() < 1e-6, "sum={sum}");
    assert!(compute_usage_ppr(&PprGraph::default(), &PprOptions::default())
        .unwrap()
        .is_empty());
    let bad_damping = compute_usage_ppr(
        &PprGraph::default(),
        &PprOptions {
            damping: 2.0,
            ..PprOptions::default()
        },
    )
    .unwrap_err();
    assert!(bad_damping.contains("damping"), "{bad_damping}");
    let bad_weight = compute_usage_ppr(
        &PprGraph {
            edges: vec![PprEdge {
                from: "a".to_owned(),
                to: "b".to_owned(),
                weight: Some(0.0),
            }],
            usage: BTreeMap::new(),
        },
        &PprOptions::default(),
    )
    .unwrap_err();
    assert!(bad_weight.contains("positive"), "{bad_weight}");
}

#[test]
fn combines_five_gravity_factors_and_recency_decay() {
    let recency = recency_factor(0, 1000, 1000.0).unwrap();
    assert!((recency - 0.5).abs() < 1e-6);
    assert_eq!(recency_factor(0, 0, 1000.0).unwrap(), 1.0);
    let bad_half_life = recency_factor(0, 1, 0.0).unwrap_err();
    assert!(bad_half_life.contains("halfLifeMs"), "{bad_half_life}");
    let gravity = compute_five_factor_gravity(
        FiveFactorInput {
            semantic: 1.0,
            cooccurrence: 2.0,
            recency,
            source_trust: 0.5,
            task_relevance: 0.0,
        },
        DEFAULT_FIVE_FACTOR_WEIGHTS,
    )
    .unwrap();
    assert_eq!(gravity.factors.cooccurrence, 1.0);
    assert!(gravity.total > 0.0 && gravity.total <= 1.0);
    let bad_weights = compute_five_factor_gravity(
        gravity.factors,
        FiveFactorWeights {
            semantic: 0.0,
            cooccurrence: 0.0,
            recency: 0.0,
            source_trust: 0.0,
            task_relevance: 0.0,
        },
    )
    .unwrap_err();
    assert!(bad_weights.contains("positive"), "{bad_weights}");
}

#[test]
fn runs_handlers_by_priority_within_budget_and_reports_failures_and_skips() {
    let mut order: Vec<P2TaskKind> = Vec::new();
    let available = |kind: P2TaskKind| {
        matches!(
            kind,
            P2TaskKind::TreeRebuild | P2TaskKind::DistributionRecalc | P2TaskKind::FeedbackApply
        )
    };
    let outcome = run_p2_tasks(
        &P2_BACKGROUND_TASKS,
        Some(50_000),
        available,
        |kind| {
            order.push(kind);
            match kind {
                P2TaskKind::DistributionRecalc => Err("disk full".to_owned()),
                _ => Ok(()),
            }
        },
    );
    assert_eq!(
        order,
        vec![P2TaskKind::TreeRebuild, P2TaskKind::DistributionRecalc]
    );
    assert_eq!(outcome.ran, vec![P2TaskKind::TreeRebuild]);
    assert_eq!(outcome.failed.len(), 1);
    assert_eq!(outcome.failed[0].kind, P2TaskKind::DistributionRecalc);
    assert_eq!(outcome.failed[0].error, "disk full");
    assert_eq!(
        outcome.skipped,
        vec![
            P2TaskKind::CalibrationUpdate,
            P2TaskKind::FeedbackApply,
            P2TaskKind::HotColdMigration,
        ]
    );
    assert_eq!(P2_BACKGROUND_TASKS.len(), 5);
}

#[test]
fn upserts_measures_appends_score_history_and_recomputes_distributions() {
    let key = two_c_measure_key("alice", "coffee", "cups", None);
    assert_eq!(key, "alice\u{0000}coffee\u{0000}cups");
    let mut tables = TwoCTables::default();
    tables = upsert_measure_kv(
        &tables,
        MeasureKvRow {
            key: key.clone(),
            subject_id: "alice".to_owned(),
            facet_id: "coffee".to_owned(),
            value: 2.0,
            unit: "cups".to_owned(),
            observed_at: 20,
            authority: "source".to_owned(),
            source_refs: vec!["s1".to_owned()],
            memory_id: None,
            revision_id: None,
        },
    );
    tables = upsert_measure_kv(
        &tables,
        MeasureKvRow {
            key: key.clone(),
            subject_id: "alice".to_owned(),
            facet_id: "coffee".to_owned(),
            value: 1.0,
            unit: "cups".to_owned(),
            observed_at: 10,
            authority: "source".to_owned(),
            source_refs: vec!["s0".to_owned()],
            memory_id: None,
            revision_id: None,
        },
    );
    assert_eq!(tables.measures[0].value, 2.0);
    let score_row = |score: f64, computed_at: i64, reason: ScoreChangeReason| ScoreHistoryRow {
        key: key.clone(),
        score,
        scale_version: "v1".to_owned(),
        computed_at,
        change_reason: reason,
        knower_id: None,
        knower_type: None,
        reference_frame: None,
        memory_id: None,
        revision_id: None,
        authority: None,
        source_refs: None,
    };
    tables = append_score_history(
        &tables,
        score_row(0.4, 1, ScoreChangeReason::NewObservation),
    );
    tables = append_score_history(&tables, score_row(0.4, 2, ScoreChangeReason::Calibration));
    assert_eq!(tables.score_history.len(), 1);
    tables = append_score_history(&tables, score_row(0.8, 3, ScoreChangeReason::Correction));
    tables = recompute_score_distribution(&tables, &key, 10);
    let distribution = &tables.score_distributions[0];
    assert_eq!(distribution.count, 2);
    assert_eq!(distribution.min, 0.4);
    assert_eq!(distribution.max, 0.8);
    assert_eq!(distribution.updated_at, 10);
    assert!((distribution.mean - 0.6).abs() < 1e-9);
    assert!((distribution.std_dev - 0.2).abs() < 1e-9);
    tables = recompute_score_distribution(&tables, "other", 10);
    assert_eq!(tables.score_distributions.len(), 1);
}

#[test]
fn projects_profiles_and_gates_feedback_at_per_kind_rates() {
    let profile = project_cognition_profile(
        "alice",
        &["coffee".to_owned(), "drink".to_owned(), "coffee".to_owned()],
        5,
    );
    assert_eq!(profile.subject_id, "alice");
    assert_eq!(profile.facet_count, 2);
    assert_eq!(profile.facets, vec!["coffee", "drink"]);
    assert_eq!(profile.updated_at, 5);
    assert!(should_apply_feedback(
        ExperienceFeedbackKind::Correction,
        Some(100),
        100
    ));
    assert!(!should_apply_feedback(
        ExperienceFeedbackKind::Reinforcement,
        Some(100),
        100 + 59_999
    ));
    assert!(should_apply_feedback(
        ExperienceFeedbackKind::Reinforcement,
        Some(100),
        100 + 60_000
    ));
    assert!(should_apply_feedback(
        ExperienceFeedbackKind::Warning,
        None,
        0
    ));
}

#[test]
fn keeps_pending_dream_proposals_out_of_recall_until_approved() {
    let sandbox = create_dream_sandbox();
    let (sandbox, created) = propose_dream(
        &sandbox,
        DreamProposalInput {
            proposal_id: "d1".to_owned(),
            summary: "coffee plus tea".to_owned(),
            source_revisions: vec!["r1".to_owned(), "r2".to_owned()],
            created_at: 1,
        },
    );
    assert_eq!(created.status, DreamStatus::PendingApproval);
    let (same_sandbox, duplicate) = propose_dream(
        &sandbox,
        DreamProposalInput {
            proposal_id: "d1".to_owned(),
            summary: "duplicate".to_owned(),
            source_revisions: Vec::new(),
            created_at: 2,
        },
    );
    assert_eq!(duplicate.summary, "coffee plus tea");
    assert_eq!(same_sandbox, sandbox);
    assert!(recallable_dreams(&sandbox).is_empty());
    assert_eq!(
        decide_dream(&sandbox, "missing", DreamDecision::Approved),
        sandbox
    );
    let approved = decide_dream(&sandbox, "d1", DreamDecision::Approved);
    let recallable: Vec<String> = recallable_dreams(&approved)
        .into_iter()
        .map(|item| item.proposal_id)
        .collect();
    assert_eq!(recallable, vec!["d1"]);
    assert_eq!(
        decide_dream(&approved, "d1", DreamDecision::Rejected),
        approved
    );
}

#[test]
fn preempts_the_lowest_priority_background_task_for_a_dream_run() {
    let tasks = &P2_BACKGROUND_TASKS[0..3];
    assert_eq!(
        preemptable_task(tasks).map(|task| task.kind),
        Some(P2TaskKind::CalibrationUpdate)
    );
    assert!(preemptable_task(&[]).is_none());
}
