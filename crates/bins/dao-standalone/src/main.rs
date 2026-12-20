// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
//! `dao-standalone` — 独立形态可执行体入口（T-I18）。

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = dao_standalone::run_cli(&args);
    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    let mut out = stdout.lock();
    let mut err = stderr.lock();
    dao_standalone::write_outcome(&outcome, &mut out, &mut err);
    ExitCode::from(outcome.exit_code)
}

#[cfg(test)]
mod tests {
    #[test]
    fn manifest_pins_toolchain_and_links_layers() {
        assert_eq!(env!("CARGO_PKG_NAME"), "dao-standalone");
        assert_eq!(env!("CARGO_PKG_RUST_VERSION"), "1.100.1");
        assert_eq!(dao_core::CRATE_NAME, "dao-core");
        assert_eq!(dao_ipc_protocol::CRATE_NAME, "dao-ipc-protocol");
    }
}
