// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_config::{
    ConfigErrorCode, PersonaConfig, PersonaRegistry, SkillConfig, SkillFallbackMode,
    SkillLoadOutcome, load_config_str, load_skill_catalog, parse_strict_json,
};
use serde_json::{Value, json};

fn fixture_dir(relative: &str) -> String {
    format!("{}/tests/fixtures/{relative}", env!("CARGO_MANIFEST_DIR"))
}

fn skill_dir() -> String {
    fixture_dir("skills-dir")
}

fn base_persona_json() -> Value {
    json!({
        "id": "dao",
        "name": "DAO",
        "description": "fixture",
        "order": 6,
        "prefix": "You are DAO (fixture).",
        "tools": [
            {"id": "time-context", "name": "@deepseek-ai/dsh-time-context"},
            {"id": "tool-bash", "name": "@deepseek-ai/dsh-tool-bash", "disabled": true}
        ]
    })
}

fn skill_config_with_dir(fallback: &str, with_bad_dir: bool) -> SkillConfig {
    let mut directories = vec![skill_dir()];
    if with_bad_dir {
        directories.push(fixture_dir("missing-skill-dir"));
    }
    let raw = json!({
        "enabled": true,
        "directories": directories,
        "entries": [
            {
                "id": "inline-one",
                "name": "Inline One",
                "description": "inline",
                "enabled": true,
                "priority": 1,
                "tags": ["inline"],
                "metadata": {"origin": "inline"},
                "config": {"mode": "declarative"}
            }
        ],
        "overrides": {
            "dir-alpha": {"priority": 50, "description": "overridden", "enabled": false}
        },
        "fallback": fallback
    });
    SkillConfig::from_value(&raw, "skills").expect("skill config should validate")
}

#[test]
fn persona_parses_and_rejects_invalid_fields_with_paths() {
    let persona = PersonaConfig::from_value(&base_persona_json(), "persona").unwrap();
    assert_eq!(persona.id, "dao");
    assert_eq!(persona.order, Some(6));
    assert_eq!(persona.tools.len(), 2);
    assert!(persona.tool("tool-bash").unwrap().disabled);
    assert!(persona.tool("time-context").unwrap().config.is_none());

    let cases = [
        (
            json!({"id": "dao", "name": "DAO"}),
            ConfigErrorCode::ConfigFieldRequired,
            "persona.prefix",
        ),
        (
            json!({"name": "DAO", "prefix": "p"}),
            ConfigErrorCode::ConfigFieldRequired,
            "persona.id",
        ),
        (
            json!({"id": "bad id!", "name": "DAO", "prefix": "p"}),
            ConfigErrorCode::PersonaConfigInvalid,
            "persona.id",
        ),
        (
            json!({"id": "dao", "name": "DAO", "prefix": "   "}),
            ConfigErrorCode::PersonaConfigInvalid,
            "persona.prefix",
        ),
        (
            json!({"id": "dao", "name": "DAO", "prefix": "p", "unknown": 1}),
            ConfigErrorCode::ConfigFieldUnknown,
            "persona.unknown",
        ),
        (
            json!({"id": "dao", "name": "DAO", "prefix": "p", "tools": [
                {"id": "dup", "name": "A"}, {"id": "dup", "name": "B"}
            ]}),
            ConfigErrorCode::PersonaConfigInvalid,
            "persona.tools[1].id",
        ),
        (
            json!({"id": "dao", "name": "DAO", "prefix": "p", "tools": [
                {"id": "t", "name": "T", "unknown": true}
            ]}),
            ConfigErrorCode::ConfigFieldUnknown,
            "persona.tools[0].unknown",
        ),
        (
            json!({"id": "dao", "name": "DAO", "prefix": "p", "tools": [
                {"id": "t", "name": "T", "config": {"bypassErasure": true}}
            ]}),
            ConfigErrorCode::ConfigInvariantViolation,
            "persona.tools[0].config.bypassErasure",
        ),
    ];
    for (value, code, path) in cases {
        let error = PersonaConfig::from_value(&value, "persona").unwrap_err();
        assert!(error.has_issue_at(code, path), "expected {code} at {path}, got {error}");
    }
}

#[test]
fn persona_overlay_is_transactional_and_falls_back() {
    let mut registry = PersonaRegistry::from_config(&base_persona_json()).unwrap();
    let updated = registry
        .apply_overlay(&json!({"prefix": "You are DAO v2.", "order": 7}))
        .unwrap();
    assert_eq!(updated.prefix, "You are DAO v2.");
    assert_eq!(updated.order, Some(7));
    assert_eq!(updated.tools.len(), 2, "missing tools field keeps previous tools");
    assert_eq!(registry.fallback_count(), 0);

    let before = registry.current().unwrap().clone();
    let bad = json!({"tools": [
        {"id": "dup", "name": "A"},
        {"id": "dup", "name": "B"}
    ]});
    let error = registry.apply_overlay(&bad).unwrap_err();
    assert!(error.has_issue_at(ConfigErrorCode::PersonaConfigInvalid, "persona.tools[1].id"));
    assert_eq!(registry.current().unwrap(), &before, "failed overlay keeps previous persona");
    assert_eq!(registry.fallback_count(), 1);
    assert!(registry.last_error().is_some());

    let bad_unknown = registry.apply_overlay(&json!({"unexpected": true})).unwrap_err();
    assert!(bad_unknown.has_issue_at(ConfigErrorCode::ConfigFieldUnknown, "persona.unexpected"));
    assert_eq!(registry.current().unwrap(), &before);
    assert_eq!(registry.fallback_count(), 2);

    let tools_replaced = registry
        .apply_overlay(&json!({"prefix": "v3", "tools": [{"id": "tool-fs", "name": "@deepseek-ai/dsh-tool-fs"}]}))
        .unwrap();
    assert_eq!(tools_replaced.tools.len(), 1);
    assert_eq!(tools_replaced.tools[0].id, "tool-fs");
    assert_eq!(tools_replaced.prefix, "v3");

    let mut empty = PersonaRegistry::new();
    let missing = empty.apply_overlay(&json!({"id": "p", "name": "P"})).unwrap_err();
    assert!(missing.has_issue_at(ConfigErrorCode::ConfigFieldRequired, "persona.prefix"));
    assert_eq!(empty.fallback_count(), 1);
    assert!(empty.current().is_none());
}

#[test]
fn persona_preset_template_carries_handoff_values_but_is_overridable() {
    let unix = dao_config::dao_preset_value(dao_config::Platform::Unix, Some("/opt/dsh/storages/dao-agent-state.json"));
    let persona = PersonaConfig::from_value(&unix, "persona").unwrap();
    assert_eq!(persona.id, "dao");
    assert_eq!(persona.name, "DAO");
    assert_eq!(persona.order, Some(6));
    assert!(persona.prefix.contains("persistent assistant"));
    assert!(!persona.tool("tool-bash").unwrap().disabled);
    assert!(persona.tool("tool-pwsh").unwrap().disabled);
    assert!(persona.tool("compaction").unwrap().group);
    assert!(persona.tool("dao-substrate-agent").unwrap().config.is_some());

    let windows = dao_config::dao_preset_value(dao_config::Platform::Windows, None);
    let persona_win = PersonaConfig::from_value(&windows, "persona").unwrap();
    assert!(persona_win.tool("tool-bash").unwrap().disabled);
    assert!(!persona_win.tool("tool-pwsh").unwrap().disabled);

    let mut registry = PersonaRegistry::from_config(&unix).unwrap();
    let overridden = registry
        .apply_overlay(&json!({"prefix": "Custom persona driven by LLM.", "tools": [
            {"id": "tool-fs", "name": "@deepseek-ai/dsh-tool-fs", "disabled": false}
        ]}))
        .unwrap();
    assert_eq!(overridden.prefix, "Custom persona driven by LLM.");
    assert_eq!(overridden.tools.len(), 1);
    assert_eq!(overridden.tools[0].id, "tool-fs");
}

#[test]
fn skill_config_validation_rejects_bad_structure_and_invariants() {
    let ok = json!({
        "enabled": true,
        "directories": [],
        "entries": [{"id": "s1", "name": "S1"}],
        "overrides": {"s1": {"enabled": false}},
        "fallback": "strict"
    });
    let parsed = SkillConfig::from_value(&ok, "skills").unwrap();
    assert_eq!(parsed.fallback, SkillFallbackMode::Strict);
    assert_eq!(parsed.entries.len(), 1);

    let cases = [
        (
            json!({"unknown": true}),
            ConfigErrorCode::ConfigFieldUnknown,
            "skills.unknown",
        ),
        (
            json!({"entries": [{"id": "bad id", "name": "X"}]}),
            ConfigErrorCode::SkillConfigInvalid,
            "skills.entries[0].id",
        ),
        (
            json!({"entries": [{"id": "s1", "name": "X"}, {"id": "s1", "name": "Y"}]}),
            ConfigErrorCode::SkillConfigInvalid,
            "skills.entries[1].id",
        ),
        (
            json!({"entries": [{"id": "s1", "name": "X", "unknown": 1}]}),
            ConfigErrorCode::ConfigFieldUnknown,
            "skills.entries[0].unknown",
        ),
        (
            json!({"entries": [{"id": "s1", "name": "X", "config": {"allowScopeOverride": true}}]}),
            ConfigErrorCode::ConfigInvariantViolation,
            "skills.entries[0].config.allowScopeOverride",
        ),
        (
            json!({"overrides": {"s1": {"unknown": true}}}),
            ConfigErrorCode::ConfigFieldUnknown,
            "skills.overrides.s1.unknown",
        ),
        (
            json!({"fallback": "sometimes"}),
            ConfigErrorCode::ConfigFieldEnum,
            "skills.fallback",
        ),
        (
            json!({"directories": [""]}),
            ConfigErrorCode::ConfigFieldRange,
            "skills.directories[0]",
        ),
    ];
    for (value, code, path) in cases {
        let error = SkillConfig::from_value(&value, "skills").unwrap_err();
        assert!(error.has_issue_at(code, path), "expected {code} at {path}, got {error}");
    }
}

#[test]
fn skill_loader_best_effort_loads_valid_and_reports_fallbacks() {
    let config = skill_config_with_dir("best-effort", true);
    let outcome: SkillLoadOutcome = load_skill_catalog(&config).unwrap();
    assert!(outcome.fallback_applied);
    assert_eq!(outcome.catalog.len(), 2, "inline + directory alpha; bad files skipped");
    let inline = outcome.catalog.get("inline-one").unwrap();
    assert_eq!(inline.name, "Inline One");
    assert_eq!(inline.priority, 1);
    let alpha = outcome.catalog.get("dir-alpha").unwrap();
    assert_eq!(alpha.description, "overridden");
    assert_eq!(alpha.priority, 50);
    assert!(!alpha.enabled, "override disables directory skill");
    assert_eq!(outcome.catalog.enabled().count(), 1);

    assert_eq!(outcome.diagnostics.len(), 3, "broken json, wrong key, missing dir");
    let codes: Vec<ConfigErrorCode> = outcome.diagnostics.iter().map(|d| d.code).collect();
    assert!(codes.contains(&ConfigErrorCode::SkillConfigInvalid));
    assert!(codes.contains(&ConfigErrorCode::SkillLoadFailed));
    assert!(outcome
        .diagnostics
        .iter()
        .any(|diag| diag.path.contains("broken.json")));
    assert!(outcome
        .diagnostics
        .iter()
        .any(|diag| diag.path.contains("wrong-key.json")));
    assert!(outcome
        .diagnostics
        .iter()
        .any(|diag| diag.path == "skills.directories[1]"));

    let again = load_skill_catalog(&config).unwrap();
    assert_eq!(
        again.catalog.to_json(),
        outcome.catalog.to_json(),
        "loading is deterministic"
    );
}

#[test]
fn skill_loader_strict_mode_returns_errors_and_unknown_override_falls_back() {
    let strict = skill_config_with_dir("strict", false);
    let error = load_skill_catalog(&strict).unwrap_err();
    assert!(
        error.has_code(ConfigErrorCode::SkillConfigInvalid)
            || error.has_code(ConfigErrorCode::SkillLoadFailed),
        "got {error}"
    );
    assert!(error.paths().iter().any(|path| path.contains("broken.json")));

    let mut unknown_override = skill_config_with_dir("best-effort", false);
    unknown_override
        .overrides
        .insert("does-not-exist".to_string(), Default::default());
    let outcome = load_skill_catalog(&unknown_override).unwrap();
    assert!(outcome.fallback_applied);
    assert_eq!(outcome.catalog.len(), 2);
    assert!(outcome
        .diagnostics
        .iter()
        .any(|diag| diag.path == "skills.overrides.does-not-exist"));
}

#[test]
fn duplicate_skill_across_inline_and_directory_skips_later_with_diagnostic() {
    let mut config = skill_config_with_dir("best-effort", false);
    let mut duplicated = config.entries[0].clone();
    duplicated.id = "dir-alpha".to_string();
    duplicated.name = "Inline Winner".to_string();
    config.entries.push(duplicated);
    let outcome = load_skill_catalog(&config).unwrap();
    assert_eq!(outcome.catalog.get("dir-alpha").unwrap().name, "Inline Winner");
    assert!(outcome
        .diagnostics
        .iter()
        .any(|diag| diag.message.contains("duplicate skill id")));
    assert!(outcome.fallback_applied);
}

#[test]
fn disabled_skills_feature_returns_empty_catalog() {
    let config = SkillConfig::from_value(
        &json!({"enabled": false, "entries": [{"id": "s1", "name": "S1"}]}),
        "skills",
    )
    .unwrap();
    let outcome = load_skill_catalog(&config).unwrap();
    assert!(outcome.catalog.is_empty());
    assert!(outcome.diagnostics.is_empty());
    assert!(!outcome.fallback_applied);
}

#[test]
fn minimal_persona_and_skill_document_loads_and_validates() {
    let raw = json!({
        "configVersion": 1,
        "persona": {
            "id": "assistant",
            "name": "Assistant",
            "prefix": "You are a configurable persona."
        },
        "skills": {
            "entries": [{
                "id": "minimal-skill",
                "name": "Minimal Skill",
                "config": {"instruction": "config-driven"}
            }]
        }
    });
    let loaded = load_config_str(&raw.to_string()).expect("minimal persona/skill doc should load");
    let persona = loaded.document.persona.as_ref().expect("persona loaded");
    assert_eq!(persona.id, "assistant");
    assert!(persona.tools.is_empty(), "tools default to empty");
    let outcome = loaded.document.load_skills().expect("skills load");
    assert!(!outcome.fallback_applied);
    assert_eq!(outcome.catalog.len(), 1);
    assert_eq!(outcome.catalog.get("minimal-skill").unwrap().name, "Minimal Skill");

    let invalid = load_config_str(&json!({
        "configVersion": 1,
        "persona": {"id": "assistant", "name": "Assistant"},
        "skills": {"entries": [{"id": "bad id", "name": "Bad"}]}
    }).to_string())
    .expect_err("invalid persona/skill doc should be rejected");
    assert!(invalid.has_issue_at(ConfigErrorCode::ConfigFieldRequired, "persona.prefix"));
    assert!(invalid.has_issue_at(ConfigErrorCode::SkillConfigInvalid, "skills.entries[0].id"));
}

#[test]
fn document_persona_skill_sections_validate_and_roundtrip() {
    let raw = std::fs::read_to_string(fixture_dir("config-v1.json")).unwrap();
    let loaded = load_config_str(&raw).unwrap();
    assert_eq!(loaded.document.persona.as_ref().unwrap().prefix, "You are DAO (fixture).");
    assert_eq!(loaded.document.skills.entries.len(), 1);
    let outcome = loaded.document.load_skills().unwrap();
    assert_eq!(outcome.catalog.len(), 1);
    assert_eq!(outcome.catalog.get("fixture-skill").unwrap().priority, 20);

    let error = load_config_str(&json!({
        "configVersion": 1,
        "persona": {"id": "dao", "name": "DAO", "prefix": "p", "tools": [
            {"id": "t", "name": "T", "config": {"disableGovernance": true}}
        ]}
    }).to_string())
    .unwrap_err();
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigInvariantViolation,
        "persona.tools[0].config.disableGovernance"
    ));

    let manifest: Value = parse_strict_json(&std::fs::read_to_string(format!("{}/alpha.json", skill_dir())).unwrap()).unwrap();
    assert_eq!(manifest["id"], json!("dir-alpha"));
}
