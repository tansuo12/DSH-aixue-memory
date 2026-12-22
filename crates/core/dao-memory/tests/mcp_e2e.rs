// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use dao_core::ledger::{
    FacetSchemaRecord, Ledger, LedgerBatch, RevisionRecord, RootRecord,
};
use serde_json::{Value, json};

fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "dao-mcp-e2e-{}-{label}-{sequence}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create temp dir");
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

fn response_text(response: &Value) -> String {
    response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("")
        .to_owned()
}

#[test]
fn dao_mcp_binary_runs_real_config_ledger_cold_chain_and_stdio_contract() {
    let root = temp_dir("real-chain");
    let ledger_path = root.join("ledger.sqlite");
    let cold_path = root.join("cold.sqlite");
    seed_ledger(&ledger_path);
    let config_path = root.join("config.json");
    let config = json!({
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
                "path": cold_path.to_string_lossy(),
                "openAt": "first-search"
            },
            "dao-memory-mcp": {
                "hotLimit": 1,
                "scope": {"tenantId": "t", "workspaceId": "w", "ownerId": "o"}
            }
        }
    });
    fs::write(&config_path, serde_json::to_string_pretty(&config).unwrap()).unwrap();

    let binary = env!("CARGO_BIN_EXE_dao-mcp");
    let mut child = Command::new(binary)
        .arg("--config")
        .arg(&config_path)
        .arg("--ledger")
        .arg(&ledger_path)
        .arg("--cold")
        .arg(&cold_path)
        .arg("--vector-index")
        .arg(root.join("vectors.json"))
        .arg("--alias-vector-index")
        .arg(root.join("alias-vectors.json"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn dao-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let mut reader = BufReader::new(stdout);

    let send = |stdin: &mut std::process::ChildStdin, frame: Value| {
        stdin
            .write_all(format!("{frame}\n").as_bytes())
            .expect("write stdin frame");
        stdin.flush().expect("flush stdin");
    };
    let receive = |reader: &mut BufReader<std::process::ChildStdout>| -> Value {
        let mut line = String::new();
        let read = reader.read_line(&mut line).expect("read response");
        assert!(read > 0, "server closed stdout early");
        serde_json::from_str(&line).expect("stdout must be protocol frames only")
    };

    send(&mut stdin, json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "e2e", "version": "1"}
        }
    }));
    let init = receive(&mut reader);
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");

    send(&mut stdin, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}));
    let list = receive(&mut reader);
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 12);

    send(&mut stdin, json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {"name": "dao_memory_search", "arguments": {"query": "white"}}
    }));
    let search = receive(&mut reader);
    let search_text = response_text(&search);
    assert!(
        search_text.contains("cold memory mem-desk-other@rev-mem-desk-other"),
        "cold service hit expected through MCP: {search_text}"
    );

    send(&mut stdin, json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": {
            "name": "dao_memory_search",
            "arguments": {
                "query": "black",
                "scope": {"tenantId": "evil", "workspaceId": "evil", "ownerId": "evil"}
            }
        }
    }));
    let rejected = receive(&mut reader);
    assert_eq!(rejected["result"]["isError"], true);
    assert_eq!(response_text(&rejected), "unknown argument(s): scope");

    send(&mut stdin, json!({
        "jsonrpc": "2.0",
        "id": 5,
        "method": "tools/call",
        "params": {
            "name": "dao_memory_remember",
            "arguments": {
                "body": "the desk is black",
                "subjectId": "desk",
                "facetId": "color",
                "sourceRef": "session:e2e#0",
                "changeReason": "user said so"
            }
        }
    }));
    let remember = receive(&mut reader);
    let remember_text = response_text(&remember);
    assert!(
        remember_text.starts_with("candidate queued: "),
        "remember must queue candidate only: {remember_text}"
    );
    assert!(remember_text.contains("candidate only; not active memory"));
    let operation_id = remember_text
        .trim_start_matches("candidate queued: ")
        .split_whitespace()
        .next()
        .expect("operation id")
        .to_owned();

    send(&mut stdin, json!({
        "jsonrpc": "2.0",
        "id": 6,
        "method": "tools/call",
        "params": {
            "name": "dao_memory_forget",
            "arguments": {"operationId": operation_id}
        }
    }));
    let forget = receive(&mut reader);
    assert_eq!(
        response_text(&forget),
        format!(
            "candidate withdrawn: {operation_id} (no active memory was deleted)"
        )
    );

    drop(stdin);
    let status = child.wait().expect("wait dao-mcp");
    assert!(status.success());
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .expect("stderr")
        .read_to_string(&mut stderr)
        .expect("read stderr");
    assert!(stderr.is_empty(), "stderr should be clean: {stderr}");
    assert!(
        cold_path.metadata().map(|meta| meta.len()).unwrap_or(0) > 0,
        "real cold sqlite must be initialized"
    );
    // 账本落盘：ingest 有一条候选记录，且未成为活跃记忆。
    let ledger = Ledger::open(&ledger_path).expect("reopen ledger");
    let scope = dao_core::ledger::Scope {
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
    };
    assert_eq!(ledger.list_roots_in_scope(&scope).unwrap().len(), 2);
    let ingest = ledger.list_ingest("t", "session:e2e", 10).unwrap();
    assert_eq!(ingest.len(), 1, "remember must persist one candidate ingest row");
    let _ = ledger;
    let _ = fs::remove_dir_all(root);
}
