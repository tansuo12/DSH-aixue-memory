// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod support;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use dao_ipc_protocol::capability::RefusalCode;
use dao_ipc_protocol::{JSONRPC_INVALID_PARAMS, JSONRPC_SERVER_ERROR};
use dao_memory::config::MemoryCoreConfig;
use dao_plugin_sidecar::server::{HandlerOutcome, MemoryHandler, RequestHandler, RpcRequest};
use dao_plugin_sidecar::service::{CallContext, SidecarService, canonical_scope};
use serde_json::{Value, json};

use support::*;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn call_service(
    service: &mut SidecarService,
    method: &str,
    params: Value,
) -> Result<Value, dao_ipc_protocol::RpcError> {
    let cancelled = AtomicBool::new(false);
    let ctx = CallContext {
        cancelled: &cancelled,
        now_ms: now_ms(),
    };
    service.dispatch(method, Some(&params), &ctx)
}

#[test]
fn initialize_negotiates_version_and_requires_handshake() {
    let (service, _store) = build_default_service();
    let mut handler = MemoryHandler::new(service);
    let cancel = Arc::new(AtomicBool::new(false));
    let request = |method: &str, params: Value| RpcRequest {
        id: json!(1),
        method: method.to_owned(),
        params: Some(params),
        protocol_version: None,
        timeout_ms: None,
        connection_id: 7,
    };
    // Before initialize: business method refused, ping allowed.
    let HandlerOutcome::Response(Err(error)) = handler.handle(request("status/get", json!({})), &cancel) else {
        panic!("expected not initialized error");
    };
    assert_eq!(error.code, dao_ipc_protocol::JSONRPC_SERVER_NOT_INITIALIZED);
    let HandlerOutcome::Response(Ok(pong)) = handler.handle(request("ping", json!({})), &cancel) else {
        panic!("expected pong");
    };
    assert_eq!(pong["pong"], true);
    assert_eq!(pong["protocolVersion"], "1.0");

    // Unsupported version is rejected and does not initialize.
    let HandlerOutcome::Response(Err(error)) =
        handler.handle(request("initialize", initialize_params("9.9")), &cancel)
    else {
        panic!("expected version error");
    };
    assert_eq!(error.code, JSONRPC_INVALID_PARAMS);
    assert_eq!(
        error.data.unwrap()["supportedProtocolVersions"],
        json!(["1.0"])
    );

    // Valid version initializes and reports protocol/methods/limits.
    let HandlerOutcome::Response(Ok(initialized)) =
        handler.handle(request("initialize", initialize_params("1.0")), &cancel)
    else {
        panic!("expected initialize result");
    };
    assert_eq!(initialized["protocolVersion"], "1.0");
    assert_eq!(initialized["protocol"], "dsh-dao-sidecar");
    assert_eq!(initialized["serverVersion"], env!("CARGO_PKG_VERSION"));
    assert!(initialized["methods"].as_array().unwrap().iter().any(|item| item == "tools/call"));
    assert!(initialized["adrEntries"].as_array().unwrap().iter().any(|item| item == "write_facet"));
    assert_eq!(initialized["limits"]["queueCapacity"], 8);

    // Second initialize on the same connection is rejected.
    let HandlerOutcome::Response(Err(error)) =
        handler.handle(request("initialize", initialize_params("1.0")), &cancel)
    else {
        panic!("expected already initialized error");
    };
    assert_eq!(error.code, dao_ipc_protocol::JSONRPC_INVALID_REQUEST);

    // Top-level protocolVersion mismatch is rejected on any request.
    let mut mismatched = request("status/get", json!({}));
    mismatched.protocol_version = Some("2.0".to_owned());
    let HandlerOutcome::Response(Err(error)) = handler.handle(mismatched, &cancel) else {
        panic!("expected version rejection");
    };
    assert_eq!(error.code, JSONRPC_INVALID_PARAMS);
    assert_eq!(
        error.data.unwrap()["supportedProtocolVersions"],
        json!(["1.0"])
    );

    // A second connection must initialize independently.
    let mut second = request("status/get", json!({}));
    second.connection_id = 8;
    let HandlerOutcome::Response(Err(error)) = handler.handle(second, &cancel) else {
        panic!("expected not initialized on new connection");
    };
    assert_eq!(error.code, dao_ipc_protocol::JSONRPC_SERVER_NOT_INITIALIZED);
}

#[test]
fn adr_refusal_order_and_no_commit_for_all_four_entries() {
    let (mut service, store) = build_default_service();
    let canonical = canonical_scope(&test_scope());
    let now = now_ms();
    let valid = service.issuer().issue_with_id(&canonical, now + 60_000, "valid");
    let expired = service.issuer().issue_with_id(&canonical, now - 1, "expired");
    let mut tampered = valid.clone().into_bytes();
    let last = tampered.len() - 1;
    tampered[last] = if tampered[last] == b'0' { b'1' } else { b'0' };
    let tampered = String::from_utf8(tampered).unwrap();

    let entries = [
        ("write_facet", json!({
            "body": "SECRET-BODY-marker",
            "subjectId": "desk",
            "facetId": "color",
            "sourceRef": "source-1",
            "changeReason": "observed",
        })),
        ("assemble_context", json!({"zones": {"p3": ["hello"]}})),
        ("awaken", json!({"trigger": {"event": {"terms": ["desk"]}}})),
        ("check_capability", json!({})),
    ];

    for (entry, base) in &entries {
        let expect_refusal = |service: &mut SidecarService, params: Value, expected: RefusalCode| {
            let error = call_service(service, entry, params).expect_err("expected refusal");
            assert_eq!(error.code, JSONRPC_SERVER_ERROR, "{entry}: {error:?}");
            assert_eq!(
                error.data.as_ref().unwrap()["code"],
                expected.as_str(),
                "{entry}: {error:?}"
            );
        };

        // cancelled + missing token => CALL_CANCELLED
        let mut params = base.clone();
        params["scope"] = json!(canonical);
        params["cancelled"] = json!(true);
        expect_refusal(&mut service, params, RefusalCode::CallCancelled);

        // missing token + wrong scope => CAPABILITY_MISSING
        let mut params = base.clone();
        params["scope"] = json!("other");
        expect_refusal(&mut service, params, RefusalCode::CapabilityMissing);

        // tampered token => CAPABILITY_MISSING
        let mut params = base.clone();
        params["token"] = json!(tampered);
        params["scope"] = json!(canonical);
        expect_refusal(&mut service, params, RefusalCode::CapabilityMissing);

        // expired token + wrong scope => CAPABILITY_EXPIRED
        let mut params = base.clone();
        params["token"] = json!(expired);
        params["scope"] = json!("other");
        expect_refusal(&mut service, params, RefusalCode::CapabilityExpired);

        // valid token + wrong scope => CAPABILITY_SCOPE_DENIED
        let mut params = base.clone();
        params["token"] = json!(valid);
        params["scope"] = json!("other");
        expect_refusal(&mut service, params, RefusalCode::CapabilityScopeDenied);

        // valid token + cancelled => CALL_CANCELLED
        let mut params = base.clone();
        params["token"] = json!(valid);
        params["scope"] = json!(canonical);
        params["cancelled"] = json!(true);
        expect_refusal(&mut service, params, RefusalCode::CallCancelled);

        assert_eq!(store.enqueue_count(), 0, "{entry} committed on refusal");
    }

    // Valid calls: only write_facet commits, exactly once.
    for (entry, base) in &entries {
        let mut params = base.clone();
        params["token"] = json!(valid);
        params["scope"] = json!({"tenantId": "t", "workspaceId": "w", "ownerId": "o"});
        let result = call_service(&mut service, entry, params).expect("valid ADR call");
        assert_eq!(result["ok"], true, "{entry}");
        assert_eq!(result["entry"], *entry);
        if *entry == "write_facet" {
            assert_eq!(store.enqueue_count(), 1);
            assert!(!result.to_string().contains("SECRET-BODY-marker"));
        } else {
            assert_eq!(store.enqueue_count(), 1);
        }
    }
    assert_eq!(service.committed_calls(), 1);
}

#[test]
fn capability_issue_is_bound_to_server_scope_and_expires() {
    let (mut service, _store) = build_default_service();
    let issued = call_service(
        &mut service,
        "capability/issue",
        json!({"scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"}, "expiresInMs": 50}),
    )
    .unwrap();
    assert_eq!(issued["scope"], "tenant:t/workspace:w/owner:o");
    assert_eq!(issued["protocolVersion"], "1.0");
    let token = issued["token"].as_str().unwrap();
    assert_eq!(token.split('.').count(), 3);
    assert_eq!(service.issued_capabilities(), 1);

    let wrong = call_service(
        &mut service,
        "capability/issue",
        json!({"scope": {"tenantId": "other", "workspaceId": "w", "ownerId": "o"}}),
    )
    .unwrap_err();
    assert_eq!(wrong.data.unwrap()["code"], "MEMORY_SCOPE_DENIED");

    let bad_ttl = call_service(
        &mut service,
        "capability/issue",
        json!({"expiresInMs": 0}),
    )
    .unwrap_err();
    assert_eq!(bad_ttl.code, JSONRPC_INVALID_PARAMS);

    // Valid immediately, then expired after sleeping past 50ms.
    let ok = call_service(
        &mut service,
        "check_capability",
        json!({"token": token, "scope": "tenant:t/workspace:w/owner:o"}),
    );
    assert!(ok.is_ok(), "{ok:?}");
    std::thread::sleep(std::time::Duration::from_millis(80));
    let expired = call_service(
        &mut service,
        "check_capability",
        json!({"token": token, "scope": "tenant:t/workspace:w/owner:o"}),
    )
    .unwrap_err();
    assert_eq!(expired.data.unwrap()["code"], "CAPABILITY_EXPIRED");
}

#[test]
fn tools_recall_config_status_and_capability_admin_are_exposed() {
    let (mut service, store) = build_default_service();

    // tools/list exposes the 7 core tools (P2 off).
    let listed = call_service(&mut service, "tools/list", json!({})).unwrap();
    assert_eq!(listed["registeredCount"], 12);
    assert_eq!(listed["exposedCount"], 7);
    let names: Vec<&str> = listed["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"dao_memory_search"));
    assert!(names.contains(&"dao_memory_trace"));
    assert!(!names.contains(&"expand_summary"));

    // tools/call search & remember.
    let searched = call_service(
        &mut service,
        "tools/call",
        json!({"name": "dao_memory_search", "arguments": {"query": "desk"}}),
    )
    .unwrap();
    assert_eq!(searched["isError"], false);
    assert!(searched["content"][0]["text"].as_str().unwrap().contains("no matching memory"));

    let remembered = call_service(
        &mut service,
        "tools/call",
        json!({
            "name": "dao_memory_remember",
            "arguments": {
                "body": "candidate body SECRET-marker",
                "subjectId": "desk",
                "facetId": "color",
                "sourceRef": "src-1",
                "changeReason": "observed",
            },
        }),
    )
    .unwrap();
    assert!(!remembered.to_string().contains("SECRET-marker"));
    assert_eq!(store.enqueue_count(), 1);

    // Unknown tool maps to existing MEMORY_INPUT_INVALID, without detail echo.
    let unknown = call_service(
        &mut service,
        "tools/call",
        json!({"name": "not_a_tool", "arguments": {}}),
    )
    .unwrap_err();
    assert_eq!(unknown.data.as_ref().unwrap()["code"], "MEMORY_INPUT_INVALID");
    assert!(!unknown.message.contains("not_a_tool"));

    // P2 admin is disabled when p2Enabled=false.
    let p2 = call_service(&mut service, "admin/p2/status", json!({})).unwrap_err();
    assert_eq!(p2.data.as_ref().unwrap()["code"], "MEMORY_DISABLED");

    // Capability admin.
    let grant = call_service(
        &mut service,
        "admin/capability/grant",
        json!({"sessionId": "s1", "actions": ["read", "write"]}),
    )
    .unwrap();
    assert_eq!(grant["grant"]["sessionId"], "s1");
    assert_eq!(grant["grant"]["actions"], json!(["read", "write"]));
    let allowed = call_service(
        &mut service,
        "admin/capability/check",
        json!({"sessionId": "s1", "action": "write"}),
    )
    .unwrap();
    assert_eq!(allowed["allowed"], true);
    let listed = call_service(&mut service, "admin/capability/list", json!({})).unwrap();
    assert_eq!(listed["grants"].as_array().unwrap().len(), 1);
    let revoked = call_service(
        &mut service,
        "admin/capability/revoke",
        json!({"sessionId": "s1"}),
    )
    .unwrap();
    assert_eq!(revoked["grant"]["actions"], json!([]));
    let released = call_service(
        &mut service,
        "admin/capability/release",
        json!({"sessionId": "s1"}),
    )
    .unwrap();
    assert_eq!(released["released"], true);
    let bad_action = call_service(
        &mut service,
        "admin/capability/check",
        json!({"sessionId": "s1", "action": "delete"}),
    )
    .unwrap_err();
    assert_eq!(bad_action.code, JSONRPC_INVALID_PARAMS);

    // Recall methods.
    let context = call_service(
        &mut service,
        "recall/assemble_context",
        json!({"zones": {"p0": ["stable"], "p3": ["volatile"]}}),
    )
    .unwrap();
    assert!(context["sections"].as_array().unwrap().len() == 5);
    let awaken = call_service(
        &mut service,
        "recall/awaken",
        json!({"trigger": {"event": {"terms": ["desk"]}, "candidates": [{
            "memoryId": "mem-1", "revisionId": "rev-1", "objectId": "desk",
            "facet": "color", "preview": "black desk", "observedAt": 900
        }]}}),
    )
    .unwrap();
    assert_eq!(awaken["items"].as_array().unwrap().len(), 1);

    // Status and config summaries contain no private paths or secrets.
    let status = call_service(&mut service, "status/get", json!({})).unwrap();
    assert_eq!(status["protocolVersion"], "1.0");
    assert_eq!(status["transport"], "unix");
    assert_eq!(status["scope"], "tenant:t/workspace:w/owner:o");
    assert_eq!(status["memory"]["exposedTools"], 7);
    let config = call_service(&mut service, "config/get", json!({})).unwrap();
    assert_eq!(config["loaded"], false);
    assert_eq!(config["memory"]["toolsEnabled"], true);
    assert!(!config.to_string().contains("/"));
}

#[test]
fn capability_enforced_guard_uses_existing_error_code() {
    let mut config = test_memory_config();
    config.capability_mode_enforced = true;
    let count = CountingStore::new();
    let enqueue_calls = count.enqueue_calls.clone();
    let mut service = build_service(config, Box::new(count)).expect("build service");
    let args = json!({
        "name": "dao_memory_remember",
        "sessionId": "session-1",
        "arguments": {
            "body": "body",
            "subjectId": "desk",
            "facetId": "color",
            "sourceRef": "src",
            "changeReason": "observed",
        },
    });
    let denied = call_service(&mut service, "tools/call", args.clone()).unwrap_err();
    assert_eq!(denied.data.as_ref().unwrap()["code"], "MEMORY_CAPABILITY_DENIED");
    assert_eq!(enqueue_calls.get(), 0);

    call_service(
        &mut service,
        "admin/capability/grant",
        json!({"sessionId": "session-1", "actions": ["write"]}),
    )
    .unwrap();
    let allowed = call_service(&mut service, "tools/call", args).unwrap();
    assert_eq!(allowed["isError"], false);
    assert_eq!(enqueue_calls.get(), 1);
}

#[test]
fn config_summary_hides_config_values_paths_and_secrets() {
    let loaded = dao_config::load_config_str(
        r#"{
          "configVersion": 1,
          "plugins": {
            "dao-memory": {
              "toolsEnabled": true,
              "scope": { "tenantId": "t", "workspaceId": "w", "ownerId": "o" }
            },
            "dao-memory-cold": { "path": "/private/absolute/secret.sqlite" }
          }
        }"#,
    )
    .expect("load config");
    let config = MemoryCoreConfig::from_resolved_document(&loaded.document).unwrap();
    let service = SidecarService::new(
        config,
        Box::new(CountingStore::new()),
        Some(loaded.document),
        dao_ipc_protocol::capability::CapabilityIssuer::from_random().unwrap(),
        dao_plugin_sidecar::TransportKind::Unix,
        default_limits(),
        Arc::new(dao_plugin_sidecar::SidecarMetrics::default()),
    )
    .unwrap();
    let summary = service.config_summary();
    let text = summary.to_string();
    assert!(!text.contains("/private/absolute"));
    assert!(!text.contains("secret.sqlite"));
    assert_eq!(summary["loaded"], true);
    assert_eq!(summary["configVersion"], 1);
    assert!(summary["plugins"].as_array().unwrap().iter().any(|item| item == "dao-memory"));
}

#[test]
fn adr_authorization_precedes_parameter_validation() {
    let (mut service, store) = build_default_service();
    let canonical = canonical_scope(&test_scope());
    let now = now_ms();
    let valid = service.issuer().issue_with_id(&canonical, now + 60_000, "valid");
    let expired = service.issuer().issue_with_id(&canonical, now - 1, "expired");
    let entries = [
        ("write_facet", json!({
            "body": "SECRET-BODY-marker",
            "subjectId": "desk",
            "facetId": "color",
            "sourceRef": "source-1",
            "changeReason": "observed",
        })),
        ("assemble_context", json!({})),
        ("awaken", json!({})),
        ("check_capability", json!({})),
    ];
    for (entry, base) in &entries {
        // 坏令牌 + 畸形 scope/cancelled 必须返回 CAPABILITY_MISSING，而非输入错误。
        let mut bad = base.clone();
        bad["token"] = json!("not-a-token");
        bad["scope"] = json!(123);
        bad["cancelled"] = json!("yes");
        let error = call_service(&mut service, entry, bad).unwrap_err();
        assert_eq!(
            error.data.as_ref().unwrap()["code"],
            "CAPABILITY_MISSING",
            "{entry}: {error:?}"
        );

        // 过期令牌 + 畸形 scope 返回 CAPABILITY_EXPIRED。
        let mut expired_call = base.clone();
        expired_call["token"] = json!(expired);
        expired_call["scope"] = json!({"tenantId": 1});
        let error = call_service(&mut service, entry, expired_call).unwrap_err();
        assert_eq!(
            error.data.as_ref().unwrap()["code"],
            "CAPABILITY_EXPIRED",
            "{entry}: {error:?}"
        );

        // 有效令牌 + 畸形 scope 返回 CAPABILITY_SCOPE_DENIED。
        let mut wrong_scope = base.clone();
        wrong_scope["token"] = json!(valid);
        wrong_scope["scope"] = json!(123);
        let error = call_service(&mut service, entry, wrong_scope).unwrap_err();
        assert_eq!(
            error.data.as_ref().unwrap()["code"],
            "CAPABILITY_SCOPE_DENIED",
            "{entry}: {error:?}"
        );

        // 授权通过后才校验 cancelled 字段类型。
        let mut bad_cancelled = base.clone();
        bad_cancelled["token"] = json!(valid);
        bad_cancelled["scope"] = json!(canonical);
        bad_cancelled["cancelled"] = json!("yes");
        let error = call_service(&mut service, entry, bad_cancelled).unwrap_err();
        assert_eq!(error.code, JSONRPC_INVALID_PARAMS, "{entry}: {error:?}");
    }
    assert_eq!(store.enqueue_count(), 0);
}
