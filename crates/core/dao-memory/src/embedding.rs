// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! Embedding 客户端抽象：4 个 Provider、批量、重试、缓存、归一化与维度校验。
//!
//! 语义对照 `embedding.ts`：
//! - 配置解析复用 T-I16 `dao-config`（显式配置 > 环境变量 > Provider 默认、
//!   Qwen3 离散维度、凭据仅接受 `env:`/`credential:`/`apiKeyEnv` 引用与脱敏）；
//! - 传输层通过 [`EmbeddingTransport`] 注入：默认实现不产生任何网络 I/O；
//!   `embedding` feature 启用时提供基于 `rustls` 的最小 HTTP/TLS 传输；
//! - 错误码只用契约基线 §6.5 的 10 个 `EMBEDDING_*` 与 §6.6.2 的
//!   `EMBEDDING_CREDENTIAL_MISSING`（不新增稳定码）。

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dao_config::embedding::{resolve_embedding, validate_embedding_raw};
use dao_config::redact::safe_base_url;
use serde_json::{Value, json};

use crate::vector_index::OrderedStore;

pub use dao_config::embedding::{
    CredentialMap, CredentialResolver, EmbeddingEnv, EmbeddingProvider, EmbeddingTruncate,
    ResolvedEmbeddingConfig, SecretReference, validate_embedding_resolved_map,
};

/// Embedding 稳定错误码：契约基线 §6.5（10 个）与 §6.6.2（1 个）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EmbeddingErrorCode {
    /// `EMBEDDING_CONFIG_INVALID`（§6.5 #1）
    ConfigInvalid,
    /// `EMBEDDING_RESPONSE_INVALID`（§6.5 #2）
    ResponseInvalid,
    /// `EMBEDDING_DIMENSION_MISMATCH`（§6.5 #3）
    DimensionMismatch,
    /// `EMBEDDING_MODELS_UNAVAILABLE`（§6.5 #4）
    ModelsUnavailable,
    /// `EMBEDDING_DISABLED`（§6.5 #5）
    Disabled,
    /// `EMBEDDING_INPUT_INVALID`（§6.5 #6）
    InputInvalid,
    /// `EMBEDDING_ABORTED`（§6.5 #7）
    Aborted,
    /// `EMBEDDING_TIMEOUT`（§6.5 #8）
    Timeout,
    /// `EMBEDDING_REQUEST_FAILED`（§6.5 #9）
    RequestFailed,
    /// `EMBEDDING_TEST_FAILED`（§6.5 #10，UI 连接测试兜底）
    TestFailed,
    /// `EMBEDDING_CREDENTIAL_MISSING`（§6.6.2 #23，T-I16 新增）
    CredentialMissing,
}

impl EmbeddingErrorCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ConfigInvalid => "EMBEDDING_CONFIG_INVALID",
            Self::ResponseInvalid => "EMBEDDING_RESPONSE_INVALID",
            Self::DimensionMismatch => "EMBEDDING_DIMENSION_MISMATCH",
            Self::ModelsUnavailable => "EMBEDDING_MODELS_UNAVAILABLE",
            Self::Disabled => "EMBEDDING_DISABLED",
            Self::InputInvalid => "EMBEDDING_INPUT_INVALID",
            Self::Aborted => "EMBEDDING_ABORTED",
            Self::Timeout => "EMBEDDING_TIMEOUT",
            Self::RequestFailed => "EMBEDDING_REQUEST_FAILED",
            Self::TestFailed => "EMBEDDING_TEST_FAILED",
            Self::CredentialMissing => "EMBEDDING_CREDENTIAL_MISSING",
        }
    }

    /// 是否登记在契约基线 §6.5 的 10 个旧基线码中。
    pub const fn is_baseline(self) -> bool {
        !matches!(self, Self::CredentialMissing)
    }
}

impl fmt::Display for EmbeddingErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 带稳定错误码与上游 HTTP 状态（可选）的 embedding 失败。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddingError {
    code: EmbeddingErrorCode,
    message: String,
    status: Option<u16>,
}

impl EmbeddingError {
    pub fn new(
        code: EmbeddingErrorCode,
        message: impl Into<String>,
        status: Option<u16>,
    ) -> Self {
        Self {
            code,
            message: message.into(),
            status,
        }
    }

    pub fn code(&self) -> EmbeddingErrorCode {
        self.code
    }

    pub fn code_str(&self) -> &'static str {
        self.code.as_str()
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn status(&self) -> Option<u16> {
        self.status
    }
}

impl fmt::Display for EmbeddingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for EmbeddingError {}

/// 客户端结果别名。
pub type EmbeddingResult<T> = Result<T, EmbeddingError>;

/// 调用方可取消的令牌（对应 TS `AbortSignal` 的取消语义）。
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// HTTP 方法（传输层最小面）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
}

/// 一次传输层请求；`headers` 可能含凭据，禁止在日志/错误中输出。
#[derive(Clone)]
pub struct EmbeddingHttpRequest {
    pub method: HttpMethod,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    pub timeout_ms: i64,
}

impl fmt::Debug for EmbeddingHttpRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EmbeddingHttpRequest")
            .field("method", &self.method)
            .field("url", &"<url>")
            .field("headers", &format_args!("[{} header(s) redacted]", self.headers.len()))
            .field("body", &self.body.as_ref().map(|_| "<body>"))
            .field("timeout_ms", &self.timeout_ms)
            .finish()
    }
}

/// 传输层响应（只含状态与原始字节；`ok` 由 2xx 状态推导）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddingHttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

impl EmbeddingHttpResponse {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// 传输层错误类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddingTransportErrorKind {
    Network,
    Timeout,
}

/// 传输层错误（消息不得包含凭据）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddingTransportError {
    pub kind: EmbeddingTransportErrorKind,
    pub message: String,
}

impl EmbeddingTransportError {
    pub fn network(message: impl Into<String>) -> Self {
        Self {
            kind: EmbeddingTransportErrorKind::Network,
            message: message.into(),
        }
    }

    pub fn timeout(message: impl Into<String>) -> Self {
        Self {
            kind: EmbeddingTransportErrorKind::Timeout,
            message: message.into(),
        }
    }
}

/// 传输层接缝：测试注入替身；默认实现不触网。
pub trait EmbeddingTransport: Send + Sync {
    fn send(
        &self,
        request: &EmbeddingHttpRequest,
    ) -> Result<EmbeddingHttpResponse, EmbeddingTransportError>;
}

#[cfg(not(feature = "embedding"))]
struct UnavailableTransport;

#[cfg(not(feature = "embedding"))]
impl EmbeddingTransport for UnavailableTransport {
    fn send(
        &self,
        _request: &EmbeddingHttpRequest,
    ) -> Result<EmbeddingHttpResponse, EmbeddingTransportError> {
        Err(EmbeddingTransportError::network(
            "embedding HTTP/TLS transport is unavailable; enable the dao-memory `embedding` feature",
        ))
    }
}

fn default_transport() -> Arc<dyn EmbeddingTransport> {
    #[cfg(feature = "embedding")]
    {
        Arc::new(crate::embedding_http::HttpTransport::new())
    }
    #[cfg(not(feature = "embedding"))]
    {
        Arc::new(UnavailableTransport)
    }
}

/// 客户端构造选项（传输、凭据解析、时钟与休眠接缝）。
#[derive(Clone, Default)]
pub struct EmbeddingClientOptions {
    pub transport: Option<Arc<dyn EmbeddingTransport>>,
    pub resolve_api_key: Option<Arc<dyn CredentialResolver + Send + Sync>>,
    pub sleep: Option<Arc<dyn Fn(f64) + Send + Sync>>,
    pub now: Option<Arc<dyn Fn() -> f64 + Send + Sync>>,
}

impl fmt::Debug for EmbeddingClientOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EmbeddingClientOptions")
            .field("transport", &self.transport.is_some())
            .field("resolve_api_key", &self.resolve_api_key.is_some())
            .field("sleep", &self.sleep.is_some())
            .field("now", &self.now.is_some())
            .finish()
    }
}

/// 缓存计数快照。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmbeddingCacheStats {
    pub size: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
}

/// `probe` 结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddingProbe {
    pub dimensions: usize,
    pub model: String,
}

#[derive(Clone)]
struct CacheEntry {
    vector: Vec<f64>,
    expires_at: f64,
}

struct EmbeddingCache {
    entries: OrderedStore<CacheEntry>,
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl EmbeddingCache {
    fn new() -> Self {
        Self {
            entries: OrderedStore::new(),
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    fn stats(&self) -> EmbeddingCacheStats {
        EmbeddingCacheStats {
            size: self.entries.len(),
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
        }
    }
}

struct Adapter {
    url: String,
    display_url: String,
    headers: Vec<(String, String)>,
    body: fn(&ResolvedEmbeddingConfig, &[String]) -> Value,
}

fn encode_uri_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        let ch = byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')') {
            out.push(ch);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn adapter_body(provider: EmbeddingProvider, config: &ResolvedEmbeddingConfig, batch: &[String]) -> Value {
    match provider {
        EmbeddingProvider::OpenAi => {
            let mut body = json!({
                "model": config.model,
                "input": batch,
                "dimensions": config.dimensions,
            });
            if let Some(truncate) = config.truncate
                && let Some(object) = body.as_object_mut()
            {
                object.insert("truncate".to_owned(), Value::String(truncate.as_str().to_owned()));
            }
            body
        }
        EmbeddingProvider::AzureOpenAi => json!({
            "input": batch,
            "dimensions": config.dimensions,
        }),
        EmbeddingProvider::Ollama => json!({
            "model": config.model,
            "input": batch,
        }),
        EmbeddingProvider::Cohere => json!({
            "model": config.model,
            "texts": batch,
            "input_type": "search_document",
            "embedding_types": ["float"],
        }),
    }
}

fn provider_body_openai(config: &ResolvedEmbeddingConfig, batch: &[String]) -> Value {
    adapter_body(EmbeddingProvider::OpenAi, config, batch)
}

fn provider_body_azure(config: &ResolvedEmbeddingConfig, batch: &[String]) -> Value {
    adapter_body(EmbeddingProvider::AzureOpenAi, config, batch)
}

fn provider_body_ollama(config: &ResolvedEmbeddingConfig, batch: &[String]) -> Value {
    adapter_body(EmbeddingProvider::Ollama, config, batch)
}

fn provider_body_cohere(config: &ResolvedEmbeddingConfig, batch: &[String]) -> Value {
    adapter_body(EmbeddingProvider::Cohere, config, batch)
}

fn sanitized_url(url: &str, config: &ResolvedEmbeddingConfig) -> String {
    let raw_base = config.request_base_url();
    let safe_base = config.safe_base_url();
    if raw_base.is_empty() {
        return url.to_owned();
    }
    let replacement = if safe_base.is_empty() {
        "<base-url>"
    } else {
        safe_base.as_str()
    };
    url.replacen(raw_base, replacement, 1)
}

fn build_adapter(
    config: &ResolvedEmbeddingConfig,
    api_key: Option<&str>,
) -> EmbeddingResult<Adapter> {
    let base = config.request_base_url();
    let provider = config.provider;
    let (url, headers, body): (String, Vec<(String, String)>, fn(&ResolvedEmbeddingConfig, &[String]) -> Value) =
        match provider {
            EmbeddingProvider::OpenAi => {
                let key = api_key.ok_or_else(|| {
                    EmbeddingError::new(
                        EmbeddingErrorCode::ConfigInvalid,
                        "openai requires an API key",
                        None,
                    )
                })?;
                (
                    format!("{base}/embeddings"),
                    vec![
                        ("authorization".to_owned(), format!("Bearer {key}")),
                        ("content-type".to_owned(), "application/json".to_owned()),
                    ],
                    provider_body_openai,
                )
            }
            EmbeddingProvider::AzureOpenAi => {
                let key = api_key.ok_or_else(|| {
                    EmbeddingError::new(
                        EmbeddingErrorCode::ConfigInvalid,
                        "azure-openai requires an API key",
                        None,
                    )
                })?;
                let deployment = config.azure_deployment.as_deref().ok_or_else(|| {
                    EmbeddingError::new(
                        EmbeddingErrorCode::ConfigInvalid,
                        "azure-openai requires azureDeployment",
                        None,
                    )
                })?;
                let version = config.azure_api_version.as_deref().ok_or_else(|| {
                    EmbeddingError::new(
                        EmbeddingErrorCode::ConfigInvalid,
                        "azure-openai requires azureApiVersion",
                        None,
                    )
                })?;
                (
                    format!(
                        "{base}/openai/deployments/{}/embeddings?api-version={}",
                        encode_uri_component(deployment),
                        encode_uri_component(version)
                    ),
                    vec![
                        ("api-key".to_owned(), key.to_owned()),
                        ("content-type".to_owned(), "application/json".to_owned()),
                    ],
                    provider_body_azure,
                )
            }
            EmbeddingProvider::Ollama => (
                format!("{base}/api/embed"),
                vec![("content-type".to_owned(), "application/json".to_owned())],
                provider_body_ollama,
            ),
            EmbeddingProvider::Cohere => {
                let key = api_key.ok_or_else(|| {
                    EmbeddingError::new(
                        EmbeddingErrorCode::ConfigInvalid,
                        "cohere requires an API key",
                        None,
                    )
                })?;
                (
                    format!("{base}/embed"),
                    vec![
                        ("authorization".to_owned(), format!("Bearer {key}")),
                        ("content-type".to_owned(), "application/json".to_owned()),
                    ],
                    provider_body_cohere,
                )
            }
        };
    let display_url = sanitized_url(&url, config);
    Ok(Adapter {
        url,
        display_url,
        headers,
        body,
    })
}

/// 解析后的 embedding 客户端（同步、无运行时依赖）。
pub struct EmbeddingClient {
    config: ResolvedEmbeddingConfig,
    transport: Arc<dyn EmbeddingTransport>,
    resolve_api_key: Option<Arc<dyn CredentialResolver + Send + Sync>>,
    sleep: Arc<dyn Fn(f64) + Send + Sync>,
    now: Arc<dyn Fn() -> f64 + Send + Sync>,
    cache: Mutex<EmbeddingCache>,
}

impl fmt::Debug for EmbeddingClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EmbeddingClient")
            .field("config", &self.config)
            .field("cache", &self.cache_stats())
            .finish()
    }
}

impl EmbeddingClient {
    /// 使用给定已解析配置构造客户端；构造不做任何网络 I/O。
    pub fn new(config: ResolvedEmbeddingConfig) -> Self {
        Self::with_options(config, EmbeddingClientOptions::default())
    }

    /// 使用给定已解析配置与注入的传输/时钟/凭据解析器构造客户端。
    pub fn with_options(config: ResolvedEmbeddingConfig, options: EmbeddingClientOptions) -> Self {
        let transport = options.transport.unwrap_or_else(default_transport);
        let sleep = options.sleep.unwrap_or_else(|| {
            Arc::new(|ms: f64| {
                if ms > 0.0 {
                    thread::sleep(Duration::from_secs_f64(ms / 1000.0));
                }
            })
        });
        let now = options.now.unwrap_or_else(|| {
            Arc::new(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|duration| duration.as_millis() as f64)
                    .unwrap_or(0.0)
            })
        });
        Self {
            config,
            transport,
            resolve_api_key: options.resolve_api_key,
            sleep,
            now,
            cache: Mutex::new(EmbeddingCache::new()),
        }
    }

    pub fn config(&self) -> &ResolvedEmbeddingConfig {
        &self.config
    }

    pub fn cache_stats(&self) -> EmbeddingCacheStats {
        self.cache.lock().map(|cache| cache.stats()).unwrap_or(EmbeddingCacheStats {
            size: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
        })
    }

    pub fn clear_cache(&self) {
        if let Ok(mut cache) = self.cache.lock() {
            *cache = EmbeddingCache::new();
        }
    }

    /// 批量 embedding，保持输入顺序；内部按 `batchSize` 分批、去重并走缓存。
    pub fn embed(&self, texts: &[String], cancel: Option<&CancelToken>) -> EmbeddingResult<Vec<Vec<f64>>> {
        if !self.config.enabled {
            return Err(EmbeddingError::new(
                EmbeddingErrorCode::Disabled,
                "embedding is disabled in this deployment",
                None,
            ));
        }
        for text in texts {
            if dao_core::cold::js_trim(text).is_empty() {
                return Err(EmbeddingError::new(
                    EmbeddingErrorCode::InputInvalid,
                    "embedding text must be a non-empty string",
                    None,
                ));
            }
        }
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let mut result: Vec<Vec<f64>> = vec![Vec::new(); texts.len()];
        let mut missing: Vec<(String, Vec<usize>)> = Vec::new();
        let mut missing_index: HashMap<String, usize> = HashMap::new();
        for (index, text) in texts.iter().enumerate() {
            if let Some(cached) = self.read_cache(text) {
                result[index] = cached;
            } else if let Some(&position) = missing_index.get(text) {
                missing[position].1.push(index);
            } else {
                missing_index.insert(text.clone(), missing.len());
                missing.push((text.clone(), vec![index]));
            }
        }
        let unique: Vec<String> = missing.iter().map(|(text, _)| text.clone()).collect();
        let mut produced: HashMap<String, Vec<f64>> = HashMap::new();
        let batch_size = self.config.batch_size.max(1) as usize;
        for batch in unique.chunks(batch_size) {
            let batch_vec = batch.to_vec();
            let vectors = self.request(&batch_vec, cancel)?;
            for (index, text) in batch_vec.iter().enumerate() {
                let raw = vectors.get(index).cloned().unwrap_or_default();
                let vector = checked_vector(raw, self.config.dimensions)?;
                let final_vector = if self.config.normalize {
                    l2_normalize(vector)
                } else {
                    vector
                };
                produced.insert(text.clone(), final_vector.clone());
                self.write_cache(text, final_vector);
            }
        }
        for (text, indexes) in &missing {
            let vector = produced.get(text).cloned().unwrap_or_default();
            for &index in indexes {
                result[index] = vector.clone();
            }
        }
        Ok(result)
    }

    /// 单条 embedding。
    pub fn embed_one(&self, text: &str, cancel: Option<&CancelToken>) -> EmbeddingResult<Vec<f64>> {
        let texts = [text.to_owned()];
        let vectors = self.embed(&texts, cancel)?;
        vectors.into_iter().next().ok_or_else(|| {
            EmbeddingError::new(
                EmbeddingErrorCode::ResponseInvalid,
                "embedding provider returned no vector",
                None,
            )
        })
    }

    /// 探测端点实际向量长度与模型 id；不强制配置维度。
    ///
    /// 禁用态直接返回 `EMBEDDING_DISABLED`，不解析凭据、不创建传输、不发起连接。
    pub fn probe(&self, cancel: Option<&CancelToken>) -> EmbeddingResult<EmbeddingProbe> {
        if !self.config.enabled {
            return Err(EmbeddingError::new(
                EmbeddingErrorCode::Disabled,
                "embedding is disabled in this deployment",
                None,
            ));
        }
        let vectors = self.request(&["dao-memory embedding probe".to_owned()], cancel)?;
        let Some(vector) = vectors.first() else {
            return Err(EmbeddingError::new(
                EmbeddingErrorCode::ResponseInvalid,
                "embedding provider returned no probe vector",
                None,
            ));
        };
        Ok(EmbeddingProbe {
            dimensions: vector.len(),
            model: self.config.model.clone(),
        })
    }

    /// 列出 OpenAI 兼容 `/models` 端点的模型 id（仅 openai/cohere）。
    ///
    /// 禁用态直接返回本地空结果，不读取凭据、不发起连接。
    pub fn list_models(&self, cancel: Option<&CancelToken>) -> EmbeddingResult<Vec<String>> {
        if !self.config.enabled {
            return Ok(Vec::new());
        }
        if !matches!(self.config.provider, EmbeddingProvider::OpenAi | EmbeddingProvider::Cohere) {
            return Err(EmbeddingError::new(
                EmbeddingErrorCode::ModelsUnavailable,
                format!("{} has no model listing endpoint", self.config.provider.as_str()),
                None,
            ));
        }
        let api_key = self.credential();
        let mut headers = Vec::new();
        if let Some(key) = api_key.as_deref() {
            headers.push(("authorization".to_owned(), format!("Bearer {key}")));
        }
        headers.push(("content-type".to_owned(), "application/json".to_owned()));
        let url = format!("{}/models", self.config.request_base_url());
        let request = EmbeddingHttpRequest {
            method: HttpMethod::Get,
            url: url.clone(),
            headers,
            body: None,
            timeout_ms: self.config.timeout_ms,
        };
        let response = self.send_with_timeout(&request, cancel, &sanitized_url(&url, &self.config))?;
        if !response.is_success() {
            return Err(EmbeddingError::new(
                EmbeddingErrorCode::ModelsUnavailable,
                format!("model listing failed with HTTP {}", response.status),
                Some(response.status),
            ));
        }
        let payload: Value = serde_json::from_slice(&response.body).map_err(|_| {
            EmbeddingError::new(
                EmbeddingErrorCode::ModelsUnavailable,
                "model listing response is not JSON",
                Some(response.status),
            )
        })?;
        let Some(object) = payload.as_object() else {
            return Err(EmbeddingError::new(
                EmbeddingErrorCode::ResponseInvalid,
                "model listing response is not an object",
                Some(response.status),
            ));
        };
        let Some(data) = object.get("data").and_then(Value::as_array) else {
            return Err(EmbeddingError::new(
                EmbeddingErrorCode::ModelsUnavailable,
                "model listing response has no data array",
                Some(response.status),
            ));
        };
        let mut ids: Vec<String> = Vec::new();
        for item in data {
            let Some(entry) = item.as_object() else {
                continue;
            };
            let Some(id) = entry.get("id").and_then(Value::as_str) else {
                continue;
            };
            if id.is_empty() || ids.iter().any(|existing| existing == id) {
                continue;
            }
            ids.push(id.to_owned());
        }
        Ok(ids)
    }

    fn credential(&self) -> Option<String> {
        if let Some(secret) = self.config.api_key() {
            return Some(secret.expose().to_owned());
        }
        self.resolve_api_key
            .as_ref()
            .and_then(|resolver| resolver.resolve(&self.config.api_key_env))
    }

    fn cache_key(&self, text: &str) -> String {
        format!(
            "{}\u{0000}{}\u{0000}{}\u{0000}{text}",
            self.config.provider.as_str(),
            self.config.model,
            self.config.dimensions
        )
    }

    fn read_cache(&self, text: &str) -> Option<Vec<f64>> {
        let key = self.cache_key(text);
        let now = (self.now)();
        let Ok(mut cache) = self.cache.lock() else {
            return None;
        };
        let Some(entry) = cache.entries.get(&key).cloned() else {
            cache.misses += 1;
            return None;
        };
        if entry.expires_at <= now {
            cache.entries.remove(&key);
            cache.misses += 1;
            return None;
        }
        cache.entries.remove(&key);
        cache.entries.set_move_back(key, entry.clone());
        cache.hits += 1;
        Some(entry.vector)
    }

    fn write_cache(&self, text: &str, vector: Vec<f64>) {
        if self.config.cache_max_entries == 0 || self.config.cache_ttl_ms == 0.0 {
            return;
        }
        let now = (self.now)();
        let key = self.cache_key(text);
        let Ok(mut cache) = self.cache.lock() else {
            return;
        };
        cache.entries.set_move_back(
            key,
            CacheEntry {
                vector,
                expires_at: now + self.config.cache_ttl_ms,
            },
        );
        let max_entries = self.config.cache_max_entries.max(0) as usize;
        while cache.entries.len() > max_entries {
            if cache.entries.pop_oldest().is_none() {
                break;
            }
            cache.evictions += 1;
        }
    }

    fn request(&self, batch: &[String], cancel: Option<&CancelToken>) -> EmbeddingResult<Vec<Vec<f64>>> {
        let api_key = self.credential();
        if api_key.is_none() && self.config.provider != EmbeddingProvider::Ollama {
            return Err(EmbeddingError::new(
                EmbeddingErrorCode::ConfigInvalid,
                format!("{} requires an API key", self.config.provider.as_str()),
                None,
            ));
        }
        let adapter = build_adapter(&self.config, api_key.as_deref())?;
        let mut attempt: i64 = 0;
        loop {
            if cancel.is_some_and(CancelToken::is_cancelled) {
                return Err(EmbeddingError::new(
                    EmbeddingErrorCode::Aborted,
                    "embedding request was aborted",
                    None,
                ));
            }
            match self.request_once(&adapter, batch, cancel) {
                Ok(vectors) => return Ok(vectors),
                Err(error) => {
                    if !self.retryable(&error) || attempt >= self.config.max_retries {
                        return Err(error);
                    }
                    let delay = self.config.retry_base_delay_ms * 2f64.powi(attempt as i32);
                    (self.sleep)(delay);
                    attempt += 1;
                }
            }
        }
    }

    fn retryable(&self, error: &EmbeddingError) -> bool {
        if let Some(status) = error.status {
            return status == 408 || status == 429 || status >= 500;
        }
        matches!(
            error.code,
            EmbeddingErrorCode::Timeout | EmbeddingErrorCode::RequestFailed
        )
    }

    fn request_once(
        &self,
        adapter: &Adapter,
        batch: &[String],
        cancel: Option<&CancelToken>,
    ) -> EmbeddingResult<Vec<Vec<f64>>> {
        let body = (adapter.body)(&self.config, batch);
        let body_text = serde_json::to_string(&body).map_err(|_| {
            EmbeddingError::new(
                EmbeddingErrorCode::RequestFailed,
                "embedding request body could not be encoded",
                None,
            )
        })?;
        let request = EmbeddingHttpRequest {
            method: HttpMethod::Post,
            url: adapter.url.clone(),
            headers: adapter.headers.clone(),
            body: Some(body_text),
            timeout_ms: self.config.timeout_ms,
        };
        let response = self.send_with_timeout(&request, cancel, &adapter.display_url)?;
        if !response.is_success() {
            // 只保留 Provider 名与 HTTP 状态码；任何上游响应体都不得进入错误、日志或 detail。
            let message = format!(
                "{} embedding provider returned HTTP {}",
                self.config.provider.as_str(),
                response.status
            );
            return Err(EmbeddingError::new(
                EmbeddingErrorCode::RequestFailed,
                message,
                Some(response.status),
            ));
        }
        let payload: Value = serde_json::from_slice(&response.body).map_err(|_| {
            EmbeddingError::new(
                EmbeddingErrorCode::ResponseInvalid,
                "embedding response is not JSON",
                None,
            )
        })?;
        parse_provider_payload(self.config.provider, &payload)
    }

    fn send_with_timeout(
        &self,
        request: &EmbeddingHttpRequest,
        cancel: Option<&CancelToken>,
        display_url: &str,
    ) -> EmbeddingResult<EmbeddingHttpResponse> {
        if cancel.is_some_and(CancelToken::is_cancelled) {
            return Err(EmbeddingError::new(
                EmbeddingErrorCode::Aborted,
                "embedding request was aborted",
                None,
            ));
        }
        let transport = self.transport.clone();
        let owned = request.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        thread::Builder::new()
            .name("dao-embedding-http".to_owned())
            .spawn(move || {
                let _ = sender.send(transport.send(&owned));
            })
            .map_err(|_| {
                EmbeddingError::new(
                    EmbeddingErrorCode::RequestFailed,
                    format!("embedding request to {display_url} could not start"),
                    None,
                )
            })?;
        let timeout_ms = request.timeout_ms.max(1);
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms as u64);
        loop {
            if cancel.is_some_and(CancelToken::is_cancelled) {
                return Err(EmbeddingError::new(
                    EmbeddingErrorCode::Aborted,
                    "embedding request was aborted",
                    None,
                ));
            }
            let now = std::time::Instant::now();
            if now >= deadline {
                return Err(timeout_error(display_url, timeout_ms));
            }
            let wait = (deadline - now).min(Duration::from_millis(10));
            match receiver.recv_timeout(wait) {
                Ok(Ok(response)) => return Ok(response),
                Ok(Err(error)) => {
                    if cancel.is_some_and(CancelToken::is_cancelled) {
                        return Err(EmbeddingError::new(
                            EmbeddingErrorCode::Aborted,
                            "embedding request was aborted",
                            None,
                        ));
                    }
                    return Err(match error.kind {
                        EmbeddingTransportErrorKind::Timeout => timeout_error(display_url, timeout_ms),
                        EmbeddingTransportErrorKind::Network => EmbeddingError::new(
                            EmbeddingErrorCode::RequestFailed,
                            format!(
                                "embedding request to {display_url} could not reach the provider: {}",
                                error.message
                            ),
                            None,
                        ),
                    });
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(EmbeddingError::new(
                        EmbeddingErrorCode::RequestFailed,
                        format!("embedding request to {display_url} failed unexpectedly"),
                        None,
                    ));
                }
            }
        }
    }
}

impl crate::wake_semantic::SemanticEmbedder for EmbeddingClient {
    fn embed_texts(&self, texts: &[String]) -> Result<Vec<Vec<f64>>, EmbeddingError> {
        self.embed(texts, None)
    }
}

fn timeout_error(display_url: &str, timeout_ms: i64) -> EmbeddingError {
    EmbeddingError::new(
        EmbeddingErrorCode::Timeout,
        format!("embedding request to {display_url} timed out after {timeout_ms}ms"),
        None,
    )
}

fn l2_normalize(vector: Vec<f64>) -> Vec<f64> {
    let norm = vector.iter().map(|value| value * value).sum::<f64>().sqrt();
    if norm == 0.0 {
        return vector;
    }
    vector.into_iter().map(|value| value / norm).collect()
}

fn checked_vector(vector: Vec<f64>, dimensions: i64) -> EmbeddingResult<Vec<f64>> {
    let expected = dimensions.max(0) as usize;
    if vector.len() != expected {
        return Err(EmbeddingError::new(
            EmbeddingErrorCode::DimensionMismatch,
            format!("expected {expected} dimensions, received {}", vector.len()),
            None,
        ));
    }
    Ok(vector)
}

fn record_from_value(value: &Value, status: Option<u16>) -> EmbeddingResult<&serde_json::Map<String, Value>> {
    value.as_object().ok_or_else(|| {
        EmbeddingError::new(
            EmbeddingErrorCode::ResponseInvalid,
            "embedding response is not an object",
            status,
        )
    })
}

fn vectors_from_value(value: &Value) -> EmbeddingResult<Vec<Vec<f64>>> {
    let Some(items) = value.as_array() else {
        return Err(EmbeddingError::new(
            EmbeddingErrorCode::ResponseInvalid,
            "embedding vectors are not an array",
            None,
        ));
    };
    let mut vectors = Vec::with_capacity(items.len());
    for item in items {
        let Some(values) = item.as_array() else {
            return Err(EmbeddingError::new(
                EmbeddingErrorCode::ResponseInvalid,
                "embedding vector is not a non-empty array",
                None,
            ));
        };
        if values.is_empty() {
            return Err(EmbeddingError::new(
                EmbeddingErrorCode::ResponseInvalid,
                "embedding vector is not a non-empty array",
                None,
            ));
        }
        let mut vector = Vec::with_capacity(values.len());
        for value in values {
            let Some(number) = value.as_f64() else {
                return Err(EmbeddingError::new(
                    EmbeddingErrorCode::ResponseInvalid,
                    "embedding vector contains a non-finite number",
                    None,
                ));
            };
            if !number.is_finite() {
                return Err(EmbeddingError::new(
                    EmbeddingErrorCode::ResponseInvalid,
                    "embedding vector contains a non-finite number",
                    None,
                ));
            }
            vector.push(number);
        }
        vectors.push(vector);
    }
    Ok(vectors)
}

fn openai_vectors(value: &Value) -> EmbeddingResult<Vec<Vec<f64>>> {
    let object = record_from_value(value, None)?;
    let Some(data) = object.get("data").and_then(Value::as_array) else {
        return Err(EmbeddingError::new(
            EmbeddingErrorCode::ResponseInvalid,
            "OpenAI-compatible response is missing data",
            None,
        ));
    };
    let mut ordered: Vec<(f64, Value)> = Vec::with_capacity(data.len());
    for (position, item) in data.iter().enumerate() {
        let entry = record_from_value(item, None)?;
        let index = entry
            .get("index")
            .and_then(Value::as_f64)
            .unwrap_or(position as f64);
        let embedding = entry.get("embedding").cloned().unwrap_or(Value::Null);
        ordered.push((index, embedding));
    }
    ordered.sort_by(|left, right| left.0.total_cmp(&right.0));
    let embeddings: Vec<Value> = ordered.into_iter().map(|(_, value)| value).collect();
    vectors_from_value(&Value::Array(embeddings))
}

fn parse_provider_payload(provider: EmbeddingProvider, value: &Value) -> EmbeddingResult<Vec<Vec<f64>>> {
    match provider {
        EmbeddingProvider::OpenAi | EmbeddingProvider::AzureOpenAi => openai_vectors(value),
        EmbeddingProvider::Ollama => {
            let object = record_from_value(value, None)?;
            let embeddings = object.get("embeddings").cloned().unwrap_or(Value::Null);
            vectors_from_value(&embeddings)
        }
        EmbeddingProvider::Cohere => {
            let object = record_from_value(value, None)?;
            let Some(embeddings) = object.get("embeddings") else {
                return Err(EmbeddingError::new(
                    EmbeddingErrorCode::ResponseInvalid,
                    "Cohere response is missing float embeddings",
                    None,
                ));
            };
            let embeddings_object = record_from_value(embeddings, None)?;
            let Some(float) = embeddings_object.get("float") else {
                return Err(EmbeddingError::new(
                    EmbeddingErrorCode::ResponseInvalid,
                    "Cohere response is missing float embeddings",
                    None,
                ));
            };
            if !float.is_array() {
                return Err(EmbeddingError::new(
                    EmbeddingErrorCode::ResponseInvalid,
                    "Cohere response is missing float embeddings",
                    None,
                ));
            }
            vectors_from_value(float)
        }
    }
}

/// 解析 embedding 配置（转出 T-I16 统一实现；无网络 I/O）。
pub fn resolve_embedding_config(
    raw: &Value,
    env: &EmbeddingEnv,
    credentials: Option<&dyn CredentialResolver>,
    base_path: &str,
) -> Result<ResolvedEmbeddingConfig, dao_config::ConfigError> {
    resolve_embedding(raw, env, credentials, base_path)
}

/// 构造仅用于本地/配置校验的凭据表（不暴露给配置文档）。
pub fn credential_map() -> CredentialMap {
    CredentialMap::new()
}

/// 可选的空实现占位，与 T-I14 行为一致。
pub fn truncate_as_str(truncate: EmbeddingTruncate) -> &'static str {
    truncate.as_str()
}

/// 判空工具：避免调用方直接依赖 `dao_config`。
pub fn embedding_env_new() -> EmbeddingEnv {
    EmbeddingEnv::new()
}

/// 导出 T-I16 原始校验入口，便于配置层复用。
pub fn validate_embedding(
    raw: &Value,
    base_path: &str,
) -> Result<serde_json::Map<String, Value>, dao_config::ConfigError> {
    validate_embedding_raw(raw, base_path)
}

/// 安全 baseUrl 展示（脱敏 userinfo/query/fragment）。
pub fn safe_embedding_base_url(raw: &str) -> String {
    safe_base_url(raw)
}
