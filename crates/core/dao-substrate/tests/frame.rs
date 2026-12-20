// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use dao_substrate::*;

fn scope() -> FrameScope {
    FrameScope {
        tenant_id: "local".to_owned(),
        workspace_id: "D:\\deepseek".to_owned(),
        owner_id: "host".to_owned(),
    }
}

fn limits() -> FrameLimits {
    FrameLimits {
        max_activated: 8,
        max_omitted: 8,
        max_category_roots: 4,
    }
}

fn candidate(
    memory_id: &str,
    revision_id: &str,
    object_id: &str,
    facet: &str,
) -> FrameCandidate {
    FrameCandidate {
        memory_id: memory_id.to_owned(),
        revision_id: revision_id.to_owned(),
        object_id: object_id.to_owned(),
        facet: facet.to_owned(),
        kind: "observation".to_owned(),
        authority: Authority::Inferred,
        rank: 0.5,
        conflict: false,
        observed_at: 1,
        source_refs: None,
        signals: None,
    }
}

fn frame(overrides: FrameInput) -> FrameInput {
    overrides
}

fn base_input() -> FrameInput {
    FrameInput {
        form: FrameForm::PluginForm,
        view_id: "view-1".to_owned(),
        turn: 1,
        step: 1,
        at: 1,
        scope: scope(),
        terms: vec!["desk".to_owned(), "color".to_owned()],
        candidates: Vec::new(),
        activated: Vec::new(),
        limits: limits(),
    }
}

#[test]
fn build_frame_surfaces_selected_candidates_and_reports_rank_cutoff_omissions() {
    let mut desk = candidate("mem-desk", "rev-1", "desk", "color");
    desk.authority = Authority::Authoritative;
    desk.rank = 0.9;
    desk.source_refs = Some(vec!["s1".to_owned(), "s2".to_owned(), "s3".to_owned()]);
    let mut owner = candidate("mem-owner", "rev-2", "desk", "owner.role");
    owner.rank = 0.4;
    owner.signals = Some(FrameSignals {
        recency: 0.6,
        relevance: 0.5,
        actionability: 1.0,
    });
    let chair = candidate("mem-chair", "rev-3", "chair", "color");
    let input = frame(FrameInput {
        candidates: vec![desk, owner, chair],
        activated: vec!["mem-desk@rev-1".to_owned(), "mem-owner@rev-2".to_owned()],
        ..base_input()
    });
    let result = build_frame(input);
    assert_eq!(
        result
            .activated
            .iter()
            .map(|item| item.memory_id.as_str())
            .collect::<Vec<_>>(),
        vec!["mem-desk", "mem-owner"]
    );
    assert_eq!(result.omitted.len(), 1);
    assert_eq!(result.omitted[0].memory_id, "mem-chair");
    assert_eq!(result.omitted[0].object_id, "chair");
    assert_eq!(result.omitted[0].facet, "color");
    assert_eq!(result.omitted[0].reason, OmittedReason::RankCutoff);
    assert_eq!(result.omitted_count, 1);
    assert_eq!(result.situation.category_skeleton, vec!["desk"]);
    assert_eq!(result.action.kind, FrameActionKind::Recall);
    assert_eq!(result.action.reason, FrameActionReason::MemoryCovered);
    assert!(result.missingness.evaluated);
    assert!(result.missingness.unknown_terms.is_empty());
    assert_eq!(result.missingness.reason, MissingnessReason::None);
}

#[test]
fn four_depth_derives_each_dimension_independently() {
    let mut item = candidate("m", "r", "desk", "color");
    item.authority = Authority::Derived;
    item.source_refs = Some(Vec::new());
    item.signals = Some(FrameSignals {
        recency: 0.4,
        relevance: 1.0,
        actionability: 1.0,
    });
    let depth = four_depth_of(&item);
    assert_eq!(depth.confidence, DepthLevel::Low);
    assert_eq!(depth.accessibility, DepthLevel::Low);
    assert_eq!(depth.coverage, DepthLevel::Unknown);
    assert_eq!(depth.resolution, DepthLevel::Low);
    assert_eq!(depth.source, FourDepthSource::Derived);
}

#[test]
fn build_frame_asks_on_conflict_and_searches_when_terms_have_no_coverage() {
    let mut conflict = candidate("m1", "r1", "desk", "color");
    conflict.conflict = true;
    let ask = build_frame(FrameInput {
        terms: vec!["desk".to_owned()],
        candidates: vec![conflict],
        activated: vec!["m1@r1".to_owned()],
        ..base_input()
    });
    assert_eq!(ask.action.kind, FrameActionKind::Ask);
    assert_eq!(ask.action.reason, FrameActionReason::Conflict);
    assert_eq!(ask.open_loops.len(), 1);

    let plain = candidate("m2", "r2", "desk", "color");
    let search = build_frame(FrameInput {
        terms: vec!["mrr".to_owned()],
        candidates: vec![plain],
        activated: vec!["m2@r2".to_owned()],
        ..base_input()
    });
    assert_eq!(search.action.kind, FrameActionKind::Search);
    assert_eq!(search.action.reason, FrameActionReason::MemoryMissing);
    assert_eq!(search.missingness.unknown_terms, vec!["mrr"]);
    assert_eq!(
        search.missingness.reason,
        MissingnessReason::NoHandleCoverage
    );
}

#[test]
fn build_frame_reports_plugin_and_agent_capabilities_truthfully() {
    let plugin = build_frame(base_input());
    assert_eq!(plugin.capabilities.substrate, FrameForm::PluginForm);
    assert_eq!(
        plugin.capabilities.write_gate,
        WriteGateCapability::NotImplemented
    );
    assert_eq!(
        plugin.capabilities.closure,
        ClosureCapability::NotEvaluated
    );
    let agent = build_frame(FrameInput {
        form: FrameForm::AgentForm,
        ..base_input()
    });
    assert_eq!(agent.capabilities.substrate, FrameForm::AgentForm);
    assert_eq!(
        agent.capabilities.write_gate,
        WriteGateCapability::ExplicitStatement
    );
    assert_eq!(agent.capabilities.closure, ClosureCapability::EnforcedStop);
}
