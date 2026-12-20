// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use dao_core::ledger::{RecordKind, Scope};
use dao_memory::*;
use serde_json::json;

fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "dao-memory-p2gate-t15-{}-{label}-{sequence}",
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

fn sample_item() -> AwakenedItem {
    AwakenedItem {
        memory_id: "mem-1".to_owned(),
        revision_id: "rev-1".to_owned(),
        kind: RecordKind::Observation,
        object_id: "desk".to_owned(),
        facet: "color".to_owned(),
        rank: 0.42,
        authority: "authoritative".to_owned(),
        conflict: false,
        knower_id: None,
        knower_type: None,
        source_refs: None,
        observed_at: 100,
        valid_from: None,
        valid_to: None,
        preview: None,
        signals: None,
    }
}

fn sample_trigger() -> WakeTrigger {
    WakeTrigger {
        event: WakeEvent {
            channel: "test".to_owned(),
            origin: None,
            object_ids: Vec::new(),
            terms: vec!["desk".to_owned()],
            text: None,
            at: 100,
        },
        action_terms: Vec::new(),
        candidates: Vec::new(),
    }
}

#[test]
fn p2_defaults_disabled_and_every_p2_surface_returns_memory_disabled() {
    let root = temp_dir("disabled");
    let state_path = root.join("p2.json");
    let mut config = MemoryCoreConfig::default();
    assert!(!config.p2_enabled);
    assert!(config.p2_dream_enabled);
    assert!(config.p2_expansion_tools);
    assert!(config.p2_attention);
    assert_eq!(config.p2_max_memories, 128);
    assert_eq!(config.p2_ppr_damping, 0.85);
    assert_eq!(config.p2_semantic_weight, 0.35);
    config.p2_state_path = state_path.to_string_lossy().into_owned();
    let mut gate = P2Gate::from_config(&config, None, None, Some(scope()), None).unwrap();
    assert!(!gate.is_enabled());
    assert!(!gate.expansion_tools_enabled());
    assert!(!gate.attention_enabled());
    assert!(!gate.background_timer_enabled());
    assert!(!state_path.exists());

    let assert_disabled = |result: MemoryResult<()>| {
        let error = result.err().expect("expected MEMORY_DISABLED");
        assert_eq!(error.code(), MemoryErrorCode::Disabled);
        assert_eq!(error.code_str(), "MEMORY_DISABLED");
    };
    assert_disabled(gate.read_p2_status().map(|_| ()));
    assert_disabled(gate.expand_tool("expand_summary", "context:x", 1024).map(|_| ()));
    assert_disabled(gate.run_p2_maintenance(None).map(|_| ()));
    assert_disabled(gate.propose_dream("dream", &["rev-1".to_owned()]).map(|_| ()));
    assert_disabled(gate.list_dream_proposals().map(|_| ()));
    assert_disabled(
        gate.decide_dream_proposal("proposal", DreamDecision::Approved)
            .map(|_| ()),
    );
    assert_disabled(
        gate.record_experience_feedback(ExperienceFeedbackKind::Correction, "desk", "fix")
            .map(|_| ()),
    );
    assert!(!state_path.exists());
    let items = vec![sample_item()];
    let unchanged = gate
        .maybe_rerank(&items, &sample_trigger(), 100)
        .unwrap();
    assert_eq!(unchanged, items);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn p2_enabled_exposes_tree_dream_feedback_maintenance_and_persists_snapshot() {
    let root = temp_dir("enabled");
    let state_path = root.join("p2.json");
    let mut config = MemoryCoreConfig {
        p2_enabled: true,
        p2_state_path: state_path.to_string_lossy().into_owned(),
        p2_background_interval_ms: 1_000,
        ..Default::default()
    };
    config.p2_max_memories = 16;
    let mut gate = P2Gate::from_config(&config, None, None, Some(scope()), None).unwrap();
    assert!(gate.is_enabled());
    assert!(gate.expansion_tools_enabled());
    assert!(gate.attention_enabled());
    assert!(gate.background_timer_enabled());
    let status = gate.read_p2_status().unwrap();
    assert_eq!(status.context_nodes, 0);

    let expanded = gate
        .expand_tool("expand_summary", "context:missing", 1024)
        .unwrap();
    assert!(expanded.contains("MEMORY_NOT_FOUND"), "{expanded}");
    let unknown_tool = gate
        .expand_tool("expand_unknown", "context:x", 1024)
        .unwrap_err();
    assert_eq!(unknown_tool.code(), MemoryErrorCode::InputInvalid);

    let proposal = gate
        .propose_dream("  The desk changed color  ", &["rev-desk".to_owned()])
        .unwrap();
    assert_eq!(proposal.summary, "The desk changed color");
    assert_eq!(proposal.status, DreamStatus::PendingApproval);
    assert_eq!(gate.list_dream_proposals().unwrap().len(), 1);
    let approved = gate
        .decide_dream_proposal(&proposal.proposal_id, DreamDecision::Approved)
        .unwrap();
    assert_eq!(approved.status, DreamStatus::Approved);
    assert!(state_path.exists());
    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&state_path).unwrap()).unwrap();
    assert_eq!(saved["version"], 1);
    assert_eq!(saved["dreams"]["proposals"].as_array().unwrap().len(), 1);

    let feedback = gate
        .record_experience_feedback(ExperienceFeedbackKind::Reinforcement, "desk", " keep dark ")
        .unwrap();
    assert_eq!(feedback.subject_id, "desk");
    assert_eq!(feedback.body, "keep dark");
    let outcome = gate.run_p2_maintenance(None).unwrap();
    assert_eq!(
        outcome.ran,
        vec![
            P2TaskKind::TreeRebuild,
            P2TaskKind::DistributionRecalc,
            P2TaskKind::CalibrationUpdate,
            P2TaskKind::FeedbackApply,
        ]
    );
    assert_eq!(outcome.skipped, vec![P2TaskKind::HotColdMigration]);
    let items = vec![sample_item()];
    let reranked = gate.maybe_rerank(&items, &sample_trigger(), 100).unwrap();
    assert_eq!(reranked.len(), 1);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn per_feature_switches_gate_expansion_dream_attention_and_timer() {
    let config = MemoryCoreConfig {
        p2_enabled: true,
        p2_expansion_tools: false,
        p2_attention: false,
        p2_dream_enabled: false,
        p2_background_interval_ms: 0,
        ..Default::default()
    };
    let mut gate = P2Gate::from_config(&config, None, None, Some(scope()), None).unwrap();
    assert!(gate.is_enabled());
    assert!(!gate.expansion_tools_enabled());
    assert!(!gate.attention_enabled());
    assert!(!gate.background_timer_enabled());
    assert_eq!(
        gate.expand_tool("expand_summary", "context:x", 1024)
            .unwrap_err()
            .code(),
        MemoryErrorCode::Disabled
    );
    assert_eq!(
        gate.propose_dream("dream", &["rev-1".to_owned()])
            .unwrap_err()
            .code(),
        MemoryErrorCode::Disabled
    );
    assert_eq!(
        gate.decide_dream_proposal("id", DreamDecision::Approved)
            .unwrap_err()
            .code(),
        MemoryErrorCode::Disabled
    );
    assert!(gate.list_dream_proposals().unwrap().is_empty());
    let items = vec![sample_item()];
    let unchanged = gate
        .maybe_rerank(&items, &sample_trigger(), 100)
        .unwrap();
    assert_eq!(unchanged, items);
    assert!(gate.read_p2_status().is_ok());
    // Feedback is not gated by the dream switch.
    assert!(gate
        .record_experience_feedback(ExperienceFeedbackKind::Warning, "desk", "careful")
        .is_ok());
}

#[test]
fn dream_and_feedback_requests_validate_bounds() {
    let config = MemoryCoreConfig {
        p2_enabled: true,
        ..Default::default()
    };
    let mut gate = P2Gate::from_config(&config, None, None, None, None).unwrap();
    assert_eq!(
        gate.propose_dream("   ", &["rev-1".to_owned()])
            .unwrap_err()
            .code(),
        MemoryErrorCode::InputInvalid
    );
    assert_eq!(
        gate.propose_dream("dream", &[])
            .unwrap_err()
            .code(),
        MemoryErrorCode::InputInvalid
    );
    assert_eq!(
        gate.propose_dream(&"x".repeat(513), &["rev-1".to_owned()])
            .unwrap_err()
            .code(),
        MemoryErrorCode::InputInvalid
    );
    assert_eq!(
        gate.propose_dream("dream", &["".to_owned()])
            .unwrap_err()
            .code(),
        MemoryErrorCode::InputInvalid
    );
    assert_eq!(
        gate.decide_dream_proposal("  ", DreamDecision::Approved)
            .unwrap_err()
            .code(),
        MemoryErrorCode::InputInvalid
    );
    assert_eq!(
        gate.record_experience_feedback(ExperienceFeedbackKind::Correction, " ", "fix")
            .unwrap_err()
            .code(),
        MemoryErrorCode::InputInvalid
    );
    assert_eq!(
        gate.record_experience_feedback(ExperienceFeedbackKind::Correction, "desk", "  ")
            .unwrap_err()
            .code(),
        MemoryErrorCode::InputInvalid
    );
    let proposal = gate
        .propose_dream("dream", &[" rev-1 ".to_owned(), "rev-1".to_owned()])
        .unwrap();
    assert_eq!(proposal.source_revisions, vec!["rev-1"]);
}

#[test]
fn config_document_reads_p2_and_forgetting_fields_with_contract_defaults() {
    let loaded = dao_config::load_config_str(&json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "p2Enabled": true,
                "p2StatePath": "/tmp/p2.json",
                "p2DreamEnabled": false,
                "p2MaxMemories": 9,
                "p2SemanticWeight": 0.5,
                "p2BackgroundIntervalMs": 1234,
                "forgettingEnabled": true,
                "forgettingCompressAfterMs": 4321,
                "forgettingProposalPath": "/tmp/proposals.json"
            }
        }
    })
    .to_string())
    .unwrap();
    let config = MemoryCoreConfig::from_resolved_document(&loaded.document).unwrap();
    assert!(config.p2_enabled);
    assert_eq!(config.p2_state_path, "/tmp/p2.json");
    assert!(!config.p2_dream_enabled);
    assert_eq!(config.p2_max_memories, 9);
    assert_eq!(config.p2_semantic_weight, 0.5);
    assert_eq!(config.p2_background_interval_ms, 1234);
    assert!(config.forgetting_enabled);
    assert_eq!(config.forgetting_compress_after_ms, 4321);
    assert_eq!(config.forgetting_proposal_path, "/tmp/proposals.json");

    let defaults = MemoryCoreConfig::from_resolved_document(
        &dao_config::load_config_str("{\"configVersion\":1}")
            .unwrap()
            .document,
    )
    .unwrap();
    assert!(!defaults.p2_enabled);
    assert!(defaults.p2_expansion_tools);
    assert!(defaults.p2_attention);
    assert!(defaults.p2_dream_enabled);
    assert_eq!(defaults.p2_refresh_interval_ms, 60_000);
    assert_eq!(defaults.p2_background_interval_ms, 300_000);
    assert_eq!(defaults.p2_ppr_reverse_weight, 0.5);
    assert_eq!(defaults.p2_cooccurrence_weight, 0.15);
    assert_eq!(defaults.p2_recency_weight, 0.2);
    assert_eq!(defaults.p2_source_trust_weight, 0.15);
    assert_eq!(defaults.p2_task_relevance_weight, 0.15);
    assert!(!defaults.forgetting_enabled);
    assert_eq!(defaults.forgetting_compress_after_ms, 2_592_000_000);
    assert_eq!(defaults.metabolism_interval_ms, 0);
}
