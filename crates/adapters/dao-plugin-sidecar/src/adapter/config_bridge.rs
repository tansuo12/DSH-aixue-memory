// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 配置桥：T-I16 严格 JSON 配置加载 + `client-ui-dao-memory` 4 个配置键。
//!
//! 桥接产物可重新被 `dao-config` / `dao-plugin-sidecar` / `dao-standalone` 加载；
//! 不解析 YAML/JS，不改写既有配置语义，不引入新稳定错误码。

use std::ffi::OsString;
use std::path::Path;

use dao_config::document::{
    LoadedConfig, ResolvedConfigDocument, ResolvedPluginConfig, load_config_file, load_config_str,
    load_config_value,
};
use dao_config::error::{ConfigError, ConfigErrorCode};
use serde_json::{Map, Value, json};

use crate::config::SidecarConfig;

/// UI 宿主配置插件规范名（别名 `dao-memory-ui` 由 `dao-config` 归一）。
pub const UI_PLUGIN_NAME: &str = "client-ui-dao-memory";

/// 4 个宿主配置键（默认值以 T-C01 §5.5 为唯一权威）。
pub const MAX_CANDIDATES_KEY: &str = "maxCandidates";
pub const MAX_MEMORIES_KEY: &str = "maxMemories";
pub const MAX_BACKFILL_FACETS_KEY: &str = "maxBackfillFacets";
pub const REVIEW_ALERT_THRESHOLD_KEY: &str = "reviewAlertThreshold";

/// `client-ui-dao-memory` 4 个正整数上限（默认 20 / 500 / 20 / 5）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelLimits {
    pub max_candidates: u32,
    pub max_memories: u32,
    pub max_backfill_facets: u32,
    pub review_alert_threshold: u32,
}

impl Default for PanelLimits {
    fn default() -> Self {
        Self {
            max_candidates: 20,
            max_memories: 500,
            max_backfill_facets: 20,
            review_alert_threshold: 5,
        }
    }
}

impl PanelLimits {
    /// 从已解析配置文档读取 4 个键；插件缺省时取默认值，显式非正整数拒绝。
    pub fn from_document(document: &ResolvedConfigDocument) -> Result<Self, ConfigError> {
        let plugin = document.plugin(UI_PLUGIN_NAME);
        let defaults = Self::default();
        Ok(Self {
            max_candidates: read_limit(plugin, MAX_CANDIDATES_KEY, defaults.max_candidates)?,
            max_memories: read_limit(plugin, MAX_MEMORIES_KEY, defaults.max_memories)?,
            max_backfill_facets: read_limit(
                plugin,
                MAX_BACKFILL_FACETS_KEY,
                defaults.max_backfill_facets,
            )?,
            review_alert_threshold: read_limit(
                plugin,
                REVIEW_ALERT_THRESHOLD_KEY,
                defaults.review_alert_threshold,
            )?,
        })
    }

    pub fn to_json(&self) -> Value {
        json!({
            MAX_CANDIDATES_KEY: self.max_candidates,
            MAX_MEMORIES_KEY: self.max_memories,
            MAX_BACKFILL_FACETS_KEY: self.max_backfill_facets,
            REVIEW_ALERT_THRESHOLD_KEY: self.review_alert_threshold,
        })
    }
}

fn read_limit(
    plugin: Option<&ResolvedPluginConfig>,
    key: &str,
    default: u32,
) -> Result<u32, ConfigError> {
    let path = format!("plugins.{UI_PLUGIN_NAME}.{key}");
    match plugin.and_then(|config| config.get(key)) {
        None => Ok(default),
        Some(Value::Number(number)) => number
            .as_i64()
            .filter(|value| *value >= 1 && *value <= i64::from(u32::MAX))
            .map(|value| value as u32)
            .ok_or_else(|| {
                ConfigError::single(
                    ConfigErrorCode::ConfigFieldRange,
                    path.clone(),
                    "must be a positive integer",
                )
            }),
        Some(_) => Err(ConfigError::single(
            ConfigErrorCode::ConfigFieldType,
            path,
            "expected an integer",
        )),
    }
}

/// 配置桥结果：已解析文档 + 4 键上限 + 规范化严格 JSON。
#[derive(Debug, Clone)]
pub struct BridgedConfig {
    pub loaded: LoadedConfig,
    pub panel_limits: PanelLimits,
    normalized: Value,
}

impl BridgedConfig {
    /// 从严格 JSON 文件加载（拒绝 YAML/JS/注释/尾逗号，由 `dao-config` 执行）。
    pub fn from_file(path: &Path) -> Result<Self, ConfigError> {
        let loaded = load_config_file(path)?;
        Self::from_loaded(loaded)
    }

    /// 从严格 JSON 文本加载。
    pub fn from_str(input: &str) -> Result<Self, ConfigError> {
        let loaded = load_config_str(input)?;
        Self::from_loaded(loaded)
    }

    /// 从严格 JSON 值加载。
    pub fn from_value(value: Value) -> Result<Self, ConfigError> {
        let loaded = load_config_value(value)?;
        Self::from_loaded(loaded)
    }

    fn from_loaded(loaded: LoadedConfig) -> Result<Self, ConfigError> {
        let panel_limits = PanelLimits::from_document(&loaded.document)?;
        let mut normalized = loaded.document.to_json();
        let plugins = normalized
            .as_object_mut()
            .and_then(|object| object.get_mut("plugins"))
            .and_then(Value::as_object_mut)
            .ok_or_else(|| {
                ConfigError::single(
                    ConfigErrorCode::ConfigRootType,
                    "plugins",
                    "expected a plugins object",
                )
            })?;
        let entry = plugins
            .entry(UI_PLUGIN_NAME.to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(object) = entry.as_object_mut() {
            object.insert(
                MAX_CANDIDATES_KEY.to_owned(),
                Value::from(panel_limits.max_candidates),
            );
            object.insert(
                MAX_MEMORIES_KEY.to_owned(),
                Value::from(panel_limits.max_memories),
            );
            object.insert(
                MAX_BACKFILL_FACETS_KEY.to_owned(),
                Value::from(panel_limits.max_backfill_facets),
            );
            object.insert(
                REVIEW_ALERT_THRESHOLD_KEY.to_owned(),
                Value::from(panel_limits.review_alert_threshold),
            );
        }
        // 自检：规范化产物必须能被严格加载器重新加载。
        let _ = load_config_value(normalized.clone())?;
        Ok(Self {
            loaded,
            panel_limits,
            normalized,
        })
    }

    pub fn document(&self) -> &ResolvedConfigDocument {
        &self.loaded.document
    }

    pub fn migration(&self) -> &dao_config::document::MigrationReport {
        &self.loaded.migration
    }

    /// 规范化严格 JSON 值（含 `client-ui-dao-memory` 4 键默认值）。
    pub fn strict_json(&self) -> &Value {
        &self.normalized
    }

    /// 规范化严格 JSON 文本。
    pub fn strict_json_string(&self) -> Result<String, ConfigError> {
        serde_json::to_string_pretty(&self.normalized).map_err(|_| {
            ConfigError::single(
                ConfigErrorCode::ConfigParseError,
                "$",
                "failed to serialize normalized configuration",
            )
        })
    }

    /// 写入规范化严格 JSON 文件（Unix 权限 `0600`），供 sidecar/standalone 加载。
    pub fn write_strict_json(&self, path: &Path) -> Result<(), std::io::Error> {
        let bytes = serde_json::to_vec_pretty(&self.normalized)
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "serialize failed"))?;
        let mut options = std::fs::OpenOptions::new();
        options.create(true).truncate(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        use std::io::Write;
        let mut file = options.open(path)?;
        file.write_all(&bytes)?;
        file.write_all(b"\n")?;
        file.flush()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
}

/// 把 `SidecarConfig` 映射为 `dao-plugin-sidecar` CLI 参数（单一来源，避免重复实现解析）。
pub fn sidecar_args(config: &SidecarConfig) -> Vec<OsString> {
    let mut args = Vec::new();
    let push = |args: &mut Vec<OsString>, flag: &str, value: &str| {
        args.push(OsString::from(flag));
        args.push(OsString::from(value));
    };
    if let Some(path) = &config.memory_config_path {
        args.push(OsString::from("--config"));
        args.push(path.as_os_str().to_os_string());
    }
    push(&mut args, "--transport", config.transport.as_str());
    if let Some(socket) = &config.socket_path {
        args.push(OsString::from("--socket"));
        args.push(socket.as_os_str().to_os_string());
    }
    push(&mut args, "--listen", &config.tcp_listen);
    if let Some(token) = &config.token_file {
        args.push(OsString::from("--token-file"));
        args.push(token.as_os_str().to_os_string());
    }
    args.push(OsString::from("--lock-file"));
    args.push(config.lock_file.as_os_str().to_os_string());
    if let Some(ledger) = &config.ledger_path {
        args.push(OsString::from("--ledger"));
        args.push(ledger.as_os_str().to_os_string());
    }
    push(&mut args, "--queue-capacity", &config.queue_capacity.to_string());
    push(&mut args, "--max-connections", &config.max_connections.to_string());
    push(&mut args, "--max-request-bytes", &config.max_request_bytes.to_string());
    push(&mut args, "--max-response-bytes", &config.max_response_bytes.to_string());
    push(&mut args, "--timeout-ms", &config.request_timeout_ms.to_string());
    push(&mut args, "--graceful-timeout-ms", &config.graceful_timeout_ms.to_string());
    push(&mut args, "--parent-poll-ms", &config.parent_poll_ms.to_string());
    if let Some(idle) = config.idle_timeout_ms {
        push(&mut args, "--idle-timeout-ms", &idle.to_string());
    }
    if config.watch_stdin {
        args.push(OsString::from("--watch-stdin"));
    }
    if let Some(pid) = config.parent_pid {
        push(&mut args, "--parent-pid", &pid.to_string());
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_contract() {
        let limits = PanelLimits::default();
        assert_eq!(limits.max_candidates, 20);
        assert_eq!(limits.max_memories, 500);
        assert_eq!(limits.max_backfill_facets, 20);
        assert_eq!(limits.review_alert_threshold, 5);
    }

    #[test]
    fn sidecar_args_include_watch_stdin_and_transport() {
        let mut config = SidecarConfig::from_env_with(&|_| None);
        config.socket_path = Some("/tmp/x.sock".into());
        config.lock_file = "/tmp/x.lock".into();
        config.watch_stdin = true;
        let args = sidecar_args(&config);
        let text: Vec<String> = args
            .iter()
            .map(|item| item.to_string_lossy().into_owned())
            .collect();
        assert!(text.contains(&"--watch-stdin".to_owned()));
        assert!(text.contains(&"--socket".to_owned()));
        assert!(text.contains(&"/tmp/x.sock".to_owned()));
    }
}
