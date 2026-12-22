// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! N-API `NativeMemoryEngine`: direct access to the Rust memory assembly
//! (SQLite ledger + cold index + shared 12-tool registry) without the Node
//! orchestration layer. The DSH plugin uses the `NativeMemoryStore` provider
//! for full Node-parity behaviour; this facade exposes the Rust engine itself
//! to Node callers and tests through the same N-API addon.

use dao_memory::assembly::{
    AssembledRuntime, AssemblyProfile, PathOverrides, load_and_assemble_with,
};
use dao_memory::tools::ToolSession;
use napi::bindgen_prelude::*;
use napi_derive::napi;
use serde_json::{Value, json};

#[napi]
pub struct NativeMemoryEngine {
    runtime: Option<AssembledRuntime>,
}

fn error_value(code: &str, detail: &str, violations: &[&str]) -> Value {
    let mut object = serde_json::Map::new();
    object.insert("ok".to_owned(), Value::Bool(false));
    object.insert("code".to_owned(), Value::String(code.to_owned()));
    object.insert("message".to_owned(), Value::String(detail.to_owned()));
    if !violations.is_empty() {
        object.insert(
            "violations".to_owned(),
            Value::Array(violations.iter().map(|item| Value::String((*item).to_owned())).collect()),
        );
    }
    Value::Object(object)
}

#[napi]
impl NativeMemoryEngine {
    /// Open the strict JSON config, assemble the Rust memory runtime and hold
    /// the ledger writer lock until `close()` or garbage collection.
    #[napi(constructor)]
    pub fn new(
        config_path: String,
        ledger_path: Option<String>,
        cold_path: Option<String>,
    ) -> Result<Self> {
        let mut overrides = PathOverrides::default();
        overrides.config = Some(std::path::PathBuf::from(config_path));
        if let Some(path) = ledger_path.filter(|value| !value.is_empty()) {
            overrides.ledger = Some(std::path::PathBuf::from(path));
        }
        if let Some(path) = cold_path.filter(|value| !value.is_empty()) {
            overrides.cold = Some(std::path::PathBuf::from(path));
        }
        let lookup = |key: &str| std::env::var(key).ok();
        let runtime = load_and_assemble_with(&lookup, AssemblyProfile::Standalone, &overrides)
            .map_err(|error| Error::from_reason(format!("dao-napi engine: {error}")))?;
        Ok(Self {
            runtime: Some(runtime),
        })
    }

    /// Release the ledger lock and drop the runtime.
    #[napi]
    pub fn close(&mut self) -> bool {
        self.runtime.take().is_some()
    }

    #[napi]
    pub fn is_open(&self) -> bool {
        self.runtime.is_some()
    }

    /// Safe runtime summary (no paths, credentials or memory bodies).
    #[napi]
    pub fn summary(&self) -> Result<Value> {
        let Some(runtime) = self.runtime.as_ref() else {
            return Ok(error_value("MEMORY_DISABLED", "engine is closed", &[]));
        };
        Ok(runtime.summary())
    }

    /// JSON Schemas of the currently exposed Rust tools.
    #[napi]
    pub fn tools_list(&self) -> Result<Value> {
        let Some(runtime) = self.runtime.as_ref() else {
            return Ok(error_value("MEMORY_DISABLED", "engine is closed", &[]));
        };
        Ok(json!({
            "ok": true,
            "value": runtime.registry.exposed_tool_schemas(),
        }))
    }

    /// Call one Rust tool through the shared T-I24 registry.
    #[napi]
    pub fn call_tool(
        &mut self,
        name: String,
        args: Value,
        session_id: Option<String>,
        stage: Option<String>,
    ) -> Result<Value> {
        let Some(runtime) = self.runtime.as_mut() else {
            return Ok(error_value("MEMORY_DISABLED", "engine is closed", &[]));
        };
        let session = ToolSession::new(session_id.as_deref(), stage.as_deref());
        match runtime.registry.invoke_rendered(&name, &args, &session) {
            Ok(value) => Ok(json!({ "ok": true, "value": value })),
            Err(error) => {
                let violations: Vec<&str> = error
                    .violations()
                    .iter()
                    .map(|violation| violation.as_str())
                    .collect();
                Ok(error_value(error.code_str(), error.detail(), &violations))
            }
        }
    }
}
