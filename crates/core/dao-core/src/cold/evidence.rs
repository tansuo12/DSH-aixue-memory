// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Explicit Session evidence for the cold index
//! (`dao-memory-cold/src/evidence.ts`).
//!
//! Parses source references a memory revision carries, reads referenced events
//! through an injected Session observer, and turns each one into a bounded cold
//! document plus a SHA-256 content hash of the event's canonical JSON. Missing
//! sessions, missing events and failed reads are reported as gaps instead of
//! failing the retrieval path.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::contracts::{ColdDocType, ColdDocument, ColdScope};
use super::documents::{MAX_DOCUMENT_TEXT_CHARS, SessionDocumentInput, session_document};
use super::text::{
    collapse_whitespace, has_unnormalized_space, js_number_to_string, truncate_text,
};

/// Maximum characters of one session evidence text.
pub const MAX_SESSION_EVIDENCE_CHARS: usize = MAX_DOCUMENT_TEXT_CHARS;

/// One raw Session event as the injected reader returns it.
#[derive(Debug, Clone, PartialEq)]
pub struct EpisodeEvent {
    pub seq: i64,
    /// Event discriminant, e.g. `user/message`.
    pub event_type: String,
    /// Event timestamp in Unix epoch milliseconds.
    pub time: i64,
    /// Event payload; `None` models JavaScript `undefined`.
    pub data: Option<Value>,
}

/// One observation of a Session: its immutable event cut.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionObservation {
    pub events: Vec<EpisodeEvent>,
}

/// The only Session capability cold evidence needs.
pub trait SessionObserver {
    /// Read one Session observation; an error marks that Session unavailable.
    fn observe(&self, session_id: &str) -> Result<SessionObservation, String>;
}

impl<F> SessionObserver for F
where
    F: Fn(&str) -> Result<SessionObservation, String>,
{
    fn observe(&self, session_id: &str) -> Result<SessionObservation, String> {
        self(session_id)
    }
}

/// One parsed source reference: a single event or an inclusive range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedSourceRef {
    Episode { session_id: String, seq: i64 },
    Range {
        session_id: String,
        start_seq: i64,
        end_seq: i64,
    },
}

impl ParsedSourceRef {
    /// Session the reference points at.
    pub fn session_id(&self) -> &str {
        match self {
            Self::Episode { session_id, .. } | Self::Range { session_id, .. } => session_id,
        }
    }
}

/// One referenced event that produced no evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEvidenceGap {
    pub session_id: String,
    pub seq: i64,
}

/// Outcome of one evidence collection pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEvidenceResult {
    pub documents: Vec<ColdDocument>,
    pub missing: Vec<SessionEvidenceGap>,
    pub unavailable: Vec<String>,
}

/// Input for [`collect_session_documents`].
pub struct CollectSessionDocumentsInput<'a> {
    pub scope: &'a ColdScope,
    pub refs: &'a [String],
    pub observe: &'a dyn SessionObserver,
    pub generation: Option<i64>,
    pub memory_refs: &'a [String],
}

fn js_safe_integer(digits: &str) -> Option<i64> {
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let parsed: u64 = digits.parse().ok()?;
    if parsed > 9_007_199_254_740_991 {
        return None;
    }
    i64::try_from(parsed).ok()
}

/// Parse one stored source reference (`session:<id>#<seq>` or
/// `session:<id>@<from>-<to>`); malformed references are simply not evidence.
pub fn parse_source_ref(reference: &str) -> Option<ParsedSourceRef> {
    let rest = reference.strip_prefix("session:")?;
    if let Some(index) = rest.rfind('#') {
        let session_id = &rest[..index];
        let seq = js_safe_integer(&rest[index + 1..])?;
        if !session_id.is_empty() {
            return Some(ParsedSourceRef::Episode {
                session_id: session_id.to_owned(),
                seq,
            });
        }
    }
    let index = rest.rfind('@')?;
    let session_id = &rest[..index];
    if session_id.is_empty() {
        return None;
    }
    let bounds = &rest[index + 1..];
    let mut parts = bounds.split('-');
    let start = parts.next()?;
    let end = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let start_seq = js_safe_integer(start)?;
    let end_seq = js_safe_integer(end)?;
    if start_seq > end_seq {
        return None;
    }
    Some(ParsedSourceRef::Range {
        session_id: session_id.to_owned(),
        start_seq,
        end_seq,
    })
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

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Lowercase hex SHA-256 of arbitrary bytes.
pub fn sha256_hex(data: &[u8]) -> String {
    to_hex(&sha256(data))
}

fn json_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_owned())
}

/// Canonical JSON: object keys sorted, non-finite numbers null, no whitespace.
fn canonical_json(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(flag) => {
            if *flag {
                "true".to_owned()
            } else {
                "false".to_owned()
            }
        }
        Value::String(text) => json_string(text),
        Value::Number(number) => match number.as_f64() {
            Some(float) if float.is_finite() => js_number_to_string(float),
            _ => "null".to_owned(),
        },
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(canonical_json).collect();
            format!("[{}]", parts.join(","))
        }
        Value::Object(object) => {
            let mut keys: Vec<&String> = object.keys().collect();
            keys.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
            let parts: Vec<String> = keys
                .into_iter()
                .map(|key| format!("{}:{}", json_string(key), canonical_json(&object[key])))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
    }
}

/// Compute the normalized content hash of one event: lowercase hex SHA-256
/// over canonical JSON of `{type, data}` (omitting `data` when it is
/// JavaScript `undefined`).
pub fn episode_content_hash(event_type: &str, data: Option<&Value>) -> String {
    let mut parts: Vec<(String, String)> = vec![(
        "type".to_owned(),
        json_string(event_type),
    )];
    if let Some(data) = data {
        parts.push(("data".to_owned(), canonical_json(data)));
    }
    parts.sort_by(|left, right| left.0.encode_utf16().cmp(right.0.encode_utf16()));
    let body = parts
        .iter()
        .map(|(key, value)| format!("{}:{value}", json_string(key)))
        .collect::<Vec<_>>()
        .join(",");
    let canonical = format!("{{{body}}}");
    to_hex(&sha256(canonical.as_bytes()))
}

fn is_record(value: Option<&Value>) -> Option<&serde_json::Map<String, Value>> {
    value.and_then(Value::as_object)
}

fn text_blocks(content: Option<&Value>) -> String {
    let Some(Value::Array(blocks)) = content else {
        return String::new();
    };
    let mut parts = Vec::new();
    for block in blocks {
        let Some(object) = block.as_object() else {
            continue;
        };
        if object.get("type").and_then(Value::as_str) != Some("text") {
            continue;
        }
        if let Some(text) = object.get("text").and_then(Value::as_str) {
            parts.push(text.to_owned());
        }
    }
    parts.join(" ")
}

fn message_text(data: Option<&Value>) -> String {
    let object = is_record(data);
    let message = object
        .and_then(|value| value.get("message"))
        .and_then(Value::as_object)
        .or(object);
    match message {
        Some(message) => text_blocks(message.get("content")),
        None => String::new(),
    }
}

fn tool_result_text(data: Option<&Value>) -> String {
    let Some(object) = is_record(data) else {
        return String::new();
    };
    let error = match object.get("error").and_then(Value::as_object) {
        Some(error) => [error.get("name"), error.get("code")]
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        None => String::new(),
    };
    [message_text(data), error]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn todo_text(data: Option<&Value>) -> String {
    let Some(object) = is_record(data) else {
        return String::new();
    };
    let Some(Value::Array(todos)) = object.get("todos") else {
        return String::new();
    };
    let mut parts = Vec::new();
    for todo in todos {
        let Some(todo) = todo.as_object() else {
            continue;
        };
        for key in ["status", "content"] {
            if let Some(text) = todo.get(key).and_then(Value::as_str) {
                parts.push(text.to_owned());
            }
        }
    }
    parts.join(" ")
}

fn semantic_event_text(event: &EpisodeEvent) -> String {
    match event.event_type.as_str() {
        "user/message" | "assistant/message" => message_text(event.data.as_ref()),
        "tool/result" => tool_result_text(event.data.as_ref()),
        "todo/write" => todo_text(event.data.as_ref()),
        _ => String::new(),
    }
}

fn direct_user_text(data: Option<&Value>) -> String {
    let Some(object) = is_record(data) else {
        return String::new();
    };
    let Some(source) = object.get("source").and_then(Value::as_object) else {
        return String::new();
    };
    if source.get("kind").and_then(Value::as_str) != Some("user") {
        return String::new();
    }
    text_blocks(object.get("content"))
}

fn bound_evidence_text(text: &str) -> String {
    let normalized = if has_unnormalized_space(text) {
        collapse_whitespace(text)
    } else {
        text.to_owned()
    };
    truncate_text(&normalized, MAX_SESSION_EVIDENCE_CHARS)
}

/// Read every referenced Session event and build one bounded document per
/// event. Each Session is observed once; a failed observation marks the whole
/// Session unavailable, while an absent or non-semantic event is a gap.
pub fn collect_session_documents(input: CollectSessionDocumentsInput<'_>) -> SessionEvidenceResult {
    let mut group_index: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<(String, Vec<ParsedSourceRef>)> = Vec::new();
    for reference in input.refs {
        let Some(parsed) = parse_source_ref(reference) else {
            continue;
        };
        let session_id = parsed.session_id().to_owned();
        let index = match group_index.get(&session_id) {
            Some(index) => *index,
            None => {
                let index = groups.len();
                group_index.insert(session_id.clone(), index);
                groups.push((session_id, Vec::new()));
                index
            }
        };
        groups[index].1.push(parsed);
    }

    let mut documents: Vec<ColdDocument> = Vec::new();
    let mut missing: Vec<SessionEvidenceGap> = Vec::new();
    let mut unavailable: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for (session_id, group) in groups {
        let observation = match input.observe.observe(&session_id) {
            Ok(observation) => observation,
            Err(_) => {
                unavailable.push(session_id);
                continue;
            }
        };
        let mut by_seq: HashMap<i64, &EpisodeEvent> = HashMap::new();
        for event in &observation.events {
            by_seq.insert(event.seq, event);
        }
        for parsed in group {
            match parsed {
                ParsedSourceRef::Episode { seq, .. } => {
                    let Some(event) = by_seq.get(&seq).copied() else {
                        missing.push(SessionEvidenceGap {
                            session_id: session_id.clone(),
                            seq,
                        });
                        continue;
                    };
                    let text = semantic_event_text(event);
                    if text.is_empty() {
                        missing.push(SessionEvidenceGap {
                            session_id: session_id.clone(),
                            seq,
                        });
                        continue;
                    }
                    let doc_key = format!("evt:{session_id}:{}", event.seq);
                    if seen.contains(&doc_key) {
                        continue;
                    }
                    seen.insert(doc_key);
                    documents.push(session_document(SessionDocumentInput {
                        scope: input.scope,
                        session_id: &session_id,
                        seq: event.seq,
                        event_type: &event.event_type,
                        event_time: event.time,
                        text: &bound_evidence_text(&text),
                        content_hash: &episode_content_hash(&event.event_type, event.data.as_ref()),
                        memory_refs: input.memory_refs,
                        generation: input.generation,
                    }));
                }
                ParsedSourceRef::Range {
                    start_seq, end_seq, ..
                } => {
                    for event in &observation.events {
                        if event.seq < start_seq {
                            continue;
                        }
                        if event.seq > end_seq {
                            break;
                        }
                        if event.event_type != "user/message" {
                            continue;
                        }
                        let text = direct_user_text(event.data.as_ref());
                        if text.is_empty() {
                            continue;
                        }
                        let doc_key = format!("evt:{session_id}:{}", event.seq);
                        if seen.contains(&doc_key) {
                            continue;
                        }
                        seen.insert(doc_key);
                        documents.push(session_document(SessionDocumentInput {
                            scope: input.scope,
                            session_id: &session_id,
                            seq: event.seq,
                            event_type: &event.event_type,
                            event_time: event.time,
                            text: &bound_evidence_text(&text),
                            content_hash: &episode_content_hash(
                                &event.event_type,
                                event.data.as_ref(),
                            ),
                            memory_refs: input.memory_refs,
                            generation: input.generation,
                        }));
                    }
                }
            }
        }
    }
    SessionEvidenceResult {
        documents,
        missing,
        unavailable,
    }
}

/// The document kinds supported by cold retrieval.
pub const SUPPORTED_DOC_TYPES: [ColdDocType; 2] =
    [ColdDocType::Memory, ColdDocType::Session];
