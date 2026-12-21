#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
"""Deterministic synthetic fixtures for the DSH-DAO Rust rewrite (task T-B02).

Only the Python standard library is used. All identifiers, content, timestamps
and random vectors are synthetic; no real old data, personal data or secrets
are present. The random seed is fixed so two consecutive runs produce the same
file set and byte-identical contents.

Usage:
    python3 generate.py --out synthetic --manifest manifests/sha256-run1.txt
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import random
import re
import shutil
import sqlite3
import sys
import tempfile
import unicodedata
from pathlib import Path

SEED = 20261219
TENANT = "tenant-synth-001"
WORKSPACE = "workspace-synth-001"
OWNER = "owner-synth-001"
SCOPE = {"tenantId": TENANT, "workspaceId": WORKSPACE, "ownerId": OWNER}
BASE = 1_800_000_000_000  # fixed synthetic epoch ms, never reads wall clock
RNG = random.Random(SEED)

META: list[dict] = []


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_text(text: str) -> str:
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def compact_json(value) -> str:
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


def pretty_json(value) -> str:
    return json.dumps(value, ensure_ascii=False, indent=2) + "\n"


def key_segment(value: str) -> str:
    """Mirror memory-store.ts keySegment: `<len(base64url)>-<base64url>`."""
    encoded = base64.urlsafe_b64encode(value.encode("utf-8")).decode("ascii").rstrip("=")
    return f"{len(encoded)}-{encoded}"


SCOPE_SEGMENT = key_segment(TENANT) + key_segment(WORKSPACE) + key_segment(OWNER)


def root_key(memory_id: str) -> str:
    return SCOPE_SEGMENT + key_segment(memory_id)


def revision_key(revision_id: str) -> str:
    return key_segment(revision_id)


def erasure_key(target_type: str, target_id: str) -> str:
    return f"{target_type}-{key_segment(target_id)}"


def facet_schema_key(object_type: str, facet_id: str, version: int) -> str:
    return f"{key_segment(object_type)}{key_segment(facet_id)}{version}"


def alias_key(subject_key: str, facet_key: str, lang: str, kind: str, normalized: str) -> str:
    return (
        SCOPE_SEGMENT
        + key_segment(subject_key)
        + key_segment(facet_key)
        + key_segment(lang.lower())
        + key_segment(kind)
        + key_segment(normalized)
    )


def operation_id(source_ref: str, extractor_version: str) -> str:
    raw = f"{TENANT}|{WORKSPACE}|{OWNER}|{source_ref}|{extractor_version}"
    return sha256_text(raw)


def scope_key() -> str:
    return compact_json([TENANT, WORKSPACE, OWNER])


def working_memory_id(session_id: str) -> str:
    return "wm-" + sha256_text(session_id)


def working_memory_stem(session_id: str) -> str:
    return working_memory_id(session_id)[3:]


def summary_id(session_id: str) -> str:
    return "summary-" + working_memory_stem(session_id)


def normalize_alias_text(text: str) -> str:
    folded = unicodedata.normalize("NFKC", text).lower()
    return re.sub(r"\s+", " ", folded).strip()


def content_hash(text: str) -> str:
    return "sha256:" + sha256_text(text)


def order_dict(record: dict, order: list[str]) -> dict:
    out = {}
    for key in order:
        if key in record:
            out[key] = record[key]
    for key, value in record.items():
        if key not in out:
            out[key] = value
    return out


ROOT_ORDER = [
    "memoryId", "tenantId", "workspaceId", "ownerId", "generation", "headRevisionId",
    "status", "schemaVersion", "erasureReceipt",
]
REVISION_ORDER = [
    "revisionId", "memoryId", "generation", "schemaVersion", "kind", "authority", "value",
    "subjectId", "facetId", "objectType", "space", "knower", "observer", "sourceRefs",
    "producer", "producerVersion", "derivation", "comparabilityKey", "fusionPolicyVersion",
    "scaleVersion", "computedAt", "observedAt", "validFrom", "validTo", "recordedAt",
    "relationType", "relationRefs", "supersedesRevisionId", "confidence", "allowedUses",
    "forbiddenUses", "retentionClass", "expiresAt", "erasureRuleId", "changeReason",
    "tags", "contentHash", "evidenceSnapshot", "sources", "disagreement", "minorityViews",
]
INGEST_ORDER = [
    "operationId", "tenantId", "sourceRef", "extractorVersion", "changeReason", "candidate",
    "candidates", "dedupe", "status", "leaseUntil", "attempt", "nextAttemptAt",
    "resultRevisionId", "error",
]
ALIAS_ORDER = [
    "tenantId", "workspaceId", "ownerId", "subjectKey", "facetKey", "text", "lang",
    "kind", "normalized", "sourceRef", "changeReason", "status", "createdAt", "retiredAt",
]
FACET_ORDER = [
    "objectType", "facetId", "dataType", "unit", "sensitivity", "visibilityLayer",
    "defaultVisible", "version",
]
ERASURE_ORDER = ["ruleId", "targetType", "targetId", "reason", "createdAt"]


def root_record(memory_id: str, generation: int, head: str, status: str, **extra) -> dict:
    record = {
        "memoryId": memory_id,
        "tenantId": TENANT,
        "workspaceId": WORKSPACE,
        "ownerId": OWNER,
        "generation": generation,
        "headRevisionId": head,
        "status": status,
        "schemaVersion": 1,
    }
    record.update(extra)
    return order_dict(record, ROOT_ORDER)


def revision_record(
    revision_id: str,
    memory_id: str,
    generation: int,
    kind: str,
    authority: str,
    value: dict,
    subject_id: str,
    facet_id: str,
    source_refs: list[str],
    change_reason: str,
    observed_at: int,
    recorded_at: int,
    **extra,
) -> dict:
    record = {
        "revisionId": revision_id,
        "memoryId": memory_id,
        "generation": generation,
        "schemaVersion": 1,
        "kind": kind,
        "authority": authority,
        "value": value,
        "subjectId": subject_id,
        "facetId": facet_id,
        "sourceRefs": source_refs,
        "observedAt": observed_at,
        "recordedAt": recorded_at,
        "changeReason": change_reason,
        "contentHash": content_hash(f"{revision_id}|{compact_json(value)}"),
    }
    record.update(extra)
    return order_dict(record, REVISION_ORDER)


def ingest_record(
    source_ref: str,
    extractor_version: str,
    change_reason: str,
    status: str,
    attempt: int = 0,
    **extra,
) -> tuple[str, dict]:
    op_id = operation_id(source_ref, extractor_version)
    record = {
        "operationId": op_id,
        "tenantId": TENANT,
        "sourceRef": source_ref,
        "extractorVersion": extractor_version,
        "changeReason": change_reason,
        "status": status,
        "attempt": attempt,
    }
    record.update(extra)
    return op_id, order_dict(record, INGEST_ORDER)


def erasure_record(rule_id: str, target_type: str, target_id: str, reason: str, created_at: int) -> dict:
    return order_dict({
        "ruleId": rule_id,
        "targetType": target_type,
        "targetId": target_id,
        "reason": reason,
        "createdAt": created_at,
    }, ERASURE_ORDER)


def facet_schema_record(
    object_type: str,
    facet_id: str,
    data_type: str,
    sensitivity: str,
    visibility_layer: str,
    default_visible: bool,
    version: int,
    unit: str | None = None,
) -> dict:
    record = {
        "objectType": object_type,
        "facetId": facet_id,
        "dataType": data_type,
        "sensitivity": sensitivity,
        "visibilityLayer": visibility_layer,
        "defaultVisible": default_visible,
        "version": version,
    }
    if unit is not None:
        record["unit"] = unit
    return order_dict(record, FACET_ORDER)


def alias_record(
    subject_key: str,
    facet_key: str,
    text: str,
    lang: str,
    kind: str,
    status: str,
    source_ref: str,
    change_reason: str,
    created_at: int,
    normalized: str | None = None,
    retired_at: int | None = None,
) -> dict:
    record = {
        "tenantId": TENANT,
        "workspaceId": WORKSPACE,
        "ownerId": OWNER,
        "subjectKey": subject_key,
        "facetKey": facet_key,
        "text": text,
        "lang": lang,
        "kind": kind,
        "normalized": normalized if normalized is not None else normalize_alias_text(text),
        "sourceRef": source_ref,
        "changeReason": change_reason,
        "status": status,
        "createdAt": created_at,
    }
    if retired_at is not None:
        record["retiredAt"] = retired_at
    return order_dict(record, ALIAS_ORDER)


class FixtureWriter:
    def __init__(self, root: Path):
        self.root = root

    def text(self, rel: str, text: str, *, category: str, kind: str, schema: str, version: str,
             scenario: str, expected: str, outcome: str, error: str | None = None) -> Path:
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        self._meta(rel, category, kind, schema, version, scenario, expected, outcome, error)
        return path

    def json(self, rel: str, obj, *, style: str = "pretty", category: str, kind: str, schema: str,
             version: str, scenario: str, expected: str, outcome: str, error: str | None = None) -> Path:
        text = pretty_json(obj) if style == "pretty" else compact_json(obj)
        return self.text(rel, text, category=category, kind=kind, schema=schema, version=version,
                         scenario=scenario, expected=expected, outcome=outcome, error=error)

    def bytes(self, rel: str, data: bytes, *, category: str, kind: str, schema: str, version: str,
              scenario: str, expected: str, outcome: str, error: str | None = None) -> Path:
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        self._meta(rel, category, kind, schema, version, scenario, expected, outcome, error)
        return path

    def _meta(self, rel: str, category: str, kind: str, schema: str, version: str, scenario: str,
              expected: str, outcome: str, error: str | None = None) -> None:
        entry = {
            "path": rel,
            "category": category,
            "kind": kind,
            "sourceSchema": schema,
            "version": version,
            "scenario": scenario,
            "expectedReadResult": expected,
            "outcome": outcome,
        }
        if error is not None:
            entry["expectedErrorOfRefusal"] = error
        META.append(entry)


# ---------------------------------------------------------------------------
# Ledger fixtures (v9-v12, six tables)
# ---------------------------------------------------------------------------

SCHEMA_LEDGER = (
    "dao-memory-store/src/contracts.ts:40-44(scope),61-137(enums/value/knower/confidence/derivation),"
    "177-187(root),207-278(revision),283-335(ingest),338-344(erasure),349-389(alias),392-401(facet); "
    "domain.ts:22-62(version v9-v12); memory-store.ts:141-221(keys)"
)


def ledger_document(version: int, boundary: bool) -> dict:
    revisions: dict[str, dict] = {}
    roots: dict[str, dict] = {}
    ingest: dict[str, dict] = {}
    erasures: dict[str, dict] = {}
    facets: dict[str, dict] = {}
    aliases: dict[str, dict] = {}

    def add_rev(record: dict) -> None:
        revisions[revision_key(record["revisionId"])] = record

    def add_root(memory_id: str, generation: int, head: str, status: str, **extra) -> None:
        roots[root_key(memory_id)] = root_record(memory_id, generation, head, status, **extra)

    has_aliases = version >= 10
    has_review = version >= 11
    has_object_type = version >= 12

    if not boundary:
        color_extra = {}
        if version >= 9:
            color_extra["evidenceSnapshot"] = {
                "text": "The synthetic user stated the desk color.",
                "capturedAt": BASE - 450,
            }
            color_extra["tags"] = ["synthetic", "color"]
        if has_object_type:
            color_extra["objectType"] = "furniture.desk"
            color_extra["space"] = "room-synth-a"
        add_rev(revision_record(
            "rev-desk-color-1", "mem-desk-color", 1, "observation", "authoritative",
            {"type": "text", "text": "The synthetic desk is black."},
            "desk", "color", ["session:synth-alpha#0"], "observed synthetic color",
            BASE - 500, BASE - 400, **color_extra,
        ))
        add_root("mem-desk-color", 1, "rev-desk-color-1", "active")

        measure_extra = {
            "derivation": {
                "derivedFrom": ["rev-desk-color-1"],
                "derivator": "synthetic-fusion",
                "derivatorVersion": "1",
            },
            "comparabilityKey": "desk.weight.kg",
            "fusionPolicyVersion": "1",
            "computedAt": BASE - 200,
            "allowedUses": ["fact", "vector_text"],
            "retentionClass": "long",
            "sources": [{
                "knowerId": "sensor-synth-1",
                "knowerType": "sensor",
                "value": {"type": "number", "number": 4, "unit": "kg"},
                "confidence": {"value": 0.9, "method": "synthetic-calibration"},
                "observedAt": BASE - 300,
                "sourceSeqs": [0],
            }],
        }
        if has_object_type:
            measure_extra["objectType"] = "furniture.desk"
        add_rev(revision_record(
            "rev-desk-weight-1", "mem-desk-weight", 1, "measure", "authoritative",
            {"type": "number", "number": 4, "unit": "kg"},
            "desk", "weight", ["session:synth-alpha#1"], "measured synthetic weight",
            BASE - 300, BASE - 250, **measure_extra,
        ))
        add_root("mem-desk-weight", 1, "rev-desk-weight-1", "active")

        score_extra = {
            "knower": {
                "knowerId": "observer-synth",
                "knowerType": "person",
                "scaleVersion": "scale-v1",
                "referenceFrame": "frame-self",
            },
            "confidence": {"value": 0.8, "method": "synthetic-rating"},
            "allowedUses": ["recall"],
            "changeReason": "calibration",
        }
        if has_object_type:
            score_extra["objectType"] = "furniture.desk"
        add_rev(revision_record(
            "rev-desk-score-1", "mem-desk-score", 1, "score", "inferred",
            {"type": "number", "number": 7, "unit": "score"},
            "desk", "comfort", ["session:synth-alpha#2"], "calibration",
            BASE - 220, BASE - 210, **score_extra,
        ))
        add_root("mem-desk-score", 1, "rev-desk-score-1", "active")

        derived_extra = {
            "derivation": {
                "derivedFrom": ["rev-desk-color-1"],
                "derivator": "synthetic-summary",
                "derivatorVersion": "1",
            },
            "allowedUses": ["recall"],
            "retentionClass": "short",
        }
        if has_object_type:
            derived_extra["objectType"] = "furniture.desk"
        add_rev(revision_record(
            "rev-desk-derived-1", "mem-desk-derived", 1, "derived", "inferred",
            {"type": "text", "text": "Synthetic desk summary: black surface."},
            "desk", "summary", ["session:synth-alpha#3"], "derived synthetic summary",
            BASE - 180, BASE - 170, **derived_extra,
        ))
        add_root("mem-desk-derived", 1, "rev-desk-derived-1", "active")

        material_extra = {}
        if has_object_type:
            material_extra["objectType"] = "furniture.desk"
        add_rev(revision_record(
            "rev-desk-material-1", "mem-desk-material", 1, "observation", "inferred",
            {"type": "text", "text": "Synthetic veneer candidate."},
            "desk", "material", ["session:synth-alpha#4"], "candidate observed",
            BASE - 150, BASE - 140,
            **material_extra,
        ))
        add_root("mem-desk-material", 1, "rev-desk-material-1", "candidate")

        if has_review:
            review_extra = {}
            if has_object_type:
                review_extra["objectType"] = "furniture.desk"
            add_rev(revision_record(
                "rev-desk-review-1", "mem-desk-review", 1, "observation", "inferred",
                {"type": "text", "text": "Synthetic review note awaiting host judgment."},
                "desk", "review-note", ["session:synth-alpha#5"], "needs host review",
                BASE - 130, BASE - 120,
                **review_extra,
            ))
            add_root("mem-desk-review", 1, "rev-desk-review-1", "review")

        candidate = {
            "subjectId": "desk",
            "facetId": "material",
            "body": "The synthetic desk material is veneer.",
            "subjectLabel": "Desk",
            "facetLabel": "Material",
            "lang": "en",
            "aliases": ["desk material", "veneer"],
        }
        if has_object_type:
            candidate["objectType"] = "furniture.desk"
        op_id, record = ingest_record(
            "session:synth-alpha#10", "extractor-v1",
            "synthetic candidate from session", "pending", 0, candidate=candidate,
        )
        ingest[op_id] = record

        noise_rule = erasure_record(
            "rule-synth-memory-1", "memory", "mem-desk-noise",
            "synthetic erasure request", BASE - 100,
        )
        erasures[erasure_key("memory", "mem-desk-noise")] = noise_rule
        source_rule = erasure_record(
            "rule-synth-source-1", "sourceFingerprint", "session:synth-alpha#99",
            "synthetic source erasure", BASE - 90,
        )
        erasures[erasure_key("sourceFingerprint", "session:synth-alpha#99")] = source_rule

        for schema in [
            facet_schema_record("furniture.desk", "color", "text", "public", "default", True, 1),
            facet_schema_record("furniture.desk", "color", "text", "internal", "default", True, 2),
            facet_schema_record("furniture.desk", "weight", "number", "internal", "default", True, 1, unit="kg"),
        ]:
            facets[facet_schema_key(schema["objectType"], schema["facetId"], schema["version"])] = schema

        if has_aliases:
            for name, facet, text, lang, kind, status, extra in [
                ("desk", "", "书桌", "zh-CN", "pref", "active", {}),
                ("desk", "color", "颜色", "zh-CN", "pref", "active", {}),
                ("desk", "color", "colour", "en", "alt", "active", {}),
            ]:
                rec = alias_record(
                    name, facet, text, lang, kind, status,
                    "session:synth-alpha#0", "synthetic extracted wording", BASE - 410, **extra,
                )
                aliases[alias_key(name, facet, lang, kind, rec["normalized"])] = rec
    else:
        # Boundary ledger: every table has a bounded or minimal sample.
        tags_max = [f"tag{index:02d}" + "x" * 27 for index in range(8)]
        ev_max = {"text": "e" * 4096, "capturedAt": 0}
        max_extra = {
            "tags": tags_max,
            "evidenceSnapshot": ev_max,
            "validFrom": 0,
            "validTo": 10,
            "observedAt": 0,
            "recordedAt": 0,
        }
        if has_object_type:
            max_extra["objectType"] = "furniture.desk"
        add_rev(revision_record(
            "rev-boundary-max-1", "mem-boundary-max", 1, "observation", "authoritative",
            {"type": "text", "text": "m" * 4096},
            "desk", "color", ["session:synth-boundary#0"],
            "boundary synthetic max text", 0, 0, **max_extra,
        ))
        # Boundary record deliberately omits v9/v12 optional fields (legacy media).
        add_rev(revision_record(
            "rev-boundary-minimal-1", "mem-boundary-minimal", 1, "observation", "authoritative",
            {"type": "text", "text": "minimal"},
            "desk", "gesture", ["session:synth-boundary#1"],
            "minimal legacy record", 5, 5,
        ))
        add_root("mem-boundary-max", 1, "rev-boundary-max-1", "active")
        add_root("mem-boundary-minimal", 1, "rev-boundary-minimal-1", "active")

        # Superseded chain: gen 2 head supersedes gen 1.
        add_rev(revision_record(
            "rev-boundary-superseded-1", "mem-boundary-superseded", 1, "observation", "inferred",
            {"type": "text", "text": "first synthetic value"},
            "desk", "state", ["session:synth-boundary#2"], "initial boundary value", 10, 10,
        ))
        add_rev(revision_record(
            "rev-boundary-superseded-2", "mem-boundary-superseded", 2, "observation", "inferred",
            {"type": "text", "text": "second synthetic value"},
            "desk", "state", ["session:synth-boundary#3"], "supersede boundary value", 20, 20,
            supersedesRevisionId="rev-boundary-superseded-1",
            relationType="supersede", relationRefs=["rev-boundary-superseded-1"],
        ))
        add_root("mem-boundary-superseded", 2, "rev-boundary-superseded-2", "superseded")

        add_rev(revision_record(
            "rev-boundary-retracted-1", "mem-boundary-retracted", 1, "observation", "inferred",
            {"type": "text", "text": "retracted synthetic value"},
            "desk", "state", ["session:synth-boundary#4"], "retracted boundary value", 30, 30,
        ))
        add_root("mem-boundary-retracted", 1, "rev-boundary-retracted-1", "retracted")

        add_rev(revision_record(
            "rev-boundary-deleted-1", "mem-boundary-deleted", 1, "observation", "authoritative",
            {"type": "text", "text": "deleted synthetic value"},
            "desk", "state", ["session:synth-boundary#5"], "deleted boundary value", 40, 40,
        ))
        add_root(
            "mem-boundary-deleted", 1, "rev-boundary-deleted-1", "deleted",
            erasureReceipt="receipt-synth-boundary-1",
        )

        add_rev(revision_record(
            "rev-boundary-expired-1", "mem-boundary-expired", 1, "observation", "inferred",
            {"type": "text", "text": "expired synthetic value"},
            "desk", "state", ["session:synth-boundary#6"], "expired boundary value", 50, 50,
            expiresAt=60,
        ))
        add_root("mem-boundary-expired", 1, "rev-boundary-expired-1", "active")

        # Record kinds covering stance / episodeRef / procedureRef boundaries.
        add_rev(revision_record(
            "rev-boundary-stance-1", "mem-boundary-stance", 1, "stance", "inferred",
            {"type": "enum", "value": "agree"},
            "desk", "stance", ["session:synth-boundary#7"], "boundary stance", 70, 70,
            knower={"knowerId": "observer-synth", "knowerType": "agent"},
            relationType="supplement", relationRefs=["rev-boundary-minimal-1"],
        ))
        add_root("mem-boundary-stance", 1, "rev-boundary-stance-1", "active")
        add_rev(revision_record(
            "rev-boundary-episode-1", "mem-boundary-episode", 1, "episodeRef", "inferred",
            {"type": "ref", "ref": "session:synth-boundary@0-2"},
            "desk", "episode", ["session:synth-boundary@0-2"], "boundary episode ref", 80, 80,
        ))
        add_root("mem-boundary-episode", 1, "rev-boundary-episode-1", "active")
        add_rev(revision_record(
            "rev-boundary-procedure-1", "mem-boundary-procedure", 1, "procedureRef", "inferred",
            {"type": "ref", "ref": "procedure:synth-check"},
            "desk", "procedure", ["session:synth-boundary#8"], "boundary procedure ref", 90, 90,
        ))
        add_root("mem-boundary-procedure", 1, "rev-boundary-procedure-1", "active")

        if has_review:
            review_extra = {"objectType": "furniture.desk"} if has_object_type else {}
            add_rev(revision_record(
                "rev-boundary-review-1", "mem-boundary-review", 1, "observation", "inferred",
                {"type": "text", "text": "boundary review root"},
                "desk", "review-note", ["session:synth-boundary#9"], "boundary review", 100, 100,
                **review_extra,
            ))
            add_root("mem-boundary-review", 1, "rev-boundary-review-1", "review")

        # Ingest boundary: source-only, max payload, max staged candidates, dedupe trace.
        op_id, rec = ingest_record(
            "session:synth-boundary#10", "extractor-v1", "source-only boundary record", "pending", 0,
        )
        ingest[op_id] = rec

        max_candidate = {
            "subjectId": "s" * 128,
            "facetId": "f" * 128,
            "body": "b" * 4096,
            "subjectLabel": "l" * 64,
            "facetLabel": "k" * 64,
            "lang": "zh-Hans-CN",
            "aliases": [("a" * 63) + str(index) for index in range(4)],
        }
        if has_object_type:
            max_candidate["objectType"] = "furniture.desk"
        op_id, rec = ingest_record(
            "session:synth-boundary#11", "extractor-v1", "max candidate boundary", "pending", 0,
            candidate=max_candidate,
        )
        ingest[op_id] = rec

        staged = []
        for index in range(8):
            staged.append({
                "subjectId": "desk",
                "facetId": f"staged-{index}",
                "body": f"synthetic staged candidate {index}",
            })
        op_id, rec = ingest_record(
            "session:synth-boundary#12", "extractor-v2", "max staged candidates boundary",
            "extracted", 1, candidates=staged, resultRevisionId="rev-boundary-minimal-1",
            dedupe={"canonicalMemoryId": "mem-desk-color", "at": 0},
        )
        ingest[op_id] = rec

        if has_object_type:
            legacy_candidate = {
                "subjectId": "desk",
                "facetId": "legacy-material",
                "body": "Legacy candidate without objectType stays default-visible.",
            }
            op_id, rec = ingest_record(
                "session:synth-boundary#13", "extractor-v1", "legacy candidate boundary",
                "pending", 0, candidate=legacy_candidate,
            )
            ingest[op_id] = rec

        empty_reason = erasure_record(
            "rule-synth-boundary-empty", "sourceFingerprint", "session:synth-boundary#99", "", 0,
        )
        erasures[erasure_key("sourceFingerprint", "session:synth-boundary#99")] = empty_reason
        max_reason = erasure_record(
            "rule-synth-boundary-max", "memory", "mem-boundary-deleted", "r" * 256, BASE,
        )
        erasures[erasure_key("memory", "mem-boundary-deleted")] = max_reason

        boundary_facets = [
            facet_schema_record(
                "furniture.desk", "visibility-probe", "enum", "sensitive", "probe", False, 1,
                unit="u" * 64,
            ),
            facet_schema_record(
                "furniture.desk", "legacy-facet", "boolean", "public", "default", True, 1,
            ),
        ]
        for schema in boundary_facets:
            facets[facet_schema_key(schema["objectType"], schema["facetId"], schema["version"])] = schema

        if has_aliases:
            boundary_aliases = [
                alias_record(
                    "desk", "", "Ｄｅｓｋ  Ｃｏｌｏｒ", "en-US", "hidden", "retired",
                    "session:synth-boundary#20", "retired boundary alias", BASE,
                    retired_at=BASE + 100,
                ),
                alias_record(
                    "desk", "color", "书桌", "zh-Hans-CN", "pref", "candidate",
                    "session:synth-boundary#21", "candidate boundary alias", BASE,
                ),
                alias_record(
                    "desk", "color", "a" * 256, "en", "alt", "active",
                    "session:synth-boundary#22", "max length boundary alias", BASE,
                ),
                alias_record(
                    "书桌", "color", "书桌 colour", "zh-CN", "translit", "active",
                    "session:synth-boundary#23", "translit boundary alias", BASE,
                ),
            ]
            for rec in boundary_aliases:
                aliases[alias_key(
                    rec["subjectKey"], rec["facetKey"], rec["lang"], rec["kind"], rec["normalized"],
                )] = rec

    doc = {
        "fixture": f"ledger-v{version}-{'boundary' if boundary else 'natural'}",
        "source": "synthetic",
        "domain": "dao_memory_store",
        "format": "logical-tables-v1",
        "domainVersion": version,
        "compatibleVersions": [11, 10, 9],
        "layout": "per-record",
        "tablePresence": {
            "roots": True,
            "revisions": True,
            "ingest": True,
            "erasure_rules": True,
            "facet_schemas": True,
            "aliases": has_aliases,
        },
        "note": (
            "Logical key-to-record dump. Physical per-record JSON segments are owned by "
            "the external @deepseek-ai/dsh-storage-domain package (not included in the handoff); "
            "record keys are computed exactly as memory-store.ts keySegment/rootKey/revisionKey/"
            "erasureKey/facetSchemaKey/aliasKey."
        ),
        "tables": {
            "roots": roots,
            "revisions": revisions,
            "ingest": ingest,
            "erasure_rules": erasures,
            "facet_schemas": facets,
            "aliases": aliases,
        },
    }
    return doc


def write_ledgers(w: FixtureWriter) -> None:
    for version in (9, 10, 11, 12):
        version_note = {
            9: "v9: evidenceSnapshot + tags on revisions; no alias table; no review status; no objectType",
            10: "v10: alias table added; existing tables keep v9 records; no review status; no objectType",
            11: "v11: review root status added; v10 media still readable; no objectType",
            12: "v12: optional objectType on revisions/candidates + facet-schema visibility projection; v9-v11 readable",
        }[version]
        w.json(
            f"ledger/ledger-v{version}-natural.json",
            ledger_document(version, False),
            category="ledger",
            kind="normal",
            schema=SCHEMA_LEDGER,
            version=f"domain v{version}",
            scenario=f"Normal six-table ledger. {version_note}",
            expected=(
                f"成功加载并读取：domain 版本 {version} 在 compatibleVersions 范围内；六表均按 schema 校验通过；"
                "read/readHistory/readObject/queryHot/scanRevisions/listReview(若 v11+)/listAliases(若 v10+) 可用；"
                "v9+ evidenceSnapshot/tags 原样保留；未重写旧记录。"
            ),
            outcome="成功",
        )
        w.json(
            f"ledger/ledger-v{version}-boundary.json",
            ledger_document(version, True),
            category="ledger",
            kind="boundary",
            schema=SCHEMA_LEDGER,
            version=f"domain v{version}",
            scenario=(
                f"Boundary six-table ledger. {version_note}; max tags=8/32 chars, text=4096, "
                "empty/256-char erasure reason, 8 staged candidates, 4 aliases, retired alias, "
                "superseded/retracted/deleted/expired roots, stance/episodeRef/procedureRef; "
                + ("aliases table empty." if version == 9 else "alias boundaries present.")
            ),
            expected=(
                "成功加载并读取：所有边界值都满足 schema 上限；validTo=10 与 expiresAt=60 的 revision 在固定当前时间不可见"
                "（queryHot/readObject 过滤）；deleted/retracted/superseded 根不进入 active 列表；"
                + ("v9 无 aliases 记录，读取为空。" if version == 9 else "v10+ 别名按 active/candidate/retired 生命周期过滤，retired 不参与匹配。")
                + (" v12 中无 objectType 的 legacy 记录保持默认可见。" if version == 12 else "")
            ),
            outcome="成功",
        )


# ---------------------------------------------------------------------------
# Erasure fixtures
# ---------------------------------------------------------------------------

SCHEMA_ERASURE = (
    "dao-memory-store/src/contracts.ts:338-344(erasureRuleSchema); "
    "memory-store.ts:190-192(erasureKey),304-307(erased),325-328(checkSourceErasure),"
    "981-995(applyErasure),1193-1245(purgeCommitted)"
)


def write_erasure(w: FixtureWriter) -> None:
    natural_rules = [
        erasure_record("rule-synth-erase-memory", "memory", "mem-hidden-synth",
                       "synthetic user erasure request", BASE - 200),
        erasure_record("rule-synth-erase-source", "sourceFingerprint", "session:synth-alpha#42",
                       "synthetic source erasure request", BASE - 190),
    ]
    w.json(
        "erasure/erasure-natural.json",
        {
            "fixture": "erasure-natural",
            "source": "synthetic",
            "table": "erasure_rules",
            "domainVersion": 12,
            "format": "ledger-table-dump-v1",
            "scope": SCOPE,
            "records": {
                erasure_key(r["targetType"], r["targetId"]): r for r in natural_rules
            },
            "scenario": (
                "memory rule hides mem-hidden-synth; sourceFingerprint rule hides ingest "
                "records of session:synth-alpha#42. No scope rule is present so other records stay readable."
            ),
            "expected": [
                {"operation": "read(scope, 'mem-hidden-synth')", "result": "拒绝，code=MEMORY_NOT_FOUND"},
                {"operation": "read(scope, 'mem-desk-color')", "result": "成功（未被擦除规则命中）"},
                {"operation": "checkSourceErasure(scope, 'session:synth-alpha#42')", "result": "命中 rule-synth-erase-source"},
            ],
        },
        category="erasure",
        kind="normal",
        schema=SCHEMA_ERASURE,
        version="domain v12",
        scenario="Normal memory/sourceFingerprint erasure rules; no scope-wide erasure.",
        expected=(
            "成功加载；checkErasure(scope,'mem-hidden-synth') 返回 memory 规则；"
            "read(scope,'mem-hidden-synth') 返回 {ok:false, code:'MEMORY_NOT_FOUND'}；"
            "checkSourceErasure 命中 sourceFingerprint 规则；其他 memory 仍可读。"
        ),
        outcome="成功",
    )

    boundary_rules = [
        erasure_record("rule-synth-erase-empty-reason", "memory", "mem-empty-reason", "", 0),
        erasure_record("rule-synth-erase-max-reason", "sourceFingerprint", "session:synth-boundary#88",
                       "r" * 256, BASE),
        erasure_record("rule-synth-erase-scope", "scope", SCOPE_SEGMENT,
                       "scope-wide synthetic erasure", BASE + 1),
    ]
    w.json(
        "erasure/erasure-boundary.json",
        {
            "fixture": "erasure-boundary",
            "source": "synthetic",
            "table": "erasure_rules",
            "domainVersion": 12,
            "format": "ledger-table-dump-v1",
            "scope": SCOPE,
            "records": {
                erasure_key(r["targetType"], r["targetId"]): r for r in boundary_rules
            },
            "scenario": (
                "reason empty (min) and 256 chars (max), createdAt 0, scope rule keyed by scopeSegment. "
                "Isolate this file so the scope rule does not hide normal fixtures."
            ),
            "expected": [
                {"operation": "checkErasure(scope, anyMemoryId)", "result": "命中 scope 规则（scope-wide 隐藏）"},
                {"operation": "read(scope, anyMemoryId)", "result": "拒绝，code=MEMORY_NOT_FOUND"},
                {"operation": "purgeCommitted(scope, memoryId)", "result": "仍可沿 head 链清除正文（擦除不阻止自己的 purge）"},
            ],
        },
        category="erasure",
        kind="boundary",
        schema=SCHEMA_ERASURE,
        version="domain v12",
        scenario="Empty/256-char reason, createdAt=0, scope rule keyed by scopeSegment.",
        expected=(
            "成功加载；scope 规则使该 scope 所有 read 返回 {ok:false, code:'MEMORY_NOT_FOUND'}；"
            "checkErasure/checkSourceErasure 均命中 scope 规则；purgeCommitted 仍可清除正文。"
        ),
        outcome="成功",
    )

    # Corrupted erasure files.
    valid_text = pretty_json({
        "fixture": "erasure-natural", "source": "synthetic", "table": "erasure_rules",
        "domainVersion": 12, "format": "ledger-table-dump-v1", "scope": SCOPE,
        "records": {erasure_key("memory", "mem-hidden-synth"): natural_rules[0]},
    })
    w.text(
        "corrupted/erasure/truncated.json", valid_text[: len(valid_text) // 2],
        category="erasure", kind="corrupt", schema=SCHEMA_ERASURE, version="domain v12",
        scenario="Truncated JSON media of a valid erasure table dump.",
        expected="拒绝：JSON 解析失败，domain 打开硬失败，不返回空表。",
        outcome="拒绝",
        error="JSON 语法错误（whitespace/EOF；storage-domain 打开时拒绝，非 MemoryErrorCode，交接包未含 storage-domain 错误码定义）",
    )
    w.text(
        "corrupted/erasure/invalid-json.json", '{"table":"erasure_rules","records": }',
        category="erasure", kind="corrupt", schema=SCHEMA_ERASURE, version="domain v12",
        scenario="Syntactically invalid JSON token.",
        expected="拒绝：JSON 解析失败，domain 打开硬失败。",
        outcome="拒绝",
        error="JSON 语法错误（storage-domain 打开时拒绝；非 MemoryErrorCode）",
    )
    w.json(
        "corrupted/erasure/out-of-range.json",
        {
            "fixture": "erasure-out-of-range", "source": "synthetic", "table": "erasure_rules",
            "domainVersion": 12, "format": "ledger-table-dump-v1", "scope": SCOPE,
            "records": {
                erasure_key("session", "x"): erasure_record("r-invalid-type", "session", "x", "x", 1),
                erasure_key("memory", "m"): erasure_record("r-too-long", "memory", "m", "r" * 257, -1),
            },
        },
        category="erasure", kind="corrupt", schema=SCHEMA_ERASURE, version="domain v12",
        scenario="Out-of-range fields: targetType 'session' outside enum, reason 257 > 256, createdAt -1 < 0.",
        expected="拒绝：记录不满足 erasureRuleSchema（枚举/长度/非负整数边界），domain 打开硬失败，整份介质不可用。",
        outcome="拒绝",
        error="zod/schema 校验失败（storage-domain 打开拒绝；非 MemoryErrorCode）；不得静默跳过该规则",
    )


# ---------------------------------------------------------------------------
# Outbox fixtures
# ---------------------------------------------------------------------------

SCHEMA_OUTBOX = (
    "dao-memory-store/src/contracts.ts:283-335(ingestStatus/ingestCandidateSchema/ingestRecordSchema); "
    "memory-store.ts:764-1026(enqueue/lease/extract/stage/settle/complete/recordDedupe/fail/reconcile)"
)


def write_outbox(w: FixtureWriter) -> None:
    natural_specs = [
        ("session:synth-alpha#20", "extractor-v1", "pending synthetic candidate", "pending", 0,
         {"candidate": {"subjectId": "desk", "facetId": "material",
                        "body": "Synthetic pending candidate.", "subjectLabel": "Desk",
                        "facetLabel": "Material", "lang": "en", "aliases": ["desk material"]}}),
        ("session:synth-alpha#21", "extractor-v1", "leased synthetic candidate", "leased", 1,
         {"leaseUntil": BASE + 60_000}),
        ("session:synth-alpha#22", "extractor-v1", "extracted synthetic candidate", "extracted", 1,
         {"resultRevisionId": "rev-desk-color-1"}),
        ("session:synth-alpha#23", "extractor-v1", "committed synthetic candidate", "committed", 1,
         {"resultRevisionId": "rev-desk-color-1", "leaseUntil": BASE}),
    ]
    natural_records = {}
    for source_ref, extractor, reason, status, attempt, extra in natural_specs:
        op_id, rec = ingest_record(source_ref, extractor, reason, status, attempt, **extra)
        natural_records[op_id] = rec
    w.json(
        "outbox/outbox-natural.json",
        {
            "fixture": "outbox-natural", "source": "synthetic", "table": "ingest",
            "domainVersion": 12, "format": "ledger-table-dump-v1", "scope": SCOPE,
            "records": natural_records,
            "scenario": "Normal outbox rows for pending/leased/extracted/committed states; operationId follows sha256(scope|sourceRef|extractorVersion).",
            "expected": [
                {"operation": "listIngest(tenantId, 'session:synth-alpha#', 10)", "result": "返回 4 条（插入顺序）"},
                {"operation": "lease(now, leaseMs)", "result": "只租约 pending 或到期 leased 记录；attempt 递增"},
                {"operation": "complete/recordDedupe", "result": "提交记录幂等返回自身"},
            ],
        },
        category="outbox", kind="normal", schema=SCHEMA_OUTBOX, version="domain v12",
        scenario="Normal pending/leased/extracted/committed outbox rows.",
        expected=(
            "成功加载；listIngest 按 tenantId+sourceRef 前缀返回；lease 命中 pending 且 attempt+1；"
            "extracted/committed 记录按契约被 reconcile/complete 识别。"
        ),
        outcome="成功",
    )

    boundary_records = {}
    max_body_candidate = {
        "subjectId": "desk",
        "facetId": "material",
        "body": "b" * 4096,
        "subjectLabel": "l" * 64,
        "facetLabel": "k" * 64,
        "lang": "zh-Hans-CN",
        "aliases": [("a" * 63) + str(i) for i in range(4)],
        "objectType": "furniture.desk",
    }
    specs = [
        ("session:synth-beta#30", "extractor-v1", "candidate status boundary", "candidate", 2,
         {"candidate": max_body_candidate}),
        ("session:synth-beta#31", "extractor-v1", "review status boundary", "review", 0,
         {"candidate": {"subjectId": "desk", "facetId": "review-note", "body": "Review payload."}}),
        ("session:synth-beta#32", "extractor-v1", "retry wait boundary", "retry_wait", 1,
         {"nextAttemptAt": BASE + 1000, "error": "e" * 512}),
        ("session:synth-beta#33", "extractor-v1", "dead lettered boundary", "dead_lettered", 3,
         {"error": "e" * 512, "nextAttemptAt": 0}),
    ]
    for source_ref, extractor, reason, status, attempt, extra in specs:
        op_id, rec = ingest_record(source_ref, extractor, reason, status, attempt, **extra)
        boundary_records[op_id] = rec

    staged = [{"subjectId": "desk", "facetId": f"f{i}", "body": f"staged {i}"} for i in range(8)]
    op_id, rec = ingest_record(
        "session:synth-beta#34", "extractor-v2", "max staged candidates boundary", "extracted", 1,
        candidates=staged, resultRevisionId="rev-desk-derived-1",
        dedupe={"canonicalMemoryId": "mem-desk-color", "at": 0},
    )
    boundary_records[op_id] = rec
    op_id, rec = ingest_record(
        "session:synth-beta#35", "extractor-v1", "source only boundary", "pending", 0,
    )
    boundary_records[op_id] = rec
    op_id, rec = ingest_record(
        "session:synth-beta#36", "extractor-v1", "lease expired boundary", "leased", 3,
        leaseUntil=0, candidate={"subjectId": "desk", "facetId": "state", "body": "Expired lease."},
    )
    boundary_records[op_id] = rec

    w.json(
        "outbox/outbox-boundary.json",
        {
            "fixture": "outbox-boundary", "source": "synthetic", "table": "ingest",
            "domainVersion": 12, "format": "ledger-table-dump-v1", "scope": SCOPE,
            "records": boundary_records,
            "scenario": (
                "Boundary outbox: candidate/review/retry_wait/dead_lettered states, leaseUntil=0 expired lease, "
                "body=4096, labels=64, aliases=4, candidates=8, error=512, dedupe trace, source-only record."
            ),
            "expected": [
                {"operation": "listDedupe(tenantId, 10)", "result": "返回带 dedupe 的 1 条记录"},
                {"operation": "lease(0, 1000)", "result": "leaseUntil=0 的 leased 记录可被回收；attempt 递增"},
                {"operation": "fail(op, error, now)", "result": "attempt>=maxAttempts 时进入 dead_lettered，否则 retry_wait 并写入 nextAttemptAt"},
            ],
        },
        category="outbox", kind="boundary", schema=SCHEMA_OUTBOX, version="domain v12",
        scenario="All remaining outbox states, expired lease, max candidate/candidates/aliases/error bounds, dedupe trace, source-only record.",
        expected=(
            "成功加载；listDedupe 命中带 dedupe 的记录；lease(0,..) 回收过期 leased 记录；"
            "fail 依据 attempt/maxAttempts 决定 retry_wait 或 dead_lettered。"
        ),
        outcome="成功",
    )

    valid_text = pretty_json({
        "fixture": "outbox-natural", "source": "synthetic", "table": "ingest",
        "domainVersion": 12, "format": "ledger-table-dump-v1", "scope": SCOPE,
        "records": natural_records,
    })
    w.text(
        "corrupted/outbox/truncated.json", valid_text[: len(valid_text) // 2],
        category="outbox", kind="corrupt", schema=SCHEMA_OUTBOX, version="domain v12",
        scenario="Truncated JSON media of a valid outbox dump.",
        expected="拒绝：JSON 解析失败，domain 打开硬失败，不返回空 outbox。",
        outcome="拒绝",
        error="JSON 语法错误（storage-domain 打开拒绝；非 MemoryErrorCode）",
    )
    w.text(
        "corrupted/outbox/invalid-json.json", '{"table":"ingest","records": }',
        category="outbox", kind="corrupt", schema=SCHEMA_OUTBOX, version="domain v12",
        scenario="Syntactically invalid JSON token.",
        expected="拒绝：JSON 解析失败，domain 打开硬失败。",
        outcome="拒绝",
        error="JSON 语法错误（storage-domain 打开拒绝；非 MemoryErrorCode）",
    )
    bad_aliases = [f"a{i}" for i in range(5)]
    bad_staged = [{"subjectId": "desk", "facetId": f"f{i}", "body": "x"} for i in range(9)]
    bad_records = {}
    op_id, rec = ingest_record(
        "session:synth-bad#40", "extractor-v1", "bad outbox row", "bogus", -1,
        candidate={
            "subjectId": "desk", "facetId": "color", "body": "b" * 4097,
            "aliases": bad_aliases, "lang": "x" * 36,
        },
        candidates=bad_staged,
        error="e" * 513,
        dedupe={"canonicalMemoryId": "", "at": -1},
    )
    bad_records[op_id] = rec
    w.json(
        "corrupted/outbox/out-of-range.json",
        {
            "fixture": "outbox-out-of-range", "source": "synthetic", "table": "ingest",
            "domainVersion": 12, "format": "ledger-table-dump-v1", "scope": SCOPE,
            "records": bad_records,
        },
        category="outbox", kind="corrupt", schema=SCHEMA_OUTBOX, version="domain v12",
        scenario=(
            "Out-of-range fields: status 'bogus', attempt -1, candidate.body 4097, aliases 5, "
            "lang 36, candidates 9, error 513, dedupe.canonicalMemoryId '', dedupe.at -1."
        ),
        expected="拒绝：记录不满足 ingestRecordSchema/ingestCandidateSchema，domain 打开硬失败，整份 outbox 不可读。",
        outcome="拒绝",
        error="zod/schema 校验失败（storage-domain 打开拒绝；非 MemoryErrorCode）；不得部分读取或丢弃非法行",
    )


# ---------------------------------------------------------------------------
# Vector index and alias-vector fixtures
# ---------------------------------------------------------------------------

SCHEMA_VECTOR = (
    "dao-memory/src/vector-index.ts:18-38(file v2),93-200(load/search),61-73(cosine); "
    "vector-index-file.ts:17-23(read),30-33(record),49-96(VectorFileIndex),106-115(matchesVectorSpace)"
)
SCHEMA_ALIAS_VECTOR = (
    "dao-memory/src/alias-vector-index.ts:22-40(file v1),66-154(load/get/put/remove); "
    "vector-index-file.ts:106-115(matchesVectorSpace)"
)


def synthetic_vector(length: int) -> list[float]:
    return [round(RNG.uniform(-1.0, 1.0), 6) for _ in range(length)]


def write_vectors(w: FixtureWriter) -> None:
    scope_key_value = scope_key()
    # Revision vector index, current v2.
    natural_v2 = {
        "version": 2,
        "model": "synthetic-embed-small",
        "dimensions": 4,
        "entries": [
            {
                "scopeKey": scope_key_value, "memoryId": "mem-desk-color",
                "revisionId": "rev-desk-color-1", "vector": synthetic_vector(4),
            },
            {
                "scopeKey": scope_key_value, "memoryId": "mem-desk-weight",
                "revisionId": "rev-desk-weight-1", "vector": synthetic_vector(4),
            },
            {
                "scopeKey": scope_key_value, "memoryId": "mem-desk-score",
                "revisionId": "rev-desk-score-1", "vector": synthetic_vector(4),
            },
        ],
    }
    w.json(
        "vector-index/vector-index-natural.json", natural_v2, style="compact",
        category="vector-index", kind="normal", schema=SCHEMA_VECTOR,
        version="file v2", scenario="Current v2 vector file in matching model+dimensions space.",
        expected=(
            "成功加载：size=3；get(scope,'rev-desk-color-1') 返回对应 4 维向量；"
            "search(scope, query, limit) 按余弦相似度降序返回同 scope 命中。"
        ),
        outcome="成功",
    )

    boundary_v2 = {
        "version": 2,
        "model": "synthetic-embed-small",
        "dimensions": None,
        "entries": [
            {
                "scopeKey": scope_key_value, "memoryId": "mem-boundary",
                "revisionId": "rev-boundary-1", "vector": [0.5],
            },
            {
                "scopeKey": scope_key_value, "memoryId": "mem-boundary",
                "revisionId": "rev-boundary-2", "vector": synthetic_vector(7),
            },
        ],
    }
    w.json(
        "vector-index/vector-index-boundary.json", boundary_v2, style="compact",
        category="vector-index", kind="boundary", schema=SCHEMA_VECTOR,
        version="file v2",
        scenario="dimensions=null (no declared length); vectors of different non-empty lengths accepted.",
        expected=(
            "成功加载：使用未声明维度的 VectorIndex(path, model) 时 size=2，两条均保留；"
            "若实例声明了维度（如 4），header declared(null)!=4 则整份文件被忽略、size=0；"
            "search 仍只匹配与 query 等长的向量。"
        ),
        outcome="成功",
    )

    legacy_v1 = {
        "version": 1,
        "entries": [
            {
                "scopeKey": scope_key_value, "memoryId": "mem-desk-color",
                "revisionId": "rev-desk-color-1", "model": "synthetic-embed-small",
                "dimensions": 4, "vector": synthetic_vector(4),
            },
            {
                "scopeKey": scope_key_value, "memoryId": "mem-other-model",
                "revisionId": "rev-other-1", "model": "other-model",
                "dimensions": 4, "vector": synthetic_vector(4),
            },
            {
                "scopeKey": scope_key_value, "memoryId": "mem-wrong-dims",
                "revisionId": "rev-wrong-dims", "model": "synthetic-embed-small",
                "dimensions": 3, "vector": synthetic_vector(3),
            },
        ],
    }
    w.json(
        "vector-index/vector-index-legacy-v1.json", legacy_v1, style="compact",
        category="vector-index", kind="boundary", schema=SCHEMA_VECTOR,
        version="file v1 (legacy)",
        scenario="Pre-header v1 entries with per-entry model/dimensions; only same space kept.",
        expected=(
            "成功加载（兼容读取）：匹配实例 model+dimensions 的条目保留（本文件 1 条），"
            "其他模型或维度条目丢弃；下次写入时升级保存为 version 2 格式。"
        ),
        outcome="成功",
    )

    # Alias vector index.
    natural_alias = {
        "version": 1,
        "model": "synthetic-embed-small",
        "dimensions": 4,
        "entries": [
            {"scopeKey": scope_key_value, "aliasText": "颜色", "vector": synthetic_vector(4)},
            {"scopeKey": scope_key_value, "aliasText": "colour", "vector": synthetic_vector(4)},
            {"scopeKey": scope_key_value, "aliasText": "desk color", "vector": synthetic_vector(4)},
        ],
    }
    w.json(
        "alias-vector/alias-vector-natural.json", natural_alias, style="compact",
        category="alias-vector", kind="normal", schema=SCHEMA_ALIAS_VECTOR,
        version="file v1", scenario="Current v1 alias vector cache in one scope partition.",
        expected=(
            "成功加载：size=3；get(scope,'颜色')/get(scope,'colour') 返回 4 维向量；"
            "remove 后 size 减少并重写文件；put 超过 capacity 时先淘汰最旧条目。"
        ),
        outcome="成功",
    )

    boundary_alias = {
        "version": 1,
        "model": "synthetic-embed-small",
        "dimensions": None,
        "entries": [
            {"scopeKey": scope_key_value, "aliasText": "书桌", "vector": [1.0]},
            {"scopeKey": scope_key_value, "aliasText": "desk", "vector": synthetic_vector(3)},
            {"scopeKey": scope_key_value, "aliasText": "", "vector": [0.0, 0.0]},
        ],
    }
    w.json(
        "alias-vector/alias-vector-boundary.json", boundary_alias, style="compact",
        category="alias-vector", kind="boundary", schema=SCHEMA_ALIAS_VECTOR,
        version="file v1",
        scenario="dimensions=null; mixed non-empty vector lengths; empty aliasText string is accepted by loader string check.",
        expected=(
            "成功加载：使用未声明维度的实例时 size=3，向量长度可为 1/3/2；"
            "若实例声明维度，header null 不匹配则整份忽略、size=0；空 aliasText 条目按 loader 规则仅要求 string，保留但不参与正常别名匹配。"
        ),
        outcome="成功",
    )

    # Corrupted vector fixtures.
    valid_vec_text = compact_json(natural_v2)
    w.text(
        "corrupted/vector-index/truncated.json", valid_vec_text[: len(valid_vec_text) // 2],
        category="vector-index", kind="corrupt", schema=SCHEMA_VECTOR, version="file v2",
        scenario="Truncated JSON text of a valid v2 vector file.",
        expected="成功（降级为空索引）：readVectorJsonFile 捕获 JSON 错误返回 undefined；size=0 且不抛错；文件保留，下次写入替换。",
        outcome="成功（容忍为空）",
        error="无抛出错误；JSON.parse 失败被 readVectorJsonFile 吞掉，按空索引处理（不重写原文件）",
    )
    w.text(
        "corrupted/vector-index/invalid-json.json", "not json",
        category="vector-index", kind="corrupt", schema=SCHEMA_VECTOR, version="file v2",
        scenario="Syntactically invalid JSON token.",
        expected="成功（降级为空索引）：size=0，不抛错，不重写文件。",
        outcome="成功（容忍为空）",
        error="无抛出错误；JSON.parse 失败被吞掉，按空索引处理",
    )
    w.text(
        "corrupted/vector-index/version-error.json", '{"version":3}',
        category="vector-index", kind="corrupt", schema=SCHEMA_VECTOR, version="file v3 (unsupported)",
        scenario="Unsupported file version 3.",
        expected="成功（降级为空索引）：loadRecord 只处理 version 1/2，version 3 被忽略，size=0，不抛错。",
        outcome="成功（容忍为空）",
        error="无抛出错误；未知版本被忽略（下次写入覆盖为 v2）",
    )
    w.json(
        "corrupted/vector-index/header-mismatch.json",
        {
            "version": 2,
            "model": "other-model",
            "dimensions": 2,
            "entries": [{
                "scopeKey": scope_key_value, "memoryId": "mem-desk-color",
                "revisionId": "rev-desk-color-1", "vector": [1.0, 0.0],
            }],
        },
        style="compact",
        category="vector-index", kind="corrupt", schema=SCHEMA_VECTOR, version="file v2",
        scenario="Valid v2 file whose header names another model (foreign vector space).",
        expected="成功（降级为空索引）：matchesVectorSpace 为 false，整份不读，size=0；文件保留直到下次写入。",
        outcome="成功（容忍为空）",
        error="无抛出错误；vector space 不匹配按空索引处理",
    )
    w.json(
        "corrupted/vector-index/out-of-range-entries.json",
        {
            "version": 2,
            "model": "synthetic-embed-small",
            "dimensions": 2,
            "entries": [
                None,
                {"scopeKey": "x", "memoryId": "m", "revisionId": 3, "vector": [1, 0]},
                {"scopeKey": scope_key_value, "memoryId": "m", "revisionId": "r-bad-vec",
                 "vector": "bad"},
                {"scopeKey": scope_key_value, "memoryId": "m", "revisionId": "r-short",
                 "vector": [1]},
                {"scopeKey": scope_key_value, "memoryId": "m", "revisionId": "r-valid-1",
                 "vector": [1, 0]},
                {"scopeKey": scope_key_value, "memoryId": "m", "revisionId": "r-valid-2",
                 "vector": [0, 1]},
            ],
        },
        style="compact",
        category="vector-index", kind="corrupt", schema=SCHEMA_VECTOR, version="file v2",
        scenario="Out-of-range entry fields: null entry, non-string revisionId, non-array vector, wrong vector length.",
        expected="成功（部分加载）：跳过非法条目，仅加载 2 条合法向量，size=2；不抛错、不重写文件。",
        outcome="成功（部分接受）",
        error="无抛出错误；非法条目逐条跳过，合法条目保留",
    )

    # Corrupted alias-vector fixtures.
    valid_alias_text = compact_json(natural_alias)
    w.text(
        "corrupted/alias-vector/truncated.json", valid_alias_text[: len(valid_alias_text) // 2],
        category="alias-vector", kind="corrupt", schema=SCHEMA_ALIAS_VECTOR, version="file v1",
        scenario="Truncated JSON text of a valid alias-vector file.",
        expected="成功（降级为空缓存）：size=0，不抛错，文件保留至下次写入。",
        outcome="成功（容忍为空）",
        error="无抛出错误；JSON.parse 失败被吞掉，按空缓存处理",
    )
    w.text(
        "corrupted/alias-vector/invalid-json.json", "not json",
        category="alias-vector", kind="corrupt", schema=SCHEMA_ALIAS_VECTOR, version="file v1",
        scenario="Syntactically invalid JSON token.",
        expected="成功（降级为空缓存）：size=0，不抛错。",
        outcome="成功（容忍为空）",
        error="无抛出错误；JSON.parse 失败被吞掉，按空缓存处理",
    )
    w.json(
        "corrupted/alias-vector/version-error.json",
        {"version": 9, "model": "synthetic-embed-small", "dimensions": 4, "entries": []},
        style="compact",
        category="alias-vector", kind="corrupt", schema=SCHEMA_ALIAS_VECTOR, version="file v9 (unsupported)",
        scenario="Unsupported alias-vector file version 9.",
        expected="成功（降级为空缓存）：loadRecord 要求 version==1，size=0，不抛错。",
        outcome="成功（容忍为空）",
        error="无抛出错误；未知版本被忽略（下次写入覆盖为 v1）",
    )
    w.json(
        "corrupted/alias-vector/header-mismatch.json",
        {
            "version": 1, "model": "synthetic-embed-small", "dimensions": 6,
            "entries": [{"scopeKey": scope_key_value, "aliasText": "desk", "vector": synthetic_vector(6)}],
        },
        style="compact",
        category="alias-vector", kind="corrupt", schema=SCHEMA_ALIAS_VECTOR, version="file v1",
        scenario="Valid file whose header dimensions (6) does not match the configured space (4).",
        expected="成功（降级为空缓存）：matchesVectorSpace 失败，size=0；文件保留至下次写入。",
        outcome="成功（容忍为空）",
        error="无抛出错误；vector space 不匹配按空缓存处理",
    )
    w.json(
        "corrupted/alias-vector/out-of-range-entries.json",
        {
            "version": 1, "model": "synthetic-embed-small", "dimensions": 2,
            "entries": [
                "garbage",
                {"scopeKey": scope_key_value, "aliasText": "no-vector", "vector": "nope"},
                {"scopeKey": scope_key_value, "aliasText": "short", "vector": [1]},
                {"scopeKey": scope_key_value, "aliasText": "valid-1", "vector": [1, 0]},
                {"scopeKey": scope_key_value, "aliasText": "valid-2", "vector": [0, 1]},
            ],
        },
        style="compact",
        category="alias-vector", kind="corrupt", schema=SCHEMA_ALIAS_VECTOR, version="file v1",
        scenario="Malformed entries skipped: string entry, non-array vector, wrong vector length.",
        expected="成功（部分加载）：仅合法条目进入缓存，size=2；不抛错、不重写文件。",
        outcome="成功（部分接受）",
        error="无抛出错误；非法条目逐条跳过，合法条目保留",
    )


# ---------------------------------------------------------------------------
# Usage counter fixtures
# ---------------------------------------------------------------------------

SCHEMA_USAGE = "dao-memory/src/usage-counter.ts:23-27(UsageFile),44-148(load/save/get/bump; 107-129 tolerant load)"


def write_usage_counter(w: FixtureWriter) -> None:
    natural = {
        "version": 1,
        "scopes": {
            scope_key(): {"desk\u0000color": 4, "desk\u0000weight": 2},
        },
    }
    w.json(
        "usage-counter/usage-counter-natural.json", natural, style="compact",
        category="usage-counter", kind="normal", schema=SCHEMA_USAGE,
        version="file v1", scenario="Per-scope facet expansion counts used only as wake tie-break.",
        expected="成功加载：size=2；get(scope,'desk','color')=4，get(scope,'desk','weight')=2；其他 facet 返回 0。",
        outcome="成功",
    )
    boundary = {
        "version": 1,
        "scopes": {
            scope_key(): {"desk\u0000color": 1},
            compact_json(["tenant-synth-002", WORKSPACE, OWNER]): {"desk\u0000color": 9},
        },
    }
    w.json(
        "usage-counter/usage-counter-boundary.json", boundary, style="compact",
        category="usage-counter", kind="boundary", schema=SCHEMA_USAGE,
        version="file v1",
        scenario="Two scope partitions with same subject/facet and minimum positive count 1.",
        expected="成功加载：size=2；两个 scope 各自读取独立计数，互不串扰。",
        outcome="成功",
    )

    valid_text = compact_json(natural)
    w.text(
        "corrupted/usage-counter/truncated.json", valid_text[: len(valid_text) // 2],
        category="usage-counter", kind="corrupt", schema=SCHEMA_USAGE, version="file v1",
        scenario="Truncated JSON text of a valid usage-counter file.",
        expected="成功（降级为空计数）：构造函数捕获解析错误，size=0，不抛错；下次 bump 重写文件。",
        outcome="成功（容忍为空）",
        error="无抛出错误；损坏文件读取为空计数（可观测 size=0）",
    )
    w.text(
        "corrupted/usage-counter/invalid-json.json", "not json",
        category="usage-counter", kind="corrupt", schema=SCHEMA_USAGE, version="file v1",
        scenario="Syntactically invalid JSON token.",
        expected="成功（降级为空计数）：size=0，不抛错。",
        outcome="成功（容忍为空）",
        error="无抛出错误；损坏文件读取为空计数",
    )
    w.json(
        "corrupted/usage-counter/version-error.json",
        {"version": 2, "scopes": {scope_key(): {"desk\u0000color": 3}}},
        style="compact",
        category="usage-counter", kind="corrupt", schema=SCHEMA_USAGE, version="file v2 (foreign)",
        scenario="Unsupported version 2 file with otherwise valid counts.",
        expected="成功（降级为空计数）：load 只接受 version==1，size=0，不抛错；旧文件保留至下次写入。",
        outcome="成功（容忍为空）",
        error="无抛出错误；未知版本读取为空计数",
    )
    w.json(
        "corrupted/usage-counter/out-of-range-counts.json",
        {
            "version": 1,
            "scopes": {
                scope_key(): {
                    "desk\u0000color": 3,
                    "desk\u0000string": "x",
                    "desk\u0000zero": 0,
                    "desk\u0000negative": -2,
                },
                "broken-partition": 5,
            },
        },
        style="compact",
        category="usage-counter", kind="corrupt", schema=SCHEMA_USAGE, version="file v1",
        scenario="Out-of-range counts: string, zero, negative values and non-object partition.",
        expected="成功（部分加载）：仅保留正整数计数，size=1；get('desk','color')=3，其余返回 0；不抛错。",
        outcome="成功（部分接受）",
        error="无抛出错误；非法计数与分区被逐项跳过",
    )


# ---------------------------------------------------------------------------
# Cold SQLite fixtures
# ---------------------------------------------------------------------------

SCHEMA_COLD = (
    "dao-memory-cold/src/contracts.ts:12-25(scope/docType/rootStatus),38-89(coldDocument),127-191(parseColdDocument),"
    "194-233(coldReview/coldState); sqlite-store.ts:28-33(SCHEMA),113-162(decode/decodeDocument),203-353(open/faces); "
    "errors.ts:10-15(codes); service.ts:230-240(open failure mapping),315-355(open)"
)


def cold_document_memory(
    revision_id: str,
    memory_id: str,
    *,
    text: str = "desk.color The synthetic desk is black. 颜色 observed",
    generation: int = 2,
    recorded_at: int = BASE - 400,
    root_status: str = "active",
    subject_id: str = "desk",
    facet_id: str = "color",
    object_type: str | None = "furniture.desk",
    observed_at: int = BASE - 500,
    source_refs: list[str] | None = None,
    relation_refs: list[str] | None = None,
    minimal: bool = False,
) -> dict:
    doc = {
        "docKey": f"mem:{revision_id}",
        "docType": "memory",
        "tenantId": TENANT,
        "workspaceId": WORKSPACE,
        "ownerId": OWNER,
        "text": text,
        "termsVersion": 1,
        "generation": generation,
        "recordedAt": recorded_at,
    }
    if not minimal:
        doc.update({
            "memoryId": memory_id,
            "revisionId": revision_id,
            "rootStatus": root_status,
            "kind": "observation",
            "authority": "authoritative",
            "subjectId": subject_id,
            "facetId": facet_id,
            "observedAt": observed_at,
            "sourceRefs": source_refs if source_refs is not None else ["session:synth-alpha#0"],
        })
        if object_type is not None:
            doc["objectType"] = object_type
        if relation_refs is not None:
            doc["relationRefs"] = relation_refs
    return doc


def cold_document_session(
    session_id: str,
    seq: int,
    *,
    text: str,
    event_type: str = "user/message",
    event_time: int = BASE - 450,
    memory_refs: list[str] | None = None,
    generation: int = 2,
) -> dict:
    return {
        "docKey": f"evt:{session_id}:{seq}",
        "docType": "session",
        "tenantId": TENANT,
        "workspaceId": WORKSPACE,
        "ownerId": OWNER,
        "text": text,
        "termsVersion": 1,
        "generation": generation,
        "recordedAt": event_time,
        "sessionId": session_id,
        "seq": seq,
        "eventType": event_type,
        "eventTime": event_time,
        "contentHash": sha256_text(text),
        "memoryRefs": memory_refs if memory_refs is not None else ["mem:rev-desk-color-1"],
    }


def cold_review(
    review_id: str,
    doc_key: str,
    state: str,
    *,
    score: float = 0.8,
    created_at: int = BASE - 300,
    claimed_at: int | None = None,
    attempt: int = 1,
    error: str | None = None,
) -> dict:
    review = {
        "reviewId": review_id,
        "docKey": doc_key,
        "score": score,
        "state": state,
        "createdAt": created_at,
        "attempt": attempt,
    }
    if claimed_at is not None:
        review["claimedAt"] = claimed_at
    if error is not None:
        review["error"] = error
    return review


def cold_state(
    *,
    last_recorded_at: int,
    last_revision_id: str | None,
    generation: int,
    built_at: int,
    doc_count: int,
    last_reconcile_at: int,
) -> dict:
    state = {
        "id": "singleton",
        "lastRecordedAt": last_recorded_at,
    }
    if last_revision_id is not None:
        state["lastRevisionId"] = last_revision_id
    state.update({
        "generation": generation,
        "builtAt": built_at,
        "docCount": doc_count,
        "lastReconcileAt": last_reconcile_at,
    })
    return state


def create_cold_db(path: Path, documents: list[tuple[str, object]], reviews: list[tuple[str, object]],
                   state: dict | None, *, set_user_version: int | None = None) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(str(path))
    try:
        conn.executescript(
            "CREATE TABLE IF NOT EXISTS documents (key TEXT PRIMARY KEY, value TEXT NOT NULL);"
            "CREATE TABLE IF NOT EXISTS reviews (key TEXT PRIMARY KEY, value TEXT NOT NULL);"
            "CREATE TABLE IF NOT EXISTS state (key TEXT PRIMARY KEY, value TEXT NOT NULL);"
        )
        for key, value in documents:
            conn.execute("INSERT INTO documents (key, value) VALUES (?, ?)",
                         (key, value if isinstance(value, str) else compact_json(value)))
        for key, value in reviews:
            conn.execute("INSERT INTO reviews (key, value) VALUES (?, ?)",
                         (key, value if isinstance(value, str) else compact_json(value)))
        if state is not None:
            conn.execute("INSERT INTO state (key, value) VALUES (?, ?)",
                         ("singleton", state if isinstance(state, str) else compact_json(state)))
        if set_user_version is not None:
            conn.execute(f"PRAGMA user_version = {int(set_user_version)}")
        conn.commit()
    finally:
        conn.close()


def write_cold(w: FixtureWriter) -> None:
    natural_docs = [
        (doc["docKey"], doc) for doc in [
            cold_document_memory(
                "rev-desk-color-1", "mem-desk-color", generation=2, recorded_at=BASE - 400,
                relation_refs=["rev-desk-color-0"],
            ),
            cold_document_session(
                "session-synth-alpha", 0,
                text="Synthetic user message: the desk is black.",
                memory_refs=["mem:rev-desk-color-1"],
            ),
        ]
    ]
    natural_reviews = [
        (rev["reviewId"], rev) for rev in [
            cold_review("review-pending-1", "mem:rev-desk-color-1", "pending", score=0.9),
            cold_review("review-claimed-1", "evt:session-synth-alpha:0", "claimed",
                        score=0.7, claimed_at=BASE - 200, attempt=1),
        ]
    ]
    natural_state = cold_state(
        last_recorded_at=BASE - 400, last_revision_id="rev-desk-color-1", generation=3,
        built_at=BASE - 100, doc_count=2, last_reconcile_at=BASE - 90,
    )
    create_cold_db(w.root / "cold/cold-natural.sqlite", natural_docs, natural_reviews, natural_state)
    w._meta(
        "cold/cold-natural.sqlite", "cold", "normal", SCHEMA_COLD, "3 tables (no format version field)",
        "Normal cold SQLite: 1 memory doc + 1 session doc; pending/claimed review rows; singleton watermark with composite cursor.",
        "成功打开：documents 加载并进入 BM25 索引（docCount=2），state.generation=3，"
        "watermark=(BASE-400, rev-desk-color-1)；reviews.get/entries 分别返回 pending/claimed 记录且校验通过；"
        "search 仅返回同 scope 文档；Session 文档 contentHash 为合成摘要，无 sessionQuery 时命中 evidence=unavailable，"
        "宿主提供对应事件并按 canonical JSON 重算一致时才是 verified。",
        "成功",
    )

    long_text = "s" * 512
    boundary_docs = [
        (doc["docKey"], doc) for doc in [
            cold_document_memory(
                "rev-boundary-minimal", "mem-boundary", text="", generation=0, recorded_at=0,
                minimal=True,
            ),
            cold_document_memory(
                "rev-boundary-review", "mem-boundary-review", text=long_text, generation=0,
                recorded_at=0, root_status="review", object_type=None,
                source_refs=[], relation_refs=[],
            ),
            cold_document_session(
                "session-synth-beta", 0, text="", event_time=0, memory_refs=[], generation=0,
            ),
        ]
    ]
    boundary_reviews = [
        (rev["reviewId"], rev) for rev in [
            cold_review("review-done-1", "mem:rev-boundary-minimal", "done",
                        score=0, created_at=0, attempt=0),
            cold_review("review-failed-1", "mem:rev-boundary-review", "failed",
                        score=-1, created_at=0, attempt=3, error="f" * 512),
        ]
    ]
    boundary_state = cold_state(
        last_recorded_at=0, last_revision_id=None, generation=0, built_at=0,
        doc_count=3, last_reconcile_at=0,
    )
    create_cold_db(w.root / "cold/cold-boundary.sqlite", boundary_docs, boundary_reviews, boundary_state)
    w._meta(
        "cold/cold-boundary.sqlite", "cold", "boundary", SCHEMA_COLD, "3 tables (no format version field)",
        "Boundary cold SQLite: minimal memory doc (required fields only), empty text, generation/recordedAt=0, "
        "512-char text, rootStatus=review, state without lastRevisionId, failed review with 512-char error, score=0/-1.",
        "成功打开：3 条文档全部通过契约（空 text、generation=0、recordedAt=0 合法）；"
        "state 无 lastRevisionId 时按旧版整毫秒游标读取（lastRecordedAt=0）；"
        "reviews 返回 done/failed 边界记录，error 512 符合上限；rootStatus=review 文档在默认 statuses 过滤下不返回。",
        "成功",
    )

    # Corrupt cold databases.
    valid_db = (w.root / "cold/cold-natural.sqlite").read_bytes()
    w.bytes(
        "corrupted/cold/truncated-file.sqlite", valid_db[: len(valid_db) // 2],
        category="cold", kind="corrupt", schema=SCHEMA_COLD, version="SQLite file",
        scenario="SQLite file truncated to 50% (header retained, pages incomplete).",
        expected="拒绝：SQLite 驱动报 malformed database；service 打开/搜索返回 MEMORY_COLD_INDEX_STALE（非空结果）。",
        outcome="拒绝（可重建）",
        error="service: MEMORY_COLD_INDEX_STALE（indexFailure 映射驱动错误）；直接 store 打开/查询抛 SQLite malformed 错误（ERR_SQLITE_ERROR）",
    )
    w.bytes(
        "corrupted/cold/zero-bytes.sqlite", b"",
        category="cold", kind="corrupt", schema=SCHEMA_COLD, version="SQLite file",
        scenario="Zero-byte cold database file.",
        expected=(
            "成功（空库重建）：SQLite 把 0 字节视为新库；open 创建三表，索引为空、generation=0；"
            "冷索引是账本投影，服务下次 search 触发 reconcile 从账本分页重建（可重建，不静默丢权威数据）。"
        ),
        outcome="可重建",
        error="无抛出错误；空库被当作新库创建 schema，搜索触发账本对账重建",
    )

    create_cold_db(
        w.root / "corrupted/cold/version-error.sqlite", natural_docs, natural_reviews, natural_state,
        set_user_version=99,
    )
    w._meta(
        "corrupted/cold/version-error.sqlite", "cold", "corrupt", SCHEMA_COLD,
        "PRAGMA user_version=99 (not checked by cold store)",
        "Cold SQLite with PRAGMA user_version=99 and otherwise valid rows.",
        "成功：冷索引契约没有版本字段，sqlite-store 不读取 user_version；三表仍按记录契约校验并通过，读取成功。"
        "（冷索引格式无兼容承诺：真实字段变化需删除文件由账本重建，而非依赖版本号。）",
        "成功（版本标记未强制执行）",
        "无错误；user_version 未被代码检查",
    )

    create_cold_db(
        w.root / "corrupted/cold/invalid-json-documents.sqlite",
        natural_docs + [("mem:rev-bad-json", "not-json")], natural_reviews, natural_state,
    )
    w._meta(
        "corrupted/cold/invalid-json-documents.sqlite", "cold", "corrupt", SCHEMA_COLD,
        "3 tables (no format version field)",
        "documents row holds unparsable JSON text.",
        "拒绝：decoded at open → MEMORY_COLD_INDEX_CORRUPT（打开/搜索硬失败，不返回空索引）；文档行按其逻辑键诊断；可由账本重建。",
        "拒绝（可重建）",
        "MEMORY_COLD_INDEX_CORRUPT：cold documents record 'mem:rev-bad-json' holds unparsable JSON（service indexFailure 原样透传）",
    )

    create_cold_db(
        w.root / "corrupted/cold/truncated-json-document-row.sqlite",
        natural_docs + [("mem:rev-truncated-json", '{"docKey":"mem:rev-truncated-json","docType":"memory"')],
        natural_reviews, natural_state,
    )
    w._meta(
        "corrupted/cold/truncated-json-document-row.sqlite", "cold", "corrupt", SCHEMA_COLD,
        "3 tables (no format version field)",
        "documents row value is JSON text truncated mid-object.",
        "拒绝：decodeDocument 在 open 整表加载时抛 MEMORY_COLD_INDEX_CORRUPT；不返回部分索引，不静默缩水。",
        "拒绝（可重建）",
        "MEMORY_COLD_INDEX_CORRUPT：cold documents record 'mem:rev-truncated-json' holds unparsable JSON",
    )

    create_cold_db(
        w.root / "corrupted/cold/invalid-json-reviews.sqlite",
        natural_docs, natural_reviews + [("review-bad-json", "not-json")], natural_state,
    )
    w._meta(
        "corrupted/cold/invalid-json-reviews.sqlite", "cold", "corrupt", SCHEMA_COLD,
        "3 tables (no format version field)",
        "reviews row holds unparsable JSON text; documents/state valid.",
        "打开成功（open 不读 reviews）；读取该行 reviews.get/entries 抛 MEMORY_COLD_INDEX_CORRUPT；"
        "队列操作 completeReview/failReview 对损坏队列报同一错误码，不静默丢队列。",
        "拒绝（仅队列读取；可重建）",
        "MEMORY_COLD_INDEX_CORRUPT：cold reviews record 'review-bad-json' holds unparsable JSON（get/entries 及队列操作抛出）",
    )

    create_cold_db(
        w.root / "corrupted/cold/invalid-json-state.sqlite",
        natural_docs, natural_reviews, "not-json",
    )
    w._meta(
        "corrupted/cold/invalid-json-state.sqlite", "cold", "corrupt", SCHEMA_COLD,
        "3 tables (no format version field)",
        "state singleton value holds unparsable JSON text.",
        "拒绝：open 读取 state（loadColdIndex）时抛 MEMORY_COLD_INDEX_CORRUPT；服务搜索硬失败，不返回空结果。",
        "拒绝（可重建）",
        "MEMORY_COLD_INDEX_CORRUPT：cold state record 'singleton' holds unparsable JSON",
    )

    create_cold_db(
        w.root / "corrupted/cold/out-of-range-documents.sqlite",
        natural_docs + [(
            "mem:rev-bad-range",
            {
                "docKey": "mem:rev-bad-range", "docType": "memory",
                "tenantId": TENANT, "workspaceId": WORKSPACE, "ownerId": OWNER,
                "text": 7, "termsVersion": 0, "generation": -1, "recordedAt": 1.5,
                "rootStatus": "archived", "seq": -1,
            },
        )],
        natural_reviews, natural_state,
    )
    w._meta(
        "corrupted/cold/out-of-range-documents.sqlite", "cold", "corrupt", SCHEMA_COLD,
        "3 tables (no format version field)",
        "documents row violates field types/bounds: text number, termsVersion 0, generation -1, recordedAt 1.5, rootStatus archived, seq -1.",
        "拒绝：parseColdDocument 抛 TypeError → 包装为 MEMORY_COLD_INDEX_CORRUPT；open/搜索硬失败，不静默跳过。",
        "拒绝（可重建）",
        "MEMORY_COLD_INDEX_CORRUPT：cold documents record 'mem:rev-bad-range' violates its contract（TypeError: text must be a string / termsVersion positive integer / …）",
    )

    create_cold_db(
        w.root / "corrupted/cold/out-of-range-reviews.sqlite",
        natural_docs,
        natural_reviews + [(
            "review-bad-range",
            {
                "reviewId": "review-bad-range", "docKey": "mem:rev-desk-color-1",
                "score": "high", "state": "paused", "createdAt": -1, "attempt": -2,
                "error": "e" * 513,
            },
        )],
        natural_state,
    )
    w._meta(
        "corrupted/cold/out-of-range-reviews.sqlite", "cold", "corrupt", SCHEMA_COLD,
        "3 tables (no format version field)",
        "reviews row violates coldReviewSchema: score string, state 'paused', createdAt -1, attempt -2, error 513.",
        "打开成功；reviews.get/entries 该行抛 MEMORY_COLD_INDEX_CORRUPT（zod 校验失败），不静默跳过该评审。",
        "拒绝（仅队列读取；可重建）",
        "MEMORY_COLD_INDEX_CORRUPT：cold reviews record 'review-bad-range' violates its contract",
    )

    create_cold_db(
        w.root / "corrupted/cold/out-of-range-state.sqlite",
        natural_docs, natural_reviews,
        {
            "id": "wrong-id", "lastRecordedAt": -1, "generation": "three",
            "builtAt": 1.5, "docCount": -1, "lastReconcileAt": 0,
        },
    )
    w._meta(
        "corrupted/cold/out-of-range-state.sqlite", "cold", "corrupt", SCHEMA_COLD,
        "3 tables (no format version field)",
        "state row violates coldStateSchema: id != 'singleton', lastRecordedAt -1, generation string, builtAt 1.5, docCount -1.",
        "拒绝：open 读取 state 时解码失败 → MEMORY_COLD_INDEX_CORRUPT；服务不返回空结果/不静默重置水位。",
        "拒绝（可重建）",
        "MEMORY_COLD_INDEX_CORRUPT：cold state record 'singleton' violates its contract",
    )


# ---------------------------------------------------------------------------
# Working memory + summaries fixtures
# ---------------------------------------------------------------------------

SCHEMA_WM = (
    "dao-memory/src/working-memory.ts:18-19(version),34-85(entry/budget/document),109-161(timeline/focus),"
    "278-300(file paths),339-375(parse),593-667(observe recover),949-1031(sweep); "
    "working-memory-consolidation.ts:63-86(Summary),156-193(build),447-453(writeSummary)"
)


def wm_document(session_id: str, status: str, **overrides) -> dict:
    base = {
        "version": 1,
        "wmId": working_memory_id(session_id),
        "sessionId": session_id,
        "scope": SCOPE,
        "status": status,
        "revision": 0,
        "createdAt": BASE,
        "updatedAt": BASE,
        "lastProcessedSeq": -1,
        "budget": {"maxEntries": 8, "maxChars": 1200, "entryMaxChars": 300},
        "entries": [],
        "evictedEntries": 0,
    }
    base.update(overrides)
    return base


def write_working_memory(w: FixtureWriter) -> None:
    alpha = "session-synth-alpha"
    beta = "session-synth-beta"
    gamma = "session-synth-gamma"
    alpha_stem = working_memory_stem(alpha)
    beta_stem = working_memory_stem(beta)
    gamma_stem = working_memory_stem(gamma)

    timeline = {
        "activeTreeId": "tree-synth",
        "trees": [{
            "id": "tree-synth",
            "title": "Synthetic plan",
            "description": "Synthetic timeline tree for tests.",
            "tasks": [
                {"id": "t1", "parent": None, "title": "Collect synthetic facts",
                 "status": "active", "done": [1, 3], "note": "bounded note",
                 "priority": "P1"},
                {"id": "t2", "parent": "t1", "title": "Verify synthetic facts",
                 "status": "pending", "done": [0, 1], "note": "", "priority": None},
            ],
        }],
        "reports": [{
            "id": "r1", "level": 1, "start": BASE, "end": BASE + 1000,
            "summary": {
                "progress": ["synthetic progress"],
                "uncertainties": ["synthetic uncertainty"],
                "userActions": ["synthetic user action"],
            },
        }],
        "capturedAt": BASE + 1000,
    }
    focus = [
        {"subjectId": "desk", "asOf": BASE, "capturedAt": BASE + 1000,
         "summary": "color: black [authoritative]\nweight: 4 kg [authoritative]"},
        {"subjectId": "chair", "asOf": BASE, "capturedAt": BASE + 1000,
         "summary": "color: white [inferred]"},
    ]
    natural_doc = wm_document(
        alpha,
        "active",
        revision=2,
        updatedAt=BASE + 1000,
        lastProcessedSeq=3,
        entries=[
            {
                "id": "e-0", "kind": "user-statement",
                "text": "The synthetic desk is black.",
                "truncated": False,
                "source": {"kind": "user", "ref": "session:synth-alpha@0", "seq": 0},
                "observedAt": BASE - 900, "authority": "direct",
            },
            {
                "id": "e-1", "kind": "assistant-conclusion",
                "text": "Acknowledged synthetic desk color.",
                "truncated": False,
                "source": {"kind": "assistant", "ref": "session:synth-alpha@1", "seq": 1},
                "observedAt": BASE - 800, "authority": "inferred",
            },
            {
                "id": "e-msg-synthetic-msg-1", "kind": "user-statement",
                "text": "A clipped synthetic statement.",
                "truncated": True,
                "source": {"kind": "user", "ref": "message:synthetic-msg-1", "seq": 3},
                "observedAt": BASE - 700, "authority": "direct",
            },
        ],
        evictedEntries=1,
        timeline=timeline,
        focus=focus,
    )
    alpha_rel = f"working-memory/natural/documents/{alpha_stem}.json"
    w.json(
        alpha_rel, natural_doc, category="working-memory", kind="normal", schema=SCHEMA_WM,
        version="WM document v1",
        scenario="Active Session document with user/assistant entries, Timeline tree/report, 2C focus slices, evictedEntries=1.",
        expected=(
            "成功读取：parseWorkingMemoryDocument 通过；wmId=wm-<sha256(session)>；"
            "renderWorkingMemory 渲染 Timeline/结论/Focus 且受字节预算限制；文件路径与 workingMemoryFilePath 一致。"
        ),
        outcome="成功",
    )

    boundary_beta_doc = wm_document(
        beta,
        "consolidated",
        revision=0,
        createdAt=BASE,
        updatedAt=BASE,
        lastProcessedSeq=-1,
        budget={"maxEntries": 1, "maxChars": 1, "entryMaxChars": 1},
        entries=[],
        evictedEntries=0,
    )
    beta_rel = f"working-memory/boundary/documents/{beta_stem}.json"
    w.json(
        beta_rel, boundary_beta_doc, category="working-memory", kind="boundary", schema=SCHEMA_WM,
        version="WM document v1",
        scenario="Boundary consolidated document: empty entries, lastProcessedSeq=-1, revision=0, minimal budget=1, no timeline/focus.",
        expected=(
            "成功读取：最小合法文档；observe 会把 consolidated 文档重新激活为 active 并 revision+1；"
            "sweep 在 retentionMs>0 且超期时可删除该 consolidated 文档及其 Summary。"
        ),
        outcome="成功",
    )

    boundary_gamma_doc = wm_document(
        gamma,
        "suspended",
        revision=1,
        updatedAt=BASE + 500,
        lastProcessedSeq=0,
        budget={"maxEntries": 4, "maxChars": 500, "entryMaxChars": 80},
        entries=[
            {
                "id": "e-pending-abc", "kind": "user-statement",
                "text": "A clipped synthetic tool-observed statement.",
                "truncated": True,
                "source": {"kind": "tool", "ref": "tool:synth-check"},
                "observedAt": BASE + 100, "authority": "observed",
            },
        ],
        evictedEntries=3,
        timeline={"trees": [], "reports": [], "capturedAt": BASE + 500},
        focus=[],
    )
    gamma_rel = f"working-memory/boundary/documents/{gamma_stem}.json"
    w.json(
        gamma_rel, boundary_gamma_doc, category="working-memory", kind="boundary", schema=SCHEMA_WM,
        version="WM document v1",
        scenario="Boundary suspended document: truncated entry, source kind tool/authority observed, empty focus, timeline without activeTreeId, evictedEntries=3.",
        expected=(
            "成功读取：timeline 无 activeTreeId 且空树合法；focus=[] 合法；"
            "sweep 只清 expires 超期的 suspended/consolidated 文档，不删 unreadable。"
        ),
        outcome="成功",
    )

    natural_summary = {
        "version": 1,
        "summaryId": summary_id(alpha),
        "sessionId": alpha,
        "wmId": working_memory_id(alpha),
        "sourceRevision": 2,
        "createdAt": BASE + 2000,
        "timeline": timeline,
        "progress": ["synthetic progress"],
        "openQuestions": ["synthetic uncertainty"],
        "userRequests": ["The synthetic desk is black."],
        "conclusions": ["Acknowledged synthetic desk color."],
        "focusSubjects": ["desk", "chair"],
        "sourceRefs": ["session:synth-alpha@0", "session:synth-alpha@1"],
    }
    alpha_summary_rel = f"working-memory/natural/summaries/{alpha_stem}.json"
    w.json(
        alpha_summary_rel, natural_summary, category="working-memory", kind="normal", schema=SCHEMA_WM,
        version="Summary v1",
        scenario="Consolidated Session Summary for session-synth-alpha with Timeline, bounded arrays and focus subjects.",
        expected=(
            "成功读取：summaryId=summary-<sha256(session)>，路径位于 summaries/；"
            "readSummaryMetadata 读取 sessionId/createdAt 成功，清理时能匹配所属 Session；"
            "重复 consolidate 按 alreadyConsolidated 幂等语义处理。"
        ),
        outcome="成功",
    )

    boundary_summary = {
        "version": 1,
        "summaryId": summary_id(beta),
        "sessionId": beta,
        "wmId": working_memory_id(beta),
        "sourceRevision": 0,
        "createdAt": BASE,
        "progress": [],
        "openQuestions": [],
        "userRequests": [],
        "conclusions": [],
        "focusSubjects": [],
        "sourceRefs": [],
    }
    beta_summary_rel = f"working-memory/boundary/summaries/{beta_stem}.json"
    w.json(
        beta_summary_rel, boundary_summary, category="working-memory", kind="boundary", schema=SCHEMA_WM,
        version="Summary v1",
        scenario="Boundary Summary without optional timeline; all arrays empty; sourceRevision=0; createdAt=BASE.",
        expected=(
            "成功读取：Summary 元数据满足 sessionId 字符串与 createdAt 非负整数；"
            "sweep 在超期且对应文档不存在时将其作为 orphan Summary 删除；否则保留。"
        ),
        outcome="成功",
    )

    # Corrupted working-memory documents.
    valid_doc_text = pretty_json(natural_doc)
    w.text(
        "corrupted/working-memory/truncated.json", valid_doc_text[: len(valid_doc_text) // 2],
        category="working-memory", kind="corrupt", schema=SCHEMA_WM, version="WM document v1",
        scenario="Truncated JSON document.",
        expected=(
            "读取拒绝，观察可重建：readWorkingMemory 抛 SyntaxError；observe() 捕获后隔离为 "
            "<file>.corrupt-<now>-<uuid> 并置 recovered='corrupt'，从 Session 日志重建 active 文档；sweep 计入 unreadable 且保留文件。"
        ),
        outcome="可重建",
        error="JSON.parse SyntaxError（read() 抛出；observe() 捕获并隔离重建；无 MemoryErrorCode）",
    )
    w.text(
        "corrupted/working-memory/invalid-json.json", '{"version":1,"broken":',
        category="working-memory", kind="corrupt", schema=SCHEMA_WM, version="WM document v1",
        scenario="Syntactically invalid JSON token.",
        expected="与截断相同：read 拒绝（SyntaxError）；observe 隔离后重建；sweep 保留并计数 unreadable。",
        outcome="可重建",
        error="JSON.parse SyntaxError（read() 抛出；observe() 隔离重建）",
    )
    w.json(
        "corrupted/working-memory/version-2.json",
        {**natural_doc, "version": 2},
        category="working-memory", kind="corrupt", schema=SCHEMA_WM, version="WM document v2 (unsupported)",
        scenario="Unsupported document version 2 with otherwise valid shape.",
        expected="读取拒绝，观察可重建：parseWorkingMemoryDocument 抛 TypeError('unsupported working memory document version: 2')；observe 隔离重建。",
        outcome="可重建",
        error="TypeError: unsupported working memory document version: 2（read() 抛出；observe() 视为 corrupt 隔离重建）",
    )
    w.json(
        "corrupted/working-memory/out-of-range.json",
        {**natural_doc, "revision": -1, "lastProcessedSeq": -2, "evictedEntries": -1},
        category="working-memory", kind="corrupt", schema=SCHEMA_WM, version="WM document v1",
        scenario="Out-of-range numeric fields: revision -1 (<0), lastProcessedSeq -2 (<-1), evictedEntries -1 (<0).",
        expected="读取拒绝，观察可重建：parseWorkingMemoryDocument 抛 TypeError('working memory field revision must be a safe integer >= 0')；observe 隔离重建。",
        outcome="可重建",
        error="TypeError: working memory field revision must be a safe integer >= 0（首个越界字段；read() 抛出）",
    )
    w.json(
        "corrupted/working-memory/out-of-range-entry.json",
        {
            **natural_doc,
            "status": "active",
            "entries": [
                {
                    "id": "e-bad", "kind": "system-note", "text": "bad kind",
                    "truncated": "no",
                    "source": {"kind": "user", "ref": "session:synth-alpha@0"},
                    "observedAt": -1, "authority": "secret",
                },
            ],
        },
        category="working-memory", kind="corrupt", schema=SCHEMA_WM, version="WM document v1",
        scenario="Out-of-range entry fields: kind 'system-note', truncated string, observedAt -1, authority 'secret'.",
        expected="读取拒绝，观察可重建：entry 解析抛 TypeError；observe 隔离重建。",
        outcome="可重建",
        error="TypeError: working memory entry 0 has unsupported kind: system-note（read() 抛出；observe() 隔离重建）",
    )

    # Corrupted summaries.
    valid_summary_text = pretty_json(natural_summary)
    w.text(
        "corrupted/working-memory/summaries/truncated.json",
        valid_summary_text[: len(valid_summary_text) // 2],
        category="working-memory-summary", kind="corrupt", schema=SCHEMA_WM, version="Summary v1",
        scenario="Truncated JSON Summary file.",
        expected=(
            "拒绝读取元数据但不删除：readSummaryMetadata 抛 SyntaxError；sweep 捕获并 summariesUnreadable+1，保留文件；"
            "不影响其他文档清理。"
        ),
        outcome="拒绝（文件保留）",
        error="JSON.parse SyntaxError（sweep 计入 summariesUnreadable，不删除）",
    )
    w.text(
        "corrupted/working-memory/summaries/invalid-json.json", "not json",
        category="working-memory-summary", kind="corrupt", schema=SCHEMA_WM, version="Summary v1",
        scenario="Syntactically invalid JSON token.",
        expected="与截断相同：readSummaryMetadata 抛 SyntaxError；sweep 保留并计入 summariesUnreadable。",
        outcome="拒绝（文件保留）",
        error="JSON.parse SyntaxError（sweep 计入 summariesUnreadable，不删除）",
    )
    w.json(
        "corrupted/working-memory/summaries/out-of-range.json",
        {"version": 1, "sessionId": 5, "createdAt": -1},
        category="working-memory-summary", kind="corrupt", schema=SCHEMA_WM, version="Summary v1",
        scenario="Out-of-range metadata: sessionId non-string, createdAt negative.",
        expected="拒绝读取元数据：readSummaryMetadata 抛 TypeError('working memory field sessionId must be a string')；sweep 保留并计数。",
        outcome="拒绝（文件保留）",
        error="TypeError: working memory field sessionId must be a string（sweep 计入 summariesUnreadable，不删除）",
    )
    w.json(
        "corrupted/working-memory/summaries/version-2-tolerated.json",
        {"version": 2, "sessionId": "session-synth-delta", "createdAt": BASE},
        category="working-memory-summary", kind="corrupt", schema=SCHEMA_WM,
        version="Summary v2 (version not checked by metadata reader)",
        scenario="Summary file with version 2 but valid sessionId/createdAt metadata.",
        expected=(
            "成功读取元数据：交接包内 Summary 清理路径 readSummaryMetadata 只校验 sessionId 字符串与 createdAt 非负整数，"
            "不校验 version；因此该文件被接受（可被清理流程识别为 orphan 并在超期后删除）。"
        ),
        outcome="成功（版本未强制校验）",
        error="无错误；readSummaryMetadata 忽略 version 字段",
    )


# ---------------------------------------------------------------------------
# P2 snapshot fixtures
# ---------------------------------------------------------------------------

SCHEMA_P2 = (
    "dao-memory/src/p2-runtime.ts:35-62(P2StateSnapshot/P2CognitionState),102-142(file store/empty),"
    "786-910(record readers),918-949(readSnapshot); "
    "p2-terminal.ts:16-34(context node),161-174(semantic node),477-568(2C tables),695-796(cognition/dream)"
)


def write_p2(w: FixtureWriter) -> None:
    measure_key = "desk\u0000color\u0000weight"
    score_key = "desk\u0000color\u0000score\u0000observer-synth\u0000scale-v1\u0000frame-self"
    natural = {
        "version": 1,
        "contextTree": [
            {
                "id": "context:mem-desk-color", "kind": "summary",
                "summary": "desk.color: black", "pointer": "memory:mem-desk-color",
                "depth": 0, "expandable": True, "ungrounded": False,
            },
            {
                "id": "evidence:mem-desk-color", "kind": "evidence",
                "parentId": "context:mem-desk-color",
                "summary": "1 revision(s), 1 source ref(s)",
                "pointer": "revision:rev-desk-color-1", "depth": 1,
                "expandable": True, "ungrounded": False,
            },
            {
                "id": "trajectory:mem-desk-color", "kind": "trajectory",
                "parentId": "context:mem-desk-color",
                "summary": "synthetic trajectory", "pointer": "memory:mem-desk-color",
                "depth": 1, "expandable": True, "ungrounded": False,
            },
            {
                "id": "related:mem-desk-color", "kind": "related",
                "parentId": "context:mem-desk-color",
                "summary": "synthetic related memory", "pointer": "memory:mem-desk-weight",
                "depth": 1, "expandable": True, "ungrounded": False,
            },
            {
                "id": "evidence-segment:synth", "kind": "evidence_segment",
                "parentId": "evidence:mem-desk-color",
                "summary": "synthetic evidence segment",
                "pointer": "source:session:synth-alpha#0", "depth": 2,
                "expandable": True, "ungrounded": False,
            },
        ],
        "semanticTree": [
            {
                "id": "semantic:mem-desk-color", "summary": "desk color summary",
                "triggerTerms": ["desk", "color"], "pointer": "memory:mem-desk-color",
                "recallMode": "preload", "authorityTier": "authoritative",
                "depth": 0, "grounded": True, "children": ["semantic:mem-desk-weight"],
            },
            {
                "id": "semantic:mem-desk-weight", "summary": "desk weight summary",
                "triggerTerms": ["weight", "kg"], "pointer": "memory:mem-desk-weight",
                "recallMode": "jit", "authorityTier": "authoritative",
                "parentId": "semantic:mem-desk-color", "depth": 1,
                "grounded": True, "children": [],
            },
        ],
        "tables": {
            "measures": [{
                "key": measure_key, "subjectId": "desk", "facetId": "color",
                "value": 4, "unit": "kg", "observedAt": BASE - 300,
                "authority": "authoritative", "sourceRefs": ["session:synth-alpha#1"],
                "memoryId": "mem-desk-weight", "revisionId": "rev-desk-weight-1",
            }],
            "scoreHistory": [
                {
                    "key": score_key, "score": 6, "scaleVersion": "scale-v1",
                    "computedAt": BASE - 220, "changeReason": "new_observation",
                    "knowerId": "observer-synth", "knowerType": "person",
                    "referenceFrame": "frame-self", "memoryId": "mem-desk-score",
                    "revisionId": "rev-desk-score-1", "authority": "inferred",
                    "sourceRefs": ["session:synth-alpha#2"],
                },
                {
                    "key": score_key, "score": 7, "scaleVersion": "scale-v1",
                    "computedAt": BASE - 120, "changeReason": "calibration",
                    "knowerId": "observer-synth", "knowerType": "person",
                    "referenceFrame": "frame-self", "memoryId": "mem-desk-score",
                    "revisionId": "rev-desk-score-1", "authority": "inferred",
                    "sourceRefs": ["session:synth-alpha#2"],
                },
            ],
            "scoreDistributions": [{
                "key": score_key, "count": 2, "mean": 6.5,
                "stdDev": 0.5, "min": 6, "max": 7,
                "updatedAt": BASE - 100, "knowerId": "observer-synth",
                "knowerType": "person", "scaleVersion": "scale-v1",
                "referenceFrame": "frame-self", "p25": 6.25,
                "median": 6.5, "p75": 6.75,
            }],
        },
        "cognition": {
            "profiles": [{
                "subjectId": "desk", "facetCount": 2,
                "facets": ["color", "weight"], "updatedAt": BASE - 100,
            }],
            "decisions": [{
                "decisionId": "decision-synth-1", "subjectId": "desk",
                "action": "recall", "evidence": ["memory:mem-desk-color"],
                "at": BASE - 50,
            }],
            "feedback": [{
                "kind": "preference", "subjectId": "desk",
                "body": "Prefer synthetic concise recollections.",
                "createdAt": BASE - 40,
            }],
            "feedbackAppliedAt": {"preference\u0000desk": BASE - 30},
            "appliedFeedbackKeys": ["preference\u0000desk\u0000synthetic"],
        },
        "dreams": {
            "proposals": [
                {
                    "proposalId": "dream-synth-pending", "summary": "Pending synthetic dream",
                    "sourceRevisions": ["rev-desk-color-1"],
                    "status": "pending_approval", "createdAt": BASE - 20,
                },
                {
                    "proposalId": "dream-synth-approved", "summary": "Approved synthetic dream",
                    "sourceRevisions": ["rev-desk-color-1", "rev-desk-weight-1"],
                    "status": "approved", "createdAt": BASE - 10,
                },
                {
                    "proposalId": "dream-synth-rejected", "summary": "Rejected synthetic dream",
                    "sourceRevisions": ["rev-desk-derived-1"],
                    "status": "rejected", "createdAt": BASE,
                },
            ],
        },
    }
    w.json(
        "p2/p2-natural.json", natural, category="p2", kind="normal", schema=SCHEMA_P2,
        version="snapshot v1",
        scenario=(
            "Full P2 snapshot: grounded/unexpandable context tree nodes, preload+jit semantic tree, "
            "2C measures/scoreHistory/distributions, cognition profiles/decisions/feedback/rate gates, "
            "dream proposals in pending_approval/approved/rejected."
        ),
        expected=(
            "成功读取：readSnapshot 通过并归一化；status 计数与各数组长度一致；"
            "approved dream 可进入语义树/上下文，pending/rejected 不参与召回；"
            "scoreHistory 的 changeReason 仅四个治理枚举；2C key 使用 \\u0000 复合键。"
        ),
        outcome="成功",
    )

    empty = {
        "version": 1,
        "contextTree": [],
        "semanticTree": [],
        "tables": {"measures": [], "scoreHistory": [], "scoreDistributions": []},
        "cognition": {
            "profiles": [], "decisions": [], "feedback": [],
            "feedbackAppliedAt": {}, "appliedFeedbackKeys": [],
        },
        "dreams": {"proposals": []},
    }
    w.json(
        "p2/p2-boundary-empty.json", empty, category="p2", kind="boundary", schema=SCHEMA_P2,
        version="snapshot v1",
        scenario="Empty snapshot exactly matching createEmptyP2State().",
        expected="成功读取：与 createEmptyP2State 等价的空状态；所有 status 计数为 0；空状态可安全持久化往返。",
        outcome="成功",
    )

    minimal = {
        "version": 1,
        "contextTree": [{
            "id": "c1", "kind": "summary", "summary": "minimal",
            "pointer": "", "depth": 0, "expandable": False, "ungrounded": True,
        }],
        "semanticTree": [{
            "id": "s1", "summary": "minimal", "triggerTerms": [],
            "pointer": "", "recallMode": "jit", "authorityTier": "inferred",
            "depth": 0, "grounded": False, "children": [],
        }],
        "tables": {
            "measures": [{
                "key": "desk\u0000color\u0000weight", "subjectId": "desk",
                "facetId": "color", "value": 0, "unit": "kg", "observedAt": 0,
                "authority": "inferred", "sourceRefs": [],
            }],
            "scoreHistory": [{
                "key": "desk\u0000color\u0000score\u0000k\u0000v1\u0000f",
                "score": 0, "scaleVersion": "v1", "computedAt": 0,
                "changeReason": "correction",
            }],
            "scoreDistributions": [{
                "key": "desk\u0000color\u0000score\u0000k\u0000v1\u0000f",
                "count": 0, "mean": 0, "stdDev": 0, "min": 0, "max": 0,
                "updatedAt": 0,
            }],
        },
        "cognition": {
            "profiles": [{
                "subjectId": "desk", "facetCount": 0, "facets": [], "updatedAt": 0,
            }],
            "decisions": [{
                "decisionId": "d1", "subjectId": "desk", "action": "ask",
                "evidence": [], "at": 0,
            }],
            "feedback": [{
                "kind": "correction", "subjectId": "desk",
                "body": "minimal correction", "createdAt": 0,
            }],
            "feedbackAppliedAt": {},
            "appliedFeedbackKeys": [],
        },
        "dreams": {"proposals": []},
    }
    w.json(
        "p2/p2-boundary-minimal.json", minimal, category="p2", kind="boundary", schema=SCHEMA_P2,
        version="snapshot v1",
        scenario="Boundary minimal snapshot: optional fields omitted across measures/scoreHistory/distribution; empty arrays/strings; ungrounded node.",
        expected=(
            "成功读取：所有可选字段缺省均可归一化；未 grounded 节点保留但不可用于召回/展开；"
            "空 triggerTerms/evidence/children 合法；零值与 0 时间戳合法。"
        ),
        outcome="成功",
    )

    valid_text = pretty_json(natural)
    w.text(
        "corrupted/p2/truncated.json", valid_text[: len(valid_text) // 2],
        category="p2", kind="corrupt", schema=SCHEMA_P2, version="snapshot v1",
        scenario="Truncated JSON snapshot.",
        expected="拒绝：createFileP2StateStore.load 中 JSON.parse 抛 SyntaxError（未捕获）；createP2Runtime 启动失败并硬报错，不回退为空快照。",
        outcome="拒绝",
        error="SyntaxError（JSON.parse 由 load 直接抛出；无 MemoryErrorCode）",
    )
    w.text(
        "corrupted/p2/invalid-json.json", "not json",
        category="p2", kind="corrupt", schema=SCHEMA_P2, version="snapshot v1",
        scenario="Syntactically invalid JSON token.",
        expected="拒绝：load 中 JSON.parse 抛 SyntaxError；不静默重建为空快照。",
        outcome="拒绝",
        error="SyntaxError（JSON.parse 由 load 直接抛出）",
    )
    w.json(
        "corrupted/p2/version-2.json", {**empty, "version": 2},
        category="p2", kind="corrupt", schema=SCHEMA_P2, version="snapshot v2 (unsupported)",
        scenario="Unsupported snapshot version 2 with otherwise valid shape.",
        expected="拒绝：readSnapshot 抛 Error('dao-memory: P2 snapshot must be version 1')；启动失败。",
        outcome="拒绝",
        error="Error: dao-memory: P2 snapshot must be version 1",
    )
    w.json(
        "corrupted/p2/out-of-range.json",
        {**empty, "contextTree": "not-an-array"},
        category="p2", kind="corrupt", schema=SCHEMA_P2, version="snapshot v1",
        scenario="Out-of-range type: contextTree is a string instead of array.",
        expected="拒绝：readSnapshot 抛 Error('dao-memory: P2 snapshot contextTree is not an array')；启动失败。",
        outcome="拒绝",
        error="Error: dao-memory: P2 snapshot contextTree is not an array",
    )
    w.json(
        "corrupted/p2/out-of-range-enum.json",
        {
            **empty,
            "contextTree": [{
                "id": "c1", "kind": "unknown-kind", "summary": "x",
                "pointer": "memory:x", "depth": 0, "expandable": True, "ungrounded": False,
            }],
        },
        category="p2", kind="corrupt", schema=SCHEMA_P2, version="snapshot v1",
        scenario="Out-of-range enum: context node kind 'unknown-kind'.",
        expected="拒绝：readSnapshot 抛 Error('dao-memory: P2 snapshot context kind is invalid')；启动失败。",
        outcome="拒绝",
        error="Error: dao-memory: P2 snapshot context kind is invalid",
    )


# ---------------------------------------------------------------------------
# Agent state fixtures
# ---------------------------------------------------------------------------

SCHEMA_AGENT_STATE = (
    "dao-substrate/src/types.ts:251-277(AgentState); dao-substrate/src/state.ts:13-27(version/empty),"
    "128-170(parseOpenLoops/parseAgentState),178-205(readAgentState/writeAgentState)"
)


def write_agent_state(w: FixtureWriter) -> None:
    natural = {
        "version": "dao-agent-state-v1",
        "identity": {
            "name": "Synthetic Assistant",
            "role": "synthetic-test-agent",
            "principles": ["state synthetic facts only"],
            "commitments": ["preserve explicit consent"],
            "boundaries": ["no real personal data"],
        },
        "values": [
            {"name": "accuracy", "weight": 0.9, "note": "synthetic value"},
            {"name": "brevity", "weight": 0.4},
        ],
        "uncertainty": [
            {"subjectId": "desk", "facetId": "color", "reason": "missing", "since": BASE},
            {"subjectId": "desk", "facetId": "weight", "reason": "conflict", "since": BASE + 1},
            {"subjectId": "chair", "facetId": "material", "reason": "unverified", "since": BASE + 2},
        ],
        "openLoops": [
            {
                "id": "conflict:" + compact_json(["desk", "color"]),
                "question": "Resolve conflicting values for desk.color",
                "nextAction": "ask",
                "createdAt": BASE + 3,
            },
            {
                "id": "missing:" + compact_json("noise"),
                "question": 'Find a memory for "noise"',
                "nextAction": "search",
                "createdAt": BASE + 4,
            },
            {
                "id": "manual:wait-1",
                "question": "Wait for synthetic verification",
                "nextAction": "wait",
                "createdAt": BASE + 5,
            },
        ],
        "personality": {
            "attention": ["explicit user statements", "synthetic conflict signals"],
            "caution": ["identity-level forgetting", "unverified claims"],
        },
    }
    w.json(
        "agent-state/agent-state-natural.json", natural,
        category="agent-state", kind="normal", schema=SCHEMA_AGENT_STATE,
        version="dao-agent-state-v1",
        scenario="Full AgentState: identity facets, weighted values, uncertainty reasons, conflict/missing/manual open loops all nextActions, personality.",
        expected=(
            "成功读取：readAgentState 通过 parseAgentState/parseOpenLoops；openLoops id 符合 conflict:/missing: JSON 编码格式；"
            "updateAgentState 可折叠 Frame 并按 maxOpenLoops 保留最新条目。"
        ),
        outcome="成功",
    )

    empty = {
        "version": "dao-agent-state-v1",
        "identity": {},
        "values": [],
        "uncertainty": [],
        "openLoops": [],
        "personality": {"attention": [], "caution": []},
    }
    w.json(
        "agent-state/agent-state-boundary.json", empty,
        category="agent-state", kind="boundary", schema=SCHEMA_AGENT_STATE,
        version="dao-agent-state-v1",
        scenario="Empty AgentState exactly matching createEmptyAgentState().",
        expected="成功读取：与 createEmptyAgentState() 等价；所有数组/对象为空仍合法；可原子写回。",
        outcome="成功",
    )

    valid_text = pretty_json(natural)
    w.text(
        "corrupted/agent-state/truncated.json", valid_text[: len(valid_text) // 2],
        category="agent-state", kind="corrupt", schema=SCHEMA_AGENT_STATE,
        version="dao-agent-state-v1",
        scenario="Truncated JSON state file.",
        expected=(
            "拒绝读取并降级：readAgentState 抛 Error('dao-substrate: invalid agent state at <path>: SyntaxError...')；"
            "agent.ts 捕获后仅记 warn、不崩溃启动，但停用状态持久化（statePersistent=false）。"
        ),
        outcome="拒绝（运行时可降级停用持久化）",
        error="Error: dao-substrate: invalid agent state at <path>: SyntaxError...（readAgentState 抛出）",
    )
    w.text(
        "corrupted/agent-state/invalid-json.json", "not json",
        category="agent-state", kind="corrupt", schema=SCHEMA_AGENT_STATE,
        version="dao-agent-state-v1",
        scenario="Syntactically invalid JSON token.",
        expected="同截断：readAgentState 抛 invalid agent state Error；agent.ts 捕获并停用持久化，不静默重建覆盖原文件。",
        outcome="拒绝（运行时可降级停用持久化）",
        error="Error: dao-substrate: invalid agent state at <path>: SyntaxError...（readAgentState 抛出）",
    )
    w.json(
        "corrupted/agent-state/version-error.json",
        {**empty, "version": "dao-agent-state-v2"},
        category="agent-state", kind="corrupt", schema=SCHEMA_AGENT_STATE,
        version="dao-agent-state-v2 (unsupported)",
        scenario="Unsupported version string with otherwise valid shape.",
        expected="拒绝：parseAgentState 校验 version==='dao-agent-state-v1' 失败，readAgentState 抛 invalid agent state Error；运行时降级停用持久化。",
        outcome="拒绝（运行时可降级停用持久化）",
        error="Error: dao-substrate: invalid agent state at <path>: Error: agent state file is malformed",
    )
    w.json(
        "corrupted/agent-state/out-of-range.json",
        {
            **empty,
            "openLoops": [{
                "id": "manual:bad", "question": "bad action",
                "nextAction": "think", "createdAt": -1,
            }],
        },
        category="agent-state", kind="corrupt", schema=SCHEMA_AGENT_STATE,
        version="dao-agent-state-v1",
        scenario="Out-of-range open loop: nextAction 'think' outside enum, createdAt -1.",
        expected="拒绝：parseOpenLoops 抛 Error('open loop entry is malformed')，readAgentState 包装为 invalid agent state；运行时降级停用持久化。",
        outcome="拒绝（运行时可降级停用持久化）",
        error="Error: dao-substrate: invalid agent state at <path>: Error: open loop entry is malformed",
    )


# ---------------------------------------------------------------------------
# Forgetting proposals fixtures
# ---------------------------------------------------------------------------

SCHEMA_FORGETTING = (
    "dao-memory/src/forgetting-proposals.ts:15-20(PersistedForgettingProposal),38-66(load/save); "
    "dao-memory/src/admin.ts:628-649(ForgettingProposal),662-683(parsePersistedForgettingProposal),"
    "1209-1244(load integration),1215-1229(MAX_FORGETTING_PROPOSALS=200)"
)


def persisted_proposal(proposal: dict, scope: str | None = None) -> dict:
    return {"proposal": proposal, "scopeKey": scope if scope is not None else scope_key()}


def write_forgetting(w: FixtureWriter) -> None:
    proposals = [
        persisted_proposal({
            "proposalId": "forget-synth-obs-1", "memoryId": "mem-desk-color",
            "revisionId": "rev-desk-color-1", "subjectId": "desk", "facetId": "color",
            "kind": "observation", "action": "compress", "reason": "low-access",
            "requiresConsent": False, "createdAt": BASE - 300,
        }),
        persisted_proposal({
            "proposalId": "forget-synth-id-1", "memoryId": "mem-desk-identity",
            "revisionId": "rev-desk-identity-1", "subjectId": "user-synth",
            "facetId": "identity.name", "kind": "identity",
            "action": "ask-consent", "reason": "identity-needs-consent",
            "requiresConsent": True, "createdAt": BASE - 200,
        }),
        persisted_proposal({
            "proposalId": "forget-synth-rel-1", "memoryId": "mem-desk-relationship",
            "revisionId": "rev-desk-relationship-1", "subjectId": "user-synth",
            "facetId": "relationship.neighbor", "kind": "relationship",
            "action": "ask-consent", "reason": "identity-needs-consent",
            "requiresConsent": True, "createdAt": BASE - 100,
        }),
        persisted_proposal({
            "proposalId": "forget-synth-pref-1", "memoryId": "mem-desk-preference",
            "revisionId": "rev-desk-preference-1", "subjectId": "desk",
            "facetId": "preference.style", "kind": "preference",
            "action": "compress", "reason": "sourced",
            "requiresConsent": False, "createdAt": BASE - 50,
        }),
    ]
    natural = {"version": 1, "proposals": proposals}
    w.json(
        "forgetting-proposals/forgetting-proposals-natural.json", natural,
        category="forgetting-proposals", kind="normal", schema=SCHEMA_FORGETTING,
        version="file v1",
        scenario="Normal proposal queue covering observation/identity/relationship/preference and compress/ask-consent; requiresConsent matches ask-consent.",
        expected=(
            "成功加载：load 返回 4 条；parsePersistedForgettingProposal 全部接受；"
            "identity/relationship 的 ask-consent 提案 requiresConsent=true，确认时必须显式 consent；"
            "文件只存元数据，不含正文。"
        ),
        outcome="成功",
    )
    boundary = {"version": 1, "proposals": []}
    w.json(
        "forgetting-proposals/forgetting-proposals-boundary.json", boundary,
        category="forgetting-proposals", kind="boundary", schema=SCHEMA_FORGETTING,
        version="file v1",
        scenario="Empty proposal queue (valid boundary).",
        expected="成功加载：load 返回空数组；listForgettingProposals 返回空；无同意闸门待处理项。",
        outcome="成功",
    )

    valid_text = pretty_json(natural)
    w.text(
        "corrupted/forgetting-proposals/truncated.json",
        valid_text[: len(valid_text) // 2],
        category="forgetting-proposals", kind="corrupt", schema=SCHEMA_FORGETTING,
        version="file v1",
        scenario="Truncated JSON proposal file.",
        expected=(
            "拒绝：createFileForgettingProposalStore.load 中 JSON.parse 抛 SyntaxError 且未捕获；"
            "管理面初始化曾静默丢弃同意闸门为更不安全行为，因此显式失败，不返回空队列。"
        ),
        outcome="拒绝",
        error="SyntaxError（JSON.parse 由 load 直接抛出；无 MemoryErrorCode）",
    )
    w.text(
        "corrupted/forgetting-proposals/invalid-json.json", "not json",
        category="forgetting-proposals", kind="corrupt", schema=SCHEMA_FORGETTING,
        version="file v1",
        scenario="Syntactically invalid JSON token.",
        expected="拒绝：load 中 JSON.parse 抛 SyntaxError；不静默返回空队列。",
        outcome="拒绝",
        error="SyntaxError（JSON.parse 由 load 直接抛出）",
    )
    w.json(
        "corrupted/forgetting-proposals/version-2-tolerated.json",
        {"version": 2, "proposals": [proposals[0]]},
        category="forgetting-proposals", kind="corrupt", schema=SCHEMA_FORGETTING,
        version="file v2 (version not checked by loader)",
        scenario="File with version 2 but valid proposals array and one valid entry.",
        expected=(
            "成功加载：load 只校验顶层为对象且 proposals 为数组，不校验 version；返回 1 条条目，"
            "admin 侧 parsePersistedForgettingProposal 接受该有效条目。"
        ),
        outcome="成功（版本未强制校验）",
        error="无错误；load 忽略 version 字段",
    )
    w.json(
        "corrupted/forgetting-proposals/out-of-range-envelope.json",
        {"version": 1, "proposals": {"not": "an array"}},
        category="forgetting-proposals", kind="corrupt", schema=SCHEMA_FORGETTING,
        version="file v1",
        scenario="Out-of-range envelope: proposals is an object instead of array.",
        expected="拒绝：load 抛 Error('dao-memory: forgetting proposal file <path> has no proposals array')；不返回空队列。",
        outcome="拒绝",
        error="Error: dao-memory: forgetting proposal file <path> has no proposals array",
    )
    w.json(
        "corrupted/forgetting-proposals/out-of-range-entries.json",
        {
            "version": 1,
            "proposals": [
                proposals[0],
                {"scopeKey": scope_key(), "proposal": {"proposalId": "", "memoryId": "m"}},
                {"scopeKey": 7, "proposal": {}},
                {
                    "scopeKey": scope_key(),
                    "proposal": {
                        "proposalId": "bad-kind", "memoryId": "m", "revisionId": "r",
                        "subjectId": "s", "facetId": "f", "kind": "secret",
                        "action": "retire", "reason": "idle",
                        "requiresConsent": "yes", "createdAt": -1,
                    },
                },
                "garbage",
            ],
        },
        category="forgetting-proposals", kind="corrupt", schema=SCHEMA_FORGETTING,
        version="file v1",
        scenario=(
            "Out-of-range entries inside valid proposals array: empty proposalId, missing fields, "
            "non-string scopeKey, invalid kind/action/reason/types, string item."
        ),
        expected=(
            "成功加载（部分接受）：load 返回原始 5 条数组；admin 的 parsePersistedForgettingProposal 逐条返回 undefined 并跳过，"
            "仅保留 1 条合法 proposal（forget-synth-obs-1）；不抛错、不伪造同意。"
        ),
        outcome="成功（部分接受）",
        error="无抛出错误；load 层不校验条目，admin 消费层跳过非法条目（返回 undefined）",
    )


# ---------------------------------------------------------------------------
# Ledger corruption fixtures (written after normal ledgers)
# ---------------------------------------------------------------------------

SCHEMA_LEDGER_CORRUPT = (
    "dao-memory-store/src/contracts.ts:177-187(root),207-278(revision),283-335(ingest),338-344(erasure),"
    "349-401(alias/facet); domain.ts:22-62(version/compatibleVersions); memory-store.ts:340-347(readNow),"
    "681-731(commit),981-995(erasure),1193-1245(purge)"
)


def write_ledger_corrupt(w: FixtureWriter) -> None:
    v12_text = pretty_json(ledger_document(12, False))
    w.text(
        "corrupted/ledger/truncated.json", v12_text[: len(v12_text) // 2],
        category="ledger", kind="corrupt", schema=SCHEMA_LEDGER_CORRUPT, version="domain v12",
        scenario="Truncated JSON media of a valid v12 ledger dump.",
        expected="拒绝：JSON 解析失败，domain 打开硬失败，六表均不可读；不返回空账本。",
        outcome="不可读",
        error="JSON 语法错误（storage-domain 打开拒绝；非 MemoryErrorCode，且不得以备份跳过）",
    )
    w.json(
        "corrupted/ledger/version-8.json",
        {**ledger_document(9, False), "fixture": "ledger-version-8", "domainVersion": 8},
        category="ledger", kind="corrupt", schema=SCHEMA_LEDGER_CORRUPT, version="domain v8 (unsupported)",
        scenario="Media declares domain version 8, outside current version 12 and compatibleVersions [11,10,9].",
        expected="拒绝：domain 打开因版本不兼容硬失败；不读取/不重写记录。",
        outcome="不可读",
        error="version-incompatible（storage-domain open 拒绝；MemoryErrorCode 枚举中无对应码，交接包未含 storage-domain 源码，故按硬拒绝验收）",
    )
    w.json(
        "corrupted/ledger/version-13.json",
        {**ledger_document(12, False), "fixture": "ledger-version-13", "domainVersion": 13},
        category="ledger", kind="corrupt", schema=SCHEMA_LEDGER_CORRUPT,
        version="domain v13 (future, unsupported)",
        scenario="Media declares future domain version 13 not in current/compatible list.",
        expected="拒绝：domain 打开因版本不兼容硬失败，不得降级按 v12 猜测读取。",
        outcome="不可读",
        error="version-incompatible（storage-domain open 拒绝；非 MemoryErrorCode）",
    )
    w.text(
        "corrupted/ledger/invalid-json.json",
        '{"domain":"dao_memory_store","domainVersion":12,"tables":}',
        category="ledger", kind="corrupt", schema=SCHEMA_LEDGER_CORRUPT, version="domain v12",
        scenario="Syntactically invalid JSON token (missing value) in ledger media.",
        expected="拒绝：JSON 解析失败，domain 打开硬失败，六表不可读。",
        outcome="不可读",
        error="JSON 语法错误（storage-domain 打开拒绝；非 MemoryErrorCode）",
    )

    # Out-of-range records split into two files for readable expectations.
    doc1 = ledger_document(12, False)
    tables1 = doc1["tables"]
    # roots: invalid status + generation 0
    tables1["roots"][root_key("mem-oob-root")] = order_dict({
        "memoryId": "mem-oob-root", "tenantId": TENANT, "workspaceId": WORKSPACE,
        "ownerId": OWNER, "generation": 0, "headRevisionId": "rev-oob-root",
        "status": "archived", "schemaVersion": 0,
    }, ROOT_ORDER)
    # revisions: invalid confidence > 1, value.text > 4096, tags > 8, kind/authority enum
    tables1["revisions"][revision_key("rev-oob")] = order_dict({
        "revisionId": "rev-oob", "memoryId": "mem-oob-root", "generation": 1,
        "schemaVersion": 1, "kind": "observation", "authority": "authoritative",
        "value": {"type": "text", "text": "x" * 4097},
        "subjectId": "desk", "facetId": "color", "sourceRefs": ["s"],
        "observedAt": -1, "recordedAt": 1, "changeReason": "oob",
        "contentHash": "h",
        "confidence": {"value": 1.5, "method": "calibration"},
        "tags": [f"t{i}" for i in range(9)],
    }, REVISION_ORDER)
    # ingest: attempt -1, status bogus, candidate.body > 4096, aliases 5, candidates 9, error 513
    tables1["ingest"]["op-oob"] = order_dict({
        "operationId": "op-oob", "tenantId": TENANT, "sourceRef": "s",
        "extractorVersion": "v", "changeReason": "oob", "status": "bogus",
        "attempt": -1,
        "candidate": {
            "subjectId": "desk", "facetId": "color", "body": "b" * 4097,
            "aliases": [f"a{i}" for i in range(5)], "lang": "x" * 36,
        },
        "candidates": [{"subjectId": "d", "facetId": "f", "body": "b"}] * 9,
        "dedupe": {"canonicalMemoryId": "", "at": -1},
        "error": "e" * 513,
    }, INGEST_ORDER)
    w.json(
        "corrupted/ledger/out-of-range-records.json",
        {**doc1, "fixture": "ledger-out-of-range-records"},
        category="ledger", kind="corrupt", schema=SCHEMA_LEDGER_CORRUPT, version="domain v12",
        scenario=(
            "Schema out-of-range values in roots/revisions/ingest: generation 0, schemaVersion 0, "
            "status archived, observedAt -1, confidence 1.5, value.text 4097, tags 9, ingest status bogus, "
            "attempt -1, candidate.body 4097, aliases 5, lang 36, candidates 9, error 513, dedupe.at -1."
        ),
        expected="拒绝：任一条记录不满足 zod 契约即导致 domain 打开硬失败（no backup-and-skip）；六表均不可读，不得跳过坏行。",
        outcome="不可读",
        error="zod/schema 校验失败（storage-domain 打开拒绝；非 MemoryErrorCode）；不得部分加载",
    )

    doc2 = ledger_document(12, False)
    tables2 = doc2["tables"]
    tables2["erasure_rules"][erasure_key("session", "x")] = erasure_record(
        "rule-oob", "session", "x", "r" * 257, -1)
    bad_alias = alias_record(
        "desk", "color", "", "not a language tag!", "nickname", "unknown",
        "", "", -1,
        normalized="different",
    )
    tables2["aliases"][SCOPE_SEGMENT + key_segment("oob")] = bad_alias
    tables2["facet_schemas"][facet_schema_key("desk", "color", 0)] = order_dict({
        "objectType": "desk", "facetId": "color", "dataType": "text",
        "sensitivity": "secret", "visibilityLayer": "public",
        "defaultVisible": "yes", "version": 0, "unit": "u" * 65,
    }, FACET_ORDER)
    w.json(
        "corrupted/ledger/out-of-range-erasure-alias-facet.json",
        {**doc2, "fixture": "ledger-out-of-range-erasure-alias-facet"},
        category="ledger", kind="corrupt", schema=SCHEMA_LEDGER_CORRUPT, version="domain v12",
        scenario=(
            "Schema out-of-range values in erasure_rules/aliases/facet_schemas: targetType session, "
            "reason 257, createdAt -1; alias empty text/invalid lang/unknown kind+status/empty sourceRef+reason/negative time/"
            "normalized mismatch; facet sensitivity secret, visibilityLayer public, defaultVisible string, version 0, unit 65."
        ),
        expected="拒绝：任一条记录违反 schema 即 domain 打开硬失败；不得部分修复或忽略。",
        outcome="不可读",
        error="zod/schema 校验失败（storage-domain 打开拒绝；非 MemoryErrorCode）",
    )

    # Dangling head: schema-valid media whose root points at a missing revision.
    doc3 = ledger_document(12, False)
    doc3["fixture"] = "ledger-dangling-head"
    doc3["tables"]["roots"][root_key("mem-dangling")] = root_record(
        "mem-dangling", 1, "rev-missing", "active",
    )
    w.json(
        "corrupted/ledger/dangling-head.json", doc3,
        category="ledger", kind="corrupt", schema=SCHEMA_LEDGER_CORRUPT, version="domain v12",
        scenario="Schema-valid root whose headRevisionId (rev-missing) does not exist in revisions table.",
        expected=(
            "打开成功（schema 合法）；read(scope,'mem-dangling') 返回 {ok:false, code:'MEMORY_STORE_QUARANTINED'}；"
            "listActive 跳过该 root；其余正常记录仍可读（隔离而非清空全库）。"
        ),
        outcome="拒绝（单条读取）；其余可读",
        error="MEMORY_STORE_QUARANTINED（memory-store.ts readNow 检测 head revision 缺失）",
    )


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------

def build_all(root: Path) -> None:
    w = FixtureWriter(root)
    write_ledgers(w)
    write_erasure(w)
    write_outbox(w)
    write_vectors(w)
    write_usage_counter(w)
    write_cold(w)
    write_working_memory(w)
    write_p2(w)
    write_agent_state(w)
    write_forgetting(w)
    write_ledger_corrupt(w)
    # Deterministic marker prevents overwriting a directory that is not ours.
    (root / ".synthetic-fixtures.json").write_text(
        compact_json({
            "generator": "fixtures/rust-rewrite-synthetic/generate.py",
            "purpose": "synthetic-fixtures-root",
            "task": "T-B02",
            "seed": SEED,
        }) + "\n",
        encoding="utf-8",
    )
    # Machine-readable index for all fixture files (excluding index itself and marker).
    entries = []
    for entry in sorted(META, key=lambda item: item["path"]):
        path = root / entry["path"]
        data = path.read_bytes()
        item = dict(entry)
        item["bytes"] = len(data)
        item["sha256"] = sha256_bytes(data)
        entries.append(item)
    index = {
        "schemaVersion": 1,
        "task": "T-B02",
        "generator": "generate.py",
        "seed": SEED,
        "sourcePackage": "dao-rust-handoff-2026-12-19.zip (read-only reference)",
        "license": "MIT (DSH-DAO)",
        "dataPolicy": "All data synthetic; no real old data, personal data or secrets.",
        "platform": "Linux x86_64 verified; Windows not verified (non-blocking)",
        "layout": {
            "syntheticRoot": "fixtures/rust-rewrite-synthetic/synthetic",
            "realRootReserved": "fixtures/rust-rewrite-real",
            "overrideRule": "Real fixtures live only under fixtures/rust-rewrite-real with their own manifest; never overwrite or generate into that directory.",
        },
        "fixtures": entries,
    }
    (root / "index.json").write_text(pretty_json(index), encoding="utf-8")


def manifest_lines(root: Path) -> list[str]:
    files = sorted(p for p in root.rglob("*") if p.is_file())
    lines = []
    for path in files:
        rel = path.relative_to(root).as_posix()
        lines.append(f"{sha256_bytes(path.read_bytes())}  {rel}")
    return lines


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate deterministic synthetic DAO fixtures")
    parser.add_argument(
        "--out", default=str(Path(__file__).resolve().parent / "synthetic"),
        help="output directory (default: <script dir>/synthetic)",
    )
    parser.add_argument(
        "--manifest", default=None,
        help="optional path for SHA-256 manifest (paths relative to --out)",
    )
    parser.add_argument("--seed", type=int, default=SEED,
                        help=f"fixed random seed (must equal {SEED} for canonical output)")
    args = parser.parse_args()

    if args.seed != SEED:
        print(f"error: --seed must be {SEED}; synthetic fixture bytes are pinned to this seed", file=sys.stderr)
        return 2
    out = Path(args.out).resolve()
    parts = out.parts
    if "rust-rewrite-real" in parts:
        print("error: refusing to write into rust-rewrite-real (real fixtures are never overwritten)", file=sys.stderr)
        return 2
    if out.exists():
        if not out.is_dir():
            print(f"error: output {out} exists and is not a directory", file=sys.stderr)
            return 2
        marker = out / ".synthetic-fixtures.json"
        if any(out.iterdir()) and not marker.exists():
            print(
                f"error: refusing to replace non-empty {out} without .synthetic-fixtures.json marker",
                file=sys.stderr,
            )
            return 2

    out.parent.mkdir(parents=True, exist_ok=True)
    tmp = Path(tempfile.mkdtemp(prefix=".dao-synthetic-", dir=str(out.parent)))
    try:
        # Reset module-level metadata so repeated build in one process is safe.
        META.clear()
        RNG.seed(SEED)
        build_all(tmp)
        if out.exists():
            shutil.rmtree(out)
        os.replace(tmp, out)
    except Exception:
        shutil.rmtree(tmp, ignore_errors=True)
        raise

    lines = manifest_lines(out)
    if args.manifest is not None:
        manifest_path = Path(args.manifest).resolve()
        manifest_path.parent.mkdir(parents=True, exist_ok=True)
        manifest_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"generated {len(lines)} files in {out}")
    if args.manifest is not None:
        print(f"wrote manifest {Path(args.manifest).resolve()} ({len(lines)} entries)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
