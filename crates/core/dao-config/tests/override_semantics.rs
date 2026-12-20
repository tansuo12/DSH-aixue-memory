// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_config::{
    BundleInputs, BundleKind, ConfigErrorCode, Platform, bundle_document,
    inspect_whole_line_override, load_config_value, replace_plugin_config,
};
use serde_json::json;

fn inputs() -> BundleInputs {
    BundleInputs::new("/opt/dsh", "/work/project")
}

#[test]
fn whole_line_replacement_does_not_deep_merge() {
    let mut document = bundle_document(BundleKind::Agent, &inputs(), Platform::Unix).unwrap();
    let before = document["plugins"]["dao-memory"].clone();
    assert_eq!(before["topK"], json!(8));
    assert!(before.get("p2StatePath").is_some());

    replace_plugin_config(&mut document, "dao-memory-ui", json!({})).unwrap();
    assert_eq!(document["plugins"]["client-ui-dao-memory"], json!({}));
    assert!(document["plugins"].get("dao-memory-ui").is_none());

    replace_plugin_config(
        &mut document,
        "dao-memory",
        json!({
            "topK": 4,
            "scope": {"tenantId": "local", "workspaceId": "/work/project", "ownerId": "host"},
            "p2StatePath": "/opt/dsh/storages/dao-memory-p2.json",
            "forgettingProposalPath": "/opt/dsh/storages/dao-forgetting-proposals.json",
            "workingMemoryPath": "/opt/dsh/storages/dao-working-memory",
            "capabilityMode": "enforced",
            "capabilityDefaultActions": ["read", "trace"],
            "metabolismIntervalMs": 0
        }),
    )
    .unwrap();
    let loaded = load_config_value(document).unwrap();
    let memory = loaded.plugin("dao-memory").unwrap();
    assert_eq!(memory.get_i64("topK"), Some(4));
    assert_eq!(
        memory.get_str("vectorIndexPath"),
        Some(""),
        "omitted keys are not inherited from the replaced line"
    );
    assert_eq!(memory.get_f64("candidateDedupeSimilarity"), Some(0.9));
}

#[test]
fn inspect_requires_preserved_agent_and_memory_keys() {
    let agent_doc = bundle_document(BundleKind::Agent, &inputs(), Platform::Unix).unwrap();
    let mut agent_memory = agent_doc["plugins"]["dao-memory"].clone();
    let raw_error = inspect_whole_line_override(BundleKind::Agent, &agent_memory).unwrap_err();
    assert!(
        raw_error.has_issue_at(
            ConfigErrorCode::ConfigOverridePreserveMissing,
            "plugins.dao-memory.capabilityDefaultActions"
        ),
        "bundle template itself omits capabilityDefaultActions; override check exposes it: {raw_error}"
    );
    agent_memory["capabilityDefaultActions"] = json!(["read", "trace"]);
    inspect_whole_line_override(BundleKind::Agent, &agent_memory)
        .expect("explicitly preserving all README keys passes");

    let memory_doc = bundle_document(BundleKind::Memory, &inputs(), Platform::Unix).unwrap();
    let memory_config = memory_doc["plugins"]["dao-memory"].clone();
    inspect_whole_line_override(BundleKind::Memory, &memory_config)
        .expect("plugin form preserves its required keys");

    let minimal = json!({"topK": 4});
    let agent_error = inspect_whole_line_override(BundleKind::Agent, &minimal).unwrap_err();
    for key in [
        "p2StatePath",
        "forgettingProposalPath",
        "workingMemoryPath",
        "capabilityMode",
        "capabilityDefaultActions",
        "metabolismIntervalMs",
    ] {
        assert!(
            agent_error.has_issue_at(
                ConfigErrorCode::ConfigOverridePreserveMissing,
                &format!("plugins.dao-memory.{key}")
            ),
            "expected missing preserve key {key}, got {agent_error}"
        );
    }

    let memory_error = inspect_whole_line_override(BundleKind::Memory, &minimal).unwrap_err();
    assert!(memory_error.has_issue_at(
        ConfigErrorCode::ConfigOverridePreserveMissing,
        "plugins.dao-memory.p2StatePath"
    ));
    assert!(memory_error.has_issue_at(
        ConfigErrorCode::ConfigOverridePreserveMissing,
        "plugins.dao-memory.workingMemoryPath"
    ));
    assert!(memory_error.has_issue_at(
        ConfigErrorCode::ConfigOverridePreserveMissing,
        "plugins.dao-memory.metabolismIntervalMs"
    ));
    assert_eq!(memory_error.issues.len(), 3);
}

#[test]
fn replacing_with_missing_forgetting_path_loses_agent_default() {
    let mut document = bundle_document(BundleKind::Agent, &inputs(), Platform::Unix).unwrap();
    let mut replacement = document["plugins"]["dao-memory"].clone();
    replacement.as_object_mut().unwrap().remove("forgettingProposalPath");
    let error = inspect_whole_line_override(BundleKind::Agent, &replacement).unwrap_err();
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigOverridePreserveMissing,
        "plugins.dao-memory.forgettingProposalPath"
    ));

    replace_plugin_config(&mut document, "dao-memory", replacement).unwrap();
    let loaded = load_config_value(document).unwrap();
    assert_eq!(
        loaded.plugin("dao-memory").unwrap().get_str("forgettingProposalPath"),
        Some(""),
        "omitted path falls back to schema default, not the bundle path"
    );
}
