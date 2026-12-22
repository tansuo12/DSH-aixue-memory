// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO

//! N-API binding for DSH-DAO: exposes the Rust SQLite ledger to the
//! Node.js / Cordis DSH runtime (`NativeMemoryStore`) so the official DSH
//! packages can run in-process on the Rust engine.

#![forbid(unsafe_code)]

mod engine;
mod store;

pub use engine::NativeMemoryEngine;
pub use store::NativeMemoryStore;

use napi_derive::napi;

/// Native addon ABI identity for diagnostics.
#[napi]
pub fn dao_napi_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// Whether this addon was built with the `embedding` HTTP/TLS feature.
#[napi]
pub fn dao_napi_has_embedding() -> bool {
    cfg!(feature = "embedding")
}
