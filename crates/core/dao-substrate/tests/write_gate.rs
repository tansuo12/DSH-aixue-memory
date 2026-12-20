// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_substrate::*;

fn base() -> WriteGateInput {
    WriteGateInput {
        trigger: None,
        direct_user_statement: false,
        task_requires: false,
        conflict: false,
        sources: 1,
    }
}

#[test]
fn decide_write_writes_a_direct_explicit_user_fact() {
    let decision = decide_write(WriteGateInput {
        trigger: Some(WriteTrigger::ExplicitStatement),
        direct_user_statement: true,
        ..base()
    });
    assert_eq!(decision.action, WriteGateAction::Write);
    assert_eq!(decision.reason, WriteGateReason::ExplicitUserFact);
    assert_eq!(decision.trigger, Some(WriteTrigger::ExplicitStatement));
}

#[test]
fn decide_write_holds_inferred_or_outcome_evidence_as_candidate() {
    let decision = decide_write(WriteGateInput {
        trigger: Some(WriteTrigger::OutcomeFeedback),
        ..base()
    });
    assert_eq!(decision.action, WriteGateAction::Candidate);
    assert_eq!(decision.reason, WriteGateReason::NeedsConfirmation);
    assert_eq!(decision.trigger, Some(WriteTrigger::OutcomeFeedback));
}

#[test]
fn decide_write_sends_contradiction_or_conflict_to_review() {
    let contradiction = decide_write(WriteGateInput {
        trigger: Some(WriteTrigger::Contradiction),
        ..base()
    });
    assert_eq!(contradiction.action, WriteGateAction::Review);
    assert_eq!(contradiction.reason, WriteGateReason::Conflict);
    assert_eq!(contradiction.trigger, Some(WriteTrigger::Contradiction));

    let conflict = decide_write(WriteGateInput {
        trigger: Some(WriteTrigger::ExplicitStatement),
        direct_user_statement: true,
        conflict: true,
        ..base()
    });
    assert_eq!(conflict.action, WriteGateAction::Review);
    assert_eq!(conflict.reason, WriteGateReason::Conflict);
    assert_eq!(conflict.trigger, Some(WriteTrigger::ExplicitStatement));
}

#[test]
fn decide_write_keeps_task_required_candidate_and_rejects_missing_trigger() {
    let task = decide_write(WriteGateInput {
        trigger: Some(WriteTrigger::TaskRequirement),
        task_requires: true,
        ..base()
    });
    assert_eq!(task.action, WriteGateAction::Candidate);
    assert_eq!(task.reason, WriteGateReason::TaskRequires);
    assert_eq!(task.trigger, Some(WriteTrigger::TaskRequirement));

    let rejected = decide_write(base());
    assert_eq!(rejected.action, WriteGateAction::Reject);
    assert_eq!(rejected.reason, WriteGateReason::NoTrigger);
    assert_eq!(rejected.trigger, None);
}
