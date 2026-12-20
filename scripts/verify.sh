#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

export PATH="$HOME/.cargo/bin:$PATH"

echo "== versions =="
rustc --version
cargo --version
python3 --version

echo "== cargo check =="
cargo check --workspace --all-targets --locked

echo "== cargo test =="
cargo test --workspace --locked

echo "== dependency budget =="
python3 scripts/check-deps.py

echo "== unsafe policy =="
bash scripts/check-unsafe.sh

echo "== SPDX headers =="
python3 scripts/check-spdx-headers.py

echo "== license policy =="
python3 scripts/check-license-policy.py

echo "== cargo-deny =="
cargo deny --version
cargo deny --all-features --log-level info check advisories bans licenses sources

echo "== cargo-audit =="
cargo audit --version
cargo audit

echo "== license policy samples (copyleft rejection + MIT positive control) =="
bash scripts/test-license-policy.sh

echo "RESULT=ALL_PASS"
