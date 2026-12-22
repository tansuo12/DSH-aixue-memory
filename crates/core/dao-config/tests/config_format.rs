// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::path::Path;
use dao_config::{
    BundleInputs, BundleKind, ConfigErrorCode, Platform, load_config_file, load_config_str,
    load_config_value, migrate_document, parse_strict_json, resolve_bundle,
};
use serde_json::Value;

fn fixture(relative: &str) -> String {
    format!("{}/tests/fixtures/{relative}", env!("CARGO_MANIFEST_DIR"))
}

fn fixture_value(relative: &str) -> Value {
    parse_strict_json(&std::fs::read_to_string(fixture(relative)).unwrap()).unwrap()
}

#[test]
fn strict_json_rejects_non_json_forms() {
    let cases = [
        "topK: 5\n",
        "{\n  \"configVersion\": 1,\n  \"plugins\": { \"dao-memory\": { \"topK\": !!js 5 } }\n}\n",
        "{\n  // comment\n  \"configVersion\": 1\n}\n",
        "{ \"configVersion\": 1, }",
        "{ 'configVersion': 1 }",
    ];
    for input in cases {
        let error = parse_strict_json(input).expect_err("non-JSON must be rejected");
        assert!(error.has_issue_at(ConfigErrorCode::ConfigParseError, "$"), "got {error}");
    }
    let root_error = load_config_str("[1, 2, 3]").expect_err("array root must be rejected");
    assert!(root_error.has_issue_at(ConfigErrorCode::ConfigRootType, "$"));
}

#[test]
fn legacy_v0_flat_config_migrates_to_v1() {
    let raw = std::fs::read_to_string(fixture("legacy-v0-flat.json")).unwrap();
    let loaded = load_config_str(&raw).expect("legacy flat config should migrate and load");
    assert_eq!(loaded.migration.from_version, 0);
    assert_eq!(loaded.migration.to_version, 1);
    assert!(loaded.migration.migrated);
    assert_eq!(loaded.migration.steps.len(), 2);
    assert_eq!(loaded.document.version, 1);

    let memory = loaded.plugin("dao-memory").expect("wrapped under dao-memory");
    assert_eq!(memory.get_i64("topK"), Some(7));
    assert_eq!(memory.get_str("strategy"), Some("custom"));
    assert_eq!(
        memory
            .get("embedding")
            .and_then(|value| value.get("truncate"))
            .and_then(Value::as_str),
        Some("right")
    );
}

#[test]
fn explicit_v0_and_unversioned_wrapper_migrate() {
    let explicit_v0 = load_config_str(r#"{"configVersion":0,"topK":3,"strategy":"custom"}"#)
        .expect("explicit v0 should migrate");
    assert!(explicit_v0.migration.migrated);
    assert_eq!(explicit_v0.plugin("dao-memory").unwrap().get_i64("topK"), Some(3));

    let unversioned_wrapper =
        load_config_str(r#"{"plugins":{"dao-substrate":{"mode":"agent"}}}"#)
            .expect("unversioned wrapper should migrate");
    assert_eq!(unversioned_wrapper.migration.from_version, 0);
    assert_eq!(unversioned_wrapper.migration.to_version, 1);
    assert_eq!(
        unversioned_wrapper
            .plugin("dao-substrate")
            .unwrap()
            .get_str("mode"),
        Some("agent")
    );

    let empty = load_config_str("{}").expect("empty document should load");
    assert!(empty.plugin("dao-memory").is_none());
    assert!(empty.migration.migrated);
}

#[test]
fn v0_flat_unknown_key_is_rejected_after_migration_with_plugin_path() {
    let error = load_config_str(r#"{"configVersion":0,"topK":3,"strategy":"custom","mystery":true}"#)
        .expect_err("unknown legacy key must still be rejected after migration");
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigFieldUnknown,
        "plugins.dao-memory.mystery"
    ));
}

#[test]
fn v1_is_idempotent_and_unknown_versions_are_rejected() {
    let value = fixture_value("config-v1.json");
    let (migrated, report) = migrate_document(&value).expect("v1 should migrate as identity");
    assert!(!report.migrated);
    assert_eq!(report.from_version, 1);
    assert_eq!(report.to_version, 1);
    assert!(report.steps.is_empty());
    assert_eq!(migrated, value);

    let loaded = load_config_value(value.clone()).unwrap();
    let roundtrip = loaded.document.to_json();
    let reloaded = load_config_value(roundtrip).unwrap();
    assert_eq!(reloaded.document, loaded.document);
    assert!(!reloaded.migration.migrated);

    let future = load_config_str(r#"{"configVersion":2,"plugins":{}}"#).unwrap_err();
    assert!(future.has_issue_at(ConfigErrorCode::ConfigVersionUnsupported, "configVersion"));

    let string_version = load_config_str(r#"{"configVersion":"1"}"#).unwrap_err();
    assert!(string_version.has_issue_at(ConfigErrorCode::ConfigVersionInvalid, "configVersion"));

    let negative_version = load_config_str(r#"{"configVersion":-1}"#).unwrap_err();
    assert!(negative_version.has_issue_at(ConfigErrorCode::ConfigVersionInvalid, "configVersion"));

    let mixed_v0 = load_config_str(r#"{"configVersion":0,"plugins":{}}"#).unwrap_err();
    assert!(mixed_v0.has_issue_at(ConfigErrorCode::ConfigMigrationFailed, "configVersion"));
}

#[test]
fn document_v1_fixture_loads_all_sections() {
    let loaded = load_config_file(std::path::Path::new(&fixture("config-v1.json")))
        .expect("fixture file should load");
    assert_eq!(loaded.document.plugins.len(), 7);
    assert!(!loaded.migration.migrated);

    let memory = loaded.plugin("dao-memory").unwrap();
    assert_eq!(memory.get_i64("topK"), Some(9));
    assert_eq!(memory.get_i64("hotLimit"), Some(256));

    let persona = loaded.document.persona.as_ref().expect("persona present");
    assert_eq!(persona.id, "dao");
    assert_eq!(persona.order, Some(6));
    assert_eq!(persona.prefix, "You are DAO (fixture).");
    assert_eq!(persona.tools.len(), 3);
    assert_eq!(persona.tool("tool-bash").unwrap().disabled, true);
    assert_eq!(
        persona
            .tool("tool-fs")
            .unwrap()
            .config
            .as_ref()
            .and_then(|value| value.get("root"))
            .and_then(Value::as_str),
        Some("workspace")
    );

    assert_eq!(loaded.document.skills.entries.len(), 1);
    assert_eq!(loaded.document.skills.entries[0].id, "fixture-skill");
    assert_eq!(loaded.document.extensions.len(), 2);

    let registry = loaded.document.build_extension_registry().unwrap();
    assert_eq!(registry.len(), 2);
    assert!(registry.get("wake_source", "fixture-wake").is_some());
    assert!(registry.get("skill_catalog", "fixture-skill-surface").is_some());
}

#[test]
fn plugin_alias_conflict_and_unknown_top_level_key_rejected() {
    let alias_conflict = load_config_str(
        r#"{"configVersion":1,"plugins":{"dao-memory-ui":{},"client-ui-dao-memory":{}}}"#,
    )
    .unwrap_err();
    assert!(alias_conflict.has_code(ConfigErrorCode::ConfigFieldUnknown));
    assert!(
        alias_conflict.paths().contains(&"plugins.dao-memory-ui")
            || alias_conflict.paths().contains(&"plugins.client-ui-dao-memory")
    );

    let top_unknown = load_config_str(r#"{"configVersion":1,"extra":true}"#).unwrap_err();
    assert!(top_unknown.has_issue_at(ConfigErrorCode::ConfigFieldUnknown, "extra"));
}


fn storage_path(leaf: &str) -> String {
    Path::new("/opt/dsh")
        .join("storages")
        .join(leaf)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn memory_bundle_profile_matches_contract_defaults() {
    let inputs = BundleInputs::new("/opt/dsh", "/work/project");
    let loaded = resolve_bundle(BundleKind::Memory, &inputs, Platform::Unix).unwrap();
    let memory = loaded.plugin("dao-memory").unwrap();
    assert_eq!(memory.get_i64("topK"), Some(5));
    assert_eq!(memory.get_i64("halfLifeMs"), Some(2_592_000_000));
    assert_eq!(memory.get_i64("metabolismIntervalMs"), Some(0));
    assert_eq!(memory.get_bool("toolsEnabled"), Some(true));
    assert_eq!(memory.get_str("coldSessionScope"), Some("workspace"));
    assert_eq!(memory.get_i64("coldSessionLimit"), Some(8));
    assert_eq!(memory.get_f64("candidateDedupeSimilarity"), Some(0.9));
    assert_eq!(
        memory.get_str("workingMemoryPath"),
        Some(storage_path("dao-working-memory").as_str())
    );
    assert_eq!(
        memory.get_str("vectorIndexPath"),
        Some(storage_path("dao-memory-vectors.json").as_str())
    );
    assert_eq!(
        memory.get_str("p2StatePath"),
        Some(storage_path("dao-memory-p2.json").as_str())
    );
    assert!(memory.get_bool("forgettingEnabled").is_none() || memory.get_bool("forgettingEnabled") == Some(false));
    assert_eq!(
        memory.scope().unwrap(),
        dao_config::MemoryScope {
            tenant_id: "local".to_string(),
            workspace_id: "/work/project".to_string(),
            owner_id: "host".to_string(),
        }
    );

    let cold = loaded.plugin("dao-memory-cold").unwrap();
    assert_eq!(
        cold.get_str("path"),
        Some(storage_path("dao-memory-cold.sqlite").as_str())
    );
    let substrate = loaded.plugin("dao-substrate").unwrap();
    assert_eq!(substrate.get_str("mode"), Some("host"));
    assert!(loaded.document.persona.is_none());
}

#[test]
fn agent_bundle_profile_and_persona_templates_match_contract() {
    for platform in [Platform::Unix, Platform::Windows] {
        let inputs = BundleInputs::new("/opt/dsh", "/work/project");
        let loaded = resolve_bundle(BundleKind::Agent, &inputs, platform).unwrap();
        let memory = loaded.plugin("dao-memory").unwrap();
        assert_eq!(memory.get_i64("topK"), Some(8));
        assert_eq!(memory.get_i64("metabolismIntervalMs"), Some(900_000));
        assert_eq!(memory.get_bool("forgettingEnabled"), Some(true));
        assert_eq!(memory.get_str("capabilityMode"), Some("enforced"));
        assert_eq!(
            memory.get_str("forgettingProposalPath"),
            Some(storage_path("dao-forgetting-proposals.json").as_str())
        );

        let persona = loaded.document.persona.as_ref().expect("agent bundle persona");
        assert_eq!(persona.id, "dao");
        assert_eq!(persona.name, "DAO");
        assert_eq!(persona.order, Some(6));
        assert!(persona.prefix.starts_with("You are DAO, a persistent assistant."));
        let bash = persona.tool("tool-bash").unwrap();
        let pwsh = persona.tool("tool-pwsh").unwrap();
        assert_eq!(bash.disabled, platform == Platform::Windows);
        assert_eq!(pwsh.disabled, platform != Platform::Windows);
        let compaction = persona.tool("compaction").unwrap();
        assert!(compaction.group);
        assert_eq!(
            compaction
                .isolate
                .as_ref()
                .and_then(|value| value.get("compaction"))
                .and_then(Value::as_bool),
            Some(true)
        );
        let substrate = persona.tool("dao-substrate-agent").unwrap();
        assert_eq!(
            substrate
                .config
                .as_ref()
                .and_then(|value| value.get("mode"))
                .and_then(Value::as_str),
            Some("agent")
        );
        assert_eq!(
            substrate
                .config
                .as_ref()
                .and_then(|value| value.get("statePath"))
                .and_then(Value::as_str),
            Some(storage_path("dao-agent-state.json").as_str())
        );
    }

    let mut inputs = BundleInputs::new("/opt/dsh", "/work/project");
    inputs.dsh_home = String::new();
    let error = resolve_bundle(BundleKind::Memory, &inputs, Platform::Unix).unwrap_err();
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigFieldRange,
        "dao-bundle.dshHome"
    ));
}

#[test]
fn bundle_documents_contain_no_js_markers() {
    let inputs = BundleInputs::new("/opt/dsh", "/work/project");
    for kind in [BundleKind::Memory, BundleKind::Agent] {
        let value = dao_config::bundle_document(kind, &inputs, Platform::Unix).unwrap();
        let text = value.to_string();
        assert!(!text.contains("!!js"), "no JS tag in {text}");
        assert!(!text.contains("process.cwd"), "no process.cwd in {text}");
        assert!(!text.contains("process.platform"), "no process.platform in {text}");
        assert!(!text.contains("dshHomePath"), "no host JS helper in {text}");
    }
}
