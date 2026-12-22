// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

#![cfg(unix)]

mod adapter_support;

use dao_plugin_sidecar::adapter::{
    DegradeReason, LifecycleState, PluginAdapter, SidecarSupervisor, StartupCategory,
    SupervisorPolicy,
};
use serde_json::json;

use adapter_support::*;

fn fast_policy(max_restarts: u32) -> SupervisorPolicy {
    SupervisorPolicy {
        startup_timeout_ms: 5_000,
        shutdown_timeout_ms: 2_000,
        max_restarts,
        restart_backoff_ms: 0,
        poll_interval_ms: 10,
    }
}

#[cfg(unix)]
#[test]
fn supervisor_starts_initializes_and_stops_with_empty_stdout() {
    let dir = temp_dir("sup-direct");
    let config_path = write_config(&dir, &base_config_value());
    let config = sidecar_config(&dir, Some(&config_path));
    let socket = config.socket_path.clone().unwrap();
    let mut supervisor =
        SidecarSupervisor::new(sidecar_bin().into(), config, fast_policy(1)).unwrap();
    let mut bridge = supervisor.start().unwrap();
    assert_eq!(supervisor.spawn_count(), 1);
    assert!(supervisor.pid().is_some());
    let info = bridge.initialize_info().expect("initialize info").clone();
    assert_eq!(info.protocol, "dsh-dao-sidecar");
    assert_eq!(info.protocol_version, "1.0");
    assert!(info.methods.contains(&"status/get".to_owned()));
    assert_eq!(
        info.adr_entries,
        ["write_facet", "assemble_context", "awaken", "check_capability"]
    );

    let ping = bridge.call("ping", None);
    assert_eq!(ping.value().unwrap()["pong"], true);
    assert_eq!(ping.value().unwrap()["protocolVersion"], "1.0");

    bridge.shutdown().unwrap();
    let exit = supervisor.stop_child(3_000).expect("child exit");
    assert!(exit.success, "graceful shutdown should exit 0: {exit:?}");
    assert_eq!(exit.code, Some(0));
    assert_eq!(exit.stdout_bytes, 0, "sidecar stdout must stay empty");
    let private_path = dir.display().to_string();
    assert!(exit.stderr_tail.iter().all(|line| !line.contains(&private_path)));
    assert!(!socket.exists(), "graceful stop must remove the socket");
    assert!(supervisor.pid().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn adapter_applies_starts_reports_status_and_stops_cleanly() {
    let dir = temp_dir("adapter-basic");
    let config_path = write_config(&dir, &base_config_value());
    let options = adapter_options(&dir, &config_path);
    let mut adapter = PluginAdapter::new(options).unwrap();
    adapter.apply().unwrap();
    assert_eq!(adapter.state(), LifecycleState::Starting);
    adapter.start().unwrap();
    assert_eq!(adapter.state(), LifecycleState::Running);
    assert!(adapter.sidecar_pid().is_some());
    assert!(adapter.should_inject_pre_step_recall());
    assert!(adapter.tools_available());
    assert!(adapter.pointer_enabled());

    let status = adapter.status();
    assert_eq!(status["ok"], true);
    assert_eq!(status["state"], "running");
    assert_eq!(status["protocolVersion"], "1.0");
    assert_eq!(status["panelLimits"]["maxCandidates"], 20);
    assert_eq!(status["recallOwner"], "host-memory");
    assert_eq!(status["preStepRecallInjected"], true);
    assert_eq!(status["toolsAvailable"], true);
    assert_eq!(status["telemetry"]["code"], "MEMORY_TELEMETRY_DISABLED");
    assert_eq!(status["p2"]["code"], "MEMORY_DISABLED");
    assert!(status.get("socket").is_none());
    assert!(!status.to_string().contains(&dir.display().to_string()));

    let ping = adapter.remote_call("ping", None);
    assert_eq!(ping.value().unwrap()["pong"], true);
    let tools = adapter.remote_call("tools/list", Some(json!({})));
    let tools = tools.value().expect("tools/list ok");
    assert_eq!(tools["registeredCount"], 12);
    assert_eq!(tools["exposedCount"], 7);

    adapter.stop().unwrap();
    assert_eq!(adapter.state(), LifecycleState::Stopped);
    assert!(adapter.sidecar_pid().is_none());
    let history = adapter.lifecycle().history();
    assert!(history.contains(&dao_plugin_sidecar::adapter::LifecycleEvent::Applied));
    assert!(history.contains(&dao_plugin_sidecar::adapter::LifecycleEvent::Started));
    assert!(history.contains(&dao_plugin_sidecar::adapter::LifecycleEvent::StopRequested));
    assert!(history.contains(&dao_plugin_sidecar::adapter::LifecycleEvent::Stopped));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn adapter_restarts_after_crash_then_degrades_when_restarts_exhausted() {
    let dir = temp_dir("adapter-crash");
    let config_path = write_config(&dir, &base_config_value());
    let mut options = adapter_options(&dir, &config_path);
    options.policy = fast_policy(1);
    let mut adapter = new_started_adapter(options);
    let first_pid = adapter.sidecar_pid().expect("pid");

    assert!(adapter.force_kill_sidecar());
    let tick = poll_until(
        &mut adapter,
        1_000,
        std::time::Duration::from_secs(3),
        "first crash degradation",
        |tick| tick.state == LifecycleState::Degraded,
    );
    assert_eq!(tick.state, LifecycleState::Degraded);
    assert_eq!(tick.degraded, Some(DegradeReason::SidecarUnavailable));
    assert_eq!(adapter.state(), LifecycleState::Degraded);
    let refused = adapter.remote_call("ping", None);
    assert_eq!(refused.code(), Some("MEMORY_PANEL_UNAVAILABLE"));

    let tick = adapter.poll(1_001);
    assert!(tick.restarted);
    assert_eq!(adapter.state(), LifecycleState::Running);
    assert_eq!(adapter.restarts(), 1);
    let second_pid = adapter.sidecar_pid().expect("restarted pid");
    assert_ne!(first_pid, second_pid);
    assert!(adapter.remote_call("ping", None).is_ok());

    assert!(adapter.force_kill_sidecar());
    let tick = poll_until(
        &mut adapter,
        2_000,
        std::time::Duration::from_secs(3),
        "second crash exhaustion",
        |tick| tick.state == LifecycleState::Degraded,
    );
    assert_eq!(tick.state, LifecycleState::Degraded);
    assert_eq!(tick.degraded, Some(DegradeReason::SidecarRestartExhausted));
    assert_eq!(
        adapter.degrade_reason(),
        Some(DegradeReason::SidecarRestartExhausted)
    );
    let refused = adapter.remote_call("status/get", Some(json!({})));
    assert_eq!(refused.code(), Some("MEMORY_PANEL_UNAVAILABLE"));
    // 再次轮询不会无限重启。
    let tick = adapter.poll(3_000);
    assert!(!tick.restarted);
    assert_eq!(adapter.state(), LifecycleState::Degraded);

    adapter.stop().unwrap();
    assert_eq!(adapter.state(), LifecycleState::Stopped);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn adapter_start_failure_degrades_and_missing_binary_is_reported_safely() {
    let dir = temp_dir("adapter-missing");
    let config_path = write_config(&dir, &base_config_value());
    let mut options = adapter_options(&dir, &config_path);
    options.sidecar_binary = dir.join("does-not-exist-sidecar");
    let mut adapter = PluginAdapter::new(options).unwrap();
    adapter.apply().unwrap();
    let error = adapter.start().unwrap_err();
    assert_eq!(error.code(), "MEMORY_PANEL_UNAVAILABLE");
    assert!(error.to_string().contains("spawn_failed"));
    assert!(!error.to_string().contains(&dir.display().to_string()));
    assert_eq!(adapter.state(), LifecycleState::Degraded);
    assert_eq!(adapter.remote_call("ping", None).code(), Some("MEMORY_PANEL_UNAVAILABLE"));
    adapter.stop().unwrap();
    assert_eq!(adapter.state(), LifecycleState::Stopped);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn adapter_second_instance_conflict_maps_to_memory_conflict_without_paths() {
    let dir = temp_dir("adapter-conflict");
    let config_path = write_config(&dir, &base_config_value());
    let mut first = new_started_adapter(adapter_options(&dir, &config_path));

    let mut second = PluginAdapter::new(adapter_options(&dir, &config_path)).unwrap();
    second.apply().unwrap();
    let error = second.start().unwrap_err();
    assert_eq!(error.code(), "MEMORY_CONFLICT");
    assert!(error.to_string().contains("already_running"));
    assert!(!error.to_string().contains(&dir.display().to_string()));
    assert_eq!(second.state(), LifecycleState::Degraded);
    second.stop().unwrap();
    assert_eq!(second.state(), LifecycleState::Stopped);

    assert!(first.remote_call("ping", None).is_ok());
    first.stop().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn adapter_invalid_sidecar_config_fails_start_with_input_invalid() {
    let dir = temp_dir("adapter-bad-config");
    let bad = json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "toolsEnabled": true
            }
        }
    });
    let config_path = write_config(&dir, &bad);
    let mut adapter = PluginAdapter::new(adapter_options(&dir, &config_path)).unwrap();
    adapter.apply().unwrap();
    let error = adapter.start().unwrap_err();
    assert_eq!(error.code(), "MEMORY_INPUT_INVALID");
    assert!(error.to_string().contains("config_rejected"));
    assert!(!error.to_string().contains(&dir.display().to_string()));
    assert_eq!(adapter.state(), LifecycleState::Degraded);
    adapter.stop().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn adapter_yields_pre_step_recall_to_substrate_agent_but_keeps_tools_and_pointer() {
    let dir = temp_dir("adapter-yield");
    let config_path = write_config(&dir, &base_config_value());
    let mut options = adapter_options(&dir, &config_path);
    options.substrate_present = true;
    options.substrate_scope = Some("agent".to_owned());
    options.pointer_enabled = true;
    let mut adapter = new_started_adapter(options);
    assert_eq!(adapter.state(), LifecycleState::Yielding);
    assert!(!adapter.should_inject_pre_step_recall());
    assert!(adapter.tools_available());
    assert!(adapter.pointer_enabled());
    assert_eq!(adapter.status()["recallOwner"], "substrate-agent");
    assert_eq!(adapter.status()["preStepRecallInjected"], false);
    let tools = adapter.remote_call("tools/list", Some(json!({})));
    assert_eq!(tools.value().unwrap()["exposedCount"], 7);

    assert!(adapter.resume_recall().unwrap());
    assert_eq!(adapter.state(), LifecycleState::Running);
    assert!(adapter.should_inject_pre_step_recall());
    assert!(adapter.yield_recall().unwrap());
    assert_eq!(adapter.state(), LifecycleState::Yielding);
    adapter.stop().unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    let dir = temp_dir("adapter-host-scope");
    let config_path = write_config(&dir, &base_config_value());
    let mut options = adapter_options(&dir, &config_path);
    options.substrate_present = true;
    options.substrate_scope = Some("host".to_owned());
    let mut adapter = new_started_adapter(options);
    assert_eq!(adapter.state(), LifecycleState::Running);
    assert!(adapter.should_inject_pre_step_recall());
    adapter.stop().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn adapter_p2_timer_runs_only_when_enabled_and_due() {
    let dir = temp_dir("adapter-p2");
    let config_path = write_config(&dir, &base_config_value());
    let mut options = adapter_options(&dir, &config_path);
    options.p2_enabled = true;
    options.p2_background_interval_ms = 1_000;
    let mut adapter = new_started_adapter(options);
    assert!(adapter.p2_timer().enabled());
    assert_eq!(adapter.p2_timer().interval_ms(), Some(1_000));
    let status = adapter.status();
    assert_eq!(status["p2"]["timerEnabled"], true);
    assert_eq!(status["p2"]["intervalMs"], 1_000);
    assert_eq!(status["telemetry"]["code"], "MEMORY_TELEMETRY_DISABLED");

    let tick = adapter.poll(5_000);
    assert!(!tick.p2_maintenance_due);
    let tick = adapter.poll(6_000);
    assert!(tick.p2_maintenance_due);
    let tick = adapter.poll(6_500);
    assert!(!tick.p2_maintenance_due);
    let tick = adapter.poll(7_000);
    assert!(tick.p2_maintenance_due);
    adapter.stop().unwrap();
    let _ = std::fs::remove_dir_all(&dir);

    let dir = temp_dir("adapter-p2-off");
    let config_path = write_config(&dir, &base_config_value());
    let mut adapter = new_started_adapter(adapter_options(&dir, &config_path));
    assert!(!adapter.p2_timer().enabled());
    let status = adapter.status();
    assert_eq!(status["p2"]["timerEnabled"], false);
    assert_eq!(status["p2"]["code"], "MEMORY_DISABLED");
    assert!(!adapter.poll(1_000_000).p2_maintenance_due);
    adapter.stop().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn adapter_facade_fail_enters_failed_and_poll_is_terminal() {
    let dir = temp_dir("adapter-fail");
    let config_path = write_config(&dir, &base_config_value());
    let mut adapter = new_started_adapter(adapter_options(&dir, &config_path));
    assert_eq!(adapter.state(), LifecycleState::Running);
    adapter.fail("fatal_test").unwrap();
    assert_eq!(adapter.state(), LifecycleState::Failed);
    assert_eq!(
        adapter.lifecycle().history().last(),
        Some(&dao_plugin_sidecar::adapter::LifecycleEvent::Failed {
            category: "fatal_test"
        })
    );
    assert!(adapter.sidecar_pid().is_none());
    let tick = adapter.poll(1_000);
    assert_eq!(tick.state, LifecycleState::Failed);
    assert!(!tick.restarted);
    assert_eq!(tick.degraded, None);
    assert!(!tick.p2_maintenance_due);
    assert_eq!(
        adapter.remote_call("ping", None).code(),
        Some("MEMORY_PANEL_UNAVAILABLE")
    );
    adapter.stop().unwrap();
    assert_eq!(adapter.state(), LifecycleState::Stopped);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn startup_categories_use_safe_labels() {
    for (category, label) in [
        (StartupCategory::SpawnFailed, "spawn_failed"),
        (StartupCategory::ExitedEarly, "exited_early"),
        (StartupCategory::AlreadyRunning, "already_running"),
        (StartupCategory::ConfigRejected, "config_rejected"),
        (StartupCategory::ConnectTimeout, "connect_timeout"),
    ] {
        assert_eq!(category.as_str(), label);
    }
}
