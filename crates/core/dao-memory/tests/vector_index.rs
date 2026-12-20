// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod common;

use std::fs;

use common::{TempDir, fixture_path};
use dao_core::ledger::Scope;
use dao_memory::*;

fn scope(tenant: &str, workspace: &str, owner: &str) -> Scope {
    Scope {
        tenant_id: tenant.to_owned(),
        workspace_id: workspace.to_owned(),
        owner_id: owner.to_owned(),
    }
}

fn primary() -> Scope {
    scope("t", "w", "o")
}

fn other() -> Scope {
    scope("t2", "w2", "o2")
}

fn fixture_scope() -> Scope {
    scope("tenant-synth-001", "workspace-synth-001", "owner-synth-001")
}

#[test]
fn scope_key_matches_reference_json() {
    assert_eq!(scope_key(&primary()), r#"["t","w","o"]"#);
    assert_eq!(
        scope_key(&fixture_scope()),
        r#"["tenant-synth-001","workspace-synth-001","owner-synth-001"]"#
    );
}

#[test]
fn cosine_similarity_handles_vectors_and_malformed_input() {
    assert!((cosine_similarity(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-12);
    assert!(cosine_similarity(&[1.0, 0.0], &[0.0, 1.0]).abs() < 1e-12);
    assert_eq!(cosine_similarity(&[0.0, 0.0], &[1.0, 0.0]), 0.0);
    assert_eq!(cosine_similarity(&[], &[]), 0.0);
    assert_eq!(cosine_similarity(&[1.0], &[1.0, 0.0]), 0.0);
    assert_eq!(cosine_similarity(&[f64::NAN, 1.0], &[1.0, 0.0]), 0.0);
}

#[test]
fn persists_reloads_and_searches_by_cosine_within_one_scope() {
    let dir = TempDir::new("vector-basic");
    let path = dir.path.join("nested").join("vectors.json");
    let mut index = VectorIndex::new(&path, "model-a", None);
    assert_eq!(index.size(), 0);
    assert!(index.put(&primary(), "m1", "r1", &[1.0, 0.0]));
    assert!(index.put(&primary(), "m2", "r2", &[0.0, 1.0]));
    assert!(index.put(&primary(), "m0", "r0", &[0.0, 0.0]));
    assert_eq!(index.get(&primary(), "r1"), Some(&[1.0, 0.0][..]));
    assert_eq!(index.get(&other(), "r1"), None);
    assert_eq!(
        index.search(&primary(), &[1.0, 0.0], 3),
        vec![
            VectorIndexHit {
                memory_id: "m1".to_owned(),
                revision_id: "r1".to_owned(),
                score: 1.0,
            },
            VectorIndexHit {
                memory_id: "m2".to_owned(),
                revision_id: "r2".to_owned(),
                score: 0.0,
            },
            VectorIndexHit {
                memory_id: "m0".to_owned(),
                revision_id: "r0".to_owned(),
                score: 0.0,
            },
        ]
    );
    assert!(index.search(&other(), &[1.0, 0.0], 2).is_empty());
    assert!(index.search(&primary(), &[], 2).is_empty());
    assert!(index.search(&primary(), &[1.0, 0.0], 0).is_empty());
    assert!(index.search(&primary(), &[1.0], 2).is_empty());

    let reloaded = VectorIndex::new(&path, "model-a", None);
    assert_eq!(reloaded.size(), 3);
    assert_eq!(reloaded.get(&primary(), "r2"), Some(&[0.0, 1.0][..]));
    let raw = fs::read_to_string(&path).expect("read file");
    let parsed: serde_json::Value = serde_json::from_str(&raw).expect("json");
    assert_eq!(parsed["version"], 2);
    assert_eq!(parsed["model"], "model-a");
    assert!(parsed["dimensions"].is_null());
}

#[test]
fn removes_every_vector_of_one_memory_in_one_scope_and_persists() {
    let dir = TempDir::new("vector-remove");
    let path = dir.path.join("vectors.json");
    let mut index = VectorIndex::new(&path, "model-a", None);
    index.put(&primary(), "m1", "r1", &[1.0, 0.0]);
    index.put(&primary(), "m1", "r2", &[0.0, 1.0]);
    index.put(&primary(), "m2", "r3", &[1.0, 0.0]);
    index.put(&other(), "m1", "r4", &[1.0, 0.0]);
    assert_eq!(index.remove_memory(&primary(), "m1"), 2);
    assert_eq!(index.remove_memory(&primary(), "missing"), 0);
    assert_eq!(index.size(), 2);
    assert_eq!(
        VectorIndex::new(&path, "model-a", None).search(&primary(), &[1.0, 0.0], 3),
        vec![VectorIndexHit {
            memory_id: "m2".to_owned(),
            revision_id: "r3".to_owned(),
            score: 1.0,
        }]
    );
    assert_eq!(
        VectorIndex::new(&path, "model-a", None).search(&other(), &[1.0, 0.0], 1),
        vec![VectorIndexHit {
            memory_id: "m1".to_owned(),
            revision_id: "r4".to_owned(),
            score: 1.0,
        }]
    );
}

#[test]
fn treats_one_file_as_one_vector_space_and_rebuilds_for_another_model_or_length() {
    let dir = TempDir::new("vector-space");
    let path = dir.path.join("vectors.json");
    let mut index = VectorIndex::new(&path, "model-a", Some(2));
    index.put(&primary(), "m1", "r1", &[1.0, 0.0]);
    assert_eq!(VectorIndex::new(&path, "model-b", Some(2)).size(), 0);
    assert_eq!(VectorIndex::new(&path, "model-a", Some(3)).size(), 0);

    let mut replacement = VectorIndex::new(&path, "model-b", Some(2));
    replacement.put(&primary(), "m2", "r2", &[0.0, 1.0]);
    assert_eq!(VectorIndex::new(&path, "model-a", Some(2)).size(), 0);
    assert_eq!(
        VectorIndex::new(&path, "model-b", Some(2)).search(&primary(), &[0.0, 1.0], 1),
        vec![VectorIndexHit {
            memory_id: "m2".to_owned(),
            revision_id: "r2".to_owned(),
            score: 1.0,
        }]
    );
}

#[test]
fn upgrades_legacy_v1_entries_for_this_space_and_drops_other_entries() {
    let dir = TempDir::new("vector-legacy");
    let path = dir.path.join("vectors.json");
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(
        &path,
        r#"{"version":1,"entries":[{"scopeKey":"[\"t\",\"w\",\"o\"]","memoryId":"m1","revisionId":"r1","model":"model-a","dimensions":2,"vector":[1,0]},{"scopeKey":"[\"t\",\"w\",\"o\"]","memoryId":"m2","revisionId":"r2","model":"model-b","dimensions":2,"vector":[0,1]},{"scopeKey":"[\"t\",\"w\",\"o\"]","memoryId":"m3","revisionId":"r3","model":"model-a","dimensions":3,"vector":[1,0,0]},{"scopeKey":"[\"t\",\"w\",\"o\"]","memoryId":"m4","revisionId":"r4","model":"model-a","dimensions":2,"vector":[]}]}"#,
    )
    .expect("write legacy");
    let mut index = VectorIndex::new(&path, "model-a", Some(2));
    assert_eq!(index.size(), 1);
    assert_eq!(index.get(&primary(), "r1"), Some(&[1.0, 0.0][..]));

    index.put(&primary(), "m5", "r5", &[0.0, 1.0]);
    let upgraded: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read")).expect("parse");
    assert_eq!(upgraded["version"], 2);
    assert_eq!(upgraded["model"], "model-a");
    assert_eq!(upgraded["dimensions"], 2);
    let mut revisions: Vec<String> = upgraded["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|entry| entry["revisionId"].as_str().expect("rev").to_owned())
        .collect();
    revisions.sort();
    assert_eq!(revisions, vec!["r1", "r5"]);
}

#[test]
fn keeps_one_expected_vector_length_per_index_instance() {
    let dir = TempDir::new("vector-length");
    let path = dir.path.join("vectors.json");
    let mut index = VectorIndex::new(&path, "model-a", Some(2));
    assert!(index.put(&primary(), "m1", "r1", &[1.0, 0.0]));
    assert!(!index.put(&primary(), "m2", "r2", &[1.0, 0.0, 0.0]));
    assert_eq!(index.size(), 1);
    assert_eq!(index.get(&primary(), "r1"), Some(&[1.0, 0.0][..]));
    assert_eq!(VectorIndex::new(&path, "model-a", Some(3)).size(), 0);
}

#[test]
fn ignores_invalid_entries_and_malformed_files_without_rewriting() {
    let dir = TempDir::new("vector-invalid");
    let path = dir.path.join("vectors.json");
    let mut index = VectorIndex::new(&path, "model-a", None);
    index.put(&primary(), "m1", "r1", &[1.0, 0.0]);
    assert!(!index.put(&primary(), "m2", "r2", &[]));
    assert!(!index.put(&primary(), "m3", "r3", &[f64::NAN, 1.0]));
    assert_eq!(index.size(), 1);
    assert_eq!(VectorIndex::new(&path, "model-b", None).size(), 0);

    fs::write(
        &path,
        r#"{"version":1,"entries":[null,{"scopeKey":"x","memoryId":"m","revisionId":3},{"scopeKey":"x","memoryId":"m","revisionId":"r","model":"model-a","vector":"bad"},{"scopeKey":"x","memoryId":"m","revisionId":"r","model":"model-a","vector":[1,"bad"]},{"scopeKey":"x","memoryId":"m","revisionId":"r","model":"model-a","vector":[1,0]}]}"#,
    )
    .expect("write");
    assert_eq!(VectorIndex::new(&path, "model-a", None).size(), 1);

    let foreign = r#"{"version":2,"model":"model-b","dimensions":null,"entries":[{"scopeKey":"x","memoryId":"m","revisionId":"r","vector":[1,0]}]}"#;
    fs::write(&path, foreign).expect("write");
    assert_eq!(VectorIndex::new(&path, "model-a", None).size(), 0);
    assert_eq!(fs::read_to_string(&path).expect("read"), foreign);

    fs::write(&path, "{not json").expect("write");
    assert_eq!(VectorIndex::new(&path, "model-a", None).size(), 0);
    assert_eq!(fs::read_to_string(&path).expect("read"), "{not json");
}

#[test]
fn rejects_malformed_current_format_headers_and_entries() {
    let dir = TempDir::new("vector-malformed");
    let path = dir.path.join("vectors.json");
    for raw in [
        "null",
        "1",
        r#"{"version":3}"#,
        r#"{"version":2,"model":"model-a","dimensions":"2","entries":[]}"#,
        r#"{"version":2,"model":"model-a","dimensions":2,"entries":{}}"#,
    ] {
        fs::write(&path, raw).expect("write");
        assert_eq!(VectorIndex::new(&path, "model-a", Some(2)).size(), 0, "{raw}");
    }
    fs::write(
        &path,
        r#"{"version":2,"model":"model-a","dimensions":2,"entries":[null,{"scopeKey":"x","memoryId":"m","revisionId":1,"vector":[1,0]},{"scopeKey":"x","memoryId":"m","revisionId":"r1","vector":"bad"},{"scopeKey":"x","memoryId":"m","revisionId":"r2","vector":[1,0,0]},{"scopeKey":"x","memoryId":"m","revisionId":"r3","vector":[1,0]},{"scopeKey":"[\"t\",\"w\",\"o\"]","memoryId":"m","revisionId":"r4","vector":[1,0]}]}"#,
    )
    .expect("write");
    let index = VectorIndex::new(&path, "model-a", Some(2));
    assert_eq!(index.size(), 2);
    assert_eq!(index.get(&primary(), "r4"), Some(&[1.0, 0.0][..]));
    assert_eq!(index.get(&scope("x", "", ""), "r3"), None);
}

#[test]
fn ignores_pre_header_file_without_entry_list() {
    let dir = TempDir::new("vector-v1-no-entries");
    let path = dir.path.join("vectors.json");
    fs::write(&path, r#"{"version":1,"entries":{}}"#).expect("write");
    assert_eq!(VectorIndex::new(&path, "model-a", None).size(), 0);
}

#[test]
fn clears_every_vector_and_persists_empty_space() {
    let dir = TempDir::new("vector-clear");
    let path = dir.path.join("vectors.json");
    let mut index = VectorIndex::new(&path, "model-a", Some(2));
    index.put(&primary(), "m1", "r1", &[1.0, 0.0]);
    index.clear();
    assert_eq!(index.size(), 0);
    assert!(index.search(&primary(), &[1.0, 0.0], 1).is_empty());
    assert_eq!(VectorIndex::new(&path, "model-a", Some(2)).size(), 0);
    let parsed: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read")).expect("json");
    assert_eq!(parsed["version"], 2);
    assert_eq!(parsed["model"], "model-a");
    assert_eq!(parsed["dimensions"], 2);
    assert_eq!(parsed["entries"].as_array().expect("entries").len(), 0);
}

#[test]
fn reads_t_b02_vector_index_fixtures() {
    let natural_path = fixture_path("vector-index/vector-index-natural.json");
    let natural = VectorIndex::new(&natural_path, "synthetic-embed-small", Some(4));
    assert_eq!(natural.size(), 3);
    assert_eq!(
        natural.get(&fixture_scope(), "rev-desk-color-1"),
        Some(&[0.179575, 0.72199, 0.421328, 0.022298][..])
    );
    let hits = natural.search(&fixture_scope(), &[1.0, 0.0, 0.0, 0.0], 2);
    assert_eq!(hits.len(), 2);
    assert!(hits[0].score >= hits[1].score);

    let boundary_path = fixture_path("vector-index/vector-index-boundary.json");
    let boundary_any = VectorIndex::new(&boundary_path, "synthetic-embed-small", None);
    assert_eq!(boundary_any.size(), 2);
    assert_eq!(boundary_any.search(&fixture_scope(), &[1.0], 5).len(), 1);
    let boundary_four = VectorIndex::new(&boundary_path, "synthetic-embed-small", Some(4));
    assert_eq!(boundary_four.size(), 0);

    let legacy_path = fixture_path("vector-index/vector-index-legacy-v1.json");
    let legacy = VectorIndex::new(&legacy_path, "synthetic-embed-small", Some(4));
    assert_eq!(legacy.size(), 1);
    assert_eq!(
        legacy.get(&fixture_scope(), "rev-desk-color-1"),
        Some(&[0.912057, -0.278647, -0.763082, -0.027568][..])
    );
    // 只读夹具，不重写文件。
    let before = fs::read(&legacy_path).expect("read");
    let legacy_any = VectorIndex::new(&legacy_path, "synthetic-embed-small", None);
    assert_eq!(legacy_any.size(), 2);
    assert_eq!(fs::read(&legacy_path).expect("read"), before);
}

#[test]
fn tolerates_t_b02_corrupted_vector_index_fixtures() {
    let header = VectorIndex::new(
        &fixture_path("corrupted/vector-index/header-mismatch.json"),
        "synthetic-embed-small",
        Some(2),
    );
    assert_eq!(header.size(), 0);
    assert_eq!(
        VectorIndex::new(
            &fixture_path("corrupted/vector-index/invalid-json.json"),
            "synthetic-embed-small",
            Some(4),
        )
        .size(),
        0
    );
    assert_eq!(
        VectorIndex::new(
            &fixture_path("corrupted/vector-index/truncated.json"),
            "synthetic-embed-small",
            Some(4),
        )
        .size(),
        0
    );
    assert_eq!(
        VectorIndex::new(
            &fixture_path("corrupted/vector-index/version-error.json"),
            "synthetic-embed-small",
            Some(4),
        )
        .size(),
        0
    );
    let out_of_range = VectorIndex::new(
        &fixture_path("corrupted/vector-index/out-of-range-entries.json"),
        "synthetic-embed-small",
        Some(2),
    );
    assert_eq!(out_of_range.size(), 2);
}
