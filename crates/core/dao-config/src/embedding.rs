// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! Embedding 配置解析：显式配置 > 环境变量 > provider 默认。
//!
//! 传输层客户端不在本卡范围（无网络 I/O）；本模块只做严格 JSON 校验、凭据引用解析、
//! Qwen3 离散维度约束与脱敏输出。

use std::collections::BTreeMap;
use std::fmt;

use serde_json::{Map, Value, json};

use crate::error::{ConfigError, ConfigErrorCode, ConfigIssue};
use crate::plugins::EMBEDDING_FIELDS;
use crate::redact::{REDACTED, SecretString, safe_base_url, trim_trailing_slashes};
use crate::schema::{join_path, validate_object};

pub const ENV_ENABLED: &str = "DSH_DAO_EMBEDDING_ENABLED";
pub const ENV_PROVIDER: &str = "DSH_DAO_EMBEDDING_PROVIDER";
pub const ENV_MODEL: &str = "DSH_DAO_EMBEDDING_MODEL";
pub const ENV_BASE_URL: &str = "DSH_DAO_EMBEDDING_BASE_URL";
pub const ENV_API_KEY: &str = "DSH_DAO_EMBEDDING_API_KEY";
pub const ENV_BATCH_SIZE: &str = "DSH_DAO_EMBEDDING_BATCH_SIZE";
pub const ENV_DIMENSIONS: &str = "DSH_DAO_EMBEDDING_DIMENSIONS";
pub const ENV_TIMEOUT_MS: &str = "DSH_DAO_EMBEDDING_TIMEOUT_MS";
pub const ENV_MAX_RETRIES: &str = "DSH_DAO_EMBEDDING_MAX_RETRIES";
pub const ENV_RETRY_BASE_DELAY_MS: &str = "DSH_DAO_EMBEDDING_RETRY_BASE_DELAY_MS";
pub const ENV_CACHE_MAX_ENTRIES: &str = "DSH_DAO_EMBEDDING_CACHE_MAX_ENTRIES";
pub const ENV_CACHE_TTL_MS: &str = "DSH_DAO_EMBEDDING_CACHE_TTL_MS";
pub const ENV_NORMALIZE: &str = "DSH_DAO_EMBEDDING_NORMALIZE";
pub const ENV_TRUNCATE: &str = "DSH_DAO_EMBEDDING_TRUNCATE";
pub const ENV_AZURE_DEPLOYMENT: &str = "DSH_DAO_EMBEDDING_AZURE_DEPLOYMENT";
pub const ENV_AZURE_API_VERSION: &str = "DSH_DAO_EMBEDDING_AZURE_API_VERSION";
pub const DEFAULT_API_KEY_ENV: &str = ENV_API_KEY;

/// 支持的 embedding provider。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddingProvider {
    OpenAi,
    AzureOpenAi,
    Ollama,
    Cohere,
}

impl EmbeddingProvider {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::AzureOpenAi => "azure-openai",
            Self::Ollama => "ollama",
            Self::Cohere => "cohere",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "openai" => Some(Self::OpenAi),
            "azure-openai" => Some(Self::AzureOpenAi),
            "ollama" => Some(Self::Ollama),
            "cohere" => Some(Self::Cohere),
            _ => None,
        }
    }

    fn defaults(self) -> (&'static str, &'static str) {
        match self {
            Self::OpenAi => ("text-embedding-3-small", "https://api.openai.com/v1"),
            Self::AzureOpenAi => ("", ""),
            Self::Ollama => ("nomic-embed-text", "http://127.0.0.1:11434"),
            Self::Cohere => ("embed-english-v3.0", "https://api.cohere.ai/v2"),
        }
    }
}

/// 超长输入截断方向（与本卡明确纳入的统一口径一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddingTruncate {
    Left,
    Right,
}

impl EmbeddingTruncate {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            _ => None,
        }
    }
}

/// 凭据引用：仅允许 `env:<VAR>` 或 `credential:<name>`，内联字面量被拒绝。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretReference {
    Env(String),
    Credential(String),
}

impl SecretReference {
    pub fn parse(raw: &str) -> Option<Self> {
        if let Some(name) = raw.strip_prefix("env:") {
            if valid_env_name(name) {
                return Some(Self::Env(name.to_string()));
            }
            return None;
        }
        if let Some(name) = raw.strip_prefix("credential:") {
            if valid_credential_name(name) {
                return Some(Self::Credential(name.to_string()));
            }
            return None;
        }
        None
    }
}

fn valid_env_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 256 {
        return false;
    }
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn valid_credential_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 128 {
        return false;
    }
    name.chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

/// 合成环境变量表（不直接读取进程环境，便于测试与宿主持有）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmbeddingEnv {
    vars: BTreeMap<String, String>,
}

impl EmbeddingEnv {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_process() -> Self {
        let mut env = Self::new();
        for (key, value) in std::env::vars() {
            env.vars.insert(key, value);
        }
        env
    }

    pub fn with(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.vars.insert(key.into(), value.into());
        self
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.vars.get(key).map(String::as_str)
    }
}

/// 凭据引用解析器；宿主可注入自己的凭据存储。
pub trait CredentialResolver {
    fn resolve(&self, name: &str) -> Option<String>;
}

/// 内存凭据表（测试与本地宿主使用）。
#[derive(Debug, Default, Clone)]
pub struct CredentialMap {
    credentials: BTreeMap<String, String>,
}

impl CredentialMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.credentials.insert(name.into(), value.into());
        self
    }
}

impl CredentialResolver for CredentialMap {
    fn resolve(&self, name: &str) -> Option<String> {
        self.credentials.get(name).cloned()
    }
}

/// 解析并已校验的 embedding 配置。`Debug` 与 `redacted_json` 不输出凭据与原始 baseUrl。
#[derive(Clone, PartialEq)]
pub struct ResolvedEmbeddingConfig {
    pub enabled: bool,
    pub provider: EmbeddingProvider,
    pub model: String,
    pub api_key_env: String,
    pub batch_size: i64,
    pub dimensions: i64,
    pub timeout_ms: i64,
    pub max_retries: i64,
    pub retry_base_delay_ms: f64,
    pub cache_max_entries: i64,
    pub cache_ttl_ms: f64,
    pub normalize: bool,
    pub truncate: Option<EmbeddingTruncate>,
    pub azure_deployment: Option<String>,
    pub azure_api_version: Option<String>,
    pub has_credential_reference: bool,
    base_url: String,
    api_key: Option<SecretString>,
}

impl ResolvedEmbeddingConfig {
    /// 构造传输客户端时使用的完整 baseUrl（已去尾斜杠，可能含 userinfo）。
    pub fn request_base_url(&self) -> &str {
        &self.base_url
    }

    /// 展示/日志使用的安全 baseUrl（去 userinfo/query/fragment/尾斜杠）。
    pub fn safe_base_url(&self) -> String {
        safe_base_url(&self.base_url)
    }

    /// 解析后的凭据值；仅调用边界显式读取。
    pub fn api_key(&self) -> Option<&SecretString> {
        self.api_key.as_ref()
    }

    /// 脱敏 JSON 视图：不包含凭据与原始 baseUrl 的敏感部分。
    pub fn redacted_json(&self) -> Value {
        json!({
            "enabled": self.enabled,
            "provider": self.provider.as_str(),
            "model": self.model,
            "baseUrl": self.safe_base_url(),
            "apiKey": if self.api_key.is_some() { Value::String(REDACTED.to_string()) } else { Value::Null },
            "apiKeyPresent": self.api_key.is_some(),
            "apiKeyEnv": self.api_key_env,
            "batchSize": self.batch_size,
            "dimensions": self.dimensions,
            "timeoutMs": self.timeout_ms,
            "maxRetries": self.max_retries,
            "retryBaseDelayMs": self.retry_base_delay_ms,
            "cacheMaxEntries": self.cache_max_entries,
            "cacheTtlMs": self.cache_ttl_ms,
            "normalize": self.normalize,
            "truncate": self.truncate.map(EmbeddingTruncate::as_str),
            "azureDeployment": self.azure_deployment,
            "azureApiVersion": self.azure_api_version,
        })
    }
}

impl fmt::Debug for ResolvedEmbeddingConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolvedEmbeddingConfig")
            .field("enabled", &self.enabled)
            .field("provider", &self.provider)
            .field("model", &self.model)
            .field("base_url", &self.safe_base_url())
            .field("api_key", &self.api_key)
            .field("api_key_env", &self.api_key_env)
            .field("batch_size", &self.batch_size)
            .field("dimensions", &self.dimensions)
            .field("timeout_ms", &self.timeout_ms)
            .field("max_retries", &self.max_retries)
            .field("retry_base_delay_ms", &self.retry_base_delay_ms)
            .field("cache_max_entries", &self.cache_max_entries)
            .field("cache_ttl_ms", &self.cache_ttl_ms)
            .field("normalize", &self.normalize)
            .field("truncate", &self.truncate)
            .field("azure_deployment", &self.azure_deployment)
            .field("azure_api_version", &self.azure_api_version)
            .finish()
    }
}

/// 校验原始 embedding JSON（strict keys、类型、边界、`apiKey` 引用格式）。
pub fn validate_embedding_raw(
    raw: &Value,
    base_path: &str,
) -> Result<Map<String, Value>, ConfigError> {
    let mut issues = Vec::new();
    let map = validate_object(EMBEDDING_FIELDS, &[], raw, base_path, &mut issues);
    validate_secret_reference_map(&map, base_path, &mut issues);
    if issues.is_empty() {
        Ok(map)
    } else {
        Err(ConfigError::from_issues(issues))
    }
}

/// 对已经过 schema 校验的 embedding 对象补做 `apiKey` 引用格式校验。
pub fn validate_embedding_resolved_map(
    map: &Map<String, Value>,
    base_path: &str,
) -> Result<(), ConfigError> {
    let mut issues = Vec::new();
    validate_secret_reference_map(map, base_path, &mut issues);
    if issues.is_empty() {
        Ok(())
    } else {
        Err(ConfigError::from_issues(issues))
    }
}

fn validate_secret_reference_map(
    map: &Map<String, Value>,
    base_path: &str,
    issues: &mut Vec<ConfigIssue>,
) {
    let Some(value) = map.get("apiKey") else {
        return;
    };
    let Some(reference) = value.as_str() else {
        return;
    };
    if SecretReference::parse(reference).is_none() {
        issues.push(ConfigIssue::new(
            ConfigErrorCode::ConfigSecretReferenceInvalid,
            join_path(base_path, "apiKey"),
            "apiKey must be an env:<VAR> or credential:<name> reference; inline secret values are forbidden",
        ));
    }
}

/// 解析 embedding 配置。`raw` 必须是严格 JSON 对象；无任何网络 I/O。
pub fn resolve_embedding(
    raw: &Value,
    env: &EmbeddingEnv,
    credentials: Option<&dyn CredentialResolver>,
    base_path: &str,
) -> Result<ResolvedEmbeddingConfig, ConfigError> {
    let map = validate_embedding_raw(raw, base_path)?;

    let (provider_raw, provider_path) = if let Some(value) = map.get("provider").and_then(Value::as_str) {
        (value.to_string(), join_path(base_path, "provider"))
    } else if let Some(value) = env.get(ENV_PROVIDER) {
        (value.to_string(), format!("env.{ENV_PROVIDER}"))
    } else {
        ("openai".to_string(), join_path(base_path, "provider"))
    };
    let Some(provider) = EmbeddingProvider::parse(&provider_raw) else {
        return Err(ConfigError::single(
            ConfigErrorCode::EmbeddingConfigInvalid,
            provider_path,
            "unsupported embedding provider; expected one of: openai, azure-openai, ollama, cohere",
        ));
    };

    let enabled = map
        .get("enabled")
        .and_then(Value::as_bool)
        .or_else(|| env_bool(env, ENV_ENABLED))
        .unwrap_or(false);

    let (default_model, default_base_url) = provider.defaults();

    let (model, model_path) = if let Some(value) = map.get("model").and_then(Value::as_str) {
        (value.to_string(), join_path(base_path, "model"))
    } else if let Some(value) = env.get(ENV_MODEL) {
        (value.to_string(), format!("env.{ENV_MODEL}"))
    } else {
        (default_model.to_string(), join_path(base_path, "model"))
    };
    if model.is_empty() {
        return Err(ConfigError::single(
            ConfigErrorCode::EmbeddingConfigInvalid,
            model_path,
            "embedding model is required",
        ));
    }

    let (base_url_raw, base_url_path) = if let Some(value) = map.get("baseUrl").and_then(Value::as_str) {
        (value.to_string(), join_path(base_path, "baseUrl"))
    } else if let Some(value) = env.get(ENV_BASE_URL) {
        (value.to_string(), format!("env.{ENV_BASE_URL}"))
    } else {
        (default_base_url.to_string(), join_path(base_path, "baseUrl"))
    };
    if base_url_raw.is_empty() {
        return Err(ConfigError::single(
            ConfigErrorCode::EmbeddingConfigInvalid,
            base_url_path,
            "embedding baseUrl is required",
        ));
    }
    let base_url = trim_trailing_slashes(&base_url_raw);

    let explicit_api_key_env = map.get("apiKeyEnv").and_then(Value::as_str);
    let explicit_api_key_ref = map
        .get("apiKey")
        .and_then(Value::as_str)
        .and_then(SecretReference::parse);
    let has_explicit_api_key_ref = explicit_api_key_ref.is_some();
    let api_key = resolve_api_key(
        explicit_api_key_ref,
        explicit_api_key_env,
        env,
        credentials,
        base_path,
    )?;
    let api_key_env = explicit_api_key_env
        .map(str::to_string)
        .unwrap_or_else(|| DEFAULT_API_KEY_ENV.to_string());

    let truncate = if let Some(value) = map.get("truncate").and_then(Value::as_str) {
        Some(parse_truncate(value, join_path(base_path, "truncate"))?)
    } else if let Some(value) = env.get(ENV_TRUNCATE) {
        Some(parse_truncate(value, format!("env.{ENV_TRUNCATE}"))?)
    } else {
        None
    };

    let azure_deployment = map
        .get("azureDeployment")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| non_empty_env(env, ENV_AZURE_DEPLOYMENT));
    let azure_api_version = map
        .get("azureApiVersion")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| non_empty_env(env, ENV_AZURE_API_VERSION));

    let dimensions = resolve_int(
        &map,
        "dimensions",
        ENV_DIMENSIONS,
        env,
        default_dimensions(&model),
        1,
        base_path,
    )?;
    if let Some(allowed) = allowed_dimensions(&model) {
        if !allowed.contains(&dimensions) {
            return Err(ConfigError::single(
                ConfigErrorCode::EmbeddingConfigInvalid,
                join_path(base_path, "dimensions"),
                format!(
                    "Qwen3-Embedding dimensions for this model must be one of: {}",
                    allowed
                        .iter()
                        .map(|value| value.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
    }

    let batch_size = resolve_int(&map, "batchSize", ENV_BATCH_SIZE, env, 64, 1, base_path)?;
    let timeout_ms = resolve_int(&map, "timeoutMs", ENV_TIMEOUT_MS, env, 30_000, 1, base_path)?;
    let max_retries = resolve_int(
        &map,
        "maxRetries",
        ENV_MAX_RETRIES,
        env,
        2,
        0,
        base_path,
    )?;
    let retry_base_delay_ms = resolve_number(
        &map,
        "retryBaseDelayMs",
        ENV_RETRY_BASE_DELAY_MS,
        env,
        250.0,
        0.0,
        base_path,
    )?;
    let cache_max_entries = resolve_int(
        &map,
        "cacheMaxEntries",
        ENV_CACHE_MAX_ENTRIES,
        env,
        1000,
        0,
        base_path,
    )?;
    let cache_ttl_ms = resolve_number(
        &map,
        "cacheTtlMs",
        ENV_CACHE_TTL_MS,
        env,
        300_000.0,
        0.0,
        base_path,
    )?;
    let normalize = map
        .get("normalize")
        .and_then(Value::as_bool)
        .or_else(|| env_bool(env, ENV_NORMALIZE))
        .unwrap_or(true);

    if enabled && provider != EmbeddingProvider::Ollama && api_key.is_none() && explicit_api_key_env.is_none() {
        return Err(ConfigError::single(
            ConfigErrorCode::EmbeddingCredentialMissing,
            join_path(base_path, "apiKey"),
            format!(
                "{} requires an API key; configure apiKeyEnv or an env:/credential: reference",
                provider.as_str()
            ),
        ));
    }
    if enabled && provider == EmbeddingProvider::AzureOpenAi {
        if azure_deployment.is_none() {
            return Err(ConfigError::single(
                ConfigErrorCode::EmbeddingConfigInvalid,
                join_path(base_path, "azureDeployment"),
                "azure-openai requires azureDeployment",
            ));
        }
        if azure_api_version.is_none() {
            return Err(ConfigError::single(
                ConfigErrorCode::EmbeddingConfigInvalid,
                join_path(base_path, "azureApiVersion"),
                "azure-openai requires azureApiVersion",
            ));
        }
    }

    Ok(ResolvedEmbeddingConfig {
        enabled,
        provider,
        model,
        api_key_env,
        batch_size,
        dimensions,
        timeout_ms,
        max_retries,
        retry_base_delay_ms,
        cache_max_entries,
        cache_ttl_ms,
        normalize,
        truncate,
        azure_deployment: azure_deployment.clone(),
        azure_api_version,
        has_credential_reference: has_explicit_api_key_ref
            || explicit_api_key_env.is_some()
            || api_key.is_some(),
        base_url,
        api_key,
    })
}

fn resolve_api_key(
    reference: Option<SecretReference>,
    explicit_api_key_env: Option<&str>,
    env: &EmbeddingEnv,
    credentials: Option<&dyn CredentialResolver>,
    base_path: &str,
) -> Result<Option<SecretString>, ConfigError> {
    if let Some(reference) = reference {
        return match reference {
            SecretReference::Env(name) => match env.get(&name).filter(|value| !value.is_empty()) {
                Some(value) => Ok(Some(SecretString::new(value.to_string()))),
                None => Err(ConfigError::single(
                    ConfigErrorCode::EmbeddingCredentialMissing,
                    join_path(base_path, "apiKey"),
                    format!("credential reference env:{name} is not set"),
                )),
            },
            SecretReference::Credential(name) => match credentials
                .and_then(|resolver| resolver.resolve(&name))
                .filter(|value| !value.is_empty())
            {
                Some(value) => Ok(Some(SecretString::new(value))),
                None => Err(ConfigError::single(
                    ConfigErrorCode::EmbeddingCredentialMissing,
                    join_path(base_path, "apiKey"),
                    format!("credential reference credential:{name} is not available"),
                )),
            },
        };
    }
    let env_name = explicit_api_key_env.unwrap_or(DEFAULT_API_KEY_ENV);
    Ok(env
        .get(env_name)
        .filter(|value| !value.is_empty())
        .map(|value| SecretString::new(value.to_string())))
}

fn parse_truncate(value: &str, path: String) -> Result<EmbeddingTruncate, ConfigError> {
    EmbeddingTruncate::parse(value).ok_or_else(|| {
        ConfigError::single(
            ConfigErrorCode::EmbeddingConfigInvalid,
            path,
            "truncate must be left or right",
        )
    })
}

fn resolve_int(
    map: &Map<String, Value>,
    field: &str,
    env_key: &str,
    env: &EmbeddingEnv,
    default: i64,
    minimum: i64,
    base_path: &str,
) -> Result<i64, ConfigError> {
    if let Some(value) = map.get(field).and_then(Value::as_i64) {
        // schema 已校验范围；此处保留二次保护。
        if value < minimum {
            return Err(ConfigError::single(
                ConfigErrorCode::EmbeddingConfigInvalid,
                join_path(base_path, field),
                format!("{field} must be an integer >= {minimum}"),
            ));
        }
        return Ok(value);
    }
    if let Some(raw) = env.get(env_key) {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let parsed = trimmed.parse::<f64>().map_err(|_| {
                ConfigError::single(
                    ConfigErrorCode::EmbeddingConfigInvalid,
                    format!("env.{env_key}"),
                    format!("{env_key} must be an integer >= {minimum}"),
                )
            })?;
            if !parsed.is_finite() || parsed.fract() != 0.0 || parsed < minimum as f64 {
                return Err(ConfigError::single(
                    ConfigErrorCode::EmbeddingConfigInvalid,
                    format!("env.{env_key}"),
                    format!("{env_key} must be an integer >= {minimum}"),
                ));
            }
            return Ok(parsed as i64);
        }
    }
    Ok(default)
}

fn resolve_number(
    map: &Map<String, Value>,
    field: &str,
    env_key: &str,
    env: &EmbeddingEnv,
    default: f64,
    minimum: f64,
    base_path: &str,
) -> Result<f64, ConfigError> {
    if let Some(value) = map.get(field).and_then(Value::as_f64) {
        if !value.is_finite() || value < minimum {
            return Err(ConfigError::single(
                ConfigErrorCode::EmbeddingConfigInvalid,
                join_path(base_path, field),
                format!("{field} must be a finite number >= {minimum}"),
            ));
        }
        return Ok(value);
    }
    if let Some(raw) = env.get(env_key) {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let parsed = trimmed.parse::<f64>().map_err(|_| {
                ConfigError::single(
                    ConfigErrorCode::EmbeddingConfigInvalid,
                    format!("env.{env_key}"),
                    format!("{env_key} must be a finite number >= {minimum}"),
                )
            })?;
            if !parsed.is_finite() || parsed < minimum {
                return Err(ConfigError::single(
                    ConfigErrorCode::EmbeddingConfigInvalid,
                    format!("env.{env_key}"),
                    format!("{env_key} must be a finite number >= {minimum}"),
                ));
            }
            return Ok(parsed);
        }
    }
    Ok(default)
}

fn env_bool(env: &EmbeddingEnv, key: &str) -> Option<bool> {
    let raw = env.get(key)?.trim().to_ascii_lowercase();
    match raw.as_str() {
        "1" | "true" | "yes" => Some(true),
        "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn non_empty_env(env: &EmbeddingEnv, key: &str) -> Option<String> {
    env.get(key)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn default_dimensions(model: &str) -> i64 {
    if model.to_ascii_lowercase().contains("qwen/qwen3-embedding-0.6b") {
        1024
    } else {
        1536
    }
}

fn allowed_dimensions(model: &str) -> Option<&'static [i64]> {
    let lowered = model.to_ascii_lowercase();
    if lowered.contains("qwen/qwen3-embedding-0.6b") {
        Some(&[64, 128, 256, 512, 768, 1024])
    } else if lowered.contains("qwen/qwen3-embedding-4b") {
        Some(&[64, 128, 256, 512, 768, 1024, 1536, 2048, 2560])
    } else if lowered.contains("qwen/qwen3-embedding-8b") {
        Some(&[64, 128, 256, 512, 768, 1024, 1536, 2048, 2560, 4096])
    } else {
        None
    }
}
