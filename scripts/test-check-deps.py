#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
# Copyright (c) 2026 DSH-DAO
"""Regression tests for scripts/check-deps.py output decoding and JSON parsing.

Covers the Windows CI failure where cargo metadata emits UTF-8 containing byte
0x8d: on Windows the default cp1252 decode raises UnicodeDecodeError in the
subprocess reader thread (old check_output returned None and json.loads(None)
raised TypeError); on POSIX it raises UnicodeDecodeError directly. The fixed
runner captures bytes and decodes UTF-8 explicitly, reporting label, command
and decode error on failure.
"""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import subprocess
import sys
import threading
import unittest
from pathlib import Path

SCRIPT_PATH = Path(__file__).resolve().with_name("check-deps.py")
UTF8_PAYLOAD = '{"crate":"č","note":"UTF-8 byte 0x8d"}'


def load_check_deps():
    spec = importlib.util.spec_from_file_location("check_deps", SCRIPT_PATH)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class CheckDepsDecodingTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.module = load_check_deps()

    def _utf8_command(self) -> list[str]:
        hex_payload = UTF8_PAYLOAD.encode("utf-8").hex()
        code = f"import sys; sys.stdout.buffer.write(bytes.fromhex({hex_payload!r}))"
        return [sys.executable, "-c", code]

    def test_old_cp1252_decoding_fails_and_new_run_reads_utf8(self) -> None:
        payload_bytes = UTF8_PAYLOAD.encode("utf-8")
        self.assertIn(b"\x8d", payload_bytes)
        with self.assertRaises(UnicodeDecodeError):
            payload_bytes.decode("cp1252")

        command = self._utf8_command()
        # Simulate the old Windows default decode path (text=True without
        # encoding resolves to cp1252 there). POSIX raises UnicodeDecodeError
        # directly; Windows raises it in the reader thread and check_output
        # returns None, which made the old json.loads(None) path raise
        # TypeError.
        thread_errors: list[BaseException] = []
        original_excepthook = threading.excepthook
        threading.excepthook = lambda args: thread_errors.append(args.exc_value)
        old_output = None
        old_decode_error = None
        try:
            old_output = subprocess.check_output(
                command,
                text=True,
                encoding="cp1252",
                stderr=subprocess.PIPE,
            )
        except UnicodeDecodeError as exc:
            old_decode_error = exc
        finally:
            threading.excepthook = original_excepthook

        if old_decode_error is None:
            self.assertIsNone(old_output)
            self.assertTrue(
                any(isinstance(err, UnicodeDecodeError) for err in thread_errors)
            )
            with self.assertRaises(TypeError):
                json.loads(old_output)
        else:
            self.assertIsInstance(old_decode_error, UnicodeDecodeError)

        output = self.module.run(command, "utf8 payload")
        self.assertEqual(output, UTF8_PAYLOAD)
        parsed = self.module.parse_json(
            output,
            "cargo metadata (unfiltered)",
            command,
        )
        self.assertEqual(parsed, json.loads(UTF8_PAYLOAD))

    def test_run_rejects_invalid_utf8_with_diagnostic(self) -> None:
        command = [
            sys.executable,
            "-c",
            "import sys; sys.stdout.buffer.write(b'\\xff')",
        ]
        stderr = io.StringIO()
        with contextlib.redirect_stderr(stderr), self.assertRaises(SystemExit) as ctx:
            self.module.run(command, "bad payload")
        self.assertEqual(ctx.exception.code, 1)
        message = stderr.getvalue()
        self.assertIn("FAIL: bad payload stdout is not valid UTF-8", message)
        self.assertIn("can't decode byte 0xff", message)
        self.assertIn(" ".join(command), message)

    def test_parse_json_rejects_non_object_with_diagnostic(self) -> None:
        cases = (("[]", "list"), ("null", "NoneType"), ("1", "int"))
        for payload, expected_type in cases:
            with self.subTest(payload=payload):
                stderr = io.StringIO()
                with contextlib.redirect_stderr(stderr), self.assertRaises(SystemExit) as ctx:
                    self.module.parse_json(
                        payload,
                        "cargo metadata (unfiltered)",
                        ["cargo", "metadata"],
                    )
                self.assertEqual(ctx.exception.code, 1)
                message = stderr.getvalue()
                self.assertIn("FAIL: cargo metadata (unfiltered) expected JSON object", message)
                self.assertIn(f"got {expected_type}", message)
                self.assertIn("cargo metadata", message)

    def test_parse_json_accepts_object(self) -> None:
        parsed = self.module.parse_json(
            '{"packages":[],"workspace_members":[]}',
            "cargo metadata (unfiltered)",
            ["cargo", "metadata"],
        )
        self.assertEqual(parsed, {"packages": [], "workspace_members": []})


if __name__ == "__main__":
    unittest.main(verbosity=2)
