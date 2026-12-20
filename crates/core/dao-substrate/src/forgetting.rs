// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 纯遗忘规划：压缩低访问观察、退役无来源且不再使用的值；身份/关系需显式同意。

use crate::types::{
    ForgettingAction, ForgettingDecision, ForgettingInput, ForgettingReason, MemoryKind,
};

/// 决定一条记忆的遗忘处置；不删除任何记录。
pub fn plan_forgetting(input: ForgettingInput) -> ForgettingDecision {
    if matches!(input.kind, MemoryKind::Identity | MemoryKind::Relationship) && !input.consent {
        return ForgettingDecision {
            action: ForgettingAction::AskConsent,
            reason: ForgettingReason::IdentityNeedsConsent,
        };
    }
    if input.access_count >= 3 {
        return ForgettingDecision {
            action: ForgettingAction::Keep,
            reason: ForgettingReason::ActiveUse,
        };
    }
    if input.has_sources {
        return ForgettingDecision {
            action: ForgettingAction::Keep,
            reason: ForgettingReason::Sourced,
        };
    }
    if input.age_ms >= input.compress_after_ms {
        return ForgettingDecision {
            action: ForgettingAction::Compress,
            reason: ForgettingReason::LowAccess,
        };
    }
    ForgettingDecision {
        action: ForgettingAction::Keep,
        reason: ForgettingReason::ActiveUse,
    }
}
