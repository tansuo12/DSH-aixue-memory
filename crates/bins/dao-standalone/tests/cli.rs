// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
#[cfg(unix)]
use std::process::Child;
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(unix)]
use std::thread;
#[cfg(unix)]
use std::time::Duration;

use dao_core::ledger::{
    FacetSchemaRecord, Ledger, LedgerBatch, RevisionRecord, RootRecord,
};
#[cfg(unix)]
use dao_plugin_sidecar::SidecarClient;
use serde_json::{Value, json};

const TENANT: &str = "tenant-synth-001";
const WORKSPACE: &str = "workspace-synth-001";
const OWNER: &str = "owner-synth-001";

fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "dao-standalone-cli-{}-{label}-{sequence}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create temp dir");
    path
}

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_dao-standalone")
}

fn run(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(binary())
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run dao-standalone");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).expect("stdout utf8"),
        String::from_utf8(output.stderr).expect("stderr utf8"),
    )
}

fn base_config(root: &Path) -> Value {
    json!({
        "configVersion": 1,
        "plugins": {
            "dao-memory": {
                "enabled": true,
                "toolsEnabled": true,
                "topK": 1,
                "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"},
                "vectorIndexPath": root.join("vectors.json").to_string_lossy(),
                "aliasVectorIndexPath": root.join("alias-vectors.json").to_string_lossy()
            },
            "dao-memory-cold": {
                "path": root.join("cold.sqlite").to_string_lossy(),
                "openAt": "first-search"
            },
            "dao-memory-mcp": {
                "hotLimit": 1,
                "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"}
            }
        }
    })
}

fn write_config(root: &Path, config: &Value) -> PathBuf {
    let path = root.join("config.json");
    fs::write(&path, serde_json::to_string_pretty(config).unwrap()).expect("write config");
    path
}

fn seed_ledger(path: &Path) {
    let observed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(1000)
        - 1000;
    let rows = [
        ("mem-desk-color", "desk", "black"),
        ("mem-desk-other", "lamp", "white"),
    ];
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
    let mut ledger = Ledger::open(path).expect("seed ledger");
    ledger.write_batch(&batch).expect("seed batch");
}

#[test]
fn cli_usage_config_validate_and_self_check_contract() {
    let (code, stdout, stderr) = run(&["--help"]);
    assert_eq!(code, 0);
    assert!(stderr.is_empty());
    assert!(stdout.contains("dao-standalone config validate"));
    assert!(stdout.contains("dao-standalone migrate"));

    let (code, stdout, stderr) = run(&[]);
    assert_eq!(code, 2);
    assert!(stdout.is_empty());
    assert!(stderr.starts_with("usage:"));

    let (code, _, _) = run(&["nope"]);
    assert_eq!(code, 2);

    let root = temp_dir("validate");
    let config = base_config(&root);
    let config_path = write_config(&root, &config);
    let (code, stdout, stderr) = run(&[
        "config",
        "validate",
        "--config",
        config_path.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.is_empty());
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["ok"], true);
    assert_eq!(report["configVersion"], 1);
    assert_eq!(report["migration"]["migrated"], false);
    assert_eq!(report["memory"]["p2Enabled"], false);
    assert_eq!(report["memory"]["wakeSemantic"], false);

    // v0 包装结构迁移。
    let v0_path = root.join("v0.json");
    fs::write(
        &v0_path,
        json!({"plugins": config["plugins"].clone()}).to_string(),
    )
    .unwrap();
    let (code, stdout, _) = run(&[
        "config",
        "validate",
        "--config",
        v0_path.to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["migration"]["migrated"], true);
    assert_eq!(report["migration"]["from"], 0);
    assert_eq!(report["migration"]["to"], 1);
    assert_eq!(report["configVersion"], 1);

    // 严格 JSON 字段定位失败；stderr 不含绝对路径。
    let bad_path = root.join("bad.json");
    fs::write(
        &bad_path,
        json!({
            "configVersion": 1,
            "plugins": {
                "dao-memory": {
                    "toolsEnabled": true,
                    "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"},
                    "unknownField": 1
                }
            }
        })
        .to_string(),
    )
    .unwrap();
    let (code, stdout, stderr) = run(&["config", "validate", "--config", bad_path.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(stdout.is_empty());
    let error: Value = serde_json::from_str(&stderr).unwrap();
    assert_eq!(error["error"]["code"], "CONFIG_FIELD_UNKNOWN");
    assert_eq!(error["error"]["kind"], "config");
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("plugins.dao-memory.unknownField")
    );
    assert!(!stderr.contains(&root.to_string_lossy().into_owned()));

    // 内联凭据不回显。
    let secret = "sk-standalone-inline-secret";
    let mut inline = base_config(&root);
    inline["plugins"]["dao-memory"]["embedding"] = json!({
        "enabled": true,
        "apiKey": secret
    });
    let inline_path = root.join("inline.json");
    fs::write(&inline_path, inline.to_string()).unwrap();
    let (code, stdout, stderr) = run(&[
        "config",
        "validate",
        "--config",
        inline_path.to_str().unwrap(),
    ]);
    assert_eq!(code, 1);
    assert!(stdout.is_empty());
    let error: Value = serde_json::from_str(&stderr).unwrap();
    assert_eq!(error["error"]["code"], "CONFIG_SECRET_REFERENCE_INVALID");
    assert!(!stderr.contains(secret));

    // self-check：库不存在 → initialize；MCP 实际初始化后 → existing。
    let ledger = root.join("ledger.sqlite");
    let cold = root.join("cold.sqlite");
    let (code, stdout, _) = run(&[
        "self-check",
        "--config",
        config_path.to_str().unwrap(),
        "--ledger",
        ledger.to_str().unwrap(),
        "--cold",
        cold.to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["selfCheck"]["ledger"], "initialize");
    assert_eq!(report["selfCheck"]["cold"], "initialize");

    let mcp = Command::new(binary())
        .args([
            "mcp",
            "--config",
            config_path.to_str().unwrap(),
            "--ledger",
            ledger.to_str().unwrap(),
            "--cold",
            cold.to_str().unwrap(),
            "--vector-index",
            root.join("vectors.json").to_str().unwrap(),
            "--alias-vector-index",
            root.join("alias-vectors.json").to_str().unwrap(),
        ])
        .stdin(Stdio::null())
        .output()
        .expect("run mcp");
    assert!(mcp.status.success());
    let (code, stdout, _) = run(&[
        "self-check",
        "--config",
        config_path.to_str().unwrap(),
        "--ledger",
        ledger.to_str().unwrap(),
        "--cold",
        cold.to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["selfCheck"]["ledger"], "existing");
    assert_eq!(report["selfCheck"]["cold"], "existing");

    // self-check：库损坏 → 拒绝。
    let corrupt_root = temp_dir("corrupt");
    let corrupt_config = base_config(&corrupt_root);
    let corrupt_config_path = write_config(&corrupt_root, &corrupt_config);
    fs::write(corrupt_root.join("ledger.sqlite"), b"not sqlite").unwrap();
    let (code, stdout, stderr) = run(&[
        "self-check",
        "--config",
        corrupt_config_path.to_str().unwrap(),
        "--ledger",
        corrupt_root.join("ledger.sqlite").to_str().unwrap(),
        "--cold",
        corrupt_root.join("cold.sqlite").to_str().unwrap(),
    ]);
    assert_eq!(code, 1);
    assert!(stdout.is_empty());
    let error: Value = serde_json::from_str(&stderr).unwrap();
    assert_eq!(error["error"]["code"], "MEMORY_STORE_QUARANTINED");
    assert_eq!(error["error"]["kind"], "ledger_corrupt");
    assert!(!stderr.contains(&corrupt_root.to_string_lossy().into_owned()));

    // 路径冲突（ledger == cold）与空路径缺失。
    let (code, _, stderr) = run(&[
        "self-check",
        "--config",
        config_path.to_str().unwrap(),
        "--ledger",
        cold.to_str().unwrap(),
    ]);
    assert_eq!(code, 1);
    let error: Value = serde_json::from_str(&stderr).unwrap();
    assert_eq!(error["error"]["kind"], "path_conflict");

    let (code, _, stderr) = run(&[
        "self-check",
        "--config",
        config_path.to_str().unwrap(),
        "--ledger",
        "",
    ]);
    assert_eq!(code, 1);
    let error: Value = serde_json::from_str(&stderr).unwrap();
    assert_eq!(error["error"]["kind"], "path_missing");

    // 缺配置显式失败，不回显绝对路径。
    let missing = root.join("missing.json");
    let (code, stdout, stderr) = run(&["config", "validate", "--config", missing.to_str().unwrap()]);
    assert_eq!(code, 1);
    assert!(stdout.is_empty());
    let error: Value = serde_json::from_str(&stderr).unwrap();
    assert_eq!(error["error"]["code"], "CONFIG_PARSE_ERROR");
    assert!(!stderr.contains(&root.to_string_lossy().into_owned()));

    // 权限不足（Unix 只读目录）。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perm_root = temp_dir("permission");
        let readonly = perm_root.join("readonly");
        fs::create_dir_all(&readonly).unwrap();
        let perm_config = base_config(&perm_root);
        let perm_config_path = write_config(&perm_root, &perm_config);
        fs::set_permissions(&readonly, fs::Permissions::from_mode(0o555)).unwrap();
        let (code, stdout, stderr) = run(&[
            "mcp",
            "--config",
            perm_config_path.to_str().unwrap(),
            "--ledger",
            readonly.join("ledger.sqlite").to_str().unwrap(),
            "--cold",
            perm_root.join("cold.sqlite").to_str().unwrap(),
        ]);
        fs::set_permissions(&readonly, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(code, 1);
        assert!(stdout.is_empty());
        assert!(stderr.contains("dsh: MCP startup failed:"));
        assert!(stderr.contains("permission_denied"), "{stderr}");
        assert!(!stderr.contains(&perm_root.to_string_lossy().into_owned()));
        let _ = fs::remove_dir_all(perm_root);
    }
    let _ = fs::remove_dir_all(root);
    let _ = fs::remove_dir_all(corrupt_root);
}

fn response_text(response: &Value) -> String {
    response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("")
        .to_owned()
}

#[test]
fn mcp_subcommand_real_chain_and_stdio_contract() {
    let root = temp_dir("mcp");
    let ledger_path = root.join("ledger.sqlite");
    let cold_path = root.join("cold.sqlite");
    seed_ledger(&ledger_path);
    let config = base_config(&root);
    let config_path = write_config(&root, &config);
    let mut child = Command::new(binary())
        .args([
            "mcp",
            "--config",
            config_path.to_str().unwrap(),
            "--ledger",
            ledger_path.to_str().unwrap(),
            "--cold",
            cold_path.to_str().unwrap(),
            "--vector-index",
            root.join("vectors.json").to_str().unwrap(),
            "--alias-vector-index",
            root.join("alias-vectors.json").to_str().unwrap(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn standalone mcp");
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let send = |stdin: &mut std::process::ChildStdin, frame: Value| {
        stdin
            .write_all(format!("{frame}\n").as_bytes())
            .expect("write frame");
        stdin.flush().expect("flush");
    };
    let receive = |reader: &mut BufReader<std::process::ChildStdout>| -> Value {
        let mut line = String::new();
        let read = reader.read_line(&mut line).expect("read line");
        assert!(read > 0, "closed stdout early");
        serde_json::from_str(&line).expect("stdout protocol frame json")
    };
    send(
        &mut stdin,
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
            "protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"cli-test","version":"1"}}}),
    );
    let init = receive(&mut reader);
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    send(
        &mut stdin,
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
    );
    let list = receive(&mut reader);
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 12);
    send(
        &mut stdin,
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{
            "name":"dao_memory_search","arguments":{"query":"white"}}}),
    );
    let search = receive(&mut reader);
    let text = response_text(&search);
    assert!(
        text.contains("cold memory mem-desk-other@rev-mem-desk-other"),
        "{text}"
    );
    send(
        &mut stdin,
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{
            "name":"dao_memory_remember","arguments":{
                "body":"the desk is black","subjectId":"desk","facetId":"color",
                "sourceRef":"session:cli#0","changeReason":"user said so"}}}),
    );
    let remember = receive(&mut reader);
    let remember_text = response_text(&remember);
    assert!(remember_text.starts_with("candidate queued: "), "{remember_text}");
    let operation_id = remember_text
        .trim_start_matches("candidate queued: ")
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned();
    send(
        &mut stdin,
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{
            "name":"dao_memory_forget","arguments":{"operationId":operation_id}}}),
    );
    let forget = receive(&mut reader);
    assert_eq!(
        response_text(&forget),
        format!("candidate withdrawn: {operation_id} (no active memory was deleted)")
    );
    drop(stdin);
    let status = child.wait().expect("wait");
    assert!(status.success());
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut stderr)
        .unwrap();
    assert!(stderr.is_empty(), "stderr clean: {stderr}");
    assert!(cold_path.metadata().unwrap().len() > 0);

    // 缺配置失败路径：stdout 为空，stderr 有固定前缀且无绝对路径。
    let missing_config = root.join("missing.json");
    let output = Command::new(binary())
        .args([
            "mcp",
            "--config",
            missing_config.to_str().unwrap(),
            "--ledger",
            ledger_path.to_str().unwrap(),
            "--cold",
            cold_path.to_str().unwrap(),
        ])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("dsh: MCP startup failed:"));
    assert!(!stderr.contains(&root.to_string_lossy().into_owned()));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn t_v18_low_risk_findings_fixed() {
    // F-01：p2Enabled=false 时损坏的 p2StatePath 不阻断 self-check；启用后才拒绝。
    let root = temp_dir("f01-p2-disabled");
    let p2_path = root.join("p2.json");
    fs::write(&p2_path, b"{broken").unwrap();
    let mut config = base_config(&root);
    config["plugins"]["dao-memory"]["p2Enabled"] = json!(false);
    config["plugins"]["dao-memory"]["p2StatePath"] = json!(p2_path.to_string_lossy());
    let config_path = write_config(&root, &config);
    let (code, stdout, stderr) = run(&[
        "self-check",
        "--config",
        config_path.to_str().unwrap(),
        "--ledger",
        root.join("ledger.sqlite").to_str().unwrap(),
        "--cold",
        root.join("cold.sqlite").to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{stderr}");
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["selfCheck"]["p2State"], "disabled");

    config["plugins"]["dao-memory"]["p2Enabled"] = json!(true);
    let config_path = write_config(&root, &config);
    let (code, stdout, stderr) = run(&[
        "self-check",
        "--config",
        config_path.to_str().unwrap(),
        "--ledger",
        root.join("ledger.sqlite").to_str().unwrap(),
        "--cold",
        root.join("cold.sqlite").to_str().unwrap(),
    ]);
    assert_eq!(code, 1);
    assert!(stdout.is_empty());
    let error: Value = serde_json::from_str(&stderr).unwrap();
    assert_eq!(error["error"]["code"], "MEMORY_STORE_QUARANTINED");
    assert_eq!(error["error"]["kind"], "store_corrupt");
    let _ = fs::remove_dir_all(root);

    // F-02：MCP 形态 p2Enabled=true + toolsEnabled=false 显式拒绝（不静默覆盖）。
    let root = temp_dir("f02-mcp-p2-conflict");
    let mut config = base_config(&root);
    config["plugins"]["dao-memory"]["p2Enabled"] = json!(true);
    config["plugins"]["dao-memory"]["toolsEnabled"] = json!(false);
    let config_path = write_config(&root, &config);
    let (code, stdout, stderr) = run(&[
        "config",
        "validate",
        "--config",
        config_path.to_str().unwrap(),
    ]);
    assert_eq!(code, 1);
    assert!(stdout.is_empty());
    let error: Value = serde_json::from_str(&stderr).unwrap();
    assert_eq!(error["error"]["code"], "MEMORY_INPUT_INVALID");
    assert_eq!(error["error"]["kind"], "dependency_unavailable");
    assert!(
        error["error"]["message"]
            .as_str()
            .unwrap()
            .contains("p2Enabled requires toolsEnabled")
    );
    let output = Command::new(binary())
        .args([
            "mcp",
            "--config",
            config_path.to_str().unwrap(),
            "--ledger",
            root.join("ledger.sqlite").to_str().unwrap(),
            "--cold",
            root.join("cold.sqlite").to_str().unwrap(),
        ])
        .stdin(Stdio::null())
        .output()
        .expect("run mcp conflict");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("dsh: MCP startup failed:"));
    assert!(stderr.contains("MEMORY_INPUT_INVALID"));
    assert!(stderr.contains("p2Enabled requires toolsEnabled"));
    assert!(!stderr.contains(&root.to_string_lossy().into_owned()));
    let _ = fs::remove_dir_all(root);

    // F-03a：self-check 检查父目录可写性（只读目录新建账本失败）。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_dir("f03-readonly");
        let readonly = root.join("readonly");
        fs::create_dir_all(&readonly).unwrap();
        let config_path = write_config(&root, &base_config(&root));
        fs::set_permissions(&readonly, fs::Permissions::from_mode(0o555)).unwrap();
        let (code, stdout, stderr) = run(&[
            "self-check",
            "--config",
            config_path.to_str().unwrap(),
            "--ledger",
            readonly.join("ledger.sqlite").to_str().unwrap(),
            "--cold",
            root.join("cold.sqlite").to_str().unwrap(),
        ]);
        fs::set_permissions(&readonly, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(code, 1);
        assert!(stdout.is_empty());
        let error: Value = serde_json::from_str(&stderr).unwrap();
        assert_eq!(error["error"]["kind"], "permission_denied");
        assert!(!stderr.contains(&root.to_string_lossy().into_owned()));
        let _ = fs::remove_dir_all(root);
    }

    // F-03b：self-check 检查 embedding feature 可用性（feature-off 必须失败）。
    let root = temp_dir("f03-embedding");
    let mut config = base_config(&root);
    config["plugins"]["dao-memory"]["embedding"] = json!({
        "enabled": true,
        "provider": "openai",
        "model": "test-model",
        "dimensions": 2,
        "apiKeyEnv": "T18_SELF_CHECK_KEY"
    });
    let config_path = write_config(&root, &config);
    let output = Command::new(binary())
        .args([
            "self-check",
            "--config",
            config_path.to_str().unwrap(),
            "--ledger",
            root.join("ledger.sqlite").to_str().unwrap(),
            "--cold",
            root.join("cold.sqlite").to_str().unwrap(),
        ])
        .env("T18_SELF_CHECK_KEY", "secret-value")
        .stdin(Stdio::null())
        .output()
        .expect("run self-check embedding");
    if dao_memory::assembly::embedding_feature_enabled() {
        assert_eq!(output.status.code(), Some(0));
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["dependencies"]["embeddingFeature"], true);
        assert_eq!(report["dependencies"]["embeddingEnabled"], true);
    } else {
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        let error: Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(error["error"]["code"], "EMBEDDING_REQUEST_FAILED");
        assert_eq!(error["error"]["kind"], "dependency_unavailable");
        assert!(!String::from_utf8_lossy(&output.stderr).contains("secret-value"));
    }
    let _ = fs::remove_dir_all(root);

    // F-04：只读冷库目录返回权限 kind 而非 cold_corrupt。
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_dir("f04-cold-permission");
        let readonly = root.join("cold-readonly");
        fs::create_dir_all(&readonly).unwrap();
        let config_path = write_config(&root, &base_config(&root));
        let cold_path = readonly.join("cold.sqlite");
        fs::set_permissions(&readonly, fs::Permissions::from_mode(0o555)).unwrap();
        let output = Command::new(binary())
            .args([
                "mcp",
                "--config",
                config_path.to_str().unwrap(),
                "--ledger",
                root.join("ledger.sqlite").to_str().unwrap(),
                "--cold",
                cold_path.to_str().unwrap(),
            ])
            .stdin(Stdio::null())
            .output()
            .expect("run mcp cold permission");
        fs::set_permissions(&readonly, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("MEMORY_COLD_INDEX_STALE"));
        assert!(stderr.contains("permission_denied"), "{stderr}");
        assert!(!stderr.contains("cold_corrupt"), "{stderr}");
        assert!(!stderr.contains(&root.to_string_lossy().into_owned()));
        let _ = fs::remove_dir_all(root);
    }

    // F-05：serve 配置失败不创建单实例锁文件/运行时目录。
    let root = temp_dir("f05-serve-lock-order");
    let runtime = root.join("run");
    let socket = runtime.join("serve.sock");
    let lock = runtime.join("serve.lock");
    let (code, stdout, stderr) = run(&[
        "serve",
        "--config",
        root.join("missing.json").to_str().unwrap(),
        "--socket",
        socket.to_str().unwrap(),
        "--lock-file",
        lock.to_str().unwrap(),
        "--ledger",
        root.join("ledger.sqlite").to_str().unwrap(),
        "--cold",
        root.join("cold.sqlite").to_str().unwrap(),
    ]);
    assert_eq!(code, 1);
    assert!(stdout.is_empty());
    let error: Value = serde_json::from_str(&stderr).unwrap();
    assert_eq!(error["error"]["code"], "CONFIG_PARSE_ERROR");
    assert!(!runtime.exists(), "config failure must not create runtime dir/lock");
    assert!(!lock.exists());
    let _ = fs::remove_dir_all(root);
}

// ---- T-I13 迁移夹具（最小合成旧账本）----

fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    let mut index = 0;
    while index < bytes.len() {
        let b0 = bytes[index] as u32;
        let b1 = bytes.get(index + 1).copied();
        let b2 = bytes.get(index + 2).copied();
        let triple = (b0 << 16) | ((b1.unwrap_or(0) as u32) << 8) | (b2.unwrap_or(0) as u32);
        out.push(ALPHABET[((triple >> 18) & 0x3f) as usize] as char);
        out.push(ALPHABET[((triple >> 12) & 0x3f) as usize] as char);
        if b1.is_some() {
            out.push(ALPHABET[((triple >> 6) & 0x3f) as usize] as char);
        }
        if b2.is_some() {
            out.push(ALPHABET[(triple & 0x3f) as usize] as char);
        }
        index += 3;
    }
    out
}

fn key_segment(value: &str) -> String {
    let encoded = base64url(value.as_bytes());
    format!("{}-{encoded}", encoded.len())
}

fn minimal_ledger(domain_version: i64) -> Value {
    let scope = format!(
        "{}{}{}",
        key_segment(TENANT),
        key_segment(WORKSPACE),
        key_segment(OWNER)
    );
    let root_key = format!("{}{}", scope, key_segment("mem-cli-1"));
    let revision_key = key_segment("rev-cli-1");
    json!({
        "fixture": "standalone-cli-minimal",
        "source": "synthetic",
        "domain": "dao_memory_store",
        "format": "logical-tables-v1",
        "domainVersion": domain_version,
        "compatibleVersions": [11, 10, 9],
        "layout": "per-record",
        "tablePresence": {
            "roots": true,
            "revisions": true,
            "ingest": true,
            "erasure_rules": true,
            "facet_schemas": true,
            "aliases": true
        },
        "tables": {
            "roots": {
                root_key: {
                    "memoryId": "mem-cli-1",
                    "tenantId": TENANT,
                    "workspaceId": WORKSPACE,
                    "ownerId": OWNER,
                    "generation": 1,
                    "headRevisionId": "rev-cli-1",
                    "status": "active",
                    "schemaVersion": 1
                }
            },
            "revisions": {
                revision_key: {
                    "revisionId": "rev-cli-1",
                    "memoryId": "mem-cli-1",
                    "generation": 1,
                    "schemaVersion": 1,
                    "kind": "observation",
                    "authority": "inferred",
                    "value": {"type": "text", "text": "cli migration body"},
                    "subjectId": "desk",
                    "facetId": "color",
                    "sourceRefs": ["session:cli#0"],
                    "observedAt": 1000,
                    "recordedAt": 1000,
                    "changeReason": "cli synthetic migration",
                    "contentHash": "sha256:cli-minimal"
                }
            },
            "ingest": {},
            "erasure_rules": {},
            "facet_schemas": {},
            "aliases": {}
        }
    })
}

fn write_old(root: &Path, domain_version: i64) {
    fs::create_dir_all(root.join("ledger")).expect("ledger dir");
    fs::write(
        root.join("ledger/ledger.json"),
        serde_json::to_string_pretty(&minimal_ledger(domain_version)).expect("json"),
    )
    .expect("write ledger");
}

#[test]
fn migration_commands_delegate_to_t_i13_real_surface() {
    let root = temp_dir("migrate");
    let old = root.join("old");
    let target = root.join("new");
    let backup = root.join("backup");
    write_old(&old, 12);
    let (code, stdout, stderr) = run(&[
        "migrate",
        "--source",
        old.to_str().unwrap(),
        "--target",
        target.to_str().unwrap(),
        "--backup",
        backup.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{stderr}");
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["command"], "migrate");
    assert_eq!(report["status"], "planned");
    assert_eq!(report["writesPerformed"], false);
    assert!(!target.exists());
    assert!(!backup.exists());

    let (code, stdout, _) = run(&[
        "migrate",
        "--source",
        old.to_str().unwrap(),
        "--target",
        target.to_str().unwrap(),
        "--backup",
        backup.to_str().unwrap(),
        "--confirm",
    ]);
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["status"], "migrated");
    assert!(target.join("ledger.sqlite").is_file());

    let (code, stdout, _) = run(&[
        "verify",
        "--target",
        target.to_str().unwrap(),
        "--source",
        old.to_str().unwrap(),
        "--sample",
        "10",
    ]);
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["ok"], true);

    let (code, stdout, _) = run(&["status", "--target", target.to_str().unwrap()]);
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["state"], "complete");

    let out = root.join("exported");
    let (code, stdout, _) = run(&[
        "export",
        "--target",
        target.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["status"], "planned");
    assert!(!out.exists());

    let (code, stdout, _) = run(&[
        "export",
        "--target",
        target.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--confirm",
    ]);
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["status"], "exported");
    assert!(out.join("ledger/ledger.json").is_file());

    let (code, stdout, _) = run(&[
        "rollback",
        "--target",
        target.to_str().unwrap(),
        "--backup",
        backup.to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["status"], "rollback_planned");
    assert!(target.exists());

    let (code, stdout, _) = run(&[
        "rollback",
        "--target",
        target.to_str().unwrap(),
        "--backup",
        backup.to_str().unwrap(),
        "--confirm",
    ]);
    assert_eq!(code, 0);
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["status"], "rolled_back");
    assert!(!target.exists());

    // 不支持版本：退出码 1、stdout 空、stderr 编码 JSON。
    let old_bad = root.join("old-bad");
    let target_bad = root.join("new-bad");
    write_old(&old_bad, 8);
    let (code, stdout, stderr) = run(&[
        "migrate",
        "--source",
        old_bad.to_str().unwrap(),
        "--target",
        target_bad.to_str().unwrap(),
        "--confirm",
    ]);
    assert_eq!(code, 1);
    assert!(stdout.is_empty());
    let error: Value = serde_json::from_str(&stderr).unwrap();
    assert_eq!(error["error"]["code"], "MIGRATION_VERSION_UNSUPPORTED");
    assert!(!target_bad.exists());
    let _ = fs::remove_dir_all(root);
}

#[cfg(unix)]
fn wait_for_file(path: &Path) {
    for _ in 0..500 {
        if path.exists() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out waiting for {}", path.display());
}

#[cfg(unix)]
fn spawn_serve(
    config: &Path,
    root: &Path,
    socket: &Path,
    lock: &Path,
    ledger: &Path,
    cold: &Path,
) -> Child {
    Command::new(binary())
        .args([
            "serve",
            "--config",
            config.to_str().unwrap(),
            "--ledger",
            ledger.to_str().unwrap(),
            "--cold",
            cold.to_str().unwrap(),
            "--vector-index",
            root.join("vectors.json").to_str().unwrap(),
            "--alias-vector-index",
            root.join("alias-vectors.json").to_str().unwrap(),
            "--socket",
            socket.to_str().unwrap(),
            "--lock-file",
            lock.to_str().unwrap(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn serve")
}

#[cfg(unix)]
#[test]
fn local_rpc_serve_protocol_lock_and_restart() {
    let root = temp_dir("serve");
    let ledger = root.join("ledger.sqlite");
    let cold = root.join("cold.sqlite");
    seed_ledger(&ledger);
    let config_path = write_config(&root, &base_config(&root));
    let socket = root.join("run").join("standalone.sock");
    let lock = root.join("run").join("standalone.lock");

    let mut child = spawn_serve(&config_path, &root, &socket, &lock, &ledger, &cold);
    wait_for_file(&socket);
    let mut client = SidecarClient::connect_unix(&socket).expect("connect rpc");
    let init = client.initialize().expect("initialize");
    assert_eq!(
        init["result"]["protocolVersion"],
        dao_ipc_protocol::PROTOCOL_VERSION
    );
    assert_eq!(
        init["result"]["protocol"],
        dao_ipc_protocol::PROTOCOL_NAME
    );
    let status = client
        .request("status/get", Some(json!({})))
        .expect("status/get");
    assert_eq!(status["result"]["status"], "ready");
    let tools = client
        .request("tools/list", Some(json!({})))
        .expect("tools/list");
    assert_eq!(tools["result"]["registeredCount"], 12);
    assert_eq!(tools["result"]["exposedCount"], 7);
    let search = client
        .request(
            "tools/call",
            Some(json!({"name":"dao_memory_search","arguments":{"query":"white"}})),
        )
        .expect("tools/call");
    let text = search["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("");
    assert!(
        text.contains("cold memory mem-desk-other@rev-mem-desk-other"),
        "RPC search should use real cold service: {text}"
    );
    let shutdown = client.shutdown().expect("shutdown");
    assert_eq!(shutdown["result"]["ok"], true);
    drop(client);
    let status = child.wait().expect("wait server");
    assert!(status.success());
    let mut stdout = String::new();
    child.stdout.take().unwrap().read_to_string(&mut stdout).unwrap();
    let mut stderr = String::new();
    child.stderr.take().unwrap().read_to_string(&mut stderr).unwrap();
    assert!(stdout.is_empty(), "serve stdout must stay empty");
    assert!(stderr.is_empty(), "serve stderr clean: {stderr}");
    assert!(!socket.exists(), "socket cleaned on shutdown");

    // 第二实例同单实例锁被拒绝（MEMORY_CONFLICT/already_running），且在 ledger 之前失败。
    let mut first = spawn_serve(&config_path, &root, &socket, &lock, &ledger, &cold);
    wait_for_file(&socket);
    let second = spawn_serve(&config_path, &root, &socket, &lock, &ledger, &cold);
    let output = second.wait_with_output().expect("second instance");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let error: Value = serde_json::from_str(&String::from_utf8(output.stderr).unwrap()).unwrap();
    assert_eq!(error["error"]["code"], "MEMORY_CONFLICT");
    assert_eq!(error["error"]["kind"], "already_running");
    let mut client = SidecarClient::connect_unix(&socket).expect("reconnect");
    let _ = client.initialize().expect("init again");
    let _ = client.shutdown().expect("shutdown first");
    drop(client);
    assert!(first.wait().expect("wait first").success());

    // 不同锁文件但同一账本：账本单写者锁拒绝（LEDGER_WRITER_LOCKED）。
    let mut first = spawn_serve(&config_path, &root, &socket, &lock, &ledger, &cold);
    wait_for_file(&socket);
    let socket2 = root.join("run").join("standalone2.sock");
    let lock2 = root.join("run").join("standalone2.lock");
    let second = spawn_serve(&config_path, &root, &socket2, &lock2, &ledger, &cold);
    let output = second.wait_with_output().expect("second writer");
    assert_eq!(output.status.code(), Some(1));
    let error: Value = serde_json::from_str(&String::from_utf8(output.stderr).unwrap()).unwrap();
    assert_eq!(error["error"]["code"], "LEDGER_WRITER_LOCKED");
    assert_eq!(error["error"]["kind"], "writer_locked");
    let mut client = SidecarClient::connect_unix(&socket).expect("reconnect first");
    let _ = client.initialize().expect("init");
    let _ = client.shutdown().expect("shutdown");
    drop(client);
    assert!(first.wait().expect("wait first").success());

    // 重启后状态保留，服务可再次启动并读到冷索引命中。
    let mut restarted = spawn_serve(&config_path, &root, &socket, &lock, &ledger, &cold);
    wait_for_file(&socket);
    let mut client = SidecarClient::connect_unix(&socket).expect("connect restarted");
    let _ = client.initialize().expect("init restarted");
    let search = client
        .request(
            "tools/call",
            Some(json!({"name":"dao_memory_search","arguments":{"query":"white"}})),
        )
        .expect("search restarted");
    let text = search["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("");
    assert!(
        text.contains("cold memory mem-desk-other@rev-mem-desk-other"),
        "restart must keep state: {text}"
    );
    let _ = client.shutdown().expect("shutdown restarted");
    drop(client);
    assert!(restarted.wait().expect("wait restarted").success());
    let _ = fs::remove_dir_all(root);
}
