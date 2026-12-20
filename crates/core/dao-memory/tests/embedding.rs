// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use dao_config::ConfigErrorCode;
use dao_memory::*;
use serde_json::{Value, json};

type Handler = dyn Fn(usize, &EmbeddingHttpRequest) -> Result<EmbeddingHttpResponse, EmbeddingTransportError>
    + Send
    + Sync;

struct FakeTransport {
    calls: Mutex<Vec<EmbeddingHttpRequest>>,
    handler: Box<Handler>,
}

impl FakeTransport {
    fn new<F>(handler: F) -> Arc<Self>
    where
        F: Fn(usize, &EmbeddingHttpRequest) -> Result<EmbeddingHttpResponse, EmbeddingTransportError>
            + Send
            + Sync
            + 'static,
    {
        Arc::new(Self {
            calls: Mutex::new(Vec::new()),
            handler: Box::new(handler),
        })
    }

    fn calls(&self) -> Vec<EmbeddingHttpRequest> {
        self.calls.lock().expect("calls lock").clone()
    }
}

impl EmbeddingTransport for FakeTransport {
    fn send(
        &self,
        request: &EmbeddingHttpRequest,
    ) -> Result<EmbeddingHttpResponse, EmbeddingTransportError> {
        let index = {
            let mut calls = self.calls.lock().expect("calls lock");
            let index = calls.len();
            calls.push(request.clone());
            index
        };
        (self.handler)(index, request)
    }
}

fn ok_json(value: Value) -> EmbeddingHttpResponse {
    EmbeddingHttpResponse {
        status: 200,
        body: serde_json::to_vec(&value).expect("json"),
    }
}

fn ok_raw(text: &str) -> EmbeddingHttpResponse {
    EmbeddingHttpResponse {
        status: 200,
        body: text.as_bytes().to_vec(),
    }
}

fn failure(status: u16, body: &str) -> EmbeddingHttpResponse {
    EmbeddingHttpResponse {
        status,
        body: body.as_bytes().to_vec(),
    }
}

fn openai_vectors(request: &EmbeddingHttpRequest, size: usize) -> EmbeddingHttpResponse {
    let body: Value = serde_json::from_str(request.body.as_deref().unwrap_or("{}")).unwrap_or(Value::Null);
    let inputs: Vec<String> = body
        .get("input")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| item.as_str().unwrap_or("").to_owned())
                .collect()
        })
        .unwrap_or_default();
    let data: Vec<Value> = inputs
        .iter()
        .map(|text| {
            let all = vec![text.len() as f64, 1.0];
            let vector = all.into_iter().take(size).collect::<Vec<_>>();
            json!({ "embedding": vector })
        })
        .collect();
    ok_json(json!({ "data": data }))
}

fn scripted_openai() -> Arc<FakeTransport> {
    FakeTransport::new(|_, request| Ok(openai_vectors(request, 2)))
}

fn base_raw() -> Value {
    json!({
        "enabled": true,
        "provider": "openai",
        "model": "test-model",
        "baseUrl": "https://example.test/v1",
        "apiKey": "env:TEST_KEY",
        "batchSize": 2,
        "dimensions": 2,
        "normalize": false
    })
}

fn merged(overrides: Value) -> Value {
    let mut base = base_raw();
    if let (Some(base_map), Some(override_map)) = (base.as_object_mut(), overrides.as_object()) {
        for (key, value) in override_map {
            base_map.insert(key.clone(), value.clone());
        }
    }
    base
}

fn merged_without_api_key(overrides: Value) -> Value {
    let mut base = merged(overrides);
    if let Some(map) = base.as_object_mut() {
        map.remove("apiKey");
    }
    base
}

fn test_env() -> EmbeddingEnv {
    EmbeddingEnv::new().with("TEST_KEY", "secret")
}

fn resolve(raw: &Value, env: &EmbeddingEnv) -> Result<ResolvedEmbeddingConfig, dao_config::ConfigError> {
    resolve_embedding_config(raw, env, None, "plugins.dao-memory.embedding")
}

fn config_for(overrides: Value) -> ResolvedEmbeddingConfig {
    resolve(&merged(overrides), &test_env()).expect("valid config")
}

fn options_with(transport: Arc<FakeTransport>) -> EmbeddingClientOptions {
    EmbeddingClientOptions {
        transport: Some(transport),
        sleep: Some(Arc::new(|_| {})),
        now: Some(Arc::new(|| 1.0)),
        ..Default::default()
    }
}

fn client_with(overrides: Value, transport: Arc<FakeTransport>) -> EmbeddingClient {
    EmbeddingClient::with_options(config_for(overrides), options_with(transport))
}

fn texts(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

struct FnResolver(Box<dyn Fn(&str) -> Option<String> + Send + Sync>);

impl CredentialResolver for FnResolver {
    fn resolve(&self, name: &str) -> Option<String> {
        (self.0)(name)
    }
}

#[test]
fn config_defaults_to_disabled_openai_without_requiring_key() {
    let config = resolve(&json!({}), &EmbeddingEnv::new()).expect("defaults");
    assert!(!config.enabled);
    assert_eq!(config.provider, EmbeddingProvider::OpenAi);
    assert_eq!(config.model, "text-embedding-3-small");
    assert_eq!(config.request_base_url(), "https://api.openai.com/v1");
    assert_eq!(config.dimensions, 1536);
    assert_eq!(config.batch_size, 64);
    assert_eq!(config.timeout_ms, 30_000);
    assert_eq!(config.max_retries, 2);
    assert_eq!(config.cache_max_entries, 1000);
    assert_eq!(config.cache_ttl_ms, 300_000.0);
    assert!(config.normalize);
    assert!(config.api_key().is_none());
}

#[test]
fn config_applies_defaults_for_all_four_providers() {
    let ollama = resolve(&json!({ "provider": "ollama" }), &EmbeddingEnv::new()).expect("ollama");
    assert_eq!(ollama.model, "nomic-embed-text");
    assert_eq!(ollama.request_base_url(), "http://127.0.0.1:11434");

    let cohere = resolve(&json!({ "provider": "cohere" }), &EmbeddingEnv::new()).expect("cohere");
    assert_eq!(cohere.model, "embed-english-v3.0");
    assert_eq!(cohere.request_base_url(), "https://api.cohere.ai/v2");

    let azure = resolve(
        &json!({
            "provider": "azure-openai",
            "model": "deployment",
            "baseUrl": "https://azure.test"
        }),
        &EmbeddingEnv::new(),
    )
    .expect("azure disabled");
    assert_eq!(azure.model, "deployment");
    assert_eq!(azure.request_base_url(), "https://azure.test");

    let openai = resolve(&json!({}), &EmbeddingEnv::new()).expect("openai");
    assert_eq!(openai.provider, EmbeddingProvider::OpenAi);
    assert_eq!(openai.model, "text-embedding-3-small");
    assert_eq!(openai.request_base_url(), "https://api.openai.com/v1");
}

#[test]
fn config_reads_environment_numbers_and_booleans() {
    let env = EmbeddingEnv::new()
        .with("DSH_DAO_EMBEDDING_ENABLED", "yes")
        .with("DSH_DAO_EMBEDDING_PROVIDER", "ollama")
        .with("DSH_DAO_EMBEDDING_MODEL", "nomic")
        .with("DSH_DAO_EMBEDDING_BASE_URL", "http://ollama.test/")
        .with("DSH_DAO_EMBEDDING_BATCH_SIZE", "3")
        .with("DSH_DAO_EMBEDDING_DIMENSIONS", "768")
        .with("DSH_DAO_EMBEDDING_TIMEOUT_MS", "1000")
        .with("DSH_DAO_EMBEDDING_MAX_RETRIES", "0")
        .with("DSH_DAO_EMBEDDING_RETRY_BASE_DELAY_MS", "5")
        .with("DSH_DAO_EMBEDDING_CACHE_MAX_ENTRIES", "0")
        .with("DSH_DAO_EMBEDDING_CACHE_TTL_MS", "0")
        .with("DSH_DAO_EMBEDDING_NORMALIZE", "false");
    let config = resolve(&json!({}), &env).expect("env config");
    assert!(config.enabled);
    assert_eq!(config.provider, EmbeddingProvider::Ollama);
    assert_eq!(config.model, "nomic");
    assert_eq!(config.request_base_url(), "http://ollama.test");
    assert_eq!(config.batch_size, 3);
    assert_eq!(config.dimensions, 768);
    assert_eq!(config.max_retries, 0);
    assert_eq!(config.cache_max_entries, 0);
    assert_eq!(config.cache_ttl_ms, 0.0);
    assert!(!config.normalize);
}

#[test]
fn config_resolves_api_key_through_env_reference_and_explicit_wins() {
    let env = EmbeddingEnv::new().with("SYSTEM_PROVIDER_KEY", "from-system");
    let config = resolve(
        &json!({
            "enabled": true,
            "provider": "openai",
            "model": "m",
            "baseUrl": "https://api.test",
            "apiKeyEnv": "SYSTEM_PROVIDER_KEY"
        }),
        &env,
    )
    .expect("key reference");
    assert_eq!(config.api_key().expect("key").expose(), "from-system");

    let env2 = EmbeddingEnv::new()
        .with("DSH_DAO_EMBEDDING_PROVIDER", "cohere")
        .with("DSH_DAO_EMBEDDING_MODEL", "env");
    let config = resolve(
        &json!({ "provider": "ollama", "model": "explicit" }),
        &env2,
    )
    .expect("explicit");
    assert_eq!(config.provider, EmbeddingProvider::Ollama);
    assert_eq!(config.model, "explicit");
}

#[test]
fn config_rejects_invalid_provider_numbers_keys_and_azure() {
    let error = resolve(&json!({ "provider": "nope" }), &EmbeddingEnv::new()).unwrap_err();
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigFieldEnum,
        "plugins.dao-memory.embedding.provider"
    ));
    let error = resolve(
        &json!({}),
        &EmbeddingEnv::new().with("DSH_DAO_EMBEDDING_PROVIDER", "nope"),
    )
    .unwrap_err();
    assert!(error.has_code(ConfigErrorCode::EmbeddingConfigInvalid));

    let error = resolve(&json!({ "batchSize": 0 }), &EmbeddingEnv::new()).unwrap_err();
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigFieldRange,
        "plugins.dao-memory.embedding.batchSize"
    ));
    assert!(error.to_string().contains("batchSize"));

    let error = resolve(&json!({ "timeoutMs": -1 }), &EmbeddingEnv::new()).unwrap_err();
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigFieldRange,
        "plugins.dao-memory.embedding.timeoutMs"
    ));
    assert!(error.to_string().contains("timeoutMs"));

    let error = resolve(&json!({ "maxRetries": -1 }), &EmbeddingEnv::new()).unwrap_err();
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigFieldRange,
        "plugins.dao-memory.embedding.maxRetries"
    ));

    let error = resolve(&json!({ "enabled": true }), &EmbeddingEnv::new()).unwrap_err();
    assert!(error.has_code(ConfigErrorCode::EmbeddingCredentialMissing));
    assert!(error.to_string().contains("API key"));

    let error = resolve(
        &json!({
            "enabled": true,
            "provider": "azure-openai",
            "model": "m",
            "baseUrl": "https://azure.test",
            "apiKey": "env:TEST_KEY"
        }),
        &test_env(),
    )
    .unwrap_err();
    assert!(error.has_code(ConfigErrorCode::EmbeddingConfigInvalid));
    assert!(error.to_string().contains("azureDeployment"));

    let error = resolve(&json!({ "model": "" }), &EmbeddingEnv::new()).unwrap_err();
    assert!(error.to_string().contains("model"));

    let error = resolve(&json!({ "baseUrl": "" }), &EmbeddingEnv::new()).unwrap_err();
    assert!(error.to_string().contains("baseUrl"));
}

#[test]
fn config_rejects_inline_secret_and_reports_missing_credential_reference() {
    let error = resolve(
        &json!({
            "enabled": true,
            "provider": "openai",
            "model": "m",
            "baseUrl": "https://api.test",
            "apiKey": "sk-inline"
        }),
        &EmbeddingEnv::new(),
    )
    .unwrap_err();
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigSecretReferenceInvalid,
        "plugins.dao-memory.embedding.apiKey"
    ));
    assert!(!error.to_string().contains("sk-inline"));

    let error = resolve(
        &json!({
            "enabled": true,
            "provider": "openai",
            "model": "m",
            "baseUrl": "https://api.test",
            "apiKey": "env:ABSENT_KEY"
        }),
        &EmbeddingEnv::new(),
    )
    .unwrap_err();
    assert!(error.has_code(ConfigErrorCode::EmbeddingCredentialMissing));
}

#[test]
fn config_forwards_truncate_side_and_rejects_unknown() {
    let transport = scripted_openai();
    let client = client_with(json!({ "truncate": "right" }), transport.clone());
    let result = client.embed(&texts(&["long text"]), None).expect("embed");
    assert_eq!(result, vec![vec![9.0, 1.0]]);
    let calls = transport.calls();
    let body: Value = serde_json::from_str(calls[0].body.as_deref().expect("body")).expect("json");
    assert_eq!(body["truncate"], "right");

    let error = resolve(&json!({ "truncate": "center" }), &EmbeddingEnv::new()).unwrap_err();
    assert!(error.has_code(ConfigErrorCode::ConfigFieldEnum));
    assert!(error.to_string().contains("truncate"));
    assert!(error.to_string().contains("left"));
}

#[test]
fn config_bounds_qwen3_embedding_dimensions() {
    let mut raw = json!({
        "enabled": true,
        "provider": "openai",
        "model": "Qwen/Qwen3-Embedding-4B",
        "baseUrl": "https://embed.test",
        "apiKey": "env:TEST_KEY",
        "dimensions": 16
    });
    let error = resolve(&raw, &test_env()).unwrap_err();
    assert!(error.has_code(ConfigErrorCode::EmbeddingConfigInvalid));
    assert!(error.to_string().contains("must be one of"));

    raw["dimensions"] = json!(3000);
    assert!(resolve(&raw, &test_env()).is_err());
    raw["dimensions"] = json!(2560);
    assert_eq!(resolve(&raw, &test_env()).unwrap().dimensions, 2560);

    let mut eight = merged(json!({ "model": "Qwen/Qwen3-Embedding-8B", "dimensions": 4096 }));
    assert_eq!(resolve(&eight, &test_env()).unwrap().dimensions, 4096);
    eight["model"] = json!("Qwen/Qwen3-Embedding-0.6B");
    eight["dimensions"] = json!(1024);
    assert_eq!(resolve(&eight, &test_env()).unwrap().dimensions, 1024);
    let default_06 = json!({
        "enabled": true,
        "provider": "openai",
        "model": "Qwen/Qwen3-Embedding-0.6B",
        "baseUrl": "https://embed.test",
        "apiKey": "env:TEST_KEY"
    });
    assert_eq!(resolve(&default_06, &test_env()).unwrap().dimensions, 1024);
}

#[test]
fn disabled_embedding_refuses_at_call_time_without_network_or_key() {
    let transport = scripted_openai();
    let config = resolve(&json!({}), &EmbeddingEnv::new()).expect("disabled config");
    let client = EmbeddingClient::with_options(config, options_with(transport.clone()));
    let error = client.embed(&texts(&["hello"]), None).unwrap_err();
    assert_eq!(error.code(), EmbeddingErrorCode::Disabled);
    assert_eq!(error.code_str(), "EMBEDDING_DISABLED");
    let probe_error = client.probe(None).unwrap_err();
    assert_eq!(probe_error.code(), EmbeddingErrorCode::Disabled);
    assert!(client.list_models(None).expect("local empty listing").is_empty());
    assert!(transport.calls().is_empty());
}

#[test]
fn default_build_has_no_http_transport_and_makes_no_network_io() {
    #[cfg(not(feature = "embedding"))]
    {
        let client = EmbeddingClient::new(config_for(json!({})));
        let error = client.embed(&texts(&["hello"]), None).unwrap_err();
        assert_eq!(error.code(), EmbeddingErrorCode::RequestFailed);
        assert!(error.message().contains("embedding"));

        let disabled = EmbeddingClient::new(
            resolve(&json!({}), &EmbeddingEnv::new()).expect("disabled"),
        );
        assert_eq!(
            disabled.embed(&texts(&["hello"]), None).unwrap_err().code(),
            EmbeddingErrorCode::Disabled
        );
        assert_eq!(
            disabled.probe(None).unwrap_err().code(),
            EmbeddingErrorCode::Disabled
        );
        assert!(disabled.list_models(None).expect("empty").is_empty());
    }
}

#[test]
fn openai_adapter_sends_and_parses_embedding_shape() {
    let transport = scripted_openai();
    let client = client_with(json!({}), transport.clone());
    assert_eq!(client.embed_one("hello", None).expect("vector"), vec![5.0, 1.0]);
    let calls = transport.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].method, HttpMethod::Post);
    assert_eq!(calls[0].url, "https://example.test/v1/embeddings");
    let headers = &calls[0].headers;
    assert!(headers
        .iter()
        .any(|(name, value)| name == "authorization" && value == "Bearer secret"));
    assert!(headers
        .iter()
        .any(|(name, value)| name == "content-type" && value == "application/json"));
    let body: Value = serde_json::from_str(calls[0].body.as_deref().expect("body")).expect("json");
    assert_eq!(body["model"], "test-model");
    assert_eq!(body["input"], json!(["hello"]));
    assert_eq!(body["dimensions"], 2);
    assert!(body.get("truncate").is_none());
}

#[test]
fn credential_resolver_supplies_key_and_missing_key_refuses() {
    let transport = scripted_openai();
    let config = resolve(
        &merged_without_api_key(json!({ "apiKeyEnv": "SYSTEM_PROVIDER_KEY" })),
        &EmbeddingEnv::new(),
    )
    .expect("deferred key config");
    let mut options = options_with(transport.clone());
    options.resolve_api_key = Some(Arc::new(FnResolver(Box::new(|name| {
        if name == "SYSTEM_PROVIDER_KEY" {
            Some("resolved-secret".to_owned())
        } else {
            None
        }
    }))));
    let client = EmbeddingClient::with_options(config, options);
    assert_eq!(client.embed_one("hello", None).expect("vector"), vec![5.0, 1.0]);
    let calls = transport.calls();
    assert!(calls[0]
        .headers
        .iter()
        .any(|(name, value)| name == "authorization" && value == "Bearer resolved-secret"));

    let missing_transport = scripted_openai();
    let config = resolve(
        &merged_without_api_key(json!({ "apiKeyEnv": "MISSING_KEY" })),
        &EmbeddingEnv::new(),
    )
    .expect("deferred missing key");
    let client = EmbeddingClient::with_options(config, options_with(missing_transport.clone()));
    let error = client.embed_one("hello", None).unwrap_err();
    assert_eq!(error.code(), EmbeddingErrorCode::ConfigInvalid);
    assert!(missing_transport.calls().is_empty());
}

#[test]
fn probe_does_not_enforce_configured_dimensions() {
    let transport = scripted_openai();
    let client = client_with(json!({ "dimensions": 1536 }), transport);
    let probe = client.probe(None).expect("probe");
    assert_eq!(probe.dimensions, 2);
    assert_eq!(probe.model, "test-model");

    let empty_transport = FakeTransport::new(|_, _| Ok(ok_json(json!({ "data": [] }))));
    let client = client_with(json!({ "dimensions": 1536 }), empty_transport);
    assert_eq!(
        client.probe(None).unwrap_err().code(),
        EmbeddingErrorCode::ResponseInvalid
    );
}

#[test]
fn list_models_filters_malformed_and_rejects_unavailable() {
    let transport = FakeTransport::new(|_, _| {
        Ok(ok_json(json!({
            "data": [
                { "id": "Qwen/Qwen3-Embedding-4B" },
                { "id": "" },
                { "id": 3 },
                null,
                "raw",
                { "id": "Qwen/Qwen3-Embedding-4B" }
            ]
        })))
    });
    let client = client_with(json!({}), transport.clone());
    assert_eq!(
        client.list_models(None).expect("models"),
        vec!["Qwen/Qwen3-Embedding-4B".to_owned()]
    );
    let calls = transport.calls();
    assert_eq!(calls[0].method, HttpMethod::Get);
    assert_eq!(calls[0].url, "https://example.test/v1/models");

    let bad_transport = FakeTransport::new(|_, _| Ok(ok_json(json!({ "data": "bad" }))));
    assert_eq!(
        client_with(json!({}), bad_transport)
            .list_models(None)
            .unwrap_err()
            .code(),
        EmbeddingErrorCode::ModelsUnavailable
    );

    let ollama_transport = scripted_openai();
    let ollama = client_with(
        json!({ "provider": "ollama", "baseUrl": "http://ollama.test" }),
        ollama_transport.clone(),
    );
    assert_eq!(
        ollama.list_models(None).unwrap_err().code(),
        EmbeddingErrorCode::ModelsUnavailable
    );
    assert!(ollama_transport.calls().is_empty());

    let failed_transport = FakeTransport::new(|_, _| Ok(failure(404, "missing")));
    assert_eq!(
        client_with(json!({}), failed_transport)
            .list_models(None)
            .unwrap_err()
            .code(),
        EmbeddingErrorCode::ModelsUnavailable
    );
}

#[test]
fn list_models_omits_authorization_without_key() {
    let transport = FakeTransport::new(|_, _| Ok(ok_json(json!({ "data": [{ "id": "embed" }] }))));
    let config = resolve(
        &merged_without_api_key(json!({ "apiKeyEnv": "NONE" })),
        &EmbeddingEnv::new(),
    )
    .expect("deferred");
    let options = EmbeddingClientOptions {
        transport: Some(transport.clone()),
        resolve_api_key: Some(Arc::new(FnResolver(Box::new(|_| None)))),
        sleep: Some(Arc::new(|_| {})),
        now: Some(Arc::new(|| 1.0)),
    };
    let client = EmbeddingClient::with_options(config, options);
    assert_eq!(client.list_models(None).expect("models"), vec!["embed".to_owned()]);
    let calls = transport.calls();
    assert!(!calls[0]
        .headers
        .iter()
        .any(|(name, _)| name == "authorization"));
}

#[test]
fn azure_adapter_encodes_deployment_and_parses_response() {
    let transport = scripted_openai();
    let client = client_with(
        json!({
            "provider": "azure-openai",
            "baseUrl": "https://azure.test",
            "azureDeployment": "dep 1",
            "azureApiVersion": "2025-01-01"
        }),
        transport.clone(),
    );
    assert_eq!(client.embed_one("hello", None).expect("vector"), vec![5.0, 1.0]);
    let calls = transport.calls();
    assert_eq!(
        calls[0].url,
        "https://azure.test/openai/deployments/dep%201/embeddings?api-version=2025-01-01"
    );
    assert!(calls[0]
        .headers
        .iter()
        .any(|(name, value)| name == "api-key" && value == "secret"));
    let body: Value = serde_json::from_str(calls[0].body.as_deref().expect("body")).expect("json");
    assert!(body.get("model").is_none());
    assert_eq!(body["input"], json!(["hello"]));
    assert_eq!(body["dimensions"], 2);
}

#[test]
fn ollama_adapter_uses_batch_shape_without_api_key() {
    let transport = FakeTransport::new(|_, _| Ok(ok_json(json!({ "embeddings": [[1, 2], [3, 4]] }))));
    let client = client_with(
        json!({ "provider": "ollama", "baseUrl": "http://ollama.test" }),
        transport.clone(),
    );
    assert_eq!(
        client.embed(&texts(&["a", "b"]), None).expect("vectors"),
        vec![vec![1.0, 2.0], vec![3.0, 4.0]]
    );
    let calls = transport.calls();
    assert_eq!(calls[0].url, "http://ollama.test/api/embed");
    assert!(!calls[0]
        .headers
        .iter()
        .any(|(name, _)| name == "authorization"));
    let body: Value = serde_json::from_str(calls[0].body.as_deref().expect("body")).expect("json");
    assert_eq!(body["model"], "test-model");
    assert_eq!(body["input"], json!(["a", "b"]));
}

#[test]
fn cohere_adapter_uses_float_shape() {
    let transport = FakeTransport::new(|_, _| {
        Ok(ok_json(json!({ "embeddings": { "float": [[1, 2], [3, 4]] } })))
    });
    let client = client_with(
        json!({ "provider": "cohere", "baseUrl": "https://cohere.test/v2" }),
        transport.clone(),
    );
    assert_eq!(
        client.embed(&texts(&["a", "b"]), None).expect("vectors"),
        vec![vec![1.0, 2.0], vec![3.0, 4.0]]
    );
    let calls = transport.calls();
    assert_eq!(calls[0].url, "https://cohere.test/v2/embed");
    assert!(calls[0]
        .headers
        .iter()
        .any(|(name, value)| name == "authorization" && value == "Bearer secret"));
    let body: Value = serde_json::from_str(calls[0].body.as_deref().expect("body")).expect("json");
    assert_eq!(body["model"], "test-model");
    assert_eq!(body["texts"], json!(["a", "b"]));
    assert_eq!(body["input_type"], "search_document");
    assert_eq!(body["embedding_types"], json!(["float"]));
}

#[test]
fn batches_by_batch_size_preserves_order_and_deduplicates() {
    let transport = scripted_openai();
    let client = client_with(json!({}), transport.clone());
    let vectors = client
        .embed(&texts(&["one", "two", "one", "three", "four", "five"]), None)
        .expect("vectors");
    assert_eq!(
        vectors,
        vec![
            vec![3.0, 1.0],
            vec![3.0, 1.0],
            vec![3.0, 1.0],
            vec![5.0, 1.0],
            vec![4.0, 1.0],
            vec![4.0, 1.0]
        ]
    );
    let calls = transport.calls();
    assert_eq!(calls.len(), 3);
    let inputs: Vec<Vec<String>> = calls
        .iter()
        .map(|call| {
            let body: Value = serde_json::from_str(call.body.as_deref().expect("body")).expect("json");
            body["input"]
                .as_array()
                .expect("input")
                .iter()
                .map(|item| item.as_str().expect("text").to_owned())
                .collect()
        })
        .collect();
    assert_eq!(
        inputs,
        vec![
            vec!["one".to_owned(), "two".to_owned()],
            vec!["three".to_owned(), "four".to_owned()],
            vec!["five".to_owned()]
        ]
    );
}

#[test]
fn cache_serves_repeats_and_expires_by_ttl() {
    let transport = scripted_openai();
    let clock = Arc::new(AtomicU64::new(0));
    let clock_handle = clock.clone();
    let mut config = config_for(json!({ "cacheTtlMs": 10 }));
    // 用可推进时钟构造客户端。
    let options = EmbeddingClientOptions {
        transport: Some(transport.clone()),
        sleep: Some(Arc::new(|_| {})),
        now: Some(Arc::new(move || clock_handle.load(Ordering::SeqCst) as f64)),
        ..Default::default()
    };
    config.cache_ttl_ms = 10.0;
    let client = EmbeddingClient::with_options(config, options);
    client.embed(&texts(&["hello"]), None).expect("first");
    client.embed(&texts(&["hello"]), None).expect("second");
    assert_eq!(transport.calls().len(), 1);
    let stats = client.cache_stats();
    assert_eq!(stats.hits, 1);
    assert_eq!(stats.misses, 1);
    assert_eq!(stats.size, 1);
    clock.store(11, Ordering::SeqCst);
    client.embed(&texts(&["hello"]), None).expect("third");
    assert_eq!(transport.calls().len(), 2);
    assert_eq!(client.cache_stats().misses, 2);
}

#[test]
fn cache_evicts_least_recently_used_at_capacity() {
    let transport = scripted_openai();
    let client = client_with(json!({ "cacheMaxEntries": 1, "batchSize": 10 }), transport);
    client.embed(&texts(&["one"]), None).expect("one");
    client.embed(&texts(&["two"]), None).expect("two");
    let stats = client.cache_stats();
    assert_eq!(stats.size, 1);
    assert_eq!(stats.evictions, 1);
}

#[test]
fn zero_limit_or_ttl_disables_cache_and_clear_cache_works() {
    let transport = scripted_openai();
    let no_limit = client_with(json!({ "cacheMaxEntries": 0 }), transport.clone());
    no_limit.embed(&texts(&["one"]), None).expect("one");
    no_limit.embed(&texts(&["one"]), None).expect("one again");
    assert_eq!(transport.calls().len(), 2);

    let no_ttl = client_with(json!({ "cacheTtlMs": 0 }), transport.clone());
    no_ttl.embed(&texts(&["two"]), None).expect("two");
    no_ttl.embed(&texts(&["two"]), None).expect("two again");
    assert_eq!(transport.calls().len(), 4);

    let clear = client_with(json!({}), transport.clone());
    clear.embed(&texts(&["hello"]), None).expect("hello");
    clear.clear_cache();
    assert_eq!(clear.cache_stats().size, 0);
    clear.embed(&texts(&["hello"]), None).expect("hello again");
    assert_eq!(transport.calls().len(), 6);
}

#[test]
fn retries_retryable_server_failure_and_validates_retried_response() {
    let transport = FakeTransport::new(|index, _| {
        if index == 0 {
            Ok(failure(500, "boom"))
        } else {
            Ok(ok_json(json!({ "data": [] })))
        }
    });
    let sleeps = Arc::new(Mutex::new(Vec::new()));
    let sleeps_handle = sleeps.clone();
    let options = EmbeddingClientOptions {
        transport: Some(transport.clone()),
        sleep: Some(Arc::new(move |delay| {
            sleeps_handle.lock().expect("sleeps").push(delay);
        })),
        now: Some(Arc::new(|| 1.0)),
        ..Default::default()
    };
    let client = EmbeddingClient::with_options(config_for(json!({})), options);
    let error = client.embed(&texts(&["hello"]), None).unwrap_err();
    assert_eq!(error.code(), EmbeddingErrorCode::DimensionMismatch);
    assert_eq!(*sleeps.lock().expect("sleeps"), vec![250.0]);
}

#[test]
fn retries_429_and_408_but_not_400() {
    let transport = FakeTransport::new(|index, _| {
        Ok(match index {
            0 => failure(429, "slow down"),
            1 => failure(408, "timeout"),
            _ => failure(400, "bad request"),
        })
    });
    let sleeps = Arc::new(Mutex::new(Vec::new()));
    let sleeps_handle = sleeps.clone();
    let options = EmbeddingClientOptions {
        transport: Some(transport.clone()),
        sleep: Some(Arc::new(move |delay| {
            sleeps_handle.lock().expect("sleeps").push(delay);
        })),
        now: Some(Arc::new(|| 1.0)),
        ..Default::default()
    };
    let client = EmbeddingClient::with_options(config_for(json!({ "maxRetries": 2 })), options);
    let error = client.embed(&texts(&["hello"]), None).unwrap_err();
    assert_eq!(error.status(), Some(400));
    let recorded = sleeps.lock().expect("sleeps").clone();
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[0], 250.0);
    assert_eq!(recorded[1], 500.0);
    assert_eq!(transport.calls().len(), 3);
}

#[test]
fn retries_network_rejection_and_succeeds() {
    let transport = FakeTransport::new(|index, request| {
        if index == 0 {
            Err(EmbeddingTransportError::network("network down"))
        } else {
            Ok(openai_vectors(request, 2))
        }
    });
    let client = client_with(json!({ "maxRetries": 1, "retryBaseDelayMs": 0 }), transport.clone());
    assert_eq!(client.embed_one("hello", None).expect("vector"), vec![5.0, 1.0]);
    assert_eq!(transport.calls().len(), 2);
}

#[test]
fn reports_timeout_when_transport_hangs() {
    let transport = FakeTransport::new(|_, _| {
        thread::sleep(Duration::from_millis(80));
        Ok(ok_json(json!({ "data": [{ "embedding": [1, 2] }] })))
    });
    let client = client_with(
        json!({ "timeoutMs": 5, "maxRetries": 0 }),
        transport,
    );
    let error = client.embed(&texts(&["hello"]), None).unwrap_err();
    assert_eq!(error.code(), EmbeddingErrorCode::Timeout);
    assert!(error.message().contains("timed out"));
}

#[test]
fn reports_external_abort_before_and_during_request() {
    let transport = scripted_openai();
    let client = client_with(json!({}), transport.clone());
    let cancel = CancelToken::new();
    cancel.cancel();
    let error = client.embed(&texts(&["hello"]), Some(&cancel)).unwrap_err();
    assert_eq!(error.code(), EmbeddingErrorCode::Aborted);
    assert!(transport.calls().is_empty());

    let started = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
    let started_handle = started.clone();
    let hanging = FakeTransport::new(move |_, _| {
        {
            let (lock, condvar) = &*started_handle;
            *lock.lock().expect("started lock") = true;
            condvar.notify_all();
        }
        thread::sleep(Duration::from_millis(200));
        Ok(ok_json(json!({ "data": [{ "embedding": [1, 2] }] })))
    });
    let client = Arc::new(client_with(json!({ "timeoutMs": 5000 }), hanging));
    let cancel = CancelToken::new();
    let cancel_for_thread = cancel.clone();
    let client_for_thread = client.clone();
    let handle = thread::spawn(move || {
        client_for_thread.embed(&texts(&["hello"]), Some(&cancel_for_thread))
    });
    {
        let (lock, condvar) = &*started;
        let mut started_flag = lock.lock().expect("started lock");
        while !*started_flag {
            started_flag = condvar.wait(started_flag).expect("started wait");
        }
    }
    cancel.cancel();
    let error = handle.join().expect("join").unwrap_err();
    assert_eq!(error.code(), EmbeddingErrorCode::Aborted);
}

#[test]
fn rejects_invalid_json_shapes_numbers_and_dimensions_without_retry() {
    let cases: Vec<Arc<FakeTransport>> = vec![
        FakeTransport::new(|_, _| Ok(ok_raw("not json"))),
        FakeTransport::new(|_, _| Ok(ok_json(Value::Null))),
        FakeTransport::new(|_, _| Ok(ok_json(json!({ "data": "nope" })))),
        FakeTransport::new(|_, _| Ok(ok_json(json!({ "data": [{ "embedding": [] }] })))),
        FakeTransport::new(|_, _| Ok(ok_raw(r#"{"data":[{"embedding":[1,1e999]}]}"#))),
    ];
    for transport in cases {
        let client = client_with(json!({}), transport.clone());
        let error = client.embed(&texts(&["hello"]), None).unwrap_err();
        assert_eq!(error.code(), EmbeddingErrorCode::ResponseInvalid);
        assert_eq!(transport.calls().len(), 1);
    }
    let wrong_dimension = FakeTransport::new(|_, _| Ok(ok_json(json!({ "data": [{ "embedding": [1] }] }))));
    let client = client_with(json!({}), wrong_dimension.clone());
    let error = client.embed(&texts(&["hello"]), None).unwrap_err();
    assert_eq!(error.code(), EmbeddingErrorCode::DimensionMismatch);
    assert_eq!(wrong_dimension.calls().len(), 1);
}

#[test]
fn provider_errors_keep_status_and_provider_without_response_body() {
    let sentinel = "probe-secret-value";
    let with_body = FakeTransport::new(move |_, _| Ok(failure(401, sentinel)));
    let client = client_with(json!({ "maxRetries": 0 }), with_body);
    let error = client.embed(&texts(&["hello"]), None).unwrap_err();
    assert_eq!(error.status(), Some(401));
    assert!(error.message().contains("401"));
    assert!(error.message().contains("openai"));
    for rendered in [
        error.message().to_owned(),
        error.to_string(),
        format!("{error:?}"),
        format!("{client:?}"),
    ] {
        assert!(!rendered.contains(sentinel), "leaked response body: {rendered}");
    }

    let probe_body = FakeTransport::new(move |_, _| Ok(failure(401, "probe-secret-value")));
    let client = client_with(json!({ "maxRetries": 0 }), probe_body);
    let probe_error = client.probe(None).unwrap_err();
    assert_eq!(probe_error.code(), EmbeddingErrorCode::RequestFailed);
    assert_eq!(probe_error.status(), Some(401));
    for rendered in [
        probe_error.message().to_owned(),
        probe_error.to_string(),
        format!("{probe_error:?}"),
    ] {
        assert!(!rendered.contains(sentinel), "leaked response body: {rendered}");
    }

    let without_text = FakeTransport::new(|_, _| Ok(failure(502, "")));
    let client = client_with(json!({ "maxRetries": 0 }), without_text);
    let error = client.embed(&texts(&["hello"]), None).unwrap_err();
    assert_eq!(error.status(), Some(502));
    assert!(error.message().contains("502"));
    assert!(error.message().contains("openai"));
}

#[test]
fn rejects_empty_text_and_handles_empty_batch() {
    let transport = scripted_openai();
    let client = client_with(json!({}), transport.clone());
    let error = client.embed(&texts(&[""]), None).unwrap_err();
    assert_eq!(error.code(), EmbeddingErrorCode::InputInvalid);
    assert!(client.embed(&[], None).expect("empty").is_empty());
    assert!(transport.calls().is_empty());
}

#[test]
fn normalizes_vectors_and_leaves_zero_vector_unchanged() {
    let transport = FakeTransport::new(|_, _| {
        Ok(ok_json(json!({
            "data": [
                { "embedding": [3, 4] },
                { "embedding": [0, 0] }
            ]
        })))
    });
    let client = client_with(json!({ "normalize": true, "batchSize": 2 }), transport);
    let vectors = client.embed(&texts(&["a", "b"]), None).expect("vectors");
    assert_eq!(vectors[0][0], 0.6);
    assert_eq!(vectors[0][1], 0.8);
    assert_eq!(vectors[1], vec![0.0, 0.0]);
}

#[test]
fn environment_invalid_numbers_and_booleans() {
    let error = resolve(
        &json!({}),
        &EmbeddingEnv::new().with("DSH_DAO_EMBEDDING_BATCH_SIZE", "many"),
    )
    .unwrap_err();
    assert!(error.has_code(ConfigErrorCode::EmbeddingConfigInvalid));
    assert!(error.to_string().contains("DSH_DAO_EMBEDDING_BATCH_SIZE"));

    let error = resolve(
        &json!({ "retryBaseDelayMs": -1 }),
        &EmbeddingEnv::new(),
    )
    .unwrap_err();
    assert!(error.to_string().contains("retryBaseDelayMs"));

    let config = resolve(
        &json!({}),
        &EmbeddingEnv::new().with("DSH_DAO_EMBEDDING_NORMALIZE", "no"),
    )
    .expect("config");
    assert!(!config.normalize);
    for raw in ["0", "false", "no"] {
        assert!(
            !resolve(
                &json!({}),
                &EmbeddingEnv::new().with("DSH_DAO_EMBEDDING_NORMALIZE", raw)
            )
            .expect("config")
            .normalize
        );
    }
    assert!(
        resolve(
            &json!({}),
            &EmbeddingEnv::new().with("DSH_DAO_EMBEDDING_NORMALIZE", "maybe")
        )
        .expect("config")
        .normalize
    );
}

#[test]
fn rejects_malformed_provider_payloads() {
    let ollama = FakeTransport::new(|_, _| Ok(ok_json(json!({ "embeddings": "no" }))));
    assert_eq!(
        client_with(
            json!({ "provider": "ollama", "baseUrl": "http://ollama.test" }),
            ollama
        )
        .embed(&texts(&["a"]), None)
        .unwrap_err()
        .code(),
        EmbeddingErrorCode::ResponseInvalid
    );

    let azure = FakeTransport::new(|_, _| Ok(ok_json(json!({}))));
    assert_eq!(
        client_with(
            json!({
                "provider": "azure-openai",
                "baseUrl": "https://azure.test",
                "azureDeployment": "deployment",
                "azureApiVersion": "version"
            }),
            azure
        )
        .embed(&texts(&["a"]), None)
        .unwrap_err()
        .code(),
        EmbeddingErrorCode::ResponseInvalid
    );

    let cohere = FakeTransport::new(|_, _| Ok(ok_json(json!({ "embeddings": {} }))));
    assert_eq!(
        client_with(
            json!({ "provider": "cohere", "baseUrl": "https://cohere.test/v2" }),
            cohere
        )
        .embed(&texts(&["a"]), None)
        .unwrap_err()
        .code(),
        EmbeddingErrorCode::ResponseInvalid
    );
}

#[test]
fn sorts_openai_entries_by_response_index() {
    let transport = FakeTransport::new(|_, _| {
        Ok(ok_json(json!({
            "data": [
                { "index": 1, "embedding": [3, 4] },
                { "index": 0, "embedding": [1, 2] }
            ]
        })))
    });
    let client = client_with(json!({ "batchSize": 2 }), transport);
    assert_eq!(
        client.embed(&texts(&["a", "b"]), None).expect("vectors"),
        vec![vec![1.0, 2.0], vec![3.0, 4.0]]
    );
}

#[test]
fn redacts_credentials_in_debug_and_errors() {
    let transport = scripted_openai();
    let client = client_with(json!({}), transport);
    let debug = format!("{client:?}");
    assert!(debug.contains("[REDACTED]"));
    assert!(!debug.contains("secret"));
    let config_debug = format!("{:?}", client.config());
    assert!(!config_debug.contains("secret"));

    let request = EmbeddingHttpRequest {
        method: HttpMethod::Post,
        url: "https://example.test/v1/embeddings".to_owned(),
        headers: vec![("authorization".to_owned(), "Bearer secret".to_owned())],
        body: Some("{}".to_owned()),
        timeout_ms: 10,
    };
    let request_debug = format!("{request:?}");
    assert!(!request_debug.contains("secret"));
    assert!(!request_debug.contains("example.test"));
}

#[test]
fn error_code_strings_match_baseline() {
    let expected = [
        (EmbeddingErrorCode::ConfigInvalid, "EMBEDDING_CONFIG_INVALID", true),
        (EmbeddingErrorCode::ResponseInvalid, "EMBEDDING_RESPONSE_INVALID", true),
        (EmbeddingErrorCode::DimensionMismatch, "EMBEDDING_DIMENSION_MISMATCH", true),
        (EmbeddingErrorCode::ModelsUnavailable, "EMBEDDING_MODELS_UNAVAILABLE", true),
        (EmbeddingErrorCode::Disabled, "EMBEDDING_DISABLED", true),
        (EmbeddingErrorCode::InputInvalid, "EMBEDDING_INPUT_INVALID", true),
        (EmbeddingErrorCode::Aborted, "EMBEDDING_ABORTED", true),
        (EmbeddingErrorCode::Timeout, "EMBEDDING_TIMEOUT", true),
        (EmbeddingErrorCode::RequestFailed, "EMBEDDING_REQUEST_FAILED", true),
        (EmbeddingErrorCode::TestFailed, "EMBEDDING_TEST_FAILED", true),
        (EmbeddingErrorCode::CredentialMissing, "EMBEDDING_CREDENTIAL_MISSING", false),
    ];
    for (code, text, baseline) in expected {
        assert_eq!(code.as_str(), text);
        assert_eq!(code.is_baseline(), baseline);
        assert_eq!(code.to_string(), text);
    }
}
