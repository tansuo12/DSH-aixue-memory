// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
//! `dao-mcp` — MCP stdio executable over the shared DAO memory assembly.
//!
//! 启动时加载 T-I16 严格 JSON 配置，装配 T-I11/T-I22 单写者账本、T-I12 真实
//! `ColdService`、T-I23 向量/别名向量/embedding 与 T-I24/T-I25 共享 12 工具投影。
//! MCP 传输同时支持现代 `2026-07-28` 协议与 legacy `initialize` 握手。
//! stdout 只输出协议帧；启动/传输失败只写 stderr 并以非零退出码结束；stdin EOF 正常退出。
#![forbid(unsafe_code)]

use std::io::Write;
use std::path::PathBuf;

use dao_memory::assembly::{AssemblyProfile, PathOverrides, load_and_assemble_with};
use dao_memory::mcp::{McpServerOptions, MemoryMcpServer};

const USAGE: &str = "\
dao-mcp — DSH-DAO memory MCP stdio server

Usage:
  dao-mcp [--config PATH] [--ledger PATH] [--cold PATH] \
          [--vector-index PATH] [--alias-vector-index PATH]

Priority:
  CLI flags > DSH_DAO_MCP_* > DSH_DAO_* > config plugin paths > $DSH_HOME defaults.
  A configuration file is required; missing/colliding paths fail explicitly.
";

struct Args {
    overrides: PathOverrides,
    help: bool,
}

fn parse_args<I>(args: I) -> Result<Args, String>
where
    I: IntoIterator<Item = String>,
{
    let mut overrides = PathOverrides::default();
    let mut help = false;
    let args: Vec<String> = args.into_iter().collect();
    let mut index = 0usize;
    while index < args.len() {
        let flag = args[index].as_str();
        let mut next = |flag: &str| -> Result<PathBuf, String> {
            index += 1;
            args.get(index)
                .map(PathBuf::from)
                .ok_or_else(|| format!("{flag} requires a value"))
        };
        match flag {
            "--config" => overrides.config = Some(next(flag)?),
            "--ledger" => overrides.ledger = Some(next(flag)?),
            "--cold" => overrides.cold = Some(next(flag)?),
            "--vector-index" => overrides.vector_index = Some(next(flag)?),
            "--alias-vector-index" => overrides.alias_vector_index = Some(next(flag)?),
            "--help" | "-h" => help = true,
            other => return Err(format!("unknown argument {other}")),
        }
        index += 1;
    }
    Ok(Args { overrides, help })
}

fn run() -> Result<(), String> {
    let args = parse_args(std::env::args().skip(1))?;
    if args.help {
        print!("{USAGE}");
        return Ok(());
    }
    let lookup = |key: &str| std::env::var(key).ok();
    let runtime = load_and_assemble_with(&lookup, AssemblyProfile::Mcp, &args.overrides)
        .map_err(|error| error.to_string())?;
    let mut server = MemoryMcpServer::with_options(runtime.registry, McpServerOptions::default());
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    match server.serve(stdin.lock(), stdout.lock(), stderr.lock()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(format!("stdio transport: {error}")),
    }
}

fn main() {
    match run() {
        Ok(()) => {}
        Err(error) => {
            let mut stderr = std::io::stderr();
            let _ = writeln!(stderr, "dsh: MCP startup failed: {error}");
            let _ = stderr.flush();
            std::process::exit(1);
        }
    }
}
