// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! In-memory BM25 index over the cold tokenizer (`dao-memory-cold/src/bm25.ts`).
//!
//! Postings and document storage hold dense numeric ids; the persisted cold
//! documents rebuild this index on cold start. Nothing here is persisted.
//! BM25 uses `k1 = 1.2`, `b = 0.75`; ties are broken by ascending document key.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use super::tokenize::tokenize;

/// BM25 term-frequency saturation parameter.
pub const K1: f64 = 1.2;
/// BM25 document-length normalization parameter.
pub const B: f64 = 0.75;

/// One document handed to [`Bm25Index::add`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexDocument {
    /// Caller-owned stable key; re-adding the same key replaces the document.
    pub key: String,
    /// Searchable text, tokenized with the shared cold tokenizer.
    pub text: String,
}

/// One ranked hit from [`Bm25Index::search`].
#[derive(Debug, Clone, PartialEq)]
pub struct Bm25Hit {
    /// Key of the matched document.
    pub key: String,
    /// BM25 relevance score; higher ranks first.
    pub score: f64,
}

fn cmp_utf16(left: &str, right: &str) -> Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

/// BM25 index over tokenized text.
#[derive(Debug, Default)]
pub struct Bm25Index {
    doc_ids: HashMap<String, usize>,
    keys: Vec<String>,
    lengths: Vec<usize>,
    texts: Vec<String>,
    free: Vec<usize>,
    terms: HashMap<String, usize>,
    postings: Vec<Vec<(usize, u32)>>,
    total_length: usize,
}

impl Bm25Index {
    /// Create an empty index.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of documents currently indexed.
    pub fn size(&self) -> usize {
        self.doc_ids.len()
    }

    fn intern(&mut self, term: &str) -> usize {
        if let Some(id) = self.terms.get(term) {
            return *id;
        }
        let id = self.postings.len();
        self.terms.insert(term.to_owned(), id);
        self.postings.push(Vec::new());
        id
    }

    /// Add a document, replacing any document already stored under the same key.
    pub fn add(&mut self, document: IndexDocument) {
        self.remove(&document.key);
        let doc_id = self.free.pop().unwrap_or_else(|| self.keys.len());
        self.doc_ids.insert(document.key.clone(), doc_id);
        if doc_id == self.keys.len() {
            self.keys.push(document.key);
            self.texts.push(document.text.clone());
            self.lengths.push(0);
        } else {
            self.keys[doc_id] = document.key;
            self.texts[doc_id] = document.text.clone();
            self.lengths[doc_id] = 0;
        }
        let tokens = tokenize(&document.text, super::tokenize::MAX_TOKENS);
        let mut counts: HashMap<usize, u32> = HashMap::new();
        let mut touched: Vec<usize> = Vec::new();
        for token in &tokens {
            let term_id = self.intern(token);
            let entry = counts.entry(term_id).or_insert(0);
            if *entry == 0 {
                touched.push(term_id);
            }
            *entry += 1;
        }
        for term_id in touched {
            let tf = counts.remove(&term_id).unwrap_or(0);
            self.postings[term_id].push((doc_id, tf));
        }
        self.lengths[doc_id] = tokens.len();
        self.total_length += tokens.len();
    }

    /// Remove one document, leaving the index unchanged when the key is unknown.
    pub fn remove(&mut self, key: &str) {
        let Some(doc_id) = self.doc_ids.remove(key) else {
            return;
        };
        let text = self.texts.get(doc_id).cloned().unwrap_or_default();
        let unique: HashSet<String> = tokenize(&text, super::tokenize::MAX_TOKENS)
            .into_iter()
            .collect();
        for term in unique {
            let Some(&term_id) = self.terms.get(&term) else {
                continue;
            };
            self.postings[term_id].retain(|(id, _)| *id != doc_id);
        }
        self.total_length = self
            .total_length
            .saturating_sub(self.lengths.get(doc_id).copied().unwrap_or(0));
        if doc_id < self.keys.len() {
            self.keys[doc_id].clear();
            self.lengths[doc_id] = 0;
            self.texts[doc_id].clear();
        }
        self.free.push(doc_id);
    }

    /// Rank the documents that match a query.
    ///
    /// Returns hits sorted by descending score; equal scores are ordered by
    /// ascending document key (UTF-16 code unit order).
    pub fn search(&self, query: &str, limit: usize) -> Vec<Bm25Hit> {
        let terms = tokenize(query, super::tokenize::MAX_TOKENS);
        if terms.is_empty() || limit == 0 {
            return Vec::new();
        }
        let total = self.doc_ids.len();
        if total == 0 {
            return Vec::new();
        }
        let average = self.total_length as f64 / total as f64;
        let mut seen: HashSet<&str> = HashSet::new();
        let mut scores: HashMap<usize, f64> = HashMap::new();
        for term in &terms {
            if !seen.insert(term.as_str()) {
                continue;
            }
            let Some(&term_id) = self.terms.get(term) else {
                continue;
            };
            let list = &self.postings[term_id];
            if list.is_empty() {
                continue;
            }
            let frequency = list.len() as f64;
            let idf = (1.0 + (total as f64 - frequency + 0.5) / (frequency + 0.5)).ln();
            for &(doc_id, tf) in list {
                let tf = f64::from(tf);
                let length = self.lengths.get(doc_id).copied().unwrap_or(0) as f64;
                let denominator = tf + K1 * (1.0 - B + B * (length / average));
                let contribution = idf * (tf * (K1 + 1.0)) / denominator;
                *scores.entry(doc_id).or_insert(0.0) += contribution;
            }
        }
        let mut hits: Vec<Bm25Hit> = scores
            .into_iter()
            .map(|(doc_id, score)| Bm25Hit {
                key: self.keys.get(doc_id).cloned().unwrap_or_default(),
                score,
            })
            .collect();
        hits.sort_by(|left, right| {
            right
                .score
                .partial_cmp(&left.score)
                .unwrap_or(Ordering::Equal)
                .then_with(|| cmp_utf16(&left.key, &right.key))
        });
        hits.truncate(limit);
        hits
    }
}
