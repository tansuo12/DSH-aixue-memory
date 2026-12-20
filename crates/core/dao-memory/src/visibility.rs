// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! facet-schema 可见性投影（读路径）。
//!
//! 语义对照 `visibility.ts`：带 `objectType` 的 revision 只有在最新 schema
//! 默认可见、位于 `default` 层且非 `sensitive` 时才进入默认投影；无
//! `objectType` 的遗留 revision 保持可见；schema 查询失败时对带类型记录
//! fail-closed。

use std::cell::RefCell;
use std::collections::HashMap;

/// 投影只消费的 facet-schema 字段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityFacetSchema {
    pub facet_id: String,
    pub visibility_layer: String,
    pub default_visible: bool,
    pub sensitivity: Option<String>,
    pub version: Option<i64>,
}

/// 投影只消费的 revision 字段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilityRevision {
    pub facet_id: String,
    pub object_type: Option<String>,
}

/// 一次 facet-schema 查询结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibilitySchemaLookup {
    pub ok: bool,
    pub value: Option<Vec<VisibilityFacetSchema>>,
}

/// 每个 facet 取最高版本 schema。
pub fn latest_facet_schemas(
    schemas: &[VisibilityFacetSchema],
) -> HashMap<String, VisibilityFacetSchema> {
    let mut latest: HashMap<String, VisibilityFacetSchema> = HashMap::new();
    for schema in schemas {
        let replace = match latest.get(&schema.facet_id) {
            None => true,
            Some(existing) => {
                schema.version.unwrap_or(0) >= existing.version.unwrap_or(0)
            }
        };
        if replace {
            latest.insert(schema.facet_id.clone(), schema.clone());
        }
    }
    latest
}

/// 判断一个 revision 是否进入默认投影。
pub fn is_default_visible_revision(
    revision: &VisibilityRevision,
    schemas: Option<&HashMap<String, VisibilityFacetSchema>>,
) -> bool {
    if revision.object_type.is_none() {
        return true;
    }
    let Some(schemas) = schemas else {
        return false;
    };
    let Some(schema) = schemas.get(&revision.facet_id) else {
        return true;
    };
    schema.default_visible
        && schema.visibility_layer == "default"
        && schema.sensitivity.as_deref() != Some("sensitive")
}

/// 缓存式默认投影谓词（按 `objectType` 缓存 schema 查询结果）。
pub struct VisibilityProjector {
    lookup: Box<dyn Fn(&str) -> VisibilitySchemaLookup>,
    cache: RefCell<HashMap<String, Option<HashMap<String, VisibilityFacetSchema>>>>,
}

impl VisibilityProjector {
    pub fn new<F>(lookup: F) -> Self
    where
        F: Fn(&str) -> VisibilitySchemaLookup + 'static,
    {
        Self {
            lookup: Box::new(lookup),
            cache: RefCell::new(HashMap::new()),
        }
    }

    pub fn project(&self, revision: &VisibilityRevision) -> bool {
        let Some(object_type) = revision.object_type.as_deref() else {
            return true;
        };
        let mut cache = self.cache.borrow_mut();
        if !cache.contains_key(object_type) {
            let listed = (self.lookup)(object_type);
            let schemas = if listed.ok {
                listed
                    .value
                    .map(|values| latest_facet_schemas(&values))
            } else {
                None
            };
            cache.insert(object_type.to_owned(), schemas);
        }
        is_default_visible_revision(revision, cache.get(object_type).and_then(Option::as_ref))
    }

    pub fn clear_cache(&self) {
        self.cache.borrow_mut().clear();
    }
}

/// 为查询创建缓存式投影器。
pub fn create_visibility_projector<F>(lookup: F) -> VisibilityProjector
where
    F: Fn(&str) -> VisibilitySchemaLookup + 'static,
{
    VisibilityProjector::new(lookup)
}

/// 显式探针（`dao_memory_get`）使用的可见性元数据后缀。
pub fn visibility_suffix(
    revision: &VisibilityRevision,
    lookup: &dyn Fn(&str) -> VisibilitySchemaLookup,
) -> String {
    let Some(object_type) = revision.object_type.as_deref() else {
        return String::new();
    };
    let listed = lookup(object_type);
    if !listed.ok {
        return String::new();
    }
    let Some(values) = listed.value else {
        return String::new();
    };
    let latest = latest_facet_schemas(&values);
    let Some(schema) = latest.get(&revision.facet_id) else {
        return String::new();
    };
    let sensitivity = schema.sensitivity.as_deref().unwrap_or("internal");
    format!(
        " sensitivity={sensitivity} visibility={} defaultVisible={}",
        schema.visibility_layer, schema.default_visible
    )
}
