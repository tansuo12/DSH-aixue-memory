// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use dao_core::ledger::{AliasKind, RecordKind};
use dao_memory::*;

fn concept_vector(text: &str) -> Vec<f64> {
    let mut vector = vec![0.0, 0.0, 0.0];
    let concepts: [(&str, [f64; 3]); 6] = [
        ("桌子", [1.0, 0.0, 0.0]),
        ("desk", [1.0, 0.0, 0.0]),
        ("颜色", [0.0, 1.0, 0.0]),
        ("color", [0.0, 1.0, 0.0]),
        ("灯", [0.0, 0.0, 1.0]),
        ("lamp", [0.0, 0.0, 1.0]),
    ];
    for (word, axis) in concepts {
        if text.contains(word) {
            for (index, value) in axis.iter().enumerate() {
                vector[index] += value;
            }
        }
    }
    vector
}

fn fake_embed(texts: &[String]) -> Result<Vec<Vec<f64>>, EmbeddingError> {
    Ok(texts.iter().map(|text| concept_vector(text)).collect())
}

struct Recorder {
    calls: AtomicUsize,
    texts: Mutex<Vec<Vec<String>>>,
}

impl Recorder {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            calls: AtomicUsize::new(0),
            texts: Mutex::new(Vec::new()),
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn texts(&self) -> Vec<Vec<String>> {
        self.texts.lock().expect("texts").clone()
    }
}

fn recording_embedder() -> (Arc<Recorder>, Arc<dyn SemanticEmbedder>) {
    let recorder = Recorder::new();
    let recorder_handle = recorder.clone();
    let embedder: Arc<dyn SemanticEmbedder> = Arc::new(move |texts: &[String]| {
        recorder_handle.calls.fetch_add(1, Ordering::SeqCst);
        recorder_handle
            .texts
            .lock()
            .expect("texts")
            .push(texts.to_vec());
        fake_embed(texts)
    });
    (recorder, embedder)
}

fn options(embed: Arc<dyn SemanticEmbedder>, configure: impl FnOnce(&mut SemanticWakeOptions)) -> SemanticWakeOptions {
    let mut options = SemanticWakeOptions::new("fake-model", embed);
    options.timeout_ms = 200;
    configure(&mut options);
    options
}

fn candidate() -> CandidateFacet {
    let mut candidate = CandidateFacet::new(
        "mem-desk",
        "rev-1",
        RecordKind::Observation,
        "desk",
        "color",
        1000,
        "authoritative",
    );
    candidate.aliases = Some(vec![
        CandidateAlias {
            text: "桌子".to_owned(),
            lang: "zh-CN".to_owned(),
            kind: AliasKind::Pref,
            side: AliasSide::Object,
        },
        CandidateAlias {
            text: "颜色".to_owned(),
            lang: "zh-CN".to_owned(),
            kind: AliasKind::Pref,
            side: AliasSide::Facet,
        },
    ]);
    candidate
}

fn lamp_candidate() -> CandidateFacet {
    let mut candidate = CandidateFacet::new(
        "mem-lamp",
        "rev-2",
        RecordKind::Observation,
        "lamp",
        "brightness",
        1000,
        "authoritative",
    );
    candidate.aliases = Some(vec![CandidateAlias {
        text: "灯".to_owned(),
        lang: "zh-CN".to_owned(),
        kind: AliasKind::Pref,
        side: AliasSide::Object,
    }]);
    candidate
}

fn trigger(candidates: Vec<CandidateFacet>, text: Option<&str>) -> WakeTrigger {
    WakeTrigger {
        event: WakeEvent {
            channel: "agent/pre-step".to_owned(),
            origin: None,
            object_ids: Vec::new(),
            terms: Vec::new(),
            text: text.map(str::to_owned),
            at: 1000,
        },
        action_terms: Vec::new(),
        candidates,
    }
}

fn lexical_item(candidate: &CandidateFacet, rank: f64, signals: Option<RecallSignals>) -> AwakenedItem {
    awakened_item(candidate, rank, signals)
}

fn surface(memory_id: &str, revision_id: &str, vector: &[f64], floor: Option<f64>) -> SemanticSurface {
    let mut surface = SemanticSurface::new(memory_id, revision_id, vector.to_vec());
    if let Some(min_similarity) = floor {
        surface = surface.with_min_similarity(min_similarity);
    }
    surface
}

#[test]
fn semantic_ranking_keeps_best_name_per_candidate() {
    let surfaces = vec![
        surface("mem-a", "rev-a", &[1.0, 0.0], None),
        surface("mem-a", "rev-a", &[0.5, 0.0], None),
        surface("mem-b", "rev-b", &[0.0, 1.0], None),
    ];
    assert_eq!(
        semantic_ranking(&surfaces, &[1.0, 0.0], 0.1),
        vec![ChannelHit {
            memory_id: "mem-a".to_owned(),
            revision_id: "rev-a".to_owned(),
            score: 1.0,
        }]
    );
}

#[test]
fn semantic_ranking_drops_hits_below_floor_and_honours_per_alias_floor() {
    let surfaces = vec![
        surface("mem-a", "rev-a", &[1.0, 0.0], None),
        surface("mem-a", "rev-a", &[0.5, 0.0], None),
        surface("mem-b", "rev-b", &[0.0, 1.0], None),
    ];
    assert_eq!(
        semantic_ranking(&surfaces, &[0.0, 1.0], 0.1),
        vec![ChannelHit {
            memory_id: "mem-b".to_owned(),
            revision_id: "rev-b".to_owned(),
            score: 1.0,
        }]
    );
    assert!(semantic_ranking(&surfaces, &[0.0, 1.0], 1.1).is_empty());

    let close = vec![surface("mem-a", "rev-a", &[1.0, 0.1], None)];
    assert_eq!(
        semantic_ranking(&close, &[1.0, 0.0], 0.3)
            .into_iter()
            .map(|hit| hit.memory_id)
            .collect::<Vec<_>>(),
        vec!["mem-a"]
    );
    let strict = vec![surface("mem-a", "rev-a", &[1.0, 0.1], Some(0.999))];
    assert!(semantic_ranking(&strict, &[1.0, 0.0], 0.3).is_empty());
    let lenient = vec![surface("mem-a", "rev-a", &[1.0, 0.1], Some(0.9))];
    assert_eq!(semantic_ranking(&lenient, &[1.0, 0.0], 0.3).len(), 1);
}

fn channel_hit(memory_id: &str) -> ChannelHit {
    ChannelHit {
        memory_id: memory_id.to_owned(),
        revision_id: "rev".to_owned(),
        score: 1.0,
    }
}

#[test]
fn fuse_rankings_sums_reciprocal_ranks_and_breaks_ties() {
    let fused = fuse_rankings(
        &[channel_hit("a"), channel_hit("b")],
        &[channel_hit("b"), channel_hit("c")],
        60,
    );
    assert_eq!(
        fused.into_iter().map(|hit| hit.key).collect::<Vec<_>>(),
        vec!["b\u{0000}rev", "a\u{0000}rev", "c\u{0000}rev"]
    );

    let tie = fuse_rankings(&[channel_hit("a"), channel_hit("b")], &[channel_hit("b"), channel_hit("a")], 1);
    assert_eq!(
        tie.into_iter().map(|hit| hit.key).collect::<Vec<_>>(),
        vec!["a\u{0000}rev", "b\u{0000}rev"]
    );

    let semantic_only = fuse_rankings(&[], &[channel_hit("c")], 60);
    assert_eq!(
        semantic_only.into_iter().map(|hit| hit.key).collect::<Vec<_>>(),
        vec!["c\u{0000}rev"]
    );
    let lexical_only = fuse_rankings(&[channel_hit("a")], &[], 60);
    assert_eq!(
        lexical_only.into_iter().map(|hit| hit.key).collect::<Vec<_>>(),
        vec!["a\u{0000}rev"]
    );
}

#[test]
fn channel_skips_model_when_lexical_result_is_confident() {
    let (recorder, embed) = recording_embedder();
    let channel = SemanticChannel::new(options(embed, |_| {}));
    let lexical = vec![lexical_item(&candidate(), 1.0, None)];
    let result = channel.awaken(&lexical, &trigger(vec![candidate()], Some("what color is the desk")), 5);
    assert_eq!(result, lexical);
    assert_eq!(recorder.calls(), 0);
}

#[test]
fn channel_finds_cross_language_facet_when_lexical_is_empty() {
    let channel = SemanticChannel::new(options(Arc::new(fake_embed), |_| {}));
    let result = channel.awaken(&[], &trigger(vec![candidate()], Some("桌子的颜色是什么")), 5);
    assert_eq!(
        result.iter().map(|item| item.memory_id.as_str()).collect::<Vec<_>>(),
        vec!["mem-desk"]
    );
    assert!(result[0].rank > 0.0);
    assert!(result[0].signals.is_none());
}

#[test]
fn channel_drops_unrelated_and_keeps_lexical_when_nothing_is_similar() {
    let channel = SemanticChannel::new(options(Arc::new(fake_embed), |_| {}));
    let result = channel.awaken(
        &[],
        &trigger(vec![candidate(), lamp_candidate()], Some("桌子的颜色是什么")),
        5,
    );
    assert_eq!(
        result.iter().map(|item| item.memory_id.as_str()).collect::<Vec<_>>(),
        vec!["mem-desk"]
    );

    let lamp = CandidateFacet::new(
        "mem-lamp",
        "rev-2",
        RecordKind::Observation,
        "lamp",
        "brightness",
        1000,
        "authoritative",
    );
    assert!(
        channel
            .awaken(&[], &trigger(vec![lamp], Some("桌子的颜色是什么")), 5)
            .is_empty()
    );
}

#[test]
fn channel_falls_back_when_embedder_fails_or_times_out() {
    let failing: Arc<dyn SemanticEmbedder> =
        Arc::new(|_: &[String]| Err(EmbeddingError::new(EmbeddingErrorCode::RequestFailed, "provider down", None)));
    let channel = SemanticChannel::new(options(failing, |_| {}));
    assert!(
        channel
            .awaken(&[], &trigger(vec![candidate()], Some("桌子的颜色是什么")), 5)
            .is_empty()
    );

    let hanging: Arc<dyn SemanticEmbedder> = Arc::new(|texts: &[String]| {
        thread::sleep(Duration::from_millis(150));
        fake_embed(texts)
    });
    let channel = SemanticChannel::new(options(hanging, |options| options.timeout_ms = 5));
    // 若超时未生效，延迟返回的相似向量会命中 mem-desk；超时回退则返回空。
    assert!(
        channel
            .awaken(&[], &trigger(vec![candidate()], Some("桌子的颜色是什么")), 5)
            .is_empty()
    );
}

#[test]
fn channel_needs_event_text_candidates_and_respects_bounds() {
    let (recorder, embed) = recording_embedder();
    let channel = SemanticChannel::new(options(embed, |_| {}));
    assert!(channel.awaken(&[], &trigger(vec![candidate()], None), 5).is_empty());
    assert_eq!(recorder.calls(), 0);
    assert!(
        channel
            .awaken(&[], &trigger(Vec::new(), Some("桌子的颜色是什么")), 5)
            .is_empty()
    );
    assert_eq!(recorder.calls(), 0);

    let (bound_recorder, bound_embed) = recording_embedder();
    let bound = SemanticChannel::new(options(bound_embed, |options| options.max_aliases = 2));
    let _ = bound.awaken(&[], &trigger(vec![candidate()], Some("桌子的颜色是什么")), 5);
    let sent = bound_recorder.texts();
    assert!(sent[0].len() <= 3);

    let other = CandidateFacet {
        aliases: Some(vec![CandidateAlias {
            text: "桌子".to_owned(),
            lang: "zh-CN".to_owned(),
            kind: AliasKind::Pref,
            side: AliasSide::Object,
        }]),
        ..CandidateFacet::new(
            "mem-desk-2",
            "rev-2",
            RecordKind::Observation,
            "desk",
            "material",
            1000,
            "authoritative",
        )
    };
    let channel = SemanticChannel::new(options(Arc::new(fake_embed), |_| {}));
    let result = channel.awaken(&[], &trigger(vec![candidate(), other], Some("桌子")), 1);
    assert_eq!(result.len(), 1);
}

#[test]
fn channel_keeps_hidden_names_out_of_batch_and_ranks_bare_candidates() {
    let mut with_hidden = candidate();
    with_hidden.aliases = Some(vec![
        CandidateAlias {
            text: "桌子".to_owned(),
            lang: "zh-CN".to_owned(),
            kind: AliasKind::Pref,
            side: AliasSide::Object,
        },
        CandidateAlias {
            text: "颜色".to_owned(),
            lang: "zh-CN".to_owned(),
            kind: AliasKind::Pref,
            side: AliasSide::Facet,
        },
        CandidateAlias {
            text: "hidden-name".to_owned(),
            lang: "zh-CN".to_owned(),
            kind: AliasKind::Hidden,
            side: AliasSide::Facet,
        },
    ]);
    let (recorder, embed) = recording_embedder();
    let channel = SemanticChannel::new(options(embed, |_| {}));
    let _ = channel.awaken(&[], &trigger(vec![with_hidden], Some("桌子的颜色是什么")), 5);
    let sent = recorder.texts();
    assert!(!sent[0].iter().any(|text| text.contains("hidden-name")));

    let bare = CandidateFacet::new(
        "mem-bare",
        "rev-bare",
        RecordKind::Observation,
        "lamp",
        "brightness",
        1000,
        "authoritative",
    );
    let channel = SemanticChannel::new(options(Arc::new(fake_embed), |_| {}));
    let result = channel.awaken(&[], &trigger(vec![bare], Some("灯的亮度")), 5);
    assert_eq!(
        result.iter().map(|item| item.memory_id.as_str()).collect::<Vec<_>>(),
        vec!["mem-bare"]
    );
}

#[test]
fn channel_falls_back_on_wrong_batch_shape_and_reembeds_after_tiny_cache_eviction() {
    let empty_batch: Arc<dyn SemanticEmbedder> = Arc::new(|_: &[String]| Ok(Vec::new()));
    let channel = SemanticChannel::new(options(empty_batch, |_| {}));
    assert!(
        channel
            .awaken(&[], &trigger(vec![candidate()], Some("桌子的颜色是什么")), 5)
            .is_empty()
    );

    let empty_vectors: Arc<dyn SemanticEmbedder> =
        Arc::new(|texts: &[String]| Ok(vec![Vec::new(); texts.len()]));
    let channel = SemanticChannel::new(options(empty_vectors, |_| {}));
    assert!(
        channel
            .awaken(&[], &trigger(vec![candidate()], Some("桌子的颜色是什么")), 5)
            .is_empty()
    );

    let (recorder, embed) = recording_embedder();
    let channel = SemanticChannel::new(options(embed, |options| options.cache_entries = 1));
    let trigger_once = trigger(vec![candidate()], Some("桌子的颜色是什么"));
    let _ = channel.awaken(&[], &trigger_once, 5);
    let _ = channel.awaken(&[], &trigger_once, 5);
    assert_eq!(recorder.calls(), 2);
}

#[test]
fn channel_caches_vectors_by_model_and_text() {
    let (recorder, embed) = recording_embedder();
    let channel = SemanticChannel::new(options(embed, |options| options.cache_entries = 8));
    let trigger_once = trigger(vec![candidate()], Some("桌子的颜色是什么"));
    let _ = channel.awaken(&[], &trigger_once, 5);
    let _ = channel.awaken(&[], &trigger_once, 5);
    assert_eq!(recorder.calls(), 1);
}

#[test]
fn channel_fuses_weak_lexical_hit_and_keeps_signals() {
    let channel = SemanticChannel::new(options(Arc::new(fake_embed), |options| options.gate_rank = 0.6));
    let signals = RecallSignals {
        recency: 1.0,
        relevance: 0.5,
        actionability: 1.0,
    };
    let lexical = vec![lexical_item(&candidate(), 0.5, Some(signals))];
    let result = channel.awaken(&lexical, &trigger(vec![candidate()], Some("desk something")), 5);
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].signals, Some(signals));
    assert!((result[0].rank - (2.0 / 61.0)).abs() < 1e-12);
}

#[test]
fn channel_telemetry_counts_semantic_fused_fallback_and_lexical() {
    let telemetry = shared_telemetry();
    let channel = SemanticChannel::new(options(
        Arc::new(fake_embed),
        |options| {
            options.telemetry = Some(telemetry.clone());
        },
    ));
    let _ = channel.awaken(&[], &trigger(vec![candidate()], Some("桌子的颜色是什么")), 5);
    let snapshot = telemetry.borrow().snapshot();
    assert_eq!(snapshot.wakes, 1);
    assert_eq!(snapshot.semantic_wakes, 1);
    assert_eq!(snapshot.semantic_attempts, 1);
    assert_eq!(snapshot.semantic_fallbacks, 0);
    assert_eq!(snapshot.embedding_calls, 1);
    assert_eq!(snapshot.embedding_texts, 5);
    let _ = channel.awaken(&[], &trigger(vec![candidate()], Some("桌子的颜色是什么")), 5);
    let snapshot = telemetry.borrow().snapshot();
    assert_eq!(snapshot.wakes, 2);
    assert_eq!(snapshot.semantic_attempts, 2);
    assert_eq!(snapshot.embedding_calls, 1);
    assert_eq!(snapshot.embedding_texts, 5);

    let fused_telemetry = shared_telemetry();
    let fused = SemanticChannel::new(options(
        Arc::new(fake_embed),
        |options| {
            options.telemetry = Some(fused_telemetry.clone());
            options.gate_rank = 0.6;
        },
    ));
    let lexical = vec![lexical_item(&candidate(), 0.5, None)];
    let _ = fused.awaken(&lexical, &trigger(vec![candidate()], Some("desk something")), 5);
    let snapshot = fused_telemetry.borrow().snapshot();
    assert_eq!(snapshot.wakes, 1);
    assert_eq!(snapshot.fused_wakes, 1);
    assert_eq!(snapshot.semantic_attempts, 1);

    let lexical_telemetry = shared_telemetry();
    let lexical_channel = SemanticChannel::new(options(
        Arc::new(fake_embed),
        |options| {
            options.telemetry = Some(lexical_telemetry.clone());
        },
    ));
    let strong = vec![lexical_item(&candidate(), 1.0, None)];
    let _ = lexical_channel.awaken(&strong, &trigger(vec![candidate()], Some("desk color")), 5);
    let _ = lexical_channel.awaken(&[], &trigger(Vec::new(), Some("桌子的颜色")), 5);
    let snapshot = lexical_telemetry.borrow().snapshot();
    assert_eq!(snapshot.wakes, 2);
    assert_eq!(snapshot.lexical_wakes, 2);
    assert_eq!(snapshot.semantic_attempts, 0);
    assert_eq!(snapshot.embedding_calls, 0);

    let failure_telemetry = shared_telemetry();
    let failing: Arc<dyn SemanticEmbedder> =
        Arc::new(|_: &[String]| Err(EmbeddingError::new(EmbeddingErrorCode::RequestFailed, "down", None)));
    let failure_channel = SemanticChannel::new(options(failing, |options| {
        options.telemetry = Some(failure_telemetry.clone());
    }));
    let _ = failure_channel.awaken(&[], &trigger(vec![candidate()], Some("桌子的颜色是什么")), 5);
    let snapshot = failure_telemetry.borrow().snapshot();
    assert_eq!(snapshot.wakes, 1);
    assert_eq!(snapshot.lexical_wakes, 1);
    assert_eq!(snapshot.semantic_attempts, 1);
    assert_eq!(snapshot.semantic_fallbacks, 1);
    assert_eq!(snapshot.embedding_calls, 0);

    let nothing_telemetry = shared_telemetry();
    let nothing_channel = SemanticChannel::new(options(
        Arc::new(fake_embed),
        |options| {
            options.telemetry = Some(nothing_telemetry.clone());
        },
    ));
    let _ = nothing_channel.awaken(&[], &trigger(vec![lamp_candidate()], Some("桌子的颜色是什么")), 5);
    let snapshot = nothing_telemetry.borrow().snapshot();
    assert_eq!(snapshot.wakes, 1);
    assert_eq!(snapshot.semantic_attempts, 1);
    assert_eq!(snapshot.semantic_fallbacks, 1);
    assert_eq!(snapshot.embedding_calls, 1);
}

struct SharedDurableStore(Rc<RefCell<HashMap<String, Vec<f64>>>>);

impl DurableAliasVectors for SharedDurableStore {
    fn get(&self, text: &str) -> Option<Vec<f64>> {
        self.0.borrow().get(text).cloned()
    }

    fn put(&self, text: &str, vector: &[f64]) {
        self.0.borrow_mut().insert(text.to_owned(), vector.to_vec());
    }
}

#[test]
fn durable_alias_vectors_replay_and_embed_only_missing_names() {
    let store = Rc::new(RefCell::new(HashMap::new()));
    let durable = Rc::new(SharedDurableStore(store.clone()));
    let (recorder, embed) = recording_embedder();
    let channel = SemanticChannel::new(options(embed.clone(), |options| {
        options.alias_vectors = Some(durable.clone());
    }));
    let trigger_once = trigger(vec![candidate()], Some("桌子的颜色是什么"));
    let _ = channel.awaken(&[], &trigger_once, 5);
    assert_eq!(recorder.calls(), 1);
    assert!(!store.borrow().is_empty());

    let restarted = SemanticChannel::new(options(embed, |options| {
        options.alias_vectors = Some(durable);
    }));
    let _ = restarted.awaken(&[], &trigger_once, 5);
    assert_eq!(recorder.calls(), 1);

    let partial_store = Rc::new(RefCell::new(HashMap::new()));
    partial_store
        .borrow_mut()
        .insert("桌子的颜色是什么".to_owned(), concept_vector("桌子的颜色是什么"));
    let partial_durable = Rc::new(SharedDurableStore(partial_store));
    let (partial_recorder, partial_embed) = recording_embedder();
    let partial = SemanticChannel::new(options(partial_embed, |options| {
        options.alias_vectors = Some(partial_durable);
    }));
    let _ = partial.awaken(&[], &trigger_once, 5);
    let sent = partial_recorder.texts();
    assert!(!sent[0].iter().any(|text| text == "桌子的颜色是什么"));
    assert!(!sent[0].is_empty());
}

#[test]
fn script_of_reports_dominant_writing_system() {
    assert_eq!(script_of("桌子的颜色是什么"), Script::Han);
    assert_eq!(script_of("desk.color"), Script::Latin);
    assert_eq!(script_of("стол цвет"), Script::Cyrillic);
    assert_eq!(script_of("桌子 colour"), Script::Han);
    assert_eq!(script_of("123 456"), Script::Other);
    assert_eq!(script_of(""), Script::Other);
    assert_eq!(script_of("机の色は何ですか"), Script::Han);
}

#[test]
fn channel_cross_script_floor_rejects_latin_handles_for_han_query() {
    let embed: Arc<dyn SemanticEmbedder> = Arc::new(|texts: &[String]| {
        Ok(texts
            .iter()
            .map(|text| {
                if text.contains("桌子") {
                    vec![1.0, 0.0]
                } else {
                    vec![0.6, 0.8]
                }
            })
            .collect())
    });
    let mut bare = candidate();
    bare.aliases = Some(Vec::new());
    let channel = SemanticChannel::new(options(embed.clone(), |options| {
        options.min_similarity = 0.3;
        options.cross_script_min_similarity = Some(0.99);
        options.cache_entries = 8;
    }));
    assert!(
        channel
            .awaken(&[], &trigger(vec![bare], Some("桌子的颜色是什么")), 5)
            .is_empty()
    );

    let mut named = candidate();
    named.aliases = Some(vec![CandidateAlias {
        text: "桌子".to_owned(),
        lang: "zh-CN".to_owned(),
        kind: AliasKind::Pref,
        side: AliasSide::Object,
    }]);
    let channel = SemanticChannel::new(options(embed, |options| {
        options.min_similarity = 0.3;
        options.cross_script_min_similarity = Some(0.99);
        options.cache_entries = 8;
    }));
    let result = channel.awaken(&[], &trigger(vec![named], Some("桌子的颜色是什么")), 5);
    assert_eq!(
        result.iter().map(|item| item.memory_id.as_str()).collect::<Vec<_>>(),
        vec!["mem-desk"]
    );
}

#[test]
fn service_with_semantic_channel_fuses_and_without_channel_stays_lexical() {
    let mut semantic_config = MemoryCoreConfig::default();
    semantic_config.wake_semantic = true;
    semantic_config.enabled = true;
    let service = MemoryService::with_semantic(
        semantic_config,
        None,
        Some(WakeTelemetry::new()),
        options(Arc::new(fake_embed), |options| options.gate_rank = 0.25),
    );
    let items = service.awaken(&trigger(vec![candidate()], Some("桌子的颜色是什么")));
    assert_eq!(
        items.iter().map(|item| item.memory_id.as_str()).collect::<Vec<_>>(),
        vec!["mem-desk"]
    );
    assert!(service.render(&items).contains("desk.color"));
    let snapshot = service.snapshot_telemetry().expect("telemetry");
    assert_eq!(snapshot.semantic_wakes, 1);

    let (recorder, embed) = recording_embedder();
    let service = MemoryService::new(MemoryCoreConfig::default(), None, None);
    assert!(service.awaken(&trigger(vec![candidate()], Some("桌子的颜色是什么"))).is_empty());
    assert_eq!(recorder.calls(), 0);
    let _ = embed;
}

#[test]
fn wake_semantic_flag_gates_embedder_and_keeps_lexical_channel_intact() {
    let trigger_once = trigger(vec![candidate()], Some("桌子的颜色是什么"));
    let mut strong_trigger = trigger(vec![candidate()], Some("desk color"));
    strong_trigger.event.terms = vec!["desk".to_owned(), "color".to_owned()];

    // 默认 wake_semantic=false：with_semantic 也不得安装/调用 embedder，结果与纯关键词通道一致。
    let (recorder, embed) = recording_embedder();
    let config = MemoryCoreConfig::default();
    assert!(!config.wake_semantic);
    let service = MemoryService::with_semantic(
        config.clone(),
        None,
        Some(WakeTelemetry::new()),
        options(embed, |_| {}),
    );
    assert!(!service.has_semantic_channel());
    let items = service.awaken(&trigger_once);
    assert!(items.is_empty());
    assert_eq!(recorder.calls(), 0);
    let lexical_service = MemoryService::new(config.clone(), None, None);
    assert_eq!(items, lexical_service.awaken(&trigger_once));
    assert_eq!(
        service.awaken(&strong_trigger),
        lexical_service.awaken(&strong_trigger)
    );
    assert_eq!(recorder.calls(), 0);
    let snapshot = service.snapshot_telemetry().expect("telemetry");
    assert_eq!(snapshot.wakes, 2);
    assert_eq!(snapshot.lexical_wakes, 2);
    assert_eq!(snapshot.semantic_attempts, 0);
    assert_eq!(snapshot.embedding_calls, 0);

    // 即使外部 set_semantic_channel 绕过构造，awaken 仍按配置门控。
    let (bypass_recorder, bypass_embed) = recording_embedder();
    let mut bypass_service = MemoryService::new(config.clone(), None, Some(WakeTelemetry::new()));
    bypass_service.set_semantic_channel(Some(SemanticChannel::new(options(bypass_embed, |_| {}))));
    let _ = bypass_service.awaken(&trigger_once);
    assert_eq!(bypass_recorder.calls(), 0);
    assert_eq!(
        bypass_service.snapshot_telemetry().expect("telemetry").semantic_attempts,
        0
    );

    // config.enabled=false 同样拦截语义通道。
    let mut disabled_config = MemoryCoreConfig::default();
    disabled_config.wake_semantic = true;
    disabled_config.enabled = false;
    let (disabled_recorder, disabled_embed) = recording_embedder();
    let disabled_service = MemoryService::with_semantic(
        disabled_config,
        None,
        Some(WakeTelemetry::new()),
        options(disabled_embed, |_| {}),
    );
    assert!(!disabled_service.has_semantic_channel());
    let _ = disabled_service.awaken(&trigger_once);
    assert_eq!(disabled_recorder.calls(), 0);

    // wake_semantic=true 且 enabled=true 时才启用语义通道；强词法命中仍不调用模型。
    let mut enabled_config = MemoryCoreConfig::default();
    enabled_config.wake_semantic = true;
    enabled_config.enabled = true;
    let (on_recorder, on_embed) = recording_embedder();
    let on_service = MemoryService::with_semantic(
        enabled_config,
        None,
        Some(WakeTelemetry::new()),
        options(on_embed, |_| {}),
    );
    assert!(on_service.has_semantic_channel());
    let on_items = on_service.awaken(&trigger_once);
    assert_eq!(
        on_items.iter().map(|item| item.memory_id.as_str()).collect::<Vec<_>>(),
        vec!["mem-desk"]
    );
    assert_eq!(on_recorder.calls(), 1);
    let _ = on_service.awaken(&strong_trigger);
    assert_eq!(on_recorder.calls(), 1);
}

#[test]
fn memory_config_builds_semantic_options_defaults() {
    let options = SemanticWakeOptions::from_memory_config(
        &MemoryCoreConfig::default(),
        Arc::new(fake_embed),
    );
    assert_eq!(options.gate_rank, 0.25);
    assert_eq!(options.min_similarity, 0.3);
    assert_eq!(options.cross_script_min_similarity, Some(0.6));
    assert_eq!(options.rrf_k, 60);
    assert_eq!(options.timeout_ms, 1500);
    assert_eq!(options.max_aliases, 32);
    assert_eq!(options.cache_entries, 256);
}

const MULTILINGUAL_FIXTURE: &str =
    include_str!("fixtures/wake-semantic-multilingual.json");

struct LocalEmbeddingTransport;

impl EmbeddingTransport for LocalEmbeddingTransport {
    fn send(
        &self,
        request: &EmbeddingHttpRequest,
    ) -> Result<EmbeddingHttpResponse, EmbeddingTransportError> {
        let body: serde_json::Value =
            serde_json::from_str(request.body.as_deref().unwrap_or("{}")).unwrap_or_default();
        let inputs: Vec<String> = body["input"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .map(|item| item.as_str().unwrap_or("").to_owned())
                    .collect()
            })
            .unwrap_or_default();
        let data: Vec<serde_json::Value> = inputs
            .iter()
            .map(|text| serde_json::json!({ "embedding": concept_vector(text) }))
            .collect();
        Ok(EmbeddingHttpResponse {
            status: 200,
            body: serde_json::to_vec(&serde_json::json!({ "data": data })).expect("json"),
        })
    }
}

#[test]
fn embedding_client_plugs_into_semantic_channel_and_disabled_falls_back() {
    let raw = serde_json::json!({
        "enabled": true,
        "provider": "openai",
        "model": "fake-model",
        "baseUrl": "https://example.test/v1",
        "apiKey": "env:TEST_KEY",
        "dimensions": 3,
        "normalize": false
    });
    let env = EmbeddingEnv::new().with("TEST_KEY", "secret");
    let config = resolve_embedding_config(&raw, &env, None, "plugins.dao-memory.embedding")
        .expect("config");
    let client = Arc::new(EmbeddingClient::with_options(
        config,
        EmbeddingClientOptions {
            transport: Some(Arc::new(LocalEmbeddingTransport)),
            ..Default::default()
        },
    ));
    let embed: Arc<dyn SemanticEmbedder> = client;
    let channel = SemanticChannel::new(options(embed, |_| {}));
    let result = channel.awaken(&[], &trigger(vec![candidate()], Some("桌子的颜色是什么")), 5);
    assert_eq!(
        result.iter().map(|item| item.memory_id.as_str()).collect::<Vec<_>>(),
        vec!["mem-desk"]
    );

    let disabled_config = resolve_embedding_config(
        &serde_json::json!({}),
        &EmbeddingEnv::new(),
        None,
        "plugins.dao-memory.embedding",
    )
    .expect("disabled config");
    let disabled: Arc<dyn SemanticEmbedder> = Arc::new(EmbeddingClient::new(disabled_config));
    let channel = SemanticChannel::new(options(disabled, |_| {}));
    assert!(
        channel
            .awaken(&[], &trigger(vec![candidate()], Some("桌子的颜色是什么")), 5)
            .is_empty()
    );
}

struct RecordedFixture {
    model: String,
    dimensions: usize,
    cases: Vec<(String, Vec<f64>)>,
}

impl RecordedFixture {
    fn load() -> Self {
        let value: serde_json::Value =
            serde_json::from_str(MULTILINGUAL_FIXTURE).expect("fixture json");
        let model = value["model"].as_str().expect("model").to_owned();
        let dimensions = value["dimensions"].as_u64().expect("dimensions") as usize;
        let cases = value["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .map(|entry| {
                (
                    entry["text"].as_str().expect("text").to_owned(),
                    entry["vector"]
                        .as_array()
                        .expect("vector")
                        .iter()
                        .map(|number| number.as_f64().expect("number"))
                        .collect(),
                )
            })
            .collect();
        Self {
            model,
            dimensions,
            cases,
        }
    }

    fn vector_of(&self, text: &str) -> &[f64] {
        self.cases
            .iter()
            .find(|(candidate, _)| candidate == text)
            .map(|(_, vector)| vector.as_slice())
            .unwrap_or_else(|| panic!("fixture has no vector for {text}"))
    }
}

#[test]
fn recorded_multilingual_fixture_keeps_identity_width_and_ranking() {
    let fixture = RecordedFixture::load();
    assert_eq!(fixture.model, "Qwen/Qwen3-Embedding-4B");
    assert_eq!(fixture.dimensions, 1536);
    assert!(fixture.cases.len() >= 10);
    for (_, vector) in &fixture.cases {
        assert_eq!(vector.len(), fixture.dimensions);
    }
    let cross_script_floor = 0.6;
    let positive_pairs = [
        ("桌子的颜色是什么", "桌子 颜色"),
        ("机の色は何ですか", "机 色"),
        ("какого цвета стол", "стол цвет"),
    ];
    let negatives = ["台灯 亮度", "lamp.brightness"];
    for (query, native) in positive_pairs {
        let surfaces = vec![
            surface("mem-native", "rev-native", fixture.vector_of(native), None),
            surface("mem-handle", "rev-handle", fixture.vector_of("desk.color"), None),
            surface("mem-control", "rev-control", fixture.vector_of("台灯 亮度"), None),
        ];
        let ranked = semantic_ranking(&surfaces, fixture.vector_of(query), 0.3);
        assert_eq!(
            ranked.iter().map(|hit| hit.memory_id.as_str()).collect::<Vec<_>>(),
            vec!["mem-native", "mem-handle", "mem-control"],
            "query {query}"
        );
        assert!(
            cosine_similarity(fixture.vector_of(query), fixture.vector_of("desk.color"))
                > cross_script_floor
        );
        for negative in negatives {
            assert!(
                cosine_similarity(fixture.vector_of(query), fixture.vector_of(negative))
                    < cross_script_floor
            );
        }
    }
    let english = cosine_similarity(
        fixture.vector_of("what color is the desk"),
        fixture.vector_of("desk.color"),
    );
    let translated = cosine_similarity(
        fixture.vector_of("what color is the desk"),
        fixture.vector_of("桌子 颜色"),
    );
    assert!(english > cross_script_floor);
    assert!(translated > cross_script_floor);
    assert!(english > translated);

    let query = fixture.vector_of("桌子的颜色是什么");
    let handle = cosine_similarity(query, fixture.vector_of("desk.color"));
    let control = cosine_similarity(query, fixture.vector_of("lamp.brightness"));
    assert!(handle - control > 0.2);
}
