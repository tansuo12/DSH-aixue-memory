// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! `dao-ui-host` — Rust 侧 UI 宿主契约与管理面（T-I20）。
//!
//! 按 T-C02 冻结的 30 个 Remote 方法、47 个 wire 类型、5 条固定中文串、4 个宿主
//! 配置键、UI 本地错误码与双层信封，提供可被 T-I21 双形态联调消费的同步管理面。
//! 不修改既有 `SIDECAR_METHODS`（22 方法）、不修改 MCP 契约与既有业务语义。
#![forbid(unsafe_code)]

pub mod config;
pub mod constants;
pub mod dispatch;
pub mod envelope;
pub mod error;
pub mod host;
pub mod methods;
pub mod version;
pub mod wire;

pub use config::UiPanelConfig;
pub use constants::*;
pub use envelope::{RemoteError, RemoteResult};
pub use error::{UiError, UiErrorCode, UiLocalErrorCode, UiResult};
pub use host::{UiHost, UiHostParts};
pub use version::*;
pub use wire::*;

/// 当前 crate 名称（骨架/治理自检用）。
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");
