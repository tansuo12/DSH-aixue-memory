// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! `dao-standalone` 的迁移命令适配层（T-I18）。
//!
//! 直接依赖工作区 `dao-core::migration` 公开库接口，把 `migrate/verify/rollback/
//! export/status` 参数映射为 T-I13 的真实迁移引擎调用；不复制迁移逻辑、不启动
//! 子进程、不新增外部依赖或 T-I13 接口。

use std::collections::BTreeMap;
use std::path::PathBuf;

use dao_core::migration::{
    INPUT_CATEGORIES, MigrateOptions, MigrationError, MigrationErrorCode, export,
    inspect_status, migrate, rollback, verify, verify_with_input_overrides,
};
use serde_json::{Value, json};

use crate::cli::CliOutcome;

const USAGE: &str = "\
dao-standalone migrate|verify|rollback|export|status — T-I13 migration surface

Usage:
  dao-standalone migrate  --source <dir> --target <dir> [--backup <dir>] [--input <category>=<path>]... [--confirm]
  dao-standalone verify   --target <dir> [--source <dir>] [--input <category>=<path>]... [--sample <n>]
  dao-standalone rollback --target <dir> --backup <dir> [--confirm]
  dao-standalone export   --target <dir> --out <dir> [--confirm]
  dao-standalone status   --target <dir>

Notes:
  - migrate/rollback/export are dry-run unless --confirm is passed.
  - --input overrides ambiguous or non-canonical legacy locations (categories:
    ledger, erasure, outbox, cold, working-memory-documents,
    working-memory-summaries, vector-index, alias-vector, usage-counter, p2,
    agent-state, forgetting-proposals).
";

fn input_err(message: impl Into<String>) -> MigrationError {
    MigrationError::new(MigrationErrorCode::InputInvalid, message)
}

fn take<'a>(args: &'a [String], index: &mut usize, flag: &str) -> Result<&'a str, MigrationError> {
    *index += 1;
    args.get(*index)
        .map(String::as_str)
        .ok_or_else(|| input_err(format!("missing value for {flag}")))
}

fn parse_input(value: &str) -> Result<(String, PathBuf), MigrationError> {
    let (category, path) = value
        .split_once('=')
        .ok_or_else(|| input_err(format!("--input expects <category>=<path>, got '{value}'")))?;
    if !INPUT_CATEGORIES.contains(&category) {
        return Err(input_err(format!(
            "unknown --input category '{category}'; supported: {}",
            INPUT_CATEGORIES.join(", ")
        )));
    }
    if path.is_empty() {
        return Err(input_err(format!("--input {category} has an empty path")));
    }
    Ok((category.to_owned(), PathBuf::from(path)))
}

fn dispatch(command: &str, rest: &[String]) -> Result<Value, MigrationError> {
    match command {
        "migrate" => {
            let mut source = None;
            let mut target = None;
            let mut backup = None;
            let mut inputs = BTreeMap::new();
            let mut confirm = false;
            let mut index = 0usize;
            while index < rest.len() {
                match rest[index].as_str() {
                    "--source" => source = Some(PathBuf::from(take(rest, &mut index, "--source")?)),
                    "--target" => target = Some(PathBuf::from(take(rest, &mut index, "--target")?)),
                    "--backup" => backup = Some(PathBuf::from(take(rest, &mut index, "--backup")?)),
                    "--confirm" => confirm = true,
                    "--input" => {
                        let value = take(rest, &mut index, "--input")?;
                        let (category, path) = parse_input(value)?;
                        inputs.insert(category, path);
                    }
                    other => return Err(input_err(format!("unknown migrate argument '{other}'"))),
                }
                index += 1;
            }
            let source = source.ok_or_else(|| input_err("migrate requires --source <dir>"))?;
            let target = target.ok_or_else(|| input_err("migrate requires --target <dir>"))?;
            migrate(&MigrateOptions {
                source,
                target,
                backup,
                inputs,
                confirm,
            })
        }
        "verify" => {
            let mut target = None;
            let mut source = None;
            let mut inputs = BTreeMap::new();
            let mut sample = 10usize;
            let mut index = 0usize;
            while index < rest.len() {
                match rest[index].as_str() {
                    "--target" => target = Some(PathBuf::from(take(rest, &mut index, "--target")?)),
                    "--source" => source = Some(PathBuf::from(take(rest, &mut index, "--source")?)),
                    "--input" => {
                        let value = take(rest, &mut index, "--input")?;
                        let (category, path) = parse_input(value)?;
                        inputs.insert(category, path);
                    }
                    "--sample" => {
                        let value = take(rest, &mut index, "--sample")?;
                        sample = value.parse().map_err(|_| {
                            input_err(format!(
                                "--sample must be a non-negative integer, got '{value}'"
                            ))
                        })?;
                    }
                    other => return Err(input_err(format!("unknown verify argument '{other}'"))),
                }
                index += 1;
            }
            let target = target.ok_or_else(|| input_err("verify requires --target <dir>"))?;
            match source {
                Some(source) if !inputs.is_empty() => {
                    verify_with_input_overrides(&source, &inputs, &target, sample)
                }
                Some(source) => verify(Some(&source), &target, sample),
                None => verify(None, &target, sample),
            }
        }
        "rollback" => {
            let mut target = None;
            let mut backup = None;
            let mut confirm = false;
            let mut index = 0usize;
            while index < rest.len() {
                match rest[index].as_str() {
                    "--target" => target = Some(PathBuf::from(take(rest, &mut index, "--target")?)),
                    "--backup" => backup = Some(PathBuf::from(take(rest, &mut index, "--backup")?)),
                    "--confirm" => confirm = true,
                    other => return Err(input_err(format!("unknown rollback argument '{other}'"))),
                }
                index += 1;
            }
            let target = target.ok_or_else(|| input_err("rollback requires --target <dir>"))?;
            let backup = backup.ok_or_else(|| input_err("rollback requires --backup <dir>"))?;
            rollback(&target, &backup, confirm)
        }
        "export" => {
            let mut target = None;
            let mut out = None;
            let mut confirm = false;
            let mut index = 0usize;
            while index < rest.len() {
                match rest[index].as_str() {
                    "--target" => target = Some(PathBuf::from(take(rest, &mut index, "--target")?)),
                    "--out" => out = Some(PathBuf::from(take(rest, &mut index, "--out")?)),
                    "--confirm" => confirm = true,
                    other => return Err(input_err(format!("unknown export argument '{other}'"))),
                }
                index += 1;
            }
            let target = target.ok_or_else(|| input_err("export requires --target <dir>"))?;
            let out = out.ok_or_else(|| input_err("export requires --out <dir>"))?;
            export(&target, &out, confirm)
        }
        "status" => {
            let mut target = None;
            let mut index = 0usize;
            while index < rest.len() {
                match rest[index].as_str() {
                    "--target" => target = Some(PathBuf::from(take(rest, &mut index, "--target")?)),
                    other => return Err(input_err(format!("unknown status argument '{other}'"))),
                }
                index += 1;
            }
            let target = target.ok_or_else(|| input_err("status requires --target <dir>"))?;
            inspect_status(&target)
        }
        other => Err(input_err(format!(
            "unknown command '{other}'; run `dao-standalone --help`"
        ))),
    }
}

/// 执行 T-I13 迁移命令面（`args[0]` 为子命令）。
pub fn run_migration_command(args: &[String]) -> CliOutcome {
    let Some(command) = args.first().map(String::as_str) else {
        return json_error(
            "USAGE",
            &json!({"error": {"code": "USAGE", "detail": USAGE}}),
        );
    };
    if matches!(command, "--help" | "-h" | "help") {
        return CliOutcome {
            exit_code: 0,
            stdout: USAGE.to_owned(),
            stderr: String::new(),
        };
    }
    let rest = &args[1..];
    match dispatch(command, rest) {
        Ok(report) => {
            let mut text = serde_json::to_string_pretty(&report)
                .unwrap_or_else(|_| "{\"ok\":false}".to_owned());
            text.push('\n');
            let ok = report.get("ok").and_then(Value::as_bool).unwrap_or(true);
            CliOutcome {
                exit_code: if ok { 0 } else { 1 },
                stdout: text,
                stderr: String::new(),
            }
        }
        Err(error) => {
            let payload = json!({
                "error": {
                    "code": error.code_str(),
                    "detail": error.detail()
                }
            });
            json_error(error.code_str(), &payload)
        }
    }
}

fn json_error(_code: &str, payload: &Value) -> CliOutcome {
    let mut text = serde_json::to_string_pretty(payload)
        .unwrap_or_else(|_| "{\"error\":{\"code\":\"INTERNAL\"}}".to_owned());
    text.push('\n');
    CliOutcome {
        exit_code: 1,
        stdout: String::new(),
        stderr: text,
    }
}
