// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
mod common;

use std::collections::BTreeSet;
use std::fs;

use common::{
    TempDir, fixture_root, load_fixture, parse_fixture_tables, scope, valid_alias, valid_revision,
    valid_root,
};
use dao_core::ledger::{
    AliasKind, AliasRecord, AliasStatus, DOMAIN_VERSION, ErasureRule, ErasureTargetType,
    FacetSchemaRecord, IngestCandidate, IngestRecord, Ledger, LedgerBatch, LedgerErrorCode,
    MemoryStatus, RevisionRecord, RootRecord, ViolationCode, LEDGER_FORMAT_VERSION,
};
use rusqlite::{Connection, params};
use serde_json::{Value, json};

#[test]
fn fixtures_v9_to_v12_natural_and_boundary_load_and_roundtrip() {
    let scope = scope();
    let fixture_files = [
        "ledger/ledger-v9-natural.json",
        "ledger/ledger-v9-boundary.json",
        "ledger/ledger-v10-natural.json",
        "ledger/ledger-v10-boundary.json",
        "ledger/ledger-v11-natural.json",
        "ledger/ledger-v11-boundary.json",
        "ledger/ledger-v12-natural.json",
        "ledger/ledger-v12-boundary.json",
    ];
    for file in fixture_files {
        let fixture = load_fixture(file);
        assert_eq!(fixture["domain"], "dao_memory_store", "{file}");
        let tables = &fixture["tables"];
        for table in [
            "roots",
            "revisions",
            "ingest",
            "erasure_rules",
            "facet_schemas",
            "aliases",
        ] {
            assert!(
                tables[table].is_object(),
                "{file} table {table} must be present"
            );
        }
        let batch = parse_fixture_tables(tables)
            .unwrap_or_else(|error| panic!("{file} should parse: {error}"));
        let mut ledger = Ledger::open_in_memory().expect("open memory ledger");
        ledger
            .write_batch(&batch)
            .unwrap_or_else(|error| panic!("{file} should write: {error}"));

        let roots = ledger.list_roots_in_scope(&scope).expect("list roots");
        assert_eq!(
            roots.len(),
            tables["roots"].as_object().expect("roots").len(),
            "{file} root count"
        );
        for (_, record) in tables["roots"].as_object().expect("roots") {
            let expected = RootRecord::from_json(record).expect("root");
            let stored = ledger
                .get_root(&scope, &expected.memory_id)
                .expect("get root")
                .expect("root exists");
            assert_eq!(stored, expected, "{file} root roundtrip");
            assert_eq!(stored.to_json(), *record, "{file} root json roundtrip");
        }
        for (_, record) in tables["revisions"].as_object().expect("revisions") {
            let expected = RevisionRecord::from_json(record).expect("revision");
            let stored = ledger
                .get_revision(&expected.revision_id)
                .expect("get revision")
                .expect("revision exists");
            assert_eq!(stored, expected, "{file} revision roundtrip");
            assert_eq!(stored.to_json(), *record, "{file} revision json roundtrip");
        }
        for (_, record) in tables["ingest"].as_object().expect("ingest") {
            let expected = IngestRecord::from_json(record).expect("ingest");
            let stored = ledger
                .get_ingest(&expected.operation_id)
                .expect("get ingest")
                .expect("ingest exists");
            assert_eq!(stored, expected, "{file} ingest roundtrip");
            assert_eq!(stored.to_json(), *record, "{file} ingest json roundtrip");
        }
        for (_, record) in tables["erasure_rules"].as_object().expect("erasure_rules") {
            let expected = ErasureRule::from_json(record).expect("erasure rule");
            let stored = ledger
                .get_erasure_rule(expected.target_type, &expected.target_id)
                .expect("get erasure")
                .expect("erasure exists");
            assert_eq!(stored, expected, "{file} erasure roundtrip");
            assert_eq!(stored.to_json(), *record, "{file} erasure json roundtrip");
        }
        for (_, record) in tables["facet_schemas"]
            .as_object()
            .expect("facet_schemas")
        {
            let expected = FacetSchemaRecord::from_json(record).expect("facet schema");
            let stored = ledger
                .get_facet_schema(&expected.object_type, &expected.facet_id, expected.version)
                .expect("get facet schema")
                .expect("facet schema exists");
            assert_eq!(stored, expected, "{file} facet schema roundtrip");
            assert_eq!(
                stored.to_json(),
                *record,
                "{file} facet schema json roundtrip"
            );
        }
        for (_, record) in tables["aliases"].as_object().expect("aliases") {
            let expected = AliasRecord::from_json(record).expect("alias");
            let stored = ledger
                .get_alias(
                    &scope,
                    &expected.subject_key,
                    &expected.facet_key,
                    &expected.lang,
                    expected.kind,
                    &expected.normalized,
                )
                .expect("get alias")
                .expect("alias exists");
            assert_eq!(stored, expected, "{file} alias roundtrip");
            assert_eq!(stored.to_json(), *record, "{file} alias json roundtrip");
        }

        // Active roots are readable through the erasure-aware read gate.
        let some_root = roots
            .iter()
            .find(|root| root.status == MemoryStatus::Active)
            .unwrap_or_else(|| panic!("{file} should contain an active root"));
        let (stored_root, stored_revision) = ledger
            .read_memory(&scope, &some_root.memory_id)
            .unwrap_or_else(|error| panic!("{file} read active memory: {error}"));
        assert_eq!(stored_root.head_revision_id, stored_revision.revision_id);

        // v12 boundary exercises history chains, erasure and retired aliases.
        if file == "ledger/ledger-v12-boundary.json" {
            let history = ledger
                .read_history(&scope, "mem-boundary-superseded")
                .expect("superseded history");
            assert_eq!(history.len(), 2);
            assert_eq!(history[0].revision_id, "rev-boundary-superseded-1");
            assert_eq!(history[1].revision_id, "rev-boundary-superseded-2");

            let erased = ledger
                .read_memory(&scope, "mem-boundary-deleted")
                .expect_err("erased/deleted memory must be refused");
            assert_eq!(erased.code(), LedgerErrorCode::MemoryNotFound);
            let rule = ledger
                .check_erasure(&scope, "mem-boundary-deleted")
                .expect("check erasure")
                .expect("erasure rule hit");
            assert_eq!(rule.rule_id, "rule-synth-boundary-max");

            let source_rule = ledger
                .check_source_erasure(&scope, "session:synth-boundary#99")
                .expect("check source erasure")
                .expect("source erasure hit");
            assert_eq!(source_rule.target_type, ErasureTargetType::SourceFingerprint);

            let live = ledger
                .list_aliases(&scope, "desk", None)
                .expect("list live aliases");
            assert_eq!(live.len(), 2);
            assert!(live.iter().all(|alias| alias.status != AliasStatus::Retired));
            let retired = ledger
                .get_alias(
                    &scope,
                    "desk",
                    "",
                    "en-US",
                    AliasKind::Hidden,
                    "desk color",
                )
                .expect("get retired alias")
                .expect("retired alias preserved");
            assert_eq!(retired.status, AliasStatus::Retired);
            assert_eq!(retired.retired_at, Some(1_800_000_000_100));
        }
    }
}

#[test]
fn corrupted_fixture_records_are_rejected_with_stable_codes() {
    // Records fixture: schema-invalid root/revision/ingest values fail parsing.
    let records = load_fixture("corrupted/ledger/out-of-range-records.json");
    let error = parse_fixture_tables(&records["tables"]).expect_err("out-of-range records rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);

    let root_oob = &records["tables"]["roots"]["22-dGVuYW50LXN5bnRoLTAwMQ26-d29ya3NwYWNlLXN5bnRoLTAwMQ20-b3duZXItc3ludGgtMDAx16-bWVtLW9vYi1yb290"];
    let error = RootRecord::from_json(root_oob).expect_err("oob root rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);

    let revision_oob = &records["tables"]["revisions"]["10-cmV2LW9vYg"];
    let error = RevisionRecord::from_json(revision_oob).expect_err("oob revision rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);

    let ingest_oob = &records["tables"]["ingest"]["op-oob"];
    let error = IngestRecord::from_json(ingest_oob).expect_err("oob ingest rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);

    // Erasure / alias / facet fixture: each invalid record is rejected loudly.
    let mixed = load_fixture("corrupted/ledger/out-of-range-erasure-alias-facet.json");
    let erasure_oob = &mixed["tables"]["erasure_rules"]["session-2-eA"];
    let error = ErasureRule::from_json(erasure_oob).expect_err("oob erasure rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);

    let facet_oob = &mixed["tables"]["facet_schemas"]["6-ZGVzaw7-Y29sb3I0"];
    let error = FacetSchemaRecord::from_json(facet_oob).expect_err("oob facet rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);

    let alias_oob = &mixed["tables"]["aliases"]
        ["22-dGVuYW50LXN5bnRoLTAwMQ26-d29ya3NwYWNlLXN5bnRoLTAwMQ20-b3duZXItc3ludGgtMDAx4-b29i"];
    let error = AliasRecord::from_json(alias_oob).expect_err("oob alias rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);

    // Dangling head via the batch API is refused by deferred FK validation.
    let dangling = load_fixture("corrupted/ledger/dangling-head.json");
    let batch = parse_fixture_tables(&dangling["tables"]).expect("dangling fixture parses");
    let mut ledger = Ledger::open_in_memory().expect("open memory ledger");
    let error = ledger
        .write_batch(&batch)
        .expect_err("dangling head must fail commit");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);
    assert!(ledger.list_roots_in_scope(&scope()).expect("roots").is_empty());
}

#[test]
fn corrupted_dangling_head_read_is_quarantined_but_others_remain_readable() {
    let temp = TempDir::new("dangling");
    let path = temp.ledger_path();
    let scope = scope();
    {
        let mut ledger = Ledger::open(&path).expect("open ledger");
        let mut batch = parse_fixture_tables(
            &load_fixture("corrupted/ledger/dangling-head.json")["tables"],
        )
        .expect("parse fixture");
        batch
            .roots
            .retain(|root| root.memory_id != "mem-dangling");
        ledger.write_batch(&batch).expect("write valid subset");
    }
    // Inject the dangling root without FK enforcement, simulating media corruption.
    {
        let conn = Connection::open(&path).expect("raw open");
        conn.execute_batch("PRAGMA foreign_keys = OFF;")
            .expect("disable fk");
        conn.execute(
            "INSERT INTO roots (memoryId, tenantId, workspaceId, ownerId, generation, headRevisionId, status, schemaVersion, erasureReceipt) VALUES (?1, ?2, ?3, ?4, 1, 'rev-missing', 'active', 1, NULL)",
            params![
                "mem-dangling",
                scope.tenant_id,
                scope.workspace_id,
                scope.owner_id
            ],
        )
        .expect("insert dangling root");
    }
    let ledger = Ledger::open(&path).expect("reopen ledger");
    let error = ledger
        .read_memory(&scope, "mem-dangling")
        .expect_err("dangling head is quarantined");
    assert_eq!(error.code(), LedgerErrorCode::MemoryStoreQuarantined);
    let (root, revision) = ledger
        .read_memory(&scope, "mem-desk-color")
        .expect("other memory remains readable");
    assert_eq!(root.memory_id, "mem-desk-color");
    assert_eq!(revision.revision_id, "rev-desk-color-1");
}

#[test]
fn version_mismatches_are_rejected_explicitly() {
    for (format_version, domain_version) in [
        (8, DOMAIN_VERSION),
        (13, DOMAIN_VERSION),
        (1, 8),
        (1, 13),
    ] {
        let temp = TempDir::new("version");
        let path = temp.ledger_path();
        let mut ledger = Ledger::open(&path).expect("open ledger");
        let revision = valid_revision("rev-v-1", "mem-v", None);
        ledger
            .commit_revision(&scope(), &revision, 1, None)
            .expect("commit");
        drop(ledger);
        {
            let conn = Connection::open(&path).expect("raw open");
            conn.execute(
                "UPDATE ledger_meta SET formatVersion = ?1, domainVersion = ?2 WHERE singleton = 1",
                params![format_version, domain_version],
            )
            .expect("corrupt meta");
        }
        let error = Ledger::open(&path).err().expect("version mismatch rejected");
        assert_eq!(
            error.code(),
            LedgerErrorCode::LedgerFormatVersionUnsupported,
            "format={format_version} domain={domain_version}"
        );
    }

    // PRAGMA user_version mismatch is also rejected.
    let temp = TempDir::new("user-version");
    let path = temp.ledger_path();
    {
        let _ledger = Ledger::open(&path).expect("open ledger");
    }
    {
        let conn = Connection::open(&path).expect("raw open");
        conn.execute_batch("PRAGMA user_version = 99;").expect("set user_version");
    }
    let error = Ledger::open(&path).err().expect("user_version mismatch rejected");
    assert_eq!(error.code(), LedgerErrorCode::LedgerFormatVersionUnsupported);
}

#[test]
fn corrupted_json_and_version_fixtures_are_read_directly() {
    let root = fixture_root();

    // Directly read the two syntactically broken JSON fixtures.
    let invalid_json = fs::read_to_string(root.join("corrupted/ledger/invalid-json.json"))
        .expect("read invalid-json fixture");
    assert!(
        serde_json::from_str::<Value>(&invalid_json).is_err(),
        "invalid-json fixture must fail JSON parsing directly"
    );
    let truncated = fs::read_to_string(root.join("corrupted/ledger/truncated.json"))
        .expect("read truncated fixture");
    assert!(
        serde_json::from_str::<Value>(&truncated).is_err(),
        "truncated fixture must fail JSON parsing directly"
    );
    assert!(
        !truncated.trim_end().ends_with('}'),
        "truncated fixture must end mid-object"
    );

    // Directly read version-8 / version-13 fixtures and drive ledger metadata rejection from them.
    for (file, expected_domain) in [
        ("corrupted/ledger/version-8.json", 8),
        ("corrupted/ledger/version-13.json", 13),
    ] {
        let fixture = load_fixture(file);
        assert_eq!(fixture["domain"], "dao_memory_store", "{file}");
        assert_eq!(fixture["domainVersion"], expected_domain, "{file}");
        assert!(fixture["tables"].is_object(), "{file} tables object");
        let domain_version = fixture["domainVersion"]
            .as_i64()
            .expect("domainVersion integer");
        let temp = TempDir::new("fixture-version");
        let path = temp.ledger_path();
        {
            let _ledger = Ledger::open(&path).expect("open ledger");
        }
        {
            let conn = Connection::open(&path).expect("raw open");
            conn.execute(
                "UPDATE ledger_meta SET formatVersion = ?1, domainVersion = ?2 WHERE singleton = 1",
                params![LEDGER_FORMAT_VERSION, domain_version],
            )
            .expect("set fixture domain version");
        }
        let error = Ledger::open(&path)
            .err()
            .expect("fixture domain version must be rejected");
        assert_eq!(
            error.code(),
            LedgerErrorCode::LedgerFormatVersionUnsupported,
            "{file}"
        );
    }
}

#[test]
fn non_ledger_database_is_not_silently_adopted() {
    let temp = TempDir::new("foreign-db");
    let path = temp.ledger_path();
    {
        let conn = Connection::open(&path).expect("raw open");
        conn.execute_batch("CREATE TABLE something_else (id INTEGER PRIMARY KEY);")
            .expect("create foreign table");
    }
    let error = Ledger::open(&path).err().expect("foreign db rejected");
    assert_eq!(error.code(), LedgerErrorCode::LedgerFormatVersionUnsupported);

    let zero_bytes = temp.path.join("zero.sqlite");
    fs::write(&zero_bytes, b"").expect("write zero-byte file");
    let ledger = Ledger::open(&zero_bytes).expect("zero-byte file initializes new ledger");
    let info = ledger.format_info().expect("format info");
    assert_eq!(info.format_version, LEDGER_FORMAT_VERSION);
    assert_eq!(info.domain_version, DOMAIN_VERSION);
    assert_eq!(info.user_version, LEDGER_FORMAT_VERSION);
}

#[test]
fn persisted_corruption_fails_loud_with_quarantined() {
    // Invalid JSON in a JSON-valued column.
    let temp = TempDir::new("bad-json");
    let path = temp.ledger_path();
    {
        let mut ledger = Ledger::open(&path).expect("open");
        ledger
            .commit_revision(&scope(), &valid_revision("rev-corrupt", "mem-corrupt", None), 1, None)
            .expect("commit");
    }
    {
        let conn = Connection::open(&path).expect("raw open");
        conn.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .expect("ignore checks");
        conn.execute(
            "UPDATE revisions SET value = '{bad json' WHERE revisionId = 'rev-corrupt'",
            [],
        )
        .expect("corrupt value json");
    }
    let error = Ledger::open(&path).err().expect("invalid JSON fails loud on open");
    assert_eq!(error.code(), LedgerErrorCode::MemoryStoreQuarantined);

    // Out-of-range persisted scalar (checks bypassed like a tampered media file).
    let temp = TempDir::new("bad-range");
    let path = temp.ledger_path();
    {
        let mut ledger = Ledger::open(&path).expect("open");
        ledger
            .commit_revision(&scope(), &valid_revision("rev-range", "mem-range", None), 1, None)
            .expect("commit");
    }
    {
        let conn = Connection::open(&path).expect("raw open");
        conn.execute_batch("PRAGMA ignore_check_constraints = ON;")
            .expect("ignore checks");
        conn.execute(
            "UPDATE roots SET generation = 0, status = 'archived' WHERE memoryId = 'mem-range'",
            [],
        )
        .expect("corrupt root row");
    }
    let error = Ledger::open(&path).err().expect("out-of-range row fails loud on open");
    assert_eq!(error.code(), LedgerErrorCode::MemoryStoreQuarantined);

    // Contract-invalid nested JSON that still satisfies SQL CHECKs fails on read.
    let temp = TempDir::new("bad-nested");
    let path = temp.ledger_path();
    {
        let mut ledger = Ledger::open(&path).expect("open");
        ledger
            .commit_revision(&scope(), &valid_revision("rev-nested", "mem-nested", None), 1, None)
            .expect("commit");
    }
    {
        let conn = Connection::open(&path).expect("raw open");
        conn.execute(
            "UPDATE revisions SET allowedUses = '[\"bogus\"]' WHERE revisionId = 'rev-nested'",
            [],
        )
        .expect("corrupt nested enum");
    }
    let ledger = Ledger::open(&path).expect("SQL-valid but contract-invalid row opens");
    let error = ledger
        .get_revision("rev-nested")
        .expect_err("invalid nested enum fails loud on read");
    assert_eq!(error.code(), LedgerErrorCode::MemoryStoreQuarantined);

    // Truncated SQLite media.
    let temp = TempDir::new("truncated");
    let path = temp.ledger_path();
    {
        let mut ledger = Ledger::open(&path).expect("open");
        for index in 0..20 {
            let revision = valid_revision(
                &format!("rev-trunc-{index}"),
                &format!("mem-trunc-{index}"),
                None,
            );
            ledger
                .commit_revision(&scope(), &revision, 1, None)
                .expect("commit");
        }
    }
    let bytes = fs::read(&path).expect("read db");
    assert!(bytes.len() > 4096);
    fs::write(&path, &bytes[..bytes.len() / 2]).expect("truncate db");
    let error = Ledger::open(&path).err().expect("truncated db rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryStoreQuarantined);
}

#[test]
fn length_limits_and_alias_governance() {
    // Ingest candidate aliases: 64 accepted, 65 rejected; max 4 aliases.
    let candidate = IngestCandidate::from_json(
        &json!({
            "subjectId": "desk",
            "facetId": "color",
            "body": "body",
            "aliases": ["a".repeat(64)]
        }),
        "candidate",
    )
    .expect("64-char alias accepted");
    assert_eq!(candidate.aliases.as_ref().expect("aliases")[0].len(), 64);
    candidate.validate().expect("64-char alias validates");

    let error = IngestCandidate::from_json(
        &json!({
            "subjectId": "desk",
            "facetId": "color",
            "body": "body",
            "aliases": ["a".repeat(65)]
        }),
        "candidate",
    )
    .expect_err("65-char alias rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);

    let error = IngestCandidate::from_json(
        &json!({
            "subjectId": "desk",
            "facetId": "color",
            "body": "body",
            "aliases": ["a", "b", "c", "d", "e"]
        }),
        "candidate",
    )
    .expect_err("5 aliases rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);

    let error = IngestCandidate::from_json(
        &json!({
            "subjectId": "desk",
            "facetId": "color",
            "body": "x".repeat(4097)
        }),
        "candidate",
    )
    .expect_err("4097-char body rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);

    // Alias record text limit is 256.
    let text_256 = "a".repeat(256);
    let alias_256 = valid_alias(
        "desk",
        "color",
        &text_256,
        &text_256,
        "en",
        AliasKind::Alt,
        AliasStatus::Active,
        "limit ok",
    );
    alias_256.validate().expect("256-char alias text accepted");
    let mut alias_257 = alias_256.clone();
    alias_257.text = "a".repeat(257);
    alias_257.normalized = "a".repeat(257);
    let error = alias_257
        .validate()
        .expect_err("257-char alias text rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);

    // Governance: NFKC normalization, BCP-47 language, blank source/change reason.
    let mut ledger = Ledger::open_in_memory().expect("open memory ledger");
    let normalized = valid_alias(
        "desk",
        "",
        "Ｄｅｓｋ  Ｃｏｌｏｒ",
        "desk color",
        "en-US",
        AliasKind::Hidden,
        AliasStatus::Retired,
        "fullwidth normalized",
    );
    ledger.put_alias(&normalized).expect("NFKC alias accepted");

    let mut bad_alias = valid_alias(
        "desk",
        "color",
        "colour",
        "colour",
        "en",
        AliasKind::Alt,
        AliasStatus::Active,
        "bad alias",
    );
    bad_alias.normalized = "different".to_owned();
    bad_alias.lang = "not a language tag!".to_owned();
    bad_alias.source_ref = "   ".to_owned();
    bad_alias.change_reason = "   ".to_owned();
    let error = ledger.put_alias(&bad_alias).expect_err("governance rejects alias");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);
    assert_eq!(
        error.violations(),
        &[
            ViolationCode::MissingSource,
            ViolationCode::MissingChangeReason,
            ViolationCode::InvalidAliasText,
            ViolationCode::InvalidLanguage,
        ]
    );
}

#[test]
fn duplicate_keys_foreign_keys_and_atomic_commit() {
    let mut ledger = Ledger::open_in_memory().expect("open memory ledger");
    let scope = scope();

    let generation = ledger
        .commit_revision(&scope, &valid_revision("rev-a-1", "mem-a", None), 1, None)
        .expect("commit first");
    assert_eq!(generation, 1);
    ledger
        .commit_revision(&scope, &valid_revision("rev-b-1", "mem-b", None), 1, None)
        .expect("commit second memory");

    // Wrong generation conflicts.
    let error = ledger
        .commit_revision(&scope, &valid_revision("rev-a-x", "mem-a", Some("rev-a-1")), 3, None)
        .expect_err("stale generation conflicts");
    assert_eq!(error.code(), LedgerErrorCode::MemoryConflict);

    // Supersedes mismatch is a governance refusal and leaves the root untouched.
    let error = ledger
        .commit_revision(&scope, &valid_revision("rev-a-x", "mem-a", None), 2, None)
        .expect_err("supersedes mismatch");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);
    assert_eq!(error.violations(), &[ViolationCode::SupersedesMismatch]);
    let root = ledger.get_root(&scope, "mem-a").expect("root").expect("exists");
    assert_eq!(root.generation, 1);
    assert_eq!(root.head_revision_id, "rev-a-1");

    // Duplicate revision id is rejected before root upsert; root stays at generation 1.
    let error = ledger
        .commit_revision(&scope, &valid_revision("rev-b-1", "mem-a", Some("rev-a-1")), 2, None)
        .expect_err("duplicate revision id conflicts");
    assert_eq!(error.code(), LedgerErrorCode::MemoryConflict);
    let root = ledger.get_root(&scope, "mem-a").expect("root").expect("exists");
    assert_eq!(root.generation, 1);
    assert_eq!(root.head_revision_id, "rev-a-1");
    let (_, revision) = ledger.read_memory(&scope, "mem-a").expect("read original");
    assert_eq!(revision.revision_id, "rev-a-1");

    // Foreign key / reference integrity: missing supersedes target.
    let mut bad_supersedes = valid_revision("rev-a-2", "mem-a", Some("rev-missing"));
    bad_supersedes.generation = 2;
    let error = ledger
        .commit_revision(&scope, &bad_supersedes, 2, None)
        .expect_err("missing supersedes target rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);

    // Batch: orphan revision (no root) is rejected by the revision trigger.
    let orphan_batch = LedgerBatch {
        revisions: vec![valid_revision("rev-orphan", "mem-orphan", None)],
        ..LedgerBatch::default()
    };
    let error = ledger.write_batch(&orphan_batch).expect_err("orphan revision rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);
    assert!(ledger.get_revision("rev-orphan").expect("get").is_none());

    // Batch: root whose head revision is missing is rejected at commit.
    let dangling_batch = LedgerBatch {
        roots: vec![valid_root("mem-dangling", "rev-missing-head")],
        ..LedgerBatch::default()
    };
    let error = ledger.write_batch(&dangling_batch).expect_err("missing head rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);
    assert!(ledger.get_root(&scope, "mem-dangling").expect("get").is_none());

    // Batch: duplicate root key conflicts.
    let duplicate_batch = LedgerBatch {
        roots: vec![
            valid_root("mem-dup", "rev-a-1"),
            valid_root("mem-dup", "rev-b-1"),
        ],
        ..LedgerBatch::default()
    };
    let error = ledger.write_batch(&duplicate_batch).expect_err("duplicate root rejected");
    assert_eq!(error.code(), LedgerErrorCode::MemoryConflict);

    // Alias identity is idempotently replaced, not duplicated.
    let first = valid_alias(
        "desk",
        "color",
        "colour",
        "colour",
        "en",
        AliasKind::Alt,
        AliasStatus::Active,
        "first write",
    );
    ledger.put_alias(&first).expect("put alias");
    let mut second = first.clone();
    second.text = "Colour".to_owned();
    second.change_reason = "second write".to_owned();
    ledger.put_alias(&second).expect("replace alias");
    let live = ledger
        .list_aliases(&scope, "desk", Some("color"))
        .expect("list aliases");
    assert_eq!(live.len(), 1);
    let stored = ledger
        .get_alias(&scope, "desk", "color", "EN", AliasKind::Alt, "colour")
        .expect("get alias")
        .expect("alias exists");
    assert_eq!(stored.text, "Colour");
    assert_eq!(stored.change_reason, "second write");
}

#[test]
fn governance_revision_violations_and_capacity_codes() {
    let scope = scope();
    let mut ledger = Ledger::open_in_memory().expect("open memory ledger");

    let bad_score = RevisionRecord::from_json(&json!({
        "revisionId": "rev-bad-score",
        "memoryId": "mem-bad-score",
        "generation": 1,
        "schemaVersion": 1,
        "kind": "score",
        "authority": "authoritative",
        "value": { "type": "number", "number": 7, "unit": "score" },
        "subjectId": "desk",
        "facetId": "comfort",
        "sourceRefs": ["session:test#0"],
        "observedAt": 10,
        "recordedAt": 10,
        "changeReason": "not a score reason",
        "allowedUses": ["fact"],
        "contentHash": "sha256:test"
    }))
    .expect("schema-valid bad score");
    let error = ledger
        .commit_revision(&scope, &bad_score, 1, None)
        .expect_err("governance rejects score");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);
    assert_eq!(
        error.violations(),
        &[
            ViolationCode::ScoreIntoFact,
            ViolationCode::MissingKnower,
            ViolationCode::MissingScale,
            ViolationCode::MissingReferenceFrame,
            ViolationCode::ForbiddenUse,
            ViolationCode::InvalidChangeReason,
        ]
    );

    let bad_measure = RevisionRecord::from_json(&json!({
        "revisionId": "rev-bad-measure",
        "memoryId": "mem-bad-measure",
        "generation": 1,
        "schemaVersion": 1,
        "kind": "measure",
        "authority": "inferred",
        "value": { "type": "number", "number": 4, "unit": "kg" },
        "subjectId": "desk",
        "facetId": "weight",
        "sourceRefs": ["session:test#0"],
        "observedAt": 10,
        "recordedAt": 10,
        "changeReason": "measure write",
        "contentHash": "sha256:test"
    }))
    .expect("schema-valid bad measure");
    let error = ledger
        .commit_revision(&scope, &bad_measure, 1, None)
        .expect_err("governance rejects measure");
    assert_eq!(
        error.violations(),
        &[
            ViolationCode::MissingSources,
            ViolationCode::MissingDerivation,
            ViolationCode::MissingComparability,
        ]
    );

    // Capacity bounds produce the two baseline capacity codes.
    let options = dao_core::ledger::LedgerOptions {
        capacity: dao_core::ledger::StoreCapacity {
            max_roots: 1,
            max_revisions: 2,
            max_ingest: 1,
            max_erasure_rules: 1,
            max_facet_schemas: 1,
            max_aliases: 1,
            max_aliases_per_facet: 1,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut capped = Ledger::open_in_memory_with_options(options).expect("open capped ledger");
    capped
        .commit_revision(&scope, &valid_revision("rev-cap-1", "mem-cap-1", None), 1, None)
        .expect("first root fits");
    let error = capped
        .commit_revision(&scope, &valid_revision("rev-cap-2", "mem-cap-2", None), 1, None)
        .expect_err("root capacity exceeded");
    assert_eq!(error.code(), LedgerErrorCode::MemoryCapacityExceeded);

    let ingest = IngestRecord::from_json(&json!({
        "operationId": "op-cap-1",
        "tenantId": scope.tenant_id,
        "sourceRef": "session:test#1",
        "extractorVersion": "v1",
        "changeReason": "cap test",
        "status": "pending",
        "attempt": 0
    }))
    .expect("ingest");
    capped.put_ingest(&ingest).expect("first ingest fits");
    let mut second_ingest = ingest.clone();
    second_ingest.operation_id = "op-cap-2".to_owned();
    let error = capped.put_ingest(&second_ingest).expect_err("ingest queue full");
    assert_eq!(error.code(), LedgerErrorCode::MemoryQueueFull);

    let alias = valid_alias(
        "desk",
        "color",
        "colour",
        "colour",
        "en",
        AliasKind::Alt,
        AliasStatus::Active,
        "cap alias",
    );
    capped.put_alias(&alias).expect("first alias fits");
    let other_alias = valid_alias(
        "desk",
        "color",
        "color",
        "color",
        "en",
        AliasKind::Alt,
        AliasStatus::Active,
        "cap alias 2",
    );
    let error = capped.put_alias(&other_alias).expect_err("alias capacity exceeded");
    assert_eq!(error.code(), LedgerErrorCode::MemoryCapacityExceeded);
}

#[test]
fn scope_erasure_blocks_reads_and_writes() {
    let mut ledger = Ledger::open_in_memory().expect("open memory ledger");
    let scope = scope();
    let erasure_fixture = load_fixture("erasure/erasure-boundary.json");
    let scope_record = erasure_fixture["records"]
        .as_object()
        .expect("records")
        .values()
        .find(|record| record["targetType"] == "scope")
        .expect("scope erasure record");
    let scope_rule = ErasureRule::from_json(scope_record).expect("scope erasure rule");
    assert_eq!(scope_rule.target_id, "22-dGVuYW50LXN5bnRoLTAwMQ26-d29ya3NwYWNlLXN5bnRoLTAwMQ20-b3duZXItc3ludGgtMDAx");
    ledger.apply_erasure(&scope_rule).expect("apply scope erasure");

    let error = ledger
        .commit_revision(&scope, &valid_revision("rev-erased", "mem-erased", None), 1, None)
        .expect_err("erased scope refuses commit");
    assert_eq!(error.code(), LedgerErrorCode::MemoryNotFound);

    let alias = valid_alias(
        "desk",
        "color",
        "colour",
        "colour",
        "en",
        AliasKind::Alt,
        AliasStatus::Active,
        "erased scope alias",
    );
    let error = ledger.put_alias(&alias).expect_err("erased scope refuses alias");
    assert_eq!(error.code(), LedgerErrorCode::MemoryNotFound);

    let error = ledger
        .read_memory(&scope, "mem-anything")
        .expect_err("erased scope refuses read");
    assert_eq!(error.code(), LedgerErrorCode::MemoryNotFound);
}

const WRITE_SIDE_CODE_ORDER: [&str; 18] = [
    "MISSING_SOURCE",
    "MISSING_CHANGE_REASON",
    "SCORE_INTO_FACT",
    "DERIVED_INTO_FACT",
    "MISSING_KNOWER",
    "MISSING_SCALE",
    "MISSING_REFERENCE_FRAME",
    "MISSING_SOURCES",
    "MISSING_DERIVATION",
    "MISSING_COMPARABILITY",
    "MISSING_RELATION_REF",
    "FORBIDDEN_USE",
    "INVALID_VALUE_TYPE",
    "INVALID_TIME_WINDOW",
    "SUPERSEDES_MISMATCH",
    "INVALID_ALIAS_TEXT",
    "INVALID_LANGUAGE",
    "INVALID_CHANGE_REASON",
];

#[test]
fn governance_all_18_codes_trigger_and_full_order() {
    let scope = scope();
    let mut ledger = Ledger::open_in_memory().expect("open memory ledger");
    let mut observed: BTreeSet<&'static str> = BTreeSet::new();

    let mut record = |violations: &[ViolationCode]| {
        for violation in violations {
            observed.insert(violation.as_str());
        }
    };

    let bad_score = RevisionRecord::from_json(&json!({
        "revisionId": "rev-g-score",
        "memoryId": "mem-g-score",
        "generation": 1,
        "schemaVersion": 1,
        "kind": "score",
        "authority": "authoritative",
        "value": { "type": "number", "number": 7, "unit": "score" },
        "subjectId": "desk",
        "facetId": "comfort",
        "sourceRefs": ["session:test#0"],
        "observedAt": 10,
        "recordedAt": 10,
        "changeReason": "not a score reason",
        "allowedUses": ["fact"],
        "contentHash": "sha256:test"
    }))
    .expect("score");
    let error = ledger
        .commit_revision(&scope, &bad_score, 1, None)
        .expect_err("score refused");
    assert_eq!(error.code(), LedgerErrorCode::MemoryInputInvalid);
    record(error.violations());

    let bad_measure = RevisionRecord::from_json(&json!({
        "revisionId": "rev-g-measure",
        "memoryId": "mem-g-measure",
        "generation": 1,
        "schemaVersion": 1,
        "kind": "measure",
        "authority": "inferred",
        "value": { "type": "number", "number": 4, "unit": "kg" },
        "subjectId": "desk",
        "facetId": "weight",
        "sourceRefs": ["session:test#0"],
        "observedAt": 10,
        "recordedAt": 10,
        "changeReason": "measure",
        "contentHash": "sha256:test"
    }))
    .expect("measure");
    let error = ledger
        .commit_revision(&scope, &bad_measure, 1, None)
        .expect_err("measure refused");
    record(error.violations());

    let bad_derived = RevisionRecord::from_json(&json!({
        "revisionId": "rev-g-derived",
        "memoryId": "mem-g-derived",
        "generation": 1,
        "schemaVersion": 1,
        "kind": "derived",
        "authority": "authoritative",
        "value": { "type": "text", "text": "derived body" },
        "subjectId": "desk",
        "facetId": "summary",
        "sourceRefs": ["session:test#0"],
        "derivation": {
            "derivedFrom": ["rev-g-score"],
            "derivator": "test",
            "derivatorVersion": "1"
        },
        "observedAt": 10,
        "recordedAt": 10,
        "changeReason": "derived",
        "contentHash": "sha256:test"
    }))
    .expect("derived");
    let error = ledger
        .commit_revision(&scope, &bad_derived, 1, None)
        .expect_err("derived refused");
    assert_eq!(error.violations(), &[ViolationCode::DerivedIntoFact]);
    record(error.violations());

    let bad_stance = RevisionRecord::from_json(&json!({
        "revisionId": "rev-g-stance",
        "memoryId": "mem-g-stance",
        "generation": 1,
        "schemaVersion": 1,
        "kind": "stance",
        "authority": "inferred",
        "value": { "type": "text", "text": "stance body" },
        "subjectId": "desk",
        "facetId": "opinion",
        "knower": { "knowerId": "k1", "knowerType": "person" },
        "sourceRefs": ["session:test#0"],
        "observedAt": 10,
        "recordedAt": 10,
        "changeReason": "stance",
        "contentHash": "sha256:test"
    }))
    .expect("stance");
    let error = ledger
        .commit_revision(&scope, &bad_stance, 1, None)
        .expect_err("stance refused");
    assert_eq!(error.violations(), &[ViolationCode::MissingRelationRef]);
    record(error.violations());

    let bad_episode = RevisionRecord::from_json(&json!({
        "revisionId": "rev-g-episode",
        "memoryId": "mem-g-episode",
        "generation": 1,
        "schemaVersion": 1,
        "kind": "episodeRef",
        "authority": "inferred",
        "value": { "type": "text", "text": "not a ref" },
        "subjectId": "desk",
        "facetId": "episode",
        "sourceRefs": ["session:test#0"],
        "observedAt": 10,
        "recordedAt": 10,
        "changeReason": "episode",
        "contentHash": "sha256:test"
    }))
    .expect("episodeRef");
    let error = ledger
        .commit_revision(&scope, &bad_episode, 1, None)
        .expect_err("episodeRef refused");
    assert_eq!(error.violations(), &[ViolationCode::InvalidValueType]);
    record(error.violations());

    let bad_window = RevisionRecord::from_json(&json!({
        "revisionId": "rev-g-window",
        "memoryId": "mem-g-window",
        "generation": 1,
        "schemaVersion": 1,
        "kind": "observation",
        "authority": "inferred",
        "value": { "type": "text", "text": "window body" },
        "subjectId": "desk",
        "facetId": "color",
        "sourceRefs": ["session:test#0"],
        "observedAt": 10,
        "recordedAt": 10,
        "validFrom": 100,
        "validTo": 100,
        "changeReason": "window",
        "contentHash": "sha256:test"
    }))
    .expect("window revision");
    let error = ledger
        .commit_revision(&scope, &bad_window, 1, None)
        .expect_err("time window refused");
    assert_eq!(error.violations(), &[ViolationCode::InvalidTimeWindow]);
    record(error.violations());

    let mut bad_alias = valid_alias(
        "desk",
        "color",
        "colour",
        "colour",
        "en",
        AliasKind::Alt,
        AliasStatus::Active,
        "alias",
    );
    bad_alias.normalized = "different".to_owned();
    bad_alias.lang = "not a language tag!".to_owned();
    bad_alias.source_ref = "   ".to_owned();
    bad_alias.change_reason = "   ".to_owned();
    let error = ledger
        .put_alias(&bad_alias)
        .expect_err("alias refused by governance");
    assert_eq!(
        error.violations(),
        &[
            ViolationCode::MissingSource,
            ViolationCode::MissingChangeReason,
            ViolationCode::InvalidAliasText,
            ViolationCode::InvalidLanguage,
        ]
    );
    record(error.violations());

    let bad_ingest = IngestRecord::from_json(&json!({
        "operationId": "op-g-ingest",
        "tenantId": scope.tenant_id,
        "sourceRef": "   ",
        "extractorVersion": "v1",
        "changeReason": "   ",
        "status": "pending",
        "attempt": 0
    }))
    .expect("ingest record");
    let error = ledger
        .put_ingest(&bad_ingest)
        .expect_err("ingest refused by governance");
    assert_eq!(
        error.violations(),
        &[
            ViolationCode::MissingSource,
            ViolationCode::MissingChangeReason,
        ]
    );
    record(error.violations());

    ledger
        .commit_revision(&scope, &valid_revision("rev-g-base", "mem-g-base", None), 1, None)
        .expect("commit base");
    let error = ledger
        .commit_revision(&scope, &valid_revision("rev-g-next", "mem-g-base", None), 2, None)
        .expect_err("supersedes mismatch");
    assert_eq!(error.violations(), &[ViolationCode::SupersedesMismatch]);
    record(error.violations());

    assert_eq!(
        observed.into_iter().collect::<Vec<_>>(),
        WRITE_SIDE_CODE_ORDER
            .iter()
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>(),
        "all 18 write-side governance codes must be triggered"
    );
}

#[test]
fn stable_code_strings_match_contract_enum() {
    let implemented: Vec<&str> = LedgerErrorCode::IMPLEMENTED
        .iter()
        .map(|code| code.as_str())
        .collect();
    assert_eq!(
        implemented,
        vec![
            "MEMORY_INPUT_INVALID",
            "MEMORY_NOT_FOUND",
            "MEMORY_CONFLICT",
            "MEMORY_STORE_QUARANTINED",
            "MEMORY_CAPACITY_EXCEEDED",
            "MEMORY_QUEUE_FULL",
            "LEDGER_FORMAT_VERSION_UNSUPPORTED",
        ]
    );
    let write_side: Vec<&str> = ViolationCode::WRITE_SIDE_IMPLEMENTED
        .iter()
        .map(|code| code.as_str())
        .collect();
    assert_eq!(write_side, WRITE_SIDE_CODE_ORDER);
}
