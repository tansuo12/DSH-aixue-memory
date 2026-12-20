// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 系统随机源：256 bit 一次性令牌与能力 token 签名密钥。
//!
//! - Unix：直接读取 `/dev/urandom`（读取失败则 fail-closed 返回错误，不降级）；
//! - 非 Unix（Windows 等）：`std` 没有直接暴露 CSPRNG 字节接口且禁用不安全代码/FFI，
//!   因此使用 `std::collections::hash_map::RandomState`（标准库内部由操作系统随机源
//!   播种，Windows 上为系统随机）对多组独立状态与计数器做 SipHash 采样并拼接 32 字节；
//!   该方案只用于无法访问 `/dev/urandom` 的平台回退，Windows 实机验证归 T-V30。

use std::io;

use crate::crypto::hex_encode;

#[cfg(unix)]
fn fill_from_os(buffer: &mut [u8]) -> io::Result<()> {
    use std::io::Read;
    let mut file = std::fs::File::open("/dev/urandom")?;
    file.read_exact(buffer)
}

#[cfg(not(unix))]
fn fill_from_os(buffer: &mut [u8]) -> io::Result<()> {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut offset = 0usize;
    while offset < buffer.len() {
        let mut state = RandomState::new();
        let mut hasher = state.build_hasher();
        let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
        hasher.write_u64(counter);
        hasher.write_u64(std::process::id() as u64);
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0),
        );
        let value = hasher.finish();
        let bytes = value.to_le_bytes();
        let take = bytes.len().min(buffer.len() - offset);
        buffer[offset..offset + take].copy_from_slice(&bytes[..take]);
        offset += take;
    }
    Ok(())
}

/// 读取系统随机字节（fail-closed）。
pub fn system_random_bytes<const N: usize>() -> io::Result<[u8; N]> {
    system_random_bytes_with(|buffer| fill_from_os(buffer))
}

/// 使用指定填充器读取系统随机字节；任何失败都返回错误，不回退零值。
pub fn system_random_bytes_with<const N: usize, F>(filler: F) -> io::Result<[u8; N]>
where
    F: FnOnce(&mut [u8]) -> io::Result<()>,
{
    let mut buffer = [0u8; N];
    filler(&mut buffer)?;
    Ok(buffer)
}

/// 读取 32 字节（256 bit）系统随机。
pub fn system_random_32() -> io::Result<[u8; 32]> {
    system_random_bytes::<32>()
}

/// 生成 64 个十六进制字符的 256 bit 令牌。
pub fn random_hex_token() -> io::Result<String> {
    system_random_32().map(|bytes| hex_encode(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_token_is_hex_and_unique() {
        let first = random_hex_token().unwrap();
        let second = random_hex_token().unwrap();
        assert_eq!(first.len(), 64);
        assert!(first.chars().all(|ch| ch.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }

    #[test]
    fn random_source_failure_is_fail_closed_without_zero_fallback() {
        let result: io::Result<[u8; 32]> =
            system_random_bytes_with(|_| Err(io::Error::other("injected failure")));
        assert!(result.is_err());
        let partial: io::Result<[u8; 32]> = system_random_bytes_with(|buffer| {
            buffer[..4].copy_from_slice(&[1, 2, 3, 4]);
            Err(io::Error::other("injected failure"))
        });
        assert!(partial.is_err());
    }

    #[test]
    fn random_sizes_are_respected() {
        let a = system_random_bytes::<16>().unwrap();
        let b = system_random_bytes::<32>().unwrap();
        assert_eq!(a.len(), 16);
        assert_eq!(b.len(), 32);
    }
}
