// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod mcp_support;

use dao_config::load_config_value;
use dao_memory::mcp::{
    DEFAULT_MCP_HOT_LIMIT, DEFAULT_MCP_MAX_EXPANDED_BYTES, MCP_BUNDLE_COLD_OPEN_AT,
    MCP_BUNDLE_COLD_RELATION_EXPANSION, MCP_BUNDLE_ROWS, McpBundlePaths, McpConfig, McpScope,
    McpServerOptions, MemoryMcpServer,
};
use dao_memory::{MemoryErrorCode, ToolDependencies};
use serde_json::json;
use std::path::Path;

use mcp_support::*;

#[test]
fn bundle_composition_matches_the_reference_profile() {
    let ids: Vec<&str> = MCP_BUNDLE_ROWS.iter().map(|(id, _)| *id).collect();
    assert_eq!(
        ids,
        vec![
            "storage",
            "storage-json",
            "storage-domain",
            "dao-memory-store",
            "dao-memory-cold",
            "dao-memory-mcp",
        ]
    );
    let packages: Vec<&str> = MCP_BUNDLE_ROWS.iter().map(|(_, name)| *name).collect();
    assert_eq!(
        packages,
        vec![
            "@deepseek-ai/dsh-storage",
            "@deepseek-ai/dsh-storage-json",
            "@deepseek-ai/dsh-storage-domain",
            "@deepseek-ai/dsh-dao-memory-store",
            "@deepseek-ai/dsh-dao-memory-cold",
            "@deepseek-ai/dsh-dao-memory-mcp",
        ]
    );
    for (_, name) in MCP_BUNDLE_ROWS {
        let lower = name.to_lowercase();
        for forbidden in ["llm", "telemetry", "skill", "tools", "agent", "prompt"] {
            assert!(
                !lower.contains(forbidden),
                "bundle row {name} must not carry {forbidden}"
            );
        }
    }
    assert_eq!(MCP_BUNDLE_COLD_OPEN_AT, "first-search");
    assert_eq!(MCP_BUNDLE_COLD_RELATION_EXPANSION, "off");
}

#[test]
fn scope_defaults_and_env_overrides_match_the_bundle() {
    let defaults = McpScope::from_env_with(|_| None);
    assert_eq!(
        defaults,
        McpScope {
            tenant_id: "local".to_owned(),
            workspace_id: "workspace".to_owned(),
            owner_id: "host".to_owned(),
        }
    );
    let pinned = McpScope::from_env_with(|key| match key {
        "DSH_MEMORY_TENANT" => Some("acme".to_owned()),
        "DSH_MEMORY_WORKSPACE" => Some("w1".to_owned()),
        "DSH_MEMORY_OWNER" => Some("alice".to_owned()),
        _ => None,
    });
    assert_eq!(
        pinned,
        McpScope {
            tenant_id: "acme".to_owned(),
            workspace_id: "w1".to_owned(),
            owner_id: "alice".to_owned(),
        }
    );
    let paths = McpBundlePaths::from_dsh_home("/home/me/.dsh");
    assert_eq!(
        paths.cold_index_path,
        Path::new("/home/me/.dsh")
            .join("storages")
            .join("dao-memory-cold.sqlite")
            .to_string_lossy()
            .into_owned()
    );
    assert_eq!(
        paths.vector_index_path,
        Path::new("/home/me/.dsh")
            .join("storages")
            .join("dao-memory-vectors.json")
            .to_string_lossy()
            .into_owned()
    );
}

#[test]
fn config_from_env_uses_bundle_defaults_and_paths() {
    let config = McpConfig::from_env_with(|key| match key {
        "DSH_HOME" => Some("/home/me/.dsh".to_owned()),
        _ => None,
    });
    assert_eq!(config.scope, McpScope::default());
    assert_eq!(config.hot_limit, DEFAULT_MCP_HOT_LIMIT);
    assert_eq!(config.max_expanded_bytes, DEFAULT_MCP_MAX_EXPANDED_BYTES);
    assert_eq!(
        config.vector_index_path,
        Path::new("/home/me/.dsh")
            .join("storages")
            .join("dao-memory-vectors.json")
            .to_string_lossy()
            .into_owned()
    );
    assert_eq!(config.query_instruction, "");
    assert!(config.p2_enabled);
    assert!(config.p2_expansion_tools);

    let home_only = McpConfig::from_env_with(|key| match key {
        "HOME" => Some("/home/me".to_owned()),
        _ => None,
    });
    assert_eq!(
        home_only.vector_index_path,
        Path::new("/home/me")
            .join(".dsh")
            .join("storages")
            .join("dao-memory-vectors.json")
            .to_string_lossy()
            .into_owned()
    );
}

#[test]
fn config_from_resolved_document_uses_schema_defaults_and_explicit_values() {
    let document = json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory-store": {},
            "dao-memory-cold": {
                "path": "/home/me/.dsh/storages/dao-memory-cold.sqlite",
                "openAt": "first-search",
                "relationExpansion": "off"
            },
            "dao-memory-mcp": {
                "scope": {
                    "tenantId": "local",
                    "workspaceId": "workspace",
                    "ownerId": "host"
                },
                "vectorIndexPath": "/home/me/.dsh/storages/dao-memory-vectors.json"
            }
        }
    });
    let loaded = load_config_value(document).expect("load bundle config");
    let config = McpConfig::from_document(&loaded.document).expect("mcp config");
    assert_eq!(
        config,
        McpConfig {
            scope: McpScope::default(),
            hot_limit: 128,
            max_expanded_bytes: 8192,
            vector_index_path: "/home/me/.dsh/storages/dao-memory-vectors.json".to_owned(),
            query_instruction: String::new(),
            p2_enabled: true,
            p2_expansion_tools: true,
        }
    );

    let custom = load_config_value(json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory-mcp": {
                "scope": {
                    "tenantId": "t",
                    "workspaceId": "w",
                    "ownerId": "o"
                },
                "hotLimit": 7,
                "maxExpandedBytes": 123,
                "vectorIndexPath": "/tmp/vectors.json",
                "queryInstruction": "prefix",
                "p2Enabled": false,
                "p2ExpansionTools": false
            }
        }
    }))
    .expect("load custom config");
    let config = McpConfig::from_document(&custom.document).expect("custom mcp config");
    assert_eq!(config.hot_limit, 7);
    assert_eq!(config.max_expanded_bytes, 123);
    assert_eq!(config.vector_index_path, "/tmp/vectors.json");
    assert_eq!(config.query_instruction, "prefix");
    assert_eq!(config.scope.tenant_id, "t");
    assert!(!config.p2_enabled);
    assert!(!config.p2_expansion_tools);

    let empty =
        load_config_value(json!({"configVersion": 1, "plugins": {}})).expect("load empty config");
    let error = McpConfig::from_document(&empty.document).expect_err("missing plugin block");
    assert!(error.contains("dao-memory-mcp"));
}

#[test]
fn config_maps_onto_shared_registry_bounds_and_scope() {
    let config = McpConfig {
        scope: McpScope {
            tenant_id: "t".to_owned(),
            workspace_id: "w".to_owned(),
            owner_id: "o".to_owned(),
        },
        hot_limit: 7,
        max_expanded_bytes: 123,
        vector_index_path: String::new(),
        query_instruction: "query prefix".to_owned(),
        p2_enabled: true,
        p2_expansion_tools: true,
    };
    let (store, state) = TestStore::new();
    let registry = config
        .build_registry(Box::new(store), ToolDependencies::default())
        .expect("registry");
    let handler_config = registry.handlers().expect("handlers").config();
    assert_eq!(handler_config.hot_limit, 7);
    assert_eq!(handler_config.max_expanded_bytes, 123);
    assert_eq!(handler_config.max_evidence_hits, 0);
    assert_eq!(handler_config.scope.tenant_id, "t");
    assert_eq!(
        handler_config.query_instruction.as_deref(),
        Some("query prefix")
    );

    let mut server = MemoryMcpServer::with_options(
        registry,
        McpServerOptions {
            version: TEST_VERSION.to_owned(),
            ..McpServerOptions::default()
        },
    );
    initialized(&mut server);
    let result = server.call_tool("dao_memory_search", &json!({"query": "desk"}));
    assert_eq!(result_text(&result), "no matching memory");
    assert_eq!(state.borrow().query_hot_calls[0].1, None);
    assert_eq!(state.borrow().query_hot_calls[0].2, 7);
}

#[test]
fn invalid_bounds_and_empty_scope_are_rejected() {
    let mut config = mcp_config();
    config.hot_limit = 0;
    assert!(config.validate().is_err());
    let (store, _state) = TestStore::new();
    let error = config
        .build_registry(Box::new(store), ToolDependencies::default())
        .expect_err("invalid bounds");
    assert_eq!(error.code(), MemoryErrorCode::InputInvalid);

    let mut config = mcp_config();
    config.scope.owner_id = "  ".to_owned();
    assert!(config.validate().is_err());
    config.scope.owner_id = "o".to_owned();
    config.max_expanded_bytes = 0;
    assert!(config.validate().is_err());
}
