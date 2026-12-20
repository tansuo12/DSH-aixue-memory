// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
mod common;

use std::fs;

use common::{TempDir, fixture_root};
use dao_core::cold::{
    ColdDocType, ColdDocument, ColdErrorCode, ColdReview, ColdReviewState, ColdRootStatus,
    ColdScope, ColdSearchRequest, ColdService, ColdServiceOptions, ColdSqliteStore, ColdState,
    ColdStorage, FnLedger, ScanRevisionsOptions,
};
use rusqlite::Connection;
use serde_json::json;

fn doc(overrides: impl FnOnce(&mut ColdDocument)) -> ColdDocument {
    let mut document = ColdDocument {
        doc_key: "mem:r1".to_owned(),
        doc_type: ColdDocType::Memory,
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
        text: "desk color black".to_owned(),
        terms_version: 1,
        generation: 1,
        recorded_at: 10,
        memory_id: Some("m1".to_owned()),
        revision_id: Some("r1".to_owned()),
        root_status: Some(ColdRootStatus::Active),
        kind: None,
        authority: None,
        subject_id: None,
        facet_id: None,
        object_type: None,
        observed_at: None,
        source_refs: None,
        relation_refs: None,
        session_id: None,
        seq: None,
        event_type: None,
        event_time: None,
        content_hash: None,
        memory_refs: None,
    };
    overrides(&mut document);
    document
}

fn review() -> ColdReview {
    ColdReview {
        review_id: "r-a".to_owned(),
        doc_key: "mem:r1".to_owned(),
        score: 0.5,
        state: ColdReviewState::Pending,
        created_at: 1,
        claimed_at: None,
        attempt: 0,
        error: None,
    }
}

fn state() -> ColdState {
    ColdState {
        last_recorded_at: 10,
        last_revision_id: None,
        generation: 1,
        built_at: 1,
        doc_count: 1,
        last_reconcile_at: 2,
    }
}

fn open_memory() -> ColdSqliteStore {
    let mut store = ColdSqliteStore::new(":memory:");
    store.open().expect("open memory store");
    store
}

#[test]
fn cold_sqlite_store_roundtrips_documents_reviews_and_watermark() {
    let mut store = open_memory();
    assert_eq!(store.document_size().unwrap(), 0);
    assert_eq!(store.document_get("mem:r1").unwrap(), None);
    assert_eq!(store.state_get("singleton").unwrap(), None);
    assert!(store.review_entries().unwrap().is_empty());

    store.document_put("mem:r1", &doc(|_| {})).unwrap();
    store
        .document_put(
            "evt:s1:0",
            &doc(|d| {
                d.doc_key = "evt:s1:0".to_owned();
                d.doc_type = ColdDocType::Session;
                d.session_id = Some("s1".to_owned());
                d.seq = Some(0);
            }),
        )
        .unwrap();
    store.review_put("r-a", &review()).unwrap();
    store.state_put("singleton", &state()).unwrap();

    assert_eq!(store.document_size().unwrap(), 2);
    assert_eq!(store.document_get("mem:r1").unwrap(), Some(doc(|_| {})));
    let keys: Vec<String> = store
        .document_entries()
        .unwrap()
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    assert_eq!(keys, vec!["mem:r1", "evt:s1:0"]);
    assert_eq!(store.review_get("r-a").unwrap(), Some(review()));
    assert_eq!(store.review_get("missing").unwrap(), None);
    assert_eq!(store.state_get("singleton").unwrap(), Some(state()));
    store.close().unwrap();
}

#[test]
fn cold_sqlite_store_keeps_logical_keys_and_batch_writes() {
    let mut store = open_memory();
    for key in ["mem:revision/with spaces?", "evt:会话:42", "evt:s-1:0"] {
        store
            .document_put(
                key,
                &doc(|d| {
                    d.doc_key = key.to_owned();
                }),
            )
            .unwrap();
    }
    let mut keys: Vec<String> = store
        .document_entries()
        .unwrap()
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            "evt:s-1:0".to_owned(),
            "evt:会话:42".to_owned(),
            "mem:revision/with spaces?".to_owned()
        ]
    );
    assert_eq!(
        store.document_get("evt:会话:42").unwrap().unwrap().doc_key,
        "evt:会话:42"
    );

    store.document_put("mem:old", &doc(|d| { d.doc_key = "mem:old".to_owned(); d.text = "stale".to_owned(); })).unwrap();
    store.document_put_many(&[]).unwrap();
    store
        .document_put_many(&[
            (
                "mem:old".to_owned(),
                doc(|d| { d.doc_key = "mem:old".to_owned(); d.text = "fresh".to_owned(); }),
            ),
            (
                "mem:new".to_owned(),
                doc(|d| { d.doc_key = "mem:new".to_owned(); d.revision_id = Some("new".to_owned()); }),
            ),
        ])
        .unwrap();
    assert_eq!(store.document_size().unwrap(), 5);
    assert_eq!(
        store.document_get("mem:old").unwrap().unwrap().text,
        "fresh"
    );
}

#[test]
fn cold_sqlite_store_persists_and_uses_wal_but_ignores_user_version() {
    let temp = TempDir::new("cold-wal");
    let path = temp.path.join("nested").join("cold.sqlite");
    let mut first = ColdSqliteStore::new(path.to_string_lossy().to_string());
    first.open().unwrap();
    first.document_put("mem:r1", &doc(|_| {})).unwrap();
    first.review_put("r-a", &review()).unwrap();
    first.state_put("singleton", &state()).unwrap();
    {
        let raw = Connection::open(&path).unwrap();
        let mode: String = raw
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }
    first.close().unwrap();

    let mut second = ColdSqliteStore::new(path.to_string_lossy().to_string());
    second.open().unwrap();
    assert_eq!(second.document_get("mem:r1").unwrap(), Some(doc(|_| {})));
    assert_eq!(second.review_get("r-a").unwrap(), Some(review()));
    assert_eq!(second.state_get("singleton").unwrap(), Some(state()));
    second.close().unwrap();

    // A user_version marker is not part of the cold contract and is ignored.
    let raw = Connection::open(&path).unwrap();
    raw.execute_batch("PRAGMA user_version = 99").unwrap();
    drop(raw);
    let mut third = ColdSqliteStore::new(path.to_string_lossy().to_string());
    third.open().unwrap();
    assert_eq!(third.document_size().unwrap(), 1);
}

#[test]
fn cold_sqlite_store_open_close_are_idempotent_and_closed_faces_fail() {
    let mut store = ColdSqliteStore::new(":memory:");
    store.close().unwrap();
    store.open().unwrap();
    store.open().unwrap();
    assert_eq!(store.document_size().unwrap(), 0);
    store.close().unwrap();
    store.close().unwrap();

    let mut opened = open_memory();
    opened.close().unwrap();
    assert!(opened.document_get("mem:r1").unwrap_err().detail().contains("is not open"));
    assert!(opened.document_entries().unwrap_err().detail().contains("is not open"));
    assert!(opened.document_size().unwrap_err().detail().contains("is not open"));
    assert!(opened.review_get("r-a").unwrap_err().detail().contains("is not open"));
    assert!(opened.state_get("singleton").unwrap_err().detail().contains("is not open"));
    assert!(opened.document_put("mem:r1", &doc(|_| {})).unwrap_err().detail().contains("is not open"));
    assert!(opened.document_put_many(&[("mem:r1".to_owned(), doc(|_| {}))]).unwrap_err().detail().contains("is not open"));
    assert!(opened.review_put("r-a", &review()).unwrap_err().detail().contains("is not open"));
    assert!(opened.state_put("singleton", &state()).unwrap_err().detail().contains("is not open"));
}

#[test]
fn cold_sqlite_store_rejects_non_database_and_releases_handle() {
    let temp = TempDir::new("cold-badfile");
    let path = temp.path.join("bad.sqlite");
    fs::write(&path, "not a database at all").unwrap();
    let mut store = ColdSqliteStore::new(path.to_string_lossy().to_string());
    assert!(store.open().is_err());
    assert!(store.document_size().is_err());
    let mut replacement = open_memory();
    replacement.open().unwrap();
    replacement.close().unwrap();
}

#[test]
fn cold_sqlite_store_reports_corrupt_records_with_coded_errors() {
    let temp = TempDir::new("cold-corrupt");
    let path = temp.path.join("cold.sqlite");
    let mut store = ColdSqliteStore::new(path.to_string_lossy().to_string());
    store.open().unwrap();
    store.document_put("mem:ok", &doc(|d| { d.doc_key = "mem:ok".to_owned(); })).unwrap();
    store.close().unwrap();

    let raw = Connection::open(&path).unwrap();
    for (key, value) in [
        ("mem:json", "not-json"),
        ("mem:shape", r#"{"docKey":"mem:shape"}"#),
        (
            "mem:typed",
            r#"{"docKey":"mem:typed","docType":"memory","tenantId":"t","workspaceId":"w","ownerId":"o","text":"x","termsVersion":1,"generation":1,"recordedAt":1,"seq":"nope"}"#,
        ),
        (
            "mem:status",
            r#"{"docKey":"mem:status","docType":"memory","tenantId":"t","workspaceId":"w","ownerId":"o","text":"x","termsVersion":1,"generation":1,"recordedAt":1,"rootStatus":"archived"}"#,
        ),
    ] {
        raw.execute("INSERT INTO documents (key, value) VALUES (?1, ?2)", [key, value])
            .unwrap();
    }
    for (key, value) in [
        ("r-json", "not-json"),
        ("r-shape", "{}"),
    ] {
        raw.execute("INSERT INTO reviews (key, value) VALUES (?1, ?2)", [key, value])
            .unwrap();
    }
    for (key, value) in [("singleton", "not-json"), ("other", "{}")] {
        raw.execute("INSERT OR REPLACE INTO state (key, value) VALUES (?1, ?2)", [key, value])
            .unwrap();
    }
    drop(raw);

    let mut damaged = ColdSqliteStore::new(path.to_string_lossy().to_string());
    damaged.open().unwrap();
    for key in ["mem:json", "mem:shape", "mem:typed", "mem:status"] {
        let error = damaged.document_get(key).unwrap_err();
        assert_eq!(error.code(), ColdErrorCode::IndexCorrupt, "{key}");
        assert!(error.detail().contains(key), "{key} diagnostic");
    }
    assert_eq!(
        damaged.document_entries().unwrap_err().code(),
        ColdErrorCode::IndexCorrupt
    );
    assert_eq!(
        damaged.review_get("r-json").unwrap_err().code(),
        ColdErrorCode::IndexCorrupt
    );
    assert_eq!(
        damaged.review_get("r-shape").unwrap_err().code(),
        ColdErrorCode::IndexCorrupt
    );
    assert_eq!(
        damaged.review_entries().unwrap_err().code(),
        ColdErrorCode::IndexCorrupt
    );
    assert_eq!(
        damaged.state_get("singleton").unwrap_err().code(),
        ColdErrorCode::IndexCorrupt
    );
    assert_eq!(
        damaged.state_get("other").unwrap_err().code(),
        ColdErrorCode::IndexCorrupt
    );
}

fn empty_ledger() -> Box<dyn dao_core::cold::ColdLedger> {
    Box::new(FnLedger {
        scan: |_: &ColdScope, _: &ScanRevisionsOptions| Ok(Vec::new()),
        erasure: |_: &ColdScope, _: &str| Ok(false),
    })
}

fn fixture_copy(relative: &str, label: &str) -> (TempDir, String) {
    let temp = TempDir::new(label);
    let source = fixture_root().join(relative);
    let file_name = source.file_name().unwrap().to_string_lossy().to_string();
    let target = temp.path.join(&file_name);
    fs::copy(&source, &target).unwrap_or_else(|error| panic!("copy {}: {error}", source.display()));
    let path = target.to_string_lossy().to_string();
    (temp, path)
}

fn fixture_scope() -> ColdScope {
    ColdScope::new("tenant-synth-001", "workspace-synth-001", "owner-synth-001")
}

fn fixture_service(path: String, options: ColdServiceOptions) -> ColdService {
    ColdService::new(
        empty_ledger(),
        Box::new(ColdSqliteStore::new(path)),
        options,
    )
}

#[test]
fn cold_fixtures_natural_and_boundary_open_and_validate() {
    for (relative, expected_docs, expected_reviews, expected_generation) in [
        ("cold/cold-natural.sqlite", 2usize, 2usize, 3i64),
        ("cold/cold-boundary.sqlite", 3usize, 2usize, 0i64),
    ] {
        let (_temp, path) = fixture_copy(relative, "cold-fixture");
        let mut store = ColdSqliteStore::new(path);
        store.open().unwrap();
        let documents = store.document_entries().unwrap();
        assert_eq!(documents.len(), expected_docs, "{relative}");
        assert!(documents.iter().all(|(key, document)| *key == document.doc_key));
        assert_eq!(store.review_entries().unwrap().len(), expected_reviews, "{relative}");
        let state = store.state_get("singleton").unwrap().expect("state");
        assert_eq!(state.generation, expected_generation, "{relative}");
        assert_eq!(state.doc_count, expected_docs as i64, "{relative}");
    }
}

#[test]
fn cold_fixture_natural_serves_search_without_mutating_the_fixture() {
    let (_temp, path) = fixture_copy("cold/cold-natural.sqlite", "cold-natural-search");
    let mut service = fixture_service(path, ColdServiceOptions::default());
    let request = ColdSearchRequest {
        limit: Some(10),
        ..ColdSearchRequest::new(fixture_scope(), "black")
    };
    let result = service.search(&request).expect("search fixture");
    let keys: Vec<&str> = result.hits.iter().map(|hit| hit.doc_key.as_str()).collect();
    assert_eq!(keys.len(), 2);
    assert!(keys.contains(&"mem:rev-desk-color-1"));
    assert!(keys.contains(&"evt:session-synth-alpha:0"));
    assert_eq!(result.generation, 3);
    assert_eq!(result.total, 2);
    let memory = result
        .hits
        .iter()
        .find(|hit| hit.doc_key == "mem:rev-desk-color-1")
        .unwrap();
    assert_eq!(memory.evidence.as_str(), "not-session");
    assert_eq!(memory.memory_id.as_deref(), Some("mem-desk-color"));
    let session = result
        .hits
        .iter()
        .find(|hit| hit.doc_key == "evt:session-synth-alpha:0")
        .unwrap();
    assert_eq!(session.evidence.as_str(), "unavailable");
}

#[test]
fn cold_fixture_corrupted_files_map_to_contract_errors() {
    let scope = fixture_scope();
    for relative in [
        "corrupted/cold/invalid-json-documents.sqlite",
        "corrupted/cold/out-of-range-documents.sqlite",
        "corrupted/cold/truncated-json-document-row.sqlite",
        "corrupted/cold/invalid-json-state.sqlite",
        "corrupted/cold/out-of-range-state.sqlite",
    ] {
        let (_temp, path) = fixture_copy(relative, "cold-corrupt-doc");
        let mut service = fixture_service(path, ColdServiceOptions::default());
        let error = service
            .search(&ColdSearchRequest::new(scope.clone(), "desk"))
            .expect_err(relative);
        assert_eq!(error.code(), ColdErrorCode::IndexCorrupt, "{relative}");
    }

    let (_temp, path) = fixture_copy("corrupted/cold/truncated-file.sqlite", "cold-truncated");
    let mut service = fixture_service(path, ColdServiceOptions::default());
    let error = service
        .search(&ColdSearchRequest::new(scope.clone(), "desk"))
        .expect_err("truncated file must fail");
    assert_eq!(error.code(), ColdErrorCode::IndexStale);

    let (_temp, path) = fixture_copy("corrupted/cold/zero-bytes.sqlite", "cold-zero");
    let mut service = fixture_service(path, ColdServiceOptions::default());
    let result = service
        .search(&ColdSearchRequest::new(scope.clone(), "desk"))
        .expect("zero-byte file is a new database");
    assert!(result.hits.is_empty());
    assert_eq!(result.generation, 0);
    assert_eq!(service.status().doc_count, 0);

    let (_temp, path) = fixture_copy("corrupted/cold/version-error.sqlite", "cold-version");
    let mut service = fixture_service(path, ColdServiceOptions::default());
    let result = service
        .search(&ColdSearchRequest::new(scope.clone(), "black"))
        .expect("cold store ignores user_version");
    assert_eq!(result.hits.len(), 2);

    for relative in [
        "corrupted/cold/invalid-json-reviews.sqlite",
        "corrupted/cold/out-of-range-reviews.sqlite",
    ] {
        let (_temp, path) = fixture_copy(relative, "cold-corrupt-review");
        let mut service = fixture_service(path, ColdServiceOptions::default());
        let result = service
            .search(&ColdSearchRequest::new(scope.clone(), "black"))
            .expect("open does not read reviews");
        assert_eq!(result.hits.len(), 2, "{relative}");
        let error = service
            .enqueue_review(&result.hits[0])
            .expect_err(relative);
        assert_eq!(error.code(), ColdErrorCode::IndexCorrupt, "{relative}");
    }
}

#[test]
fn cold_document_json_roundtrip_matches_fixture_minimal_shape() {
    let raw = json!({
        "docKey": "mem:rev-boundary-minimal",
        "docType": "memory",
        "tenantId": "tenant-synth-001",
        "workspaceId": "workspace-synth-001",
        "ownerId": "owner-synth-001",
        "text": "",
        "termsVersion": 1,
        "generation": 0,
        "recordedAt": 0
    });
    let parsed = ColdDocument::from_json(&raw).unwrap();
    assert_eq!(parsed.to_json(), raw);
}
