// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use dao_config::ConfigErrorCode;

const EXPECTED: [(&str, ConfigErrorCode); 24] = [
    ("CONFIG_PARSE_ERROR", ConfigErrorCode::ConfigParseError),
    ("CONFIG_ROOT_TYPE", ConfigErrorCode::ConfigRootType),
    ("CONFIG_VERSION_INVALID", ConfigErrorCode::ConfigVersionInvalid),
    ("CONFIG_VERSION_UNSUPPORTED", ConfigErrorCode::ConfigVersionUnsupported),
    ("CONFIG_MIGRATION_FAILED", ConfigErrorCode::ConfigMigrationFailed),
    ("CONFIG_FIELD_UNKNOWN", ConfigErrorCode::ConfigFieldUnknown),
    ("CONFIG_FIELD_TYPE", ConfigErrorCode::ConfigFieldType),
    ("CONFIG_FIELD_REQUIRED", ConfigErrorCode::ConfigFieldRequired),
    ("CONFIG_FIELD_RANGE", ConfigErrorCode::ConfigFieldRange),
    ("CONFIG_FIELD_STEP", ConfigErrorCode::ConfigFieldStep),
    ("CONFIG_FIELD_ENUM", ConfigErrorCode::ConfigFieldEnum),
    ("CONFIG_PLUGIN_UNKNOWN", ConfigErrorCode::ConfigPluginUnknown),
    ("CONFIG_SECRET_REFERENCE_INVALID", ConfigErrorCode::ConfigSecretReferenceInvalid),
    ("CONFIG_OVERRIDE_PRESERVE_MISSING", ConfigErrorCode::ConfigOverridePreserveMissing),
    ("CONFIG_INVARIANT_VIOLATION", ConfigErrorCode::ConfigInvariantViolation),
    ("PERSONA_CONFIG_INVALID", ConfigErrorCode::PersonaConfigInvalid),
    ("SKILL_CONFIG_INVALID", ConfigErrorCode::SkillConfigInvalid),
    ("SKILL_LOAD_FAILED", ConfigErrorCode::SkillLoadFailed),
    ("EXTENSION_CONFIG_INVALID", ConfigErrorCode::ExtensionConfigInvalid),
    ("EXTENSION_VERSION_INCOMPATIBLE", ConfigErrorCode::ExtensionVersionIncompatible),
    ("EXTENSION_ALREADY_REGISTERED", ConfigErrorCode::ExtensionAlreadyRegistered),
    ("EXTENSION_POINT_UNKNOWN", ConfigErrorCode::ExtensionPointUnknown),
    ("EMBEDDING_CONFIG_INVALID", ConfigErrorCode::EmbeddingConfigInvalid),
    ("EMBEDDING_CREDENTIAL_MISSING", ConfigErrorCode::EmbeddingCredentialMissing),
];

fn doc_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/rust-rewrite/config-extensions.md")
}

#[test]
fn stable_error_code_strings_match_enum_and_doc() {
    assert_eq!(ConfigErrorCode::ALL.len(), EXPECTED.len());
    let mut seen = BTreeSet::new();
    for (index, (expected, code)) in EXPECTED.iter().enumerate() {
        assert_eq!(ConfigErrorCode::ALL[index], *code, "ALL order mismatch at {index}");
        assert_eq!(code.as_str(), *expected);
        assert_eq!(format!("{code}"), *expected);
        assert!(seen.insert(*expected), "duplicate code string {expected}");
    }
    assert_eq!(seen.len(), 24, "expected 24 unique stable codes");

    let doc = fs::read_to_string(doc_path()).expect("config-extensions.md must exist");
    for (expected, _) in EXPECTED {
        assert!(
            doc.contains(&format!("`{expected}`")),
            "documentation is missing full code string `{expected}`"
        );
    }
    assert_eq!(
        doc.matches("| T-I16 | 否 |").count(),
        23,
        "pending-registration table must contain 23 new T-I16 codes"
    );
    assert!(doc.contains("新增稳定码（来源 T-I16）"));
    assert!(!doc.contains("沿用交接包稳定码"));
}

#[test]
fn new_source_files_carry_spdx_and_copyright_header() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in ["src", "tests"] {
        for entry in fs::read_dir(root.join(dir)).expect("source directory should be readable") {
            let path = entry.expect("directory entry should be readable").path();
            if path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    assert_eq!(files.len(), 23, "expected 15 src + 8 test .rs files");
    for path in files {
        let text = fs::read_to_string(&path).expect("source file should be readable");
        let mut lines = text.lines();
        assert_eq!(
            lines.next(),
            Some("// SPDX-License-Identifier: MIT"),
            "missing SPDX header in {}",
            path.display()
        );
        assert_eq!(
            lines.next(),
            Some("// Copyright (c) 2026 DSH-DAO"),
            "missing copyright header in {}",
            path.display()
        );
    }
}
