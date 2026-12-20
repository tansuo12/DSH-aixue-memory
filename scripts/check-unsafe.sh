#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

crate_count=0
missing_crates=0

while IFS= read -r manifest; do
    crate_count=$((crate_count + 1))
    crate_dir="$(dirname "$manifest")"
    crate_name="$(basename "$crate_dir")"
    if [[ -f "$crate_dir/src/lib.rs" ]]; then
        root_file="$crate_dir/src/lib.rs"
    elif [[ -f "$crate_dir/src/main.rs" ]]; then
        root_file="$crate_dir/src/main.rs"
    else
        echo "FAIL: no src/lib.rs or src/main.rs in $crate_dir" >&2
        missing_crates=1
        continue
    fi
    if ! grep -qE '^#!\[forbid\(unsafe_code\)\]' "$root_file"; then
        echo "FAIL: $root_file missing #![forbid(unsafe_code)]" >&2
        missing_crates=1
    fi
done < <(find crates -name Cargo.toml -not -path '*/target/*' | sort)

if [[ "$crate_count" -eq 0 ]]; then
    echo "FAIL: no crates found" >&2
    exit 1
fi

if [[ "$missing_crates" -ne 0 ]]; then
    exit 1
fi

matches="$(grep -RInE --include='*.rs' '\bunsafe\b' crates || true)"
if [[ -n "$matches" ]]; then
    echo "FAIL: unsafe token found in Rust sources:" >&2
    echo "$matches" >&2
    exit 1
fi

echo "crates_checked=$crate_count"
echo "forbid_unsafe_code=OK ($crate_count/$crate_count crate roots)"
echo "unsafe_token_occurrences=0"
echo "platform_exception_path=see docs/rust-rewrite/workspace-skeleton.md"
echo "RESULT=PASS"
