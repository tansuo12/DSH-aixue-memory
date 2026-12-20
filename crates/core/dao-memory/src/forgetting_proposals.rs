// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 遗忘提议持久化与管理面：只存元数据不存正文、原子写、损坏显式错误、
//! 身份/关系移除需显式同意、重启保留队列。
//!
//! 语义对照 `dao-memory/src/forgetting-proposals.ts` 与 `admin.ts` 的遗忘方法。

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use dao_core::cold::{sha256_hex, utf16_len, utf16_prefix};
use dao_core::ledger::{
    EvidenceSnapshot, FacetValue, RecordKind, RelationType, RevisionRecord, RootRecord, Scope,
};
use dao_substrate::{
    ForgettingAction, ForgettingInput, MemoryKind, plan_forgetting,
};
use serde_json::{Value, json};

use crate::error::{MemoryError, MemoryResult};
use crate::idgen::random_uuid;
use crate::p2_runtime::P2ActiveMemory;

const MAX_FORGETTING_PROPOSALS: usize = 200;
const FORGETTING_SCAN_LIMIT: i64 = 200;

/// 管理面所需账本表面。
pub trait ForgettingLedger {
    fn list_active(&self, scope: &Scope, limit: usize) -> MemoryResult<Vec<P2ActiveMemory>>;

    fn read(&self, scope: &Scope, memory_id: &str) -> MemoryResult<(RootRecord, RevisionRecord)>;

    fn commit_revision(
        &mut self,
        scope: &Scope,
        revision: &RevisionRecord,
        expected_generation: i64,
    ) -> MemoryResult<i64>;

    fn erase(&mut self, scope: &Scope, memory_id: &str, reason: &str) -> MemoryResult<usize>;
}

/// 管理面的写入动作（永不 keep）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForgettingProposalAction {
    Compress,
    AskConsent,
}

impl ForgettingProposalAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Compress => "compress",
            Self::AskConsent => "ask-consent",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "compress" => Some(Self::Compress),
            "ask-consent" => Some(Self::AskConsent),
            _ => None,
        }
    }
}

/// 一条待宿主确认的遗忘提议（无正文元数据）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgettingProposal {
    pub proposal_id: String,
    pub memory_id: String,
    pub revision_id: String,
    pub subject_id: String,
    pub facet_id: String,
    pub kind: MemoryKind,
    pub action: ForgettingProposalAction,
    pub reason: dao_substrate::ForgettingReason,
    pub requires_consent: bool,
    pub created_at: i64,
}

impl ForgettingProposal {
    pub fn to_json(&self) -> Value {
        json!({
            "proposalId": self.proposal_id,
            "memoryId": self.memory_id,
            "revisionId": self.revision_id,
            "subjectId": self.subject_id,
            "facetId": self.facet_id,
            "kind": self.kind.as_str(),
            "action": self.action.as_str(),
            "reason": self.reason.as_str(),
            "requiresConsent": self.requires_consent,
            "createdAt": self.created_at,
        })
    }
}

/// 带 scope 键的持久提议条目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistedForgettingProposal {
    pub proposal: ForgettingProposal,
    pub scope_key: String,
}

impl PersistedForgettingProposal {
    pub fn to_json(&self) -> Value {
        json!({
            "proposal": self.proposal.to_json(),
            "scopeKey": self.scope_key,
        })
    }
}

/// 持久提议存储面。
pub trait ForgettingProposalStore {
    /// 读取原始 proposals 数组；损坏显式报错。
    fn load(&self) -> Result<Vec<Value>, String>;
    /// 原子替换持久队列。
    fn save(&self, entries: &[PersistedForgettingProposal]) -> Result<(), String>;
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// JSON 文件提议存储。
#[derive(Debug, Clone)]
pub struct FileForgettingProposalStore {
    path: PathBuf,
}

impl FileForgettingProposalStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl ForgettingProposalStore for FileForgettingProposalStore {
    fn load(&self) -> Result<Vec<Value>, String> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => {
                return Err(format!(
                    "dao-memory: failed to read forgetting proposal file {}: {error}",
                    self.path.display()
                ));
            }
        };
        let parsed: Value = serde_json::from_str(&text).map_err(|error| {
            format!(
                "dao-memory: forgetting proposal file {} is not valid JSON: {error}",
                self.path.display()
            )
        })?;
        let Some(object) = parsed.as_object() else {
            return Err(format!(
                "dao-memory: forgetting proposal file {} is not a JSON object",
                self.path.display()
            ));
        };
        let Some(entries) = object.get("proposals").and_then(Value::as_array) else {
            return Err(format!(
                "dao-memory: forgetting proposal file {} has no proposals array",
                self.path.display()
            ));
        };
        Ok(entries.clone())
    }

    fn save(&self, entries: &[PersistedForgettingProposal]) -> Result<(), String> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|error| {
                format!(
                    "dao-memory: failed to save forgetting proposal file {}: {error}",
                    self.path.display()
                )
            })?;
        }
        let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temporary = format!(
            "{}.tmp-{}-{sequence}",
            self.path.display(),
            std::process::id()
        );
        let payload = json!({
            "version": 1,
            "proposals": entries.iter().map(PersistedForgettingProposal::to_json).collect::<Vec<_>>(),
        });
        let text = format!(
            "{}\n",
            serde_json::to_string_pretty(&payload)
                .map_err(|error| format!("dao-memory: failed to serialize forgetting proposals: {error}"))?
        );
        fs::write(&temporary, text).map_err(|error| {
            format!(
                "dao-memory: failed to save forgetting proposal file {}: {error}",
                self.path.display()
            )
        })?;
        if let Err(error) = fs::rename(&temporary, &self.path) {
            let _ = fs::remove_file(&temporary);
            return Err(format!(
                "dao-memory: failed to save forgetting proposal file {}: {error}",
                self.path.display()
            ));
        }
        Ok(())
    }
}

/// 创建 JSON 文件提议存储。
pub fn create_file_forgetting_proposal_store(
    path: impl Into<PathBuf>,
) -> FileForgettingProposalStore {
    FileForgettingProposalStore::new(path)
}

/// 收集提议的请求。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgettingProposalRequest {
    pub compress_after_ms: i64,
    pub limit: Option<i64>,
    pub now: Option<i64>,
}

/// 确认结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgettingConfirmationOutcome {
    pub proposal_id: String,
    pub action: ForgettingProposalAction,
    pub memory_id: String,
    pub revision_id: Option<String>,
    pub purged: Option<usize>,
}

fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn scope_key_of(scope: &Scope) -> String {
    serde_json::to_string(&[
        scope.tenant_id.as_str(),
        scope.workspace_id.as_str(),
        scope.owner_id.as_str(),
    ])
    .unwrap_or_else(|_| "[]".to_owned())
}

fn revision_key(scope_key: &str, memory_id: &str, revision_id: &str) -> String {
    format!("{scope_key}\u{0000}{memory_id}@{revision_id}")
}

fn parse_proposal(value: &Value) -> Option<ForgettingProposal> {
    let object = value.as_object()?;
    let proposal_id = object.get("proposalId")?.as_str()?;
    if proposal_id.is_empty() {
        return None;
    }
    let memory_id = object.get("memoryId")?.as_str()?;
    if memory_id.is_empty() {
        return None;
    }
    let revision_id = object.get("revisionId")?.as_str()?;
    if revision_id.is_empty() {
        return None;
    }
    let subject_id = object.get("subjectId")?.as_str()?.to_owned();
    let facet_id = object.get("facetId")?.as_str()?.to_owned();
    let kind = MemoryKind::parse(object.get("kind")?.as_str()?)?;
    let action = ForgettingProposalAction::parse(object.get("action")?.as_str()?)?;
    let reason_text = object.get("reason")?.as_str()?;
    let reason = match reason_text {
        "active-use" => dao_substrate::ForgettingReason::ActiveUse,
        "sourced" => dao_substrate::ForgettingReason::Sourced,
        "low-access" => dao_substrate::ForgettingReason::LowAccess,
        "identity-needs-consent" => dao_substrate::ForgettingReason::IdentityNeedsConsent,
        _ => return None,
    };
    let requires_consent = object.get("requiresConsent")?.as_bool()?;
    let created_at_value = object.get("createdAt")?;
    let created_at = created_at_value
        .as_i64()
        .or_else(|| {
            created_at_value
                .as_f64()
                .filter(|number| number.is_finite())
                .map(|number| number as i64)
        })?;
    Some(ForgettingProposal {
        proposal_id: proposal_id.to_owned(),
        memory_id: memory_id.to_owned(),
        revision_id: revision_id.to_owned(),
        subject_id,
        facet_id,
        kind,
        action,
        reason,
        requires_consent,
        created_at,
    })
}

fn parse_persisted(value: &Value) -> Option<PersistedForgettingProposal> {
    let object = value.as_object()?;
    let scope_key = object.get("scopeKey")?.as_str()?.to_owned();
    let proposal = parse_proposal(object.get("proposal")?)?;
    Some(PersistedForgettingProposal {
        proposal,
        scope_key,
    })
}

fn forgetting_kind_of(revision: &RevisionRecord) -> MemoryKind {
    let mut candidates: Vec<&str> = Vec::new();
    if let Some(object_type) = revision.object_type.as_deref() {
        candidates.push(object_type);
    }
    if let Some(tags) = &revision.tags {
        for tag in tags {
            candidates.push(tag.as_str());
        }
    }
    for value in candidates {
        if let Some(kind) = MemoryKind::parse(value) {
            return kind;
        }
    }
    let prefix = revision.facet_id.split('.').next().unwrap_or("");
    match prefix {
        "identity" => MemoryKind::Identity,
        "relationship" => MemoryKind::Relationship,
        "preference" => MemoryKind::Preference,
        _ => MemoryKind::Observation,
    }
}

/// 遗忘提议管理面（无 cordis 依赖，同步）。
pub struct ForgettingProposalAdmin {
    ledger: Box<dyn ForgettingLedger>,
    store: Option<Box<dyn ForgettingProposalStore>>,
    enabled: bool,
    usage_count: Option<Box<dyn Fn(&Scope, &str, &str) -> i64>>,
    proposals: Vec<PersistedForgettingProposal>,
    proposal_by_revision: HashMap<String, String>,
}

impl ForgettingProposalAdmin {
    /// 创建管理面并加载持久队列；损坏文件在创建时显式失败。
    pub fn new(
        ledger: Box<dyn ForgettingLedger>,
        store: Option<Box<dyn ForgettingProposalStore>>,
    ) -> MemoryResult<Self> {
        Self::new_with_enabled(ledger, store, true)
    }

    pub fn new_with_enabled(
        ledger: Box<dyn ForgettingLedger>,
        store: Option<Box<dyn ForgettingProposalStore>>,
        enabled: bool,
    ) -> MemoryResult<Self> {
        let raw = match &store {
            Some(store) => store.load().map_err(MemoryError::store_quarantined)?,
            None => Vec::new(),
        };
        let mut admin = Self {
            ledger,
            store,
            enabled,
            usage_count: None,
            proposals: Vec::new(),
            proposal_by_revision: HashMap::new(),
        };
        for value in raw {
            let Some(parsed) = parse_persisted(&value) else {
                continue;
            };
            let key = revision_key(
                &parsed.scope_key,
                &parsed.proposal.memory_id,
                &parsed.proposal.revision_id,
            );
            if admin.proposal_by_revision.contains_key(&key)
                || admin
                    .proposals
                    .iter()
                    .any(|entry| entry.proposal.proposal_id == parsed.proposal.proposal_id)
            {
                continue;
            }
            admin.remember_proposal(parsed);
        }
        Ok(admin)
    }

    /// 安装 facet 使用计数读取面（缺省视为 0）。
    pub fn with_usage_count(
        mut self,
        counter: impl Fn(&Scope, &str, &str) -> i64 + 'static,
    ) -> Self {
        self.usage_count = Some(Box::new(counter));
        self
    }

    fn drop_proposal(&mut self, proposal_id: &str) {
        let Some(position) = self
            .proposals
            .iter()
            .position(|entry| entry.proposal.proposal_id == proposal_id)
        else {
            return;
        };
        let entry = self.proposals.remove(position);
        self.proposal_by_revision.remove(&revision_key(
            &entry.scope_key,
            &entry.proposal.memory_id,
            &entry.proposal.revision_id,
        ));
    }

    fn remember_proposal(&mut self, entry: PersistedForgettingProposal) {
        while self.proposals.len() >= MAX_FORGETTING_PROPOSALS {
            let oldest = self.proposals[0].proposal.proposal_id.clone();
            self.drop_proposal(&oldest);
        }
        let key = revision_key(
            &entry.scope_key,
            &entry.proposal.memory_id,
            &entry.proposal.revision_id,
        );
        self.proposal_by_revision
            .insert(key, entry.proposal.proposal_id.clone());
        self.proposals.push(entry);
    }

    fn persist(&self) -> MemoryResult<()> {
        if let Some(store) = &self.store {
            store
                .save(&self.proposals)
                .map_err(MemoryError::store_quarantined)?;
        }
        Ok(())
    }

    /// 扫描活跃记忆并记录遗忘提议，不修改记忆。
    pub fn collect_forgetting_proposals(
        &mut self,
        scope: &Scope,
        request: &ForgettingProposalRequest,
    ) -> MemoryResult<Vec<ForgettingProposal>> {
        if !self.enabled {
            return Err(MemoryError::disabled("dao-memory is disabled"));
        }
        let limit = request.limit.unwrap_or(FORGETTING_SCAN_LIMIT);
        if request.compress_after_ms < 0 || !(1..=FORGETTING_SCAN_LIMIT).contains(&limit) {
            return Err(MemoryError::input_invalid(
                "forgetting proposal request is invalid",
            ));
        }
        let listed = self.ledger.list_active(scope, limit as usize)?;
        let now = request.now.unwrap_or_else(system_now_ms);
        let scope_key = scope_key_of(scope);
        let mut changed = false;
        for item in listed {
            let revision = item.revision;
            let kind = forgetting_kind_of(&revision);
            let access_count = self
                .usage_count
                .as_ref()
                .map(|counter| counter(scope, &revision.subject_id, &revision.facet_id))
                .unwrap_or(0);
            let has_sources = revision.sources.is_some() || revision.kind == RecordKind::EpisodeRef;
            let decision = plan_forgetting(ForgettingInput {
                kind,
                age_ms: (now - revision.observed_at).max(0),
                compress_after_ms: request.compress_after_ms,
                access_count,
                has_sources,
                consent: false,
            });
            if matches!(
                decision.action,
                ForgettingAction::Keep | ForgettingAction::Retire
            ) {
                continue;
            }
            if decision.action == ForgettingAction::Compress {
                let compressible = matches!(
                    &revision.value,
                    FacetValue::Text { text } if utf16_len(text) > 160
                );
                if !compressible {
                    continue;
                }
            }
            let key = revision_key(&scope_key, &item.root_memory_id, &revision.revision_id);
            if self.proposal_by_revision.contains_key(&key) {
                continue;
            }
            let action = match decision.action {
                ForgettingAction::Compress => ForgettingProposalAction::Compress,
                _ => ForgettingProposalAction::AskConsent,
            };
            let proposal = ForgettingProposal {
                proposal_id: random_uuid(),
                memory_id: item.root_memory_id,
                revision_id: revision.revision_id,
                subject_id: revision.subject_id,
                facet_id: revision.facet_id,
                kind,
                action,
                reason: decision.reason,
                requires_consent: action == ForgettingProposalAction::AskConsent,
                created_at: now,
            };
            self.remember_proposal(PersistedForgettingProposal {
                proposal,
                scope_key: scope_key.clone(),
            });
            changed = true;
        }
        if changed {
            self.persist()?;
        }
        Ok(self
            .proposals
            .iter()
            .filter(|entry| entry.scope_key == scope_key)
            .map(|entry| entry.proposal.clone())
            .collect())
    }

    /// 按创建顺序列出待处理提议（可按 scope 过滤）。
    pub fn list_forgetting_proposals(
        &self,
        scope: Option<&Scope>,
    ) -> Vec<ForgettingProposal> {
        let scope_key = scope.map(scope_key_of);
        self.proposals
            .iter()
            .filter(|entry| scope_key.as_deref().is_none_or(|key| entry.scope_key == key))
            .map(|entry| entry.proposal.clone())
            .collect()
    }

    /// 执行一条宿主确认的提议：压缩写新 revision；身份/关系需显式 consent 后擦除。
    pub fn confirm_forgetting_proposal(
        &mut self,
        scope: &Scope,
        proposal_id: &str,
        consent: bool,
    ) -> MemoryResult<ForgettingConfirmationOutcome> {
        let Some(entry) = self
            .proposals
            .iter()
            .find(|entry| entry.proposal.proposal_id == proposal_id)
            .cloned()
        else {
            return Err(MemoryError::not_found("forgetting proposal not found"));
        };
        if entry.scope_key != scope_key_of(scope) {
            return Err(MemoryError::new(
                crate::error::MemoryErrorCode::ScopeDenied,
                "forgetting proposal belongs to another scope",
            ));
        }
        let proposal = entry.proposal;
        if proposal.action == ForgettingProposalAction::AskConsent && !consent {
            return Err(MemoryError::consent_required(
                "explicit consent is required before forgetting identity or relationship memory",
            ));
        }
        let (root, current) = self.ledger.read(scope, &proposal.memory_id)?;
        if current.revision_id != proposal.revision_id {
            return Err(MemoryError::conflict(
                "proposal targets a revision that is no longer the head",
            ));
        }
        if proposal.action == ForgettingProposalAction::Compress {
            let FacetValue::Text { text } = &current.value else {
                return Err(MemoryError::input_invalid(
                    "only long text bodies can be compressed",
                ));
            };
            if utf16_len(text) <= 160 {
                return Err(MemoryError::input_invalid(
                    "text body is too short to compress",
                ));
            }
            let compressed = format!("{}…", utf16_prefix(text, 159));
            let new_revision_id = random_uuid();
            let generation = root.generation + 1;
            let mut revision = current.clone();
            revision.revision_id = new_revision_id.clone();
            revision.memory_id = proposal.memory_id.clone();
            revision.generation = generation;
            revision.schema_version = 1;
            revision.supersedes_revision_id = Some(root.head_revision_id.clone());
            revision.relation_type = Some(RelationType::Supersede);
            revision.relation_refs = Some(vec![root.head_revision_id.clone()]);
            revision.recorded_at = system_now_ms();
            revision.value = FacetValue::Text {
                text: compressed.clone(),
            };
            revision.change_reason = "forgetting compression confirmed".to_owned();
            revision.content_hash = sha256_hex(compressed.as_bytes());
            if revision.evidence_snapshot.is_some() {
                revision.evidence_snapshot = Some(EvidenceSnapshot {
                    text: compressed,
                    captured_at: system_now_ms(),
                });
            }
            self.ledger
                .commit_revision(scope, &revision, generation)?;
            self.drop_proposal(&proposal.proposal_id);
            self.persist()?;
            return Ok(ForgettingConfirmationOutcome {
                proposal_id: proposal.proposal_id,
                action: proposal.action,
                memory_id: proposal.memory_id,
                revision_id: Some(new_revision_id),
                purged: None,
            });
        }
        let reason = format!(
            "forgetting consent confirmed for {}",
            proposal.kind.as_str()
        );
        let purged = self
            .ledger
            .erase(scope, &proposal.memory_id, &reason)?;
        self.drop_proposal(&proposal.proposal_id);
        self.persist()?;
        Ok(ForgettingConfirmationOutcome {
            proposal_id: proposal.proposal_id,
            action: proposal.action,
            memory_id: proposal.memory_id,
            revision_id: None,
            purged: Some(purged),
        })
    }

    /// 丢弃一条待处理提议而不触碰记忆。
    pub fn dismiss_forgetting_proposal(
        &mut self,
        proposal_id: &str,
        scope: Option<&Scope>,
    ) -> bool {
        let Some(entry) = self
            .proposals
            .iter()
            .find(|entry| entry.proposal.proposal_id == proposal_id)
            .cloned()
        else {
            return false;
        };
        if let Some(scope) = scope
            && entry.scope_key != scope_key_of(scope)
        {
            return false;
        }
        let next: Vec<PersistedForgettingProposal> = self
            .proposals
            .iter()
            .filter(|item| item.proposal.proposal_id != proposal_id)
            .cloned()
            .collect();
        if let Some(store) = &self.store
            && store.save(&next).is_err()
        {
            return false;
        }
        self.proposals = next;
        self.proposal_by_revision.remove(&revision_key(
            &entry.scope_key,
            &entry.proposal.memory_id,
            &entry.proposal.revision_id,
        ));
        true
    }

    /// 当前队列中的 scope 键集合（诊断/测试用）。
    pub fn scope_keys(&self) -> HashSet<String> {
        self.proposals
            .iter()
            .map(|entry| entry.scope_key.clone())
            .collect()
    }
}

/// 把提议输出为管理面 JSON（诊断辅助）。
pub fn proposal_to_json(proposal: &ForgettingProposal) -> Value {
    proposal.to_json()
}
