// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use common::*;
use dao_core::ledger::{
    AliasKind, AliasRecord, AliasStatus, ErasureTargetType, FacetValue, Ledger, MemoryStatus,
    RelationType,
};
use dao_memory::alias_vector_index::AliasVectorIndex;
use dao_memory::config::MemoryCoreConfig;
use dao_memory::embedding::{
    EmbeddingEnv, EmbeddingHttpRequest, EmbeddingHttpResponse, EmbeddingTransport,
    EmbeddingTransportError, resolve_embedding_config,
};
use dao_memory::forgetting_proposals::ForgettingProposalRequest;
use dao_memory::telemetry::{WakeHitSource, WakeTelemetry};
use dao_memory::vector_index::VectorIndex;
use dao_ui_host::config::UiPanelConfig;
use dao_ui_host::constants::{
    CHANGE_REASON_DELETE, CHANGE_REASON_DELETE_MANY, CHANGE_REASON_REJECT,
    CHANGE_REASON_REJECT_MANY,
};
use dao_ui_host::host::UiHost;
use dao_ui_host::version::UiRpcRequest;
use dao_ui_host::wire::EmbeddingTestResult;
use serde_json::{Value, json};

fn invoke(host: &mut UiHost, method: &str, params: &[Value]) -> Value {
    host.invoke(method, params)
}

fn assert_refusal(value: &Value, code: &str) {
    assert_eq!(
        value,
        &json!({"ok": false, "code": code}),
        "unexpected refusal shape: {value}"
    );
}

fn candidate_record(memory_id: &str, revision_id: &str, subject: &str, facet: &str, text_value: &str, tags: &[&str]) -> dao_core::ledger::RevisionRecord {
    revision(memory_id, revision_id, subject, facet, text(text_value), tags)
}

// ---------------------------------------------------------------------------
// 1. list
// ---------------------------------------------------------------------------

#[test]
fn list_maps_candidates_then_review_with_limit_and_shape() {
    let panel = UiPanelConfig::new(1, 500, 20, 5).unwrap();
    let (mut host, _ledger) = seeded_host(panel);
    let value = invoke(&mut host, "list", &[]);
    assert_eq!(value["ok"], json!(true));
    let rows = value["value"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["status"], json!("candidate"));
    assert_eq!(rows[0]["memoryId"], json!("mem-cand"));
    assert_eq!(rows[0]["revisionId"], json!("rev-cand"));
    assert_eq!(rows[0]["generation"], json!(1));
    assert_eq!(rows[0]["subjectId"], json!("desk"));
    assert_eq!(rows[0]["facetId"], json!("color"));
    assert_eq!(rows[0]["kind"], json!("observation"));
    assert_eq!(rows[0]["authority"], json!("inferred"));
    assert!(rows[0]["preview"].as_str().unwrap().starts_with("blue"));
    assert_eq!(rows[0]["changeReason"], json!("observed"));
    assert_eq!(rows[0]["sourceRefs"], json!(["session:1"]));
    assert_eq!(rows[0]["observedAt"], json!(100));
    assert_eq!(rows[0]["recordedAt"], json!(100));
    assert_eq!(rows[0]["tags"], json!(["candidate-tag"]));
    assert_eq!(rows[1]["status"], json!("review"));
    assert_eq!(rows[1]["memoryId"], json!("mem-review"));
}

#[test]
fn list_refuses_when_scope_unbound() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    let mut host = build(parts);
    assert_refusal(&invoke(&mut host, "list", &[]), "MEMORY_SCOPE_UNBOUND");
}

// ---------------------------------------------------------------------------
// 2. memories
// ---------------------------------------------------------------------------

#[test]
fn memories_pagination_filter_and_has_more_frozen_semantics() {
    let panel = UiPanelConfig::new(20, 2, 20, 5).unwrap();
    let (mut host, ledger) = seeded_host(panel);
    let third = candidate_record("mem-third", "rev-third", "desk", "shape", "round", &["other"]);
    commit_new(&ledger, &third, None);
    let page = invoke(&mut host, "memories", &[json!(null), json!(null), json!(null), json!(null)]);
    assert_eq!(page["ok"], json!(true));
    let value = &page["value"];
    assert_eq!(value["memories"].as_array().unwrap().len(), 2);
    assert_eq!(value["total"], json!(2));
    assert_eq!(value["hasMore"], json!(true));
    let first = &value["memories"][0];
    assert_eq!(first["memoryId"], json!("mem-active"));
    assert_eq!(first["status"], json!("active"));
    assert_eq!(first["value"], json!({"type": "text", "text": "red"}));
    assert_eq!(first["tags"], json!(["home", "color"]));

    // Filtered page: total is post-filter, hasMore is pre-filter (frozen).
    let filtered = invoke(
        &mut host,
        "memories",
        &[json!("red"), json!("home"), json!(null), json!(null)],
    );
    assert_eq!(filtered["value"]["total"], json!(1));
    assert_eq!(filtered["value"]["hasMore"], json!(true));
    assert_eq!(filtered["value"]["memories"][0]["memoryId"], json!("mem-active"));

    // Tag filter (parameter position 1) exact match.
    let tagged = invoke(
        &mut host,
        "memories",
        &[json!(null), json!("color"), json!(null), json!(null)],
    );
    assert_eq!(tagged["value"]["total"], json!(1));

    // Offset 2 returns remaining page (unfiltered size 2 -> hasMore false).
    let second = invoke(
        &mut host,
        "memories",
        &[json!(null), json!(null), json!(null), json!(2)],
    );
    assert_eq!(second["value"]["memories"].as_array().unwrap().len(), 1);
    assert_eq!(second["value"]["total"], json!(1));
    assert_eq!(second["value"]["hasMore"], json!(false));

    // limit=1: page size 1 -> hasMore true.
    let small = invoke(
        &mut host,
        "memories",
        &[json!(null), json!(null), json!(1), json!(0)],
    );
    assert_eq!(small["value"]["memories"].as_array().unwrap().len(), 1);
    assert_eq!(small["value"]["hasMore"], json!(true));

    // limit=0 / non-safe integer fall back to maxMemories (2).
    let zero = invoke(
        &mut host,
        "memories",
        &[json!(null), json!(null), json!(0), json!(0)],
    );
    assert_eq!(zero["value"]["memories"].as_array().unwrap().len(), 2);
    let fractional = invoke(
        &mut host,
        "memories",
        &[json!(null), json!(null), json!(1.5), json!(null)],
    );
    assert_eq!(fractional["value"]["memories"].as_array().unwrap().len(), 2);
}

#[test]
fn memories_refuses_unbound_scope() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    let mut host = build(parts);
    assert_refusal(
        &invoke(&mut host, "memories", &[json!(null), json!(null), json!(null), json!(null)]),
        "MEMORY_SCOPE_UNBOUND",
    );
}

// ---------------------------------------------------------------------------
// 3. tags
// ---------------------------------------------------------------------------

#[test]
fn tags_aggregate_active_and_candidates_sorted() {
    let (mut host, _ledger) = seeded_host(UiPanelConfig::default());
    let value = invoke(&mut host, "tags", &[]);
    assert_eq!(value["ok"], json!(true));
    assert_eq!(
        value["value"],
        json!([
            {"tag": "home", "count": 2},
            {"tag": "candidate-tag", "count": 1},
            {"tag": "color", "count": 1}
        ])
    );
}

// ---------------------------------------------------------------------------
// 4. runtimeInfo
// ---------------------------------------------------------------------------

#[test]
fn runtime_info_reports_identity_and_safe_embedding_route_without_scope() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    let env = EmbeddingEnv::new().with("KEY", "super-secret");
    let raw = json!({
        "enabled": true,
        "provider": "openai",
        "model": "text-embedding-3-small",
        "baseUrl": "https://user:pass@example.com/v1?token=1",
        "apiKeyEnv": "KEY",
        "dimensions": 1536
    });
    let resolved = resolve_embedding_config(&raw, &env, None, "embedding").unwrap();
    parts.embedding = Some(resolved);
    parts.embedding_env = env;
    let mut host = build(parts);
    let value = invoke(&mut host, "runtimeInfo", &[]);
    assert_eq!(
        value,
        json!({
            "ok": true,
            "startedAt": 12_345,
            "embedding": {
                "enabled": true,
                "provider": "openai",
                "model": "text-embedding-3-small",
                "dimensions": 1536,
                "baseUrl": "https://example.com/v1"
            }
        })
    );
    let text = value.to_string();
    assert!(!text.contains("super-secret"));
    assert!(!text.contains("user:pass"));
}

#[test]
fn runtime_info_without_embedding_is_disabled() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    let mut host = build(parts);
    let value = invoke(&mut host, "runtimeInfo", &[]);
    assert_eq!(
        value["embedding"],
        json!({"enabled": false, "provider": "", "model": "", "dimensions": 0, "baseUrl": ""})
    );
}

// ---------------------------------------------------------------------------
// 5. rebuildVectorIndex
// ---------------------------------------------------------------------------

#[test]
fn rebuild_vector_index_clears_and_counts_without_touching_memories() {
    let dir = temp_dir("vectors");
    let vector_index = Rc::new(RefCell::new(VectorIndex::new(
        dir.join("vectors.json"),
        "m",
        Some(2),
    )));
    assert!(vector_index
        .borrow_mut()
        .put(&scope(), "mem-active", "rev-active", &[0.1, 0.2]));
    let alias_index = Rc::new(RefCell::new(AliasVectorIndex::new(
        dir.join("alias.json"),
        "m",
        Some(2),
    )));
    assert!(alias_index
        .borrow_mut()
        .put(&scope(), "color", &[0.3, 0.4]));
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let record = candidate_record("mem-1", "rev-1", "desk", "color", "red", &["home"]);
    commit_new(&ledger, &record, None);
    let mut parts = host_parts(ledger.clone());
    parts.scope = None;
    parts.vector_index = Some(vector_index.clone());
    parts.alias_vector_index = Some(alias_index.clone());
    let mut host = build(parts);
    let value = invoke(&mut host, "rebuildVectorIndex", &[]);
    assert_eq!(
        value,
        json!({"ok": true, "cleared": 1, "clearedAliasVectors": 1})
    );
    assert_eq!(vector_index.borrow().size(), 0);
    assert_eq!(alias_index.borrow().size(), 0);
    assert_eq!(ledger.borrow().list_roots_in_scope(&scope()).unwrap().len(), 1);
}

#[test]
fn rebuild_vector_index_without_handle_returns_local_code() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    let mut host = build(parts);
    assert_refusal(
        &invoke(&mut host, "rebuildVectorIndex", &[]),
        "MEMORY_VECTOR_INDEX_UNAVAILABLE",
    );
}

// ---------------------------------------------------------------------------
// 6. testEmbedding
// ---------------------------------------------------------------------------

struct FakeTransport {
    mode: &'static str,
}

impl EmbeddingTransport for FakeTransport {
    fn send(
        &self,
        request: &EmbeddingHttpRequest,
    ) -> Result<EmbeddingHttpResponse, EmbeddingTransportError> {
        if self.mode == "network_fail" {
            return Err(EmbeddingTransportError::network("offline"));
        }
        if request.url.ends_with("/embeddings") {
            return Ok(EmbeddingHttpResponse {
                status: 200,
                body: br#"{"data":[{"embedding":[0.1,0.2,0.3]}]}"#.to_vec(),
            });
        }
        if request.url.ends_with("/models") {
            if self.mode == "models_fail" {
                return Ok(EmbeddingHttpResponse {
                    status: 500,
                    body: b"{}".to_vec(),
                });
            }
            return Ok(EmbeddingHttpResponse {
                status: 200,
                body: br#"{"data":[{"id":"m"},{"id":"m2"}]}"#.to_vec(),
            });
        }
        Err(EmbeddingTransportError::network("unexpected url"))
    }
}

fn draft_params() -> Value {
    json!({
        "provider": "openai",
        "model": "m",
        "baseUrl": "http://fake.local/v1",
        "apiKeyEnv": "K",
        "dimensions": 3,
        "maxRetries": 0,
        "retryBaseDelayMs": 0
    })
}

#[test]
fn test_embedding_disabled_without_service_or_draft() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    let mut host = build(parts);
    let value = invoke(&mut host, "testEmbedding", &[json!(null)]);
    assert_eq!(value, json!({"ok": false, "code": "EMBEDDING_DISABLED"}));
}

#[test]
fn test_embedding_invalid_draft_reports_config_invalid() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    let mut host = build(parts);
    let value = invoke(
        &mut host,
        "testEmbedding",
        &[json!({"provider": "openai", "apiKey": "inline-secret"})],
    );
    assert_eq!(value["ok"], json!(false));
    assert_eq!(value["code"], json!("EMBEDDING_CONFIG_INVALID"));
    assert!(value["message"].is_string());
    assert!(!value.to_string().contains("inline-secret"));
}

#[test]
fn test_embedding_probes_unsaved_draft_and_lists_models() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    parts.embedding_env = EmbeddingEnv::new().with("K", "secret");
    parts.embedding_transport = Some(Arc::new(FakeTransport { mode: "success" }));
    let mut host = build(parts);
    let value = invoke(&mut host, "testEmbedding", &[draft_params()]);
    assert_eq!(
        value,
        json!({"ok": true, "dimensions": 3, "model": "m", "models": ["m", "m2"]})
    );
}

#[test]
fn test_embedding_keeps_success_when_model_listing_unavailable() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    parts.embedding_env = EmbeddingEnv::new().with("K", "secret");
    parts.embedding_transport = Some(Arc::new(FakeTransport { mode: "models_fail" }));
    let mut host = build(parts);
    let value = invoke(&mut host, "testEmbedding", &[draft_params()]);
    assert_eq!(
        value,
        json!({"ok": true, "dimensions": 3, "model": "m", "models": []})
    );
}

#[test]
fn test_embedding_failure_branch_carries_code_and_message() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    parts.embedding_env = EmbeddingEnv::new().with("K", "secret");
    parts.embedding_transport = Some(Arc::new(FakeTransport { mode: "network_fail" }));
    let mut host = build(parts);
    let value = invoke(&mut host, "testEmbedding", &[draft_params()]);
    assert_eq!(value["ok"], json!(false));
    assert_eq!(value["code"], json!("EMBEDDING_REQUEST_FAILED"));
    assert!(value["message"].is_string());
    assert!(matches!(
        host.test_embedding(Some(&json!(null))),
        EmbeddingTestResult::Failure { .. }
    ));
}

// ---------------------------------------------------------------------------
// 7-10. confirm / reject / confirmMany / rejectMany
// ---------------------------------------------------------------------------

#[test]
fn confirm_candidate_and_errors() {
    let (mut host, ledger) = seeded_host(UiPanelConfig::default());
    let value = invoke(&mut host, "confirm", &[json!("mem-cand")]);
    assert_eq!(value, json!({"ok": true}));
    let (root, _) = ledger.borrow().read_memory(&scope(), "mem-cand").unwrap();
    assert_eq!(root.status, MemoryStatus::Active);
    assert_eq!(root.generation, 2);
    assert_refusal(
        &invoke(&mut host, "confirm", &[json!("mem-cand")]),
        "MEMORY_CONFLICT",
    );
    assert_refusal(
        &invoke(&mut host, "confirm", &[json!("missing")]),
        "MEMORY_NOT_FOUND",
    );
}

#[test]
fn reject_candidate_persists_fixed_reason() {
    let (mut host, ledger) = seeded_host(UiPanelConfig::default());
    let value = invoke(&mut host, "reject", &[json!("mem-cand")]);
    assert_eq!(value, json!({"ok": true}));
    let rule = ledger
        .borrow()
        .get_erasure_rule(ErasureTargetType::Memory, "mem-cand")
        .unwrap()
        .expect("erasure rule");
    assert_eq!(rule.reason.as_bytes(), CHANGE_REASON_REJECT.as_bytes());
    assert_refusal(
        &invoke(&mut host, "reject", &[json!("missing")]),
        "MEMORY_NOT_FOUND",
    );
    assert_refusal(
        &invoke(&mut host, "reject", &[json!(" ")]),
        "MEMORY_INPUT_INVALID",
    );
}

#[test]
fn confirm_many_batch_limit_and_item_failures() {
    let (mut host, _ledger) = seeded_host(UiPanelConfig::default());
    let value = invoke(
        &mut host,
        "confirmMany",
        &[json!(["mem-cand", "missing"])],
    );
    assert_eq!(
        value,
        json!({
            "ok": true,
            "value": [
                {"memoryId": "mem-cand", "ok": true},
                {"memoryId": "missing", "ok": false, "code": "MEMORY_NOT_FOUND"}
            ]
        })
    );
    let ids: Vec<String> = (0..101).map(|index| format!("id-{index}")).collect();
    assert_refusal(
        &invoke(&mut host, "confirmMany", &[json!(ids)]),
        "MEMORY_INPUT_INVALID",
    );
}

#[test]
fn reject_many_batch_limit_fixed_reason_and_item_failures() {
    let (mut host, ledger) = seeded_host(UiPanelConfig::default());
    let value = invoke(
        &mut host,
        "rejectMany",
        &[json!(["mem-cand", "missing"])],
    );
    assert_eq!(
        value["value"],
        json!([
            {"memoryId": "mem-cand", "ok": true},
            {"memoryId": "missing", "ok": false, "code": "MEMORY_NOT_FOUND"}
        ])
    );
    let rule = ledger
        .borrow()
        .get_erasure_rule(ErasureTargetType::Memory, "mem-cand")
        .unwrap()
        .unwrap();
    assert_eq!(rule.reason.as_bytes(), CHANGE_REASON_REJECT_MANY.as_bytes());
    let ids: Vec<String> = (0..101).map(|index| format!("id-{index}")).collect();
    assert_refusal(
        &invoke(&mut host, "rejectMany", &[json!(ids)]),
        "MEMORY_INPUT_INVALID",
    );
}

// ---------------------------------------------------------------------------
// 11-13. aliases / retireAlias / backfillAliases
// ---------------------------------------------------------------------------

fn seed_alias(
    ledger: &Rc<RefCell<Ledger>>,
    text: &str,
    lang: &str,
    kind: AliasKind,
    normalized: &str,
) {
    let record = AliasRecord {
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
        subject_key: "desk".to_owned(),
        facet_key: "color".to_owned(),
        text: text.to_owned(),
        lang: lang.to_owned(),
        kind,
        normalized: normalized.to_owned(),
        source_ref: "session:1".to_owned(),
        change_reason: "observed".to_owned(),
        status: AliasStatus::Active,
        created_at: 10,
        retired_at: None,
    };
    ledger.borrow_mut().put_alias(&record).unwrap();
}

#[test]
fn aliases_maps_rows_and_validates_handles() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    seed_alias(&ledger, "颜色", "zh-CN", AliasKind::Pref, "颜色");
    let mut host = build(host_parts(ledger));
    let value = invoke(&mut host, "aliases", &[json!("desk"), json!("color")]);
    assert_eq!(
        value,
        json!({
            "ok": true,
            "value": [{
                "subjectId": "desk",
                "facetId": "color",
                "text": "颜色",
                "lang": "zh-CN",
                "kind": "preferred",
                "status": "active",
                "changeReason": "observed",
                "createdAt": 10
            }]
        })
    );
    assert_refusal(
        &invoke(&mut host, "aliases", &[json!(" "), json!("color")]),
        "MEMORY_INPUT_INVALID",
    );
    assert_refusal(
        &invoke(&mut host, "aliases", &[json!("desk"), json!(" ")]),
        "MEMORY_INPUT_INVALID",
    );
}

#[test]
fn aliases_refuses_unbound_scope() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    let mut host = build(parts);
    assert_refusal(
        &invoke(&mut host, "aliases", &[json!("desk"), json!("color")]),
        "MEMORY_SCOPE_UNBOUND",
    );
}

#[test]
fn retire_alias_retires_normalized_rows_and_counts() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    seed_alias(&ledger, "Color", "zh-CN", AliasKind::Pref, "color");
    seed_alias(&ledger, " color ", "zh-CN", AliasKind::Alt, "color");
    let mut host = build(host_parts(ledger.clone()));
    let value = invoke(
        &mut host,
        "retireAlias",
        &[json!("desk"), json!("color"), json!("COLOR")],
    );
    assert_eq!(value, json!({"ok": true, "value": 2}));
    assert_eq!(
        invoke(&mut host, "aliases", &[json!("desk"), json!("color")]),
        json!({"ok": true, "value": []})
    );
    let pref = ledger
        .borrow()
        .get_alias(&scope(), "desk", "color", "zh-CN", AliasKind::Pref, "color")
        .unwrap()
        .unwrap();
    assert_eq!(pref.status, AliasStatus::Retired);
    assert_eq!(pref.retired_at, Some(1_000_000));
    let again = invoke(
        &mut host,
        "retireAlias",
        &[json!("desk"), json!("color"), json!("color")],
    );
    assert_eq!(again, json!({"ok": true, "value": 0}));
}

#[test]
fn backfill_aliases_requires_completion_and_respects_facet_limit() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let first = candidate_record("mem-1", "rev-1", "desk", "color", "red", &[]);
    commit_new(&ledger, &first, None);
    let second = candidate_record("mem-2", "rev-2", "desk", "material", "wood", &[]);
    commit_new(&ledger, &second, None);
    let panel = UiPanelConfig::new(20, 500, 1, 5).unwrap();
    let mut parts = host_parts(ledger.clone());
    parts.panel = panel;
    let mut host = build(parts);
    assert_refusal(
        &invoke(&mut host, "backfillAliases", &[json!(["en"]), json!(null)]),
        "MEMORY_RUNTIME_UNAVAILABLE",
    );
    assert_refusal(
        &invoke(&mut host, "backfillAliases", &[json!([]), json!(null)]),
        "MEMORY_INPUT_INVALID",
    );
    let mut parts2 = host_parts(ledger);
    parts2.panel = UiPanelConfig::new(20, 500, 1, 5).unwrap();
    parts2.backfill_completion = Some(Rc::new(|_prompt| {
        Ok(r#"{"subjectLabel":"桌子","facetLabel":"颜色","aliases":["色彩"]}"#.to_owned())
    }));
    let mut host2 = build(parts2);
    let value = invoke(&mut host2, "backfillAliases", &[json!(["en"]), json!(10)]);
    assert_eq!(
        value,
        json!({"ok": true, "examined": 1, "proposed": 3, "skipped": 0, "failed": 0})
    );
    let listed = invoke(&mut host2, "aliases", &[json!("desk"), json!("color")]);
    let rows = listed["value"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().any(|row| row["kind"] == json!("preferred")));
    assert!(rows.iter().any(|row| row["kind"] == json!("alternative")));
}

// ---------------------------------------------------------------------------
// 14. wakeTelemetry
// ---------------------------------------------------------------------------

#[test]
fn wake_telemetry_reports_projection_and_disabled_code() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    let mut host = build(parts);
    assert_refusal(
        &invoke(&mut host, "wakeTelemetry", &[]),
        "MEMORY_TELEMETRY_DISABLED",
    );
    let mut telemetry = WakeTelemetry::new();
    telemetry.record_wake(WakeHitSource::Semantic);
    telemetry.record_semantic_attempt();
    telemetry.record_semantic_fallback();
    telemetry.record_embedding(2);
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    parts.telemetry = Some(telemetry);
    let mut host = build(parts);
    assert_eq!(
        invoke(&mut host, "wakeTelemetry", &[]),
        json!({"ok": true, "value": {"wakes": 1, "fallbackRate": 1, "embeddingCalls": 1}})
    );
}

// ---------------------------------------------------------------------------
// 15. reviewAlert
// ---------------------------------------------------------------------------

#[test]
fn review_alert_counts_truncates_and_thresholds() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    for index in 0..5 {
        let record = revision(
            &format!("mem-r{index}"),
            &format!("rev-r{index}"),
            "lamp",
            "state",
            FacetValue::Boolean { boolean: true },
            &[],
        );
        commit_new(&ledger, &record, Some(MemoryStatus::Review));
    }
    let mut parts = host_parts(ledger.clone());
    parts.panel = UiPanelConfig::new(2, 500, 20, 2).unwrap();
    let mut host = build(parts);
    assert_eq!(
        invoke(&mut host, "reviewAlert", &[]),
        json!({"ok": true, "value": {"count": 2, "threshold": 2, "alert": true}})
    );
    let mut parts = host_parts(ledger);
    parts.panel = UiPanelConfig::new(2, 500, 20, 3).unwrap();
    let mut host = build(parts);
    assert_eq!(
        invoke(&mut host, "reviewAlert", &[]),
        json!({"ok": true, "value": {"count": 2, "threshold": 3, "alert": false}})
    );
}

// ---------------------------------------------------------------------------
// 16-18. forgetting
// ---------------------------------------------------------------------------

fn forgetting_host() -> (UiHost, Rc<RefCell<Ledger>>) {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut long = revision(
        "mem-long",
        "rev-long",
        "desk",
        "note",
        text(&"x".repeat(220)),
        &[],
    );
    long.object_type = Some("observation".to_owned());
    commit_new(&ledger, &long, None);
    let mut identity = revision(
        "mem-identity",
        "rev-identity",
        "user",
        "identity.name",
        text("Alex"),
        &[],
    );
    identity.object_type = Some("identity".to_owned());
    commit_new(&ledger, &identity, None);
    let host = build(host_parts(ledger.clone()));
    (host, ledger)
}

fn collect(host: &mut UiHost) {
    host.collect_forgetting_proposals(&ForgettingProposalRequest {
        compress_after_ms: 500,
        limit: None,
        now: Some(1000),
    })
    .unwrap();
}

#[test]
fn forgetting_proposals_list_and_compress_confirmation() {
    let (mut host, ledger) = forgetting_host();
    collect(&mut host);
    let listed = invoke(&mut host, "forgettingProposals", &[]);
    assert_eq!(listed["ok"], json!(true));
    let rows = listed["value"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    let compress = rows
        .iter()
        .find(|row| row["action"] == json!("compress"))
        .unwrap()
        .clone();
    assert_eq!(compress["memoryId"], json!("mem-long"));
    assert_eq!(compress["kind"], json!("observation"));
    assert_eq!(compress["reason"], json!("low-access"));
    assert_eq!(compress["requiresConsent"], json!(false));
    assert!(compress["proposalId"].is_string());
    assert!(compress["createdAt"].is_number());

    let proposal_id = compress["proposalId"].as_str().unwrap();
    let confirmed = invoke(
        &mut host,
        "confirmForgetting",
        &[json!(proposal_id), json!(null)],
    );
    assert_eq!(confirmed["ok"], json!(true));
    assert_eq!(confirmed["value"]["action"], json!("compress"));
    assert_eq!(confirmed["value"]["memoryId"], json!("mem-long"));
    assert!(confirmed["value"]["revisionId"].is_string());
    assert!(confirmed["value"].get("purged").is_none());
    let (_, revision) = ledger.borrow().read_memory(&scope(), "mem-long").unwrap();
    let FacetValue::Text { text: value } = revision.value else {
        panic!("expected text");
    };
    assert!(value.ends_with('…'));
    assert!(value.encode_utf16().count() <= 160);
}

#[test]
fn forgetting_consent_gate_dismiss_and_errors() {
    let (mut host, _ledger) = forgetting_host();
    collect(&mut host);
    let listed = invoke(&mut host, "forgettingProposals", &[]);
    let consent_row = listed["value"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["action"] == json!("ask-consent"))
        .unwrap()
        .clone();
    let proposal_id = consent_row["proposalId"].as_str().unwrap();
    assert_refusal(
        &invoke(&mut host, "confirmForgetting", &[json!(proposal_id), json!(false)]),
        "MEMORY_CONSENT_REQUIRED",
    );
    assert_refusal(
        &invoke(&mut host, "dismissForgetting", &[json!("missing")]),
        "MEMORY_NOT_FOUND",
    );
    let all_ids: Vec<String> = listed["value"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["proposalId"].as_str().unwrap().to_owned())
        .collect();
    for id in all_ids {
        assert_eq!(
            invoke(&mut host, "dismissForgetting", &[json!(id)]),
            json!({"ok": true})
        );
    }
    assert_eq!(
        invoke(&mut host, "forgettingProposals", &[]),
        json!({"ok": true, "value": []})
    );
    assert_eq!(
        invoke(&mut host, "dismissForgetting", &[json!(proposal_id)]),
        json!({"ok": false, "code": "MEMORY_NOT_FOUND"})
    );
    assert_refusal(
        &invoke(&mut host, "dismissForgetting", &[json!(" ")]),
        "MEMORY_INPUT_INVALID",
    );

    // Consent === true erases the identity memory.
    let (mut host2, ledger2) = forgetting_host();
    collect(&mut host2);
    let listed = invoke(&mut host2, "forgettingProposals", &[]);
    let consent_row = listed["value"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["action"] == json!("ask-consent"))
        .unwrap()
        .clone();
    let proposal_id = consent_row["proposalId"].as_str().unwrap();
    let confirmed = invoke(
        &mut host2,
        "confirmForgetting",
        &[json!(proposal_id), json!(true)],
    );
    assert_eq!(confirmed["ok"], json!(true));
    assert_eq!(confirmed["value"]["action"], json!("ask-consent"));
    assert!(confirmed["value"].get("revisionId").is_none());
    assert!(confirmed["value"]["purged"].as_u64().unwrap() >= 1);
    assert!(ledger2.borrow().read_memory(&scope(), "mem-identity").is_err());
}

// ---------------------------------------------------------------------------
// 19-24. P2
// ---------------------------------------------------------------------------

fn p2_host(enabled: bool) -> UiHost {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    let mut config = MemoryCoreConfig::default();
    config.p2_enabled = enabled;
    config.p2_dream_enabled = enabled;
    config.p2_state_path = String::new();
    parts.memory_config = config;
    build(parts)
}

#[test]
fn p2_status_dreams_feedback_and_maintenance() {
    let mut host = p2_host(true);
    let status = invoke(&mut host, "p2Status", &[]);
    assert_eq!(status["ok"], json!(true));
    assert_eq!(status["value"].as_object().unwrap().len(), 10);
    assert_eq!(status["value"]["contextNodes"], json!(0));

    let proposed = invoke(
        &mut host,
        "proposeP2Dream",
        &[json!({"summary": "merge notes", "sourceRevisions": ["rev-1"]})],
    );
    assert_eq!(proposed["ok"], json!(true));
    assert_eq!(proposed["value"]["summary"], json!("merge notes"));
    assert_eq!(proposed["value"]["sourceRevisions"], json!(["rev-1"]));
    assert_eq!(proposed["value"]["status"], json!("pending_approval"));
    let proposal_id = proposed["value"]["proposalId"].as_str().unwrap().to_owned();

    let listed = invoke(&mut host, "p2DreamProposals", &[]);
    assert_eq!(listed["value"].as_array().unwrap().len(), 1);
    let decided = invoke(
        &mut host,
        "decideP2Dream",
        &[json!(proposal_id), json!("approve")],
    );
    assert_eq!(decided["value"]["status"], json!("approved"));
    assert_refusal(
        &invoke(&mut host, "decideP2Dream", &[json!(proposal_id), json!("maybe")]),
        "MEMORY_INPUT_INVALID",
    );
    assert_refusal(
        &invoke(&mut host, "proposeP2Dream", &[json!({"summary": " ", "sourceRevisions": ["r"]})]),
        "MEMORY_INPUT_INVALID",
    );

    let feedback = invoke(
        &mut host,
        "recordP2Feedback",
        &[json!({"kind": "preference", "subjectId": "desk", "body": "likes red"})],
    );
    assert_eq!(feedback["ok"], json!(true));
    assert_eq!(feedback["value"]["kind"], json!("preference"));
    assert_eq!(feedback["value"]["subjectId"], json!("desk"));
    assert_eq!(feedback["value"]["body"], json!("likes red"));
    assert_refusal(
        &invoke(
            &mut host,
            "recordP2Feedback",
            &[json!({"kind": "other", "subjectId": "desk", "body": "x"})],
        ),
        "MEMORY_INPUT_INVALID",
    );

    let maintenance = invoke(&mut host, "runP2Maintenance", &[]);
    assert_eq!(maintenance["ok"], json!(true));
    assert!(maintenance["value"]["ran"].is_array());
    assert!(maintenance["value"]["skipped"].is_array());
    assert!(maintenance["value"]["failed"].is_array());
}

#[test]
fn p2_disabled_returns_memory_disabled_and_unbound_scope_wins() {
    let mut host = p2_host(false);
    assert_refusal(&invoke(&mut host, "p2Status", &[]), "MEMORY_DISABLED");
    assert_refusal(&invoke(&mut host, "p2DreamProposals", &[]), "MEMORY_DISABLED");
    assert_refusal(
        &invoke(&mut host, "runP2Maintenance", &[]),
        "MEMORY_DISABLED",
    );
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    let mut unbound = build(parts);
    for (method, params) in [
        ("p2Status", json!([])),
        ("p2DreamProposals", json!([])),
        (
            "proposeP2Dream",
            json!([{"summary": "s", "sourceRevisions": ["r"]}]),
        ),
        ("decideP2Dream", json!(["p", "approve"])),
        (
            "recordP2Feedback",
            json!([{"kind": "correction", "subjectId": "s", "body": "b"}]),
        ),
        ("runP2Maintenance", json!([])),
    ] {
        let params: Vec<Value> = params.as_array().unwrap().clone();
        assert_refusal(&unbound.invoke(method, &params), "MEMORY_SCOPE_UNBOUND");
    }
}

// ---------------------------------------------------------------------------
// 25-28. create / update / deleteMemory / deleteMany
// ---------------------------------------------------------------------------

#[test]
fn create_writes_contract_metadata_and_validates_draft() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut host = build(host_parts(ledger.clone()));
    let value = invoke(
        &mut host,
        "create",
        &[json!({
            "subjectId": " desk ",
            "facetId": " color ",
            "kind": "claim",
            "value": {"type": "text", "text": "red"},
            "changeReason": " note ",
            "tags": [" home ", "home", "color"]
        })],
    );
    assert_eq!(value["ok"], json!(true));
    let mutation = &value["value"];
    assert_eq!(mutation["generation"], json!(1));
    let memory_id = mutation["memoryId"].as_str().unwrap().to_owned();
    let revision_id = mutation["revisionId"].as_str().unwrap().to_owned();
    let (root, revision) = ledger.borrow().read_memory(&scope(), &memory_id).unwrap();
    assert_eq!(root.generation, 1);
    assert_eq!(root.status, MemoryStatus::Active);
    assert_eq!(revision.revision_id, revision_id);
    assert_eq!(revision.authority.as_str(), "authoritative");
    assert_eq!(revision.source_refs, vec!["ui:dao-memory-manager".to_owned()]);
    assert_eq!(revision.producer.as_deref(), Some("dao-memory-ui"));
    assert_eq!(revision.producer_version.as_deref(), Some("1"));
    assert_eq!(revision.observed_at, 1_000_000);
    assert_eq!(revision.recorded_at, 1_000_000);
    assert_eq!(revision.change_reason, "note");
    assert_eq!(revision.subject_id, "desk");
    assert_eq!(revision.facet_id, "color");
    assert_eq!(revision.kind.as_str(), "claim");
    assert_eq!(
        revision.tags,
        Some(vec!["home".to_owned(), "color".to_owned()])
    );
    assert_eq!(
        revision.content_hash,
        "260395a72e342b50579ac458994b48c2e6501f9a6661e593c1759836e09b7d29"
    );

    assert_refusal(
        &invoke(
            &mut host,
            "create",
            &[json!({
                "subjectId": "desk", "facetId": "color", "kind": "measure",
                "value": {"type": "text", "text": "x"}, "changeReason": "r", "tags": []
            })],
        ),
        "MEMORY_INPUT_INVALID",
    );
    assert_refusal(
        &invoke(
            &mut host,
            "create",
            &[json!({
                "subjectId": "desk", "facetId": "color", "kind": "observation",
                "value": {"type": "text", "text": "x"}, "changeReason": "r",
                "tags": ["1","2","3","4","5","6","7","8","9"]
            })],
        ),
        "MEMORY_INPUT_INVALID",
    );
}

#[test]
fn update_keeps_head_fields_retains_hash_and_rejects_candidates() {
    let (mut host, ledger) = seeded_host(UiPanelConfig::default());
    let value = invoke(
        &mut host,
        "update",
        &[
            json!("mem-active"),
            json!({
                "subjectId": "desk",
                "facetId": "color",
                "kind": "claim",
                "value": {"type": "text", "text": "red"},
                "changeReason": "edited",
                "tags": ["new"]
            }),
        ],
    );
    assert_eq!(value["ok"], json!(true));
    assert_eq!(value["value"]["memoryId"], json!("mem-active"));
    assert_eq!(value["value"]["generation"], json!(2));
    assert_ne!(value["value"]["revisionId"], json!("rev-active"));
    let (root, revision) = ledger.borrow().read_memory(&scope(), "mem-active").unwrap();
    assert_eq!(root.generation, 2);
    assert_eq!(revision.observed_at, 100);
    assert_eq!(revision.recorded_at, 1_000_000);
    assert_eq!(revision.content_hash, "hash-rev-active");
    assert_eq!(revision.supersedes_revision_id.as_deref(), Some("rev-active"));
    assert_eq!(revision.relation_type, Some(RelationType::Supersede));
    assert_eq!(
        revision.relation_refs,
        Some(vec!["rev-active".to_owned()])
    );
    assert_eq!(revision.authority.as_str(), "authoritative");
    assert_eq!(revision.source_refs, vec!["ui:dao-memory-manager".to_owned()]);
    assert_eq!(revision.tags, Some(vec!["new".to_owned()]));
    assert_eq!(revision.kind.as_str(), "claim");
    assert_eq!(revision.change_reason, "edited");

    assert_refusal(
        &invoke(&mut host, "update", &[json!("mem-cand"), draft_json()]),
        "MEMORY_CONFLICT",
    );
    assert_refusal(
        &invoke(&mut host, "update", &[json!("missing"), draft_json()]),
        "MEMORY_NOT_FOUND",
    );
}

#[test]
fn delete_memory_and_delete_many_with_fixed_reasons_and_limits() {
    let panel = UiPanelConfig::new(20, 3, 20, 5).unwrap();
    let (mut host, ledger) = seeded_host(panel);
    assert_eq!(
        invoke(&mut host, "deleteMemory", &[json!("mem-active")]),
        json!({"ok": true})
    );
    let rule = ledger
        .borrow()
        .get_erasure_rule(ErasureTargetType::Memory, "mem-active")
        .unwrap()
        .unwrap();
    assert_eq!(rule.reason.as_bytes(), CHANGE_REASON_DELETE.as_bytes());
    assert_refusal(
        &invoke(&mut host, "deleteMemory", &[json!("missing")]),
        "MEMORY_NOT_FOUND",
    );

    let batch = invoke(
        &mut host,
        "deleteMany",
        &[json!(["mem-second", "missing", " spaced "])],
    );
    assert_eq!(batch["value"][0], json!({"memoryId": "mem-second", "ok": true}));
    assert_eq!(
        batch["value"][1],
        json!({"memoryId": "missing", "ok": false, "code": "MEMORY_NOT_FOUND"})
    );
    assert_eq!(batch["value"][2]["memoryId"], json!(" spaced "));
    assert_eq!(batch["value"][2]["ok"], json!(false));
    let rule = ledger
        .borrow()
        .get_erasure_rule(ErasureTargetType::Memory, "mem-second")
        .unwrap()
        .unwrap();
    assert_eq!(rule.reason.as_bytes(), CHANGE_REASON_DELETE_MANY.as_bytes());

    assert_refusal(
        &invoke(&mut host, "deleteMany", &[json!(["a", "b", "c", "d"])]),
        "MEMORY_INPUT_INVALID",
    );
    assert_refusal(
        &invoke(&mut host, "deleteMany", &[json!([" "])]),
        "MEMORY_INPUT_INVALID",
    );
    assert_refusal(
        &invoke(&mut host, "deleteMany", &[json!(["x".repeat(257)])]),
        "MEMORY_INPUT_INVALID",
    );
}

// ---------------------------------------------------------------------------
// 29-30. renameTag / deleteTag
// ---------------------------------------------------------------------------

#[test]
fn rename_and_delete_tag_rewrite_active_and_candidate_without_confirming() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let active = candidate_record("mem-a", "rev-a", "desk", "color", "red", &["a", "b"]);
    commit_new(&ledger, &active, None);
    let candidate = candidate_record("mem-c", "rev-c", "desk", "size", "big", &["a"]);
    commit_new(&ledger, &candidate, Some(MemoryStatus::Candidate));
    let mut host = build(host_parts(ledger.clone()));

    let renamed = invoke(&mut host, "renameTag", &[json!("a"), json!("x")]);
    assert_eq!(
        renamed,
        json!({"ok": true, "value": {"updated": 2, "failed": []}})
    );
    let (active_root, active_rev) = ledger.borrow().read_memory(&scope(), "mem-a").unwrap();
    assert_eq!(active_root.status, MemoryStatus::Active);
    assert_eq!(active_root.generation, 2);
    assert_eq!(
        active_rev.tags,
        Some(vec!["x".to_owned(), "b".to_owned()])
    );
    assert_eq!(active_rev.supersedes_revision_id.as_deref(), Some("rev-a"));
    assert_eq!(active_rev.relation_type, Some(RelationType::Supersede));
    assert_eq!(active_rev.relation_refs, Some(vec!["rev-a".to_owned()]));
    assert_eq!(active_rev.change_reason, "标签管理：a");

    let (cand_root, cand_rev) = ledger.borrow().read_memory(&scope(), "mem-c").unwrap();
    assert_eq!(cand_root.status, MemoryStatus::Candidate);
    assert_eq!(cand_root.generation, 2);
    assert_eq!(cand_rev.tags, Some(vec!["x".to_owned()]));
    assert_eq!(cand_rev.supersedes_revision_id.as_deref(), Some("rev-c"));
    assert_eq!(cand_rev.relation_type, Some(RelationType::Supersede));
    assert_eq!(cand_rev.relation_refs, Some(vec!["rev-c".to_owned()]));
    assert_eq!(cand_rev.change_reason, "标签管理：a");

    let noop = invoke(&mut host, "renameTag", &[json!("x"), json!("x")]);
    assert_eq!(
        noop,
        json!({"ok": true, "value": {"updated": 0, "failed": []}})
    );
    let deleted = invoke(&mut host, "deleteTag", &[json!("b")]);
    assert_eq!(
        deleted,
        json!({"ok": true, "value": {"updated": 1, "failed": []}})
    );
    let (_, active_rev) = ledger.borrow().read_memory(&scope(), "mem-a").unwrap();
    assert_eq!(active_rev.tags, Some(vec!["x".to_owned()]));
    assert_eq!(active_rev.change_reason, "标签管理：b");
    assert_eq!(
        invoke(&mut host, "deleteTag", &[json!("missing")]),
        json!({"ok": true, "value": {"updated": 0, "failed": []}})
    );
    assert_refusal(
        &invoke(&mut host, "deleteTag", &[json!(" ")]),
        "MEMORY_INPUT_INVALID",
    );
}

// ---------------------------------------------------------------------------
// Cross-cutting: 30-method scope matrix, explicit trailing params, envelopes
// ---------------------------------------------------------------------------

fn sample_params(method: &str) -> Vec<Value> {
    match method {
        "list" | "tags" | "runtimeInfo" | "rebuildVectorIndex" | "wakeTelemetry"
        | "reviewAlert" | "forgettingProposals" | "p2Status" | "p2DreamProposals"
        | "runP2Maintenance" => vec![],
        "memories" => vec![json!(null), json!(null), json!(null), json!(null)],
        "testEmbedding" => vec![json!(null)],
        "confirm" | "reject" | "dismissForgetting" | "deleteMemory" | "deleteTag" => {
            vec![json!("m")]
        }
        "confirmMany" | "rejectMany" | "deleteMany" => vec![json!(["m"])],
        "aliases" => vec![json!("s"), json!("f")],
        "retireAlias" => vec![json!("s"), json!("f"), json!("t")],
        "backfillAliases" => vec![json!(["en"]), json!(null)],
        "confirmForgetting" => vec![json!("p"), json!(null)],
        "proposeP2Dream" => vec![json!({"summary": "s", "sourceRevisions": ["r"]})],
        "decideP2Dream" => vec![json!("p"), json!("approve")],
        "recordP2Feedback" => {
            vec![json!({"kind": "correction", "subjectId": "s", "body": "b"})]
        }
        "create" => vec![draft_json()],
        "update" => vec![json!("m"), draft_json()],
        "renameTag" => vec![json!("a"), json!("b")],
        other => panic!("missing sample params for {other}"),
    }
}

#[test]
fn all_30_methods_scope_matrix() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut parts = host_parts(ledger);
    parts.scope = None;
    let mut host = build(parts);
    for spec in dao_ui_host::constants::UI_METHODS {
        let params = sample_params(spec.name);
        assert_eq!(params.len(), spec.arity, "sample arity for {}", spec.name);
        let value = host.invoke(spec.name, &params);
        if spec.requires_scope {
            assert_eq!(
                value,
                json!({"ok": false, "code": "MEMORY_SCOPE_UNBOUND"}),
                "method {} should refuse unbound scope",
                spec.name
            );
        } else {
            assert_ne!(
                value["code"],
                json!("MEMORY_SCOPE_UNBOUND"),
                "method {} must not require scope",
                spec.name
            );
        }
    }
    assert_eq!(
        host.invoke("runtimeInfo", &[]),
        json!({
            "ok": true,
            "startedAt": 12_345,
            "embedding": {"enabled": false, "provider": "", "model": "", "dimensions": 0, "baseUrl": ""}
        })
    );
    assert_refusal(
        &host.invoke("rebuildVectorIndex", &[]),
        "MEMORY_VECTOR_INDEX_UNAVAILABLE",
    );
    assert_eq!(
        host.invoke("testEmbedding", &[json!(null)]),
        json!({"ok": false, "code": "EMBEDDING_DISABLED"})
    );
    assert_refusal(
        &host.invoke("wakeTelemetry", &[]),
        "MEMORY_TELEMETRY_DISABLED",
    );
}

#[test]
fn explicit_trailing_parameters_and_envelopes() {
    let (mut host, _ledger) = seeded_host(UiPanelConfig::default());
    assert_refusal(
        &host.invoke("memories", &[json!(null), json!(null)]),
        "MEMORY_INPUT_INVALID",
    );
    assert_eq!(
        host.invoke_remote("memories", &[json!(null), json!(null)]),
        json!({"ok": false, "error": {"code": "MEMORY_INPUT_INVALID"}})
    );
    assert_refusal(
        &host.invoke("confirmForgetting", &[json!("p")]),
        "MEMORY_INPUT_INVALID",
    );
    assert_refusal(
        &host.invoke("backfillAliases", &[json!(["en"])]),
        "MEMORY_INPUT_INVALID",
    );
    assert_refusal(
        &host.invoke("testEmbedding", &[]),
        "MEMORY_INPUT_INVALID",
    );
    // Payload refusal vs outer envelope delivery.
    assert_refusal(
        &host.invoke("confirm", &[json!("missing")]),
        "MEMORY_NOT_FOUND",
    );
    assert_eq!(
        host.invoke_remote("confirm", &[json!("missing")]),
        json!({
            "ok": true,
            "value": {"ok": false, "code": "MEMORY_NOT_FOUND"}
        })
    );
    assert_eq!(
        host.invoke_remote("unknownMethod", &[]),
        json!({"ok": false, "error": {"code": "MEMORY_PANEL_UNAVAILABLE"}})
    );
    // JSON params wrapper.
    assert_refusal(
        &host.invoke_params("list", &json!("bad")),
        "MEMORY_INPUT_INVALID",
    );
    assert_eq!(
        host.invoke_params("list", &json!([]))["ok"],
        json!(true)
    );
}

#[test]
fn parameter_order_and_consent_strict_true() {
    let ledger = Rc::new(RefCell::new(Ledger::open_in_memory().unwrap()));
    let mut long = revision(
        "mem-long",
        "rev-long",
        "desk",
        "note",
        text(&"x".repeat(220)),
        &[],
    );
    long.object_type = Some("observation".to_owned());
    commit_new(&ledger, &long, None);
    let mut identity = revision(
        "mem-identity",
        "rev-identity",
        "user",
        "identity.name",
        text("Alex"),
        &[],
    );
    identity.object_type = Some("identity".to_owned());
    commit_new(&ledger, &identity, None);
    let mut host = build(host_parts(ledger));
    host.collect_forgetting_proposals(&ForgettingProposalRequest {
        compress_after_ms: 500,
        limit: None,
        now: Some(1000),
    })
    .unwrap();
    let listed = invoke(&mut host, "forgettingProposals", &[]);
    let consent_id = listed["value"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["action"] == json!("ask-consent"))
        .unwrap()["proposalId"]
        .as_str()
        .unwrap()
        .to_owned();
    // Only boolean true passes consent; string "true" does not.
    assert_refusal(
        &invoke(
            &mut host,
            "confirmForgetting",
            &[json!(consent_id), json!("true")],
        ),
        "MEMORY_CONSENT_REQUIRED",
    );
    // aliases parameter order: swapped handles find no rows.
    let swapped = invoke(&mut host, "aliases", &[json!("color"), json!("desk")]);
    assert_eq!(swapped, json!({"ok": true, "value": []}));
}


#[test]
fn versioned_rpc_keeps_methods_parameters_and_envelopes() {
    let (mut host, _ledger) = seeded_host(UiPanelConfig::default());
    let plain = host.invoke("list", &[]);
    let request = UiRpcRequest::from_json(&json!({
        "method": "list",
        "params": [],
        "protocolVersion": "1.0",
        "apiVersion": "1.0"
    }))
    .unwrap();
    assert_eq!(host.invoke_rpc(&request), plain);
    let missing_version = json!({"method": "list", "params": []});
    assert_eq!(host.invoke_rpc_json(&missing_version), plain);
    let mismatch = host.invoke_rpc_json(&json!({
        "method": "list",
        "params": [],
        "protocolVersion": "2.0",
        "apiVersion": "1.0"
    }));
    assert_eq!(
        mismatch,
        json!({"ok": false, "code": "MEMORY_INPUT_INVALID"})
    );
    let api_mismatch = host.invoke_rpc_json(&json!({
        "method": "list",
        "params": [],
        "protocolVersion": "1.0",
        "apiVersion": "9.9"
    }));
    assert_eq!(
        api_mismatch,
        json!({"ok": false, "code": "MEMORY_INPUT_INVALID"})
    );
    // 双层信封形状不变：外层仍为 {ok,value}/{ok,error:{code}}。
    assert_eq!(
        host.invoke_remote("list", &[]),
        json!({"ok": true, "value": plain})
    );
    // 30 方法顺序/参数个数不变。
    assert_eq!(dao_ui_host::constants::UI_METHODS.len(), 30);
}
