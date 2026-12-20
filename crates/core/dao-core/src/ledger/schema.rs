// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! SQLite schema for the new-format ledger (`formatVersion = 1`).
//!
//! Physical layout: one `ledger_meta` row (explicit format version) plus the
//! six contract tables (`roots`, `revisions`, `ingest`, `erasure_rules`,
//! `facet_schemas`, `aliases`). Scalar contract fields are first-class columns
//! with NOT NULL / CHECK constraints; nested contract objects stay JSON text
//! with `json_valid` checks and are fully validated again in Rust on read.

/// Current SQLite ledger format version (independent of domain v12).
pub const LEDGER_FORMAT_VERSION: i64 = 1;

/// Domain semantics this format mirrors (`dao_memory_store` v12).
pub const DOMAIN_VERSION: i64 = 12;

/// Tables that must exist in a valid new-format ledger.
pub const LEDGER_TABLES: &[&str] = &[
    "ledger_meta",
    "roots",
    "revisions",
    "ingest",
    "erasure_rules",
    "facet_schemas",
    "aliases",
];

/// DDL for a fresh ledger. Ordering allows the deferred root-head FK and the
/// revision-requires-root trigger to reference already-created tables.
pub const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS ledger_meta (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    formatVersion INTEGER NOT NULL,
    domainVersion INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS revisions (
    revisionId TEXT PRIMARY KEY CHECK (length(revisionId) >= 1),
    memoryId TEXT NOT NULL CHECK (length(memoryId) >= 1),
    generation INTEGER NOT NULL CHECK (generation >= 1),
    schemaVersion INTEGER NOT NULL CHECK (schemaVersion >= 1),
    kind TEXT NOT NULL CHECK (kind IN ('observation','measure','score','claim','stance','episodeRef','procedureRef','derived')),
    authority TEXT NOT NULL CHECK (authority IN ('authoritative','inferred','derived')),
    value TEXT NOT NULL CHECK (json_valid(value) AND json_type(value) = 'object'),
    subjectId TEXT NOT NULL CHECK (length(subjectId) BETWEEN 1 AND 128),
    facetId TEXT NOT NULL CHECK (length(facetId) BETWEEN 1 AND 128),
    objectType TEXT CHECK (objectType IS NULL OR length(objectType) BETWEEN 1 AND 128),
    space TEXT CHECK (space IS NULL OR length(space) BETWEEN 1 AND 128),
    knower TEXT CHECK (knower IS NULL OR json_valid(knower)),
    observer TEXT CHECK (observer IS NULL OR json_valid(observer)),
    sourceRefs TEXT NOT NULL CHECK (CASE WHEN json_valid(sourceRefs) THEN json_type(sourceRefs) = 'array' AND json_array_length(sourceRefs) >= 1 ELSE 0 END),
    producer TEXT CHECK (producer IS NULL OR length(producer) BETWEEN 1 AND 128),
    producerVersion TEXT CHECK (producerVersion IS NULL OR length(producerVersion) BETWEEN 1 AND 64),
    derivation TEXT CHECK (derivation IS NULL OR json_valid(derivation)),
    comparabilityKey TEXT CHECK (comparabilityKey IS NULL OR length(comparabilityKey) BETWEEN 1 AND 128),
    fusionPolicyVersion TEXT CHECK (fusionPolicyVersion IS NULL OR length(fusionPolicyVersion) BETWEEN 1 AND 64),
    scaleVersion TEXT CHECK (scaleVersion IS NULL OR length(scaleVersion) BETWEEN 1 AND 64),
    computedAt INTEGER CHECK (computedAt IS NULL OR computedAt >= 0),
    observedAt INTEGER NOT NULL CHECK (observedAt >= 0),
    validFrom INTEGER CHECK (validFrom IS NULL OR validFrom >= 0),
    validTo INTEGER CHECK (validTo IS NULL OR validTo >= 0),
    recordedAt INTEGER NOT NULL CHECK (recordedAt >= 0),
    relationType TEXT CHECK (relationType IS NULL OR relationType IN ('supplement','supersede','contradict','derive')),
    relationRefs TEXT CHECK (relationRefs IS NULL OR (CASE WHEN json_valid(relationRefs) THEN json_type(relationRefs) = 'array' ELSE 0 END)),
    supersedesRevisionId TEXT,
    confidence TEXT CHECK (confidence IS NULL OR json_valid(confidence)),
    allowedUses TEXT CHECK (allowedUses IS NULL OR (CASE WHEN json_valid(allowedUses) THEN json_type(allowedUses) = 'array' ELSE 0 END)),
    forbiddenUses TEXT CHECK (forbiddenUses IS NULL OR (CASE WHEN json_valid(forbiddenUses) THEN json_type(forbiddenUses) = 'array' ELSE 0 END)),
    retentionClass TEXT CHECK (retentionClass IS NULL OR retentionClass IN ('session','short','long','permanent')),
    expiresAt INTEGER CHECK (expiresAt IS NULL OR expiresAt >= 0),
    erasureRuleId TEXT CHECK (erasureRuleId IS NULL OR length(erasureRuleId) BETWEEN 1 AND 128),
    changeReason TEXT NOT NULL CHECK (length(changeReason) BETWEEN 1 AND 256),
    tags TEXT CHECK (tags IS NULL OR (CASE WHEN json_valid(tags) THEN json_type(tags) = 'array' AND json_array_length(tags) <= 8 ELSE 0 END)),
    contentHash TEXT NOT NULL CHECK (length(contentHash) >= 1),
    evidenceSnapshot TEXT CHECK (evidenceSnapshot IS NULL OR json_valid(evidenceSnapshot)),
    sources TEXT CHECK (sources IS NULL OR (CASE WHEN json_valid(sources) THEN json_type(sources) = 'array' ELSE 0 END)),
    disagreement TEXT CHECK (disagreement IS NULL OR json_valid(disagreement)),
    minorityViews TEXT CHECK (minorityViews IS NULL OR (CASE WHEN json_valid(minorityViews) THEN json_type(minorityViews) = 'array' ELSE 0 END)),
    FOREIGN KEY (supersedesRevisionId) REFERENCES revisions(revisionId) DEFERRABLE INITIALLY DEFERRED
);

CREATE TABLE IF NOT EXISTS roots (
    memoryId TEXT NOT NULL CHECK (length(memoryId) >= 1),
    tenantId TEXT NOT NULL CHECK (length(tenantId) >= 1),
    workspaceId TEXT NOT NULL CHECK (length(workspaceId) >= 1),
    ownerId TEXT NOT NULL CHECK (length(ownerId) >= 1),
    generation INTEGER NOT NULL CHECK (generation >= 1),
    headRevisionId TEXT NOT NULL CHECK (length(headRevisionId) >= 1),
    status TEXT NOT NULL CHECK (status IN ('candidate','review','active','superseded','retracted','deleted')),
    schemaVersion INTEGER NOT NULL CHECK (schemaVersion >= 1),
    erasureReceipt TEXT,
    PRIMARY KEY (tenantId, workspaceId, ownerId, memoryId),
    FOREIGN KEY (headRevisionId) REFERENCES revisions(revisionId) DEFERRABLE INITIALLY DEFERRED
);

CREATE TABLE IF NOT EXISTS ingest (
    operationId TEXT PRIMARY KEY CHECK (length(operationId) >= 1),
    tenantId TEXT NOT NULL CHECK (length(tenantId) >= 1),
    sourceRef TEXT NOT NULL CHECK (length(sourceRef) >= 1),
    extractorVersion TEXT NOT NULL CHECK (length(extractorVersion) >= 1),
    changeReason TEXT NOT NULL CHECK (length(changeReason) BETWEEN 1 AND 256),
    candidate TEXT CHECK (candidate IS NULL OR json_valid(candidate)),
    candidates TEXT CHECK (candidates IS NULL OR (CASE WHEN json_valid(candidates) THEN json_type(candidates) = 'array' AND json_array_length(candidates) <= 8 ELSE 0 END)),
    dedupe TEXT CHECK (dedupe IS NULL OR json_valid(dedupe)),
    status TEXT NOT NULL CHECK (status IN ('pending','leased','extracted','candidate','committed','review','retry_wait','dead_lettered')),
    leaseUntil INTEGER CHECK (leaseUntil IS NULL OR leaseUntil >= 0),
    attempt INTEGER NOT NULL CHECK (attempt >= 0),
    nextAttemptAt INTEGER CHECK (nextAttemptAt IS NULL OR nextAttemptAt >= 0),
    resultRevisionId TEXT,
    error TEXT CHECK (error IS NULL OR length(error) <= 512)
);

CREATE TABLE IF NOT EXISTS erasure_rules (
    ruleId TEXT NOT NULL CHECK (length(ruleId) >= 1),
    targetType TEXT NOT NULL CHECK (targetType IN ('memory','sourceFingerprint','scope')),
    targetId TEXT NOT NULL CHECK (length(targetId) >= 1),
    reason TEXT NOT NULL CHECK (length(reason) <= 256),
    createdAt INTEGER NOT NULL CHECK (createdAt >= 0),
    PRIMARY KEY (targetType, targetId)
);

CREATE TABLE IF NOT EXISTS facet_schemas (
    objectType TEXT NOT NULL CHECK (length(objectType) BETWEEN 1 AND 128),
    facetId TEXT NOT NULL CHECK (length(facetId) BETWEEN 1 AND 128),
    dataType TEXT NOT NULL CHECK (dataType IN ('text','number','boolean','enum','ref')),
    unit TEXT CHECK (unit IS NULL OR length(unit) <= 64),
    sensitivity TEXT NOT NULL CHECK (sensitivity IN ('public','internal','sensitive')),
    visibilityLayer TEXT NOT NULL CHECK (visibilityLayer IN ('default','probe','unknown')),
    defaultVisible INTEGER NOT NULL CHECK (defaultVisible IN (0, 1)),
    version INTEGER NOT NULL CHECK (version >= 1),
    PRIMARY KEY (objectType, facetId, version)
);

CREATE TABLE IF NOT EXISTS aliases (
    tenantId TEXT NOT NULL CHECK (length(tenantId) >= 1),
    workspaceId TEXT NOT NULL CHECK (length(workspaceId) >= 1),
    ownerId TEXT NOT NULL CHECK (length(ownerId) >= 1),
    subjectKey TEXT NOT NULL CHECK (length(subjectKey) BETWEEN 1 AND 128),
    facetKey TEXT NOT NULL CHECK (length(facetKey) <= 128),
    text TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 256),
    lang TEXT NOT NULL CHECK (length(lang) BETWEEN 1 AND 35),
    kind TEXT NOT NULL CHECK (kind IN ('pref','alt','hidden','translit')),
    normalized TEXT NOT NULL CHECK (length(normalized) BETWEEN 1 AND 256),
    sourceRef TEXT NOT NULL CHECK (length(sourceRef) >= 1),
    changeReason TEXT NOT NULL CHECK (length(changeReason) BETWEEN 1 AND 256),
    status TEXT NOT NULL CHECK (status IN ('candidate','active','retired')),
    createdAt INTEGER NOT NULL CHECK (createdAt >= 0),
    retiredAt INTEGER CHECK (retiredAt IS NULL OR retiredAt >= 0),
    PRIMARY KEY (tenantId, workspaceId, ownerId, subjectKey, facetKey, lang, kind, normalized)
);

CREATE UNIQUE INDEX IF NOT EXISTS aliases_identity
    ON aliases (tenantId, workspaceId, ownerId, subjectKey, facetKey, lower(lang), kind, normalized);

CREATE TRIGGER IF NOT EXISTS revisions_require_root
BEFORE INSERT ON revisions
WHEN NOT EXISTS (SELECT 1 FROM roots WHERE memoryId = NEW.memoryId)
BEGIN
    SELECT RAISE(ABORT, 'LEDGER_FK_REVISION_ROOT');
END;

CREATE TRIGGER IF NOT EXISTS roots_block_delete_with_revisions
BEFORE DELETE ON roots
WHEN EXISTS (SELECT 1 FROM revisions WHERE memoryId = OLD.memoryId)
BEGIN
    SELECT RAISE(ABORT, 'LEDGER_FK_ROOT_DELETE');
END;
"#;
