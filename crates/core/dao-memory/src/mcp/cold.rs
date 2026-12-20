// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! Memory-only cold index adapter for the MCP transport.
//!
//! 语义对照 `dao-memory-mcp/src/index.ts` 的 `coldIndexSearch`：MCP profile
//! 没有 Session，冷索引只查 `docTypes: ['memory']` 并再次过滤
//! `docType === 'memory'`，绝不投影 Session 证据；未挂载冷插件时返回空结果。

use dao_core::cold::{ColdDocType, ColdSearchRequest, ColdSearchResult};

use crate::tool_handlers::ColdIndexSearch;

/// Wraps an optional cold index; enforces memory-only queries and results.
pub struct MemoryOnlyColdIndex {
    inner: Option<Box<dyn ColdIndexSearch>>,
}

impl MemoryOnlyColdIndex {
    /// Wrap an optional cold index; `None` answers an empty result.
    pub fn new(inner: Option<Box<dyn ColdIndexSearch>>) -> Self {
        Self { inner }
    }

    /// Whether a cold index backend is mounted.
    pub fn has_inner(&self) -> bool {
        self.inner.is_some()
    }
}

impl ColdIndexSearch for MemoryOnlyColdIndex {
    fn search(&mut self, request: &ColdSearchRequest) -> Result<ColdSearchResult, String> {
        let Some(inner) = self.inner.as_deref_mut() else {
            return Ok(ColdSearchResult {
                hits: Vec::new(),
                generation: 0,
                total: 0,
                took_ms: 0,
            });
        };
        let mut bounded = request.clone();
        bounded.doc_types = Some(vec![ColdDocType::Memory]);
        let mut result = inner.search(&bounded)?;
        result
            .hits
            .retain(|hit| hit.doc_type == ColdDocType::Memory);
        Ok(result)
    }
}
