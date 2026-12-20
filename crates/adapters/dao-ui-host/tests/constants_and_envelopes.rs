// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_ui_host::config::UiPanelConfig;
use dao_config::plugins::CLIENT_UI_DAO_MEMORY_FIELDS;
use dao_config::schema::DefaultSpec;
use dao_ui_host::constants::{
    BATCH_LIMIT, CHANGE_REASON_DELETE, CHANGE_REASON_DELETE_MANY, CHANGE_REASON_REJECT,
    CHANGE_REASON_REJECT_MANY, DREAM_SOURCE_MAX_CHARS, DREAM_SOURCES_MAX,
    DREAM_SUMMARY_MAX_CHARS, FEEDBACK_BODY_MAX_CHARS, FEEDBACK_SUBJECT_MAX_CHARS, QUERY_MAX_CHARS,
    TAG_LIMIT, TAG_MANAGEMENT_PREFIX, TAG_MAX_CHARS, UI_FIXED_CHANGE_REASONS, UI_METHODS,
    tag_management_reason,
};
use dao_ui_host::envelope::RemoteResult;
use dao_ui_host::error::UiLocalErrorCode;
use dao_ui_host::wire::PanelRefusal;
use dao_ui_host::version::{
    UI_PROTOCOL_VERSION, UI_RPC_API_VERSION, UiRpcRequest, initialize_ui_rpc,
    negotiate_api_version, negotiate_protocol_version,
};
use serde_json::json;

#[test]
fn fixed_chinese_strings_are_byte_exact() {
    assert_eq!(
        CHANGE_REASON_REJECT.as_bytes(),
        "用户在 DAO 记忆面板驳回候选".as_bytes()
    );
    assert_eq!(
        CHANGE_REASON_REJECT_MANY.as_bytes(),
        "用户在 DAO 记忆面板批量驳回候选".as_bytes()
    );
    assert_eq!(
        CHANGE_REASON_DELETE.as_bytes(),
        "用户在 DAO 记忆管理中删除记忆".as_bytes()
    );
    assert_eq!(
        CHANGE_REASON_DELETE_MANY.as_bytes(),
        "用户在 DAO 记忆管理中批量删除记忆".as_bytes()
    );
    assert_eq!(TAG_MANAGEMENT_PREFIX.as_bytes(), "标签管理：".as_bytes());
    assert_eq!(TAG_MANAGEMENT_PREFIX.as_bytes()[12..], [0xEF, 0xBC, 0x9A]);
    assert_eq!(UI_FIXED_CHANGE_REASONS.len(), 4);
    assert_eq!(
        UI_FIXED_CHANGE_REASONS,
        [
            CHANGE_REASON_REJECT,
            CHANGE_REASON_REJECT_MANY,
            CHANGE_REASON_DELETE,
            CHANGE_REASON_DELETE_MANY,
        ]
    );
    assert_eq!(tag_management_reason("old"), "标签管理：old");
    let long = tag_management_reason(&"a".repeat(300));
    assert_eq!(long.encode_utf16().count(), 256);
    assert!(long.starts_with("标签管理："));
    assert_eq!(long, format!("标签管理：{}", "a".repeat(256 - 5)));
}

#[test]
fn limits_match_contract_constants() {
    assert_eq!(TAG_LIMIT, 8);
    assert_eq!(TAG_MAX_CHARS, 32);
    assert_eq!(BATCH_LIMIT, 100);
    assert_eq!(QUERY_MAX_CHARS, 200);
    assert_eq!(UiPanelConfig::default().max_memories(), 500);
    assert_eq!(DREAM_SUMMARY_MAX_CHARS, 512);
    assert_eq!(DREAM_SOURCES_MAX, 32);
    assert_eq!(DREAM_SOURCE_MAX_CHARS, 256);
    assert_eq!(FEEDBACK_SUBJECT_MAX_CHARS, 128);
    assert_eq!(FEEDBACK_BODY_MAX_CHARS, 1024);
}

#[test]
fn config_defaults_and_validation_messages() {
    let defaults = UiPanelConfig::default();
    for (key, expected) in [
        ("maxCandidates", 20),
        ("maxMemories", 500),
        ("maxBackfillFacets", 20),
        ("reviewAlertThreshold", 5),
    ] {
        let spec = CLIENT_UI_DAO_MEMORY_FIELDS
            .iter()
            .find(|spec| spec.name == key)
            .expect("dao-config UI field");
        assert_eq!(spec.default, DefaultSpec::Int(expected));
    }
    assert_eq!(
        defaults.to_json(),
        json!({
            "maxCandidates": 20,
            "maxMemories": 500,
            "maxBackfillFacets": 20,
            "reviewAlertThreshold": 5
        })
    );
    assert_eq!(
        UiPanelConfig::from_json(&json!({})).unwrap(),
        defaults
    );
    let custom = UiPanelConfig::from_json(&json!({
        "maxCandidates": 3,
        "maxMemories": 7,
        "maxBackfillFacets": 2,
        "reviewAlertThreshold": 4
    }))
    .unwrap();
    assert_eq!(
        custom.to_json(),
        json!({
            "maxCandidates": 3,
            "maxMemories": 7,
            "maxBackfillFacets": 2,
            "reviewAlertThreshold": 4
        })
    );
    assert_eq!(
        UiPanelConfig::new(0, 500, 20, 5).unwrap_err(),
        "dao-memory-panel: maxCandidates must be a positive integer"
    );
    assert_eq!(
        UiPanelConfig::new(20, -1, 20, 5).unwrap_err(),
        "dao-memory-panel: maxMemories must be a positive integer"
    );
    assert_eq!(
        UiPanelConfig::new(20, 500, 0, 5).unwrap_err(),
        "dao-memory-panel: maxBackfillFacets must be a positive integer"
    );
    assert_eq!(
        UiPanelConfig::new(20, 500, 20, 0).unwrap_err(),
        "dao-memory-panel: reviewAlertThreshold must be a positive integer"
    );
    assert_eq!(
        UiPanelConfig::new(20, 500, 20, 9_007_199_254_740_992).unwrap_err(),
        "dao-memory-panel: reviewAlertThreshold must be a positive integer"
    );
    assert_eq!(
        UiPanelConfig::from_json(&json!({"maxCandidates": 1.5})).unwrap_err(),
        "dao-memory-panel: maxCandidates must be a positive integer"
    );
    assert_eq!(
        UiPanelConfig::from_json(&json!({"maxMemories": "500"})).unwrap_err(),
        "dao-memory-panel: maxMemories must be a positive integer"
    );
    assert_eq!(
        UiPanelConfig::from_json(&json!({"maxCandidates": 3, "extra": 1})).unwrap_err(),
        "dao-memory-panel: extra is not a supported configuration key"
    );
    assert!(UiPanelConfig::from_json(&json!({"maxCandidates": 3, "extra": 1})).is_err());
}

#[test]
fn four_ui_local_error_codes_are_typed() {
    assert_eq!(
        UiLocalErrorCode::ScopeUnbound.as_str(),
        "MEMORY_SCOPE_UNBOUND"
    );
    assert_eq!(
        UiLocalErrorCode::PanelUnavailable.as_str(),
        "MEMORY_PANEL_UNAVAILABLE"
    );
    assert_eq!(
        UiLocalErrorCode::TelemetryDisabled.as_str(),
        "MEMORY_TELEMETRY_DISABLED"
    );
    assert_eq!(
        UiLocalErrorCode::VectorIndexUnavailable.as_str(),
        "MEMORY_VECTOR_INDEX_UNAVAILABLE"
    );
    assert_eq!(UiLocalErrorCode::ALL.len(), 4);
}

#[test]
fn thirty_method_metadata_scope_and_arity() {
    assert_eq!(UI_METHODS.len(), 30);
    let no_scope: Vec<&str> = UI_METHODS
        .iter()
        .filter(|spec| !spec.requires_scope)
        .map(|spec| spec.name)
        .collect();
    assert_eq!(no_scope, ["runtimeInfo", "rebuildVectorIndex", "testEmbedding", "wakeTelemetry"]);
    assert_eq!(UI_METHODS.iter().filter(|spec| spec.requires_scope).count(), 26);
    let arity = |name: &str| {
        UI_METHODS
            .iter()
            .find(|spec| spec.name == name)
            .map(|spec| (spec.arity, spec.optional_tail))
            .unwrap()
    };
    assert_eq!(arity("memories"), (4, 4));
    assert_eq!(arity("testEmbedding"), (1, 1));
    assert_eq!(arity("backfillAliases"), (2, 1));
    assert_eq!(arity("confirmForgetting"), (2, 1));
    assert_eq!(arity("update"), (2, 0));
    assert_eq!(arity("aliases"), (2, 0));
    assert_eq!(arity("retireAlias"), (3, 0));
}

#[test]
fn envelope_layers_support_both_failure_shapes() {
    let refusal = PanelRefusal::new("MEMORY_SCOPE_UNBOUND");
    assert_eq!(
        refusal.to_json(),
        json!({"ok": false, "code": "MEMORY_SCOPE_UNBOUND"})
    );
    assert_eq!(
        RemoteResult::failure("MEMORY_SCOPE_UNBOUND").to_json(),
        json!({"ok": false, "error": {"code": "MEMORY_SCOPE_UNBOUND"}})
    );
    assert_eq!(
        RemoteResult::ok(json!({"ok": true})).to_json(),
        json!({"ok": true, "value": {"ok": true}})
    );
}


#[test]
fn protocol_and_api_version_negotiation_match_mismatch_missing() {
    assert_eq!(negotiate_protocol_version(Some("1.0")).unwrap(), "1.0");
    assert_eq!(negotiate_protocol_version(Some(UI_PROTOCOL_VERSION)).unwrap(), "1.0");
    assert_eq!(negotiate_protocol_version(None).unwrap(), "1.0");
    let mismatch = negotiate_protocol_version(Some("2.0")).unwrap_err();
    assert_eq!(mismatch.code_str(), "MEMORY_INPUT_INVALID");
    assert!(mismatch.detail().contains("protocolVersion"));
    assert_eq!(
        negotiate_protocol_version(Some("")).unwrap_err().code_str(),
        "MEMORY_INPUT_INVALID"
    );
    assert_eq!(negotiate_api_version(Some("1.0")).unwrap(), "1.0");
    assert_eq!(negotiate_api_version(Some(UI_RPC_API_VERSION)).unwrap(), "1.0");
    assert_eq!(negotiate_api_version(None).unwrap(), "1.0");
    assert_eq!(
        negotiate_api_version(Some("2.0")).unwrap_err().code_str(),
        "MEMORY_INPUT_INVALID"
    );

    let initialized = initialize_ui_rpc(Some("1.0")).unwrap().to_json();
    assert_eq!(initialized["protocol"], json!("dsh-dao-ui"));
    assert_eq!(initialized["protocolVersion"], json!("1.0"));
    assert_eq!(initialized["apiVersion"], json!("1.0"));
    assert_eq!(initialized["supportedProtocolVersions"], json!(["1.0"]));
    assert_eq!(initialized["methods"].as_array().unwrap().len(), 30);
    assert_eq!(
        initialize_ui_rpc(None).unwrap_err().detail(),
        "initialize requires protocolVersion"
    );
    assert_eq!(
        initialize_ui_rpc(Some("2.0")).unwrap_err().code_str(),
        "MEMORY_INPUT_INVALID"
    );

    let request = UiRpcRequest::from_json(&json!({
        "method": "list",
        "params": [],
        "protocolVersion": "1.0",
        "apiVersion": "1.0"
    }))
    .unwrap();
    assert_eq!(request.negotiate().unwrap(), "1.0");
    assert_eq!(
        request.to_json(),
        json!({
            "method": "list",
            "params": [],
            "protocolVersion": "1.0",
            "apiVersion": "1.0"
        })
    );
    let missing = UiRpcRequest::from_json(&json!({"method": "list", "params": []})).unwrap();
    assert_eq!(missing.negotiate().unwrap(), "1.0");
    assert!(UiRpcRequest::from_json(&json!({"method": "", "params": []})).is_err());
    assert!(UiRpcRequest::from_json(&json!({"method": "list", "params": {}})).is_err());
    assert!(UiRpcRequest::from_json(&json!({"method": "list", "unknown": true})).is_err());
}
