// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
mod common;

use std::collections::HashSet;

use common::{TempDir, scope, valid_alias};
use dao_core::ledger::{
    AliasKind, AliasStatus, ErasureRule, Ledger, LedgerErrorCode, RevisionRecord, Scope,
};
use rusqlite::{Connection, params};
use serde_json::json;

fn revision(revision_id: &str, memory_id: &str, subject: &str, facet: &str) -> RevisionRecord {
    RevisionRecord::from_json(&json!({
        "revisionId": revision_id,
        "memoryId": memory_id,
        "generation": 1,
        "schemaVersion": 1,
        "kind": "observation",
        "authority": "inferred",
        "value": { "type": "text", "text": "cascade body" },
        "subjectId": subject,
        "facetId": facet,
        "sourceRefs": ["session:cascade#1"],
        "observedAt": 1_000,
        "recordedAt": 1_000,
        "changeReason": "alias cascade test",
        "contentHash": "sha256:cascade"
    }))
    .expect("valid revision")
}

fn memory_rule(memory_id: &str, rule_id: &str) -> ErasureRule {
    ErasureRule::from_json(&json!({
        "ruleId": rule_id,
        "targetType": "memory",
        "targetId": memory_id,
        "reason": "alias cascade erasure",
        "createdAt": 2_000
    }))
    .expect("valid rule")
}

fn put(ledger: &mut Ledger, subject: &str, facet: &str, text: &str, lang: &str, kind: AliasKind, status: AliasStatus) {
    ledger
        .put_alias(&valid_alias(
            subject,
            facet,
            text,
            text,
            lang,
            kind,
            status,
            "alias cascade test",
        ))
        .expect("put alias");
}

fn mark_and_purge(ledger: &mut Ledger, scope: &Scope, memory_id: &str, rule_id: &str) {
    ledger
        .mark_erasure(scope, memory_id, &memory_rule(memory_id, rule_id), 5_000)
        .expect("mark");
    ledger
        .purge_erasure(scope, memory_id, 6_000)
        .expect("purge");
}

/// Independently inspect SQLite after the ledger is closed: every remaining
/// alias row must still be covered by a non-deleted root's revision chain, and
/// the SQLite integrity check must pass.
fn assert_no_dangling_aliases(path: &std::path::Path, scope: &Scope) {
    let conn = Connection::open(path).expect("raw open");
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .expect("integrity check");
    assert_eq!(integrity, "ok");

    let mut covered_pairs: HashSet<(String, String)> = HashSet::new();
    let mut covered_subjects: HashSet<String> = HashSet::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT headRevisionId FROM roots WHERE tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3 AND status <> 'deleted'",
            )
            .expect("prepare roots");
        let heads: Vec<String> = stmt
            .query_map(
                params![scope.tenant_id, scope.workspace_id, scope.owner_id],
                |row| row.get(0),
            )
            .expect("query roots")
            .collect::<Result<_, _>>()
            .expect("collect heads");
        for head in heads {
            let mut cursor = Some(head);
            let mut visited = HashSet::new();
            while let Some(revision_id) = cursor {
                if !visited.insert(revision_id.clone()) {
                    break;
                }
                let row: Option<(String, String, Option<String>)> = conn
                    .query_row(
                        "SELECT subjectId, facetId, supersedesRevisionId FROM revisions WHERE revisionId = ?1",
                        params![revision_id],
                        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                    )
                    .ok();
                let Some((subject, facet, supersedes)) = row else {
                    break;
                };
                covered_subjects.insert(subject.clone());
                covered_pairs.insert((subject, facet));
                cursor = supersedes.filter(|value| !value.is_empty());
            }
        }
    }
    let mut stmt = conn
        .prepare(
            "SELECT subjectKey, facetKey, status FROM aliases WHERE tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3",
        )
        .expect("prepare aliases");
    let alias_rows: Vec<(String, String, String)> = stmt
        .query_map(
            params![scope.tenant_id, scope.workspace_id, scope.owner_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("query aliases")
        .collect::<Result<_, _>>()
        .expect("collect aliases");
    for (subject, facet, _status) in alias_rows {
        if facet.is_empty() {
            assert!(
                covered_subjects.contains(&subject),
                "dangling subject-level alias for {subject}"
            );
        } else {
            assert!(
                covered_pairs.contains(&(subject.clone(), facet.clone())),
                "dangling facet alias for {subject}/{facet}"
            );
        }
    }
}

#[test]
fn alias_cascade_purges_orphan_facets_and_keeps_shared_subject() {
    let temp = TempDir::new("alias-cascade-shared");
    let path = temp.ledger_path();
    let scope = scope();
    {
        let mut ledger = Ledger::open(&path).expect("open");
        ledger
            .commit_revision(&scope, &revision("mem-1-rev-1", "mem-1", "desk", "color"), 1, None)
            .expect("mem-1");
        ledger
            .commit_revision(&scope, &revision("mem-2-rev-1", "mem-2", "desk", "material"), 1, None)
            .expect("mem-2");
        put(&mut ledger, "desk", "", "桌子", "zh-CN", AliasKind::Pref, AliasStatus::Active);
        put(&mut ledger, "desk", "color", "颜色", "zh-CN", AliasKind::Alt, AliasStatus::Active);
        put(&mut ledger, "desk", "material", "材料", "zh-CN", AliasKind::Alt, AliasStatus::Active);

        mark_and_purge(&mut ledger, &scope, "mem-1", "rule-mem-1");
        let remaining = ledger.list_aliases(&scope, "desk", None).expect("list aliases");
        let mut texts: Vec<&str> = remaining.iter().map(|alias| alias.text.as_str()).collect();
        texts.sort_unstable();
        assert_eq!(texts, vec!["材料", "桌子"]);
        assert!(
            ledger
                .get_alias(&scope, "desk", "color", "zh-CN", AliasKind::Alt, "颜色")
                .expect("get alias")
                .is_none()
        );

        mark_and_purge(&mut ledger, &scope, "mem-2", "rule-mem-2");
        assert!(ledger.list_aliases(&scope, "desk", None).expect("list").is_empty());
    }
    assert_no_dangling_aliases(&path, &scope);
}

#[test]
fn alias_cascade_keeps_names_when_another_memory_still_covers_the_facet() {
    let temp = TempDir::new("alias-cascade-covered");
    let path = temp.ledger_path();
    let scope = scope();
    {
        let mut ledger = Ledger::open(&path).expect("open");
        ledger
            .commit_revision(&scope, &revision("mem-a-rev-1", "mem-a", "desk", "color"), 1, None)
            .expect("mem-a");
        ledger
            .commit_revision(&scope, &revision("mem-b-rev-1", "mem-b", "desk", "color"), 1, None)
            .expect("mem-b");
        put(&mut ledger, "desk", "color", "颜色", "zh-CN", AliasKind::Pref, AliasStatus::Active);

        mark_and_purge(&mut ledger, &scope, "mem-a", "rule-a");
        assert_eq!(ledger.list_aliases(&scope, "desk", Some("color")).expect("list").len(), 1);

        mark_and_purge(&mut ledger, &scope, "mem-b", "rule-b");
        assert!(ledger.list_aliases(&scope, "desk", None).expect("list").is_empty());
    }
    assert_no_dangling_aliases(&path, &scope);
}

#[test]
fn alias_cascade_removes_all_statuses_for_orphans_and_keeps_other_subjects() {
    let temp = TempDir::new("alias-cascade-statuses");
    let path = temp.ledger_path();
    let scope = scope();
    {
        let mut ledger = Ledger::open(&path).expect("open");
        ledger
            .commit_revision(&scope, &revision("mem-desk-rev-1", "mem-desk", "desk", "color"), 1, None)
            .expect("desk memory");
        ledger
            .commit_revision(&scope, &revision("mem-lamp-rev-1", "mem-lamp", "lamp", "color"), 1, None)
            .expect("lamp memory");
        put(&mut ledger, "desk", "color", "colour", "en", AliasKind::Alt, AliasStatus::Active);
        put(&mut ledger, "desk", "color", "color", "en", AliasKind::Pref, AliasStatus::Candidate);
        put(&mut ledger, "desk", "color", "legacy", "en", AliasKind::Hidden, AliasStatus::Retired);
        put(&mut ledger, "lamp", "", "灯", "zh-CN", AliasKind::Pref, AliasStatus::Active);

        mark_and_purge(&mut ledger, &scope, "mem-desk", "rule-desk");
        assert!(ledger.list_aliases(&scope, "desk", None).expect("desk aliases").is_empty());
        assert_eq!(ledger.list_aliases(&scope, "lamp", None).expect("lamp aliases").len(), 1);
    }
    {
        let conn = Connection::open(&path).expect("raw open");
        let desk_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM aliases WHERE subjectKey = 'desk' AND tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3",
                params![scope.tenant_id, scope.workspace_id, scope.owner_id],
                |row| row.get(0),
            )
            .expect("count desk aliases");
        assert_eq!(desk_count, 0, "active/candidate/retired orphan aliases all purged");
        let lamp_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM aliases WHERE subjectKey = 'lamp' AND tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3",
                params![scope.tenant_id, scope.workspace_id, scope.owner_id],
                |row| row.get(0),
            )
            .expect("count lamp aliases");
        assert_eq!(lamp_count, 1);
    }
    assert_no_dangling_aliases(&path, &scope);
}

#[test]
fn alias_cascade_not_triggered_by_rejected_purge_or_rollback() {
    let scope = scope();
    let mut ledger = Ledger::open_in_memory().expect("open");
    ledger
        .commit_revision(&scope, &revision("mem-1-rev-1", "mem-1", "desk", "color"), 1, None)
        .expect("commit");
    put(&mut ledger, "desk", "color", "颜色", "zh-CN", AliasKind::Pref, AliasStatus::Active);

    let error = ledger
        .purge_erasure(&scope, "mem-1", 1_000)
        .expect_err("no mark yet");
    assert_eq!(error.code(), LedgerErrorCode::MemoryNotFound);
    let other = Scope {
        tenant_id: "other-tenant".to_owned(),
        ..scope.clone()
    };
    let error = ledger
        .purge_erasure(&other, "mem-1", 1_000)
        .expect_err("wrong scope");
    assert_eq!(error.code(), LedgerErrorCode::MemoryScopeDenied);
    assert_eq!(ledger.list_aliases(&scope, "desk", None).expect("aliases").len(), 1);

    ledger
        .mark_erasure(&scope, "mem-1", &memory_rule("mem-1", "rule-1"), 5_000)
        .expect("mark");
    assert_eq!(ledger.list_aliases(&scope, "desk", None).expect("aliases").len(), 1);
    ledger
        .rollback_erasure_mark(&scope, "mem-1")
        .expect("rollback");
    assert_eq!(ledger.list_aliases(&scope, "desk", None).expect("aliases").len(), 1);
    let (root, _) = ledger.read_memory(&scope, "mem-1").expect("readable after rollback");
    assert_eq!(root.generation, 3);
}

#[test]
fn alias_cascade_failure_rolls_back_aliases_and_bodies() {
    let temp = TempDir::new("alias-cascade-rollback");
    let path = temp.ledger_path();
    let scope = scope();
    {
        let mut ledger = Ledger::open(&path).expect("open");
        ledger
            .commit_revision(&scope, &revision("mem-1-rev-1", "mem-1", "desk", "color"), 1, None)
            .expect("commit");
        put(&mut ledger, "desk", "color", "颜色", "zh-CN", AliasKind::Pref, AliasStatus::Active);
        put(&mut ledger, "desk", "", "桌子", "zh-CN", AliasKind::Pref, AliasStatus::Active);
        ledger
            .mark_erasure(&scope, "mem-1", &memory_rule("mem-1", "rule-1"), 5_000)
            .expect("mark");
    }
    {
        let conn = Connection::open(&path).expect("raw open");
        conn.execute_batch(
            "CREATE TRIGGER fail_alias_delete BEFORE DELETE ON aliases BEGIN SELECT RAISE(ABORT, 'injected cascade failure'); END;",
        )
        .expect("install trigger");
    }
    {
        let mut ledger = Ledger::open(&path).expect("reopen");
        let error = ledger
            .purge_erasure(&scope, "mem-1", 6_000)
            .expect_err("cascade must fail");
        assert_eq!(error.code(), LedgerErrorCode::MemoryPurgeIncomplete);
        assert!(ledger.get_revision("mem-1-rev-1").expect("lookup").is_some());
        assert_eq!(ledger.list_aliases(&scope, "desk", None).expect("aliases").len(), 2);
        let root = ledger.get_root(&scope, "mem-1").expect("root").expect("exists");
        assert_eq!(root.head_revision_id, "mem-1-rev-1");
        assert!(root.erasure_receipt.as_deref().is_some_and(|text| text.contains("\"marked\"")));
    }
    {
        let conn = Connection::open(&path).expect("raw open");
        conn.execute_batch("DROP TRIGGER fail_alias_delete;").expect("drop trigger");
    }
    {
        let mut ledger = Ledger::open(&path).expect("reopen clean");
        let report = ledger
            .purge_erasure(&scope, "mem-1", 6_000)
            .expect("purge after trigger removal");
        assert_eq!(report.aliases_purged, 2);
        assert!(ledger.list_aliases(&scope, "desk", None).expect("aliases").is_empty());
    }
    assert_no_dangling_aliases(&path, &scope);
}
