// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 独立形态 CLI 命令分发（T-I18）。
//!
//! 命令：`config validate`、`self-check`、`mcp`、`serve`，以及委托 T-I13
//! 真实命令面的 `migrate`/`verify`/`rollback`/`export`/`status`。
//! 退出码：0 成功；1 运行/配置/存储/依赖失败；2 CLI 用法错误。

use std::io::Write;
use std::path::PathBuf;

use dao_memory::assembly::{
    AssemblyError, AssemblyProfile, PathOverrides, build_memory_config, config_summary,
    load_and_assemble_with, load_config, preflight_paths, resolve_config_path_with,
    resolve_runtime_paths_with, validate_runtime_config,
};
use dao_memory::mcp::{McpServerOptions, MemoryMcpServer};
use serde_json::json;

use crate::rpc::{ServeConfig, serve_local_rpc};

pub const USAGE: &str = "\
dao-standalone — DSH-DAO 独立形态 launcher/CLI

Usage:
  dao-standalone config validate [--config PATH]
  dao-standalone self-check [path flags]
  dao-standalone mcp [path flags] [--help]
  dao-standalone serve [path flags] [server flags]
  dao-standalone migrate ... | verify ... | rollback ... | export ... | status ...
      (calls the workspace T-I13 dao-core::migration library directly)

Path flags:
  --config PATH              strict JSON config (default: $DSH_HOME/dao-config.json)
  --ledger PATH              SQLite ledger (default: $DSH_HOME/storages/dao-memory-ledger.sqlite)
  --cold PATH                cold SQLite index (default: plugin path or
                             $DSH_HOME/storages/dao-memory-cold.sqlite)
  --vector-index PATH        vector index JSON
  --alias-vector-index PATH  alias vector index JSON
  --p2-state PATH            P2 state JSON
  --working-memory PATH      working memory path

Priority:
  CLI flags > DSH_DAO_STANDALONE_* > DSH_DAO_* > config plugin paths > $DSH_HOME defaults.
  Missing or colliding paths fail explicitly; no in-memory/temp fallback.

Exit codes:
  0 success; 1 config/assembly/storage/dependency failure; 2 CLI usage error.
  T-I13 migration commands keep their 0/1 semantics and stdout/stderr JSON format.
";

/// 一次 CLI 运行结果。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CliOutcome {
    pub exit_code: u8,
    pub stdout: String,
    pub stderr: String,
}

impl CliOutcome {
    fn success(stdout: String) -> Self {
        Self {
            exit_code: 0,
            stdout,
            stderr: String::new(),
        }
    }

    fn failure(exit_code: u8, stderr: String) -> Self {
        Self {
            exit_code,
            stdout: String::new(),
            stderr,
        }
    }
}

fn pretty(value: &serde_json::Value) -> String {
    let mut text = serde_json::to_string_pretty(value)
        .unwrap_or_else(|_| "{\"error\":{\"code\":\"MEMORY_INPUT_INVALID\"}}".to_owned());
    text.push('\n');
    text
}

fn assembly_failure(error: AssemblyError) -> CliOutcome {
    CliOutcome::failure(1, pretty(&error.to_json()))
}

fn usage_failure(message: &str) -> CliOutcome {
    CliOutcome::failure(2, format!("usage: {message}\n"))
}

fn take_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("{flag} requires a value"))
}

fn parse_path_flag(
    flag: &str,
    value: String,
    overrides: &mut PathOverrides,
) -> Result<(), String> {
    let path = PathBuf::from(value);
    match flag {
        "--config" => overrides.config = Some(path),
        "--ledger" => overrides.ledger = Some(path),
        "--cold" => overrides.cold = Some(path),
        "--vector-index" => overrides.vector_index = Some(path),
        "--alias-vector-index" => overrides.alias_vector_index = Some(path),
        "--p2-state" => overrides.p2_state = Some(path),
        "--working-memory" => overrides.working_memory = Some(path),
        other => return Err(format!("unknown argument {other}")),
    }
    Ok(())
}

fn parse_path_args(args: &[String]) -> Result<(PathOverrides, bool), String> {
    let mut overrides = PathOverrides::default();
    let mut help = false;
    let mut index = 0usize;
    while index < args.len() {
        let flag = args[index].as_str();
        match flag {
            "--help" | "-h" => help = true,
            "--config" | "--ledger" | "--cold" | "--vector-index"
            | "--alias-vector-index" | "--p2-state" | "--working-memory" => {
                let value = take_value(args, &mut index, flag)?;
                parse_path_flag(flag, value, &mut overrides)?;
            }
            other => return Err(format!("unknown argument {other}")),
        }
        index += 1;
    }
    Ok((overrides, help))
}

fn command_config_validate(args: &[String]) -> CliOutcome {
    let Some(sub) = args.first() else {
        return usage_failure("config validate [--config PATH]");
    };
    if sub != "validate" {
        return usage_failure("config validate [--config PATH]");
    }
    let rest = &args[1..];
    let mut overrides = PathOverrides::default();
    let mut index = 0usize;
    while index < rest.len() {
        match rest[index].as_str() {
            "--help" | "-h" => return CliOutcome::success(USAGE.to_owned()),
            "--config" => {
                let value = match take_value(rest, &mut index, "--config") {
                    Ok(value) => value,
                    Err(message) => return usage_failure(&message),
                };
                overrides.config = Some(PathBuf::from(value));
            }
            other => return usage_failure(&format!("unknown argument {other}")),
        }
        index += 1;
    }
    let lookup = |key: &str| std::env::var(key).ok();
    let config_path = match resolve_config_path_with(
        &lookup,
        AssemblyProfile::Standalone,
        overrides.config.as_deref(),
    ) {
        Ok(path) => path,
        Err(error) => return assembly_failure(error),
    };
    match load_config(&config_path) {
        Ok(loaded) => {
            // 跨字段语义校验（p2Enabled 需要 toolsEnabled/scope），不新增稳定码。
            if loaded.document.dao_memory().is_some()
                && let Err(error) =
                    build_memory_config(&loaded.document, AssemblyProfile::Standalone)
            {
                return assembly_failure(error);
            }
            CliOutcome::success(pretty(&config_summary(&loaded)))
        }
        Err(error) => assembly_failure(error),
    }
}

fn command_self_check(args: &[String]) -> CliOutcome {
    let (overrides, help) = match parse_path_args(args) {
        Ok(parsed) => parsed,
        Err(message) => return usage_failure(&message),
    };
    if help {
        return CliOutcome::success(USAGE.to_owned());
    }
    let lookup = |key: &str| std::env::var(key).ok();
    let profile = AssemblyProfile::Standalone;
    let config_path = match resolve_config_path_with(&lookup, profile, overrides.config.as_deref()) {
        Ok(path) => path,
        Err(error) => return assembly_failure(error),
    };
    let loaded = match load_config(&config_path) {
        Ok(loaded) => loaded,
        Err(error) => return assembly_failure(error),
    };
    let paths = match resolve_runtime_paths_with(
        &lookup,
        profile,
        &overrides,
        &loaded.document,
        &config_path,
    ) {
        Ok(paths) => paths,
        Err(error) => return assembly_failure(error),
    };
    let validated = match validate_runtime_config(&loaded.document, profile) {
        Ok(validated) => validated,
        Err(error) => return assembly_failure(error),
    };
    let report = match preflight_paths(&paths, validated.config.p2_enabled) {
        Ok(report) => report,
        Err(error) => return assembly_failure(error),
    };
    let summary = config_summary(&loaded);
    CliOutcome::success(pretty(&json!({
        "ok": true,
        "configVersion": summary["configVersion"],
        "migration": summary["migration"],
        "plugins": summary["plugins"],
        "memory": summary["memory"],
        "paths": paths.summary(),
        "selfCheck": report,
        "dependencies": {
            "embeddingEnabled": validated.embedding.enabled,
            "embeddingFeature": validated.embedding_feature,
        },
    })))
}

fn command_mcp(args: &[String]) -> CliOutcome {
    let (overrides, help) = match parse_path_args(args) {
        Ok(parsed) => parsed,
        Err(message) => return usage_failure(&message),
    };
    if help {
        return CliOutcome::success(USAGE.to_owned());
    }
    let lookup = |key: &str| std::env::var(key).ok();
    let runtime = match load_and_assemble_with(&lookup, AssemblyProfile::Mcp, &overrides) {
        Ok(runtime) => runtime,
        Err(error) => {
            return CliOutcome::failure(1, format!("dsh: MCP startup failed: {error}\n"));
        }
    };
    let mut server = MemoryMcpServer::with_options(runtime.registry, McpServerOptions::default());
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    match server.serve(stdin.lock(), stdout.lock(), stderr.lock()) {
        Ok(()) => CliOutcome::default(),
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => CliOutcome::default(),
        Err(error) => CliOutcome::failure(
            1,
            format!("dsh: MCP startup failed: stdio transport: {error}\n"),
        ),
    }
}

fn command_serve(args: &[String]) -> CliOutcome {
    let lookup = |key: &str| std::env::var(key).ok();
    let config = match ServeConfig::parse(args, &lookup) {
        Ok(Some(config)) => config,
        Ok(None) => return CliOutcome::success(USAGE.to_owned()),
        Err(message) => return usage_failure(&message),
    };
    match serve_local_rpc(config, &lookup) {
        Ok(()) => CliOutcome::default(),
        Err(error) => assembly_failure(error),
    }
}

/// 执行 CLI（不含程序名）。
pub fn run_cli(args: &[String]) -> CliOutcome {
    let Some(command) = args.first().map(String::as_str) else {
        return usage_failure("missing command; run `dao-standalone --help`");
    };
    let rest = &args[1..];
    match command {
        "--help" | "-h" | "help" => CliOutcome::success(USAGE.to_owned()),
        "config" => command_config_validate(rest),
        "self-check" => command_self_check(rest),
        "mcp" => command_mcp(rest),
        "serve" => command_serve(rest),
        "migrate" | "verify" | "rollback" | "export" | "status" => {
            let mut forwarded = Vec::with_capacity(rest.len() + 1);
            forwarded.push(command.to_owned());
            forwarded.extend(rest.iter().cloned());
            crate::migration::run_migration_command(&forwarded)
        }
        other => usage_failure(&format!(
            "unknown command '{other}'; run `dao-standalone --help`"
        )),
    }
}

/// 把输出直接写到给定 writer（便于测试）。
pub fn write_outcome(outcome: &CliOutcome, stdout: &mut dyn Write, stderr: &mut dyn Write) {
    if !outcome.stdout.is_empty() {
        let _ = stdout.write_all(outcome.stdout.as_bytes());
        let _ = stdout.flush();
    }
    if !outcome.stderr.is_empty() {
        let _ = stderr.write_all(outcome.stderr.as_bytes());
        let _ = stderr.flush();
    }
}
