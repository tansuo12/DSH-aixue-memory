// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use dao_substrate::*;

fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "dao-substrate-t15-{}-{label}-{sequence}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn candidate(overrides: FrameCandidate) -> FrameCandidate {
    overrides
}

fn base_candidate() -> FrameCandidate {
    FrameCandidate {
        memory_id: "mem-1".to_owned(),
        revision_id: "rev-1".to_owned(),
        object_id: "desk".to_owned(),
        facet: "color".to_owned(),
        kind: "observation".to_owned(),
        authority: Authority::Authoritative,
        rank: 0.8,
        conflict: false,
        observed_at: 1,
        source_refs: None,
        signals: None,
    }
}

fn frame(terms: &[&str], candidates: &[FrameCandidate]) -> Frame {
    build_frame(FrameInput {
        form: FrameForm::AgentForm,
        view_id: "view-1".to_owned(),
        turn: 1,
        step: 1,
        at: 1,
        scope: FrameScope {
            tenant_id: "agent".to_owned(),
            workspace_id: "session-1".to_owned(),
            owner_id: "preset".to_owned(),
        },
        terms: terms.iter().map(|term| (*term).to_owned()).collect(),
        candidates: candidates.to_vec(),
        activated: candidates
            .iter()
            .map(|item| format!("{}@{}", item.memory_id, item.revision_id))
            .collect(),
        limits: FrameLimits {
            max_activated: 8,
            max_omitted: 8,
            max_category_roots: 8,
        },
    })
}

#[test]
fn adds_conflict_and_missing_term_loops() {
    let conflict = FrameCandidate {
        conflict: true,
        ..base_candidate()
    };
    let state = update_agent_state(
        &create_empty_agent_state(),
        &frame(&["desk", "color", "smell"], &[conflict]),
        100,
        16,
    );
    assert_eq!(
        state
            .open_loops
            .iter()
            .map(|item| item.id.clone())
            .collect::<Vec<_>>(),
        vec![conflict_loop_id("desk", "color"), missing_loop_id("smell")]
    );
    assert_eq!(
        state
            .open_loops
            .iter()
            .map(|item| item.next_action)
            .collect::<Vec<_>>(),
        vec![NextAction::Ask, NextAction::Search]
    );
}

#[test]
fn keeps_created_at_for_unresolved_loop_and_drops_resolved_one() {
    let conflict = FrameCandidate {
        conflict: true,
        ..base_candidate()
    };
    let first = update_agent_state(
        &create_empty_agent_state(),
        &frame(&["desk", "color", "smell"], &[conflict]),
        100,
        16,
    );
    let mut smell = base_candidate();
    smell.memory_id = "mem-2".to_owned();
    smell.revision_id = "rev-2".to_owned();
    smell.facet = "smell".to_owned();
    let second = update_agent_state(
        &first,
        &frame(&["desk", "color", "smell"], &[base_candidate(), smell]),
        200,
        16,
    );
    assert!(second.open_loops.is_empty());

    let mut other = base_candidate();
    other.object_id = "other".to_owned();
    other.facet = "name".to_owned();
    let retained = update_agent_state(
        &first,
        &frame(&["other"], &[other]),
        200,
        16,
    );
    assert_eq!(
        retained
            .open_loops
            .iter()
            .find(|item| item.id == conflict_loop_id("desk", "color"))
            .map(|item| item.created_at),
        Some(100)
    );
    assert_eq!(retained.open_loops.len(), 2);
}

#[test]
fn bounds_retained_loops() {
    let conflict = FrameCandidate {
        conflict: true,
        ..base_candidate()
    };
    let state = update_agent_state(
        &create_empty_agent_state(),
        &frame(&["desk", "color", "smell", "noise"], &[conflict.clone()]),
        100,
        1,
    );
    assert_eq!(state.open_loops.len(), 1);
    let cleared = update_agent_state(
        &state,
        &frame(&["desk", "color"], &[conflict]),
        200,
        0,
    );
    assert!(cleared.open_loops.is_empty());
}

#[test]
fn round_trips_state_and_fails_loud_on_malformed_file() {
    let root = temp_dir("state");
    let path = root.join("state.json");
    assert!(read_agent_state(&path).unwrap().is_none());
    let conflict = FrameCandidate {
        conflict: true,
        ..base_candidate()
    };
    let state = update_agent_state(
        &create_empty_agent_state(),
        &frame(&["desk", "color"], &[conflict]),
        100,
        16,
    );
    write_agent_state(&path, &state).unwrap();
    assert_eq!(read_agent_state(&path).unwrap(), Some(state));
    fs::write(&path, "{\"version\":\"wrong\"}\n").unwrap();
    let error = read_agent_state(&path).unwrap_err();
    assert!(error.message().contains("invalid agent state"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn loop_ids_round_trip_and_resolution_tracks_missing_terms() {
    let id = conflict_loop_id("desk", "color");
    assert_eq!(id, "conflict:[\"desk\",\"color\"]");
    assert_eq!(missing_loop_id("smell"), "missing:\"smell\"");
    let conflict = FrameCandidate {
        conflict: true,
        ..base_candidate()
    };
    let unresolved = frame(&["desk", "color", "smell"], &[conflict]);
    assert!(!loop_id_is_resolved(&missing_loop_id("smell"), &unresolved));
    let mut with_smell = base_candidate();
    with_smell.facet = "smell".to_owned();
    let covered = frame(&["desk", "color", "smell"], &[base_candidate(), with_smell]);
    assert!(loop_id_is_resolved(&conflict_loop_id("desk", "color"), &covered));
    assert!(loop_id_is_resolved(&missing_loop_id("smell"), &covered));
    let _ = candidate(base_candidate());
}
