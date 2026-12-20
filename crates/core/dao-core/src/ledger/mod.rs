// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! New-format SQLite ledger (`formatVersion = 1`) for the six memory-store tables.
//!
//! Format definition, version checks, transaction semantics and validation live
//! here; old-format in-place reading and migration tooling are separate tasks.

pub mod erasure;
pub mod error;
pub mod governance;
mod lock;
pub mod model;
pub mod outbox;
pub mod schema;
pub mod store;

pub use erasure::{ErasureMark, PURGE_TOMBSTONE_PREFIX, PurgeReport, is_purge_tombstone};
pub use error::{LedgerError, LedgerErrorCode, LedgerResult, ViolationCode};
pub use lock::WRITER_LOCK_FILE;
pub use outbox::{SettleReason, operation_id_for};
pub use governance::{
    check_alias_write, check_candidate_write, check_revision_write, is_alias_language_tag,
    normalize_alias_text,
};
pub use model::{
    AliasKind, AliasRecord, AliasStatus, AuthorityTier, Confidence, Dedupe, Derivation,
    Disagreement, ErasureRule, ErasureTargetType, EvidenceSnapshot, FacetSchemaRecord, FacetValue,
    IngestCandidate, IngestRecord, IngestStatus, Knower, KnowerType, LedgerBatch, MeasureSource,
    MemoryStatus, RecordKind, RelationType, RetentionClass, RevisionRecord, RootRecord, Scope,
    Sensitivity, UsePurpose, ValueType, VisibilityLayer,
};
pub use schema::{DOMAIN_VERSION, LEDGER_FORMAT_VERSION, LEDGER_TABLES};
pub use store::{
    DEFAULT_BASE_BACKOFF_MS, DEFAULT_BUSY_TIMEOUT_MS, DEFAULT_MAX_ATTEMPTS,
    DEFAULT_MAX_BUSY_RETRIES, DEFAULT_RETRY_BACKOFF_MS, Ledger, LedgerFormatInfo, LedgerOptions,
    LedgerPragmaState, OutboxLimits, StoreCapacity,
};
