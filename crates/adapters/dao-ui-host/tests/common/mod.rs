// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

#![allow(dead_code)]

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use dao_core::ledger::{
    AuthorityTier, FacetValue, Ledger, MemoryStatus, RecordKind, RevisionRecord, Scope,
};
use dao_ui_host::config::UiPanelConfig;
use dao_ui_host::host::{UiHost, UiHostParts};

pub fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "dao-ui-host-test-{}-{label}-{sequence}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("create temp dir");
    path
}

pub fn scope() -> Scope {
    Scope {
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
    }
}

pub fn revision(
    memory_id: &str,
    revision_id: &str,
    subject_id: &str,
    facet_id: &str,
    value: FacetValue,
    tags: &[&str],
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
        tags: if tags.is_empty() {
            None
        } else {
            Some(tags.iter().map(|tag| (*tag).to_owned()).collect())
        },
        content_hash: format!("hash-{revision_id}"),
        evidence_snapshot: None,
        sources: None,
        disagreement: None,
        minority_views: None,
    }
}

pub fn text(value: &str) -> FacetValue {
    FacetValue::Text {
        text: value.to_owned(),
    }
}

pub fn commit_new(
    ledger: &Rc<RefCell<Ledger>>,
    record: &RevisionRecord,
    status: Option<MemoryStatus>,
) -> i64 {
    let mut borrow = ledger.borrow_mut();
    borrow
        .commit_revision(&scope(), record, 1, status)
        .expect("commit new revision")
}

pub fn host_parts(ledger: Rc<RefCell<Ledger>>) -> UiHostParts {
    let mut parts = UiHostParts::new(ledger, Some(scope()), UiPanelConfig::default());
    parts.started_at = 12_345;
    parts.now = Some(Rc::new(|| 1_000_000));
    parts
}

pub fn build(parts: UiHostParts) -> UiHost {
    UiHost::from_parts(parts).expect("build host")
}

pub fn seeded_host(panel: UiPanelConfig) -> (UiHost, Rc<RefCell<Ledger>>) {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().expect("ledger")));
    let mut record = revision(
        "mem-active",
        "rev-active",
        "desk",
        "color",
        text("red"),
        &["home", "color"],
    );
    record.change_reason = "user note".to_owned();
    commit_new(&ledger, &record, None);
    let second = revision(
        "mem-second",
        "rev-second",
        "desk",
        "material",
        FacetValue::Enum {
            value: "wood".to_owned(),
        },
        &["home"],
    );
    commit_new(&ledger, &second, None);
    let candidate = revision(
        "mem-cand",
        "rev-cand",
        "desk",
        "color",
        text("blue"),
        &["candidate-tag"],
    );
    commit_new(&ledger, &candidate, Some(MemoryStatus::Candidate));
    let review = revision(
        "mem-review",
        "rev-review",
        "lamp",
        "state",
        FacetValue::Boolean { boolean: true },
        &["review-tag"],
    );
    commit_new(&ledger, &review, Some(MemoryStatus::Review));
    let mut parts = host_parts(ledger.clone());
    parts.panel = panel;
    (build(parts), ledger)
}

pub fn draft_json() -> serde_json::Value {
    serde_json::json!({
        "subjectId": "desk",
        "facetId": "color",
        "kind": "observation",
        "value": {"type": "text", "text": "red"},
        "changeReason": "note",
        "tags": ["home"]
    })
}
