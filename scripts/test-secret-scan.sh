#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
# Negative proof for scripts/check-secrets.py: a temporary synthetic invalid
# key must make the scanner fail; an empty tree must pass.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

TMP="$(mktemp -d)"
cleanup() {
  rm -rf -- "$TMP"
}
trap cleanup EXIT

echo "== secret scan positive control: empty temporary tree =="
mkdir -p "$TMP/clean"
set +e
clean_output="$(python3 scripts/check-secrets.py --root "$TMP/clean" 2>&1)"
clean_exit=$?
set -e
printf '%s\n' "$clean_output"
echo "secret_scan_clean_exit=$clean_exit"
if [ "$clean_exit" -ne 0 ]; then
  echo "FAIL: empty temporary tree should pass secret scan" >&2
  exit 1
fi
if ! printf '%s\n' "$clean_output" | grep -q "RESULT=PASS"; then
  echo "FAIL: clean control did not report RESULT=PASS" >&2
  exit 1
fi

echo "== secret scan negative proof: temporary synthetic invalid key =="
mkdir -p "$TMP/leak"
# Synthetic invalid literal assembled at runtime (all zeros after a fixed
# non-secret marker); not a real credential.
synthetic_key="ghp_$(python3 - <<'PY'
print("SYNTHETICINVALIDKEY" + "0" * 20)
PY
)"
printf 'token = %s\n' "$synthetic_key" > "$TMP/leak/synthetic-leak.txt"
set +e
leak_output="$(python3 scripts/check-secrets.py --root "$TMP/leak" 2>&1)"
leak_exit=$?
set -e
printf '%s\n' "$leak_output"
echo "secret_scan_synthetic_leak_exit=$leak_exit"
if [ "$leak_exit" -eq 0 ]; then
  echo "FAIL: synthetic invalid key was not rejected by secret scan" >&2
  exit 1
fi
if ! printf '%s\n' "$leak_output" | grep -q "RESULT=FAIL"; then
  echo "FAIL: synthetic invalid key did not report RESULT=FAIL" >&2
  exit 1
fi
if ! printf '%s\n' "$leak_output" | grep -q "rule=github-token"; then
  echo "FAIL: synthetic invalid key did not trigger github-token rule" >&2
  exit 1
fi

echo "secret_scan_negative_proof=PASS"
echo "RESULT=PASS"
