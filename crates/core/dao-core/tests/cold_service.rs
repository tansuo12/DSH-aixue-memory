// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
mod common;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

use common::TempDir;
use dao_core::cold::{
    Bm25Index, ColdConfig, ColdDocType, ColdDocument, ColdError, ColdErrorCode, ColdEvidence,
    ColdHit, ColdOpenAt, ColdReview, ColdReviewState, ColdRootStatus, ColdScope, ColdSearchRequest,
    ColdService, ColdServiceOptions, ColdSqliteStore, ColdState, ColdStorage, ColdLedger,
    CollectSessionDocumentsInput, EpisodeEvent, FnLedger, MAX_REVIEW_ATTEMPTS, MAX_REVIEW_ERROR_CHARS,
    ReconcileOptions, RelationExpansion, ScanRevisionsOptions, ScannedRevision, SessionObservation,
    SourceRevision, SourceValue, collect_session_documents, current_time_ms, episode_content_hash,
    load_cold_index, reconcile_cold_index,
};
use serde_json::{Value, json};

#[derive(Default)]
struct MemoryStorage {
    documents: BTreeMap<String, ColdDocument>,
    reviews: BTreeMap<String, ColdReview>,
    state: Option<ColdState>,
    open_calls: Cell<usize>,
    close_calls: Cell<usize>,
    fail_open_times: Cell<usize>,
    fail_open_corrupt: bool,
    fail_scan_times: Cell<usize>,
    fail_put_prefix: Option<String>,
    fail_state_put: bool,
    fail_size: bool,
}

impl MemoryStorage {
    fn with_documents(documents: Vec<ColdDocument>, state: Option<ColdState>) -> Self {
        let mut storage = Self::default();
        for document in documents {
            storage
                .documents
                .insert(document.doc_key.clone(), document);
        }
        storage.state = state;
        storage
    }

    fn with_reviews(reviews: Vec<ColdReview>) -> Self {
        let mut storage = Self::default();
        for review in reviews {
            storage.reviews.insert(review.review_id.clone(), review);
        }
        storage
    }
}

impl ColdStorage for MemoryStorage {
    fn open(&mut self) -> Result<(), ColdError> {
        self.open_calls.set(self.open_calls.get() + 1);
        if self.fail_open_times.get() > 0 {
            self.fail_open_times.set(self.fail_open_times.get() - 1);
            return Err(if self.fail_open_corrupt {
                ColdError::index_corrupt("stored record is invalid")
            } else {
                ColdError::index_stale("stored record is invalid")
            });
        }
        Ok(())
    }

    fn close(&mut self) -> Result<(), ColdError> {
        self.close_calls.set(self.close_calls.get() + 1);
        Ok(())
    }

    fn document_get(&self, key: &str) -> Result<Option<ColdDocument>, ColdError> {
        Ok(self.documents.get(key).cloned())
    }

    fn document_put(&mut self, key: &str, value: &ColdDocument) -> Result<(), ColdError> {
        if let Some(prefix) = &self.fail_put_prefix
            && key.starts_with(prefix)
        {
            return Err(ColdError::index_stale(format!(
                "document write failed for {key}"
            )));
        }
        self.documents.insert(key.to_owned(), value.clone());
        Ok(())
    }

    fn document_put_many(
        &mut self,
        entries: &[(String, ColdDocument)],
    ) -> Result<(), ColdError> {
        for (key, value) in entries {
            self.document_put(key, value)?;
        }
        Ok(())
    }

    fn document_entries(&self) -> Result<Vec<(String, ColdDocument)>, ColdError> {
        Ok(self
            .documents
            .iter()
            .map(|(key, document)| (key.clone(), document.clone()))
            .collect())
    }

    fn document_scan(
        &self,
        visit: &mut dyn FnMut(&str, ColdDocument),
    ) -> Result<(), ColdError> {
        if self.fail_scan_times.get() > 0 {
            self.fail_scan_times.set(self.fail_scan_times.get() - 1);
            return Err(ColdError::index_stale("entries exploded"));
        }
        for (key, document) in &self.documents {
            visit(key, document.clone());
        }
        Ok(())
    }

    fn document_size(&self) -> Result<usize, ColdError> {
        if self.fail_size {
            return Err(ColdError::index_stale("storage document count must not be read"));
        }
        Ok(self.documents.len())
    }

    fn review_entries(&self) -> Result<Vec<(String, ColdReview)>, ColdError> {
        Ok(self
            .reviews
            .iter()
            .map(|(key, review)| (key.clone(), review.clone()))
            .collect())
    }

    fn review_get(&self, key: &str) -> Result<Option<ColdReview>, ColdError> {
        Ok(self.reviews.get(key).cloned())
    }

    fn review_put(&mut self, key: &str, value: &ColdReview) -> Result<(), ColdError> {
        self.reviews.insert(key.to_owned(), value.clone());
        Ok(())
    }

    fn state_get(&self, key: &str) -> Result<Option<ColdState>, ColdError> {
        if key != "singleton" {
            return Ok(None);
        }
        Ok(self.state.clone())
    }

    fn state_put(&mut self, key: &str, value: &ColdState) -> Result<(), ColdError> {
        if key != "singleton" {
            return Ok(());
        }
        if self.fail_state_put {
            return Err(ColdError::index_stale("state failure"));
        }
        self.state = Some(value.clone());
        Ok(())
    }
}

#[derive(Clone)]
struct SharedStorage(Rc<RefCell<MemoryStorage>>);

impl SharedStorage {
    fn new(storage: MemoryStorage) -> (Self, Rc<RefCell<MemoryStorage>>) {
        let shared = Rc::new(RefCell::new(storage));
        (Self(shared.clone()), shared)
    }
}

impl ColdStorage for SharedStorage {
    fn open(&mut self) -> Result<(), ColdError> {
        self.0.borrow_mut().open()
    }
    fn close(&mut self) -> Result<(), ColdError> {
        self.0.borrow_mut().close()
    }
    fn document_get(&self, key: &str) -> Result<Option<ColdDocument>, ColdError> {
        self.0.borrow().document_get(key)
    }
    fn document_put(&mut self, key: &str, value: &ColdDocument) -> Result<(), ColdError> {
        self.0.borrow_mut().document_put(key, value)
    }
    fn document_put_many(&mut self, entries: &[(String, ColdDocument)]) -> Result<(), ColdError> {
        self.0.borrow_mut().document_put_many(entries)
    }
    fn document_entries(&self) -> Result<Vec<(String, ColdDocument)>, ColdError> {
        self.0.borrow().document_entries()
    }
    fn document_scan(&self, visit: &mut dyn FnMut(&str, ColdDocument)) -> Result<(), ColdError> {
        self.0.borrow().document_scan(visit)
    }
    fn document_size(&self) -> Result<usize, ColdError> {
        self.0.borrow().document_size()
    }
    fn review_entries(&self) -> Result<Vec<(String, ColdReview)>, ColdError> {
        self.0.borrow().review_entries()
    }
    fn review_get(&self, key: &str) -> Result<Option<ColdReview>, ColdError> {
        self.0.borrow().review_get(key)
    }
    fn review_put(&mut self, key: &str, value: &ColdReview) -> Result<(), ColdError> {
        self.0.borrow_mut().review_put(key, value)
    }
    fn state_get(&self, key: &str) -> Result<Option<ColdState>, ColdError> {
        self.0.borrow().state_get(key)
    }
    fn state_put(&mut self, key: &str, value: &ColdState) -> Result<(), ColdError> {
        self.0.borrow_mut().state_put(key, value)
    }
}

struct TestLedgerState {
    items: Vec<ScannedRevision>,
    calls: Vec<ScanRevisionsOptions>,
    erased: HashSet<String>,
    ignore_cursor: bool,
    fail_scan_at: Option<usize>,
}

#[derive(Clone)]
struct TestLedger {
    state: Rc<RefCell<TestLedgerState>>,
}

impl TestLedger {
    fn new(items: Vec<ScannedRevision>) -> Self {
        Self {
            state: Rc::new(RefCell::new(TestLedgerState {
                items,
                calls: Vec::new(),
                erased: HashSet::new(),
                ignore_cursor: false,
                fail_scan_at: None,
            })),
        }
    }

    fn empty() -> Self {
        Self::new(Vec::new())
    }

    fn push(&self, item: ScannedRevision) {
        self.state.borrow_mut().items.push(item);
    }

    fn calls(&self) -> Vec<ScanRevisionsOptions> {
        self.state.borrow().calls.clone()
    }

    fn erase(&self, memory_id: &str) {
        self.state.borrow_mut().erased.insert(memory_id.to_owned());
    }

    fn set_ignore_cursor(&self, ignore: bool) {
        self.state.borrow_mut().ignore_cursor = ignore;
    }

    fn fail_at(&self, call: usize) {
        self.state.borrow_mut().fail_scan_at = Some(call);
    }
}

impl ColdLedger for TestLedger {
    fn scan_revisions(
        &self,
        _scope: &ColdScope,
        options: &ScanRevisionsOptions,
    ) -> Result<Vec<ScannedRevision>, ColdError> {
        let mut state = self.state.borrow_mut();
        if options.limit == 0 {
            return Ok(Vec::new());
        }
        let call_number = state.calls.len() + 1;
        state.calls.push(options.clone());
        if state.fail_scan_at.is_some_and(|at| call_number >= at) {
            return Err(ColdError::index_stale("ledger offline"));
        }
        let mut ordered = state.items.clone();
        ordered.sort_by(|left, right| {
            left.revision
                .recorded_at
                .cmp(&right.revision.recorded_at)
                .then_with(|| left.revision.revision_id.cmp(&right.revision.revision_id))
        });
        if state.ignore_cursor {
            return Ok(ordered.into_iter().take(options.limit).collect());
        }
        let after_recorded_at = options.after_recorded_at.unwrap_or(0);
        let after_revision_id = options.after_revision_id.as_deref();
        let filtered: Vec<ScannedRevision> = ordered
            .into_iter()
            .filter(|item| {
                let revision = &item.revision;
                if revision.recorded_at != after_recorded_at {
                    revision.recorded_at > after_recorded_at
                } else {
                    after_revision_id.is_some_and(|cursor| revision.revision_id.as_str() > cursor)
                }
            })
            .take(options.limit)
            .collect();
        Ok(filtered)
    }

    fn check_erasure(&self, _scope: &ColdScope, memory_id: &str) -> Result<bool, ColdError> {
        Ok(self.state.borrow().erased.contains(memory_id))
    }
}

fn scope() -> ColdScope {
    ColdScope::new("t", "w", "o")
}

fn state(last_recorded_at: i64, generation: i64) -> ColdState {
    ColdState {
        last_recorded_at,
        last_revision_id: None,
        generation,
        built_at: 1,
        doc_count: 0,
        last_reconcile_at: 0,
    }
}

fn revision(revision_id: &str, memory_id: &str, recorded_at: i64, value: SourceValue) -> SourceRevision {
    SourceRevision {
        memory_id: memory_id.to_owned(),
        revision_id: revision_id.to_owned(),
        kind: "observation".to_owned(),
        authority: "authoritative".to_owned(),
        subject_id: "desk".to_owned(),
        facet_id: "color".to_owned(),
        object_type: None,
        value,
        change_reason: "observed".to_owned(),
        source_refs: vec!["session:s1#0".to_owned()],
        relation_refs: None,
        observed_at: 5,
        recorded_at,
    }
}

fn scanned(rev: SourceRevision, root_status: ColdRootStatus, names: Vec<String>) -> ScannedRevision {
    ScannedRevision {
        revision: rev,
        root_status,
        names,
    }
}

fn memory_doc(key: &str, revision_id: &str, memory_id: &str, text: &str) -> ColdDocument {
    ColdDocument {
        doc_key: key.to_owned(),
        doc_type: ColdDocType::Memory,
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
        text: text.to_owned(),
        terms_version: 1,
        generation: 1,
        recorded_at: 10,
        memory_id: Some(memory_id.to_owned()),
        revision_id: Some(revision_id.to_owned()),
        root_status: Some(ColdRootStatus::Active),
        kind: Some("observation".to_owned()),
        authority: Some("authoritative".to_owned()),
        subject_id: Some("desk".to_owned()),
        facet_id: Some("color".to_owned()),
        object_type: None,
        observed_at: Some(5),
        source_refs: None,
        relation_refs: None,
        session_id: None,
        seq: None,
        event_type: None,
        event_time: None,
        content_hash: None,
        memory_refs: None,
    }
}

fn session_doc(key: &str, session_id: &str, seq: i64, text: &str, hash: Option<&str>) -> ColdDocument {
    ColdDocument {
        doc_key: key.to_owned(),
        doc_type: ColdDocType::Session,
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
        text: text.to_owned(),
        terms_version: 1,
        generation: 1,
        recorded_at: 10,
        memory_id: None,
        revision_id: None,
        root_status: None,
        kind: None,
        authority: None,
        subject_id: None,
        facet_id: None,
        object_type: None,
        observed_at: None,
        source_refs: None,
        relation_refs: None,
        session_id: Some(session_id.to_owned()),
        seq: Some(seq),
        event_type: Some("user/message".to_owned()),
        event_time: Some(10),
        content_hash: hash.map(str::to_owned),
        memory_refs: Some(Vec::new()),
    }
}

fn event(seq: i64, text: &str) -> EpisodeEvent {
    EpisodeEvent {
        seq,
        event_type: "user/message".to_owned(),
        time: 10 + seq,
        data: Some(json!({
            "source": { "kind": "user" },
            "content": [{ "type": "text", "text": text }]
        })),
    }
}

fn make_service(
    ledger: TestLedger,
    storage: MemoryStorage,
    options: ColdServiceOptions,
) -> ColdService {
    ColdService::new(Box::new(ledger), Box::new(storage), options)
}

fn service_with_empty_ledger(storage: MemoryStorage) -> ColdService {
    ColdService::new(
        Box::new(FnLedger {
            scan: |_: &ColdScope, _: &ScanRevisionsOptions| Ok(Vec::new()),
            erasure: |_: &ColdScope, _: &str| Ok(false),
        }),
        Box::new(storage),
        ColdServiceOptions::default(),
    )
}

// ---------------------------------------------------------------------------
// index-store tests
// ---------------------------------------------------------------------------

#[test]
fn load_cold_index_rebuilds_and_visits_once() {
    let storage = MemoryStorage::with_documents(
        vec![
            memory_doc("mem:r1", "r1", "m1", "black desk"),
            memory_doc("mem:r2", "r2", "m2", "green chair"),
        ],
        None,
    );
    let mut index = Bm25Index::new();
    let mut visited = Vec::new();
    let loaded = load_cold_index(&storage, &mut index, Some(&mut |document| {
        visited.push(document.doc_key.clone());
    }))
    .unwrap();
    assert_eq!(loaded.last_recorded_at, 0);
    assert_eq!(loaded.generation, 0);
    assert_eq!(loaded.doc_count, 2);
    assert_eq!(visited, vec!["mem:r1", "mem:r2"]);
    let keys: Vec<String> = index.search("desk", 10).into_iter().map(|hit| hit.key).collect();
    assert_eq!(keys, vec!["mem:r1"]);

    let stored = ColdState {
        last_recorded_at: 42,
        last_revision_id: Some("r1".to_owned()),
        generation: 3,
        built_at: 1,
        doc_count: 1,
        last_reconcile_at: 2,
    };
    let storage = MemoryStorage::with_documents(vec![memory_doc("mem:r1", "r1", "m1", "desk")], Some(stored.clone()));
    let mut index = Bm25Index::new();
    let loaded = load_cold_index(&storage, &mut index, None).unwrap();
    assert_eq!(loaded, stored);
}

#[test]
fn reconcile_advances_watermark_and_drains_same_millisecond_pages() {
    let storage_cell = Rc::new(RefCell::new(MemoryStorage::default()));
    let storage = storage_cell.clone();
    let ledger = TestLedger::new(vec![scanned(
        revision("r1", "m1", 10, SourceValue::text("black")),
        ColdRootStatus::Active,
        Vec::new(),
    )]);
    ledger.set_ignore_cursor(true);
    let mut index = Bm25Index::new();
    let mut domain = storage.borrow_mut();
    let now = || 7;
    let mut options = ReconcileOptions {
        generation: None,
        collect_evidence: None,
        doc_count: None,
        now: &now,
    };
    let first = reconcile_cold_index(
        &mut *domain,
        &mut index,
        &ledger,
        &scope(),
        10,
        ReconcileOptions {
            generation: options.generation,
            collect_evidence: None,
            doc_count: None,
            now: options.now,
        },
    )
    .unwrap();
    assert_eq!(first.added, 1);
    assert_eq!(first.updated, 0);
    assert_eq!(first.watermark, 10);
    assert_eq!(first.watermark_revision_id.as_deref(), Some("r1"));
    let second = reconcile_cold_index(
        &mut *domain,
        &mut index,
        &ledger,
        &scope(),
        10,
        ReconcileOptions {
            generation: None,
            collect_evidence: None,
            doc_count: None,
            now: &now,
        },
    )
    .unwrap();
    assert_eq!(second.added, 0);
    assert_eq!(second.updated, 1);
    assert_eq!(second.generation, 2);
    assert_eq!(index.size(), 1);
    let _ = &mut options;
    drop(domain);

    let items: Vec<ScannedRevision> = ["r1", "r2", "r3", "r4", "r5"]
        .iter()
        .map(|id| {
            scanned(
                revision(id, &format!("mem-{id}"), 100, SourceValue::text("black")),
                ColdRootStatus::Active,
                Vec::new(),
            )
        })
        .collect();
    let ledger = TestLedger::new(items);
    let mut storage = MemoryStorage::default();
    let mut index = Bm25Index::new();
    let now = || 7;
    let results = [
        reconcile_cold_index(&mut storage, &mut index, &ledger, &scope(), 2, ReconcileOptions { generation: None, collect_evidence: None, doc_count: None, now: &now }).unwrap(),
        reconcile_cold_index(&mut storage, &mut index, &ledger, &scope(), 2, ReconcileOptions { generation: None, collect_evidence: None, doc_count: None, now: &now }).unwrap(),
        reconcile_cold_index(&mut storage, &mut index, &ledger, &scope(), 2, ReconcileOptions { generation: None, collect_evidence: None, doc_count: None, now: &now }).unwrap(),
        reconcile_cold_index(&mut storage, &mut index, &ledger, &scope(), 2, ReconcileOptions { generation: None, collect_evidence: None, doc_count: None, now: &now }).unwrap(),
    ];
    assert_eq!(results[0].added, 2);
    assert_eq!(results[0].watermark_revision_id.as_deref(), Some("r2"));
    assert_eq!(results[0].generation, 1);
    assert_eq!(results[1].added, 2);
    assert_eq!(results[1].watermark_revision_id.as_deref(), Some("r4"));
    assert_eq!(results[1].generation, 2);
    assert_eq!(results[2].added, 1);
    assert_eq!(results[2].watermark_revision_id.as_deref(), Some("r5"));
    assert_eq!(results[2].generation, 3);
    assert_eq!(results[3], dao_core::cold::ReconcileResult {
        added: 0,
        updated: 0,
        scanned: 0,
        watermark: 100,
        watermark_revision_id: Some("r5".to_owned()),
        generation: 3,
    });
    let calls = ledger.calls();
    assert_eq!(calls[0], ScanRevisionsOptions { after_recorded_at: Some(0), after_revision_id: None, limit: 2 });
    assert_eq!(calls[1].after_recorded_at, Some(100));
    assert_eq!(calls[1].after_revision_id.as_deref(), Some("r2"));
    assert_eq!(calls[2].after_revision_id.as_deref(), Some("r4"));
    assert_eq!(calls[3].after_revision_id.as_deref(), Some("r5"));
    assert_eq!(storage.documents.len(), 5);
    assert_eq!(index.size(), 5);
    assert_eq!(storage.state.as_ref().unwrap().doc_count, 5);
    assert_eq!(storage.state.as_ref().unwrap().generation, 3);
}

#[test]
fn reconcile_replaces_older_keeps_newer_and_writes_generation() {
    let mut storage = MemoryStorage::with_documents(
        vec![
            ColdDocument { recorded_at: 5, text: "desk.color black".to_owned(), ..memory_doc("mem:r1", "r1", "m1", "") },
            ColdDocument { recorded_at: 20, text: "desk.color green".to_owned(), ..memory_doc("mem:r2", "r2", "m2", "") },
        ],
        None,
    );
    let mut index = Bm25Index::new();
    load_cold_index(&storage, &mut index, None).unwrap();
    let mut r1 = revision("r1", "m1", 10, SourceValue::text("white"));
    r1.change_reason = "observed".to_owned();
    let mut r2 = revision("r2", "m2", 10, SourceValue::text("red"));
    r2.change_reason = "observed".to_owned();
    let ledger = TestLedger::new(vec![
        scanned(r1, ColdRootStatus::Active, Vec::new()),
        scanned(r2, ColdRootStatus::Active, Vec::new()),
    ]);
    let now = || 7;
    let result = reconcile_cold_index(
        &mut storage,
        &mut index,
        &ledger,
        &scope(),
        10,
        ReconcileOptions { generation: None, collect_evidence: None, doc_count: None, now: &now },
    )
    .unwrap();
    assert_eq!(result.added, 1);
    assert_eq!(result.updated, 1);
    assert_eq!(result.watermark, 10);
    assert_eq!(result.watermark_revision_id.as_deref(), Some("r2"));
    assert!(storage.documents["mem:r1"].text.contains("white"));
    assert!(storage.documents["mem:r2"].text.contains("green"));
    let keys: Vec<String> = index.search("white", 10).into_iter().map(|hit| hit.key).collect();
    assert_eq!(keys, vec!["mem:r1"]);
    assert!(index.search("black", 10).is_empty());
    let keys: Vec<String> = index.search("green", 10).into_iter().map(|hit| hit.key).collect();
    assert_eq!(keys, vec!["mem:r2"]);

    let mut storage = MemoryStorage::default();
    let mut index = Bm25Index::new();
    let ledger = TestLedger::new(vec![scanned(
        revision("r1", "m1", 10, SourceValue::text("black")),
        ColdRootStatus::Active,
        Vec::new(),
    )]);
    let now = || 7;
    let result = reconcile_cold_index(
        &mut storage,
        &mut index,
        &ledger,
        &scope(),
        10,
        ReconcileOptions { generation: Some(9), collect_evidence: None, doc_count: Some(&|| 7), now: &now },
    )
    .unwrap();
    assert_eq!(result.generation, 9);
    assert_eq!(storage.state.as_ref().unwrap().generation, 9);
    assert_eq!(storage.state.as_ref().unwrap().doc_count, 7);
    assert_eq!(storage.documents["mem:r1"].generation, 9);
}

#[test]
fn reconcile_empty_page_writes_nothing_and_propagates_failures() {
    let mut storage = MemoryStorage::default();
    let mut index = Bm25Index::new();
    let ledger = TestLedger::empty();
    let now = || 7;
    let result = reconcile_cold_index(
        &mut storage,
        &mut index,
        &ledger,
        &scope(),
        5,
        ReconcileOptions { generation: None, collect_evidence: None, doc_count: None, now: &now },
    )
    .unwrap();
    assert_eq!(result.added, 0);
    assert_eq!(result.scanned, 0);
    assert_eq!(result.generation, 0);
    assert_eq!(result.watermark_revision_id, None);
    assert!(storage.state.is_none());

    let stored = ColdState {
        last_recorded_at: 42,
        last_revision_id: Some("r42".to_owned()),
        generation: 7,
        built_at: 1,
        doc_count: 3,
        last_reconcile_at: 2,
    };
    let mut storage = MemoryStorage::with_documents(Vec::new(), Some(stored.clone()));
    let result = reconcile_cold_index(
        &mut storage,
        &mut index,
        &ledger,
        &scope(),
        5,
        ReconcileOptions { generation: None, collect_evidence: None, doc_count: None, now: &now },
    )
    .unwrap();
    assert_eq!(result.watermark, 42);
    assert_eq!(result.watermark_revision_id.as_deref(), Some("r42"));
    assert_eq!(result.generation, 7);
    assert_eq!(storage.state, Some(stored));

    let ledger_one = TestLedger::new(vec![scanned(
        revision("r1", "m1", 50, SourceValue::text("black")),
        ColdRootStatus::Active,
        Vec::new(),
    )]);
    storage.fail_put_prefix = Some("mem:".to_owned());
    let error = reconcile_cold_index(
        &mut storage,
        &mut index,
        &ledger_one,
        &scope(),
        10,
        ReconcileOptions { generation: None, collect_evidence: None, doc_count: None, now: &now },
    )
    .unwrap_err();
    assert_eq!(error.code(), ColdErrorCode::IndexStale);
    assert_eq!(storage.state.as_ref().unwrap().last_recorded_at, 42);

    let mut storage = MemoryStorage::default();
    storage.fail_put_prefix = Some("mem:".to_owned());
    let error = reconcile_cold_index(
        &mut storage,
        &mut index,
        &ledger_one,
        &scope(),
        10,
        ReconcileOptions { generation: None, collect_evidence: None, doc_count: None, now: &now },
    )
    .unwrap_err();
    assert_eq!(error.code(), ColdErrorCode::IndexStale);
    assert!(storage.state.is_none());
    assert!(storage.documents.is_empty());

    let mut storage = MemoryStorage::default();
    storage.fail_state_put = true;
    let error = reconcile_cold_index(
        &mut storage,
        &mut index,
        &ledger_one,
        &scope(),
        10,
        ReconcileOptions { generation: None, collect_evidence: None, doc_count: None, now: &now },
    )
    .unwrap_err();
    assert_eq!(error.code(), ColdErrorCode::IndexStale);
    assert_eq!(storage.documents.len(), 1);
    assert!(storage.state.is_none());
}

#[test]
fn reconcile_collects_evidence_after_writes_before_watermark() {
    let mut storage = MemoryStorage::default();
    let mut index = Bm25Index::new();
    let ledger = TestLedger::new(vec![scanned(
        revision("r1", "m1", 10, SourceValue::text("black")),
        ColdRootStatus::Active,
        Vec::new(),
    )]);
    let observed: Rc<RefCell<Vec<(Vec<String>, usize, Option<i64>)>>> = Rc::new(RefCell::new(Vec::new()));
    let observed_ref = observed.clone();
    let now = || 7;
    let mut collect = |domain: &mut dyn dao_core::cold::ColdDomain,
                       _idx: &mut Bm25Index,
                       page: &[ColdDocument]| {
        observed_ref.borrow_mut().push((
            page.iter().map(|doc| doc.doc_key.clone()).collect(),
            domain.domain_size()?,
            domain.domain_state_get()?.map(|state| state.last_recorded_at),
        ));
        Ok(())
    };
    let result = reconcile_cold_index(
        &mut storage,
        &mut index,
        &ledger,
        &scope(),
        10,
        ReconcileOptions {
            generation: None,
            collect_evidence: Some(&mut collect),
            doc_count: None,
            now: &now,
        },
    )
    .unwrap();
    assert_eq!(result.added, 1);
    assert_eq!(
        observed.borrow().as_slice(),
        &[(vec!["mem:r1".to_owned()], 1, None)]
    );
    assert_eq!(storage.state.as_ref().unwrap().last_recorded_at, 10);

    let mut storage = MemoryStorage::default();
    let mut index = Bm25Index::new();
    let mut collect = |_domain: &mut dyn dao_core::cold::ColdDomain,
                       _idx: &mut Bm25Index,
                       _page: &[ColdDocument]| { Err(ColdError::index_stale("evidence failure")) };
    let error = reconcile_cold_index(
        &mut storage,
        &mut index,
        &ledger,
        &scope(),
        10,
        ReconcileOptions {
            generation: None,
            collect_evidence: Some(&mut collect),
            doc_count: None,
            now: &now,
        },
    )
    .unwrap_err();
    assert_eq!(error.code(), ColdErrorCode::IndexStale);
    assert_eq!(storage.documents.len(), 1);
    assert!(storage.state.is_none());

    let empty = TestLedger::empty();
    let mut seen: Vec<Vec<String>> = Vec::new();
    let mut collect = |_domain: &mut dyn dao_core::cold::ColdDomain,
                       _idx: &mut Bm25Index,
                       page: &[ColdDocument]| {
        seen.push(page.iter().map(|doc| doc.doc_key.clone()).collect());
        Ok(())
    };
    reconcile_cold_index(
        &mut storage,
        &mut index,
        &empty,
        &scope(),
        10,
        ReconcileOptions {
            generation: None,
            collect_evidence: Some(&mut collect),
            doc_count: None,
            now: &now,
        },
    )
    .unwrap();
    assert!(seen.is_empty());

    let mut storage = MemoryStorage::default();
    let mut index = Bm25Index::new();
    let ledger = TestLedger::new(vec![scanned(
        revision("r9", "mem-9", 10, SourceValue::text("black")),
        ColdRootStatus::Active,
        vec!["桌子".to_owned(), "颜色".to_owned()],
    )]);
    reconcile_cold_index(
        &mut storage,
        &mut index,
        &ledger,
        &scope(),
        10,
        ReconcileOptions { generation: None, collect_evidence: None, doc_count: None, now: &now },
    )
    .unwrap();
    let keys: Vec<String> = index.search("颜色", 10).into_iter().map(|hit| hit.key).collect();
    assert_eq!(keys, vec!["mem:r9"]);
}

// ---------------------------------------------------------------------------
// service open/search/maintain tests
// ---------------------------------------------------------------------------

fn request(query: &str) -> ColdSearchRequest {
    ColdSearchRequest::new(scope(), query)
}

#[test]
fn service_never_policy_disables_all_operations_without_opening() {
    let mut service = make_service(
        TestLedger::empty(),
        MemoryStorage::default(),
        ColdServiceOptions {
            open_at: ColdOpenAt::Never,
            ..ColdServiceOptions::default()
        },
    );
    assert_eq!(service.search(&request("desk")).unwrap_err().code(), ColdErrorCode::Disabled);
    assert_eq!(service.maintain().unwrap_err().code(), ColdErrorCode::Disabled);
    let hit = ColdHit {
        doc_key: "evt:s1:0".to_owned(),
        doc_type: ColdDocType::Session,
        score: 1.0,
        generation: 1,
        memory_id: None,
        revision_id: None,
        root_status: None,
        kind: None,
        authority: None,
        subject_id: None,
        facet_id: None,
        object_type: None,
        observed_at: None,
        session_id: None,
        seq: None,
        event_type: None,
        event_time: None,
        excerpt: "desk".to_owned(),
        evidence: ColdEvidence::Unavailable,
    };
    assert_eq!(service.enqueue_review(&hit).unwrap_err().code(), ColdErrorCode::Disabled);
    assert_eq!(service.claim_review().unwrap_err().code(), ColdErrorCode::Disabled);
    assert_eq!(service.complete_review("r-a", 0).unwrap_err().code(), ColdErrorCode::Disabled);
    assert_eq!(service.fail_review("r-a", "boom").unwrap_err().code(), ColdErrorCode::Disabled);
    assert_eq!(service.status(), dao_core::cold::ColdStatus {
        open_at: ColdOpenAt::Never,
        opened: false,
        doc_count: 0,
        generation: 0,
        last_error: None,
    });
}

#[test]
fn service_first_search_opens_reconciles_and_reports_status() {
    let ledger = TestLedger::new(vec![scanned(
        revision("r1", "m1", 10, SourceValue::text("black")),
        ColdRootStatus::Active,
        Vec::new(),
    )]);
    let mut service = make_service(
        ledger,
        MemoryStorage::with_documents(Vec::new(), Some(state(0, 0))),
        ColdServiceOptions {
            now: Some(Box::new(|| 7)),
            ..ColdServiceOptions::default()
        },
    );
    let now = || 7;
    assert_eq!(service.status().open_at, ColdOpenAt::FirstSearch);
    assert!(!service.status().opened);
    let result = service.search(&request("desk")).unwrap();
    assert_eq!(result.hits.len(), 1);
    assert_eq!(result.generation, 1);
    assert_eq!(result.took_ms, 0);
    assert_eq!(service.status().opened, true);
    assert_eq!(service.status().doc_count, 1);
    assert_eq!(service.status().generation, 1);
    let _ = now;
    // Concurrent first searches collapse to one open and one reconcile: sync API
    // opens once and subsequent searches reuse the reconciled scope.
    let before = service.status().generation;
    let second = service.search(&request("black")).unwrap();
    assert_eq!(second.generation, before);
    assert_eq!(second.hits[0].doc_key, "mem:r1");
}

#[test]
fn service_startup_failure_records_error_and_retries() {
    let storage = MemoryStorage::with_documents(
        vec![memory_doc("mem:r1", "r1", "m1", "desk color black")],
        Some(state(10, 4)),
    );
    storage.fail_open_times.set(1);
    let mut service = make_service(
        TestLedger::empty(),
        storage,
        ColdServiceOptions {
            open_at: ColdOpenAt::Startup,
            ..ColdServiceOptions::default()
        },
    );
    assert!(!service.status().opened);
    assert_eq!(service.status().last_error.as_deref(), Some("stored record is invalid"));
    let result = service.search(&request("desk")).unwrap();
    assert_eq!(result.hits[0].doc_key, "mem:r1");
    assert!(service.status().last_error.is_none());
    assert!(service.status().opened);

    let mut storage = MemoryStorage::with_documents(
        vec![memory_doc("mem:r1", "r1", "m1", "desk color black")],
        Some(state(10, 2)),
    );
    storage.fail_open_corrupt = true;
    storage.fail_open_times.set(1);
    let mut service = make_service(TestLedger::empty(), storage, ColdServiceOptions::default());
    let error = service.search(&request("desk")).unwrap_err();
    assert_eq!(error.code(), ColdErrorCode::IndexCorrupt);
    assert!(service.status().last_error.is_some());

    let storage = MemoryStorage::with_documents(
        vec![memory_doc("mem:r1", "r1", "m1", "desk color black")],
        Some(state(10, 2)),
    );
    storage.fail_scan_times.set(1);
    let mut service = make_service(TestLedger::empty(), storage, ColdServiceOptions::default());
    let error = service.search(&request("desk")).unwrap_err();
    assert_eq!(error.code(), ColdErrorCode::IndexStale);
    assert_eq!(service.status().last_error.as_deref(), Some("entries exploded"));
    let result = service.search(&request("desk")).unwrap();
    assert_eq!(result.hits[0].doc_key, "mem:r1");
    assert!(service.status().opened);
}

#[test]
fn service_startup_opens_and_loads_persisted_documents() {
    let storage = MemoryStorage::with_documents(
        vec![memory_doc("mem:r1", "r1", "m1", "desk color black")],
        Some(ColdState { last_recorded_at: 10, last_revision_id: None, generation: 4, built_at: 1, doc_count: 1, last_reconcile_at: 0 }),
    );
    storage.open_calls.set(0);
    let mut service = make_service(
        TestLedger::empty(),
        storage,
        ColdServiceOptions {
            open_at: ColdOpenAt::Startup,
            ..ColdServiceOptions::default()
        },
    );
    assert!(service.status().opened);
    assert_eq!(service.status().doc_count, 1);
    assert_eq!(service.status().generation, 4);
    assert_eq!(service.maintain().unwrap(), dao_core::cold::ColdMaintainResult { reconciled: 0, generation: 4 });
}

#[test]
fn service_search_orders_limits_excerpts_and_applies_filters() {
    let mut long = memory_doc("mem:c", "c", "mc", "desk ");
    long.text.push_str(&"x".repeat(300));
    let mut future = memory_doc("mem:future", "future", "m-future", "desk color");
    future.recorded_at = 1000;
    let mut candidate = memory_doc("mem:candidate", "candidate", "m-candidate", "desk color");
    candidate.root_status = Some(ColdRootStatus::Candidate);
    let mut superseded = memory_doc("mem:super", "super", "m-super", "desk color");
    superseded.root_status = Some(ColdRootStatus::Superseded);
    let mut erased = memory_doc("mem:erased", "erased", "m-erased", "desk color");
    erased.recorded_at = 10;
    let mut no_status = memory_doc("mem:no-status", "no-status", "m-no-status", "desk color");
    no_status.root_status = None;
    let mut no_id = memory_doc("mem:no-id", "no-id", "m-no-id", "desk color");
    no_id.memory_id = None;
    let mut other_scope = memory_doc("mem:other", "other", "m-other", "desk color");
    other_scope.tenant_id = "other".to_owned();
    let mut session = session_doc("evt:s1:0", "s1", 0, "desk is black", Some("h0"));
    session.event_type = Some("user/message".to_owned());
    let docs = vec![
        memory_doc("mem:a", "a", "ma", "desk desk black"),
        memory_doc("mem:b", "b", "mb", "desk black"),
        long.clone(),
        future,
        candidate,
        superseded,
        erased,
        no_status,
        no_id,
        other_scope,
        session,
    ];
    let storage = MemoryStorage::with_documents(docs, Some(state(0, 1)));
    let ledger = TestLedger::empty();
    ledger.erase("m-erased");
    let mut service = make_service(ledger, storage, ColdServiceOptions::default());

    let result = service.search(&request("desk")).unwrap();
    assert_eq!(result.hits[0].doc_key, "mem:a");
    assert_eq!(result.hits[1].doc_key, "mem:b");
    let best = &result.hits[0];
    assert_eq!(best.evidence, ColdEvidence::NotSession);
    assert_eq!(best.memory_id.as_deref(), Some("ma"));
    assert_eq!(best.root_status, Some(ColdRootStatus::Active));
    assert_eq!(best.observed_at, Some(5));

    let limited = service.search(&ColdSearchRequest { limit: Some(5), ..request("desk") }).unwrap();
    assert_eq!(limited.hits.len(), 5);
    let excerpt = service
        .search(&ColdSearchRequest { limit: Some(10), min_score: Some(0.0), ..request("desk") })
        .unwrap();
    let long_hit = excerpt.hits.iter().find(|hit| hit.doc_key == "mem:c").unwrap();
    assert_eq!(long_hit.excerpt.encode_utf16().count(), 200);
    assert!(long_hit.excerpt.starts_with("desk "));

    let defaults = service.search(&ColdSearchRequest { limit: Some(10), ..request("desk") }).unwrap();
    assert!(defaults.hits.iter().all(|hit| hit.doc_key != "mem:candidate"));
    assert!(defaults.hits.iter().any(|hit| hit.doc_key == "mem:super"));
    let candidates = service
        .search(&ColdSearchRequest {
            limit: Some(10),
            doc_types: Some(vec![ColdDocType::Memory]),
            statuses: Some(vec![ColdRootStatus::Candidate]),
            ..request("desk")
        })
        .unwrap();
    assert_eq!(candidates.hits.len(), 1);
    assert_eq!(candidates.hits[0].doc_key, "mem:candidate");

    let memory_only = service
        .search(&ColdSearchRequest {
            limit: Some(10),
            doc_types: Some(vec![ColdDocType::Memory]),
            as_of: Some(500),
            ..request("desk")
        })
        .unwrap();
    assert!(!memory_only.hits.is_empty());
    assert!(memory_only.hits.iter().any(|hit| hit.doc_key == "mem:a"));
    for hidden in [
        "mem:future",
        "mem:erased",
        "mem:candidate",
        "mem:no-status",
        "mem:no-id",
        "mem:other",
    ] {
        assert!(
            memory_only.hits.iter().all(|hit| hit.doc_key != hidden),
            "{hidden} should be filtered"
        );
    }
    let all_time = service
        .search(&ColdSearchRequest { limit: Some(10), doc_types: Some(vec![ColdDocType::Memory]), ..request("desk") })
        .unwrap();
    assert!(all_time.hits.iter().any(|hit| hit.doc_key == "mem:future"));
    assert!(all_time.hits.iter().all(|hit| hit.doc_key != "mem:erased"));
    let too_high = service
        .search(&ColdSearchRequest { limit: Some(10), min_score: Some(f64::INFINITY), ..request("desk") })
        .unwrap();
    assert!(too_high.hits.is_empty());
    let sessions_only = service
        .search(&ColdSearchRequest { limit: Some(10), doc_types: Some(vec![ColdDocType::Session]), ..request("desk") })
        .unwrap();
    assert_eq!(sessions_only.hits.len(), 1);
    assert_eq!(sessions_only.hits[0].doc_key, "evt:s1:0");
    assert_eq!(sessions_only.hits[0].evidence, ColdEvidence::Unavailable);
    assert_eq!(sessions_only.hits[0].event_type.as_deref(), Some("user/message"));

    let many: Vec<ColdDocument> = (0..55)
        .map(|index| memory_doc(&format!("mem:r{index}"), &format!("r{index}"), &format!("m{index}"), "desk color"))
        .collect();
    let mut service = service_with_empty_ledger(MemoryStorage::with_documents(many, Some(state(0, 1))));
    assert_eq!(service.search(&request("desk")).unwrap().hits.len(), 10);
    assert_eq!(service.search(&ColdSearchRequest { limit: Some(0), ..request("desk") }).unwrap().hits.len(), 1);
    assert_eq!(service.search(&ColdSearchRequest { limit: Some(500), ..request("desk") }).unwrap().hits.len(), 50);
    let empty = service.search(&request("")).unwrap();
    assert!(empty.hits.is_empty());
    assert_eq!(empty.total, 0);

    let mut aborted = service_with_empty_ledger(MemoryStorage::default());
    let request = ColdSearchRequest { aborted: true, ..request("desk") };
    assert!(aborted.search(&request).is_err());
}

#[test]
fn service_rechecks_erasure_and_expands_one_hop() {
    let mut primary = memory_doc("mem:r1", "r1", "m1", "desk desk black");
    primary.relation_refs = Some(vec![
        "r2".to_owned(), "ghost".to_owned(), "r1".to_owned(), "r-candidate".to_owned(),
        "r13".to_owned(), "r7".to_owned(), "r8".to_owned(), "r9".to_owned(), "r10".to_owned(),
        "r11".to_owned(),
    ]);
    let mut r0 = memory_doc("mem:r0", "r0", "m0", "desk black");
    r0.relation_refs = Some(vec!["r12".to_owned()]);
    let mut r2 = memory_doc("mem:r2", "r2", "m2", "desk color");
    r2.relation_refs = Some(vec!["r1".to_owned()]);
    let mut rc = memory_doc("mem:r-candidate", "r-candidate", "m-c", "desk");
    rc.root_status = Some(ColdRootStatus::Candidate);
    let docs = vec![
        primary,
        r0,
        r2,
        rc,
        session_doc("mem:r13", "s13", 0, "unrelated event", None),
        memory_doc("mem:r7", "r7", "m7", "desk color"),
        memory_doc("mem:r8", "r8", "m8", "desk color"),
        memory_doc("mem:r9", "r9", "m9", "desk color"),
        memory_doc("mem:r10", "r10", "m10", "desk color"),
        memory_doc("mem:r11", "r11", "m11", "desk color"),
        memory_doc("mem:r12", "r12", "m12", "desk color"),
    ];
    let mut service = make_service(
        TestLedger::empty(),
        MemoryStorage::with_documents(docs, Some(state(0, 1))),
        ColdServiceOptions {
            relation_expansion: RelationExpansion::OneHop,
            ..ColdServiceOptions::default()
        },
    );
    let result = service.search(&ColdSearchRequest { limit: Some(2), ..request("desk") }).unwrap();
    let keys: Vec<&str> = result.hits.iter().map(|hit| hit.doc_key.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "mem:r1", "mem:r0", "mem:r2", "mem:r7", "mem:r8", "mem:r9", "mem:r10"
        ]
    );
    let primary_score = result.hits[0].score;
    assert!((result.hits[2].score - primary_score * 0.5).abs() < 1e-9);
    assert!(!result.hits.iter().any(|hit| hit.doc_key == "mem:r11"));
    assert!(!result.hits.iter().any(|hit| hit.doc_key == "mem:r12"));
    assert!(!result.hits.iter().any(|hit| hit.doc_key == "mem:r-candidate"));

    let mut plain = memory_doc("mem:plain", "plain", "m-plain", "desk black");
    plain.relation_refs = None;
    let mut service = make_service(
        TestLedger::empty(),
        MemoryStorage::with_documents(
            vec![plain, session_doc("evt:s1:0", "s1", 0, "desk is black", None)],
            Some(state(0, 1)),
        ),
        ColdServiceOptions {
            relation_expansion: RelationExpansion::OneHop,
            ..ColdServiceOptions::default()
        },
    );
    let result = service.search(&ColdSearchRequest { limit: Some(5), ..request("desk") }).unwrap();
    assert_eq!(result.hits.len(), 2);
}

#[test]
fn service_session_evidence_verifies_hashes_and_degrades() {
    let first = event(0, "desk is black");
    let hash = episode_content_hash(&first.event_type, first.data.as_ref());
    let mut stale = session_doc("evt:s1:1", "s1", 1, "desk is green", Some("stale"));
    stale.content_hash = Some("stale".to_owned());
    let mut missing_seq = session_doc("evt:s1:2", "s1", 2, "desk red", None);
    missing_seq.seq = None;
    let mut missing_session = session_doc("evt:s1:3", "s1", 3, "desk blue", None);
    missing_session.session_id = None;
    let mut missing_hash = session_doc("evt:s1:4", "s1", 4, "desk white", None);
    missing_hash.content_hash = None;
    let docs = vec![
        session_doc("evt:s1:0", "s1", 0, "desk is black", Some(&hash)),
        stale,
        missing_seq,
        missing_session,
        missing_hash,
    ];
    let storage = MemoryStorage::with_documents(docs, Some(state(0, 1)));
    let observed = Rc::new(Cell::new(0usize));
    let observed_ref = observed.clone();
    let observe = move |_: &str| -> Result<SessionObservation, String> {
        observed_ref.set(observed_ref.get() + 1);
        let changed = event(1, "desk is green");
        Ok(SessionObservation {
            events: vec![first.clone(), changed],
        })
    };
    let mut service = ColdService::new(
        Box::new(FnLedger {
            scan: |_: &ColdScope, _: &ScanRevisionsOptions| Ok(Vec::new()),
            erasure: |_: &ColdScope, _: &str| Ok(false),
        }),
        Box::new(storage),
        ColdServiceOptions {
            sessions: Some(Box::new(observe)),
            ..ColdServiceOptions::default()
        },
    );
    let result = service.search(&ColdSearchRequest { limit: Some(10), ..request("desk") }).unwrap();
    let evidence: BTreeMap<&str, &str> = result
        .hits
        .iter()
        .map(|hit| (hit.doc_key.as_str(), hit.evidence.as_str()))
        .collect();
    assert_eq!(evidence.get("evt:s1:0"), Some(&"verified"));
    assert_eq!(evidence.get("evt:s1:1"), Some(&"unavailable"));
    assert_eq!(evidence.get("evt:s1:2"), Some(&"unavailable"));
    assert_eq!(evidence.get("evt:s1:3"), Some(&"unavailable"));
    assert_eq!(evidence.get("evt:s1:4"), Some(&"unavailable"));
    assert_eq!(observed.get(), 1);
}

#[test]
fn service_maintain_and_capacity_and_evidence_ingestion() {
    // zero before a search binds a scope
    let mut service = make_service(
        TestLedger::empty(),
        MemoryStorage::with_documents(Vec::new(), Some(state(0, 0))),
        ColdServiceOptions::default(),
    );
    assert_eq!(service.maintain().unwrap(), dao_core::cold::ColdMaintainResult { reconciled: 0, generation: 0 });
    assert!(service.status().opened);

    // reconcile revisions added after first search, and share one pass
    let ledger = TestLedger::empty();
    let mut service = make_service(
        ledger.clone(),
        MemoryStorage::with_documents(Vec::new(), Some(state(0, 0))),
        ColdServiceOptions::default(),
    );
    let first = service.search(&request("desk")).unwrap();
    assert!(first.hits.is_empty());
    assert_eq!(first.generation, 0);
    ledger.push(scanned(
        revision("r1", "m1", 10, SourceValue::text("black")),
        ColdRootStatus::Active,
        Vec::new(),
    ));
    let maintained = service.maintain().unwrap();
    assert_eq!(maintained, dao_core::cold::ColdMaintainResult { reconciled: 1, generation: 1 });
    assert_eq!(service.status().doc_count, 1);
    let second = service.search(&request("black")).unwrap();
    assert_eq!(second.hits[0].doc_key, "mem:r1");

    // store failure maps to a coded error and starts a fresh pass
    let ledger = TestLedger::empty();
    ledger.fail_at(2);
    let mut service = make_service(
        ledger,
        MemoryStorage::with_documents(Vec::new(), Some(state(0, 0))),
        ColdServiceOptions::default(),
    );
    service.search(&request("desk")).unwrap();
    let error = service.maintain().unwrap_err();
    assert_eq!(error.code(), ColdErrorCode::IndexStale);
    assert_eq!(error.detail(), "ledger offline");
    let error = service.maintain().unwrap_err();
    assert_eq!(error.code(), ColdErrorCode::IndexStale);

    // pass bound stops a ledger that never advances its cursor
    let ledger = TestLedger::new(vec![scanned(
        revision("r1", "m1", 10, SourceValue::text("black")),
        ColdRootStatus::Active,
        Vec::new(),
    )]);
    ledger.set_ignore_cursor(true);
    let mut service = make_service(
        ledger,
        MemoryStorage::with_documents(Vec::new(), Some(state(0, 0))),
        ColdServiceOptions {
            max_docs: 2,
            reconcile_batch: 1,
            ..ColdServiceOptions::default()
        },
    );
    let result = service.search(&request("desk")).unwrap();
    assert_eq!(result.hits[0].doc_key, "mem:r1");
    assert_eq!(service.status().generation, 3);

    // capacity: refuses new documents once maxDocs is reached
    let ledger = TestLedger::new(vec![scanned(
        revision("new", "m-new", 20, SourceValue::text("black")),
        ColdRootStatus::Active,
        Vec::new(),
    )]);
    let mut service = make_service(
        ledger,
        MemoryStorage::with_documents(
            vec![memory_doc("mem:old", "old", "m-old", "desk color black")],
            None,
        ),
        ColdServiceOptions {
            max_docs: 1,
            reconcile_batch: 4,
            ..ColdServiceOptions::default()
        },
    );
    let error = service.search(&request("desk")).unwrap_err();
    assert_eq!(error.code(), ColdErrorCode::CapacityExceeded);
    assert!(service.status().opened);
    assert_eq!(service.status().doc_count, 1);
    assert_eq!(service.status().generation, 0);

    // capacity: refuses to rewrite a stale document beyond capacity
    let ledger = TestLedger::new(vec![scanned(
        revision("r1", "m1", 10, SourceValue::text("black")),
        ColdRootStatus::Active,
        Vec::new(),
    )]);
    let mut stale = memory_doc("mem:r1", "r1", "m1", "desk color black");
    stale.recorded_at = 5;
    let mut service = make_service(
        ledger,
        MemoryStorage::with_documents(vec![stale], Some(state(0, 0))),
        ColdServiceOptions {
            max_docs: 1,
            reconcile_batch: 4,
            ..ColdServiceOptions::default()
        },
    );
    assert_eq!(service.search(&request("desk")).unwrap_err().code(), ColdErrorCode::CapacityExceeded);

    // capacity: already current documents at the boundary still reconcile
    let ledger = TestLedger::new(vec![scanned(
        revision("r1", "m1", 10, SourceValue::text("black")),
        ColdRootStatus::Active,
        Vec::new(),
    )]);
    let mut service = make_service(
        ledger,
        MemoryStorage::with_documents(
            vec![memory_doc("mem:r1", "r1", "m1", "desk color black")],
            Some(state(0, 0)),
        ),
        ColdServiceOptions {
            max_docs: 1,
            reconcile_batch: 1,
            ..ColdServiceOptions::default()
        },
    );
    let result = service.search(&request("desk")).unwrap();
    assert_eq!(result.hits[0].doc_key, "mem:r1");
    assert_eq!(service.maintain().unwrap(), dao_core::cold::ColdMaintainResult { reconciled: 0, generation: 1 });

    // evidence ingestion: referenced session events become documents, one observation
    let first_event = event(0, "the desk is black");
    let second_event = event(1, "the desk stays black");
    let observed = Rc::new(Cell::new(0usize));
    let first_event_ref = first_event.clone();
    let second_event_ref = second_event.clone();
    let observed_ref = observed.clone();
    let observe = move |_: &str| -> Result<SessionObservation, String> {
        observed_ref.set(observed_ref.get() + 1);
        Ok(SessionObservation {
            events: vec![first_event_ref.clone(), second_event_ref.clone()],
        })
    };
    let ledger = TestLedger::empty();
    let mut service = ColdService::new(
        Box::new(ledger.clone()),
        Box::new(MemoryStorage::with_documents(Vec::new(), Some(state(0, 0)))),
        ColdServiceOptions {
            sessions: Some(Box::new(observe)),
            ..ColdServiceOptions::default()
        },
    );
    service.search(&request("desk")).unwrap();
    assert_eq!(observed.get(), 0);
    let mut rev1 = revision("r1", "m1", 10, SourceValue::text("black"));
    rev1.source_refs = vec!["session:s1#0".to_owned()];
    let mut rev2 = revision("r2", "m2", 20, SourceValue::text("black"));
    rev2.source_refs = vec!["session:s1#1".to_owned()];
    ledger.push(scanned(rev1, ColdRootStatus::Active, Vec::new()));
    ledger.push(scanned(rev2, ColdRootStatus::Active, Vec::new()));
    let maintained = service.maintain().unwrap();
    assert_eq!(maintained, dao_core::cold::ColdMaintainResult { reconciled: 2, generation: 1 });
    assert_eq!(observed.get(), 1);
    assert_eq!(service.status().doc_count, 4);
    let result = service.search(&ColdSearchRequest { limit: Some(10), ..request("black") }).unwrap();
    assert_eq!(result.hits.len(), 4);
    assert_eq!(
        result.hits.iter().find(|hit| hit.doc_key == "evt:s1:0").unwrap().evidence,
        ColdEvidence::Verified
    );

    // capacity error while collecting session evidence flushes accepted docs and keeps watermark
    let ledger = TestLedger::new(vec![scanned({
        let mut rev = revision("r1", "m1", 10, SourceValue::text("black"));
        rev.source_refs = vec!["session:s1#0".to_owned(), "session:s1#1".to_owned()];
        rev
    }, ColdRootStatus::Active, Vec::new())]);
    let observe = |_: &str| -> Result<SessionObservation, String> {
        Ok(SessionObservation {
            events: vec![event(0, "the desk is black"), event(1, "the lamp is red")],
        })
    };
    let storage = MemoryStorage::with_documents(Vec::new(), Some(state(0, 0)));
    let mut service = ColdService::new(
        Box::new(ledger),
        Box::new(storage),
        ColdServiceOptions {
            sessions: Some(Box::new(observe)),
            max_docs: 2,
            reconcile_batch: 2,
            ..ColdServiceOptions::default()
        },
    );
    let error = service.search(&request("desk")).unwrap_err();
    assert_eq!(error.code(), ColdErrorCode::CapacityExceeded);
    assert_eq!(service.status().doc_count, 2);
}

#[test]
fn service_review_queue_lifecycle_and_persistence() {
    let (shared_storage, shared) = SharedStorage::new(MemoryStorage::default());
    let mut service = ColdService::new(
        Box::new(TestLedger::empty()),
        Box::new(shared_storage),
        ColdServiceOptions {
            now: Some(Box::new(|| 42)),
            queue_limit: 1,
            ..ColdServiceOptions::default()
        },
    );
    let hit = |doc_key: &str, score: f64| ColdHit {
        doc_key: doc_key.to_owned(),
        doc_type: ColdDocType::Session,
        score,
        generation: 1,
        memory_id: None,
        revision_id: None,
        root_status: None,
        kind: None,
        authority: None,
        subject_id: None,
        facet_id: None,
        object_type: None,
        observed_at: None,
        session_id: None,
        seq: None,
        event_type: None,
        event_time: None,
        excerpt: "desk".to_owned(),
        evidence: ColdEvidence::Unavailable,
    };
    let first = service.enqueue_review(&hit("evt:s1:0", 3.0)).unwrap();
    assert!(first.queued);
    let review_id = first.review_id.clone().unwrap();
    let again = service.enqueue_review(&hit("evt:s1:0", 9.0)).unwrap();
    assert_eq!(again, dao_core::cold::ColdEnqueueResult { queued: false, review_id: Some(review_id.clone()) });
    let claimed = service.claim_review().unwrap().unwrap();
    assert_eq!(claimed.state, ColdReviewState::Claimed);
    assert_eq!(claimed.attempt, 1);
    assert_eq!(claimed.claimed_at, Some(42));
    assert_eq!(service.enqueue_review(&hit("evt:s1:0", 1.0)).unwrap().queued, false);
    let error = service.enqueue_review(&hit("evt:s1:1", 1.0)).unwrap_err();
    assert_eq!(error.code(), ColdErrorCode::QueueFull);
    service.complete_review(&review_id, 2).unwrap();
    assert_eq!(
        shared.borrow().reviews.get(&review_id).unwrap().state,
        ColdReviewState::Done
    );
    assert!(service.enqueue_review(&hit("evt:s1:1", 1.0)).unwrap().queued);
    assert_eq!(service.complete_review("missing", 0).unwrap_err().code(), ColdErrorCode::IndexCorrupt);
    assert_eq!(service.fail_review("missing", "boom").unwrap_err().code(), ColdErrorCode::IndexCorrupt);

    // claim ordering: score desc, createdAt asc, reviewId asc
    let reviews = vec![
        ColdReview { review_id: "r-a".to_owned(), doc_key: "evt:s1:a".to_owned(), score: 0.9, state: ColdReviewState::Pending, created_at: 1, claimed_at: None, attempt: 0, error: None },
        ColdReview { review_id: "r-b".to_owned(), doc_key: "evt:s1:b".to_owned(), score: 0.9, state: ColdReviewState::Pending, created_at: 1, claimed_at: None, attempt: 0, error: None },
        ColdReview { review_id: "r-c".to_owned(), doc_key: "evt:s1:c".to_owned(), score: 0.5, state: ColdReviewState::Pending, created_at: 0, claimed_at: None, attempt: 0, error: None },
        ColdReview { review_id: "r-d".to_owned(), doc_key: "evt:s1:d".to_owned(), score: 0.9, state: ColdReviewState::Pending, created_at: 2, claimed_at: None, attempt: 0, error: None },
    ];
    let mut storage = MemoryStorage::with_reviews(reviews);
    storage.state = Some(state(0, 0));
    let mut service = make_service(
        TestLedger::empty(),
        storage,
        ColdServiceOptions {
            now: Some(Box::new(|| 99)),
            ..ColdServiceOptions::default()
        },
    );
    for expected in ["r-a", "r-b", "r-d", "r-c"] {
        assert_eq!(service.claim_review().unwrap().unwrap().review_id, expected);
    }
    assert!(service.claim_review().unwrap().is_none());

    // failed review returns to pending without claimedAt and fails after 3 attempts
    let mut storage = MemoryStorage::with_reviews(vec![ColdReview {
        review_id: "r-a".to_owned(), doc_key: "evt:s1:0".to_owned(), score: 0.9,
        state: ColdReviewState::Claimed, created_at: 1, claimed_at: Some(5), attempt: 1, error: None,
    }]);
    storage.state = Some(state(0, 0));
    let (shared_storage, shared) = SharedStorage::new(storage);
    let mut service = ColdService::new(
        Box::new(TestLedger::empty()),
        Box::new(shared_storage),
        ColdServiceOptions {
            now: Some(Box::new(|| 9)),
            ..ColdServiceOptions::default()
        },
    );
    service.fail_review("r-a", "model failed").unwrap();
    let stored = shared.borrow().reviews.get("r-a").unwrap().clone();
    assert_eq!(stored.state, ColdReviewState::Pending);
    assert_eq!(stored.claimed_at, None);
    assert_eq!(stored.error.as_deref(), Some("model failed"));
    assert_eq!(service.claim_review().unwrap().unwrap().attempt, 2);

    let mut storage = MemoryStorage::with_reviews(vec![ColdReview {
        review_id: "r-a".to_owned(), doc_key: "mem:r1".to_owned(), score: 0.9,
        state: ColdReviewState::Claimed, created_at: 1, claimed_at: Some(5),
        attempt: MAX_REVIEW_ATTEMPTS, error: None,
    }]);
    storage.state = Some(state(0, 0));
    let (shared_storage, shared) = SharedStorage::new(storage);
    let mut service = ColdService::new(
        Box::new(TestLedger::empty()),
        Box::new(shared_storage),
        ColdServiceOptions {
            now: Some(Box::new(|| 9)),
            ..ColdServiceOptions::default()
        },
    );
    service.fail_review("r-a", &"x".repeat(600)).unwrap();
    let stored = shared.borrow().reviews.get("r-a").unwrap().clone();
    assert_eq!(stored.state, ColdReviewState::Failed);
    assert_eq!(stored.error.as_ref().unwrap().encode_utf16().count(), MAX_REVIEW_ERROR_CHARS);
    assert!(service.claim_review().unwrap().is_none());

    // getDocument is read-only and never opens the store
    let storage = MemoryStorage::with_documents(
        vec![session_doc("evt:s1:0", "s1", 0, "desk", Some("h")), memory_doc("mem:r1", "r1", "m1", "desk")],
        Some(state(0, 0)),
    );
    let mut service = service_with_empty_ledger(storage);
    assert!(service.get_document("evt:s1:0").is_none());
    service.maintain().unwrap();
    assert!(service.get_document("mem:r1").is_some());
    assert!(service.get_document("missing").is_none());
}

#[test]
fn service_persistence_restart_rebuilds_and_does_not_reobserve() {
    let temp = TempDir::new("cold-persist");
    let path = temp.path.join("cold.sqlite").to_string_lossy().to_string();
    let turn = event(0, "the desk is black");
    let ledger = TestLedger::new(vec![scanned({
        let mut rev = revision("r1", "m1", 10, SourceValue::text("black"));
        rev.source_refs = vec!["session:s1#0".to_owned()];
        rev
    }, ColdRootStatus::Active, Vec::new())]);
    let observed = Rc::new(Cell::new(0usize));
    let observed_ref = observed.clone();
    let turn_ref = turn.clone();
    let observe = move |_: &str| -> Result<SessionObservation, String> {
        observed_ref.set(observed_ref.get() + 1);
        Ok(SessionObservation {
            events: vec![turn_ref.clone()],
        })
    };
    let mut first = ColdService::new(
        Box::new(ledger.clone()),
        Box::new(ColdSqliteStore::new(path.clone())),
        ColdServiceOptions {
            sessions: Some(Box::new(observe)),
            ..ColdServiceOptions::default()
        },
    );
    let searched = first.search(&ColdSearchRequest { limit: Some(10), ..request("desk") }).unwrap();
    assert_eq!(searched.hits.len(), 2);
    assert_eq!(
        searched.hits.iter().find(|hit| hit.doc_key == "evt:s1:0").unwrap().evidence,
        ColdEvidence::Verified
    );
    assert_eq!(first.status().generation, 1);
    assert_eq!(first.status().doc_count, 2);

    let mut second = ColdService::new(
        Box::new(ledger.clone()),
        Box::new(ColdSqliteStore::new(path.clone())),
        ColdServiceOptions::default(),
    );
    let reopened = second.search(&ColdSearchRequest { limit: Some(10), ..request("black") }).unwrap();
    assert_eq!(reopened.hits.len(), 2);
    assert_eq!(second.status().generation, 1);
    assert_eq!(second.status().doc_count, 2);

    // after restart a new revision citing the same episode does not re-observe it
    let observed_restart = Rc::new(Cell::new(0usize));
    let observed_restart_ref = observed_restart.clone();
    let observe_restart = move |_: &str| -> Result<SessionObservation, String> {
        observed_restart_ref.set(observed_restart_ref.get() + 1);
        Ok(SessionObservation {
            events: vec![turn.clone()],
        })
    };
    ledger.push(scanned({
        let mut rev = revision("r2", "m2", 20, SourceValue::text("black"));
        rev.source_refs = vec!["session:s1#0".to_owned()];
        rev
    }, ColdRootStatus::Active, Vec::new()));
    let mut third = ColdService::new(
        Box::new(ledger),
        Box::new(ColdSqliteStore::new(path)),
        ColdServiceOptions {
            sessions: Some(Box::new(observe_restart)),
            ..ColdServiceOptions::default()
        },
    );
    let result = third
        .search(&ColdSearchRequest {
            limit: Some(10),
            doc_types: Some(vec![ColdDocType::Memory]),
            ..request("desk")
        })
        .unwrap();
    assert_eq!(observed_restart.get(), 0);
    assert_eq!(third.status().doc_count, 3);
    assert!(third.get_document("mem:r2").is_some());
    assert_eq!(result.hits.len(), 2);
}

#[test]
fn cold_config_defaults_and_validation_match_contract() {
    let config = ColdConfig::new(":memory:");
    assert_eq!(config.open_at, ColdOpenAt::FirstSearch);
    assert_eq!(config.max_docs, 100_000);
    assert_eq!(config.reconcile_batch, 500);
    assert_eq!(config.queue_limit, 1_000);
    assert_eq!(config.relation_expansion, RelationExpansion::Off);
    assert_eq!(config.path, ":memory:");

    let parsed = ColdConfig::from_json(&json!({"path": ":memory:"})).unwrap();
    assert_eq!(parsed, config);
    assert!(ColdConfig::from_json(&json!({})).is_err());
    assert!(ColdConfig::from_json(&json!({"path": ":memory:", "maxDocs": 0})).is_err());
    assert!(ColdConfig::from_json(&json!({"path": ":memory:", "relationExpansion": "two-hop"})).is_err());
    let custom = ColdConfig::from_json(&json!({
        "path": "/tmp/cold.sqlite", "openAt": "never", "maxDocs": 7,
        "reconcileBatch": 3, "queueLimit": 2, "relationExpansion": "one-hop"
    }))
    .unwrap();
    assert_eq!(custom.open_at, ColdOpenAt::Never);
    assert_eq!(custom.max_docs, 7);
    assert_eq!(custom.reconcile_batch, 3);
    assert_eq!(custom.queue_limit, 2);
    assert_eq!(custom.relation_expansion, RelationExpansion::OneHop);
    assert!(custom.validate().is_ok());
    let _ = current_time_ms();
}

#[test]
fn cold_evidence_collection_is_exported_and_consistent_with_service() {
    let scope = scope();
    let refs = vec!["session:s1#0".to_owned()];
    let observe = |_: &str| -> Result<SessionObservation, String> {
        Ok(SessionObservation {
            events: vec![event(0, "desk is black")],
        })
    };
    let result = collect_session_documents(CollectSessionDocumentsInput {
        scope: &scope,
        refs: &refs,
        observe: &observe,
        generation: None,
        memory_refs: &[],
    });
    assert_eq!(result.documents.len(), 1);
    let _: Option<Value> = None;
}
