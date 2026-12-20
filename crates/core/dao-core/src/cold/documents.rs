// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Bounded cold document construction from memory revisions and session events
//! (`dao-memory-cold/src/documents.ts`).
//!
//! Only searchable text (subject/facet label, facet value, facet names and a
//! bounded change reason) is copied; structural markers and control characters
//! are folded so the index never serves raw untrusted bodies.

use super::contracts::{ColdDocType, ColdDocument, ColdRootStatus, ColdScope};
use super::text::{js_number_to_string, sanitize, truncate_text};

/// Maximum number of characters of one cold document's searchable text.
pub const MAX_DOCUMENT_TEXT_CHARS: usize = 512;
const MAX_LABEL_CHARS: usize = 64;
const MAX_REASON_CHARS: usize = 200;
const MAX_ALIAS_CHARS: usize = 64;

/// One tolerant facet value shape as handed to [`memory_document`].
///
/// Unknown shapes render no text. Missing fields render the TS defaults
/// (`number` -> `"<number> <unit>"`, `boolean` -> `"true"` only when true,
/// `ref` -> `"ref:<ref>"`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SourceValue {
    pub kind: String,
    pub text: Option<String>,
    pub number: Option<f64>,
    pub unit: Option<String>,
    pub boolean: Option<bool>,
    pub value: Option<String>,
    pub reference: Option<String>,
}

impl SourceValue {
    /// `{ type: 'text', text }`.
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            kind: "text".to_owned(),
            text: Some(text.into()),
            ..Self::default()
        }
    }

    /// `{ type: 'number', number, unit }`.
    pub fn number(number: Option<f64>, unit: Option<String>) -> Self {
        Self {
            kind: "number".to_owned(),
            number,
            unit,
            ..Self::default()
        }
    }

    /// `{ type: 'boolean', boolean }`.
    pub fn boolean(boolean: Option<bool>) -> Self {
        Self {
            kind: "boolean".to_owned(),
            boolean,
            ..Self::default()
        }
    }

    /// `{ type: 'enum', value }`.
    pub fn enum_value(value: impl Into<String>) -> Self {
        Self {
            kind: "enum".to_owned(),
            value: Some(value.into()),
            ..Self::default()
        }
    }

    /// `{ type: 'ref', ref }`.
    pub fn reference(reference: Option<String>) -> Self {
        Self {
            kind: "ref".to_owned(),
            reference,
            ..Self::default()
        }
    }

    /// `{ type: <future-shape> }`.
    pub fn unknown(kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            ..Self::default()
        }
    }
}

fn value_text(value: &SourceValue) -> String {
    match value.kind.as_str() {
        "text" => value.text.clone().unwrap_or_default(),
        "number" => {
            let number = value
                .number
                .map(js_number_to_string)
                .unwrap_or_default();
            let unit = value.unit.clone().unwrap_or_default();
            format!("{number} {unit}")
        }
        "boolean" => {
            if value.boolean == Some(true) {
                "true".to_owned()
            } else {
                "false".to_owned()
            }
        }
        "enum" => value.value.clone().unwrap_or_default(),
        "ref" => format!("ref:{}", value.reference.clone().unwrap_or_default()),
        _ => String::new(),
    }
}

fn clean(value: &str, max: usize) -> String {
    truncate_text(&sanitize(value), max)
}

/// One revision body handed to [`memory_document`], decoupled from the ledger
/// record so tests can build it directly.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceRevision {
    pub memory_id: String,
    pub revision_id: String,
    pub kind: String,
    pub authority: String,
    pub subject_id: String,
    pub facet_id: String,
    pub object_type: Option<String>,
    pub value: SourceValue,
    pub change_reason: String,
    pub source_refs: Vec<String>,
    pub relation_refs: Option<Vec<String>>,
    pub observed_at: i64,
    pub recorded_at: i64,
}

/// Build one cold document mirroring a memory revision.
pub fn memory_document(
    scope: &ColdScope,
    root_status: ColdRootStatus,
    revision: &SourceRevision,
    generation: Option<i64>,
    names: &[String],
) -> ColdDocument {
    let label = [
        clean(&revision.subject_id, MAX_LABEL_CHARS),
        clean(&revision.facet_id, MAX_LABEL_CHARS),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(".");

    let mut seen_names: Vec<String> = Vec::new();
    for name in names {
        let cleaned = clean(name, MAX_ALIAS_CHARS);
        if !cleaned.is_empty() && !seen_names.contains(&cleaned) {
            seen_names.push(cleaned);
        }
    }
    let names_text = seen_names.join(" ");

    let value = sanitize(&value_text(&revision.value));
    let reason = clean(&revision.change_reason, MAX_REASON_CHARS);
    let parts: Vec<String> = [label, value, names_text, reason]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect();
    let text = truncate_text(&parts.join(" "), MAX_DOCUMENT_TEXT_CHARS);

    ColdDocument {
        doc_key: format!("mem:{}", revision.revision_id),
        doc_type: ColdDocType::Memory,
        tenant_id: scope.tenant_id.clone(),
        workspace_id: scope.workspace_id.clone(),
        owner_id: scope.owner_id.clone(),
        text,
        terms_version: 1,
        generation: generation.unwrap_or(1),
        recorded_at: revision.recorded_at,
        memory_id: Some(revision.memory_id.clone()),
        revision_id: Some(revision.revision_id.clone()),
        root_status: Some(root_status),
        kind: Some(revision.kind.clone()),
        authority: Some(revision.authority.clone()),
        subject_id: Some(revision.subject_id.clone()),
        facet_id: Some(revision.facet_id.clone()),
        object_type: revision.object_type.clone(),
        observed_at: Some(revision.observed_at),
        source_refs: Some(revision.source_refs.clone()),
        relation_refs: revision.relation_refs.clone(),
        session_id: None,
        seq: None,
        event_type: None,
        event_time: None,
        content_hash: None,
        memory_refs: None,
    }
}

/// Input for [`session_document`].
#[derive(Debug, Clone)]
pub struct SessionDocumentInput<'a> {
    pub scope: &'a ColdScope,
    pub session_id: &'a str,
    pub seq: i64,
    pub event_type: &'a str,
    pub event_time: i64,
    pub text: &'a str,
    pub content_hash: &'a str,
    pub memory_refs: &'a [String],
    pub generation: Option<i64>,
}

/// Build one cold document mirroring a referenced session event.
pub fn session_document(input: SessionDocumentInput<'_>) -> ColdDocument {
    ColdDocument {
        doc_key: format!("evt:{}:{}", input.session_id, input.seq),
        doc_type: ColdDocType::Session,
        tenant_id: input.scope.tenant_id.clone(),
        workspace_id: input.scope.workspace_id.clone(),
        owner_id: input.scope.owner_id.clone(),
        text: clean(input.text, MAX_DOCUMENT_TEXT_CHARS),
        terms_version: 1,
        generation: input.generation.unwrap_or(1),
        recorded_at: input.event_time,
        memory_id: None,
        revision_id: None,
        root_status: None,
        kind: None,
        authority: None,
        subject_id: None,
        facet_id: None,
        object_type: None,
        observed_at: None,
        source_refs: None,
        relation_refs: None,
        session_id: Some(input.session_id.to_owned()),
        seq: Some(input.seq),
        event_type: Some(input.event_type.to_owned()),
        event_time: Some(input.event_time),
        content_hash: Some(input.content_hash.to_owned()),
        memory_refs: Some(input.memory_refs.to_vec()),
    }
}
