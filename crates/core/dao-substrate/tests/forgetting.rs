// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_substrate::*;

fn base(kind: MemoryKind) -> ForgettingInput {
    ForgettingInput {
        kind,
        age_ms: 1,
        compress_after_ms: 1000,
        access_count: 0,
        has_sources: false,
        consent: false,
    }
}

#[test]
fn plan_forgetting_asks_consent_before_identity_or_relationship_removal() {
    let identity = plan_forgetting(base(MemoryKind::Identity));
    assert_eq!(identity.action, ForgettingAction::AskConsent);
    assert_eq!(identity.reason, ForgettingReason::IdentityNeedsConsent);
    let relationship = plan_forgetting(ForgettingInput {
        consent: true,
        access_count: 3,
        ..base(MemoryKind::Relationship)
    });
    assert_eq!(relationship.action, ForgettingAction::Keep);
    assert_eq!(relationship.reason, ForgettingReason::ActiveUse);
}

#[test]
fn plan_forgetting_keeps_actively_used_or_sourced_values() {
    let active = plan_forgetting(ForgettingInput {
        access_count: 3,
        ..base(MemoryKind::Observation)
    });
    assert_eq!(active.action, ForgettingAction::Keep);
    assert_eq!(active.reason, ForgettingReason::ActiveUse);
    let sourced = plan_forgetting(ForgettingInput {
        has_sources: true,
        age_ms: 5000,
        ..base(MemoryKind::Observation)
    });
    assert_eq!(sourced.action, ForgettingAction::Keep);
    assert_eq!(sourced.reason, ForgettingReason::Sourced);
}

#[test]
fn plan_forgetting_compresses_stale_unsourced_observations() {
    let decision = plan_forgetting(ForgettingInput {
        age_ms: 1000,
        ..base(MemoryKind::Observation)
    });
    assert_eq!(decision.action, ForgettingAction::Compress);
    assert_eq!(decision.reason, ForgettingReason::LowAccess);
}
