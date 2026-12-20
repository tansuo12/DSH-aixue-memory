// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! `dao-standalone` — 独立形态 CLI/MCP/本地 RPC 装配（T-I18）。

#![forbid(unsafe_code)]

pub mod cli;
pub mod migration;
pub mod rpc;

pub use cli::{CliOutcome, USAGE, run_cli, write_outcome};
