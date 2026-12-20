// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod common;
mod tool_support;

use std::cell::RefCell;
use std::fs;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use dao_core::cold::{
    ColdDocType, ColdEvidence, ColdHit, ColdRootStatus, ColdSearchResult, ColdService,
};
use dao_core::ledger::{
    AuthorityTier, Confidence, Disagreement, FacetValue, Knower, KnowerType, MeasureSource,
    RecordKind, RevisionRecord, Scope, UsePurpose, ValueType,
};
use dao_memory::*;
use serde_json::json;
use tool_support::*;

fn session() -> ToolSession {
    ToolSession::new(Some("session-1"), Some("turn:1"))
}

fn handlers(store: TestStore) -> MemoryToolHandlers {
    MemoryToolHandlers::new(Box::new(store), handler_config())
}

fn handlers_with(
    store: TestStore,
    configure: impl FnOnce(MemoryToolHandlers) -> MemoryToolHandlers,
) -> MemoryToolHandlers {
    configure(MemoryToolHandlers::new(Box::new(store), handler_config()))
}

#[test]
fn format_value_renders_every_shape() {
    assert_eq!(
        format_value(&FacetValue::Text { text: "black".to_owned() }),
        "black"
    );
    assert_eq!(
        format_value(&FacetValue::Number {
            number: 120.0,
            unit: "cm".to_owned()
        }),
        "120 cm"
    );
    assert_eq!(
        format_value(&FacetValue::Boolean { boolean: false }),
        "false"
    );
    assert_eq!(
        format_value(&FacetValue::Enum {
            value: "friendly".to_owned()
        }),
        "friendly"
    );
    assert_eq!(
        format_value(&FacetValue::Ref {
            reference: "session-1#7".to_owned()
        }),
        "ref:session-1#7"
    );
}

#[test]
fn search_renders_hot_memory_and_explicit_empty_state() {
    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Ok(vec![tool_memory(
        "mem-1",
        RevisionRecord {
            valid_from: Some(10),
            valid_to: Some(20),
            ..sample_revision()
        },
    )]);
    let mut h = handlers(store);
    assert_eq!(
        h.search(&json!({"query": "desk"}), &session()).unwrap(),
        "hot mem-1.color=black [authoritative] valid=10..20"
    );

    let (empty_store, _) = TestStore::new();
    assert_eq!(
        handlers(empty_store)
            .search(&json!({"query": "desk"}), &session())
            .unwrap(),
        "no matching memory"
    );
}

#[test]
fn search_honors_use_declarations_and_clamps_limit() {
    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Ok(vec![
        tool_memory(
            "mem-hidden",
            RevisionRecord {
                revision_id: "rev-hidden".to_owned(),
                forbidden_uses: Some(vec![UsePurpose::Recall]),
                ..sample_revision()
            },
        ),
        tool_memory(
            "mem-fact-only",
            RevisionRecord {
                revision_id: "rev-fact".to_owned(),
                allowed_uses: Some(vec![UsePurpose::Fact]),
                ..sample_revision()
            },
        ),
        tool_memory(
            "mem-shown",
            RevisionRecord {
                revision_id: "rev-shown".to_owned(),
                allowed_uses: Some(vec![UsePurpose::Recall]),
                ..sample_revision()
            },
        ),
    ]);
    let mut h = handlers(store);
    assert_eq!(
        h.search(&json!({"query": "desk"}), &session()).unwrap(),
        "hot mem-shown.color=black [authoritative]"
    );
    let calls = state.borrow().query_hot_calls.clone();
    assert_eq!(calls[0].2, 5);
}

#[test]
fn search_clamps_requested_limit_and_passes_filters() {
    let (store, state) = TestStore::new();
    let mut h = handlers(store);
    let _ = h
        .search(&json!({"query": "desk", "limit": 99}), &session())
        .unwrap();
    let _ = h
        .search(&json!({"query": "desk", "limit": 0}), &session())
        .unwrap();
    let _ = h
        .search(
            &json!({
                "query": "desk", "subjectId": "desk", "facetPrefix": "vehicle.car",
                "observedAfter": 10, "observedBefore": 20, "space": "garage", "limit": 3
            }),
            &session(),
        )
        .unwrap();
    let calls = state.borrow().query_hot_calls.clone();
    assert_eq!(calls[0].2, 5);
    assert_eq!(calls[1].2, 1);
    assert_eq!(calls[2].2, 3);
    assert_eq!(calls[2].1.as_deref(), Some("desk"));
    let filter = calls[2].3.clone().unwrap();
    assert_eq!(filter.facet_prefix.as_deref(), Some("vehicle.car"));
    assert_eq!(filter.observed_after, Some(10));
    assert_eq!(filter.observed_before, Some(20));
    assert_eq!(filter.space.as_deref(), Some("garage"));
}

#[test]
fn search_hides_typed_revisions_by_visibility_projection() {
    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Ok(vec![
        tool_memory(
            "mem-visible",
            RevisionRecord {
                object_type: Some("thing".to_owned()),
                facet_id: "color".to_owned(),
                ..sample_revision()
            },
        ),
        tool_memory(
            "mem-hidden",
            RevisionRecord {
                revision_id: "rev-hidden".to_owned(),
                object_type: Some("thing".to_owned()),
                facet_id: "secret".to_owned(),
                ..sample_revision()
            },
        ),
        tool_memory(
            "mem-legacy",
            RevisionRecord {
                revision_id: "rev-legacy".to_owned(),
                facet_id: "color".to_owned(),
                object_type: None,
                ..sample_revision()
            },
        ),
    ]);
    state.borrow_mut().list_facet_schemas = Ok(vec![
        schema_record("color", "default", ValueType::Text, true),
        schema_record("secret", "probe", ValueType::Text, false),
    ]);
    let mut h = handlers(store);
    let text = h.search(&json!({"query": "desk"}), &session()).unwrap();
    assert!(text.contains("mem-visible"));
    assert!(text.contains("mem-legacy"));
    assert!(!text.contains("mem-hidden"));
}

#[test]
fn search_appends_cold_previews_and_expands_evidence_within_budget() {
    struct ColdStub {
        items: Vec<ColdEventHit>,
    }
    impl ColdSearch for ColdStub {
        fn search_events(
            &mut self,
            _session_id: &str,
            _query: &str,
        ) -> Result<ColdEventPage, String> {
            Ok(ColdEventPage {
                items: self.items.clone(),
            })
        }
    }
    let (store, _) = TestStore::new();
    let cold = ColdStub {
        items: vec![
            ColdEventHit {
                seq: 7,
                snippet: "earlier desk note".to_owned(),
            },
            ColdEventHit {
                seq: 8,
                snippet: "two".to_owned(),
            },
        ],
    };
    let evidence = TestEvidence {
        events: vec![EpisodeEvent {
            session_id: "session-9".to_owned(),
            seq: 7,
            event_type: "user/message".to_owned(),
            time: 123,
            data: Some(json!({"content":[{"type":"text","text":"the earlier desk note"}]})),
        }],
        sessions: Vec::new(),
    };
    let mut config = handler_config();
    config.max_evidence_hits = 1;
    let mut h = MemoryToolHandlers::new(Box::new(store), config)
        .with_cold(Box::new(cold))
        .with_evidence(Box::new(evidence));
    let text = h
        .search(&json!({"query": "desk"}), &ToolSession::new(Some("session-9"), None))
        .unwrap();
    assert!(text.contains("cold session-9#7 user/message @123: the earlier desk note"));
    assert!(text.contains("cold seq 8 preview: two"));
}

#[test]
fn search_reports_cold_disabled_and_failures_without_dropping_hot_lines() {
    struct ColdFail {
        code: &'static str,
    }
    impl ColdSearch for ColdFail {
        fn search_events(
            &mut self,
            _session_id: &str,
            _query: &str,
        ) -> Result<ColdEventPage, String> {
            Err(self.code.to_owned())
        }
    }
    for (code, expected) in [
        (
            "SESSION_QUERY_SEARCH_DISABLED",
            "MEMORY_COLD_SEARCH_DISABLED: cold search is not enabled in this profile",
        ),
        (
            "SESSION_QUERY_INDEX_FAILED",
            "MEMORY_COLD_SEARCH_FAILED: cold search failed (SESSION_QUERY_INDEX_FAILED)",
        ),
    ] {
        let (store, state) = TestStore::new();
        state.borrow_mut().query_hot = Ok(vec![tool_memory("mem-2", sample_revision())]);
        let mut h = handlers_with(store, |h| h.with_cold(Box::new(ColdFail { code })));
        let text = h
            .search(&json!({"query": "desk"}), &ToolSession::new(Some("session-9"), None))
            .unwrap();
        assert!(text.contains("hot mem-2.color=black"));
        assert!(text.contains(expected), "{text}");
    }
}

#[test]
fn search_appends_cold_index_hits_dedupes_and_reports_errors() {
    struct ColdIndexStub {
        result: Result<ColdSearchResult, String>,
        requests: Rc<RefCell<Vec<dao_core::cold::ColdSearchRequest>>>,
    }
    impl ColdIndexSearch for ColdIndexStub {
        fn search(
            &mut self,
            request: &dao_core::cold::ColdSearchRequest,
        ) -> Result<ColdSearchResult, String> {
            self.requests.borrow_mut().push(request.clone());
            self.result.clone()
        }
    }
    let hit = ColdHit {
        doc_key: "mem:r1".to_owned(),
        doc_type: ColdDocType::Memory,
        score: 1.0,
        generation: 7,
        memory_id: Some("m1".to_owned()),
        revision_id: Some("r1".to_owned()),
        root_status: Some(ColdRootStatus::Active),
        kind: Some("observation".to_owned()),
        authority: Some("authoritative".to_owned()),
        subject_id: Some("desk".to_owned()),
        facet_id: Some("color".to_owned()),
        object_type: None,
        observed_at: Some(1),
        session_id: None,
        seq: None,
        event_type: None,
        event_time: None,
        excerpt: "black".to_owned(),
        evidence: ColdEvidence::NotSession,
    };
    let requests = Rc::new(RefCell::new(Vec::new()));
    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Ok(vec![tool_memory("mem-2", sample_revision())]);
    let mut h = handlers_with(store, |h| {
        h.with_cold_index(Box::new(ColdIndexStub {
            result: Ok(ColdSearchResult {
                hits: vec![hit],
                generation: 7,
                total: 1,
                took_ms: 1,
            }),
            requests: requests.clone(),
        }))
    });
    let text = h.search(&json!({"query": "desk"}), &session()).unwrap();
    assert_eq!(
        text.split('\n').collect::<Vec<_>>(),
        vec![
            "hot mem-2.color=black [authoritative]",
            "cold memory m1@r1 observation desk.color [authority=authoritative status=active generation=7]",
        ]
    );
    let requests = requests.borrow();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].query, "desk");
    assert_eq!(requests[0].limit, Some(5));
    assert_eq!(
        requests[0].statuses,
        Some(vec![ColdRootStatus::Active, ColdRootStatus::Superseded])
    );

    // Disabled cold index reports the fixed disabled line and keeps hot lines.
    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Ok(vec![tool_memory("mem-2", sample_revision())]);
    struct FailingIndex;
    impl ColdIndexSearch for FailingIndex {
        fn search(
            &mut self,
            _request: &dao_core::cold::ColdSearchRequest,
        ) -> Result<ColdSearchResult, String> {
            Err("MEMORY_COLD_DISABLED".to_owned())
        }
    }
    let mut disabled = handlers_with(store, |h| h.with_cold_index(Box::new(FailingIndex)));
    let text = disabled
        .search(&json!({"query": "desk"}), &session())
        .unwrap();
    assert!(text.contains("hot mem-2.color=black"));
    assert!(text.contains(COLD_DISABLED_LINE));
}

#[test]
fn search_cold_index_respects_visibility_and_byte_budget() {
    struct FixedIndex {
        hits: Vec<ColdHit>,
    }
    impl ColdIndexSearch for FixedIndex {
        fn search(
            &mut self,
            _request: &dao_core::cold::ColdSearchRequest,
        ) -> Result<ColdSearchResult, String> {
            Ok(ColdSearchResult {
                hits: self.hits.clone(),
                generation: 7,
                total: self.hits.len(),
                took_ms: 1,
            })
        }
    }
    let hit = |memory_id: &str, revision_id: &str| ColdHit {
        doc_key: format!("mem:{revision_id}"),
        doc_type: ColdDocType::Memory,
        score: 1.0,
        generation: 7,
        memory_id: Some(memory_id.to_owned()),
        revision_id: Some(revision_id.to_owned()),
        root_status: Some(ColdRootStatus::Active),
        kind: Some("observation".to_owned()),
        authority: Some("authoritative".to_owned()),
        subject_id: Some("desk".to_owned()),
        facet_id: Some("color".to_owned()),
        object_type: None,
        observed_at: Some(1),
        session_id: None,
        seq: None,
        event_type: None,
        event_time: None,
        excerpt: "x".to_owned(),
        evidence: ColdEvidence::NotSession,
    };
    let (store, _) = TestStore::new();
    let mut config = handler_config();
    config.max_expanded_bytes = 160;
    let mut h = MemoryToolHandlers::new(Box::new(store), config).with_cold_index(Box::new(
        FixedIndex {
            hits: vec![hit("m1", "r1"), hit("m2", "r2")],
        },
    ));
    let text = h.search(&json!({"query": "desk"}), &session()).unwrap();
    assert!(text.contains("cold memory m1@r1"));
    assert!(!text.contains("cold memory m2@r2"));
    assert!(text.len() <= 160);

    // Typed cold memory hidden when its facet schema is not default-visible.
    let (store, state) = TestStore::new();
    state.borrow_mut().list_facet_schemas = Ok(vec![schema_record(
        "color",
        "probe",
        ValueType::Text,
        false,
    )]);
    let mut typed_hit = hit("m3", "r3");
    typed_hit.object_type = Some("thing".to_owned());
    let mut h = MemoryToolHandlers::new(Box::new(store), handler_config())
        .with_cold_index(Box::new(FixedIndex { hits: vec![typed_hit] }));
    assert_eq!(
        h.search(&json!({"query": "desk"}), &session()).unwrap(),
        "no matching memory"
    );
}

#[test]
fn search_semantic_rerank_falls_back_and_prefixes_instruction() {
    struct Embedder {
        calls: Arc<Mutex<Vec<Vec<String>>>>,
        fail: bool,
    }
    impl dao_memory::wake_semantic::SemanticEmbedder for Embedder {
        fn embed_texts(
            &self,
            texts: &[String],
        ) -> Result<Vec<Vec<f64>>, EmbeddingError> {
            self.calls.lock().unwrap().push(texts.to_vec());
            if self.fail {
                return Err(EmbeddingError::new(
                    EmbeddingErrorCode::RequestFailed,
                    "down",
                    None,
                ));
            }
            Ok(texts
                .iter()
                .enumerate()
                .map(|(index, text)| {
                    if index == 0 {
                        vec![1.0, 0.0]
                    } else if text.contains("round") {
                        vec![1.0, 0.0]
                    } else {
                        vec![0.0, 1.0]
                    }
                })
                .collect())
        }
    }
    let items = || {
        vec![
            tool_memory(
                "mem-a",
                RevisionRecord {
                    subject_id: "desk".to_owned(),
                    facet_id: "color".to_owned(),
                    value: FacetValue::Text {
                        text: "red".to_owned(),
                    },
                    ..sample_revision()
                },
            ),
            tool_memory(
                "mem-b",
                RevisionRecord {
                    revision_id: "rev-2".to_owned(),
                    subject_id: "desk".to_owned(),
                    facet_id: "shape".to_owned(),
                    value: FacetValue::Text {
                        text: "round".to_owned(),
                    },
                    ..sample_revision()
                },
            ),
            tool_memory(
                "mem-d",
                RevisionRecord {
                    revision_id: "rev-3".to_owned(),
                    subject_id: "desk".to_owned(),
                    facet_id: "size".to_owned(),
                    value: FacetValue::Text {
                        text: "large".to_owned(),
                    },
                    ..sample_revision()
                },
            ),
        ]
    };
    let calls = Arc::new(Mutex::new(Vec::new()));
    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Ok(items());
    let mut config = handler_config();
    config.query_instruction = Some("Instruct: find memories\nQuery:".to_owned());
    let mut h = MemoryToolHandlers::new(Box::new(store), config).with_semantic(Box::new(Embedder {
        calls: calls.clone(),
        fail: false,
    }));
    let text = h
        .search(&json!({"query": "round desk", "limit": 2}), &session())
        .unwrap();
    assert!(text.find("mem-b").unwrap() < text.find("mem-a").unwrap());
    assert!(!text.contains("mem-d"));
    assert_eq!(
        calls.lock().unwrap()[0][0],
        "Instruct: find memories\nQuery:\nround desk"
    );
    assert!(calls.lock().unwrap()[0][1].contains("desk"));

    let calls = Arc::new(Mutex::new(Vec::new()));
    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Ok(items());
    let mut failing =
        MemoryToolHandlers::new(Box::new(store), handler_config()).with_semantic(Box::new(
            Embedder {
                calls,
                fail: true,
            },
        ));
    let text = failing
        .search(&json!({"query": "round desk", "limit": 3}), &session())
        .unwrap();
    assert!(text.find("mem-a").unwrap() < text.find("mem-b").unwrap());
}

#[test]
fn search_with_real_vector_index_reuses_persisted_vectors_and_emits_vector_lines() {
    struct Embedder {
        calls: Arc<Mutex<Vec<Vec<String>>>>,
    }
    impl dao_memory::wake_semantic::SemanticEmbedder for Embedder {
        fn embed_texts(
            &self,
            texts: &[String],
        ) -> Result<Vec<Vec<f64>>, EmbeddingError> {
            self.calls.lock().unwrap().push(texts.to_vec());
            Ok(texts
                .iter()
                .map(|text| {
                    if text == "round desk" || text.contains("round") {
                        vec![1.0, 0.0]
                    } else {
                        vec![0.0, 1.0]
                    }
                })
                .collect())
        }
    }
    let root = temp_dir("vector-search");
    let mut index = VectorIndex::new(root.join("vectors.json"), "test-model", None);
    let scope = scope();
    index.put(&scope, "mem-b", "rev-2", &[1.0, 0.0]);
    let (store, state) = TestStore::new();
    let extra = RevisionRecord {
        revision_id: "rev-4".to_owned(),
        memory_id: "mem-d".to_owned(),
        facet_id: "size".to_owned(),
        value: FacetValue::Text {
            text: "large".to_owned(),
        },
        ..sample_revision()
    };
    state.borrow_mut().query_hot = Ok(vec![
        tool_memory(
            "mem-a",
            RevisionRecord {
                revision_id: "rev-a".to_owned(),
                subject_id: "desk".to_owned(),
                facet_id: "color".to_owned(),
                ..sample_revision()
            },
        ),
        tool_memory(
            "mem-b",
            RevisionRecord {
                revision_id: "rev-2".to_owned(),
                subject_id: "desk".to_owned(),
                facet_id: "shape".to_owned(),
                value: FacetValue::Text {
                    text: "round".to_owned(),
                },
                ..sample_revision()
            },
        ),
        tool_memory(
            "mem-d",
            RevisionRecord {
                revision_id: "rev-3".to_owned(),
                subject_id: "desk".to_owned(),
                facet_id: "size".to_owned(),
                value: FacetValue::Text {
                    text: "large".to_owned(),
                },
                ..sample_revision()
            },
        ),
    ]);
    index.put(&scope, "mem-d", "rev-4", &[1.0, 0.0]);
    state.borrow_mut().read = Ok(tool_memory("mem-d", extra));
    let calls = Arc::new(Mutex::new(Vec::new()));
    let mut h = MemoryToolHandlers::new(Box::new(store), handler_config())
        .with_semantic(Box::new(Embedder { calls: calls.clone() }))
        .with_vector_index(Box::new(index));
    let text = h
        .search(&json!({"query": "round desk", "limit": 3}), &session())
        .unwrap();
    assert!(text.contains("vector mem-d.size=large"), "{text}");
    assert!(text.find("mem-b").unwrap() < text.find("mem-a").unwrap());
    assert_eq!(calls.lock().unwrap().len(), 2);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn get_renders_handle_reason_and_refs() {
    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory("mem-1", sample_revision()));
    let mut h = handlers(store);
    assert_eq!(
        h.get(&json!({"memoryId": "mem-1"}), &session()).unwrap(),
        "mem-1@rev-1 observation [authoritative] desk.color=black\n  reason=observed refs=session:1"
    );
}

#[test]
fn get_splits_handles_and_resolves_historical_revision_with_head() {
    let revision = RevisionRecord {
        revision_id: "rev-0".to_owned(),
        observed_at: 100,
        value: FacetValue::Text {
            text: "oak".to_owned(),
        },
        ..sample_revision()
    };
    let head = sample_revision();
    // Both reads: first mem-1@rev-0 not found, then mem-1 found.
    let (store, _) = TestStore::new();
    let store_handle = store;
    struct LookupStore {
        inner: TestStore,
        head: RevisionRecord,
        history: Vec<RevisionRecord>,
    }
    impl ToolStore for LookupStore {
        fn read(&self, scope: &Scope, memory_id: &str) -> StoreRead<ToolMemory> {
            if memory_id == "mem-1" {
                Ok(tool_memory("mem-1", self.head.clone()))
            } else {
                self.inner.read(scope, memory_id)
            }
        }
        fn read_history(&self, _scope: &Scope, _memory_id: &str) -> StoreRead<Vec<RevisionRecord>> {
            Ok(self.history.clone())
        }
        fn query_hot(
            &self,
            _scope: &Scope,
            _subject_id: Option<&str>,
            _limit: i64,
            _filter: Option<&ToolHotFilter>,
        ) -> StoreRead<Vec<ToolMemory>> {
            Ok(Vec::new())
        }
        fn read_object(
            &self,
            _scope: &Scope,
            _subject_id: &str,
            _as_of: Option<i64>,
        ) -> StoreRead<Vec<ToolObjectMemory>> {
            Ok(Vec::new())
        }
        fn enqueue(&mut self, _command: &ToolEnqueueCommand) -> StoreRead<String> {
            Ok("op-1".to_owned())
        }
        fn list_facet_schemas(
            &self,
            _scope: &Scope,
            _object_type: &str,
        ) -> StoreRead<Vec<dao_core::ledger::FacetSchemaRecord>> {
            Ok(Vec::new())
        }
    }
    let mut h = MemoryToolHandlers::new(
        Box::new(LookupStore {
            inner: store_handle,
            head,
            history: vec![revision, sample_revision()],
        }),
        handler_config(),
    );
    assert_eq!(
        h.get(&json!({"memoryId": "mem-1@rev-0"}), &session()).unwrap(),
        "mem-1@rev-0 observation [authoritative] desk.color=oak\n  reason=observed refs=session:1\n  head=rev-1"
    );
}

#[test]
fn get_keeps_memory_ids_with_at_and_reports_refusals() {
    assert_eq!(
        parse_memory_handle("mem-1"),
        MemoryHandle {
            memory_id: "mem-1".to_owned(),
            revision_id: None
        }
    );
    assert_eq!(
        parse_memory_handle("mem-1@rev-1"),
        MemoryHandle {
            memory_id: "mem-1".to_owned(),
            revision_id: Some("rev-1".to_owned())
        }
    );
    assert_eq!(
        parse_memory_handle("episode:a@1#7@rev-1"),
        MemoryHandle {
            memory_id: "episode:a@1#7".to_owned(),
            revision_id: Some("rev-1".to_owned())
        }
    );
    assert_eq!(
        parse_memory_handle("@rev-1"),
        MemoryHandle {
            memory_id: "@rev-1".to_owned(),
            revision_id: None
        }
    );

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Err(StoreRefusal::code_only("MEMORY_NOT_FOUND"));
    let mut h = handlers(store);
    assert_eq!(
        h.get(&json!({"memoryId": "mem-9@rev-1"}), &session()).unwrap(),
        "MEMORY_NOT_FOUND: MEMORY_NOT_FOUND"
    );

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Err(StoreRefusal::code_only("MEMORY_STORE_QUARANTINED"));
    let mut h = handlers(store);
    assert_eq!(
        h.get(&json!({"memoryId": "mem-1@rev-1"}), &session()).unwrap(),
        "MEMORY_NOT_FOUND: MEMORY_STORE_QUARANTINED"
    );
}

#[test]
fn get_refuses_recall_forbidden_and_skips_forbidden_history() {
    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory(
        "mem-1",
        RevisionRecord {
            forbidden_uses: Some(vec![UsePurpose::Recall]),
            ..sample_revision()
        },
    ));
    let mut h = handlers(store);
    assert_eq!(
        h.get(&json!({"memoryId": "mem-1"}), &session()).unwrap(),
        "MEMORY_SCOPE_DENIED: recall use is forbidden for this memory"
    );

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory("mem-1", sample_revision()));
    state.borrow_mut().read_history = Ok(vec![
        sample_revision(),
        RevisionRecord {
            revision_id: "rev-hidden".to_owned(),
            forbidden_uses: Some(vec![UsePurpose::Recall]),
            value: FacetValue::Text {
                text: "secret".to_owned(),
            },
            ..sample_revision()
        },
    ]);
    let mut h = handlers(store);
    let text = h
        .get(
            &json!({"memoryId": "mem-1", "includeHistory": true}),
            &session(),
        )
        .unwrap();
    assert!(text.contains("rev rev-1"));
    assert!(!text.contains("rev-hidden"));
    assert!(!text.contains("secret"));
}

#[test]
fn get_renders_detail_window_refs_and_bounds_output() {
    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory(
        "mem-1",
        RevisionRecord {
            confidence: Some(Confidence {
                value: 0.9,
                method: "calibrated".to_owned(),
            }),
            knower: Some(Knower {
                knower_id: "alice".to_owned(),
                knower_type: KnowerType::Person,
                scale_version: Some("v1".to_owned()),
                reference_frame: Some("self".to_owned()),
            }),
            sources: Some(vec![MeasureSource {
                knower_id: "sensor-1".to_owned(),
                knower_type: KnowerType::Sensor,
                value: FacetValue::Number {
                    number: 1.0,
                    unit: "m".to_owned(),
                },
                confidence: None,
                observed_at: 1,
                source_seqs: None,
            }]),
            disagreement: Some(Disagreement {
                present: true,
                spread: None,
            }),
            relation_type: Some(dao_core::ledger::RelationType::Supplement),
            relation_refs: Some(vec!["rev-0".to_owned()]),
            valid_from: Some(10),
            valid_to: Some(20),
            ..sample_revision()
        },
    ));
    let mut h = handlers(store);
    assert_eq!(
        h.get(&json!({"memoryId": "mem-1"}), &session()).unwrap(),
        "mem-1@rev-1 observation [authoritative] desk.color=black valid=10..20 confidence=0.9 (calibrated) knower=alice (person) scale=v1 frame=self sources=1 disagreement=true relation=supplement\n  reason=observed refs=session:1"
    );

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory(
        "mem-1",
        RevisionRecord {
            valid_to: Some(20),
            knower: Some(Knower {
                knower_id: "bob".to_owned(),
                knower_type: KnowerType::Agent,
                scale_version: None,
                reference_frame: None,
            }),
            ..sample_revision()
        },
    ));
    let mut h = handlers(store);
    assert_eq!(
        h.get(&json!({"memoryId": "mem-1"}), &session()).unwrap(),
        "mem-1@rev-1 observation [authoritative] desk.color=black valid=..20 knower=bob (agent)\n  reason=observed refs=session:1"
    );

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory(
        "mem-1",
        RevisionRecord {
            source_refs: vec!["r".repeat(300)],
            ..sample_revision()
        },
    ));
    let mut h = handlers(store);
    let text = h.get(&json!({"memoryId": "mem-1"}), &session()).unwrap();
    assert!(text.contains('…'));
    assert!(text.len() < 320);

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory("mem-1", sample_revision()));
    let mut config = handler_config();
    config.max_expanded_bytes = 24;
    let mut bounded = MemoryToolHandlers::new(Box::new(store), config);
    let text = bounded
        .get(&json!({"memoryId": "mem-1"}), &session())
        .unwrap();
    assert!(text.len() <= 24);
    assert!(text.ends_with('…'));

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory("mem-1", sample_revision()));
    let mut config = handler_config();
    config.max_expanded_bytes = 1;
    let mut tiny = MemoryToolHandlers::new(Box::new(store), config);
    assert_eq!(
        tiny.get(&json!({"memoryId": "mem-1"}), &session()).unwrap(),
        ""
    );
}

#[test]
fn get_appends_history_in_observation_order_and_ignores_refused_history() {
    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory("mem-1", sample_revision()));
    state.borrow_mut().read_history = Ok(vec![
        RevisionRecord {
            revision_id: "rev-0".to_owned(),
            observed_at: 100,
            value: FacetValue::Text {
                text: "oak".to_owned(),
            },
            ..sample_revision()
        },
        sample_revision(),
    ]);
    let mut h = handlers(store);
    let text = h
        .get(
            &json!({"memoryId": "mem-1", "includeHistory": true}),
            &session(),
        )
        .unwrap();
    let lines: Vec<&str> = text.split('\n').collect();
    assert_eq!(
        &lines[2..],
        &[
            "  rev rev-0 @100 [authoritative] oak",
            "  rev rev-1 @900 [authoritative] black"
        ]
    );

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory("mem-1", sample_revision()));
    let mut h = handlers(store);
    assert_eq!(
        h.get(
            &json!({"memoryId": "mem-1", "includeHistory": true}),
            &session()
        )
        .unwrap(),
        "mem-1@rev-1 observation [authoritative] desk.color=black\n  reason=observed refs=session:1"
    );
}

#[test]
fn get_verifies_episode_evidence_and_reports_stale_unavailable_and_snapshot() {
    let event = EpisodeEvent {
        session_id: "session-1".to_owned(),
        seq: 7,
        event_type: "user/message".to_owned(),
        time: 123,
        data: Some(json!({"id": "m1"})),
    };
    let hash = dao_core::cold::episode_content_hash("user/message", event.data.as_ref());
    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory(
        "mem-1",
        RevisionRecord {
            kind: RecordKind::EpisodeRef,
            value: FacetValue::Ref {
                reference: "session-1#7".to_owned(),
            },
            content_hash: hash,
            ..sample_revision()
        },
    ));
    let mut h = MemoryToolHandlers::new(Box::new(store), handler_config()).with_evidence(Box::new(
        TestEvidence {
            events: vec![event.clone()],
            sessions: Vec::new(),
        },
    ));
    let text = h.get(&json!({"memoryId": "mem-1"}), &session()).unwrap();
    assert!(text.contains("evidence=session-1#7 user/message @123"));

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory(
        "mem-1",
        RevisionRecord {
            kind: RecordKind::EpisodeRef,
            value: FacetValue::Ref {
                reference: "session-1#7".to_owned(),
            },
            content_hash: "other".to_owned(),
            ..sample_revision()
        },
    ));
    let mut h = MemoryToolHandlers::new(Box::new(store), handler_config()).with_evidence(Box::new(
        TestEvidence {
            events: vec![event.clone()],
            sessions: Vec::new(),
        },
    ));
    assert_eq!(
        h.get(&json!({"memoryId": "mem-1"}), &session()).unwrap(),
        "MEMORY_STALE_REFERENCE: mem-1@rev-1"
    );

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory(
        "mem-1",
        RevisionRecord {
            kind: RecordKind::EpisodeRef,
            value: FacetValue::Ref {
                reference: "malformed".to_owned(),
            },
            ..sample_revision()
        },
    ));
    let mut h = MemoryToolHandlers::new(Box::new(store), handler_config()).with_evidence(Box::new(
        TestEvidence {
            events: vec![event],
            sessions: Vec::new(),
        },
    ));
    assert_eq!(
        h.get(&json!({"memoryId": "mem-1"}), &session()).unwrap(),
        "MEMORY_STALE_REFERENCE: mem-1@rev-1"
    );

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory(
        "mem-1",
        RevisionRecord {
            kind: RecordKind::EpisodeRef,
            value: FacetValue::Ref {
                reference: "session-1#7".to_owned(),
            },
            evidence_snapshot: Some(dao_core::ledger::EvidenceSnapshot {
                text: "captured desk observation".to_owned(),
                captured_at: 5,
            }),
            ..sample_revision()
        },
    ));
    let mut h = handlers(store);
    let text = h.get(&json!({"memoryId": "mem-1"}), &session()).unwrap();
    assert!(text.contains("evidence=snapshot @5: captured desk observation"));

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory(
        "mem-1",
        RevisionRecord {
            kind: RecordKind::EpisodeRef,
            value: FacetValue::Ref {
                reference: "session-1#7".to_owned(),
            },
            ..sample_revision()
        },
    ));
    let mut h = MemoryToolHandlers::new(Box::new(store), handler_config()).with_evidence(Box::new(
        TestEvidence {
            events: Vec::new(),
            sessions: Vec::new(),
        },
    ));
    assert!(h.get(&json!({"memoryId": "mem-1"}), &session()).unwrap().contains("evidence=unavailable"));
}

#[test]
fn get_expands_lazy_session_pointers_and_reports_evidence_failures() {
    assert_eq!(
        parse_session_pointer("session:s#3"),
        Some(SessionPointer {
            session_id: "s".to_owned(),
            seq: Some(3)
        })
    );
    assert_eq!(
        parse_session_pointer("session:s"),
        Some(SessionPointer {
            session_id: "s".to_owned(),
            seq: None
        })
    );
    assert_eq!(parse_session_pointer("session:"), None);
    assert_eq!(parse_session_pointer("session:s#x"), None);
    assert_eq!(parse_session_pointer("mem-1"), None);

    let evidence = TestEvidence {
        events: vec![EpisodeEvent {
            session_id: "session-other".to_owned(),
            seq: 4,
            event_type: "user/message".to_owned(),
            time: 123,
            data: Some(json!({"content":[{"type":"text","text":"the desk is black"}]})),
        }],
        sessions: vec![(
            "session-other".to_owned(),
            vec![
                EpisodeEvent {
                    session_id: "session-other".to_owned(),
                    seq: 1,
                    event_type: "assistant/message".to_owned(),
                    time: 1,
                    data: Some(json!({"message":"ignored"})),
                },
                EpisodeEvent {
                    session_id: "session-other".to_owned(),
                    seq: 2,
                    event_type: "user/message".to_owned(),
                    time: 2,
                    data: Some(json!({"content":[{"type":"text","text":"remember the desk"}]})),
                },
            ],
        )],
    };
    let (store, state) = TestStore::new();
    state.borrow_mut().read = Err(StoreRefusal::code_only("MEMORY_NOT_FOUND"));
    let mut h = MemoryToolHandlers::new(Box::new(store), handler_config()).with_evidence(Box::new(
        TestEvidence {
            events: evidence.events.clone(),
            sessions: evidence.sessions.clone(),
        },
    ));
    assert_eq!(
        h.get(
            &json!({"memoryId": "session:session-other#4"}),
            &session()
        )
        .unwrap(),
        "session-other#4 user/message @123: the desk is black"
    );
    let digest = h
        .get(&json!({"memoryId": "session:session-other"}), &session())
        .unwrap();
    assert!(digest.contains("session session-other events=2"));
    assert!(digest.contains("remember the desk"));
    assert!(!digest.contains("ignored"));

    let (store, state) = TestStore::new();
    state.borrow_mut().read = Err(StoreRefusal::code_only("MEMORY_NOT_FOUND"));
    let mut h = handlers(store);
    assert_eq!(
        h.get(
            &json!({"memoryId": "session:session-other#4"}),
            &session()
        )
        .unwrap(),
        "MEMORY_EVIDENCE_UNAVAILABLE: session:session-other"
    );
}

#[test]
fn get_enforces_per_stage_expansion_budget_and_callback() {
    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory("mem-1", sample_revision()));
    let seen = Rc::new(RefCell::new(Vec::new()));

    let seen_handle = seen.clone();
    let mut config = handler_config();
    config.max_expansions_per_stage = 2;
    let mut h = MemoryToolHandlers::new(Box::new(store), config)
        .with_on_expansion(move |memory_id| seen_handle.borrow_mut().push(memory_id.to_owned()));
    let first = ToolSession::new(Some("session-1"), Some("turn:1"));
    assert!(h.get(&json!({"memoryId": "mem-1"}), &first).unwrap().contains("mem-1@rev-1"));
    assert!(h.get(&json!({"memoryId": "mem-1"}), &first).unwrap().contains("mem-1@rev-1"));
    let limited = h.get(&json!({"memoryId": "mem-1"}), &first).unwrap();
    assert!(limited.contains("MEMORY_EXPANSION_LIMIT"));
    assert!(limited.contains("fallback"));
    assert_eq!(seen.borrow().len(), 2);
    assert!(
        h.get(
            &json!({"memoryId": "mem-1"}),
            &ToolSession::new(Some("session-1"), Some("turn:2"))
        )
        .unwrap()
        .contains("mem-1@rev-1")
    );

    // Failed reads never spend budget.
    let (store, state) = TestStore::new();
    state.borrow_mut().read = Err(StoreRefusal::code_only("MEMORY_NOT_FOUND"));
    let mut config = handler_config();
    config.max_expansions_per_stage = 1;
    let mut h = MemoryToolHandlers::new(Box::new(store), config);
    for _ in 0..2 {
        assert!(
            h.get(&json!({"memoryId": "missing"}), &first)
                .unwrap()
                .contains("MEMORY_NOT_FOUND")
        );
    }
}

#[test]
fn object_lists_active_facets_conflicts_and_filters_subtree_and_space() {
    let (store, state) = TestStore::new();
    let revision = sample_revision();
    let material = RevisionRecord {
        revision_id: "rev-2".to_owned(),
        memory_id: "mem-2".to_owned(),
        facet_id: "vehicle.car.material".to_owned(),
        value: FacetValue::Enum {
            value: "pine".to_owned(),
        },
        valid_from: Some(5),
        space: Some("kitchen".to_owned()),
        ..sample_revision()
    };
    state.borrow_mut().read_object = Ok(vec![
        ToolObjectMemory {
            root: root_for("mem-1"),
            revision: RevisionRecord {
                facet_id: "vehicle.car.color".to_owned(),
                space: Some("kitchen".to_owned()),
                ..revision.clone()
            },
            conflict: true,
        },
        ToolObjectMemory {
            root: root_for("mem-2"),
            revision: material,
            conflict: false,
        },
    ]);
    let mut h = handlers(store);
    let text = h.object(&json!({"subjectId": "desk"}), &session()).unwrap();
    assert_eq!(
        text,
        "- desk.vehicle.car.color observation=black [authoritative mem-1@rev-1 conflict]\n- desk.vehicle.car.material observation=pine [authoritative mem-2@rev-2 valid=5..]"
    );
    let text = h
        .object(
            &json!({"subjectId": "desk", "facetPrefix": "vehicle.car", "space": "kitchen"}),
            &session(),
        )
        .unwrap();
    assert!(text.contains("vehicle.car.color"));
    assert!(text.contains("vehicle.car.material"));
    let only_car = h
        .object(
            &json!({"subjectId": "desk", "facetPrefix": "vehicle.bike"}),
            &session(),
        )
        .unwrap();
    assert_eq!(only_car, NO_ACTIVE_OBJECT_MEMORY);

    // as-of is passed through.
    let _ = h.object(&json!({"subjectId": "desk", "asOf": 1234}), &session());
    let calls = state.borrow().read_object_calls.clone();
    assert_eq!(calls.last().unwrap().2, Some(1234));
}

#[test]
fn object_reports_refusals_filters_use_and_includes_calibration() {
    let (store, state) = TestStore::new();
    state.borrow_mut().read_object = Err(StoreRefusal::code_only("MEMORY_SCOPE_DENIED"));
    let mut h = handlers(store);
    assert_eq!(
        h.object(&json!({"subjectId": "desk"}), &session()).unwrap(),
        "MEMORY_ERROR: MEMORY_SCOPE_DENIED"
    );

    let (store, state) = TestStore::new();
    let measured = RevisionRecord {
        kind: RecordKind::Measure,
        authority: AuthorityTier::Inferred,
        confidence: Some(Confidence {
            value: 0.8,
            method: "calibrated".to_owned(),
        }),
        sources: Some(vec![MeasureSource {
            knower_id: "sensor-1".to_owned(),
            knower_type: KnowerType::Sensor,
            value: FacetValue::Number {
                number: 1000.0,
                unit: "mm".to_owned(),
            },
            confidence: None,
            observed_at: 1,
            source_seqs: None,
        }]),
        ..sample_revision()
    };
    state.borrow_mut().read_object = Ok(vec![
        ToolObjectMemory {
            root: root_for("mem-score"),
            revision: RevisionRecord {
                kind: RecordKind::Score,
                authority: AuthorityTier::Inferred,
                value: FacetValue::Text {
                    text: "7/10".to_owned(),
                },
                ..sample_revision()
            },
            conflict: false,
        },
        ToolObjectMemory {
            root: root_for("mem-hidden"),
            revision: RevisionRecord {
                revision_id: "rev-2".to_owned(),
                facet_id: "material".to_owned(),
                forbidden_uses: Some(vec![UsePurpose::Fact]),
                ..sample_revision()
            },
            conflict: false,
        },
        ToolObjectMemory {
            root: root_for("mem-1"),
            revision: measured,
            conflict: false,
        },
    ]);
    let mut h = handlers(store);
    assert_eq!(
        h.object(&json!({"subjectId": "desk"}), &session()).unwrap(),
        "- desk.color measure=black [inferred confidence=0.8 sources=1 mem-1@rev-1]"
    );
}

#[test]
fn facets_lists_registered_schemas_and_reports_empty_or_refused() {
    let schema = dao_core::ledger::FacetSchemaRecord {
        object_type: "desk".to_owned(),
        facet_id: "color".to_owned(),
        data_type: ValueType::Text,
        unit: None,
        sensitivity: dao_core::ledger::Sensitivity::Internal,
        visibility_layer: dao_core::ledger::VisibilityLayer::Default,
        default_visible: true,
        version: 1,
    };
    let mut probe = schema.clone();
    probe.facet_id = "mood".to_owned();
    probe.visibility_layer = dao_core::ledger::VisibilityLayer::Probe;
    probe.default_visible = false;
    let (store, state) = TestStore::new();
    state.borrow_mut().list_facet_schemas = Ok(vec![schema, probe]);
    let mut h = handlers(store);
    assert_eq!(
        h.facets(&json!({"objectType": "desk"}), &session()).unwrap(),
        "color [default/text,default]\nmood [probe/text]"
    );

    let (store, _) = TestStore::new();
    assert_eq!(
        handlers(store)
            .facets(&json!({"objectType": "desk"}), &session())
            .unwrap(),
        NO_REGISTERED_FACETS
    );

    let (store, state) = TestStore::new();
    state.borrow_mut().list_facet_schemas = Err(StoreRefusal::code_only("MEMORY_STORE_QUARANTINED"));
    assert_eq!(
        handlers(store)
            .facets(&json!({"objectType": "desk"}), &session())
            .unwrap(),
        "MEMORY_ERROR: MEMORY_STORE_QUARANTINED"
    );
}

#[test]
fn remember_queues_candidate_labels_and_governance_refusals() {
    let base = json!({
        "body": "the desk is black", "subjectId": "desk", "facetId": "color",
        "sourceRef": "session:1", "changeReason": "user said so"
    });
    let (store, state) = TestStore::new();
    let mut h = handlers(store);
    assert_eq!(
        h.remember(&base, &session()).unwrap(),
        "candidate queued: op-1 (candidate only; not active memory)"
    );
    {
        let calls = state.borrow().enqueue_calls.clone();
        assert_eq!(calls.len(), 1);
        let command = &calls[0];
        assert_eq!(command.scope, scope());
        assert_eq!(command.source_ref, "session:1");
        assert_eq!(command.extractor_version, "dao-memory-v1");
        assert_eq!(command.change_reason, "user said so");
        let candidate = command.candidate.as_ref().unwrap();
        assert_eq!(candidate.subject_id, "desk");
        assert_eq!(candidate.facet_id, "color");
        assert_eq!(candidate.body, "the desk is black");
        assert_eq!(candidate.lang, None);
    }
    assert_eq!(
        h.forget(&json!({"operationId": "op-1"}), &session()).unwrap(),
        "candidate withdrawn: op-1 (no active memory was deleted)"
    );

    // Invalid bodies and labels never reach the store.
    let (store, state) = TestStore::new();
    let mut h = handlers(store);
    assert_eq!(
        h.remember(
            &json!({
                "body": "  ", "subjectId": "desk", "facetId": "color",
                "sourceRef": "session:1", "changeReason": "x"
            }),
            &session()
        )
        .unwrap(),
        "MEMORY_INPUT_INVALID: empty memory body"
    );
    for (label_args, expected) in [
        (json!({"subjectLabel": "桌子"}), "MEMORY_INPUT_INVALID: labels require a lang"),
        (
            json!({"lang": "zh CN", "subjectLabel": "桌子"}),
            "MEMORY_INPUT_INVALID: invalid lang",
        ),
        (
            json!({"lang": "zh-CN", "facetLabel": "  "}),
            "MEMORY_INPUT_INVALID: invalid label",
        ),
        (
            json!({"lang": "zh-CN", "facetLabel": "x".repeat(65)}),
            "MEMORY_INPUT_INVALID: invalid label",
        ),
    ] {
        let mut args = base.clone();
        args.as_object_mut().unwrap().extend(label_args.as_object().unwrap().clone());
        assert_eq!(h.remember(&args, &session()).unwrap(), expected);
    }
    assert!(state.borrow().enqueue_calls.is_empty());

    // Labels store trimmed human wording beside ASCII handles; lang alone ignored.
    let (store, state) = TestStore::new();
    let mut h = handlers(store);
    let mut labeled = base.clone();
    labeled
        .as_object_mut()
        .unwrap()
        .extend(json!({"lang": "zh-CN", "subjectLabel": "桌子", "facetLabel": " 颜色 "}).as_object().unwrap().clone());
    assert!(h.remember(&labeled, &session()).unwrap().starts_with("candidate queued:"));
    let mut lang_only = base.clone();
    lang_only
        .as_object_mut()
        .unwrap()
        .extend(json!({"lang": "zh-CN"}).as_object().unwrap().clone());
    assert!(h.remember(&lang_only, &session()).unwrap().starts_with("candidate queued:"));
    let calls = state.borrow().enqueue_calls.clone();
    let candidate = calls[0].candidate.as_ref().unwrap();
    assert_eq!(candidate.subject_label.as_deref(), Some("桌子"));
    assert_eq!(candidate.facet_label.as_deref(), Some("颜色"));
    assert_eq!(candidate.lang.as_deref(), Some("zh-CN"));
    assert_eq!(calls[1].candidate.as_ref().unwrap().lang, None);

    // Governance refusal surfaces violations; refusal without violations uses code.
    let (store, state) = TestStore::new();
    state.borrow_mut().enqueue = Err(StoreRefusal::new(
        "MEMORY_INPUT_INVALID",
        vec!["MISSING_SOURCE".to_owned()],
    ));
    assert_eq!(
        handlers(store).remember(&base, &session()).unwrap(),
        "MEMORY_INPUT_INVALID: MISSING_SOURCE"
    );
    let (store, state) = TestStore::new();
    state.borrow_mut().enqueue = Err(StoreRefusal::code_only("MEMORY_QUEUE_FULL"));
    assert_eq!(
        handlers(store).remember(&base, &session()).unwrap(),
        "MEMORY_INPUT_INVALID: MEMORY_QUEUE_FULL"
    );
}

#[test]
fn forget_never_withdraws_another_session_or_unknown_candidate() {
    let args = json!({
        "body": "the desk is black", "subjectId": "desk", "facetId": "color",
        "sourceRef": "session:1", "changeReason": "user said so"
    });
    let (store, _) = TestStore::new();
    let mut h = handlers(store);
    h.remember(&args, &session()).unwrap();
    assert_eq!(
        h.forget(
            &json!({"operationId": "op-1"}),
            &ToolSession::new(Some("other"), None)
        )
        .unwrap(),
        "MEMORY_NOT_FOUND: no unconfirmed candidate with that id in this session"
    );
    assert_eq!(
        h.forget(
            &json!({"operationId": "missing"}),
            &ToolSession::new(Some("session-1"), None)
        )
        .unwrap(),
        "MEMORY_NOT_FOUND: no unconfirmed candidate with that id in this session"
    );

    // A host call without session id still tracks its own candidates under "".
    let (store, _) = TestStore::new();
    let mut h = handlers(store);
    h.remember(&args, &ToolSession::new(None, None)).unwrap();
    assert_eq!(
        h.forget(&json!({"operationId": "op-1"}), &ToolSession::new(None, None))
            .unwrap(),
        "candidate withdrawn: op-1 (no active memory was deleted)"
    );
}

#[test]
fn remember_carries_space_and_object_type_into_candidate() {
    let (store, state) = TestStore::new();
    let mut h = handlers(store);
    let args = json!({
        "body": "black", "subjectId": "desk", "facetId": "color",
        "objectType": "furniture.desk", "space": "kitchen",
        "sourceRef": "session:1", "changeReason": "user said so"
    });
    h.remember(&args, &session()).unwrap();
    let calls = state.borrow().enqueue_calls.clone();
    let candidate = calls[0].candidate.as_ref().unwrap();
    assert_eq!(candidate.object_type.as_deref(), Some("furniture.desk"));
    assert_eq!(candidate.space.as_deref(), Some("kitchen"));
}

#[test]
fn trace_reports_unavailable_empty_and_renders_trace_and_substrate_records() {
    let (store, _) = TestStore::new();
    let mut h = handlers(store);
    assert_eq!(
        h.trace(&json!({"limit": 1}), &ToolSession::new(None, None))
            .unwrap(),
        "MEMORY_TRACE_UNAVAILABLE: this tool call has no Session"
    );
    let empty_source = TestTraceSource { events: Ok(Vec::new()) };
    let (store, _) = TestStore::new();
    let mut h = handlers_with(store, |h| h.with_trace_source(Box::new(empty_source)));
    assert_eq!(
        h.trace(&json!({"limit": 1}), &session()).unwrap(),
        EMPTY_TRACE_TEXT
    );

    let trace = json!({
        "version": "dao-memory-trace-v1",
        "viewId": "view-1",
        "turn": 1,
        "step": 1,
        "at": 1,
        "origin": "user",
        "event": {"channel": "agent/pre-step", "terms": ["desk", "color"], "objectIds": []},
        "candidates": [],
        "awakened": 1,
        "frame": {
            "depth": 1,
            "categorySkeleton": ["desk"],
            "surfacedCount": 1,
            "omittedCount": 0,
            "omitted": [],
            "coverage": {"terms": 3, "covered": 2, "ratio": 0.666},
            "action": "recall",
            "reason": "memory-covered",
            "openLoops": {"evaluated": false, "count": 0},
            "missingness": {"evaluated": false}
        },
        "hot": {"rendered": true, "bytes": 10, "items": 1},
        "cold": {"attempted": false, "rendered": false, "hits": 0, "bytes": 0},
        "budget": {
            "maxRecallItems": 5, "maxRecallBytes": 1024, "maxRecallPerTurn": 1,
            "recallCount": 1, "coldRecallMaxItems": 3, "coldRecallMaxBytes": 512,
            "coldRecallPerTurn": 1, "coldCount": 0
        },
        "capabilities": {
            "substrate": "plugin-form", "writeGate": "not-implemented",
            "closure": "not-evaluated", "missingness": "not-evaluated"
        }
    });
    let substrate = json!({
        "version": "dao-substrate-frame-v1",
        "frame": {
            "version": "dao-frame-v1",
            "viewId": "view-substrate",
            "turn": 2,
            "step": 1,
            "at": 10,
            "scope": {"tenantId": "agent", "workspaceId": "session-1", "ownerId": "preset"},
            "situation": {"terms": ["desk", "smell"], "categorySkeleton": ["desk"], "depth": 1},
            "activated": [{
                "memoryId": "mem-1", "revisionId": "rev-1", "objectId": "desk",
                "facet": "color", "kind": "observation", "authority": "authoritative",
                "rank": 0.8, "conflict": false, "observedAt": 10,
                "fourDepth": {
                    "confidence": "high", "accessibility": "high", "coverage": "medium",
                    "resolution": "low", "source": "derived"
                }
            }],
            "omitted": [], "omittedCount": 0, "openLoops": [],
            "missingness": {"evaluated": true, "unknownTerms": ["smell"], "reason": "no-handle-coverage"},
            "action": {"kind": "search", "reason": "memory-missing", "coverage": {"terms": 2, "covered": 1, "ratio": 0.5}},
            "budget": {"maxActivated": 8, "maxOmitted": 8, "maxCategoryRoots": 8},
            "capabilities": {
                "substrate": "agent-form", "writeGate": "explicit-statement",
                "closure": "enforced-stop"
            }
        },
        "agentOpenLoops": [{
            "id": "missing:\"smell\"", "question": "Find a memory for \"smell\"",
            "nextAction": "search", "createdAt": 10
        }]
    });
    let source = TestTraceSource {
        events: Ok(vec![
            ToolSessionEvent {
                event_type: TRACE_RECORD.to_owned(),
                data: trace,
            },
            ToolSessionEvent {
                event_type: SUBSTRATE_FRAME_RECORD.to_owned(),
                data: substrate,
            },
        ]),
    };
    let (store, _) = TestStore::new();
    let mut h = handlers_with(store, |h| h.with_trace_source(Box::new(source)));
    let text = h.trace(&json!({"limit": 5}), &session()).unwrap();
    assert!(text.contains("#1 substrate turn=2 step=1 view=view-substrate"), "{text}");
    assert!(text.contains("action=search (memory-missing) coverage=1/2"));
    assert!(text.contains("missingness=no-handle-coverage unknown=[smell]"));
    assert!(text.contains("writeGate=explicit-statement closure=enforced-stop"));
    assert!(text.contains("durable open loops=1"));
    assert!(text.contains("Find a memory for \"smell\" (search)"));
    assert!(text.contains("#2 turn=1 step=1 origin=user channel=agent/pre-step"));
    assert!(text.contains("action=recall (memory-covered) coverage=2/3"));
    assert!(text.contains("pendingCandidates=unknown"));
    assert!(text.contains("budget: hot=1/1 cold=0/1"));
    assert!(text.contains("capabilities: substrate=plugin-form"));

    // limit clamps to newest N and trace renderer handles pre-frame records.
    let source = TestTraceSource {
        events: Ok(vec![
            ToolSessionEvent {
                event_type: TRACE_RECORD.to_owned(),
                data: json!({"version":"dao-memory-trace-v1","turn":9,"step":1,"origin":"user","event":{"channel":"c","terms":[],"objectIds":[]},"candidates":[],"hot":{"rendered":false,"bytes":0,"items":0},"cold":{"attempted":false,"rendered":false,"hits":0,"bytes":0},"budget":{"recallCount":0,"maxRecallPerTurn":1,"coldCount":0,"coldRecallPerTurn":1},"capabilities":{}}),
            },
            ToolSessionEvent {
                event_type: TRACE_RECORD.to_owned(),
                data: json!({"version":"dao-memory-trace-v1","turn":10,"step":1,"origin":"user","event":{"channel":"c","terms":[],"objectIds":[]},"candidates":[],"hot":{"rendered":false,"bytes":0,"items":0},"cold":{"attempted":false,"rendered":false,"hits":0,"bytes":0},"budget":{"recallCount":0,"maxRecallPerTurn":1,"coldCount":0,"coldRecallPerTurn":1},"capabilities":{}}),
            },
        ]),
    };
    let (store, _) = TestStore::new();
    let mut h = handlers_with(store, |h| h.with_trace_source(Box::new(source)));
    let text = h.trace(&json!({"limit": 1}), &session()).unwrap();
    assert!(text.contains("turn=10"));
    assert!(!text.contains("turn=9"));
    assert!(text.contains("frame: unavailable"));

    // Renderer truncation uses the byte bound and explicit marker.
    let long = json!({"version":"dao-memory-trace-v1","turn":1,"step":1,"origin":"user","event":{"channel":"c","terms":["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"],"objectIds":[]},"candidates":[],"hot":{"rendered":false,"bytes":0,"items":0},"cold":{"attempted":false,"rendered":false,"hits":0,"bytes":0},"budget":{"recallCount":0,"maxRecallPerTurn":1,"coldCount":0,"coldRecallPerTurn":1},"capabilities":{}});
    let entries = read_trace_entries(
        &[ToolSessionEvent {
            event_type: TRACE_RECORD.to_owned(),
            data: long,
        }],
        1,
    );
    let rendered = render_trace_entries(&entries, 60);
    assert!(rendered.contains("[dao-memory trace truncated at 60 bytes]"));
}

#[test]
fn trace_source_failure_returns_unavailable() {
    let source = TestTraceSource {
        events: Err("SESSION_QUERY_ACCESS_DENIED".to_owned()),
    };
    let (store, _) = TestStore::new();
    let mut h = handlers_with(store, |h| h.with_trace_source(Box::new(source)));
    assert_eq!(
        h.trace(&json!({"limit": 1}), &session()).unwrap(),
        "MEMORY_TRACE_UNAVAILABLE: SESSION_QUERY_ACCESS_DENIED"
    );
}

#[test]
fn get_default_stage_budget_is_three_successful_expansions() {
    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory("mem-1", sample_revision()));
    let mut h = handlers(store);
    let session = ToolSession::new(Some("session-1"), Some("turn:1"));
    for _ in 0..3 {
        assert!(
            h.get(&json!({"memoryId": "mem-1"}), &session)
                .unwrap()
                .contains("mem-1@rev-1")
        );
    }
    let limited = h.get(&json!({"memoryId": "mem-1"}), &session).unwrap();
    assert!(limited.starts_with("MEMORY_EXPANSION_LIMIT: 3 expansions reached for this stage;"));
    assert!(limited.ends_with("instead of expanding mem-1"));
}

#[test]
fn search_uses_session_summaries_or_cross_session_fallback() {
    struct SummaryCold {
        summaries: Option<Result<Vec<ColdSessionSummary>, String>>,
        across: Option<Result<Vec<ColdAcrossHit>, String>>,
        events: Vec<ColdEventHit>,
    }
    impl ColdSearch for SummaryCold {
        fn search_events(
            &mut self,
            _session_id: &str,
            _query: &str,
        ) -> Result<ColdEventPage, String> {
            Ok(ColdEventPage {
                items: self.events.clone(),
            })
        }
        fn search_session_summaries(
            &mut self,
            _query: &str,
            _limit: i64,
            _current_session_id: &str,
        ) -> Option<Result<Vec<ColdSessionSummary>, String>> {
            self.summaries.clone()
        }
        fn search_across_sessions(
            &mut self,
            _query: &str,
            _limit: i64,
            _current_session_id: &str,
        ) -> Option<Result<Vec<ColdAcrossHit>, String>> {
            self.across.clone()
        }
    }
    let (store, _) = TestStore::new();
    let cold = SummaryCold {
        summaries: Some(Ok(vec![
            ColdSessionSummary {
                session_id: "session-other".to_owned(),
                seq: Some(4),
                title: None,
                snippet: "earlier desk note".to_owned(),
            },
            ColdSessionSummary {
                session_id: "summary-only".to_owned(),
                seq: None,
                title: None,
                snippet: "summary only".to_owned(),
            },
        ])),
        across: None,
        events: Vec::new(),
    };
    let mut h = MemoryToolHandlers::new(Box::new(store), handler_config())
        .with_cold(Box::new(cold));
    let text = h
        .search(&json!({"query": "desk"}), &ToolSession::new(Some("session-9"), None))
        .unwrap();
    assert_eq!(
        text,
        "cold session session-other — earlier desk note [ptr=session:session-other#4]\n\
         cold session summary-only — summary only [ptr=session:summary-only]"
    );

    // Without summary support, cross-session hits dedupe against the current session.
    let (store, _) = TestStore::new();
    let cold = SummaryCold {
        summaries: None,
        across: Some(Ok(vec![
            ColdAcrossHit {
                session_id: "session-other".to_owned(),
                seq: 4,
                snippet: "earlier desk note".to_owned(),
            },
            ColdAcrossHit {
                session_id: "session-9".to_owned(),
                seq: 7,
                snippet: "already from this session".to_owned(),
            },
        ])),
        events: vec![ColdEventHit {
            seq: 7,
            snippet: "already from this session".to_owned(),
        }],
    };
    let mut h = MemoryToolHandlers::new(Box::new(store), handler_config())
        .with_cold(Box::new(cold));
    let text = h
        .search(&json!({"query": "desk"}), &ToolSession::new(Some("session-9"), None))
        .unwrap();
    assert!(text.contains("cold session-9#7 preview: already from this session"));
    assert!(text.contains("cold session-other#4 preview: earlier desk note"));
    assert_eq!(text.matches("session-9#7").count(), 1);
}

#[test]
fn trace_limit_defaults_to_one_and_clamps_to_twenty() {
    let trace_event = |turn: i64| ToolSessionEvent {
        event_type: TRACE_RECORD.to_owned(),
        data: json!({
            "version": "dao-memory-trace-v1",
            "turn": turn,
            "step": 1,
            "origin": "user",
            "event": {"channel": "c", "terms": [], "objectIds": []},
            "candidates": [],
            "hot": {"rendered": false, "bytes": 0, "items": 0},
            "cold": {"attempted": false, "rendered": false, "hits": 0, "bytes": 0},
            "budget": {
                "recallCount": 0, "maxRecallPerTurn": 1,
                "coldCount": 0, "coldRecallPerTurn": 1
            },
            "capabilities": {}
        }),
    };
    let events: Vec<ToolSessionEvent> = (1..=25).map(trace_event).collect();
    let (store, _) = TestStore::new();
    let mut h = MemoryToolHandlers::new(Box::new(store), handler_config())
        .with_trace_source(Box::new(TestTraceSource { events: Ok(events.clone()) }));
    let default_text = h.trace(&json!({}), &session()).unwrap();
    assert!(default_text.contains("turn=25"));
    assert!(!default_text.contains("turn=24"));
    let zero = h.trace(&json!({"limit": 0}), &session()).unwrap();
    assert!(zero.contains("turn=25"));
    assert!(!zero.contains("turn=24"));
    let huge = h.trace(&json!({"limit": 999}), &session()).unwrap();
    assert!(huge.contains("#1 turn=25"));
    assert!(huge.contains("#20 turn=6"));
    assert!(!huge.contains("turn=5"));
}

#[test]
fn real_cold_service_backs_tool_search_cold_index() {
    // Use T-B02 cold fixture through T-I12 ColdService to prove tool linkage.
    let fixture = common::fixture_path("cold/cold-natural.sqlite");
    let root = temp_dir("cold-service");
    let path = root.join("cold.sqlite");
    fs::copy(&fixture, &path).unwrap();
    let ledger = dao_core::ledger::Ledger::open_in_memory().unwrap();
    let cold_service = ColdService::new(
        Box::new(ledger),
        Box::new(dao_core::cold::ColdSqliteStore::new(
            path.to_string_lossy().to_string(),
        )),
        dao_core::cold::ColdServiceOptions::default(),
    );
    let mut config = handler_config();
    config.scope = dao_core::ledger::Scope {
        tenant_id: "tenant-synth-001".to_owned(),
        workspace_id: "workspace-synth-001".to_owned(),
        owner_id: "owner-synth-001".to_owned(),
    };
    let (store, _) = TestStore::new();
    let mut h = MemoryToolHandlers::new(Box::new(store), config)
        .with_cold_index(Box::new(cold_service));
    let text = h.search(&json!({"query": "black"}), &session()).unwrap();
    assert!(text.contains("cold memory mem-desk-color@rev-desk-color-1"), "{text}");
    assert!(text.contains("cold evidence session-synth-alpha#0"), "{text}");
    let _ = fs::remove_dir_all(&root);
}
