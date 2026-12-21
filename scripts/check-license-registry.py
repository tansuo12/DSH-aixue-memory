#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
"""Verify the DSH-DAO source & license registry (T-L01).

Responsibilities are intentionally narrow (one fact maintained once):
- Register/verify the own-code LICENSE, NOTICE, two upstream license texts,
  and the provenance ledger headings.
- Verify provenance classification (own vs DSH-derived) and the upstream
  derived-code declarations on DSH-derived files.
- Header existence is NOT re-implemented or re-counted here: this script calls
  scripts/check-spdx-headers.py and reuses its source scope and result. The
  header fact (scope, file counts, gate result) is owned by T-L03.

This script is an engineering registry check, not legal approval.
"""

from __future__ import annotations

import argparse
import importlib.util
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SPDX_GATE = ROOT / "scripts/check-spdx-headers.py"
DERIVED_PREFIXES = (
    "crates/core/dao-core/src/ledger/",
    "crates/core/dao-core/src/cold/",
)

REQUIRED_LICENSE = (
    "MIT License",
    "Copyright (c) 2026 DSH-DAO",
    "Contact: aixue.me/583208922@qq.com",
    "Permission is hereby granted, free of charge",
    'THE SOFTWARE IS PROVIDED "AS IS"',
)

REQUIRED_NOTICE = (
    "https://github.com/deepseek-ai/deepseek-harness",
    "9e7a0955611d0ce6ad198b8b750cbb90ee1d120b",
    "0.3.0-rc.4",
    "22a53e17f6b4c38096bfa655da76c46f2f9887b3",
    "bcee2666bcf997a1acbc3dcea5b8df3302d2622bd12a3b63b5a2f1d6f483163c",
    "b67e81ac97647270b3002d78532baf3a5b68cbc3",
    "2026-06-10T22:58:56+08:00",
    "Copyright (c) 2026, DeepSeek",
    "BSD 3-Clause License",
    "licenses/DSH-MIT.txt",
    "licenses/DSH-BSD-3-Clause.txt",
    "不隶属",
    "不主张任何官方认可或官方背书",
    "不构成法律意见",
)

REQUIRED_DSH_MIT = (
    "MIT License",
    "Copyright (c) 2026 DeepSeek",
    "Permission is hereby granted, free of charge",
)

REQUIRED_DSH_BSD3 = (
    "BSD 3-Clause License",
    "Copyright (c) 2026, DeepSeek",
    "Redistributions of source code must retain the above copyright notice",
    "Redistributions in binary form must reproduce the above copyright notice",
    "Neither the name of the copyright holder nor the names of its",
    "THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS",
)

REQUIRED_PROVENANCE = (
    "借鉴清单",
    "版权头",
    "依赖清单",
    "GPL",
    "AGPL",
    "未决项",
    "9e7a0955611d0ce6ad198b8b750cbb90ee1d120b",
    "b67e81ac97647270b3002d78532baf3a5b68cbc3",
    "bcee2666bcf997a1acbc3dcea5b8df3302d2622bd12a3b63b5a2f1d6f483163c",
)

# DSH-derived files must retain upstream attribution in the file header.
DERIVED_MARKERS = (
    "DSH-derived",
    "DeepSeek Harness",
    "Copyright (c) 2026 DeepSeek",
)


def check_parts(path: Path, parts: tuple[str, ...], failures: list[str]) -> None:
    if not path.exists():
        failures.append(f"missing file: {path.relative_to(ROOT)}")
        return
    text = path.read_text(encoding="utf-8")
    for part in parts:
        if part not in text:
            failures.append(f"{path.relative_to(ROOT)}: missing required text: {part!r}")


def load_spdx_gate():
    # Avoid writing scripts/__pycache__ while reusing the SPDX gate module.
    sys.dont_write_bytecode = True
    spec = importlib.util.spec_from_file_location("check_spdx_headers", SPDX_GATE)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {SPDX_GATE}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--emit-tsv",
        metavar="PATH",
        help="write per-file provenance classification rows as TSV",
    )
    parser.add_argument(
        "--root",
        type=Path,
        default=None,
        help="repository root to verify (default: repository root)",
    )
    args = parser.parse_args()

    global ROOT, SPDX_GATE
    if args.root is not None:
        ROOT = args.root.resolve()
        SPDX_GATE = ROOT / "scripts/check-spdx-headers.py"

    failures: list[str] = []

    check_parts(ROOT / "LICENSE", REQUIRED_LICENSE, failures)
    check_parts(ROOT / "NOTICE", REQUIRED_NOTICE, failures)
    check_parts(ROOT / "licenses/DSH-MIT.txt", REQUIRED_DSH_MIT, failures)
    check_parts(ROOT / "licenses/DSH-BSD-3-Clause.txt", REQUIRED_DSH_BSD3, failures)
    check_parts(ROOT / "docs/rust-rewrite/license-provenance.md", REQUIRED_PROVENANCE, failures)

    gate_exit = 1
    if not SPDX_GATE.exists():
        failures.append("missing scripts/check-spdx-headers.py (header gate is owned by T-L03)")
    else:
        gate = subprocess.run(
            [sys.executable, str(SPDX_GATE)],
            cwd=ROOT,
            capture_output=True,
            text=True,
        )
        gate_exit = gate.returncode
        if gate_exit != 0:
            failures.append(f"scripts/check-spdx-headers.py exited {gate_exit}")
            detail = (gate.stdout + gate.stderr).strip()
            if detail:
                failures.append(f"check-spdx-headers output: {detail}")

    rows: list[dict[str, str]] = []
    if SPDX_GATE.exists():
        try:
            gate_module = load_spdx_gate()
            files = gate_module.source_files()
        except Exception as exc:  # pragma: no cover - defensive registry failure
            failures.append(f"cannot reuse check-spdx-headers source scope: {exc}")
            files = []
        for path in files:
            rel = path.relative_to(ROOT).as_posix()
            derived = rel.startswith(DERIVED_PREFIXES)
            declaration = "n/a"
            if derived:
                head8 = "\n".join(path.read_text(encoding="utf-8").splitlines()[:8])
                missing = [marker for marker in DERIVED_MARKERS if marker not in head8]
                if missing:
                    declaration = "MISSING: " + ", ".join(missing)
                    failures.append(f"{rel}: DSH-derived declaration missing: {missing}")
                else:
                    declaration = "OK"
            rows.append(
                {
                    "path": rel,
                    "provenance_class": "dsh_derived" if derived else "own",
                    "derived_declaration": declaration,
                }
            )

    if args.emit_tsv:
        out = Path(args.emit_tsv)
        out.parent.mkdir(parents=True, exist_ok=True)
        columns = ("path", "provenance_class", "derived_declaration")
        with out.open("w", encoding="utf-8") as handle:
            handle.write("\t".join(columns) + "\n")
            for row in rows:
                handle.write("\t".join(row[col] for col in columns) + "\n")

    print("license_registry_check=START")
    print(f"header_existence=reused scripts/check-spdx-headers.py exit={gate_exit}")
    print("provenance_classification=own|dsh_derived")
    print("provenance_classification_source=scripts/check-spdx-headers.py source_files()")
    print("dsh_derived_declarations=OK" if not any("DSH-derived declaration missing" in f for f in failures) else "dsh_derived_declarations=FAIL")
    print("license=MIT copyright=Copyright (c) 2026 DSH-DAO")
    print("upstream_mit=9e7a0955611d0ce6ad198b8b750cbb90ee1d120b,22a53e17f6b4c38096bfa655da76c46f2f9887b3")
    print("upstream_bsd3=b67e81ac97647270b3002d78532baf3a5b68cbc3 Copyright (c) 2026, DeepSeek")
    print("two_timepoints_status=closed_by_user_authorization_2026-12-20")
    print("license_allowlist_status=pending_user_final_confirmation")
    print("legal_approval=not_claimed")
    if failures:
        print("RESULT=FAIL")
        for failure in failures:
            print(f"FAIL: {failure}")
        return 1
    print("RESULT=PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
