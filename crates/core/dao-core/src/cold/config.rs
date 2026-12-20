// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness reference code; upstream Copyright (c) 2026 DeepSeek.
// See NOTICE, licenses/DSH-MIT.txt and licenses/DSH-BSD-3-Clause.txt.
//! Cold retrieval configuration defaults and validation
//! (`dao-memory-cold/src/index.ts` Config schema, contract-baseline §5.3).

use serde_json::Value;

/// Default cap on resident cold documents.
pub const DEFAULT_MAX_DOCS: i64 = 100_000;
/// Default reconcile page size.
pub const DEFAULT_RECONCILE_BATCH: i64 = 500;
/// Default review queue limit.
pub const DEFAULT_QUEUE_LIMIT: i64 = 1_000;

/// Configured open policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ColdOpenAt {
    /// Open while the host loads; a failure lands in `status.lastError`.
    Startup,
    /// Open on the first search or maintain call (the default).
    #[default]
    FirstSearch,
    /// Disable search, maintenance and the review queue.
    Never,
}

impl ColdOpenAt {
    /// Parse the wire string.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "startup" => Some(Self::Startup),
            "first-search" => Some(Self::FirstSearch),
            "never" => Some(Self::Never),
            _ => None,
        }
    }

    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::FirstSearch => "first-search",
            Self::Never => "never",
        }
    }
}

/// Whether hits expand across one relation hop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RelationExpansion {
    /// No relation expansion (the default).
    #[default]
    Off,
    /// Add up to five neighbours at half score without recursion.
    OneHop,
}

impl RelationExpansion {
    /// Parse the wire string.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "off" => Some(Self::Off),
            "one-hop" => Some(Self::OneHop),
            _ => None,
        }
    }

    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::OneHop => "one-hop",
        }
    }
}

/// Deployment configuration for cold retrieval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColdConfig {
    pub path: String,
    pub open_at: ColdOpenAt,
    pub max_docs: i64,
    pub reconcile_batch: i64,
    pub queue_limit: i64,
    pub relation_expansion: RelationExpansion,
}

impl ColdConfig {
    /// Construct a config with the documented defaults for every optional field.
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            open_at: ColdOpenAt::FirstSearch,
            max_docs: DEFAULT_MAX_DOCS,
            reconcile_batch: DEFAULT_RECONCILE_BATCH,
            queue_limit: DEFAULT_QUEUE_LIMIT,
            relation_expansion: RelationExpansion::Off,
        }
    }

    fn parse_positive(object: &serde_json::Map<String, Value>, key: &str, default: i64) -> Result<i64, String> {
        match object.get(key) {
            None => Ok(default),
            Some(value) => {
                let parsed = if let Some(int) = value.as_i64() {
                    int
                } else if let Some(float) = value.as_f64() {
                    if !float.is_finite() || float.fract() != 0.0 {
                        return Err(format!("cold config field '{key}' must be an integer"));
                    }
                    if float < i64::MIN as f64 || float > i64::MAX as f64 {
                        return Err(format!("cold config field '{key}' is out of range"));
                    }
                    float as i64
                } else {
                    return Err(format!("cold config field '{key}' must be an integer"));
                };
                if parsed < 1 {
                    return Err(format!("cold config field '{key}' must be >= 1"));
                }
                Ok(parsed)
            }
        }
    }

    /// Parse and validate one configuration object against the TS schema.
    pub fn from_json(raw: &Value) -> Result<Self, String> {
        let object = raw
            .as_object()
            .ok_or_else(|| "cold config must be an object".to_owned())?;
        let path = match object.get("path") {
            Some(Value::String(path)) => path.clone(),
            Some(_) => return Err("cold config field 'path' must be a string".to_owned()),
            None => return Err("cold config field 'path' is required".to_owned()),
        };
        let open_at = match object.get("openAt") {
            None => ColdOpenAt::FirstSearch,
            Some(Value::String(value)) => ColdOpenAt::parse(value)
                .ok_or_else(|| "cold config field 'openAt' is invalid".to_owned())?,
            Some(_) => return Err("cold config field 'openAt' must be a string".to_owned()),
        };
        let relation_expansion = match object.get("relationExpansion") {
            None => RelationExpansion::Off,
            Some(Value::String(value)) => RelationExpansion::parse(value)
                .ok_or_else(|| "cold config field 'relationExpansion' is invalid".to_owned())?,
            Some(_) => return Err("cold config field 'relationExpansion' must be a string".to_owned()),
        };
        Ok(Self {
            path,
            open_at,
            max_docs: Self::parse_positive(object, "maxDocs", DEFAULT_MAX_DOCS)?,
            reconcile_batch: Self::parse_positive(
                object,
                "reconcileBatch",
                DEFAULT_RECONCILE_BATCH,
            )?,
            queue_limit: Self::parse_positive(object, "queueLimit", DEFAULT_QUEUE_LIMIT)?,
            relation_expansion,
        })
    }

    /// Validate this config (mirrors `from_json(to_json())`).
    pub fn validate(&self) -> Result<(), String> {
        if self.max_docs < 1 {
            return Err("cold config field 'maxDocs' must be >= 1".to_owned());
        }
        if self.reconcile_batch < 1 {
            return Err("cold config field 'reconcileBatch' must be >= 1".to_owned());
        }
        if self.queue_limit < 1 {
            return Err("cold config field 'queueLimit' must be >= 1".to_owned());
        }
        Ok(())
    }
}
