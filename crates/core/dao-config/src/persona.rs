// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! Persona 与工具预设：可配置、可校验、可覆写，并在覆写失败时回退到上一有效值。
//!
//! 业务代码不写死 persona 文本；默认 DAO 预设仅作为配置模板（`bundles` 模块）存在。

use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use crate::error::{ConfigError, ConfigErrorCode, ConfigIssue};
use crate::invariants::check_invariants;

/// 一个工具预设条目（对应 bundle preset 的一个插件声明）。
#[derive(Debug, Clone, PartialEq)]
pub struct ToolPreset {
    pub id: String,
    pub name: String,
    pub disabled: bool,
    pub group: bool,
    pub isolate: Option<Map<String, Value>>,
    pub config: Option<Value>,
}

impl ToolPreset {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".to_string(), Value::String(self.id.clone()));
        map.insert("name".to_string(), Value::String(self.name.clone()));
        if self.disabled {
            map.insert("disabled".to_string(), Value::Bool(true));
        }
        if self.group {
            map.insert("group".to_string(), Value::Bool(true));
        }
        if let Some(isolate) = &self.isolate {
            map.insert("isolate".to_string(), Value::Object(isolate.clone()));
        }
        if let Some(config) = &self.config {
            map.insert("config".to_string(), config.clone());
        }
        Value::Object(map)
    }
}

/// 校验后的 persona 配置。
#[derive(Debug, Clone, PartialEq)]
pub struct PersonaConfig {
    pub id: String,
    pub name: String,
    pub description: String,
    pub order: Option<i64>,
    pub prefix: String,
    pub tools: Vec<ToolPreset>,
}

impl PersonaConfig {
    /// 从严格 JSON 解析与校验完整 persona 配置。
    pub fn from_value(value: &Value, base_path: &str) -> Result<Self, ConfigError> {
        let mut issues = Vec::new();
        let persona = parse_persona(value, base_path, None, &mut issues);
        if issues.is_empty() {
            persona.ok_or_else(|| {
                ConfigError::single(
                    ConfigErrorCode::PersonaConfigInvalid,
                    base_path,
                    "persona configuration is invalid",
                )
            })
        } else {
            Err(ConfigError::from_issues(issues))
        }
    }

    /// 从 person 配置叠加局部 patch；字段缺省保留原值，tools 出现时整体替换并校验。
    pub fn overlay(&self, patch: &Value, base_path: &str) -> Result<Self, ConfigError> {
        let mut issues = Vec::new();
        let merged = parse_persona(patch, base_path, Some(self), &mut issues);
        if issues.is_empty() {
            merged.ok_or_else(|| {
                ConfigError::single(
                    ConfigErrorCode::PersonaConfigInvalid,
                    base_path,
                    "persona overlay is invalid",
                )
            })
        } else {
            Err(ConfigError::from_issues(issues))
        }
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".to_string(), Value::String(self.id.clone()));
        map.insert("name".to_string(), Value::String(self.name.clone()));
        map.insert(
            "description".to_string(),
            Value::String(self.description.clone()),
        );
        if let Some(order) = self.order {
            map.insert("order".to_string(), json!(order));
        }
        map.insert("prefix".to_string(), Value::String(self.prefix.clone()));
        map.insert(
            "tools".to_string(),
            Value::Array(self.tools.iter().map(ToolPreset::to_json).collect()),
        );
        Value::Object(map)
    }

    pub fn tool(&self, id: &str) -> Option<&ToolPreset> {
        self.tools.iter().find(|tool| tool.id == id)
    }
}

fn parse_persona(
    value: &Value,
    base_path: &str,
    base: Option<&PersonaConfig>,
    issues: &mut Vec<ConfigIssue>,
) -> Option<PersonaConfig> {
    let Some(object) = value.as_object() else {
        issues.push(ConfigIssue::new(
            ConfigErrorCode::ConfigFieldType,
            base_path,
            "expected a JSON object",
        ));
        return None;
    };

    const ALLOWED: &[&str] = &["id", "name", "description", "order", "prefix", "tools"];
    for key in object.keys() {
        if !ALLOWED.contains(&key.as_str()) {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldUnknown,
                join(base_path, key),
                "unknown persona configuration key",
            ));
        }
    }

    let id = match object.get("id") {
        Some(Value::String(value)) => {
            validate_identifier(value, join(base_path, "id"), issues);
            Some(value.clone())
        }
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                join(base_path, "id"),
                "expected a non-empty string identifier",
            ));
            None
        }
        None => base.map(|persona| persona.id.clone()),
    };

    let name = match object.get("name") {
        Some(Value::String(value)) => {
            if value.trim().is_empty() {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::PersonaConfigInvalid,
                    join(base_path, "name"),
                    "persona name must not be empty",
                ));
                None
            } else {
                Some(value.clone())
            }
        }
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                join(base_path, "name"),
                "expected a string",
            ));
            None
        }
        None => base.map(|persona| persona.name.clone()),
    };

    let description = match object.get("description") {
        Some(Value::String(value)) => Some(value.clone()),
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                join(base_path, "description"),
                "expected a string",
            ));
            None
        }
        None => Some(
            base.map(|persona| persona.description.clone())
                .unwrap_or_default(),
        ),
    };

    let order = match object.get("order") {
        Some(Value::Number(number)) => match number.as_i64() {
            Some(value) => Some(value),
            None => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    join(base_path, "order"),
                    "expected an integer",
                ));
                None
            }
        },
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                join(base_path, "order"),
                "expected an integer",
            ));
            None
        }
        None => base.and_then(|persona| persona.order),
    };

    let prefix = match object.get("prefix") {
        Some(Value::String(value)) => {
            if value.trim().is_empty() {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::PersonaConfigInvalid,
                    join(base_path, "prefix"),
                    "persona prefix must not be empty",
                ));
                None
            } else {
                Some(value.clone())
            }
        }
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                join(base_path, "prefix"),
                "expected a string",
            ));
            None
        }
        None => base.map(|persona| persona.prefix.clone()),
    };

    if base.is_none() && !object.contains_key("prefix") {
        issues.push(ConfigIssue::new(
            ConfigErrorCode::ConfigFieldRequired,
            join(base_path, "prefix"),
            "required persona field is missing",
        ));
    }
    if base.is_none() && !object.contains_key("id") {
        issues.push(ConfigIssue::new(
            ConfigErrorCode::ConfigFieldRequired,
            join(base_path, "id"),
            "required persona field is missing",
        ));
    }
    if base.is_none() && !object.contains_key("name") {
        issues.push(ConfigIssue::new(
            ConfigErrorCode::ConfigFieldRequired,
            join(base_path, "name"),
            "required persona field is missing",
        ));
    }

    let tools = match object.get("tools") {
        Some(value) => parse_tools(value, join(base_path, "tools"), issues),
        None => base.map(|persona| persona.tools.clone()).unwrap_or_default(),
    };

    match (id, name, description, prefix) {
        (Some(id), Some(name), Some(description), Some(prefix)) => Some(PersonaConfig {
            id,
            name,
            description,
            order,
            prefix,
            tools,
        }),
        _ => None,
    }
}

fn parse_tools(value: &Value, base_path: String, issues: &mut Vec<ConfigIssue>) -> Vec<ToolPreset> {
    let mut tools = Vec::new();
    let Some(items) = value.as_array() else {
        issues.push(ConfigIssue::new(
            ConfigErrorCode::ConfigFieldType,
            base_path,
            "expected an array of tool presets",
        ));
        return tools;
    };
    let mut seen = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        let item_path = format!("{base_path}[{index}]");
        let Some(object) = item.as_object() else {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                &item_path,
                "expected a tool preset object",
            ));
            continue;
        };
        const ALLOWED: &[&str] = &["id", "name", "disabled", "group", "isolate", "config"];
        for key in object.keys() {
            if !ALLOWED.contains(&key.as_str()) {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldUnknown,
                    join(&item_path, key),
                    "unknown tool preset key",
                ));
            }
        }
        let id = match object.get("id") {
            Some(Value::String(value)) => {
                validate_identifier(value, join(&item_path, "id"), issues);
                if !seen.insert(value.clone()) {
                    issues.push(ConfigIssue::new(
                        ConfigErrorCode::PersonaConfigInvalid,
                        join(&item_path, "id"),
                        "duplicate tool preset id",
                    ));
                }
                Some(value.clone())
            }
            Some(_) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    join(&item_path, "id"),
                    "expected a non-empty string identifier",
                ));
                None
            }
            None => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldRequired,
                    join(&item_path, "id"),
                    "required tool preset field is missing",
                ));
                None
            }
        };
        let name = match object.get("name") {
            Some(Value::String(value)) if !value.trim().is_empty() => Some(value.clone()),
            Some(Value::String(_)) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::PersonaConfigInvalid,
                    join(&item_path, "name"),
                    "tool preset name must not be empty",
                ));
                None
            }
            Some(_) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    join(&item_path, "name"),
                    "expected a string",
                ));
                None
            }
            None => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldRequired,
                    join(&item_path, "name"),
                    "required tool preset field is missing",
                ));
                None
            }
        };
        let disabled = match object.get("disabled") {
            Some(Value::Bool(value)) => *value,
            Some(_) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    join(&item_path, "disabled"),
                    "expected a boolean",
                ));
                false
            }
            None => false,
        };
        let group = match object.get("group") {
            Some(Value::Bool(value)) => *value,
            Some(_) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    join(&item_path, "group"),
                    "expected a boolean",
                ));
                false
            }
            None => false,
        };
        let isolate = match object.get("isolate") {
            Some(Value::Object(map)) => {
                let isolate_path = join(&item_path, "isolate");
                for (key, value) in map {
                    if !value.is_boolean() {
                        issues.push(ConfigIssue::new(
                            ConfigErrorCode::ConfigFieldType,
                            join(&isolate_path, key),
                            "expected a boolean isolate flag",
                        ));
                    }
                }
                Some(map.clone())
            }
            Some(_) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    join(&item_path, "isolate"),
                    "expected an object of boolean flags",
                ));
                None
            }
            None => None,
        };
        let config = object.get("config").cloned();
        if let Some(config) = &config {
            if let Err(error) = check_invariants(config, &join(&item_path, "config")) {
                issues.extend(error.issues);
            }
        }
        if let (Some(id), Some(name)) = (id, name) {
            tools.push(ToolPreset {
                id,
                name,
                disabled,
                group,
                isolate,
                config,
            });
        }
    }
    tools
}

fn validate_identifier(value: &str, path: String, issues: &mut Vec<ConfigIssue>) {
    if !valid_identifier(value) {
        issues.push(ConfigIssue::new(
            ConfigErrorCode::PersonaConfigInvalid,
            path,
            "identifier must match [A-Za-z0-9][A-Za-z0-9._-]{0,127}",
        ));
    }
}

fn valid_identifier(value: &str) -> bool {
    if value.is_empty() || value.len() > 128 {
        return false;
    }
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

fn join(base: &str, key: &str) -> String {
    format!("{base}.{key}")
}

/// 事务式 persona 覆写注册表：失败时保留上一有效值并记录回退次数。
#[derive(Debug, Default)]
pub struct PersonaRegistry {
    current: Option<PersonaConfig>,
    fallback_count: u64,
    last_error: Option<ConfigError>,
}

impl PersonaRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_config(value: &Value) -> Result<Self, ConfigError> {
        let persona = PersonaConfig::from_value(value, "persona")?;
        Ok(Self {
            current: Some(persona),
            fallback_count: 0,
            last_error: None,
        })
    }

    pub fn set(&mut self, persona: PersonaConfig) {
        self.current = Some(persona);
    }

    pub fn current(&self) -> Option<&PersonaConfig> {
        self.current.as_ref()
    }

    pub fn fallback_count(&self) -> u64 {
        self.fallback_count
    }

    pub fn last_error(&self) -> Option<&ConfigError> {
        self.last_error.as_ref()
    }

    /// 应用局部覆写：校验失败时回退（保留旧值），成功时原子替换。
    pub fn apply_overlay(&mut self, patch: &Value) -> Result<&PersonaConfig, ConfigError> {
        let base_path = "persona";
        let result = match &self.current {
            Some(current) => current.overlay(patch, base_path),
            None => PersonaConfig::from_value(patch, base_path),
        };
        match result {
            Ok(next) => {
                self.current = Some(next);
                self.last_error = None;
                Ok(self.current.as_ref().expect("just assigned"))
            }
            Err(error) => {
                self.fallback_count += 1;
                self.last_error = Some(error.clone());
                Err(error)
            }
        }
    }
}
