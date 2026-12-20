// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
use dao_core::cold::{
    MAX_DOCUMENT_TEXT_CHARS, MAX_TOKEN_CHARS, SessionDocumentInput, SourceRevision, SourceValue,
    is_han, truncate_text, scan_ascii_tokens, tokenize,
};
use dao_core::cold::bm25::Bm25Index;
use dao_core::cold::contracts::{ColdDocType, ColdDocument, ColdReview, ColdRootStatus, ColdScope, ColdState};
use dao_core::cold::documents::{memory_document, session_document};
use serde_json::json;

#[test]
fn tokenize_lowercases_and_splits_latin_and_digits() {
    assert_eq!(
        tokenize("Dog barked, again! 42", 512),
        vec!["dog", "barked", "again", "42"]
    );
}

#[test]
fn tokenize_emits_cjk_unigrams_and_bigrams() {
    assert_eq!(
        tokenize("桌子是黑色的", 512),
        vec![
            "桌", "子", "是", "黑", "色", "的", "桌子", "子是", "是黑", "黑色", "色的"
        ]
    );
}

#[test]
fn tokenize_drops_controls_punctuation_and_blank_input() {
    assert!(tokenize("  \n\t<>[]  ", 512).is_empty());
}

#[test]
fn tokenize_respects_the_token_budget() {
    assert!(tokenize("black desk", 0).is_empty());
    assert_eq!(tokenize("桌子是黑色的", 2), vec!["桌", "子"]);
    assert_eq!(tokenize("alpha beta gamma", 2), vec!["alpha", "beta"]);
    assert_eq!(tokenize("alpha123", 1), vec!["alpha123"]);
}

#[test]
fn tokenize_bounds_each_token_and_the_token_count() {
    let tokens = tokenize(&"a".repeat(500), 200);
    assert!(tokens.len() <= 200);
    assert!(tokens.iter().all(|token| token.encode_utf16().count() <= MAX_TOKEN_CHARS));
}

#[test]
fn tokenize_folds_fullwidth_and_combining_characters() {
    assert_eq!(tokenize("Ｄｅｓｋ 42", 512), vec!["desk", "42"]);
    assert_eq!(tokenize("Cafe\u{0301}", 512), vec!["café"]);
}

#[test]
fn tokenize_matches_unicode_17_han_boundaries() {
    // Boundary code points from Unicode 17.0 Script=Han (see HAN_RANGES).
    // All must satisfy the shared Han predicate; L/N ideographs tokenize as
    // CJK unigrams, while marks/radicals only affect is_han directly.
    for ch in [
        '\u{2EBF0}',
        '\u{2EE5D}',
        '\u{16FE2}',
        '\u{16FE3}',
        '\u{16FF0}',
        '\u{16FF6}',
        '\u{323B0}',
        '\u{33479}',
        '\u{2F00}',
        '\u{2FD5}',
    ] {
        assert!(is_han(ch), "U+{:X} must be Han", ch as u32);
    }
    for ch in ['\u{2EBF0}', '\u{2EE5D}', '\u{16FE3}', '\u{323B0}', '\u{33479}'] {
        let text = ch.to_string();
        assert_eq!(tokenize(&text, 512), vec![text.clone()], "U+{:X}", ch as u32);
    }
    for ch in ['\u{2EBEF}', '\u{2EE5E}', '\u{3347A}', '\u{16FE1}', '\u{16FF7}', '\u{FA6E}'] {
        assert!(!is_han(ch), "U+{:X} must not be Han", ch as u32);
    }
    // CJK unigrams + bigrams on the new extension code points.
    let pair = "\u{323B0}\u{323B1}";
    assert_eq!(
        tokenize(pair, 512),
        vec!["\u{323B0}", "\u{323B1}", "\u{323B0}\u{323B1}"]
    );
}

#[test]
fn tokenize_ascii_fast_path_matches_reference_cases() {
    let cases = [
        "Dog barked, AGAIN! 42 desk",
        "UPPER lower MiXeD",
        "12 003 9a a9",
        "a_b-c.d/e:f;g",
        "  leading\tand\ntrailing  ",
        "___ --- ...",
        "v1.2.3-beta",
        "one two three four five",
    ];
    for text in cases {
        for max in [0usize, 1, 2, 3, 64, 512] {
            let expected: Vec<String> = if max == 0 {
                Vec::new()
            } else {
                let mut out = Vec::new();
                let normalized = text.nfkc_test_lower();
                for word in normalized.split(|ch: char| !ch.is_alphanumeric()) {
                    if word.is_empty() {
                        continue;
                    }
                    out.push(word.chars().take(64).collect::<String>());
                    if out.len() >= max {
                        break;
                    }
                }
                out
            };
            assert_eq!(tokenize(text, max), expected, "text={text} max={max}");
        }
    }
}

trait TestNormalize {
    fn nfkc_test_lower(&self) -> String;
}

impl TestNormalize for str {
    fn nfkc_test_lower(&self) -> String {
        self.to_lowercase()
    }
}

#[test]
fn scan_ascii_tokens_matches_tokenize_and_accepts_ellipsis() {
    let cases = [
        "Dog barked, AGAIN! 42 desk",
        "black desk…",
        "abc…def",
        "…leading",
        "one two three four five",
    ];
    for text in cases {
        for max in [0usize, 1, 2, 3, 64, 512] {
            let mut ranges = Vec::new();
            let scanned = scan_ascii_tokens(text, max, &mut |source, start, end| {
                ranges.push(source[start..end].to_owned());
            });
            assert!(scanned, "text={text}");
            let expected = tokenize(text, max);
            assert_eq!(ranges, expected, "text={text} max={max}");
        }
    }
    let mut ranges = Vec::new();
    let scanned = scan_ascii_tokens("桌子 black 42", 512, &mut |source, start, end| {
        ranges.push(source[start..end].to_owned());
    });
    assert!(!scanned);
    assert!(ranges.is_empty());
}

fn indexed(pairs: &[(&str, &str)]) -> Bm25Index {
    let mut index = Bm25Index::new();
    for (key, text) in pairs {
        index.add(dao_core::cold::IndexDocument {
            key: (*key).to_owned(),
            text: (*text).to_owned(),
        });
    }
    index
}

#[test]
fn bm25_ranks_more_query_terms_first_and_breaks_ties_by_key() {
    let index = indexed(&[("a", "black wooden desk"), ("b", "black chair")]);
    let keys: Vec<String> = index.search("black desk", 2).into_iter().map(|hit| hit.key).collect();
    assert_eq!(keys, vec!["a", "b"]);

    let forward = indexed(&[("a", "same"), ("b", "same")]);
    let backward = indexed(&[("b", "same"), ("a", "same")]);
    for index in [forward, backward] {
        let keys: Vec<String> = index.search("same", 2).into_iter().map(|hit| hit.key).collect();
        assert_eq!(keys, vec!["a", "b"]);
    }
}

#[test]
fn bm25_handles_empty_queries_limits_and_missing_terms() {
    let empty = Bm25Index::new();
    assert!(empty.search("desk", 1).is_empty());
    let index = indexed(&[("a", "desk"), ("b", "desk")]);
    assert!(index.search("   ", 10).is_empty());
    assert!(index.search("desk", 0).is_empty());
    let hits = indexed(&[("a", "desk desk chair")]).search("desk missing", 10);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].key, "a");
}

#[test]
fn bm25_removes_replaces_and_keeps_shared_terms() {
    let mut index = indexed(&[("a", "desk"), ("b", "desk")]);
    index.remove("a");
    let keys: Vec<String> = index.search("desk", 10).into_iter().map(|hit| hit.key).collect();
    assert_eq!(keys, vec!["b"]);
    index.remove("a");
    index.remove("b");
    assert!(index.search("desk", 10).is_empty());
    index.add(dao_core::cold::IndexDocument {
        key: "a".to_owned(),
        text: "chair".to_owned(),
    });
    let keys: Vec<String> = index.search("chair", 10).into_iter().map(|hit| hit.key).collect();
    assert_eq!(keys, vec!["a"]);
    assert_eq!(index.size(), 1);
}

#[test]
fn bm25_indexes_cjk_and_grows_past_dictionary_initial_capacity() {
    let mut index = indexed(&[("cjk", "桌子是黑色的"), ("latin", "black desk")]);
    let keys: Vec<String> = index.search("桌子是黑色的", 10).into_iter().map(|hit| hit.key).collect();
    assert_eq!(keys, vec!["cjk"]);
    index.add(dao_core::cold::IndexDocument {
        key: "cjk".to_owned(),
        text: "green chair".to_owned(),
    });
    assert!(index.search("桌子", 10).is_empty());
    let keys: Vec<String> = index.search("green", 10).into_iter().map(|hit| hit.key).collect();
    assert_eq!(keys, vec!["cjk"]);

    let shared = indexed(&[("first", "桌子是黑色的"), ("second", "桌子桌子")]);
    let mut keys: Vec<String> = shared.search("桌子", 10).into_iter().map(|hit| hit.key).collect();
    keys.sort();
    assert_eq!(keys, vec!["first", "second"]);

    let colliding = indexed(&[("short", "2pg"), ("long", "oszwx"), ("first", "7yqu"), ("second", "e6ji")]);
    for (query, key) in [("2pg", "short"), ("oszwx", "long"), ("7yqu", "first"), ("e6ji", "second")] {
        let keys: Vec<String> = colliding.search(query, 10).into_iter().map(|hit| hit.key).collect();
        assert_eq!(keys, vec![key]);
    }
    let words: Vec<String> = (0..800).map(|position| format!("w{position}")).collect();
    let mut grown = Bm25Index::new();
    grown.add(dao_core::cold::IndexDocument {
        key: "first".to_owned(),
        text: words[..400].join(" "),
    });
    grown.add(dao_core::cold::IndexDocument {
        key: "second".to_owned(),
        text: words[400..].join(" "),
    });
    let keys: Vec<String> = grown.search("w0", 10).into_iter().map(|hit| hit.key).collect();
    assert_eq!(keys, vec!["first"]);
    let keys: Vec<String> = grown.search("w799", 10).into_iter().map(|hit| hit.key).collect();
    assert_eq!(keys, vec!["second"]);
}

fn valid_document() -> serde_json::Value {
    json!({
        "docKey": "mem:r1",
        "docType": "memory",
        "tenantId": "t",
        "workspaceId": "w",
        "ownerId": "o",
        "text": "black desk",
        "termsVersion": 1,
        "generation": 2,
        "recordedAt": 10,
        "memoryId": "m1",
        "revisionId": "r1",
        "rootStatus": "active",
        "kind": "observation",
        "authority": "authoritative",
        "subjectId": "desk",
        "facetId": "color",
        "observedAt": 5,
        "sourceRefs": ["session:s1#0"],
        "relationRefs": ["r0"],
        "sessionId": "s1",
        "seq": 0,
        "eventType": "user/message",
        "eventTime": 6,
        "contentHash": "h1",
        "memoryRefs": ["mem:r2"]
    })
}

#[test]
fn cold_document_contract_accepts_full_and_minimal_and_rejects_violations() {
    let full = valid_document();
    let parsed = ColdDocument::from_json(&full).expect("full document");
    assert_eq!(parsed.doc_key, "mem:r1");
    assert_eq!(parsed.root_status, Some(ColdRootStatus::Active));
    assert_eq!(parsed.to_json()["docKey"], "mem:r1");

    let minimal = json!({
        "docKey": "evt:s1:0", "docType": "session", "tenantId": "t", "workspaceId": "w",
        "ownerId": "o", "text": "", "termsVersion": 1, "generation": 0, "recordedAt": 0,
        "unknown": "ignored"
    });
    assert!(ColdDocument::from_json(&minimal).is_ok());

    for bad in [json!(null), json!("document"), json!(7), json!([])] {
        assert!(ColdDocument::from_json(&bad).is_err());
    }
    for field in ["docKey", "tenantId", "workspaceId", "ownerId"] {
        let mut empty = valid_document();
        empty[field] = json!("");
        assert!(ColdDocument::from_json(&empty).is_err(), "{field} empty");
        let mut typed = valid_document();
        typed[field] = json!(1);
        assert!(ColdDocument::from_json(&typed).is_err(), "{field} typed");
        let mut missing = valid_document();
        missing.as_object_mut().unwrap().remove(field);
        assert!(ColdDocument::from_json(&missing).is_err(), "{field} missing");
    }
    for (field, value) in [
        ("docType", json!("note")),
        ("text", json!(1)),
        ("termsVersion", json!(0)),
        ("termsVersion", json!(1.5)),
        ("generation", json!(-1)),
        ("recordedAt", json!(1.5)),
        ("rootStatus", json!("archived")),
        ("memoryId", json!(1)),
        ("observedAt", json!(-1)),
        ("seq", json!(1.5)),
        ("sourceRefs", json!("session:s1#0")),
        ("relationRefs", json!(["ok", 1])),
    ] {
        let mut bad = valid_document();
        bad[field] = value;
        assert!(ColdDocument::from_json(&bad).is_err(), "{field}");
    }
    let mut missing = valid_document();
    missing.as_object_mut().unwrap().remove("docType");
    assert!(ColdDocument::from_json(&missing).is_err());
}

#[test]
fn cold_review_and_state_contracts_validate() {
    let review = json!({
        "reviewId": "r-a", "docKey": "mem:r1", "score": 0.5, "state": "pending",
        "createdAt": 1, "attempt": 0
    });
    let parsed = ColdReview::from_json(&review).expect("review");
    assert_eq!(parsed.review_id, "r-a");
    let mut bad_state = review.clone();
    bad_state["state"] = json!("paused");
    assert!(ColdReview::from_json(&bad_state).is_err());
    let mut long_error = review.clone();
    long_error["error"] = json!("x".repeat(513));
    assert!(ColdReview::from_json(&long_error).is_err());

    let state = json!({
        "id": "singleton", "lastRecordedAt": 10, "lastRevisionId": "r1",
        "generation": 1, "builtAt": 2, "docCount": 3, "lastReconcileAt": 4
    });
    let parsed = ColdState::from_json(&state).expect("state");
    assert_eq!(parsed.doc_count, 3);
    let mut bad_id = state.clone();
    bad_id["id"] = json!("other");
    assert!(ColdState::from_json(&bad_id).is_err());
    let mut negative = state.clone();
    negative["docCount"] = json!(-1);
    assert!(ColdState::from_json(&negative).is_err());
}

fn sample_scope() -> ColdScope {
    ColdScope::new("t", "w", "o")
}

fn sample_revision() -> SourceRevision {
    SourceRevision {
        memory_id: "mem-desk".to_owned(),
        revision_id: "rev-1".to_owned(),
        kind: "observation".to_owned(),
        authority: "authoritative".to_owned(),
        subject_id: "desk".to_owned(),
        facet_id: "color".to_owned(),
        object_type: None,
        value: SourceValue::text("black"),
        change_reason: "user said so".to_owned(),
        source_refs: vec!["session:s#0".to_owned()],
        relation_refs: None,
        observed_at: 10,
        recorded_at: 20,
    }
}

#[test]
fn memory_document_builds_bounded_docs_and_renders_value_shapes() {
    let scope = sample_scope();
    let doc = memory_document(&scope, ColdRootStatus::Active, &sample_revision(), None, &[]);
    assert_eq!(doc.doc_key, "mem:rev-1");
    assert_eq!(doc.doc_type, ColdDocType::Memory);
    assert!(doc.text.contains("black"));
    assert!(doc.text.contains("desk.color"));
    assert_eq!(doc.generation, 1);
    assert_eq!(doc.terms_version, 1);
    assert_eq!(doc.root_status, Some(ColdRootStatus::Active));

    let shapes = [
        (SourceValue::number(Some(3.0), Some("kg".to_owned())), "s.f 3 kg r"),
        (SourceValue::number(None, None), "s.f r"),
        (SourceValue::boolean(Some(true)), "s.f true r"),
        (SourceValue::boolean(Some(false)), "s.f false r"),
        (SourceValue::boolean(None), "s.f false r"),
        (SourceValue::enum_value("on"), "s.f on r"),
        (
            SourceValue::enum_value(""),
            "s.f r",
        ),
        (
            SourceValue::reference(Some("mem:2".to_owned())),
            "s.f ref:mem:2 r",
        ),
        (SourceValue::reference(None), "s.f ref: r"),
        (SourceValue::text(""), "s.f r"),
        (SourceValue::unknown("future-shape"), "s.f r"),
    ];
    for (value, expected) in shapes {
        let mut revision = sample_revision();
        revision.subject_id = "s".to_owned();
        revision.facet_id = "f".to_owned();
        revision.change_reason = "r".to_owned();
        revision.value = value;
        let doc = memory_document(&scope, ColdRootStatus::Active, &revision, None, &[]);
        assert_eq!(doc.text, expected);
    }
}

#[test]
fn memory_document_folds_markers_bounds_labels_and_appends_names() {
    let scope = sample_scope();
    let mut revision = sample_revision();
    revision.subject_id = "<desk>".to_owned();
    revision.facet_id = "co[lo]r".to_owned();
    revision.value = SourceValue::text("  black\t\n wooden  desk  ");
    revision.change_reason = "user\u{0000} said\nso".to_owned();
    let doc = memory_document(&scope, ColdRootStatus::Active, &revision, None, &[]);
    assert_eq!(doc.text, "desk.co lo r black wooden desk user said so");

    let mut unicode = sample_revision();
    unicode.subject_id = "s".to_owned();
    unicode.facet_id = "f".to_owned();
    unicode.value = SourceValue::text("a\u{00a0}\u{3000}b\u{007f}");
    unicode.change_reason = "r".to_owned();
    let doc = memory_document(&scope, ColdRootStatus::Active, &unicode, None, &[]);
    assert_eq!(doc.text, "s.f a b r");

    let mut long = sample_revision();
    long.subject_id = "s".repeat(100);
    long.facet_id = "f".to_owned();
    long.value = SourceValue::text("v");
    long.change_reason = "r".to_owned();
    let doc = memory_document(&scope, ColdRootStatus::Active, &long, None, &[]);
    assert_eq!(doc.text, format!("{}.f v r", "s".repeat(63) + "…"));

    let mut cjk = sample_revision();
    cjk.subject_id = "桌子".to_owned();
    cjk.facet_id = "颜色".to_owned();
    cjk.value = SourceValue::text("<黑>色 木桌");
    cjk.change_reason = "观察".to_owned();
    let doc = memory_document(&scope, ColdRootStatus::Active, &cjk, None, &[]);
    assert_eq!(doc.text, "桌子.颜色 黑 色 木桌 观察");

    let mut revision = sample_revision();
    revision.value = SourceValue::text("black");
    let with_names = memory_document(
        &scope,
        ColdRootStatus::Active,
        &revision,
        Some(7),
        &["桌子".to_owned(), "颜色".to_owned(), "桌子".to_owned()],
    );
    assert!(with_names.text.contains("桌子"));
    assert!(with_names.text.contains("颜色"));
    assert_eq!(with_names.text.matches("桌子").count(), 1);
    assert_eq!(with_names.generation, 7);
    assert_eq!(with_names.relation_refs, None);

    let long_text = "a".repeat(5000);
    let mut revision = sample_revision();
    revision.value = SourceValue::text(format!("<x>\n{long_text}"));
    let doc = memory_document(&scope, ColdRootStatus::Active, &revision, None, &[]);
    assert!(!doc.text.contains("<x>"));
    assert_eq!(doc.text.encode_utf16().count(), MAX_DOCUMENT_TEXT_CHARS);
    assert!(doc.text.ends_with('…'));
}

#[test]
fn session_document_and_truncate_text_match_utf16_rules() {
    let scope = sample_scope();
    let doc = session_document(SessionDocumentInput {
        scope: &scope,
        session_id: "sess-1",
        seq: 4,
        event_type: "message",
        event_time: 30,
        text: &format!("<b>hello</b>\n{}", "b".repeat(2000)),
        content_hash: "hash-1",
        memory_refs: &["mem-desk".to_owned()],
        generation: None,
    });
    assert_eq!(doc.doc_key, "evt:sess-1:4");
    assert_eq!(doc.doc_type, ColdDocType::Session);
    assert!(!doc.text.contains("<b>"));
    assert_eq!(doc.text.encode_utf16().count(), MAX_DOCUMENT_TEXT_CHARS);
    assert!(doc.text.ends_with('…'));
    assert_eq!(doc.content_hash.as_deref(), Some("hash-1"));
    assert_eq!(doc.memory_refs, Some(vec!["mem-desk".to_owned()]));

    assert_eq!(truncate_text("black desk", MAX_DOCUMENT_TEXT_CHARS), "black desk");
    let long = truncate_text(&"a".repeat(2000), MAX_DOCUMENT_TEXT_CHARS);
    assert_eq!(long.encode_utf16().count(), MAX_DOCUMENT_TEXT_CHARS);
    assert!(long.ends_with('…'));

    let emoji = truncate_text(&"😀".repeat(300), MAX_DOCUMENT_TEXT_CHARS);
    assert_eq!(emoji, "😀".repeat(300));
    let cut_emoji = truncate_text(&"😀".repeat(600), MAX_DOCUMENT_TEXT_CHARS);
    assert_eq!(cut_emoji, format!("{}…", "😀".repeat(MAX_DOCUMENT_TEXT_CHARS - 1)));
    let han = truncate_text(&"汉字".repeat(600), MAX_DOCUMENT_TEXT_CHARS);
    assert_eq!(han, format!("{}…", "汉字".repeat(255) + "汉"));
}
