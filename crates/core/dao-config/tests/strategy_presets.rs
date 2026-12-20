// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_config::{
    ConfigErrorCode, load_config_str,
    strategy::{BALANCED_PRESET, CONSERVATIVE_PRESET, PERFORMANCE_PRESET, STRATEGY_NAMES, preset_rows},
};
use serde_json::{Value, json};

fn load_memory(extra: Value) -> Result<dao_config::LoadedConfig, dao_config::ConfigError> {
    load_config_str(&json!({"configVersion": 1, "plugins": {"dao-memory": extra}}).to_string())
}

fn scope() -> Value {
    json!({"tenantId": "t", "workspaceId": "w", "ownerId": "o"})
}

#[test]
fn strategy_tables_have_37_fields_each() {
    assert_eq!(STRATEGY_NAMES, &["performance", "balanced", "conservative", "custom"]);
    assert_eq!(PERFORMANCE_PRESET.len(), 37);
    assert_eq!(BALANCED_PRESET.len(), 37);
    assert_eq!(CONSERVATIVE_PRESET.len(), 37);
    assert!(preset_rows("custom").is_none());
    assert!(preset_rows("unknown").is_none());
}

#[test]
fn balanced_preset_matches_schema_defaults() {
    let loaded = load_memory(json!({"strategy": "custom"})).unwrap();
    let plugin = loaded.plugin("dao-memory").unwrap();
    for (field, value) in BALANCED_PRESET {
        let preset_json = value.to_json();
        assert_eq!(
            plugin.get(field),
            Some(&preset_json),
            "balanced preset field {field} should equal schema default"
        );
    }
}

#[test]
fn performance_preset_fills_unset_fields_and_explicit_wins() {
    let loaded = load_memory(json!({
        "strategy": "performance",
        "topK": 7,
        "scope": scope()
    }))
    .unwrap();
    let plugin = loaded.plugin("dao-memory").unwrap();
    assert_eq!(plugin.get_i64("topK"), Some(7));
    assert_eq!(plugin.get_i64("hotLimit"), Some(256));
    assert_eq!(plugin.get_i64("maxRecallBytes"), Some(2048));
    assert_eq!(plugin.get_str("coldRecallTrigger"), Some("always"));
    assert_eq!(plugin.get_str("relationExpansion"), Some("one-hop"));
    assert_eq!(plugin.get_str("coldSessionScope"), Some("workspace"));
    assert_eq!(plugin.get_bool("toolsEnabled"), Some(true));
    assert_eq!(plugin.get_bool("wakeOnToolResults"), Some(true));
    assert_eq!(plugin.get_bool("extractFromSession"), Some(true));
    assert_eq!(plugin.get_i64("workerBatchSize"), Some(16));
}

#[test]
fn performance_preset_requires_scope_when_it_enables_tools() {
    let error = load_memory(json!({"strategy": "performance"})).unwrap_err();
    assert!(error.has_issue_at(ConfigErrorCode::ConfigFieldRequired, "plugins.dao-memory.scope"));
}

#[test]
fn conservative_and_custom_strategies() {
    let conservative = load_memory(json!({"strategy": "conservative"})).unwrap();
    let plugin = conservative.plugin("dao-memory").unwrap();
    assert_eq!(plugin.get_i64("topK"), Some(3));
    assert_eq!(plugin.get_bool("coldEnabled"), Some(false));
    assert_eq!(plugin.get_bool("toolsEnabled"), Some(false));
    assert_eq!(plugin.get_str("coldConsolidationPolicy"), Some("off"));
    assert_eq!(plugin.get_bool("extractFromSession"), Some(false));
    assert_eq!(plugin.get_str("coldConsolidationDedupe"), Some("exact"));

    let custom = load_memory(json!({"strategy": "custom", "topK": 4})).unwrap();
    let plugin = custom.plugin("dao-memory").unwrap();
    assert_eq!(plugin.get_i64("topK"), Some(4));
    assert_eq!(plugin.get_i64("hotLimit"), Some(128), "custom keeps schema defaults");
    assert_eq!(plugin.get_bool("toolsEnabled"), Some(false));
}

#[test]
fn invalid_strategy_and_invalid_explicit_field_are_rejected() {
    let invalid_strategy = load_memory(json!({"strategy": "fastest"})).unwrap_err();
    assert!(invalid_strategy.has_issue_at(
        ConfigErrorCode::ConfigFieldEnum,
        "plugins.dao-memory.strategy"
    ));

    let invalid_explicit = load_memory(json!({"strategy": "performance", "topK": 0})).unwrap_err();
    assert!(invalid_explicit.has_issue_at(
        ConfigErrorCode::ConfigFieldRange,
        "plugins.dao-memory.topK"
    ));
}
