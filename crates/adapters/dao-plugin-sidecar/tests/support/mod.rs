// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use dao_core::ledger::{FacetSchemaRecord, Scope};
use dao_ipc_protocol::capability::CapabilityIssuer;
use dao_memory::config::MemoryCoreConfig;
use dao_memory::{StoreRead, ToolEnqueueCommand, ToolHotFilter, ToolMemory, ToolObjectMemory, ToolStore};
use dao_plugin_sidecar::config::TransportKind;
use dao_plugin_sidecar::service::{SidecarMetrics, SidecarService, ServiceLimits};
use serde_json::{Value, json};

pub fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "dao-sidecar-test-{}-{label}-{sequence}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("create temp dir");
    path
}

pub fn test_scope() -> Scope {
    Scope {
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
    }
}

pub fn test_memory_config() -> MemoryCoreConfig {
    let mut config = MemoryCoreConfig::default();
    config.tools_enabled = true;
    config.scope = Some(test_scope());
    config.top_k = 5;
    config.max_expanded_bytes = 8192;
    config.max_evidence_hits = 0;
    config.p2_enabled = false;
    config.p2_expansion_tools = false;
    config.capability_mode_enforced = false;
    config
}

#[derive(Default)]
pub struct CountingStore {
    pub enqueue_calls: Rc<Cell<usize>>,
    pub enqueue_commands: Rc<RefCell<Vec<ToolEnqueueCommand>>>,
    pub next_id: Rc<Cell<u64>>,
}

impl CountingStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue_count(&self) -> usize {
        self.enqueue_calls.get()
    }
}

impl ToolStore for CountingStore {
    fn read(&self, _scope: &Scope, _memory_id: &str) -> StoreRead<ToolMemory> {
        Err(dao_memory::StoreRefusal::code_only("MEMORY_NOT_FOUND"))
    }

    fn read_history(
        &self,
        _scope: &Scope,
        _memory_id: &str,
    ) -> StoreRead<Vec<dao_core::ledger::RevisionRecord>> {
        Err(dao_memory::StoreRefusal::code_only("MEMORY_NOT_FOUND"))
    }

    fn query_hot(
        &self,
        _scope: &Scope,
        _subject_id: Option<&str>,
        _limit: i64,
        _filter: Option<&ToolHotFilter>,
    ) -> StoreRead<Vec<ToolMemory>> {
        Ok(Vec::new())
    }

    fn read_object(
        &self,
        _scope: &Scope,
        _subject_id: &str,
        _as_of: Option<i64>,
    ) -> StoreRead<Vec<ToolObjectMemory>> {
        Ok(Vec::new())
    }

    fn enqueue(&mut self, command: &ToolEnqueueCommand) -> StoreRead<String> {
        self.enqueue_calls.set(self.enqueue_calls.get() + 1);
        self.enqueue_commands.borrow_mut().push(command.clone());
        let next = self.next_id.get() + 1;
        self.next_id.set(next);
        Ok(format!("op-{next}"))
    }

    fn list_facet_schemas(
        &self,
        _scope: &Scope,
        _object_type: &str,
    ) -> StoreRead<Vec<FacetSchemaRecord>> {
        Ok(Vec::new())
    }
}

pub fn default_limits() -> ServiceLimits {
    ServiceLimits {
        max_request_bytes: 1_048_576,
        max_response_bytes: 4_194_304,
        queue_capacity: 8,
        max_connections: 4,
        request_timeout_ms: 30_000,
    }
}

pub fn build_service(
    config: MemoryCoreConfig,
    store: Box<dyn ToolStore>,
) -> Result<SidecarService, String> {
    let issuer = CapabilityIssuer::from_random().map_err(|error| error.to_string())?;
    SidecarService::new(
        config,
        store,
        None,
        issuer,
        TransportKind::Unix,
        default_limits(),
        Arc::new(SidecarMetrics::default()),
    )
    .map_err(|error| error.to_string())
}

pub fn build_default_service() -> (SidecarService, CountingStore) {
    let count = CountingStore::new();
    let enqueue_calls = count.enqueue_calls.clone();
    let enqueue_commands = count.enqueue_commands.clone();
    let next_id = count.next_id.clone();
    let service = build_service(test_memory_config(), Box::new(count)).expect("build service");
    let handle = CountingStore {
        enqueue_calls,
        enqueue_commands,
        next_id,
    };
    (service, handle)
}

pub fn request(id: u64, method: &str, params: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params,
    })
}

pub fn initialize_params(version: &str) -> Value {
    json!({
        "protocolVersion": version,
        "clientInfo": { "name": "sidecar-test", "version": "1" },
    })
}

pub fn unix_listener_path(dir: &Path) -> PathBuf {
    dir.join("run").join("sidecar.sock")
}

#[cfg(unix)]
pub fn connect_unix(path: &Path) -> dao_plugin_sidecar::SidecarClient {
    dao_plugin_sidecar::SidecarClient::connect_unix(path).expect("connect unix socket")
}
