// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_config::plugins::{
    CLIENT_UI_DAO_MEMORY_FIELDS, DAO_MEMORY_COLD_FIELDS, DAO_MEMORY_FIELDS, DAO_MEMORY_MCP_FIELDS,
    DAO_MEMORY_NESTED, DAO_MEMORY_STORE_FIELDS, DAO_SUBSTRATE_FIELDS, DAO_TIER_B_PREVIEW_FIELDS,
    EMBEDDING_FIELDS,
};
use dao_config::{ConfigErrorCode, MemoryScope, load_config_str, parse_strict_json};
use serde_json::{Value, json};

fn fixture(relative: &str) -> String {
    format!("{}/tests/fixtures/{relative}", env!("CARGO_MANIFEST_DIR"))
}

fn load_doc(value: Value) -> dao_config::LoadedConfig {
    load_config_str(&value.to_string()).expect("configuration should load")
}

fn load_err(value: Value) -> dao_config::ConfigError {
    load_config_str(&value.to_string()).expect_err("configuration should be rejected")
}

#[test]
fn schema_field_counts_match_contract_baseline() {
    assert_eq!(DAO_MEMORY_FIELDS.len(), 101);
    assert_eq!(DAO_MEMORY_NESTED.len(), 2);
    assert_eq!(EMBEDDING_FIELDS.len(), 17, "16 baseline fields + truncate");
    assert_eq!(DAO_MEMORY_STORE_FIELDS.len(), 9);
    assert_eq!(DAO_MEMORY_COLD_FIELDS.len(), 6);
    assert_eq!(DAO_SUBSTRATE_FIELDS.len(), 7);
    assert_eq!(CLIENT_UI_DAO_MEMORY_FIELDS.len(), 4);
    assert_eq!(
        DAO_MEMORY_MCP_FIELDS.len(),
        6,
        "4 scalar + p2Enabled/p2ExpansionTools; scope + embedding nested"
    );
    assert!(DAO_TIER_B_PREVIEW_FIELDS.is_empty());
}

#[test]
fn dao_memory_defaults_match_contract_fixture() {
    let expected: Value = parse_strict_json(
        &std::fs::read_to_string(fixture("expected-dao-memory-defaults.json")).unwrap(),
    )
    .unwrap();
    let loaded = load_doc(json!({"configVersion": 1, "plugins": {"dao-memory": {}}}));
    let plugin = loaded.plugin("dao-memory").expect("dao-memory present");
    let actual = serde_json::to_value(plugin.as_map()).unwrap();
    assert_eq!(actual, expected);
    assert_eq!(plugin.get_i64("topK"), Some(5));
    assert_eq!(plugin.get_i64("halfLifeMs"), Some(2_592_000_000));
    assert_eq!(plugin.get_f64("coldRecallMinScore"), Some(0.35));
    assert_eq!(plugin.get_bool("toolsEnabled"), Some(false));
    assert_eq!(plugin.get_str("strategy"), Some("balanced"));
    assert!(
        plugin.get("modelProvider").is_none(),
        "no default for modelProvider"
    );
    assert!(
        plugin.get("scope").is_none(),
        "scope stays undefined when absent"
    );
    assert!(
        plugin.get("embedding").is_none(),
        "raw embedding stays absent"
    );
}

#[test]
fn other_plugins_defaults_match_contract() {
    let loaded = load_doc(json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory-store": {},
            "dao-memory-cold": {"path": "/tmp/cold.sqlite"},
            "dao-substrate": {},
            "client-ui-dao-memory": {},
            "dao-memory-mcp": {"scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"}},
            "dao-tier-b-preview": {}
        }
    }));

    let store = loaded.plugin("dao-memory-store").unwrap();
    assert_eq!(store.as_map().len(), 9);
    assert_eq!(store.get_i64("maxAttempts"), Some(3));
    assert_eq!(store.get_i64("baseBackoffMs"), Some(1000));
    assert_eq!(store.get_i64("maxRoots"), Some(10_000));
    assert_eq!(store.get_i64("maxRevisions"), Some(50_000));
    assert_eq!(store.get_i64("maxAliasesPerFacet"), Some(16));

    let cold = loaded.plugin("dao-memory-cold").unwrap();
    assert_eq!(cold.as_map().len(), 6);
    assert_eq!(cold.get_str("path"), Some("/tmp/cold.sqlite"));
    assert_eq!(cold.get_str("openAt"), Some("first-search"));
    assert_eq!(cold.get_i64("maxDocs"), Some(100_000));
    assert_eq!(cold.get_str("relationExpansion"), Some("off"));

    let substrate = loaded.plugin("dao-substrate").unwrap();
    assert_eq!(substrate.as_map().len(), 7);
    assert_eq!(substrate.get_str("mode"), Some("host"));
    assert_eq!(substrate.get_i64("maxFrameBytes"), Some(1024));
    assert_eq!(substrate.get_i64("stateMaxOpenLoops"), Some(16));

    let ui = loaded.plugin("client-ui-dao-memory").unwrap();
    assert_eq!(ui.as_map().len(), 4);
    assert_eq!(ui.get_i64("maxCandidates"), Some(20));
    assert_eq!(ui.get_i64("maxMemories"), Some(500));
    assert_eq!(ui.get_i64("maxBackfillFacets"), Some(20));
    assert_eq!(ui.get_i64("reviewAlertThreshold"), Some(5));

    let mcp = loaded.plugin("dao-memory-mcp").unwrap();
    assert_eq!(
        mcp.as_map().len(),
        7,
        "scope + 6 defaults; embedding stays absent"
    );
    assert_eq!(mcp.get_i64("hotLimit"), Some(128));
    assert_eq!(mcp.get_i64("maxExpandedBytes"), Some(8192));
    assert_eq!(mcp.get_str("vectorIndexPath"), Some(""));
    assert_eq!(mcp.get_str("queryInstruction"), Some(""));
    assert_eq!(mcp.get_bool("p2Enabled"), Some(true));
    assert_eq!(mcp.get_bool("p2ExpansionTools"), Some(true));
    assert_eq!(
        mcp.scope(),
        Some(MemoryScope {
            tenant_id: "t".to_string(),
            workspace_id: "w".to_string(),
            owner_id: "o".to_string(),
        })
    );

    assert!(
        loaded
            .plugin("dao-tier-b-preview")
            .unwrap()
            .as_map()
            .is_empty()
    );
}

#[test]
fn invalid_dao_memory_fields_are_rejected_with_field_paths() {
    let cases = [
        (
            json!({"topK": 0}),
            ConfigErrorCode::ConfigFieldRange,
            "plugins.dao-memory.topK",
        ),
        (
            json!({"topK": 1.5}),
            ConfigErrorCode::ConfigFieldStep,
            "plugins.dao-memory.topK",
        ),
        (
            json!({"topK": "5"}),
            ConfigErrorCode::ConfigFieldType,
            "plugins.dao-memory.topK",
        ),
        (
            json!({"maxRecallBytes": -1}),
            ConfigErrorCode::ConfigFieldRange,
            "plugins.dao-memory.maxRecallBytes",
        ),
        (
            json!({"wakeSemanticMinSimilarity": 1.2}),
            ConfigErrorCode::ConfigFieldRange,
            "plugins.dao-memory.wakeSemanticMinSimilarity",
        ),
        (
            json!({"workingMemoryMaxInjectBytes": 63}),
            ConfigErrorCode::ConfigFieldRange,
            "plugins.dao-memory.workingMemoryMaxInjectBytes",
        ),
        (
            json!({"coldRecallTrigger": "sometimes"}),
            ConfigErrorCode::ConfigFieldEnum,
            "plugins.dao-memory.coldRecallTrigger",
        ),
        (
            json!({"capabilityDefaultActions": ["read", "bogus"]}),
            ConfigErrorCode::ConfigFieldEnum,
            "plugins.dao-memory.capabilityDefaultActions[1]",
        ),
        (
            json!({"capabilityDefaultActions": "read"}),
            ConfigErrorCode::ConfigFieldType,
            "plugins.dao-memory.capabilityDefaultActions",
        ),
        (
            json!({"pointerEnabled": "yes"}),
            ConfigErrorCode::ConfigFieldType,
            "plugins.dao-memory.pointerEnabled",
        ),
        (
            json!({"unknownField": 1}),
            ConfigErrorCode::ConfigFieldUnknown,
            "plugins.dao-memory.unknownField",
        ),
        (
            json!({"embedding": {"unknown": true}}),
            ConfigErrorCode::ConfigFieldUnknown,
            "plugins.dao-memory.embedding.unknown",
        ),
        (
            json!({"embedding": {"dimensions": 0}}),
            ConfigErrorCode::ConfigFieldRange,
            "plugins.dao-memory.embedding.dimensions",
        ),
        (
            json!({"embedding": {"timeoutMs": 1.5}}),
            ConfigErrorCode::ConfigFieldStep,
            "plugins.dao-memory.embedding.timeoutMs",
        ),
        (
            json!({"embedding": {"truncate": "middle"}}),
            ConfigErrorCode::ConfigFieldEnum,
            "plugins.dao-memory.embedding.truncate",
        ),
        (
            json!({"scope": {"tenantId": "t", "workspaceId": "w"}}),
            ConfigErrorCode::ConfigFieldRequired,
            "plugins.dao-memory.scope.ownerId",
        ),
        (
            json!({"scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o", "extra": 1}}),
            ConfigErrorCode::ConfigFieldUnknown,
            "plugins.dao-memory.scope.extra",
        ),
        (
            json!({"modelProvider": 1}),
            ConfigErrorCode::ConfigFieldType,
            "plugins.dao-memory.modelProvider",
        ),
    ];

    for (raw, code, path) in cases {
        let error = load_err(json!({"configVersion": 1, "plugins": {"dao-memory": raw}}));
        assert!(
            error.has_issue_at(code, path),
            "expected {code} at {path}, got {error}"
        );
    }
}

#[test]
fn embedding_truncate_is_explicitly_supported_in_both_plugins() {
    let loaded = load_doc(json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {"embedding": {"truncate": "left"}},
            "dao-memory-mcp": {
                "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"},
                "embedding": {"truncate": "right"}
            }
        }
    }));
    assert_eq!(
        loaded
            .plugin("dao-memory")
            .unwrap()
            .get("embedding")
            .and_then(|value| value.get("truncate"))
            .and_then(Value::as_str),
        Some("left")
    );
    assert_eq!(
        loaded
            .plugin("dao-memory-mcp")
            .unwrap()
            .get("embedding")
            .and_then(|value| value.get("truncate"))
            .and_then(Value::as_str),
        Some("right")
    );

    let error = load_err(json!({
        "configVersion": 1,
        "plugins": {"dao-memory-mcp": {
            "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"},
            "embedding": {"truncate": "both"}
        }}
    }));
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigFieldEnum,
        "plugins.dao-memory-mcp.embedding.truncate"
    ));
}

#[test]
fn tools_enabled_requires_scope_but_plain_default_does_not() {
    let error = load_err(json!({
        "configVersion": 1,
        "plugins": {"dao-memory": {"toolsEnabled": true}}
    }));
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigFieldRequired,
        "plugins.dao-memory.scope"
    ));

    let loaded = load_doc(json!({
        "configVersion": 1,
        "plugins": {"dao-memory": {
            "toolsEnabled": true,
            "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"}
        }}
    }));
    assert_eq!(
        loaded
            .plugin("dao-memory")
            .unwrap()
            .get_bool("toolsEnabled"),
        Some(true)
    );
}

#[test]
fn other_plugin_illegal_fields_are_rejected_with_paths() {
    let cases = [
        (
            json!({"plugins": {"dao-memory-store": {"maxAttempts": 0}}}),
            ConfigErrorCode::ConfigFieldRange,
            "plugins.dao-memory-store.maxAttempts",
        ),
        (
            json!({"plugins": {"dao-memory-store": {"extra": 1}}}),
            ConfigErrorCode::ConfigFieldUnknown,
            "plugins.dao-memory-store.extra",
        ),
        (
            json!({"plugins": {"dao-memory-cold": {}}}),
            ConfigErrorCode::ConfigFieldRequired,
            "plugins.dao-memory-cold.path",
        ),
        (
            json!({"plugins": {"dao-memory-cold": {"path": "/tmp/x", "openAt": "later"}}}),
            ConfigErrorCode::ConfigFieldEnum,
            "plugins.dao-memory-cold.openAt",
        ),
        (
            json!({"plugins": {"dao-substrate": {"mode": "child"}}}),
            ConfigErrorCode::ConfigFieldEnum,
            "plugins.dao-substrate.mode",
        ),
        (
            json!({"plugins": {"client-ui-dao-memory": {"maxCandidates": 0}}}),
            ConfigErrorCode::ConfigFieldRange,
            "plugins.client-ui-dao-memory.maxCandidates",
        ),
        (
            json!({"plugins": {"dao-memory-mcp": {}}}),
            ConfigErrorCode::ConfigFieldRequired,
            "plugins.dao-memory-mcp.scope",
        ),
        (
            json!({"plugins": {"dao-tier-b-preview": {"anything": true}}}),
            ConfigErrorCode::ConfigFieldUnknown,
            "plugins.dao-tier-b-preview.anything",
        ),
        (
            json!({"plugins": {"no-such-plugin": {}}}),
            ConfigErrorCode::ConfigPluginUnknown,
            "plugins.no-such-plugin",
        ),
    ];

    for (plugins, code, path) in cases {
        let document = json!({
            "configVersion": 1,
            "plugins": plugins["plugins"].clone()
        });
        let error = load_err(document);
        assert!(
            error.has_issue_at(code, path),
            "expected {code} at {path}, got {error}"
        );
    }
}

#[test]
fn multiple_field_errors_are_collected() {
    let error = load_err(json!({
        "configVersion": 1,
        "plugins": {"dao-memory": {"topK": 0, "coldRecallTrigger": "bad", "unknown": 1}}
    }));
    assert!(
        error.issues.len() >= 3,
        "expected aggregated issues, got {error}"
    );
    assert!(error.paths().contains(&"plugins.dao-memory.topK"));
    assert!(
        error
            .paths()
            .contains(&"plugins.dao-memory.coldRecallTrigger")
    );
    assert!(error.paths().contains(&"plugins.dao-memory.unknown"));
}

#[test]
fn optional_model_route_fields_and_embedding_field_names() {
    let loaded = load_doc(json!({
        "configVersion": 1,
        "plugins": {"dao-memory": {
            "modelProvider": "p-base",
            "modelModel": "m-base",
            "extractionProvider": "p-extract",
            "extractionModel": "m-extract",
            "consolidationProvider": "p-consolidate",
            "consolidationModel": "m-consolidate"
        }}
    }));
    let memory = loaded.plugin("dao-memory").unwrap();
    assert_eq!(memory.get_str("modelProvider"), Some("p-base"));
    assert_eq!(memory.get_str("modelModel"), Some("m-base"));
    assert_eq!(memory.get_str("extractionProvider"), Some("p-extract"));
    assert_eq!(memory.get_str("extractionModel"), Some("m-extract"));
    assert_eq!(
        memory.get_str("consolidationProvider"),
        Some("p-consolidate")
    );
    assert_eq!(memory.get_str("consolidationModel"), Some("m-consolidate"));

    let mut names: Vec<&str> = EMBEDDING_FIELDS.iter().map(|field| field.name).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        vec![
            "apiKey",
            "apiKeyEnv",
            "azureApiVersion",
            "azureDeployment",
            "baseUrl",
            "batchSize",
            "cacheMaxEntries",
            "cacheTtlMs",
            "dimensions",
            "enabled",
            "maxRetries",
            "model",
            "normalize",
            "provider",
            "retryBaseDelayMs",
            "timeoutMs",
            "truncate",
        ]
    );
}

#[test]
fn fixture_v1_loads_with_alias_and_values() {
    let loaded = load_config_str(&std::fs::read_to_string(fixture("config-v1.json")).unwrap())
        .expect("v1 fixture should load");
    assert!(loaded.document.plugin("client-ui-dao-memory").is_some());
    assert!(loaded.document.plugin("dao-memory-ui").is_none());
    assert_eq!(
        loaded
            .plugin("client-ui-dao-memory")
            .unwrap()
            .get_i64("maxCandidates"),
        Some(30)
    );

    let memory = loaded.plugin("dao-memory").unwrap();
    assert_eq!(
        memory.get_i64("topK"),
        Some(9),
        "explicit field wins over preset"
    );
    assert_eq!(
        memory.get_i64("hotLimit"),
        Some(256),
        "performance preset applied"
    );
    assert_eq!(memory.get_bool("toolsEnabled"), Some(true));
    assert_eq!(
        memory.scope(),
        Some(MemoryScope {
            tenant_id: "tenant-a".to_string(),
            workspace_id: "ws-a".to_string(),
            owner_id: "owner-a".to_string(),
        })
    );
}
