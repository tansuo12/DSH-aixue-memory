// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

mod common;

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use common::{TempDir, fixture_path, load_fixture};
use dao_core::ledger::{
    AuthorityTier, FacetValue, Knower, KnowerType, MeasureSource, RecordKind, RevisionRecord,
    RootRecord, Scope,
};
use dao_memory::*;
use serde_json::{Value, json};

fn wm_scope() -> Scope {
    Scope {
        tenant_id: "tenant".to_owned(),
        workspace_id: "workspace".to_owned(),
        owner_id: "owner".to_owned(),
    }
}

fn options(root: &std::path::Path, overrides: impl FnOnce(&mut WorkingMemoryOptions)) -> WorkingMemoryOptions {
    let mut options = WorkingMemoryOptions {
        directory: root.to_path_buf(),
        scope: wm_scope(),
        max_entries: 10,
        max_chars: 1000,
        entry_max_chars: 100,
        max_timeline_tasks: 64,
        max_timeline_reports: 8,
        max_focus_objects: 8,
        retention_ms: 1000,
    };
    overrides(&mut options);
    options
}

struct FakeSession {
    id: String,
    events: Rc<RefCell<Vec<WorkingMemorySessionEvent>>>,
}

impl WorkingMemorySession for FakeSession {
    fn id(&self) -> &str {
        &self.id
    }

    fn read_events(&self, from_seq: i64) -> Result<Vec<WorkingMemorySessionEvent>, String> {
        Ok(self
            .events
            .borrow()
            .iter()
            .filter(|event| event.seq >= from_seq)
            .cloned()
            .collect())
    }
}

fn session(id: &str, events: Vec<WorkingMemorySessionEvent>) -> FakeSession {
    FakeSession {
        id: id.to_owned(),
        events: Rc::new(RefCell::new(events)),
    }
}

fn user_event(seq: i64, text: &str) -> WorkingMemorySessionEvent {
    WorkingMemorySessionEvent {
        seq,
        event_type: "user/message".to_owned(),
        time: 1_800_000_000_000 + seq,
        data: Some(json!({
            "role": "user",
            "source": { "kind": "user" },
            "content": [{ "type": "text", "text": text }]
        })),
    }
}

fn synthetic_event(seq: i64, kind: &str, text: &str) -> WorkingMemorySessionEvent {
    WorkingMemorySessionEvent {
        seq,
        event_type: "user/message".to_owned(),
        time: 1_800_000_000_000 + seq,
        data: Some(json!({
            "role": "user",
            "source": { "kind": kind },
            "content": [{ "type": "text", "text": text }]
        })),
    }
}

fn assistant_event(seq: i64, id: &str, blocks: Vec<Value>) -> WorkingMemorySessionEvent {
    WorkingMemorySessionEvent {
        seq,
        event_type: "assistant/message".to_owned(),
        time: 1_800_000_000_000 + seq,
        data: Some(json!({
            "turn": 1,
            "step": 1,
            "message": { "role": "assistant", "id": id, "content": blocks }
        })),
    }
}

fn fixed_clock(value: Rc<Cell<i64>>) -> impl Fn() -> i64 {
    move || value.get()
}

#[test]
fn paths_and_sha256_match_fixture_names() {
    let id = working_memory_id("session-synth-alpha");
    assert_eq!(
        id,
        "wm-25f6a20c8e218f29760e2b398e350334e7765bcaeb7dedd85d43f973596754ac"
    );
    let root = PathBuf::from("/tmp/root");
    assert_eq!(
        working_memory_file_path(&root, "session-synth-alpha"),
        PathBuf::from("/tmp/root/25f6a20c8e218f29760e2b398e350334e7765bcaeb7dedd85d43f973596754ac.json")
    );
    assert_eq!(
        working_memory_summary_file_path(&root, "session-synth-alpha"),
        PathBuf::from("/tmp/root/summaries/25f6a20c8e218f29760e2b398e350334e7765bcaeb7dedd85d43f973596754ac.json")
    );
    assert_eq!(
        working_memory_id("session-synth-beta"),
        "wm-681f5938324d9df7b37c37b25a34a7d972486469a15664dffad21fd0a9ebb1eb"
    );
}

#[test]
fn parses_t_b02_natural_and_boundary_documents_and_summaries() {
    let natural = load_fixture(
        "working-memory/natural/documents/25f6a20c8e218f29760e2b398e350334e7765bcaeb7dedd85d43f973596754ac.json",
    );
    let document = parse_working_memory_document(&natural).expect("natural document parses");
    assert_eq!(document.session_id, "session-synth-alpha");
    assert_eq!(document.status, WorkingMemoryStatus::Active);
    assert_eq!(document.revision, 2);
    assert_eq!(document.entries.len(), 3);
    assert_eq!(document.evicted_entries, 1);
    assert_eq!(document.focus.as_ref().unwrap().len(), 2);
    let timeline = document.timeline.as_ref().unwrap();
    assert_eq!(timeline.active_tree_id.as_deref(), Some("tree-synth"));
    assert_eq!(timeline.trees[0].tasks.len(), 2);

    let suspended = load_fixture(
        "working-memory/boundary/documents/0afeb0ff1a0503fa28d003c4fdfdf3ae8a292734dd8619076df02756501a4e93.json",
    );
    let suspended = parse_working_memory_document(&suspended).expect("suspended boundary parses");
    assert_eq!(suspended.status, WorkingMemoryStatus::Suspended);
    assert_eq!(suspended.evicted_entries, 3);
    assert_eq!(suspended.timeline.as_ref().unwrap().active_tree_id, None);
    assert_eq!(suspended.focus.as_ref().unwrap().len(), 0);
    assert_eq!(suspended.entries[0].source.kind, WorkingMemorySourceKind::Tool);
    assert_eq!(suspended.entries[0].authority, WorkingMemoryAuthority::Observed);
    assert!(suspended.entries[0].truncated);
    assert_eq!(suspended.entries[0].source.seq, None);

    let minimal = load_fixture(
        "working-memory/boundary/documents/681f5938324d9df7b37c37b25a34a7d972486469a15664dffad21fd0a9ebb1eb.json",
    );
    let minimal = parse_working_memory_document(&minimal).expect("minimal boundary parses");
    assert_eq!(minimal.status, WorkingMemoryStatus::Consolidated);
    assert!(minimal.entries.is_empty());
    assert_eq!(minimal.last_processed_seq, -1);
    assert_eq!(minimal.budget.max_entries, 1);
    assert!(minimal.timeline.is_none());
    assert!(minimal.focus.is_none());

    let natural_summary_path = fixture_path(
        "working-memory/natural/summaries/25f6a20c8e218f29760e2b398e350334e7765bcaeb7dedd85d43f973596754ac.json",
    );
    let summary = read_working_memory_summary(&natural_summary_path)
        .unwrap()
        .expect("summary exists");
    assert_eq!(summary.session_id, "session-synth-alpha");
    assert_eq!(summary.conclusions, vec!["Acknowledged synthetic desk color."]);
    assert_eq!(summary.focus_subjects, vec!["desk", "chair"]);
    assert_eq!(summary.source_refs, vec!["session:synth-alpha@0", "session:synth-alpha@1"]);
    assert_eq!(
        summary.summary_id,
        "summary-25f6a20c8e218f29760e2b398e350334e7765bcaeb7dedd85d43f973596754ac"
    );
    let minimal_summary_path = fixture_path(
        "working-memory/boundary/summaries/681f5938324d9df7b37c37b25a34a7d972486469a15664dffad21fd0a9ebb1eb.json",
    );
    let minimal_summary = read_working_memory_summary(&minimal_summary_path)
        .unwrap()
        .expect("minimal summary");
    assert!(minimal_summary.timeline.is_none());
    assert_eq!(minimal_summary.source_revision, 0);
    assert!(minimal_summary.progress.is_empty());
}

#[test]
fn corrupted_fixtures_refuse_with_reference_messages() {
    let invalid = fixture_path("corrupted/working-memory/invalid-json.json");
    assert_eq!(
        read_working_memory(&invalid).unwrap_err().kind(),
        WorkingMemoryErrorKind::Parse
    );
    let truncated = fixture_path("corrupted/working-memory/truncated.json");
    assert_eq!(
        read_working_memory(&truncated).unwrap_err().kind(),
        WorkingMemoryErrorKind::Parse
    );
    let entry = load_fixture("corrupted/working-memory/out-of-range-entry.json");
    let error = parse_working_memory_document(&entry).unwrap_err();
    assert_eq!(error.kind(), WorkingMemoryErrorKind::Type);
    assert_eq!(
        error.message(),
        "working memory entry 0 has unsupported kind: system-note"
    );
    let range = load_fixture("corrupted/working-memory/out-of-range.json");
    let error = parse_working_memory_document(&range).unwrap_err();
    assert_eq!(
        error.message(),
        "working memory field revision must be a safe integer >= 0"
    );
    let version = load_fixture("corrupted/working-memory/version-2.json");
    let error = parse_working_memory_document(&version).unwrap_err();
    assert_eq!(
        error.message(),
        "unsupported working memory document version: 2"
    );
    let summary_out_of_range = fixture_path("corrupted/working-memory/summaries/out-of-range.json");
    let error = read_summary_metadata(&summary_out_of_range).unwrap_err();
    assert_eq!(
        error.message(),
        "working memory field sessionId must be a string"
    );
    let summaries_invalid = fixture_path("corrupted/working-memory/summaries/invalid-json.json");
    assert_eq!(
        read_summary_metadata(&summaries_invalid).unwrap_err().kind(),
        WorkingMemoryErrorKind::Parse
    );
    let summaries_truncated = fixture_path("corrupted/working-memory/summaries/truncated.json");
    assert_eq!(
        read_summary_metadata(&summaries_truncated).unwrap_err().kind(),
        WorkingMemoryErrorKind::Parse
    );
    let tolerated = fixture_path("corrupted/working-memory/summaries/version-2-tolerated.json");
    let metadata = read_summary_metadata(&tolerated).unwrap();
    assert_eq!(metadata.session_id, "session-synth-delta");
    assert_eq!(metadata.created_at, 1_800_000_000_000);
}

#[test]
fn observe_persists_direct_user_statements_and_tracks_suffix() {
    let root = TempDir::new("wm-observe");
    let clock = Rc::new(Cell::new(1_800_000_000_500));
    let mut manager = WorkingMemoryManager::with_clock(options(&root.path, |_| {}), fixed_clock(clock.clone()));
    let observed = manager
        .observe(
            &session(
                "session-1",
                vec![
                    user_event(0, "The desk is black."),
                    synthetic_event(1, "dao-memory", "recalled memory is not a user statement"),
                    synthetic_event(2, "system-reminder", "time context is not a user statement"),
                    WorkingMemorySessionEvent {
                        seq: 3,
                        event_type: "assistant/message".to_owned(),
                        time: 1_800_000_000_003,
                        data: Some(json!({})),
                    },
                ],
            ),
            &[],
            None,
        )
        .unwrap();
    assert_eq!(observed.recovered, WorkingMemoryRecovery::Missing);
    assert_eq!(observed.document.revision, 1);
    assert_eq!(observed.document.status, WorkingMemoryStatus::Active);
    assert_eq!(observed.document.last_processed_seq, 3);
    assert_eq!(observed.document.entries.len(), 1);
    let entry = &observed.document.entries[0];
    assert_eq!(entry.id, "e-0");
    assert_eq!(entry.kind, WorkingMemoryEntryKind::UserStatement);
    assert_eq!(entry.text, "The desk is black.");
    assert!(!entry.truncated);
    assert_eq!(entry.source.kind, WorkingMemorySourceKind::User);
    assert_eq!(entry.source.reference, "session:session-1@0");
    assert_eq!(entry.source.seq, Some(0));
    assert_eq!(entry.authority, WorkingMemoryAuthority::Direct);
    let stored = manager.read("session-1").unwrap().unwrap();
    assert_eq!(stored.entries, observed.document.entries);
}

#[test]
fn observe_dedupes_and_does_not_rewrite_unchanged_documents() {
    let root = TempDir::new("wm-dedupe");
    let clock = Rc::new(Cell::new(1_800_000_000_500));
    let mut manager = WorkingMemoryManager::with_clock(options(&root.path, |_| {}), fixed_clock(clock));
    let events = vec![user_event(0, "The desk is black.")];
    let session_ref = session("session-1", events.clone());
    let events_ref = session_ref.events.clone();
    let first = manager.observe(&session_ref, &[], None).unwrap();
    let second = manager.observe(&session_ref, &[], None).unwrap();
    assert_eq!(second.document.revision, first.document.revision);
    assert_eq!(second.document.entries, first.document.entries);
    events_ref.borrow_mut().push(user_event(1, "The desk is walnut."));
    let third = manager.observe(&session_ref, &[], None).unwrap();
    assert_eq!(third.document.revision, first.document.revision + 1);
    assert_eq!(third.document.entries.len(), 2);
    assert_eq!(third.document.last_processed_seq, 1);
}

#[test]
fn observe_records_pending_message_before_event_and_dedupes_later() {
    let root = TempDir::new("wm-pending");
    let clock = Rc::new(Cell::new(1_800_000_000_000));
    let mut manager = WorkingMemoryManager::with_clock(options(&root.path, |_| {}), fixed_clock(clock));
    let session_ref = session("session-1", Vec::new());
    let events_ref = session_ref.events.clone();
    let message = WorkingMemoryMessage::user(Some("message-1"), "desk color?");
    let first = manager.observe(&session_ref, &[message], None).unwrap();
    assert_eq!(
        first.document.entries.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(),
        vec!["desk color?"]
    );
    assert_eq!(first.document.last_processed_seq, -1);
    events_ref.borrow_mut().push(WorkingMemorySessionEvent {
        seq: 0,
        event_type: "user/message".to_owned(),
        time: 1_800_000_000_000,
        data: Some(json!({
            "id": "message-1",
            "role": "user",
            "source": { "kind": "user" },
            "content": [{ "type": "text", "text": "desk color?" }]
        })),
    });
    let second = manager.observe(&session_ref, &[], None).unwrap();
    assert_eq!(second.document.entries.len(), 1);
    assert_eq!(second.document.last_processed_seq, 0);

    // Pending message without an id derives a deterministic hash id.
    let root2 = TempDir::new("wm-pending-hash");
    let mut manager2 = WorkingMemoryManager::with_clock(options(&root2.path, |_| {}), fixed_clock(Rc::new(Cell::new(5))));
    let pending = manager2
        .observe(
            &session("session-2", Vec::new()),
            &[WorkingMemoryMessage::user(None, "hello")],
            None,
        )
        .unwrap();
    assert!(pending.document.entries[0].id.starts_with("e-pending-"));
    assert_eq!(pending.document.entries[0].source.reference, format!("message:{}", pending.document.entries[0].id));
}

#[test]
fn observe_rebuilds_missing_and_preserves_corrupt_file() {
    let root = TempDir::new("wm-corrupt");
    let clock = Rc::new(Cell::new(1_800_000_000_500));
    let mut manager = WorkingMemoryManager::with_clock(options(&root.path, |_| {}), fixed_clock(clock));
    let file_path = working_memory_file_path(&root.path, "session-1");
    fs::write(&file_path, "{\"version\": 1, \"broken\":").unwrap();
    let observed = manager
        .observe(&session("session-1", vec![user_event(0, "recovered statement")]), &[], None)
        .unwrap();
    assert_eq!(observed.recovered, WorkingMemoryRecovery::Corrupt);
    let quarantined = observed.quarantined_path.expect("quarantine path");
    assert!(quarantined.exists());
    assert_eq!(fs::read_to_string(&quarantined).unwrap(), "{\"version\": 1, \"broken\":");
    assert_eq!(
        observed.document.entries.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(),
        vec!["recovered statement"]
    );
}

#[test]
fn observe_bounds_entries_by_count_and_chars() {
    let root = TempDir::new("wm-bound");
    let clock = Rc::new(Cell::new(1_800_000_000_500));
    let mut manager = WorkingMemoryManager::with_clock(
        options(&root.path, |options| {
            options.max_entries = 2;
            options.max_chars = 100;
            options.entry_max_chars = 3;
        }),
        fixed_clock(clock.clone()),
    );
    let observed = manager
        .observe(
            &session(
                "session-1",
                vec![user_event(0, "abcdef"), user_event(1, "ghijkl"), user_event(2, "mnopqr")],
            ),
            &[],
            None,
        )
        .unwrap();
    assert_eq!(
        observed.document.entries.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(),
        vec!["ghi", "mno"]
    );
    assert_eq!(observed.document.evicted_entries, 1);
    assert!(observed.document.entries.iter().all(|e| e.truncated));

    let root2 = TempDir::new("wm-bound-chars");
    let mut manager2 = WorkingMemoryManager::with_clock(
        options(&root2.path, |options| {
            options.max_entries = 10;
            options.max_chars = 4;
            options.entry_max_chars = 10;
        }),
        fixed_clock(clock),
    );
    let observed = manager2
        .observe(
            &session("session-1", vec![user_event(0, "abc"), user_event(1, "def")]),
            &[],
            None,
        )
        .unwrap();
    assert_eq!(observed.document.entries.len(), 1);
    assert_eq!(observed.document.entries[0].text, "def");
    assert_eq!(observed.document.evicted_entries, 1);
}

#[test]
fn observe_captures_conclusions_and_skips_tool_steps_and_reasoning() {
    let root = TempDir::new("wm-conclusion");
    let clock = Rc::new(Cell::new(1_800_000_000_500));
    let mut manager = WorkingMemoryManager::with_clock(options(&root.path, |_| {}), fixed_clock(clock));
    let observed = manager
        .observe(
            &session(
                "session-1",
                vec![
                    user_event(0, "statement"),
                    assistant_event(
                        1,
                        "assistant-1",
                        vec![
                            json!({"type":"reasoning","text":"private reasoning"}),
                            json!({"type":"text","text":"The task is complete."}),
                        ],
                    ),
                    assistant_event(
                        2,
                        "assistant-2",
                        vec![
                            json!({"type":"text","text":"Calling a tool."}),
                            json!({"type":"tool-call","id":"call-1","name":"read","arguments":"{}"}),
                        ],
                    ),
                ],
            ),
            &[],
            None,
        )
        .unwrap();
    let kinds: Vec<WorkingMemoryEntryKind> = observed.document.entries.iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        vec![
            WorkingMemoryEntryKind::UserStatement,
            WorkingMemoryEntryKind::AssistantConclusion
        ]
    );
    let conclusion = &observed.document.entries[1];
    assert_eq!(conclusion.text, "The task is complete.");
    assert_eq!(conclusion.source.kind, WorkingMemorySourceKind::Assistant);
    assert_eq!(conclusion.source.reference, "message:assistant-1");
    assert_eq!(conclusion.source.seq, Some(1));
    assert_eq!(conclusion.authority, WorkingMemoryAuthority::Inferred);
    let serialized = serde_json::to_string(&dao_memory::working_memory::document_to_json(&observed.document)).unwrap();
    assert!(!serialized.contains("private reasoning"));
    assert!(observed.document.entries.iter().all(|entry| !entry.text.contains("private reasoning")));
    assert_eq!(observed.document.last_processed_seq, 2);
}

fn timeline_view() -> Value {
    json!({
        "activeTreeId": "tree-b",
        "trees": [
            {
                "id": "tree-a",
                "title": "A",
                "description": "",
                "tasks": [{"id":"a1","parent":null,"title":"A task","status":"pending","done":[0,1],"note":"","priority":null}]
            },
            {
                "id": "tree-b",
                "title": "B",
                "description": "",
                "tasks": [
                    {"id":"b1","parent":null,"title":"B task 1","status":"active","done":[0,2],"note":"focus","priority":"P1"},
                    {"id":"b2","parent":"b1","title":"B task 2","status":"pending","done":[0,1],"note":"","priority":null}
                ]
            }
        ],
        "reports": [
            {"id":"r1","level":1,"start":1,"end":2,"summary":{"progress":["early"],"uncertainties":[],"userActions":[]}},
            {"id":"r2","level":2,"start":1,"end":3,"summary":{"progress":["late"],"uncertainties":["q"],"userActions":["act"]}}
        ]
    })
}

#[test]
fn observe_captures_bounded_timeline_and_skips_unchanged_content() {
    let view = timeline_view();
    let first_snapshot = timeline_snapshot_from_projection(&view, 2, 1, 1_800_000_000_000).unwrap();
    assert_eq!(first_snapshot.active_tree_id.as_deref(), Some("tree-b"));
    assert_eq!(first_snapshot.trees.len(), 1);
    assert_eq!(first_snapshot.trees[0].id, "tree-b");
    assert_eq!(first_snapshot.trees[0].tasks.len(), 2);
    assert_eq!(first_snapshot.reports.len(), 1);
    assert_eq!(first_snapshot.reports[0].id, "r2");
    assert_eq!(
        timeline_snapshot_from_projection_snapshot(
            &json!({"values": {"timeline": view}}),
            2,
            1,
            1_800_000_000_000
        )
        .unwrap()
        .active_tree_id
        .as_deref(),
        Some("tree-b")
    );
    assert!(timeline_snapshot_from_projection_snapshot(&json!({}), 2, 1, 1_800_000_000_000).is_none());
    assert!(timeline_snapshot_from_projection(&json!({"wrong": true}), 2, 1, 1_800_000_000_000).is_none());

    let root = TempDir::new("wm-timeline");
    let clock = Rc::new(Cell::new(1_800_000_000_500));
    let mut manager = WorkingMemoryManager::with_clock(options(&root.path, |_| {}), fixed_clock(clock));
    let session_ref = session("session-1", vec![user_event(0, "statement")]);
    let first = manager.observe(&session_ref, &[], Some(&first_snapshot)).unwrap();
    assert_eq!(first.document.timeline.as_ref().unwrap().trees[0].id, "tree-b");
    let unchanged_snapshot =
        timeline_snapshot_from_projection(&view, 2, 1, 1_800_000_005_000).unwrap();
    let unchanged = manager.observe(&session_ref, &[], Some(&unchanged_snapshot)).unwrap();
    assert_eq!(unchanged.document.revision, first.document.revision);
    let mut changed_view = view.clone();
    changed_view["trees"][1]["tasks"][0]["title"] = json!("B task renamed");
    let changed_snapshot =
        timeline_snapshot_from_projection(&changed_view, 2, 1, 1_800_000_009_000).unwrap();
    let changed = manager.observe(&session_ref, &[], Some(&changed_snapshot)).unwrap();
    assert_eq!(changed.document.revision, first.document.revision + 1);
    assert_eq!(
        changed.document.timeline.as_ref().unwrap().trees[0].tasks[0].title,
        "B task renamed"
    );
}

#[test]
fn focus_set_is_bounded_deduped_and_suspends_sweep_retention() {
    let root = TempDir::new("wm-focus");
    let clock = Rc::new(Cell::new(1_800_000_000_500));
    let mut manager = WorkingMemoryManager::with_clock(options(&root.path, |_| {}), fixed_clock(clock));
    manager
        .observe(&session("session-1", vec![user_event(0, "desk")]), &[], None)
        .unwrap();
    let focus = vec![
        WorkingMemoryFocus {
            subject_id: "desk".to_owned(),
            as_of: 1_800_000_000_000,
            captured_at: 1_800_000_000_000,
            summary: "weight: weight=4 kg [authoritative]".to_owned(),
        },
        WorkingMemoryFocus {
            subject_id: "desk".to_owned(),
            as_of: 1,
            captured_at: 1,
            summary: "duplicate subject ignored".to_owned(),
        },
        WorkingMemoryFocus {
            subject_id: "chair".to_owned(),
            as_of: 1,
            captured_at: 1,
            summary: "x".repeat(200),
        },
    ];
    let with_focus = manager.set_focus("session-1", &focus).unwrap().unwrap();
    assert_eq!(with_focus.focus.as_ref().unwrap().len(), 2);
    assert_eq!(with_focus.focus.as_ref().unwrap()[1].summary.len(), 100);
    let rendered = render_working_memory(&with_focus, 512);
    assert!(rendered.contains("Focus desk:"));
    assert!(rendered.contains("weight=4 kg"));
    let unchanged = manager
        .set_focus(
            "session-1",
            &[WorkingMemoryFocus {
                subject_id: "desk".to_owned(),
                as_of: 999,
                captured_at: 999,
                summary: "weight: weight=4 kg [authoritative]".to_owned(),
            }],
        )
        .unwrap()
        .unwrap();
    assert_eq!(unchanged.focus.as_ref().unwrap().len(), 1);
    assert_ne!(unchanged.revision, with_focus.revision);

    // Suspend/sweep semantics.
    let root2 = TempDir::new("wm-sweep");
    let clock2 = Rc::new(Cell::new(1_800_000_000_000));
    let mut manager2 = WorkingMemoryManager::with_clock(
        options(&root2.path, |options| options.retention_ms = 1000),
        fixed_clock(clock2.clone()),
    );
    manager2
        .observe(&session("session-1", vec![user_event(0, "statement")]), &[], None)
        .unwrap();
    manager2
        .observe(&session("session-2", vec![user_event(0, "other")]), &[], None)
        .unwrap();
    assert!(manager2.suspend("session-1").unwrap());
    assert!(!manager2.suspend("session-1").unwrap());
    assert_eq!(
        manager2.read("session-1").unwrap().unwrap().status,
        WorkingMemoryStatus::Suspended
    );
    assert_eq!(
        manager2.read("session-2").unwrap().unwrap().status,
        WorkingMemoryStatus::Active
    );
    let first_sweep = manager2.sweep(Some(1_800_000_000_500)).unwrap();
    assert_eq!(first_sweep.removed, 0);
    let second_sweep = manager2.sweep(Some(1_800_000_005_000)).unwrap();
    assert_eq!(second_sweep.removed, 1);
    assert!(!working_memory_file_path(&root2.path, "session-1").exists());
    assert!(working_memory_file_path(&root2.path, "session-2").exists());

    let root3 = TempDir::new("wm-retention-off");
    let mut manager3 = WorkingMemoryManager::with_clock(
        options(&root3.path, |options| options.retention_ms = 0),
        fixed_clock(Rc::new(Cell::new(1_800_000_000_000))),
    );
    manager3
        .observe(&session("session-1", vec![user_event(0, "statement")]), &[], None)
        .unwrap();
    manager3.suspend("session-1").unwrap();
    assert_eq!(manager3.sweep(Some(1_800_000_000_000 + 10_000_000)).unwrap().removed, 0);
}

#[test]
fn render_working_memory_is_bounded_and_hides_user_transcript() {
    let root = TempDir::new("wm-render");
    let clock = Rc::new(Cell::new(1_800_000_000_500));
    let mut manager = WorkingMemoryManager::with_clock(options(&root.path, |_| {}), fixed_clock(clock));
    let view = json!({
        "activeTreeId": "tree-1",
        "trees": [{
            "id": "tree-1",
            "title": "Memory hierarchy",
            "description": "",
            "tasks": [{"id":"task-1","parent":null,"title":"Add working-memory injection","status":"active","done":[1,3],"note":"bounded","priority":null}]
        }],
        "reports": [{"id":"report-1","level":1,"start":1,"end":2,"summary":{"progress":["injection wired"],"uncertainties":[],"userActions":[]}}]
    });
    let snapshot = timeline_snapshot_from_projection(&view, 4, 4, 1_800_000_000_000).unwrap();
    let observed = manager
        .observe(
            &session(
                "session-1",
                vec![
                    user_event(0, "private user prompt"),
                    assistant_event(1, "assistant-1", vec![json!({"type":"text","text":"Working memory conclusion."})]),
                ],
            ),
            &[],
            Some(&snapshot),
        )
        .unwrap();
    let rendered = render_working_memory(&observed.document, 512);
    assert!(rendered.contains("[dao-working-memory]"));
    assert!(rendered.contains("Timeline: Memory hierarchy"));
    assert!(rendered.contains("Add working-memory injection"));
    assert!(rendered.contains("Latest report: progress: injection wired"));
    assert!(rendered.contains("Working memory conclusion."));
    assert!(!rendered.contains("private user prompt"));
    assert!(rendered.len() <= 512);
    let bounded = render_working_memory(&observed.document, 128);
    assert!(bounded.len() <= 128);
    let user_only = manager
        .observe(&session("session-2", vec![user_event(0, "only a user prompt")]), &[], None)
        .unwrap();
    assert_eq!(render_working_memory(&user_only.document, 512), "");
}

#[test]
fn refuses_document_for_another_session_identity() {
    let root = TempDir::new("wm-identity");
    let clock = Rc::new(Cell::new(1_800_000_000_500));
    let mut manager = WorkingMemoryManager::with_clock(options(&root.path, |_| {}), fixed_clock(clock));
    manager
        .observe(&session("session-1", vec![user_event(0, "statement")]), &[], None)
        .unwrap();
    let stored = manager.read("session-1").unwrap().unwrap();
    let wrong_path = working_memory_file_path(&root.path, "session-2");
    write_working_memory(&wrong_path, &stored).unwrap();
    let error = manager
        .observe(&session("session-2", vec![user_event(0, "other")]), &[], None)
        .unwrap_err();
    assert_eq!(error.kind(), WorkingMemoryErrorKind::Identity);
    assert!(error.message().contains("different Session"));
}

// Consolidation fixtures and fakes.

struct FakeCandidateStore {
    commands: Vec<EnqueueCommand>,
    fail: bool,
    object_entries: Vec<ObjectRevisionEntry>,
    commits: Vec<RevisionRecord>,
}

impl WorkingMemoryCandidateStore for FakeCandidateStore {
    fn enqueue(&mut self, command: EnqueueCommand) -> MemoryResult<String> {
        self.commands.push(command);
        if self.fail {
            return Err(MemoryError::queue_full("queue full"));
        }
        Ok(format!("op-{}", self.commands.len()))
    }
}

impl WorkingMemoryConsolidationStore for FakeCandidateStore {
    fn read(&self, _scope: &Scope, _memory_id: &str) -> MemoryResult<(RootRecord, RevisionRecord)> {
        Err(MemoryError::not_found("missing"))
    }

    fn read_object(
        &self,
        _scope: &Scope,
        _subject_id: &str,
        _as_of: Option<i64>,
    ) -> MemoryResult<Vec<ObjectRevisionEntry>> {
        Ok(self.object_entries.clone())
    }

    fn commit_candidate_revision(
        &mut self,
        _scope: &Scope,
        revision: &RevisionRecord,
        _expected_generation: i64,
    ) -> MemoryResult<i64> {
        self.commits.push(revision.clone());
        Ok(1)
    }
}

fn fake_store() -> FakeCandidateStore {
    FakeCandidateStore {
        commands: Vec::new(),
        fail: false,
        object_entries: Vec::new(),
        commits: Vec::new(),
    }
}

fn consolidation_timeline() -> WorkingMemoryTimeline {
    timeline_snapshot_from_projection(&json!({
        "activeTreeId": "tree-1",
        "trees": [{
            "id": "tree-1",
            "title": "Memory hierarchy",
            "description": "",
            "tasks": [
                {"id":"task-1","parent":null,"title":"Inject working memory","status":"done","done":[1,1],"note":"","priority":null},
                {"id":"task-2","parent":null,"title":"Consolidate memory","status":"blocked","done":[0,1],"note":"needs model","priority":null}
            ]
        }],
        "reports": [{
            "id": "report-1", "level": 1, "start": 1, "end": 2,
            "summary": {"progress":["injection wired"],"uncertainties":["which model consolidates?"],"userActions":["review candidates"]}
        }]
    }), 4, 4, 1_800_000_000_000)
    .unwrap()
}

#[test]
fn build_summary_and_consolidate_are_idempotent_and_respect_failure() {
    let root = TempDir::new("wm-consolidate");
    let clock_value = Rc::new(Cell::new(1_800_000_010_000));
    let mut manager = WorkingMemoryManager::with_clock(options(&root.path, |_| {}), fixed_clock(clock_value.clone()));
    let events = vec![
        user_event(0, "Build the memory hierarchy."),
        assistant_event(1, "assistant-1", vec![json!({"type":"text","text":"Working memory is wired."})]),
    ];
    manager
        .observe(
            &session("session-1", events),
            &[],
            Some(&consolidation_timeline()),
        )
        .unwrap();
    let sealed = manager.seal("session-1").unwrap().unwrap();
    assert_eq!(sealed.status, WorkingMemoryStatus::Sealed);
    let summary = build_working_memory_summary(&sealed, 1_800_000_010_000);
    assert_eq!(summary.session_id, "session-1");
    assert_eq!(summary.wm_id, sealed.wm_id);
    assert_eq!(summary.source_revision, sealed.revision);
    assert_eq!(summary.progress, vec!["injection wired"]);
    assert_eq!(summary.conclusions, vec!["Working memory is wired."]);
    assert_eq!(summary.user_requests, vec!["Build the memory hierarchy."]);
    assert_eq!(
        summary.open_questions,
        vec!["which model consolidates?", "Task task-2 \"Consolidate memory\" is blocked."]
    );
    assert_eq!(summary.timeline.as_ref().unwrap().active_tree_id.as_deref(), Some("tree-1"));
    assert_eq!(
        summary.source_refs,
        vec!["session:session-1@0", "message:assistant-1"]
    );

    let store = fake_store();
    let mut service = create_working_memory_service(
        WorkingMemoryServiceOptions {
            manager,
            scope: wm_scope(),
            storage_directory: root.path.clone(),
            max_candidates: 8,
            max_2c_candidates: 8,
        },
        store,
    );
    let first = service.consolidate("session-1").unwrap();
    assert!(!first.already_consolidated);
    assert_eq!(first.candidates.len(), 1);
    let candidate = &first.candidates[0];
    assert!(candidate.subject_id.starts_with("session-"));
    assert_eq!(candidate.subject_id.len(), "session-".len() + 16);
    assert_eq!(candidate.facet_id, "conclusion-0");
    assert_eq!(candidate.operation_id.as_deref(), Some("op-1"));
    assert_eq!(
        candidate.source_ref,
        format!(
            "wm:{}@{}#conclusion-0",
            first.summary.wm_id, first.summary.source_revision
        )
    );
    assert_eq!(service.store.commands.len(), 1);
    assert_eq!(service.store.commands[0].extractor_version, "dao-working-memory-v1");
    assert_eq!(service.store.commands[0].change_reason, "working-memory consolidation");
    assert_eq!(service.store.commands[0].candidate.body, "Working memory is wired.");
    assert!(first.summary_path.exists());
    let stored_summary = read_working_memory_summary(&first.summary_path).unwrap().unwrap();
    assert_eq!(stored_summary.session_id, "session-1");
    assert_eq!(stored_summary.summary_id, first.summary.summary_id);
    assert_eq!(stored_summary.conclusions, vec!["Working memory is wired."]);
    assert_eq!(
        service.read("session-1").unwrap().unwrap().status,
        WorkingMemoryStatus::Consolidated
    );
    let second = service.consolidate("session-1").unwrap();
    assert!(second.already_consolidated);
    assert!(second.candidates.is_empty());
    assert_eq!(service.store.commands.len(), 1);
    assert_eq!(second.summary.source_revision, first.summary.source_revision);

    // Failure leaves the document sealed.
    let root2 = TempDir::new("wm-consolidate-fail");
    let mut manager2 = WorkingMemoryManager::with_clock(options(&root2.path, |_| {}), fixed_clock(Rc::new(Cell::new(1))));
    manager2
        .observe(
            &session(
                "session-1",
                vec![
                    user_event(0, "statement"),
                    assistant_event(1, "assistant-1", vec![json!({"type":"text","text":"conclusion"})]),
                ],
            ),
            &[],
            None,
        )
        .unwrap();
    let mut failing = fake_store();
    failing.fail = true;
    let mut failing_service = create_working_memory_service(
        WorkingMemoryServiceOptions {
            manager: manager2,
            scope: wm_scope(),
            storage_directory: root2.path.clone(),
            max_candidates: 8,
            max_2c_candidates: 8,
        },
        failing,
    );
    let error = failing_service.consolidate("session-1").unwrap_err();
    assert_eq!(error.code(), MemoryErrorCode::QueueFull);
    let document = failing_service.read("session-1").unwrap().unwrap();
    assert_eq!(document.status, WorkingMemoryStatus::Sealed);
    assert_eq!(document.revision, 2);

    // No document -> MEMORY_NOT_FOUND.
    let mut empty_service = create_working_memory_service(
        WorkingMemoryServiceOptions {
            manager: WorkingMemoryManager::with_clock(options(&root2.path, |_| {}), fixed_clock(Rc::new(Cell::new(1)))),
            scope: wm_scope(),
            storage_directory: root2.path.clone(),
            max_candidates: 8,
            max_2c_candidates: 8,
        },
        fake_store(),
    );
    assert_eq!(
        empty_service.consolidate("missing").unwrap_err().code(),
        MemoryErrorCode::NotFound
    );
}

#[test]
fn sweep_removes_consolidated_documents_and_orphan_summaries() {
    let root = TempDir::new("wm-sweep-summary");
    let clock = Rc::new(Cell::new(1_800_000_000_000));
    let mut manager = WorkingMemoryManager::with_clock(
        options(&root.path, |options| options.retention_ms = 30 * 24 * 3_600_000),
        fixed_clock(clock),
    );
    manager
        .observe(&session("session-1", vec![user_event(0, "statement")]), &[], None)
        .unwrap();
    let service_manager = WorkingMemoryManager::with_clock(
        options(&root.path, |options| options.retention_ms = 30 * 24 * 3_600_000),
        fixed_clock(Rc::new(Cell::new(1_800_000_000_000))),
    );
    let mut service = create_working_memory_service(
        WorkingMemoryServiceOptions {
            manager: service_manager,
            scope: wm_scope(),
            storage_directory: root.path.clone(),
            max_candidates: 8,
            max_2c_candidates: 8,
        },
        fake_store(),
    );
    let result = service.consolidate("session-1").unwrap();
    let sweep = service
        .manager
        .sweep(Some(1_800_000_000_000 + 31 * 24 * 3_600_000))
        .unwrap();
    assert_eq!(sweep.removed, 1);
    assert_eq!(sweep.summaries_removed, 1);
    assert!(!working_memory_file_path(&root.path, "session-1").exists());
    assert!(!result.summary_path.exists());

    // Orphan summary removal.
    // Document was deleted; recreate and consolidate again, then delete only the document.
    service
        .manager
        .observe(&session("session-1", vec![user_event(0, "statement")]), &[], None)
        .unwrap();
    let result = service.consolidate("session-1").unwrap();
    fs::remove_file(working_memory_file_path(&root.path, "session-1")).unwrap();
    let orphan_sweep = service
        .manager
        .sweep(Some(1_800_000_000_000 + 62 * 24 * 3_600_000))
        .unwrap();
    assert_eq!(orphan_sweep.removed, 0);
    assert_eq!(orphan_sweep.summaries_removed, 1);
    assert!(!result.summary_path.exists());
}

fn revision_record(
    revision_id: &str,
    memory_id: &str,
    kind: RecordKind,
    value: FacetValue,
    subject: &str,
    facet: &str,
    now: i64,
) -> RevisionRecord {
    RevisionRecord {
        revision_id: revision_id.to_owned(),
        memory_id: memory_id.to_owned(),
        generation: 1,
        schema_version: 1,
        kind,
        authority: AuthorityTier::Authoritative,
        value,
        subject_id: subject.to_owned(),
        facet_id: facet.to_owned(),
        object_type: None,
        space: None,
        knower: None,
        observer: None,
        source_refs: vec!["session:seed".to_owned()],
        producer: None,
        producer_version: None,
        derivation: None,
        comparability_key: None,
        fusion_policy_version: None,
        scale_version: None,
        computed_at: None,
        observed_at: now,
        valid_from: None,
        valid_to: None,
        recorded_at: now,
        relation_type: None,
        relation_refs: None,
        supersedes_revision_id: None,
        confidence: None,
        allowed_uses: None,
        forbidden_uses: None,
        retention_class: None,
        expires_at: None,
        erasure_rule_id: None,
        change_reason: "user described".to_owned(),
        tags: None,
        content_hash: "h".to_owned(),
        evidence_snapshot: None,
        sources: None,
        disagreement: None,
        minority_views: None,
    }
}

#[test]
fn consolidation_proposes_measure_and_score_candidates_from_focus() {
    let root = TempDir::new("wm-2c");
    let now = 1_800_000_000_000;
    let clock = Rc::new(Cell::new(now));
    let mut manager = WorkingMemoryManager::with_clock(options(&root.path, |_| {}), fixed_clock(clock));
    manager
        .observe(&session("session-1", vec![user_event(0, "desk")]), &[], None)
        .unwrap();
    manager
        .set_focus(
            "session-1",
            &[WorkingMemoryFocus {
                subject_id: "desk".to_owned(),
                as_of: now,
                captured_at: now,
                summary: "weight: weight=4 kg [authoritative]".to_owned(),
            }],
        )
        .unwrap();
    let mut measure = revision_record(
        "rev-weight",
        "mem-weight",
        RecordKind::Measure,
        FacetValue::Number {
            number: 4.0,
            unit: "kg".to_owned(),
        },
        "desk",
        "weight",
        now,
    );
    measure.comparability_key = Some("weight".to_owned());
    measure.derivation = Some(dao_core::ledger::Derivation {
        derived_from: vec!["rev-base".to_owned()],
        derivator: "test".to_owned(),
        derivator_version: "1".to_owned(),
    });
    measure.sources = Some(vec![MeasureSource {
        knower_id: "user".to_owned(),
        knower_type: KnowerType::Person,
        value: FacetValue::Number {
            number: 4.0,
            unit: "kg".to_owned(),
        },
        confidence: None,
        observed_at: now,
        source_seqs: None,
    }]);
    let mut score = revision_record(
        "rev-comfort",
        "mem-comfort",
        RecordKind::Score,
        FacetValue::Number {
            number: 0.8,
            unit: "score".to_owned(),
        },
        "desk",
        "comfort",
        now,
    );
    score.authority = AuthorityTier::Inferred;
    score.change_reason = "new_observation".to_owned();
    score.knower = Some(Knower {
        knower_id: "alice".to_owned(),
        knower_type: KnowerType::Person,
        scale_version: Some("v1".to_owned()),
        reference_frame: Some("team".to_owned()),
    });
    let mut store = fake_store();
    store.object_entries = vec![
        ObjectRevisionEntry {
            memory_id: "mem-weight".to_owned(),
            revision: measure,
        },
        ObjectRevisionEntry {
            memory_id: "mem-comfort".to_owned(),
            revision: score,
        },
    ];
    let mut service = create_working_memory_service(
        WorkingMemoryServiceOptions {
            manager,
            scope: wm_scope(),
            storage_directory: root.path.clone(),
            max_candidates: 8,
            max_2c_candidates: 8,
        },
        store,
    );
    let result = service.consolidate("session-1").unwrap();
    let mut kinds: Vec<&str> = result.candidates.iter().map(|c| c.kind.as_str()).collect();
    kinds.sort();
    assert_eq!(kinds, vec!["measure", "score"]);
    assert_eq!(service.store.commits.len(), 2);
    let measure_command = service
        .store
        .commits
        .iter()
        .find(|revision| revision.kind == RecordKind::Measure)
        .unwrap();
    assert_eq!(measure_command.facet_id, "weight");
    assert_eq!(measure_command.authority, AuthorityTier::Inferred);
    assert_eq!(measure_command.comparability_key.as_deref(), Some("weight"));
    assert_eq!(
        measure_command.derivation.as_ref().unwrap().derived_from,
        vec!["rev-weight"]
    );
    assert_eq!(
        measure_command.source_refs[0],
        format!(
            "wm:{}@{}#focus:desk:weight:measure:rev-weight",
            result.summary.wm_id, result.summary.source_revision
        )
    );
    let score_command = service
        .store
        .commits
        .iter()
        .find(|revision| revision.kind == RecordKind::Score)
        .unwrap();
    assert_eq!(score_command.change_reason, "new_observation");
    assert_eq!(score_command.knower.as_ref().unwrap().knower_id, "alice");
    assert_eq!(score_command.knower.as_ref().unwrap().reference_frame.as_deref(), Some("team"));
    let measure_candidate = result
        .candidates
        .iter()
        .find(|candidate| candidate.kind == "measure")
        .unwrap();
    assert!(measure_candidate.memory_id.as_deref().unwrap().starts_with("wm-2c-"));
    let second = service.consolidate("session-1").unwrap();
    assert!(second.already_consolidated);
    assert!(second.candidates.is_empty());
    assert_eq!(service.store.commits.len(), 2);
}
