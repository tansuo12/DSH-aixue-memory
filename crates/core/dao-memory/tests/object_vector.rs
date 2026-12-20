// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::collections::HashMap;

use dao_core::ledger::{
    AuthorityTier, FacetValue, Knower, KnowerType, RecordKind, RevisionRecord, Scope,
};
use dao_memory::*;

const NOW: i64 = 1_800_000_000_000;

fn scope() -> Scope {
    Scope {
        tenant_id: "tenant".to_owned(),
        workspace_id: "workspace".to_owned(),
        owner_id: "owner".to_owned(),
    }
}

fn revision(
    revision_id: &str,
    memory_id: &str,
    facet_id: &str,
    kind: RecordKind,
) -> RevisionRecord {
    RevisionRecord {
        revision_id: revision_id.to_owned(),
        memory_id: memory_id.to_owned(),
        generation: 1,
        schema_version: 1,
        kind,
        authority: AuthorityTier::Authoritative,
        value: FacetValue::Number {
            number: 1.0,
            unit: "unit".to_owned(),
        },
        subject_id: "desk".to_owned(),
        facet_id: facet_id.to_owned(),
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
        observed_at: NOW,
        valid_from: None,
        valid_to: None,
        recorded_at: NOW,
        relation_type: None,
        relation_refs: None,
        supersedes_revision_id: None,
        confidence: None,
        allowed_uses: None,
        forbidden_uses: None,
        retention_class: None,
        expires_at: None,
        erasure_rule_id: None,
        change_reason: "observed".to_owned(),
        tags: None,
        content_hash: format!("hash-{revision_id}"),
        evidence_snapshot: None,
        sources: None,
        disagreement: None,
        minority_views: None,
    }
}

struct FakeVectorStore {
    objects: Box<dyn Fn(i64) -> Vec<ObjectMemoryView>>,
    histories: HashMap<String, Vec<RevisionRecord>>,
}

impl ObjectVectorStore for FakeVectorStore {
    fn read_object(
        &self,
        _scope: &Scope,
        _subject_id: &str,
        as_of: Option<i64>,
    ) -> MemoryResult<Vec<ObjectMemoryView>> {
        Ok((self.objects)(as_of.unwrap_or(NOW)))
    }

    fn read_history(&self, _scope: &Scope, memory_id: &str) -> MemoryResult<Vec<RevisionRecord>> {
        self.histories
            .get(memory_id)
            .cloned()
            .ok_or_else(|| MemoryError::not_found("memory not found"))
    }
}

fn memory(revision: RevisionRecord, conflict: bool) -> ObjectMemoryView {
    ObjectMemoryView {
        memory_id: revision.memory_id.clone(),
        revision,
        conflict,
    }
}

#[test]
fn keeps_measure_history_and_as_of_state_separate() {
    let mut first = revision("w1", "mem-weight", "weight", RecordKind::Measure);
    first.subject_id = "desk".to_owned();
    first.comparability_key = Some("weight".to_owned());
    first.value = FacetValue::Number {
        number: 3.0,
        unit: "kg".to_owned(),
    };
    first.observed_at = NOW;
    first.recorded_at = NOW;
    let mut second = first.clone();
    second.revision_id = "w2".to_owned();
    second.value = FacetValue::Number {
        number: 4.0,
        unit: "kg".to_owned(),
    };
    second.observed_at = NOW + 100;
    second.recorded_at = NOW + 100;
    let first_clone = first.clone();
    let second_clone = second.clone();
    let store = FakeVectorStore {
        objects: Box::new(move |as_of| {
            vec![memory(
                if as_of < NOW + 100 {
                    first_clone.clone()
                } else {
                    second_clone.clone()
                },
                false,
            )]
        }),
        histories: HashMap::from([("mem-weight".to_owned(), vec![first, second])]),
    };
    let earlier = read_object_vector(&store, &scope(), "desk", Some(NOW + 50)).unwrap();
    let earlier_facet = &earlier.facets[0];
    let measure = &earlier_facet.measures[0];
    assert_eq!(measure.measure, "weight");
    assert_eq!(measure.currents.len(), 1);
    assert_eq!(measure.currents[0].value, 3.0);
    assert_eq!(measure.currents[0].unit, "kg");
    assert_eq!(measure.history.len(), 1);
    assert_eq!(measure.history[0].value, 3.0);

    let later = read_object_vector(&store, &scope(), "desk", Some(NOW + 200)).unwrap();
    let later_facet = &later.facets[0];
    let values: Vec<f64> = later_facet.measures[0]
        .currents
        .iter()
        .map(|item| item.value)
        .collect();
    assert_eq!(values, vec![4.0]);
    let history_values: Vec<f64> = later_facet.measures[0]
        .history
        .iter()
        .map(|item| item.value)
        .collect();
    assert_eq!(history_values, vec![3.0, 4.0]);
    let history_ids: Vec<&str> = later_facet
        .history
        .iter()
        .map(|item| item.revision_id.as_str())
        .collect();
    assert_eq!(history_ids, vec!["w1", "w2"]);
    let focus = working_memory_focus_from_vector(&later, NOW + 200).unwrap();
    assert!(focus.summary.contains("weight=4 kg"));
}

#[test]
fn keeps_different_knowers_and_scales_in_separate_score_tracks() {
    let alice_first = {
        let mut rev = revision("a1", "mem-alice", "comfort", RecordKind::Score);
        rev.value = FacetValue::Number {
            number: 0.8,
            unit: "score".to_owned(),
        };
        rev.knower = Some(Knower {
            knower_id: "alice".to_owned(),
            knower_type: KnowerType::Person,
            scale_version: Some("v1".to_owned()),
            reference_frame: Some("team".to_owned()),
        });
        rev
    };
    let alice_second = {
        let mut rev = alice_first.clone();
        rev.revision_id = "a2".to_owned();
        rev.value = FacetValue::Number {
            number: 0.6,
            unit: "score".to_owned(),
        };
        rev.observed_at = NOW + 100;
        rev.recorded_at = NOW + 100;
        rev
    };
    let bob = {
        let mut rev = revision("b1", "mem-bob", "comfort", RecordKind::Score);
        rev.value = FacetValue::Number {
            number: 0.3,
            unit: "score".to_owned(),
        };
        rev.knower = Some(Knower {
            knower_id: "bob".to_owned(),
            knower_type: KnowerType::Person,
            scale_version: Some("v1".to_owned()),
            reference_frame: Some("team".to_owned()),
        });
        rev
    };
    let alice_second_clone = alice_second.clone();
    let bob_clone = bob.clone();
    let store = FakeVectorStore {
        objects: Box::new(move |_as_of| {
            vec![
                memory(alice_second_clone.clone(), false),
                memory(bob_clone.clone(), false),
            ]
        }),
        histories: HashMap::from([
            (
                "mem-alice".to_owned(),
                vec![alice_first, alice_second],
            ),
            ("mem-bob".to_owned(), vec![bob]),
        ]),
    };
    let result = read_object_vector(&store, &scope(), "desk", Some(NOW + 200)).unwrap();
    let facet = &result.facets[0];
    assert!(!facet.conflicts);
    assert!(result.conflict_facets.is_empty());
    let alice = facet
        .scores
        .iter()
        .find(|track| track.knower_id == "alice")
        .unwrap();
    let bob_track = facet
        .scores
        .iter()
        .find(|track| track.knower_id == "bob")
        .unwrap();
    let currents: Vec<f64> = alice.currents.iter().map(|point| point.score).collect();
    assert_eq!(currents, vec![0.6]);
    let history: Vec<f64> = alice.history.iter().map(|point| point.score).collect();
    assert_eq!(history, vec![0.8, 0.6]);
    assert_eq!(alice.distribution.count, 2);
    assert!((alice.distribution.mean - 0.7).abs() < 1e-9);
    assert!((alice.distribution.p25 - 0.65).abs() < 1e-9);
    assert!((alice.distribution.median - 0.7).abs() < 1e-9);
    assert!((alice.distribution.p75 - 0.75).abs() < 1e-9);
    assert_eq!(bob_track.distribution.count, 1);
    assert!((bob_track.distribution.mean - 0.3).abs() < 1e-9);
    assert_eq!(alice.reference_frame.as_deref(), Some("team"));
    let focus = working_memory_focus_from_vector(&result, NOW + 200).unwrap();
    assert!(focus.summary.contains("alice score=0.6"));
    assert!(focus.summary.contains("bob score=0.3"));
}

#[test]
fn preserves_conflicting_score_views_instead_of_flattening_them() {
    let first = {
        let mut rev = revision("s1", "mem-s1", "trust", RecordKind::Score);
        rev.value = FacetValue::Number {
            number: 0.9,
            unit: "score".to_owned(),
        };
        rev.knower = Some(Knower {
            knower_id: "alice".to_owned(),
            knower_type: KnowerType::Person,
            scale_version: Some("v1".to_owned()),
            reference_frame: None,
        });
        rev
    };
    let second = {
        let mut rev = first.clone();
        rev.revision_id = "s2".to_owned();
        rev.memory_id = "mem-s2".to_owned();
        rev.value = FacetValue::Number {
            number: 0.1,
            unit: "score".to_owned(),
        };
        rev
    };
    let first_clone = first.clone();
    let second_clone = second.clone();
    let store = FakeVectorStore {
        objects: Box::new(move |_as_of| {
            vec![
                memory(first_clone.clone(), true),
                memory(second_clone.clone(), true),
            ]
        }),
        histories: HashMap::from([
            ("mem-s1".to_owned(), vec![first]),
            ("mem-s2".to_owned(), vec![second]),
        ]),
    };
    let result = read_object_vector(&store, &scope(), "desk", Some(NOW + 200)).unwrap();
    let facet = &result.facets[0];
    assert!(facet.conflicts);
    assert_eq!(result.conflict_facets, vec!["trust"]);
    let mut current_scores: Vec<f64> = facet.scores[0]
        .currents
        .iter()
        .map(|point| point.score)
        .collect();
    current_scores.sort_by(f64::total_cmp);
    assert_eq!(current_scores, vec![0.1, 0.9]);
    let mut history_scores: Vec<f64> = facet.scores[0]
        .history
        .iter()
        .map(|point| point.score)
        .collect();
    history_scores.sort_by(f64::total_cmp);
    assert_eq!(history_scores, vec![0.1, 0.9]);
}
