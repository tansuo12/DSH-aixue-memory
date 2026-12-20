// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::{TempDir, fixture_path, load_fixture};
use dao_core::cold::{
    ColdOpenAt, ColdRootStatus, ColdService, ColdServiceOptions, ColdSqliteStore,
};
use dao_core::ledger::{
    AliasKind, AliasRecord, AliasStatus, ErasureRule, ErasureTargetType, FacetSchemaRecord,
    IngestCandidate, Ledger, LedgerBatch, MemoryStatus, RecordKind,
    RevisionRecord, RootRecord, Scope, Sensitivity, ValueType, VisibilityLayer,
};
use dao_memory::*;
use serde_json::{Value, json};

fn ledger_scope() -> Scope {
    Scope {
        tenant_id: "tenant-synth-001".to_owned(),
        workspace_id: "workspace-synth-001".to_owned(),
        owner_id: "owner-synth-001".to_owned(),
    }
}

fn parse_tables(tables: &Value) -> LedgerBatch {
    let object = tables.as_object().expect("tables object");
    let mut batch = LedgerBatch::default();
    if let Some(records) = object.get("roots").and_then(Value::as_object) {
        for record in records.values() {
            batch.roots.push(RootRecord::from_json(record).unwrap());
        }
    }
    if let Some(records) = object.get("revisions").and_then(Value::as_object) {
        for record in records.values() {
            batch.revisions.push(RevisionRecord::from_json(record).unwrap());
        }
    }
    if let Some(records) = object.get("ingest").and_then(Value::as_object) {
        for record in records.values() {
            batch
                .ingest
                .push(dao_core::ledger::IngestRecord::from_json(record).unwrap());
        }
    }
    if let Some(records) = object.get("erasure_rules").and_then(Value::as_object) {
        for record in records.values() {
            batch
                .erasure_rules
                .push(ErasureRule::from_json(record).unwrap());
        }
    }
    if let Some(records) = object.get("facet_schemas").and_then(Value::as_object) {
        for record in records.values() {
            batch
                .facet_schemas
                .push(FacetSchemaRecord::from_json(record).unwrap());
        }
    }
    if let Some(records) = object.get("aliases").and_then(Value::as_object) {
        for record in records.values() {
            batch.aliases.push(AliasRecord::from_json(record).unwrap());
        }
    }
    batch
}

fn fixture_ledger() -> Ledger {
    let fixture = load_fixture("ledger/ledger-v12-natural.json");
    let tables = &fixture["tables"];
    let mut ledger = Ledger::open_in_memory().unwrap();
    ledger.write_batch(&parse_tables(tables)).unwrap();
    ledger
}

#[test]
fn ledger_source_projects_active_facets_aliases_and_wakes_without_writing() {
    let temp = TempDir::new("seams-ledger");
    let path = temp.path.join("ledger.sqlite");
    let mut ledger = Ledger::open(&path).unwrap();
    {
        let fixture = load_fixture("ledger/ledger-v12-natural.json");
        ledger.write_batch(&parse_tables(&fixture["tables"])).unwrap();
    }
    let scope = ledger_scope();
    let source = LedgerSource::new(&ledger, 1_800_000_000_500);
    let entries = source.list_active(&scope, 10).unwrap();
    let memory_ids: Vec<&str> = entries
        .iter()
        .map(|entry| entry.revision.memory_id.as_str())
        .collect();
    assert!(memory_ids.contains(&"mem-desk-color"));
    assert!(memory_ids.contains(&"mem-desk-weight"));
    assert!(memory_ids.contains(&"mem-desk-score"));
    assert!(memory_ids.contains(&"mem-desk-derived"));
    // candidate/review roots are not active candidates.
    assert!(!memory_ids.contains(&"mem-desk-material"));
    assert!(!memory_ids.contains(&"mem-desk-review"));
    let color_entry = entries
        .iter()
        .find(|entry| entry.revision.memory_id == "mem-desk-color")
        .unwrap();
    let aliases = color_entry.aliases.as_ref().unwrap();
    assert!(aliases.iter().any(|alias| alias.text == "颜色" && alias.facet_key == "color"));
    assert!(aliases.iter().any(|alias| alias.text == "colour" && alias.kind == AliasKind::Alt));
    assert!(aliases.iter().any(|alias| alias.text == "书桌" && alias.facet_key.is_empty()));

    // Visibility projection: schema color latest version default visible -> entry passes.
    let schemas = source
        .list_facet_schemas(&scope, "furniture.desk")
        .unwrap()
        .unwrap();
    assert!(schemas.iter().any(|schema| schema.facet_id == "color" && schema.version == Some(2)));

    let session = create_session_source(
        &source,
        SessionSourceOptions::new(scope.clone(), 10),
    );
    let step = StepContext {
        messages: vec![Message::user_text("桌子的颜色是什么")],
        turn: 1,
        step: 0,
        at: 1_800_000_000_500,
    };
    let trigger = session.wake(&step).expect("trigger");
    assert_eq!(trigger.event.channel, "agent/pre-step");
    assert_eq!(trigger.event.origin.as_deref(), Some("user"));
    assert!(trigger.event.terms.contains(&"桌子".to_owned()));
    assert!(trigger.action_terms.is_empty());
    let desk_color = trigger
        .candidates
        .iter()
        .find(|candidate| candidate.memory_id == "mem-desk-color")
        .unwrap();
    assert_eq!(desk_color.preview.as_deref(), Some("The synthetic desk is black.…"));
    assert_eq!(desk_color.kind, RecordKind::Observation);
    assert!(desk_color.aliases.is_some());
    let score_candidate = trigger
        .candidates
        .iter()
        .find(|candidate| candidate.memory_id == "mem-desk-score")
        .unwrap();
    assert!(score_candidate.preview.is_none());
    let derived_candidate = trigger
        .candidates
        .iter()
        .find(|candidate| candidate.memory_id == "mem-desk-derived")
        .unwrap();
    assert!(derived_candidate.preview.is_none());

    let config = MemoryCoreConfig::default();
    let service = MemoryService::new(config, Some(scope.clone()), Some(WakeTelemetry::new()));
    // Hot path must not write the ledger file or create side files.
    let ledger_bytes_before = fs::read(&path).unwrap();
    let entries_before = list_dir_names(&temp.path);
    let items = service.awaken(&trigger);
    let recall_block = service.render(&items);
    let context_text = service
        .assemble(&ContextAssemblyRequest {
            zones: ContextZones {
                p3: Some(vec![recall_block.clone()]),
                ..Default::default()
            },
            ..Default::default()
        })
        .text;
    let ledger_bytes_after = fs::read(&path).unwrap();
    let entries_after = list_dir_names(&temp.path);
    assert_eq!(ledger_bytes_before, ledger_bytes_after);
    assert_eq!(entries_before, entries_after);
    assert!(!recall_block.is_empty());
    assert!(recall_block.len() <= 1024);
    assert!(context_text.contains("<p3>"));
    assert!(items.len() <= 5);
    // Ledger records remain unchanged (no writes through the read seam).
    let roots_after = ledger.list_roots_in_scope(&scope).unwrap();
    assert_eq!(roots_after.len(), 6);
    drop(source);
    drop(ledger);
}

fn list_dir_names(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(path)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn erasure_and_visibility_hide_entries_on_the_read_seam() {
    let mut ledger = Ledger::open_in_memory().unwrap();
    let scope = Scope {
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
    };
    let make_revision = |revision_id: &str, memory_id: &str, facet: &str, object_type: Option<&str>| {
        let mut value = json!({
            "revisionId": revision_id,
            "memoryId": memory_id,
            "generation": 1,
            "schemaVersion": 1,
            "kind": "observation",
            "authority": "authoritative",
            "value": {"type": "text", "text": "value"},
            "subjectId": "thing",
            "facetId": facet,
            "sourceRefs": ["session:s#0"],
            "observedAt": 100,
            "recordedAt": 100,
            "changeReason": "seed",
            "contentHash": "h"
        });
        if let Some(object_type) = object_type {
            value
                .as_object_mut()
                .unwrap()
                .insert("objectType".to_owned(), Value::String(object_type.to_owned()));
        }
        RevisionRecord::from_json(&value).unwrap()
    };
    let make_root = |memory_id: &str, head: &str| {
        RootRecord::from_json(&json!({
            "memoryId": memory_id,
            "tenantId": "t",
            "workspaceId": "w",
            "ownerId": "o",
            "generation": 1,
            "headRevisionId": head,
            "status": "active",
            "schemaVersion": 1
        }))
        .unwrap()
    };
    let batch = LedgerBatch {
        roots: vec![
            make_root("mem-legacy", "rev-legacy"),
            make_root("mem-typed-visible", "rev-visible"),
            make_root("mem-typed-hidden", "rev-hidden"),
        ],
        revisions: vec![
            make_revision("rev-legacy", "mem-legacy", "color", None),
            make_revision("rev-visible", "mem-typed-visible", "color", Some("thing")),
            make_revision("rev-hidden", "mem-typed-hidden", "secret", Some("thing")),
        ],
        facet_schemas: vec![
            FacetSchemaRecord::from_json(&json!({
                "objectType": "thing", "facetId": "color", "dataType": "text",
                "sensitivity": "internal", "visibilityLayer": "default",
                "defaultVisible": true, "version": 1
            }))
            .unwrap(),
            FacetSchemaRecord::from_json(&json!({
                "objectType": "thing", "facetId": "secret", "dataType": "text",
                "sensitivity": "sensitive", "visibilityLayer": "probe",
                "defaultVisible": false, "version": 1
            }))
            .unwrap(),
        ],
        ..LedgerBatch::default()
    };
    ledger.write_batch(&batch).unwrap();
    let source = LedgerSource::new(&ledger, 1_000);
    let session_source = create_session_source(&source, SessionSourceOptions::new(scope.clone(), 10));
    let trigger = session_source
        .wake(&StepContext {
            messages: vec![Message::user_text("thing")],
            turn: 1,
            step: 0,
            at: 1_000,
        })
        .expect("trigger");
    let ids: Vec<&str> = trigger
        .candidates
        .iter()
        .map(|candidate| candidate.memory_id.as_str())
        .collect();
    assert_eq!(ids, vec!["mem-legacy", "mem-typed-visible"]);

    // Projector fails closed for typed revisions when lookup fails.
    let projector = create_visibility_projector(|_| VisibilitySchemaLookup {
        ok: false,
        value: None,
    });
    let typed = VisibilityRevision {
        facet_id: "color".to_owned(),
        object_type: Some("thing".to_owned()),
    };
    assert!(!projector.project(&typed));
    let legacy = VisibilityRevision {
        facet_id: "color".to_owned(),
        object_type: None,
    };
    assert!(projector.project(&legacy));

    // Erasure seam hides an erased active memory from the active projection.
    let mut ledger2 = fixture_ledger();
    let scope2 = ledger_scope();
    let before = LedgerSource::new(&ledger2, 1_800_000_000_500)
        .list_active(&scope2, 10)
        .unwrap();
    assert!(before.iter().any(|entry| entry.revision.memory_id == "mem-desk-color"));
    ledger2
        .apply_erasure(&ErasureRule {
            rule_id: "rule-1".to_owned(),
            target_type: ErasureTargetType::Memory,
            target_id: "mem-desk-color".to_owned(),
            reason: "erase".to_owned(),
            created_at: 1_800_000_000_000,
        })
        .unwrap();
    let after = LedgerSource::new(&ledger2, 1_800_000_000_500)
        .list_active(&scope2, 10)
        .unwrap();
    assert!(!after.iter().any(|entry| entry.revision.memory_id == "mem-desk-color"));
}

#[test]
fn alias_write_and_consolidation_seams_use_ledger_governance() {
    let mut ledger = fixture_ledger();
    let scope = ledger_scope();
    let candidate = IngestCandidate {
        subject_id: "desk".to_owned(),
        facet_id: "color".to_owned(),
        object_type: None,
        space: None,
        body: "颜色是黑色".to_owned(),
        subject_label: Some("桌子".to_owned()),
        facet_label: Some("颜色".to_owned()),
        lang: Some("zh-CN".to_owned()),
        aliases: Some(vec!["色彩".to_owned()]),
    };
    let context = CandidateAliasContext {
        scope: scope.clone(),
        source_ref: "session:synth-alpha#0".to_owned(),
        change_reason: "extracted".to_owned(),
        status: AliasStatus::Candidate,
        now: 1_800_000_000_000,
    };
    let written = write_candidate_aliases(&mut ledger, &candidate, &context).unwrap();
    assert_eq!(written, 3);
    let aliases = ledger.list_aliases(&scope, "desk", None).unwrap();
    assert!(aliases.iter().any(|alias| alias.text == "色彩" && alias.status == AliasStatus::Candidate));
    // Invalid language is refused by ledger governance and reported as not accepted.
    let invalid = IngestCandidate {
        lang: Some("zh CN".to_owned()),
        subject_label: Some("桌子".to_owned()),
        ..candidate.clone()
    };
    let refused = write_candidate_aliases(&mut ledger, &invalid, &context).unwrap();
    assert_eq!(refused, 0);
    // Backfill seam shares the same ledger surface.
    let entry = LedgerSource::new(&ledger, 1_800_000_000_500)
        .list_active(&scope, 5)
        .unwrap()
        .into_iter()
        .find(|entry| entry.revision.memory_id == "mem-desk-color")
        .unwrap();
    assert!(AliasBackfillStore::list_aliases(&ledger, &scope, "desk", "color")
        .unwrap()
        .iter()
        .any(|alias| alias.text == "颜色"));

    // Consolidation enqueue uses the outbox state machine; commit creates candidate roots.
    let outcome = ledger
        .enqueue(
            &scope,
            "wm:test@1#conclusion-0",
            "dao-working-memory-v1",
            "working-memory consolidation",
            Some(&IngestCandidate {
                subject_id: "session-test".to_owned(),
                facet_id: "conclusion-0".to_owned(),
                object_type: None,
                space: None,
                body: "conclusion".to_owned(),
                subject_label: None,
                facet_label: None,
                lang: None,
                aliases: None,
            }),
        )
        .unwrap();
    assert!(ledger.get_ingest(&outcome).unwrap().is_some());
    let read_object = WorkingMemoryConsolidationStore::read_object(&ledger, &scope, "desk", Some(1_800_000_000_500)).unwrap();
    assert!(!read_object.is_empty());
    let candidate_revision = json!({
        "revisionId": "rev-wm-2c-test",
        "memoryId": "wm-2c-test",
        "generation": 1,
        "schemaVersion": 1,
        "kind": "measure",
        "authority": "inferred",
        "value": {"type": "number", "number": 4, "unit": "kg"},
        "subjectId": "desk",
        "facetId": "weight",
        "sourceRefs": ["wm:test@1#focus"],
        "changeReason": "working-memory consolidation",
        "contentHash": "digest",
        "observedAt": 1_800_000_000_000_i64,
        "recordedAt": 1_800_000_000_000_i64,
        "comparabilityKey": "weight",
        "derivation": {"derivedFrom": ["rev-1"], "derivator": "test", "derivatorVersion": "1"},
        "sources": [{"knowerId": "working-memory", "knowerType": "agent", "value": {"type": "number", "number": 4, "unit": "kg"}, "observedAt": 1_800_000_000_000_i64}],
        "producer": "test",
        "producerVersion": "1"
    });
    let revision = RevisionRecord::from_json(&candidate_revision).unwrap();
    let generation = WorkingMemoryConsolidationStore::commit_candidate_revision(&mut ledger, &scope, &revision, 1).unwrap();
    assert_eq!(generation, 1);
    let root = ledger.get_root(&scope, "wm-2c-test").unwrap().unwrap();
    assert_eq!(root.status, MemoryStatus::Candidate);
    let _ = entry;
}

#[test]
fn cold_seam_uses_t_b02_cold_fixture_and_maps_errors() {
    let fixture = fixture_path("cold/cold-natural.sqlite");
    let temp = TempDir::new("seams-cold");
    let path = temp.path.join("cold.sqlite");
    fs::copy(&fixture, &path).unwrap();
    let empty_ledger = Ledger::open_in_memory().unwrap();
    let mut service = ColdService::new(
        Box::new(empty_ledger),
        Box::new(ColdSqliteStore::new(path.to_string_lossy().to_string())),
        ColdServiceOptions::default(),
    );
    let scope = ledger_scope();
    let result = search_cold(
        &mut service,
        &scope,
        "black",
        3,
        vec![ColdRootStatus::Active, ColdRootStatus::Superseded],
    )
    .unwrap();
    let keys: Vec<&str> = result.hits.iter().map(|hit| hit.doc_key.as_str()).collect();
    assert_eq!(keys.len(), 2);
    assert!(keys.contains(&"mem:rev-desk-color-1"));
    assert!(keys.contains(&"evt:session-synth-alpha:0"));
    assert_eq!(result.generation, 3);
    assert_eq!(result.total, 2);
    let block_hits = cold_hits_to_block_hits(&result.hits);
    let rendered = render_cold_block(&block_hits, 3, 512);
    assert!(rendered.contains("[dao-memory cold]"));
    assert!(rendered.contains("mem-desk-color@rev-desk-color-1 observation desk.color"));
    assert!(rendered.contains("session-synth-alpha#0 user/message"));
    // Dedupe against hot recall removes only the matching memory@revision hit.
    let hot = AwakenedItem {
        memory_id: "mem-desk-color".to_owned(),
        revision_id: "rev-desk-color-1".to_owned(),
        kind: RecordKind::Observation,
        object_id: "desk".to_owned(),
        facet: "color".to_owned(),
        rank: 1.0,
        authority: "authoritative".to_owned(),
        conflict: false,
        knower_id: None,
        knower_type: None,
        source_refs: None,
        observed_at: 1,
        valid_from: None,
        valid_to: None,
        preview: None,
        signals: None,
    };
    let deduped = dedupe_cold_hits(&block_hits, &[hot]);
    assert_eq!(deduped.len(), 1);
    assert_eq!(deduped[0].doc_type(), "session");

    // Disabled cold service maps to MEMORY_COLD_SEARCH_DISABLED.
    let disabled_path = temp.path.join("disabled.sqlite");
    fs::copy(&fixture, &disabled_path).unwrap();
    let mut disabled = ColdService::new(
        Box::new(Ledger::open_in_memory().unwrap()),
        Box::new(ColdSqliteStore::new(disabled_path.to_string_lossy().to_string())),
        ColdServiceOptions {
            open_at: ColdOpenAt::Never,
            ..Default::default()
        },
    );
    let error = search_cold(&mut disabled, &scope, "black", 3, vec![ColdRootStatus::Active]).unwrap_err();
    assert_eq!(error.code(), MemoryErrorCode::ColdSearchDisabled);

    // Corrupt cold SQLite file maps to MEMORY_COLD_SEARCH_FAILED.
    let corrupt_path = temp.path.join("corrupt.sqlite");
    fs::copy(fixture_path("corrupted/cold/truncated-file.sqlite"), &corrupt_path).unwrap();
    let mut corrupt = ColdService::new(
        Box::new(Ledger::open_in_memory().unwrap()),
        Box::new(ColdSqliteStore::new(corrupt_path.to_string_lossy().to_string())),
        ColdServiceOptions::default(),
    );
    let error = search_cold(&mut corrupt, &scope, "black", 3, vec![ColdRootStatus::Active]).unwrap_err();
    assert_eq!(error.code(), MemoryErrorCode::ColdSearchFailed);
}

#[test]
fn config_seam_reads_t_i16_resolved_document() {
    let temp = TempDir::new("seams-config");
    let wm_path = temp.path.join("wm").to_string_lossy().to_string();
    let document_json = json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "strategy": "balanced",
                "topK": 7,
                "maxRecallBytes": 2048,
                "workingMemoryPath": wm_path,
                "workingMemoryMaxEntries": 12,
                "workingMemoryRetentionMs": 5000,
                "toolsEnabled": true,
                "scope": {
                    "tenantId": "tenant-a",
                    "workspaceId": "workspace-a",
                    "ownerId": "owner-a"
                }
            }
        }
    });
    let loaded = dao_config::load_config_str(&document_json.to_string()).unwrap();
    let config = MemoryCoreConfig::from_resolved_document(&loaded.document).unwrap();
    assert_eq!(config.top_k, 7);
    assert_eq!(config.max_recall_bytes, 2048);
    assert_eq!(config.working_memory_max_entries, 12);
    assert_eq!(config.working_memory_retention_ms, 5000);
    assert!(config.tools_enabled);
    assert_eq!(config.scope.as_ref().unwrap().tenant_id, "tenant-a");
    let options = config.working_memory_options().unwrap();
    assert_eq!(options.directory, temp.path.join("wm"));
    assert_eq!(options.max_entries, 12);
    assert_eq!(options.retention_ms, 5000);
    assert_eq!(options.scope.owner_id, "owner-a");
    // Defaults when the plugin is absent.
    let defaults = MemoryCoreConfig::from_resolved_document(
        &dao_config::load_config_str("{\"configVersion\":1}").unwrap().document,
    )
    .unwrap();
    assert_eq!(defaults.top_k, 5);
    assert_eq!(defaults.max_recall_bytes, 1024);
    assert_eq!(defaults.max_expansions_per_stage, 3);
    assert!(defaults.working_memory_options().is_none());
    // toolsEnabled without scope is rejected by the T-I16 config boundary.
    let missing_scope = json!({
        "configVersion": 1,
        "plugins": { "dao-memory": { "toolsEnabled": true } }
    });
    assert!(dao_config::load_config_str(&missing_scope.to_string()).is_err());
    // Unknown fields are still rejected by T-I16, not silently ignored here.
    let unknown = json!({
        "configVersion": 1,
        "plugins": { "dao-memory": { "notAField": 1 } }
    });
    assert!(dao_config::load_config_str(&unknown.to_string()).is_err());
    let _ = (AliasKind::Pref, ValueType::Text, Sensitivity::Public, VisibilityLayer::Default, BTreeMap::<String, String>::new());
}
