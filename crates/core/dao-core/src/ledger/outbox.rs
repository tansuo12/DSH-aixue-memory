// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Ingest outbox state machine aligned with `dao-memory-store/src/memory-store.ts`.
//!
//! States (`IngestStatus`): `pending`, `leased` (in-flight), `extracted`,
//! `candidate`, `committed`, `review`, `retry_wait` (failed waiting backoff)
//! and `dead_lettered`. Methods map one-to-one onto the TS surface:
//! `enqueue`, `lease`, `extract`, `stage`, `settle`, `complete`,
//! `recordDedupe`, `fail` and `reconcile`. Illegal transitions return the
//! stable `LEDGER_OUTBOX_TRANSITION_INVALID` code instead of mutating rows.

use rusqlite::params;

use super::error::{LedgerError, LedgerResult};
use super::governance::check_candidate_write;
use super::model::{Dedupe, IngestCandidate, IngestRecord, IngestStatus, Scope};
use super::store::{INGEST_COLUMNS, Ledger};

/// Reason recorded when an operation is settled without a memory body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettleReason {
    /// The extraction produced no candidate.
    NoCandidate,
    /// The source was erased.
    Erased,
}

impl SettleReason {
    /// Stable structured error text stored in `ingest.error`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoCandidate => "MEMORY_NO_CANDIDATE",
            Self::Erased => "MEMORY_ERASED_SOURCE",
        }
    }
}

/// Deterministic outbox operation id: lowercase hex SHA-256 of
/// `tenantId|workspaceId|ownerId|sourceRef|extractorVersion`.
pub fn operation_id_for(scope: &Scope, source_ref: &str, extractor_version: &str) -> String {
    let input = format!(
        "{}|{}|{}|{}|{}",
        scope.tenant_id, scope.workspace_id, scope.owner_id, source_ref, extractor_version
    );
    to_hex(&sha256(input.as_bytes()))
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
    0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
    0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
    0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
    0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
    0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
    0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
    0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.chunks_exact(64) {
        let mut words = [0u32; 64];
        for (index, chunk) in block.chunks_exact(4).enumerate() {
            words[index] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for index in 16..64 {
            let s0 = words[index - 15].rotate_right(7)
                ^ words[index - 15].rotate_right(18)
                ^ (words[index - 15] >> 3);
            let s1 = words[index - 2].rotate_right(17)
                ^ words[index - 2].rotate_right(19)
                ^ (words[index - 2] >> 10);
            words[index] = words[index - 16]
                .wrapping_add(s0)
                .wrapping_add(words[index - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[index])
                .wrapping_add(words[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }
    let mut out = [0u8; 32];
    for (index, word) in state.iter().enumerate() {
        out[index * 4..index * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn query_optional_ingest(
    conn: &rusqlite::Connection,
    operation_id: &str,
) -> LedgerResult<Option<IngestRecord>> {
    let sql = format!("SELECT {INGEST_COLUMNS} FROM ingest WHERE operationId = ?1");
    let mut stmt = conn.prepare(&sql).map_err(super::store::map_read_error)?;
    let mut rows = stmt
        .query(params![operation_id])
        .map_err(super::store::map_read_error)?;
    match rows.next().map_err(super::store::map_read_error)? {
        None => Ok(None),
        Some(row) => {
            let value = Ledger::ingest_row_value(row).map_err(super::store::map_read_error)?;
            super::store::corrupt("ingest", IngestRecord::from_json(&value)).map(Some)
        }
    }
}

fn transition_invalid(operation_id: &str, from: IngestStatus, action: &str) -> LedgerError {
    LedgerError::outbox_transition_invalid(format!(
        "cannot {action} ingest operation '{operation_id}' in status '{}'",
        from.as_str()
    ))
}

impl Ledger {
    /// Enqueue one ingest operation with a deterministic operation id.
    ///
    /// Duplicate enqueue of the same `(scope, sourceRef, extractorVersion)`
    /// returns the existing operation id without mutating the record.
    pub fn enqueue(
        &mut self,
        scope: &Scope,
        source_ref: &str,
        extractor_version: &str,
        change_reason: &str,
        candidate: Option<&IngestCandidate>,
    ) -> LedgerResult<String> {
        scope.validate()?;
        let violations = check_candidate_write(source_ref, change_reason);
        if !violations.is_empty() {
            return Err(LedgerError::input_invalid_violations(
                violations,
                "ingest record violates write governance",
            ));
        }
        if extractor_version.is_empty() {
            return Err(LedgerError::input_invalid(
                "ingest.extractorVersion must not be empty",
            ));
        }
        if let Some(candidate) = candidate {
            candidate.validate()?;
        }
        let operation_id = operation_id_for(scope, source_ref, extractor_version);
        let capacity = self.options.capacity.clone();
        let scope_tenant = scope.tenant_id.clone();
        let record = IngestRecord {
            operation_id: operation_id.clone(),
            tenant_id: scope_tenant,
            source_ref: source_ref.to_owned(),
            extractor_version: extractor_version.to_owned(),
            change_reason: change_reason.to_owned(),
            candidate: candidate.cloned(),
            candidates: None,
            dedupe: None,
            status: IngestStatus::Pending,
            lease_until: None,
            attempt: 0,
            next_attempt_at: None,
            result_revision_id: None,
            error: None,
        };
        record.validate()?;
        self.with_write_tx(|conn| {
            if query_optional_ingest(conn, &operation_id)?.is_some() {
                return Ok(operation_id.clone());
            }
            if Self::table_count(conn, "ingest")? >= capacity.max_ingest {
                return Err(LedgerError::queue_full("ingest queue capacity reached"));
            }
            Self::upsert_ingest(conn, &record)?;
            Ok(operation_id.clone())
        })
    }

    /// Atomically lease the oldest due ingest operation.
    ///
    /// `pending` and due `retry_wait` operations are eligible, as are
    /// `leased` operations whose `leaseUntil <= now` (crashed worker reclaim).
    /// Returns `Ok(None)` when nothing is due.
    pub fn lease(&mut self, now: i64, lease_ms: i64) -> LedgerResult<Option<IngestRecord>> {
        if now < 0 || lease_ms < 0 {
            return Err(LedgerError::input_invalid(
                "lease time and duration must be non-negative",
            ));
        }
        let lease_until = now
            .checked_add(lease_ms)
            .ok_or_else(|| LedgerError::input_invalid("lease duration overflows timestamp"))?;
        self.with_write_tx(|conn| {
            let sql = format!(
                "SELECT {INGEST_COLUMNS} FROM ingest ORDER BY rowid"
            );
            let mut stmt = conn.prepare(&sql).map_err(super::store::map_read_error)?;
            let rows = stmt
                .query_map([], Self::ingest_row_value)
                .map_err(super::store::map_read_error)?;
            let mut candidates = Vec::new();
            for row in rows {
                let value = row.map_err(super::store::map_read_error)?;
                candidates.push(super::store::corrupt(
                    "ingest",
                    IngestRecord::from_json(&value),
                )?);
            }
            for record in candidates {
                let due = match record.status {
                    IngestStatus::Pending | IngestStatus::RetryWait => {
                        record.next_attempt_at.unwrap_or(0) <= now
                    }
                    IngestStatus::Leased => record.lease_until.is_some_and(|until| until <= now),
                    _ => false,
                };
                if !due {
                    continue;
                }
                let mut next = record.clone();
                next.status = IngestStatus::Leased;
                next.lease_until = Some(lease_until);
                next.attempt = record
                    .attempt
                    .checked_add(1)
                    .ok_or_else(|| LedgerError::input_invalid("ingest attempt overflow"))?;
                next.validate()?;
                Self::upsert_ingest(conn, &next)?;
                return Ok(Some(next));
            }
            Ok(None)
        })
    }

    /// Mark a leased operation extracted with its candidate revision id.
    ///
    /// Re-extracting the same revision id from `extracted` is idempotent;
    /// any other source state is rejected with `LEDGER_OUTBOX_TRANSITION_INVALID`.
    pub fn extract(
        &mut self,
        operation_id: &str,
        result_revision_id: &str,
    ) -> LedgerResult<IngestRecord> {
        self.with_write_tx(|conn| {
            let Some(record) = query_optional_ingest(conn, operation_id)? else {
                return Err(LedgerError::not_found(format!(
                    "ingest operation '{operation_id}' not found"
                )));
            };
            match record.status {
                IngestStatus::Leased => {}
                IngestStatus::Extracted
                    if record.result_revision_id.as_deref() == Some(result_revision_id) =>
                {
                    return Ok(record);
                }
                other => {
                    return Err(transition_invalid(operation_id, other, "extract"));
                }
            }
            let mut next = record;
            next.status = IngestStatus::Extracted;
            next.result_revision_id = Some(result_revision_id.to_owned());
            next.lease_until = None;
            next.validate()?;
            Self::upsert_ingest(conn, &next)?;
            Ok(next)
        })
    }

    /// Stage bounded candidates before their roots are committed.
    pub fn stage(
        &mut self,
        operation_id: &str,
        candidates: &[IngestCandidate],
        result_revision_id: &str,
    ) -> LedgerResult<IngestRecord> {
        if candidates.is_empty() || candidates.len() > 8 {
            return Err(LedgerError::input_invalid(
                "stage requires between 1 and 8 candidates",
            ));
        }
        for candidate in candidates {
            candidate.validate()?;
        }
        self.with_write_tx(|conn| {
            let Some(record) = query_optional_ingest(conn, operation_id)? else {
                return Err(LedgerError::not_found(format!(
                    "ingest operation '{operation_id}' not found"
                )));
            };
            match record.status {
                IngestStatus::Leased | IngestStatus::Extracted => {}
                other => {
                    return Err(transition_invalid(operation_id, other, "stage"));
                }
            }
            let mut next = record;
            next.candidates = Some(candidates.to_vec());
            next.status = IngestStatus::Extracted;
            next.result_revision_id = Some(result_revision_id.to_owned());
            next.lease_until = None;
            next.validate()?;
            Self::upsert_ingest(conn, &next)?;
            Ok(next)
        })
    }

    /// Settle an operation that produced no memory.
    ///
    /// Already-committed operations return their stored record unchanged
    /// (idempotent).
    pub fn settle(
        &mut self,
        operation_id: &str,
        reason: SettleReason,
    ) -> LedgerResult<IngestRecord> {
        self.with_write_tx(|conn| {
            let Some(record) = query_optional_ingest(conn, operation_id)? else {
                return Err(LedgerError::not_found(format!(
                    "ingest operation '{operation_id}' not found"
                )));
            };
            if record.status == IngestStatus::Committed {
                return Ok(record);
            }
            let mut next = record;
            next.status = IngestStatus::Committed;
            next.lease_until = None;
            next.next_attempt_at = None;
            next.result_revision_id = None;
            next.error = Some(reason.as_str().to_owned());
            next.validate()?;
            Self::upsert_ingest(conn, &next)?;
            Ok(next)
        })
    }

    /// Complete an operation with its resulting revision id.
    ///
    /// Already-committed operations are idempotent and keep the first result.
    pub fn complete(
        &mut self,
        operation_id: &str,
        result_revision_id: &str,
    ) -> LedgerResult<IngestRecord> {
        self.with_write_tx(|conn| {
            let Some(record) = query_optional_ingest(conn, operation_id)? else {
                return Err(LedgerError::not_found(format!(
                    "ingest operation '{operation_id}' not found"
                )));
            };
            if record.status == IngestStatus::Committed {
                return Ok(record);
            }
            match record.status {
                IngestStatus::Leased
                | IngestStatus::Extracted
                | IngestStatus::Candidate
                | IngestStatus::Review => {}
                other => return Err(transition_invalid(operation_id, other, "complete")),
            }
            let mut next = record;
            next.status = IngestStatus::Committed;
            next.result_revision_id = Some(result_revision_id.to_owned());
            next.error = None;
            next.validate()?;
            Self::upsert_ingest(conn, &next)?;
            Ok(next)
        })
    }

    /// Persist the canonical memory id that suppressed a duplicate candidate.
    pub fn record_dedupe(
        &mut self,
        operation_id: &str,
        canonical_memory_id: &str,
        at: i64,
    ) -> LedgerResult<IngestRecord> {
        if canonical_memory_id.is_empty() || at < 0 {
            return Err(LedgerError::input_invalid(
                "dedupe requires a canonical memory id and non-negative timestamp",
            ));
        }
        self.with_write_tx(|conn| {
            let Some(record) = query_optional_ingest(conn, operation_id)? else {
                return Err(LedgerError::not_found(format!(
                    "ingest operation '{operation_id}' not found"
                )));
            };
            if record.status == IngestStatus::Committed {
                return Ok(record);
            }
            let merged = match record
                .dedupe
                .as_ref()
                .map(|dedupe| dedupe.canonical_memory_id.as_str())
            {
                None => canonical_memory_id.to_owned(),
                Some(previous) if previous == canonical_memory_id => previous.to_owned(),
                Some(previous) => format!("{previous},{canonical_memory_id}"),
            };
            let mut next = record;
            next.dedupe = Some(Dedupe {
                canonical_memory_id: merged,
                at,
            });
            next.validate()?;
            Self::upsert_ingest(conn, &next)?;
            Ok(next)
        })
    }

    /// Fail an in-flight operation: schedule a backoff retry or dead-letter it.
    pub fn fail(
        &mut self,
        operation_id: &str,
        error: &str,
        now: i64,
    ) -> LedgerResult<IngestRecord> {
        if now < 0 {
            return Err(LedgerError::input_invalid("fail timestamp must be non-negative"));
        }
        if error.encode_utf16().count() > 512 {
            return Err(LedgerError::input_invalid(
                "ingest.error must have length <= 512",
            ));
        }
        let limits = self.options.outbox.clone();
        self.with_write_tx(|conn| {
            let Some(record) = query_optional_ingest(conn, operation_id)? else {
                return Err(LedgerError::not_found(format!(
                    "ingest operation '{operation_id}' not found"
                )));
            };
            match record.status {
                IngestStatus::Leased | IngestStatus::Extracted => {}
                other => return Err(transition_invalid(operation_id, other, "fail")),
            }
            let dead = record.attempt >= limits.max_attempts;
            let next_attempt_at = if dead {
                None
            } else {
                let exponent = record.attempt.saturating_sub(1).clamp(0, 62) as u32;
                let factor = 1_i64.checked_shl(exponent).unwrap_or(i64::MAX);
                let delay = limits.base_backoff_ms.saturating_mul(factor);
                Some(now.saturating_add(delay))
            };
            let mut next = record;
            next.status = if dead {
                IngestStatus::DeadLettered
            } else {
                IngestStatus::RetryWait
            };
            next.error = Some(error.to_owned());
            next.next_attempt_at = next_attempt_at;
            next.lease_until = None;
            next.validate()?;
            Self::upsert_ingest(conn, &next)?;
            Ok(next)
        })
    }

    /// Reconcile crashed operations after restart.
    ///
    /// `leased`/`extracted`/`candidate` operations whose `resultRevisionId`
    /// already exists are marked `committed` and counted. The rest return to
    /// `pending` (lease cleared, backoff reset, attempt decremented) while
    /// keeping staged candidates. Other states are skipped.
    pub fn reconcile(&mut self) -> LedgerResult<usize> {
        self.with_write_tx(|conn| {
            let sql = format!("SELECT {INGEST_COLUMNS} FROM ingest ORDER BY rowid");
            let mut stmt = conn.prepare(&sql).map_err(super::store::map_read_error)?;
            let rows = stmt
                .query_map([], Self::ingest_row_value)
                .map_err(super::store::map_read_error)?;
            let mut records = Vec::new();
            for row in rows {
                let value = row.map_err(super::store::map_read_error)?;
                records.push(super::store::corrupt(
                    "ingest",
                    IngestRecord::from_json(&value),
                )?);
            }
            let mut completed = 0usize;
            for record in records {
                if !matches!(
                    record.status,
                    IngestStatus::Leased | IngestStatus::Extracted | IngestStatus::Candidate
                ) {
                    continue;
                }
                let revision_exists = match record.result_revision_id.as_deref() {
                    None => false,
                    Some(revision_id) => {
                        let count: i64 = conn
                            .query_row(
                                "SELECT COUNT(*) FROM revisions WHERE revisionId = ?1",
                                params![revision_id],
                                |row| row.get(0),
                            )
                            .map_err(super::store::map_read_error)?;
                        count > 0
                    }
                };
                let mut next = record;
                if revision_exists {
                    next.status = IngestStatus::Committed;
                    next.lease_until = None;
                    completed += 1;
                } else {
                    next.status = IngestStatus::Pending;
                    next.lease_until = None;
                    next.next_attempt_at = Some(0);
                    next.attempt = next.attempt.saturating_sub(1).max(0);
                }
                next.validate()?;
                Self::upsert_ingest(conn, &next)?;
            }
            Ok(completed)
        })
    }
}
