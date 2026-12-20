// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::collections::HashSet;

use dao_core::ledger::{AliasKind, FacetValue};
use dao_ui_host::wire::*;
use serde_json::{Value, json};

#[test]
fn wire_type_registry_has_exactly_47_unique_names() {
    assert_eq!(WIRE_TYPE_NAMES.len(), 47);
    let unique: HashSet<&str> = WIRE_TYPE_NAMES.iter().copied().collect();
    assert_eq!(unique.len(), 47);
    let interfaces = [
        "WakeTelemetryView",
        "CandidateView",
        "MemoryView",
        "MemoryDraft",
        "PanelRefusal",
        "RuntimeEmbedding",
        "MemoryPage",
        "MemoryMutation",
        "EmbeddingTestDraft",
        "BatchItemResult",
        "TagCount",
        "TagMutationOutcome",
        "AliasView",
        "ReviewAlert",
        "ForgettingProposalView",
        "ForgettingConfirmationValue",
        "P2StatusView",
        "DreamProposalView",
        "P2DreamDraft",
        "P2FeedbackDraft",
        "ExperienceFeedbackView",
        "P2MaintenanceOutcomeView",
    ];
    assert_eq!(interfaces.len(), 22);
    for name in interfaces {
        assert!(WIRE_TYPE_NAMES.contains(&name), "missing interface {name}");
    }
}

#[test]
fn memory_value_five_branches_bounds_and_content_hash() {
    let text = MemoryValue::from_json(&json!({"type": "text", "text": "red"})).unwrap();
    assert_eq!(text.to_json(), json!({"type": "text", "text": "red"}));
    assert_eq!(text.canonical_json(), r#"{"type":"text","text":"red"}"#);
    assert_eq!(
        text.content_hash(),
        "260395a72e342b50579ac458994b48c2e6501f9a6661e593c1759836e09b7d29"
    );
    let number = MemoryValue::from_json(&json!({"type": "number", "number": 3, "unit": "kg"})).unwrap();
    assert_eq!(
        number.to_json(),
        json!({"type": "number", "number": 3, "unit": "kg"})
    );
    assert_eq!(
        number.content_hash(),
        "4e493bcc2d6ea74a8230e330be4efef685493167817575d2ff845046cb42e3b1"
    );
    let boolean = MemoryValue::from_json(&json!({"type": "boolean", "boolean": true})).unwrap();
    assert_eq!(boolean.to_json(), json!({"type": "boolean", "boolean": true}));
    let enum_value = MemoryValue::from_json(&json!({"type": "enum", "value": "wood"})).unwrap();
    assert_eq!(enum_value.to_json(), json!({"type": "enum", "value": "wood"}));
    let reference = MemoryValue::from_json(&json!({"type": "ref", "ref": "session:1"})).unwrap();
    assert_eq!(reference.to_json(), json!({"type": "ref", "ref": "session:1"}));
    assert_eq!(
        MemoryValue::from_facet_value(&FacetValue::Text { text: "x".to_owned() }).to_json(),
        json!({"type": "text", "text": "x"})
    );

    assert!(MemoryValue::from_json(&json!({"type": "text", "text": ""})).is_err());
    assert!(MemoryValue::from_json(&json!({"type": "text", "text": "x".repeat(4097)})).is_err());
    assert!(MemoryValue::from_json(&json!({"type": "number", "number": 1, "unit": ""})).is_err());
    assert!(MemoryValue::from_json(&json!({"type": "number", "number": 1, "unit": "u".repeat(65)})).is_err());
    assert!(MemoryValue::from_json(&json!({"type": "enum", "value": "e".repeat(129)})).is_err());
    assert!(MemoryValue::from_json(&json!({"type": "ref", "ref": "r".repeat(513)})).is_err());
    assert!(MemoryValue::from_json(&json!({"type": "other"})).is_err());
}

#[test]
fn memory_draft_and_embedding_and_p2_drafts_parse() {
    let draft = MemoryDraft::from_json(&json!({
        "subjectId": " desk ",
        "facetId": " color ",
        "kind": "claim",
        "value": {"type": "enum", "value": "red"},
        "changeReason": " note ",
        "tags": [" a ", "a", "", "b"]
    }))
    .unwrap();
    assert_eq!(draft.subject_id, "desk");
    assert_eq!(draft.facet_id, "color");
    assert_eq!(draft.kind, "claim");
    assert_eq!(draft.change_reason, "note");
    assert_eq!(draft.tags, vec!["a".to_owned(), "b".to_owned()]);
    assert_eq!(draft.to_json()["tags"], json!(["a", "b"]));
    assert!(MemoryDraft::from_json(&json!({
        "subjectId": "desk", "facetId": "color", "kind": "measure",
        "value": {"type": "text", "text": "x"}, "changeReason": "r", "tags": []
    }))
    .is_err());
    assert!(MemoryDraft::from_json(&json!({
        "subjectId": "desk", "facetId": "color", "kind": "observation",
        "value": {"type": "text", "text": "x"}, "changeReason": "r",
        "tags": ["1","2","3","4","5","6","7","8","9"]
    }))
    .is_err());
    assert!(MemoryDraft::from_json(&json!({
        "subjectId": "desk", "facetId": "color", "kind": "observation",
        "value": {"type": "text", "text": "x"}, "changeReason": "r",
        "tags": ["x".repeat(33)]
    }))
    .is_err());

    let embedding = EmbeddingTestDraft::from_json(&json!({
        "provider": "openai",
        "model": "m",
        "baseUrl": "http://localhost:1/v1",
        "apiKey": "env:KEY",
        "apiKeyEnv": "KEY",
        "dimensions": 1536,
        "batchSize": 64,
        "timeoutMs": 30000,
        "maxRetries": 2,
        "retryBaseDelayMs": 250,
        "cacheMaxEntries": 1000,
        "cacheTtlMs": 300000,
        "normalize": true,
        "truncate": "right",
        "azureDeployment": "dep",
        "azureApiVersion": "v1"
    }))
    .unwrap();
    assert_eq!(embedding.dimensions, Some(1536));
    assert_eq!(embedding.truncate.as_deref(), Some("right"));
    let raw = embedding.to_embedding_raw();
    assert_eq!(raw["enabled"], json!(true));
    assert_eq!(raw["dimensions"], json!(1536));
    assert!(EmbeddingTestDraft::from_json(&json!({"unknown": 1})).is_err());

    let dream = P2DreamDraft::from_json(&json!({
        "summary": "dream", "sourceRevisions": ["rev-1"]
    }))
    .unwrap();
    assert_eq!(dream.to_json(), json!({"summary": "dream", "sourceRevisions": ["rev-1"]}));
    assert!(P2DreamDraft::from_json(&json!({"summary": "dream"})).is_err());

    let feedback = P2FeedbackDraft::from_json(&json!({
        "kind": "warning", "subjectId": "desk", "body": "careful"
    }))
    .unwrap();
    assert_eq!(feedback.kind, ExperienceFeedbackKindView::Warning);
    assert_eq!(feedback.to_json()["kind"], json!("warning"));
    assert!(P2FeedbackDraft::from_json(&json!({
        "kind": "unknown", "subjectId": "desk", "body": "b"
    }))
    .is_err());

    for (raw, kind) in [
        ("correction", ExperienceFeedbackKindView::Correction),
        ("reinforcement", ExperienceFeedbackKindView::Reinforcement),
        ("preference", ExperienceFeedbackKindView::Preference),
        ("warning", ExperienceFeedbackKindView::Warning),
        ("procedure", ExperienceFeedbackKindView::Procedure),
    ] {
        assert_eq!(ExperienceFeedbackKindView::parse(raw), Some(kind));
        assert_eq!(kind.to_json(), json!(raw));
    }

    let refusal = PanelRefusal::from_json(&json!({"ok": false, "code": "X"})).unwrap();
    assert_eq!(refusal.code, "X");
    assert!(PanelRefusal::from_json(&json!({"ok": true, "code": "X"})).is_err());
}

#[test]
fn all_view_and_result_types_serialize_contract_shapes() {
    let candidate = CandidateView {
        status: "candidate".to_owned(),
        memory_id: "m1".to_owned(),
        revision_id: "r1".to_owned(),
        generation: 1,
        subject_id: "s".to_owned(),
        facet_id: "f".to_owned(),
        kind: "observation".to_owned(),
        authority: "authoritative".to_owned(),
        preview: "red…".to_owned(),
        change_reason: "reason".to_owned(),
        source_refs: vec!["ui:dao-memory-manager".to_owned()],
        observed_at: 1,
        recorded_at: 2,
        tags: vec!["a".to_owned()],
    };
    assert_eq!(
        CandidateView::to_json(&candidate),
        json!({
            "status": "candidate", "memoryId": "m1", "revisionId": "r1", "generation": 1,
            "subjectId": "s", "facetId": "f", "kind": "observation", "authority": "authoritative",
            "preview": "red…", "changeReason": "reason", "sourceRefs": ["ui:dao-memory-manager"],
            "observedAt": 1, "recordedAt": 2, "tags": ["a"]
        })
    );
    let memory = MemoryView {
        memory_id: "m1".to_owned(),
        revision_id: "r1".to_owned(),
        generation: 1,
        status: "active".to_owned(),
        subject_id: "s".to_owned(),
        facet_id: "f".to_owned(),
        kind: "observation".to_owned(),
        authority: "authoritative".to_owned(),
        value: MemoryValue::Text { text: "red".to_owned() },
        preview: "red…".to_owned(),
        change_reason: "reason".to_owned(),
        observed_at: 1,
        recorded_at: 2,
        tags: vec![],
    };
    assert_eq!(memory.to_json()["value"], json!({"type": "text", "text": "red"}));
    assert_eq!(memory.to_json()["tags"], json!([]));
    assert_eq!(
        WakeTelemetryView { wakes: 2, fallback_rate: 0.5, embedding_calls: 1 }.to_json(),
        json!({"wakes": 2, "fallbackRate": 0.5, "embeddingCalls": 1})
    );
    assert_eq!(
        RuntimeEmbedding {
            enabled: true,
            provider: "openai".to_owned(),
            model: "m".to_owned(),
            dimensions: 3,
            base_url: "https://example.com/v1".to_owned(),
        }
        .to_json(),
        json!({"enabled": true, "provider": "openai", "model": "m", "dimensions": 3, "baseUrl": "https://example.com/v1"})
    );
    assert_eq!(
        MemoryPage { memories: vec![memory.clone()], total: 1, has_more: Some(true) }.to_json(),
        json!({"memories": [memory.to_json()], "total": 1, "hasMore": true})
    );
    assert_eq!(
        MemoryPage { memories: vec![], total: 0, has_more: None }.to_json(),
        json!({"memories": [], "total": 0})
    );
    assert_eq!(
        MemoryMutation { memory_id: "m".to_owned(), revision_id: "r".to_owned(), generation: 1 }.to_json(),
        json!({"memoryId": "m", "revisionId": "r", "generation": 1})
    );
    assert_eq!(
        BatchItemResult::success("m").to_json(),
        json!({"memoryId": "m", "ok": true})
    );
    assert_eq!(
        BatchItemResult::failure("m", "MEMORY_NOT_FOUND").to_json(),
        json!({"memoryId": "m", "ok": false, "code": "MEMORY_NOT_FOUND"})
    );
    assert_eq!(
        TagCount { tag: "a".to_owned(), count: 2 }.to_json(),
        json!({"tag": "a", "count": 2})
    );
    assert_eq!(
        TagMutationOutcome {
            updated: 1,
            failed: vec![BatchItemResult::failure("m", "MEMORY_NOT_FOUND")],
        }
        .to_json(),
        json!({"updated": 1, "failed": [{"memoryId": "m", "ok": false, "code": "MEMORY_NOT_FOUND"}]})
    );
    let alias = AliasView {
        subject_id: "s".to_owned(),
        facet_id: "f".to_owned(),
        text: "颜色".to_owned(),
        lang: "zh-CN".to_owned(),
        kind: AliasView::kind_of(AliasKind::Pref).to_owned(),
        status: "active".to_owned(),
        change_reason: "reason".to_owned(),
        created_at: 3,
    };
    assert_eq!(
        alias.to_json(),
        json!({
            "subjectId": "s", "facetId": "f", "text": "颜色", "lang": "zh-CN",
            "kind": "preferred", "status": "active", "changeReason": "reason", "createdAt": 3
        })
    );
    assert_eq!(
        ReviewAlert { count: 2, threshold: 5, alert: false }.to_json(),
        json!({"count": 2, "threshold": 5, "alert": false})
    );
    let proposal = ForgettingProposalView {
        proposal_id: "p".to_owned(),
        memory_id: "m".to_owned(),
        revision_id: "r".to_owned(),
        subject_id: "s".to_owned(),
        facet_id: "f".to_owned(),
        kind: "observation".to_owned(),
        action: "compress".to_owned(),
        reason: "low-access".to_owned(),
        requires_consent: false,
        created_at: 4,
    };
    assert_eq!(
        proposal.to_json(),
        json!({
            "proposalId": "p", "memoryId": "m", "revisionId": "r", "subjectId": "s",
            "facetId": "f", "kind": "observation", "action": "compress",
            "reason": "low-access", "requiresConsent": false, "createdAt": 4
        })
    );
    assert_eq!(
        ForgettingConfirmationValue {
            proposal_id: "p".to_owned(),
            action: "compress".to_owned(),
            memory_id: "m".to_owned(),
            revision_id: Some("r".to_owned()),
            purged: None,
        }
        .to_json(),
        json!({"proposalId": "p", "action": "compress", "memoryId": "m", "revisionId": "r"})
    );
    assert_eq!(
        ForgettingConfirmationValue {
            proposal_id: "p".to_owned(),
            action: "ask-consent".to_owned(),
            memory_id: "m".to_owned(),
            revision_id: None,
            purged: Some(2),
        }
        .to_json(),
        json!({"proposalId": "p", "action": "ask-consent", "memoryId": "m", "purged": 2})
    );
    let status = P2StatusView {
        context_nodes: 1,
        semantic_nodes: 2,
        measures: 3,
        score_history: 4,
        score_distributions: 5,
        cognition_profiles: 6,
        decision_steps: 7,
        feedback: 8,
        pending_dreams: 9,
        approved_dreams: 10,
    };
    assert_eq!(
        status.to_json(),
        json!({
            "contextNodes": 1, "semanticNodes": 2, "measures": 3, "scoreHistory": 4,
            "scoreDistributions": 5, "cognitionProfiles": 6, "decisionSteps": 7,
            "feedback": 8, "pendingDreams": 9, "approvedDreams": 10
        })
    );
    let dream = DreamProposalView {
        proposal_id: "d".to_owned(),
        summary: "s".to_owned(),
        source_revisions: vec!["r".to_owned()],
        status: "pending_approval".to_owned(),
        created_at: 5,
    };
    assert_eq!(
        dream.to_json(),
        json!({"proposalId": "d", "summary": "s", "sourceRevisions": ["r"], "status": "pending_approval", "createdAt": 5})
    );
    let feedback = ExperienceFeedbackView {
        kind: ExperienceFeedbackKindView::Correction,
        subject_id: "s".to_owned(),
        body: "b".to_owned(),
        created_at: 6,
    };
    assert_eq!(
        feedback.to_json(),
        json!({"kind": "correction", "subjectId": "s", "body": "b", "createdAt": 6})
    );
    let outcome = P2MaintenanceOutcomeView {
        ran: vec!["tree-rebuild".to_owned()],
        skipped: vec!["distribution-recalc".to_owned()],
        failed: vec![("feedback-apply".to_owned(), "boom".to_owned())],
    };
    assert_eq!(
        outcome.to_json(),
        json!({
            "ran": ["tree-rebuild"],
            "skipped": ["distribution-recalc"],
            "failed": [{"kind": "feedback-apply", "error": "boom"}]
        })
    );
}

#[test]
fn all_result_unions_emit_success_and_refusal_shapes() {
    let refused = || PanelRefusal::new("MEMORY_SCOPE_UNBOUND");
    let candidate = CandidateView {
        status: "candidate".to_owned(),
        memory_id: "m".to_owned(),
        revision_id: "r".to_owned(),
        generation: 1,
        subject_id: "s".to_owned(),
        facet_id: "f".to_owned(),
        kind: "observation".to_owned(),
        authority: "inferred".to_owned(),
        preview: "p".to_owned(),
        change_reason: "c".to_owned(),
        source_refs: vec![],
        observed_at: 1,
        recorded_at: 2,
        tags: vec![],
    };
    let checks: Vec<Value> = vec![
        CandidateList::Ok(vec![candidate]).to_json(),
        ConfirmResult::Ok.to_json(),
        VectorIndexRebuildResult::Ok { cleared: 1, cleared_alias_vectors: 2 }.to_json(),
        RuntimeInfoResult::Ok {
            started_at: 1,
            embedding: RuntimeEmbedding::disabled(),
        }
        .to_json(),
        MemoryList::Ok(MemoryPage { memories: vec![], total: 0, has_more: Some(false) }).to_json(),
        MemoryMutationResult::Ok(MemoryMutation {
            memory_id: "m".to_owned(),
            revision_id: "r".to_owned(),
            generation: 1,
        })
        .to_json(),
        EmbeddingTestResult::Ok {
            dimensions: 3,
            model: "m".to_owned(),
            models: vec!["m".to_owned()],
        }
        .to_json(),
        BatchResult::Ok(vec![BatchItemResult::success("m")]).to_json(),
        TagList::Ok(vec![TagCount { tag: "a".to_owned(), count: 1 }]).to_json(),
        AliasList::Ok(vec![]).to_json(),
        AliasRetireResult::Ok(1).to_json(),
        AliasBackfillResult::Ok { examined: 1, proposed: 1, skipped: 0, failed: 0 }.to_json(),
        ReviewAlertResult::Ok(ReviewAlert { count: 0, threshold: 5, alert: false }).to_json(),
        WakeTelemetryResult::Ok(WakeTelemetryView { wakes: 0, fallback_rate: 0.0, embedding_calls: 0 }).to_json(),
        ForgettingProposalList::Ok(vec![]).to_json(),
        ForgettingConfirmResult::Ok(ForgettingConfirmationValue {
            proposal_id: "p".to_owned(),
            action: "compress".to_owned(),
            memory_id: "m".to_owned(),
            revision_id: None,
            purged: Some(1),
        })
        .to_json(),
        ForgettingDismissResult::Ok.to_json(),
        P2StatusResult::Ok(P2StatusView {
            context_nodes: 0,
            semantic_nodes: 0,
            measures: 0,
            score_history: 0,
            score_distributions: 0,
            cognition_profiles: 0,
            decision_steps: 0,
            feedback: 0,
            pending_dreams: 0,
            approved_dreams: 0,
        })
        .to_json(),
        P2DreamList::Ok(vec![]).to_json(),
        P2DreamResult::Ok(DreamProposalView {
            proposal_id: "d".to_owned(),
            summary: "s".to_owned(),
            source_revisions: vec![],
            status: "pending_approval".to_owned(),
            created_at: 1,
        })
        .to_json(),
        P2FeedbackResult::Ok(ExperienceFeedbackView {
            kind: ExperienceFeedbackKindView::Preference,
            subject_id: "s".to_owned(),
            body: "b".to_owned(),
            created_at: 1,
        })
        .to_json(),
        P2MaintenanceResult::Ok(P2MaintenanceOutcomeView {
            ran: vec![],
            skipped: vec![],
            failed: vec![],
        })
        .to_json(),
        TagMutationResult::Ok(TagMutationOutcome { updated: 0, failed: vec![] }).to_json(),
    ];
    for value in checks {
        assert_eq!(value["ok"], json!(true), "expected ok:true in {value}");
    }
    let refusals = vec![
        CandidateList::Refused(refused()).to_json(),
        ConfirmResult::Refused(refused()).to_json(),
        VectorIndexRebuildResult::Refused(refused()).to_json(),
        RuntimeInfoResult::Refused(refused()).to_json(),
        MemoryList::Refused(refused()).to_json(),
        MemoryMutationResult::Refused(refused()).to_json(),
        BatchResult::Refused(refused()).to_json(),
        TagList::Refused(refused()).to_json(),
        AliasList::Refused(refused()).to_json(),
        AliasRetireResult::Refused(refused()).to_json(),
        AliasBackfillResult::Refused(refused()).to_json(),
        ReviewAlertResult::Refused(refused()).to_json(),
        WakeTelemetryResult::Refused(refused()).to_json(),
        ForgettingProposalList::Refused(refused()).to_json(),
        ForgettingConfirmResult::Refused(refused()).to_json(),
        ForgettingDismissResult::Refused(refused()).to_json(),
        P2StatusResult::Refused(refused()).to_json(),
        P2DreamList::Refused(refused()).to_json(),
        P2DreamResult::Refused(refused()).to_json(),
        P2FeedbackResult::Refused(refused()).to_json(),
        P2MaintenanceResult::Refused(refused()).to_json(),
        TagMutationResult::Refused(refused()).to_json(),
    ];
    for value in refusals {
        assert_eq!(
            value,
            json!({"ok": false, "code": "MEMORY_SCOPE_UNBOUND"})
        );
    }
    assert_eq!(
        EmbeddingTestResult::Failure {
            code: "EMBEDDING_REQUEST_FAILED".to_owned(),
            message: Some("network".to_owned()),
        }
        .to_json(),
        json!({"ok": false, "code": "EMBEDDING_REQUEST_FAILED", "message": "network"})
    );
}


fn short_type_name<T>() -> &'static str {
    std::any::type_name::<T>()
        .rsplit("::")
        .next()
        .expect("type name")
}

#[test]
fn wire_type_names_bind_to_declared_types() {
    let declared = [
        short_type_name::<WakeTelemetryView>(),
        short_type_name::<MemoryValue>(),
        short_type_name::<CandidateView>(),
        short_type_name::<MemoryView>(),
        short_type_name::<MemoryDraft>(),
        short_type_name::<PanelRefusal>(),
        short_type_name::<CandidateList>(),
        short_type_name::<ConfirmResult>(),
        short_type_name::<VectorIndexRebuildResult>(),
        short_type_name::<RuntimeEmbedding>(),
        short_type_name::<RuntimeInfoResult>(),
        short_type_name::<MemoryPage>(),
        short_type_name::<MemoryList>(),
        short_type_name::<MemoryMutation>(),
        short_type_name::<MemoryMutationResult>(),
        short_type_name::<EmbeddingTestResult>(),
        short_type_name::<EmbeddingTestDraft>(),
        short_type_name::<BatchItemResult>(),
        short_type_name::<BatchResult>(),
        short_type_name::<TagCount>(),
        short_type_name::<TagList>(),
        short_type_name::<TagMutationOutcome>(),
        short_type_name::<AliasView>(),
        short_type_name::<AliasList>(),
        short_type_name::<AliasRetireResult>(),
        short_type_name::<AliasBackfillResult>(),
        short_type_name::<ReviewAlert>(),
        short_type_name::<ReviewAlertResult>(),
        short_type_name::<WakeTelemetryResult>(),
        short_type_name::<ForgettingProposalView>(),
        short_type_name::<ForgettingProposalList>(),
        short_type_name::<ForgettingConfirmationValue>(),
        short_type_name::<ForgettingConfirmResult>(),
        short_type_name::<ForgettingDismissResult>(),
        short_type_name::<P2StatusView>(),
        short_type_name::<P2StatusResult>(),
        short_type_name::<DreamProposalView>(),
        short_type_name::<P2DreamList>(),
        short_type_name::<P2DreamResult>(),
        short_type_name::<P2DreamDraft>(),
        short_type_name::<ExperienceFeedbackKindView>(),
        short_type_name::<P2FeedbackDraft>(),
        short_type_name::<ExperienceFeedbackView>(),
        short_type_name::<P2FeedbackResult>(),
        short_type_name::<P2MaintenanceOutcomeView>(),
        short_type_name::<P2MaintenanceResult>(),
        short_type_name::<TagMutationResult>(),
    ];
    assert_eq!(declared, WIRE_TYPE_NAMES);
}
