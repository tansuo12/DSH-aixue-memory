#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
set -euo pipefail

# Local/CI verification entry point.
# Requires: Rust 1.100.1 (rust-toolchain.toml), Node 24.x, Python 3.11+,
# bash, cargo-deny 0.22.3 and cargo-audit 0.23.0 (for the release gates).
# Not covered here: the private-DSH integration tests (need DSH_DAO_NODE_PACKAGES /
# DSH_REPO and official DSH packages), Playwright E2E, and network-dependent audits.

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

export PATH="$HOME/.cargo/bin:$PATH"

PYTHON="${PYTHON:-}"
if [ -z "$PYTHON" ]; then
  if command -v python3 >/dev/null 2>&1 && python3 -c 'import sys' >/dev/null 2>&1; then
    PYTHON=python3
  elif command -v python >/dev/null 2>&1 && python -c 'import sys' >/dev/null 2>&1; then
    PYTHON=python
  else
    echo "python3/python 3.11+ is required" >&2
    exit 1
  fi
fi

NODE="${NODE:-node}"
if ! command -v "$NODE" >/dev/null 2>&1; then
  echo "Node 24.x is required (set NODE to its path)" >&2
  exit 1
fi
NODE_MAJOR="$("$NODE" -p 'process.versions.node.split(".")[0]')"
if [ "$NODE_MAJOR" -lt 24 ]; then
  echo "Node 24.x is required (found $("$NODE" --version)); set NODE to a Node 24 binary" >&2
  exit 1
fi

echo "== versions =="
rustc --version
cargo --version
"$PYTHON" --version
"$NODE" --version

echo "== cargo check (default) =="
cargo check --workspace --all-targets --locked

echo "== cargo test (default) =="
cargo test --workspace --locked

echo "== cargo check (all features) =="
cargo check --workspace --all-targets --all-features --locked

echo "== cargo test (all features) =="
cargo test --workspace --all-features --locked

echo "== dependency budget =="
"$PYTHON" scripts/check-deps.py

echo "== check-deps encoding regression test =="
"$PYTHON" scripts/test-check-deps.py

echo "== unsafe policy =="
bash scripts/check-unsafe.sh

echo "== SPDX headers =="
"$PYTHON" scripts/check-spdx-headers.py

echo "== N-API build (debug, embedding on) =="
(
  cd js/dsh-dao-memory-napi
  "$NODE" scripts/build-native.mjs --debug
)

echo "== JS core tests (15) =="
(
  cd js/dsh-dao-memory-napi
  "$NODE" --test test/store.test.mjs test/engine.test.mjs test/migration.test.mjs test/scripts.test.mjs
)

echo "== license policy =="
"$PYTHON" scripts/check-license-policy.py

echo "== cargo-deny =="
cargo deny --version
cargo deny --all-features --log-level info check advisories bans licenses sources

echo "== cargo-audit =="
cargo audit --version
cargo audit

echo "== license policy samples (copyleft rejection + MIT positive control) =="
bash scripts/test-license-policy.sh

echo "RESULT=ALL_PASS"
