// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Write-governance checks ported from `dao-memory-store/src/governance.ts`.
//!
//! Only write-side guards reachable in the ledger layer are implemented; the
//! three read-side comparison guards stay in a later task (see
//! `docs/rust-rewrite/ledger-format.md`).

use unicode_normalization::UnicodeNormalization;

use super::error::ViolationCode;
use super::model::{AliasRecord, FacetValue, RecordKind, RevisionRecord, AuthorityTier, UsePurpose};

/// Normalize one alias surface form: NFKC, lowercase, collapse whitespace.
pub fn normalize_alias_text(text: &str) -> String {
    let folded: String = text.nfkc().collect::<String>().to_lowercase();
    let mut out = String::with_capacity(folded.len());
    let mut pending_space = false;
    for ch in folded.chars() {
        if ch.is_whitespace() {
            if !out.is_empty() {
                pending_space = true;
            }
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push(ch);
        }
    }
    out
}

/// Whether a language tag matches the baseline BCP-47 subset.
pub fn is_alias_language_tag(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let Some(primary) = parts.next() else {
        return false;
    };
    let primary_len = primary.len();
    if !(2..=8).contains(&primary_len) || !primary.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    for part in parts {
        if part.is_empty()
            || part.len() > 8
            || !part.bytes().all(|b| b.is_ascii_alphanumeric())
        {
            return false;
        }
    }
    true
}

fn source_violations(source_count: usize, change_reason: &str, violations: &mut Vec<ViolationCode>) {
    if source_count == 0 {
        violations.push(ViolationCode::MissingSource);
    }
    if change_reason.trim().is_empty() {
        violations.push(ViolationCode::MissingChangeReason);
    }
}

fn kind_violations(revision: &RevisionRecord, violations: &mut Vec<ViolationCode>) {
    if revision.kind == RecordKind::Score {
        if revision.knower.is_none() {
            violations.push(ViolationCode::MissingKnower);
        }
        if revision.knower.as_ref().and_then(|k| k.scale_version.as_ref()).is_none() {
            violations.push(ViolationCode::MissingScale);
        }
        if revision
            .knower
            .as_ref()
            .and_then(|k| k.reference_frame.as_ref())
            .is_none()
        {
            violations.push(ViolationCode::MissingReferenceFrame);
        }
        if revision.allowed_uses.as_ref().is_some_and(|uses| {
            uses.iter().any(|use_purpose| {
                matches!(
                    use_purpose,
                    UsePurpose::Fact | UsePurpose::System | UsePurpose::VectorText
                )
            })
        }) {
            violations.push(ViolationCode::ForbiddenUse);
        }
        if !revision.change_reason.trim().is_empty()
            && !matches!(
                revision.change_reason.as_str(),
                "new_observation" | "calibration" | "attitude_shift" | "correction"
            )
        {
            violations.push(ViolationCode::InvalidChangeReason);
        }
    }
    if revision.kind == RecordKind::Measure {
        if revision.sources.as_ref().map_or(0, Vec::len) == 0 {
            violations.push(ViolationCode::MissingSources);
        }
        if revision.derivation.is_none() {
            violations.push(ViolationCode::MissingDerivation);
        }
        if revision.comparability_key.is_none() {
            violations.push(ViolationCode::MissingComparability);
        }
        if revision
            .scale_version
            .as_ref()
            .is_some_and(|value| value.trim().is_empty())
        {
            violations.push(ViolationCode::MissingScale);
        }
        if let Some(computed_at) = revision.computed_at
            && computed_at < revision.observed_at
        {
            violations.push(ViolationCode::InvalidTimeWindow);
        }
    }
    if revision.kind == RecordKind::Derived && revision.derivation.is_none() {
        violations.push(ViolationCode::MissingDerivation);
    }
    if revision.kind == RecordKind::Stance {
        if revision.knower.is_none() {
            violations.push(ViolationCode::MissingKnower);
        }
        if revision.relation_refs.as_ref().map_or(0, Vec::len) == 0 {
            violations.push(ViolationCode::MissingRelationRef);
        }
    }
    if matches!(
        revision.kind,
        RecordKind::EpisodeRef | RecordKind::ProcedureRef
    ) && !matches!(revision.value, FacetValue::Ref { .. })
    {
        violations.push(ViolationCode::InvalidValueType);
    }
    if revision.relation_type.is_some()
        && revision.relation_refs.as_ref().map_or(0, Vec::len) == 0
    {
        violations.push(ViolationCode::MissingRelationRef);
    }
    if let (Some(valid_from), Some(valid_to)) = (revision.valid_from, revision.valid_to)
        && valid_to <= valid_from
    {
        violations.push(ViolationCode::InvalidTimeWindow);
    }
}

/// Check an immutable revision before it becomes the head of a memory.
pub fn check_revision_write(revision: &RevisionRecord) -> Vec<ViolationCode> {
    let mut violations = Vec::new();
    source_violations(
        revision.source_refs.len(),
        &revision.change_reason,
        &mut violations,
    );
    if revision.authority == AuthorityTier::Authoritative {
        if revision.kind == RecordKind::Score {
            violations.push(ViolationCode::ScoreIntoFact);
        }
        if revision.kind == RecordKind::Derived {
            violations.push(ViolationCode::DerivedIntoFact);
        }
    }
    kind_violations(revision, &mut violations);
    violations
}

/// Check an ingest candidate before it enters the outbox.
pub fn check_candidate_write(source_ref: &str, change_reason: &str) -> Vec<ViolationCode> {
    let mut violations = Vec::new();
    let source_count = usize::from(!source_ref.trim().is_empty());
    source_violations(source_count, change_reason, &mut violations);
    violations
}

/// Check an alias before it becomes a matching surface.
pub fn check_alias_write(alias: &AliasRecord) -> Vec<ViolationCode> {
    let mut violations = Vec::new();
    let source_count = usize::from(!alias.source_ref.trim().is_empty());
    source_violations(source_count, &alias.change_reason, &mut violations);
    if alias.text.trim().is_empty()
        || alias.normalized.is_empty()
        || normalize_alias_text(&alias.text) != alias.normalized
    {
        violations.push(ViolationCode::InvalidAliasText);
    }
    if !is_alias_language_tag(&alias.lang) {
        violations.push(ViolationCode::InvalidLanguage);
    }
    violations
}
