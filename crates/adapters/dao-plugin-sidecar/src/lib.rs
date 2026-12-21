// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! `dao-plugin-sidecar` — DSH 插件形态 sidecar 可执行体与 IPC 服务（T-I17）。
//!
//! 传输层：Unix 文件系统 socket（主用，目录 `0700`、socket `0600`）与
//! 127.0.0.1 回环 TCP + 一次性令牌（Windows/跨平台回退，令牌文件 `0600`）。
//! 协议方法、错误码、上限、令牌与威胁模型见 `docs/rust-rewrite/sidecar-ipc.md`。
#![forbid(unsafe_code)]

pub mod adapter;
pub mod auth;
pub mod client;
pub mod config;
pub mod error;
pub mod runtime;
pub mod server;
pub mod service;
pub mod transport;

pub use auth::{TcpAuthGate, TokenFile, read_token_file};
pub use client::{SidecarClient, TcpClientStream};
pub use config::{SidecarConfig, TransportKind};
pub use error::SidecarError;
pub use runtime::{RuntimeFiles, SidecarLock, write_token_file};
pub use server::{
    HandlerOutcome, MemoryHandler, RequestHandler, RpcRequest, ServerControl, ServerOptions, serve,
};
pub use service::{CallContext, SidecarMetrics, SidecarService, ServiceLimits, canonical_scope};
pub use transport::{BoundListener, ServerStream};

/// 骨架期清单自检使用：当前 crate 的清单名称。
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");
