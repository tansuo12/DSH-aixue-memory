// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
//! `dao-core` — DSH-DAO Rust 重写的同步核心基础库。
//!
//! T-I11 起包含新格式 SQLite 账本模块 `ledger`（六表契约、显式格式版本校验与
//! 事务语义）；T-I22 增加 outbox 状态机、erasure mark/purge + alias 级联与账本
//! 目录单写者锁；T-I12 增加冷检索索引与 BM25 模块 `cold`（三表 SQLite 投影、
//! 分词器、BM25、显式 Session 证据哈希与评审队列）；旧格式原地读取与迁移工具属
//! 后续任务（T-I13）。
#![forbid(unsafe_code)]

pub mod cold;
pub mod ledger;
pub mod migration;

/// 骨架期清单自检使用：当前 crate 的清单名称。
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_pins_toolchain_and_edition_2024() {
        assert_eq!(CRATE_NAME, "dao-core");
        assert_eq!(env!("CARGO_PKG_RUST_VERSION"), "1.100.1");
        let value = Some(2);
        let computed = if let Some(v) = value && v == 2 { v * 3 } else { 0 };
        assert_eq!(computed, 6);
    }
}
