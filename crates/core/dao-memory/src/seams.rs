// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 与既有模块的接缝：
//! - 账本读写走 `dao_core::ledger`（T-I11/T-I22），不绕过治理守卫直接写库；
//! - 冷检索走 `dao_core::cold`（T-I12），只把命中映射为有界渲染输入；
//! - 别名写入/回填/巩固全部通过账本的公开 API 与治理检查。

use dao_core::cold::{
    ColdDocType, ColdHit, ColdRootStatus, ColdScope, ColdSearchRequest, ColdSearchResult,
    ColdService,
};
use dao_core::ledger::{
    AliasRecord, Ledger, MemoryStatus, RevisionRecord, RootRecord, Scope,
};

use crate::alias::{AliasBackfillStore, AliasWriteStore};
use crate::cold_block::{ColdBlockHit, ColdMemoryHit, ColdSessionHit};
use crate::error::{MemoryError, MemoryResult};
use crate::source::{
    SourceAlias, SourceEntry, SourceRevision, SourceStore,
};
use crate::visibility::VisibilityFacetSchema;
use crate::working_memory_consolidation::{
    EnqueueCommand, ObjectRevisionEntry, WorkingMemoryCandidateStore,
    WorkingMemoryConsolidationStore,
};

fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn is_live_record(record: &RevisionRecord, at: i64) -> bool {
    let start = record.valid_from.unwrap_or(record.observed_at);
    if start > at {
        return false;
    }
    if record.valid_to.is_some_and(|valid_to| valid_to <= at) {
        return false;
    }
    if record.expires_at.is_some_and(|expires_at| expires_at <= at) {
        return false;
    }
    true
}

/// 只读账本包装：按给定时刻投影活跃 facet 与 facet-schema 可见性。
pub struct LedgerSource<'a> {
    ledger: &'a Ledger,
    now: i64,
}

impl<'a> LedgerSource<'a> {
    pub fn new(ledger: &'a Ledger, now: i64) -> Self {
        Self { ledger, now }
    }

    pub fn with_system_clock(ledger: &'a Ledger) -> Self {
        Self {
            ledger,
            now: system_now_ms(),
        }
    }

    pub fn ledger(&self) -> &'a Ledger {
        self.ledger
    }

    fn active_aliases(
        &self,
        scope: &Scope,
        subject_id: &str,
        facet_id: &str,
    ) -> MemoryResult<Option<Vec<SourceAlias>>> {
        let rows = self
            .ledger
            .list_aliases(scope, subject_id, None)
            .map_err(MemoryError::from)?;
        let mut facet_names = Vec::new();
        let mut subject_names = Vec::new();
        for row in rows {
            if row.status != dao_core::ledger::AliasStatus::Active {
                continue;
            }
            let alias = SourceAlias {
                text: row.text,
                lang: row.lang,
                kind: row.kind,
                facet_key: row.facet_key.clone(),
            };
            if row.facet_key == facet_id {
                facet_names.push(alias);
            } else if row.facet_key.is_empty() {
                subject_names.push(alias);
            }
        }
        if facet_names.is_empty() && subject_names.is_empty() {
            return Ok(None);
        }
        facet_names.extend(subject_names);
        Ok(Some(facet_names))
    }
}

impl SourceStore for LedgerSource<'_> {
    fn list_active(&self, scope: &Scope, limit: usize) -> MemoryResult<Vec<SourceEntry>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let roots = self
            .ledger
            .list_roots_in_scope(scope)
            .map_err(MemoryError::from)?;
        let mut out = Vec::new();
        for root in roots {
            if root.status != MemoryStatus::Active {
                continue;
            }
            if self
                .ledger
                .check_erasure(scope, &root.memory_id)
                .map_err(MemoryError::from)?
                .is_some()
            {
                continue;
            }
            let Ok((_root, revision)) = self.ledger.read_memory(scope, &root.memory_id) else {
                continue;
            };
            if !is_live_record(&revision, self.now) {
                continue;
            }
            let aliases = self.active_aliases(scope, &revision.subject_id, &revision.facet_id)?;
            out.push(SourceEntry {
                revision: SourceRevision::from_record(&revision, revision.authority.as_str()),
                aliases,
            });
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }

    fn list_facet_schemas(
        &self,
        scope: &Scope,
        object_type: &str,
    ) -> Option<MemoryResult<Vec<VisibilityFacetSchema>>> {
        Some((|| {
            let roots = self
                .ledger
                .list_roots_in_scope(scope)
                .map_err(MemoryError::from)?;
            let mut facet_ids: Vec<String> = Vec::new();
            for root in roots {
                if root.status != MemoryStatus::Active {
                    continue;
                }
                let Ok((_root, revision)) = self.ledger.read_memory(scope, &root.memory_id)
                else {
                    continue;
                };
                if revision.object_type.as_deref() == Some(object_type)
                    && !facet_ids.contains(&revision.facet_id)
                {
                    facet_ids.push(revision.facet_id.clone());
                }
            }
            let mut schemas = Vec::new();
            for facet_id in facet_ids {
                let records = self
                    .ledger
                    .list_facet_schemas(object_type, &facet_id)
                    .map_err(MemoryError::from)?;
                for record in records {
                    schemas.push(VisibilityFacetSchema {
                        facet_id: record.facet_id,
                        visibility_layer: record.visibility_layer.as_str().to_owned(),
                        default_visible: record.default_visible,
                        sensitivity: Some(record.sensitivity.as_str().to_owned()),
                        version: Some(record.version),
                    });
                }
            }
            Ok(schemas)
        })())
    }

    fn has_facet_schemas(&self) -> bool {
        true
    }
}

/// 账本作为候选别名写入面：治理/容量/擦除拒绝按“未接受”返回，不致命。
impl AliasWriteStore for Ledger {
    fn put_alias(&mut self, alias: &AliasRecord) -> MemoryResult<bool> {
        match Ledger::put_alias(self, alias) {
            Ok(()) => Ok(true),
            Err(error)
                if matches!(
                    error.code(),
                    dao_core::ledger::LedgerErrorCode::MemoryInputInvalid
                        | dao_core::ledger::LedgerErrorCode::MemoryNotFound
                        | dao_core::ledger::LedgerErrorCode::MemoryCapacityExceeded
                        | dao_core::ledger::LedgerErrorCode::MemoryConflict
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(error.into()),
        }
    }
}

/// 账本作为别名回填面。
impl AliasBackfillStore for Ledger {
    fn list_active(&self, scope: &Scope, limit: usize) -> MemoryResult<Vec<SourceEntry>> {
        LedgerSource::with_system_clock(self).list_active(scope, limit)
    }

    fn list_aliases(
        &self,
        scope: &Scope,
        subject_key: &str,
        facet_key: &str,
    ) -> MemoryResult<Vec<AliasRecord>> {
        self.list_aliases(scope, subject_key, Some(facet_key))
            .map_err(MemoryError::from)
    }

    fn put_alias(&mut self, alias: &AliasRecord) -> MemoryResult<bool> {
        <Self as AliasWriteStore>::put_alias(self, alias)
    }
}

/// 账本作为巩固候选入队面（enqueue 走 T-I22 outbox 状态机与写治理）。
impl WorkingMemoryCandidateStore for Ledger {
    fn enqueue(&mut self, command: EnqueueCommand) -> MemoryResult<String> {
        self.enqueue(
            &command.scope,
            &command.source_ref,
            &command.extractor_version,
            &command.change_reason,
            Some(&command.candidate),
        )
        .map_err(MemoryError::from)
    }
}

impl WorkingMemoryConsolidationStore for Ledger {
    fn read(
        &self,
        scope: &Scope,
        memory_id: &str,
    ) -> MemoryResult<(RootRecord, RevisionRecord)> {
        self.read_memory(scope, memory_id).map_err(MemoryError::from)
    }

    fn read_object(
        &self,
        scope: &Scope,
        subject_id: &str,
        as_of: Option<i64>,
    ) -> MemoryResult<Vec<ObjectRevisionEntry>> {
        let at = as_of.unwrap_or_else(system_now_ms);
        let roots = self
            .list_roots_in_scope(scope)
            .map_err(MemoryError::from)?;
        let mut out = Vec::new();
        for root in roots {
            if root.status != MemoryStatus::Active {
                continue;
            }
            let Ok((_root, revision)) = self.read_memory(scope, &root.memory_id) else {
                continue;
            };
            if revision.subject_id != subject_id {
                continue;
            }
            if !is_live_record(&revision, at) {
                continue;
            }
            out.push(ObjectRevisionEntry {
                memory_id: root.memory_id,
                revision,
            });
        }
        Ok(out)
    }

    fn commit_candidate_revision(
        &mut self,
        scope: &Scope,
        revision: &RevisionRecord,
        expected_generation: i64,
    ) -> MemoryResult<i64> {
        self.commit_revision(scope, revision, expected_generation, Some(MemoryStatus::Candidate))
            .map_err(MemoryError::from)
    }
}

/// 冷搜索接缝：把账本 Scope 转成冷 Scope 并调用 T-I12 服务。
pub fn search_cold(
    service: &mut ColdService,
    scope: &Scope,
    query: &str,
    limit: i64,
    statuses: Vec<ColdRootStatus>,
) -> MemoryResult<ColdSearchResult> {
    let cold_scope = ColdScope::new(
        scope.tenant_id.clone(),
        scope.workspace_id.clone(),
        scope.owner_id.clone(),
    );
    let mut request = ColdSearchRequest::new(cold_scope, query);
    request.limit = Some(limit);
    request.statuses = Some(statuses);
    service.search(&request).map_err(MemoryError::from)
}

/// 把冷检索命中映射为冷块渲染输入（缺失字段用空/0 占位；常规文档字段齐全）。
pub fn cold_hits_to_block_hits(hits: &[ColdHit]) -> Vec<ColdBlockHit> {
    hits.iter()
        .map(|hit| match hit.doc_type {
            ColdDocType::Session => ColdBlockHit::Session(ColdSessionHit {
                doc_key: Some(hit.doc_key.clone()),
                score: hit.score,
                session_id: hit.session_id.clone().unwrap_or_default(),
                seq: hit.seq.unwrap_or(0),
                event_type: hit.event_type.clone().unwrap_or_default(),
            }),
            ColdDocType::Memory => ColdBlockHit::Memory(ColdMemoryHit {
                doc_key: Some(hit.doc_key.clone()),
                score: hit.score,
                memory_id: hit.memory_id.clone().unwrap_or_default(),
                revision_id: hit.revision_id.clone().unwrap_or_default(),
                kind: hit.kind.clone().unwrap_or_default(),
                authority: hit.authority.clone().unwrap_or_default(),
                subject_id: hit.subject_id.clone().unwrap_or_default(),
                facet_id: hit.facet_id.clone().unwrap_or_default(),
                root_status: hit.root_status.map(|status| status.as_str().to_owned()),
            }),
        })
        .collect()
}

/// 调用冷搜索并把命中转换为冷块输入。
pub fn search_cold_block(
    service: &mut ColdService,
    scope: &Scope,
    query: &str,
    limit: i64,
    statuses: Vec<ColdRootStatus>,
) -> MemoryResult<Vec<ColdBlockHit>> {
    let result = search_cold(service, scope, query, limit, statuses)?;
    Ok(cold_hits_to_block_hits(&result.hits))
}
