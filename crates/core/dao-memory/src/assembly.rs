// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 独立形态与 MCP 共用的运行时装配（T-I18）。
//!
//! 把 T-I16 严格 JSON 配置、T-I11/T-I22 单写者账本、T-I12 真实 `ColdService`、
//! T-I23 向量/别名向量/embedding、T-I15 P2 与 T-I24 12 工具注册表装成一套
//! 可执行的运行时。装配阶段执行显式自检：路径缺失/冲突、账本损坏、冷库损坏、
//! 权限不足、开关启用但依赖不可用都直接失败，不静默回退到内存或临时目录。
//!
//! 不新增稳定错误码：全部复用既有 `CONFIG_*`、`MEMORY_*`、`LEDGER_*`、
//! `MEMORY_COLD_*` 与 `EMBEDDING_*` 码；`kind` 只是诊断分类，不作为稳定码。

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::fs::OpenOptions;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use dao_config::document::{
    LoadedConfig, MigrationReport, ResolvedConfigDocument, ResolvedPluginConfig, load_config_file,
};
use dao_config::{ConfigError, ConfigErrorCode, CredentialResolver, EmbeddingEnv, resolve_embedding};
use dao_core::cold::{
    ColdConfig, ColdDocType, ColdError, ColdErrorCode, ColdLedger, ColdService, ColdServiceOptions,
    ColdSqliteStore, ColdStatus, ColdStorage, RelationExpansion, ScanRevisionsOptions,
    ScannedRevision,
};
use dao_core::ledger::{Ledger, LedgerError, LedgerErrorCode, Scope};
use serde_json::{Map, Value, json};

use crate::alias_vector_index::{AliasVectorIndex, ScopedAliasVectorCache};
use crate::config::MemoryCoreConfig;
use crate::embedding::{
    CredentialMap, EmbeddingClient, EmbeddingClientOptions, EmbeddingError, EmbeddingProvider,
    EmbeddingTransport, ResolvedEmbeddingConfig,
};
use crate::error::MemoryError;
use crate::mcp::cold::MemoryOnlyColdIndex;
use crate::mcp::config::{McpConfig, default_dsh_home};
use crate::object_vector::{ObjectMemoryView, ObjectVectorStore};
use crate::p2_runtime::{P2ActiveMemory, P2MemoryStore, read_snapshot};
use crate::service::MemoryService;
use crate::tool_handlers::{ColdIndexSearch, ToolStore};
use crate::tool_registry::{MemoryToolRegistry, ToolDependencies};
use crate::vector_index::VectorIndex;
use crate::wake_semantic::{
    DurableAliasVectors, SemanticEmbedder, SemanticWakeOptions,
};

/// 共享配置文件默认文件名（位于 `$DSH_HOME` 下）。
pub const DEFAULT_CONFIG_FILE: &str = "dao-config.json";
/// 共享环境变量：配置文件路径。
pub const ENV_CONFIG: &str = "DSH_DAO_CONFIG";
/// 共享环境变量：账本路径。
pub const ENV_LEDGER: &str = "DSH_DAO_LEDGER";
/// 共享环境变量：冷库路径。
pub const ENV_COLD: &str = "DSH_DAO_COLD";
/// 共享环境变量：向量索引路径。
pub const ENV_VECTOR_INDEX: &str = "DSH_DAO_VECTOR_INDEX";
/// 共享环境变量：别名向量索引路径。
pub const ENV_ALIAS_VECTOR_INDEX: &str = "DSH_DAO_ALIAS_VECTOR_INDEX";
/// 独立形态环境变量前缀。
pub const ENV_STANDALONE_PREFIX: &str = "DSH_DAO_STANDALONE";
/// MCP 形态环境变量前缀。
pub const ENV_MCP_PREFIX: &str = "DSH_DAO_MCP";

/// 装配形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssemblyProfile {
    /// 独立形态（`dao-standalone`，使用 `dao-memory` 插件配置）。
    Standalone,
    /// MCP stdio（使用 `dao-memory-mcp` 插件作用域与上限）。
    Mcp,
}

impl AssemblyProfile {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standalone => "standalone",
            Self::Mcp => "mcp",
        }
    }

    fn env_prefix(self) -> &'static str {
        match self {
            Self::Standalone => ENV_STANDALONE_PREFIX,
            Self::Mcp => ENV_MCP_PREFIX,
        }
    }
}

/// 装配错误：稳定码 + 诊断类别 + 不含绝对路径/凭据/正文的安全说明。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssemblyError {
    code: String,
    kind: &'static str,
    message: String,
}

impl AssemblyError {
    pub fn new(code: impl Into<String>, kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            kind,
            message: message.into(),
        }
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn kind(&self) -> &'static str {
        &self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// CLI/状态输出用 JSON 信封（不含路径与凭据）。
    pub fn to_json(&self) -> Value {
        json!({
            "error": {
                "code": self.code,
                "kind": self.kind,
                "message": self.message,
            }
        })
    }

    pub fn kind_status(kind: &'static str) -> Value {
        json!({ "kind": kind })
    }
}

impl fmt::Display for AssemblyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}): {}", self.code, self.kind, self.message)
    }
}

impl std::error::Error for AssemblyError {}

/// 路径覆盖（CLI 参数优先于环境变量与配置文档）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PathOverrides {
    pub config: Option<PathBuf>,
    pub ledger: Option<PathBuf>,
    pub cold: Option<PathBuf>,
    pub vector_index: Option<PathBuf>,
    pub alias_vector_index: Option<PathBuf>,
    pub p2_state: Option<PathBuf>,
    pub working_memory: Option<PathBuf>,
}

/// 解析后的运行时路径集合。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPaths {
    pub config: PathBuf,
    pub ledger: PathBuf,
    pub cold: PathBuf,
    pub vector_index: PathBuf,
    pub alias_vector_index: PathBuf,
    pub p2_state: Option<PathBuf>,
    pub working_memory: Option<PathBuf>,
}

impl ResolvedPaths {
    /// 不含绝对路径的路径角色状态摘要。
    pub fn summary(&self) -> Value {
        json!({
            "config": "configured",
            "ledger": "configured",
            "cold": "configured",
            "vectorIndex": "configured",
            "aliasVectorIndex": "configured",
            "p2State": if self.p2_state.is_some() { "configured" } else { "unset" },
            "workingMemory": if self.working_memory.is_some() { "configured" } else { "unset" },
        })
    }
}

fn dsh_home_with<F: Fn(&str) -> Option<String> + ?Sized>(lookup: &F) -> PathBuf {
    PathBuf::from(default_dsh_home(|key| lookup(key)))
}

fn env_value<F: Fn(&str) -> Option<String>>(lookup: &F, key: &str) -> Option<String> {
    lookup(key).filter(|value| !value.trim().is_empty())
}

fn profile_env<F: Fn(&str) -> Option<String>>(
    lookup: &F,
    profile: AssemblyProfile,
    suffix: &str,
) -> Option<String> {
    let key = format!("{}_{}", profile.env_prefix(), suffix);
    env_value(lookup, &key)
}

fn non_empty_override(value: Option<&Path>, role: &str) -> Result<Option<PathBuf>, AssemblyError> {
    match value {
        None => Ok(None),
        Some(path) if path.as_os_str().is_empty() || path.to_string_lossy().trim().is_empty() => {
            Err(AssemblyError::new(
                "MEMORY_INPUT_INVALID",
                "path_missing",
                format!("required runtime path is missing: {role}"),
            ))
        }
        Some(path) => Ok(Some(path.to_path_buf())),
    }
}

/// 解析配置文件路径：CLI > 形态环境变量 > 共享环境变量 > `$DSH_HOME/dao-config.json`。
pub fn resolve_config_path_with<F: Fn(&str) -> Option<String>>(
    lookup: &F,
    profile: AssemblyProfile,
    override_path: Option<&Path>,
) -> Result<PathBuf, AssemblyError> {
    if let Some(path) = non_empty_override(override_path, "config")? {
        return Ok(path);
    }
    if let Some(value) = profile_env(lookup, profile, "CONFIG") {
        return Ok(PathBuf::from(value));
    }
    if let Some(value) = env_value(lookup, ENV_CONFIG) {
        return Ok(PathBuf::from(value));
    }
    Ok(dsh_home_with(lookup).join(DEFAULT_CONFIG_FILE))
}

fn plugin_string(plugin: &ResolvedPluginConfig, key: &str) -> Option<String> {
    plugin
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn profile_vector_from_config(
    document: &ResolvedConfigDocument,
    profile: AssemblyProfile,
) -> Option<String> {
    match profile {
        AssemblyProfile::Mcp => document
            .plugin("dao-memory-mcp")
            .and_then(|plugin| plugin_string(plugin, "vectorIndexPath"))
            .or_else(|| {
                document
                    .dao_memory()
                    .and_then(|plugin| plugin_string(plugin, "vectorIndexPath"))
            }),
        AssemblyProfile::Standalone => document
            .dao_memory()
            .and_then(|plugin| plugin_string(plugin, "vectorIndexPath")),
    }
}

fn path_role(path: PathBuf, role: &str) -> Result<Option<PathBuf>, AssemblyError> {
    if path.as_os_str().is_empty() || path.to_string_lossy().trim().is_empty() {
        return Err(AssemblyError::new(
            "MEMORY_INPUT_INVALID",
            "path_missing",
            format!("required runtime path is missing: {role}"),
        ));
    }
    Ok(Some(path))
}

/// 解析账本/冷库/向量/别名向量/P2/工作记忆路径并检查冲突。
pub fn resolve_runtime_paths_with<F: Fn(&str) -> Option<String>>(
    lookup: &F,
    profile: AssemblyProfile,
    overrides: &PathOverrides,
    document: &ResolvedConfigDocument,
    config_path: &Path,
) -> Result<ResolvedPaths, AssemblyError> {
    let home = dsh_home_with(lookup);
    let storages = home.join("storages");

    let ledger = if let Some(path) = non_empty_override(overrides.ledger.as_deref(), "ledger")? {
        path
    } else if let Some(value) = profile_env(lookup, profile, "LEDGER")
        .or_else(|| env_value(lookup, ENV_LEDGER))
    {
        PathBuf::from(value)
    } else {
        storages.join("dao-memory-ledger.sqlite")
    };

    let config_cold = document
        .plugin("dao-memory-cold")
        .and_then(|plugin| plugin_string(plugin, "path"));
    let cold = if let Some(path) = non_empty_override(overrides.cold.as_deref(), "cold")? {
        path
    } else if let Some(value) = profile_env(lookup, profile, "COLD")
        .or_else(|| env_value(lookup, ENV_COLD))
    {
        PathBuf::from(value)
    } else if let Some(value) = config_cold {
        PathBuf::from(value)
    } else if document.plugin("dao-memory-cold").is_some() {
        return Err(AssemblyError::new(
            "MEMORY_INPUT_INVALID",
            "path_missing",
            "required runtime path is missing: cold",
        ));
    } else {
        storages.join("dao-memory-cold.sqlite")
    };

    let vector_index = if let Some(path) =
        non_empty_override(overrides.vector_index.as_deref(), "vector_index")?
    {
        path
    } else if let Some(value) = profile_env(lookup, profile, "VECTOR_INDEX")
        .or_else(|| env_value(lookup, ENV_VECTOR_INDEX))
    {
        PathBuf::from(value)
    } else if let Some(value) = profile_vector_from_config(document, profile) {
        PathBuf::from(value)
    } else {
        storages.join("dao-memory-vectors.json")
    };

    let alias_vector_index = if let Some(path) =
        non_empty_override(overrides.alias_vector_index.as_deref(), "alias_vector_index")?
    {
        path
    } else if let Some(value) = profile_env(lookup, profile, "ALIAS_VECTOR_INDEX")
        .or_else(|| env_value(lookup, ENV_ALIAS_VECTOR_INDEX))
    {
        PathBuf::from(value)
    } else if let Some(value) = document
        .dao_memory()
        .and_then(|plugin| plugin_string(plugin, "aliasVectorIndexPath"))
    {
        PathBuf::from(value)
    } else {
        storages.join("dao-memory-alias-vectors.json")
    };

    let p2_state = if let Some(path) = non_empty_override(overrides.p2_state.as_deref(), "p2_state")? {
        Some(path)
    } else {
        document
            .dao_memory()
            .and_then(|plugin| plugin_string(plugin, "p2StatePath"))
            .map(PathBuf::from)
    };

    let working_memory = if let Some(path) =
        non_empty_override(overrides.working_memory.as_deref(), "working_memory")?
    {
        Some(path)
    } else {
        document
            .dao_memory()
            .and_then(|plugin| plugin_string(plugin, "workingMemoryPath"))
            .map(PathBuf::from)
    };

    let resolved = ResolvedPaths {
        config: path_role(config_path.to_path_buf(), "config")?.expect("checked"),
        ledger: path_role(ledger, "ledger")?.expect("checked"),
        cold: path_role(cold, "cold")?.expect("checked"),
        vector_index: path_role(vector_index, "vector_index")?.expect("checked"),
        alias_vector_index: path_role(alias_vector_index, "alias_vector_index")?.expect("checked"),
        p2_state: match p2_state {
            Some(path) => path_role(path, "p2_state")?,
            None => None,
        },
        working_memory: match working_memory {
            Some(path) => path_role(path, "working_memory")?,
            None => None,
        },
    };
    ensure_distinct_paths(&resolved)?;
    Ok(resolved)
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        out
    }
}

fn normalized_path(path: &Path) -> PathBuf {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    if let Ok(canonical) = std::fs::canonicalize(&absolute) {
        return canonical;
    }
    let mut existing = absolute.clone();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    while !existing.exists() {
        let Some(name) = existing.file_name().map(|name| name.to_os_string()) else {
            break;
        };
        tail.push(name);
        if !existing.pop() {
            break;
        }
    }
    let mut base = std::fs::canonicalize(&existing).unwrap_or_else(|_| existing);
    for part in tail.into_iter().rev() {
        base.push(part);
    }
    lexical_normalize(&base)
}

fn ensure_distinct_paths(paths: &ResolvedPaths) -> Result<(), AssemblyError> {
    let mut entries: Vec<(&'static str, PathBuf)> = vec![
        ("config", paths.config.clone()),
        ("ledger", paths.ledger.clone()),
        ("cold", paths.cold.clone()),
        ("vectorIndex", paths.vector_index.clone()),
        ("aliasVectorIndex", paths.alias_vector_index.clone()),
    ];
    if let Some(path) = &paths.p2_state {
        entries.push(("p2State", path.clone()));
    }
    if let Some(path) = &paths.working_memory {
        entries.push(("workingMemory", path.clone()));
    }
    let mut seen: HashMap<PathBuf, &'static str> = HashMap::new();
    for (role, path) in entries {
        let key = normalized_path(&path);
        if let Some(previous) = seen.insert(key, role) {
            return Err(AssemblyError::new(
                "MEMORY_INPUT_INVALID",
                "path_conflict",
                format!("runtime paths must be distinct ({previous} and {role})"),
            ));
        }
    }
    Ok(())
}

fn map_config_error(error: ConfigError) -> AssemblyError {
    let code = error
        .issues
        .first()
        .map(|issue| issue.code.as_str().to_owned())
        .unwrap_or_else(|| ConfigErrorCode::ConfigParseError.as_str().to_owned());
    AssemblyError::new(code, "config", error.to_string())
}

/// 严格 JSON 加载配置（无 YAML/JS 求值，含 v0→v1 迁移）。
pub fn load_config(path: &Path) -> Result<LoadedConfig, AssemblyError> {
    load_config_file(path).map_err(map_config_error)
}

fn map_memory_error(error: MemoryError) -> AssemblyError {
    let kind = if error.code_str() == "MEMORY_DISABLED" {
        "dependency_unavailable"
    } else {
        "config"
    };
    AssemblyError::new(error.code_str(), kind, error.to_string())
}

/// 依据形态把已解析配置映射成 `MemoryCoreConfig`。
pub fn build_memory_config(
    document: &ResolvedConfigDocument,
    profile: AssemblyProfile,
) -> Result<MemoryCoreConfig, AssemblyError> {
    let mut config = MemoryCoreConfig::from_resolved_document(document).map_err(map_memory_error)?;
    match profile {
        AssemblyProfile::Standalone => {
            if document.dao_memory().is_none() {
                return Err(AssemblyError::new(
                    "CONFIG_FIELD_REQUIRED",
                    "config",
                    "configuration document has no dao-memory plugin block",
                ));
            }
        }
        AssemblyProfile::Mcp => {
            let mcp = McpConfig::from_document(document).map_err(|message| {
                let code = if message.contains("no dao-memory-mcp plugin block") {
                    "CONFIG_FIELD_REQUIRED"
                } else {
                    "MEMORY_INPUT_INVALID"
                };
                AssemblyError::new(code, "config", message)
            })?;
            // p2Enabled 依赖 toolsEnabled；MCP 形态也不得静默把用户明确的 false 覆盖为 true。
            if config.p2_enabled && !config.tools_enabled {
                return Err(AssemblyError::new(
                    "MEMORY_INPUT_INVALID",
                    "dependency_unavailable",
                    "p2Enabled requires toolsEnabled",
                ));
            }
            config.tools_enabled = true;
            config.scope = Some(mcp.scope.to_ledger_scope());
            config.top_k = mcp.hot_limit as i64;
            config.max_expanded_bytes = mcp.max_expanded_bytes;
                        config.p2_enabled = mcp.p2_enabled;
                        config.p2_expansion_tools = mcp.p2_expansion_tools;
            config.max_evidence_hits = 0;
            config.query_instruction = mcp.query_instruction.clone();
        }
    }
    if config.p2_enabled && !config.tools_enabled {
        return Err(AssemblyError::new(
            "MEMORY_INPUT_INVALID",
            "dependency_unavailable",
            "p2Enabled requires toolsEnabled",
        ));
    }
    if config.p2_enabled && config.scope.is_none() {
        return Err(AssemblyError::new(
            "MEMORY_INPUT_INVALID",
            "dependency_unavailable",
            "p2Enabled requires scope",
        ));
    }
    Ok(config)
}

struct CredentialResolverRef<'a> {
    inner: &'a (dyn CredentialResolver + Send + Sync),
}

impl CredentialResolver for CredentialResolverRef<'_> {
    fn resolve(&self, name: &str) -> Option<String> {
        self.inner.resolve(name)
    }
}

struct RuntimeCredentialResolver {
    env: EmbeddingEnv,
    external: Option<Arc<dyn CredentialResolver + Send + Sync>>,
}

impl CredentialResolver for RuntimeCredentialResolver {
    fn resolve(&self, name: &str) -> Option<String> {
        self.env
            .get(name)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .or_else(|| {
                self.external
                    .as_ref()
                    .and_then(|resolver| resolver.resolve(name))
                    .filter(|value| !value.is_empty())
            })
    }
}

fn plugin_has_embedding(plugin: &ResolvedPluginConfig) -> bool {
    plugin.get("embedding").is_some()
}

fn resolve_profile_embedding(
    document: &ResolvedConfigDocument,
    profile: AssemblyProfile,
    env: &EmbeddingEnv,
    credentials: Option<&(dyn CredentialResolver + Send + Sync)>,
) -> Result<ResolvedEmbeddingConfig, AssemblyError> {
    let (raw, base_path) = match profile {
        AssemblyProfile::Standalone => {
            let raw = document
                .dao_memory()
                .and_then(|plugin| plugin.get("embedding"))
                .cloned()
                .unwrap_or_else(|| json!({}));
            (raw, "plugins.dao-memory.embedding".to_owned())
        }
        AssemblyProfile::Mcp => {
            if document
                .plugin("dao-memory-mcp")
                .is_some_and(plugin_has_embedding)
            {
                let raw = document
                    .plugin("dao-memory-mcp")
                    .and_then(|plugin| plugin.get("embedding"))
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                (raw, "plugins.dao-memory-mcp.embedding".to_owned())
            } else if document.dao_memory().is_some_and(plugin_has_embedding) {
                let raw = document
                    .dao_memory()
                    .and_then(|plugin| plugin.get("embedding"))
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                (raw, "plugins.dao-memory.embedding".to_owned())
            } else {
                (
                    json!({}),
                    "plugins.dao-memory-mcp.embedding".to_owned(),
                )
            }
        }
    };
    let adapter = credentials.map(|inner| CredentialResolverRef { inner });
    let resolver: Option<&dyn CredentialResolver> = adapter
        .as_ref()
        .map(|value| value as &dyn CredentialResolver);
    resolve_embedding(&raw, env, resolver, &base_path).map_err(map_config_error)
}

fn io_permission(error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::PermissionDenied
}

fn detail_permission(detail: &str) -> bool {
    let lower = detail.to_ascii_lowercase();
    lower.contains("permission denied")
        || lower.contains("os error 13")
        || lower.contains("readonly")
        || lower.contains("read-only")
}

fn check_parent_dir_writable(
    path: &Path,
    code: &str,
    permission_message: &str,
    invalid_message: &str,
) -> Result<(), AssemblyError> {
    let mut dir = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    loop {
        match std::fs::metadata(&dir) {
            Ok(metadata) => {
                if !metadata.is_dir() {
                    return Err(AssemblyError::new(code, "path_invalid", invalid_message));
                }
                let permissions = metadata.permissions();
                #[allow(unused_mut)]
                let mut writable = !permissions.readonly();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if permissions.mode() & 0o222 == 0 {
                        writable = false;
                    }
                }
                if !writable {
                    return Err(AssemblyError::new(code, "permission_denied", permission_message));
                }
                return Ok(());
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if !dir.pop() {
                    return Err(AssemblyError::new(code, "path_invalid", invalid_message));
                }
                if dir.as_os_str().is_empty() {
                    dir = PathBuf::from(".");
                }
            }
            Err(error) if io_permission(&error) => {
                return Err(AssemblyError::new(code, "permission_denied", permission_message));
            }
            Err(_) => return Err(AssemblyError::new(code, "path_invalid", invalid_message)),
        }
    }
}

fn map_ledger_error(error: LedgerError) -> AssemblyError {
    if detail_permission(error.detail()) {
        return AssemblyError::new(
            "MEMORY_INPUT_INVALID",
            "permission_denied",
            "ledger path is not writable",
        );
    }
    match error.code() {
        LedgerErrorCode::LedgerWriterLocked => AssemblyError::new(
            "LEDGER_WRITER_LOCKED",
            "writer_locked",
            "ledger is already open by another writer",
        ),
        LedgerErrorCode::LedgerFormatVersionUnsupported => AssemblyError::new(
            "LEDGER_FORMAT_VERSION_UNSUPPORTED",
            "ledger_incompatible",
            "ledger format or domain version is not supported",
        ),
        LedgerErrorCode::MemoryStoreQuarantined => AssemblyError::new(
            "MEMORY_STORE_QUARANTINED",
            "ledger_corrupt",
            "configured ledger path is not an openable database file",
        ),
        other => AssemblyError::new(
            other.as_str(),
            "ledger_open_failed",
            "ledger could not be opened",
        ),
    }
}

fn map_cold_error(error: ColdError) -> AssemblyError {
    let detail_lower = error.detail().to_ascii_lowercase();
    if detail_permission(error.detail()) || detail_lower.contains("unable to open database file") {
        return AssemblyError::new(
            "MEMORY_COLD_INDEX_STALE",
            "permission_denied",
            "cold store path is not accessible",
        );
    }
    match error.code() {
        ColdErrorCode::IndexCorrupt => AssemblyError::new(
            error.code_str(),
            "cold_corrupt",
            "cold store contains corrupt records",
        ),
        ColdErrorCode::IndexStale => AssemblyError::new(
            error.code_str(),
            "cold_corrupt",
            "configured cold store path is not an openable database file",
        ),
        other => AssemblyError::new(
            other.as_str(),
            "cold_error",
            "cold store operation failed",
        ),
    }
}

fn preflight_ledger_path(path: &Path, initialize: bool) -> Result<bool, AssemblyError> {
    check_parent_dir_writable(
        path,
        "MEMORY_INPUT_INVALID",
        "ledger directory is not writable",
        "configured ledger path is not an openable database file",
    )?;
    let existed = path.exists();
    if existed {
        let metadata = std::fs::metadata(path).map_err(|error| {
            if io_permission(&error) {
                AssemblyError::new(
                    "MEMORY_INPUT_INVALID",
                    "permission_denied",
                    "ledger path is not accessible",
                )
            } else {
                AssemblyError::new(
                    "MEMORY_INPUT_INVALID",
                    "path_invalid",
                    "ledger path could not be inspected",
                )
            }
        })?;
        if !metadata.is_file() {
            return Err(AssemblyError::new(
                "MEMORY_STORE_QUARANTINED",
                "path_invalid",
                "configured ledger path is not an openable database file",
            ));
        }
        OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|error| {
                if io_permission(&error) {
                    AssemblyError::new(
                        "MEMORY_INPUT_INVALID",
                        "permission_denied",
                        "ledger path is not writable",
                    )
                } else {
                    AssemblyError::new(
                        "MEMORY_INPUT_INVALID",
                        "path_invalid",
                        "ledger path is not writable",
                    )
                }
            })?;
    } else if initialize {
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|error| {
                if io_permission(&error) {
                    AssemblyError::new(
                        "MEMORY_INPUT_INVALID",
                        "permission_denied",
                        "ledger directory is not writable",
                    )
                } else {
                    AssemblyError::new(
                        "MEMORY_STORE_QUARANTINED",
                        "path_invalid",
                        "configured ledger path is not an openable database file",
                    )
                }
            })?;
        }
    }
    Ok(existed)
}

fn preflight_cold_path(path: &Path, initialize: bool) -> Result<bool, AssemblyError> {
    check_parent_dir_writable(
        path,
        "MEMORY_COLD_INDEX_STALE",
        "cold store directory is not writable",
        "configured cold store path is not an openable database file",
    )?;
    let path_text = path.to_str().ok_or_else(|| {
        AssemblyError::new(
            "MEMORY_INPUT_INVALID",
            "path_invalid",
            "cold store path is not valid UTF-8",
        )
    })?;
    let existed = path.exists();
    if existed {
        let metadata = std::fs::metadata(path).map_err(|error| {
            if io_permission(&error) {
                AssemblyError::new(
                    "MEMORY_COLD_INDEX_STALE",
                    "permission_denied",
                    "cold store path is not accessible",
                )
            } else {
                AssemblyError::new(
                    "MEMORY_COLD_INDEX_STALE",
                    "path_invalid",
                    "cold store path could not be inspected",
                )
            }
        })?;
        if !metadata.is_file() {
            return Err(AssemblyError::new(
                "MEMORY_INPUT_INVALID",
                "path_invalid",
                "cold store path is not a regular file",
            ));
        }
        OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|error| {
                if io_permission(&error) {
                    AssemblyError::new(
                        "MEMORY_COLD_INDEX_STALE",
                        "permission_denied",
                        "cold store path is not writable",
                    )
                } else {
                    AssemblyError::new(
                        "MEMORY_COLD_INDEX_STALE",
                        "path_invalid",
                        "cold store path is not writable",
                    )
                }
            })?;
    } else if initialize {
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|error| {
                if io_permission(&error) {
                    AssemblyError::new(
                        "MEMORY_COLD_INDEX_STALE",
                        "permission_denied",
                        "cold store directory is not writable",
                    )
                } else {
                    AssemblyError::new(
                        "MEMORY_COLD_INDEX_STALE",
                        "path_invalid",
                        "cold store directory could not be created",
                    )
                }
            })?;
        }
    } else {
        return Ok(false);
    }

    let mut store = ColdSqliteStore::new(path_text.to_owned());
    store.open().map_err(map_cold_error)?;
    let scan = store.document_scan(&mut |_, _| {});
    if let Err(error) = scan {
        let _ = store.close();
        return Err(map_cold_error(error));
    }
    let reviews = store.review_entries();
    if let Err(error) = reviews {
        let _ = store.close();
        return Err(map_cold_error(error));
    }
    let state = store.state_get("singleton");
    if let Err(error) = state {
        let _ = store.close();
        return Err(map_cold_error(error));
    }
    store.close().map_err(map_cold_error)?;
    Ok(existed)
}

fn preflight_p2_state(path: &Path, initialize: bool) -> Result<bool, AssemblyError> {
    check_parent_dir_writable(
        path,
        "MEMORY_STORE_QUARANTINED",
        "P2 state directory is not writable",
        "P2 state path could not be inspected",
    )?;
    let existed = path.exists();
    if existed {
        let metadata = std::fs::metadata(path).map_err(|error| {
            if io_permission(&error) {
                AssemblyError::new(
                    "MEMORY_STORE_QUARANTINED",
                    "permission_denied",
                    "P2 state path is not accessible",
                )
            } else {
                AssemblyError::new(
                    "MEMORY_STORE_QUARANTINED",
                    "store_corrupt",
                    "P2 state path could not be inspected",
                )
            }
        })?;
        if !metadata.is_file() {
            return Err(AssemblyError::new(
                "MEMORY_INPUT_INVALID",
                "path_invalid",
                "P2 state path is not a regular file",
            ));
        }
        let text = std::fs::read_to_string(path).map_err(|error| {
            if io_permission(&error) {
                AssemblyError::new(
                    "MEMORY_STORE_QUARANTINED",
                    "permission_denied",
                    "P2 state path is not readable",
                )
            } else {
                AssemblyError::new(
                    "MEMORY_STORE_QUARANTINED",
                    "store_corrupt",
                    "P2 state path is not readable",
                )
            }
        })?;
        let value: Value = serde_json::from_str(&text).map_err(|_| {
            AssemblyError::new(
                "MEMORY_STORE_QUARANTINED",
                "store_corrupt",
                "P2 state path holds invalid JSON",
            )
        })?;
        read_snapshot(&value).map_err(|_| {
            AssemblyError::new(
                "MEMORY_STORE_QUARANTINED",
                "store_corrupt",
                "P2 state snapshot violates its contract",
            )
        })?;
    } else if initialize {
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|error| {
                if io_permission(&error) {
                    AssemblyError::new(
                        "MEMORY_STORE_QUARANTINED",
                        "permission_denied",
                        "P2 state directory is not writable",
                    )
                } else {
                    AssemblyError::new(
                        "MEMORY_STORE_QUARANTINED",
                        "path_invalid",
                        "P2 state directory could not be created",
                    )
                }
            })?;
        }
    }
    Ok(existed)
}

fn cold_options_from_config(
    document: &ResolvedConfigDocument,
    cold_path: &Path,
) -> Result<ColdConfig, AssemblyError> {
    let path_text = cold_path.to_str().ok_or_else(|| {
        AssemblyError::new(
            "MEMORY_INPUT_INVALID",
            "path_invalid",
            "cold store path is not valid UTF-8",
        )
    })?;
    let mut raw = match document.plugin("dao-memory-cold") {
        Some(plugin) => plugin.to_json(),
        None => json!({}),
    };
    let Some(object) = raw.as_object_mut() else {
        return Err(AssemblyError::new(
            "MEMORY_INPUT_INVALID",
            "config",
            "dao-memory-cold configuration must be an object",
        ));
    };
    object.insert("path".to_owned(), Value::String(path_text.to_owned()));
    ColdConfig::from_json(&raw).map_err(|message| {
        AssemblyError::new("MEMORY_INPUT_INVALID", "config", message)
    })
}

/// 共享账本句柄：同一 `Ledger` 实例同时服务工具、冷索引、P2 与对象向量。
#[derive(Clone)]
pub struct SharedLedger {
    inner: Arc<Mutex<Ledger>>,
}

impl SharedLedger {
    pub fn new(ledger: Ledger) -> Self {
        Self {
            inner: Arc::new(Mutex::new(ledger)),
        }
    }

    pub fn open(path: &Path) -> Result<Self, AssemblyError> {
        let ledger = Ledger::open(path).map_err(map_ledger_error)?;
        Ok(Self::new(ledger))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Ledger> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn path(&self) -> Option<PathBuf> {
        self.lock().path().map(Path::to_path_buf)
    }
}

impl ToolStore for SharedLedger {
    fn read(
        &self,
        scope: &Scope,
        memory_id: &str,
    ) -> Result<crate::tool_handlers::ToolMemory, crate::tool_handlers::StoreRefusal> {
        <Ledger as ToolStore>::read(&*self.lock(), scope, memory_id)
    }

    fn read_history(
        &self,
        scope: &Scope,
        memory_id: &str,
    ) -> Result<
        Vec<dao_core::ledger::RevisionRecord>,
        crate::tool_handlers::StoreRefusal,
    > {
        <Ledger as ToolStore>::read_history(&*self.lock(), scope, memory_id)
    }

    fn query_hot(
        &self,
        scope: &Scope,
        subject_id: Option<&str>,
        limit: i64,
        filter: Option<&crate::tool_handlers::ToolHotFilter>,
    ) -> Result<Vec<crate::tool_handlers::ToolMemory>, crate::tool_handlers::StoreRefusal> {
        <Ledger as ToolStore>::query_hot(&*self.lock(), scope, subject_id, limit, filter)
    }

    fn read_object(
        &self,
        scope: &Scope,
        subject_id: &str,
        as_of: Option<i64>,
    ) -> Result<Vec<crate::tool_handlers::ToolObjectMemory>, crate::tool_handlers::StoreRefusal> {
        <Ledger as ToolStore>::read_object(&*self.lock(), scope, subject_id, as_of)
    }

    fn enqueue(
        &mut self,
        command: &crate::tool_handlers::ToolEnqueueCommand,
    ) -> Result<String, crate::tool_handlers::StoreRefusal> {
        <Ledger as ToolStore>::enqueue(&mut *self.lock(), command)
    }

    fn list_facet_schemas(
        &self,
        scope: &Scope,
        object_type: &str,
    ) -> Result<Vec<dao_core::ledger::FacetSchemaRecord>, crate::tool_handlers::StoreRefusal> {
        <Ledger as ToolStore>::list_facet_schemas(&*self.lock(), scope, object_type)
    }
}

impl ColdLedger for SharedLedger {
    fn scan_revisions(
        &self,
        scope: &dao_core::cold::ColdScope,
        options: &ScanRevisionsOptions,
    ) -> Result<Vec<ScannedRevision>, ColdError> {
        ColdLedger::scan_revisions(&*self.lock(), scope, options)
    }

    fn check_erasure(
        &self,
        scope: &dao_core::cold::ColdScope,
        memory_id: &str,
    ) -> Result<bool, ColdError> {
        ColdLedger::check_erasure(&*self.lock(), scope, memory_id)
    }
}

impl P2MemoryStore for SharedLedger {
    fn query_hot(
        &self,
        scope: &Scope,
        subject_id: Option<&str>,
        limit: usize,
    ) -> crate::error::MemoryResult<Vec<P2ActiveMemory>> {
        P2MemoryStore::query_hot(&*self.lock(), scope, subject_id, limit)
    }

    fn read_history(
        &self,
        scope: &Scope,
        memory_id: &str,
    ) -> crate::error::MemoryResult<Vec<dao_core::ledger::RevisionRecord>> {
        P2MemoryStore::read_history(&*self.lock(), scope, memory_id)
    }
}

impl ObjectVectorStore for SharedLedger {
    fn read_object(
        &self,
        scope: &Scope,
        subject_id: &str,
        as_of: Option<i64>,
    ) -> crate::error::MemoryResult<Vec<ObjectMemoryView>> {
        ObjectVectorStore::read_object(&*self.lock(), scope, subject_id, as_of)
    }

    fn read_history(
        &self,
        scope: &Scope,
        memory_id: &str,
    ) -> crate::error::MemoryResult<Vec<dao_core::ledger::RevisionRecord>> {
        ObjectVectorStore::read_history(&*self.lock(), scope, memory_id)
    }
}

/// 真实 `ColdService` 的共享句柄：供工具检索与运行时状态观察共用。
#[derive(Clone)]
pub struct SharedCold {
    inner: Rc<RefCell<ColdService>>,
}

impl SharedCold {
    pub fn new(service: ColdService) -> Self {
        Self {
            inner: Rc::new(RefCell::new(service)),
        }
    }

    pub fn status(&self) -> ColdStatus {
        self.inner.borrow().status()
    }

    pub fn maintain(&self) -> Result<dao_core::cold::ColdMaintainResult, String> {
        self.inner
            .borrow_mut()
            .maintain()
            .map_err(|error| error.code_str().to_owned())
    }
}

impl ColdIndexSearch for SharedCold {
    fn search(
        &mut self,
        request: &dao_core::cold::ColdSearchRequest,
    ) -> Result<dao_core::cold::ColdSearchResult, String> {
        let mut request = request.clone();
        request.doc_types = Some(vec![ColdDocType::Memory]);
        let mut result = self
            .inner
            .borrow_mut()
            .search(&request)
            .map_err(|error| error.code_str().to_owned())?;
        result
            .hits
            .retain(|hit| hit.doc_type == ColdDocType::Memory);
        Ok(result)
    }
}

struct SharedEmbedder {
    client: Arc<EmbeddingClient>,
}

impl SemanticEmbedder for SharedEmbedder {
    fn embed_texts(&self, texts: &[String]) -> Result<Vec<Vec<f64>>, EmbeddingError> {
        SemanticEmbedder::embed_texts(self.client.as_ref(), texts)
    }
}

/// 一次装配的输入。
pub struct AssemblyInputs {
    pub profile: AssemblyProfile,
    pub document: ResolvedConfigDocument,
    pub migration: Option<MigrationReport>,
    pub paths: ResolvedPaths,
    pub embedding_env: EmbeddingEnv,
    pub credentials: Option<Arc<dyn CredentialResolver + Send + Sync>>,
    pub embedding_transport: Option<Arc<dyn EmbeddingTransport>>,
}

impl AssemblyInputs {
    pub fn with_process_embedding_env(
        profile: AssemblyProfile,
        document: ResolvedConfigDocument,
        migration: Option<MigrationReport>,
        paths: ResolvedPaths,
    ) -> Self {
        Self {
            profile,
            document,
            migration,
            paths,
            embedding_env: EmbeddingEnv::from_process(),
            credentials: None,
            embedding_transport: None,
        }
    }
}

/// 装配完成后的真实运行时。
pub struct AssembledRuntime {
    pub profile: AssemblyProfile,
    pub config: MemoryCoreConfig,
    pub document: ResolvedConfigDocument,
    pub migration: Option<MigrationReport>,
    pub paths: ResolvedPaths,
    pub registry: MemoryToolRegistry,
    pub memory_service: MemoryService,
    pub cold: SharedCold,
    pub ledger: SharedLedger,
    pub embedding_enabled: bool,
    pub embedding_model: Option<String>,
    pub embedding_feature: bool,
    pub wake_semantic: bool,
    pub p2_enabled: bool,
    pub p2_runtime_enabled: bool,
    pub ledger_pre_existed: bool,
    pub cold_pre_existed: bool,
}

impl AssembledRuntime {
    /// 不含路径/凭据/正文的运行摘要。
    pub fn summary(&self) -> Value {
        let registry = &self.registry;
        let p2_runtime = registry
            .handlers()
            .and_then(|handlers| handlers.p2_gate())
            .is_some_and(|gate| gate.is_enabled());
        let cold_status = self.cold.status();
        json!({
            "ok": true,
            "profile": self.profile.as_str(),
            "config": {
                "loaded": true,
                "configVersion": self.document.version,
                "plugins": self.document.plugins.keys().cloned().collect::<Vec<_>>(),
                "migration": self.migration.as_ref().map(|report| json!({
                    "from": report.from_version,
                    "to": report.to_version,
                    "migrated": report.migrated,
                    "steps": report.steps,
                })),
            },
            "paths": self.paths.summary(),
            "store": {
                "ledger": if self.ledger_pre_existed { "existing" } else { "initialized" },
                "cold": if self.cold_pre_existed { "existing" } else { "initialized" },
            },
            "switches": {
                "memoryEnabled": self.config.enabled,
                "toolsEnabled": self.config.tools_enabled,
                "p2Enabled": self.p2_enabled,
                "p2Runtime": p2_runtime,
                "embeddingEnabled": self.embedding_enabled,
                "embeddingFeature": self.embedding_feature,
                "embeddingModel": self.embedding_model,
                "wakeSemantic": self.wake_semantic,
                "semanticChannel": self.memory_service.has_semantic_channel(),
                "toolSemantic": self.embedding_enabled && self.wake_semantic,
            },
            "cold": {
                "openAt": cold_status.open_at.as_str(),
                "opened": cold_status.opened,
                "docCount": cold_status.doc_count,
                "generation": cold_status.generation,
                "lastError": cold_status.last_error.is_some(),
            },
            "tools": {
                "registered": registry.registered_tool_count(),
                "exposed": registry.exposed_tool_count(),
                "p2Expansion": registry.is_p2_enabled() && self.config.p2_expansion_tools,
            },
        })
    }
}

/// 依赖与开关校验结果（供装配与 self-check 共用）。
#[derive(Debug, Clone)]
pub struct ValidatedDependencies {
    pub config: MemoryCoreConfig,
    pub embedding: ResolvedEmbeddingConfig,
    pub embedding_feature: bool,
}

/// 当前构建是否编译了 embedding HTTP/TLS feature。
pub fn embedding_feature_enabled() -> bool {
    cfg!(feature = "embedding")
}

/// 校验配置映射与依赖开关（不打开任何存储、不写盘）。
pub fn validate_dependencies(
    document: &ResolvedConfigDocument,
    profile: AssemblyProfile,
    embedding_env: &EmbeddingEnv,
    credentials: Option<&(dyn CredentialResolver + Send + Sync)>,
    has_injected_transport: bool,
) -> Result<ValidatedDependencies, AssemblyError> {
    let config = build_memory_config(document, profile)?;
    let embedding = resolve_profile_embedding(document, profile, embedding_env, credentials)?;
    if config.p2_enabled && !config.tools_enabled {
        return Err(AssemblyError::new(
            "MEMORY_INPUT_INVALID",
            "dependency_unavailable",
            "p2Enabled requires toolsEnabled",
        ));
    }
    if config.p2_enabled && config.scope.is_none() {
        return Err(AssemblyError::new(
            "MEMORY_INPUT_INVALID",
            "dependency_unavailable",
            "p2Enabled requires scope",
        ));
    }
    if config.wake_semantic && !embedding.enabled {
        return Err(AssemblyError::new(
            "EMBEDDING_DISABLED",
            "dependency_unavailable",
            "wakeSemantic requires embedding.enabled",
        ));
    }
    if config.wake_semantic && !config.enabled {
        return Err(AssemblyError::new(
            "MEMORY_DISABLED",
            "dependency_unavailable",
            "wakeSemantic requires memory.enabled",
        ));
    }
    let embedding_feature = cfg!(feature = "embedding");
    if embedding.enabled && !embedding_feature && !has_injected_transport {
        return Err(AssemblyError::new(
            "EMBEDDING_REQUEST_FAILED",
            "dependency_unavailable",
            "embedding feature is not enabled in this build",
        ));
    }
    if embedding.enabled && embedding.provider != EmbeddingProvider::Ollama {
        let available = embedding
            .api_key()
            .map(|secret| !secret.expose().is_empty())
            .unwrap_or(false)
            || embedding_env
                .get(&embedding.api_key_env)
                .is_some_and(|value| !value.is_empty())
            || credentials
                .and_then(|resolver| resolver.resolve(&embedding.api_key_env))
                .is_some_and(|value| !value.is_empty());
        if !available {
            return Err(AssemblyError::new(
                "EMBEDDING_CREDENTIAL_MISSING",
                "dependency_unavailable",
                "embedding credential is not available",
            ));
        }
    }
    Ok(ValidatedDependencies {
        config,
        embedding,
        embedding_feature,
    })
}

/// 以进程环境校验配置依赖（`self-check` 与二进制入口使用）。
pub fn validate_runtime_config(
    document: &ResolvedConfigDocument,
    profile: AssemblyProfile,
) -> Result<ValidatedDependencies, AssemblyError> {
    validate_dependencies(
        document,
        profile,
        &EmbeddingEnv::from_process(),
        None,
        false,
    )
}

/// 装配真实运行时；任何依赖不可用或存储异常都在此处显式失败。
pub fn assemble(inputs: AssemblyInputs) -> Result<AssembledRuntime, AssemblyError> {
    let validated = validate_dependencies(
        &inputs.document,
        inputs.profile,
        &inputs.embedding_env,
        inputs.credentials.as_deref(),
        inputs.embedding_transport.is_some(),
    )?;
    let config = validated.config;
    let embedding = validated.embedding;
    let embedding_feature = validated.embedding_feature;
    let runtime_resolver = Arc::new(RuntimeCredentialResolver {
        env: inputs.embedding_env.clone(),
        external: inputs.credentials.clone(),
    });

    let ledger_pre_existed = preflight_ledger_path(&inputs.paths.ledger, true)?;
    let shared_ledger = SharedLedger::open(&inputs.paths.ledger)?;
    let p2_ledger = Arc::new(shared_ledger.clone());

    let cold_config = cold_options_from_config(&inputs.document, &inputs.paths.cold)?;
    let cold_pre_existed = preflight_cold_path(&inputs.paths.cold, true)?;
    let cold_path_text = inputs
        .paths
        .cold
        .to_str()
        .ok_or_else(|| {
            AssemblyError::new(
                "MEMORY_INPUT_INVALID",
                "path_invalid",
                "cold store path is not valid UTF-8",
            )
        })?
        .to_owned();
    let cold_service = ColdService::new(
        Box::new(shared_ledger.clone()),
        Box::new(ColdSqliteStore::new(cold_path_text)),
        ColdServiceOptions {
            sessions: None,
            open_at: cold_config.open_at,
            max_docs: cold_config.max_docs.max(1) as usize,
            reconcile_batch: cold_config.reconcile_batch.max(1) as usize,
            queue_limit: cold_config.queue_limit.max(1) as usize,
            relation_expansion: match cold_config.relation_expansion {
                RelationExpansion::Off => RelationExpansion::Off,
                RelationExpansion::OneHop => RelationExpansion::OneHop,
            },
            now: None,
        },
    );
    let shared_cold = SharedCold::new(cold_service);

    let embedding_client = if embedding.enabled {
        let options = EmbeddingClientOptions {
            transport: inputs.embedding_transport.clone(),
            resolve_api_key: Some(runtime_resolver.clone()),
            ..EmbeddingClientOptions::default()
        };
        Some(Arc::new(EmbeddingClient::with_options(
            embedding.clone(),
            options,
        )))
    } else {
        None
    };

    let model = embedding.model.clone();
    let dimensions = usize::try_from(embedding.dimensions.max(0)).ok();
    let vector_index = VectorIndex::new(
        inputs.paths.vector_index.clone(),
        model.clone(),
        dimensions,
    );
    let alias_index = Rc::new(RefCell::new(AliasVectorIndex::with_capacity(
        inputs.paths.alias_vector_index.clone(),
        model.clone(),
        dimensions,
        config.alias_vector_cache_entries.max(1),
    )));

    let mut dependencies = ToolDependencies::default()
        .with_cold_index(Box::new(MemoryOnlyColdIndex::new(Some(Box::new(
            shared_cold.clone(),
        )))))
        .with_vector_index(Box::new(vector_index));
    if config.p2_enabled {
        let memory_store: Arc<dyn P2MemoryStore> = p2_ledger.clone();
        let vector_store: Arc<dyn ObjectVectorStore> = p2_ledger.clone();
        dependencies = dependencies.with_p2_stores(Some(memory_store), Some(vector_store));
    }

    let semantic_enabled = config.wake_semantic && embedding.enabled && config.enabled;
    let memory_service = if semantic_enabled {
        let client = embedding_client
            .clone()
            .expect("embedding client exists when semantic is enabled");
        let embedder: Arc<dyn SemanticEmbedder> = Arc::new(SharedEmbedder {
            client: client.clone(),
        });
        let mut options = SemanticWakeOptions::from_memory_config(&config, embedder);
        options.model = model.clone();
        if let Some(scope) = config.scope.clone() {
            let scoped = ScopedAliasVectorCache::new(alias_index.clone(), scope);
            let cache: Rc<dyn DurableAliasVectors> = Rc::new(scoped);
            options.alias_vectors = Some(cache);
        }
        dependencies = dependencies.with_semantic(Box::new(SharedEmbedder { client }));
        MemoryService::with_semantic(config.clone(), config.scope.clone(), None, options)
    } else {
        MemoryService::new(config.clone(), config.scope.clone(), None)
    };

    if let Some(path) = &inputs.paths.p2_state
        && config.p2_enabled
    {
        preflight_p2_state(path, true)?;
    }

    let registry = MemoryToolRegistry::from_config(
        &config,
        Box::new(shared_ledger.clone()),
        dependencies,
    )
    .map_err(map_memory_error)?;

    let p2_runtime_enabled = registry
        .handlers()
        .and_then(|handlers| handlers.p2_gate())
        .is_some_and(|gate| gate.is_enabled());
    let p2_enabled = config.p2_enabled;
    let wake_semantic = config.wake_semantic;

    Ok(AssembledRuntime {
        profile: inputs.profile,
        config,
        document: inputs.document,
        migration: inputs.migration,
        paths: inputs.paths,
        registry,
        memory_service,
        cold: shared_cold,
        ledger: shared_ledger,
        embedding_enabled: embedding.enabled,
        embedding_model: if embedding.enabled {
            Some(model)
        } else {
            None
        },
        embedding_feature,
        wake_semantic,
        p2_enabled,
        p2_runtime_enabled,
        ledger_pre_existed,
        cold_pre_existed,
    })
}

/// 从环境与覆盖项加载严格配置、解析路径并完成装配。
pub fn prepare_assembly_with<F: Fn(&str) -> Option<String>>(
    lookup: &F,
    profile: AssemblyProfile,
    overrides: &PathOverrides,
) -> Result<AssemblyInputs, AssemblyError> {
    let config_path = resolve_config_path_with(lookup, profile, overrides.config.as_deref())?;
    let loaded = load_config(&config_path)?;
    let paths =
        resolve_runtime_paths_with(lookup, profile, overrides, &loaded.document, &config_path)?;
    Ok(AssemblyInputs::with_process_embedding_env(
        profile,
        loaded.document,
        Some(loaded.migration),
        paths,
    ))
}

pub fn load_and_assemble_with<F: Fn(&str) -> Option<String>>(
    lookup: &F,
    profile: AssemblyProfile,
    overrides: &PathOverrides,
) -> Result<AssembledRuntime, AssemblyError> {
    assemble(prepare_assembly_with(lookup, profile, overrides)?)
}

/// 不写盘的启动自检：报告各路径是“不存在（可初始化）”还是“存在且有效”；损坏直接拒绝。
pub fn preflight_paths(
    paths: &ResolvedPaths,
    p2_enabled: bool,
) -> Result<Value, AssemblyError> {
    let ledger_existed = preflight_ledger_path(&paths.ledger, false)?;
    if ledger_existed {
        let ledger = Ledger::open(&paths.ledger).map_err(map_ledger_error)?;
        drop(ledger);
    }
    let cold_existed = preflight_cold_path(&paths.cold, false)?;
    let p2_state = if !p2_enabled {
        "disabled"
    } else {
        match &paths.p2_state {
            Some(path) => {
                if preflight_p2_state(path, false)? {
                    "existing"
                } else {
                    "initialize"
                }
            }
            None => "unset",
        }
    };
    Ok(json!({
        "ok": true,
        "ledger": if ledger_existed { "existing" } else { "initialize" },
        "cold": if cold_existed { "existing" } else { "initialize" },
        "p2State": p2_state,
        "vectorIndex": if paths.vector_index.exists() { "existing" } else { "initialize" },
        "aliasVectorIndex": if paths.alias_vector_index.exists() { "existing" } else { "initialize" },
    }))
}

/// 供 `config validate` 输出的安全摘要（无路径、无凭据、无正文）。
pub fn config_summary(loaded: &LoadedConfig) -> Value {
    let memory = loaded
        .document
        .dao_memory()
        .map(MemoryCoreConfig::from_plugin_config);
    let memory_summary = match memory {
        Some(Ok(config)) => json!({
            "enabled": config.enabled,
            "toolsEnabled": config.tools_enabled,
            "p2Enabled": config.p2_enabled,
            "p2ExpansionTools": config.p2_expansion_tools,
            "wakeSemantic": config.wake_semantic,
            "coldEnabled": config.cold_enabled,
            "forgettingEnabled": config.forgetting_enabled,
            "topK": config.top_k,
        }),
        Some(Err(_)) => json!({ "valid": false }),
        None => Value::Null,
    };
    let mut plugins: Vec<&str> = loaded.document.plugins.keys().map(String::as_str).collect();
    plugins.sort_unstable();
    json!({
        "ok": true,
        "configVersion": loaded.document.version,
        "migration": {
            "from": loaded.migration.from_version,
            "to": loaded.migration.to_version,
            "migrated": loaded.migration.migrated,
            "steps": loaded.migration.steps,
        },
        "plugins": plugins,
        "memory": memory_summary,
        "hasPersona": loaded.document.persona.is_some(),
        "skillEntries": loaded.document.skills.entries.len(),
        "extensions": loaded.document.extensions.len(),
    })
}

/// 便于上层构造已解析凭据表（测试/本地宿主）。
pub fn credential_map() -> CredentialMap {
    CredentialMap::new()
}

/// 便于上层读取默认 DSH home。
pub fn dsh_home(lookup: &dyn Fn(&str) -> Option<String>) -> PathBuf {
    dsh_home_with(lookup)
}

/// 便于上层保持 json 依赖同源。
pub fn empty_object() -> Map<String, Value> {
    Map::new()
}
