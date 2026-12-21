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

echo "== dependency budget (default) =="
python3 scripts/check-deps.py

echo "== dependency budget (all features) =="
python3 scripts/check-deps.py --all-features

echo "== unsafe policy =="
bash scripts/check-unsafe.sh

echo "== SPDX headers (exact MIT) =="
python3 scripts/check-spdx-headers.py

echo "== license registry (provenance + derived attribution) =="
python3 scripts/check-license-registry.py

echo "== license registry negative proof =="
bash scripts/test-license-registry.sh

echo "== secret scan (pinned ruleset) =="
python3 scripts/check-secrets.py

echo "== secret scan negative proof =="
bash scripts/test-secret-scan.sh

echo "== license policy =="
python3 scripts/check-license-policy.py

echo "== cargo-deny =="
cargo deny --version
cargo deny --all-features --log-level info check advisories bans licenses sources

echo "== cargo-audit =="
cargo audit --version
cargo audit

echo "== license policy samples (missing-license/copyleft rejection + MIT positive control) =="
bash scripts/test-license-policy.sh

echo "RESULT=ALL_PASS"
