#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
"""Measure the DSH-DAO Rust dependency budget in three explicit tiers.

Tiers (T-G11-08):
1. hard budget (DECISION BASIS): normal runtime edges from `cargo metadata
   --filter-platform TARGET`, unique external crates. Compares direct <= 10
   (<= 14 with embedding/TLS) and external total <= 80.
2. lock audit (COVERAGE ONLY): all external packages in Cargo.lock, including
   build-only and non-target packages. Compared to <= 80 as a conservative
   reference; used for license/supply-chain coverage, not the budget decision.
3. actual build (CROSS-CHECK): unique external packages reported by
   `cargo tree --workspace --locked --edges normal --target TARGET`.
   Must match tier 1; compared to <= 80.

Rules (user-locked hard constraints; N-API exception 2026-12-21):
- default runtime direct dependencies <= 10
- direct dependencies with embedding/TLS features enabled <= 14
- unique external runtime dependencies for TARGET <= 80 (raised from 60 by
  the 2026-12-21 user directive requiring N-API for DSH Node.js compatibility;
  the extra 20 covers napi-rs + build/proc-macro crates)
- no tokio / sqlx; N-API is REQUIRED for the dao-napi adapter crate
- every dependency must support rust-version <= 1.100.1
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

WORKSPACE_ROOT = Path(__file__).resolve().parent.parent
PINNED_RUST_VERSION = "1.100.1"
DEFAULT_TARGET = "x86_64-unknown-linux-gnu"
FORBIDDEN_CRATES = {"tokio", "sqlx"}
OPTIONAL_FEATURES = {"embedding", "tls"}


def parse_version(value: str) -> tuple[int, int, int]:
    core = value.split("-", 1)[0].split("+", 1)[0]
    parts = [int(p) for p in core.split(".")]
    while len(parts) < 3:
        parts.append(0)
    return (parts[0], parts[1], parts[2])


def is_normal_dep(dep: dict) -> bool:
    kinds = dep.get("dep_kinds") or []
    return any(item.get("kind") is None for item in kinds)


def decode_utf8(data: bytes, label: str, stream: str, command: list[str]) -> str:
    try:
        return data.decode("utf-8")
    except UnicodeDecodeError as exc:
        print(
            f"FAIL: {label} {stream} is not valid UTF-8 ({exc}): {' '.join(command)}",
            file=sys.stderr,
        )
        raise SystemExit(1)


def run(command: list[str], label: str) -> str:
    env = os.environ.copy()
    env.setdefault("NO_COLOR", "1")
    env["CARGO_TERM_COLOR"] = "never"
    try:
        completed = subprocess.run(
            command,
            cwd=WORKSPACE_ROOT,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=env,
            check=False,
        )
    except OSError as exc:
        print(
            f"FAIL: {label}: cannot execute command: {' '.join(command)}: {exc}",
            file=sys.stderr,
        )
        raise SystemExit(1)
    if completed.returncode != 0:
        print(
            f"FAIL: {label}: command failed (exit {completed.returncode}): "
            f"{' '.join(command)}",
            file=sys.stderr,
        )
        stderr_text = decode_utf8(completed.stderr, label, "stderr", command)
        if stderr_text.strip():
            print(stderr_text.strip(), file=sys.stderr)
        raise SystemExit(1)
    return decode_utf8(completed.stdout, label, "stdout", command)


def parse_json(text: str, label: str, command: list[str]) -> dict:
    if not text.strip():
        print(f"FAIL: {label} produced empty output: {' '.join(command)}", file=sys.stderr)
        raise SystemExit(1)
    try:
        parsed = json.loads(text)
    except json.JSONDecodeError as exc:
        print(
            f"FAIL: {label} is not valid JSON ({exc.msg} at line {exc.lineno} "
            f"column {exc.colno}, output length={len(text)}): {' '.join(command)}",
            file=sys.stderr,
        )
        print(f"output_head={text[:200]!r}", file=sys.stderr)
        raise SystemExit(1)
    if not isinstance(parsed, dict):
        print(
            f"FAIL: {label} expected JSON object, got {type(parsed).__name__}: "
            f"{' '.join(command)}",
            file=sys.stderr,
        )
        raise SystemExit(1)
    return parsed


def collect_normal(
    metadata: dict,
    workspace_ids: set[str],
) -> tuple[set[str], set[str], list[str]]:
    """Return (direct external ids, reachable external ids, internal edge labels)."""
    packages = {pkg["id"]: pkg for pkg in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata.get("resolve", {}).get("nodes", [])}

    direct: set[str] = set()
    for wid in workspace_ids:
        for dep in nodes.get(wid, {}).get("deps", []):
            if is_normal_dep(dep) and dep["pkg"] not in workspace_ids:
                direct.add(dep["pkg"])

    all_external: set[str] = set()
    queue = list(workspace_ids)
    visited = set(workspace_ids)
    while queue:
        pid = queue.pop()
        for dep in nodes.get(pid, {}).get("deps", []):
            if not is_normal_dep(dep):
                continue
            child = dep["pkg"]
            if child in visited:
                continue
            visited.add(child)
            queue.append(child)
            if child not in workspace_ids:
                all_external.add(child)

    internal_edges = []
    for wid in sorted(workspace_ids):
        pkg = packages[wid]
        for dep in nodes.get(wid, {}).get("deps", []):
            if is_normal_dep(dep) and dep["pkg"] in workspace_ids:
                internal_edges.append(f"{pkg['name']}->{packages[dep['pkg']]['name']}")

    return direct, all_external, internal_edges


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--target",
        default=DEFAULT_TARGET,
        help=f"target triple for tier 1/3 filtering (default: {DEFAULT_TARGET})",
    )
    parser.add_argument(
        "--features",
        default="",
        help="comma-separated optional features to enable (embedding/tls raises direct limit to 14)",
    )
    parser.add_argument(
        "--all-features",
        action="store_true",
        help="enable all features (uses the embedding/TLS direct dependency limit)",
    )
    parser.add_argument("--max-direct", type=int, default=None)
    parser.add_argument("--max-transitive", type=int, default=80)
    args = parser.parse_args()

    features = [item.strip() for item in args.features.split(",") if item.strip()]
    optional_enabled = args.all_features or any(f in OPTIONAL_FEATURES for f in features)
    max_direct = args.max_direct if args.max_direct is not None else (14 if optional_enabled else 10)
    target = args.target
    failures: list[str] = []

    def verdict(ok: bool) -> str:
        if not ok:
            failures.append("limit-or-check-failed")
        return "PASS" if ok else "FAIL"

    meta_cmd = ["cargo", "metadata", "--format-version", "1", "--locked"]
    if args.all_features:
        meta_cmd.append("--all-features")
    elif features:
        meta_cmd.extend(["--features", ",".join(features)])

    unfiltered_label = "cargo metadata (unfiltered)"
    filtered_label = "cargo metadata (filtered)"
    filtered_cmd = meta_cmd + ["--filter-platform", target]
    unfiltered = parse_json(run(meta_cmd, unfiltered_label), unfiltered_label, meta_cmd)
    filtered = parse_json(run(filtered_cmd, filtered_label), filtered_label, filtered_cmd)

    packages = {pkg["id"]: pkg for pkg in unfiltered["packages"]}
    workspace_ids = set(unfiltered["workspace_members"])
    workspace_pairs = {(packages[wid]["name"], packages[wid]["version"]) for wid in workspace_ids}
    pkg_by_pair = {
        (pkg["name"], pkg["version"]): pkg
        for pkg in unfiltered["packages"]
    }

    print(f"TARGET={target}")
    print(f"workspace_members={len(workspace_ids)}")

    for wid in sorted(workspace_ids):
        pkg = packages[wid]
        if pkg.get("edition") != "2024":
            print(f"FAIL: workspace crate {pkg['name']} edition is {pkg.get('edition')!r}, expected '2024'")
            failures.append("edition")
        if pkg.get("rust_version") != PINNED_RUST_VERSION:
            print(
                f"FAIL: workspace crate {pkg['name']} rust-version is "
                f"{pkg.get('rust_version')!r}, expected {PINNED_RUST_VERSION!r}"
            )
            failures.append("rust-version")
    manifest_ok = not any(item in failures for item in ("edition", "rust-version"))
    print(
        f"workspace_manifest_check={'OK' if manifest_ok else 'FAIL'} "
        f"(edition=2024, rust-version={PINNED_RUST_VERSION}, {len(workspace_ids)}/{len(workspace_ids)})"
    )

    direct_ids, tier1_ids, internal_edges = collect_normal(filtered, workspace_ids)
    print(
        f"workspace_internal_runtime_edges={len(internal_edges)} "
        f"({', '.join(sorted(internal_edges)) or 'none'})"
    )

    def describe_id(pid: str) -> str:
        pkg = packages[pid]
        return f"{pkg['name']} {pkg['version']} license={pkg.get('license')} rust-version={pkg.get('rust_version')}"

    def sorted_ids(ids: set[str]) -> list[str]:
        return sorted(ids, key=lambda item: (packages[item]["name"], packages[item]["version"]))

    # ------------------------------------------------------------------
    # Tier 1: hard budget (decision basis)
    # ------------------------------------------------------------------
    tier1_direct = len(direct_ids)
    tier1_total = len(tier1_ids)
    tier1_direct_ok = tier1_direct <= max_direct
    tier1_total_ok = tier1_total <= args.max_transitive
    print()
    print("[tier1:hard_budget]")
    print(f"tier1_scope=normal runtime edges (dep_kinds.kind==null), target-filtered to {target}, unique external crates")
    print("tier1_purpose=DECISION BASIS for direct<=10/14 and transitive<=80 (N-API exception)")
    print(f"tier1_direct_runtime_dependencies={tier1_direct} (limit={max_direct}) {verdict(tier1_direct_ok)}")
    for pid in sorted_ids(direct_ids):
        print(f"  tier1-direct: {describe_id(pid)}")
    print(f"tier1_external_total={tier1_total} (limit={args.max_transitive}) {verdict(tier1_total_ok)}")
    for pid in sorted_ids(tier1_ids - direct_ids):
        print(f"  tier1-transitive: {describe_id(pid)}")
    print(f"tier1_RESULT={verdict(tier1_direct_ok and tier1_total_ok)}")

    # ------------------------------------------------------------------
    # Tier 2: full lockfile audit (license / supply-chain coverage)
    # ------------------------------------------------------------------
    lock = tomllib.loads((WORKSPACE_ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    lock_external: list[dict] = []
    for entry in lock.get("package", []):
        pair = (entry["name"], entry["version"])
        if pair not in workspace_pairs:
            lock_external.append(entry)
    lock_external.sort(key=lambda entry: (entry["name"], entry["version"]))
    tier2_total = len(lock_external)
    tier2_ok = tier2_total <= args.max_transitive
    print()
    print("[tier2:lock_audit]")
    print("tier2_scope=Cargo.lock all external packages (all targets, includes build-only and non-target crates)")
    print("tier2_purpose=license/supply-chain coverage and cross-check; NOT the budget decision basis")
    print(
        f"tier2_external_total={tier2_total} "
        f"(limit={args.max_transitive} conservative reference) {verdict(tier2_ok)}"
    )
    for entry in lock_external:
        pkg = pkg_by_pair.get((entry["name"], entry["version"]), {})
        print(
            f"  tier2-lock: {entry['name']} {entry['version']} "
            f"license={pkg.get('license')} rust-version={pkg.get('rust_version')}"
        )
    print(f"tier2_RESULT={verdict(tier2_ok)}")

    # ------------------------------------------------------------------
    # Tier 3: actual build via cargo tree (independent cross-check)
    # ------------------------------------------------------------------
    tree_cmd = [
        "cargo",
        "tree",
        "--workspace",
        "--locked",
        "--edges",
        "normal",
        "--target",
        target,
        "--prefix",
        "none",
        "--format",
        "{p}",
    ]
    if args.all_features:
        tree_cmd.append("--all-features")
    elif features:
        tree_cmd.extend(["--features", ",".join(features)])
    tree_output = run(tree_cmd, "cargo tree (workspace normal)")
    tier3_pairs: set[tuple[str, str]] = set()
    for line in tree_output.splitlines():
        match = re.match(r"^(\S+) v(\S+)(?:\s|$)", line.strip())
        if not match:
            continue
        pair = (match.group(1), match.group(2))
        if pair not in workspace_pairs:
            tier3_pairs.add(pair)
    tier3_total = len(tier3_pairs)
    tier1_pairs = {(packages[pid]["name"], packages[pid]["version"]) for pid in tier1_ids}
    crosscheck_ok = tier3_pairs == tier1_pairs
    tier3_ok = tier3_total <= args.max_transitive
    print()
    print("[tier3:actual_build]")
    print(
        f"tier3_scope=cargo tree --workspace --locked --edges normal --target {target}, "
        "unique external crates actually built for target"
    )
    print("tier3_purpose=actual compilation cross-check for TARGET; should match tier1")
    print(f"tier3_external_total={tier3_total} (limit={args.max_transitive}) {verdict(tier3_ok)}")
    for name, version in sorted(tier3_pairs):
        print(f"  tier3-built: {name} {version}")
    print(f"tier3_crosscheck_vs_tier1={'MATCH' if crosscheck_ok else 'MISMATCH'} {verdict(crosscheck_ok)}")
    if not crosscheck_ok:
        only_tier1 = sorted(tier1_pairs - tier3_pairs)
        only_tier3 = sorted(tier3_pairs - tier1_pairs)
        print(f"  tier1_only={only_tier1}")
        print(f"  tier3_only={only_tier3}")
    print(f"tier3_RESULT={verdict(tier3_ok and crosscheck_ok)}")

    # ------------------------------------------------------------------
    # Global policy checks (full lockfile coverage)
    # ------------------------------------------------------------------
    forbidden_found = sorted(
        {entry["name"] for entry in lock_external if entry["name"] in FORBIDDEN_CRATES}
    )
    forbidden_ok = not forbidden_found
    print()
    print(
        "forbidden_dependencies="
        + ("none (tokio/sqlx)" if forbidden_ok else f"FOUND {forbidden_found}")
        + f" {verdict(forbidden_ok)}"
    )
    limit = parse_version(PINNED_RUST_VERSION)
    msrv_failures = []
    for entry in lock_external:
        pkg = pkg_by_pair.get((entry["name"], entry["version"]), {})
        rust_version = pkg.get("rust_version")
        if rust_version and parse_version(rust_version) > limit:
            msrv_failures.append(f"{entry['name']} {entry['version']} requires {rust_version}")
    msrv_ok = not msrv_failures
    print(
        f"dependency_rust_version_compat={'OK' if msrv_ok else 'FAIL'} "
        f"(all {tier2_total} lockfile external dependencies rust-version <= {PINNED_RUST_VERSION}) "
        f"{verdict(msrv_ok)}"
    )
    if msrv_failures:
        for item in msrv_failures:
            print(f"  msrv-fail: {item}")
    print(
        "external_license_inventory=see docs/rust-rewrite/workspace-skeleton.md "
        "(license list pending user confirmation)"
    )
    overall_ok = not failures
    print(f"RESULT={'PASS' if overall_ok else 'FAIL'}")
    if not overall_ok:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
