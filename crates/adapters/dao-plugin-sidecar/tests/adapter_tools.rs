// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod adapter_support;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use dao_core::ledger::{Ledger, Scope};
use dao_memory::config::{CapabilityAction, MemoryCoreConfig};
use dao_memory::tool_handlers::{ColdEventHit, ColdEventPage, ColdSearch, ToolStore};
use dao_memory::tools::ToolSession;
use dao_memory::trace::{ToolSessionEvent, ToolTraceSource};
use dao_memory::{
    EMPTY_TRACE_TEXT, NO_REGISTERED_FACETS, RegisteredTool,
};
use dao_plugin_sidecar::adapter::{
    HostToolRegistrar, HostToolSeams, P2BackgroundTimer, ToolHost,
};
use serde_json::{Value, json};

use adapter_support::temp_dir;

fn scope() -> Scope {
    Scope {
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
    }
}

fn memory_config(tools_enabled: bool, p2_enabled: bool, p2_expansion: bool) -> MemoryCoreConfig {
    let mut config = MemoryCoreConfig::default();
    config.tools_enabled = tools_enabled;
    config.scope = Some(scope());
    config.p2_enabled = p2_enabled;
    config.p2_expansion_tools = p2_expansion;
    config.p2_background_interval_ms = 1_000;
    config.capability_mode_enforced = false;
    config
}

fn store() -> Box<dyn ToolStore> {
    Box::new(Ledger::open_in_memory().expect("in-memory ledger"))
}

#[derive(Default)]
struct RecordingRegistrar {
    names: Vec<String>,
    schemas: Vec<Value>,
}

impl HostToolRegistrar for RecordingRegistrar {
    fn register_tool(&mut self, tool: &RegisteredTool, schema: Value) -> bool {
        self.names.push(tool.spec.name.to_owned());
        self.schemas.push(schema);
        true
    }
}

struct CountingTraceSource {
    calls: Arc<AtomicUsize>,
    events: Vec<ToolSessionEvent>,
}

impl ToolTraceSource for CountingTraceSource {
    fn read_events(&self, _session_id: &str) -> Result<Vec<ToolSessionEvent>, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.events.clone())
    }
}

struct CountingColdSearch {
    calls: Arc<AtomicUsize>,
}

impl ColdSearch for CountingColdSearch {
    fn search_events(&mut self, _session_id: &str, _query: &str) -> Result<ColdEventPage, String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(ColdEventPage {
            items: vec![ColdEventHit {
                seq: 1,
                snippet: "needle in session".to_owned(),
            }],
        })
    }
}

#[test]
fn tool_host_gate_matrix_and_registration() {
    let disabled = memory_config(false, false, false);
    let mut host = ToolHost::from_config(&disabled, store(), HostToolSeams::default()).unwrap();
    assert!(host.exposed_names().is_empty());
    let mut registrar = RecordingRegistrar::default();
    assert_eq!(host.register_into(&mut registrar), 0);
    let error = host
        .invoke("dao_memory_search", &json!({"query": "x"}), &ToolSession::new(None, None))
        .unwrap_err();
    assert_eq!(error.code_str(), "MEMORY_DISABLED");

    let dir = temp_dir("tools-p2-disabled");
    let p2_state = dir.join("p2-state.json");
    let mut core_only = memory_config(true, false, false);
    core_only.p2_state_path = p2_state.display().to_string();
    let mut host = ToolHost::from_config(&core_only, store(), HostToolSeams::default()).unwrap();
    assert_eq!(
        host.exposed_names(),
        vec![
            "dao_memory_search",
            "dao_memory_get",
            "dao_memory_object",
            "dao_memory_facets",
            "dao_memory_remember",
            "dao_memory_forget",
            "dao_memory_trace",
        ]
    );
    let mut registrar = RecordingRegistrar::default();
    assert_eq!(host.register_into(&mut registrar), 7);
    assert_eq!(registrar.names.len(), 7);
    assert!(registrar.schemas.iter().all(Value::is_object));
    assert!(!p2_state.exists(), "P2 disabled must not touch its state path");

    let facets = host
        .invoke(
            "dao_memory_facets",
            &json!({"objectType": "fact"}),
            &ToolSession::new(None, None),
        )
        .unwrap();
    assert_eq!(facets.text(), NO_REGISTERED_FACETS);
    let p2_call = host
        .invoke(
            "expand_summary",
            &json!({"nodeId": "node-1"}),
            &ToolSession::new(None, None),
        )
        .unwrap_err();
    assert_eq!(p2_call.code_str(), "MEMORY_DISABLED");

    let p2_no_expansion = memory_config(true, true, false);
    let host = ToolHost::from_config(&p2_no_expansion, store(), HostToolSeams::default()).unwrap();
    assert_eq!(host.exposed_names().len(), 7);

    let p2_all = memory_config(true, true, true);
    let host = ToolHost::from_config(&p2_all, store(), HostToolSeams::default()).unwrap();
    let names = host.exposed_names();
    assert_eq!(names.len(), 12);
    for expected in [
        "expand_summary",
        "expand_evidence",
        "expand_evidence_segment",
        "expand_trajectory",
        "expand_related",
    ] {
        assert!(names.contains(&expected.to_owned()), "missing {expected}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn capability_guard_and_session_seams_are_wired() {
    let mut config = memory_config(true, false, false);
    config.capability_mode_enforced = true;
    let trace_calls = Arc::new(AtomicUsize::new(0));
    let cold_calls = Arc::new(AtomicUsize::new(0));
    let seams = HostToolSeams {
        cold: Some(Box::new(CountingColdSearch {
            calls: Arc::clone(&cold_calls),
        })),
        trace_source: Some(Box::new(CountingTraceSource {
            calls: Arc::clone(&trace_calls),
            events: Vec::new(),
        })),
        ..HostToolSeams::default()
    };
    let mut host = ToolHost::from_config(&config, store(), seams).unwrap();

    let session = ToolSession::new(Some("s1"), None);
    let denied = host
        .invoke(
            "dao_memory_remember",
            &json!({
                "body": "note",
                "subjectId": "u1",
                "facetId": "f1",
                "sourceRef": "src",
                "changeReason": "manual"
            }),
            &session,
        )
        .unwrap_err();
    assert_eq!(denied.code_str(), "MEMORY_CAPABILITY_DENIED");

    let search = host
        .invoke("dao_memory_search", &json!({"query": "needle"}), &session)
        .unwrap();
    assert!(!search.text().is_empty());
    assert!(cold_calls.load(Ordering::SeqCst) >= 1);

    let trace = host
        .invoke("dao_memory_trace", &json!({"limit": 1}), &session)
        .unwrap();
    assert_eq!(trace.text(), EMPTY_TRACE_TEXT);
    assert_eq!(trace_calls.load(Ordering::SeqCst), 1);

    let no_session = host
        .invoke("dao_memory_trace", &json!({}), &ToolSession::new(None, None))
        .unwrap();
    assert!(no_session.text().contains("MEMORY_TRACE_UNAVAILABLE"));

    host.registry_mut()
        .capability_registry_mut()
        .set(
            "s1",
            &[
                CapabilityAction::Read,
                CapabilityAction::Write,
                CapabilityAction::Trace,
            ],
        )
        .unwrap();
    let remembered = host
        .invoke(
            "dao_memory_remember",
            &json!({
                "body": "note",
                "subjectId": "u1",
                "facetId": "f1",
                "sourceRef": "src",
                "changeReason": "manual"
            }),
            &session,
        )
        .unwrap();
    assert!(remembered.text().contains("candidate queued"));
}

#[test]
fn p2_background_timer_respects_enablement_and_interval() {
    let mut disabled = P2BackgroundTimer::new(false, 1_000);
    assert!(!disabled.enabled());
    assert_eq!(disabled.interval_ms(), None);
    assert!(!disabled.poll(10_000));
    assert_eq!(disabled.next_due_ms(), None);

    let mut zero_interval = P2BackgroundTimer::new(true, 0);
    assert!(!zero_interval.enabled());
    assert!(!zero_interval.poll(10_000));

    let mut timer = P2BackgroundTimer::new(true, 1_000);
    assert!(timer.enabled());
    assert_eq!(timer.interval_ms(), Some(1_000));
    assert!(!timer.poll(100));
    assert_eq!(timer.next_due_ms(), Some(1_100));
    assert!(!timer.poll(1_099));
    assert!(timer.poll(1_100));
    assert_eq!(timer.next_due_ms(), Some(2_100));
    assert!(timer.poll(2_100));
    assert_eq!(timer.next_due_ms(), Some(3_100));
    assert!(!timer.poll(2_500));
    timer.disable();
    assert!(!timer.enabled());
    assert!(!timer.poll(9_999));
    assert_eq!(timer.next_due_ms(), None);
}

#[test]
fn tool_host_p2_maintenance_runner_only_called_when_due() {
    let config = memory_config(true, true, true);
    let mut host = ToolHost::from_config(&config, store(), HostToolSeams::default()).unwrap();
    let runs = std::cell::Cell::new(0usize);
    let mut runner = || {
        runs.set(runs.get() + 1);
        true
    };
    assert!(!host.poll_p2_maintenance(10, &mut runner));
    assert_eq!(runs.get(), 0);
    assert!(host.poll_p2_maintenance(1_010, &mut runner));
    assert_eq!(runs.get(), 1);
    assert!(!host.poll_p2_maintenance(1_500, &mut runner));
    assert_eq!(runs.get(), 1);
    assert!(host.poll_p2_maintenance(2_010, &mut runner));
    assert_eq!(runs.get(), 2);

    let disabled = memory_config(true, false, true);
    let mut host = ToolHost::from_config(&disabled, store(), HostToolSeams::default()).unwrap();
    let runs = std::cell::Cell::new(0usize);
    let mut runner = || {
        runs.set(runs.get() + 1);
        true
    };
    assert!(!host.poll_p2_maintenance(1_000_000, &mut runner));
    assert_eq!(runs.get(), 0);
}
