// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! UI 宿主 4 个配置键（`maxCandidates` / `maxMemories` / `maxBackfillFacets` /
//! `reviewAlertThreshold`）：默认值与正整数校验单一来源于 `dao-config`
//! 公开字段 schema（`CLIENT_UI_DAO_MEMORY_FIELDS`，默认值唯一权威为 T-C01 §5.5）；
//! 未知键按仓库严格配置口径拒绝，构造期错误消息逐字对齐 T-C02 §5。

use dao_config::error::ConfigErrorCode;
use dao_config::plugins::CLIENT_UI_DAO_MEMORY_FIELDS;
use dao_config::schema::validate_object;
use serde_json::{Map, Value, json};

use crate::constants::{
    CONFIG_KEY_MAX_BACKFILL_FACETS, CONFIG_KEY_MAX_CANDIDATES, CONFIG_KEY_MAX_MEMORIES,
    CONFIG_KEY_REVIEW_ALERT_THRESHOLD,
};

const CONFIG_BASE_PATH: &str = "client-ui-dao-memory";

/// 已校验的 4 个 UI 宿主配置键。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiPanelConfig {
    max_candidates: i64,
    max_memories: i64,
    max_backfill_facets: i64,
    review_alert_threshold: i64,
}

impl Default for UiPanelConfig {
    fn default() -> Self {
        Self::from_json(&Value::Object(Map::new())).expect("dao-config UI defaults are valid")
    }
}

impl UiPanelConfig {
    /// 构造并校验 4 个键（全部必须为正安全整数；校验规则复用 `dao-config` schema）。
    pub fn new(
        max_candidates: i64,
        max_memories: i64,
        max_backfill_facets: i64,
        review_alert_threshold: i64,
    ) -> Result<Self, String> {
        Self::from_json(&json!({
            CONFIG_KEY_MAX_CANDIDATES: max_candidates,
            CONFIG_KEY_MAX_MEMORIES: max_memories,
            CONFIG_KEY_MAX_BACKFILL_FACETS: max_backfill_facets,
            CONFIG_KEY_REVIEW_ALERT_THRESHOLD: review_alert_threshold,
        }))
    }

    /// 从严格 JSON 对象解析（缺省键使用 `dao-config` schema 默认值；未知键拒绝）。
    pub fn from_json(value: &Value) -> Result<Self, String> {
        let mut issues = Vec::new();
        let resolved = validate_object(
            CLIENT_UI_DAO_MEMORY_FIELDS,
            &[],
            value,
            CONFIG_BASE_PATH,
            &mut issues,
        );
        if let Some(issue) = issues.first() {
            let key = issue
                .path
                .rsplit('.')
                .next()
                .unwrap_or(issue.path.as_str());
            if issue.code == ConfigErrorCode::ConfigFieldUnknown {
                return Err(format!(
                    "dao-memory-panel: {key} is not a supported configuration key"
                ));
            }
            if issue.path == CONFIG_BASE_PATH {
                return Err("dao-memory-panel: config must be a JSON object".to_owned());
            }
            return Err(format!(
                "dao-memory-panel: {key} must be a positive integer"
            ));
        }
        let read = |key: &str| -> Result<i64, String> {
            resolved
                .get(key)
                .and_then(Value::as_i64)
                .ok_or_else(|| format!("dao-memory-panel: {key} must be a positive integer"))
        };
        Ok(Self {
            max_candidates: read(CONFIG_KEY_MAX_CANDIDATES)?,
            max_memories: read(CONFIG_KEY_MAX_MEMORIES)?,
            max_backfill_facets: read(CONFIG_KEY_MAX_BACKFILL_FACETS)?,
            review_alert_threshold: read(CONFIG_KEY_REVIEW_ALERT_THRESHOLD)?,
        })
    }

    pub fn max_candidates(&self) -> i64 {
        self.max_candidates
    }

    pub fn max_memories(&self) -> i64 {
        self.max_memories
    }

    pub fn max_backfill_facets(&self) -> i64 {
        self.max_backfill_facets
    }

    pub fn review_alert_threshold(&self) -> i64 {
        self.review_alert_threshold
    }

    /// 4 个键的 camelCase JSON 视图（默认值/上限核对用）。
    pub fn to_json(&self) -> Value {
        json!({
            "maxCandidates": self.max_candidates,
            "maxMemories": self.max_memories,
            "maxBackfillFacets": self.max_backfill_facets,
            "reviewAlertThreshold": self.review_alert_threshold,
        })
    }
}
