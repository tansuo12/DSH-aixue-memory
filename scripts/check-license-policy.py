#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
"""Verify the DSH-DAO Rust license policy (T-L03; policy reused from T-B04).

Checks performed by default:
1. deny.toml matches the user-locked MIT-compatible permissive whitelist exactly:
   MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0;
   exceptions is empty, workspace private crates are not ignored;
   the removed `[licenses] deny` key is absent (cargo-deny 0.22.3 rejects it);
   copyleft families (GPL/LGPL/AGPL/SSPL/EUPL/MPL/EPL) are not allowed;
   graph.targets covers x86_64-unknown-linux-gnu and x86_64-pc-windows-msvc.
2. Every workspace and lockfile external package (cargo metadata --locked
   --all-features) has a license expression accepted by the whitelist under
   SPDX AND/OR semantics; packages_checked and external_packages are printed so
   optional-feature/TLS dependencies cannot be silently omitted.
3. `cargo metadata --filter-platform TARGET --all-features` succeeds for every
   required target.
4. `cargo deny --all-features --log-level info check licenses` reports the
   gathered_crates count actually covered by cargo-deny's graph.

With --check-expression EXPR, evaluate one SPDX expression and exit non-zero when
it is rejected; scripts/test-license-policy.sh uses this with GPL/LGPL/AGPL/SSPL
samples to prove that copyleft licenses are rejected.

License list and denied copyleft families remain pending final user confirmation;
this script does not grant legal approval.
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

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_CONFIG = ROOT / "deny.toml"

ALLOWED_LICENSES = (
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "Unicode-3.0",
)
ALLOWED_SET = set(ALLOWED_LICENSES)

# Explicitly denied copyleft families. cargo-deny rejects them through the
# allowlist (anything not in [licenses].allow is rejected); this list is kept
# here so the script and config can both be checked and tested.
DENIED_COPYLEFT_PREFIXES = (
    "GPL-",
    "LGPL-",
    "AGPL-",
    "SSPL-",
    "EUPL-",
    "MPL-",
    "EPL-",
)

REQUIRED_TARGETS = (
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
)

TOKEN_RE = re.compile(r"\(|\)|[^\s()]+")


def is_denied_copyleft(token: str) -> bool:
    base = token.split(" WITH ", 1)[0].strip()
    return any(base.startswith(prefix) for prefix in DENIED_COPYLEFT_PREFIXES)


def tokenize(expression: str) -> list[str]:
    normalized = expression.replace("/", " OR ")
    tokens = TOKEN_RE.findall(normalized)
    merged: list[str] = []
    index = 0
    while index < len(tokens):
        if index + 2 < len(tokens) and tokens[index + 1].upper() == "WITH":
            merged.append(f"{tokens[index]} WITH {tokens[index + 2]}")
            index += 3
        else:
            merged.append(tokens[index])
            index += 1
    return merged


def evaluate_expression(expression: str) -> tuple[bool, list[str], list[str]]:
    """Evaluate an SPDX expression against the whitelist.

    Returns (allowed, chosen_allowed_terms, denied_copyleft_tokens).
    OR succeeds when any branch is allowed; AND requires every term to be allowed.
    """
    tokens = tokenize(expression)
    if not tokens:
        raise ValueError("empty license expression")

    denied_tokens = sorted({token for token in tokens if is_denied_copyleft(token)})
    position = 0

    def parse_or() -> tuple[bool, list[str]]:
        nonlocal position
        allowed, chosen = parse_and()
        while position < len(tokens) and tokens[position].upper() == "OR":
            position += 1
            right_allowed, right_chosen = parse_and()
            if not allowed and right_allowed:
                allowed, chosen = right_allowed, right_chosen
        return allowed, chosen

    def parse_and() -> tuple[bool, list[str]]:
        nonlocal position
        allowed, chosen = parse_atom()
        while position < len(tokens) and tokens[position].upper() == "AND":
            position += 1
            right_allowed, right_chosen = parse_atom()
            if allowed and right_allowed:
                chosen = chosen + right_chosen
            else:
                allowed = False
                chosen = []
        return allowed, chosen

    def parse_atom() -> tuple[bool, list[str]]:
        nonlocal position
        if position >= len(tokens):
            raise ValueError(f"unexpected end of license expression: {expression!r}")
        token = tokens[position]
        if token == "(":
            position += 1
            result = parse_or()
            if position >= len(tokens) or tokens[position] != ")":
                raise ValueError(f"unbalanced parentheses in license expression: {expression!r}")
            position += 1
            return result
        if token == ")" or token.upper() in ("AND", "OR"):
            raise ValueError(f"unexpected token {token!r} in license expression: {expression!r}")
        position += 1
        if token in ALLOWED_SET and not is_denied_copyleft(token):
            return True, [token]
        return False, []

    allowed, chosen = parse_or()
    if position != len(tokens):
        raise ValueError(f"trailing tokens in license expression: {expression!r}")
    return allowed, chosen, denied_tokens


def load_deny_config(path: Path) -> dict:
    with path.open("rb") as handle:
        return tomllib.load(handle)


def normalized_targets(graph: dict) -> list[str]:
    targets: list[str] = []
    for item in graph.get("targets", []):
        if isinstance(item, str):
            targets.append(item)
        elif isinstance(item, dict) and isinstance(item.get("triple"), str):
            targets.append(item["triple"])
    return targets


def verify_config(config_path: Path) -> tuple[list[str], list[str]]:
    errors: list[str] = []
    print(f"deny_config={config_path}")
    try:
        config = load_deny_config(config_path)
    except (OSError, tomllib.TOMLDecodeError) as exc:
        print(f"FAIL: cannot read deny config: {exc}", file=sys.stderr)
        return ["deny config unreadable"], []

    targets = normalized_targets(config.get("graph", {}))
    missing_targets = [target for target in REQUIRED_TARGETS if target not in targets]
    if missing_targets:
        errors.append(f"deny config graph.targets missing required targets: {missing_targets}")
    else:
        print(f"graph_targets=OK ({', '.join(targets)})")

    all_features = config.get("graph", {}).get("all-features", False)
    if all_features is not True:
        errors.append("deny config graph.all-features must be true so optional dependencies are checked")
    else:
        print("graph_all_features=OK (true)")

    licenses = config.get("licenses", {})
    allow_list = licenses.get("allow", [])
    if not isinstance(allow_list, list):
        errors.append("deny config licenses.allow is not a list")
        allow_list = []
    allow_set = set(allow_list)
    missing_allow = sorted(ALLOWED_SET - allow_set)
    extra_allow = sorted(allow_set - ALLOWED_SET)
    if missing_allow:
        errors.append(f"licenses.allow missing whitelist entries: {missing_allow}")
    if extra_allow:
        errors.append(f"licenses.allow contains non-whitelisted entries: {extra_allow}")
    if len(allow_list) != len(allow_set):
        errors.append("licenses.allow contains duplicate entries")
    allowed_copyleft = sorted(item for item in allow_set if is_denied_copyleft(item))
    if allowed_copyleft:
        errors.append(f"licenses.allow includes denied copyleft entries: {allowed_copyleft}")
    if not (missing_allow or extra_allow or len(allow_list) != len(allow_set) or allowed_copyleft):
        print(f"licenses_allow_exact=OK ({', '.join(ALLOWED_LICENSES)})")

    exceptions = licenses.get("exceptions", [])
    if exceptions:
        errors.append(f"licenses.exceptions must stay empty, found: {exceptions}")
    else:
        print("licenses_exceptions_empty=OK")

    private_ignore = licenses.get("private", {}).get("ignore", False)
    if private_ignore is not False:
        errors.append("licenses.private.ignore must be false so workspace crates are checked")
    else:
        print("licenses_private_ignore=false OK")

    if "deny" in licenses:
        errors.append(
            "licenses.deny was removed in cargo-deny 0.22.3 and is rejected by config validation; "
            "remove it and rely on the allowlist default-deny plus denied copyleft family list"
        )
    else:
        print("licenses_deny_key_absent=OK (cargo-deny 0.22.3 removed [licenses] deny)")

    denied_summary = ", ".join(f"{prefix}*" for prefix in DENIED_COPYLEFT_PREFIXES)
    print(f"copyleft_explicit_deny=OK ({denied_summary}; rejected by allowlist default)")

    for entry in allow_list:
        try:
            allowed, _, _ = evaluate_expression(entry)
        except ValueError as exc:
            errors.append(f"licenses.allow entry {entry!r} is not a valid expression: {exc}")
            continue
        if not allowed:
            errors.append(f"licenses.allow entry {entry!r} is not accepted by the whitelist")

    return errors, targets


def run_metadata(target: str | None = None) -> dict:
    cmd = ["cargo", "metadata", "--format-version", "1", "--locked", "--all-features"]
    if target:
        cmd.extend(["--filter-platform", target])
    env = os.environ.copy()
    env.setdefault("NO_COLOR", "1")
    env["CARGO_TERM_COLOR"] = "never"
    try:
        raw = subprocess.check_output(cmd, cwd=ROOT, text=True, stderr=subprocess.PIPE, env=env)
    except FileNotFoundError:
        raise SystemExit("FAIL: cargo not found; run with the pinned Rust 1.100.1 toolchain")
    except subprocess.CalledProcessError as exc:
        print(f"FAIL: {' '.join(cmd)} exited {exc.returncode}", file=sys.stderr)
        if exc.stderr:
            print(exc.stderr.strip(), file=sys.stderr)
        raise SystemExit(1)
    return json.loads(raw)


def verify_inventory() -> list[str]:
    errors: list[str] = []
    metadata = run_metadata()
    packages = metadata["packages"]
    workspace_ids = set(metadata["workspace_members"])
    workspace_packages = [pkg for pkg in packages if pkg["id"] in workspace_ids]
    external_packages = [pkg for pkg in packages if pkg["id"] not in workspace_ids]

    for pkg in sorted(workspace_packages, key=lambda item: item["name"]):
        expression = pkg.get("license")
        if not expression:
            errors.append(f"workspace crate {pkg['name']} {pkg['version']} has no license expression")
            continue
        try:
            allowed, _, _ = evaluate_expression(expression)
        except ValueError as exc:
            errors.append(f"workspace crate {pkg['name']}: {exc}")
            continue
        if not allowed:
            errors.append(f"workspace crate {pkg['name']} license {expression!r} rejected")
    print(f"workspace_packages={len(workspace_packages)} license_check={'FAIL' if errors else 'OK'}")
    print(f"packages_checked={len(packages)} (workspace={len(workspace_packages)} external={len(external_packages)})")

    print(f"external_packages={len(external_packages)}")
    for pkg in sorted(external_packages, key=lambda item: (item["name"], item["version"])):
        expression = pkg.get("license")
        label = f"  {pkg['name']} {pkg['version']}"
        if not expression:
            errors.append(f"external package {pkg['name']} {pkg['version']} has no license expression")
            print(f"{label} | <missing> | REJECT")
            continue
        try:
            allowed, chosen, denied = evaluate_expression(expression)
        except ValueError as exc:
            errors.append(f"external package {pkg['name']} {pkg['version']}: {exc}")
            print(f"{label} | {expression} | REJECT ({exc})")
            continue
        if allowed:
            via = " AND ".join(chosen) if chosen else "whitelist"
            note = " (copyleft alternative rejected)" if denied else ""
            print(f"{label} | {expression} | PASS via {via}{note}")
        else:
            reason = "denied copyleft" if denied else "not in whitelist"
            denied_text = f" [{', '.join(denied)}]" if denied else ""
            errors.append(
                f"external package {pkg['name']} {pkg['version']} license {expression!r} rejected ({reason}){denied_text}"
            )
            print(f"{label} | {expression} | REJECT ({reason}){denied_text}")

    print(f"all_package_licenses_allowed={'FAIL' if errors else 'OK'} ({len(packages)} packages)")
    return errors


def verify_cargo_deny_gathered() -> list[str]:
    errors: list[str] = []
    cmd = ["cargo", "deny", "--all-features", "--log-level", "info", "check", "licenses"]
    env = os.environ.copy()
    env.setdefault("NO_COLOR", "1")
    env["CARGO_TERM_COLOR"] = "never"
    try:
        result = subprocess.run(
            cmd,
            cwd=ROOT,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            env=env,
            check=False,
        )
    except FileNotFoundError:
        errors.append("cargo deny not found; cannot verify gathered_crates for --all-features graph")
        return errors
    match = re.search(r"gathered\s+(\d+)\s+crates", result.stdout)
    if not match:
        errors.append(
            f"could not parse gathered crates from: {' '.join(cmd)} (exit {result.returncode})"
        )
        return errors
    print(f"gathered_crates={match.group(1)} (cargo deny --all-features check licenses)")
    if result.returncode != 0:
        errors.append(f"cargo deny --all-features check licenses exited {result.returncode}")
    return errors


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--config",
        type=Path,
        default=DEFAULT_CONFIG,
        help=f"path to deny.toml (default: {DEFAULT_CONFIG})",
    )
    parser.add_argument(
        "--check-expression",
        metavar="EXPR",
        default=None,
        help="evaluate a single SPDX license expression and exit non-zero when rejected",
    )
    args = parser.parse_args()

    if args.check_expression is not None:
        expression = args.check_expression
        print(f"expression={expression}")
        try:
            allowed, chosen, denied = evaluate_expression(expression)
        except ValueError as exc:
            print(f"parse_error={exc}")
            print("RESULT=REJECT")
            return 1
        print(f"allowed={'true' if allowed else 'false'}")
        print(f"chosen_licenses={','.join(chosen) if chosen else 'none'}")
        print(f"denied_copyleft_present={','.join(denied) if denied else 'none'}")
        print(f"RESULT={'PASS' if allowed else 'REJECT'}")
        return 0 if allowed else 2

    print("license_policy_version=T-L03 (reuses T-B04 policy)")
    errors, targets = verify_config(args.config)
    if errors:
        for error in errors:
            print(f"FAIL: {error}", file=sys.stderr)
        print("RESULT=FAIL")
        return 1

    errors.extend(verify_inventory())
    errors.extend(verify_cargo_deny_gathered())
    if errors:
        for error in errors:
            print(f"FAIL: {error}", file=sys.stderr)
        print("RESULT=FAIL")
        return 1

    for target in REQUIRED_TARGETS:
        run_metadata(target)
        print(f"target_graph={target} cargo_metadata=OK")

    print("pending_user_confirmation=true (许可证清单与拒绝族待用户最终确认)")
    print("RESULT=PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
