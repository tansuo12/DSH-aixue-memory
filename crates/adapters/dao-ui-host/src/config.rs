// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! UI 宿主 4 个配置键（`maxCandidates` / `maxMemories` / `maxBackfillFacets` /
//! `reviewAlertThreshold`）：正整数、构造期校验，错误消息逐字对齐 T-C02 §5。

use serde_json::Value;

use crate::constants::{
    CONFIG_KEY_MAX_BACKFILL_FACETS, CONFIG_KEY_MAX_CANDIDATES, CONFIG_KEY_MAX_MEMORIES,
    CONFIG_KEY_REVIEW_ALERT_THRESHOLD, DEFAULT_MAX_BACKFILL_FACETS, DEFAULT_MAX_CANDIDATES,
    DEFAULT_MAX_MEMORIES, DEFAULT_REVIEW_ALERT_THRESHOLD,
};

/// JavaScript `Number.MAX_SAFE_INTEGER`。
pub const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

fn validate_positive(key: &str, value: i64) -> Result<i64, String> {
    if value <= 0 || value > MAX_SAFE_INTEGER {
        return Err(format!("dao-memory-panel: {key} must be a positive integer"));
    }
    Ok(value)
}

fn parse_positive(key: &str, value: Option<&Value>) -> Result<i64, String> {
    let Some(value) = value else {
        return Err(format!("dao-memory-panel: {key} must be a positive integer"));
    };
    let number = match value {
        Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                Some(integer)
            } else if let Some(integer) = number.as_u64() {
                i64::try_from(integer).ok()
            } else {
                None
            }
        }
        _ => None,
    };
    let Some(number) = number else {
        return Err(format!("dao-memory-panel: {key} must be a positive integer"));
    };
    validate_positive(key, number)
}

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
        Self {
            max_candidates: DEFAULT_MAX_CANDIDATES,
            max_memories: DEFAULT_MAX_MEMORIES,
            max_backfill_facets: DEFAULT_MAX_BACKFILL_FACETS,
            review_alert_threshold: DEFAULT_REVIEW_ALERT_THRESHOLD,
        }
    }
}

impl UiPanelConfig {
    /// 构造并校验 4 个键（全部必须为正安全整数）。
    pub fn new(
        max_candidates: i64,
        max_memories: i64,
        max_backfill_facets: i64,
        review_alert_threshold: i64,
    ) -> Result<Self, String> {
        Ok(Self {
            max_candidates: validate_positive(CONFIG_KEY_MAX_CANDIDATES, max_candidates)?,
            max_memories: validate_positive(CONFIG_KEY_MAX_MEMORIES, max_memories)?,
            max_backfill_facets: validate_positive(CONFIG_KEY_MAX_BACKFILL_FACETS, max_backfill_facets)?,
            review_alert_threshold: validate_positive(
                CONFIG_KEY_REVIEW_ALERT_THRESHOLD,
                review_alert_threshold,
            )?,
        })
    }

    /// 从严格 JSON 对象解析（缺省键用默认值；非法值返回契约错误消息）。
    pub fn from_json(value: &Value) -> Result<Self, String> {
        let Some(object) = value.as_object() else {
            return Err("dao-memory-panel: config must be a JSON object".to_owned());
        };
        let read = |key: &str, default: i64| -> Result<i64, String> {
            match object.get(key) {
                None => Ok(default),
                Some(value) => parse_positive(key, Some(value)),
            }
        };
        Ok(Self {
            max_candidates: read(CONFIG_KEY_MAX_CANDIDATES, DEFAULT_MAX_CANDIDATES)?,
            max_memories: read(CONFIG_KEY_MAX_MEMORIES, DEFAULT_MAX_MEMORIES)?,
            max_backfill_facets: read(CONFIG_KEY_MAX_BACKFILL_FACETS, DEFAULT_MAX_BACKFILL_FACETS)?,
            review_alert_threshold: read(
                CONFIG_KEY_REVIEW_ALERT_THRESHOLD,
                DEFAULT_REVIEW_ALERT_THRESHOLD,
            )?,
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
        serde_json::json!({
            "maxCandidates": self.max_candidates,
            "maxMemories": self.max_memories,
            "maxBackfillFacets": self.max_backfill_facets,
            "reviewAlertThreshold": self.review_alert_threshold,
        })
    }
}
