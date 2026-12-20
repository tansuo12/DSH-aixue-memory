// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 纯闭合评估：识别解释何时不再产生新假设或新证据，只细化既有结论。

use crate::types::{ClosureAction, ClosureAssessment, ClosureInput, ClosureSignal};

fn monotonic(series: &[f64]) -> bool {
    series
        .iter()
        .enumerate()
        .all(|(index, value)| index == 0 || *value >= series[index - 1])
}

/// 从置信度序列、来源稳定性与假设数评估闭合。
pub fn assess_closure(input: ClosureInput) -> ClosureAssessment {
    let mut signals = Vec::new();
    if !input.confidence_series.is_empty() && monotonic(&input.confidence_series) {
        signals.push(ClosureSignal::ConfidenceMonotonic);
    }
    if input.source_set_stable {
        signals.push(ClosureSignal::SourcesStable);
    }
    if input.hypothesis_count <= 1 {
        signals.push(ClosureSignal::SingleHypothesis);
    }
    if input.repeated_action {
        signals.push(ClosureSignal::RepeatedAction);
    }
    if !input.new_evidence {
        signals.push(ClosureSignal::NoNewEvidence);
    }
    let closed = signals.contains(&ClosureSignal::ConfidenceMonotonic)
        && signals.contains(&ClosureSignal::SourcesStable)
        && signals.contains(&ClosureSignal::SingleHypothesis)
        && signals.contains(&ClosureSignal::NoNewEvidence);
    if closed {
        return ClosureAssessment {
            closed: true,
            signals,
            action: ClosureAction::Stop,
        };
    }
    if input.repeated_action && !input.new_evidence {
        return ClosureAssessment {
            closed: false,
            signals,
            action: ClosureAction::Ask,
        };
    }
    ClosureAssessment {
        closed: false,
        signals,
        action: ClosureAction::Continue,
    }
}
