#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

export PATH="$HOME/.cargo/bin:$PATH"
export NO_COLOR=1
export CARGO_TERM_COLOR=never

for tool in cargo python3; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "FAIL: required tool not found: $tool" >&2
    exit 1
  fi
done

TMP="$(mktemp -d)"
cleanup() {
  rm -rf -- "$TMP"
}
trap cleanup EXIT

make_sample() {
  local dir="$1"
  local license="$2"
  mkdir -p "$dir/src"
  : > "$dir/src/lib.rs"
  cat > "$dir/Cargo.toml" <<EOF
[package]
name = "sample-license"
version = "0.1.0"
edition = "2024"
license = "$license"
publish = false
EOF
  cp "$ROOT/deny.toml" "$dir/deny.toml"
}

make_sample_no_license() {
  local dir="$1"
  mkdir -p "$dir/src"
  : > "$dir/src/lib.rs"
  cat > "$dir/Cargo.toml" <<EOF
[package]
name = "sample-no-license"
version = "0.1.0"
edition = "2024"
publish = false
EOF
  cp "$ROOT/deny.toml" "$dir/deny.toml"
}

make_optional_sample() {
  local dir="$1"
  local root_license="$2"
  local dep_license="$3"
  mkdir -p "$dir/src" "$dir/dep/src"
  : > "$dir/src/lib.rs"
  : > "$dir/dep/src/lib.rs"
  cat > "$dir/Cargo.toml" <<EOF
[package]
name = "optional-sample"
version = "0.1.0"
edition = "2024"
license = "$root_license"
publish = false

[features]
optional = ["dep:optional-dep"]

[dependencies]
optional-dep = { path = "dep", optional = true }
EOF
  cat > "$dir/dep/Cargo.toml" <<EOF
[package]
name = "optional-dep"
version = "0.1.0"
edition = "2024"
license = "$dep_license"
publish = false
EOF
  cp "$ROOT/deny.toml" "$dir/deny.toml"
}

echo "cargo_deny_version=$(cargo deny --version 2>&1)"
echo "cargo_deny_command=cargo deny --all-features --color never check licenses"

echo "== positive control: MIT (--all-features) =="
make_sample "$TMP/positive-mit" "MIT"
set +e
positive_output="$(cd "$TMP/positive-mit" && cargo deny --all-features --color never check licenses 2>&1)"
positive_exit=$?
set -e
printf '%s\n' "$positive_output"
echo "cargo_deny_positive_exit=$positive_exit"
if [ "$positive_exit" -ne 0 ]; then
  echo "FAIL: positive MIT sample exited $positive_exit" >&2
  exit 1
fi
if ! printf '%s\n' "$positive_output" | grep -q "licenses ok"; then
  echo "FAIL: positive MIT sample did not report licenses ok" >&2
  exit 1
fi
set +e
python3 scripts/check-license-policy.py --check-expression "MIT"
mit_expression_exit=$?
set -e
echo "check_license_policy_positive_exit=$mit_expression_exit"
if [ "$mit_expression_exit" -ne 0 ]; then
  echo "FAIL: check-license-policy.py rejected positive MIT expression" >&2
  exit 1
fi

echo "== optional feature positive control: MIT root + MIT optional dep (--all-features) =="
make_optional_sample "$TMP/optional-positive-mit" "MIT" "MIT"
set +e
optional_positive_output="$(cd "$TMP/optional-positive-mit" && cargo deny --all-features --color never check licenses 2>&1)"
optional_positive_exit=$?
set -e
printf '%s\n' "$optional_positive_output"
echo "cargo_deny_optional_positive_exit=$optional_positive_exit"
if [ "$optional_positive_exit" -ne 0 ]; then
  echo "FAIL: positive optional MIT sample exited $optional_positive_exit" >&2
  exit 1
fi
if ! printf '%s\n' "$optional_positive_output" | grep -q "licenses ok"; then
  echo "FAIL: positive optional MIT sample did not report licenses ok" >&2
  exit 1
fi

echo "== optional feature negative proof: GPL-3.0-only optional dep (--all-features) =="
make_optional_sample "$TMP/optional-reject-gpl" "MIT" "GPL-3.0-only"
set +e
optional_negative_output="$(cd "$TMP/optional-reject-gpl" && cargo deny --all-features --color never check licenses 2>&1)"
optional_negative_exit=$?
set -e
echo "optional_sample_manifest=$(tr '\n' ' ' < "$TMP/optional-reject-gpl/Cargo.toml")"
echo "optional_dep_manifest=$(tr '\n' ' ' < "$TMP/optional-reject-gpl/dep/Cargo.toml")"
echo "optional_sample_command=cargo deny --all-features --color never check licenses"
printf '%s\n' "$optional_negative_output"
echo "cargo_deny_optional_reject_exit=$optional_negative_exit"
if [ "$optional_negative_exit" -eq 0 ]; then
  echo "FAIL: cargo-deny --all-features accepted GPL optional dependency" >&2
  exit 1
fi
if ! printf '%s\n' "$optional_negative_output" | grep -q "rejected: license is not explicitly allowed"; then
  echo "FAIL: cargo-deny --all-features output did not report explicit rejection for GPL optional dep" >&2
  exit 1
fi

echo "== negative proof: crate without license field (cargo-deny and script must reject) =="
make_sample_no_license "$TMP/no-license"
set +e
no_license_output="$(cd "$TMP/no-license" && cargo deny --all-features --color never check licenses 2>&1)"
no_license_exit=$?
set -e
echo "no_license_sample_manifest=$(tr '\n' ' ' < "$TMP/no-license/Cargo.toml")"
echo "no_license_sample_command=cargo deny --all-features --color never check licenses"
printf '%s\n' "$no_license_output"
echo "cargo_deny_no_license_exit=$no_license_exit"
if [ "$no_license_exit" -eq 0 ]; then
  echo "FAIL: cargo-deny accepted crate without license field" >&2
  exit 1
fi
if ! printf '%s\n' "$no_license_output" | grep -qiE 'rejected|missing.*license|license.*missing|not allowed|not explicitly allowed'; then
  echo "FAIL: cargo-deny output did not report rejection for missing license field" >&2
  exit 1
fi
set +e
no_license_script_output="$(python3 scripts/check-license-policy.py --check-expression "" 2>&1)"
no_license_script_exit=$?
set -e
printf '%s\n' "$no_license_script_output"
echo "check_license_policy_no_license_exit=$no_license_script_exit"
if [ "$no_license_script_exit" -eq 0 ]; then
  echo "FAIL: check-license-policy.py accepted empty (missing) license expression" >&2
  exit 1
fi
if ! printf '%s\n' "$no_license_script_output" | grep -q "RESULT=REJECT"; then
  echo "FAIL: check-license-policy.py did not report RESULT=REJECT for missing license" >&2
  exit 1
fi

echo "== rejected copyleft samples (cargo-deny must fail) =="
for license in GPL-3.0-only LGPL-3.0-only AGPL-3.0-only SSPL-1.0 EUPL-1.2 MPL-2.0 EPL-2.0; do
  sample="$TMP/reject-$license"
  make_sample "$sample" "$license"
  set +e
  deny_output="$(cd "$sample" && cargo deny --all-features --color never check licenses 2>&1)"
  deny_exit=$?
  set -e
  echo "-- sample: $license --"
  echo "sample_manifest=$(tr '\n' ' ' < "$sample/Cargo.toml")"
  echo "sample_command=cargo deny --all-features --color never check licenses"
  printf '%s\n' "$deny_output"
  echo "cargo_deny_reject_exit=$deny_exit"
  if [ "$deny_exit" -eq 0 ]; then
    echo "FAIL: cargo-deny accepted denied license $license" >&2
    exit 1
  fi
  if ! printf '%s\n' "$deny_output" | grep -q "rejected: license is not explicitly allowed"; then
    echo "FAIL: cargo-deny output did not report explicit rejection for $license" >&2
    exit 1
  fi

  set +e
  script_output="$(python3 scripts/check-license-policy.py --check-expression "$license" 2>&1)"
  script_exit=$?
  set -e
  printf '%s\n' "$script_output"
  echo "check_license_policy_reject_exit=$script_exit"
  if [ "$script_exit" -eq 0 ]; then
    echo "FAIL: check-license-policy.py accepted denied license $license" >&2
    exit 1
  fi
  if ! printf '%s\n' "$script_output" | grep -q "RESULT=REJECT"; then
    echo "FAIL: check-license-policy.py did not report RESULT=REJECT for $license" >&2
    exit 1
  fi
done

echo "== whitelist positive expressions =="
for license in MIT Apache-2.0 BSD-2-Clause BSD-3-Clause ISC Zlib Unicode-3.0; do
  python3 scripts/check-license-policy.py --check-expression "$license" >/dev/null
done
echo "whitelist_expressions=OK (7/7)"

echo "== SPDX OR/AND expression rules =="
python3 scripts/check-license-policy.py --check-expression "Unlicense OR MIT"
set +e
python3 scripts/check-license-policy.py --check-expression "Unlicense" >/dev/null 2>&1
unlicense_exit=$?
set -e
echo "unlicense_alone_exit=$unlicense_exit"
if [ "$unlicense_exit" -eq 0 ]; then
  echo "FAIL: Unlicense alone must not be accepted" >&2
  exit 1
fi
python3 scripts/check-license-policy.py --check-expression "(MIT OR Apache-2.0) AND Unicode-3.0"
set +e
python3 scripts/check-license-policy.py --check-expression "MIT AND GPL-3.0-only" >/dev/null 2>&1
and_gpl_exit=$?
set -e
echo "mit_and_gpl_exit=$and_gpl_exit"
if [ "$and_gpl_exit" -eq 0 ]; then
  echo "FAIL: MIT AND GPL-3.0-only must be rejected" >&2
  exit 1
fi

echo "pending_user_confirmation=true (许可证清单与拒绝族待用户最终确认)"
echo "RESULT=PASS"
