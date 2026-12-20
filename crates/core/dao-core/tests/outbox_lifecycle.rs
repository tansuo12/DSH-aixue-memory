// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
mod common;

use common::{TempDir, load_fixture, scope, valid_revision};
use dao_core::ledger::{
    IngestCandidate, IngestRecord, IngestStatus, Ledger, LedgerBatch, LedgerErrorCode,
    LedgerOptions, OutboxLimits, Scope, SettleReason, ViolationCode, operation_id_for,
};
use serde_json::json;

fn candidate(subject: &str, facet: &str, body: &str) -> IngestCandidate {
    IngestCandidate::from_json(
        &json!({
            "subjectId": subject,
            "facetId": facet,
            "body": body,
        }),
        "candidate",
    )
    .expect("valid candidate")
}

fn fixture_ingest_records(relative: &str) -> Vec<IngestRecord> {
    let fixture = load_fixture(relative);
    fixture["records"]
        .as_object()
        .expect("records object")
        .values()
        .map(|record| IngestRecord::from_json(record).expect("fixture ingest record"))
        .collect()
}

fn enqueue_one(
    ledger: &mut Ledger,
    scope: &Scope,
    source_ref: &str,
    with_candidate: bool,
) -> String {
    let candidate = with_candidate.then(|| candidate("desk", "color", "synthetic outbox body"));
    ledger
        .enqueue(
            scope,
            source_ref,
            "extractor-v1",
            "synthetic outbox write",
            candidate.as_ref(),
        )
        .expect("enqueue")
}

#[test]
fn outbox_natural_fixture_roundtrip_lease_complete_idempotency() {
    let scope = scope();
    let records = fixture_ingest_records("outbox/outbox-natural.json");
    assert_eq!(records.len(), 4);
    for record in &records {
        assert_eq!(
            operation_id_for(&scope, &record.source_ref, &record.extractor_version),
            record.operation_id,
            "deterministic operation id matches fixture"
        );
    }
    let mut ledger = Ledger::open_in_memory().expect("open ledger");
    let mut batch = LedgerBatch::default();
    batch.ingest = records.clone();
    ledger.write_batch(&batch).expect("load outbox fixture");

    let listed = ledger
        .list_ingest(&scope.tenant_id, "session:synth-alpha#", 10)
        .expect("list ingest");
    assert_eq!(listed.len(), 4);
    assert_eq!(listed.len(), records.len());
    let fixture_lease = records
        .iter()
        .find(|record| record.status == IngestStatus::Leased)
        .expect("leased fixture record");
    assert_eq!(fixture_lease.attempt, 1);
    assert_eq!(fixture_lease.lease_until, Some(1_800_000_060_000));

    let fixture_pending = records
        .iter()
        .find(|record| record.status == IngestStatus::Pending)
        .expect("pending fixture record");
    let leased = ledger
        .lease(1_800_000_000_000, 1_000)
        .expect("lease")
        .expect("pending record is due");
    assert_eq!(leased.operation_id, fixture_pending.operation_id);
    assert_eq!(leased.status, IngestStatus::Leased);
    assert_eq!(leased.attempt, 1);
    assert_eq!(leased.lease_until, Some(1_800_000_001_000));
    assert_eq!(leased.candidate, fixture_pending.candidate);

    let completed = ledger
        .complete(&leased.operation_id, "rev-natural-1")
        .expect("complete");
    assert_eq!(completed.status, IngestStatus::Committed);
    assert_eq!(completed.result_revision_id.as_deref(), Some("rev-natural-1"));
    let again = ledger
        .complete(&leased.operation_id, "rev-other")
        .expect("idempotent complete");
    assert_eq!(again, completed);
    assert!(ledger.lease(1_800_000_000_500, 1_000).expect("lease").is_none());
}

#[test]
fn outbox_enqueue_idempotent_lease_extract_stage_complete_flow() {
    let scope = scope();
    let mut ledger = Ledger::open_in_memory().expect("open ledger");
    let candidate_value = candidate("desk", "color", "body");
    let first = ledger
        .enqueue(
            &scope,
            "session:flow#1",
            "extractor-v1",
            "initial reason",
            Some(&candidate_value),
        )
        .expect("enqueue first");
    assert_eq!(first, operation_id_for(&scope, "session:flow#1", "extractor-v1"));
    let duplicate = ledger
        .enqueue(
            &scope,
            "session:flow#1",
            "extractor-v1",
            "different reason ignored",
            None,
        )
        .expect("duplicate enqueue is idempotent");
    assert_eq!(duplicate, first);
    let stored = ledger
        .get_ingest(&first)
        .expect("get ingest")
        .expect("stored");
    assert_eq!(stored.change_reason, "initial reason");
    assert_eq!(stored.status, IngestStatus::Pending);
    assert_eq!(stored.attempt, 0);
    assert_eq!(stored.candidate, Some(candidate_value.clone()));

    let leased = ledger.lease(100, 1_000).expect("lease").expect("leased");
    assert_eq!(leased.operation_id, first);
    assert_eq!(leased.status, IngestStatus::Leased);
    assert_eq!(leased.attempt, 1);
    assert_eq!(leased.lease_until, Some(1_100));

    let extracted = ledger
        .extract(&first, "rev-flow-1")
        .expect("extract from leased");
    assert_eq!(extracted.status, IngestStatus::Extracted);
    assert_eq!(extracted.result_revision_id.as_deref(), Some("rev-flow-1"));
    assert_eq!(extracted.lease_until, None);
    let extracted_again = ledger
        .extract(&first, "rev-flow-1")
        .expect("duplicate extract is idempotent");
    assert_eq!(extracted_again, extracted);

    let staged_candidates = vec![
        candidate("desk", "color", "body-a"),
        candidate("desk", "material", "body-b"),
    ];
    let staged = ledger
        .stage(&first, &staged_candidates, "rev-flow-2")
        .expect("stage from extracted");
    assert_eq!(staged.status, IngestStatus::Extracted);
    assert_eq!(staged.result_revision_id.as_deref(), Some("rev-flow-2"));
    assert_eq!(staged.candidates, Some(staged_candidates.clone()));

    let completed = ledger
        .complete(&first, "rev-flow-2")
        .expect("complete staged");
    assert_eq!(completed.status, IngestStatus::Committed);
    assert_eq!(completed.result_revision_id.as_deref(), Some("rev-flow-2"));
    let completed_again = ledger
        .complete(&first, "rev-other")
        .expect("idempotent complete");
    assert_eq!(completed_again, completed);
    assert!(ledger.lease(1_000, 1_000).expect("no due").is_none());
}

#[test]
fn outbox_retry_backoff_then_dead_letter() {
    let scope = scope();
    let mut ledger = Ledger::open_in_memory().expect("open ledger");
    let id = enqueue_one(&mut ledger, &scope, "session:retry#1", false);
    let limits = OutboxLimits::default();
    assert_eq!(limits.max_attempts, 3);
    assert_eq!(limits.base_backoff_ms, 1_000);

    let mut now = 100;
    for attempt in 1..=3 {
        let leased = ledger
            .lease(now, 1_000)
            .expect("lease")
            .expect("due retry");
        assert_eq!(leased.operation_id, id);
        assert_eq!(leased.attempt, attempt);
        let failed = ledger
            .fail(&id, "transient extractor failure", now)
            .expect("fail");
        assert_eq!(failed.lease_until, None);
        assert_eq!(failed.error.as_deref(), Some("transient extractor failure"));
        if attempt < 3 {
            assert_eq!(failed.status, IngestStatus::RetryWait);
            let expected_backoff = 1_000 * (1_i64 << (attempt - 1));
            assert_eq!(failed.next_attempt_at, Some(now + expected_backoff));
        } else {
            assert_eq!(failed.status, IngestStatus::DeadLettered);
            assert_eq!(failed.next_attempt_at, None);
        }
        now += 10_000;
    }
    assert!(
        ledger.lease(now, 1_000).expect("dead skipped").is_none(),
        "dead-lettered operation must not be leased again"
    );
    assert_eq!(ledger.reconcile().expect("reconcile skips dead"), 0);
}

#[test]
fn outbox_staging_reconcile_and_expired_lease_survive_restart() {
    let temp = TempDir::new("outbox-restart");
    let path = temp.ledger_path();
    let scope = scope();
    let staged_candidates = vec![
        candidate("desk", "color", "staged-a"),
        candidate("desk", "height", "staged-b"),
    ];
    let (op_staged, op_committed, op_expired) = {
        let mut ledger = Ledger::open(&path).expect("open");
        let op_staged = enqueue_one(&mut ledger, &scope, "session:restart#1", false);
        ledger.lease(0, 1_000).expect("lease staged").expect("leased");
        let staged = ledger
            .stage(&op_staged, &staged_candidates, "rev-staged-0")
            .expect("stage");
        assert_eq!(staged.status, IngestStatus::Extracted);
        assert_eq!(staged.candidates, Some(staged_candidates.clone()));

        let op_committed = enqueue_one(&mut ledger, &scope, "session:restart#2", false);
        let revision = valid_revision("rev-reconcile-1", "mem-reconcile", None);
        ledger
            .commit_revision(&scope, &revision, 1, None)
            .expect("commit result revision");
        let leased = ledger
            .lease(100, 1_000)
            .expect("lease committed op")
            .expect("leased");
        assert_eq!(leased.operation_id, op_committed);
        ledger
            .extract(&op_committed, "rev-reconcile-1")
            .expect("extract");

        let op_expired = enqueue_one(&mut ledger, &scope, "session:restart#3", false);
        let leased = ledger
            .lease(100, 1_000)
            .expect("lease expired op")
            .expect("leased");
        assert_eq!(leased.operation_id, op_expired);
        assert_eq!(leased.lease_until, Some(1_100));
        (op_staged, op_committed, op_expired)
    };

    let mut ledger = Ledger::open(&path).expect("reopen after restart");
    let staged = ledger
        .get_ingest(&op_staged)
        .expect("get staged")
        .expect("staged exists");
    assert_eq!(staged.status, IngestStatus::Extracted);
    assert_eq!(staged.candidates, Some(staged_candidates.clone()));

    let reclaimed = ledger
        .lease(2_000, 1_000)
        .expect("lease expired after restart")
        .expect("expired lease is reclaimed");
    assert_eq!(reclaimed.operation_id, op_expired);
    assert_eq!(reclaimed.attempt, 2);
    assert_eq!(reclaimed.lease_until, Some(3_000));

    assert_eq!(ledger.reconcile().expect("reconcile"), 1);
    let reconciled_commit = ledger
        .get_ingest(&op_committed)
        .expect("get committed")
        .expect("exists");
    assert_eq!(reconciled_commit.status, IngestStatus::Committed);
    assert_eq!(reconciled_commit.lease_until, None);

    let requeued = ledger
        .get_ingest(&op_staged)
        .expect("get staged")
        .expect("exists");
    assert_eq!(requeued.status, IngestStatus::Pending);
    assert_eq!(requeued.candidates, Some(staged_candidates));
    assert_eq!(requeued.next_attempt_at, Some(0));
    assert_eq!(requeued.attempt, 0);

    let requeued_leased = ledger
        .get_ingest(&op_expired)
        .expect("get expired")
        .expect("exists");
    assert_eq!(requeued_leased.status, IngestStatus::Pending);
    assert_eq!(requeued_leased.lease_until, None);
    assert_eq!(requeued_leased.attempt, 1);
}

#[test]
fn outbox_settle_and_record_dedupe_idempotency() {
    let scope = scope();
    let mut ledger = Ledger::open_in_memory().expect("open ledger");
    let no_candidate = enqueue_one(&mut ledger, &scope, "session:settle#1", false);
    let settled = ledger
        .settle(&no_candidate, SettleReason::NoCandidate)
        .expect("settle no-candidate");
    assert_eq!(settled.status, IngestStatus::Committed);
    assert_eq!(settled.error.as_deref(), Some("MEMORY_NO_CANDIDATE"));
    assert_eq!(settled.result_revision_id, None);
    let settled_again = ledger
        .settle(&no_candidate, SettleReason::Erased)
        .expect("settle idempotent");
    assert_eq!(settled_again, settled);

    let erased = enqueue_one(&mut ledger, &scope, "session:settle#2", false);
    let settled_erased = ledger
        .settle(&erased, SettleReason::Erased)
        .expect("settle erased");
    assert_eq!(settled_erased.error.as_deref(), Some("MEMORY_ERASED_SOURCE"));

    let dedupe_op = enqueue_one(&mut ledger, &scope, "session:dedupe#1", true);
    let first = ledger
        .record_dedupe(&dedupe_op, "mem-canonical-a", 500)
        .expect("record first dedupe");
    assert_eq!(
        first.dedupe.as_ref().map(|value| value.canonical_memory_id.as_str()),
        Some("mem-canonical-a")
    );
    let repeated = ledger
        .record_dedupe(&dedupe_op, "mem-canonical-a", 550)
        .expect("same canonical id does not duplicate");
    assert_eq!(
        repeated.dedupe.as_ref().map(|value| value.canonical_memory_id.as_str()),
        Some("mem-canonical-a")
    );
    let merged = ledger
        .record_dedupe(&dedupe_op, "mem-canonical-b", 600)
        .expect("record second dedupe");
    assert_eq!(
        merged.dedupe.as_ref().map(|value| value.canonical_memory_id.as_str()),
        Some("mem-canonical-a,mem-canonical-b")
    );
    ledger
        .lease(1_000, 1_000)
        .expect("lease")
        .expect("dedupe op leased");
    ledger
        .complete(&dedupe_op, "rev-dedupe-1")
        .expect("complete");
    let committed_dedupe = ledger
        .record_dedupe(&dedupe_op, "mem-late", 800)
        .expect("committed dedupe is idempotent");
    assert_eq!(
        committed_dedupe
            .dedupe
            .as_ref()
            .map(|value| value.canonical_memory_id.as_str()),
        Some("mem-canonical-a,mem-canonical-b")
    );
}

#[test]
fn outbox_boundary_fixture_reclaims_expired_lease_and_fail_dead_letters() {
    let records = fixture_ingest_records("outbox/outbox-boundary.json");
    assert_eq!(records.len(), 7);
    let mut ledger = Ledger::open_in_memory().expect("open ledger");
    let mut ordered = records.clone();
    ordered.sort_by_key(|record| usize::from(record.status != IngestStatus::Leased));
    let mut batch = LedgerBatch::default();
    batch.ingest = ordered;
    ledger.write_batch(&batch).expect("load boundary fixture");

    let expired = records
        .iter()
        .find(|record| record.status == IngestStatus::Leased)
        .expect("leased boundary record");
    assert_eq!(expired.lease_until, Some(0));
    assert_eq!(expired.attempt, 3);
    let leased = ledger
        .lease(0, 1_000)
        .expect("lease expired")
        .expect("expired leased row is reclaimed");
    assert_eq!(leased.operation_id, expired.operation_id);
    assert_eq!(leased.status, IngestStatus::Leased);
    assert_eq!(leased.attempt, 4);
    assert_eq!(leased.lease_until, Some(1_000));

    let failed = ledger
        .fail(&expired.operation_id, "boundary expired lease failure", 1_000)
        .expect("fail at attempt limit");
    assert_eq!(failed.status, IngestStatus::DeadLettered);
    assert_eq!(failed.next_attempt_at, None);
    assert_eq!(failed.lease_until, None);
    let pending = records
        .iter()
        .find(|record| record.status == IngestStatus::Pending)
        .expect("pending record");
    let next = ledger
        .lease(100_000, 1_000)
        .expect("lease pending")
        .expect("only the pending record is due");
    assert_eq!(next.operation_id, pending.operation_id);
    assert_eq!(next.attempt, 1);
    assert!(ledger.lease(100_000, 1_000).expect("no other due").is_none());
    assert_eq!(ledger.reconcile().expect("reconcile"), 0);

    let review = records
        .iter()
        .find(|record| record.status == IngestStatus::Review)
        .expect("review record");
    assert_eq!(
        ledger.get_ingest(&review.operation_id).expect("get").expect("exists").status,
        IngestStatus::Review
    );
    let extracted = records
        .iter()
        .find(|record| record.status == IngestStatus::Extracted)
        .expect("extracted record");
    let stored = ledger
        .get_ingest(&extracted.operation_id)
        .expect("get extracted")
        .expect("exists");
    assert_eq!(
        stored.dedupe.as_ref().map(|value| value.canonical_memory_id.as_str()),
        Some("mem-desk-color")
    );
}

#[test]
fn outbox_illegal_transitions_return_stable_code_and_missing_returns_not_found() {
    let scope = scope();
    let mut ledger = Ledger::open_in_memory().expect("open ledger");
    let id = enqueue_one(&mut ledger, &scope, "session:pending#1", true);

    for error in [
        ledger.extract(&id, "rev-x").expect_err("extract pending"),
        ledger
            .stage(&id, &[candidate("desk", "color", "body")], "rev-x")
            .expect_err("stage pending"),
        ledger.fail(&id, "boom", 100).expect_err("fail pending"),
        ledger.complete(&id, "rev-x").expect_err("complete pending"),
    ] {
        assert_eq!(error.code(), LedgerErrorCode::LedgerOutboxTransitionInvalid);
        assert_eq!(error.code().as_str(), "LEDGER_OUTBOX_TRANSITION_INVALID");
    }

    ledger.lease(100, 1_000).expect("lease").expect("leased");
    ledger.complete(&id, "rev-x").expect("complete");
    for error in [
        ledger.extract(&id, "rev-x").expect_err("extract committed"),
        ledger
            .stage(&id, &[candidate("desk", "color", "body")], "rev-x")
            .expect_err("stage committed"),
        ledger.fail(&id, "boom", 100).expect_err("fail committed"),
    ] {
        assert_eq!(error.code(), LedgerErrorCode::LedgerOutboxTransitionInvalid);
    }

    for error in [
        ledger.extract("missing", "rev-x").expect_err("extract missing"),
        ledger
            .stage("missing", &[candidate("desk", "color", "body")], "rev-x")
            .expect_err("stage missing"),
        ledger.fail("missing", "boom", 100).expect_err("fail missing"),
        ledger.complete("missing", "rev-x").expect_err("complete missing"),
        ledger
            .settle("missing", SettleReason::NoCandidate)
            .expect_err("settle missing"),
        ledger
            .record_dedupe("missing", "mem-1", 100)
            .expect_err("dedupe missing"),
    ] {
        assert_eq!(error.code(), LedgerErrorCode::MemoryNotFound);
    }

    let pending2 = enqueue_one(&mut ledger, &scope, "session:pending#2", false);
    for error in [
        ledger.stage(&pending2, &[], "rev-x").expect_err("empty stage"),
        ledger
            .stage(
                &pending2,
                &vec![candidate("desk", "color", "body"); 9],
                "rev-x",
            )
            .expect_err("too many staged"),
        ledger
            .fail(&pending2, &"e".repeat(513), 100)
            .expect_err("oversized error"),
        ledger.lease(-1, 1_000).expect_err("negative now"),
        ledger.lease(0, -1).expect_err("negative lease"),
    ] {
        assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);
    }
}

#[test]
fn outbox_enqueue_governance_capacity_and_invalid_candidate() {
    let scope = scope();
    let mut ledger = Ledger::open_in_memory().expect("open ledger");
    let error = ledger
        .enqueue(&scope, " ", "extractor-v1", " ", None)
        .expect_err("blank source and reason refused");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);
    assert_eq!(
        error.violations(),
        &[
            ViolationCode::MissingSource,
            ViolationCode::MissingChangeReason
        ]
    );
    let error = ledger
        .enqueue(&scope, "session:x", "", "reason", None)
        .expect_err("empty extractor version refused");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);
    let bad_candidate = IngestCandidate::from_json(
        &json!({
            "subjectId": "desk",
            "facetId": "color",
            "body": "body",
            "aliases": ["a", "b", "c", "d", "e"]
        }),
        "candidate",
    )
    .expect_err("five aliases exceed contract max 4");
    assert_eq!(bad_candidate.code(), LedgerErrorCode::MemoryInputInvalid);

    let options = LedgerOptions {
        capacity: dao_core::ledger::StoreCapacity {
            max_ingest: 1,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut capped = Ledger::open_in_memory_with_options(options).expect("open capped");
    let first = capped
        .enqueue(&scope, "session:cap#1", "v1", "cap test", None)
        .expect("first ingest fits");
    let duplicate = capped
        .enqueue(&scope, "session:cap#1", "v1", "cap test", None)
        .expect("duplicate still fits");
    assert_eq!(first, duplicate);
    let error = capped
        .enqueue(&scope, "session:cap#2", "v1", "cap test", None)
        .expect_err("queue full");
    assert_eq!(error.code(), LedgerErrorCode::MemoryQueueFull);
}

#[test]
fn outbox_limits_are_configurable() {
    let scope = scope();
    let options = LedgerOptions {
        outbox: OutboxLimits {
            max_attempts: 1,
            base_backoff_ms: 5,
        },
        ..Default::default()
    };
    let mut ledger = Ledger::open_in_memory_with_options(options).expect("open");
    let id = enqueue_one(&mut ledger, &scope, "session:limit#1", false);
    ledger.lease(10, 100).expect("lease").expect("leased");
    let failed = ledger.fail(&id, "fail once", 10).expect("fail");
    assert_eq!(failed.status, IngestStatus::DeadLettered);
}
