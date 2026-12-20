// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! UI 宿主状态与管理面装配：账本、遗忘管理面、P2 门控、遥测、向量索引与
//! embedding 探针接缝。不修改既有 sidecar/standalone/MCP 行为。

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use dao_config::embedding::EmbeddingEnv;
use dao_core::cold::utf16_len;
use dao_core::ledger::{
    Ledger, MemoryStatus, RevisionRecord, RootRecord, Scope,
};
use dao_memory::alias::AliasBackfillStore;
use dao_memory::alias_vector_index::AliasVectorIndex;
use dao_memory::config::MemoryCoreConfig;
use dao_memory::embedding::{
    EmbeddingTransport, ResolvedEmbeddingConfig,
};
use dao_memory::error::{MemoryError, MemoryResult};
use dao_memory::forgetting_proposals::{
    ForgettingLedger, ForgettingProposalAdmin, ForgettingProposalRequest,
};
use dao_memory::object_vector::{ObjectMemoryView, ObjectVectorStore};
use dao_memory::p2_runtime::{P2ActiveMemory, P2MemoryStore};
use dao_memory::p2_surface::P2Gate;
use dao_memory::source::{SourceEntry, SourceRevision};
use dao_memory::telemetry::WakeTelemetry;
use dao_memory::vector_index::VectorIndex;
use serde_json::Value;

use crate::config::UiPanelConfig;
use crate::error::{UiError, UiResult};

/// 共享账本包装：供 `ForgettingProposalAdmin` 与宿主其他方法共享同一账本。
#[derive(Clone)]
pub(crate) struct SharedLedger(pub Rc<RefCell<Ledger>>);

impl ForgettingLedger for SharedLedger {
    fn list_active(&self, scope: &Scope, limit: usize) -> MemoryResult<Vec<P2ActiveMemory>> {
        let borrow = self.0.borrow();
        <Ledger as ForgettingLedger>::list_active(&borrow, scope, limit)
    }

    fn read(&self, scope: &Scope, memory_id: &str) -> MemoryResult<(RootRecord, RevisionRecord)> {
        let borrow = self.0.borrow();
        <Ledger as ForgettingLedger>::read(&borrow, scope, memory_id)
    }

    fn commit_revision(
        &mut self,
        scope: &Scope,
        revision: &RevisionRecord,
        expected_generation: i64,
    ) -> MemoryResult<i64> {
        let mut borrow = self.0.borrow_mut();
        <Ledger as ForgettingLedger>::commit_revision(
            &mut borrow,
            scope,
            revision,
            expected_generation,
        )
    }

    fn erase(&mut self, scope: &Scope, memory_id: &str, reason: &str) -> MemoryResult<usize> {
        let mut borrow = self.0.borrow_mut();
        <Ledger as ForgettingLedger>::erase(&mut borrow, scope, memory_id, reason)
    }
}

/// 别名补齐账本适配。
pub(crate) struct BackfillLedger(pub Rc<RefCell<Ledger>>);

impl AliasBackfillStore for BackfillLedger {
    fn list_active(&self, scope: &Scope, limit: usize) -> MemoryResult<Vec<SourceEntry>> {
        let borrow = self.0.borrow();
        let entries = <Ledger as ForgettingLedger>::list_active(&borrow, scope, limit)?;
        Ok(entries
            .into_iter()
            .map(|item| {
                let revision = SourceRevision::from_record(
                    &item.revision,
                    item.revision.authority.as_str(),
                );
                SourceEntry {
                    revision,
                    aliases: None,
                }
            })
            .collect())
    }

    fn list_aliases(
        &self,
        scope: &Scope,
        subject_key: &str,
        facet_key: &str,
    ) -> MemoryResult<Vec<dao_core::ledger::AliasRecord>> {
        let borrow = self.0.borrow();
        borrow
            .list_aliases(scope, subject_key, Some(facet_key))
            .map_err(MemoryError::from)
    }

    fn put_alias(&mut self, alias: &dao_core::ledger::AliasRecord) -> MemoryResult<bool> {
        let mut borrow = self.0.borrow_mut();
        borrow.put_alias(alias).map_err(MemoryError::from)?;
        Ok(true)
    }
}


/// P2 运行时存储适配：把共享账本投影为 P2 热记忆与对象向量读源。
pub(crate) struct SharedP2Store(pub Rc<RefCell<Ledger>>);

impl P2MemoryStore for SharedP2Store {
    fn query_hot(
        &self,
        scope: &Scope,
        subject_id: Option<&str>,
        limit: usize,
    ) -> MemoryResult<Vec<P2ActiveMemory>> {
        let borrow = self.0.borrow();
        <Ledger as P2MemoryStore>::query_hot(&borrow, scope, subject_id, limit)
    }

    fn read_history(
        &self,
        scope: &Scope,
        memory_id: &str,
    ) -> MemoryResult<Vec<RevisionRecord>> {
        let borrow = self.0.borrow();
        <Ledger as P2MemoryStore>::read_history(&borrow, scope, memory_id)
    }
}

impl ObjectVectorStore for SharedP2Store {
    fn read_object(
        &self,
        scope: &Scope,
        subject_id: &str,
        as_of: Option<i64>,
    ) -> MemoryResult<Vec<ObjectMemoryView>> {
        let borrow = self.0.borrow();
        <Ledger as ObjectVectorStore>::read_object(&borrow, scope, subject_id, as_of)
    }

    fn read_history(
        &self,
        scope: &Scope,
        memory_id: &str,
    ) -> MemoryResult<Vec<RevisionRecord>> {
        let borrow = self.0.borrow();
        <Ledger as ObjectVectorStore>::read_history(&borrow, scope, memory_id)
    }
}

/// `UiHost` 构造输入（测试与 T-I21 可注入句柄、时钟与传输替身）。
pub struct UiHostParts {
    pub ledger: Rc<RefCell<Ledger>>,
    pub scope: Option<Scope>,
    pub panel: UiPanelConfig,
    pub memory_config: MemoryCoreConfig,
    pub started_at: i64,
    pub telemetry: Option<WakeTelemetry>,
    pub vector_index: Option<Rc<RefCell<VectorIndex>>>,
    pub alias_vector_index: Option<Rc<RefCell<AliasVectorIndex>>>,
    pub embedding: Option<ResolvedEmbeddingConfig>,
    pub embedding_transport: Option<Arc<dyn EmbeddingTransport>>,
    pub embedding_env: EmbeddingEnv,
    pub now: Option<Rc<dyn Fn() -> i64>>,
    pub backfill_completion: Option<Rc<dyn Fn(&str) -> Result<String, MemoryError>>>,
}

pub(crate) fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

impl UiHostParts {
    /// 用默认值创建构造输入。
    pub fn new(ledger: Rc<RefCell<Ledger>>, scope: Option<Scope>, panel: UiPanelConfig) -> Self {
        Self {
            ledger,
            scope,
            panel,
            memory_config: MemoryCoreConfig::default(),
            started_at: system_now_ms(),
            telemetry: None,
            vector_index: None,
            alias_vector_index: None,
            embedding: None,
            embedding_transport: None,
            embedding_env: EmbeddingEnv::new(),
            now: None,
            backfill_completion: None,
        }
    }
}

/// Rust 侧 UI 宿主契约与管理面（30 方法）。
pub struct UiHost {
    pub(crate) config: UiPanelConfig,
    pub(crate) scope: Option<Scope>,
    pub(crate) started_at: i64,
    pub(crate) ledger: Rc<RefCell<Ledger>>,
    pub(crate) forgetting: ForgettingProposalAdmin,
    pub(crate) p2: P2Gate,
    pub(crate) telemetry: Option<WakeTelemetry>,
    pub(crate) vector_index: Option<Rc<RefCell<VectorIndex>>>,
    pub(crate) alias_vector_index: Option<Rc<RefCell<AliasVectorIndex>>>,
    pub(crate) embedding: Option<ResolvedEmbeddingConfig>,
    pub(crate) embedding_transport: Option<Arc<dyn EmbeddingTransport>>,
    pub(crate) embedding_env: EmbeddingEnv,
    pub(crate) now: Rc<dyn Fn() -> i64>,
    pub(crate) backfill_completion: Option<Rc<dyn Fn(&str) -> Result<String, MemoryError>>>,
}

impl UiHost {
    /// 便捷构造：默认 `MemoryCoreConfig`、无 embedding/遥测/向量索引。
    pub fn new(
        ledger: Ledger,
        scope: Option<Scope>,
        panel: UiPanelConfig,
    ) -> MemoryResult<Self> {
        let parts = UiHostParts::new(Rc::new(RefCell::new(ledger)), scope, panel);
        Self::from_parts(parts)
    }

    /// 按注入的部件构造宿主。
    pub fn from_parts(parts: UiHostParts) -> MemoryResult<Self> {
        let forgetting = ForgettingProposalAdmin::new(
            Box::new(SharedLedger(parts.ledger.clone())),
            None,
        )?;
        let p2_store = Arc::new(SharedP2Store(parts.ledger.clone()));
        let p2_vector_store = Arc::new(SharedP2Store(parts.ledger.clone()));
        let p2 = P2Gate::from_config(
            &parts.memory_config,
            Some(p2_store),
            Some(p2_vector_store),
            parts.scope.clone(),
            None,
        )?;
        let now = parts
            .now
            .unwrap_or_else(|| Rc::new(system_now_ms));
        Ok(Self {
            config: parts.panel,
            scope: parts.scope,
            started_at: parts.started_at,
            ledger: parts.ledger,
            forgetting,
            p2,
            telemetry: parts.telemetry,
            vector_index: parts.vector_index,
            alias_vector_index: parts.alias_vector_index,
            embedding: parts.embedding,
            embedding_transport: parts.embedding_transport,
            embedding_env: parts.embedding_env,
            now,
            backfill_completion: parts.backfill_completion,
        })
    }

    /// 当前 4 键配置。
    pub fn config(&self) -> &UiPanelConfig {
        &self.config
    }

    /// 当前绑定 scope（`None` 表示未绑定）。
    pub fn scope(&self) -> Option<&Scope> {
        self.scope.as_ref()
    }

    pub(crate) fn now_ms(&self) -> i64 {
        (self.now)()
    }

    pub(crate) fn require_scope(&self) -> UiResult<Scope> {
        self.scope
            .clone()
            .ok_or_else(|| UiError::scope_unbound())
    }

    pub(crate) fn read_memory(
        &self,
        scope: &Scope,
        memory_id: &str,
    ) -> UiResult<(RootRecord, RevisionRecord)> {
        let borrow = self.ledger.borrow();
        borrow
            .read_memory(scope, memory_id)
            .map_err(|error| UiError::from(MemoryError::from(error)))
    }

    fn is_live_at(revision: &RevisionRecord, at: i64) -> bool {
        let start = revision.valid_from.unwrap_or(revision.observed_at);
        if start > at {
            return false;
        }
        if let Some(valid_to) = revision.valid_to
            && valid_to <= at
        {
            return false;
        }
        if let Some(expires_at) = revision.expires_at
            && expires_at <= at
        {
            return false;
        }
        true
    }

    /// 活动记忆（按插入顺序）分页后的原始条目，用于 `memories` / `tags`。
    pub(crate) fn active_entries(
        &self,
        scope: &Scope,
        limit: usize,
        offset: usize,
    ) -> UiResult<Vec<(RootRecord, RevisionRecord)>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let now = self.now_ms();
        let roots = {
            let borrow = self.ledger.borrow();
            borrow
                .list_roots_in_scope(scope)
                .map_err(|error| UiError::from(MemoryError::from(error)))?
        };
        let mut all = Vec::new();
        for root in roots {
            if root.status != MemoryStatus::Active {
                continue;
            }
            match self.read_memory(scope, &root.memory_id) {
                Ok((root, revision)) => {
                    if Self::is_live_at(&revision, now) {
                        all.push((root, revision));
                    }
                }
                Err(error) if error.code_str() == "MEMORY_NOT_FOUND" => continue,
                Err(error) => return Err(error),
            }
        }
        Ok(all.into_iter().skip(offset).take(limit).collect())
    }

    /// 指定状态的候选/评审根（按插入顺序，最多 `limit` 条）。
    pub(crate) fn roots_with_status(
        &self,
        scope: &Scope,
        status: MemoryStatus,
        limit: usize,
    ) -> UiResult<Vec<(RootRecord, RevisionRecord)>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let roots = {
            let borrow = self.ledger.borrow();
            borrow
                .list_roots_in_scope(scope)
                .map_err(|error| UiError::from(MemoryError::from(error)))?
        };
        let mut out = Vec::new();
        for root in roots {
            if root.status != status {
                continue;
            }
            match self.read_memory(scope, &root.memory_id) {
                Ok((root, revision)) => out.push((root, revision)),
                Err(error) if error.code_str() == "MEMORY_NOT_FOUND" => continue,
                Err(error) => return Err(error),
            }
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }

    /// 全部 active 与 candidate 根（标签改写使用）。
    pub(crate) fn active_and_candidate_roots(
        &self,
        scope: &Scope,
    ) -> UiResult<Vec<(RootRecord, RevisionRecord)>> {
        let roots = {
            let borrow = self.ledger.borrow();
            borrow
                .list_roots_in_scope(scope)
                .map_err(|error| UiError::from(MemoryError::from(error)))?
        };
        let mut out = Vec::new();
        for root in roots {
            if !matches!(root.status, MemoryStatus::Active | MemoryStatus::Candidate) {
                continue;
            }
            match self.read_memory(scope, &root.memory_id) {
                Ok((root, revision)) => out.push((root, revision)),
                Err(error) if error.code_str() == "MEMORY_NOT_FOUND" => continue,
                Err(error) => return Err(error),
            }
        }
        Ok(out)
    }

    /// 账本擦除（mark + purge），`reason` 写入 erasure rule。
    pub(crate) fn erase(
        &self,
        scope: &Scope,
        memory_id: &str,
        reason: &str,
    ) -> UiResult<usize> {
        let mut borrow = self.ledger.borrow_mut();
        <Ledger as ForgettingLedger>::erase(&mut borrow, scope, memory_id, reason)
            .map_err(UiError::from)
    }

    /// 校验单个 id：trim 后非空、原始长度 ≤256，保留原始（未 trim）id。
    pub(crate) fn validate_id(raw: &str) -> UiResult<String> {
        if raw.trim().is_empty() || utf16_len(raw) > 256 {
            return Err(UiError::input_invalid(
                "memory id must be non-empty and at most 256 characters",
            ));
        }
        Ok(raw.to_owned())
    }

    /// 解析批量 id 数组（`readIds` 语义：trim 判空、保留原始 id、单 id ≤256）。
    pub(crate) fn read_ids(value: &Value) -> UiResult<Vec<String>> {
        let Some(items) = value.as_array() else {
            return Err(UiError::input_invalid("ids must be an array"));
        };
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let Some(raw) = item.as_str() else {
                return Err(UiError::input_invalid("each id must be a string"));
            };
            out.push(Self::validate_id(raw)?);
        }
        Ok(out)
    }

    /// 采集遗忘提议（T-I19 后台/测试可用；不改变既有记忆）。
    pub fn collect_forgetting_proposals(
        &mut self,
        request: &ForgettingProposalRequest,
    ) -> UiResult<Vec<dao_memory::forgetting_proposals::ForgettingProposal>> {
        let scope = self.require_scope()?;
        self.forgetting
            .collect_forgetting_proposals(&scope, request)
            .map_err(UiError::from)
    }

    /// 记录一次唤醒计数（仅测试/宿主接线使用）。
    pub fn telemetry_mut(&mut self) -> Option<&mut WakeTelemetry> {
        self.telemetry.as_mut()
    }
}
