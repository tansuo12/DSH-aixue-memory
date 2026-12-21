#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
"""Dynamic SPDX/copyright header existence gate (T-L03).

Scans every Rust/Python/shell source file under:
  crates/**/*.rs, scripts/**/*.py, scripts/**/*.sh, fixtures/**/*.py
while excluding target/ build output and tests/fixtures/ data files.

Every scanned file must contain both markers in its first 5 lines:
  SPDX-License-Identifier: MIT
  Copyright (c) 2026 DSH-DAO

The SPDX identifier must be exactly MIT (an expression such as
"MIT OR Apache-2.0" or any other license is rejected). DSH-derived
attribution is verified separately and continuously by
scripts/check-license-registry.py.

This gate is independent from scripts/check-license-policy.py (which checks
package license expressions and the allowlist/copyleft policy). It exists so
new tasks do not need a fixed per-task header registry update.
"""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HEADER_LINES = 5
SCAN_PATTERNS = (
    "crates/**/*.rs",
    "scripts/**/*.py",
    "scripts/**/*.sh",
    "fixtures/**/*.py",
)
EXPECTED_SPDX_IDENTIFIER = "MIT"
SPDX_MARKER = "SPDX-License-Identifier:"
COPYRIGHT_MARKER = "Copyright (c) 2026 DSH-DAO"


def is_excluded(path: Path) -> bool:
    parts = path.parts
    if "target" in parts:
        return True
    for index in range(len(parts) - 1):
        if parts[index] == "tests" and parts[index + 1] == "fixtures":
            return True
    return False


def source_files() -> list[Path]:
    files: list[Path] = []
    for pattern in SCAN_PATTERNS:
        for path in ROOT.glob(pattern):
            if not path.is_file():
                continue
            rel = path.relative_to(ROOT)
            if is_excluded(rel):
                continue
            files.append(path)
    return sorted(files, key=lambda item: item.relative_to(ROOT).as_posix())


def check_header(path: Path) -> list[str]:
    head_lines = path.read_text(encoding="utf-8").splitlines()[:HEADER_LINES]
    problems: list[str] = []
    spdx_lines = [line for line in head_lines if SPDX_MARKER in line]
    if not spdx_lines:
        problems.append(f"missing {SPDX_MARKER}")
    else:
        value = spdx_lines[0].split(SPDX_MARKER, 1)[1].strip()
        if value != EXPECTED_SPDX_IDENTIFIER:
            problems.append(
                f"SPDX-License-Identifier must be exactly {EXPECTED_SPDX_IDENTIFIER} "
                f"(found {value!r})"
            )
    if not any(COPYRIGHT_MARKER in line for line in head_lines):
        problems.append(f"missing {COPYRIGHT_MARKER}")
    return problems


def main() -> int:
    print("spdx_header_gate=START")
    print(f"scan_scope={','.join(SCAN_PATTERNS)}")
    print("excluded=tests/fixtures/,target/")
    print(f"header_lines=first {HEADER_LINES}")
    print(f"spdx_identifier_exact={EXPECTED_SPDX_IDENTIFIER}")

    files = source_files()
    failures: list[tuple[str, list[str]]] = []
    for path in files:
        rel = path.relative_to(ROOT).as_posix()
        problems = check_header(path)
        if problems:
            failures.append((rel, problems))

    print(f"scanned_files={len(files)}")
    if failures:
        print(f"spdx_header_files=FAIL ({len(files) - len(failures)}/{len(files)})")
        for rel, problems in failures:
            print(f"FAIL: {rel}: {'; '.join(problems)}")
        print("RESULT=FAIL")
        return 1

    print(f"spdx_header_files=OK ({len(files)}/{len(files)})")
    print("RESULT=PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
