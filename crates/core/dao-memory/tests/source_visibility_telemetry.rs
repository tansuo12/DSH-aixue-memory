// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::cell::RefCell;

use dao_core::ledger::{FacetValue, RecordKind, Scope, UsePurpose};
use dao_memory::*;

fn scope() -> Scope {
    Scope {
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
    }
}

fn revision(subject: &str, facet: &str, kind: RecordKind, value: FacetValue) -> SourceRevision {
    SourceRevision {
        memory_id: format!("mem-{subject}-{facet}"),
        revision_id: format!("rev-{subject}-{facet}"),
        kind,
        subject_id: subject.to_owned(),
        facet_id: facet.to_owned(),
        object_type: None,
        authority: "authoritative".to_owned(),
        observed_at: 900,
        knower: None,
        value: Some(value),
        source_refs: Some(vec!["session:1".to_owned()]),
        allowed_uses: None,
        forbidden_uses: None,
        valid_from: None,
        valid_to: None,
        expires_at: None,
    }
}

fn entry(revision: SourceRevision) -> SourceEntry {
    SourceEntry {
        revision,
        aliases: None,
    }
}

#[test]
fn preview_of_value_shapes_and_bounds() {
    assert_eq!(
        preview_of_value(&FacetValue::Text {
            text: "The desk\nis black.".to_owned(),
        })
        .as_deref(),
        Some("The desk is black.\u{2026}")
    );
    assert_eq!(
        preview_of_value(&FacetValue::Number {
            number: 1.25,
            unit: "m".to_owned(),
        })
        .as_deref(),
        Some("1.25 m")
    );
    assert_eq!(
        preview_of_value(&FacetValue::Ref {
            reference: "session:abc#7".to_owned(),
        })
        .as_deref(),
        Some("abc#7\u{2026}")
    );
    assert_eq!(
        preview_of_value(&FacetValue::Ref {
            reference: "///".to_owned(),
        })
        .as_deref(),
        Some("///\u{2026}")
    );
    assert_eq!(
        preview_of_value(&FacetValue::Boolean { boolean: true }).as_deref(),
        Some("true")
    );
    assert_eq!(
        preview_of_value(&FacetValue::Enum {
            value: "black".to_owned(),
        })
        .as_deref(),
        Some("black")
    );
    assert_eq!(
        preview_of_value(&FacetValue::Text {
            text: "   ".to_owned(),
        }),
        None
    );
    let long = preview_of_value(&FacetValue::Text {
        text: "x".repeat(200),
    })
    .unwrap();
    assert_eq!(long.chars().count(), 32);
    assert!(long.ends_with('\u{2026}'));
}

#[test]
fn project_candidates_marks_parallel_conflicts_and_previews() {
    let entries = vec![
        entry(revision(
            "desk",
            "color",
            RecordKind::Observation,
            FacetValue::Text {
                text: "black".to_owned(),
            },
        )),
        entry(SourceRevision {
            revision_id: "rev-desk-color-2".to_owned(),
            memory_id: "mem-desk-color-2".to_owned(),
            ..revision(
                "desk",
                "color",
                RecordKind::Observation,
                FacetValue::Text {
                    text: "white".to_owned(),
                },
            )
        }),
        entry(revision(
            "lamp",
            "state",
            RecordKind::Observation,
            FacetValue::Text {
                text: "on".to_owned(),
            },
        )),
    ];
    let candidates = project_candidates(&entries);
    assert_eq!(candidates.len(), 3);
    let desk_conflicts: Vec<bool> = candidates
        .iter()
        .filter(|candidate| candidate.object_id == "desk")
        .map(|candidate| candidate.conflict.unwrap())
        .collect();
    assert_eq!(desk_conflicts, vec![true, true]);
    assert_eq!(
        candidates
            .iter()
            .find(|candidate| candidate.object_id == "lamp")
            .unwrap()
            .conflict,
        Some(false)
    );

    let alice = revision(
        "desk",
        "comfort",
        RecordKind::Score,
        FacetValue::Number {
            number: 0.7,
            unit: "score".to_owned(),
        },
    );
    let mut alice = alice;
    alice.memory_id = "mem-alice".to_owned();
    alice.revision_id = "rev-alice".to_owned();
    alice.knower = Some(KnowerBrief {
        knower_id: "alice".to_owned(),
        knower_type: "person".to_owned(),
    });
    let bob = SourceRevision {
        memory_id: "mem-bob".to_owned(),
        revision_id: "rev-bob".to_owned(),
        knower: Some(KnowerBrief {
            knower_id: "bob".to_owned(),
            knower_type: "person".to_owned(),
        }),
        ..alice.clone()
    };
    let scores = project_candidates(&[entry(alice), entry(bob)]);
    assert!(scores.iter().all(|candidate| !candidate.conflict.unwrap()));
    assert!(scores.iter().all(|candidate| candidate.preview.is_none()));

    let mut alice2 = revision(
        "desk",
        "comfort",
        RecordKind::Score,
        FacetValue::Number {
            number: 0.8,
            unit: "score".to_owned(),
        },
    );
    alice2.memory_id = "mem-alice-2".to_owned();
    alice2.revision_id = "rev-alice-2".to_owned();
    alice2.knower = Some(KnowerBrief {
        knower_id: "alice".to_owned(),
        knower_type: "person".to_owned(),
    });
    let scores = project_candidates(&[
        entry(SourceRevision {
            memory_id: "mem-alice".to_owned(),
            revision_id: "rev-alice".to_owned(),
            knower: Some(KnowerBrief {
                knower_id: "alice".to_owned(),
                knower_type: "person".to_owned(),
            }),
            ..revision(
                "desk",
                "comfort",
                RecordKind::Score,
                FacetValue::Number {
                    number: 0.7,
                    unit: "score".to_owned(),
                },
            )
        }),
        entry(alice2),
    ]);
    assert!(scores.iter().all(|candidate| candidate.conflict.unwrap()));

    let derived = project_candidates(&[entry(revision(
        "desk",
        "summary",
        RecordKind::Derived,
        FacetValue::Number {
            number: 2.0,
            unit: "count".to_owned(),
        },
    ))]);
    assert!(derived[0].preview.is_none());
}

#[test]
fn message_selection_skips_recall_and_handles_tool_opt_in() {
    let messages = vec![
        Message::tool_text("desk result"),
        Message::user_text("the desk"),
        Message::recall("[dao-memory recall]"),
    ];
    assert_eq!(latest_user_text(&messages).as_deref(), Some("the desk"));
    assert_eq!(
        latest_wake_text(&messages, true).unwrap().origin,
        "user"
    );
    assert!(latest_user_text(&[Message::recall("[dao-memory recall]")]).is_none());
    assert!(latest_wake_text(&[Message::tool_text("desk result")], false).is_none());
    let tool = latest_wake_text(&[Message::tool_text("desk result")], true).unwrap();
    assert_eq!(tool.origin, "tool");
    assert_eq!(tool.text, "desk result");
    assert!(latest_user_text(&[Message::user_text("   ")]).is_none());
    assert_eq!(
        latest_user_text(&[Message::assistant_text("summary"), Message::user_text("lamp question")])
            .as_deref(),
        Some("lamp question")
    );
}

#[derive(Default)]
struct FakeStore {
    entries: Vec<SourceEntry>,
    schemas: Vec<(String, VisibilityFacetSchema)>,
    calls: RefCell<Vec<(Scope, usize)>>,
    surface: bool,
    fail_schema: bool,
}

impl SourceStore for FakeStore {
    fn list_active(&self, scope: &Scope, limit: usize) -> MemoryResult<Vec<SourceEntry>> {
        self.calls.borrow_mut().push((scope.clone(), limit));
        Ok(self.entries.iter().take(limit).cloned().collect())
    }

    fn list_facet_schemas(
        &self,
        _scope: &Scope,
        object_type: &str,
    ) -> Option<MemoryResult<Vec<VisibilityFacetSchema>>> {
        if !self.surface {
            return None;
        }
        if self.fail_schema {
            return Some(Err(MemoryError::store_quarantined("schema read failed")));
        }
        Some(Ok(self
            .schemas
            .iter()
            .filter(|(kind, _)| kind == object_type)
            .map(|(_, schema)| schema.clone())
            .collect()))
    }

    fn has_facet_schemas(&self) -> bool {
        self.surface
    }
}

fn step(text: &str) -> StepContext {
    StepContext {
        messages: vec![Message::user_text(text)],
        turn: 1,
        step: 0,
        at: 1000,
    }
}

#[test]
fn session_source_reads_bound_scope_and_respects_use_and_visibility() {
    let mut typed_hidden = revision("desk", "secret", RecordKind::Observation, FacetValue::Text {
        text: "secret".to_owned(),
    });
    typed_hidden.object_type = Some("thing".to_owned());
    let mut typed_visible = revision("desk", "color", RecordKind::Observation, FacetValue::Text {
        text: "black".to_owned(),
    });
    typed_visible.object_type = Some("thing".to_owned());
    let mut forbidden = revision("desk", "color2", RecordKind::Observation, FacetValue::Text {
        text: "nope".to_owned(),
    });
    forbidden.forbidden_uses = Some(vec![UsePurpose::Recall]);
    let mut allowed_only_fact = revision("desk", "color3", RecordKind::Observation, FacetValue::Text {
        text: "fact".to_owned(),
    });
    allowed_only_fact.allowed_uses = Some(vec![UsePurpose::Fact]);
    let mut score = revision("desk", "comfort", RecordKind::Score, FacetValue::Number {
        number: 0.7,
        unit: "score".to_owned(),
    });
    score.allowed_uses = None;
    let legacy = revision("desk", "material", RecordKind::Observation, FacetValue::Text {
        text: "wood".to_owned(),
    });
    let store = FakeStore {
        entries: vec![
            entry(typed_hidden),
            entry(typed_visible),
            entry(forbidden),
            entry(allowed_only_fact),
            entry(score),
            entry(legacy.clone()),
        ],
        schemas: vec![
            (
                "thing".to_owned(),
                VisibilityFacetSchema {
                    facet_id: "color".to_owned(),
                    visibility_layer: "default".to_owned(),
                    default_visible: true,
                    sensitivity: Some("internal".to_owned()),
                    version: Some(1),
                },
            ),
            (
                "thing".to_owned(),
                VisibilityFacetSchema {
                    facet_id: "secret".to_owned(),
                    visibility_layer: "probe".to_owned(),
                    default_visible: false,
                    sensitivity: Some("sensitive".to_owned()),
                    version: Some(1),
                },
            ),
        ],
        calls: RefCell::new(Vec::new()),
        surface: true,
        fail_schema: false,
    };
    let source = create_session_source(&store, SessionSourceOptions::new(scope(), 10));
    let trigger = source.wake(&step("desk")).expect("trigger");
    let facets: Vec<&str> = trigger
        .candidates
        .iter()
        .map(|candidate| candidate.facet.as_str())
        .collect();
    assert_eq!(facets, vec!["color", "comfort", "material"]);
    assert_eq!(store.calls.borrow().len(), 1);
    assert_eq!(store.calls.borrow()[0].0, scope());
    assert_eq!(store.calls.borrow()[0].1, 10);

    // Schema lookup failure fails closed for typed revisions only.
    let failing = FakeStore {
        entries: {
            let mut typed = revision("desk", "color", RecordKind::Observation, FacetValue::Text {
                text: "black".to_owned(),
            });
            typed.object_type = Some("thing".to_owned());
            vec![entry(typed), entry(legacy)]
        },
        schemas: Vec::new(),
        calls: RefCell::new(Vec::new()),
        surface: true,
        fail_schema: true,
    };
    let source = create_session_source(&failing, SessionSourceOptions::new(scope(), 10));
    let trigger = source.wake(&step("desk")).expect("trigger");
    assert_eq!(trigger.candidates.len(), 1);
    assert_eq!(trigger.candidates[0].facet, "material");

    // No schema surface means visibility filtering is not applied.
    let no_surface = FakeStore {
        entries: failing.entries,
        schemas: Vec::new(),
        calls: RefCell::new(Vec::new()),
        surface: false,
        fail_schema: false,
    };
    let source = create_session_source(&no_surface, SessionSourceOptions::new(scope(), 10));
    assert_eq!(source.wake(&step("desk")).unwrap().candidates.len(), 2);

    // Empty/termless text produces no trigger.
    let empty_store = FakeStore::default();
    let empty = create_session_source(&empty_store, SessionSourceOptions::new(scope(), 10));
    assert!(empty.wake(&step("!!!")).is_none());

    // Refused active read wakes with no candidates.
    struct RefusingStore;
    impl SourceStore for RefusingStore {
        fn list_active(&self, _scope: &Scope, _limit: usize) -> MemoryResult<Vec<SourceEntry>> {
            Err(MemoryError::store_quarantined("refused"))
        }
    }
    let refusing = create_session_source(&RefusingStore, SessionSourceOptions::new(scope(), 10));
    assert!(refusing.wake(&step("desk")).unwrap().candidates.is_empty());
}

#[test]
fn visibility_projector_and_suffix_match_reference() {
    let schemas = vec![
        VisibilityFacetSchema {
            facet_id: "color".to_owned(),
            visibility_layer: "default".to_owned(),
            default_visible: true,
            sensitivity: Some("public".to_owned()),
            version: Some(1),
        },
        VisibilityFacetSchema {
            facet_id: "color".to_owned(),
            visibility_layer: "default".to_owned(),
            default_visible: true,
            sensitivity: Some("internal".to_owned()),
            version: Some(2),
        },
    ];
    let latest = latest_facet_schemas(&schemas);
    assert_eq!(latest.get("color").unwrap().version, Some(2));
    let typed = VisibilityRevision {
        facet_id: "color".to_owned(),
        object_type: Some("thing".to_owned()),
    };
    assert!(is_default_visible_revision(&typed, Some(&latest)));
    assert!(!is_default_visible_revision(&typed, None));
    let unknown_facet = VisibilityRevision {
        facet_id: "other".to_owned(),
        object_type: Some("thing".to_owned()),
    };
    assert!(is_default_visible_revision(&unknown_facet, Some(&latest)));
    let legacy = VisibilityRevision {
        facet_id: "color".to_owned(),
        object_type: None,
    };
    assert!(is_default_visible_revision(&legacy, None));

    let lookup = move |object_type: &str| {
        if object_type == "thing" {
            VisibilitySchemaLookup {
                ok: true,
                value: Some(schemas.clone()),
            }
        } else {
            VisibilitySchemaLookup {
                ok: false,
                value: None,
            }
        }
    };
    assert_eq!(
        visibility_suffix(&typed, &lookup),
        " sensitivity=internal visibility=default defaultVisible=true"
    );
    assert_eq!(visibility_suffix(&legacy, &lookup), "");
    let failed_type = VisibilityRevision {
        facet_id: "color".to_owned(),
        object_type: Some("unknown".to_owned()),
    };
    assert_eq!(visibility_suffix(&failed_type, &lookup), "");

    let projector = create_visibility_projector(lookup);
    assert!(projector.project(&typed));
    assert!(projector.project(&legacy));
    assert!(!projector.project(&failed_type));
    projector.clear_cache();
    assert!(projector.project(&typed));
}

#[test]
fn wake_telemetry_snapshot_and_rates() {
    let mut telemetry = WakeTelemetry::new();
    assert_eq!(telemetry.snapshot().fallback_rate, 0.0);
    assert_eq!(telemetry.snapshot().embedding_calls_per_wake, 0.0);
    telemetry.record_wake(WakeHitSource::Lexical);
    telemetry.record_wake(WakeHitSource::Fused);
    telemetry.record_wake(WakeHitSource::Semantic);
    telemetry.record_injection(true, 3);
    telemetry.record_injection(false, 2);
    telemetry.record_expansion();
    telemetry.record_usage_reorder();
    telemetry.record_semantic_attempt();
    telemetry.record_semantic_attempt();
    telemetry.record_semantic_fallback();
    telemetry.record_embedding(4);
    telemetry.record_embedding(6);
    let snapshot = telemetry.snapshot();
    assert_eq!(snapshot.wakes, 3);
    assert_eq!(snapshot.lexical_wakes, 1);
    assert_eq!(snapshot.fused_wakes, 1);
    assert_eq!(snapshot.semantic_wakes, 1);
    assert_eq!(snapshot.hot_injections, 1);
    assert_eq!(snapshot.cold_injections, 1);
    assert_eq!(snapshot.recall_lines, 5);
    assert_eq!(snapshot.expansions, 1);
    assert_eq!(snapshot.usage_reorders, 1);
    assert_eq!(snapshot.semantic_attempts, 2);
    assert_eq!(snapshot.semantic_fallbacks, 1);
    assert_eq!(snapshot.embedding_calls, 2);
    assert_eq!(snapshot.embedding_texts, 10);
    assert!((snapshot.fallback_rate - 0.5).abs() < 1e-12);
    assert!((snapshot.embedding_calls_per_wake - 2.0 / 3.0).abs() < 1e-12);
    assert!((snapshot.embedding_texts_per_call - 5.0).abs() < 1e-12);
    assert!((snapshot.expansion_rate - 0.2).abs() < 1e-12);
}
