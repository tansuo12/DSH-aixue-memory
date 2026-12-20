// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
mod common;

use std::process::Command;
use std::time::Duration;

use common::{TempDir, load_fixture, parse_fixture_tables, scope, valid_alias};
use dao_core::ledger::{
    AliasKind, AliasStatus, ErasureRule, ErasureTargetType, Ledger, LedgerErrorCode,
    LedgerOptions, MemoryStatus, PURGE_TOMBSTONE_PREFIX, RevisionRecord, Scope,
    StoreCapacity,
};
use rusqlite::{Connection, params};
use serde_json::json;

fn revision(
    revision_id: &str,
    memory_id: &str,
    subject: &str,
    facet: &str,
    generation: i64,
    supersedes: Option<&str>,
    body: &str,
) -> RevisionRecord {
    let mut value = json!({
        "revisionId": revision_id,
        "memoryId": memory_id,
        "generation": generation,
        "schemaVersion": 1,
        "kind": "observation",
        "authority": "inferred",
        "value": { "type": "text", "text": body },
        "subjectId": subject,
        "facetId": facet,
        "sourceRefs": [format!("session:erasure#{generation}")],
        "observedAt": 1_000 + generation,
        "recordedAt": 1_000 + generation,
        "changeReason": "erasure lifecycle test",
        "contentHash": format!("sha256:erasure-{generation}")
    });
    if let Some(supersedes) = supersedes {
        value
            .as_object_mut()
            .expect("object")
            .insert("supersedesRevisionId".to_owned(), json!(supersedes));
    }
    RevisionRecord::from_json(&value).expect("valid revision")
}

fn commit_chain(
    ledger: &mut Ledger,
    scope: &Scope,
    memory_id: &str,
    subject: &str,
    facet: &str,
    count: i64,
) -> Vec<RevisionRecord> {
    let mut revisions = Vec::new();
    let mut previous: Option<String> = None;
    for generation in 1..=count {
        let revision_id = format!("{memory_id}-rev-{generation}");
        let revision = revision(
            &revision_id,
            memory_id,
            subject,
            facet,
            generation,
            previous.as_deref(),
            &format!("secret body {generation}"),
        );
        ledger
            .commit_revision(scope, &revision, generation, None)
            .expect("commit revision");
        previous = Some(revision_id);
        revisions.push(revision);
    }
    revisions
}

fn memory_rule(memory_id: &str, rule_id: &str) -> ErasureRule {
    ErasureRule::from_json(&json!({
        "ruleId": rule_id,
        "targetType": "memory",
        "targetId": memory_id,
        "reason": "synthetic erasure mark",
        "createdAt": 2_000
    }))
    .expect("valid erasure rule")
}

#[test]
fn erasure_mark_hides_reads_and_retains_bodies_until_purge() {
    let scope = scope();
    let mut ledger = Ledger::open_in_memory().expect("open ledger");
    let revisions = commit_chain(&mut ledger, &scope, "mem-erase", "desk", "color", 2);
    ledger
        .put_alias(&valid_alias(
            "desk",
            "color",
            "color",
            "color",
            "en",
            AliasKind::Pref,
            AliasStatus::Active,
            "erasure test alias",
        ))
        .expect("put alias");

    let rule = memory_rule("mem-erase", "rule-mark-1");
    let mark = ledger
        .mark_erasure(&scope, "mem-erase", &rule, 5_000)
        .expect("mark erasure");
    assert_eq!(mark.memory_id, "mem-erase");
    assert_eq!(mark.rule_id, "rule-mark-1");
    assert_eq!(mark.previous_status, MemoryStatus::Active);
    assert_eq!(mark.generation, 3);
    assert_eq!(mark.marked_at, 5_000);

    let root = ledger
        .get_root(&scope, "mem-erase")
        .expect("get root")
        .expect("root kept");
    assert_eq!(root.status, MemoryStatus::Deleted);
    assert_eq!(root.generation, 3);
    assert!(root.erasure_receipt.as_deref().is_some_and(|text| text.contains("\"marked\"")));
    assert_eq!(
        ledger
            .get_erasure_rule(ErasureTargetType::Memory, "mem-erase")
            .expect("rule lookup")
            .expect("rule stored")
            .rule_id,
        "rule-mark-1"
    );
    assert_eq!(
        ledger.read_memory(&scope, "mem-erase").expect_err("hidden").code(),
        LedgerErrorCode::MemoryNotFound
    );
    assert_eq!(
        ledger.read_history(&scope, "mem-erase").expect_err("hidden").code(),
        LedgerErrorCode::MemoryNotFound
    );
    for original in &revisions {
        let stored = ledger
            .get_revision(&original.revision_id)
            .expect("revision lookup")
            .expect("body retained before purge");
        assert_eq!(stored, *original);
    }
    assert_eq!(ledger.list_aliases(&scope, "desk", None).expect("aliases").len(), 1);
    let error = ledger
        .commit_revision(
            &scope,
            &revision("mem-erase-rev-3", "mem-erase", "desk", "color", 3, Some("mem-erase-rev-2"), "new"),
            3,
            None,
        )
        .expect_err("erased memory refuses writes");
    assert_eq!(error.code(), LedgerErrorCode::MemoryNotFound);
}

#[test]
fn erasure_rollback_before_purge_restores_memory_and_rule_free() {
    let scope = scope();
    let mut ledger = Ledger::open_in_memory().expect("open ledger");
    let revisions = commit_chain(&mut ledger, &scope, "mem-rollback", "desk", "color", 1);
    let rule = memory_rule("mem-rollback", "rule-rollback-1");
    ledger
        .mark_erasure(&scope, "mem-rollback", &rule, 5_000)
        .expect("mark");
    let restored = ledger
        .rollback_erasure_mark(&scope, "mem-rollback")
        .expect("rollback before purge");
    assert_eq!(restored.status, MemoryStatus::Active);
    assert_eq!(restored.erasure_receipt, None);
    assert_eq!(restored.generation, 3);
    assert_eq!(
        ledger
            .get_erasure_rule(ErasureTargetType::Memory, "mem-rollback")
            .expect("rule lookup"),
        None
    );
    let (root, current) = ledger.read_memory(&scope, "mem-rollback").expect("read restored");
    assert_eq!(root.status, MemoryStatus::Active);
    assert_eq!(current.revision_id, revisions[0].revision_id);
    assert_eq!(
        ledger.read_history(&scope, "mem-rollback").expect("history").len(),
        1
    );
    let error = ledger
        .rollback_erasure_mark(&scope, "mem-rollback")
        .expect_err("rollback twice is refused");
    assert_eq!(error.code(), LedgerErrorCode::LedgerErasureRollbackUnavailable);
    // A fresh mark after rollback works and yields a fresh previous status.
    let remark = ledger
        .mark_erasure(&scope, "mem-rollback", &rule, 6_000)
        .expect("re-mark after rollback");
    assert_eq!(remark.previous_status, MemoryStatus::Active);
    assert_eq!(remark.generation, 4);
}

#[test]
fn erasure_purge_removes_bodies_and_aliases_irreversibly_across_restart() {
    let temp = TempDir::new("erasure-purge");
    let path = temp.ledger_path();
    let scope = scope();
    let revisions = {
        let mut ledger = Ledger::open(&path).expect("open");
        let revisions = commit_chain(&mut ledger, &scope, "mem-purge", "desk", "color", 2);
        ledger
            .put_alias(&valid_alias(
                "desk",
                "color",
                "color",
                "color",
                "en",
                AliasKind::Pref,
                AliasStatus::Active,
                "purge alias",
            ))
            .expect("put facet alias");
        ledger
            .put_alias(&valid_alias(
                "desk",
                "",
                "desk",
                "desk",
                "en",
                AliasKind::Pref,
                AliasStatus::Active,
                "purge subject alias",
            ))
            .expect("put subject alias");
        ledger
            .mark_erasure(&scope, "mem-purge", &memory_rule("mem-purge", "rule-purge-1"), 5_000)
            .expect("mark");
        revisions
    };

    {
        let mut ledger = Ledger::open(&path).expect("reopen marked");
        assert_eq!(
            ledger.read_memory(&scope, "mem-purge").expect_err("still hidden").code(),
            LedgerErrorCode::MemoryNotFound
        );
        let report = ledger
            .purge_erasure(&scope, "mem-purge", 6_000)
            .expect("purge");
        assert_eq!(report.memory_id, "mem-purge");
        assert_eq!(report.revisions_purged, 2);
        assert_eq!(report.aliases_purged, 2);
        assert!(report.tombstone_revision_id.starts_with(PURGE_TOMBSTONE_PREFIX));
        assert_eq!(report.purged_at, 6_000);

        for original in &revisions {
            assert!(
                ledger.get_revision(&original.revision_id).expect("lookup").is_none(),
                "original body must be physically gone"
            );
        }
        let tombstone = ledger
            .get_revision(&report.tombstone_revision_id)
            .expect("tombstone lookup")
            .expect("tombstone row");
        assert_eq!(tombstone.subject_id, "erased");
        assert_eq!(tombstone.facet_id, "erased");
        let root = ledger
            .get_root(&scope, "mem-purge")
            .expect("root lookup")
            .expect("identity retained");
        assert_eq!(root.status, MemoryStatus::Deleted);
        assert_eq!(root.head_revision_id, report.tombstone_revision_id);
        assert!(root.erasure_receipt.as_deref().is_some_and(|text| text.contains("\"purged\"")));
        assert_eq!(
            ledger.read_memory(&scope, "mem-purge").expect_err("hidden").code(),
            LedgerErrorCode::MemoryNotFound
        );
        assert_eq!(
            ledger.read_history(&scope, "mem-purge").expect_err("hidden").code(),
            LedgerErrorCode::MemoryNotFound
        );
        assert!(ledger.list_aliases(&scope, "desk", None).expect("aliases").is_empty());

        for error in [
            ledger.purge_erasure(&scope, "mem-purge", 7_000).expect_err("duplicate purge"),
            ledger.rollback_erasure_mark(&scope, "mem-purge").expect_err("rollback after purge"),
            ledger
                .mark_erasure(&scope, "mem-purge", &memory_rule("mem-purge", "rule-purge-1"), 7_000)
                .expect_err("mark after purge"),
        ] {
            assert_eq!(error.code(), LedgerErrorCode::LedgerPurgeAlreadyCompleted);
        }
    }

    let ledger = Ledger::open(&path).expect("reopen after purge");
    assert!(ledger.get_revision(&revisions[0].revision_id).expect("lookup").is_none());
    assert_eq!(
        ledger.read_memory(&scope, "mem-purge").expect_err("still gone").code(),
        LedgerErrorCode::MemoryNotFound
    );
    assert!(ledger.list_aliases(&scope, "desk", None).expect("aliases").is_empty());
}

#[test]
fn erasure_purge_handles_fixture_deleted_root_and_unmarked_deleted_root() {
    let scope = scope();
    let mut ledger = Ledger::open_in_memory().expect("open ledger");
    let fixture = load_fixture("ledger/ledger-v12-boundary.json");
    let batch = parse_fixture_tables(&fixture["tables"]).expect("parse boundary fixture");
    ledger.write_batch(&batch).expect("load boundary fixture");
    let report = ledger
        .purge_erasure(&scope, "mem-boundary-deleted", 1_900_000_000_000)
        .expect("purge fixture deleted root");
    assert_eq!(report.revisions_purged, 1);
    assert!(
        ledger
            .get_revision("rev-boundary-deleted-1")
            .expect("lookup")
            .is_none()
    );
    assert_eq!(
        ledger.read_history(&scope, "mem-boundary-deleted").expect_err("hidden").code(),
        LedgerErrorCode::MemoryNotFound
    );

    // Handoff `compareAndSetRoot(deleted)` sequence without a mark receipt.
    let mut ledger = Ledger::open_in_memory().expect("open second ledger");
    commit_chain(&mut ledger, &scope, "mem-cas", "desk", "color", 1);
    let generation = ledger
        .compare_and_set_root(&scope, "mem-cas", 1, MemoryStatus::Deleted)
        .expect("mark deleted via CAS");
    assert_eq!(generation, 2);
    let report = ledger
        .purge_erasure(&scope, "mem-cas", 6_000)
        .expect("purge CAS-deleted root");
    assert_eq!(report.revisions_purged, 1);
    assert!(ledger.get_revision("mem-cas-rev-1").expect("lookup").is_none());
    assert_eq!(ledger.read_history(&scope, "mem-cas").expect("history"), Vec::new());
    assert_eq!(
        ledger.rollback_erasure_mark(&scope, "mem-cas").expect_err("purged CAS root cannot rollback").code(),
        LedgerErrorCode::LedgerPurgeAlreadyCompleted
    );
}

#[test]
fn erasure_capacity_retention_and_alias_slot_semantics() {
    let scope = scope();
    let options = LedgerOptions {
        capacity: StoreCapacity {
            max_roots: 1,
            max_revisions: 10,
            max_erasure_rules: 1,
            max_aliases: 1,
            max_aliases_per_facet: 1,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut ledger = Ledger::open_in_memory_with_options(options).expect("open capped ledger");
    let mut retained = revision("mem-cap-1-rev-1", "mem-cap-1", "desk", "color", 1, None, "permanent body");
    let mut object = retained.to_json();
    object
        .as_object_mut()
        .expect("object")
        .insert("retentionClass".to_owned(), json!("permanent"));
    object
        .as_object_mut()
        .expect("object")
        .insert("expiresAt".to_owned(), json!(9_999_999_999_999_i64));
    retained = RevisionRecord::from_json(&object).expect("retained revision");
    ledger
        .commit_revision(&scope, &retained, 1, None)
        .expect("commit retained memory");
    ledger
        .put_alias(&valid_alias(
            "desk",
            "color",
            "color",
            "color",
            "en",
            AliasKind::Pref,
            AliasStatus::Active,
            "capped alias",
        ))
        .expect("first alias fits");
    ledger
        .mark_erasure(&scope, "mem-cap-1", &memory_rule("mem-cap-1", "rule-cap"), 5_000)
        .expect("mark within erasure capacity");
    let report = ledger
        .purge_erasure(&scope, "mem-cap-1", 6_000)
        .expect("explicit erasure purge overrides retention/expiry");
    assert_eq!(report.revisions_purged, 1);
    assert_eq!(report.aliases_purged, 1);

    // Deleted identity is retained for capacity accounting (maxRoots=1).
    let error = ledger
        .commit_revision(
            &scope,
            &revision("mem-cap-2-rev-1", "mem-cap-2", "desk", "color", 1, None, "second"),
            1,
            None,
        )
        .expect_err("deleted identity still occupies root capacity");
    assert_eq!(error.code(), LedgerErrorCode::MemoryCapacityExceeded);
    // Alias capacity freed by cascade purge.
    ledger
        .put_alias(&valid_alias(
            "lamp",
            "color",
            "lamp",
            "lamp",
            "en",
            AliasKind::Pref,
            AliasStatus::Active,
            "lamp alias after purge",
        ))
        .expect("alias slot freed by cascade");

    // Erasure-rule capacity: one rule slot is reused after rollback.
    let options = LedgerOptions {
        capacity: StoreCapacity {
            max_erasure_rules: 1,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut rules = Ledger::open_in_memory_with_options(options).expect("open rule-capped");
    commit_chain(&mut rules, &scope, "mem-rule-1", "desk", "color", 1);
    commit_chain(&mut rules, &scope, "mem-rule-2", "lamp", "color", 1);
    rules
        .mark_erasure(&scope, "mem-rule-1", &memory_rule("mem-rule-1", "rule-1"), 5_000)
        .expect("first rule fits");
    let error = rules
        .mark_erasure(&scope, "mem-rule-2", &memory_rule("mem-rule-2", "rule-2"), 5_000)
        .expect_err("second rule exceeds capacity");
    assert_eq!(error.code(), LedgerErrorCode::MemoryCapacityExceeded);
    rules
        .rollback_erasure_mark(&scope, "mem-rule-1")
        .expect("rollback frees rule slot");
    rules
        .mark_erasure(&scope, "mem-rule-2", &memory_rule("mem-rule-2", "rule-2"), 5_000)
        .expect("rule slot reused after rollback");
}

#[test]
fn erasure_mark_purge_scope_and_state_rejections_use_stable_codes() {
    let scope = scope();
    let other_scope = Scope {
        tenant_id: "tenant-other".to_owned(),
        workspace_id: scope.workspace_id.clone(),
        owner_id: scope.owner_id.clone(),
    };
    let mut ledger = Ledger::open_in_memory().expect("open ledger");
    commit_chain(&mut ledger, &scope, "mem-1", "desk", "color", 1);

    // Purge before mark, missing memory, wrong rule target, wrong scope.
    assert_eq!(
        ledger.purge_erasure(&scope, "mem-1", 1_000).expect_err("active root purge").code(),
        LedgerErrorCode::MemoryNotFound
    );
    assert_eq!(
        ledger.purge_erasure(&scope, "missing", 1_000).expect_err("missing purge").code(),
        LedgerErrorCode::MemoryNotFound
    );
    let bad_rule = ErasureRule::from_json(&json!({
        "ruleId": "scope-rule",
        "targetType": "scope",
        "targetId": "scope-segment",
        "reason": "wrong target",
        "createdAt": 1
    }))
    .expect("valid scope rule");
    assert_eq!(
        ledger.mark_erasure(&scope, "mem-1", &bad_rule, 1_000).expect_err("non-memory rule").code(),
        LedgerErrorCode::MemoryInputInvalid
    );
    for error in [
        ledger.mark_erasure(&other_scope, "mem-1", &memory_rule("mem-1", "r-other"), 1_000).expect_err("mark other scope"),
        ledger.purge_erasure(&other_scope, "mem-1", 1_000).expect_err("purge other scope"),
        ledger.rollback_erasure_mark(&other_scope, "mem-1").expect_err("rollback other scope"),
    ] {
        assert_eq!(error.code(), LedgerErrorCode::MemoryScopeDenied);
        assert_eq!(error.code().as_str(), "MEMORY_SCOPE_DENIED");
    }

    let rule = memory_rule("mem-1", "rule-1");
    let first = ledger.mark_erasure(&scope, "mem-1", &rule, 5_000).expect("mark");
    let same = ledger.mark_erasure(&scope, "mem-1", &rule, 5_000).expect("idempotent mark");
    assert_eq!(same, first);
    let error = ledger
        .mark_erasure(&scope, "mem-1", &memory_rule("mem-1", "rule-2"), 5_000)
        .expect_err("different rule id on marked root");
    assert_eq!(error.code(), LedgerErrorCode::MemoryConflict);

    ledger.rollback_erasure_mark(&scope, "mem-1").expect("rollback");
    assert_eq!(
        ledger.rollback_erasure_mark(&scope, "mem-1").expect_err("rollback unmarked").code(),
        LedgerErrorCode::LedgerErasureRollbackUnavailable
    );
    ledger.mark_erasure(&scope, "mem-1", &rule, 6_000).expect("mark again");
    ledger.purge_erasure(&scope, "mem-1", 7_000).expect("purge");
    assert_eq!(
        ledger.purge_erasure(&scope, "mem-1", 8_000).expect_err("repeat purge").code(),
        LedgerErrorCode::LedgerPurgeAlreadyCompleted
    );
    assert_eq!(
        ledger.rollback_erasure_mark(&scope, "mem-1").expect_err("rollback purged").code(),
        LedgerErrorCode::LedgerPurgeAlreadyCompleted
    );

    assert_eq!(
        ledger.mark_erasure(&scope, "missing", &memory_rule("missing", "r"), -1).expect_err("negative time").code(),
        LedgerErrorCode::MemoryInputInvalid
    );
    assert_eq!(
        ledger.mark_erasure(&scope, "missing", &memory_rule("missing", "r"), 1_000).expect_err("mark missing").code(),
        LedgerErrorCode::MemoryNotFound
    );
    assert_eq!(
        ledger.purge_erasure(&scope, "missing", -1).expect_err("negative purge time").code(),
        LedgerErrorCode::MemoryInputInvalid
    );
}

#[test]
fn erasure_recovers_when_crash_happened_between_rule_and_mark() {
    let temp = TempDir::new("erasure-rule-gap");
    let path = temp.ledger_path();
    let scope = scope();
    let rule = memory_rule("mem-gap", "rule-gap");
    {
        let mut ledger = Ledger::open(&path).expect("open");
        commit_chain(&mut ledger, &scope, "mem-gap", "desk", "color", 1);
        // Base API path: the rule is durable, but the crash happened before
        // the root was marked deleted.
        ledger.apply_erasure(&rule).expect("apply base erasure rule");
    }
    {
        let mut ledger = Ledger::open(&path).expect("reopen after crash gap");
        assert_eq!(
            ledger.read_memory(&scope, "mem-gap").expect_err("rule hides read").code(),
            LedgerErrorCode::MemoryNotFound
        );
        let root = ledger.get_root(&scope, "mem-gap").expect("root").expect("exists");
        assert_eq!(root.status, MemoryStatus::Active);
        // Recovery completes the mark (rule-first order preserved), then purges.
        let mark = ledger
            .mark_erasure(&scope, "mem-gap", &rule, 5_000)
            .expect("recover mark");
        assert_eq!(mark.previous_status, MemoryStatus::Active);
        let report = ledger
            .purge_erasure(&scope, "mem-gap", 6_000)
            .expect("purge after recovery");
        assert_eq!(report.revisions_purged, 1);
        assert!(ledger.get_revision("mem-gap-rev-1").expect("lookup").is_none());
    }
    let ledger = Ledger::open(&path).expect("reopen after purge");
    assert_eq!(
        ledger.read_memory(&scope, "mem-gap").expect_err("no resurrection").code(),
        LedgerErrorCode::MemoryNotFound
    );
    assert_eq!(
        ledger
            .get_erasure_rule(ErasureTargetType::Memory, "mem-gap")
            .expect("rule")
            .expect("rule remains")
            .rule_id,
        "rule-gap"
    );
}

#[test]
fn erasure_alias_cascade_failure_rolls_back_whole_transaction() {
    let temp = TempDir::new("erasure-cascade-rollback");
    let path = temp.ledger_path();
    let scope = scope();
    {
        let mut ledger = Ledger::open(&path).expect("open");
        commit_chain(&mut ledger, &scope, "mem-rollback-tx", "desk", "color", 2);
        ledger
            .put_alias(&valid_alias(
                "desk",
                "color",
                "color",
                "color",
                "en",
                AliasKind::Pref,
                AliasStatus::Active,
                "rollback alias",
            ))
            .expect("alias");
        ledger
            .mark_erasure(
                &scope,
                "mem-rollback-tx",
                &memory_rule("mem-rollback-tx", "rule-tx"),
                5_000,
            )
            .expect("mark");
    }
    // The alias delete happens after revision deletes inside the purge
    // transaction; aborting it must roll back revisions, root head and receipt.
    {
        let conn = Connection::open(&path).expect("raw open");
        conn.execute_batch(
            "CREATE TRIGGER fail_alias_delete BEFORE DELETE ON aliases BEGIN SELECT RAISE(ABORT, 'injected alias delete failure'); END;",
        )
        .expect("install abort trigger");
    }
    {
        let mut ledger = Ledger::open(&path).expect("reopen with trigger");
        let error = ledger
            .purge_erasure(&scope, "mem-rollback-tx", 6_000)
            .expect_err("cascade failure must abort");
        assert_eq!(error.code(), LedgerErrorCode::MemoryPurgeIncomplete);
        assert_eq!(error.code().as_str(), "MEMORY_PURGE_INCOMPLETE");

        let root = ledger
            .get_root(&scope, "mem-rollback-tx")
            .expect("root lookup")
            .expect("root present");
        assert_eq!(root.status, MemoryStatus::Deleted);
        assert_eq!(root.head_revision_id, "mem-rollback-tx-rev-2");
        assert!(root.erasure_receipt.as_deref().is_some_and(|text| text.contains("\"marked\"")));
        for revision_id in ["mem-rollback-tx-rev-1", "mem-rollback-tx-rev-2"] {
            assert!(
                ledger.get_revision(revision_id).expect("lookup").is_some(),
                "revision delete must roll back"
            );
        }
        assert!(
            ledger
                .get_revision(&format!("{PURGE_TOMBSTONE_PREFIX}mem-rollback-tx"))
                .expect("tombstone lookup")
                .is_none(),
            "tombstone insert must roll back"
        );
        assert_eq!(ledger.list_aliases(&scope, "desk", None).expect("aliases").len(), 1);
    }
    {
        let conn = Connection::open(&path).expect("raw open");
        conn.execute_batch("DROP TRIGGER fail_alias_delete;")
            .expect("drop trigger");
    }
    let mut ledger = Ledger::open(&path).expect("reopen clean");
    let report = ledger
        .purge_erasure(&scope, "mem-rollback-tx", 6_000)
        .expect("purge succeeds after trigger removal");
    assert_eq!(report.revisions_purged, 2);
    assert_eq!(report.aliases_purged, 1);
    assert!(ledger.get_revision("mem-rollback-tx-rev-1").expect("lookup").is_none());
    assert!(ledger.list_aliases(&scope, "desk", None).expect("aliases").is_empty());
}

#[test]
fn erasure_crash_mid_purge_recovers_without_resurrection() {
    let temp = TempDir::new("erasure-crash");
    let path = temp.ledger_path();
    let scope = scope();
    {
        let mut ledger = Ledger::open(&path).expect("open");
        commit_chain(&mut ledger, &scope, "mem-crash-erase", "desk", "color", 1);
        ledger
            .mark_erasure(
                &scope,
                "mem-crash-erase",
                &memory_rule("mem-crash-erase", "rule-crash"),
                5_000,
            )
            .expect("mark");
    }
    let output = Command::new(std::env::current_exe().expect("test exe"))
        .arg("--exact")
        .arg("erasure_crash_child_helper")
        .arg("--nocapture")
        .env("DAO_ERASURE_CRASH_DB", &path)
        .env("DAO_ERASURE_CRASH_MODE", "1")
        .output()
        .expect("spawn crash child");
    assert!(
        output.status.success(),
        "crash child should exit 0: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    std::thread::sleep(Duration::from_millis(5));

    let mut ledger = Ledger::open(&path).expect("reopen after crash");
    assert!(
        ledger
            .get_revision("mem-crash-erase-rev-1")
            .expect("lookup")
            .is_some(),
        "uncommitted purge delete must roll back"
    );
    assert_eq!(
        ledger.read_memory(&scope, "mem-crash-erase").expect_err("hidden").code(),
        LedgerErrorCode::MemoryNotFound
    );
    let report = ledger
        .purge_erasure(&scope, "mem-crash-erase", 6_000)
        .expect("purge after crash recovery");
    assert_eq!(report.revisions_purged, 1);
    assert!(ledger.get_revision("mem-crash-erase-rev-1").expect("lookup").is_none());
}

#[test]
fn erasure_crash_child_helper() {
    let Some(path) = std::env::var_os("DAO_ERASURE_CRASH_DB") else {
        return;
    };
    if std::env::var("DAO_ERASURE_CRASH_MODE").as_deref() != Ok("1") {
        return;
    }
    let conn = Connection::open(path).expect("raw open");
    conn.execute_batch("PRAGMA foreign_keys = ON; BEGIN IMMEDIATE;")
        .expect("begin immediate");
    conn.execute(
        "DELETE FROM revisions WHERE revisionId = ?1",
        params!["mem-crash-erase-rev-1"],
    )
    .expect("delete uncommitted revision");
    std::process::exit(0);
}
