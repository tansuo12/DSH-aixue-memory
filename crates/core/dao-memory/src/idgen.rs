// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 稳定的 UUID 形状标识生成：不引入额外随机依赖，以时间、进程与计数器哈希派生。
//!
//! 仅用于提案/修订/决策标识，不作为机密材料；碰撞概率由 SHA-256 截断保证。

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use dao_core::cold::sha256_hex;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// 生成一个 `8-4-4-4-12` 形状的标识。
pub fn random_uuid() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
    let seed = format!(
        "{}-{}-{}-{}",
        std::process::id(),
        nanos,
        sequence,
        std::thread::current().name().unwrap_or("")
    );
    let hex = sha256_hex(seed.as_bytes());
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}
