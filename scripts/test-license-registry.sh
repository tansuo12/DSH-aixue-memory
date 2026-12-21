#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
# Negative proof for scripts/check-license-registry.py:
# 1) a copied baseline tree passes;
# 2) a DSH-derived file missing upstream attribution fails;
# 3) a tampered NOTICE missing required text fails.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

TMP="$(mktemp -d)"
cleanup() {
  rm -rf -- "$TMP"
}
trap cleanup EXIT

prepare_tree() {
  local tree="$1"
  mkdir -p \
    "$tree/licenses" \
    "$tree/docs/rust-rewrite" \
    "$tree/scripts" \
    "$tree/crates/core/dao-core/src/ledger"
  cp "$ROOT/LICENSE" "$tree/LICENSE"
  cp "$ROOT/NOTICE" "$tree/NOTICE"
  cp "$ROOT/licenses/DSH-MIT.txt" "$tree/licenses/DSH-MIT.txt"
  cp "$ROOT/licenses/DSH-BSD-3-Clause.txt" "$tree/licenses/DSH-BSD-3-Clause.txt"
  cp "$ROOT/docs/rust-rewrite/license-provenance.md" "$tree/docs/rust-rewrite/license-provenance.md"
  cp "$ROOT/scripts/check-spdx-headers.py" "$tree/scripts/check-spdx-headers.py"
  cat > "$tree/crates/core/dao-core/src/ledger/sample.rs" <<'RS'
// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
// DSH-derived from DeepSeek Harness (upstream Copyright (c) 2026 DeepSeek)
pub fn sample() {}
RS
}

echo "== positive control: copied baseline tree =="
prepare_tree "$TMP/positive"
set +e
positive_output="$(python3 scripts/check-license-registry.py --root "$TMP/positive" 2>&1)"
positive_exit=$?
set -e
printf '%s\n' "$positive_output"
echo "license_registry_positive_exit=$positive_exit"
if [ "$positive_exit" -ne 0 ]; then
  echo "FAIL: positive registry sample exited $positive_exit" >&2
  exit 1
fi

echo "== negative proof 1: DSH-derived file missing upstream attribution =="
prepare_tree "$TMP/missing-derived"
cat > "$TMP/missing-derived/crates/core/dao-core/src/ledger/bad.rs" <<'RS'
// SPDX-License-Identifier: MIT
// Copyright (c) 2026 DSH-DAO
pub fn bad() {}
RS
set +e
derived_output="$(python3 scripts/check-license-registry.py --root "$TMP/missing-derived" 2>&1)"
derived_exit=$?
set -e
printf '%s\n' "$derived_output"
echo "license_registry_missing_derived_exit=$derived_exit"
if [ "$derived_exit" -eq 0 ]; then
  echo "FAIL: registry accepted DSH-derived file without attribution" >&2
  exit 1
fi
if ! printf '%s\n' "$derived_output" | grep -q "DSH-derived declaration missing"; then
  echo "FAIL: registry did not report missing DSH-derived declaration" >&2
  exit 1
fi
if ! printf '%s\n' "$derived_output" | grep -q "RESULT=FAIL"; then
  echo "FAIL: registry did not report RESULT=FAIL for missing derived declaration" >&2
  exit 1
fi

echo "== negative proof 2: NOTICE missing required text =="
prepare_tree "$TMP/tampered-notice"
python3 - "$TMP/tampered-notice/NOTICE" <<'PY'
from pathlib import Path
import sys

path = Path(sys.argv[1])
text = path.read_text(encoding="utf-8")
path.write_text(text.replace("不主张任何官方认可或官方背书", "（已删除）"), encoding="utf-8")
PY
set +e
notice_output="$(python3 scripts/check-license-registry.py --root "$TMP/tampered-notice" 2>&1)"
notice_exit=$?
set -e
printf '%s\n' "$notice_output"
echo "license_registry_tampered_notice_exit=$notice_exit"
if [ "$notice_exit" -eq 0 ]; then
  echo "FAIL: registry accepted NOTICE with missing required text" >&2
  exit 1
fi
if ! printf '%s\n' "$notice_output" | grep -q "missing required text"; then
  echo "FAIL: registry did not report missing required NOTICE text" >&2
  exit 1
fi

echo "license_registry_negative_proof=PASS"
echo "RESULT=PASS"
