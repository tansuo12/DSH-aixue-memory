// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! sidecar 启动/传输/生命周期错误。
//!
//! 面向 stderr 的错误文本不包含用户正文、凭据或绝对私有路径。

use std::io;

/// sidecar 顶层错误。
#[derive(Debug)]
pub enum SidecarError {
    /// 底层 I/O 错误（只保留错误种类/说明，不拼接私有路径）。
    Io(io::Error),
    /// 配置/参数非法（只描述字段名与原因）。
    Config(String),
    /// 单实例锁已被占用。
    AlreadyRunning,
    /// 记忆核心初始化失败。
    Memory(dao_memory::MemoryError),
    /// 传输/握手/运行时失败。
    Runtime(String),
}

impl SidecarError {
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::Runtime(message.into())
    }
}

impl std::fmt::Display for SidecarError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "io error: {error}"),
            Self::Config(message) => write!(f, "configuration error: {message}"),
            Self::AlreadyRunning => f.write_str("already running (single instance lock held)"),
            Self::Memory(error) => write!(f, "memory initialization failed: {}", error.code_str()),
            Self::Runtime(message) => write!(f, "runtime error: {message}"),
        }
    }
}

impl std::error::Error for SidecarError {}

impl From<io::Error> for SidecarError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<dao_memory::MemoryError> for SidecarError {
    fn from(error: dao_memory::MemoryError) -> Self {
        Self::Memory(error)
    }
}
