// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::sync::Arc;

use dao_config::{
    ConfigErrorCode, Extension, ExtensionConfig, ExtensionEntry, ExtensionRegistry,
    CURRENT_EXTENSION_CONTRACT_VERSION, extension_point, extension_points, load_config_str,
};
use serde_json::{Value, json};

const BASELINE_POINTS: &[&str] = &[
    "wake_source",
    "strategy",
    "embedding",
    "scope",
    "p2_runtime",
    "working_memory",
    "forgetting",
    "memory_admin",
    "persona_tool_preset",
    "ui_settings_remote",
    "tool_capability_guard",
    "model_route",
];

struct TagExtension {
    entry: ExtensionEntry,
    tag: String,
    reject: bool,
}

impl TagExtension {
    fn new(point: &str, id: &str, priority: i64, tag: &str) -> Self {
        Self {
            entry: ExtensionEntry {
                id: id.to_string(),
                point: point.to_string(),
                contract_version: CURRENT_EXTENSION_CONTRACT_VERSION,
                priority,
                enabled: true,
                config: json!({"tag": tag}),
            },
            tag: tag.to_string(),
            reject: false,
        }
    }

    fn rejecting(point: &str, id: &str) -> Self {
        let mut value = Self::new(point, id, 0, "never");
        value.reject = true;
        value
    }
}

impl Extension for TagExtension {
    fn entry(&self) -> ExtensionEntry {
        self.entry.clone()
    }

    fn validate(&self, config: &Value) -> Result<(), dao_config::ConfigError> {
        if self.reject {
            return Err(dao_config::ConfigError::single(
                ConfigErrorCode::ExtensionConfigInvalid,
                format!("extensions.{}.{}.config", self.entry.point, self.entry.id),
                "synthetic validation failure",
            ));
        }
        dao_config::invariants::check_invariants(
            config,
            &format!("extensions.{}.{}.config", self.entry.point, self.entry.id),
        )
    }

    fn apply(&self, input: &Value) -> Result<Value, dao_config::ConfigError> {
        let mut list = input
            .as_array()
            .cloned()
            .unwrap_or_else(|| vec![input.clone()]);
        list.push(Value::String(self.tag.clone()));
        Ok(Value::Array(list))
    }
}

struct BadPointExtension;

impl Extension for BadPointExtension {
    fn entry(&self) -> ExtensionEntry {
        ExtensionEntry {
            id: "bad-point".to_string(),
            point: "not_a_point".to_string(),
            contract_version: 1,
            priority: 0,
            enabled: true,
            config: json!({}),
        }
    }
}

struct BadVersionExtension;

impl Extension for BadVersionExtension {
    fn entry(&self) -> ExtensionEntry {
        ExtensionEntry {
            id: "bad-version".to_string(),
            point: "wake_source".to_string(),
            contract_version: 2,
            priority: 0,
            enabled: true,
            config: json!({}),
        }
    }
}

#[test]
fn extension_point_catalog_covers_baseline_and_skill_surface() {
    let points = extension_points();
    assert_eq!(points.len(), 13);
    for id in BASELINE_POINTS {
        assert!(extension_point(id).is_some(), "missing baseline point {id}");
    }
    let skill = extension_point("skill_catalog").expect("skill_catalog point");
    assert_eq!(skill.contract_version, 1);
    assert!(skill.compatible_versions.contains(&1));
    assert!(skill.baseline_source.contains("T-I16"));
    for point in points {
        assert_eq!(point.contract_version, CURRENT_EXTENSION_CONTRACT_VERSION);
        assert!(!point.title.is_empty());
        assert!(!point.description.is_empty());
        assert!(!point.baseline_source.is_empty());
    }
    assert!(extension_point("unknown_point").is_none());
}

#[test]
fn extension_config_validates_strictly() {
    let valid = ExtensionConfig::from_value(
        &json!({
            "id": "wake-one",
            "point": "wake_source",
            "contractVersion": 1,
            "priority": 5,
            "enabled": true,
            "config": {"kind": "synthetic"}
        }),
        "extensions[0]",
    )
    .unwrap();
    assert_eq!(valid.point, "wake_source");
    assert_eq!(valid.priority, 5);

    let defaulted = ExtensionConfig::from_value(
        &json!({"id": "wake-default", "point": "wake_source"}),
        "extensions[0]",
    )
    .unwrap();
    assert_eq!(defaulted.contract_version, 1);
    assert_eq!(defaulted.priority, 0);
    assert!(defaulted.enabled);
    assert_eq!(defaulted.config, json!({}));

    let cases = [
        (
            json!({"id": "x", "point": "wake_source", "unknown": 1}),
            ConfigErrorCode::ConfigFieldUnknown,
            "extensions[0].unknown",
        ),
        (
            json!({"id": "x", "point": "mystery"}),
            ConfigErrorCode::ExtensionPointUnknown,
            "extensions[0].point",
        ),
        (
            json!({"id": "x", "point": "wake_source", "contractVersion": 2}),
            ConfigErrorCode::ExtensionVersionIncompatible,
            "extensions[0].contractVersion",
        ),
        (
            json!({"id": "bad id", "point": "wake_source"}),
            ConfigErrorCode::ExtensionConfigInvalid,
            "extensions[0].id",
        ),
        (
            json!({"id": "x", "point": "wake_source", "config": {"bypassErasure": true}}),
            ConfigErrorCode::ConfigInvariantViolation,
            "extensions[0].config.bypassErasure",
        ),
        (
            json!({"point": "wake_source"}),
            ConfigErrorCode::ConfigFieldRequired,
            "extensions[0].id",
        ),
    ];
    for (value, code, path) in cases {
        let error = ExtensionConfig::from_value(&value, "extensions[0]").unwrap_err();
        assert!(error.has_issue_at(code, path), "expected {code} at {path}, got {error}");
    }
}

#[test]
fn registry_registers_composes_and_orders_deterministically() {
    let mut registry = ExtensionRegistry::new();
    registry
        .register(Box::new(TagExtension::new("wake_source", "b", 20, "b")))
        .unwrap();
    registry
        .register(Box::new(TagExtension::new("wake_source", "a", 10, "a")))
        .unwrap();
    registry
        .register(Box::new(TagExtension::new("wake_source", "c", 10, "c")))
        .unwrap();
    registry
        .register(Box::new(TagExtension::new("embedding", "e", 0, "e")))
        .unwrap();

    assert_eq!(registry.len(), 4);
    let order: Vec<&str> = registry
        .extensions_for("wake_source")
        .into_iter()
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(order, vec!["a", "c", "b"]);

    let composed = registry.compose("wake_source", &json!([])).unwrap();
    assert_eq!(composed, json!(["a", "c", "b"]));
    let embedding = registry.compose("embedding", &json!([])).unwrap();
    assert_eq!(embedding, json!(["e"]));

    let unknown = registry.compose("no_such_point", &json!([])).unwrap_err();
    assert!(unknown.has_code(ConfigErrorCode::ExtensionPointUnknown));

    assert!(registry.unregister("wake_source", "a"));
    assert!(!registry.unregister("wake_source", "a"));
    let composed_after = registry.compose("wake_source", &json!([])).unwrap();
    assert_eq!(composed_after, json!(["c", "b"]));
}

#[test]
fn registry_rejects_duplicate_incompatible_and_invalid_extensions_without_partial_state() {
    let mut registry = ExtensionRegistry::new();
    registry
        .register(Box::new(TagExtension::new("wake_source", "a", 0, "a")))
        .unwrap();
    let before = registry.len();

    let duplicate = registry
        .register(Box::new(TagExtension::new("wake_source", "a", 5, "dup")))
        .unwrap_err();
    assert!(duplicate.has_issue_at(ConfigErrorCode::ExtensionAlreadyRegistered, "extensions.wake_source.a"));
    assert_eq!(registry.len(), before);
    assert_eq!(registry.rejected_count(), 1);

    let bad_point = registry.register(Box::new(BadPointExtension)).unwrap_err();
    assert!(bad_point.has_issue_at(
        ConfigErrorCode::ExtensionPointUnknown,
        "extensions.not_a_point.bad-point.point"
    ));
    assert_eq!(registry.len(), before);

    let bad_version = registry.register(Box::new(BadVersionExtension)).unwrap_err();
    assert!(bad_version.has_issue_at(
        ConfigErrorCode::ExtensionVersionIncompatible,
        "extensions.wake_source.bad-version.contractVersion"
    ));
    assert_eq!(registry.len(), before);

    let invalid = registry
        .register(Box::new(TagExtension::rejecting("wake_source", "reject")))
        .unwrap_err();
    assert!(invalid.has_code(ConfigErrorCode::ExtensionConfigInvalid));
    assert!(registry.get("wake_source", "reject").is_none());
    assert_eq!(registry.len(), before);
    assert_eq!(registry.rejected_count(), 4);
}

#[test]
fn batch_registration_is_transactional() {
    let mut registry = ExtensionRegistry::new();
    let batch = vec![
        Box::new(TagExtension::new("wake_source", "ok-1", 1, "1")) as Box<dyn Extension>,
        Box::new(TagExtension::rejecting("wake_source", "bad")) as Box<dyn Extension>,
    ];
    let error = registry.register_batch(batch).unwrap_err();
    assert!(error.has_code(ConfigErrorCode::ExtensionConfigInvalid));
    assert!(registry.is_empty(), "no partial registration");
    assert_eq!(registry.rejected_count(), 1);

    let batch_dup = vec![
        Box::new(TagExtension::new("wake_source", "same", 1, "1")) as Box<dyn Extension>,
        Box::new(TagExtension::new("wake_source", "same", 2, "2")) as Box<dyn Extension>,
    ];
    let error = registry.register_batch(batch_dup).unwrap_err();
    assert!(error.has_code(ConfigErrorCode::ExtensionAlreadyRegistered));
    assert!(registry.is_empty());

    let good_batch = vec![
        Box::new(TagExtension::new("wake_source", "one", 1, "1")) as Box<dyn Extension>,
        Box::new(TagExtension::new("wake_source", "two", 2, "2")) as Box<dyn Extension>,
    ];
    registry.register_batch(good_batch).unwrap();
    assert_eq!(registry.len(), 2);
    assert_eq!(registry.compose("wake_source", &json!([])).unwrap(), json!(["1", "2"]));
}

#[test]
fn document_extension_section_registers_and_catches_duplicates() {
    let loaded = load_config_str(
        &json!({
            "configVersion": 1,
            "extensions": [
                {"id": "wake-a", "point": "wake_source", "priority": 2, "config": {"mode": "declarative"}},
                {"id": "skill-a", "point": "skill_catalog", "priority": 1}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let registry = loaded.document.build_extension_registry().unwrap();
    assert_eq!(registry.len(), 2);
    assert_eq!(
        registry.compose("wake_source", &json!({"seed": true})).unwrap(),
        json!({"seed": true}),
        "declarative extension composes by passthrough"
    );

    let duplicate = load_config_str(
        &json!({
            "configVersion": 1,
            "extensions": [
                {"id": "wake-a", "point": "wake_source"},
                {"id": "wake-a", "point": "wake_source"}
            ]
        })
        .to_string(),
    )
    .unwrap_err();
    assert!(duplicate.has_issue_at(ConfigErrorCode::ExtensionAlreadyRegistered, "extensions[1]"));

    let invariant = load_config_str(
        &json!({
            "configVersion": 1,
            "extensions": [
                {"id": "wake-a", "point": "wake_source", "config": {"overrideScope": true}}
            ]
        })
        .to_string(),
    )
    .unwrap_err();
    assert!(invariant.has_issue_at(
        ConfigErrorCode::ConfigInvariantViolation,
        "extensions[0].config.overrideScope"
    ));
}

#[test]
fn shared_registry_can_be_shared_across_threads() {
    let registry = Arc::new(ExtensionRegistry::new());
    let clone = Arc::clone(&registry);
    let handle = std::thread::spawn(move || clone.len());
    assert_eq!(handle.join().unwrap(), 0);
    assert_eq!(registry.len(), 0);
}
