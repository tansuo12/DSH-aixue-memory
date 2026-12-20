// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

#![allow(dead_code)]

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use dao_core::ledger::{
    AuthorityTier, FacetSchemaRecord, FacetValue, RecordKind, RevisionRecord, RootRecord, Scope,
    ValueType,
};
use dao_memory::*;

pub fn scope() -> Scope {
    Scope {
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
    }
}

pub fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "dao-memory-t24-{}-{label}-{sequence}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create temp dir");
    path
}

pub fn test_memory_config() -> MemoryCoreConfig {
    let mut config = MemoryCoreConfig::default();
    config.tools_enabled = true;
    config.scope = Some(scope());
    config.top_k = 5;
    config.max_expanded_bytes = 8192;
    config.max_evidence_hits = 3;
    config.max_expansions_per_stage = 3;
    config.capability_default_actions = vec![
        dao_memory::CapabilityAction::Read,
        dao_memory::CapabilityAction::Trace,
    ];
    config
}

pub fn handler_config() -> ToolHandlerConfig {
    ToolHandlerConfig::from_memory_config(&test_memory_config()).expect("handler config")
}

pub fn sample_revision() -> RevisionRecord {
    RevisionRecord {
        revision_id: "rev-1".to_owned(),
        memory_id: "mem-1".to_owned(),
        generation: 1,
        schema_version: 1,
        kind: RecordKind::Observation,
        authority: AuthorityTier::Authoritative,
        value: FacetValue::Text {
            text: "black".to_owned(),
        },
        subject_id: "desk".to_owned(),
        facet_id: "color".to_owned(),
        object_type: None,
        space: None,
        knower: None,
        observer: None,
        source_refs: vec!["session:1".to_owned()],
        producer: None,
        producer_version: None,
        derivation: None,
        comparability_key: None,
        fusion_policy_version: None,
        scale_version: None,
        computed_at: None,
        observed_at: 900,
        valid_from: None,
        valid_to: None,
        recorded_at: 900,
        relation_type: None,
        relation_refs: None,
        supersedes_revision_id: None,
        confidence: None,
        allowed_uses: None,
        forbidden_uses: None,
        retention_class: None,
        expires_at: None,
        erasure_rule_id: None,
        change_reason: "observed".to_owned(),
        tags: None,
        content_hash: "h1".to_owned(),
        evidence_snapshot: None,
        sources: None,
        disagreement: None,
        minority_views: None,
    }
}

pub fn root_for(memory_id: &str) -> RootRecord {
    RootRecord {
        memory_id: memory_id.to_owned(),
        tenant_id: "t".to_owned(),
        workspace_id: "w".to_owned(),
        owner_id: "o".to_owned(),
        generation: 1,
        head_revision_id: "rev-1".to_owned(),
        status: dao_core::ledger::MemoryStatus::Active,
        schema_version: 1,
        erasure_receipt: None,
    }
}

pub fn tool_memory(memory_id: &str, revision: RevisionRecord) -> ToolMemory {
    ToolMemory {
        root: root_for(memory_id),
        revision,
    }
}

pub fn schema_record(facet_id: &str, layer: &str, data_type: ValueType, default_visible: bool) -> FacetSchemaRecord {
    FacetSchemaRecord {
        object_type: "thing".to_owned(),
        facet_id: facet_id.to_owned(),
        data_type,
        unit: None,
        sensitivity: dao_core::ledger::Sensitivity::Internal,
        visibility_layer: dao_core::ledger::VisibilityLayer::parse(layer).unwrap(),
        default_visible,
        version: 1,
    }
}

pub struct TestStoreState {
    pub read: StoreRead<ToolMemory>,
    pub read_history: StoreRead<Vec<RevisionRecord>>,
    pub query_hot: StoreRead<Vec<ToolMemory>>,
    pub read_object: StoreRead<Vec<ToolObjectMemory>>,
    pub enqueue: StoreRead<String>,
    pub list_facet_schemas: StoreRead<Vec<FacetSchemaRecord>>,
    pub read_calls: Vec<(Scope, String)>,
    pub read_history_calls: Vec<(Scope, String)>,
    pub query_hot_calls: Vec<(Scope, Option<String>, i64, Option<ToolHotFilter>)>,
    pub read_object_calls: Vec<(Scope, String, Option<i64>)>,
    pub enqueue_calls: Vec<ToolEnqueueCommand>,
    pub list_facet_schemas_calls: Vec<(Scope, String)>,
}

impl TestStoreState {
    fn new() -> Self {
        Self {
            read: Err(StoreRefusal::code_only("MEMORY_NOT_FOUND")),
            read_history: Err(StoreRefusal::code_only("MEMORY_NOT_FOUND")),
            query_hot: Ok(Vec::new()),
            read_object: Ok(Vec::new()),
            enqueue: Ok("op-1".to_owned()),
            list_facet_schemas: Ok(Vec::new()),
            read_calls: Vec::new(),
            read_history_calls: Vec::new(),
            query_hot_calls: Vec::new(),
            read_object_calls: Vec::new(),
            enqueue_calls: Vec::new(),
            list_facet_schemas_calls: Vec::new(),
        }
    }
}

#[derive(Clone)]
pub struct TestStore {
    state: Rc<RefCell<TestStoreState>>,
}

impl TestStore {
    pub fn new() -> (Self, Rc<RefCell<TestStoreState>>) {
        let state = Rc::new(RefCell::new(TestStoreState::new()));
        (
            Self {
                state: state.clone(),
            },
            state,
        )
    }
}

impl ToolStore for TestStore {
    fn read(&self, scope: &Scope, memory_id: &str) -> StoreRead<ToolMemory> {
        let mut state = self.state.borrow_mut();
        state.read_calls.push((scope.clone(), memory_id.to_owned()));
        state.read.clone()
    }

    fn read_history(&self, scope: &Scope, memory_id: &str) -> StoreRead<Vec<RevisionRecord>> {
        let mut state = self.state.borrow_mut();
        state
            .read_history_calls
            .push((scope.clone(), memory_id.to_owned()));
        state.read_history.clone()
    }

    fn query_hot(
        &self,
        scope: &Scope,
        subject_id: Option<&str>,
        limit: i64,
        filter: Option<&ToolHotFilter>,
    ) -> StoreRead<Vec<ToolMemory>> {
        let mut state = self.state.borrow_mut();
        state.query_hot_calls.push((
            scope.clone(),
            subject_id.map(str::to_owned),
            limit,
            filter.cloned(),
        ));
        state.query_hot.clone()
    }

    fn read_object(
        &self,
        scope: &Scope,
        subject_id: &str,
        as_of: Option<i64>,
    ) -> StoreRead<Vec<ToolObjectMemory>> {
        let mut state = self.state.borrow_mut();
        state
            .read_object_calls
            .push((scope.clone(), subject_id.to_owned(), as_of));
        state.read_object.clone()
    }

    fn enqueue(&mut self, command: &ToolEnqueueCommand) -> StoreRead<String> {
        let mut state = self.state.borrow_mut();
        state.enqueue_calls.push(command.clone());
        state.enqueue.clone()
    }

    fn list_facet_schemas(
        &self,
        scope: &Scope,
        object_type: &str,
    ) -> StoreRead<Vec<FacetSchemaRecord>> {
        let mut state = self.state.borrow_mut();
        state
            .list_facet_schemas_calls
            .push((scope.clone(), object_type.to_owned()));
        state.list_facet_schemas.clone()
    }
}

pub struct TestTraceSource {
    pub events: Result<Vec<ToolSessionEvent>, String>,
}

impl ToolTraceSource for TestTraceSource {
    fn read_events(&self, _session_id: &str) -> Result<Vec<ToolSessionEvent>, String> {
        self.events.clone()
    }
}

pub struct TestEvidence {
    pub events: Vec<EpisodeEvent>,
    pub sessions: Vec<(String, Vec<EpisodeEvent>)>,
}

impl EvidenceSource for TestEvidence {
    fn read_event(
        &self,
        session_id: &str,
        seq: i64,
    ) -> Result<EvidenceWindow, EvidenceFailure> {
        self.events
            .iter()
            .find(|event| event.session_id == session_id && event.seq == seq)
            .cloned()
            .map(|target| EvidenceWindow { target })
            .ok_or_else(|| EvidenceFailure::new("SESSION_QUERY_EVENT_NOT_FOUND"))
    }

    fn read_session(&self, session_id: &str) -> Result<EvidenceSession, EvidenceFailure> {
        self.sessions
            .iter()
            .find(|(id, _)| id == session_id)
            .map(|(_, events)| EvidenceSession {
                events: events.clone(),
            })
            .ok_or_else(|| EvidenceFailure::new("SESSION_QUERY_SESSION_NOT_FOUND"))
    }
}
