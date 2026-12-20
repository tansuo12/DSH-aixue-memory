// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use dao_substrate::*;
use serde_json::{Value, json};

fn temp_dir(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "dao-substrate-agent-t15-{}-{label}-{sequence}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

fn candidate() -> FrameCandidate {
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
        source_refs: Some(vec!["s1".to_owned()]),
        signals: Some(FrameSignals {
            recency: 0.9,
            relevance: 0.8,
            actionability: 1.0,
        }),
    }
}

struct FakeMemory {
    candidates: Vec<FrameCandidate>,
}

impl AgentMemorySource for FakeMemory {
    type Trigger = ();

    fn wake(&self, _step: &AgentStep) -> Option<Self::Trigger> {
        Some(())
    }

    fn awaken(&self, _trigger: &Self::Trigger) -> Vec<FrameCandidate> {
        self.candidates.clone()
    }
}

struct FakeHost {
    provided: usize,
    warnings: Vec<String>,
    records: Vec<(String, Value)>,
    fail_records: bool,
}

impl FakeHost {
    fn new() -> Self {
        Self {
            provided: 0,
            warnings: Vec::new(),
            records: Vec::new(),
            fail_records: false,
        }
    }
}

impl AgentSubstrateHost for FakeHost {
    fn provide_substrate(&mut self) {
        self.provided += 1;
    }

    fn warn(&mut self, message: &str) {
        self.warnings.push(message.to_owned());
    }

    fn append_plugin_record(&mut self, record_type: &str, data: &Value) -> Result<(), String> {
        if self.fail_records {
            return Err("append failed".to_owned());
        }
        self.records.push((record_type.to_owned(), data.clone()));
        Ok(())
    }
}

struct FakeAdmin {
    grants: Vec<(String, Vec<String>)>,
}

impl FakeAdmin {
    fn new() -> Self {
        Self {
            grants: Vec::new(),
        }
    }
}

impl CapabilityAdmin for FakeAdmin {
    fn grant_capability(
        &mut self,
        session_id: &str,
        actions: &[SessionCapabilityAction],
    ) -> CapabilityGrantResult {
        self.grants.push((
            session_id.to_owned(),
            actions
                .iter()
                .map(|action| action.as_str().to_owned())
                .collect(),
        ));
        CapabilityGrantResult {
            ok: true,
            code: None,
        }
    }
}

fn step(text: &str, turn: i64, step_number: i64) -> AgentStep {
    AgentStep {
        messages: vec![AgentMessage::user_text(text)],
        turn,
        step: step_number,
        at: 100,
    }
}

fn small_options() -> AgentModeOptions {
    AgentModeOptions {
        max_activated: 8,
        max_omitted: 8,
        max_category_roots: 8,
        max_frame_bytes: 512,
        state_path: String::new(),
        state_max_open_loops: 16,
    }
}

#[test]
fn injects_one_bounded_frame_base_from_awakened_candidates() {
    let memory = FakeMemory {
        candidates: vec![candidate()],
    };
    let mut host = FakeHost::new();
    let mut admin = FakeAdmin::new();
    let mut substrate = mount_agent_substrate(
        &mut host,
        Some(&mut admin),
        "session-1",
        Some(&memory),
        small_options(),
    )
    .expect("mounted");
    let outcome = substrate.pre_step(&mut host, &memory, &step("desk color?", 1, 1));
    assert_eq!(outcome.decision, PreStepDecision::Enter);
    let text = outcome.injected_text.expect("injected");
    assert!(text.contains("[dao-substrate frame]"));
    assert!(text.contains("desk.color"));
    assert!(text.len() <= 512);
    assert_eq!(
        admin.grants,
        vec![(
            "session-1".to_owned(),
            vec!["read".to_owned(), "write".to_owned(), "trace".to_owned()]
        )]
    );
    let frames: Vec<&Value> = host
        .records
        .iter()
        .filter(|(kind, _)| kind == SUBSTRATE_FRAME_RECORD)
        .map(|(_, data)| data)
        .collect();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0]["version"], json!("dao-substrate-frame-v1"));
}

#[test]
fn mounts_when_host_admin_surface_is_absent() {
    let memory = FakeMemory {
        candidates: vec![candidate()],
    };
    let mut host = FakeHost::new();
    let mut substrate =
        mount_agent_substrate(&mut host, None, "session-1", Some(&memory), small_options())
            .expect("mounted without admin");
    assert_eq!(host.provided, 1);
    let outcome = substrate.pre_step(&mut host, &memory, &step("desk color?", 1, 1));
    assert_eq!(outcome.decision, PreStepDecision::Enter);
}

#[test]
fn shows_uncovered_terms_as_missingness_in_injected_frame() {
    let memory = FakeMemory {
        candidates: vec![candidate()],
    };
    let mut host = FakeHost::new();
    let mut substrate =
        mount_agent_substrate(&mut host, None, "session-1", Some(&memory), small_options())
            .expect("mounted");
    let outcome = substrate.pre_step(&mut host, &memory, &step("desk color smell?", 1, 1));
    let text = outcome.injected_text.expect("injected");
    assert!(text.contains("missingness: no-handle-coverage unknown=[smell]"));
}

#[test]
fn persists_conflict_open_loops_and_renders_them_in_a_later_agent() {
    let root = temp_dir("persist");
    let state_path = root.join("agent-state.json");
    let mut options = small_options();
    options.state_path = state_path.to_string_lossy().into_owned();
    let mut conflict = candidate();
    conflict.conflict = true;
    let mut host = FakeHost::new();
    let memory = FakeMemory {
        candidates: vec![conflict],
    };
    let mut first =
        mount_agent_substrate(&mut host, None, "session-1", Some(&memory), options.clone())
            .expect("first mounted");
    let first_outcome = first.pre_step(&mut host, &memory, &step("desk color?", 1, 1));
    assert_eq!(first_outcome.decision, PreStepDecision::Enter);
    let state = read_agent_state(&state_path).unwrap().expect("state");
    assert!(state
        .open_loops
        .iter()
        .any(|item| item.id == conflict_loop_id("desk", "color")));
    let frame_record = host
        .records
        .iter()
        .find(|(kind, _)| kind == SUBSTRATE_FRAME_RECORD)
        .map(|(_, data)| data.clone())
        .unwrap();
    assert_eq!(
        frame_record["agentOpenLoops"][0]["id"],
        json!(conflict_loop_id("desk", "color"))
    );

    let mut second_host = FakeHost::new();
    let mut other = candidate();
    other.memory_id = "mem-2".to_owned();
    other.revision_id = "rev-2".to_owned();
    other.object_id = "other".to_owned();
    other.facet = "name".to_owned();
    let second_memory = FakeMemory {
        candidates: vec![other],
    };
    let mut second =
        mount_agent_substrate(&mut second_host, None, "session-2", Some(&second_memory), options)
            .expect("second mounted");
    let outcome = second.pre_step(&mut second_host, &second_memory, &step("other name?", 1, 1));
    let text = outcome.injected_text.expect("injected");
    assert!(text.contains("open loop Resolve conflicting values for desk.color (ask)"));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn enforces_stop_closure_for_later_pre_steps_of_same_turn() {
    let memory = FakeMemory {
        candidates: vec![candidate()],
    };
    let mut host = FakeHost::new();
    let mut substrate =
        mount_agent_substrate(&mut host, None, "session-1", Some(&memory), small_options())
            .expect("mounted");
    let first = substrate.pre_step(&mut host, &memory, &step("desk color?", 1, 1));
    assert_eq!(first.decision, PreStepDecision::Enter);
    let second = substrate.pre_step(&mut host, &memory, &step("desk color?", 2, 1));
    assert_eq!(second.decision, PreStepDecision::Enter);
    let record = substrate
        .turn_stopping(&mut host, 2)
        .expect("stop proposal");
    assert_eq!(record.action, ClosureAction::Stop);
    assert!(record.closed);
    assert!(host
        .records
        .iter()
        .any(|(kind, _)| kind == CLOSURE_RECORD));
    let rejected = substrate.pre_step(&mut host, &memory, &step("desk color?", 2, 2));
    assert_eq!(rejected.decision, PreStepDecision::Reject);
    let next_turn = substrate.pre_step(&mut host, &memory, &step("desk color?", 3, 1));
    assert_eq!(next_turn.decision, PreStepDecision::Enter);
}

#[test]
fn leaves_host_recall_active_when_host_memory_surface_is_absent() {
    let mut host = FakeHost::new();
    let mounted = mount_agent_substrate::<FakeMemory>(
        &mut host,
        None,
        "session-1",
        None,
        small_options(),
    );
    assert!(mounted.is_none());
    assert_eq!(host.provided, 0);
    assert_eq!(host.warnings.len(), 1);
    assert!(host.warnings[0].contains("frame injection is disabled"));
}

#[test]
fn corrupt_state_file_disables_persistence_without_overwriting() {
    let root = temp_dir("corrupt");
    let state_path = root.join("agent-state.json");
    fs::write(&state_path, "{\"version\":\"wrong\"}\n").unwrap();
    let mut options = small_options();
    options.state_path = state_path.to_string_lossy().into_owned();
    let memory = FakeMemory {
        candidates: vec![candidate()],
    };
    let mut host = FakeHost::new();
    let mut substrate =
        mount_agent_substrate(&mut host, None, "session-1", Some(&memory), options)
            .expect("mounted even with corrupt state");
    assert!(!substrate.state_persistent());
    assert!(host
        .warnings
        .iter()
        .any(|message| message.contains("agent state unavailable")));
    let outcome = substrate.pre_step(&mut host, &memory, &step("desk color?", 1, 1));
    assert_eq!(outcome.decision, PreStepDecision::Enter);
    assert_eq!(
        fs::read_to_string(&state_path).unwrap(),
        "{\"version\":\"wrong\"}\n"
    );
    let _ = fs::remove_dir_all(&root);
}
