// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 账本作为 P2 运行时 / 2C 对象向量 / 遗忘提议管理面的适配器。
//!
//! 全部走 `dao_core::ledger` 公开 API，不直接写库、不绕过治理与擦除检查。

use dao_core::ledger::{
    ErasureRule, ErasureTargetType, Ledger, MemoryStatus, RevisionRecord, Scope,
};

use crate::error::{MemoryError, MemoryResult};
use crate::forgetting_proposals::ForgettingLedger;
use crate::idgen::random_uuid;
use crate::object_vector::{ObjectMemoryView, ObjectVectorStore};
use crate::p2_runtime::{P2ActiveMemory, P2MemoryStore};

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

impl P2MemoryStore for Ledger {
    fn query_hot(
        &self,
        scope: &Scope,
        subject_id: Option<&str>,
        limit: usize,
    ) -> MemoryResult<Vec<P2ActiveMemory>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let now = system_now_ms();
        let roots = self.list_roots_in_scope(scope).map_err(MemoryError::from)?;
        let mut out = Vec::new();
        for root in roots {
            if root.status != MemoryStatus::Active {
                continue;
            }
            if self
                .check_erasure(scope, &root.memory_id)
                .map_err(MemoryError::from)?
                .is_some()
            {
                continue;
            }
            let Ok((_root, revision)) = self.read_memory(scope, &root.memory_id) else {
                continue;
            };
            if let Some(subject_id) = subject_id
                && revision.subject_id != subject_id
            {
                continue;
            }
            if !is_live_record(&revision, now) {
                continue;
            }
            out.push(P2ActiveMemory {
                root_memory_id: root.memory_id,
                revision,
            });
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }

    fn read_history(&self, scope: &Scope, memory_id: &str) -> MemoryResult<Vec<RevisionRecord>> {
        self.read_history(scope, memory_id).map_err(MemoryError::from)
    }
}

impl ObjectVectorStore for Ledger {
    fn read_object(
        &self,
        scope: &Scope,
        subject_id: &str,
        as_of: Option<i64>,
    ) -> MemoryResult<Vec<ObjectMemoryView>> {
        let at = as_of.unwrap_or_else(system_now_ms);
        let roots = self.list_roots_in_scope(scope).map_err(MemoryError::from)?;
        let mut selected: Vec<ObjectMemoryView> = Vec::new();
        for root in roots {
            if root.status != MemoryStatus::Active {
                continue;
            }
            if self
                .check_erasure(scope, &root.memory_id)
                .map_err(MemoryError::from)?
                .is_some()
            {
                continue;
            }
            let Ok(history) = self.read_history(scope, &root.memory_id) else {
                continue;
            };
            let mut ordered = history;
            ordered.sort_by(|left, right| right.generation.cmp(&left.generation));
            let found = ordered
                .into_iter()
                .find(|revision| revision.subject_id == subject_id && is_live_record(revision, at));
            if let Some(revision) = found {
                selected.push(ObjectMemoryView {
                    memory_id: root.memory_id,
                    revision,
                    conflict: false,
                });
            }
        }
        let mut facet_counts: std::collections::HashMap<String, usize> =
            std::collections::HashMap::new();
        for item in &selected {
            *facet_counts
                .entry(item.revision.facet_id.clone())
                .or_insert(0) += 1;
        }
        for item in &mut selected {
            item.conflict = facet_counts
                .get(&item.revision.facet_id)
                .copied()
                .unwrap_or(0)
                > 1;
        }
        Ok(selected)
    }

    fn read_history(&self, scope: &Scope, memory_id: &str) -> MemoryResult<Vec<RevisionRecord>> {
        self.read_history(scope, memory_id).map_err(MemoryError::from)
    }
}

impl ForgettingLedger for Ledger {
    fn list_active(&self, scope: &Scope, limit: usize) -> MemoryResult<Vec<P2ActiveMemory>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let now = system_now_ms();
        let roots = self.list_roots_in_scope(scope).map_err(MemoryError::from)?;
        let mut out = Vec::new();
        for root in roots {
            if root.status != MemoryStatus::Active {
                continue;
            }
            if self
                .check_erasure(scope, &root.memory_id)
                .map_err(MemoryError::from)?
                .is_some()
            {
                continue;
            }
            let Ok((_root, revision)) = self.read_memory(scope, &root.memory_id) else {
                continue;
            };
            if !is_live_record(&revision, now) {
                continue;
            }
            out.push(P2ActiveMemory {
                root_memory_id: root.memory_id,
                revision,
            });
            if out.len() >= limit {
                break;
            }
        }
        Ok(out)
    }

    fn read(&self, scope: &Scope, memory_id: &str) -> MemoryResult<(dao_core::ledger::RootRecord, RevisionRecord)> {
        self.read_memory(scope, memory_id).map_err(MemoryError::from)
    }

    fn commit_revision(
        &mut self,
        scope: &Scope,
        revision: &RevisionRecord,
        expected_generation: i64,
    ) -> MemoryResult<i64> {
        self.commit_revision(scope, revision, expected_generation, None)
            .map_err(MemoryError::from)
    }

    fn erase(&mut self, scope: &Scope, memory_id: &str, reason: &str) -> MemoryResult<usize> {
        let already_erased = self
            .check_erasure(scope, memory_id)
            .map_err(MemoryError::from)?
            .is_some();
        if already_erased {
            if let Ok((root, _revision)) = self.read_memory(scope, memory_id)
                && root.status != MemoryStatus::Deleted
            {
                let _ = self.compare_and_set_root(
                    scope,
                    memory_id,
                    root.generation,
                    MemoryStatus::Deleted,
                );
            }
            let report = self
                .purge_erasure(scope, memory_id, system_now_ms())
                .map_err(MemoryError::from)?;
            return Ok(report.revisions_purged);
        }
        let _current = self.read_memory(scope, memory_id).map_err(MemoryError::from)?;
        let now = system_now_ms();
        let rule = ErasureRule {
            rule_id: random_uuid(),
            target_type: ErasureTargetType::Memory,
            target_id: memory_id.to_owned(),
            reason: reason.to_owned(),
            created_at: now,
        };
        self.mark_erasure(scope, memory_id, &rule, now)
            .map_err(MemoryError::from)?;
        let report = self
            .purge_erasure(scope, memory_id, system_now_ms())
            .map_err(MemoryError::from)?;
        Ok(report.revisions_purged)
    }
}
