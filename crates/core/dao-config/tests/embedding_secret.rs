// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_config::embedding::{
    ENV_API_KEY, ENV_BATCH_SIZE, ENV_BASE_URL, ENV_CACHE_MAX_ENTRIES, ENV_CACHE_TTL_MS,
    ENV_DIMENSIONS, ENV_ENABLED, ENV_MAX_RETRIES, ENV_MODEL, ENV_NORMALIZE, ENV_PROVIDER,
    ENV_RETRY_BASE_DELAY_MS, ENV_TIMEOUT_MS, ENV_TRUNCATE, ENV_AZURE_API_VERSION,
    ENV_AZURE_DEPLOYMENT,
};
use dao_config::{
    ConfigErrorCode, CredentialMap, EmbeddingEnv, EmbeddingProvider, EmbeddingTruncate,
    SecretString, load_config_str, redact_value, resolve_embedding, safe_base_url,
};
use serde_json::{Value, json};

const BASE: &str = "plugins.dao-memory.embedding";

fn resolve(raw: Value, env: &EmbeddingEnv) -> Result<dao_config::ResolvedEmbeddingConfig, dao_config::ConfigError> {
    resolve_embedding(&raw, env, None, BASE)
}

#[test]
fn embedding_defaults_match_resolver_contract() {
    let resolved = resolve(json!({}), &EmbeddingEnv::new()).unwrap();
    assert!(!resolved.enabled);
    assert_eq!(resolved.provider, EmbeddingProvider::OpenAi);
    assert_eq!(resolved.model, "text-embedding-3-small");
    assert_eq!(resolved.request_base_url(), "https://api.openai.com/v1");
    assert_eq!(resolved.safe_base_url(), "https://api.openai.com/v1");
    assert_eq!(resolved.api_key_env, ENV_API_KEY);
    assert_eq!(resolved.batch_size, 64);
    assert_eq!(resolved.dimensions, 1536);
    assert_eq!(resolved.timeout_ms, 30_000);
    assert_eq!(resolved.max_retries, 2);
    assert_eq!(resolved.retry_base_delay_ms, 250.0);
    assert_eq!(resolved.cache_max_entries, 1000);
    assert_eq!(resolved.cache_ttl_ms, 300_000.0);
    assert!(resolved.normalize);
    assert_eq!(resolved.truncate, None);
    assert!(resolved.api_key().is_none());
    assert!(!resolved.has_credential_reference);

    let redacted = resolved.redacted_json();
    assert_eq!(redacted["apiKey"], Value::Null);
    assert_eq!(redacted["apiKeyPresent"], json!(false));
    assert_eq!(redacted["provider"], json!("openai"));
}

#[test]
fn provider_defaults_and_environment_precedence() {
    let env = EmbeddingEnv::new()
        .with(ENV_PROVIDER, "ollama")
        .with(ENV_MODEL, "env-model")
        .with(ENV_BASE_URL, "http://127.0.0.1:9999/")
        .with(ENV_ENABLED, "yes")
        .with(ENV_BATCH_SIZE, "12")
        .with(ENV_DIMENSIONS, "768")
        .with(ENV_TIMEOUT_MS, "1234")
        .with(ENV_MAX_RETRIES, "0")
        .with(ENV_RETRY_BASE_DELAY_MS, "0")
        .with(ENV_CACHE_MAX_ENTRIES, "0")
        .with(ENV_CACHE_TTL_MS, "42")
        .with(ENV_NORMALIZE, "no")
        .with(ENV_TRUNCATE, "right");
    let resolved = resolve(json!({}), &env).unwrap();
    assert!(resolved.enabled);
    assert_eq!(resolved.provider, EmbeddingProvider::Ollama);
    assert_eq!(resolved.model, "env-model");
    assert_eq!(resolved.request_base_url(), "http://127.0.0.1:9999");
    assert_eq!(resolved.batch_size, 12);
    assert_eq!(resolved.dimensions, 768);
    assert_eq!(resolved.timeout_ms, 1234);
    assert_eq!(resolved.max_retries, 0);
    assert_eq!(resolved.retry_base_delay_ms, 0.0);
    assert_eq!(resolved.cache_max_entries, 0);
    assert_eq!(resolved.cache_ttl_ms, 42.0);
    assert!(!resolved.normalize);
    assert_eq!(resolved.truncate, Some(EmbeddingTruncate::Right));

    let explicit = resolve(
        json!({
            "provider": "cohere",
            "model": "explicit-model",
            "baseUrl": "https://example.test/v2/",
            "batchSize": 5,
            "dimensions": 1536,
            "timeoutMs": 99,
            "normalize": true,
            "truncate": "left",
            "apiKeyEnv": "DAO_COHERE_KEY"
        }),
        &env,
    )
    .unwrap();
    assert_eq!(explicit.provider, EmbeddingProvider::Cohere);
    assert_eq!(explicit.model, "explicit-model");
    assert_eq!(explicit.request_base_url(), "https://example.test/v2");
    assert_eq!(explicit.batch_size, 5);
    assert_eq!(explicit.timeout_ms, 99);
    assert_eq!(explicit.truncate, Some(EmbeddingTruncate::Left));
    assert!(explicit.normalize);

    // env bool parsing variants
    for raw in ["1", "true", "TRUE", "yes"] {
        let value = resolve(
            json!({}),
            &EmbeddingEnv::new().with(ENV_PROVIDER, "ollama").with(ENV_ENABLED, raw),
        )
        .unwrap();
        assert!(value.enabled, "env bool {raw}");
    }
    for raw in ["0", "false", "no"] {
        let value = resolve(
            json!({}),
            &EmbeddingEnv::new().with(ENV_PROVIDER, "ollama").with(ENV_ENABLED, raw),
        )
        .unwrap();
        assert!(!value.enabled, "env bool {raw}");
    }
    let ignored_invalid_bool =
        resolve(json!({}), &EmbeddingEnv::new().with(ENV_NORMALIZE, "maybe")).unwrap();
    assert!(ignored_invalid_bool.normalize, "invalid env bool falls back to default");
}

#[test]
fn provider_defaults_are_applied_per_provider() {
    let ollama = resolve(json!({"provider": "ollama"}), &EmbeddingEnv::new()).unwrap();
    assert_eq!(ollama.model, "nomic-embed-text");
    assert_eq!(ollama.request_base_url(), "http://127.0.0.1:11434");

    let cohere = resolve(json!({"provider": "cohere"}), &EmbeddingEnv::new()).unwrap();
    assert_eq!(cohere.model, "embed-english-v3.0");
    assert_eq!(cohere.request_base_url(), "https://api.cohere.ai/v2");

    let azure_missing = resolve(json!({"provider": "azure-openai"}), &EmbeddingEnv::new()).unwrap_err();
    assert!(azure_missing.has_issue_at(ConfigErrorCode::EmbeddingConfigInvalid, "plugins.dao-memory.embedding.model"));

    let azure_disabled = resolve(
        json!({
            "provider": "azure-openai",
            "model": "deployment",
            "baseUrl": "https://azure.example"
        }),
        &EmbeddingEnv::new(),
    )
    .unwrap();
    assert!(!azure_disabled.enabled);
}

#[test]
fn qwen_discrete_dimensions_are_enforced() {
    let default_06b = resolve(
        json!({"provider": "ollama", "model": "qwen/qwen3-embedding-0.6b"}),
        &EmbeddingEnv::new(),
    )
    .unwrap();
    assert_eq!(default_06b.dimensions, 1024);

    let bad = resolve(
        json!({"provider": "ollama", "model": "qwen/qwen3-embedding-0.6b", "dimensions": 1536}),
        &EmbeddingEnv::new(),
    )
    .unwrap_err();
    assert!(bad.has_issue_at(ConfigErrorCode::EmbeddingConfigInvalid, "plugins.dao-memory.embedding.dimensions"));

    let good = resolve(
        json!({"provider": "ollama", "model": "QWen/Qwen3-Embedding-4B", "dimensions": 2560}),
        &EmbeddingEnv::new(),
    )
    .unwrap();
    assert_eq!(good.dimensions, 2560);

    let good8b = resolve(
        json!({"provider": "ollama", "model": "qwen/qwen3-embedding-8b", "dimensions": 4096}),
        &EmbeddingEnv::new(),
    )
    .unwrap();
    assert_eq!(good8b.dimensions, 4096);
}

#[test]
fn credential_references_env_and_credential_store() {
    let env = EmbeddingEnv::new()
        .with(ENV_API_KEY, "sk-env-secret")
        .with("DAO_KEY_A", "sk-ref-secret");
    let from_default_env = resolve(
        json!({"enabled": true, "provider": "openai"}),
        &env,
    )
    .unwrap();
    assert_eq!(from_default_env.api_key().unwrap().expose(), "sk-env-secret");

    let from_named_env = resolve(
        json!({"enabled": true, "provider": "openai", "apiKeyEnv": "DAO_KEY_A"}),
        &env,
    )
    .unwrap();
    assert_eq!(from_named_env.api_key().unwrap().expose(), "sk-ref-secret");

    let from_ref = resolve(
        json!({"enabled": true, "provider": "openai", "apiKey": "env:DAO_KEY_A"}),
        &env,
    )
    .unwrap();
    assert_eq!(from_ref.api_key().unwrap().expose(), "sk-ref-secret");

    let missing_ref = resolve(
        json!({"enabled": true, "provider": "openai", "apiKey": "env:DAO_MISSING"}),
        &env,
    )
    .unwrap_err();
    assert!(missing_ref.has_issue_at(
        ConfigErrorCode::EmbeddingCredentialMissing,
        "plugins.dao-memory.embedding.apiKey"
    ));

    let credentials = CredentialMap::new().with("dao-openai", "sk-credential-secret");
    let from_credential = resolve_embedding(
        &json!({"enabled": true, "provider": "openai", "apiKey": "credential:dao-openai"}),
        &EmbeddingEnv::new(),
        Some(&credentials),
        BASE,
    )
    .unwrap();
    assert_eq!(
        from_credential.api_key().unwrap().expose(),
        "sk-credential-secret"
    );

    let missing_credential = resolve_embedding(
        &json!({"enabled": true, "provider": "openai", "apiKey": "credential:absent"}),
        &EmbeddingEnv::new(),
        Some(&credentials),
        BASE,
    )
    .unwrap_err();
    assert!(missing_credential.has_code(ConfigErrorCode::EmbeddingCredentialMissing));

    let ollama_enabled = resolve(json!({"enabled": true, "provider": "ollama"}), &EmbeddingEnv::new()).unwrap();
    assert!(ollama_enabled.api_key().is_none());
}

#[test]
fn enabled_provider_requires_credential_reference() {
    let error = resolve(
        json!({"enabled": true, "provider": "openai"}),
        &EmbeddingEnv::new(),
    )
    .unwrap_err();
    assert!(error.has_issue_at(
        ConfigErrorCode::EmbeddingCredentialMissing,
        "plugins.dao-memory.embedding.apiKey"
    ));

    let deferred = resolve(
        json!({"enabled": true, "provider": "openai", "apiKeyEnv": "DAO_LATER"}),
        &EmbeddingEnv::new(),
    )
    .unwrap();
    assert!(deferred.api_key().is_none());
    assert!(deferred.has_credential_reference);

    let azure_missing_fields = resolve(
        json!({
            "enabled": true,
            "provider": "azure-openai",
            "model": "deployment",
            "baseUrl": "https://azure.example",
            "apiKeyEnv": "DAO_KEY"
        }),
        &EmbeddingEnv::new(),
    )
    .unwrap_err();
    assert!(azure_missing_fields.has_issue_at(
        ConfigErrorCode::EmbeddingConfigInvalid,
        "plugins.dao-memory.embedding.azureDeployment"
    ));
}

#[test]
fn inline_secrets_are_rejected_and_never_echoed() {
    let raw_secret = "sk-live-very-secret-value-123";
    let raw = json!({"enabled": true, "provider": "openai", "apiKey": raw_secret});
    let error = resolve(raw.clone(), &EmbeddingEnv::new()).unwrap_err();
    assert!(error.has_issue_at(
        ConfigErrorCode::ConfigSecretReferenceInvalid,
        "plugins.dao-memory.embedding.apiKey"
    ));
    let rendered = format!("{error}");
    assert!(!rendered.contains(raw_secret), "error must not echo secret: {rendered}");

    let document = json!({
        "configVersion": 1,
        "plugins": {"dao-memory": {"embedding": {"apiKey": raw_secret}}}
    });
    let doc_error = load_config_str(&document.to_string()).unwrap_err();
    assert!(doc_error.has_code(ConfigErrorCode::ConfigSecretReferenceInvalid));
    assert!(!format!("{doc_error}").contains(raw_secret));

    let bad_ref = resolve(
        json!({"apiKey": "vault:whatever"}),
        &EmbeddingEnv::new(),
    )
    .unwrap_err();
    assert!(bad_ref.has_issue_at(
        ConfigErrorCode::ConfigSecretReferenceInvalid,
        "plugins.dao-memory.embedding.apiKey"
    ));
}

#[test]
fn env_parse_errors_and_unsupported_provider_are_localized() {
    let bad_dimensions = resolve(
        json!({}),
        &EmbeddingEnv::new().with(ENV_DIMENSIONS, "abc"),
    )
    .unwrap_err();
    assert!(bad_dimensions.has_issue_at(
        ConfigErrorCode::EmbeddingConfigInvalid,
        &format!("env.{ENV_DIMENSIONS}")
    ));

    let zero_dimensions = resolve(
        json!({}),
        &EmbeddingEnv::new().with(ENV_DIMENSIONS, "0"),
    )
    .unwrap_err();
    assert!(zero_dimensions.has_issue_at(
        ConfigErrorCode::EmbeddingConfigInvalid,
        &format!("env.{ENV_DIMENSIONS}")
    ));

    let bad_provider = resolve(
        json!({}),
        &EmbeddingEnv::new().with(ENV_PROVIDER, "mystery"),
    )
    .unwrap_err();
    assert!(bad_provider.has_issue_at(
        ConfigErrorCode::EmbeddingConfigInvalid,
        &format!("env.{ENV_PROVIDER}")
    ));

    let bad_truncate = resolve(
        json!({}),
        &EmbeddingEnv::new().with(ENV_TRUNCATE, "center"),
    )
    .unwrap_err();
    assert!(bad_truncate.has_issue_at(
        ConfigErrorCode::EmbeddingConfigInvalid,
        &format!("env.{ENV_TRUNCATE}")
    ));

    let bad_retry = resolve(
        json!({}),
        &EmbeddingEnv::new().with(ENV_MAX_RETRIES, "-1"),
    )
    .unwrap_err();
    assert!(bad_retry.has_issue_at(
        ConfigErrorCode::EmbeddingConfigInvalid,
        &format!("env.{ENV_MAX_RETRIES}")
    ));
}

#[test]
fn azure_enabled_requires_deployment_and_api_version() {
    let base = json!({
        "enabled": true,
        "provider": "azure-openai",
        "model": "deployment",
        "baseUrl": "https://azure.example",
        "apiKeyEnv": "DAO_KEY",
        "azureDeployment": "dep",
        "azureApiVersion": "2025-01-01"
    });
    let resolved = resolve(base.clone(), &EmbeddingEnv::new()).unwrap();
    assert_eq!(resolved.azure_deployment.as_deref(), Some("dep"));
    assert_eq!(resolved.azure_api_version.as_deref(), Some("2025-01-01"));

    let mut missing_version = base;
    missing_version.as_object_mut().unwrap().remove("azureApiVersion");
    let error = resolve(missing_version, &EmbeddingEnv::new()).unwrap_err();
    assert!(error.has_issue_at(
        ConfigErrorCode::EmbeddingConfigInvalid,
        "plugins.dao-memory.embedding.azureApiVersion"
    ));

    let from_env = resolve(
        json!({
            "enabled": true,
            "provider": "azure-openai",
            "model": "deployment",
            "baseUrl": "https://azure.example",
            "apiKeyEnv": "DAO_KEY"
        }),
        &EmbeddingEnv::new()
            .with(ENV_AZURE_DEPLOYMENT, "env-dep")
            .with(ENV_AZURE_API_VERSION, "2024-10-21"),
    )
    .unwrap();
    assert_eq!(from_env.azure_deployment.as_deref(), Some("env-dep"));
    assert_eq!(from_env.azure_api_version.as_deref(), Some("2024-10-21"));
}

#[test]
fn debug_and_redacted_output_never_leak_secrets_or_url_credentials() {
    let env = EmbeddingEnv::new().with(ENV_API_KEY, "sk-top-secret-987");
    let resolved = resolve(
        json!({
            "enabled": true,
            "provider": "openai",
            "baseUrl": "https://user:pass@api.example.test/v1?key=query-secret#frag"
        }),
        &env,
    )
    .unwrap();
    assert_eq!(resolved.request_base_url(), "https://user:pass@api.example.test/v1?key=query-secret#frag");
    assert_eq!(resolved.safe_base_url(), "https://api.example.test/v1");

    let debug = format!("{resolved:?}");
    assert!(!debug.contains("sk-top-secret-987"), "debug leaked key: {debug}");
    assert!(!debug.contains("pass"), "debug leaked userinfo: {debug}");
    assert!(!debug.contains("query-secret"), "debug leaked query: {debug}");

    let redacted = resolved.redacted_json();
    let redacted_text = redacted.to_string();
    assert!(!redacted_text.contains("sk-top-secret-987"));
    assert!(!redacted_text.contains("pass"));
    assert!(!redacted_text.contains("query-secret"));
    assert_eq!(redacted["apiKey"], json!("[REDACTED]"));
    assert_eq!(redacted["apiKeyPresent"], json!(true));
    assert_eq!(redacted["baseUrl"], json!("https://api.example.test/v1"));

    let secret = SecretString::new("sk-display-secret".to_string());
    assert_eq!(format!("{secret:?}"), "\"[REDACTED]\"");
    assert_eq!(format!("{secret}"), "[REDACTED]");
    assert_eq!(secret.expose(), "sk-display-secret");
}

#[test]
fn safe_base_url_and_recursive_redaction() {
    assert_eq!(
        safe_base_url("https://u:p@host.example:8443/v1/?token=abc#frag"),
        "https://host.example:8443/v1"
    );
    assert_eq!(safe_base_url("http://127.0.0.1:11434"), "http://127.0.0.1:11434");
    assert_eq!(safe_base_url("not a url"), "");
    assert_eq!(safe_base_url("https://"), "");

    let value = json!({
        "apiKey": "sk-123",
        "apiKeyEnv": "DAO_KEY",
        "nested": {"password": "p", "items": [{"token": "t", "ok": "visible"}]},
        "list": [1, 2]
    });
    let redacted = redact_value(&value);
    assert_eq!(redacted["apiKey"], json!("[REDACTED]"));
    assert_eq!(redacted["apiKeyEnv"], json!("DAO_KEY"));
    assert_eq!(redacted["nested"]["password"], json!("[REDACTED]"));
    assert_eq!(redacted["nested"]["items"][0]["token"], json!("[REDACTED]"));
    assert_eq!(redacted["nested"]["items"][0]["ok"], json!("visible"));
    assert_eq!(redacted["list"], json!([1, 2]));
}

#[test]
fn document_resolved_embedding_uses_reference_without_leaking() {
    let loaded = load_config_str(
        &json!({
            "configVersion": 1,
            "plugins": {"dao-memory": {"embedding": {
                "enabled": true,
                "provider": "openai",
                "apiKey": "env:DAO_TEST_KEY"
            }}}
        })
        .to_string(),
    )
    .unwrap();
    let env = EmbeddingEnv::new().with("DAO_TEST_KEY", "sk-doc-secret");
    let resolved = loaded
        .document
        .resolved_embedding("dao-memory", &env, None)
        .unwrap()
        .unwrap();
    assert_eq!(resolved.api_key().unwrap().expose(), "sk-doc-secret");
    let redacted = loaded.document.redacted_json().to_string();
    assert!(!redacted.contains("sk-doc-secret"));
    assert_eq!(
        loaded.document.to_json()["plugins"]["dao-memory"]["embedding"]["apiKey"],
        json!("env:DAO_TEST_KEY")
    );
}
