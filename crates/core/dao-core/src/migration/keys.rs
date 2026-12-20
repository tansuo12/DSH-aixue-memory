// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! Legacy record key derivation (`memory-store.ts` key helpers), canonical JSON
//! hashing and deterministic record hashes shared by migration/verify/export.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::error::{MigrationError, MigrationErrorCode, MigrationResult};
use crate::cold::sha256_hex;
use crate::ledger::{
    AliasRecord, ErasureRule, FacetSchemaRecord, IngestRecord, LedgerBatch, RevisionRecord,
    RootRecord, Scope,
};

const BASE64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding, matching Node `Buffer.toString('base64url')`.
fn base64url(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    let mut index = 0;
    while index < bytes.len() {
        let b0 = bytes[index] as u32;
        let b1 = bytes.get(index + 1).copied();
        let b2 = bytes.get(index + 2).copied();
        let triple = (b0 << 16) | ((b1.unwrap_or(0) as u32) << 8) | (b2.unwrap_or(0) as u32);
        out.push(BASE64URL[((triple >> 18) & 0x3f) as usize] as char);
        out.push(BASE64URL[((triple >> 12) & 0x3f) as usize] as char);
        if b1.is_some() {
            out.push(BASE64URL[((triple >> 6) & 0x3f) as usize] as char);
        }
        if b2.is_some() {
            out.push(BASE64URL[(triple & 0x3f) as usize] as char);
        }
        index += 3;
    }
    out
}

/// `<length>-<base64url>` segment, matching `keySegment` in `memory-store.ts`.
pub(crate) fn key_segment(value: &str) -> String {
    let encoded = base64url(value.as_bytes());
    format!("{}-{encoded}", encoded.len())
}

/// Concatenated scope segment, matching `scopeSegment`.
pub(crate) fn scope_segment(scope: &Scope) -> String {
    format!(
        "{}{}{}",
        key_segment(&scope.tenant_id),
        key_segment(&scope.workspace_id),
        key_segment(&scope.owner_id)
    )
}

pub(crate) fn root_key(root: &RootRecord) -> String {
    let scope = Scope {
        tenant_id: root.tenant_id.clone(),
        workspace_id: root.workspace_id.clone(),
        owner_id: root.owner_id.clone(),
    };
    format!("{}{}", scope_segment(&scope), key_segment(&root.memory_id))
}

pub(crate) fn revision_key(revision: &RevisionRecord) -> String {
    key_segment(&revision.revision_id)
}

pub(crate) fn ingest_key(ingest: &IngestRecord) -> String {
    ingest.operation_id.clone()
}

pub(crate) fn erasure_key(rule: &ErasureRule) -> String {
    format!(
        "{}-{}",
        rule.target_type.as_str(),
        key_segment(&rule.target_id)
    )
}

pub(crate) fn facet_schema_key(schema: &FacetSchemaRecord) -> String {
    format!(
        "{}{}{}",
        key_segment(&schema.object_type),
        key_segment(&schema.facet_id),
        schema.version
    )
}

pub(crate) fn alias_key(alias: &AliasRecord) -> String {
    let scope = Scope {
        tenant_id: alias.tenant_id.clone(),
        workspace_id: alias.workspace_id.clone(),
        owner_id: alias.owner_id.clone(),
    };
    format!(
        "{}{}{}{}{}{}",
        scope_segment(&scope),
        key_segment(&alias.subject_key),
        key_segment(&alias.facet_key),
        key_segment(&alias.lang.to_lowercase()),
        key_segment(alias.kind.as_str()),
        key_segment(&alias.normalized)
    )
}

/// Canonical compact JSON: serde_json's default `Map` is a `BTreeMap`, so object
/// keys are emitted in stable sorted order.
pub(crate) fn canonical_json(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".to_owned())
}

/// `sha256:<hex>` of the canonical JSON encoding of `value`.
pub(crate) fn hash_value(value: &Value) -> String {
    format!("sha256:{}", sha256_hex(canonical_json(value).as_bytes()))
}

/// `sha256:<hex>` of raw bytes.
pub(crate) fn hash_bytes(bytes: &[u8]) -> String {
    format!("sha256:{}", sha256_hex(bytes))
}

/// Hash an ordered `(identity_key, record_json)` list deterministically.
pub(crate) fn hash_records(records: &BTreeMap<String, Value>) -> String {
    let entries: Vec<Value> = records
        .iter()
        .map(|(key, value)| Value::Array(vec![Value::String(key.clone()), value.clone()]))
        .collect();
    hash_value(&Value::Array(entries))
}

/// Table name → ordered identity-key → record JSON for a validated legacy batch.
pub(crate) fn batch_record_maps(batch: &LedgerBatch) -> BTreeMap<&'static str, BTreeMap<String, Value>> {
    let mut out: BTreeMap<&'static str, BTreeMap<String, Value>> = BTreeMap::new();
    out.insert("roots", roots_map(&batch.roots));
    out.insert("revisions", revisions_map(&batch.revisions));
    out.insert("ingest", ingest_map(&batch.ingest));
    out.insert("erasure_rules", erasure_map(&batch.erasure_rules));
    out.insert("facet_schemas", facet_map(&batch.facet_schemas));
    out.insert("aliases", aliases_map(&batch.aliases));
    out
}

pub(crate) fn roots_map(records: &[RootRecord]) -> BTreeMap<String, Value> {
    records.iter().map(|record| (root_key(record), record.to_json())).collect()
}

pub(crate) fn revisions_map(records: &[RevisionRecord]) -> BTreeMap<String, Value> {
    records
        .iter()
        .map(|record| (revision_key(record), record.to_json()))
        .collect()
}

pub(crate) fn ingest_map(records: &[IngestRecord]) -> BTreeMap<String, Value> {
    records.iter().map(|record| (ingest_key(record), record.to_json())).collect()
}

pub(crate) fn erasure_map(records: &[ErasureRule]) -> BTreeMap<String, Value> {
    records.iter().map(|record| (erasure_key(record), record.to_json())).collect()
}

pub(crate) fn facet_map(records: &[FacetSchemaRecord]) -> BTreeMap<String, Value> {
    records
        .iter()
        .map(|record| (facet_schema_key(record), record.to_json()))
        .collect()
}

pub(crate) fn aliases_map(records: &[AliasRecord]) -> BTreeMap<String, Value> {
    records.iter().map(|record| (alias_key(record), record.to_json())).collect()
}

pub(crate) fn batch_hashes(batch: &LedgerBatch) -> BTreeMap<String, String> {
    let maps = batch_record_maps(batch);
    maps.into_iter()
        .map(|(table, records)| (table.to_owned(), hash_records(&records)))
        .collect()
}

/// Check that an object only carries known fields; unknown fields would be
/// silently dropped by typed models, so migration rejects them explicitly.
pub(crate) fn ensure_known_fields(
    object: &Map<String, Value>,
    allowed: &[&str],
    path: &str,
) -> MigrationResult<()> {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(MigrationError::new(
                MigrationErrorCode::SourceInvalid,
                format!("{path} has field '{key}' with no destination mapping"),
            ));
        }
    }
    Ok(())
}
