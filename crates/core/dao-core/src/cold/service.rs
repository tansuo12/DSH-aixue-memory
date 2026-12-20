// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Cold retrieval service: one lazily opened domain, one in-memory BM25 index
//! mirrored from the persisted documents, the reconcile watermark and the
//! consolidation review queue (`dao-memory-cold/src/service.ts`).
//!
//! Reads never call a model and never mutate the ledger; a failed open or
//! reconcile surfaces as a coded error and the next search retries instead of
//! reporting a stale index as an empty result.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

use super::bm25::{Bm25Index, IndexDocument};
use super::config::{ColdOpenAt, RelationExpansion};
use super::contracts::{
    ColdDocType, ColdDocument, ColdEvidence, ColdHit, ColdReview, ColdReviewState, ColdRootStatus,
    ColdScope, ColdSearchRequest, ColdSearchResult, ColdState,
};
use super::error::{ColdError, ColdResult};
use super::evidence::{
    CollectSessionDocumentsInput, SessionObserver, collect_session_documents, parse_source_ref,
    sha256_hex,
};
use super::index_store::{
    DEFAULT_MAX_DOCS, DEFAULT_QUEUE_LIMIT, DEFAULT_RECONCILE_BATCH, ReconcileOptions,
    current_time_ms, load_cold_index, reconcile_cold_index,
};
use super::storage::{
    ColdDomain, ColdLedger, ColdStorage, ScanRevisionsOptions, ScannedRevision,
};
use super::text::slice_utf16;

/// Default number of hits one search returns.
pub const DEFAULT_SEARCH_LIMIT: i64 = 10;
/// Hard ceiling on hits one search returns.
pub const MAX_SEARCH_LIMIT: i64 = 50;
/// BM25 candidates fetched per requested hit before filtering.
pub const CANDIDATE_FACTOR: usize = 3;
/// Maximum UTF-16 code units of one returned excerpt.
pub const EXCERPT_CHARS: usize = 200;
/// Maximum 1-hop neighbours one search adds.
pub const NEIGHBOUR_LIMIT: usize = 5;
/// Fixed score decay applied to a 1-hop neighbour.
pub const NEIGHBOUR_DECAY: f64 = 0.5;
/// Attempts after which a failed review stops being retried.
pub const MAX_REVIEW_ATTEMPTS: i64 = 3;
/// Maximum UTF-16 code units of the failure text stored on one review.
pub const MAX_REVIEW_ERROR_CHARS: usize = 512;

/// Runtime state reported by [`ColdService::status`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColdStatus {
    /// Configured open policy.
    pub open_at: ColdOpenAt,
    /// Whether the domain, documents and index are ready.
    pub opened: bool,
    /// Documents resident in the in-memory index.
    pub doc_count: usize,
    /// Monotonic index generation of the last load or reconcile.
    pub generation: i64,
    /// Last open or reconcile failure, cleared by the next success.
    pub last_error: Option<String>,
}

/// Outcome of one [`ColdService::maintain`] pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColdMaintainResult {
    pub reconciled: i64,
    pub generation: i64,
}

/// Outcome of one [`ColdService::enqueue_review`] call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColdEnqueueResult {
    pub queued: bool,
    pub review_id: Option<String>,
}

/// Dependencies and bounds for [`ColdService::new`].
pub struct ColdServiceOptions {
    pub sessions: Option<Box<dyn SessionObserver>>,
    pub open_at: ColdOpenAt,
    pub max_docs: usize,
    pub reconcile_batch: usize,
    pub queue_limit: usize,
    pub relation_expansion: RelationExpansion,
    pub now: Option<Box<dyn Fn() -> i64>>,
}

impl Default for ColdServiceOptions {
    fn default() -> Self {
        Self {
            sessions: None,
            open_at: ColdOpenAt::FirstSearch,
            max_docs: DEFAULT_MAX_DOCS,
            reconcile_batch: DEFAULT_RECONCILE_BATCH,
            queue_limit: DEFAULT_QUEUE_LIMIT,
            relation_expansion: RelationExpansion::Off,
            now: None,
        }
    }
}

/// Cold retrieval service.
pub struct ColdService {
    ledger: Box<dyn ColdLedger>,
    storage: Box<dyn ColdStorage>,
    sessions: Option<Box<dyn SessionObserver>>,
    open_at: ColdOpenAt,
    max_docs: usize,
    reconcile_batch: usize,
    queue_limit: usize,
    relation_expansion: RelationExpansion,
    now: Box<dyn Fn() -> i64>,
    opened: bool,
    index: Bm25Index,
    documents: HashMap<String, ColdDocument>,
    generation: i64,
    last_error: Option<String>,
    bound_scope: Option<ColdScope>,
    reconciled_scope: Option<String>,
    collected_ranges: HashSet<String>,
}

struct TrackedDomain<'a> {
    storage: &'a mut dyn ColdStorage,
    documents: &'a mut HashMap<String, ColdDocument>,
}

impl ColdDomain for TrackedDomain<'_> {
    fn domain_get(&self, key: &str) -> ColdResult<Option<ColdDocument>> {
        Ok(self.documents.get(key).cloned())
    }

    fn domain_put(&mut self, key: &str, value: &ColdDocument) -> ColdResult<()> {
        self.storage.document_put(key, value)?;
        self.documents.insert(key.to_owned(), value.clone());
        Ok(())
    }

    fn domain_put_many(&mut self, entries: &[(String, ColdDocument)]) -> ColdResult<()> {
        self.storage.document_put_many(entries)?;
        for (key, value) in entries {
            self.documents.insert(key.clone(), value.clone());
        }
        Ok(())
    }

    fn domain_scan(&self, visit: &mut dyn FnMut(&str, ColdDocument)) -> ColdResult<()> {
        self.storage.document_scan(visit)
    }

    fn domain_size(&self) -> ColdResult<usize> {
        Ok(self.documents.len())
    }

    fn domain_state_get(&self) -> ColdResult<Option<ColdState>> {
        self.storage.state_get("singleton")
    }

    fn domain_state_put(&mut self, value: &ColdState) -> ColdResult<()> {
        self.storage.state_put("singleton", value)
    }
}

struct EvidenceGroup {
    refs: Vec<String>,
    memory_refs: Vec<String>,
}

fn scope_key(scope: &ColdScope) -> String {
    format!(
        "{}|{}|{}",
        scope.tenant_id, scope.workspace_id, scope.owner_id
    )
}

fn new_review_id(now: i64) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, AtomicOrdering::Relaxed);
    let seed = format!("{now}-{}-{sequence}", std::process::id());
    let hash = sha256_hex(seed.as_bytes());
    format!(
        "{}-{}-{}-{}-{}",
        &hash[0..8],
        &hash[8..12],
        &hash[12..16],
        &hash[16..20],
        &hash[20..32]
    )
}

fn flush_pending(
    domain: &mut dyn ColdDomain,
    index: &mut Bm25Index,
    pending: &mut Vec<(String, ColdDocument)>,
    resident: &mut i64,
    fresh: &mut i64,
) -> ColdResult<()> {
    if pending.is_empty() {
        return Ok(());
    }
    let batch = std::mem::take(pending);
    domain.domain_put_many(&batch)?;
    for (key, document) in &batch {
        index.add(IndexDocument {
            key: key.clone(),
            text: document.text.clone(),
        });
    }
    *resident += *fresh;
    *fresh = 0;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn collect_page_evidence(
    domain: &mut dyn ColdDomain,
    index: &mut Bm25Index,
    scope: &ColdScope,
    page: &[ColdDocument],
    observer: Option<&dyn SessionObserver>,
    max_docs: usize,
    collected_ranges: &mut HashSet<String>,
) -> ColdResult<()> {
    let Some(first) = page.first() else {
        return Ok(());
    };
    let Some(observer) = observer else {
        return Ok(());
    };
    let mut group_index: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<(String, EvidenceGroup)> = Vec::new();
    let mut ranges: Vec<String> = Vec::new();

    for document in page {
        let refs = document.source_refs.as_deref().unwrap_or(&[]);
        for reference in refs {
            let Some(parsed) = parse_source_ref(reference) else {
                continue;
            };
            let session_id = parsed.session_id().to_owned();
            if let super::evidence::ParsedSourceRef::Episode { seq, .. } = &parsed {
                let doc_key = format!("evt:{session_id}:{seq}");
                if domain.domain_get(&doc_key)?.is_some() {
                    continue;
                }
            } else {
                if collected_ranges.contains(reference) {
                    continue;
                }
                ranges.push(reference.clone());
            }
            let index_in_groups = match group_index.get(&session_id) {
                Some(index) => *index,
                None => {
                    let index = groups.len();
                    group_index.insert(session_id.clone(), index);
                    groups.push((
                        session_id,
                        EvidenceGroup {
                            refs: Vec::new(),
                            memory_refs: Vec::new(),
                        },
                    ));
                    index
                }
            };
            let group = &mut groups[index_in_groups].1;
            group.refs.push(reference.clone());
            if !group.memory_refs.contains(&document.doc_key) {
                group.memory_refs.push(document.doc_key.clone());
            }
        }
    }
    if groups.is_empty() {
        return Ok(());
    }

    let mut pending: Vec<(String, ColdDocument)> = Vec::new();
    let mut resident = domain.domain_size()? as i64;
    let mut fresh: i64 = 0;

    for (session_id, group) in &groups {
        let evidence = collect_session_documents(CollectSessionDocumentsInput {
            scope,
            refs: &group.refs,
            observe: observer,
            generation: Some(first.generation),
            memory_refs: &group.memory_refs,
        });
        let _ = session_id;
        for document in evidence.documents {
            let existing = domain.domain_get(&document.doc_key)?;
            if existing
                .as_ref()
                .is_some_and(|found| found.content_hash == document.content_hash)
            {
                continue;
            }
            if existing.is_none() && resident + fresh + pending.len() as i64 >= max_docs as i64 {
                flush_pending(domain, index, &mut pending, &mut resident, &mut fresh)?;
                return Err(ColdError::capacity_exceeded(format!(
                    "cold document capacity {max_docs} is exhausted"
                )));
            }
            let is_new = existing.is_none();
            let doc_key = document.doc_key.clone();
            pending.push((doc_key, document));
            if is_new {
                fresh += 1;
            }
        }
    }
    flush_pending(domain, index, &mut pending, &mut resident, &mut fresh)?;
    for reference in ranges {
        collected_ranges.insert(reference);
    }
    Ok(())
}

fn compare_reviews(left: &ColdReview, right: &ColdReview) -> Ordering {
    right
        .score
        .partial_cmp(&left.score)
        .unwrap_or(Ordering::Equal)
        .then_with(|| left.created_at.cmp(&right.created_at))
        .then_with(|| {
            left.review_id
                .encode_utf16()
                .cmp(right.review_id.encode_utf16())
        })
}

impl ColdService {
    /// Create the cold retrieval service.
    pub fn new(
        ledger: Box<dyn ColdLedger>,
        storage: Box<dyn ColdStorage>,
        options: ColdServiceOptions,
    ) -> Self {
        let now: Box<dyn Fn() -> i64> = match options.now {
            Some(now) => now,
            None => Box::new(current_time_ms),
        };
        let mut service = Self {
            ledger,
            storage,
            sessions: options.sessions,
            open_at: options.open_at,
            max_docs: options.max_docs,
            reconcile_batch: options.reconcile_batch.max(1),
            queue_limit: options.queue_limit,
            relation_expansion: options.relation_expansion,
            now,
            opened: false,
            index: Bm25Index::new(),
            documents: HashMap::new(),
            generation: 0,
            last_error: None,
            bound_scope: None,
            reconciled_scope: None,
            collected_ranges: HashSet::new(),
        };
        if service.open_at == ColdOpenAt::Startup {
            let _ = service.try_open();
        }
        service
    }

    fn try_open(&mut self) -> ColdResult<()> {
        let outcome = (|| -> ColdResult<(Bm25Index, HashMap<String, ColdDocument>, i64)> {
            self.storage.open()?;
            let mut index = Bm25Index::new();
            let mut visited: Vec<ColdDocument> = Vec::new();
            let state = load_cold_index(
                &super::storage::StorageDomain(self.storage.as_ref()),
                &mut index,
                Some(&mut |document| visited.push(document.clone())),
            )?;
            let mut documents = HashMap::new();
            for document in visited {
                documents.insert(document.doc_key.clone(), document);
            }
            Ok((index, documents, state.generation))
        })();
        match outcome {
            Ok((index, documents, generation)) => {
                self.index = index;
                self.documents = documents;
                self.collected_ranges.clear();
                self.generation = generation;
                self.opened = true;
                self.last_error = None;
                Ok(())
            }
            Err(error) => {
                self.last_error = Some(error.detail().to_owned());
                self.opened = false;
                Err(error)
            }
        }
    }

    fn ensure_open(&mut self) -> ColdResult<()> {
        if self.opened {
            return Ok(());
        }
        self.try_open()
    }

    fn assert_enabled(&self) -> ColdResult<()> {
        if self.open_at == ColdOpenAt::Never {
            return Err(ColdError::disabled(
                "cold retrieval is disabled by openAt: never",
            ));
        }
        Ok(())
    }

    fn behind(&self, scope: &ColdScope) -> ColdResult<bool> {
        let state = self.storage.state_get("singleton")?;
        let page = self.ledger.scan_revisions(
            scope,
            &ScanRevisionsOptions {
                after_recorded_at: Some(state.as_ref().map_or(0, |state| state.last_recorded_at)),
                after_revision_id: state.and_then(|state| state.last_revision_id),
                limit: 1,
            },
        )?;
        Ok(!page.is_empty())
    }

    fn pending_adds(&self, page: &[ScannedRevision]) -> i64 {
        let mut adds = 0;
        for item in page {
            let existing = self.documents.get(&format!("mem:{}", item.revision.revision_id));
            if existing.is_none_or(|found| found.recorded_at < item.revision.recorded_at) {
                adds += 1;
            }
        }
        adds
    }

    fn reconcile_pages(&mut self, scope: &ColdScope) -> ColdResult<i64> {
        let max_passes = std::cmp::max(
            1,
            self.max_docs.div_ceil(self.reconcile_batch.max(1)) + 1,
        );
        let mut added_total: i64 = 0;
        for _ in 0..max_passes {
            let remaining = self.max_docs as i64 - self.documents.len() as i64;
            let page_size: usize;
            if remaining <= 0 {
                let state = self.storage.state_get("singleton")?;
                let page = self.ledger.scan_revisions(
                    scope,
                    &ScanRevisionsOptions {
                        after_recorded_at: Some(
                            state.as_ref().map_or(0, |state| state.last_recorded_at),
                        ),
                        after_revision_id: state.and_then(|state| state.last_revision_id),
                        limit: self.reconcile_batch,
                    },
                )?;
                if page.is_empty() {
                    return Ok(added_total);
                }
                if self.pending_adds(&page) > 0 {
                    return Err(ColdError::capacity_exceeded(format!(
                        "cold document capacity {} is exhausted",
                        self.max_docs
                    )));
                }
                page_size = self.reconcile_batch;
            } else {
                page_size = std::cmp::min(self.reconcile_batch, remaining as usize);
            }
            let (added, generation, scanned) = {
                let scope_ref = &*scope;
                let ColdService {
                    storage,
                    ledger,
                    sessions,
                    index,
                    documents,
                    collected_ranges,
                    max_docs,
                    now,
                    ..
                } = self;
                let observer = sessions.as_deref();
                let max_docs_value = *max_docs;
                let mut tracked = TrackedDomain {
                    storage: storage.as_mut(),
                    documents,
                };
                let mut collect = |domain: &mut dyn ColdDomain,
                                   idx: &mut Bm25Index,
                                   docs: &[ColdDocument]| {
                    collect_page_evidence(
                        domain,
                        idx,
                        scope_ref,
                        docs,
                        observer,
                        max_docs_value,
                        collected_ranges,
                    )
                };
                let now_fn: &dyn Fn() -> i64 = &**now;
                let result = reconcile_cold_index(
                    &mut tracked,
                    index,
                    ledger.as_ref(),
                    scope_ref,
                    page_size,
                    ReconcileOptions {
                        generation: None,
                        collect_evidence: Some(&mut collect),
                        doc_count: None,
                        now: now_fn,
                    },
                )?;
                (result.added, result.generation, result.scanned)
            };
            added_total += added;
            self.generation = generation;
            if scanned < page_size {
                return Ok(added_total);
            }
        }
        Ok(added_total)
    }

    fn ensure_reconciled(&mut self, scope: &ColdScope) -> ColdResult<()> {
        if self.bound_scope.is_none() {
            self.bound_scope = Some(scope.clone());
        }
        let bound = self
            .bound_scope
            .clone()
            .expect("bound scope was just set or already present");
        let key = scope_key(&bound);
        if self.reconciled_scope.as_deref() == Some(key.as_str()) {
            return Ok(());
        }
        if self.behind(&bound)? {
            self.reconcile_pages(&bound)?;
        }
        self.reconciled_scope = Some(key);
        Ok(())
    }

    fn matches(
        &self,
        document: &ColdDocument,
        request: &ColdSearchRequest,
        doc_types: &[ColdDocType],
        statuses: &[ColdRootStatus],
        score: f64,
    ) -> ColdResult<bool> {
        let scope = &request.scope;
        if document.tenant_id != scope.tenant_id
            || document.workspace_id != scope.workspace_id
            || document.owner_id != scope.owner_id
        {
            return Ok(false);
        }
        if !doc_types.contains(&document.doc_type) {
            return Ok(false);
        }
        if document.doc_type == ColdDocType::Memory {
            let Some(status) = document.root_status else {
                return Ok(false);
            };
            if !statuses.contains(&status) {
                return Ok(false);
            }
            let Some(memory_id) = &document.memory_id else {
                return Ok(false);
            };
            if self.ledger.check_erasure(scope, memory_id)? {
                return Ok(false);
            }
        }
        if let Some(as_of) = request.as_of
            && document.recorded_at > as_of
        {
            return Ok(false);
        }
        if let Some(min_score) = request.min_score
            && score < min_score
        {
            return Ok(false);
        }
        Ok(true)
    }

    fn session_evidence(
        &self,
        scope: &ColdScope,
        ranked: &[(ColdDocument, f64)],
    ) -> ColdResult<HashMap<String, ColdEvidence>> {
        let mut evidence: HashMap<String, ColdEvidence> = HashMap::new();
        let mut refs: Vec<String> = Vec::new();
        let mut expected: HashMap<String, Option<String>> = HashMap::new();
        for (document, _) in ranked {
            if document.doc_type != ColdDocType::Session {
                continue;
            }
            evidence.insert(document.doc_key.clone(), ColdEvidence::Unavailable);
            let (Some(session_id), Some(seq)) = (&document.session_id, document.seq) else {
                continue;
            };
            refs.push(format!("session:{session_id}#{seq}"));
            expected.insert(document.doc_key.clone(), document.content_hash.clone());
        }
        let Some(observer) = self.sessions.as_deref() else {
            return Ok(evidence);
        };
        if refs.is_empty() {
            return Ok(evidence);
        }
        let result = collect_session_documents(CollectSessionDocumentsInput {
            scope,
            refs: &refs,
            observe: observer,
            generation: None,
            memory_refs: &[],
        });
        for document in result.documents {
            if let Some(expected_hash) = expected.get(&document.doc_key)
                && *expected_hash == document.content_hash
            {
                evidence.insert(document.doc_key.clone(), ColdEvidence::Verified);
            }
        }
        Ok(evidence)
    }

    fn to_hit(&self, document: &ColdDocument, score: f64, evidence: ColdEvidence) -> ColdHit {
        ColdHit {
            doc_key: document.doc_key.clone(),
            doc_type: document.doc_type,
            score,
            generation: document.generation,
            memory_id: document.memory_id.clone(),
            revision_id: document.revision_id.clone(),
            root_status: document.root_status,
            kind: document.kind.clone(),
            authority: document.authority.clone(),
            subject_id: document.subject_id.clone(),
            facet_id: document.facet_id.clone(),
            object_type: document.object_type.clone(),
            observed_at: document.observed_at,
            session_id: document.session_id.clone(),
            seq: document.seq,
            event_type: document.event_type.clone(),
            event_time: document.event_time,
            excerpt: slice_utf16(&document.text, EXCERPT_CHARS),
            evidence,
        }
    }

    fn expand_neighbours(
        &self,
        request: &ColdSearchRequest,
        doc_types: &[ColdDocType],
        statuses: &[ColdRootStatus],
        primary: &[(ColdDocument, f64)],
    ) -> ColdResult<Vec<(ColdDocument, f64)>> {
        let mut neighbours: Vec<(ColdDocument, f64)> = Vec::new();
        let mut visited: HashSet<String> = primary
            .iter()
            .map(|(document, _)| document.doc_key.clone())
            .collect();
        for (item, score) in primary {
            if neighbours.len() >= NEIGHBOUR_LIMIT {
                break;
            }
            if item.doc_type != ColdDocType::Memory {
                continue;
            }
            let Some(relation_refs) = &item.relation_refs else {
                continue;
            };
            for revision_id in relation_refs {
                if neighbours.len() >= NEIGHBOUR_LIMIT {
                    break;
                }
                let doc_key = format!("mem:{revision_id}");
                if visited.contains(&doc_key) {
                    continue;
                }
                visited.insert(doc_key.clone());
                let Some(document) = self.documents.get(&doc_key) else {
                    continue;
                };
                if document.doc_type != ColdDocType::Memory {
                    continue;
                }
                let neighbour_score = *score * NEIGHBOUR_DECAY;
                if !self.matches(document, request, doc_types, statuses, neighbour_score)? {
                    continue;
                }
                neighbours.push((document.clone(), neighbour_score));
            }
        }
        Ok(neighbours)
    }

    /// Search the cold index.
    pub fn search(&mut self, request: &ColdSearchRequest) -> ColdResult<ColdSearchResult> {
        self.assert_enabled()?;
        let started = (self.now)();
        if request.aborted {
            return Err(ColdError::index_stale("search aborted"));
        }
        self.ensure_open()?;
        let scope = request.scope.clone();
        self.ensure_reconciled(&scope)?;
        if request.aborted {
            return Err(ColdError::index_stale("search aborted"));
        }
        let raw_limit = request.limit.unwrap_or(DEFAULT_SEARCH_LIMIT);
        let limit = raw_limit.clamp(1, MAX_SEARCH_LIMIT) as usize;
        let doc_types: Vec<ColdDocType> = request
            .doc_types
            .clone()
            .unwrap_or_else(|| vec![ColdDocType::Memory, ColdDocType::Session]);
        let statuses: Vec<ColdRootStatus> = request
            .statuses
            .clone()
            .unwrap_or_else(|| vec![ColdRootStatus::Active, ColdRootStatus::Superseded]);
        let candidates = self.index.search(&request.query, limit * CANDIDATE_FACTOR);
        let mut primary: Vec<(ColdDocument, f64)> = Vec::new();
        for candidate in &candidates {
            if primary.len() >= limit {
                break;
            }
            let Some(document) = self.documents.get(&candidate.key) else {
                continue;
            };
            if !self.matches(
                document,
                request,
                &doc_types,
                &statuses,
                candidate.score,
            )? {
                continue;
            }
            primary.push((document.clone(), candidate.score));
        }
        let evidence = self.session_evidence(&request.scope, &primary)?;
        let mut ranked = primary.clone();
        if self.relation_expansion == RelationExpansion::OneHop {
            let neighbours =
                self.expand_neighbours(request, &doc_types, &statuses, &primary)?;
            ranked.extend(neighbours);
        }
        let hits: Vec<ColdHit> = ranked
            .into_iter()
            .map(|(document, score)| {
                let state = evidence
                    .get(&document.doc_key)
                    .copied()
                    .unwrap_or(ColdEvidence::NotSession);
                self.to_hit(&document, score, state)
            })
            .collect();
        let took_ms = std::cmp::max(0, (self.now)() - started);
        Ok(ColdSearchResult {
            hits,
            generation: self.generation,
            total: candidates.len(),
            took_ms,
        })
    }

    /// Reconcile new ledger revisions in bounded pages.
    pub fn maintain(&mut self) -> ColdResult<ColdMaintainResult> {
        self.assert_enabled()?;
        self.ensure_open()?;
        let Some(scope) = self.bound_scope.clone() else {
            return Ok(ColdMaintainResult {
                reconciled: 0,
                generation: self.generation,
            });
        };
        let reconciled = self.reconcile_pages(&scope)?;
        self.reconciled_scope = Some(scope_key(&scope));
        Ok(ColdMaintainResult {
            reconciled,
            generation: self.generation,
        })
    }

    fn stored_reviews(&self) -> ColdResult<Vec<ColdReview>> {
        Ok(self
            .storage
            .review_entries()?
            .into_iter()
            .map(|(_, review)| review)
            .collect())
    }

    /// Queue one hit for consolidation.
    pub fn enqueue_review(&mut self, hit: &ColdHit) -> ColdResult<ColdEnqueueResult> {
        self.assert_enabled()?;
        self.ensure_open()?;
        let reviews = self.stored_reviews()?;
        let existing = reviews.iter().find(|review| {
            review.doc_key == hit.doc_key
                && matches!(
                    review.state,
                    ColdReviewState::Pending | ColdReviewState::Claimed | ColdReviewState::Done
                )
        });
        if let Some(existing) = existing {
            return Ok(ColdEnqueueResult {
                queued: false,
                review_id: Some(existing.review_id.clone()),
            });
        }
        let active = reviews
            .iter()
            .filter(|review| {
                matches!(review.state, ColdReviewState::Pending | ColdReviewState::Claimed)
            })
            .count();
        if active >= self.queue_limit {
            return Err(ColdError::queue_full(format!(
                "cold review queue limit {} is reached",
                self.queue_limit
            )));
        }
        let review_id = new_review_id((self.now)());
        let review = ColdReview {
            review_id: review_id.clone(),
            doc_key: hit.doc_key.clone(),
            score: hit.score,
            state: ColdReviewState::Pending,
            created_at: (self.now)(),
            claimed_at: None,
            attempt: 0,
            error: None,
        };
        self.storage.review_put(&review_id, &review)?;
        Ok(ColdEnqueueResult {
            queued: true,
            review_id: Some(review_id),
        })
    }

    /// Claim the highest-priority pending review.
    pub fn claim_review(&mut self) -> ColdResult<Option<ColdReview>> {
        self.assert_enabled()?;
        self.ensure_open()?;
        let mut pending: Vec<ColdReview> = self
            .stored_reviews()?
            .into_iter()
            .filter(|review| review.state == ColdReviewState::Pending)
            .collect();
        pending.sort_by(compare_reviews);
        let Some(mut next) = pending.into_iter().next() else {
            return Ok(None);
        };
        next.state = ColdReviewState::Claimed;
        next.claimed_at = Some((self.now)());
        next.attempt += 1;
        self.storage.review_put(&next.review_id, &next)?;
        Ok(Some(next))
    }

    /// Mark one review complete.
    pub fn complete_review(
        &mut self,
        review_id: &str,
        _candidate_count: usize,
    ) -> ColdResult<()> {
        self.assert_enabled()?;
        self.ensure_open()?;
        let Some(mut existing) = self.storage.review_get(review_id)? else {
            return Err(ColdError::index_corrupt(format!(
                "review '{review_id}' is missing from the cold review queue"
            )));
        };
        existing.state = ColdReviewState::Done;
        self.storage.review_put(review_id, &existing)?;
        Ok(())
    }

    /// Record a failed consolidation attempt.
    pub fn fail_review(&mut self, review_id: &str, error: &str) -> ColdResult<()> {
        self.assert_enabled()?;
        self.ensure_open()?;
        let Some(existing) = self.storage.review_get(review_id)? else {
            return Err(ColdError::index_corrupt(format!(
                "review '{review_id}' is missing from the cold review queue"
            )));
        };
        let state = if existing.attempt >= MAX_REVIEW_ATTEMPTS {
            ColdReviewState::Failed
        } else {
            ColdReviewState::Pending
        };
        let review = ColdReview {
            review_id: existing.review_id,
            doc_key: existing.doc_key,
            score: existing.score,
            state,
            created_at: existing.created_at,
            claimed_at: None,
            attempt: existing.attempt,
            error: Some(slice_utf16(error, MAX_REVIEW_ERROR_CHARS)),
        };
        self.storage.review_put(review_id, &review)?;
        Ok(())
    }

    /// Read one resident cold document by its key without opening the store.
    pub fn get_document(&self, doc_key: &str) -> Option<&ColdDocument> {
        self.documents.get(doc_key)
    }

    /// Current index and queue lifecycle state.
    pub fn status(&self) -> ColdStatus {
        ColdStatus {
            open_at: self.open_at,
            opened: self.opened,
            doc_count: self.documents.len(),
            generation: self.generation,
            last_error: self.last_error.clone(),
        }
    }
}
