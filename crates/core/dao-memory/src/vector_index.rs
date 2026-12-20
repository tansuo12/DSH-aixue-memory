// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! 精确向量索引（版本 2）：一个 JSON 文件只属于一个向量空间（模型 + 维度）。
//!
//! 语义对照 `vector-index.ts` 与 `vector-index-file.ts`：
//! - 文件头 `version: 2`、`model`、`dimensions: number|null`、`entries[]`；
//! - `scopeKey` 是同一文件内的分区键，不是独立向量空间；
//! - 不同模型或维度的文件不被读取，下次写入替换为新空间；
//! - 兼容读取旧 v1（逐条带 `model`/`dimensions` 的条目布局），下次写入升级为 v2；
//! - 损坏/未知版本/非法条目按空或跳过处理，不重写原文件。

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use dao_core::ledger::Scope;
use serde_json::Value;

/// 索引当前写入的文件版本。
pub const VECTOR_INDEX_VERSION: u32 = 2;
/// 旧版布局版本（只读兼容）。
pub const LEGACY_VECTOR_INDEX_VERSION: u32 = 1;

/// 保持插入顺序的键值存储；删除只摘除映射，过期顺序项在迭代/淘汰时跳过。
#[derive(Debug, Clone)]
pub(crate) struct OrderedStore<T> {
    map: HashMap<String, (u64, T)>,
    order: VecDeque<(u64, String)>,
    next_generation: u64,
}

impl<T> Default for OrderedStore<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> OrderedStore<T> {
    pub(crate) fn new() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            next_generation: 0,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.map.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub(crate) fn get(&self, key: &str) -> Option<&T> {
        self.map.get(key).map(|(_, value)| value)
    }

    /// 插入或更新；已存在的键保持原有插入位置（对应 JS `Map.set`）。
    pub(crate) fn set_keep_order(&mut self, key: String, value: T) {
        if let Some((_, existing)) = self.map.get_mut(&key) {
            *existing = value;
            return;
        }
        self.next_generation += 1;
        let generation = self.next_generation;
        self.order.push_back((generation, key.clone()));
        self.map.insert(key, (generation, value));
    }

    /// 插入或更新并把键移到最新位置（对应先 `delete` 再 `set`）。
    pub(crate) fn set_move_back(&mut self, key: String, value: T) {
        self.map.remove(&key);
        self.next_generation += 1;
        let generation = self.next_generation;
        self.order.push_back((generation, key.clone()));
        self.map.insert(key, (generation, value));
    }

    pub(crate) fn remove(&mut self, key: &str) -> Option<T> {
        self.map.remove(key).map(|(_, value)| value)
    }

    /// 删除最旧的仍有效的条目。
    pub(crate) fn pop_oldest(&mut self) -> Option<T> {
        loop {
            let (generation, key) = self.order.pop_front()?;
            if self
                .map
                .get(&key)
                .is_some_and(|(current, _)| *current == generation)
            {
                return self.map.remove(&key).map(|(_, value)| value);
            }
        }
    }

    /// 按插入顺序迭代当前有效条目。
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &T)> + '_ {
        self.order.iter().filter_map(move |(generation, key)| {
            self.map
                .get(key)
                .and_then(|(current, value)| (*current == *generation).then_some((key.as_str(), value)))
        })
    }
}

/// 绑定 scope 的文件内分区键：`JSON.stringify([tenantId, workspaceId, ownerId])`。
pub fn scope_key(scope: &Scope) -> String {
    serde_json::to_string(&[
        scope.tenant_id.as_str(),
        scope.workspace_id.as_str(),
        scope.owner_id.as_str(),
    ])
    .unwrap_or_else(|_| "[]".to_owned())
}

/// 余弦相似度；空/长度不一致/非有限/零向量返回 0。
pub fn cosine_similarity(left: &[f64], right: &[f64]) -> f64 {
    if left.is_empty() || left.len() != right.len() {
        return 0.0;
    }
    let mut dot = 0.0;
    let mut left_norm = 0.0;
    let mut right_norm = 0.0;
    for (a, b) in left.iter().zip(right.iter()) {
        if !a.is_finite() || !b.is_finite() {
            return 0.0;
        }
        dot += a * b;
        left_norm += a * a;
        right_norm += b * b;
    }
    if left_norm == 0.0 || right_norm == 0.0 {
        0.0
    } else {
        dot / (left_norm.sqrt() * right_norm.sqrt())
    }
}

/// 向量是否为非空有限数值列表。
pub(crate) fn valid_vector(vector: &[f64]) -> bool {
    !vector.is_empty() && vector.iter().all(|value| value.is_finite())
}

fn valid_vector_value(value: &Value) -> Option<Vec<f64>> {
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

/// 读取并解析向量 JSON 文件；缺失、不可读或非法 JSON 返回 `None`。
pub(crate) fn read_vector_json_file(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// 判断文件头是否声明了给定的向量空间（模型 + 维度；`None` 匹配显式 `null`）。
pub(crate) fn matches_vector_space(record: &Value, model: &str, dimensions: Option<usize>) -> bool {
    let Some(object) = record.as_object() else {
        return false;
    };
    if object.get("model").and_then(Value::as_str) != Some(model) {
        return false;
    }
    match object.get("dimensions") {
        Some(Value::Null) => dimensions.is_none(),
        Some(Value::Number(number)) => match (number.as_f64(), dimensions) {
            (Some(declared), Some(expected)) => declared == expected as f64,
            _ => false,
        },
        _ => false,
    }
}

pub(crate) fn version_is(record: &Value, version: f64) -> bool {
    record
        .as_object()
        .and_then(|object| object.get("version"))
        .and_then(Value::as_f64)
        == Some(version)
}

pub(crate) fn write_vector_file(path: &Path, contents: &str) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, contents)
}

pub(crate) fn json_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_owned())
}

pub(crate) fn vector_json(vector: &[f64]) -> String {
    serde_json::to_string(vector).unwrap_or_else(|_| "[]".to_owned())
}

/// 文件内一条修订向量。
#[derive(Debug, Clone, PartialEq)]
pub struct VectorEntry {
    pub scope_key: String,
    pub memory_id: String,
    pub revision_id: String,
    pub vector: Vec<f64>,
}

/// 一次精确余弦搜索的命中。
#[derive(Debug, Clone, PartialEq)]
pub struct VectorIndexHit {
    pub memory_id: String,
    pub revision_id: String,
    pub score: f64,
}

/// 单向量空间的精确向量索引。
#[derive(Debug, Clone)]
pub struct VectorIndex {
    path: PathBuf,
    model: String,
    dimensions: Option<usize>,
    entries: OrderedStore<VectorEntry>,
}

impl VectorIndex {
    /// 创建索引；只有文件头匹配本空间时才加载。
    pub fn new(path: impl Into<PathBuf>, model: impl Into<String>, dimensions: Option<usize>) -> Self {
        let path = path.into();
        let model = model.into();
        let entries = load_vector_index(&path, &model, dimensions);
        Self {
            path,
            model,
            dimensions,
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

    pub fn size(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 读取一条修订向量。
    pub fn get(&self, scope: &Scope, revision_id: &str) -> Option<&[f64]> {
        let key = format!("{}\u{0000}{revision_id}", scope_key(scope));
        self.entries.get(&key).map(|entry| entry.vector.as_slice())
    }

    /// 写入或替换一条向量并持久化；非法或维度不符的向量被忽略并返回 `false`。
    pub fn put(&mut self, scope: &Scope, memory_id: &str, revision_id: &str, vector: &[f64]) -> bool {
        if !valid_vector(vector) {
            return false;
        }
        if let Some(dimensions) = self.dimensions
            && vector.len() != dimensions
        {
            return false;
        }
        let scope_key = scope_key(scope);
        let key = format!("{scope_key}\u{0000}{revision_id}");
        self.entries.set_keep_order(
            key,
            VectorEntry {
                scope_key,
                memory_id: memory_id.to_owned(),
                revision_id: revision_id.to_owned(),
                vector: vector.to_vec(),
            },
        );
        let _ = self.save();
        true
    }

    /// 在同一 scope 与向量长度内做精确余弦搜索，按分数降序返回。
    pub fn search(&self, scope: &Scope, query: &[f64], limit: i64) -> Vec<VectorIndexHit> {
        if !valid_vector(query) || limit < 1 {
            return Vec::new();
        }
        let scoped = scope_key(scope);
        let mut hits: Vec<VectorIndexHit> = Vec::new();
        for (_, entry) in self.entries.iter() {
            if entry.scope_key != scoped || entry.vector.len() != query.len() {
                continue;
            }
            hits.push(VectorIndexHit {
                memory_id: entry.memory_id.clone(),
                revision_id: entry.revision_id.clone(),
                score: cosine_similarity(query, &entry.vector),
            });
        }
        hits.sort_by(|left, right| right.score.total_cmp(&left.score));
        hits.truncate(limit as usize);
        hits
    }

    /// 删除一个 memory 在该 scope 下的全部向量并持久化。
    pub fn remove_memory(&mut self, scope: &Scope, memory_id: &str) -> usize {
        let scoped = scope_key(scope);
        let keys: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.scope_key == scoped && entry.memory_id == memory_id)
            .map(|(key, _)| key.to_owned())
            .collect();
        let mut removed = 0usize;
        for key in keys {
            if self.entries.remove(&key).is_some() {
                removed += 1;
            }
        }
        if removed > 0 {
            let _ = self.save();
        }
        removed
    }

    /// 清空所有向量并持久化空空间文件。
    pub fn clear(&mut self) {
        self.entries = OrderedStore::new();
        let _ = self.save();
    }

    fn save(&self) -> io::Result<()> {
        let mut out = String::from("{\"version\":2,\"model\":");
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
            out.push_str(",\"memoryId\":");
            out.push_str(&json_string(&entry.memory_id));
            out.push_str(",\"revisionId\":");
            out.push_str(&json_string(&entry.revision_id));
            out.push_str(",\"vector\":");
            out.push_str(&vector_json(&entry.vector));
            out.push('}');
        }
        out.push_str("]}");
        write_vector_file(&self.path, &out)
    }
}

fn load_vector_index(path: &Path, model: &str, dimensions: Option<usize>) -> OrderedStore<VectorEntry> {
    let mut entries = OrderedStore::new();
    let Some(raw) = read_vector_json_file(path) else {
        return entries;
    };
    if raw.as_object().is_none() {
        return entries;
    }
    if version_is(&raw, f64::from(VECTOR_INDEX_VERSION)) {
        if matches_vector_space(&raw, model, dimensions) {
            load_vector_entries(&raw, &mut entries, false, model, dimensions);
        }
    } else if version_is(&raw, f64::from(LEGACY_VECTOR_INDEX_VERSION)) {
        load_vector_entries(&raw, &mut entries, true, model, dimensions);
    }
    entries
}

fn load_vector_entries(
    record: &Value,
    entries: &mut OrderedStore<VectorEntry>,
    require_entry_model: bool,
    model: &str,
    dimensions: Option<usize>,
) {
    let Some(items) = record.get("entries").and_then(Value::as_array) else {
        return;
    };
    for item in items {
        let Some(object) = item.as_object() else {
            continue;
        };
        let Some(scope_key) = object.get("scopeKey").and_then(Value::as_str) else {
            continue;
        };
        let Some(memory_id) = object.get("memoryId").and_then(Value::as_str) else {
            continue;
        };
        let Some(revision_id) = object.get("revisionId").and_then(Value::as_str) else {
            continue;
        };
        if require_entry_model && object.get("model").and_then(Value::as_str) != Some(model) {
            continue;
        }
        let Some(vector) = object.get("vector").and_then(valid_vector_value) else {
            continue;
        };
        if let Some(expected) = dimensions
            && vector.len() != expected
        {
            continue;
        }
        let key = format!("{scope_key}\u{0000}{revision_id}");
        entries.set_keep_order(
            key,
            VectorEntry {
                scope_key: scope_key.to_owned(),
                memory_id: memory_id.to_owned(),
                revision_id: revision_id.to_owned(),
                vector,
            },
        );
    }
}
