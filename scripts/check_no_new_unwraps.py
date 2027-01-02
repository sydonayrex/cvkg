#!/usr/bin/env python3
"""Fail when non-test production unwrap/expect count increases above baseline.

Counts `.unwrap(` and `.expect(` in Rust source files under `*/src/**`.
Excludes `tests/`, `examples/`, `benches/`, and `demos/` paths.
This is a ratchet guard, not a claim of zero unwraps.
"""
from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
# Baseline captured after clippy-green hygiene pass. Reduce intentionally.
BASELINE = 335
PATTERN = re.compile(r"\.(unwrap|expect)\(")
CFG_TEST_RE = re.compile(r"#\[\s*cfg\s*\(\s*(?:test|all\s*\([^)]*\btest\b[^)]*\))\s*\)\s*\]")


def iter_prod_rs_files() -> list[pathlib.Path]:
    files: list[pathlib.Path] = []
    for path in ROOT.rglob("*.rs"):
        rel = path.relative_to(ROOT).as_posix()
        if "/src/" not in f"/{rel}" and not rel.startswith("src/"):
            continue
        if rel.startswith("demos/") or "/tests/" in f"/{rel}" or "/examples/" in f"/{rel}" or "/benches/" in f"/{rel}":
            continue
        # skip target
        if rel.startswith("target/"):
            continue
        files.append(path)
    return files


def main() -> int:
    total = 0
    offenders: list[tuple[str, int, str]] = []
    for path in iter_prod_rs_files():
        rel = path.relative_to(ROOT).as_posix()
        pending_cfg_test = False
        in_test_block = False
        brace_depth = 0
        for i, line in enumerate(path.read_text(encoding="utf-8", errors="ignore").splitlines(), 1):
            stripped = line.strip()
            if stripped.startswith("//"):
                continue
            code = line.split("//", 1)[0]
            if in_test_block:
                brace_depth += code.count("{") - code.count("}")
                if brace_depth <= 0:
                    in_test_block = False
                    brace_depth = 0
                continue
            if CFG_TEST_RE.search(code):
                pending_cfg_test = True
                opens = code.count("{")
                closes = code.count("}")
                if opens > 0:
                    brace_depth = opens - closes
                    if brace_depth > 0:
                        in_test_block = True
                    pending_cfg_test = False
                continue
            if pending_cfg_test:
                opens = code.count("{")
                closes = code.count("}")
                if opens > 0:
                    brace_depth = opens - closes
                    if brace_depth > 0:
                        in_test_block = True
                    pending_cfg_test = False
                    continue
                if ";" in code:
                    pending_cfg_test = False
                    continue
                continue
            m = PATTERN.search(code)
            if m:
                total += 1
                if len(offenders) < 20:
                    offenders.append((rel, i, stripped[:160]))
    print(f"prod unwrap/expect count: {total} (baseline {BASELINE})")
    if total > BASELINE:
        print("ERROR: unwrap/expect count increased. Convert new cases to Result/fallback or a documented invariant expect.")
        for rel, i, line in offenders:
            print(f"  {rel}:{i}: {line}")
        return 1
    if total < BASELINE:
        print(f"NOTE: count dropped; consider lowering BASELINE to {total} in scripts/check_no_new_unwraps.py")
    return 0


if __name__ == "__main__":
    sys.exit(main())
