// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod common;

use std::fs;

use common::{TempDir, fixture_path};
use dao_core::ledger::Scope;
use dao_memory::*;

fn scope(owner: &str) -> Scope {
    Scope {
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: owner.to_owned(),
    }
}

fn fixture_scope() -> Scope {
    Scope {
        tenant_id: "tenant-synth-001".to_owned(),
        workspace_id: "workspace-synth-001".to_owned(),
        owner_id: "owner-synth-001".to_owned(),
    }
}

#[test]
fn default_capacity_is_twenty_thousand() {
    assert_eq!(DEFAULT_ALIAS_VECTOR_CAPACITY, 20_000);
    let dir = TempDir::new("alias-default-capacity");
    let index = AliasVectorIndex::new(dir.path.join("aliases.json"), "model-a", Some(2));
    assert_eq!(index.capacity(), 20_000);
}

#[test]
fn round_trips_a_name_through_the_file() {
    let dir = TempDir::new("alias-roundtrip");
    let path = dir.path.join("aliases.json");
    let mut first = AliasVectorIndex::new(&path, "model-a", Some(3));
    assert!(first.put(&scope("o"), "桌子", &[0.6, 0.8, 0.0]));
    assert_eq!(first.get(&scope("o"), "桌子"), Some(&[0.6, 0.8, 0.0][..]));

    let second = AliasVectorIndex::new(&path, "model-a", Some(3));
    assert_eq!(second.size(), 1);
    assert_eq!(second.get(&scope("o"), "桌子"), Some(&[0.6, 0.8, 0.0][..]));
    let raw: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read")).expect("json");
    assert_eq!(raw["version"], 1);
    assert_eq!(raw["model"], "model-a");
    assert_eq!(raw["dimensions"], 3);
}

#[test]
fn ignores_a_file_that_belongs_to_another_vector_space() {
    let dir = TempDir::new("alias-space");
    let path = dir.path.join("aliases.json");
    AliasVectorIndex::new(&path, "model-a", Some(3)).put(&scope("o"), "desk", &[1.0, 0.0, 0.0]);
    assert_eq!(AliasVectorIndex::new(&path, "model-b", Some(3)).size(), 0);
    assert_eq!(AliasVectorIndex::new(&path, "model-a", Some(4)).size(), 0);
}

#[test]
fn partitions_entries_by_scope() {
    let dir = TempDir::new("alias-scope");
    let mut index = AliasVectorIndex::new(dir.path.join("aliases.json"), "model-a", Some(2));
    index.put(&scope("o"), "desk", &[1.0, 0.0]);
    index.put(&scope("other"), "desk", &[0.0, 1.0]);
    assert_eq!(index.get(&scope("o"), "desk"), Some(&[1.0, 0.0][..]));
    assert_eq!(index.get(&scope("other"), "desk"), Some(&[0.0, 1.0][..]));
    assert_eq!(index.get(&scope("missing"), "desk"), None);
}

#[test]
fn rejects_a_vector_whose_length_is_not_the_space_length() {
    let dir = TempDir::new("alias-length");
    let mut index = AliasVectorIndex::new(dir.path.join("aliases.json"), "model-a", Some(3));
    assert!(!index.put(&scope("o"), "desk", &[1.0, 0.0]));
    assert!(!index.put(&scope("o"), "desk", &[1.0, 0.0, 0.0, 0.0]));
    assert!(!index.put(&scope("o"), "desk", &[1.0, f64::NAN, 0.0]));
    assert_eq!(index.size(), 0);
}

#[test]
fn drops_the_oldest_name_once_capacity_is_reached() {
    let dir = TempDir::new("alias-capacity");
    let mut index = AliasVectorIndex::with_capacity(
        dir.path.join("aliases.json"),
        "model-a",
        Some(2),
        2,
    );
    index.put(&scope("o"), "a", &[1.0, 0.0]);
    index.put(&scope("o"), "b", &[0.0, 1.0]);
    index.put(&scope("o"), "c", &[1.0, 1.0]);
    assert_eq!(index.size(), 2);
    assert_eq!(index.get(&scope("o"), "a"), None);
    assert_eq!(index.get(&scope("o"), "c"), Some(&[1.0, 1.0][..]));

    // 覆盖已有键会移到最新位置。
    index.put(&scope("o"), "b", &[0.5, 0.5]);
    index.put(&scope("o"), "d", &[0.1, 0.9]);
    assert_eq!(index.size(), 2);
    assert_eq!(index.get(&scope("o"), "b"), Some(&[0.5, 0.5][..]));
    assert_eq!(index.get(&scope("o"), "c"), None);
}

#[test]
fn removes_one_name_and_persists_removal() {
    let dir = TempDir::new("alias-remove");
    let path = dir.path.join("aliases.json");
    let mut index = AliasVectorIndex::new(&path, "model-a", Some(2));
    index.put(&scope("o"), "desk", &[1.0, 0.0]);
    assert!(index.remove(&scope("o"), "desk"));
    assert!(!index.remove(&scope("o"), "desk"));
    assert_eq!(AliasVectorIndex::new(&path, "model-a", Some(2)).size(), 0);
}

#[test]
fn clears_every_name_and_persists_empty_space() {
    let dir = TempDir::new("alias-clear");
    let path = dir.path.join("aliases.json");
    let mut index = AliasVectorIndex::new(&path, "model-a", Some(2));
    index.put(&scope("o"), "desk", &[1.0, 0.0]);
    index.clear();
    assert_eq!(index.size(), 0);
    assert_eq!(AliasVectorIndex::new(&path, "model-a", Some(2)).size(), 0);
}

#[test]
fn reads_nothing_from_corrupt_or_foreign_files() {
    let dir = TempDir::new("alias-corrupt");
    let corrupt = dir.path.join("corrupt.json");
    fs::write(&corrupt, "not json").expect("write");
    assert_eq!(AliasVectorIndex::new(&corrupt, "model-a", Some(2)).size(), 0);

    let foreign = dir.path.join("foreign.json");
    fs::write(
        &foreign,
        r#"{"version":9,"model":"model-a","dimensions":2,"entries":[]}"#,
    )
    .expect("write");
    assert_eq!(AliasVectorIndex::new(&foreign, "model-a", Some(2)).size(), 0);
}

#[test]
fn skips_malformed_entries_instead_of_failing_load() {
    let dir = TempDir::new("alias-malformed-entries");
    let path = dir.path.join("aliases.json");
    fs::write(
        &path,
        r#"{"version":1,"model":"model-a","dimensions":2,"entries":[{"scopeKey":"not-a-scope","aliasText":"desk","vector":[1,0]},{"scopeKey":"[\"t\",\"w\",\"o\"]","aliasText":"desk","vector":[1,0]},{"scopeKey":"[\"t\",\"w\",\"o\"]","aliasText":"bad","vector":"nope"},{"scopeKey":"[\"t\",\"w\",\"o\"]","aliasText":"short","vector":[1]},"garbage"]}"#,
    )
    .expect("write");
    let index = AliasVectorIndex::new(&path, "model-a", Some(2));
    assert_eq!(index.size(), 2);
    assert_eq!(index.get(&scope("o"), "desk"), Some(&[1.0, 0.0][..]));
    assert_eq!(index.get(&scope("o"), "bad"), None);
    assert_eq!(index.get(&scope("o"), "short"), None);
}

#[test]
fn keeps_the_cache_after_a_failed_write() {
    let dir = TempDir::new("alias-failed-write");
    let path = dir.path.join("aliases.json");
    fs::create_dir_all(&path).expect("make directory at file path");
    let mut index = AliasVectorIndex::new(&path, "model-a", Some(2));
    assert!(index.put(&scope("o"), "desk", &[1.0, 0.0]));
    assert_eq!(index.get(&scope("o"), "desk"), Some(&[1.0, 0.0][..]));
}

#[test]
fn validates_alias_file_shapes_and_undeclared_length() {
    let dir = TempDir::new("alias-shapes");
    let scalar = dir.path.join("scalar.json");
    fs::write(&scalar, "42").expect("write");
    assert_eq!(AliasVectorIndex::new(&scalar, "model-a", Some(2)).size(), 0);

    let no_entries = dir.path.join("no-entries.json");
    fs::write(
        &no_entries,
        r#"{"version":1,"model":"model-a","dimensions":2}"#,
    )
    .expect("write");
    assert_eq!(AliasVectorIndex::new(&no_entries, "model-a", Some(2)).size(), 0);

    let bad_dims = dir.path.join("bad-dims.json");
    fs::write(
        &bad_dims,
        r#"{"version":1,"model":"model-a","dimensions":"two","entries":[]}"#,
    )
    .expect("write");
    assert_eq!(AliasVectorIndex::new(&bad_dims, "model-a", Some(2)).size(), 0);

    let path = dir.path.join("aliases.json");
    let mut index = AliasVectorIndex::new(&path, "model-a", None);
    index.put(&scope("o"), "desk", &[1.0, 0.0, 0.0]);
    assert_eq!(index.get(&scope("o"), "desk"), Some(&[1.0, 0.0, 0.0][..]));
    let raw: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("read")).expect("json");
    assert!(raw["dimensions"].is_null());
    assert_eq!(AliasVectorIndex::new(&path, "model-a", None).size(), 1);

    let missing_fields = dir.path.join("missing-fields.json");
    fs::write(
        &missing_fields,
        r#"{"version":1,"model":"model-a","dimensions":2,"entries":[{"scopeKey":"x","vector":[1,0]},{"aliasText":"desk","vector":[1,0]},{"scopeKey":"[\"t\",\"w\",\"o\"]","aliasText":"desk","vector":[1,0]}]}"#,
    )
    .expect("write");
    let index = AliasVectorIndex::new(&missing_fields, "model-a", Some(2));
    assert_eq!(index.size(), 1);
    assert_eq!(index.get(&scope("o"), "desk"), Some(&[1.0, 0.0][..]));
}

#[test]
fn implements_t_i14_alias_vector_cache_call_points() {
    let dir = TempDir::new("alias-trait");
    let path = dir.path.join("aliases.json");
    let mut index = AliasVectorIndex::new(&path, "model-a", Some(2));
    cache_alias_vector(&mut index, &scope("o"), "ＣＯＬＯＲ", &[1.0, 2.0]);
    assert_eq!(
        AliasVectorCache::get(&index, &scope("o"), "color"),
        Some(vec![1.0, 2.0])
    );
    assert!(remove_alias_vector_on_retire(&mut index, &scope("o"), "COLOR"));
    assert_eq!(AliasVectorCache::get(&index, &scope("o"), "color"), None);
}

#[test]
fn reads_t_b02_alias_vector_fixtures() {
    let source_path = fixture_path("alias-vector/alias-vector-natural.json");
    let dir = TempDir::new("alias-fixture-copy");
    let natural_path = dir.path.join("alias-vector-natural.json");
    fs::copy(&source_path, &natural_path).expect("copy fixture");
    let mut natural = AliasVectorIndex::new(&natural_path, "synthetic-embed-small", Some(4));
    assert_eq!(natural.size(), 3);
    assert_eq!(
        natural.get(&fixture_scope(), "颜色"),
        Some(&[0.884325, 0.400131, -0.612577, -0.200849][..])
    );
    assert_eq!(
        natural.get(&fixture_scope(), "colour"),
        Some(&[-0.362122, -0.840931, -0.835003, 0.239251][..])
    );
    assert!(natural.remove(&fixture_scope(), "颜色"));
    assert_eq!(natural.size(), 2);
    assert_eq!(AliasVectorIndex::new(&natural_path, "synthetic-embed-small", Some(4)).size(), 2);

    let boundary_path = fixture_path("alias-vector/alias-vector-boundary.json");
    let boundary = AliasVectorIndex::new(&boundary_path, "synthetic-embed-small", None);
    assert_eq!(boundary.size(), 3);
    assert_eq!(boundary.get(&fixture_scope(), "书桌"), Some(&[1.0][..]));
    assert_eq!(
        AliasVectorIndex::new(&boundary_path, "synthetic-embed-small", Some(4)).size(),
        0
    );
}

#[test]
fn tolerates_t_b02_corrupted_alias_vector_fixtures() {
    assert_eq!(
        AliasVectorIndex::new(
            &fixture_path("corrupted/alias-vector/header-mismatch.json"),
            "synthetic-embed-small",
            Some(4),
        )
        .size(),
        0
    );
    assert_eq!(
        AliasVectorIndex::new(
            &fixture_path("corrupted/alias-vector/invalid-json.json"),
            "synthetic-embed-small",
            Some(4),
        )
        .size(),
        0
    );
    assert_eq!(
        AliasVectorIndex::new(
            &fixture_path("corrupted/alias-vector/truncated.json"),
            "synthetic-embed-small",
            Some(4),
        )
        .size(),
        0
    );
    assert_eq!(
        AliasVectorIndex::new(
            &fixture_path("corrupted/alias-vector/version-error.json"),
            "synthetic-embed-small",
            Some(4),
        )
        .size(),
        0
    );
    assert_eq!(
        AliasVectorIndex::new(
            &fixture_path("corrupted/alias-vector/out-of-range-entries.json"),
            "synthetic-embed-small",
            Some(2),
        )
        .size(),
        2
    );
}
