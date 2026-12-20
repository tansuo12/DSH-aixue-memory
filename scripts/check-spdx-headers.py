#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
"""Dynamic SPDX/copyright header existence gate (T-L03).

Scans every Rust/Python/shell source file under:
  crates/**/*.rs, scripts/**/*.py, scripts/**/*.sh
while excluding target/ build output and tests/fixtures/ data files.

Every scanned file must contain both markers in its first 5 lines:
  SPDX-License-Identifier:
  Copyright (c) 2026 DSH-DAO

This gate is independent from scripts/check-license-policy.py (which checks
package license expressions and the allowlist/copyleft policy). It exists so
new tasks do not need a fixed per-task header registry update.
"""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HEADER_LINES = 5
REQUIRED_MARKERS = (
    "SPDX-License-Identifier:",
    "Copyright (c) 2026 DSH-DAO",
)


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
    for pattern in ("crates/**/*.rs", "scripts/**/*.py", "scripts/**/*.sh"):
        for path in ROOT.glob(pattern):
            if not path.is_file():
                continue
            rel = path.relative_to(ROOT)
            if is_excluded(rel):
                continue
            files.append(path)
    return sorted(files, key=lambda item: item.relative_to(ROOT).as_posix())


def main() -> int:
    print("spdx_header_gate=START")
    print("scan_scope=crates/**/*.rs,scripts/**/*.py,scripts/**/*.sh")
    print("excluded=tests/fixtures/,target/")
    print(f"header_lines=first {HEADER_LINES}")

    files = source_files()
    failures: list[tuple[str, list[str]]] = []
    for path in files:
        rel = path.relative_to(ROOT).as_posix()
        head = "\n".join(path.read_text(encoding="utf-8").splitlines()[:HEADER_LINES])
        missing = [marker for marker in REQUIRED_MARKERS if marker not in head]
        if missing:
            failures.append((rel, missing))

    print(f"scanned_files={len(files)}")
    if failures:
        print(f"spdx_header_files=FAIL ({len(files) - len(failures)}/{len(files)})")
        for rel, missing in failures:
            print(f"FAIL: {rel}: missing {', '.join(missing)}")
        print("RESULT=FAIL")
        return 1

    print(f"spdx_header_files=OK ({len(files)}/{len(files)})")
    print("RESULT=PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
