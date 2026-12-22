// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod mcp_support;

use dao_core::cold::{ColdDocType, ColdRootStatus};
use dao_core::ledger::Scope;
use dao_memory::mcp::{MCP_TOOL_NAMES, McpServerOptions, MemoryMcpServer};
use dao_memory::{
    CapabilityAction, MemoryCoreConfig, MemoryErrorCode, MemoryToolRegistry, StoreRefusal,
    ToolDependencies, ToolSession,
};
use serde_json::{Value, json};

use mcp_support::*;

fn configured_server(server: &mut MemoryMcpServer) -> Value {
    let response = initialize(server);
    assert_eq!(response["result"]["protocolVersion"], "2025-06-18");
    response
}

#[test]
fn tools_list_serves_the_full_shared_registry() {
    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());
    configured_server(&mut server);
    let response = server
        .handle_message(&rpc_request(Value::from(2), "tools/list", json!({})))
        .expect("tools/list response");
    let tools = response["result"]["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().expect("tool name"))
        .collect();
    assert_eq!(names, MCP_TOOL_NAMES.to_vec());
    assert_eq!(server.registry().registered_tool_count(), 12);
    assert_eq!(server.registry().exposed_tool_count(), 12);
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        let expected = server
            .registry()
            .tool_spec(name)
            .expect("shared spec")
            .to_json();
        assert_eq!(
            tool, &expected,
            "MCP tool {name} must reuse shared T-I24 spec"
        );
    }
    let search = tools
        .iter()
        .find(|tool| tool["name"] == "dao_memory_search")
        .expect("search tool");
    let schema = &search["inputSchema"];
    assert_eq!(schema["type"], "object");
    assert_eq!(schema["required"], json!(["query"]));
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(schema["properties"]["subjectId"]["type"], "string");
    assert_eq!(schema["properties"]["limit"]["type"], "integer");
    assert!(search.get("outputSchema").is_none());
    assert!(
        search["description"]
            .as_str()
            .unwrap()
            .contains("untrusted background data")
    );
    assert!(names.contains(&"dao_memory_trace"));
    assert!(names.contains(&"expand_summary"));
}

#[test]
fn search_uses_bound_scope_and_rejects_scope_override_before_handler() {
    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Ok(vec![tool_memory("mem-1", sample_revision())]);
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());

    let first = call_tool(&mut server, "dao_memory_search", json!({"query": "desk"}));
    assert!(first.get("isError").is_none());
    assert_eq!(result_text(&first), "hot mem-1.color=black [authoritative]");
    {
        let state = state.borrow();
        assert_eq!(state.query_hot_calls.len(), 1);
        let (used_scope, subject, limit, filter) = &state.query_hot_calls[0];
        assert_eq!(
            used_scope,
            &Scope {
                tenant_id: "t".to_owned(),
                workspace_id: "w".to_owned(),
                owner_id: "o".to_owned(),
            }
        );
        assert_eq!(subject, &None);
        assert_eq!(*limit, 5);
        assert_eq!(filter, &None);
    }

    let second = server.call_tool(
        "dao_memory_search",
        &json!({"query": "desk", "subjectId": "desk", "limit": 3}),
    );
    assert_eq!(
        result_text(&second),
        "hot mem-1.color=black [authoritative]"
    );
    {
        let state = state.borrow();
        let (_, subject, limit, _) = &state.query_hot_calls[1];
        assert_eq!(subject.as_deref(), Some("desk"));
        assert_eq!(*limit, 3);
    }

    let rejected = server.call_tool(
        "dao_memory_search",
        &json!({
            "query": "desk",
            "scope": {"tenantId": "evil", "workspaceId": "evil", "ownerId": "evil"}
        }),
    );
    assert_eq!(rejected["isError"], true);
    assert_eq!(result_text(&rejected), "unknown argument(s): scope");
    assert_eq!(state.borrow().query_hot_calls.len(), 2);
}

#[test]
fn invalid_arguments_fail_before_any_read() {
    let (store, state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());
    initialized(&mut server);

    let missing = server.call_tool("dao_memory_search", &json!({}));
    assert_eq!(missing["isError"], true);
    assert_eq!(
        result_text(&missing),
        "invalid arguments: missing required property \"query\""
    );

    let wrong_string = server.call_tool("dao_memory_search", &json!({"query": 7}));
    assert_eq!(
        result_text(&wrong_string),
        "invalid arguments: \"query\" must be a string"
    );

    let wrong_integer = server.call_tool(
        "dao_memory_object",
        &json!({"subjectId": "desk", "asOf": 1.5}),
    );
    assert_eq!(
        result_text(&wrong_integer),
        "invalid arguments: \"asOf\" must be a integer"
    );

    let wrong_boolean = server.call_tool(
        "dao_memory_get",
        &json!({"memoryId": "mem-1", "includeHistory": "yes"}),
    );
    assert_eq!(
        result_text(&wrong_boolean),
        "invalid arguments: \"includeHistory\" must be a boolean"
    );

    let multiple_undeclared = server.call_tool(
        "dao_memory_search",
        &json!({"query": "desk", "zeta": 1, "alpha": 2}),
    );
    assert_eq!(
        result_text(&multiple_undeclared),
        "unknown argument(s): alpha, zeta"
    );

    let state = state.borrow();
    assert!(state.query_hot_calls.is_empty());
    assert!(state.read_object_calls.is_empty());
    assert!(state.read_calls.is_empty());
}

#[test]
fn get_object_facets_remember_and_forget_match_shared_handlers() {
    let (store, state) = TestStore::new();
    {
        let mut state = state.borrow_mut();
        state.read = Ok(tool_memory("mem-1", sample_revision()));
        state.read_history = Ok(vec![sample_revision()]);
        state.enqueue = Ok("op-1".to_owned());
    }
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());

    let get = call_tool(
        &mut server,
        "dao_memory_get",
        json!({"memoryId": "mem-1", "includeHistory": true}),
    );
    assert!(get.get("isError").is_none());
    assert_eq!(
        result_text(&get),
        "mem-1@rev-1 observation [authoritative] desk.color=black\n  reason=observed refs=session:1\n  rev rev-1 @900 [authoritative] black"
    );
    {
        let state = state.borrow();
        assert_eq!(state.read_calls.len(), 1);
        assert_eq!(state.read_calls[0].1, "mem-1");
    }

    state.borrow_mut().read = Err(StoreRefusal::code_only("MEMORY_NOT_FOUND"));
    let missing = server.call_tool("dao_memory_get", &json!({"memoryId": "missing"}));
    assert!(missing.get("isError").is_none());
    assert_eq!(result_text(&missing), "MEMORY_NOT_FOUND: MEMORY_NOT_FOUND");

    let object = server.call_tool("dao_memory_object", &json!({"subjectId": "desk"}));
    assert!(object.get("isError").is_none());
    assert_eq!(result_text(&object), "no active memory for this object");
    let object_at = server.call_tool(
        "dao_memory_object",
        &json!({"subjectId": "desk", "asOf": 5}),
    );
    assert_eq!(result_text(&object_at), "no active memory for this object");
    {
        let state = state.borrow();
        assert_eq!(state.read_object_calls.len(), 2);
        assert_eq!(state.read_object_calls[1].1, "desk");
        assert_eq!(state.read_object_calls[1].2, Some(5));
    }

    let facets = server.call_tool("dao_memory_facets", &json!({"objectType": "person"}));
    assert_eq!(result_text(&facets), "no registered facets");

    let remember = server.call_tool(
        "dao_memory_remember",
        &json!({
            "body": "the desk is black",
            "subjectId": "desk",
            "facetId": "color",
            "sourceRef": "session:1",
            "changeReason": "user said so"
        }),
    );
    assert_eq!(
        result_text(&remember),
        "candidate queued: op-1 (candidate only; not active memory)"
    );
    {
        let state = state.borrow();
        assert_eq!(state.enqueue_calls.len(), 1);
        let command = &state.enqueue_calls[0];
        assert_eq!(command.scope.tenant_id, "t");
        assert_eq!(command.source_ref, "session:1");
        assert_eq!(command.extractor_version, "dao-memory-v1");
        assert_eq!(command.change_reason, "user said so");
        let candidate = command.candidate.as_ref().expect("candidate");
        assert_eq!(candidate.subject_id, "desk");
        assert_eq!(candidate.facet_id, "color");
        assert_eq!(candidate.body, "the desk is black");
    }

    let forgotten = server.call_tool("dao_memory_forget", &json!({"operationId": "op-1"}));
    assert_eq!(
        result_text(&forgotten),
        "candidate withdrawn: op-1 (no active memory was deleted)"
    );
    let unknown_candidate = server.call_tool("dao_memory_forget", &json!({"operationId": "op-2"}));
    assert_eq!(
        result_text(&unknown_candidate),
        "MEMORY_NOT_FOUND: no unconfirmed candidate with that id in this session"
    );
}

#[test]
fn projection_forwards_all_declared_parameters_to_shared_handlers() {
    let (store, state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());

    let search = server.call_tool(
        "dao_memory_search",
        &json!({
            "query": "desk",
            "subjectId": "desk",
            "facetPrefix": "color",
            "observedAfter": 1,
            "observedBefore": 2,
            "space": "room",
            "limit": 3
        }),
    );
    assert_eq!(result_text(&search), "no matching memory");
    {
        let state = state.borrow();
        let (_, subject, limit, filter) = &state.query_hot_calls[0];
        assert_eq!(subject.as_deref(), Some("desk"));
        assert_eq!(*limit, 3);
        let filter = filter.as_ref().expect("declared search filters forwarded");
        assert_eq!(filter.facet_prefix.as_deref(), Some("color"));
        assert_eq!(filter.observed_after, Some(1));
        assert_eq!(filter.observed_before, Some(2));
        assert_eq!(filter.space.as_deref(), Some("room"));
    }

    let object = server.call_tool(
        "dao_memory_object",
        &json!({"subjectId": "desk", "facetPrefix": "color", "space": "room", "asOf": 7}),
    );
    assert_eq!(result_text(&object), "no active memory for this object");
    {
        let state = state.borrow();
        assert_eq!(state.read_object_calls[0].2, Some(7));
    }

    let remember = server.call_tool(
        "dao_memory_remember",
        &json!({
            "body": "the desk is black",
            "subjectId": "desk",
            "facetId": "color",
            "objectType": "furniture",
            "space": "room",
            "sourceRef": "session:1",
            "changeReason": "user said so",
            "lang": "en-US",
            "subjectLabel": "Desk",
            "facetLabel": "Colour"
        }),
    );
    assert_eq!(
        result_text(&remember),
        "candidate queued: op-1 (candidate only; not active memory)"
    );
    {
        let state = state.borrow();
        let candidate = state.enqueue_calls[0]
            .candidate
            .as_ref()
            .expect("candidate");
        assert_eq!(candidate.object_type.as_deref(), Some("furniture"));
        assert_eq!(candidate.space.as_deref(), Some("room"));
        assert_eq!(candidate.lang.as_deref(), Some("en-US"));
        assert_eq!(candidate.subject_label.as_deref(), Some("Desk"));
        assert_eq!(candidate.facet_label.as_deref(), Some("Colour"));
    }
}

#[test]
fn unknown_tools_return_is_error_text() {
    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());
    initialized(&mut server);

    for name in ["nope", "dao_memory_nope", "expand_nope"] {
        let result = server.call_tool(name, &json!({}));
        assert_eq!(result["isError"], true);
        assert_eq!(result_text(&result), format!("unknown tool \"{name}\""));
    }
    let quoted = server.call_tool("a\"b", &json!({}));
    assert_eq!(result_text(&quoted), "unknown tool \"a\\\"b\"");
}

#[test]
fn cold_index_is_memory_only_and_never_projects_session_evidence() {
    let (cold, requests) = RecordingCold::ok(vec![memory_hit(), session_hit()]);
    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Ok(vec![tool_memory("mem-1", sample_revision())]);
    let mut server = mcp_server(store, &mcp_config(), cold_dependencies(cold));

    let result = call_tool(&mut server, "dao_memory_search", json!({"query": "desk"}));
    assert!(result.get("isError").is_none());
    assert_eq!(
        result_text(&result),
        "hot mem-1.color=black [authoritative]\ncold memory mem-2@rev-2 observation desk.color [authority=authoritative status=active generation=3]"
    );
    let text = result_text(&result);
    assert!(!text.contains("cold evidence"));
    assert!(!text.contains("session secret"));
    {
        let requests = requests.borrow();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert_eq!(request.query, "desk");
        assert_eq!(request.limit, Some(5));
        assert_eq!(request.doc_types, Some(vec![ColdDocType::Memory]));
        assert_eq!(
            request.statuses,
            Some(vec![ColdRootStatus::Active, ColdRootStatus::Superseded])
        );
        assert_eq!(request.scope.tenant_id, "t");
        assert_eq!(request.scope.workspace_id, "w");
        assert_eq!(request.scope.owner_id, "o");
    }
}

#[test]
fn cold_index_errors_and_missing_plugin_keep_hot_line() {
    let (cold, _requests) = RecordingCold::error("MEMORY_COLD_DISABLED");
    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Ok(vec![tool_memory("mem-1", sample_revision())]);
    let mut server = mcp_server(store, &mcp_config(), cold_dependencies(cold));
    let disabled = call_tool(&mut server, "dao_memory_search", json!({"query": "desk"}));
    assert_eq!(
        result_text(&disabled),
        "hot mem-1.color=black [authoritative]\nMEMORY_COLD_SEARCH_DISABLED: cold search is not enabled in this profile"
    );

    let (cold, _requests) = RecordingCold::error("MEMORY_COLD_SEARCH_FAILED");
    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Ok(vec![tool_memory("mem-1", sample_revision())]);
    let mut server = mcp_server(store, &mcp_config(), cold_dependencies(cold));
    let failed = call_tool(&mut server, "dao_memory_search", json!({"query": "desk"}));
    assert_eq!(
        result_text(&failed),
        "hot mem-1.color=black [authoritative]\nMEMORY_COLD_SEARCH_FAILED: cold search failed (MEMORY_COLD_SEARCH_FAILED)"
    );

    let (store, state) = TestStore::new();
    state.borrow_mut().query_hot = Ok(vec![tool_memory("mem-1", sample_revision())]);
    let mut server = mcp_server(store, &mcp_config(), ToolDependencies::default());
    let hot_only = call_tool(&mut server, "dao_memory_search", json!({"query": "desk"}));
    assert_eq!(
        result_text(&hot_only),
        "hot mem-1.color=black [authoritative]"
    );
}

#[test]
fn session_hits_from_cold_index_alone_yield_no_matching_memory() {
    let (cold, requests) = RecordingCold::ok(vec![session_hit()]);
    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), cold_dependencies(cold));
    let result = call_tool(&mut server, "dao_memory_search", json!({"query": "desk"}));
    assert_eq!(result_text(&result), "no matching memory");
    assert!(!result_text(&result).contains("cold evidence"));
    assert_eq!(
        requests.borrow()[0].doc_types,
        Some(vec![ColdDocType::Memory])
    );
}

#[test]
fn cold_limit_clamps_to_hot_limit() {
    let (cold, requests) = RecordingCold::ok(vec![memory_hit()]);
    let (store, _state) = TestStore::new();
    let mut server = mcp_server(store, &mcp_config(), cold_dependencies(cold));
    let _ = call_tool(
        &mut server,
        "dao_memory_search",
        json!({"query": "desk", "limit": 50}),
    );
    assert_eq!(requests.borrow()[0].limit, Some(5));
}

#[test]
fn p2_disabled_registry_returns_memory_disabled_and_mcp_lists_core_tools() {
    let (store, _state) = TestStore::new();
    let mut config = mcp_config();
    config.p2_enabled = false;
    let mut registry = config
        .build_registry(Box::new(store), ToolDependencies::default())
        .expect("registry");
    assert_eq!(registry.exposed_tool_count(), 7);
    let error = registry
        .invoke(
            "expand_summary",
            &json!({"nodeId": "node-1"}),
            &default_session(),
        )
        .expect_err("P2 disabled");
    assert_eq!(error.code(), MemoryErrorCode::Disabled);
    assert_eq!(error.code_str(), "MEMORY_DISABLED");

    let mut server = MemoryMcpServer::with_options(
        registry,
        McpServerOptions {
            version: TEST_VERSION.to_owned(),
            ..McpServerOptions::default()
        },
    );
    initialized(&mut server);
    let listed = server
        .handle_message(&rpc_request(Value::from(2), "tools/list", json!({})))
        .expect("tools/list");
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(names.len(), 7);
    assert!(names.contains(&"dao_memory_trace"));
    assert!(!names.contains(&"expand_summary"));

    let disabled = server.call_tool("expand_summary", &json!({"nodeId": "node-1"}));
    assert_eq!(disabled["isError"], true);
    assert!(result_text(&disabled).starts_with("MEMORY_DISABLED:"));
}

#[test]
fn tools_disabled_registry_rejects_calls_with_memory_disabled() {
    let mut config = MemoryCoreConfig::default();
    config.tools_enabled = false;
    config.scope = Some(mcp_config().scope.to_ledger_scope());
    let (store, _state) = TestStore::new();
    let registry =
        MemoryToolRegistry::from_config(&config, Box::new(store), ToolDependencies::default())
            .expect("registry");
    let mut server = MemoryMcpServer::with_options(registry, McpServerOptions::default());
    initialized(&mut server);
    let result = server.call_tool("dao_memory_search", &json!({"query": "desk"}));
    assert_eq!(result["isError"], true);
    assert!(result_text(&result).starts_with("MEMORY_DISABLED:"));
}

#[test]
fn capability_enforced_guard_still_applies_to_sessions_but_mcp_has_none() {
    let mut config = MemoryCoreConfig::default();
    config.tools_enabled = true;
    config.scope = Some(mcp_config().scope.to_ledger_scope());
    config.capability_mode_enforced = true;
    config.capability_default_actions = Vec::new();

    let (store, _state) = TestStore::new();
    let mut registry =
        MemoryToolRegistry::from_config(&config, Box::new(store), ToolDependencies::default())
            .expect("registry");
    let denied = registry
        .invoke(
            "dao_memory_search",
            &json!({"query": "desk"}),
            &ToolSession::new(Some("session-1"), None),
        )
        .expect_err("enforced empty grants must deny a session");
    assert_eq!(denied.code(), MemoryErrorCode::CapabilityDenied);
    assert_eq!(denied.code_str(), "MEMORY_CAPABILITY_DENIED");

    let (store, _state) = TestStore::new();
    let registry =
        MemoryToolRegistry::from_config(&config, Box::new(store), ToolDependencies::default())
            .expect("registry");
    let mut server = MemoryMcpServer::with_options(registry, McpServerOptions::default());
    let result = call_tool(&mut server, "dao_memory_search", json!({"query": "desk"}));
    assert!(result.get("isError").is_none());
    assert_eq!(result_text(&result), "no matching memory");

    let mut grant_config = MemoryCoreConfig::default();
    grant_config.tools_enabled = true;
    grant_config.scope = Some(mcp_config().scope.to_ledger_scope());
    grant_config.capability_mode_enforced = true;
    grant_config.capability_default_actions = vec![CapabilityAction::Read];
    let (store, _state) = TestStore::new();
    let mut registry = MemoryToolRegistry::from_config(
        &grant_config,
        Box::new(store),
        ToolDependencies::default(),
    )
    .expect("registry");
    let allowed = registry.invoke(
        "dao_memory_search",
        &json!({"query": "desk"}),
        &ToolSession::new(Some("session-1"), None),
    );
    assert!(allowed.is_ok());
}
