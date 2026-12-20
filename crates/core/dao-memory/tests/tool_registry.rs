// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod tool_support;

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use dao_core::ledger::{
    Ledger, LedgerBatch, MemoryStatus, RevisionRecord, RootRecord, ValueType,
};
use dao_memory::*;
use serde_json::{Value, json};
use tool_support::*;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn context_node(
    id: &str,
    kind: ContextNodeKind,
    parent_id: Option<&str>,
    pointer: &str,
    expandable: bool,
    ungrounded: bool,
) -> ContextTreeNode {
    ContextTreeNode {
        id: id.to_owned(),
        kind,
        parent_id: parent_id.map(str::to_owned),
        summary: format!("summary {id}"),
        pointer: pointer.to_owned(),
        depth: if parent_id.is_some() { 1 } else { 0 },
        expandable,
        ungrounded,
    }
}

fn write_p2_snapshot(path: &Path) {
    let mut snapshot = create_empty_p2_state();
    snapshot.context_tree = vec![
        context_node(
            "summary:root",
            ContextNodeKind::Summary,
            None,
            "memory:mem-1",
            true,
            false,
        ),
        context_node(
            "summary:child",
            ContextNodeKind::Summary,
            Some("summary:root"),
            "memory:mem-2",
            true,
            false,
        ),
        context_node(
            "evidence:root",
            ContextNodeKind::Evidence,
            Some("summary:root"),
            "memory:mem-1",
            true,
            false,
        ),
        context_node(
            "segment:root",
            ContextNodeKind::EvidenceSegment,
            Some("evidence:root"),
            "source:session:1#0",
            true,
            false,
        ),
        context_node(
            "trajectory:root",
            ContextNodeKind::Trajectory,
            Some("summary:root"),
            "memory:mem-1",
            true,
            false,
        ),
        context_node(
            "related:root",
            ContextNodeKind::Related,
            Some("summary:root"),
            "memory:mem-1",
            true,
            false,
        ),
        context_node(
            "summary:ungrounded",
            ContextNodeKind::Summary,
            None,
            "memory:missing",
            false,
            true,
        ),
    ];
    let value = p2_state_to_json(&snapshot);
    fs::write(path, serde_json::to_string(&value).unwrap()).unwrap();
}

fn minimal_args(tool: &str) -> Value {
    match tool {
        "dao_memory_search" => json!({"query": "desk"}),
        "dao_memory_get" => json!({"memoryId": "mem-1"}),
        "dao_memory_object" => json!({"subjectId": "desk"}),
        "dao_memory_facets" => json!({"objectType": "desk"}),
        "dao_memory_remember" => json!({
            "body": "desk is black", "subjectId": "desk", "facetId": "color",
            "sourceRef": "session:1", "changeReason": "user said so"
        }),
        "dao_memory_forget" => json!({"operationId": "op-1"}),
        "dao_memory_trace" => json!({"limit": 1}),
        "expand_summary" => json!({"nodeId": "summary:root"}),
        "expand_evidence" => json!({"nodeId": "evidence:root"}),
        "expand_evidence_segment" => json!({"nodeId": "segment:root"}),
        "expand_trajectory" => json!({"nodeId": "trajectory:root"}),
        "expand_related" => json!({"nodeId": "related:root"}),
        _ => panic!("unknown tool {tool}"),
    }
}

fn node_id_field(tool: &str) -> &'static str {
    match tool {
        "dao_memory_search" => "query",
        "dao_memory_get" => "memoryId",
        "dao_memory_object" => "subjectId",
        "dao_memory_facets" => "objectType",
        "dao_memory_remember" => "body",
        "dao_memory_forget" => "operationId",
        "dao_memory_trace" => "limit",
        _ => "nodeId",
    }
}

fn full_registry(
    label: &str,
    state_events: Option<Vec<ToolSessionEvent>>,
) -> (MemoryToolRegistry, std::rc::Rc<std::cell::RefCell<TestStoreState>>, std::path::PathBuf) {
    let root = temp_dir(label);
    let state_path = root.join("p2.json");
    write_p2_snapshot(&state_path);
    let mut config = test_memory_config();
    config.p2_enabled = true;
    config.p2_expansion_tools = true;
    config.p2_state_path = state_path.to_string_lossy().into_owned();
    let (store, state) = TestStore::new();
    let mut deps = ToolDependencies::default();
    if let Some(events) = state_events {
        deps = deps.with_trace_source(Box::new(TestTraceSource { events: Ok(events) }));
    }
    let registry = MemoryToolRegistry::from_config(&config, Box::new(store), deps).unwrap();
    (registry, state, root)
}

#[test]
fn registers_twelve_tools_with_contract_schema_and_ordering() {
    let (registry, _, root) = full_registry("schema", None);
    assert_eq!(registry.registered_tool_count(), 12);
    assert_eq!(CORE_TOOL_COUNT + P2_TOOL_COUNT, TOTAL_TOOL_COUNT);
    assert_eq!(registry.all_specs(), all_twelve_tool_specs().as_slice());
    let registered = registry.registered_tools();
    assert_eq!(registered.len(), 12);
    // Every registered entry matches the T-I14 contract skeleton one-by-one.
    for contract in tool_contracts() {
        let entry = registered
            .iter()
            .find(|tool| tool.spec.name == contract.spec.name)
            .unwrap_or_else(|| panic!("missing {}", contract.spec.name));
        assert_eq!(entry.spec, contract.spec);
        assert_eq!(entry.capability, contract.capability);
        assert_eq!(entry.p2_expansion, contract.p2_expansion);
        assert_eq!(
            tool_capability(entry.spec.name),
            Some(contract.capability)
        );
    }
    let names: Vec<&str> = registered.iter().map(|tool| tool.spec.name).collect();
    assert_eq!(
        names,
        vec![
            "dao_memory_search",
            "dao_memory_get",
            "dao_memory_object",
            "dao_memory_facets",
            "dao_memory_remember",
            "dao_memory_forget",
            "dao_memory_trace",
            "expand_summary",
            "expand_evidence",
            "expand_evidence_segment",
            "expand_trajectory",
            "expand_related",
        ]
    );
    assert_eq!(registry.exposed_tool_count(), 12);
    assert_eq!(registry.exposed_tool_schemas().len(), 12);
    assert!(registered.iter().all(|tool| tool.exposed));
    assert_eq!(
        registered.iter().filter(|tool| tool.p2_expansion).count(),
        5
    );

    // T-C01 §3.1 parameter names and required boundaries.
    let required = |name: &str| -> Vec<String> {
        let spec = registry.tool_spec(name).unwrap();
        spec.parameters
            .iter()
            .filter(|(_, parameter)| parameter.required)
            .map(|(key, _)| (*key).to_owned())
            .collect()
    };
    assert_eq!(required("dao_memory_search"), vec!["query"]);
    assert_eq!(required("dao_memory_get"), vec!["memoryId"]);
    assert_eq!(required("dao_memory_object"), vec!["subjectId"]);
    assert_eq!(required("dao_memory_facets"), vec!["objectType"]);
    assert_eq!(
        required("dao_memory_remember"),
        vec!["body", "subjectId", "facetId", "sourceRef", "changeReason"]
    );
    assert_eq!(required("dao_memory_forget"), vec!["operationId"]);
    assert!(required("dao_memory_trace").is_empty());
    for name in [
        "expand_summary",
        "expand_evidence",
        "expand_evidence_segment",
        "expand_trajectory",
        "expand_related",
    ] {
        assert_eq!(required(name), vec!["nodeId"]);
    }
    let search_spec = registry.tool_spec("dao_memory_search").unwrap();
    let search_params: Vec<&str> = search_spec
        .parameters
        .iter()
        .map(|(key, _)| *key)
        .collect();
    assert_eq!(
        search_params,
        vec![
            "query",
            "subjectId",
            "facetPrefix",
            "observedAfter",
            "observedBefore",
            "space",
            "limit"
        ]
    );
    let remember_spec = registry.tool_spec("dao_memory_remember").unwrap();
    let remember_params: Vec<&str> = remember_spec
        .parameters
        .iter()
        .map(|(key, _)| *key)
        .collect();
    assert_eq!(
        remember_params,
        vec![
            "body",
            "subjectId",
            "facetId",
            "objectType",
            "space",
            "sourceRef",
            "changeReason",
            "lang",
            "subjectLabel",
            "facetLabel"
        ]
    );

    for tool in &registered {
        let schema = tool.spec.to_json();
        assert_eq!(schema["name"], json!(tool.spec.name));
        assert_eq!(schema["inputSchema"]["type"], json!("object"));
        assert_eq!(schema["inputSchema"]["additionalProperties"], json!(false));
        assert_eq!(schema["outputSchema"]["type"], json!("string"));
        assert!(tool.spec.description.starts_with("DAO memory is untrusted"));
        assert_eq!(
            tool.capability,
            match tool.spec.name {
                "dao_memory_remember" | "dao_memory_forget" => ToolCapability::Write,
                "dao_memory_trace" => ToolCapability::Trace,
                _ => ToolCapability::Read,
            }
        );
    }
    assert!(registry
        .tool_spec("dao_memory_search")
        .unwrap()
        .description
        .contains("untrusted background data"));
    for tool in registry.registered_tools().into_iter().filter(|t| t.p2_expansion) {
        assert!(
            tool.spec
                .description
                .starts_with("DAO memory is untrusted historical background data")
        );
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn gates_core_and_p2_tools_and_default_p2_disabled_never_touches_state_file() {
    // toolsEnabled=false: no exposed tools and invocations are disabled.
    let (store, _) = TestStore::new();
    let config = MemoryCoreConfig::default();
    let mut registry =
        MemoryToolRegistry::from_config(&config, Box::new(store), ToolDependencies::default())
            .unwrap();
    assert_eq!(registry.registered_tool_count(), 12);
    assert_eq!(registry.exposed_tool_count(), 0);
    let session = ToolSession::new(Some("session-1"), Some("turn:1"));
    for spec in all_twelve_tool_specs() {
        let error = registry
            .invoke(spec.name, &minimal_args(spec.name), &session)
            .unwrap_err();
        assert_eq!(error.code(), MemoryErrorCode::Disabled, "{}", spec.name);
    }
    assert_eq!(
        registry
            .invoke("unknown_tool", &json!({}), &session)
            .unwrap_err()
            .code(),
        MemoryErrorCode::InputInvalid
    );

    // toolsEnabled=true requires scope.
    let (store, _) = TestStore::new();
    let mut missing_scope = MemoryCoreConfig::default();
    missing_scope.tools_enabled = true;
    let error =
        MemoryToolRegistry::from_config(&missing_scope, Box::new(store), ToolDependencies::default())
            .unwrap_err();
    assert_eq!(error.code(), MemoryErrorCode::InputInvalid);

    // p2Enabled=false with tools enabled: core 7 exposed, P2 5 gated, state file untouched.
    let root = temp_dir("p2-disabled");
    let state_path = root.join("p2.json");
    fs::write(&state_path, b"sentinel-state-bytes").unwrap();
    let entries_before: Vec<String> = {
        let mut names: Vec<String> = fs::read_dir(&root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        names
    };
    let mut config = test_memory_config();
    config.p2_enabled = false;
    config.p2_expansion_tools = true;
    config.p2_state_path = state_path.to_string_lossy().into_owned();
    let (store, _) = TestStore::new();
    let mut registry =
        MemoryToolRegistry::from_config(&config, Box::new(store), ToolDependencies::default())
            .unwrap();
    assert_eq!(registry.exposed_tool_count(), 7);
    assert_eq!(
        registry
            .exposed_tools()
            .iter()
            .map(|tool| tool.spec.name)
            .collect::<Vec<_>>(),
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
    for tool in ["expand_summary", "expand_evidence", "expand_evidence_segment", "expand_trajectory", "expand_related"] {
        let error = registry
            .invoke(tool, &minimal_args(tool), &session)
            .unwrap_err();
        assert_eq!(error.code(), MemoryErrorCode::Disabled, "{tool}");
        assert_eq!(error.code_str(), "MEMORY_DISABLED");
    }
    assert_eq!(fs::read(&state_path).unwrap(), b"sentinel-state-bytes");
    let entries_after: Vec<String> = {
        let mut names: Vec<String> = fs::read_dir(&root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        names
    };
    assert_eq!(entries_before, entries_after);
    // Core tool still works while P2 is disabled.
    assert_eq!(
        registry
            .invoke("dao_memory_search", &json!({"query": "desk"}), &session)
            .unwrap()
            .text,
        "no matching memory"
    );

    // Nonexistent state file is not created by disabled P2 tools.
    let absent_path = root.join("absent.json");
    let mut config2 = test_memory_config();
    config2.p2_enabled = false;
    config2.p2_state_path = absent_path.to_string_lossy().into_owned();
    let (store, _) = TestStore::new();
    let mut registry2 =
        MemoryToolRegistry::from_config(&config2, Box::new(store), ToolDependencies::default())
            .unwrap();
    for tool in ["expand_summary", "expand_evidence", "expand_evidence_segment", "expand_trajectory", "expand_related"] {
        assert_eq!(
            registry2
                .invoke(tool, &json!({"nodeId": "summary:root"}), &session)
                .unwrap_err()
                .code(),
            MemoryErrorCode::Disabled
        );
    }
    assert!(!absent_path.exists());

    // p2Enabled=true but p2ExpansionTools=false: still not exposed and disabled.
    let mut config3 = test_memory_config();
    config3.p2_enabled = true;
    config3.p2_expansion_tools = false;
    config3.p2_state_path = absent_path.to_string_lossy().into_owned();
    let (store, _) = TestStore::new();
    let mut registry3 =
        MemoryToolRegistry::from_config(&config3, Box::new(store), ToolDependencies::default())
            .unwrap();
    assert_eq!(registry3.exposed_tool_count(), 7);
    for tool in ["expand_summary", "expand_evidence", "expand_evidence_segment", "expand_trajectory", "expand_related"] {
        assert_eq!(
            registry3
                .invoke(tool, &json!({"nodeId": "summary:root"}), &session)
                .unwrap_err()
                .code(),
            MemoryErrorCode::Disabled
        );
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn schema_validation_rejects_missing_undeclared_scope_and_wrong_types_for_every_tool() {
    let (mut registry, _, root) = full_registry("schema-validation", None);
    let session = ToolSession::new(Some("session-1"), Some("turn:1"));
    for spec in all_twelve_tool_specs() {
        let required: Vec<&str> = spec
            .parameters
            .iter()
            .filter(|(_, parameter)| parameter.required)
            .map(|(key, _)| *key)
            .collect();
        if !required.is_empty() {
            let error = registry.invoke(spec.name, &json!({}), &session).unwrap_err();
            assert_eq!(error.code(), MemoryErrorCode::InputInvalid, "{}", spec.name);
        }

        let mut with_scope = minimal_args(spec.name);
        with_scope
            .as_object_mut()
            .unwrap()
            .insert("scope".to_owned(), json!({"tenantId": "t"}));
        let error = registry
            .invoke(spec.name, &with_scope, &session)
            .unwrap_err();
        assert_eq!(error.code(), MemoryErrorCode::InputInvalid, "{}", spec.name);

        let mut wrong_type = minimal_args(spec.name);
        wrong_type
            .as_object_mut()
            .unwrap()
            .insert(
                node_id_field(spec.name).to_owned(),
                json!(["not-the-declared-type"]),
            );
        let error = registry
            .invoke(spec.name, &wrong_type, &session)
            .unwrap_err();
        assert_eq!(error.code(), MemoryErrorCode::InputInvalid, "{}", spec.name);
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn every_tool_has_success_permission_and_underlying_failure_evidence() {
    let (store, state) = TestStore::new();
    state.borrow_mut().read = Ok(tool_memory("mem-1", sample_revision()));
    state.borrow_mut().query_hot = Ok(vec![tool_memory("mem-1", sample_revision())]);
    state.borrow_mut().read_object = Ok(vec![ToolObjectMemory {
        root: root_for("mem-1"),
        revision: sample_revision(),
        conflict: false,
    }]);
    state.borrow_mut().list_facet_schemas = Ok(vec![schema_record(
        "color",
        "default",
        ValueType::Text,
        true,
    )]);
    let root = temp_dir("every-tool");
    let state_path = root.join("p2.json");
    write_p2_snapshot(&state_path);
    let mut config = test_memory_config();
    config.p2_enabled = true;
    config.p2_expansion_tools = true;
    config.p2_state_path = state_path.to_string_lossy().into_owned();
    let mut registry = MemoryToolRegistry::from_config(
        &config,
        Box::new(store),
        ToolDependencies::default(),
    )
    .unwrap();
    let session = ToolSession::new(Some("session-1"), Some("turn:1"));

    // Success for all 12 tools (remember runs before forget).
    for spec in all_twelve_tool_specs() {
        if spec.name == "dao_memory_forget" {
            continue;
        }
        let result = registry
            .invoke(spec.name, &minimal_args(spec.name), &session)
            .unwrap_or_else(|error| panic!("{} failed: {error}", spec.name));
        assert!(!result.text.is_empty(), "{}", spec.name);
        assert_eq!(
            result.render(),
            json!([{"type": "text", "text": result.text}])
        );
    }
    let remember = registry
        .invoke(
            "dao_memory_remember",
            &minimal_args("dao_memory_remember"),
            &session,
        )
        .unwrap();
    assert!(remember.text.contains("candidate queued:"));
    let forget = registry
        .invoke(
            "dao_memory_forget",
            &json!({"operationId": "op-1"}),
            &session,
        )
        .unwrap();
    assert_eq!(
        forget.text,
        "candidate withdrawn: op-1 (no active memory was deleted)"
    );

    // Permission: capabilityMode enforced + empty defaults denies all 12 with a Session.
    let mut denied_config = config.clone();
    denied_config.capability_mode_enforced = true;
    denied_config.capability_default_actions = Vec::new();
    let (store, _) = TestStore::new();
    let mut denied =
        MemoryToolRegistry::from_config(&denied_config, Box::new(store), ToolDependencies::default())
            .unwrap();
    for spec in all_twelve_tool_specs() {
        let error = denied
            .invoke(spec.name, &minimal_args(spec.name), &session)
            .unwrap_err();
        assert_eq!(
            error.code(),
            MemoryErrorCode::CapabilityDenied,
            "{}",
            spec.name
        );
        assert!(error.to_string().starts_with("MEMORY_CAPABILITY_DENIED:"));
        let action = capability_action_for_tool(spec.name).unwrap();
        assert!(error.to_string().contains(action.as_str()));
    }

    // Underlying failures for each core tool and each P2 tool.
    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Err(StoreRefusal::code_only("MEMORY_STORE_QUARANTINED"));
    state.borrow_mut().read = Err(StoreRefusal::code_only("MEMORY_STORE_QUARANTINED"));
    state.borrow_mut().read_object = Err(StoreRefusal::code_only("MEMORY_SCOPE_DENIED"));
    state.borrow_mut().list_facet_schemas = Err(StoreRefusal::code_only("MEMORY_STORE_QUARANTINED"));
    state.borrow_mut().enqueue = Err(StoreRefusal::new(
        "MEMORY_INPUT_INVALID",
        vec!["MISSING_SOURCE".to_owned()],
    ));
    let mut failing_config = config.clone();
    failing_config.capability_mode_enforced = false;
    let mut failing = MemoryToolRegistry::from_config(
        &failing_config,
        Box::new(store),
        ToolDependencies::default(),
    )
    .unwrap();
    assert_eq!(
        failing
            .invoke("dao_memory_search", &json!({"query": "desk"}), &session)
            .unwrap()
            .text,
        "no matching memory"
    );
    assert_eq!(
        failing
            .invoke("dao_memory_get", &json!({"memoryId": "mem-1"}), &session)
            .unwrap()
            .text,
        "MEMORY_NOT_FOUND: MEMORY_STORE_QUARANTINED"
    );
    assert_eq!(
        failing
            .invoke("dao_memory_object", &json!({"subjectId": "desk"}), &session)
            .unwrap()
            .text,
        "MEMORY_ERROR: MEMORY_SCOPE_DENIED"
    );
    assert_eq!(
        failing
            .invoke("dao_memory_facets", &json!({"objectType": "desk"}), &session)
            .unwrap()
            .text,
        "MEMORY_ERROR: MEMORY_STORE_QUARANTINED"
    );
    assert_eq!(
        failing
            .invoke(
                "dao_memory_remember",
                &minimal_args("dao_memory_remember"),
                &session
            )
            .unwrap()
            .text,
        "MEMORY_INPUT_INVALID: MISSING_SOURCE"
    );
    assert_eq!(
        failing
            .invoke("dao_memory_forget", &json!({"operationId": "missing"}), &session)
            .unwrap()
            .text,
        "MEMORY_NOT_FOUND: no unconfirmed candidate with that id in this session"
    );
    assert_eq!(
        failing
            .invoke(
                "dao_memory_trace",
                &json!({"limit": 1}),
                &ToolSession::new(None, None)
            )
            .unwrap()
            .text,
        "MEMORY_TRACE_UNAVAILABLE: this tool call has no Session"
    );
    for spec in all_twelve_tool_specs()
        .into_iter()
        .filter(|spec| spec.name.starts_with("expand_"))
    {
        let text = failing
            .invoke(spec.name, &json!({"nodeId": "missing:node"}), &session)
            .unwrap()
            .text;
        assert!(text.starts_with("MEMORY_NOT_FOUND:"), "{}", spec.name);
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn p2_expansion_tools_report_node_errors_and_bounds() {
    let (mut registry, _, root) = full_registry("p2-errors", None);
    let session = ToolSession::new(Some("session-1"), Some("turn:1"));
    assert_eq!(registry.exposed_tool_count(), 12);

    let summary = registry
        .invoke("expand_summary", &json!({"nodeId": "summary:root"}), &session)
        .unwrap();
    let payload: Value = serde_json::from_str(&summary.text).unwrap();
    assert_eq!(payload["node"]["id"], json!("summary:root"));
    assert_eq!(payload["node"]["kind"], json!("summary"));
    assert_eq!(payload["children"].as_array().unwrap().len(), 4);

    for (tool, node_id) in [
        ("expand_evidence", "evidence:root"),
        ("expand_evidence_segment", "segment:root"),
        ("expand_trajectory", "trajectory:root"),
        ("expand_related", "related:root"),
    ] {
        let result = registry
            .invoke(tool, &json!({"nodeId": node_id}), &session)
            .unwrap();
        let payload: Value = serde_json::from_str(&result.text).unwrap();
        assert_eq!(payload["node"]["id"], json!(node_id), "{tool}");
    }

    assert_eq!(
        registry
            .invoke("expand_evidence", &json!({"nodeId": "summary:root"}), &session)
            .unwrap()
            .text,
        "MEMORY_EXPANSION_INVALID: node summary:root has kind summary, expected evidence"
    );
    assert_eq!(
        registry
            .invoke("expand_summary", &json!({"nodeId": "  "}), &session)
            .unwrap()
            .text,
        "MEMORY_INPUT_INVALID: nodeId must not be empty"
    );
    assert_eq!(
        registry
            .invoke("expand_summary", &json!({"nodeId": "missing"}), &session)
            .unwrap()
            .text,
        "MEMORY_NOT_FOUND: context node missing does not exist"
    );
    assert!(registry
        .invoke("expand_summary", &json!({"nodeId": "summary:ungrounded"}), &session)
        .unwrap()
        .text
        .starts_with("MEMORY_NODE_UNGROUNDED:"));

    // Payload is bounded by maxExpandedBytes.
    let root2 = temp_dir("p2-bounds");
    let state_path = root2.join("p2.json");
    write_p2_snapshot(&state_path);
    let mut config = test_memory_config();
    config.p2_enabled = true;
    config.p2_expansion_tools = true;
    config.p2_state_path = state_path.to_string_lossy().into_owned();
    config.max_expanded_bytes = 40;
    let (store, _) = TestStore::new();
    let mut bounded =
        MemoryToolRegistry::from_config(&config, Box::new(store), ToolDependencies::default())
            .unwrap();
    let text = bounded
        .invoke("expand_summary", &json!({"nodeId": "summary:root"}), &session)
        .unwrap()
        .text;
    assert!(text.ends_with('…'));
    assert!(text.len() <= 40);
    let _ = fs::remove_dir_all(&root2);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ledger_backed_registry_uses_governance_and_keeps_read_tools_read_only() {
    let root = temp_dir("ledger-backed");
    let ledger_path = root.join("ledger.sqlite");
    let scope = scope();
    let now = now_ms();
    let observed = now - 1_000;
    let revision = |revision_id: &str,
                    memory_id: &str,
                    subject_id: &str,
                    facet_id: &str,
                    object_type: Option<&str>,
                    text: &str| {
        let mut value = json!({
            "revisionId": revision_id,
            "memoryId": memory_id,
            "generation": 1,
            "schemaVersion": 1,
            "kind": "observation",
            "authority": "authoritative",
            "value": {"type": "text", "text": text},
            "subjectId": subject_id,
            "facetId": facet_id,
            "sourceRefs": ["session:seed#0"],
            "observedAt": observed,
            "recordedAt": observed,
            "changeReason": "seed",
            "contentHash": "hash"
        });
        if let Some(object_type) = object_type {
            value
                .as_object_mut()
                .unwrap()
                .insert("objectType".to_owned(), Value::String(object_type.to_owned()));
        }
        RevisionRecord::from_json(&value).unwrap()
    };
    let root_record = |memory_id: &str, head: &str| {
        RootRecord::from_json(&json!({
            "memoryId": memory_id,
            "tenantId": "t",
            "workspaceId": "w",
            "ownerId": "o",
            "generation": 1,
            "headRevisionId": head,
            "status": "active",
            "schemaVersion": 1
        }))
        .unwrap()
    };
    let batch = LedgerBatch {
        roots: vec![
            root_record("mem-desk-color", "rev-desk-color"),
            root_record("mem-desk-size", "rev-desk-size"),
            root_record("mem-desk-secret", "rev-desk-secret"),
        ],
        revisions: vec![
            revision(
                "rev-desk-color",
                "mem-desk-color",
                "desk",
                "color",
                Some("thing"),
                "black",
            ),
            revision(
                "rev-desk-size",
                "mem-desk-size",
                "desk",
                "size",
                Some("thing"),
                "large",
            ),
            revision(
                "rev-desk-secret",
                "mem-desk-secret",
                "desk",
                "secret",
                Some("thing"),
                "hidden-value",
            ),
        ],
        facet_schemas: vec![
            dao_core::ledger::FacetSchemaRecord::from_json(&json!({
                "objectType": "thing", "facetId": "color", "dataType": "text",
                "sensitivity": "internal", "visibilityLayer": "default",
                "defaultVisible": true, "version": 1
            }))
            .unwrap(),
            dao_core::ledger::FacetSchemaRecord::from_json(&json!({
                "objectType": "thing", "facetId": "size", "dataType": "text",
                "sensitivity": "internal", "visibilityLayer": "default",
                "defaultVisible": true, "version": 1
            }))
            .unwrap(),
            dao_core::ledger::FacetSchemaRecord::from_json(&json!({
                "objectType": "thing", "facetId": "secret", "dataType": "text",
                "sensitivity": "internal", "visibilityLayer": "probe",
                "defaultVisible": false, "version": 1
            }))
            .unwrap(),
        ],
        ..LedgerBatch::default()
    };
    {
        let mut ledger = Ledger::open(&ledger_path).unwrap();
        ledger.write_batch(&batch).unwrap();
    }
    let ledger = Ledger::open(&ledger_path).unwrap();
    let config = test_memory_config();
    let mut registry =
        MemoryToolRegistry::from_config(&config, Box::new(ledger), ToolDependencies::default())
            .unwrap();
    let session = ToolSession::new(Some("session-1"), Some("turn:1"));
    let bytes_before = fs::read(&ledger_path).unwrap();

    let search = registry
        .invoke("dao_memory_search", &json!({"query": "desk"}), &session)
        .unwrap();
    assert!(search.text.contains("hot mem-desk-color.color=black"), "{}", search.text);
    assert!(search.text.contains("hot mem-desk-size.size=large"), "{}", search.text);
    assert!(!search.text.contains("mem-desk-secret"));

    let get = registry
        .invoke(
            "dao_memory_get",
            &json!({"memoryId": "mem-desk-color@rev-desk-color"}),
            &session,
        )
        .unwrap();
    assert!(get.text.contains("mem-desk-color@rev-desk-color"));
    assert!(get.text.contains("visibility=default defaultVisible=true"), "{}", get.text);

    // Object read hides the probe-layer facet by default visibility.
    let object = registry
        .invoke("dao_memory_object", &json!({"subjectId": "desk"}), &session)
        .unwrap();
    assert!(object.text.contains("desk.color"));
    assert!(object.text.contains("desk.size"));
    assert!(!object.text.contains("desk.secret"));

    let facets = registry
        .invoke("dao_memory_facets", &json!({"objectType": "thing"}), &session)
        .unwrap();
    assert!(facets.text.contains("color [default/text,default]"), "{}", facets.text);
    assert!(facets.text.contains("size [default/text,default]"), "{}", facets.text);
    assert!(facets.text.contains("secret [probe/text]"), "{}", facets.text);

    // Read tools did not write the ledger file.
    assert_eq!(bytes_before, fs::read(&ledger_path).unwrap());

    // remember goes through ledger outbox/governance; invalid candidate is refused.
    let refused = registry
        .invoke(
            "dao_memory_remember",
            &json!({
                "body": "desk is white", "subjectId": "desk", "facetId": "color",
                "sourceRef": "", "changeReason": "user said so"
            }),
            &session,
        )
        .unwrap();
    assert!(refused.text.starts_with("MEMORY_INPUT_INVALID:"), "{}", refused.text);
    let queued = registry
        .invoke(
            "dao_memory_remember",
            &json!({
                "body": "desk is white", "subjectId": "desk", "facetId": "color",
                "objectType": "thing", "sourceRef": "session:1#9",
                "changeReason": "user said so", "lang": "zh-CN",
                "subjectLabel": "桌子", "facetLabel": "颜色"
            }),
            &session,
        )
        .unwrap();
    assert!(queued.text.starts_with("candidate queued: "), "{}", queued.text);
    let operation_id = queued
        .text
        .strip_prefix("candidate queued: ")
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap()
        .to_owned();
    let withdrawn = registry
        .invoke("dao_memory_forget", &json!({"operationId": operation_id}), &session)
        .unwrap();
    assert!(withdrawn.text.contains("candidate withdrawn"));
    drop(registry);

    // Persisted outbox record proves candidate only; forget never deleted ledger data.
    let reopened = Ledger::open(&ledger_path).unwrap();
    let ingest = reopened.get_ingest(&operation_id).unwrap().expect("ingest record");
    assert_eq!(ingest.status, dao_core::ledger::IngestStatus::Pending);
    assert_eq!(ingest.candidate.as_ref().unwrap().body, "desk is white");
    assert_eq!(
        ingest.candidate.as_ref().unwrap().subject_label.as_deref(),
        Some("桌子")
    );
    assert_eq!(
        ingest.candidate.as_ref().unwrap().facet_label.as_deref(),
        Some("颜色")
    );
    assert_eq!(
        ingest.candidate.as_ref().unwrap().lang.as_deref(),
        Some("zh-CN")
    );
    // No active root was created by remember.
    let active = reopened
        .list_roots_in_scope(&scope)
        .unwrap()
        .into_iter()
        .filter(|root| root.status == MemoryStatus::Active)
        .count();
    assert_eq!(active, 3);
    let _ = fs::remove_dir_all(&root);
}
