// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 门控语义候选通道：词法别名先跑，词法结果为空或最好排名较弱时，
//! 用一次 embedding 调用比较步文本与候选 facet 的别名，再以倒数排名融合。
//!
//! 语义对照 `wake-semantic.ts`：
//! - 只排序候选：不改正文、提示、权限或指标；任何超时/模型失败/缺文本都回退到词法决策；
//! - 向量归属一个通道实例，键为 `model + 归一化文本`，不同模型向量不混用；
//! - 相似度下限、跨文字系统下限、RRF 融合、门控与有界别名/缓存/超时逐项对齐参照本体。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use dao_core::cold::{is_han, js_trim};
use dao_core::ledger::{AliasKind, normalize_alias_text};

use crate::config::MemoryCoreConfig;
use crate::embedding::EmbeddingError;
use crate::telemetry::{WakeHitSource, WakeTelemetry};
use crate::types::{AwakenedItem, CandidateFacet, WakeTrigger};
use crate::vector_index::cosine_similarity;
use crate::wake_scoring::awakened_item;

/// 共享唤醒遥测句柄（通道与服务可同时计数）。
pub type SharedWakeTelemetry = Rc<RefCell<WakeTelemetry>>;

/// 构造共享遥测句柄。
pub fn shared_telemetry() -> SharedWakeTelemetry {
    Rc::new(RefCell::new(WakeTelemetry::new()))
}

/// 语义通道使用的 embed 接缝（同步；内部仍按超时有界执行）。
pub trait SemanticEmbedder: Send + Sync {
    fn embed_texts(&self, texts: &[String]) -> Result<Vec<Vec<f64>>, EmbeddingError>;
}

impl<F> SemanticEmbedder for F
where
    F: Fn(&[String]) -> Result<Vec<Vec<f64>>, EmbeddingError> + Send + Sync,
{
    fn embed_texts(&self, texts: &[String]) -> Result<Vec<Vec<f64>>, EmbeddingError> {
        self(texts)
    }
}

/// 持久别名向量缓存接缝（按已归一化文本读写）。
pub trait DurableAliasVectors {
    fn get(&self, text: &str) -> Option<Vec<f64>>;
    fn put(&self, text: &str, vector: &[f64]);
}

/// 一次通道排名的候选命中。
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelHit {
    pub memory_id: String,
    pub revision_id: String,
    pub score: f64,
}

/// 带向量与可选单条目下限的候选别名。
#[derive(Debug, Clone, PartialEq)]
pub struct SemanticSurface {
    pub memory_id: String,
    pub revision_id: String,
    pub vector: Vec<f64>,
    pub min_similarity: Option<f64>,
}

impl SemanticSurface {
    pub fn new(memory_id: impl Into<String>, revision_id: impl Into<String>, vector: Vec<f64>) -> Self {
        Self {
            memory_id: memory_id.into(),
            revision_id: revision_id.into(),
            vector,
            min_similarity: None,
        }
    }

    pub fn with_min_similarity(mut self, min_similarity: f64) -> Self {
        self.min_similarity = Some(min_similarity);
        self
    }
}

/// RRF 融合后的键与分数。
#[derive(Debug, Clone, PartialEq)]
pub struct FusedHit {
    pub key: String,
    pub score: f64,
}

/// 写文字系统类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Han,
    Cyrillic,
    Latin,
    Other,
}

impl Script {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Han => "han",
            Self::Cyrillic => "cyrillic",
            Self::Latin => "latin",
            Self::Other => "other",
        }
    }
}

fn is_kana(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3041..=0x3096
            | 0x309D..=0x309F
            | 0x30A1..=0x30FA
            | 0x30FD..=0x30FF
            | 0x31F0..=0x31FF
            | 0x32D0..=0x32FE
            | 0x3300..=0x3357
            | 0xFF66..=0xFF6F
            | 0xFF71..=0xFF9D
            | 0x1AFF0..=0x1AFFF
            | 0x1B000..=0x1B122
            | 0x1B132
            | 0x1B150..=0x1B152
            | 0x1B155
            | 0x1B164..=0x1B167
            | 0x1F200
    )
}

fn is_cyrillic(ch: char) -> bool {
    matches!(
        ch as u32,
        0x0400..=0x0484
            | 0x0487..=0x052F
            | 0x1C80..=0x1C88
            | 0x1D2B
            | 0x1D78
            | 0x2DE0..=0x2DFF
            | 0xA640..=0xA69F
            | 0xFE2E..=0xFE2F
            | 0x1E030..=0x1E08F
    )
}

fn is_latin(ch: char) -> bool {
    if ch.is_ascii_alphabetic() {
        return true;
    }
    matches!(
        ch as u32,
        0x00C0..=0x00D6
            | 0x00D8..=0x00F6
            | 0x00F8..=0x02B8
            | 0x02E0..=0x02E4
            | 0x1D00..=0x1D25
            | 0x1D2C..=0x1D5C
            | 0x1D62..=0x1D65
            | 0x1D6B..=0x1D77
            | 0x1D79..=0x1DBE
            | 0x1E00..=0x1EFF
            | 0x2071
            | 0x207F
            | 0x2090..=0x209C
            | 0x212A..=0x212B
            | 0x2132
            | 0x214E
            | 0x2160..=0x2188
            | 0x2C60..=0x2C7F
            | 0xA722..=0xA787
            | 0xA78B..=0xA7CA
            | 0xA7D0..=0xA7D1
            | 0xA7D3
            | 0xA7D5..=0xA7D9
            | 0xA7F2..=0xA7FF
            | 0xAB30..=0xAB5A
            | 0xAB5C..=0xAB64
            | 0xAB66..=0xAB69
            | 0xFB00..=0xFB06
            | 0xFF21..=0xFF3A
            | 0xFF41..=0xFF5A
            | 0x1D400..=0x1D7CB
    )
}

/// 文本的书写系统：任一 Han/假名先返回 Han，其次 Cyrillic，再 Latin，否则 Other。
pub fn script_of(text: &str) -> Script {
    let mut cyrillic = false;
    let mut latin = false;
    for character in text.chars() {
        if is_han(character) || is_kana(character) {
            return Script::Han;
        }
        if is_cyrillic(character) {
            cyrillic = true;
        } else if is_latin(character) {
            latin = true;
        }
    }
    if cyrillic {
        Script::Cyrillic
    } else if latin {
        Script::Latin
    } else {
        Script::Other
    }
}

/// 归一化 embedding 输入：NFKC、小写、空白折叠、去首尾空白。
pub fn normalize_input(text: &str) -> String {
    normalize_alias_text(text)
}

fn vector_key(model: &str, text: &str) -> String {
    format!("{model}\u{0000}{}", normalize_input(text))
}

/// 按相似度下限过滤并只保留每个候选的最好别名（不累加弱别名）。
pub fn semantic_ranking(
    aliases: &[SemanticSurface],
    query: &[f64],
    min_similarity: f64,
) -> Vec<ChannelHit> {
    let mut best: Vec<ChannelHit> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();
    for alias in aliases {
        let score = cosine_similarity(query, &alias.vector);
        let floor = alias.min_similarity.unwrap_or(min_similarity);
        if score < floor {
            continue;
        }
        let key = hit_key(&alias.memory_id, &alias.revision_id);
        match positions.get(&key).copied() {
            Some(position) => {
                if best[position].score >= score {
                    continue;
                }
                best[position].score = score;
            }
            None => {
                positions.insert(key, best.len());
                best.push(ChannelHit {
                    memory_id: alias.memory_id.clone(),
                    revision_id: alias.revision_id.clone(),
                    score,
                });
            }
        }
    }
    // Rust 的 sort_by 稳定：同分保持首次出现顺序，与 JS 稳定排序一致。
    best.sort_by(|left, right| right.score.total_cmp(&left.score));
    best
}

fn hit_key(memory_id: &str, revision_id: &str) -> String {
    format!("{memory_id}\u{0000}{revision_id}")
}

/// 倒数排名融合两个通道；同分按词法位置打破平局。
pub fn fuse_rankings(lexical: &[ChannelHit], semantic: &[ChannelHit], k: i64) -> Vec<FusedHit> {
    let mut fused: Vec<(String, f64, usize)> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();
    let k_value = k as f64;
    let mut add = |hits: &[ChannelHit]| {
        for (index, hit) in hits.iter().enumerate() {
            let key = hit_key(&hit.memory_id, &hit.revision_id);
            let contribution = 1.0 / (k_value + index as f64 + 1.0);
            match positions.get(&key).copied() {
                Some(position) => fused[position].1 += contribution,
                None => {
                    positions.insert(key.clone(), fused.len());
                    fused.push((key, contribution, index));
                }
            }
        }
    };
    add(lexical);
    add(semantic);
    fused.sort_by(|left, right| right.1.total_cmp(&left.1).then(left.2.cmp(&right.2)));
    fused
        .into_iter()
        .map(|(key, score, _)| FusedHit { key, score })
        .collect()
}

fn lexical_ranking(items: &[AwakenedItem]) -> Vec<ChannelHit> {
    items
        .iter()
        .map(|item| ChannelHit {
            memory_id: item.memory_id.clone(),
            revision_id: item.revision_id.clone(),
            score: item.rank,
        })
        .collect()
}

struct AliasText {
    memory_id: String,
    revision_id: String,
    text: String,
}

fn aliases_of(candidate: &CandidateFacet) -> Vec<AliasText> {
    let mut texts: Vec<String> = Vec::new();
    for alias in candidate.aliases.iter().flatten() {
        // 隐藏别名是匹配键（常为标识符），不是用户会说的短语，不参与 embedding。
        if alias.kind == AliasKind::Hidden {
            continue;
        }
        texts.push(alias.text.clone());
    }
    texts.push(candidate.object_id.clone());
    texts.push(candidate.facet.clone());
    texts
        .into_iter()
        .map(|text| AliasText {
            memory_id: candidate.memory_id.clone(),
            revision_id: candidate.revision_id.clone(),
            text,
        })
        .collect()
}

struct InProcessCache {
    map: HashMap<String, Vec<f64>>,
    order: VecDeque<String>,
}

impl InProcessCache {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    fn contains(&self, key: &str) -> bool {
        self.map.contains_key(key)
    }

    fn get(&self, key: &str) -> Option<&Vec<f64>> {
        self.map.get(key)
    }

    fn insert(&mut self, key: String, vector: Vec<f64>) {
        if self.map.insert(key.clone(), vector).is_none() {
            self.order.push_back(key);
        }
    }

    fn trim(&mut self, max_entries: usize) {
        while self.map.len() > max_entries {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.map.remove(&oldest);
        }
    }
}

enum WakeSemanticError {
    Timeout,
    Embedding,
    WrongLength,
    EmptyVector,
    MissingVector,
}

/// 语义通道配置与接缝。
#[derive(Clone)]
pub struct SemanticWakeOptions {
    pub model: String,
    pub embed: Arc<dyn SemanticEmbedder>,
    pub timeout_ms: i64,
    pub gate_rank: f64,
    pub min_similarity: f64,
    pub cross_script_min_similarity: Option<f64>,
    pub rrf_k: i64,
    pub max_aliases: usize,
    pub cache_entries: usize,
    pub telemetry: Option<SharedWakeTelemetry>,
    pub alias_vectors: Option<Rc<dyn DurableAliasVectors>>,
}

impl SemanticWakeOptions {
    /// 默认值对齐契约基线 §5.1（`wakeSemantic*`）。
    pub fn new(model: impl Into<String>, embed: Arc<dyn SemanticEmbedder>) -> Self {
        Self {
            model: model.into(),
            embed,
            timeout_ms: 1500,
            gate_rank: 0.25,
            min_similarity: 0.3,
            cross_script_min_similarity: None,
            rrf_k: 60,
            max_aliases: 32,
            cache_entries: 256,
            telemetry: None,
            alias_vectors: None,
        }
    }

    /// 从 `dao-memory` 运行时配置读取语义唤醒阈值；与 `index.ts` 一致，跨语下限取配置默认值。
    pub fn from_memory_config(config: &MemoryCoreConfig, embed: Arc<dyn SemanticEmbedder>) -> Self {
        Self {
            model: String::new(),
            embed,
            timeout_ms: config.wake_semantic_timeout_ms,
            gate_rank: config.wake_semantic_gate_rank,
            min_similarity: config.wake_semantic_min_similarity,
            cross_script_min_similarity: Some(config.wake_semantic_cross_script_min_similarity),
            rrf_k: config.wake_semantic_rrf_k,
            max_aliases: config.wake_semantic_max_aliases,
            cache_entries: config.wake_semantic_cache_entries,
            telemetry: None,
            alias_vectors: None,
        }
    }
}

/// 绑定一个 embedding 模型与其向量缓存的语义通道。
pub struct SemanticChannel {
    options: SemanticWakeOptions,
    cache: RefCell<InProcessCache>,
}

impl SemanticChannel {
    pub fn new(options: SemanticWakeOptions) -> Self {
        Self {
            options,
            cache: RefCell::new(InProcessCache::new()),
        }
    }

    pub fn options(&self) -> &SemanticWakeOptions {
        &self.options
    }

    /// 对触发器的候选做语义排序并与词法结果融合。
    pub fn awaken(
        &self,
        lexical: &[AwakenedItem],
        trigger: &WakeTrigger,
        top_k: i64,
    ) -> Vec<AwakenedItem> {
        let text = js_trim(trigger.event.text.as_deref().unwrap_or(""));
        if text.is_empty() {
            self.record_wake(WakeHitSource::Lexical);
            return lexical.to_vec();
        }
        if let Some(best) = lexical.first()
            && best.rank >= self.options.gate_rank
        {
            self.record_wake(WakeHitSource::Lexical);
            return lexical.to_vec();
        }
        let limit_aliases = self.options.max_aliases.max(1);
        let alias_texts: Vec<AliasText> = trigger
            .candidates
            .iter()
            .flat_map(aliases_of)
            .take(limit_aliases)
            .collect();
        if alias_texts.is_empty() {
            self.record_wake(WakeHitSource::Lexical);
            return lexical.to_vec();
        }
        self.record_attempt();
        let mut inputs: Vec<String> = Vec::with_capacity(alias_texts.len() + 1);
        inputs.push(text.to_owned());
        inputs.extend(alias_texts.iter().map(|alias| alias.text.clone()));
        let vectors = match self.vectors_for(&inputs) {
            Ok(vectors) => vectors,
            Err(_) => {
                self.record_fallback();
                self.record_wake(WakeHitSource::Lexical);
                return lexical.to_vec();
            }
        };
        let query_script = script_of(text);
        let cross_script = self.options.cross_script_min_similarity;
        let mut surfaces: Vec<SemanticSurface> = Vec::with_capacity(alias_texts.len());
        for (index, alias) in alias_texts.iter().enumerate() {
            let vector = vectors.get(index + 1).cloned().unwrap_or_default();
            let mut surface = SemanticSurface::new(
                alias.memory_id.clone(),
                alias.revision_id.clone(),
                vector,
            );
            if let Some(floor) = cross_script
                && script_of(&alias.text) != query_script
            {
                surface.min_similarity = Some(floor);
            }
            surfaces.push(surface);
        }
        let query_vector = vectors.first().cloned().unwrap_or_default();
        let semantic = semantic_ranking(&surfaces, &query_vector, self.options.min_similarity);
        if semantic.is_empty() {
            self.record_fallback();
            self.record_wake(WakeHitSource::Lexical);
            return lexical.to_vec();
        }
        let fused = fuse_rankings(
            &lexical_ranking(lexical),
            &semantic,
            self.options.rrf_k.max(1),
        );
        self.record_wake(if lexical.is_empty() {
            WakeHitSource::Semantic
        } else {
            WakeHitSource::Fused
        });
        let lexical_by_key: HashMap<String, &AwakenedItem> = lexical
            .iter()
            .map(|item| (hit_key(&item.memory_id, &item.revision_id), item))
            .collect();
        let candidates_by_key: HashMap<String, &CandidateFacet> = trigger
            .candidates
            .iter()
            .map(|candidate| {
                (
                    hit_key(&candidate.memory_id, &candidate.revision_id),
                    candidate,
                )
            })
            .collect();
        let limit = top_k.max(0) as usize;
        let mut out = Vec::new();
        for fused_hit in fused.into_iter().take(limit) {
            if let Some(item) = lexical_by_key.get(&fused_hit.key) {
                let mut updated = (*item).clone();
                updated.rank = fused_hit.score;
                out.push(updated);
            } else if let Some(candidate) = candidates_by_key.get(&fused_hit.key) {
                out.push(awakened_item(candidate, fused_hit.score, None));
            }
        }
        out
    }

    fn vectors_for(&self, texts: &[String]) -> Result<Vec<Vec<f64>>, WakeSemanticError> {
        let keys: Vec<String> = texts
            .iter()
            .map(|text| vector_key(&self.options.model, text))
            .collect();
        let mut missing: Vec<(String, String)> = Vec::new();
        {
            let mut queued: HashSet<String> = HashSet::new();
            let mut cache = self.cache.borrow_mut();
            for (index, key) in keys.iter().enumerate() {
                if queued.contains(key) || cache.contains(key) {
                    continue;
                }
                queued.insert(key.clone());
                let text = normalize_input(&texts[index]);
                let durable = self
                    .options
                    .alias_vectors
                    .as_ref()
                    .and_then(|vectors| vectors.get(&text));
                if let Some(vector) = durable {
                    cache.insert(key.clone(), vector);
                    continue;
                }
                missing.push((key.clone(), text));
            }
        }
        if !missing.is_empty() {
            let batch: Vec<String> = missing.iter().map(|(_, text)| text.clone()).collect();
            let produced = self.embed_batch(&batch)?;
            self.record_embedding(missing.len());
            if produced.len() != missing.len() {
                return Err(WakeSemanticError::WrongLength);
            }
            for (index, (key, text)) in missing.iter().enumerate() {
                let Some(vector) = produced.get(index) else {
                    return Err(WakeSemanticError::WrongLength);
                };
                if vector.is_empty() {
                    return Err(WakeSemanticError::EmptyVector);
                }
                self.cache.borrow_mut().insert(key.clone(), vector.clone());
                if let Some(durable) = self.options.alias_vectors.as_ref() {
                    durable.put(text, vector);
                }
            }
        }
        let vectors: Vec<Vec<f64>> = {
            let cache = self.cache.borrow();
            let mut out = Vec::with_capacity(keys.len());
            for key in &keys {
                let Some(vector) = cache.get(key) else {
                    return Err(WakeSemanticError::MissingVector);
                };
                out.push(vector.clone());
            }
            out
        };
        let max_entries = self.options.cache_entries.max(1);
        self.cache.borrow_mut().trim(max_entries);
        Ok(vectors)
    }

    fn embed_batch(&self, texts: &[String]) -> Result<Vec<Vec<f64>>, WakeSemanticError> {
        let embedder = self.options.embed.clone();
        let owned = texts.to_vec();
        let (sender, receiver) = std::sync::mpsc::channel();
        thread::Builder::new()
            .name("dao-wake-semantic".to_owned())
            .spawn(move || {
                let result = embedder
                    .embed_texts(&owned)
                    .map_err(|_| WakeSemanticError::Embedding);
                let _ = sender.send(result);
            })
            .map_err(|_| WakeSemanticError::Embedding)?;
        let timeout = Duration::from_millis(self.options.timeout_ms.max(1) as u64);
        match receiver.recv_timeout(timeout) {
            Ok(result) => result,
            Err(_) => Err(WakeSemanticError::Timeout),
        }
    }

    fn record_wake(&self, source: WakeHitSource) {
        if let Some(telemetry) = &self.options.telemetry {
            telemetry.borrow_mut().record_wake(source);
        }
    }

    fn record_attempt(&self) {
        if let Some(telemetry) = &self.options.telemetry {
            telemetry.borrow_mut().record_semantic_attempt();
        }
    }

    fn record_fallback(&self) {
        if let Some(telemetry) = &self.options.telemetry {
            telemetry.borrow_mut().record_semantic_fallback();
        }
    }

    fn record_embedding(&self, texts: usize) {
        if let Some(telemetry) = &self.options.telemetry {
            telemetry.borrow_mut().record_embedding(texts as u64);
        }
    }
}
