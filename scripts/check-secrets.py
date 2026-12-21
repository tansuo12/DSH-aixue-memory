#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
"""Pinned-version secret scan gate.

Deterministic, self-contained scanner with a fixed ruleset version (no
floating external binary or remote rules download). Scans every UTF-8 text
file in the repository except build/VCS output (`.git/`, `target/`,
`node_modules/`).

Only pre-registered synthetic test literals are excluded, by exact literal
match, and the number of excluded hits is reported. Any other match fails
with RESULT=FAIL.
"""

from __future__ import annotations

import argparse
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCANNER_VERSION = "1.0.0"
RULESET_VERSION = "2026-12-21"
SKIP_DIRS = {".git", "target", "node_modules", "__pycache__"}

RULES: tuple[tuple[str, re.Pattern[str]], ...] = (
    (
        "github-token",
        re.compile(r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{20,})\b"),
    ),
    ("aws-access-key-id", re.compile(r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b")),
    (
        "private-key-block",
        re.compile(r"-----BEGIN (?:RSA |EC |OPENSSH |DSA |PGP )?PRIVATE KEY-----"),
    ),
    (
        "openai-style-key",
        re.compile(r"(?<![A-Za-z0-9_-])(?:sk|rk)-(?:live-|test-|proj-)?[A-Za-z0-9_-]{16,}"),
    ),
    ("slack-token", re.compile(r"\bxox[baprs]-[A-Za-z0-9-]{10,}")),
    ("gitlab-token", re.compile(r"\bglpat-[A-Za-z0-9_-]{20,}")),
    ("npm-token", re.compile(r"\bnpm_[A-Za-z0-9]{36,}")),
    ("google-api-key", re.compile(r"\bAIza[0-9A-Za-z_-]{35}\b")),
    (
        "jwt",
        re.compile(r"\beyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}"),
    ),
)

# Registered synthetic test literals (exact match only). These are public
# test fixtures asserting that secret material is rejected or not echoed;
# none is a real credential.
REGISTERED_SYNTHETIC_LITERALS: dict[str, str] = {
    "sk-live-very-secret-value-123": (
        "synthetic test literal in crates/core/dao-config/tests/embedding_secret.rs"
    ),
    "sk-credential-secret": (
        "synthetic test literal in crates/core/dao-config/tests/embedding_secret.rs"
    ),
    "sk-standalone-inline-secret": (
        "synthetic test literal in crates/bins/dao-standalone/tests/cli.rs"
    ),
    "sk-inline-secret-value": (
        "synthetic test literal in crates/core/dao-memory/tests/assembly.rs"
    ),
}


def iter_files(root: Path):
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(name for name in dirnames if name not in SKIP_DIRS)
        for filename in sorted(filenames):
            path = Path(dirpath) / filename
            if path.is_symlink() or not path.is_file():
                continue
            yield path


def scan(root: Path) -> tuple[int, int, int, list[str], list[str]]:
    scanned = 0
    excluded = 0
    hits = 0
    findings: list[str] = []
    exclusions: list[str] = []
    for path in iter_files(root):
        try:
            text = path.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        scanned += 1
        rel = path.relative_to(root).as_posix()
        for line_no, line in enumerate(text.splitlines(), start=1):
            for rule_name, pattern in RULES:
                for match in pattern.finditer(line):
                    value = match.group(0)
                    if value in REGISTERED_SYNTHETIC_LITERALS:
                        excluded += 1
                        exclusions.append(
                            f"EXCLUDED: {rel}:{line_no}: rule={rule_name} "
                            f"literal={value} (synthetic test literal)"
                        )
                        continue
                    hits += 1
                    findings.append(
                        f"FAIL: {rel}:{line_no}: rule={rule_name} "
                        f"match={value[:4]}*** (len={len(value)})"
                    )
    return scanned, excluded, hits, findings, exclusions


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root",
        type=Path,
        default=ROOT,
        help="root directory to scan (default: repository root)",
    )
    args = parser.parse_args()
    root = args.root.resolve()

    print(f"secret_scan_version={SCANNER_VERSION} ruleset={RULESET_VERSION}")
    print(f"scanner=scripts/check-secrets.py (pinned, deterministic)")
    print(f"scan_root={root}")
    scanned, excluded, hits, findings, exclusions = scan(root)
    print(f"scanned_files={scanned}")
    print(f"registered_synthetic_literals_excluded={excluded}")
    for line in exclusions:
        print(line)
    print(f"secret_hits={hits}")
    for line in findings:
        print(line)
    print(f"RESULT={'FAIL' if hits else 'PASS'}")
    return 1 if hits else 0


if __name__ == "__main__":
    sys.exit(main())
