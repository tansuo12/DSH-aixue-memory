// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 统一配置文档：严格 JSON 加载、格式版本识别与迁移、插件 schema 校验、扩展配置装配。
//!
//! 当前格式版本 `configVersion = 1`；v0 提供两条兼容迁移路径（旧扁平 dao-memory 配置、
//! 无版本号包装结构）。迁移是确定性纯变换，不接受 v1 以上未知版本。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::embedding::{CredentialResolver, EmbeddingEnv, ResolvedEmbeddingConfig, resolve_embedding};
use crate::error::{ConfigError, ConfigErrorCode, ConfigIssue};
use crate::extensions::{ExtensionConfig, ExtensionRegistry};
use crate::json::parse_strict_json;
use crate::persona::{PersonaConfig, PersonaRegistry};
use crate::plugins::plugin_fields;
use crate::redact::redact_value;
use crate::schema::validate_object;
use crate::skills::{SkillCatalog, SkillConfig, SkillLoadOutcome, load_skill_catalog};
use crate::strategy::apply_strategy_preset;

/// 当前统一配置格式版本。
pub const CONFIG_FORMAT_VERSION: u32 = 1;

/// 插件挂载别名 → 规范包名。
const PLUGIN_ALIASES: &[(&str, &str)] = &[("dao-memory-ui", "client-ui-dao-memory")];

/// 迁移记录：从哪个版本到哪个版本、是否发生迁移、执行的步骤。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationReport {
    pub from_version: u32,
    pub to_version: u32,
    pub migrated: bool,
    pub steps: Vec<String>,
}

impl MigrationReport {
    pub fn identity(version: u32) -> Self {
        Self {
            from_version: version,
            to_version: version,
            migrated: false,
            steps: Vec::new(),
        }
    }
}

/// 一个通过 schema 校验并应用默认值/策略预设的插件配置。
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedPluginConfig {
    pub plugin: String,
    values: Map<String, Value>,
}

impl ResolvedPluginConfig {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    pub fn as_map(&self) -> &Map<String, Value> {
        &self.values
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.values.get(key).and_then(Value::as_bool)
    }

    pub fn get_i64(&self, key: &str) -> Option<i64> {
        self.values.get(key).and_then(Value::as_i64)
    }

    pub fn get_f64(&self, key: &str) -> Option<f64> {
        self.values.get(key).and_then(Value::as_f64)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.values.get(key).and_then(Value::as_str)
    }

    /// 返回配置中的 host-bound scope（若存在）。缺失的键/类型已由 schema 拒绝。
    pub fn scope(&self) -> Option<MemoryScope> {
        let value = self.values.get("scope")?;
        MemoryScope::from_value(value).ok()
    }

    /// 解析本插件配置中的 `embedding`（缺省按空对象处理，符合 TS `config.embedding ?? {}`）。
    pub fn resolve_embedding(
        &self,
        env: &EmbeddingEnv,
        credentials: Option<&dyn CredentialResolver>,
    ) -> Result<ResolvedEmbeddingConfig, ConfigError> {
        let raw = self
            .values
            .get("embedding")
            .cloned()
            .unwrap_or_else(|| json!({}));
        resolve_embedding(&raw, env, credentials, &format!("plugins.{}.embedding", self.plugin))
    }

    pub fn to_json(&self) -> Value {
        Value::Object(self.values.clone())
    }
}

/// 宿主机绑定的三元 scope。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryScope {
    pub tenant_id: String,
    pub workspace_id: String,
    pub owner_id: String,
}

impl MemoryScope {
    pub fn from_value(value: &Value) -> Result<Self, ConfigError> {
        let Some(object) = value.as_object() else {
            return Err(ConfigError::single(
                ConfigErrorCode::ConfigFieldType,
                "scope",
                "expected a JSON object",
            ));
        };
        let read = |key: &str, path: &str| -> Result<String, ConfigError> {
            match object.get(key) {
                Some(Value::String(value)) => Ok(value.clone()),
                Some(_) => Err(ConfigError::single(
                    ConfigErrorCode::ConfigFieldType,
                    path,
                    "expected a string",
                )),
                None => Err(ConfigError::single(
                    ConfigErrorCode::ConfigFieldRequired,
                    path,
                    "required scope field is missing",
                )),
            }
        };
        Ok(Self {
            tenant_id: read("tenantId", "scope.tenantId")?,
            workspace_id: read("workspaceId", "scope.workspaceId")?,
            owner_id: read("ownerId", "scope.ownerId")?,
        })
    }
}

/// 校验后的完整配置文档。
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedConfigDocument {
    pub version: u32,
    pub plugins: BTreeMap<String, ResolvedPluginConfig>,
    pub persona: Option<PersonaConfig>,
    pub skills: SkillConfig,
    pub extensions: Vec<ExtensionConfig>,
}

impl ResolvedConfigDocument {
    pub fn plugin(&self, plugin: &str) -> Option<&ResolvedPluginConfig> {
        self.plugins.get(plugin)
    }

    pub fn dao_memory(&self) -> Option<&ResolvedPluginConfig> {
        self.plugins.get("dao-memory")
    }

    /// 解析指定插件的 embedding 配置；插件未配置时返回 `None`。
    pub fn resolved_embedding(
        &self,
        plugin: &str,
        env: &EmbeddingEnv,
        credentials: Option<&dyn CredentialResolver>,
    ) -> Result<Option<ResolvedEmbeddingConfig>, ConfigError> {
        match self.plugins.get(plugin) {
            Some(config) => config.resolve_embedding(env, credentials).map(Some),
            None => Ok(None),
        }
    }

    pub fn load_skills(&self) -> Result<SkillLoadOutcome, ConfigError> {
        load_skill_catalog(&self.skills)
    }

    pub fn build_extension_registry(&self) -> Result<ExtensionRegistry, ConfigError> {
        let mut registry = ExtensionRegistry::new();
        registry.register_configs(&self.extensions)?;
        Ok(registry)
    }

    /// 生成事务式 persona 注册表（若文档含 persona）。
    pub fn persona_registry(&self) -> PersonaRegistry {
        let mut registry = PersonaRegistry::new();
        if let Some(persona) = &self.persona {
            registry.set(persona.clone());
        }
        registry
    }

    pub fn skill_catalog(&self) -> Result<SkillCatalog, ConfigError> {
        Ok(self.load_skills()?.catalog)
    }

    pub fn to_json(&self) -> Value {
        let mut document = Map::new();
        document.insert("configVersion".to_string(), json!(self.version));
        let mut plugins = Map::new();
        for (name, config) in &self.plugins {
            plugins.insert(name.clone(), config.to_json());
        }
        document.insert("plugins".to_string(), Value::Object(plugins));
        if let Some(persona) = &self.persona {
            document.insert("persona".to_string(), persona.to_json());
        }
        document.insert("skills".to_string(), self.skills.to_json());
        document.insert(
            "extensions".to_string(),
            Value::Array(self.extensions.iter().map(ExtensionConfig::to_json).collect()),
        );
        Value::Object(document)
    }

    /// 日志/导出脱敏视图：凭据键替换为 `[REDACTED]`。
    pub fn redacted_json(&self) -> Value {
        redact_value(&self.to_json())
    }
}

/// 加载结果：配置文档 + 迁移报告。
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedConfig {
    pub document: ResolvedConfigDocument,
    pub migration: MigrationReport,
}

impl LoadedConfig {
    pub fn plugin(&self, plugin: &str) -> Option<&ResolvedPluginConfig> {
        self.document.plugin(plugin)
    }
}

/// 从一个值识别并迁移到当前格式版本（纯函数，幂等）。
pub fn migrate_document(value: &Value) -> Result<(Value, MigrationReport), ConfigError> {
    let Some(object) = value.as_object() else {
        return Err(ConfigError::single(
            ConfigErrorCode::ConfigRootType,
            "$",
            "configuration root must be a JSON object",
        ));
    };

    if let Some(version_value) = object.get("configVersion") {
        let Some(version) = version_value.as_u64() else {
            return Err(ConfigError::single(
                ConfigErrorCode::ConfigVersionInvalid,
                "configVersion",
                "configVersion must be a non-negative integer",
            ));
        };
        if version > CONFIG_FORMAT_VERSION as u64 {
            return Err(ConfigError::single(
                ConfigErrorCode::ConfigVersionUnsupported,
                "configVersion",
                format!(
                    "unsupported configVersion; supported versions are 0..={CONFIG_FORMAT_VERSION}"
                ),
            ));
        }
        match version {
            0 => migrate_v0_flat(object).map(|migrated| {
                (
                    migrated,
                    MigrationReport {
                        from_version: 0,
                        to_version: CONFIG_FORMAT_VERSION,
                        migrated: true,
                        steps: vec![
                            "v0-flat: wrap top-level keys under plugins.dao-memory".to_string(),
                            "v0-flat: set configVersion=1".to_string(),
                        ],
                    },
                )
            }),
            1 => Ok((value.clone(), MigrationReport::identity(1))),
            _ => Err(ConfigError::single(
                ConfigErrorCode::ConfigVersionUnsupported,
                "configVersion",
                "unsupported configVersion",
            )),
        }
    } else if object.is_empty() || has_wrapper_key(object) {
        let mut migrated = object.clone();
        migrated.insert(
            "configVersion".to_string(),
            Value::Number(CONFIG_FORMAT_VERSION.into()),
        );
        Ok((
            Value::Object(migrated),
            MigrationReport {
                from_version: 0,
                to_version: CONFIG_FORMAT_VERSION,
                migrated: true,
                steps: vec!["v0-unversioned-wrapper: set configVersion=1".to_string()],
            },
        ))
    } else {
        migrate_v0_flat(object).map(|migrated| {
            (
                migrated,
                MigrationReport {
                    from_version: 0,
                    to_version: CONFIG_FORMAT_VERSION,
                    migrated: true,
                    steps: vec![
                        "v0-legacy-flat: wrap top-level keys under plugins.dao-memory".to_string(),
                        "v0-legacy-flat: set configVersion=1".to_string(),
                    ],
                },
            )
        })
    }
}

fn has_wrapper_key(object: &Map<String, Value>) -> bool {
    ["plugins", "persona", "skills", "extensions"]
        .iter()
        .any(|key| object.contains_key(*key))
}

fn migrate_v0_flat(object: &Map<String, Value>) -> Result<Value, ConfigError> {
    if has_wrapper_key(object) {
        return Err(ConfigError::single(
            ConfigErrorCode::ConfigMigrationFailed,
            "configVersion",
            "v0 flat configuration must not contain v1 wrapper sections",
        ));
    }
    let mut flat = Map::new();
    for (key, value) in object {
        if key != "configVersion" {
            flat.insert(key.clone(), value.clone());
        }
    }
    let mut plugins = Map::new();
    plugins.insert("dao-memory".to_string(), Value::Object(flat));
    let mut migrated = Map::new();
    migrated.insert(
        "configVersion".to_string(),
        Value::Number(CONFIG_FORMAT_VERSION.into()),
    );
    migrated.insert("plugins".to_string(), Value::Object(plugins));
    Ok(Value::Object(migrated))
}

/// 严格解析 JSON 文本后加载、迁移并校验。
pub fn load_config_str(input: &str) -> Result<LoadedConfig, ConfigError> {
    let value = parse_strict_json(input)?;
    load_config_value(value)
}

/// 从严格 JSON 文件加载（无 YAML/JS 求值）。
pub fn load_config_file(path: &Path) -> Result<LoadedConfig, ConfigError> {
    let text = std::fs::read_to_string(path).map_err(|_| {
        ConfigError::single(
            ConfigErrorCode::ConfigParseError,
            "$",
            "configuration file could not be read",
        )
    })?;
    load_config_str(&text)
}

/// 加载已经解析的 JSON 值：迁移 → 顶层/插件/persona/skill/扩展校验。
pub fn load_config_value(value: Value) -> Result<LoadedConfig, ConfigError> {
    let (migrated_value, migration) = migrate_document(&value)?;
    let Some(root) = migrated_value.as_object() else {
        return Err(ConfigError::single(
            ConfigErrorCode::ConfigRootType,
            "$",
            "configuration root must be a JSON object",
        ));
    };

    let mut issues: Vec<ConfigIssue> = Vec::new();
    const TOP_LEVEL: &[&str] = &["configVersion", "plugins", "persona", "skills", "extensions"];
    for key in root.keys() {
        if !TOP_LEVEL.contains(&key.as_str()) {
            issues.push(ConfigIssue::new(
                ConfigErrorCode::ConfigFieldUnknown,
                key,
                "unknown top-level configuration key",
            ));
        }
    }

    let mut plugins = BTreeMap::new();
    match root.get("plugins") {
        Some(Value::Object(plugin_map)) => {
            let mut seen_canonical: BTreeSet<String> = BTreeSet::new();
            for (raw_key, raw_value) in plugin_map {
                let canonical = normalize_plugin_id(raw_key);
                let base_path = format!("plugins.{canonical}");
                let Some((fields, nested)) = plugin_fields(canonical) else {
                    issues.push(ConfigIssue::new(
                        ConfigErrorCode::ConfigPluginUnknown,
                        format!("plugins.{raw_key}"),
                        "unknown plugin configuration id",
                    ));
                    continue;
                };
                if !seen_canonical.insert(canonical.to_string()) {
                    issues.push(ConfigIssue::new(
                        ConfigErrorCode::ConfigFieldUnknown,
                        format!("plugins.{raw_key}"),
                        "duplicate plugin configuration (alias conflicts with canonical id)",
                    ));
                    continue;
                }
                let mut plugin_issues = Vec::new();
                let mut resolved =
                    validate_object(fields, nested, raw_value, &base_path, &mut plugin_issues);

                if let Some(embedding) = resolved.get("embedding").and_then(Value::as_object) {
                    if let Err(error) = crate::embedding::validate_embedding_resolved_map(
                        embedding,
                        &format!("{base_path}.embedding"),
                    ) {
                        plugin_issues.extend(error.issues);
                    }
                }

                if canonical == "dao-memory" && plugin_issues.is_empty() {
                    let explicit: BTreeSet<String> = raw_value
                        .as_object()
                        .map(|object| object.keys().cloned().collect())
                        .unwrap_or_default();
                    let strategy = resolved
                        .get("strategy")
                        .and_then(Value::as_str)
                        .unwrap_or("balanced")
                        .to_string();
                    apply_strategy_preset(&mut resolved, &strategy, &explicit);

                    let mut recheck_issues = Vec::new();
                    let rechecked = validate_object(
                        fields,
                        nested,
                        &Value::Object(resolved.clone()),
                        &base_path,
                        &mut recheck_issues,
                    );
                    if recheck_issues.is_empty() {
                        resolved = rechecked;
                    } else {
                        plugin_issues.extend(recheck_issues);
                    }

                    if plugin_issues.is_empty()
                        && resolved.get("toolsEnabled").and_then(Value::as_bool) == Some(true)
                        && !resolved.contains_key("scope")
                    {
                        plugin_issues.push(ConfigIssue::new(
                            ConfigErrorCode::ConfigFieldRequired,
                            format!("{base_path}.scope"),
                            "scope is required when toolsEnabled is true",
                        ));
                    }
                }

                if plugin_issues.is_empty() {
                    plugins.insert(
                        canonical.to_string(),
                        ResolvedPluginConfig {
                            plugin: canonical.to_string(),
                            values: resolved,
                        },
                    );
                } else {
                    issues.extend(plugin_issues);
                }
            }
        }
        Some(_) => issues.push(ConfigIssue::new(
            ConfigErrorCode::ConfigFieldType,
            "plugins",
            "expected a JSON object keyed by plugin id",
        )),
        None => {}
    }

    let persona = match root.get("persona") {
        Some(value) => match PersonaConfig::from_value(value, "persona") {
            Ok(persona) => Some(persona),
            Err(error) => {
                issues.extend(error.issues);
                None
            }
        },
        None => None,
    };

    let skills = match root.get("skills") {
        Some(value) => match SkillConfig::from_value(value, "skills") {
            Ok(skills) => skills,
            Err(error) => {
                issues.extend(error.issues);
                SkillConfig::default()
            }
        },
        None => SkillConfig::default(),
    };

    let mut extensions = Vec::new();
    let mut extension_keys: BTreeSet<(String, String)> = BTreeSet::new();
    match root.get("extensions") {
        Some(Value::Array(items)) => {
            for (index, item) in items.iter().enumerate() {
                match ExtensionConfig::from_value(item, &format!("extensions[{index}]")) {
                    Ok(config) => {
                        let key = (config.point.clone(), config.id.clone());
                        if !extension_keys.insert(key) {
                            issues.push(ConfigIssue::new(
                                ConfigErrorCode::ExtensionAlreadyRegistered,
                                format!("extensions[{index}]"),
                                "duplicate extension id for the same extension point",
                            ));
                        } else {
                            extensions.push(config);
                        }
                    }
                    Err(error) => issues.extend(error.issues),
                }
            }
        }
        Some(_) => issues.push(ConfigIssue::new(
            ConfigErrorCode::ConfigFieldType,
            "extensions",
            "expected an array of extension declarations",
        )),
        None => {}
    }

    if !issues.is_empty() {
        return Err(ConfigError::from_issues(issues));
    }

    Ok(LoadedConfig {
        document: ResolvedConfigDocument {
            version: CONFIG_FORMAT_VERSION,
            plugins,
            persona,
            skills,
            extensions,
        },
        migration,
    })
}

/// 把挂载别名归一为规范包名（如 `dao-memory-ui` → `client-ui-dao-memory`）。
pub fn canonical_plugin_id(raw: &str) -> &str {
    PLUGIN_ALIASES
        .iter()
        .find(|(alias, _)| *alias == raw)
        .map(|(_, canonical)| *canonical)
        .unwrap_or(raw)
}

fn normalize_plugin_id(raw: &str) -> &str {
    canonical_plugin_id(raw)
}
