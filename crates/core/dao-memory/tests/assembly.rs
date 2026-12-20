// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use dao_config::EmbeddingEnv;
use dao_core::ledger::{
    FacetSchemaRecord, Ledger, LedgerBatch, RevisionRecord, RootRecord,
};
use dao_memory::assembly::{
    AssemblyInputs, AssemblyProfile, PathOverrides, assemble, load_config,
    resolve_config_path_with, resolve_runtime_paths_with,
};
use dao_memory::{ToolSession};
use serde_json::{Value, json};

fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "dao-memory-assembly-{}-{label}-{sequence}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create temp dir");
    path
}

fn base_config(root: &Path) -> Value {
    json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "enabled": true,
                "toolsEnabled": true,
                "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"},
                "vectorIndexPath": root.join("vectors.json").to_string_lossy(),
                "aliasVectorIndexPath": root.join("alias-vectors.json").to_string_lossy()
            },
            "dao-memory-cold": {
                "path": root.join("cold.sqlite").to_string_lossy(),
                "openAt": "first-search",
                "relationExpansion": "off"
            },
            "dao-memory-mcp": {
                "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"}
            }
        }
    })
}

struct Prepared {
    config_path: PathBuf,
    document: dao_config::ResolvedConfigDocument,
    migration: dao_config::MigrationReport,
    overrides: PathOverrides,
}

fn prepare(root: PathBuf, config: Value) -> Prepared {
    let config_path = root.join("config.json");
    fs::write(&config_path, serde_json::to_string_pretty(&config).unwrap()).expect("write config");
    let loaded = load_config(&config_path).expect("load config");
    Prepared {
        overrides: PathOverrides {
            ledger: Some(root.join("ledger.sqlite")),
            ..PathOverrides::default()
        },
        config_path,
        document: loaded.document,
        migration: loaded.migration,
    }
}

impl Prepared {
    fn inputs(self, profile: AssemblyProfile) -> Result<AssemblyInputs, dao_memory::assembly::AssemblyError> {
        let lookup = |_key: &str| -> Option<String> { None };
        let path = resolve_config_path_with(
            &lookup,
            profile,
            Some(self.config_path.as_path()),
        )?;
        let paths = resolve_runtime_paths_with(
            &lookup,
            profile,
            &self.overrides,
            &self.document,
            &path,
        )?;
        Ok(AssemblyInputs {
            profile,
            document: self.document,
            migration: Some(self.migration),
            paths,
            embedding_env: EmbeddingEnv::new(),
            credentials: None,
            embedding_transport: None,
        })
    }
}

fn seed_ledger(path: &Path, rows: &[(&str, &str, &str)]) {
    let observed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(1000)
        - 1000;
    let mut roots = Vec::new();
    let mut revisions = Vec::new();
    for (memory_id, subject, text) in rows {
        let revision_id = format!("rev-{memory_id}");
        roots.push(
            RootRecord::from_json(&json!({
                "memoryId": memory_id,
                "tenantId": "t",
                "workspaceId": "w",
                "ownerId": "o",
                "generation": 1,
                "headRevisionId": revision_id,
                "status": "active",
                "schemaVersion": 1
            }))
            .unwrap(),
        );
        revisions.push(
            RevisionRecord::from_json(&json!({
                "revisionId": revision_id,
                "memoryId": memory_id,
                "generation": 1,
                "schemaVersion": 1,
                "kind": "observation",
                "authority": "authoritative",
                "value": {"type": "text", "text": text},
                "subjectId": subject,
                "facetId": "color",
                "objectType": "thing",
                "sourceRefs": ["session:seed#0"],
                "observedAt": observed,
                "recordedAt": observed,
                "changeReason": "seed",
                "contentHash": "hash"
            }))
            .unwrap(),
        );
    }
    let batch = LedgerBatch {
        roots,
        revisions,
        facet_schemas: vec![
            FacetSchemaRecord::from_json(&json!({
                "objectType": "thing",
                "facetId": "color",
                "dataType": "text",
                "sensitivity": "internal",
                "visibilityLayer": "default",
                "defaultVisible": true,
                "version": 1
            }))
            .unwrap(),
        ],
        ..LedgerBatch::default()
    };
    let mut ledger = Ledger::open(path).expect("open seed ledger");
    assert_eq!(ledger.path(), Some(path));
    ledger.write_batch(&batch).expect("seed batch");
}

#[test]
fn assembly_builds_real_components_and_default_switch_state() {
    let root = temp_dir("defaults");
    let prepared = prepare(root.clone(), base_config(&root));
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let runtime = assemble(inputs).expect("assemble");
    let summary = runtime.summary();
    assert_eq!(summary["ok"], true);
    assert_eq!(summary["switches"]["toolsEnabled"], true);
    assert_eq!(summary["switches"]["p2Enabled"], false);
    assert_eq!(summary["switches"]["p2Runtime"], false);
    assert_eq!(summary["switches"]["embeddingEnabled"], false);
    assert_eq!(summary["switches"]["wakeSemantic"], false);
    assert_eq!(summary["switches"]["semanticChannel"], false);
    assert_eq!(summary["tools"]["registered"], 12);
    assert_eq!(summary["tools"]["exposed"], 7);
    assert_eq!(summary["store"]["ledger"], "initialized");
    assert_eq!(summary["store"]["cold"], "initialized");
    assert!(root.join("ledger.sqlite").is_file());
    assert!(root.join("cold.sqlite").is_file());
    // 真实 ColdService 已装配（尚未首次搜索时不要求已打开）。
    assert_eq!(runtime.cold.status().opened, false);
    assert!(!runtime.embedding_enabled);
    drop(runtime);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn cold_service_reconciles_from_ledger_and_survives_restart() {
    let root = temp_dir("cold-e2e");
    let mut config = base_config(&root);
    config["plugins"]["dao-memory"]["topK"] = json!(1);
    let restart_config = config.clone();
    let prepared = prepare(root.clone(), config);
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let ledger_path = inputs.paths.ledger.clone();
    seed_ledger(
        &ledger_path,
        &[
            ("mem-desk-color", "desk", "black"),
            ("mem-desk-other", "lamp", "white"),
        ],
    );

    let runtime = assemble(inputs).expect("assemble with seeded ledger");
    let summary = runtime.summary();
    assert_eq!(summary["switches"]["memoryEnabled"], true);
    let mut runtime = runtime;
    let result = runtime
        .registry
        .invoke(
            "dao_memory_search",
            &json!({"query": "white"}),
            &ToolSession::default(),
        )
        .expect("search")
        .text
        .to_owned();
    assert!(result.contains("hot mem-desk-color.color=black"), "{result}");
    assert!(
        result.contains("cold memory mem-desk-other@rev-mem-desk-other"),
        "real ColdService hit expected: {result}"
    );
    let cold_status = runtime.cold.status();
    assert!(cold_status.opened, "cold service opened on search");
    assert!(cold_status.doc_count >= 2);

    drop(runtime);
    let prepared = prepare(root.clone(), restart_config);
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let runtime = assemble(inputs).expect("reassemble");
    assert_eq!(runtime.summary()["store"]["ledger"], "existing");
    assert_eq!(runtime.summary()["store"]["cold"], "existing");
    let runtime = runtime;
    let mut runtime = runtime;
    let again = runtime
        .registry
        .invoke(
            "dao_memory_search",
            &json!({"query": "white"}),
            &ToolSession::default(),
        )
        .expect("search after restart")
        .text
        .to_owned();
    assert!(
        again.contains("cold memory mem-desk-other@rev-mem-desk-other"),
        "cold state must persist across restart: {again}"
    );
    drop(runtime);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn p2_switch_combinations_are_explicit() {
    // p2Enabled=true 且 toolsEnabled/scope 齐备：真实 P2 运行时与 12 工具暴露。
    let root = temp_dir("p2-on");
    let mut config = base_config(&root);
    config["plugins"]["dao-memory"]["p2Enabled"] = json!(true);
    config["plugins"]["dao-memory"]["p2StatePath"] =
        json!(root.join("p2.json").to_string_lossy());
    let prepared = prepare(root.clone(), config);
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let runtime = assemble(inputs).expect("p2 assemble");
    assert_eq!(runtime.summary()["switches"]["p2Enabled"], true);
    assert_eq!(runtime.summary()["switches"]["p2Runtime"], true);
    assert_eq!(runtime.summary()["tools"]["exposed"], 12);
    drop(runtime);
    let _ = fs::remove_dir_all(root);

    // p2Enabled=true 但 toolsEnabled=false：拒绝，不静默关闭。
    let root = temp_dir("p2-no-tools");
    let mut config = base_config(&root);
    config["plugins"]["dao-memory"]["p2Enabled"] = json!(true);
    config["plugins"]["dao-memory"]["toolsEnabled"] = json!(false);
    let prepared = prepare(root.clone(), config);
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let error = assemble(inputs).err().expect("must reject");
    assert_eq!(error.code(), "MEMORY_INPUT_INVALID");
    assert_eq!(error.kind(), "dependency_unavailable");
    let _ = fs::remove_dir_all(root);

    // F-02：MCP 形态不得把 p2Enabled=true + toolsEnabled=false 静默改成 true。
    let root = temp_dir("p2-mcp-no-tools");
    let mut config = base_config(&root);
    config["plugins"]["dao-memory"]["p2Enabled"] = json!(true);
    config["plugins"]["dao-memory"]["toolsEnabled"] = json!(false);
    let prepared = prepare(root.clone(), config);
    let inputs = prepared.inputs(AssemblyProfile::Mcp).expect("inputs");
    let error = assemble(inputs).err().expect("MCP must reject");
    assert_eq!(error.code(), "MEMORY_INPUT_INVALID");
    assert_eq!(error.kind(), "dependency_unavailable");
    assert!(error.message().contains("p2Enabled requires toolsEnabled"));
    let _ = fs::remove_dir_all(root);

    // p2Enabled=true 且状态文件损坏：拒绝。
    let root = temp_dir("p2-corrupt");
    let mut config = base_config(&root);
    config["plugins"]["dao-memory"]["p2Enabled"] = json!(true);
    let p2_path = root.join("p2.json");
    fs::write(&p2_path, b"{broken").unwrap();
    config["plugins"]["dao-memory"]["p2StatePath"] = json!(p2_path.to_string_lossy());
    let prepared = prepare(root.clone(), config);
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let error = assemble(inputs).err().expect("must reject corrupt p2");
    assert_eq!(error.code(), "MEMORY_STORE_QUARANTINED");
    assert_eq!(error.kind(), "store_corrupt");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn wake_semantic_requires_embedding_and_embedding_dependency_is_explicit() {
    // wakeSemantic=true 但 embedding.enabled=false：显式失败。
    let root = temp_dir("wake-no-embedding");
    let mut config = base_config(&root);
    config["plugins"]["dao-memory"]["wakeSemantic"] = json!(true);
    let prepared = prepare(root.clone(), config);
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let error = assemble(inputs).err().expect("must reject");
    assert_eq!(error.code(), "EMBEDDING_DISABLED");
    assert_eq!(error.kind(), "dependency_unavailable");
    let _ = fs::remove_dir_all(root);

    // embedding.enabled=true 但未编译/未启用传输：显式失败而非静默关闭。
    let root = temp_dir("embedding-off");
    let mut config = base_config(&root);
    config["plugins"]["dao-memory"]["embedding"] = json!({
        "enabled": true,
        "provider": "openai",
        "apiKeyEnv": "DSH_DAO_EMBEDDING_API_KEY",
        "model": "test-model",
        "dimensions": 2
    });
    let prepared = prepare(root.clone(), config);
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let result = assemble(inputs);
    match result {
        Ok(runtime) => {
            // embedding feature 开启且测试环境提供凭据时装配成功。
            assert!(runtime.embedding_enabled);
        }
        Err(error) => {
            #[cfg(not(feature = "embedding"))]
            {
                assert_eq!(error.code(), "EMBEDDING_REQUEST_FAILED");
                assert_eq!(error.kind(), "dependency_unavailable");
            }
            #[cfg(feature = "embedding")]
            {
                assert_eq!(error.code(), "EMBEDDING_CREDENTIAL_MISSING");
                assert_eq!(error.kind(), "dependency_unavailable");
            }
        }
    }
    let _ = fs::remove_dir_all(root);
}

#[cfg(feature = "embedding")]
#[test]
fn embedding_feature_on_wires_semantic_and_vector_through_local_http() {
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread;
    use std::time::Duration;

    fn read_request(stream: &mut TcpStream) -> (String, String) {
        let mut raw = Vec::new();
        let mut buffer = [0u8; 1024];
        let header_end = loop {
            if let Some(index) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
                break index + 4;
            }
            let read = stream.read(&mut buffer).expect("read request");
            if read == 0 {
                break raw.len();
            }
            raw.extend_from_slice(&buffer[..read]);
        };
        let head = String::from_utf8_lossy(&raw[..header_end.saturating_sub(4)]).into_owned();
        let content_length = head
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                if name.eq_ignore_ascii_case("content-length") {
                    value.trim().parse::<usize>().ok()
                } else {
                    None
                }
            })
            .unwrap_or(0);
        let mut body_bytes = raw[header_end..].to_vec();
        while body_bytes.len() < content_length {
            let read = stream.read(&mut buffer).expect("read body");
            if read == 0 {
                break;
            }
            body_bytes.extend_from_slice(&buffer[..read]);
        }
        (
            head,
            String::from_utf8_lossy(&body_bytes[..body_bytes.len().min(content_length)])
                .into_owned(),
        )
    }

    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        listener.set_nonblocking(true).unwrap();
        let mut requests = 0usize;
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        while std::time::Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    stream
                        .set_read_timeout(Some(Duration::from_secs(2)))
                        .unwrap();
                    let (head, body) = read_request(&mut stream);
                    if !head.starts_with("POST /v1/embeddings") {
                        continue;
                    }
                    let parsed: Value = serde_json::from_str(&body).expect("request json");
                    let count = parsed["input"]
                        .as_array()
                        .map(|items| items.len())
                        .unwrap_or(1);
                    let data: Vec<Value> = (0..count)
                        .map(|index| json!({"index": index, "embedding": [1.0, 0.0]}))
                        .collect();
                    let payload = json!({"data": data}).to_string();
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        payload.len(),
                        payload
                    );
                    let _ = stream.write_all(response.as_bytes());
                    let _ = stream.flush();
                    requests += 1;
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
        requests
    });

    let root = temp_dir("embedding-http");
    let mut config = base_config(&root);
    config["plugins"]["dao-memory"]["wakeSemantic"] = json!(true);
    config["plugins"]["dao-memory"]["wakeSemanticGateRank"] = json!(1.0);
    config["plugins"]["dao-memory"]["wakeSemanticMinSimilarity"] = json!(0.1);
    config["plugins"]["dao-memory"]["embedding"] = json!({
        "enabled": true,
        "provider": "openai",
        "model": "test-model",
        "baseUrl": format!("http://127.0.0.1:{port}/v1"),
        "apiKey": "env:TEST_EMBED_KEY",
        "dimensions": 2,
        "normalize": false,
        "timeoutMs": 3000,
        "maxRetries": 0
    });
    let prepared = prepare(root.clone(), config);
    let mut inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    inputs.embedding_env = EmbeddingEnv::new().with("TEST_EMBED_KEY", "secret");
    let ledger_path = inputs.paths.ledger.clone();
    seed_ledger(
        &ledger_path,
        &[("mem-a", "desk", "black"), ("mem-b", "desk", "white")],
    );
    let mut runtime = assemble(inputs).expect("assemble with embedding");
    let summary = runtime.summary();
    assert_eq!(summary["switches"]["embeddingEnabled"], true);
    assert_eq!(summary["switches"]["embeddingFeature"], true);
    assert_eq!(summary["switches"]["embeddingModel"], "test-model");
    assert_eq!(summary["switches"]["wakeSemantic"], true);
    assert_eq!(summary["switches"]["semanticChannel"], true);
    assert_eq!(summary["switches"]["toolSemantic"], true);
    // 通过搜索触发真实 HTTP embedding（测试本地回环端点，非 mock 传输）。
    let result = runtime
        .registry
        .invoke(
            "dao_memory_search",
            &json!({"query": "black desk"}),
            &ToolSession::default(),
        )
        .expect("search")
        .text
        .to_owned();
    assert!(!result.is_empty());
    assert!(
        root.join("vectors.json").is_file(),
        "vector index must be written through wiring"
    );
    // 语义唤醒通道走别名向量持久缓存。
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(1000);
    let mut candidate = dao_memory::CandidateFacet::new(
        "mem-alias",
        "rev-alias",
        dao_core::ledger::RecordKind::Observation,
        "desk",
        "color",
        now,
        "authoritative",
    );
    candidate.aliases = Some(vec![dao_memory::CandidateAlias {
        text: "surface".to_owned(),
        lang: "en".to_owned(),
        kind: dao_core::ledger::AliasKind::Alt,
        side: dao_memory::AliasSide::Object,
    }]);
    let trigger = dao_memory::WakeTrigger {
        event: dao_memory::WakeEvent {
            channel: "user".to_owned(),
            origin: None,
            object_ids: Vec::new(),
            terms: Vec::new(),
            text: Some("surface".to_owned()),
            at: now,
        },
        action_terms: Vec::new(),
        candidates: vec![candidate],
    };
    let items = runtime.memory_service.awaken(&trigger);
    assert!(!items.is_empty(), "semantic awaken should return ranked items");
    assert!(
        root.join("alias-vectors.json").is_file(),
        "alias vector index must persist through semantic channel"
    );
    let requests = server.join().expect("server join");
    assert!(requests >= 1, "embedding HTTP endpoint must be called");
    drop(runtime);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn path_conflict_missing_corrupt_permission_and_single_writer() {
    // 路径冲突（ledger == cold）。
    let root = temp_dir("conflict");
    let prepared = prepare(root.clone(), base_config(&root));
    let mut overrides = prepared.overrides.clone();
    overrides.ledger = Some(root.join("cold.sqlite"));
    let lookup = |_key: &str| -> Option<String> { None };
    let error = resolve_runtime_paths_with(
        &lookup,
        AssemblyProfile::Standalone,
        &overrides,
        &prepared.document,
        &prepared.config_path,
    )
    .err()
    .expect("conflict rejected");
    assert_eq!(error.code(), "MEMORY_INPUT_INVALID");
    assert_eq!(error.kind(), "path_conflict");
    let _ = fs::remove_dir_all(root);

    // 空路径覆盖必须显式失败。
    let root = temp_dir("missing-path");
    let prepared = prepare(root.clone(), base_config(&root));
    let mut overrides = prepared.overrides.clone();
    overrides.ledger = Some(PathBuf::new());
    let error = resolve_runtime_paths_with(
        &lookup,
        AssemblyProfile::Standalone,
        &overrides,
        &prepared.document,
        &prepared.config_path,
    )
    .err()
    .expect("missing path rejected");
    assert_eq!(error.code(), "MEMORY_INPUT_INVALID");
    assert_eq!(error.kind(), "path_missing");
    let _ = fs::remove_dir_all(root);

    // 账本损坏：拒绝。
    let root = temp_dir("corrupt-ledger");
    fs::write(root.join("ledger.sqlite"), b"not a sqlite database").unwrap();
    let prepared = prepare(root.clone(), base_config(&root));
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let error = assemble(inputs).err().expect("corrupt ledger rejected");
    assert_eq!(error.code(), "MEMORY_STORE_QUARANTINED");
    assert_eq!(error.kind(), "ledger_corrupt");
    let _ = fs::remove_dir_all(root);

    // 冷库损坏：拒绝。
    let root = temp_dir("corrupt-cold");
    fs::write(root.join("cold.sqlite"), b"not a sqlite database").unwrap();
    let prepared = prepare(root.clone(), base_config(&root));
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let error = assemble(inputs).err().expect("corrupt cold rejected");
    assert_eq!(error.code(), "MEMORY_COLD_INDEX_STALE");
    assert_eq!(error.kind(), "cold_corrupt");
    let _ = fs::remove_dir_all(root);

    // 单写者：同一账本第二个装配被 LEDGER_WRITER_LOCKED 拒绝；释放后可重启。
    let root = temp_dir("single-writer");
    let prepared = prepare(root.clone(), base_config(&root));
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let first = assemble(inputs).expect("first assemble");
    let prepared = prepare(root.clone(), base_config(&root));
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let error = assemble(inputs).err().expect("second writer rejected");
    assert_eq!(error.code(), "LEDGER_WRITER_LOCKED");
    assert_eq!(error.kind(), "writer_locked");
    drop(first);
    let prepared = prepare(root.clone(), base_config(&root));
    let inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
    let second = assemble(inputs).expect("restart after lock released");
    drop(second);
    let _ = fs::remove_dir_all(root);

    // 权限不足：只读目录无法创建账本（Unix）。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_dir("permission");
        let locked = root.join("readonly");
        fs::create_dir_all(&locked).unwrap();
        let prepared = prepare(root.clone(), base_config(&root));
        let mut inputs = prepared.inputs(AssemblyProfile::Standalone).expect("inputs");
        inputs.paths.ledger = locked.join("ledger.sqlite");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o555)).unwrap();
        let result = assemble(inputs);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        let error = result.err().expect("permission denied expected");
        assert_eq!(error.kind(), "permission_denied");
        let _ = fs::remove_dir_all(root);
    }
}

#[test]
fn config_strict_json_v0_migration_and_field_locating() {
    let root = temp_dir("config-strict");
    // v0 无 configVersion 包装结构迁移到 v1。
    let config_path = root.join("v0.json");
    let config = json!({
        "plugins": {
            "dao-memory": {
                "toolsEnabled": true,
                "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"}
            },
            "dao-memory-cold": {"path": root.join("cold.sqlite").to_string_lossy()},
            "dao-memory-mcp": {"scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"}}
        }
    });
    fs::write(&config_path, config.to_string()).unwrap();
    let loaded = load_config(&config_path).expect("v0 migrated");
    assert_eq!(loaded.migration.migrated, true);
    assert_eq!(loaded.migration.from_version, 0);
    assert_eq!(loaded.migration.to_version, 1);
    assert_eq!(loaded.document.version, 1);

    // 未知字段定位到完整字段路径。
    let unknown = json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "toolsEnabled": true,
                "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"},
                "nope": 1
            }
        }
    });
    let unknown_path = root.join("unknown.json");
    fs::write(&unknown_path, unknown.to_string()).unwrap();
    let error = load_config(&unknown_path).err().expect("unknown field rejected");
    assert_eq!(error.code(), "CONFIG_FIELD_UNKNOWN");
    assert!(error.message().contains("plugins.dao-memory.nope"), "{}", error.message());

    // 未来版本拒绝。
    let future_path = root.join("future.json");
    fs::write(&future_path, r#"{"configVersion":2}"#).unwrap();
    let error = load_config(&future_path).err().expect("future version rejected");
    assert_eq!(error.code(), "CONFIG_VERSION_UNSUPPORTED");

    // 内联凭据字面量拒绝且不回显。
    let secret = "sk-inline-secret-value";
    let inline = json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "toolsEnabled": true,
                "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"},
                "embedding": {"enabled": true, "apiKey": secret}
            }
        }
    });
    let inline_path = root.join("inline.json");
    fs::write(&inline_path, inline.to_string()).unwrap();
    let error = load_config(&inline_path).err().expect("inline secret rejected");
    assert_eq!(error.code(), "CONFIG_SECRET_REFERENCE_INVALID");
    assert!(!error.message().contains(secret));

    // 无 JS/YAML 求值：注释/尾逗号直接解析失败。
    let js_path = root.join("js.json");
    fs::write(&js_path, "{ // comment\n \"configVersion\": 1 }").unwrap();
    let error = load_config(&js_path).err().expect("strict JSON only");
    assert_eq!(error.code(), "CONFIG_PARSE_ERROR");
    let _ = fs::remove_dir_all(root);
}
