// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_plugin_sidecar::adapter::{
    CordisLifecycle, DegradeReason, LifecycleEvent, LifecycleState, RecallOwner,
    resolve_recall_owner,
};

#[test]
fn apply_is_non_blocking_and_reapply_after_stop_is_allowed() {
    let mut lifecycle = CordisLifecycle::new();
    assert_eq!(lifecycle.state(), LifecycleState::Created);
    lifecycle.apply().unwrap();
    assert_eq!(lifecycle.state(), LifecycleState::Starting);
    assert_eq!(lifecycle.history(), &[LifecycleEvent::Applied]);
    assert!(lifecycle.injects_pre_step_recall(true, true) == false);
    assert!(lifecycle.tools_available());

    lifecycle.mark_running().unwrap();
    assert_eq!(lifecycle.state(), LifecycleState::Running);
    assert!(lifecycle.injects_pre_step_recall(true, true));
    assert!(!lifecycle.injects_pre_step_recall(false, true));
    assert!(!lifecycle.injects_pre_step_recall(true, false));

    lifecycle.request_stop().unwrap();
    assert_eq!(lifecycle.state(), LifecycleState::Stopping);
    lifecycle.mark_stopped().unwrap();
    assert_eq!(lifecycle.state(), LifecycleState::Stopped);
    assert!(!lifecycle.tools_available());

    lifecycle.apply().unwrap();
    assert_eq!(lifecycle.state(), LifecycleState::Starting);
    assert_eq!(
        lifecycle.history(),
        &[
            LifecycleEvent::Applied,
            LifecycleEvent::Started,
            LifecycleEvent::StopRequested,
            LifecycleEvent::Stopped,
            LifecycleEvent::Applied,
        ]
    );
}

#[test]
fn yield_to_substrate_agent_keeps_tools_and_pointer_and_resume_restores_recall() {
    let mut lifecycle = CordisLifecycle::new();
    lifecycle.apply().unwrap();
    lifecycle.mark_running().unwrap();

    assert!(lifecycle.set_recall_owner(RecallOwner::SubstrateAgent).unwrap());
    assert_eq!(lifecycle.state(), LifecycleState::Yielding);
    assert_eq!(lifecycle.recall_owner(), RecallOwner::SubstrateAgent);
    assert!(!lifecycle.injects_pre_step_recall(true, true));
    assert!(lifecycle.tools_available());
    assert!(matches!(
        lifecycle.history().last(),
        Some(LifecycleEvent::Yielded {
            to: RecallOwner::SubstrateAgent
        })
    ));

    // 幂等：相同归属不产生新事件。
    let history_len = lifecycle.history().len();
    assert!(!lifecycle.set_recall_owner(RecallOwner::SubstrateAgent).unwrap());
    assert_eq!(lifecycle.history().len(), history_len);

    assert!(lifecycle.set_recall_owner(RecallOwner::HostMemory).unwrap());
    assert_eq!(lifecycle.state(), LifecycleState::Running);
    assert!(lifecycle.injects_pre_step_recall(true, true));
    assert_eq!(lifecycle.history().last(), Some(&LifecycleEvent::Resumed));
}

#[test]
fn yield_owner_resolution_matches_full_form_contract() {
    assert_eq!(resolve_recall_owner(false, Some("agent")), RecallOwner::HostMemory);
    assert_eq!(resolve_recall_owner(true, Some("host")), RecallOwner::HostMemory);
    assert_eq!(resolve_recall_owner(true, None), RecallOwner::HostMemory);
    assert_eq!(resolve_recall_owner(true, Some("agent")), RecallOwner::SubstrateAgent);
}

#[test]
fn degrade_recover_and_fail_paths_are_explicit() {
    let mut lifecycle = CordisLifecycle::new();
    lifecycle.apply().unwrap();
    lifecycle.mark_running().unwrap();

    lifecycle.degrade(DegradeReason::SidecarUnavailable).unwrap();
    assert_eq!(lifecycle.state(), LifecycleState::Degraded);
    assert!(!lifecycle.injects_pre_step_recall(true, true));
    assert!(lifecycle.tools_available());
    assert_eq!(
        lifecycle.history().last(),
        Some(&LifecycleEvent::Degraded {
            reason: DegradeReason::SidecarUnavailable
        })
    );

    lifecycle.recover().unwrap();
    assert_eq!(lifecycle.state(), LifecycleState::Running);

    lifecycle.degrade(DegradeReason::SidecarRestartExhausted).unwrap();
    lifecycle.recover().unwrap();
    lifecycle.fail("sidecar_fatal").unwrap();
    assert_eq!(lifecycle.state(), LifecycleState::Failed);
    assert_eq!(
        lifecycle.history().last(),
        Some(&LifecycleEvent::Failed {
            category: "sidecar_fatal"
        })
    );
    lifecycle.request_stop().unwrap();
    lifecycle.mark_stopped().unwrap();
    assert_eq!(lifecycle.state(), LifecycleState::Stopped);
}

#[test]
fn degrade_while_yielding_recovers_back_to_yielding() {
    let mut lifecycle = CordisLifecycle::new();
    lifecycle.set_recall_owner(RecallOwner::SubstrateAgent).unwrap();
    lifecycle.apply().unwrap();
    lifecycle.mark_running().unwrap();
    assert_eq!(lifecycle.state(), LifecycleState::Yielding);

    lifecycle.degrade(DegradeReason::SidecarUnavailable).unwrap();
    lifecycle.recover().unwrap();
    assert_eq!(lifecycle.state(), LifecycleState::Yielding);
    assert!(!lifecycle.injects_pre_step_recall(true, true));
    assert!(lifecycle.tools_available());
}

#[test]
fn invalid_transitions_return_errors() {
    let mut lifecycle = CordisLifecycle::new();
    assert!(lifecycle.mark_running().is_err());
    assert!(lifecycle.recover().is_err());
    assert!(lifecycle.degrade(DegradeReason::TelemetryDisabled).is_err());
    assert!(lifecycle.mark_stopped().is_err());
    lifecycle.apply().unwrap();
    assert!(lifecycle.apply().is_err());
    lifecycle.mark_running().unwrap();
    assert!(lifecycle.apply().is_err());
    assert!(lifecycle.mark_running().is_err());
}

#[test]
fn degrade_reason_codes_use_existing_vocabulary() {
    assert_eq!(DegradeReason::SidecarUnavailable.code(), "MEMORY_PANEL_UNAVAILABLE");
    assert_eq!(
        DegradeReason::SidecarRestartExhausted.code(),
        "MEMORY_PANEL_UNAVAILABLE"
    );
    assert_eq!(DegradeReason::TelemetryDisabled.code(), "MEMORY_TELEMETRY_DISABLED");
    assert_eq!(DegradeReason::P2Disabled.code(), "MEMORY_DISABLED");
}
