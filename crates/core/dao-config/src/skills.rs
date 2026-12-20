// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 9 包侧 skill 配置接入面：声明式配置、严格 JSON 清单加载、覆写与失败回退。
//!
//! 不重写宿主 skill 机制：只加载严格 JSON 的描述符与用户参数，不执行脚本、
//! 不解析 YAML/JS；Session 后缀抽取继续跳过 skill catalog 来源。

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

use crate::error::{ConfigError, ConfigErrorCode, ConfigIssue};
use crate::invariants::check_invariants;
use crate::json::parse_strict_json;

/// 失败回退模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillFallbackMode {
    /// 记录诊断并跳过无效条目/目录/覆写，保留其余有效 skill。
    BestEffort,
    /// 任一无效条目/目录/覆写即返回错误。
    Strict,
}

impl SkillFallbackMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "best-effort" => Some(Self::BestEffort),
            "strict" => Some(Self::Strict),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BestEffort => "best-effort",
            Self::Strict => "strict",
        }
    }
}

/// 单个 skill 描述符。字段全部为声明式数据，不执行代码。
#[derive(Debug, Clone, PartialEq)]
pub struct SkillEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub path: Option<String>,
    pub enabled: bool,
    pub priority: i64,
    pub tags: Vec<String>,
    pub metadata: Map<String, Value>,
    pub config: Map<String, Value>,
}

impl SkillEntry {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".to_string(), Value::String(self.id.clone()));
        map.insert("name".to_string(), Value::String(self.name.clone()));
        map.insert(
            "description".to_string(),
            Value::String(self.description.clone()),
        );
        if let Some(path) = &self.path {
            map.insert("path".to_string(), Value::String(path.clone()));
        }
        map.insert("enabled".to_string(), Value::Bool(self.enabled));
        map.insert("priority".to_string(), Value::from(self.priority));
        map.insert(
            "tags".to_string(),
            Value::Array(self.tags.iter().cloned().map(Value::String).collect()),
        );
        map.insert("metadata".to_string(), Value::Object(self.metadata.clone()));
        map.insert("config".to_string(), Value::Object(self.config.clone()));
        Value::Object(map)
    }
}

/// skill 覆写补丁：缺省字段保留原值；`metadata`/`config` 出现时整体替换。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SkillOverride {
    pub name: Option<String>,
    pub description: Option<String>,
    pub path: Option<String>,
    pub enabled: Option<bool>,
    pub priority: Option<i64>,
    pub tags: Option<Vec<String>>,
    pub metadata: Option<Map<String, Value>>,
    pub config: Option<Map<String, Value>>,
}

impl SkillOverride {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        if let Some(name) = &self.name {
            map.insert("name".to_string(), Value::String(name.clone()));
        }
        if let Some(description) = &self.description {
            map.insert("description".to_string(), Value::String(description.clone()));
        }
        if let Some(path) = &self.path {
            map.insert("path".to_string(), Value::String(path.clone()));
        }
        if let Some(enabled) = self.enabled {
            map.insert("enabled".to_string(), Value::Bool(enabled));
        }
        if let Some(priority) = self.priority {
            map.insert("priority".to_string(), Value::from(priority));
        }
        if let Some(tags) = &self.tags {
            map.insert(
                "tags".to_string(),
                Value::Array(tags.iter().cloned().map(Value::String).collect()),
            );
        }
        if let Some(metadata) = &self.metadata {
            map.insert("metadata".to_string(), Value::Object(metadata.clone()));
        }
        if let Some(config) = &self.config {
            map.insert("config".to_string(), Value::Object(config.clone()));
        }
        Value::Object(map)
    }

    fn apply_to(&self, entry: &SkillEntry) -> SkillEntry {
        let mut next = entry.clone();
        if let Some(name) = &self.name {
            next.name = name.clone();
        }
        if let Some(description) = &self.description {
            next.description = description.clone();
        }
        if let Some(path) = &self.path {
            next.path = Some(path.clone());
        }
        if let Some(enabled) = self.enabled {
            next.enabled = enabled;
        }
        if let Some(priority) = self.priority {
            next.priority = priority;
        }
        if let Some(tags) = &self.tags {
            next.tags = tags.clone();
        }
        if let Some(metadata) = &self.metadata {
            next.metadata = metadata.clone();
        }
        if let Some(config) = &self.config {
            next.config = config.clone();
        }
        next
    }
}

/// 已校验的 skill 配置块（文档中的 `skills` 节点）。
#[derive(Debug, Clone, PartialEq)]
pub struct SkillConfig {
    pub enabled: bool,
    pub directories: Vec<String>,
    pub entries: Vec<SkillEntry>,
    pub overrides: BTreeMap<String, SkillOverride>,
    pub fallback: SkillFallbackMode,
}

impl Default for SkillConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            directories: Vec::new(),
            entries: Vec::new(),
            overrides: BTreeMap::new(),
            fallback: SkillFallbackMode::BestEffort,
        }
    }
}

impl SkillConfig {
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("enabled".to_string(), Value::Bool(self.enabled));
        map.insert(
            "directories".to_string(),
            Value::Array(
                self.directories
                    .iter()
                    .cloned()
                    .map(Value::String)
                    .collect(),
            ),
        );
        map.insert(
            "entries".to_string(),
            Value::Array(self.entries.iter().map(SkillEntry::to_json).collect()),
        );
        let mut overrides = Map::new();
        for (id, overlay) in &self.overrides {
            overrides.insert(id.clone(), overlay.to_json());
        }
        map.insert("overrides".to_string(), Value::Object(overrides));
        map.insert(
            "fallback".to_string(),
            Value::String(self.fallback.as_str().to_string()),
        );
        Value::Object(map)
    }

    /// 从严格 JSON 校验 `skills` 配置块；未知键、类型/范围错误均定位到字段。
    pub fn from_value(value: &Value, base_path: &str) -> Result<Self, ConfigError> {
        let mut issues = Vec::new();
        let Some(object) = value.as_object() else {
            return Err(ConfigError::single(
                ConfigErrorCode::ConfigFieldType,
                base_path,
                "expected a JSON object",
            ));
        };
        const ALLOWED: &[&str] = &["enabled", "directories", "entries", "overrides", "fallback"];
        for key in object.keys() {
            if !ALLOWED.contains(&key.as_str()) {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldUnknown,
                    format!("{base_path}.{key}"),
                    "unknown skill configuration key",
                ));
            }
        }

        let enabled = match object.get("enabled") {
            Some(Value::Bool(value)) => *value,
            Some(_) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    format!("{base_path}.enabled"),
                    "expected a boolean",
                ));
                true
            }
            None => true,
        };

        let directories = match object.get("directories") {
            Some(Value::Array(items)) => {
                let mut dirs = Vec::new();
                for (index, item) in items.iter().enumerate() {
                    match item {
                        Value::String(value) if !value.trim().is_empty() => dirs.push(value.clone()),
                        Value::String(_) => issues.push(ConfigIssue::new(
                            ConfigErrorCode::ConfigFieldRange,
                            format!("{base_path}.directories[{index}]"),
                            "skill directory path must not be empty",
                        )),
                        _ => issues.push(ConfigIssue::new(
                            ConfigErrorCode::ConfigFieldType,
                            format!("{base_path}.directories[{index}]"),
                            "expected a directory path string",
                        )),
                    }
                }
                dirs
            }
            Some(_) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    format!("{base_path}.directories"),
                    "expected an array of directory paths",
                ));
                Vec::new()
            }
            None => Vec::new(),
        };

        let mut entries = Vec::new();
        let mut seen = BTreeSet::new();
        match object.get("entries") {
            Some(Value::Array(items)) => {
                for (index, item) in items.iter().enumerate() {
                    let item_path = format!("{base_path}.entries[{index}]");
                    match parse_skill_entry(item, &item_path) {
                        Ok(entry) => {
                            if !seen.insert(entry.id.clone()) {
                                issues.push(ConfigIssue::new(
                                    ConfigErrorCode::SkillConfigInvalid,
                                    format!("{item_path}.id"),
                                    "duplicate inline skill id",
                                ));
                            } else {
                                entries.push(entry);
                            }
                        }
                        Err(error) => issues.extend(error.issues),
                    }
                }
            }
            Some(_) => issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.entries"),
                "expected an array of skill entries",
            )),
            None => {}
        }

        let mut overrides = BTreeMap::new();
        match object.get("overrides") {
            Some(Value::Object(map)) => {
                for (id, item) in map {
                    let item_path = format!("{base_path}.overrides.{id}");
                    if !valid_identifier(id) {
                        issues.push(ConfigIssue::new(
                            ConfigErrorCode::SkillConfigInvalid,
                            &item_path,
                            "override key must match [A-Za-z0-9][A-Za-z0-9._-]{0,127}",
                        ));
                        continue;
                    }
                    match parse_skill_override(item, &item_path) {
                        Ok(value) => {
                            overrides.insert(id.clone(), value);
                        }
                        Err(error) => issues.extend(error.issues),
                    }
                }
            }
            Some(_) => issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.overrides"),
                "expected an object keyed by skill id",
            )),
            None => {}
        }

        let fallback = match object.get("fallback") {
            Some(Value::String(value)) => match SkillFallbackMode::parse(value) {
                Some(mode) => mode,
                None => {
                    issues.push(ConfigIssue::new(
                        ConfigErrorCode::ConfigFieldEnum,
                        format!("{base_path}.fallback"),
                        "value must be one of: best-effort, strict",
                    ));
                    SkillFallbackMode::BestEffort
                }
            },
            Some(_) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    format!("{base_path}.fallback"),
                    "expected a string enum value",
                ));
                SkillFallbackMode::BestEffort
            }
            None => SkillFallbackMode::BestEffort,
        };

        if issues.is_empty() {
            Ok(Self {
                enabled,
                directories,
                entries,
                overrides,
                fallback,
            })
        } else {
            Err(ConfigError::from_issues(issues))
        }
    }
}

/// 单条加载诊断（失败回退时可见，不静默）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillDiagnostic {
    pub source: String,
    pub path: String,
    pub code: ConfigErrorCode,
    pub message: String,
}

/// 加载结果：有效 skill 目录 + 诊断 + 是否发生回退。
#[derive(Debug, Clone)]
pub struct SkillLoadOutcome {
    pub catalog: SkillCatalog,
    pub diagnostics: Vec<SkillDiagnostic>,
    pub fallback_applied: bool,
}

/// 加载后的 skill 目录（按 id 排序，确定性遍历）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkillCatalog {
    entries: BTreeMap<String, SkillEntry>,
}

impl SkillCatalog {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, id: &str) -> Option<&SkillEntry> {
        self.entries.get(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &SkillEntry> {
        self.entries.values()
    }

    pub fn enabled(&self) -> impl Iterator<Item = &SkillEntry> {
        self.entries.values().filter(|entry| entry.enabled)
    }

    pub fn to_json(&self) -> Value {
        Value::Array(self.entries.values().map(SkillEntry::to_json).collect())
    }
}

/// 按配置加载 skill 目录：内联 entries → directories 下 `*.json`（按文件名排序）→ overrides。
///
/// `BestEffort` 下无效文件/条目/未知覆写被跳过并写入 diagnostics；
/// `Strict` 下返回带路径定位的错误。
pub fn load_skill_catalog(config: &SkillConfig) -> Result<SkillLoadOutcome, ConfigError> {
    if !config.enabled {
        return Ok(SkillLoadOutcome {
            catalog: SkillCatalog::default(),
            diagnostics: Vec::new(),
            fallback_applied: false,
        });
    }

    let strict = config.fallback == SkillFallbackMode::Strict;
    let mut diagnostics: Vec<SkillDiagnostic> = Vec::new();
    let mut entries: BTreeMap<String, SkillEntry> = BTreeMap::new();

    for entry in &config.entries {
        entries.insert(entry.id.clone(), entry.clone());
    }

    let mut diagnostic_fail = |error: ConfigError| -> Result<(), ConfigError> {
        if strict {
            return Err(error);
        }
        for issue in &error.issues {
            diagnostics.push(SkillDiagnostic {
                source: "skills".to_string(),
                path: issue.path.clone(),
                code: issue.code,
                message: issue.message.clone(),
            });
        }
        Ok(())
    };

    for (index, directory) in config.directories.iter().enumerate() {
        let dir_path = Path::new(directory);
        let read_dir = match fs::read_dir(dir_path) {
            Ok(value) => value,
            Err(_) => {
                let error = ConfigError::single(
                    ConfigErrorCode::SkillLoadFailed,
                    format!("skills.directories[{index}]"),
                    format!("skill directory is not readable: {directory}"),
                );
                diagnostic_fail(error)?;
                continue;
            }
        };

        let mut files = Vec::new();
        for item in read_dir {
            let Ok(item) = item else {
                let error = ConfigError::single(
                    ConfigErrorCode::SkillLoadFailed,
                    format!("skills.directories[{index}]"),
                    "failed to read an entry in skill directory",
                );
                diagnostic_fail(error)?;
                continue;
            };
            let file_type = match item.file_type() {
                Ok(value) => value,
                Err(_) => continue,
            };
            if !file_type.is_file() {
                continue;
            }
            let path = item.path();
            let is_json = path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("json"))
                .unwrap_or(false);
            if is_json {
                files.push(path);
            }
        }
        files.sort();

        for file_path in files {
            let file_label = file_path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("<unnamed>");
            let display_source = format!("skills.directories[{index}]/{file_label}");
            let raw_text = match fs::read_to_string(&file_path) {
                Ok(value) => value,
                Err(_) => {
                    let error = ConfigError::single(
                        ConfigErrorCode::SkillLoadFailed,
                        &display_source,
                        "skill manifest is not readable",
                    );
                    diagnostic_fail(error)?;
                    continue;
                }
            };
            let value = match parse_strict_json(&raw_text) {
                Ok(value) => value,
                Err(error) => {
                    let remapped = ConfigError::from_issues(
                        error
                            .issues
                            .into_iter()
                            .map(|issue| {
                                let mapped_code = if issue.path == "$" {
                                    ConfigErrorCode::SkillConfigInvalid
                                } else {
                                    issue.code
                                };
                                ConfigIssue::new(mapped_code, &display_source, issue.message)
                            })
                            .collect(),
                    );
                    diagnostic_fail(remapped)?;
                    continue;
                }
            };
            match parse_skill_entry(&value, &display_source) {
                Ok(entry) => {
                    if entries.contains_key(&entry.id) {
                        let error = ConfigError::single(
                            ConfigErrorCode::SkillConfigInvalid,
                            format!("{display_source}.id"),
                            "duplicate skill id; later definition skipped",
                        );
                        diagnostic_fail(error)?;
                    } else {
                        entries.insert(entry.id.clone(), entry);
                    }
                }
                Err(error) => diagnostic_fail(error)?,
            }
        }
    }

    for (id, overlay) in &config.overrides {
        let Some(entry) = entries.get(id).cloned() else {
            let error = ConfigError::single(
                ConfigErrorCode::SkillConfigInvalid,
                format!("skills.overrides.{id}"),
                "override targets an unknown skill id",
            );
            diagnostic_fail(error)?;
            continue;
        };
        let next = overlay.apply_to(&entry);
        entries.insert(id.clone(), next);
    }

    let fallback_applied = !diagnostics.is_empty();
    Ok(SkillLoadOutcome {
        catalog: SkillCatalog { entries },
        diagnostics,
        fallback_applied,
    })
}

fn parse_skill_entry(value: &Value, base_path: &str) -> Result<SkillEntry, ConfigError> {
    let mut issues = Vec::new();
    let Some(object) = value.as_object() else {
        return Err(ConfigError::single(
            ConfigErrorCode::ConfigFieldType,
            base_path,
            "expected a JSON object",
        ));
    };
    const ALLOWED: &[&str] = &[
        "id",
        "name",
        "description",
        "path",
        "enabled",
        "priority",
        "tags",
        "metadata",
        "config",
    ];
    for key in object.keys() {
        if !ALLOWED.contains(&key.as_str()) {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldUnknown,
                format!("{base_path}.{key}"),
                "unknown skill entry key",
            ));
        }
    }
    let id = match object.get("id") {
        Some(Value::String(value)) => {
            if valid_identifier(value) {
                Some(value.clone())
            } else {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::SkillConfigInvalid,
                    format!("{base_path}.id"),
                    "skill id must match [A-Za-z0-9][A-Za-z0-9._-]{0,127}",
                ));
                None
            }
        }
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.id"),
                "expected a string identifier",
            ));
            None
        }
        None => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldRequired,
                format!("{base_path}.id"),
                "required skill field is missing",
            ));
            None
        }
    };
    let name = match object.get("name") {
        Some(Value::String(value)) if !value.trim().is_empty() => Some(value.clone()),
        Some(Value::String(_)) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::SkillConfigInvalid,
                format!("{base_path}.name"),
                "skill name must not be empty",
            ));
            None
        }
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.name"),
                "expected a string",
            ));
            None
        }
        None => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldRequired,
                format!("{base_path}.name"),
                "required skill field is missing",
            ));
            None
        }
    };
    let description = match object.get("description") {
        Some(Value::String(value)) => value.clone(),
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.description"),
                "expected a string",
            ));
            String::new()
        }
        None => String::new(),
    };
    let path = match object.get("path") {
        Some(Value::String(value)) if !value.trim().is_empty() => Some(value.clone()),
        Some(Value::String(_)) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::SkillConfigInvalid,
                format!("{base_path}.path"),
                "skill path must not be empty",
            ));
            None
        }
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.path"),
                "expected a string",
            ));
            None
        }
        None => None,
    };
    let enabled = match object.get("enabled") {
        Some(Value::Bool(value)) => *value,
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.enabled"),
                "expected a boolean",
            ));
            true
        }
        None => true,
    };
    let priority = match object.get("priority") {
        Some(Value::Number(number)) => match number.as_i64() {
            Some(value) => value,
            None => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    format!("{base_path}.priority"),
                    "expected an integer",
                ));
                0
            }
        },
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.priority"),
                "expected an integer",
            ));
            0
        }
        None => 0,
    };
    let tags = match object.get("tags") {
        Some(Value::Array(items)) => {
            let mut tags = Vec::new();
            for (index, item) in items.iter().enumerate() {
                match item {
                    Value::String(value) if !value.trim().is_empty() => tags.push(value.clone()),
                    Value::String(_) => issues.push(ConfigIssue::new(
                        ConfigErrorCode::SkillConfigInvalid,
                        format!("{base_path}.tags[{index}]"),
                        "skill tag must not be empty",
                    )),
                    _ => issues.push(ConfigIssue::new(
                        ConfigErrorCode::ConfigFieldType,
                        format!("{base_path}.tags[{index}]"),
                        "expected a string tag",
                    )),
                }
            }
            tags
        }
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.tags"),
                "expected an array of tags",
            ));
            Vec::new()
        }
        None => Vec::new(),
    };
    let metadata = parse_map_field(object.get("metadata"), &format!("{base_path}.metadata"), &mut issues);
    let config = parse_map_field(object.get("config"), &format!("{base_path}.config"), &mut issues);
    if let Some(metadata) = object.get("metadata") {
        if let Err(error) = check_invariants(metadata, &format!("{base_path}.metadata")) {
            issues.extend(error.issues);
        }
    }
    if let Some(config) = object.get("config") {
        if let Err(error) = check_invariants(config, &format!("{base_path}.config")) {
            issues.extend(error.issues);
        }
    }

    match (id, name) {
        (Some(id), Some(name)) if issues.is_empty() => Ok(SkillEntry {
            id,
            name,
            description,
            path,
            enabled,
            priority,
            tags,
            metadata,
            config,
        }),
        _ => Err(ConfigError::from_issues(issues)),
    }
}

fn parse_skill_override(value: &Value, base_path: &str) -> Result<SkillOverride, ConfigError> {
    let mut issues = Vec::new();
    let Some(object) = value.as_object() else {
        return Err(ConfigError::single(
            ConfigErrorCode::ConfigFieldType,
            base_path,
            "expected a JSON object",
        ));
    };
    const ALLOWED: &[&str] = &[
        "name",
        "description",
        "path",
        "enabled",
        "priority",
        "tags",
        "metadata",
        "config",
    ];
    for key in object.keys() {
        if !ALLOWED.contains(&key.as_str()) {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldUnknown,
                format!("{base_path}.{key}"),
                "unknown skill override key",
            ));
        }
    }
    let mut overlay = SkillOverride::default();
    if let Some(value) = object.get("name") {
        match value {
            Value::String(text) if !text.trim().is_empty() => overlay.name = Some(text.clone()),
            Value::String(_) => issues.push(ConfigIssue::new(
                ConfigErrorCode::SkillConfigInvalid,
                format!("{base_path}.name"),
                "skill name must not be empty",
            )),
            _ => issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.name"),
                "expected a string",
            )),
        }
    }
    if let Some(value) = object.get("description") {
        match value {
            Value::String(text) => overlay.description = Some(text.clone()),
            _ => issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.description"),
                "expected a string",
            )),
        }
    }
    if let Some(value) = object.get("path") {
        match value {
            Value::String(text) if !text.trim().is_empty() => overlay.path = Some(text.clone()),
            Value::String(_) => issues.push(ConfigIssue::new(
                ConfigErrorCode::SkillConfigInvalid,
                format!("{base_path}.path"),
                "skill path must not be empty",
            )),
            _ => issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.path"),
                "expected a string",
            )),
        }
    }
    if let Some(value) = object.get("enabled") {
        match value {
            Value::Bool(flag) => overlay.enabled = Some(*flag),
            _ => issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.enabled"),
                "expected a boolean",
            )),
        }
    }
    if let Some(value) = object.get("priority") {
        match value {
            Value::Number(number) => match number.as_i64() {
                Some(priority) => overlay.priority = Some(priority),
                None => issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    format!("{base_path}.priority"),
                    "expected an integer",
                )),
            },
            _ => issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.priority"),
                "expected an integer",
            )),
        }
    }
    if let Some(value) = object.get("tags") {
        match value {
            Value::Array(items) => {
                let mut tags = Vec::new();
                let mut ok = true;
                for (index, item) in items.iter().enumerate() {
                    match item {
                        Value::String(text) if !text.trim().is_empty() => tags.push(text.clone()),
                        Value::String(_) => {
                            issues.push(ConfigIssue::new(
                                ConfigErrorCode::SkillConfigInvalid,
                                format!("{base_path}.tags[{index}]"),
                                "skill tag must not be empty",
                            ));
                            ok = false;
                        }
                        _ => {
                            issues.push(ConfigIssue::new(
                                ConfigErrorCode::ConfigFieldType,
                                format!("{base_path}.tags[{index}]"),
                                "expected a string tag",
                            ));
                            ok = false;
                        }
                    }
                }
                if ok {
                    overlay.tags = Some(tags);
                }
            }
            _ => issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                format!("{base_path}.tags"),
                "expected an array of tags",
            )),
        }
    }
    if object.contains_key("metadata") {
        overlay.metadata = Some(parse_map_field(
            object.get("metadata"),
            &format!("{base_path}.metadata"),
            &mut issues,
        ));
        if let Err(error) = check_invariants(
            object.get("metadata").unwrap_or(&Value::Null),
            &format!("{base_path}.metadata"),
        ) {
            issues.extend(error.issues);
        }
    }
    if object.contains_key("config") {
        overlay.config = Some(parse_map_field(
            object.get("config"),
            &format!("{base_path}.config"),
            &mut issues,
        ));
        if let Err(error) = check_invariants(
            object.get("config").unwrap_or(&Value::Null),
            &format!("{base_path}.config"),
        ) {
            issues.extend(error.issues);
        }
    }

    if issues.is_empty() {
        Ok(overlay)
    } else {
        Err(ConfigError::from_issues(issues))
    }
}

fn parse_map_field(
    value: Option<&Value>,
    path: &str,
    issues: &mut Vec<ConfigIssue>,
) -> Map<String, Value> {
    match value {
        Some(Value::Object(map)) => map.clone(),
        Some(_) => {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldType,
                path,
                "expected a JSON object",
            ));
            Map::new()
        }
        None => Map::new(),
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
