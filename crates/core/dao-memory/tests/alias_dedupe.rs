// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::collections::HashMap;

use dao_core::ledger::{
    AliasKind, AliasRecord, AliasStatus, FacetValue, IngestCandidate, RecordKind, Scope,
    UsePurpose,
};
use dao_memory::*;
use serde_json::json;

fn scope() -> Scope {
    Scope {
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
    }
}

fn context() -> CandidateAliasContext {
    CandidateAliasContext {
        scope: scope(),
        source_ref: "session:s@0-1".to_owned(),
        change_reason: "session suffix extraction".to_owned(),
        status: AliasStatus::Candidate,
        now: 7,
    }
}

fn candidate(candidate: IngestCandidate) -> IngestCandidate {
    candidate
}

fn base_candidate() -> IngestCandidate {
    IngestCandidate {
        subject_id: "desk".to_owned(),
        facet_id: "color".to_owned(),
        object_type: None,
        space: None,
        body: "颜色是黑色".to_owned(),
        subject_label: None,
        facet_label: None,
        lang: None,
        aliases: None,
    }
}

#[test]
fn alias_label_enforces_64_cap_and_control_rejection() {
    assert_eq!(MAX_ALIAS_LABEL_CHARS, 64);
    assert_eq!(alias_label_of(&json!("  桌子  ")), Some("桌子".to_owned()));
    assert_eq!(alias_label_of(&json!("   ")), None);
    assert_eq!(alias_label_of(&json!(5)), None);
    assert_eq!(alias_label_of(&json!("a\nb")), None);
    assert_eq!(alias_label_of(&json!("a\u{007f}b")), None);
    let max = "界".repeat(64);
    assert_eq!(alias_label_of(&json!(max)), Some(max));
    let over = "界".repeat(65);
    assert_eq!(alias_label_of(&json!(over)), None);
    assert!(validate_alias_surface_text(&"a".repeat(256)));
    assert!(!validate_alias_surface_text(&"a".repeat(257)));
    assert!(!validate_alias_surface_text(""));
    assert_eq!(MAX_ALIAS_TEXT_CHARS, 256);
}

#[test]
fn candidate_alias_rows_normalize_dedupe_and_bound() {
    let no_lang = candidate(IngestCandidate {
        subject_label: Some("桌子".to_owned()),
        facet_label: Some("颜色".to_owned()),
        ..base_candidate()
    });
    assert!(candidate_alias_rows(&no_lang, &context()).is_empty());

    let rows = candidate_alias_rows(
        &candidate(IngestCandidate {
            subject_label: Some("桌子".to_owned()),
            facet_label: Some("颜色".to_owned()),
            aliases: Some(vec!["色彩".to_owned()]),
            lang: Some("zh-CN".to_owned()),
            ..base_candidate()
        }),
        &context(),
    );
    let shape: Vec<(&str, &str, &str, &str)> = rows
        .iter()
        .map(|row| {
            (
                row.facet_key.as_str(),
                row.text.as_str(),
                row.kind.as_str(),
                row.status.as_str(),
            )
        })
        .collect();
    assert_eq!(
        shape,
        vec![
            ("", "桌子", "pref", "candidate"),
            ("color", "颜色", "pref", "candidate"),
            ("color", "色彩", "alt", "candidate"),
        ]
    );
    assert_eq!(rows[0].tenant_id, "t");
    assert_eq!(rows[0].subject_key, "desk");
    assert_eq!(rows[0].source_ref, "session:s@0-1");
    assert_eq!(rows[0].change_reason, "session suffix extraction");
    assert_eq!(rows[0].created_at, 7);

    let identical = candidate_alias_rows(
        &candidate(IngestCandidate {
            subject_label: Some("Desk".to_owned()),
            facet_label: Some("Color".to_owned()),
            lang: Some("en".to_owned()),
            ..base_candidate()
        }),
        &context(),
    );
    assert!(identical.is_empty());

    let dedup = candidate_alias_rows(
        &candidate(IngestCandidate {
            facet_id: "shade".to_owned(),
            aliases: Some(vec!["ＣＯＬＯＲ".to_owned(), "color".to_owned()]),
            lang: Some("en".to_owned()),
            ..base_candidate()
        }),
        &context(),
    );
    assert_eq!(
        dedup.iter().map(|row| row.normalized.as_str()).collect::<Vec<_>>(),
        vec!["color"]
    );

    let bounded = candidate_alias_rows(
        &candidate(IngestCandidate {
            subject_label: Some("桌子".to_owned()),
            facet_label: Some("颜色".to_owned()),
            aliases: Some(vec![
                "a".to_owned(),
                "b".to_owned(),
                "c".to_owned(),
                "d".to_owned(),
                "e".to_owned(),
            ]),
            lang: Some("zh-CN".to_owned()),
            ..base_candidate()
        }),
        &context(),
    );
    assert_eq!(bounded.len(), MAX_ALIAS_ROWS_PER_CANDIDATE);

    let surface = candidate_alias_rows(
        &candidate(IngestCandidate {
            facet_label: Some("ＤＥＳＫ　色".to_owned()),
            lang: Some("ja".to_owned()),
            ..base_candidate()
        }),
        &context(),
    );
    assert_eq!(surface[0].text, "ＤＥＳＫ　色");
    assert_eq!(surface[0].normalized, "desk 色");
}

struct FakeAliasStore {
    accept: bool,
    rows: Vec<AliasRecord>,
}

impl AliasWriteStore for FakeAliasStore {
    fn put_alias(&mut self, alias: &AliasRecord) -> MemoryResult<bool> {
        if self.accept {
            self.rows.push(alias.clone());
        }
        Ok(self.accept)
    }
}

#[test]
fn write_candidate_aliases_counts_only_accepted() {
    let mut accepted = FakeAliasStore {
        accept: true,
        rows: Vec::new(),
    };
    let candidate = IngestCandidate {
        facet_label: Some("颜色".to_owned()),
        lang: Some("zh-CN".to_owned()),
        ..base_candidate()
    };
    assert_eq!(
        write_candidate_aliases(&mut accepted, &candidate, &context()).unwrap(),
        1
    );
    let mut refused = FakeAliasStore {
        accept: false,
        rows: Vec::new(),
    };
    assert_eq!(
        write_candidate_aliases(&mut refused, &candidate, &context()).unwrap(),
        0
    );
    let mut store = NoopAliasVectorCache;
    assert!(store.get(&scope(), "颜色").is_none());
    cache_alias_vector(&mut store, &scope(), "Color", &[0.5]);
    assert!(!remove_alias_vector_on_retire(&mut store, &scope(), "Color"));
}

struct FakeCache {
    removed: Vec<String>,
    entries: HashMap<String, Vec<f64>>,
}

impl AliasVectorCache for FakeCache {
    fn get(&self, _scope: &Scope, alias_text: &str) -> Option<Vec<f64>> {
        self.entries.get(alias_text).cloned()
    }

    fn put(&mut self, _scope: &Scope, alias_text: &str, vector: &[f64]) {
        self.entries.insert(alias_text.to_owned(), vector.to_vec());
    }

    fn remove(&mut self, _scope: &Scope, alias_text: &str) -> bool {
        self.removed.push(alias_text.to_owned());
        self.entries.remove(alias_text).is_some()
    }
}

#[test]
fn alias_vector_call_points_record_normalized_removal() {
    let mut cache = FakeCache {
        removed: Vec::new(),
        entries: HashMap::new(),
    };
    cache_alias_vector(&mut cache, &scope(), "ＣＯＬＯＲ", &[1.0, 2.0]);
    assert_eq!(cache.get(&scope(), "color"), Some(vec![1.0, 2.0]));
    assert!(remove_alias_vector_on_retire(&mut cache, &scope(), "COLOR"));
    assert_eq!(cache.removed, vec!["color"]);
    assert!(cache.get(&scope(), "color").is_none());
}

#[test]
fn parse_alias_proposal_strict_protocol() {
    let answer = r#"{"subjectLabel":"桌子","facetLabel":"颜色","aliases":["色彩"]}"#;
    assert_eq!(
        parse_alias_proposal(answer),
        Some(AliasProposal {
            subject_label: Some("桌子".to_owned()),
            facet_label: Some("颜色".to_owned()),
            aliases: Some(vec!["色彩".to_owned()]),
        })
    );
    assert_eq!(
        parse_alias_proposal(r#"{"subjectLabel":null}"#),
        Some(AliasProposal {
            subject_label: None,
            facet_label: None,
            aliases: None,
        })
    );
    assert_eq!(
        parse_alias_proposal(r#"{"facetLabel":"颜色","aliases":["色彩","色彩"]}"#),
        Some(AliasProposal {
            subject_label: None,
            facet_label: Some("颜色".to_owned()),
            aliases: Some(vec!["色彩".to_owned()]),
        })
    );
    assert_eq!(parse_alias_proposal("not json"), None);
    assert_eq!(parse_alias_proposal("[]"), None);
    assert_eq!(parse_alias_proposal("null"), None);
    assert_eq!(
        parse_alias_proposal(r#"{"subjectLabel":"桌子","extra":1}"#),
        None
    );
    assert_eq!(parse_alias_proposal(r#"{"subjectLabel":" "}"#), None);
    assert_eq!(
        parse_alias_proposal(r#"{"subjectLabel":"桌子","facetLabel":" "}"#),
        None
    );
    assert_eq!(parse_alias_proposal(r#"{"aliases":"颜色"}"#), None);
    assert_eq!(
        parse_alias_proposal(r#"{"aliases":["a","b","c","d","e"]}"#),
        None
    );
    assert_eq!(parse_alias_proposal(r#"{"aliases":[1]}"#), None);
    assert!(valid_backfill_langs(&["zh-CN".to_owned()]));
    assert!(!valid_backfill_langs(&[]));
    assert!(!valid_backfill_langs(&["zh CN".to_owned()]));
}

fn source_entry(subject: &str, facet: &str, text: &str, object_type: Option<&str>) -> SourceEntry {
    SourceEntry {
        revision: SourceRevision {
            memory_id: "mem-1".to_owned(),
            revision_id: "rev-1".to_owned(),
            kind: RecordKind::Observation,
            subject_id: subject.to_owned(),
            facet_id: facet.to_owned(),
            object_type: object_type.map(str::to_owned),
            authority: "authoritative".to_owned(),
            observed_at: 900,
            knower: None,
            value: Some(FacetValue::Text {
                text: text.to_owned(),
            }),
            source_refs: Some(vec!["session:1".to_owned()]),
            allowed_uses: None,
            forbidden_uses: None,
            valid_from: None,
            valid_to: None,
            expires_at: None,
        },
        aliases: None,
    }
}

struct FakeBackfillStore {
    entries: Vec<SourceEntry>,
    aliases: Vec<AliasRecord>,
    writes: Vec<AliasRecord>,
    refuse_writes: bool,
    list_error: bool,
}

impl AliasBackfillStore for FakeBackfillStore {
    fn list_active(&self, _scope: &Scope, limit: usize) -> MemoryResult<Vec<SourceEntry>> {
        if self.list_error {
            return Err(MemoryError::store_quarantined("refused"));
        }
        Ok(self.entries.iter().take(limit).cloned().collect())
    }

    fn list_aliases(
        &self,
        _scope: &Scope,
        _subject_key: &str,
        _facet_key: &str,
    ) -> MemoryResult<Vec<AliasRecord>> {
        Ok(self.aliases.clone())
    }

    fn put_alias(&mut self, alias: &AliasRecord) -> MemoryResult<bool> {
        if self.refuse_writes {
            return Ok(false);
        }
        self.writes.push(alias.clone());
        Ok(true)
    }
}

fn alias_row(lang: &str) -> AliasRecord {
    AliasRecord {
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
        subject_key: "desk".to_owned(),
        facet_key: "color".to_owned(),
        text: "颜色".to_owned(),
        lang: lang.to_owned(),
        kind: AliasKind::Pref,
        normalized: "颜色".to_owned(),
        source_ref: "seq-1".to_owned(),
        change_reason: "extracted".to_owned(),
        status: AliasStatus::Active,
        created_at: 1,
        retired_at: None,
    }
}

#[test]
fn backfill_facet_aliases_writes_candidate_rows_and_counts_failures() {
    let answer = r#"{"subjectLabel":"桌子","facetLabel":"颜色","aliases":["色彩"]}"#;
    let completion = |_prompt: &str| Ok(answer.to_owned());
    let mut store = FakeBackfillStore {
        entries: vec![source_entry("desk", "color", "The desk is black.", None)],
        aliases: Vec::new(),
        writes: Vec::new(),
        refuse_writes: false,
        list_error: false,
    };
    let input = AliasBackfillInput {
        scope: scope(),
        langs: vec!["zh-CN".to_owned()],
        limit: 10,
        model: "fake-model".to_owned(),
        completion: &completion,
        now: 7,
    };
    let outcome = backfill_facet_aliases(&mut store, &input).unwrap();
    assert_eq!(
        outcome,
        AliasBackfillOutcome {
            examined: 1,
            proposed: 3,
            skipped: 0,
            failed: 0,
        }
    );
    assert_eq!(store.writes.len(), 3);
    assert_eq!(store.writes[0].facet_key, "");
    assert_eq!(store.writes[0].kind, AliasKind::Pref);
    assert_eq!(store.writes[0].status, AliasStatus::Candidate);
    assert_eq!(store.writes[0].source_ref, "alias-backfill:fake-model");
    assert_eq!(store.writes[0].change_reason, ALIAS_BACKFILL_REASON);
    assert_eq!(store.writes[0].created_at, 7);

    let mut already_named = FakeBackfillStore {
        entries: vec![source_entry("desk", "color", "black", None)],
        aliases: vec![alias_row("zh-CN")],
        writes: Vec::new(),
        refuse_writes: false,
        list_error: false,
    };
    let outcome = backfill_facet_aliases(&mut already_named, &input).unwrap();
    assert_eq!(outcome.proposed, 0);
    assert_eq!(outcome.skipped, 1);
    assert!(already_named.writes.is_empty());

    let mut two_langs = FakeBackfillStore {
        entries: vec![source_entry("desk", "color", "black", None)],
        aliases: vec![alias_row("zh-CN")],
        writes: Vec::new(),
        refuse_writes: false,
        list_error: false,
    };
    let input_two = AliasBackfillInput {
        scope: scope(),
        langs: vec!["zh-CN".to_owned(), "en".to_owned()],
        limit: 10,
        model: "fake-model".to_owned(),
        completion: &completion,
        now: 7,
    };
    let outcome = backfill_facet_aliases(&mut two_langs, &input_two).unwrap();
    assert_eq!(outcome.proposed, 3);
    assert_eq!(outcome.skipped, 1);

    let null_completion = |_p: &str| Ok(r#"{"subjectLabel":null}"#.to_owned());
    let mut null_store = FakeBackfillStore {
        entries: vec![source_entry("desk", "color", "black", None)],
        aliases: Vec::new(),
        writes: Vec::new(),
        refuse_writes: false,
        list_error: false,
    };
    let null_input = AliasBackfillInput {
        scope: scope(),
        langs: vec!["zh-CN".to_owned()],
        limit: 10,
        model: "m".to_owned(),
        completion: &null_completion,
        now: 7,
    };
    let outcome = backfill_facet_aliases(&mut null_store, &null_input).unwrap();
    assert_eq!(outcome.skipped, 1);
    assert_eq!(outcome.failed, 0);

    let broken_completion = |_p: &str| Ok("not json".to_owned());
    let mut broken_store = FakeBackfillStore {
        entries: vec![
            source_entry("desk", "color", "black", None),
            source_entry("desk", "color", "black", None),
        ],
        aliases: Vec::new(),
        writes: Vec::new(),
        refuse_writes: false,
        list_error: false,
    };
    let broken_input = AliasBackfillInput {
        scope: scope(),
        langs: vec!["zh-CN".to_owned()],
        limit: 10,
        model: "m".to_owned(),
        completion: &broken_completion,
        now: 7,
    };
    let outcome = backfill_facet_aliases(&mut broken_store, &broken_input).unwrap();
    assert_eq!(outcome.failed, 2);
    assert_eq!(outcome.proposed, 0);

    let error_completion = |_p: &str| Err(MemoryError::disabled("down"));
    let mut error_store = FakeBackfillStore {
        entries: vec![source_entry("desk", "color", "black", None)],
        aliases: Vec::new(),
        writes: Vec::new(),
        refuse_writes: false,
        list_error: false,
    };
    let error_input = AliasBackfillInput {
        scope: scope(),
        langs: vec!["zh-CN".to_owned()],
        limit: 10,
        model: "m".to_owned(),
        completion: &error_completion,
        now: 7,
    };
    let outcome = backfill_facet_aliases(&mut error_store, &error_input).unwrap();
    assert_eq!(outcome.failed, 1);

    let mut refused_store = FakeBackfillStore {
        entries: vec![source_entry("desk", "color", "black", None)],
        aliases: Vec::new(),
        writes: Vec::new(),
        refuse_writes: true,
        list_error: false,
    };
    let outcome = backfill_facet_aliases(&mut refused_store, &input).unwrap();
    assert_eq!(outcome.proposed, 0);
    assert_eq!(outcome.skipped, 1);
    assert!(refused_store.writes.is_empty());

    let mut limited_store = FakeBackfillStore {
        entries: vec![
            source_entry("desk", "color", "black", None),
            source_entry("desk", "color", "black", None),
        ],
        aliases: Vec::new(),
        writes: Vec::new(),
        refuse_writes: false,
        list_error: false,
    };
    let limit_input = AliasBackfillInput {
        scope: scope(),
        langs: vec!["zh-CN".to_owned()],
        limit: 1,
        model: "m".to_owned(),
        completion: &completion,
        now: 7,
    };
    assert_eq!(backfill_facet_aliases(&mut limited_store, &limit_input).unwrap().examined, 1);

    let mut error_store_list = FakeBackfillStore {
        entries: Vec::new(),
        aliases: Vec::new(),
        writes: Vec::new(),
        refuse_writes: false,
        list_error: true,
    };
    assert_eq!(
        backfill_facet_aliases(&mut error_store_list, &input).unwrap_err().code(),
        MemoryErrorCode::StoreQuarantined
    );
}

#[test]
fn candidate_text_key_and_duplicate_clusters() {
    let text_value = FacetValue::Text {
        text: "  The  Desk\tis Black. ".to_owned(),
    };
    assert_eq!(candidate_text(&text_value), "the desk is black.");
    assert_eq!(
        candidate_key("desk", "color", &text_value),
        "desk\u{0000}color\u{0000}the desk is black."
    );
    assert_eq!(
        candidate_text(&FacetValue::Number {
            number: 1.25,
            unit: "m".to_owned(),
        }),
        "{\"number\":1.25,\"type\":\"number\",\"unit\":\"m\"}"
    );

    let known = vec!["The desk is black.".to_owned()];
    assert!(duplicate("the   desk is black.", &known, false, 0.0));
    assert!(!duplicate("the desk is white.", &known, false, 0.0));
    assert!(duplicate("the desk is black", &known, true, 0.9));
    let score = similarity("今天对面邻居的狗叫了", "今天对面邻居的狗");
    assert!(score > 0.5 && score <= 1.0);
    assert_eq!(similarity("", "abc"), 0.0);

    let facts = vec![
        DuplicateFact {
            memory_id: "mem-b".to_owned(),
            status: "candidate".to_owned(),
            subject_id: "desk".to_owned(),
            facet_id: "color".to_owned(),
            kind: Some("observation".to_owned()),
            value: json!({"type":"text","text":"The desk is black."}),
            source_refs: vec!["s1".to_owned()],
            observed_at: 200,
        },
        DuplicateFact {
            memory_id: "mem-a".to_owned(),
            status: "active".to_owned(),
            subject_id: "desk".to_owned(),
            facet_id: "color".to_owned(),
            kind: Some("observation".to_owned()),
            value: json!({"type":"text","text":"the desk is black."}),
            source_refs: vec!["s1".to_owned()],
            observed_at: 100,
        },
        DuplicateFact {
            memory_id: "mem-c".to_owned(),
            status: "active".to_owned(),
            subject_id: "desk".to_owned(),
            facet_id: "color".to_owned(),
            kind: Some("observation".to_owned()),
            value: json!({"type":"text","text":"the desk is white."}),
            source_refs: vec!["s1".to_owned()],
            observed_at: 50,
        },
    ];
    let clusters = find_duplicate_clusters(
        &facts,
        &DuplicateClusterOptions {
            similarity: 0.9,
            max_clusters: 5,
        },
    );
    assert_eq!(clusters.len(), 1);
    assert_eq!(clusters[0].canonical_memory_id, "mem-a");
    assert_eq!(clusters[0].reason, "exact");
    assert_eq!(clusters[0].members.len(), 2);
    assert_eq!(
        find_duplicate_clusters(
            &facts,
            &DuplicateClusterOptions {
                similarity: 0.9,
                max_clusters: 0,
            }
        )
        .len(),
        0
    );
    // score kind is excluded from duplicate clustering.
    let score_fact = DuplicateFact {
        kind: Some("score".to_owned()),
        ..facts[0].clone()
    };
    assert!(find_duplicate_clusters(
        &[score_fact.clone(), DuplicateFact { memory_id: "mem-z".to_owned(), ..score_fact }],
        &DuplicateClusterOptions {
            similarity: 0.5,
            max_clusters: 5,
        }
    )
    .is_empty());
    // Unused imports kept referenced for clarity of test surface.
    let _ = UsePurpose::Recall;
}
