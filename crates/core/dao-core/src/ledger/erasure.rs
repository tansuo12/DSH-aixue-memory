// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Two-phase erasure mark/purge with alias cascade.
//!
//! Phase 1 (`mark_erasure`) writes the no-body erasure rule, marks the root
//! `deleted`, and stores a structured receipt while keeping every revision body
//! and alias row; `rollback_erasure_mark` can still restore the memory before
//! purge. Phase 2 (`purge_erasure`) physically deletes the revision chain,
//! replaces the head with a content-free tombstone revision so no FK dangles,
//! and cascades alias deletion for facets/subjects no live memory carries. All
//! purge steps run in one `BEGIN IMMEDIATE` transaction: any failure rolls back
//! revisions, aliases, root head and receipt together.

use std::collections::HashSet;

use rusqlite::{OptionalExtension, params};
use serde_json::{Map, Value, json};

use super::error::{LedgerError, LedgerErrorCode, LedgerResult};
use super::model::{
    AliasRecord, ErasureRule, ErasureTargetType, MemoryStatus, RevisionRecord, RootRecord, Scope,
};
use super::store::{ALIAS_COLUMNS, ROOT_COLUMNS, Ledger};

/// Prefix of the content-free head revision inserted by a completed purge.
pub const PURGE_TOMBSTONE_PREFIX: &str = "__ledger_purged__/";

/// Whether a revision id names a purge tombstone rather than a user body.
pub fn is_purge_tombstone(revision_id: &str) -> bool {
    revision_id.starts_with(PURGE_TOMBSTONE_PREFIX)
}

/// Result of the mark phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErasureMark {
    pub memory_id: String,
    pub rule_id: String,
    pub previous_status: MemoryStatus,
    pub generation: i64,
    pub marked_at: i64,
}

/// Result of the physical purge phase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurgeReport {
    pub memory_id: String,
    pub revisions_purged: usize,
    pub aliases_purged: usize,
    pub tombstone_revision_id: String,
    pub purged_at: i64,
}

fn receipt_object(receipt: Option<&str>) -> Option<Map<String, Value>> {
    let text = receipt?;
    let value: Value = serde_json::from_str(text).ok()?;
    value.as_object().cloned()
}

fn receipt_state(receipt: Option<&str>) -> Option<String> {
    receipt_object(receipt)?
        .get("state")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn remap_purge(error: LedgerError) -> LedgerError {
    if error.is_retryable_busy()
        || matches!(error.code(), LedgerErrorCode::MemoryStoreQuarantined)
    {
        error
    } else {
        LedgerError::purge_incomplete(error.detail().to_owned())
    }
}

fn root_exists_in_other_scope(
    conn: &rusqlite::Connection,
    scope: &Scope,
    memory_id: &str,
) -> LedgerResult<bool> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM roots WHERE memoryId = ?1 AND NOT (tenantId = ?2 AND workspaceId = ?3 AND ownerId = ?4)",
            params![
                memory_id,
                scope.tenant_id,
                scope.workspace_id,
                scope.owner_id
            ],
            |row| row.get(0),
        )
        .map_err(super::store::map_read_error)?;
    Ok(count > 0)
}

impl Ledger {
    /// Phase 1: persist the no-body erasure rule and mark the root `deleted`
    /// while keeping all revision bodies and aliases intact.
    ///
    /// The mark is atomic (rule + root transition + receipt in one
    /// transaction) and idempotent for the same rule id.
    pub fn mark_erasure(
        &mut self,
        scope: &Scope,
        memory_id: &str,
        rule: &ErasureRule,
        marked_at: i64,
    ) -> LedgerResult<ErasureMark> {
        scope.validate()?;
        rule.validate()?;
        if marked_at < 0 {
            return Err(LedgerError::input_invalid(
                "erasure mark timestamp must be non-negative",
            ));
        }
        if rule.target_type != ErasureTargetType::Memory || rule.target_id != memory_id {
            return Err(LedgerError::input_invalid(
                "mark_erasure requires a memory-targeted rule matching memoryId",
            ));
        }
        let capacity = self.options.capacity.clone();
        self.with_write_tx(|conn| {
            let Some(root) = Self::query_optional_root(
                conn,
                &scope.tenant_id,
                &scope.workspace_id,
                &scope.owner_id,
                memory_id,
            )?
            else {
                if root_exists_in_other_scope(conn, scope, memory_id)? {
                    return Err(LedgerError::scope_denied(format!(
                        "memory '{memory_id}' is not in the bound scope"
                    )));
                }
                return Err(LedgerError::not_found(format!(
                    "memory '{memory_id}' not found"
                )));
            };
            let existing_receipt = receipt_object(root.erasure_receipt.as_deref());
            let state = existing_receipt
                .as_ref()
                .and_then(|object| object.get("state"))
                .and_then(Value::as_str);
            if state == Some("purged") {
                return Err(LedgerError::purge_already_completed(format!(
                    "memory '{memory_id}' was already purged"
                )));
            }
            if state == Some("marked") {
                let existing_rule = existing_receipt
                    .as_ref()
                    .and_then(|object| object.get("ruleId"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if existing_rule != rule.rule_id {
                    return Err(LedgerError::conflict(format!(
                        "memory '{memory_id}' is already marked by rule '{existing_rule}'"
                    )));
                }
                let previous_status = existing_receipt
                    .as_ref()
                    .and_then(|object| object.get("previousStatus"))
                    .and_then(Value::as_str)
                    .and_then(MemoryStatus::parse)
                    .unwrap_or(root.status);
                let marked = existing_receipt
                    .as_ref()
                    .and_then(|object| object.get("markedAt"))
                    .and_then(Value::as_i64)
                    .unwrap_or(marked_at);
                return Ok(ErasureMark {
                    memory_id: memory_id.to_owned(),
                    rule_id: rule.rule_id.clone(),
                    previous_status,
                    generation: root.generation,
                    marked_at: marked,
                });
            }
            if Self::query_optional_erasure(conn, ErasureTargetType::Memory, memory_id)?.is_none()
                && Self::table_count(conn, "erasure_rules")? >= capacity.max_erasure_rules
            {
                return Err(LedgerError::capacity_exceeded(
                    "erasure_rules table capacity reached",
                ));
            }
            Self::upsert_erasure(conn, rule)?;
            let previous_status = root.status;
            let receipt = json!({
                "state": "marked",
                "ruleId": rule.rule_id.clone(),
                "previousStatus": previous_status.as_str(),
                "previousReceipt": root.erasure_receipt.clone(),
                "markedAt": marked_at,
            });
            let generation = root
                .generation
                .checked_add(1)
                .ok_or_else(|| LedgerError::input_invalid("root generation overflow"))?;
            let mut next = root;
            next.status = MemoryStatus::Deleted;
            next.generation = generation;
            next.erasure_receipt = Some(receipt.to_string());
            Self::validate_root(&next)?;
            Self::upsert_root(conn, &next)?;
            Ok(ErasureMark {
                memory_id: memory_id.to_owned(),
                rule_id: rule.rule_id.clone(),
                previous_status,
                generation,
                marked_at,
            })
        })
    }

    /// Roll back an erasure mark before the purge phase.
    ///
    /// Restores the pre-mark root status/receipt, removes the matching memory
    /// erasure rule, and bumps the generation. A purged memory can never be
    /// rolled back (`LEDGER_PURGE_ALREADY_COMPLETED`).
    pub fn rollback_erasure_mark(
        &mut self,
        scope: &Scope,
        memory_id: &str,
    ) -> LedgerResult<RootRecord> {
        scope.validate()?;
        self.with_write_tx(|conn| {
            let Some(root) = Self::query_optional_root(
                conn,
                &scope.tenant_id,
                &scope.workspace_id,
                &scope.owner_id,
                memory_id,
            )?
            else {
                if root_exists_in_other_scope(conn, scope, memory_id)? {
                    return Err(LedgerError::scope_denied(format!(
                        "memory '{memory_id}' is not in the bound scope"
                    )));
                }
                return Err(LedgerError::not_found(format!(
                    "memory '{memory_id}' not found"
                )));
            };
            let Some(receipt) = receipt_object(root.erasure_receipt.as_deref()) else {
                return Err(LedgerError::erasure_rollback_unavailable(format!(
                    "memory '{memory_id}' has no reversible erasure mark"
                )));
            };
            match receipt.get("state").and_then(Value::as_str) {
                Some("purged") => {
                    return Err(LedgerError::purge_already_completed(format!(
                        "memory '{memory_id}' was already purged and cannot be rolled back"
                    )));
                }
                Some("marked") => {}
                _ => {
                    return Err(LedgerError::erasure_rollback_unavailable(format!(
                        "memory '{memory_id}' has no reversible erasure mark"
                    )));
                }
            }
            let previous_status = receipt
                .get("previousStatus")
                .and_then(Value::as_str)
                .and_then(MemoryStatus::parse)
                .ok_or_else(|| {
                    LedgerError::quarantined(format!(
                        "erasure mark receipt for '{memory_id}' has invalid previousStatus"
                    ))
                })?;
            let previous_receipt = match receipt.get("previousReceipt") {
                Some(Value::String(text)) => Some(text.clone()),
                _ => None,
            };
            let rule_id = receipt
                .get("ruleId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let generation = root
                .generation
                .checked_add(1)
                .ok_or_else(|| LedgerError::input_invalid("root generation overflow"))?;
            let mut restored = root;
            restored.status = previous_status;
            restored.generation = generation;
            restored.erasure_receipt = previous_receipt;
            Self::validate_root(&restored)?;
            Self::upsert_root(conn, &restored)?;
            if !rule_id.is_empty() {
                conn.execute(
                    "DELETE FROM erasure_rules WHERE targetType = 'memory' AND targetId = ?1 AND ruleId = ?2",
                    params![memory_id, rule_id],
                )
                .map_err(super::store::map_write_error)?;
            }
            Ok(restored)
        })
    }

    /// Phase 2: physically purge the revision chain of a deleted root and
    /// cascade-delete aliases no surviving memory carries.
    ///
    /// The root identity is kept as a `deleted` tombstone whose head points at
    /// a content-free marker revision; the original bodies are gone and the
    /// operation cannot be rolled back or repeated.
    pub fn purge_erasure(
        &mut self,
        scope: &Scope,
        memory_id: &str,
        purged_at: i64,
    ) -> LedgerResult<PurgeReport> {
        scope.validate()?;
        if purged_at < 0 {
            return Err(LedgerError::input_invalid(
                "purge timestamp must be non-negative",
            ));
        }
        self.with_write_tx(|conn| {
            let Some(root) = Self::query_optional_root(
                conn,
                &scope.tenant_id,
                &scope.workspace_id,
                &scope.owner_id,
                memory_id,
            )?
            else {
                if root_exists_in_other_scope(conn, scope, memory_id)? {
                    return Err(LedgerError::scope_denied(format!(
                        "memory '{memory_id}' is not in the bound scope"
                    )));
                }
                return Err(LedgerError::not_found(format!(
                    "memory '{memory_id}' not found"
                )));
            };
            if receipt_state(root.erasure_receipt.as_deref()).as_deref() == Some("purged")
                || is_purge_tombstone(&root.head_revision_id)
            {
                return Err(LedgerError::purge_already_completed(format!(
                    "memory '{memory_id}' was already purged"
                )));
            }
            if root.status != MemoryStatus::Deleted {
                return Err(LedgerError::not_found(format!(
                    "memory '{memory_id}' is not marked deleted; mark erasure before purge"
                )));
            }
            let mark_receipt = receipt_object(root.erasure_receipt.as_deref());
            let mut revision_ids = Vec::new();
            let mut purged_pairs: HashSet<(String, String)> = HashSet::new();
            let mut purged_subjects: HashSet<String> = HashSet::new();
            let mut seen = HashSet::new();
            let mut cursor = Some(root.head_revision_id.clone());
            while let Some(revision_id) = cursor {
                if !seen.insert(revision_id.clone()) {
                    return Err(LedgerError::quarantined(format!(
                        "revision chain for memory '{memory_id}' contains a cycle at '{revision_id}'"
                    )));
                }
                let Some(revision) = Self::query_optional_revision(conn, &revision_id)? else {
                    return Err(LedgerError::quarantined(format!(
                        "revision '{revision_id}' referenced by memory '{memory_id}' is missing"
                    )));
                };
                purged_pairs.insert((revision.subject_id.clone(), revision.facet_id.clone()));
                purged_subjects.insert(revision.subject_id.clone());
                revision_ids.push(revision.revision_id.clone());
                cursor = revision
                    .supersedes_revision_id
                    .filter(|value| !value.is_empty());
            }

            // Coverage from every surviving non-deleted root in the same scope.
            let mut covered_pairs: HashSet<(String, String)> = HashSet::new();
            let mut covered_subjects: HashSet<String> = HashSet::new();
            let roots_sql = format!(
                "SELECT {ROOT_COLUMNS} FROM roots WHERE tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3 AND status <> 'deleted' ORDER BY rowid"
            );
            let mut root_stmt = conn.prepare(&roots_sql).map_err(super::store::map_read_error)?;
            let root_rows = root_stmt
                .query_map(
                    params![scope.tenant_id, scope.workspace_id, scope.owner_id],
                    Self::root_row_value,
                )
                .map_err(super::store::map_read_error)?;
            let mut live_roots = Vec::new();
            for row in root_rows {
                let value = row.map_err(super::store::map_read_error)?;
                live_roots.push(super::store::corrupt(
                    "roots",
                    RootRecord::from_json(&value),
                )?);
            }
            for live in live_roots {
                let mut visited = HashSet::new();
                let mut cursor = Some(live.head_revision_id.clone());
                while let Some(revision_id) = cursor {
                    if !visited.insert(revision_id.clone()) {
                        break;
                    }
                    let row: Option<(String, String, Option<String>)> = conn
                        .query_row(
                            "SELECT subjectId, facetId, supersedesRevisionId FROM revisions WHERE revisionId = ?1",
                            params![revision_id],
                            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                        )
                        .optional()
                        .map_err(super::store::map_read_error)?;
                    let Some((subject_id, facet_id, supersedes)) = row else {
                        break;
                    };
                    covered_pairs.insert((subject_id.clone(), facet_id));
                    covered_subjects.insert(subject_id);
                    cursor = supersedes.filter(|value| !value.is_empty());
                }
            }

            // Compute the orphan alias cascade from the rows present before
            // any delete; deletion happens after revision delete inside the
            // same transaction so a failure rolls everything back.
            let alias_sql = format!(
                "SELECT {ALIAS_COLUMNS} FROM aliases WHERE tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3 ORDER BY rowid"
            );
            let mut alias_stmt = conn.prepare(&alias_sql).map_err(super::store::map_read_error)?;
            let alias_rows = alias_stmt
                .query_map(
                    params![scope.tenant_id, scope.workspace_id, scope.owner_id],
                    Self::alias_row_value,
                )
                .map_err(super::store::map_read_error)?;
            let mut doomed_aliases = Vec::new();
            for row in alias_rows {
                let value = row.map_err(super::store::map_read_error)?;
                let alias = super::store::corrupt("aliases", AliasRecord::from_json(&value))?;
                let pair = (alias.subject_key.clone(), alias.facet_key.clone());
                let subject_orphaned = purged_subjects.contains(&alias.subject_key)
                    && !covered_subjects.contains(&alias.subject_key);
                let facet_orphaned = purged_pairs.contains(&pair) && !covered_pairs.contains(&pair);
                if subject_orphaned || facet_orphaned {
                    doomed_aliases.push(alias);
                }
            }

            let mut tombstone_id = format!("{PURGE_TOMBSTONE_PREFIX}{memory_id}");
            let mut suffix = 0usize;
            while Self::query_optional_revision(conn, &tombstone_id)?.is_some() {
                suffix += 1;
                tombstone_id = format!("{PURGE_TOMBSTONE_PREFIX}{memory_id}#{suffix}");
            }
            let tombstone_json = json!({
                "revisionId": tombstone_id.clone(),
                "memoryId": memory_id,
                "generation": root.generation,
                "schemaVersion": root.schema_version,
                "kind": "observation",
                "authority": "inferred",
                "value": { "type": "text", "text": "" },
                "subjectId": "erased",
                "facetId": "erased",
                "sourceRefs": ["erasure:purged"],
                "observedAt": purged_at,
                "recordedAt": purged_at,
                "changeReason": "erasure purge tombstone",
                "contentHash": "sha256:purged"
            });
            let tombstone = RevisionRecord::from_json(&tombstone_json)?;

            let rule_id = match mark_receipt
                .as_ref()
                .and_then(|object| object.get("ruleId"))
                .and_then(Value::as_str)
            {
                Some(rule_id) => Some(rule_id.to_owned()),
                None => Self::query_optional_erasure(conn, ErasureTargetType::Memory, memory_id)?
                    .map(|rule| rule.rule_id),
            };
            let marked_at = mark_receipt
                .as_ref()
                .and_then(|object| object.get("markedAt"))
                .cloned()
                .unwrap_or(Value::Null);
            let summary = json!({
                "state": "purged",
                "ruleId": rule_id,
                "markedAt": marked_at,
                "purgedAt": purged_at,
                "purgedRevisionCount": revision_ids.len(),
                "purgedAliasCount": doomed_aliases.len(),
                "tombstoneRevisionId": tombstone_id.clone(),
            });

            let mut next_root = root;
            next_root.head_revision_id = tombstone.revision_id.clone();
            next_root.erasure_receipt = Some(summary.to_string());
            Self::validate_root(&next_root)?;
            Self::insert_revision(conn, &tombstone).map_err(remap_purge)?;
            Self::upsert_root(conn, &next_root).map_err(remap_purge)?;
            for revision_id in &revision_ids {
                conn.execute(
                    "DELETE FROM revisions WHERE revisionId = ?1",
                    params![revision_id],
                )
                .map_err(super::store::map_write_error)
                .map_err(remap_purge)?;
            }
            let mut aliases_purged = 0usize;
            for alias in &doomed_aliases {
                let changed = conn
                    .execute(
                        "DELETE FROM aliases WHERE tenantId = ?1 AND workspaceId = ?2 AND ownerId = ?3 AND subjectKey = ?4 AND facetKey = ?5 AND lower(lang) = lower(?6) AND kind = ?7 AND normalized = ?8",
                        params![
                            alias.tenant_id,
                            alias.workspace_id,
                            alias.owner_id,
                            alias.subject_key,
                            alias.facet_key,
                            alias.lang,
                            alias.kind.as_str(),
                            alias.normalized,
                        ],
                    )
                    .map_err(super::store::map_write_error)
                    .map_err(remap_purge)?;
                aliases_purged += changed;
            }
            Ok(PurgeReport {
                memory_id: memory_id.to_owned(),
                revisions_purged: revision_ids.len(),
                aliases_purged,
                tombstone_revision_id: tombstone.revision_id,
                purged_at,
            })
        })
    }
}
