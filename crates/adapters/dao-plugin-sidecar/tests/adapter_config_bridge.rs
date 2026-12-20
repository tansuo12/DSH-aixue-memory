// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod adapter_support;

use dao_config::document::load_config_file;
use dao_config::error::ConfigErrorCode;
use dao_plugin_sidecar::adapter::{AdapterOptions, BridgedConfig, PanelLimits};
use serde_json::json;

use adapter_support::*;

#[test]
fn bridge_applies_contract_defaults_and_emits_loadable_strict_json() {
    let dir = temp_dir("bridge-defaults");
    let input = base_config_value();
    let bridged = BridgedConfig::from_str(&serde_json::to_string(&input).unwrap()).unwrap();
    assert_eq!(bridged.panel_limits, PanelLimits::default());
    assert_eq!(bridged.panel_limits.max_candidates, 20);
    assert_eq!(bridged.panel_limits.max_memories, 500);
    assert_eq!(bridged.panel_limits.max_backfill_facets, 20);
    assert_eq!(bridged.panel_limits.review_alert_threshold, 5);
    assert!(!bridged.migration().migrated);

    let normalized = bridged.strict_json();
    let ui = &normalized["plugins"]["client-ui-dao-memory"];
    assert_eq!(ui["maxCandidates"], 20);
    assert_eq!(ui["maxMemories"], 500);
    assert_eq!(ui["maxBackfillFacets"], 20);
    assert_eq!(ui["reviewAlertThreshold"], 5);

    let out = dir.join("normalized.json");
    bridged.write_strict_json(&out).unwrap();
    let reloaded = load_config_file(&out).unwrap();
    let plugin = reloaded.document.plugin("client-ui-dao-memory").unwrap();
    assert_eq!(plugin.get_i64("maxCandidates"), Some(20));
    assert_eq!(plugin.get_i64("maxMemories"), Some(500));
    assert_eq!(plugin.get_i64("maxBackfillFacets"), Some(20));
    assert_eq!(plugin.get_i64("reviewAlertThreshold"), Some(5));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn write_strict_json_tightens_existing_wider_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir("bridge-perms");
    let bridged = BridgedConfig::from_value(base_config_value()).unwrap();
    let out = dir.join("normalized.json");
    std::fs::write(&out, b"{}").unwrap();
    std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o666)).unwrap();
    assert_eq!(
        std::fs::metadata(&out).unwrap().permissions().mode() & 0o777,
        0o666
    );

    bridged.write_strict_json(&out).unwrap();
    assert_eq!(
        std::fs::metadata(&out).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let reloaded = load_config_file(&out).unwrap();
    assert_eq!(
        reloaded
            .document
            .plugin("client-ui-dao-memory")
            .unwrap()
            .get_i64("maxCandidates"),
        Some(20)
    );

    let fresh = dir.join("fresh.json");
    bridged.write_strict_json(&fresh).unwrap();
    assert_eq!(
        std::fs::metadata(&fresh).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bridge_reads_explicit_limits_through_plugin_alias() {
    let input = json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "toolsEnabled": true,
                "scope": { "tenantId": "t", "workspaceId": "w", "ownerId": "o" }
            },
            "dao-memory-ui": {
                "maxCandidates": 7,
                "maxMemories": 42,
                "maxBackfillFacets": 3,
                "reviewAlertThreshold": 9
            }
        }
    });
    let bridged = BridgedConfig::from_value(input).unwrap();
    assert_eq!(
        bridged.panel_limits,
        PanelLimits {
            max_candidates: 7,
            max_memories: 42,
            max_backfill_facets: 3,
            review_alert_threshold: 9,
        }
    );
    let normalized = bridged.strict_json();
    assert!(normalized["plugins"].get("dao-memory-ui").is_none());
    assert_eq!(normalized["plugins"]["client-ui-dao-memory"]["maxCandidates"], 7);
}

#[test]
fn bridge_rejects_non_positive_limits_with_field_path() {
    for (key, value) in [
        ("maxCandidates", json!(0)),
        ("maxMemories", json!(-1)),
        ("maxBackfillFacets", json!(0)),
        ("reviewAlertThreshold", json!(-5)),
    ] {
        let input = json!({
            "configVersion": 1,
            "plugins": {
                "dao-memory": {
                    "toolsEnabled": true,
                    "scope": { "tenantId": "t", "workspaceId": "w", "ownerId": "o" }
                },
                "client-ui-dao-memory": { key: value }
            }
        });
        let error = BridgedConfig::from_value(input).unwrap_err();
        assert!(
            error.issues.iter().any(|issue| {
                issue.code == ConfigErrorCode::ConfigFieldRange
                    && issue.path == format!("plugins.client-ui-dao-memory.{key}")
            }),
            "expected range error at {key}, got {:?}",
            error.issues
        );
    }
}

#[test]
fn bridge_rejects_wrong_type_and_strict_json_violations() {
    let wrong_type = json!({
        "configVersion": 1,
        "plugins": {
            "client-ui-dao-memory": { "maxCandidates": "5" }
        }
    });
    let error = BridgedConfig::from_value(wrong_type).unwrap_err();
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigFieldType,
        "plugins.client-ui-dao-memory.maxCandidates"
    ));

    let with_comment = r#"{
        // comment is not strict JSON
        "configVersion": 1,
        "plugins": {}
    }"#;
    let error = BridgedConfig::from_str(with_comment).unwrap_err();
    assert!(error.has_code(ConfigErrorCode::ConfigParseError));

    let inline_secret = json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "embedding": { "enabled": true, "provider": "openai", "apiKey": "sk-secret-value" }
            }
        }
    });
    let error = BridgedConfig::from_value(inline_secret).unwrap_err();
    assert!(error.has_code(ConfigErrorCode::ConfigSecretReferenceInvalid));
    assert!(!error.to_string().contains("sk-secret-value"));
}

#[test]
fn bridge_migrates_v0_flat_configuration() {
    let v0 = json!({
        "toolsEnabled": true,
        "scope": { "tenantId": "t", "workspaceId": "w", "ownerId": "o" }
    });
    let bridged = BridgedConfig::from_value(v0).unwrap();
    assert!(bridged.migration().migrated);
    assert_eq!(bridged.migration().from_version, 0);
    assert_eq!(bridged.migration().to_version, 1);
    assert_eq!(bridged.document().version, 1);
    assert!(bridged.document().dao_memory().is_some());
}

#[test]
fn adapter_options_from_bridged_carry_limits_and_memory_switches() {
    let dir = temp_dir("bridge-options");
    let config_path = write_config(&dir, &base_config_value());
    let bridged = BridgedConfig::from_file(&config_path).unwrap();
    let options = AdapterOptions::from_bridged(
        sidecar_bin().into(),
        sidecar_config(&dir, Some(&config_path)),
        &bridged,
    )
    .unwrap();
    assert_eq!(options.panel_limits, PanelLimits::default());
    assert!(options.memory_enabled);
    assert!(options.auto_recall);
    assert!(options.pointer_enabled);
    assert!(!options.p2_enabled);
    assert_eq!(options.p2_background_interval_ms, 300_000);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn normalized_strict_json_is_accepted_by_real_sidecar() {
    let dir = temp_dir("bridge-sidecar");
    let input = json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "toolsEnabled": true,
                "scope": { "tenantId": "t", "workspaceId": "w", "ownerId": "o" },
                "p2Enabled": false
            },
            "client-ui-dao-memory": { "maxCandidates": 11 }
        }
    });
    let bridged = BridgedConfig::from_value(input).unwrap();
    let normalized_path = dir.join("bridged.json");
    bridged.write_strict_json(&normalized_path).unwrap();
    let options = AdapterOptions::from_bridged(
        sidecar_bin().into(),
        sidecar_config(&dir, Some(&normalized_path)),
        &bridged,
    )
    .unwrap();
    let mut adapter = new_started_adapter(options);
    assert_eq!(adapter.panel_limits().max_candidates, 11);

    let status = adapter.remote_call("status/get", Some(json!({})));
    let value = status.value().expect("status/get ok");
    assert_eq!(value["config"]["loaded"], true);
    assert_eq!(value["config"]["configVersion"], 1);
    assert_eq!(value["protocolVersion"], "1.0");

    let summary = adapter.remote_call("config/get", Some(json!({})));
    let summary = summary.value().expect("config/get ok");
    assert_eq!(summary["loaded"], true);
    assert_eq!(summary["memory"]["toolsEnabled"], true);

    adapter.stop().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
