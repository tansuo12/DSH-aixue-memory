// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 个性化扩展点契约与可组合注册表。
//!
//! 内置 12 个交接包扩展点 + T-I16 新增的 `skill_catalog` 接入面；用户扩展通过
//! 稳定契约版本注册到扩展点，支持优先级组合、事务式批量注册与失败回退。

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::error::{ConfigError, ConfigErrorCode, ConfigIssue};
use crate::invariants::check_invariants;

/// 当前扩展契约版本。
pub const CURRENT_EXTENSION_CONTRACT_VERSION: u32 = 1;
pub const SUPPORTED_EXTENSION_VERSIONS: &[u32] = &[CURRENT_EXTENSION_CONTRACT_VERSION];

/// 扩展点描述。`contract_version` / `compatible_versions` 构成版本兼容策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtensionPoint {
    pub id: &'static str,
    pub title: &'static str,
    pub contract_version: u32,
    pub compatible_versions: &'static [u32],
    pub baseline_source: &'static str,
    pub description: &'static str,
}

const COMPAT_V1: &[u32] = SUPPORTED_EXTENSION_VERSIONS;

/// 扩展点清单：12 个交接包既有扩展点 + `skill_catalog`（T-I16 基线缺口补齐）。
pub const EXTENSION_POINTS: &[ExtensionPoint] = &[
    ExtensionPoint {
        id: "wake_source",
        title: "自定义唤醒来源 (ctx.daoMemory.setSource)",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-C01 §8.2.4 #1；dao-memory/src/service.ts:31-45,137-139",
        description: "宿主注册 DaoMemorySource：wake(step) 返回唤醒触发，maintain() 可选后台维护；置空清除。",
    },
    ExtensionPoint {
        id: "strategy",
        title: "策略预设 (strategy)",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-C01 §8.2.4 #2；dao-memory/src/strategy.ts:9-273",
        description: "performance/balanced/conservative/custom；显式配置字段始终优先于预设。",
    },
    ExtensionPoint {
        id: "embedding",
        title: "Embedding 配置与 Provider",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-C01 §8.2.4 #3；dao-memory/src/embedding.ts:10-348",
        description: "4 个 Provider；enabled=false 默认不发布服务、无网络 I/O；凭据仅走 env/credential 引用。",
    },
    ExtensionPoint {
        id: "scope",
        title: "Host-bound scope",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-C01 §8.2.4 #4；dao-memory/src/index.ts:625",
        description: "宿主机绑定 {tenantId, workspaceId, ownerId}；浏览器/MCP 工具参数不得覆盖。",
    },
    ExtensionPoint {
        id: "p2_runtime",
        title: "P2 运行时配置与状态",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-C01 §8.2.4 #5；dao-memory/src/p2-runtime.ts:35-141",
        description: "p2Enabled 默认关闭；启用后树/2C/注意力/梦沙盒/反馈/维护，状态由 p2StatePath 持久化。",
    },
    ExtensionPoint {
        id: "working_memory",
        title: "工作记忆配置与 consolidate",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-C01 §8.2.4 #6；dao-memory/src/working-memory.ts:164-230",
        description: "每 Session 文档；consolidate(sessionId) 封存/写 Summary/候选锚定。",
    },
    ExtensionPoint {
        id: "forgetting",
        title: "遗忘与后台维护配置",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-C01 §8.2.4 #7；dao-memory/src/forgetting-proposals.ts",
        description: "metabolismIntervalMs/forgetting* 配置；身份与关系移除需显式 consent。",
    },
    ExtensionPoint {
        id: "memory_admin",
        title: "别名/标签/记忆人工管理（Admin + Remote）",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-C01 §8.2.4 #8；dao-memory/src/admin.ts:809-1097",
        description: "commit/erase/listAliases/retireAlias/backfillAliases/listCandidates/confirmCandidate 等。",
    },
    ExtensionPoint {
        id: "persona_tool_preset",
        title: "persona / 工具预设",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-C01 §8.2.4 #9；dao-agent-bundle/cordis.patch.yml:40-82",
        description: "预设 id/order、persona prefix、工具清单、agent substrate；可由用户配置覆写。",
    },
    ExtensionPoint {
        id: "ui_settings_remote",
        title: "UI 设置字段与 Remote",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-C01 §8.2.4 #10；client-ui-dao-memory/src/index.ts:378-1032",
        description: "5 标签页、设置字段、8 语言、Remote 方法；浏览器不传 scope。",
    },
    ExtensionPoint {
        id: "tool_capability_guard",
        title: "工具开关与能力守卫",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-C01 §8.2.4 #11；dao-memory/src/capability.ts:17-36,138-152",
        description: "toolsEnabled/capabilityMode/capabilityDefaultActions/trace；授权仅进程内存。",
    },
    ExtensionPoint {
        id: "model_route",
        title: "抽取/整理模型路由",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-C01 §8.2.4 #12；dao-memory/src/index.ts:446-457,603-608",
        description: "任务对 → base 对 → 宿主默认；半配置不形成路由。",
    },
    ExtensionPoint {
        id: "skill_catalog",
        title: "Skill 配置接入面",
        contract_version: 1,
        compatible_versions: COMPAT_V1,
        baseline_source: "T-I16 新增（T-C01 §8.2.3 基线缺口）",
        description: "9 包侧声明式 skill 配置、严格 JSON 清单加载、覆写与失败回退；不重写宿主 skill 机制。",
    },
];

pub fn extension_points() -> &'static [ExtensionPoint] {
    EXTENSION_POINTS
}

pub fn extension_point(id: &str) -> Option<&'static ExtensionPoint> {
    EXTENSION_POINTS.iter().find(|point| point.id == id)
}

/// 配置文档中的扩展声明（`extensions` 数组元素）。
#[derive(Debug, Clone, PartialEq)]
pub struct ExtensionConfig {
    pub id: String,
    pub point: String,
    pub contract_version: u32,
    pub priority: i64,
    pub enabled: bool,
    pub config: Value,
}

impl ExtensionConfig {
    /// 严格解析扩展声明：未知键拒绝、扩展点必须存在、契约版本必须兼容、不变量不得旁路。
    pub fn from_value(value: &Value, base_path: &str) -> Result<Self, ConfigError> {
        let mut issues = Vec::new();
        let Some(object) = value.as_object() else {
            return Err(ConfigError::single(
                ConfigErrorCode::ConfigFieldType,
                base_path,
                "expected a JSON object",
            ));
        };
        const ALLOWED: &[&str] = &["id", "point", "contractVersion", "priority", "enabled", "config"];
        for key in object.keys() {
            if !ALLOWED.contains(&key.as_str()) {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldUnknown,
                    format!("{base_path}.{key}"),
                    "unknown extension configuration key",
                ));
            }
        }
        let id = match object.get("id") {
            Some(Value::String(value)) if valid_identifier(value) => Some(value.clone()),
            Some(Value::String(_)) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ExtensionConfigInvalid,
                    format!("{base_path}.id"),
                    "extension id must match [A-Za-z0-9][A-Za-z0-9._-]{0,127}",
                ));
                None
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
                    "required extension field is missing",
                ));
                None
            }
        };
        let point_name = match object.get("point") {
            Some(Value::String(value)) => {
                match extension_point(value) {
                    Some(_) => Some(value.clone()),
                    None => {
                        issues.push(ConfigIssue::new(
                            ConfigErrorCode::ExtensionPointUnknown,
                            format!("{base_path}.point"),
                            "unknown extension point",
                        ));
                        None
                    }
                }
            }
            Some(_) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    format!("{base_path}.point"),
                    "expected a string",
                ));
                None
            }
            None => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldRequired,
                    format!("{base_path}.point"),
                    "required extension field is missing",
                ));
                None
            }
        };
        let contract_version = match object.get("contractVersion") {
            Some(Value::Number(number)) => match number.as_u64() {
                Some(value) if value <= u32::MAX as u64 => value as u32,
                _ => {
                    issues.push(ConfigIssue::new(
                        ConfigErrorCode::ConfigFieldType,
                        format!("{base_path}.contractVersion"),
                        "expected a non-negative integer",
                    ));
                    CURRENT_EXTENSION_CONTRACT_VERSION
                }
            },
            Some(_) => {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ConfigFieldType,
                    format!("{base_path}.contractVersion"),
                    "expected an integer",
                ));
                CURRENT_EXTENSION_CONTRACT_VERSION
            }
            None => CURRENT_EXTENSION_CONTRACT_VERSION,
        };
        if let Some(point) = point_name.as_deref().and_then(extension_point) {
            if !point.compatible_versions.contains(&contract_version) {
                issues.push(ConfigIssue::new(
                    ConfigErrorCode::ExtensionVersionIncompatible,
                    format!("{base_path}.contractVersion"),
                    format!(
                        "extension contract version {contract_version} is incompatible with point {}",
                        point.id
                    ),
                ));
            }
        }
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
        let config = object.get("config").cloned().unwrap_or_else(|| json!({}));
        if let Err(error) = check_invariants(&config, &format!("{base_path}.config")) {
            issues.extend(error.issues);
        }

        match (id, point_name) {
            (Some(id), Some(point)) if issues.is_empty() => Ok(Self {
                id,
                point,
                contract_version,
                priority,
                enabled,
                config,
            }),
            _ => Err(ConfigError::from_issues(issues)),
        }
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        map.insert("id".to_string(), Value::String(self.id.clone()));
        map.insert("point".to_string(), Value::String(self.point.clone()));
        map.insert("contractVersion".to_string(), json!(self.contract_version));
        map.insert("priority".to_string(), json!(self.priority));
        map.insert("enabled".to_string(), Value::Bool(self.enabled));
        map.insert("config".to_string(), self.config.clone());
        Value::Object(map)
    }
}

/// 扩展条目元数据（注册表返回与文档展示用）。
#[derive(Debug, Clone, PartialEq)]
pub struct ExtensionEntry {
    pub id: String,
    pub point: String,
    pub contract_version: u32,
    pub priority: i64,
    pub enabled: bool,
    pub config: Value,
}

impl From<&ExtensionConfig> for ExtensionEntry {
    fn from(value: &ExtensionConfig) -> Self {
        Self {
            id: value.id.clone(),
            point: value.point.clone(),
            contract_version: value.contract_version,
            priority: value.priority,
            enabled: value.enabled,
            config: value.config.clone(),
        }
    }
}

/// 可注册扩展处理器。默认校验只做不变量检查；处理器可自定义配置校验与组合执行。
pub trait Extension: Send + Sync {
    fn entry(&self) -> ExtensionEntry;

    fn validate(&self, config: &Value) -> Result<(), ConfigError> {
        check_invariants(config, "extensions.config")
    }

    /// 在所属扩展点的组合流水线中处理输入；默认原样透传。
    fn apply(&self, input: &Value) -> Result<Value, ConfigError> {
        Ok(input.clone())
    }
}

/// 仅承载配置声明的扩展（从配置文档加载的条目）。
#[derive(Debug, Clone)]
pub struct DeclarativeExtension {
    config: ExtensionConfig,
}

impl DeclarativeExtension {
    pub fn new(config: ExtensionConfig) -> Self {
        Self { config }
    }
}

impl Extension for DeclarativeExtension {
    fn entry(&self) -> ExtensionEntry {
        ExtensionEntry::from(&self.config)
    }

    fn validate(&self, config: &Value) -> Result<(), ConfigError> {
        check_invariants(config, &format!("extensions.{}.config", self.config.id))
    }
}

struct Registered {
    entry: ExtensionEntry,
    handler: Arc<dyn Extension>,
}

/// 扩展注册表：同一点内按 `(priority, id)` 确定性排序组合，失败不产生部分注册。
#[derive(Default)]
pub struct ExtensionRegistry {
    entries: BTreeMap<(String, String), Registered>,
    rejected_count: u64,
}

impl ExtensionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn rejected_count(&self) -> u64 {
        self.rejected_count
    }

    pub fn get(&self, point: &str, id: &str) -> Option<&ExtensionEntry> {
        self.entries
            .get(&(point.to_string(), id.to_string()))
            .map(|registered| &registered.entry)
    }

    /// 注册单个扩展；任何校验失败均不修改注册表。
    pub fn register(&mut self, extension: Box<dyn Extension>) -> Result<(), ConfigError> {
        let handler: Arc<dyn Extension> = Arc::from(extension);
        let entry = handler.entry();
        match validate_registration(&entry, handler.as_ref(), &self.entries) {
            Ok(()) => {
                self.entries.insert(
                    (entry.point.clone(), entry.id.clone()),
                    Registered { entry, handler },
                );
                Ok(())
            }
            Err(error) => {
                self.rejected_count += 1;
                Err(error)
            }
        }
    }

    /// 事务式批量注册：先全量校验，全部通过后再一次性提交。
    pub fn register_batch(
        &mut self,
        extensions: Vec<Box<dyn Extension>>,
    ) -> Result<(), ConfigError> {
        let mut staged: Vec<(ExtensionEntry, Arc<dyn Extension>)> = Vec::new();
        let mut staged_keys: BTreeMap<(String, String), ()> = BTreeMap::new();
        for extension in extensions {
            let handler: Arc<dyn Extension> = Arc::from(extension);
            let entry = handler.entry();
            let key = (entry.point.clone(), entry.id.clone());
            if let Err(error) = validate_registration(&entry, handler.as_ref(), &self.entries) {
                self.rejected_count += 1;
                return Err(error);
            }
            if staged_keys.contains_key(&key) {
                self.rejected_count += 1;
                return Err(ConfigError::single(
                    ConfigErrorCode::ExtensionAlreadyRegistered,
                    format!("extensions.{}.{}", entry.point, entry.id),
                    "duplicate extension id in batch",
                ));
            }
            staged_keys.insert(key, ());
            staged.push((entry, handler));
        }
        for (entry, handler) in staged {
            self.entries.insert(
                (entry.point.clone(), entry.id.clone()),
                Registered { entry, handler },
            );
        }
        Ok(())
    }

    /// 从配置声明批量注册（事务式）。
    pub fn register_configs(&mut self, configs: &[ExtensionConfig]) -> Result<(), ConfigError> {
        let extensions: Vec<Box<dyn Extension>> = configs
            .iter()
            .cloned()
            .map(|config| Box::new(DeclarativeExtension::new(config)) as Box<dyn Extension>)
            .collect();
        self.register_batch(extensions)
    }

    pub fn unregister(&mut self, point: &str, id: &str) -> bool {
        self.entries
            .remove(&(point.to_string(), id.to_string()))
            .is_some()
    }

    /// 该扩展点下全部已注册条目，按 `(priority, id)` 排序。
    pub fn extensions_for(&self, point: &str) -> Vec<&ExtensionEntry> {
        let mut list: Vec<&ExtensionEntry> = self
            .entries
            .values()
            .filter(|registered| registered.entry.point == point)
            .map(|registered| &registered.entry)
            .collect();
        list.sort_by(|left, right| {
            left.priority
                .cmp(&right.priority)
                .then_with(|| left.id.cmp(&right.id))
        });
        list
    }

    /// 启用中的扩展按 `(priority, id)` 顺序串联执行。
    pub fn compose(&self, point: &str, input: &Value) -> Result<Value, ConfigError> {
        if extension_point(point).is_none() {
            return Err(ConfigError::single(
                ConfigErrorCode::ExtensionPointUnknown,
                format!("extensions.{point}"),
                "unknown extension point",
            ));
        }
        let mut ordered: Vec<&Registered> = self
            .entries
            .values()
            .filter(|registered| registered.entry.point == point && registered.entry.enabled)
            .collect();
        ordered.sort_by(|left, right| {
            left.entry
                .priority
                .cmp(&right.entry.priority)
                .then_with(|| left.entry.id.cmp(&right.entry.id))
        });
        let mut current = input.clone();
        for registered in ordered {
            current = registered.handler.apply(&current)?;
        }
        Ok(current)
    }
}

fn validate_registration(
    entry: &ExtensionEntry,
    handler: &dyn Extension,
    existing: &BTreeMap<(String, String), Registered>,
) -> Result<(), ConfigError> {
    let path = format!("extensions.{}.{}", entry.point, entry.id);
    if !valid_identifier(&entry.id) {
        return Err(ConfigError::single(
            ConfigErrorCode::ExtensionConfigInvalid,
            format!("{path}.id"),
            "extension id must match [A-Za-z0-9][A-Za-z0-9._-]{0,127}",
        ));
    }
    let Some(point) = extension_point(&entry.point) else {
        return Err(ConfigError::single(
            ConfigErrorCode::ExtensionPointUnknown,
            format!("{path}.point"),
            "unknown extension point",
        ));
    };
    if !point.compatible_versions.contains(&entry.contract_version) {
        return Err(ConfigError::single(
            ConfigErrorCode::ExtensionVersionIncompatible,
            format!("{path}.contractVersion"),
            format!(
                "extension contract version {} is incompatible with point {}",
                entry.contract_version, point.id
            ),
        ));
    }
    if existing.contains_key(&(entry.point.clone(), entry.id.clone())) {
        return Err(ConfigError::single(
            ConfigErrorCode::ExtensionAlreadyRegistered,
            path,
            "extension id is already registered for this point",
        ));
    }
    check_invariants(&entry.config, &format!("{path}.config"))?;
    handler.validate(&entry.config)?;
    Ok(())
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
