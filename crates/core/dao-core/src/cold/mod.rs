// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Cold retrieval index and BM25 (`dao-memory-cold`, T-I12).
//!
//! Scope-bound BM25 over an independent persisted document store mirrored from
//! the ledger, with explicit Session evidence hashes, a consolidation review
//! queue and the stable `MEMORY_COLD_*` errors from contract-baseline §6.1.
//! The persisted cold store has its own three-table SQLite file; it is a
//! projection of the ledger, never a second authority.

pub mod bm25;
pub mod config;
pub mod contracts;
pub mod documents;
pub mod error;
pub mod evidence;
pub mod index_store;
pub mod ledger_source;
pub mod service;
pub mod sqlite_store;
pub mod storage;
pub mod text;
pub mod tokenize;

pub use bm25::{Bm25Hit, Bm25Index, IndexDocument, B as BM25_B, K1 as BM25_K1};
pub use config::{
    ColdConfig, ColdOpenAt, DEFAULT_MAX_DOCS as CONFIG_DEFAULT_MAX_DOCS, DEFAULT_QUEUE_LIMIT,
    DEFAULT_RECONCILE_BATCH, RelationExpansion,
};
pub use contracts::{
    ColdDocType, ColdDocument, ColdEvidence, ColdHit, ColdReview, ColdReviewState, ColdRootStatus,
    ColdScope, ColdSearchRequest, ColdSearchResult, ColdState,
};
pub use documents::{
    MAX_DOCUMENT_TEXT_CHARS, SessionDocumentInput, SourceRevision, SourceValue, memory_document,
    session_document,
};
pub use error::{ColdError, ColdErrorCode, ColdResult};
pub use evidence::{
    CollectSessionDocumentsInput, EpisodeEvent, MAX_SESSION_EVIDENCE_CHARS, ParsedSourceRef,
    SessionEvidenceGap, SessionEvidenceResult, SessionObservation, SessionObserver,
    collect_session_documents, episode_content_hash, parse_source_ref, sha256_hex,
};
pub use index_store::{
    DEFAULT_MAX_DOCS, ReconcileOptions, ReconcileResult, current_time_ms, load_cold_index,
    reconcile_cold_index,
};
pub use service::{
    CANDIDATE_FACTOR, ColdEnqueueResult, ColdMaintainResult, ColdService, ColdServiceOptions,
    ColdStatus, DEFAULT_SEARCH_LIMIT, EXCERPT_CHARS, MAX_REVIEW_ATTEMPTS, MAX_REVIEW_ERROR_CHARS,
    MAX_SEARCH_LIMIT, NEIGHBOUR_DECAY, NEIGHBOUR_LIMIT,
};
pub use sqlite_store::{COLD_BUSY_TIMEOUT_MS, COLD_MMAP_BYTES, ColdSqliteStore};
pub use storage::{
    ColdDomain, ColdLedger, ColdStorage, FnLedger, ScanRevisionsOptions, ScannedRevision,
};
pub use text::{
    collapse_whitespace, has_unnormalized_space, js_number_to_string, js_trim, sanitize,
    slice_utf16, truncate_text, utf16_len, utf16_prefix,
};
pub use tokenize::{MAX_TOKEN_CHARS, MAX_TOKENS, is_han, scan_ascii_tokens, tokenize};
