// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use dao_core::ledger::{
    AuthorityTier, FacetValue, Ledger, MemoryStatus, RecordKind, RevisionRecord, RootRecord, Scope,
};
use dao_memory::*;
use serde_json::Value;

fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "dao-memory-forgetting-t15-{}-{label}-{sequence}",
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

fn revision(
    memory_id: &str,
    revision_id: &str,
    subject_id: &str,
    facet_id: &str,
    value: FacetValue,
) -> RevisionRecord {
    RevisionRecord {
        revision_id: revision_id.to_owned(),
        memory_id: memory_id.to_owned(),
        generation: 1,
        schema_version: 1,
        kind: RecordKind::Observation,
        authority: AuthorityTier::Inferred,
        value,
        subject_id: subject_id.to_owned(),
        facet_id: facet_id.to_owned(),
        object_type: None,
        space: None,
        knower: None,
        observer: None,
        source_refs: vec!["session:1".to_owned()],
        producer: None,
        producer_version: None,
        derivation: None,
        comparability_key: None,
        fusion_policy_version: None,
        scale_version: None,
        computed_at: None,
        observed_at: 100,
        valid_from: None,
        valid_to: None,
        recorded_at: 100,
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

fn ledger_with(revisions: Vec<RevisionRecord>) -> Rc<RefCell<Ledger>> {
    let mut ledger = Ledger::open_in_memory().unwrap();
    for record in revisions {
        ledger
            .commit_revision(&scope(), &record, 1, None)
            .unwrap();
    }
    Rc::new(RefCell::new(ledger))
}

#[derive(Clone)]
struct SharedLedger(Rc<RefCell<Ledger>>);

impl ForgettingLedger for SharedLedger {
    fn list_active(&self, scope: &Scope, limit: usize) -> MemoryResult<Vec<P2ActiveMemory>> {
        let borrow = self.0.borrow();
        <Ledger as ForgettingLedger>::list_active(&borrow, scope, limit)
    }

    fn read(&self, scope: &Scope, memory_id: &str) -> MemoryResult<(RootRecord, RevisionRecord)> {
        let borrow = self.0.borrow();
        <Ledger as ForgettingLedger>::read(&borrow, scope, memory_id)
    }

    fn commit_revision(
        &mut self,
        scope: &Scope,
        revision: &RevisionRecord,
        expected_generation: i64,
    ) -> MemoryResult<i64> {
        let mut borrow = self.0.borrow_mut();
        <Ledger as ForgettingLedger>::commit_revision(&mut borrow, scope, revision, expected_generation)
    }

    fn erase(&mut self, scope: &Scope, memory_id: &str, reason: &str) -> MemoryResult<usize> {
        let mut borrow = self.0.borrow_mut();
        <Ledger as ForgettingLedger>::erase(&mut borrow, scope, memory_id, reason)
    }
}

fn long_revision() -> RevisionRecord {
    revision(
        "mem-1",
        "rev-1",
        "desk",
        "color",
        FacetValue::Text {
            text: "x".repeat(220),
        },
    )
}

fn identity_revision() -> RevisionRecord {
    let mut record = revision(
        "mem-identity",
        "rev-2",
        "user",
        "identity.name",
        FacetValue::Text {
            text: "Alex".to_owned(),
        },
    );
    record.object_type = Some("identity".to_owned());
    record
}

#[test]
fn plans_compression_and_consent_gated_proposals_without_mutating_memory() {
    let ledger = ledger_with(vec![long_revision(), identity_revision()]);
    let mut admin = ForgettingProposalAdmin::new(
        Box::new(SharedLedger(ledger.clone())),
        None,
    )
    .unwrap();
    let result = admin
        .collect_forgetting_proposals(
            &scope(),
            &ForgettingProposalRequest {
                compress_after_ms: 500,
                limit: None,
                now: Some(1000),
            },
        )
        .unwrap();
    let rows: Vec<(&str, ForgettingProposalAction, bool)> = result
        .iter()
        .map(|item| (item.memory_id.as_str(), item.action, item.requires_consent))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("mem-1", ForgettingProposalAction::Compress, false),
            ("mem-identity", ForgettingProposalAction::AskConsent, true),
        ]
    );
    let borrow = ledger.borrow();
    let (root, current) = borrow.read_memory(&scope(), "mem-1").unwrap();
    assert_eq!(root.generation, 1);
    assert_eq!(current.revision_id, "rev-1");
    assert!(borrow.list_erasure_rules().unwrap().is_empty());
    drop(borrow);
    let again = admin
        .collect_forgetting_proposals(
            &scope(),
            &ForgettingProposalRequest {
                compress_after_ms: 500,
                limit: None,
                now: Some(1000),
            },
        )
        .unwrap();
    assert_eq!(again.len(), 2);
}

#[test]
fn compresses_a_confirmed_text_proposal_into_a_shortened_revision() {
    let ledger = ledger_with(vec![long_revision()]);
    let mut admin = ForgettingProposalAdmin::new(
        Box::new(SharedLedger(ledger.clone())),
        None,
    )
    .unwrap();
    let listed = admin
        .collect_forgetting_proposals(
            &scope(),
            &ForgettingProposalRequest {
                compress_after_ms: 500,
                limit: None,
                now: Some(1000),
            },
        )
        .unwrap();
    let proposal = listed[0].clone();
    assert_eq!(proposal.action, ForgettingProposalAction::Compress);
    let confirmed = admin
        .confirm_forgetting_proposal(&scope(), &proposal.proposal_id, false)
        .unwrap();
    assert_eq!(confirmed.action, ForgettingProposalAction::Compress);
    let new_revision_id = confirmed.revision_id.clone().unwrap();
    let borrow = ledger.borrow();
    let (_root, head) = borrow.read_memory(&scope(), "mem-1").unwrap();
    assert_eq!(head.revision_id, new_revision_id);
    assert_eq!(head.change_reason, "forgetting compression confirmed");
    let FacetValue::Text { text } = &head.value else {
        panic!("expected text value");
    };
    assert_eq!(text.chars().count(), 160);
    assert_eq!(text.chars().take(159).collect::<String>(), "x".repeat(159));
    assert!(text.ends_with('…'));
    assert_eq!(borrow.read_history(&scope(), "mem-1").unwrap().len(), 2);
    drop(borrow);
    assert!(admin.list_forgetting_proposals(None).is_empty());
    assert!(!admin.dismiss_forgetting_proposal(&proposal.proposal_id, None));
}

#[test]
fn requires_explicit_consent_before_forgetting_identity_memory() {
    let ledger = ledger_with(vec![identity_revision()]);
    let mut admin = ForgettingProposalAdmin::new(
        Box::new(SharedLedger(ledger.clone())),
        None,
    )
    .unwrap();
    let listed = admin
        .collect_forgetting_proposals(
            &scope(),
            &ForgettingProposalRequest {
                compress_after_ms: 500,
                limit: None,
                now: Some(1000),
            },
        )
        .unwrap();
    let proposal = listed[0].clone();
    assert_eq!(proposal.action, ForgettingProposalAction::AskConsent);
    assert!(proposal.requires_consent);
    let refused = admin
        .confirm_forgetting_proposal(&scope(), &proposal.proposal_id, false)
        .unwrap_err();
    assert_eq!(refused.code(), MemoryErrorCode::ConsentRequired);
    assert!(ledger.borrow().list_erasure_rules().unwrap().is_empty());
    let confirmed = admin
        .confirm_forgetting_proposal(&scope(), &proposal.proposal_id, true)
        .unwrap();
    assert_eq!(confirmed.action, ForgettingProposalAction::AskConsent);
    assert_eq!(confirmed.memory_id, "mem-identity");
    assert_eq!(confirmed.purged, Some(1));
    let borrow = ledger.borrow();
    let missing = borrow.read_memory(&scope(), "mem-identity").unwrap_err();
    assert_eq!(missing.code().as_str(), "MEMORY_NOT_FOUND");
}

#[test]
fn persists_proposals_across_admin_restarts_and_keeps_consent_gate() {
    let root = temp_dir("restart");
    let path = root.join("proposals.json");
    let ledger = ledger_with(vec![identity_revision()]);
    let store = || {
        Box::new(create_file_forgetting_proposal_store(path.clone()))
            as Box<dyn ForgettingProposalStore>
    };
    let mut admin =
        ForgettingProposalAdmin::new(Box::new(SharedLedger(ledger.clone())), Some(store()))
            .unwrap();
    let listed = admin
        .collect_forgetting_proposals(
            &scope(),
            &ForgettingProposalRequest {
                compress_after_ms: 500,
                limit: None,
                now: Some(1000),
            },
        )
        .unwrap();
    let proposal = listed[0].clone();
    let raw_text = fs::read_to_string(&path).unwrap();
    let file: Value = serde_json::from_str(&raw_text).unwrap();
    assert_eq!(file["version"], 1);
    assert_eq!(file["proposals"].as_array().unwrap().len(), 1);
    assert!(!raw_text.contains("Alex"), "proposal metadata must not carry body text");

    let ledger2 = ledger_with(vec![identity_revision()]);
    let mut restarted =
        ForgettingProposalAdmin::new(Box::new(SharedLedger(ledger2.clone())), Some(store()))
            .unwrap();
    let reloaded = restarted.list_forgetting_proposals(None);
    assert_eq!(
        reloaded
            .iter()
            .map(|item| item.proposal_id.clone())
            .collect::<Vec<_>>(),
        vec![proposal.proposal_id.clone()]
    );
    let refused = restarted
        .confirm_forgetting_proposal(&scope(), &proposal.proposal_id, false)
        .unwrap_err();
    assert_eq!(refused.code(), MemoryErrorCode::ConsentRequired);
    let confirmed = restarted
        .confirm_forgetting_proposal(&scope(), &proposal.proposal_id, true)
        .unwrap();
    assert_eq!(confirmed.purged, Some(1));
    let after: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert!(after["proposals"].as_array().unwrap().is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn persists_dismissal_and_ignores_invalid_stored_rows() {
    let root = temp_dir("dismiss");
    let path = root.join("proposals.json");
    fs::write(
        &path,
        serde_json::to_string(&serde_json::json!({
            "version": 1,
            "proposals": [{ "nope": true }]
        }))
        .unwrap(),
    )
    .unwrap();
    let persistence = create_file_forgetting_proposal_store(path.clone());
    assert_eq!(persistence.load().unwrap().len(), 1);
    let ledger = ledger_with(vec![long_revision()]);
    let mut admin = ForgettingProposalAdmin::new(
        Box::new(SharedLedger(ledger)),
        Some(Box::new(create_file_forgetting_proposal_store(path.clone()))),
    )
    .unwrap();
    assert!(admin.list_forgetting_proposals(None).is_empty());
    let listed = admin
        .collect_forgetting_proposals(
            &scope(),
            &ForgettingProposalRequest {
                compress_after_ms: 500,
                limit: None,
                now: Some(1000),
            },
        )
        .unwrap();
    let proposal = listed[0].clone();
    assert!(admin.dismiss_forgetting_proposal(&proposal.proposal_id, None));
    let saved: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert!(saved["proposals"].as_array().unwrap().is_empty());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn fails_loud_when_the_proposal_file_is_corrupt() {
    let root = temp_dir("corrupt");
    let path = root.join("proposals.json");
    fs::write(&path, "{not json").unwrap();
    let error = create_file_forgetting_proposal_store(path.clone())
        .load()
        .unwrap_err();
    assert!(error.contains("forgetting proposal file"), "{error}");
    let ledger = ledger_with(vec![long_revision()]);
    let admin_error = ForgettingProposalAdmin::new(
        Box::new(SharedLedger(ledger)),
        Some(Box::new(create_file_forgetting_proposal_store(path))),
    )
    .err()
    .expect("corrupt proposal store must fail admin init");
    assert!(
        admin_error.detail().contains("forgetting proposal file"),
        "{}",
        admin_error.detail()
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn requires_consent_for_relationship_facet_prefix() {
    let mut record = revision(
        "mem-rel",
        "rev-rel",
        "user",
        "relationship.mentor",
        FacetValue::Text {
            text: "Bob".to_owned(),
        },
    );
    record.subject_id = "user".to_owned();
    let ledger = ledger_with(vec![record]);
    let mut admin = ForgettingProposalAdmin::new(
        Box::new(SharedLedger(ledger.clone())),
        None,
    )
    .unwrap();
    let listed = admin
        .collect_forgetting_proposals(
            &scope(),
            &ForgettingProposalRequest {
                compress_after_ms: 500,
                limit: None,
                now: Some(1000),
            },
        )
        .unwrap();
    let proposal = listed[0].clone();
    assert_eq!(proposal.kind, dao_substrate::MemoryKind::Relationship);
    assert_eq!(proposal.action, ForgettingProposalAction::AskConsent);
    assert!(proposal.requires_consent);
    let refused = admin
        .confirm_forgetting_proposal(&scope(), &proposal.proposal_id, false)
        .unwrap_err();
    assert_eq!(refused.code(), MemoryErrorCode::ConsentRequired);
    let confirmed = admin
        .confirm_forgetting_proposal(&scope(), &proposal.proposal_id, true)
        .unwrap();
    assert_eq!(confirmed.purged, Some(1));
}

#[test]
fn enforces_scope_disabled_and_head_conflict_guards() {
    let root = temp_dir("guards");
    let path = root.join("proposals.json");
    let ledger = ledger_with(vec![long_revision()]);
    let mut admin = ForgettingProposalAdmin::new_with_enabled(
        Box::new(SharedLedger(ledger.clone())),
        Some(Box::new(create_file_forgetting_proposal_store(path.clone()))),
        false,
    )
    .unwrap();
    let disabled = admin
        .collect_forgetting_proposals(
            &scope(),
            &ForgettingProposalRequest {
                compress_after_ms: 500,
                limit: None,
                now: Some(1000),
            },
        )
        .unwrap_err();
    assert_eq!(disabled.code(), MemoryErrorCode::Disabled);
    let mut admin = ForgettingProposalAdmin::new(
        Box::new(SharedLedger(ledger.clone())),
        Some(Box::new(create_file_forgetting_proposal_store(path))),
    )
    .unwrap();
    let listed = admin
        .collect_forgetting_proposals(
            &scope(),
            &ForgettingProposalRequest {
                compress_after_ms: 500,
                limit: None,
                now: Some(1000),
            },
        )
        .unwrap();
    let proposal = listed[0].clone();
    let other_scope = Scope {
        tenant_id: "other".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
    };
    let denied = admin
        .confirm_forgetting_proposal(&other_scope, &proposal.proposal_id, false)
        .unwrap_err();
    assert_eq!(denied.code(), MemoryErrorCode::ScopeDenied);
    assert!(!admin.dismiss_forgetting_proposal(&proposal.proposal_id, Some(&other_scope)));

    // Move the head so the proposal targets a stale revision.
    {
        let mut borrow = ledger.borrow_mut();
        let mut newer = long_revision();
        newer.revision_id = "rev-2".to_owned();
        newer.generation = 2;
        newer.supersedes_revision_id = Some("rev-1".to_owned());
        newer.relation_type = Some(dao_core::ledger::RelationType::Supersede);
        newer.relation_refs = Some(vec!["rev-1".to_owned()]);
        borrow.commit_revision(&scope(), &newer, 2, None).unwrap();
    }
    let conflict = admin
        .confirm_forgetting_proposal(&scope(), &proposal.proposal_id, false)
        .unwrap_err();
    assert_eq!(conflict.code(), MemoryErrorCode::Conflict);
    let _ = MemoryStatus::Active;
    let _ = fs::remove_dir_all(&root);
}
