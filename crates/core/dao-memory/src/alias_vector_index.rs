// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 别名向量缓存（版本 1）：持久化 facet 别名文本的向量，跨重启复用。
//!
//! 语义对照 `alias-vector-index.ts`：
//! - 文件头 `version: 1`、`model`、`dimensions: number|null`、`entries[]`；
//! - 与修订向量索引相同，一个文件只属于一个向量空间；
//! - 键为 `scope + normalized alias`（分区在文件内），容量默认 20000，最旧优先淘汰；
//! - 写入失败不破坏常驻缓存；损坏/外部空间/未知版本按空缓存处理，不重写原文件。

use std::io::Result as IoResult;
use std::path::{Path, PathBuf};

use dao_core::ledger::{Scope, normalize_alias_text};

use crate::alias::AliasVectorCache;
use crate::vector_index::{
    OrderedStore, json_string, matches_vector_space, read_vector_json_file, scope_key,
    valid_vector, vector_json, version_is, write_vector_file,
};

/// 别名向量文件版本。
pub const ALIAS_VECTOR_INDEX_VERSION: u32 = 1;
/// 别名向量缓存默认容量。
pub const DEFAULT_ALIAS_VECTOR_CAPACITY: usize = 20_000;

/// 缓存内的一条别名向量。
#[derive(Debug, Clone, PartialEq)]
pub struct AliasVectorEntry {
    pub scope_key: String,
    pub alias_text: String,
    pub vector: Vec<f64>,
}

/// 单向量空间的别名向量缓存。
#[derive(Debug, Clone)]
pub struct AliasVectorIndex {
    path: PathBuf,
    model: String,
    dimensions: Option<usize>,
    capacity: usize,
    entries: OrderedStore<AliasVectorEntry>,
}

impl AliasVectorIndex {
    /// 创建缓存；容量使用默认 20000。
    pub fn new(path: impl Into<PathBuf>, model: impl Into<String>, dimensions: Option<usize>) -> Self {
        Self::with_capacity(path, model, dimensions, DEFAULT_ALIAS_VECTOR_CAPACITY)
    }

    /// 创建缓存并指定容量（最小 1）。
    pub fn with_capacity(
        path: impl Into<PathBuf>,
        model: impl Into<String>,
        dimensions: Option<usize>,
        capacity: usize,
    ) -> Self {
        let path = path.into();
        let model = model.into();
        let entries = load_alias_index(&path, &model, dimensions);
        Self {
            path,
            model,
            dimensions,
            capacity: capacity.max(1),
            entries,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub fn dimensions(&self) -> Option<usize> {
        self.dimensions
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn size(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 读取一条别名向量。
    pub fn get(&self, scope: &Scope, alias_text: &str) -> Option<&[f64]> {
        let key = alias_key(&scope_key(scope), alias_text);
        self.entries.get(&key).map(|entry| entry.vector.as_slice())
    }

    /// 缓存一条别名向量并持久化；非法或维度不符的向量被忽略并返回 `false`。
    ///
    /// 同键覆盖会把它移到最新位置；超过容量时从最旧条目开始淘汰。
    pub fn put(&mut self, scope: &Scope, alias_text: &str, vector: &[f64]) -> bool {
        if !valid_vector(vector) {
            return false;
        }
        if let Some(dimensions) = self.dimensions
            && vector.len() != dimensions
        {
            return false;
        }
        let scope_key = scope_key(scope);
        let key = alias_key(&scope_key, alias_text);
        self.entries.set_move_back(
            key,
            AliasVectorEntry {
                scope_key,
                alias_text: alias_text.to_owned(),
                vector: vector.to_vec(),
            },
        );
        while self.entries.len() > self.capacity {
            if self.entries.pop_oldest().is_none() {
                break;
            }
        }
        let _ = self.save();
        true
    }

    /// 删除一条别名向量并持久化；返回原先是否存在。
    pub fn remove(&mut self, scope: &Scope, alias_text: &str) -> bool {
        let key = alias_key(&scope_key(scope), alias_text);
        let removed = self.entries.remove(&key).is_some();
        if removed {
            let _ = self.save();
        }
        removed
    }

    /// 清空缓存并持久化空空间文件。
    pub fn clear(&mut self) {
        self.entries = OrderedStore::new();
        let _ = self.save();
    }

    fn save(&self) -> IoResult<()> {
        let mut out = String::from("{\"version\":1,\"model\":");
        out.push_str(&json_string(&self.model));
        out.push_str(",\"dimensions\":");
        match self.dimensions {
            Some(dimensions) => out.push_str(&dimensions.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"entries\":[");
        let mut first = true;
        for (_, entry) in self.entries.iter() {
            if !first {
                out.push(',');
            }
            first = false;
            out.push_str("{\"scopeKey\":");
            out.push_str(&json_string(&entry.scope_key));
            out.push_str(",\"aliasText\":");
            out.push_str(&json_string(&entry.alias_text));
            out.push_str(",\"vector\":");
            out.push_str(&vector_json(&entry.vector));
            out.push('}');
        }
        out.push_str("]}");
        write_vector_file(&self.path, &out)
    }
}

fn alias_key(scope_key: &str, alias_text: &str) -> String {
    format!("{scope_key}\u{0000}{alias_text}")
}

fn load_alias_index(
    path: &Path,
    model: &str,
    dimensions: Option<usize>,
) -> OrderedStore<AliasVectorEntry> {
    let mut entries = OrderedStore::new();
    let Some(raw) = read_vector_json_file(path) else {
        return entries;
    };
    if raw.as_object().is_none() {
        return entries;
    }
    if !version_is(&raw, f64::from(ALIAS_VECTOR_INDEX_VERSION)) {
        return entries;
    }
    if !matches_vector_space(&raw, model, dimensions) {
        return entries;
    }
    let Some(items) = raw.get("entries").and_then(|value| value.as_array()) else {
        return entries;
    };
    for item in items {
        let Some(object) = item.as_object() else {
            continue;
        };
        let Some(scope_key) = object.get("scopeKey").and_then(|value| value.as_str()) else {
            continue;
        };
        let Some(alias_text) = object.get("aliasText").and_then(|value| value.as_str()) else {
            continue;
        };
        let Some(vector) = object.get("vector").and_then(valid_vector_value) else {
            continue;
        };
        if let Some(expected) = dimensions
            && vector.len() != expected
        {
            continue;
        }
        let key = alias_key(scope_key, alias_text);
        entries.set_keep_order(
            key,
            AliasVectorEntry {
                scope_key: scope_key.to_owned(),
                alias_text: alias_text.to_owned(),
                vector,
            },
        );
    }
    entries
}

fn valid_vector_value(value: &serde_json::Value) -> Option<Vec<f64>> {
    let items = value.as_array()?;
    if items.is_empty() {
        return None;
    }
    let mut vector = Vec::with_capacity(items.len());
    for item in items {
        let number = item.as_f64()?;
        if !number.is_finite() {
            return None;
        }
        vector.push(number);
    }
    Some(vector)
}

/// 与 T-I14 别名向量接口对接：scope 由调用方传入，别名文本由调用点归一化。
impl AliasVectorCache for AliasVectorIndex {
    fn get(&self, scope: &Scope, alias_text: &str) -> Option<Vec<f64>> {
        AliasVectorIndex::get(self, scope, alias_text).map(<[f64]>::to_vec)
    }

    fn put(&mut self, scope: &Scope, alias_text: &str, vector: &[f64]) {
        AliasVectorIndex::put(self, scope, alias_text, vector);
    }

    fn remove(&mut self, scope: &Scope, alias_text: &str) -> bool {
        AliasVectorIndex::remove(self, scope, alias_text)
    }
}

/// 为 T-I23 语义通道提供按 scope 绑定的别名向量回调适配。
///
/// TS 参照在构造语义通道时把 `AliasVectorIndex` 与固定 scope 绑定；
/// Rust 侧用本适配器把同一语义接到 [`AliasVectorIndex`]。
pub struct ScopedAliasVectorCache {
    index: std::rc::Rc<std::cell::RefCell<AliasVectorIndex>>,
    scope: Scope,
}

impl ScopedAliasVectorCache {
    pub fn new(
        index: std::rc::Rc<std::cell::RefCell<AliasVectorIndex>>,
        scope: Scope,
    ) -> Self {
        Self { index, scope }
    }

    pub fn index(&self) -> &std::rc::Rc<std::cell::RefCell<AliasVectorIndex>> {
        &self.index
    }

    pub fn scope(&self) -> &Scope {
        &self.scope
    }
}

impl crate::wake_semantic::DurableAliasVectors for ScopedAliasVectorCache {
    fn get(&self, text: &str) -> Option<Vec<f64>> {
        let normalized = normalize_alias_text(text);
        self.index
            .borrow()
            .get(&self.scope, &normalized)
            .map(<[f64]>::to_vec)
    }

    fn put(&self, text: &str, vector: &[f64]) {
        let normalized = normalize_alias_text(text);
        self.index
            .borrow_mut()
            .put(&self.scope, &normalized, vector);
    }
}
