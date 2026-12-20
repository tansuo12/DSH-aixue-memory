// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! ADR-001 能力 token 与四入口拒绝顺序。
//!
//! token 形如 `v1.<hex(payload_json)>.<hex(hmac_sha256)>`，签名密钥为进程启动时
//! 256 bit 系统随机密钥。校验顺序固定：
//! `CALL_CANCELLED → CAPABILITY_MISSING → CAPABILITY_EXPIRED → CAPABILITY_SCOPE_DENIED`。
//! 只有授权通过后才允许调用提交回调，保证被拒绝/取消调用不提交。

use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use crate::crypto::{constant_time_eq, hex_decode, hex_encode, hmac_sha256};
use crate::random::system_random_32;

/// 契约基线 §6.3 四个 ADR-001 拒绝码（固定顺序）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RefusalCode {
    CallCancelled,
    CapabilityMissing,
    CapabilityExpired,
    CapabilityScopeDenied,
}

impl RefusalCode {
    pub const ORDER: [RefusalCode; 4] = [
        Self::CallCancelled,
        Self::CapabilityMissing,
        Self::CapabilityExpired,
        Self::CapabilityScopeDenied,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CallCancelled => "CALL_CANCELLED",
            Self::CapabilityMissing => "CAPABILITY_MISSING",
            Self::CapabilityExpired => "CAPABILITY_EXPIRED",
            Self::CapabilityScopeDenied => "CAPABILITY_SCOPE_DENIED",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "CALL_CANCELLED" => Some(Self::CallCancelled),
            "CAPABILITY_MISSING" => Some(Self::CapabilityMissing),
            "CAPABILITY_EXPIRED" => Some(Self::CapabilityExpired),
            "CAPABILITY_SCOPE_DENIED" => Some(Self::CapabilityScopeDenied),
            _ => None,
        }
    }
}

impl std::fmt::Display for RefusalCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::error::Error for RefusalCode {}

/// ADR-001 固定四入口。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KernelEntry {
    WriteFacet,
    AssembleContext,
    Awaken,
    CheckCapability,
}

impl KernelEntry {
    pub const ALL: [KernelEntry; 4] = [
        Self::WriteFacet,
        Self::AssembleContext,
        Self::Awaken,
        Self::CheckCapability,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WriteFacet => "write_facet",
            Self::AssembleContext => "assemble_context",
            Self::Awaken => "awaken",
            Self::CheckCapability => "check_capability",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "write_facet" => Some(Self::WriteFacet),
            "assemble_context" => Some(Self::AssembleContext),
            "awaken" => Some(Self::Awaken),
            "check_capability" => Some(Self::CheckCapability),
            _ => None,
        }
    }
}

/// 一次跨语言调用的输入（对照 `rust-kernel-contract.spec.ts` 的 `KernelCall`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelCallInput<'a> {
    pub id: &'a str,
    pub entry: KernelEntry,
    pub token: Option<&'a str>,
    pub scope: Option<&'a str>,
    pub cancelled: bool,
}

/// 已验签的能力 token 载荷。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityClaims {
    pub token_id: String,
    pub expires_at_ms: i64,
    pub scope: String,
}

/// 能力 token 签发与校验器。
#[derive(Debug)]
pub struct CapabilityIssuer {
    secret: [u8; 32],
    next_id: AtomicU64,
}

impl CapabilityIssuer {
    /// 使用显式 256 bit 密钥构造（测试/宿主注入）。
    pub fn with_secret(secret: [u8; 32]) -> Self {
        Self {
            secret,
            next_id: AtomicU64::new(1),
        }
    }

    /// 从系统随机源生成 256 bit 密钥（fail-closed）。
    pub fn from_random() -> io::Result<Self> {
        Ok(Self::with_secret(system_random_32()?))
    }

    /// 签发绑定 scope 与过期时间（epoch ms）的 token。
    pub fn issue(&self, scope: &str, expires_at_ms: i64) -> String {
        let sequence = self.next_id.fetch_add(1, Ordering::Relaxed);
        let token_id = format!("cap-{sequence}");
        self.issue_with_id(scope, expires_at_ms, &token_id)
    }

    /// 以指定 token id 签发（便于审计与测试）。
    pub fn issue_with_id(&self, scope: &str, expires_at_ms: i64, token_id: &str) -> String {
        let payload = json!({
            "id": token_id,
            "exp": expires_at_ms,
            "scope": scope,
        });
        let payload_text = serde_json::to_vec(&payload).expect("capability payload serializes");
        let payload_hex = hex_encode(&payload_text);
        let signed = format!("v1.{payload_hex}");
        let mac = hmac_sha256(&self.secret, signed.as_bytes());
        format!("{signed}.{}", hex_encode(&mac))
    }

    /// 解析并验签 token；签名/格式失败按 `CAPABILITY_MISSING` 处理。
    pub fn verify_signature(&self, token: &str) -> Result<CapabilityClaims, RefusalCode> {
        let mut parts = token.split('.');
        let version = parts.next();
        let payload_hex = parts.next();
        let mac_hex = parts.next();
        if parts.next().is_some() || version != Some("v1") {
            return Err(RefusalCode::CapabilityMissing);
        }
        let (Some(payload_hex), Some(mac_hex)) = (payload_hex, mac_hex) else {
            return Err(RefusalCode::CapabilityMissing);
        };
        let Some(expected) = hex_decode(mac_hex) else {
            return Err(RefusalCode::CapabilityMissing);
        };
        let Some(payload_bytes) = hex_decode(payload_hex) else {
            return Err(RefusalCode::CapabilityMissing);
        };
        let signed = format!("v1.{payload_hex}");
        let actual = hmac_sha256(&self.secret, signed.as_bytes());
        if !constant_time_eq(&expected, &actual) {
            return Err(RefusalCode::CapabilityMissing);
        }
        let Ok(value) = serde_json::from_slice::<Value>(&payload_bytes) else {
            return Err(RefusalCode::CapabilityMissing);
        };
        let Some(object) = value.as_object() else {
            return Err(RefusalCode::CapabilityMissing);
        };
        let Some(token_id) = object.get("id").and_then(Value::as_str) else {
            return Err(RefusalCode::CapabilityMissing);
        };
        let Some(expires_at_ms) = object.get("exp").and_then(Value::as_i64) else {
            return Err(RefusalCode::CapabilityMissing);
        };
        let Some(scope) = object.get("scope").and_then(Value::as_str) else {
            return Err(RefusalCode::CapabilityMissing);
        };
        Ok(CapabilityClaims {
            token_id: token_id.to_owned(),
            expires_at_ms,
            scope: scope.to_owned(),
        })
    }

    /// 按固定顺序校验一次调用：取消 → token 存在/可信 → 过期 → scope。
    pub fn authorize(
        &self,
        token: Option<&str>,
        call_scope: Option<&str>,
        cancelled: bool,
        now_ms: i64,
    ) -> Result<CapabilityClaims, RefusalCode> {
        if cancelled {
            return Err(RefusalCode::CallCancelled);
        }
        let Some(token) = token.filter(|value| !value.is_empty()) else {
            return Err(RefusalCode::CapabilityMissing);
        };
        let claims = self.verify_signature(token)?;
        if claims.expires_at_ms <= now_ms {
            return Err(RefusalCode::CapabilityExpired);
        }
        match call_scope {
            Some(scope) if scope == claims.scope => Ok(claims),
            _ => Err(RefusalCode::CapabilityScopeDenied),
        }
    }
}

/// 校验 ADR-001 调用；失败返回拒绝码，不执行任何副作用。
pub fn authorize_kernel_call(
    issuer: &CapabilityIssuer,
    call: &KernelCallInput<'_>,
    now_ms: i64,
) -> Result<CapabilityClaims, RefusalCode> {
    issuer.authorize(call.token, call.scope, call.cancelled, now_ms)
}

/// 仅在授权通过后调用一次 `commit`，返回 `(claims, commit_result)`。
///
/// 被拒绝或取消的调用绝不会触碰 `commit`（"仅接受调用可提交"）。
pub fn dispatch_kernel_call<T, F: FnOnce() -> T>(
    issuer: &CapabilityIssuer,
    call: &KernelCallInput<'_>,
    now_ms: i64,
    commit: F,
) -> Result<(CapabilityClaims, T), RefusalCode> {
    let claims = authorize_kernel_call(issuer, call, now_ms)?;
    let outcome = commit();
    Ok((claims, outcome))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCOPE: &str = "tenant:t/workspace:w/owner:o";

    fn issuer() -> CapabilityIssuer {
        CapabilityIssuer::with_secret([7u8; 32])
    }

    #[test]
    fn issues_and_verifies_token() {
        let issuer = issuer();
        let token = issuer.issue(SCOPE, 2_000);
        let claims = issuer.verify_signature(&token).unwrap();
        assert_eq!(claims.scope, SCOPE);
        assert_eq!(claims.expires_at_ms, 2_000);
        assert!(issuer.authorize(Some(&token), Some(SCOPE), false, 1_000).is_ok());
    }

    #[test]
    fn tampered_or_malformed_token_is_missing() {
        let issuer = issuer();
        let token = issuer.issue(SCOPE, 2_000);
        let mut tampered = token.clone().into_bytes();
        let last = tampered.len() - 1;
        tampered[last] = if tampered[last] == b'0' { b'1' } else { b'0' };
        let tampered = String::from_utf8(tampered).unwrap();
        assert_eq!(
            issuer.authorize(Some(&tampered), Some(SCOPE), false, 1_000),
            Err(RefusalCode::CapabilityMissing)
        );
        assert_eq!(
            issuer.authorize(Some("v1.not-a-token"), Some(SCOPE), false, 1_000),
            Err(RefusalCode::CapabilityMissing)
        );
        let wrong_issuer = CapabilityIssuer::with_secret([8u8; 32]);
        assert_eq!(
            wrong_issuer.authorize(Some(&token), Some(SCOPE), false, 1_000),
            Err(RefusalCode::CapabilityMissing)
        );
    }

    #[test]
    fn expiry_and_scope_order_is_fixed() {
        let issuer = issuer();
        let valid = issuer.issue(SCOPE, 2_000);
        let expired = issuer.issue(SCOPE, 1_000);
        // 取消优先于一切。
        assert_eq!(
            issuer.authorize(None, Some("other"), true, 1_000),
            Err(RefusalCode::CallCancelled)
        );
        assert_eq!(
            issuer.authorize(Some(&expired), Some(SCOPE), true, 1_000),
            Err(RefusalCode::CallCancelled)
        );
        // 缺失优先于过期/scope。
        assert_eq!(
            issuer.authorize(None, Some("other"), false, 5_000),
            Err(RefusalCode::CapabilityMissing)
        );
        // 过期优先于 scope。
        assert_eq!(
            issuer.authorize(Some(&expired), Some("other"), false, 1_000),
            Err(RefusalCode::CapabilityExpired)
        );
        // 有效 token + scope 不匹配。
        assert_eq!(
            issuer.authorize(Some(&valid), Some("other"), false, 1_000),
            Err(RefusalCode::CapabilityScopeDenied)
        );
        // 无 scope 调用视为 scope 不匹配。
        assert_eq!(
            issuer.authorize(Some(&valid), None, false, 1_000),
            Err(RefusalCode::CapabilityScopeDenied)
        );
        // 恰在过期时刻拒绝（expiresAt <= NOW）。
        assert_eq!(
            issuer.authorize(Some(&valid), Some(SCOPE), false, 2_000),
            Err(RefusalCode::CapabilityExpired)
        );
    }

    #[test]
    fn all_four_entries_apply_same_order_and_never_commit_on_refusal() {
        let issuer = issuer();
        let valid = issuer.issue(SCOPE, 2_000);
        let expired = issuer.issue(SCOPE, 500);
        for entry in KernelEntry::ALL {
            let mut commits = 0;
            let call = KernelCallInput {
                id: "c1",
                entry,
                token: None,
                scope: Some(SCOPE),
                cancelled: false,
            };
            assert_eq!(
                dispatch_kernel_call(&issuer, &call, 1_000, || commits += 1),
                Err(RefusalCode::CapabilityMissing)
            );
            assert_eq!(commits, 0);

            let call = KernelCallInput {
                token: Some(&expired),
                ..call
            };
            assert_eq!(
                dispatch_kernel_call(&issuer, &call, 1_000, || commits += 1),
                Err(RefusalCode::CapabilityExpired)
            );
            assert_eq!(commits, 0);

            let call = KernelCallInput {
                token: Some(&valid),
                scope: Some("other"),
                ..call
            };
            assert_eq!(
                dispatch_kernel_call(&issuer, &call, 1_000, || commits += 1),
                Err(RefusalCode::CapabilityScopeDenied)
            );
            assert_eq!(commits, 0);

            let call = KernelCallInput {
                token: Some(&valid),
                scope: Some(SCOPE),
                cancelled: true,
                ..call
            };
            assert_eq!(
                dispatch_kernel_call(&issuer, &call, 1_000, || commits += 1),
                Err(RefusalCode::CallCancelled)
            );
            assert_eq!(commits, 0);

            let call = KernelCallInput {
                token: Some(&valid),
                scope: Some(SCOPE),
                cancelled: false,
                ..call
            };
            let (claims, outcome) =
                dispatch_kernel_call(&issuer, &call, 1_000, || {
                    commits += 1;
                    "committed"
                })
                .unwrap();
            assert_eq!(claims.scope, SCOPE);
            assert_eq!(outcome, "committed");
            assert_eq!(commits, 1);
        }
    }

    #[test]
    fn refusal_codes_match_contract_strings() {
        assert_eq!(
            RefusalCode::ORDER.map(RefusalCode::as_str),
            [
                "CALL_CANCELLED",
                "CAPABILITY_MISSING",
                "CAPABILITY_EXPIRED",
                "CAPABILITY_SCOPE_DENIED"
            ]
        );
        assert_eq!(KernelEntry::ALL.map(KernelEntry::as_str), crate::ADR_ENTRY_POINTS);
    }
}
