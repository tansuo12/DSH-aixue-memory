// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 纯写门：决定一条提议属性是直写、候选、送审还是拒绝；不检查正文/凭据，不修改记忆。

use crate::types::{WriteGateAction, WriteGateDecision, WriteGateInput, WriteGateReason, WriteTrigger};

/// 根据触发与证据事实决定处置；不修改任何记忆。
pub fn decide_write(input: WriteGateInput) -> WriteGateDecision {
    let Some(trigger) = input.trigger else {
        return WriteGateDecision {
            action: WriteGateAction::Reject,
            reason: WriteGateReason::NoTrigger,
            trigger: None,
        };
    };
    if input.conflict {
        return WriteGateDecision {
            action: WriteGateAction::Review,
            reason: WriteGateReason::Conflict,
            trigger: Some(trigger),
        };
    }
    if trigger == WriteTrigger::ExplicitStatement && input.direct_user_statement {
        return WriteGateDecision {
            action: WriteGateAction::Write,
            reason: WriteGateReason::ExplicitUserFact,
            trigger: Some(trigger),
        };
    }
    if trigger == WriteTrigger::TaskRequirement && input.task_requires {
        return WriteGateDecision {
            action: WriteGateAction::Candidate,
            reason: WriteGateReason::TaskRequires,
            trigger: Some(trigger),
        };
    }
    if trigger == WriteTrigger::Contradiction {
        return WriteGateDecision {
            action: WriteGateAction::Review,
            reason: WriteGateReason::Conflict,
            trigger: Some(trigger),
        };
    }
    WriteGateDecision {
        action: WriteGateAction::Candidate,
        reason: WriteGateReason::NeedsConfirmation,
        trigger: Some(trigger),
    }
}
