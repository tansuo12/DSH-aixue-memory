// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Ledger adapter for the cold reconcile pass.
//!
//! Mirrors `DaoMemoryStore.scanRevisions`/`checkErasure` semantics over the
//! new-format SQLite [`Ledger`]: revisions of non-deleted roots in one scope,
//! ordered by `(recordedAt, revisionId)`, skipping erased memories, with active
//! facet alias names attached to every revision.

use std::collections::{HashMap, HashSet};

use super::contracts::{ColdRootStatus, ColdScope};
use super::documents::{SourceRevision, SourceValue};
use super::error::{ColdError, ColdResult};
use super::storage::{ColdLedger, ScanRevisionsOptions, ScannedRevision};
use crate::ledger::{
    AliasStatus, FacetValue, Ledger, MemoryStatus, RevisionRecord, Scope as LedgerScope,
};

fn to_ledger_scope(scope: &ColdScope) -> LedgerScope {
    LedgerScope {
        tenant_id: scope.tenant_id.clone(),
        workspace_id: scope.workspace_id.clone(),
        owner_id: scope.owner_id.clone(),
    }
}

fn map_ledger_error(error: crate::ledger::LedgerError) -> ColdError {
    ColdError::index_stale(format!("ledger scan failed: {error}"))
}

fn to_root_status(status: MemoryStatus) -> ColdRootStatus {
    ColdRootStatus::parse(status.as_str()).unwrap_or(ColdRootStatus::Active)
}

fn source_value(value: &FacetValue) -> SourceValue {
    match value {
        FacetValue::Text { text } => SourceValue::text(text.clone()),
        FacetValue::Number { number, unit } => {
            SourceValue::number(Some(*number), Some(unit.clone()))
        }
        FacetValue::Boolean { boolean } => SourceValue::boolean(Some(*boolean)),
        FacetValue::Enum { value } => SourceValue::enum_value(value.clone()),
        FacetValue::Ref { reference } => SourceValue::reference(Some(reference.clone())),
    }
}

fn source_revision(record: &RevisionRecord) -> SourceRevision {
    SourceRevision {
        memory_id: record.memory_id.clone(),
        revision_id: record.revision_id.clone(),
        kind: record.kind.as_str().to_owned(),
        authority: record.authority.as_str().to_owned(),
        subject_id: record.subject_id.clone(),
        facet_id: record.facet_id.clone(),
        object_type: record.object_type.clone(),
        value: source_value(&record.value),
        change_reason: record.change_reason.clone(),
        source_refs: record.source_refs.clone(),
        relation_refs: record.relation_refs.clone(),
        observed_at: record.observed_at,
        recorded_at: record.recorded_at,
    }
}

fn is_after_cursor(
    revision: &RevisionRecord,
    after_recorded_at: i64,
    after_revision_id: Option<&str>,
) -> bool {
    if revision.recorded_at != after_recorded_at {
        return revision.recorded_at > after_recorded_at;
    }
    match after_revision_id {
        Some(cursor) => revision.revision_id.as_str() > cursor,
        None => false,
    }
}

fn active_names(
    ledger: &Ledger,
    scope: &LedgerScope,
    subject_id: &str,
    facet_id: &str,
) -> ColdResult<Vec<String>> {
    let aliases = ledger
        .list_aliases(scope, subject_id, Some(facet_id))
        .map_err(map_ledger_error)?;
    let mut names = Vec::new();
    for alias in aliases {
        if alias.status == AliasStatus::Active && !names.contains(&alias.text) {
            names.push(alias.text);
        }
    }
    Ok(names)
}

impl ColdLedger for Ledger {
    fn scan_revisions(
        &self,
        scope: &ColdScope,
        options: &ScanRevisionsOptions,
    ) -> ColdResult<Vec<ScannedRevision>> {
        if options.limit == 0 {
            return Ok(Vec::new());
        }
        let ledger_scope = to_ledger_scope(scope);
        let roots = self
            .list_roots_in_scope(&ledger_scope)
            .map_err(map_ledger_error)?;
        let mut status_by_memory: HashMap<String, MemoryStatus> = HashMap::new();
        for root in &roots {
            status_by_memory.insert(root.memory_id.clone(), root.status);
        }
        let mut seen: HashSet<String> = HashSet::new();
        let mut timeline: Vec<RevisionRecord> = Vec::new();
        for root in &roots {
            if root.status == MemoryStatus::Deleted {
                continue;
            }
            let history = self
                .read_history(&ledger_scope, &root.memory_id)
                .map_err(map_ledger_error)?;
            for revision in history {
                if seen.insert(revision.revision_id.clone()) {
                    timeline.push(revision);
                }
            }
        }
        timeline.sort_by(|left, right| {
            left.recorded_at
                .cmp(&right.recorded_at)
                .then_with(|| left.revision_id.cmp(&right.revision_id))
        });
        let after_recorded_at = options.after_recorded_at.unwrap_or(-1);
        let after_revision_id = options.after_revision_id.as_deref();
        let start = timeline.partition_point(|revision| {
            !is_after_cursor(revision, after_recorded_at, after_revision_id)
        });
        let mut erased_cache: HashMap<String, bool> = HashMap::new();
        let mut out: Vec<ScannedRevision> = Vec::new();
        for revision in timeline.into_iter().skip(start) {
            if out.len() >= options.limit {
                break;
            }
            let Some(status) = status_by_memory.get(&revision.memory_id).copied() else {
                continue;
            };
            if status == MemoryStatus::Deleted {
                continue;
            }
            let erased = match erased_cache.get(&revision.memory_id) {
                Some(value) => *value,
                None => {
                    let value = self
                        .check_erasure(&ledger_scope, &revision.memory_id)
                        .map_err(map_ledger_error)?
                        .is_some();
                    erased_cache.insert(revision.memory_id.clone(), value);
                    value
                }
            };
            if erased {
                continue;
            }
            let names = active_names(
                self,
                &ledger_scope,
                &revision.subject_id,
                &revision.facet_id,
            )?;
            out.push(ScannedRevision {
                revision: source_revision(&revision),
                root_status: to_root_status(status),
                names,
            });
        }
        Ok(out)
    }

    fn check_erasure(&self, scope: &ColdScope, memory_id: &str) -> ColdResult<bool> {
        let ledger_scope = to_ledger_scope(scope);
        self.check_erasure(&ledger_scope, memory_id)
            .map(|rule| rule.is_some())
            .map_err(map_ledger_error)
    }
}
