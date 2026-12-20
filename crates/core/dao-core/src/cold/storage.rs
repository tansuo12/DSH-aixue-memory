// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Storage and ledger faces the cold service owns.
//!
//! The TS reference exposes small object faces (`ColdDocuments`,
//! `ColdReviewTable`, `ColdStateRecords`, `RevisionSource`, `ColdStore`). The
//! Rust traits here keep the same boundaries so tests can substitute in-memory
//! fakes and the real SQLite store plugs in unchanged.

use super::contracts::{ColdDocument, ColdReview, ColdScope, ColdState};
use super::documents::SourceRevision;
use super::error::ColdResult;

/// Cold persistence face: three tables plus lifecycle.
pub trait ColdStorage {
    /// Open the backing store and create its tables; idempotent.
    fn open(&mut self) -> ColdResult<()>;
    /// Close the backing store; idempotent and safe after a failed open.
    fn close(&mut self) -> ColdResult<()>;
    /// Read one document by logical key.
    fn document_get(&self, key: &str) -> ColdResult<Option<ColdDocument>>;
    /// Insert or replace one document.
    fn document_put(&mut self, key: &str, value: &ColdDocument) -> ColdResult<()>;
    /// Insert or replace many documents in one transaction.
    fn document_put_many(&mut self, entries: &[(String, ColdDocument)]) -> ColdResult<()>;
    /// Snapshot every persisted document in storage order.
    fn document_entries(&self) -> ColdResult<Vec<(String, ColdDocument)>>;
    /// Visit every persisted document in one pass.
    fn document_scan(&self, visit: &mut dyn FnMut(&str, ColdDocument)) -> ColdResult<()>;
    /// Resident document count.
    fn document_size(&self) -> ColdResult<usize>;
    /// Snapshot every review record in storage order.
    fn review_entries(&self) -> ColdResult<Vec<(String, ColdReview)>>;
    /// Read one review record.
    fn review_get(&self, key: &str) -> ColdResult<Option<ColdReview>>;
    /// Insert or replace one review record.
    fn review_put(&mut self, key: &str, value: &ColdReview) -> ColdResult<()>;
    /// Read the singleton watermark.
    fn state_get(&self, key: &str) -> ColdResult<Option<ColdState>>;
    /// Insert or replace the singleton watermark.
    fn state_put(&mut self, key: &str, value: &ColdState) -> ColdResult<()>;
}

/// The two cold table faces bootstrap and reconcile touch. Implemented by every
/// [`ColdStorage`] and overridden by the service's in-memory tracking wrapper.
pub trait ColdDomain {
    /// Read one resident document.
    fn domain_get(&self, key: &str) -> ColdResult<Option<ColdDocument>>;
    /// Insert or replace one document.
    fn domain_put(&mut self, key: &str, value: &ColdDocument) -> ColdResult<()>;
    /// Insert or replace many documents; default implementation loops `put`.
    fn domain_put_many(&mut self, entries: &[(String, ColdDocument)]) -> ColdResult<()> {
        for (key, value) in entries {
            self.domain_put(key, value)?;
        }
        Ok(())
    }
    /// Visit every persisted document.
    fn domain_scan(&self, visit: &mut dyn FnMut(&str, ColdDocument)) -> ColdResult<()>;
    /// Resident document count.
    fn domain_size(&self) -> ColdResult<usize>;
    /// Read the singleton watermark.
    fn domain_state_get(&self) -> ColdResult<Option<ColdState>>;
    /// Write the singleton watermark.
    fn domain_state_put(&mut self, value: &ColdState) -> ColdResult<()>;
}

impl<T: ColdStorage + ?Sized> ColdDomain for T {
    fn domain_get(&self, key: &str) -> ColdResult<Option<ColdDocument>> {
        self.document_get(key)
    }

    fn domain_put(&mut self, key: &str, value: &ColdDocument) -> ColdResult<()> {
        self.document_put(key, value)
    }

    fn domain_put_many(&mut self, entries: &[(String, ColdDocument)]) -> ColdResult<()> {
        self.document_put_many(entries)
    }

    fn domain_scan(&self, visit: &mut dyn FnMut(&str, ColdDocument)) -> ColdResult<()> {
        self.document_scan(visit)
    }

    fn domain_size(&self) -> ColdResult<usize> {
        self.document_size()
    }

    fn domain_state_get(&self) -> ColdResult<Option<ColdState>> {
        self.state_get("singleton")
    }

    fn domain_state_put(&mut self, value: &ColdState) -> ColdResult<()> {
        self.state_put("singleton", value)
    }
}

/// Shared-reference domain wrapper over a trait-object storage.
pub struct StorageDomain<'a>(pub &'a dyn ColdStorage);

impl ColdDomain for StorageDomain<'_> {
    fn domain_get(&self, key: &str) -> ColdResult<Option<ColdDocument>> {
        self.0.document_get(key)
    }

    fn domain_put(&mut self, _key: &str, _value: &ColdDocument) -> ColdResult<()> {
        Err(super::error::ColdError::index_stale(
            "storage domain is read-only; use TrackedDomain for writes",
        ))
    }

    fn domain_scan(&self, visit: &mut dyn FnMut(&str, ColdDocument)) -> ColdResult<()> {
        self.0.document_scan(visit)
    }

    fn domain_size(&self) -> ColdResult<usize> {
        self.0.document_size()
    }

    fn domain_state_get(&self) -> ColdResult<Option<ColdState>> {
        self.0.state_get("singleton")
    }

    fn domain_state_put(&mut self, _value: &ColdState) -> ColdResult<()> {
        Err(super::error::ColdError::index_stale(
            "storage domain is read-only; use TrackedDomain for writes",
        ))
    }
}

/// Cursor and page size for one ledger revision scan.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScanRevisionsOptions {
    pub after_recorded_at: Option<i64>,
    pub after_revision_id: Option<String>,
    pub limit: usize,
}

/// One ledger revision together with the lifecycle status of its root and the
/// active facet names mirrored into the document.
#[derive(Debug, Clone, PartialEq)]
pub struct ScannedRevision {
    pub revision: SourceRevision,
    pub root_status: super::contracts::ColdRootStatus,
    pub names: Vec<String>,
}

/// Ledger read face the reconcile pass and erasure re-check need.
pub trait ColdLedger {
    /// Read one page of revisions strictly after a composite cursor.
    fn scan_revisions(
        &self,
        scope: &ColdScope,
        options: &ScanRevisionsOptions,
    ) -> ColdResult<Vec<ScannedRevision>>;
    /// Whether a memory (or its whole scope) is subject to an erasure rule.
    fn check_erasure(&self, scope: &ColdScope, memory_id: &str) -> ColdResult<bool>;
}

impl<T: ColdLedger + ?Sized> ColdLedger for Box<T> {
    fn scan_revisions(
        &self,
        scope: &ColdScope,
        options: &ScanRevisionsOptions,
    ) -> ColdResult<Vec<ScannedRevision>> {
        (**self).scan_revisions(scope, options)
    }

    fn check_erasure(&self, scope: &ColdScope, memory_id: &str) -> ColdResult<bool> {
        (**self).check_erasure(scope, memory_id)
    }
}

/// Ledger adapter backed by two closures; used by unit tests and host wiring.
pub struct FnLedger<S, E> {
    pub scan: S,
    pub erasure: E,
}

impl<S, E> ColdLedger for FnLedger<S, E>
where
    S: Fn(&ColdScope, &ScanRevisionsOptions) -> ColdResult<Vec<ScannedRevision>>,
    E: Fn(&ColdScope, &str) -> ColdResult<bool>,
{
    fn scan_revisions(
        &self,
        scope: &ColdScope,
        options: &ScanRevisionsOptions,
    ) -> ColdResult<Vec<ScannedRevision>> {
        (self.scan)(scope, options)
    }

    fn check_erasure(&self, scope: &ColdScope, memory_id: &str) -> ColdResult<bool> {
        (self.erasure)(scope, memory_id)
    }
}
