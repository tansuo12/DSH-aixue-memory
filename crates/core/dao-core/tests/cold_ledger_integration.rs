// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{load_fixture, parse_fixture_tables, scope as ledger_scope};
use dao_core::cold::{
    ColdDocType, ColdError, ColdErrorCode, ColdScope, ColdSearchRequest, ColdService,
    ColdServiceOptions, ColdSqliteStore, ColdLedger, ScanRevisionsOptions,
};
use dao_core::ledger::{
    AliasRecord, ErasureRule, Ledger, LedgerBatch, RevisionRecord, RootRecord,
};
use serde_json::{Value, json};

struct SharedLedger(Rc<RefCell<Ledger>>);

impl ColdLedger for SharedLedger {
    fn scan_revisions(
        &self,
        scope: &ColdScope,
        options: &ScanRevisionsOptions,
    ) -> Result<Vec<dao_core::cold::ScannedRevision>, ColdError> {
        ColdLedger::scan_revisions(&*self.0.borrow(), scope, options)
    }

    fn check_erasure(&self, scope: &ColdScope, memory_id: &str) -> Result<bool, ColdError> {
        ColdLedger::check_erasure(&*self.0.borrow(), scope, memory_id)
    }
}

fn cold_scope() -> ColdScope {
    ColdScope::new("tenant-synth-001", "workspace-synth-001", "owner-synth-001")
}

fn revision_value(
    revision_id: &str,
    memory_id: &str,
    subject: &str,
    facet: &str,
    value: &str,
    recorded_at: i64,
) -> Value {
    json!({
        "revisionId": revision_id,
        "memoryId": memory_id,
        "generation": 1,
        "schemaVersion": 1,
        "kind": "observation",
        "authority": "inferred",
        "value": { "type": "text", "text": value },
        "subjectId": subject,
        "facetId": facet,
        "sourceRefs": ["session:s1#0"],
        "observedAt": 1_000,
        "recordedAt": recorded_at,
        "changeReason": "observed",
        "contentHash": format!("sha256:{revision_id}")
    })
}

fn root_value(memory_id: &str, head_revision_id: &str) -> Value {
    json!({
        "memoryId": memory_id,
        "tenantId": "tenant-synth-001",
        "workspaceId": "workspace-synth-001",
        "ownerId": "owner-synth-001",
        "generation": 1,
        "headRevisionId": head_revision_id,
        "status": "active",
        "schemaVersion": 1
    })
}

fn alias_value(subject: &str, facet: &str, text: &str, normalized: &str) -> Value {
    json!({
        "tenantId": "tenant-synth-001",
        "workspaceId": "workspace-synth-001",
        "ownerId": "owner-synth-001",
        "subjectKey": subject,
        "facetKey": facet,
        "text": text,
        "lang": "zh",
        "kind": "pref",
        "normalized": normalized,
        "sourceRef": "session:s1#0",
        "changeReason": "observed",
        "status": "active",
        "createdAt": 1_000
    })
}

fn initial_batch() -> LedgerBatch {
    LedgerBatch {
        roots: vec![
            RootRecord::from_json(&root_value("mem-desk", "rev-1")).unwrap(),
        ],
        revisions: vec![
            RevisionRecord::from_json(&revision_value("rev-1", "mem-desk", "desk", "color", "black", 1_000)).unwrap(),
        ],
        aliases: vec![AliasRecord::from_json(&alias_value("desk", "color", "桌子", "桌子")).unwrap()],
        ..LedgerBatch::default()
    }
}

#[test]
fn cold_ledger_adapter_scans_revisions_with_names_and_cursor() {
    let mut ledger = Ledger::open_in_memory().unwrap();
    ledger.write_batch(&initial_batch()).unwrap();
    let scope = cold_scope();
    let page = ColdLedger::scan_revisions(
        &ledger,
        &scope,
        &ScanRevisionsOptions {
            after_recorded_at: Some(0),
            after_revision_id: None,
            limit: 10,
        },
    )
    .unwrap();
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].revision.revision_id, "rev-1");
    assert_eq!(page[0].root_status, dao_core::cold::ColdRootStatus::Active);
    assert_eq!(page[0].names, vec!["桌子".to_owned()]);
    assert!(!ColdLedger::check_erasure(&ledger, &scope, "mem-desk").unwrap());

    let after = ColdLedger::scan_revisions(
        &ledger,
        &scope,
        &ScanRevisionsOptions {
            after_recorded_at: Some(1_000),
            after_revision_id: Some("rev-1".to_owned()),
            limit: 10,
        },
    )
    .unwrap();
    assert!(after.is_empty());
}

#[test]
fn cold_service_reconciles_from_ledger_and_rechecks_erasure_every_search() {
    let mut ledger = Ledger::open_in_memory().unwrap();
    ledger.write_batch(&initial_batch()).unwrap();
    let shared = Rc::new(RefCell::new(ledger));
    let mut service = ColdService::new(
        Box::new(SharedLedger(shared.clone())),
        Box::new(ColdSqliteStore::new(":memory:")),
        ColdServiceOptions::default(),
    );
    let scope = cold_scope();
    let result = service
        .search(&ColdSearchRequest::new(scope.clone(), "black"))
        .unwrap();
    assert_eq!(result.hits.len(), 1);
    assert_eq!(result.hits[0].doc_key, "mem:rev-1");
    assert_eq!(result.generation, 1);
    let document = service.get_document("mem:rev-1").unwrap();
    assert_eq!(document.doc_type, ColdDocType::Memory);
    assert!(document.text.contains("桌子"));
    assert!(document.text.contains("black"));
    assert_eq!(
        service
            .search(&ColdSearchRequest::new(scope.clone(), "桌子"))
            .unwrap()
            .hits
            .first()
            .map(|hit| hit.doc_key.as_str()),
        Some("mem:rev-1")
    );

    // Add another memory to the ledger, then maintain folds it into the index.
    {
        let mut ledger = shared.borrow_mut();
        ledger
            .write_batch(&LedgerBatch {
                roots: vec![RootRecord::from_json(&root_value("mem-lamp", "rev-2")).unwrap()],
                revisions: vec![
                    RevisionRecord::from_json(&revision_value("rev-2", "mem-lamp", "lamp", "state", "bright", 2_000)).unwrap(),
                ],
                ..LedgerBatch::default()
            })
            .unwrap();
    }
    let maintained = service.maintain().unwrap();
    assert_eq!(maintained.reconciled, 1);
    assert_eq!(maintained.generation, 2);
    let lamp = service
        .search(&ColdSearchRequest::new(scope.clone(), "bright"))
        .unwrap();
    assert_eq!(lamp.hits.len(), 1);
    assert_eq!(lamp.hits[0].doc_key, "mem:rev-2");

    // Mark erasure on mem-desk: the resident cold document must not surface.
    {
        let mut ledger = shared.borrow_mut();
        let rule = ErasureRule::from_json(&json!({
            "ruleId": "erase-1",
            "targetType": "memory",
            "targetId": "mem-desk",
            "reason": "user requested removal",
            "createdAt": 3_000
        }))
        .unwrap();
        ledger
            .mark_erasure(&ledger_scope(), "mem-desk", &rule, 3_000)
            .unwrap();
    }
    let erased = service
        .search(&ColdSearchRequest::new(scope.clone(), "black"))
        .unwrap();
    assert!(erased.hits.is_empty());
    let still_lamp = service
        .search(&ColdSearchRequest::new(scope, "bright"))
        .unwrap();
    assert_eq!(still_lamp.hits.len(), 1);
}

#[test]
fn cold_ledger_adapter_seeds_from_t_b02_ledger_fixture() {
    let scope = ledger_scope();
    let fixture = load_fixture("ledger/ledger-v12-natural.json");
    let batch = parse_fixture_tables(&fixture["tables"]).expect("fixture tables");
    let mut ledger = Ledger::open_in_memory().unwrap();
    ledger.write_batch(&batch).unwrap();
    let cold_scope = ColdScope::new(scope.tenant_id, scope.workspace_id, scope.owner_id);
    let page = ColdLedger::scan_revisions(
        &ledger,
        &cold_scope,
        &ScanRevisionsOptions {
            after_recorded_at: Some(0),
            after_revision_id: None,
            limit: 20,
        },
    )
    .unwrap();
    assert!(!page.is_empty(), "ledger fixture should project revisions");
    assert!(page.len() <= 20);
    assert!(page.iter().all(|item| !item.revision.revision_id.is_empty()));
    let mut cold_service = ColdService::new(
        Box::new(SharedLedger(Rc::new(RefCell::new(ledger)))),
        Box::new(ColdSqliteStore::new(":memory:")),
        ColdServiceOptions::default(),
    );
    let result = cold_service
        .search(&ColdSearchRequest::new(cold_scope, "the"))
        .expect("fixture should search cleanly");
    assert!(result.hits.len() <= 10);
}

#[test]
fn cold_store_with_zero_bytes_is_rebuilt_from_ledger() {
    let temp = common::TempDir::new("cold-rebuild");
    let path = temp.path.join("cold.sqlite");
    std::fs::write(&path, b"").unwrap();
    let mut ledger = Ledger::open_in_memory().unwrap();
    ledger.write_batch(&initial_batch()).unwrap();
    let mut service = ColdService::new(
        Box::new(SharedLedger(Rc::new(RefCell::new(ledger)))),
        Box::new(ColdSqliteStore::new(path.to_string_lossy().to_string())),
        ColdServiceOptions::default(),
    );
    let result = service
        .search(&ColdSearchRequest::new(cold_scope(), "black"))
        .unwrap();
    assert_eq!(result.hits.len(), 1);
    assert_eq!(result.generation, 1);
    let _ = ColdErrorCode::IndexStale;
}
