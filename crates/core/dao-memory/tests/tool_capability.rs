// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_memory::*;

#[test]
fn maps_every_memory_tool_to_one_action_and_ignores_other_tools() {
    for (name, expected) in [
        ("dao_memory_search", "read"),
        ("dao_memory_get", "read"),
        ("dao_memory_object", "read"),
        ("dao_memory_facets", "read"),
        ("dao_memory_remember", "write"),
        ("dao_memory_forget", "write"),
        ("dao_memory_trace", "trace"),
        ("expand_summary", "read"),
        ("expand_evidence", "read"),
        ("expand_evidence_segment", "read"),
        ("expand_trajectory", "read"),
        ("expand_related", "read"),
    ] {
        let action = capability_action_for_tool(name).expect("mapped action");
        assert_eq!(action.as_str(), expected, "{name}");
    }
    assert_eq!(capability_action_for_tool("shell"), None);
    assert_eq!(capability_action_for_tool("unknown"), None);
}

#[test]
fn applies_defaults_explicit_grants_revocations_release_and_normalization() {
    let mut registry = MemoryCapabilityRegistry::new(&[
        dao_memory::CapabilityAction::Read,
        dao_memory::CapabilityAction::Trace,
    ]);
    assert!(registry.allows("session-a", dao_memory::CapabilityAction::Read));
    assert!(registry.allows("session-a", dao_memory::CapabilityAction::Trace));
    assert!(!registry.allows("session-a", dao_memory::CapabilityAction::Write));

    let grant = registry
        .set(
            "session-a",
            &[
                dao_memory::CapabilityAction::Write,
                dao_memory::CapabilityAction::Read,
                dao_memory::CapabilityAction::Write,
            ],
        )
        .unwrap();
    assert_eq!(grant.session_id, "session-a");
    assert_eq!(
        grant.actions,
        vec![
            dao_memory::CapabilityAction::Read,
            dao_memory::CapabilityAction::Write
        ]
    );
    assert!(registry.allows("session-a", dao_memory::CapabilityAction::Write));
    assert!(!registry.allows("session-b", dao_memory::CapabilityAction::Write));

    let revoked = registry.revoke("session-a").unwrap();
    assert!(revoked.actions.is_empty());
    assert!(!registry.allows("session-a", dao_memory::CapabilityAction::Read));
    assert_eq!(registry.list().len(), 1);
    assert!(registry.release("session-a"));
    assert!(!registry.release("session-a"));
    assert!(registry.allows("session-a", dao_memory::CapabilityAction::Read));

    // Updating an existing decision keeps its list position.
    registry.set("session-a", &[dao_memory::CapabilityAction::Read]).unwrap();
    registry.set("session-b", &[dao_memory::CapabilityAction::Write]).unwrap();
    registry.set("session-a", &[dao_memory::CapabilityAction::Trace]).unwrap();
    let listed: Vec<String> = registry.list().into_iter().map(|item| item.session_id).collect();
    assert_eq!(listed, vec!["session-a", "session-b"]);
    assert!(registry.allows("session-a", dao_memory::CapabilityAction::Trace));
    assert!(!registry.allows("session-a", dao_memory::CapabilityAction::Read));

    let empty = registry.set("", &[dao_memory::CapabilityAction::Read]).unwrap_err();
    assert_eq!(empty.code(), MemoryErrorCode::InputInvalid);
}

#[test]
fn guard_denies_only_guarded_tool_calls_that_carry_a_session() {
    let mut registry = MemoryCapabilityRegistry::new(&[
        dao_memory::CapabilityAction::Read,
        dao_memory::CapabilityAction::Trace,
    ]);
    {
        let guard = create_memory_tool_guard(&registry);
        assert!(guard.check("dao_memory_search", Some("session-a")).is_none());
        assert!(guard.check("dao_memory_trace", Some("session-a")).is_none());
        let denied = guard
            .check("dao_memory_remember", Some("session-a"))
            .expect("write denied");
        assert_eq!(
            denied.reason,
            "MEMORY_CAPABILITY_DENIED: write capability is not granted to this Session for dao_memory_remember"
        );
        assert_eq!(
            denied.info,
            CapabilityDeniedInfo {
                name: "MemoryCapabilityDeniedError".to_owned(),
                code: "MEMORY_CAPABILITY_DENIED".to_owned(),
                reason: "write capability is not granted".to_owned(),
            }
        );
        // Host calls without a session and other tools pass through.
        assert!(guard.check("dao_memory_remember", None).is_none());
        assert!(guard.check("shell", Some("session-a")).is_none());

        let error = capability_denied_error(denied);
        assert_eq!(error.code(), MemoryErrorCode::CapabilityDenied);
        assert_eq!(
            error.to_string(),
            "MEMORY_CAPABILITY_DENIED: write capability is not granted to this Session for dao_memory_remember"
        );
    }

    registry
        .set("session-a", &[dao_memory::CapabilityAction::Write])
        .unwrap();
    let guard = create_memory_tool_guard(&registry);
    assert!(guard.check("dao_memory_remember", Some("session-a")).is_none());
    assert!(guard.check("dao_memory_search", Some("session-a")).is_some());
}

#[test]
fn capability_mode_enforced_rejects_before_handler_and_host_calls_pass() {
    let mut config = tool_support::test_memory_config();
    config.capability_mode_enforced = true;
    let (store, state) = tool_support::TestStore::new();
    let mut registry =
        MemoryToolRegistry::from_config(&config, Box::new(store), ToolDependencies::default())
            .unwrap();
    let session = ToolSession::new(Some("session-a"), Some("turn:1"));

    // Default grants are read+trace: search succeeds, remember is denied.
    let search = registry
        .invoke("dao_memory_search", &serde_json::json!({"query": "desk"}), &session)
        .unwrap();
    assert_eq!(search.text, "no matching memory");
    assert!(state.borrow().query_hot_calls.len() == 1);

    let denied = registry
        .invoke(
            "dao_memory_remember",
            &serde_json::json!({
                "body": "desk is black",
                "subjectId": "desk",
                "facetId": "color",
                "sourceRef": "session:1",
                "changeReason": "user said so"
            }),
            &session,
        )
        .unwrap_err();
    assert_eq!(denied.code(), MemoryErrorCode::CapabilityDenied);
    assert_eq!(
        denied.to_string(),
        "MEMORY_CAPABILITY_DENIED: write capability is not granted to this Session for dao_memory_remember"
    );
    assert!(state.borrow().enqueue_calls.is_empty());
    let denial = registry
        .capability_denial("dao_memory_remember", Some("session-a"))
        .expect("structured denial");
    assert_eq!(denial.info.code, "MEMORY_CAPABILITY_DENIED");

    // Host call without a session passes the guard and reaches the handler.
    let host = registry
        .invoke(
            "dao_memory_remember",
            &serde_json::json!({
                "body": "desk is black",
                "subjectId": "desk",
                "facetId": "color",
                "sourceRef": "session:1",
                "changeReason": "user said so"
            }),
            &ToolSession::new(None, None),
        )
        .unwrap();
    assert_eq!(
        host.text,
        "candidate queued: op-1 (candidate only; not active memory)"
    );

    // Granting write allows a session call; capabilityMode off ignores decisions.
    registry
        .capability_registry_mut()
        .set("session-a", &[dao_memory::CapabilityAction::Write])
        .unwrap();
    assert!(
        registry
            .invoke(
                "dao_memory_remember",
                &serde_json::json!({
                    "body": "desk is black",
                    "subjectId": "desk",
                    "facetId": "color",
                    "sourceRef": "session:1",
                    "changeReason": "user said so"
                }),
                &session,
            )
            .is_ok()
    );
    config.capability_mode_enforced = false;
    let (store, _) = tool_support::TestStore::new();
    let mut open =
        MemoryToolRegistry::from_config(&config, Box::new(store), ToolDependencies::default())
            .unwrap();
    assert!(
        open.invoke(
            "dao_memory_remember",
            &serde_json::json!({
                "body": "desk is black",
                "subjectId": "desk",
                "facetId": "color",
                "sourceRef": "session:1",
                "changeReason": "user said so"
            }),
            &session,
        )
        .is_ok()
    );
}

mod tool_support;
