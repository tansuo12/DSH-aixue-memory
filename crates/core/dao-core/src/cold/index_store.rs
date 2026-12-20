// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Cold index bootstrap and incremental reconciliation
//! (`dao-memory-cold/src/index-store.ts`).
//!
//! Rebuilds the in-memory BM25 index from persisted documents, then folds new
//! ledger revisions into the document table. The watermark is a composite
//! `(recordedAt, revisionId)` cursor so revisions recorded in the same
//! millisecond are paged without loss. Evidence is collected and written before
//! the cursor advances; a failure leaves the cursor untouched so a retry
//! replays the same page.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use super::bm25::{Bm25Index, IndexDocument};
use super::contracts::{ColdDocument, ColdState};
use super::documents::{SourceRevision, memory_document};
use super::error::ColdResult;
use super::storage::{ColdDomain, ColdLedger, ScanRevisionsOptions};

/// Default hard capacity on resident cold documents.
pub const DEFAULT_MAX_DOCS: usize = 100_000;
/// Default reconcile page size.
pub const DEFAULT_RECONCILE_BATCH: usize = 500;
/// Default review queue limit.
pub const DEFAULT_QUEUE_LIMIT: usize = 1_000;

/// Current wall-clock time in Unix epoch milliseconds.
pub fn current_time_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| i64::try_from(duration.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

fn initial_cold_state(doc_count: i64, now: i64) -> ColdState {
    ColdState {
        last_recorded_at: 0,
        last_revision_id: None,
        generation: 0,
        built_at: now,
        doc_count,
        last_reconcile_at: 0,
    }
}

fn advanced_state(
    state: &ColdState,
    watermark: i64,
    watermark_revision_id: String,
    generation: i64,
    doc_count: i64,
    now: i64,
) -> ColdState {
    ColdState {
        last_recorded_at: watermark,
        last_revision_id: Some(watermark_revision_id),
        generation,
        built_at: state.built_at,
        doc_count,
        last_reconcile_at: now,
    }
}

/// Outcome of one reconcile pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconcileResult {
    /// Documents written for the first time.
    pub added: i64,
    /// Revisions whose stored document already covered the same or newer content.
    pub updated: i64,
    /// Revisions scanned on this page; below the page size means drained.
    pub scanned: usize,
    /// Ledger time of the last revision folded in; unchanged on an empty page.
    pub watermark: i64,
    /// Revision id at [`ReconcileResult::watermark`].
    pub watermark_revision_id: Option<String>,
    /// Index generation the pass wrote under.
    pub generation: i64,
}

/// Rebuild the in-memory index from every persisted cold document.
pub fn load_cold_index(
    domain: &dyn ColdDomain,
    index: &mut Bm25Index,
    mut visit: Option<&mut dyn FnMut(&ColdDocument)>,
) -> ColdResult<ColdState> {
    let mut count: i64 = 0;
    domain.domain_scan(&mut |_key, document| {
        count += 1;
        if let Some(callback) = visit.as_deref_mut() {
            callback(&document);
        }
        index.add(IndexDocument {
            key: document.doc_key.clone(),
            text: document.text.clone(),
        });
    })?;
    match domain.domain_state_get()? {
        Some(state) => Ok(state),
        None => Ok(initial_cold_state(count, current_time_ms())),
    }
}

/// Options for [`reconcile_cold_index`].
pub struct ReconcileOptions<'a> {
    /// Explicit generation; defaults to previous generation + 1 on a non-empty page.
    pub generation: Option<i64>,
    /// Persist Session evidence after document writes and before the watermark.
    pub collect_evidence: Option<
        &'a mut dyn FnMut(
            &mut dyn ColdDomain,
            &mut Bm25Index,
            &[ColdDocument],
        ) -> ColdResult<()>,
    >,
    /// Resident document count supplied by callers that mirror the documents.
    pub doc_count: Option<&'a dyn Fn() -> usize>,
    /// Clock used for `builtAt`/`lastReconcileAt`.
    pub now: &'a dyn Fn() -> i64,
}

impl<'a> ReconcileOptions<'a> {
    /// Default options with the system clock.
    pub fn with_now(now: &'a dyn Fn() -> i64) -> Self {
        Self {
            generation: None,
            collect_evidence: None,
            doc_count: None,
            now,
        }
    }
}

/// Fold new ledger revisions into the cold documents and advance the watermark.
pub fn reconcile_cold_index(
    domain: &mut dyn ColdDomain,
    index: &mut Bm25Index,
    ledger: &dyn ColdLedger,
    scope: &super::contracts::ColdScope,
    batch: usize,
    options: ReconcileOptions<'_>,
) -> ColdResult<ReconcileResult> {
    let now = options.now;
    let state = match domain.domain_state_get()? {
        Some(state) => state,
        None => initial_cold_state(0, now()),
    };
    let generation = options.generation.unwrap_or(state.generation + 1);
    let page = ledger.scan_revisions(
        scope,
        &ScanRevisionsOptions {
            after_recorded_at: Some(state.last_recorded_at),
            after_revision_id: state.last_revision_id.clone(),
            limit: batch,
        },
    )?;
    let mut added: i64 = 0;
    let mut updated: i64 = 0;
    let mut cursor: Option<(i64, String)> = None;
    let mut evidence: Vec<ColdDocument> = Vec::new();
    let mut writes: Vec<(String, ColdDocument)> = Vec::new();
    let mut pending: HashMap<String, ColdDocument> = HashMap::new();

    for item in page.iter() {
        let document = memory_document(
            scope,
            item.root_status,
            &item.revision,
            Some(generation),
            &item.names,
        );
        evidence.push(document.clone());
        let doc_key = document.doc_key.clone();
        let existing = match pending.get(&doc_key) {
            Some(found) => Some(found.clone()),
            None => domain.domain_get(&doc_key)?,
        };
        if existing
            .as_ref()
            .is_some_and(|found| found.recorded_at >= document.recorded_at)
        {
            updated += 1;
        } else {
            pending.insert(doc_key.clone(), document.clone());
            writes.push((doc_key, document));
            added += 1;
        }
        cursor = Some((
            item.revision.recorded_at,
            item.revision.revision_id.clone(),
        ));
    }

    if let Some((recorded_at, revision_id)) = cursor.clone() {
        if !writes.is_empty() {
            domain.domain_put_many(&writes)?;
            for (key, document) in &writes {
                index.add(IndexDocument {
                    key: key.clone(),
                    text: document.text.clone(),
                });
            }
        }
        if let Some(collect) = options.collect_evidence {
            collect(domain, index, &evidence)?;
        }
        let doc_count = match options.doc_count {
            Some(counter) => counter() as i64,
            None => domain.domain_size()? as i64,
        };
        domain.domain_state_put(&advanced_state(
            &state,
            recorded_at,
            revision_id.clone(),
            generation,
            doc_count,
            now(),
        ))?;
    }

    let had_page = cursor.is_some();
    let watermark = cursor
        .as_ref()
        .map(|(recorded_at, _)| *recorded_at)
        .unwrap_or(state.last_recorded_at);
    let watermark_revision_id = cursor
        .map(|(_, revision_id)| revision_id)
        .or(state.last_revision_id);
    Ok(ReconcileResult {
        added,
        updated,
        scanned: page.len(),
        watermark,
        watermark_revision_id,
        generation: if had_page { generation } else { state.generation },
    })
}

/// Convenience: build a memory document from a scanned revision with default generation.
pub fn document_for_revision(
    scope: &super::contracts::ColdScope,
    root_status: super::contracts::ColdRootStatus,
    revision: &SourceRevision,
    generation: i64,
    names: &[String],
) -> ColdDocument {
    memory_document(scope, root_status, revision, Some(generation), names)
}
