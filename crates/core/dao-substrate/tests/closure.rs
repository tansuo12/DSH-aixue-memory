// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_substrate::*;

#[test]
fn assess_closure_stops_when_confidence_rises_sources_stable_single_hypothesis() {
    let result = assess_closure(ClosureInput {
        confidence_series: vec![0.4, 0.5, 0.6],
        source_set_stable: true,
        hypothesis_count: 1,
        new_evidence: false,
        repeated_action: true,
    });
    assert!(result.closed);
    assert_eq!(result.action, ClosureAction::Stop);
    assert!(result.signals.contains(&ClosureSignal::ConfidenceMonotonic));
}

#[test]
fn assess_closure_asks_when_same_action_repeats_without_new_verification() {
    let result = assess_closure(ClosureInput {
        confidence_series: vec![0.6, 0.5],
        source_set_stable: false,
        hypothesis_count: 2,
        new_evidence: false,
        repeated_action: true,
    });
    assert!(!result.closed);
    assert_eq!(result.action, ClosureAction::Ask);
}

#[test]
fn assess_closure_continues_while_new_evidence_or_several_hypotheses_remain() {
    let result = assess_closure(ClosureInput {
        confidence_series: vec![0.3, 0.4],
        source_set_stable: true,
        hypothesis_count: 2,
        new_evidence: true,
        repeated_action: false,
    });
    assert!(!result.closed);
    assert_eq!(result.action, ClosureAction::Continue);
}
