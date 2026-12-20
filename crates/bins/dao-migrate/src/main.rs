// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! `dao-migrate` — one-shot legacy store migration CLI (T-I13).
//!
//! Subcommands:
//!   migrate  --source <dir> --target <dir> [--backup <dir>] [--input cat=path]... [--confirm]
//!   verify   --target <dir> [--source <dir>] [--sample N] [--input cat=path]...
//!   rollback --target <dir> --backup <dir> [--confirm]
//!   export   --target <dir> --out <dir> [--confirm]
//!   status   --target <dir>
//!
//! `migrate`, `rollback` and `export` are dry-run unless `--confirm` is passed.
//! JSON reports go to stdout; coded errors go to stderr as JSON with exit 1.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use dao_core::migration::{
    INPUT_CATEGORIES, MigrateOptions, export, inspect_status, migrate, rollback, verify,
    verify_with_input_overrides,
};
use serde_json::{Value, json};

const USAGE: &str = "\
dao-migrate (T-I13) — legacy v9..v12 store -> new SQLite ledger v1 / domain v12

Usage:
  dao-migrate migrate  --source <dir> --target <dir> [--backup <dir>] [--input <category>=<path>]... [--confirm]
  dao-migrate verify   --target <dir> [--source <dir>] [--input <category>=<path>]... [--sample <n>]
  dao-migrate rollback --target <dir> --backup <dir> [--confirm]
  dao-migrate export   --target <dir> --out <dir> [--confirm]
  dao-migrate status   --target <dir>

Notes:
  - migrate/rollback/export are dry-run unless --confirm is passed.
  - --input overrides ambiguous or non-canonical legacy locations (categories:
    ledger, erasure, outbox, cold, working-memory-documents,
    working-memory-summaries, vector-index, alias-vector, usage-counter, p2,
    agent-state, forgetting-proposals).
";

struct CliError {
    message: String,
}

impl CliError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

fn require_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, CliError> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| CliError::new(format!("missing value for {flag}")))
}

fn parse_input(value: &str) -> Result<(String, PathBuf), CliError> {
    let (category, path) = value
        .split_once('=')
        .ok_or_else(|| CliError::new(format!("--input expects <category>=<path>, got '{value}'")))?;
    if !INPUT_CATEGORIES.contains(&category) {
        return Err(CliError::new(format!(
            "unknown --input category '{category}'; supported: {}",
            INPUT_CATEGORIES.join(", ")
        )));
    }
    if path.is_empty() {
        return Err(CliError::new(format!(
            "--input {category} has an empty path"
        )));
    }
    Ok((category.to_owned(), PathBuf::from(path)))
}

fn run() -> Result<ExitCode, (String, Value)> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first().cloned() else {
        return Err(("usage".to_owned(), json!({"error": {"code": "USAGE", "detail": USAGE}})));
    };
    if command == "--help" || command == "-h" || command == "help" {
        print!("{USAGE}");
        return Ok(ExitCode::SUCCESS);
    }
    let rest = &args[1..];

    let process = || -> Result<Value, dao_core::migration::MigrationError> {
        match command.as_str() {
            "migrate" => {
                let mut source: Option<PathBuf> = None;
                let mut target: Option<PathBuf> = None;
                let mut backup: Option<PathBuf> = None;
                let mut inputs: BTreeMap<String, PathBuf> = BTreeMap::new();
                let mut confirm = false;
                let mut index = 0usize;
                while index < rest.len() {
                    match rest[index].as_str() {
                        "--source" => {
                            let value = require_value(rest, &mut index, "--source")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            source = Some(PathBuf::from(value));
                        }
                        "--target" => {
                            let value = require_value(rest, &mut index, "--target")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            target = Some(PathBuf::from(value));
                        }
                        "--backup" => {
                            let value = require_value(rest, &mut index, "--backup")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            backup = Some(PathBuf::from(value));
                        }
                        "--confirm" => confirm = true,
                        "--input" => {
                            let value = require_value(rest, &mut index, "--input")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            let (category, path) = parse_input(&value).map_err(|err| {
                                dao_core::migration::MigrationError::new(
                                    dao_core::migration::MigrationErrorCode::InputInvalid,
                                    err.message,
                                )
                            })?;
                            inputs.insert(category, path);
                        }
                        other => {
                            return Err(dao_core::migration::MigrationError::new(
                                dao_core::migration::MigrationErrorCode::InputInvalid,
                                format!("unknown migrate argument '{other}'"),
                            ));
                        }
                    }
                    index += 1;
                }
                let source = source.ok_or_else(|| {
                    dao_core::migration::MigrationError::new(
                        dao_core::migration::MigrationErrorCode::InputInvalid,
                        "migrate requires --source <dir>",
                    )
                })?;
                let target = target.ok_or_else(|| {
                    dao_core::migration::MigrationError::new(
                        dao_core::migration::MigrationErrorCode::InputInvalid,
                        "migrate requires --target <dir>",
                    )
                })?;
                migrate(&MigrateOptions {
                    source,
                    target,
                    backup,
                    inputs,
                    confirm,
                })
            }
            "verify" => {
                let mut target: Option<PathBuf> = None;
                let mut source: Option<PathBuf> = None;
                let mut inputs: BTreeMap<String, PathBuf> = BTreeMap::new();
                let mut sample: usize = 10;
                let mut index = 0usize;
                while index < rest.len() {
                    match rest[index].as_str() {
                        "--target" => {
                            let value = require_value(rest, &mut index, "--target")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            target = Some(PathBuf::from(value));
                        }
                        "--source" => {
                            let value = require_value(rest, &mut index, "--source")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            source = Some(PathBuf::from(value));
                        }
                        "--input" => {
                            let value = require_value(rest, &mut index, "--input")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            let (category, path) = parse_input(&value).map_err(|err| {
                                dao_core::migration::MigrationError::new(
                                    dao_core::migration::MigrationErrorCode::InputInvalid,
                                    err.message,
                                )
                            })?;
                            inputs.insert(category, path);
                        }
                        "--sample" => {
                            let value = require_value(rest, &mut index, "--sample")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            sample = value.parse().map_err(|_| {
                                dao_core::migration::MigrationError::new(
                                    dao_core::migration::MigrationErrorCode::InputInvalid,
                                    format!("--sample must be a non-negative integer, got '{value}'"),
                                )
                            })?;
                        }
                        other => {
                            return Err(dao_core::migration::MigrationError::new(
                                dao_core::migration::MigrationErrorCode::InputInvalid,
                                format!("unknown verify argument '{other}'"),
                            ));
                        }
                    }
                    index += 1;
                }
                let target = target.ok_or_else(|| {
                    dao_core::migration::MigrationError::new(
                        dao_core::migration::MigrationErrorCode::InputInvalid,
                        "verify requires --target <dir>",
                    )
                })?;
                match source {
                    Some(source) if !inputs.is_empty() => {
                        verify_with_input_overrides(&source, &inputs, &target, sample)
                    }
                    Some(source) => verify(Some(&source), &target, sample),
                    None => verify(None, &target, sample),
                }
            }
            "rollback" => {
                let mut target: Option<PathBuf> = None;
                let mut backup: Option<PathBuf> = None;
                let mut confirm = false;
                let mut index = 0usize;
                while index < rest.len() {
                    match rest[index].as_str() {
                        "--target" => {
                            let value = require_value(rest, &mut index, "--target")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            target = Some(PathBuf::from(value));
                        }
                        "--backup" => {
                            let value = require_value(rest, &mut index, "--backup")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            backup = Some(PathBuf::from(value));
                        }
                        "--confirm" => confirm = true,
                        other => {
                            return Err(dao_core::migration::MigrationError::new(
                                dao_core::migration::MigrationErrorCode::InputInvalid,
                                format!("unknown rollback argument '{other}'"),
                            ));
                        }
                    }
                    index += 1;
                }
                let target = target.ok_or_else(|| {
                    dao_core::migration::MigrationError::new(
                        dao_core::migration::MigrationErrorCode::InputInvalid,
                        "rollback requires --target <dir>",
                    )
                })?;
                let backup = backup.ok_or_else(|| {
                    dao_core::migration::MigrationError::new(
                        dao_core::migration::MigrationErrorCode::InputInvalid,
                        "rollback requires --backup <dir>",
                    )
                })?;
                rollback(&target, &backup, confirm)
            }
            "export" => {
                let mut target: Option<PathBuf> = None;
                let mut out: Option<PathBuf> = None;
                let mut confirm = false;
                let mut index = 0usize;
                while index < rest.len() {
                    match rest[index].as_str() {
                        "--target" => {
                            let value = require_value(rest, &mut index, "--target")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            target = Some(PathBuf::from(value));
                        }
                        "--out" => {
                            let value = require_value(rest, &mut index, "--out")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            out = Some(PathBuf::from(value));
                        }
                        "--confirm" => confirm = true,
                        other => {
                            return Err(dao_core::migration::MigrationError::new(
                                dao_core::migration::MigrationErrorCode::InputInvalid,
                                format!("unknown export argument '{other}'"),
                            ));
                        }
                    }
                    index += 1;
                }
                let target = target.ok_or_else(|| {
                    dao_core::migration::MigrationError::new(
                        dao_core::migration::MigrationErrorCode::InputInvalid,
                        "export requires --target <dir>",
                    )
                })?;
                let out = out.ok_or_else(|| {
                    dao_core::migration::MigrationError::new(
                        dao_core::migration::MigrationErrorCode::InputInvalid,
                        "export requires --out <dir>",
                    )
                })?;
                export(&target, &out, confirm)
            }
            "status" => {
                let mut target: Option<PathBuf> = None;
                let mut index = 0usize;
                while index < rest.len() {
                    match rest[index].as_str() {
                        "--target" => {
                            let value = require_value(rest, &mut index, "--target")
                                .map_err(|err| {
                                    dao_core::migration::MigrationError::new(
                                        dao_core::migration::MigrationErrorCode::InputInvalid,
                                        err.message,
                                    )
                                })?;
                            target = Some(PathBuf::from(value));
                        }
                        other => {
                            return Err(dao_core::migration::MigrationError::new(
                                dao_core::migration::MigrationErrorCode::InputInvalid,
                                format!("unknown status argument '{other}'"),
                            ));
                        }
                    }
                    index += 1;
                }
                let target = target.ok_or_else(|| {
                    dao_core::migration::MigrationError::new(
                        dao_core::migration::MigrationErrorCode::InputInvalid,
                        "status requires --target <dir>",
                    )
                })?;
                inspect_status(&target)
            }
            other => Err(dao_core::migration::MigrationError::new(
                dao_core::migration::MigrationErrorCode::InputInvalid,
                format!("unknown command '{other}'; run `dao-migrate --help`"),
            )),
        }
    };

    match process() {
        Ok(report) => {
            let text = serde_json::to_string_pretty(&report)
                .unwrap_or_else(|_| "{\"ok\":false}".to_owned());
            println!("{text}");
            let ok = report.get("ok").and_then(Value::as_bool).unwrap_or(true);
            if ok {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::from(1))
            }
        }
        Err(error) => Err((
            error.code_str().to_owned(),
            json!({
                "error": {
                    "code": error.code_str(),
                    "detail": error.detail()
                }
            }),
        )),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err((_code, payload)) => {
            let text = serde_json::to_string_pretty(&payload)
                .unwrap_or_else(|_| "{\"error\":{\"code\":\"INTERNAL\"}}".to_owned());
            eprintln!("{text}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn manifest_pins_toolchain() {
        assert_eq!(env!("CARGO_PKG_RUST_VERSION"), "1.100.1");
        assert_eq!(env!("CARGO_PKG_NAME"), "dao-migrate");
    }
}
