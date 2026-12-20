// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! `dao-ipc-protocol` — 版本化 JSON-RPC 协议、有界帧编解码、ADR-001 能力 token
//! 与系统随机源（T-I17）。
//!
//! 本 crate 只承载纯协议事实：版本常量、JSON-RPC 2.0 信封、错误映射、换行分隔
//! 的有界帧读写、HMAC-SHA256 签名能力 token 与四个 ADR-001 入口的拒绝顺序。
//! 不包含传输监听、线程调度或业务实现（这些落在 `dao-plugin-sidecar`）；不引入
//! 外部 crate（仅使用工作区既有 `serde_json`），不包含不安全代码。
//!
//! 说明与威胁模型见 `docs/rust-rewrite/sidecar-ipc.md`。
#![forbid(unsafe_code)]

pub mod capability;
pub mod crypto;
pub mod error;
pub mod frame;
pub mod jsonrpc;
pub mod random;

/// 骨架期清单自检使用：当前 crate 的清单名称。
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// 分层自检使用：协议层依赖的核心 crate 名称。
pub const CORE_CRATE_NAME: &str = dao_core::CRATE_NAME;

pub use capability::{
    CapabilityClaims, CapabilityIssuer, KernelCallInput, KernelEntry, RefusalCode,
    authorize_kernel_call, dispatch_kernel_call,
};
pub use crypto::{constant_time_eq, hex_decode, hex_encode, hmac_sha256, sha256};
pub use error::{
    JSONRPC_INVALID_PARAMS, JSONRPC_INVALID_REQUEST, JSONRPC_INTERNAL_ERROR,
    JSONRPC_METHOD_NOT_FOUND, JSONRPC_PARSE_ERROR, JSONRPC_SERVER_ERROR,
    JSONRPC_SERVER_NOT_INITIALIZED, JSONRPC_VERSION, RpcError,
};
pub use frame::{
    DEFAULT_MAX_FRAME_BYTES, FrameOutcome, encode_frame, read_frame, write_frame,
};
pub use jsonrpc::{
    ParsedMessage, ParsedRequest, parse_message, result_response, error_response,
};
pub use random::{system_random_32, system_random_bytes, random_hex_token};

/// 协议名（用于 `initialize` / `status` 结果与 T-I20 兼容口径）。
pub const PROTOCOL_NAME: &str = "dsh-dao-sidecar";
/// 当前协议版本（版本协商与版本拒绝的唯一事实来源）。
pub const PROTOCOL_VERSION: &str = "1.0";
/// 服务端接受的协议版本（仅当前版本；不兼容版本显式拒绝）。
pub const SUPPORTED_PROTOCOL_VERSIONS: [&str; 1] = [PROTOCOL_VERSION];
/// 服务端版本（来自 Cargo 包版本）。
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// 版本协商：仅接受精确受支持的版本，否则返回 `None`（显式拒绝，不做降级猜测）。
pub fn negotiate_protocol_version(requested: &str) -> Option<&'static str> {
    SUPPORTED_PROTOCOL_VERSIONS
        .iter()
        .copied()
        .find(|version| *version == requested)
}

/// ADR-001 固定四入口（与 `rust-kernel-contract.spec.ts` 逐字一致）。
pub const ADR_ENTRY_POINTS: [&str; 4] = [
    "write_facet",
    "assemble_context",
    "awaken",
    "check_capability",
];

/// sidecar 协议方法全集（顺序即 `initialize` 报告顺序）。
pub const SIDECAR_METHODS: [&str; 22] = [
    "initialize",
    "ping",
    "shutdown",
    "status/get",
    "config/get",
    "capability/issue",
    "recall/assemble_context",
    "recall/awaken",
    "tools/list",
    "tools/call",
    "admin/capability/grant",
    "admin/capability/revoke",
    "admin/capability/release",
    "admin/capability/list",
    "admin/capability/check",
    "admin/p2/status",
    "write_facet",
    "assemble_context",
    "awaken",
    "check_capability",
    "$/cancelRequest",
    "notifications/initialized",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_pins_toolchain_and_links_core() {
        assert_eq!(CRATE_NAME, "dao-ipc-protocol");
        assert_eq!(env!("CARGO_PKG_RUST_VERSION"), "1.100.1");
        assert_eq!(CORE_CRATE_NAME, "dao-core");
    }

    #[test]
    fn protocol_version_is_strict() {
        assert_eq!(negotiate_protocol_version("1.0"), Some("1.0"));
        assert_eq!(negotiate_protocol_version("2.0"), None);
        assert_eq!(negotiate_protocol_version(""), None);
        assert_eq!(SUPPORTED_PROTOCOL_VERSIONS, ["1.0"]);
    }

    #[test]
    fn adr_entries_match_contract_exactly() {
        assert_eq!(
            ADR_ENTRY_POINTS,
            ["write_facet", "assemble_context", "awaken", "check_capability"]
        );
    }

    #[test]
    fn method_list_contains_core_and_adr_entries() {
        for name in [
            "initialize",
            "ping",
            "shutdown",
            "status/get",
            "config/get",
            "tools/list",
            "tools/call",
            "write_facet",
            "assemble_context",
            "awaken",
            "check_capability",
        ] {
            assert!(SIDECAR_METHODS.contains(&name), "missing method {name}");
        }
    }
}
