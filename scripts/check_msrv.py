#!/usr/bin/env python3
"""Fail when the MSRV stated in user-facing docs differs from the workspace manifest."""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "Cargo.toml"
DOCS = [ROOT / "README.md", ROOT / "docs" / "onboarding.md"]


def workspace_msrv() -> str:
    text = MANIFEST.read_text()
    section = text.split("[workspace.package]", 1)[1].split("\n[", 1)[0]
    match = re.search(r'^rust-version\s*=\s*"([^"]+)"', section, re.M)
    if not match:
        raise SystemExit("missing [workspace.package] rust-version")
    return match.group(1)


def main() -> int:
    expected = workspace_msrv()
    bad = []
    for doc in DOCS:
        text = doc.read_text()
        found = re.findall(r"Rust[^0-9\n]*([0-9]+\.[0-9]+)", text)
        if not found:
            bad.append(f"{doc.relative_to(ROOT)}: no MSRV statement")
            continue
        for version in found:
            if version != expected:
                bad.append(f"{doc.relative_to(ROOT)}: says {version}, manifest says {expected}")
    for line in bad:
        print(line)
    if bad:
        return 1
    print(f"OK MSRV {expected} matches README and onboarding")
    return 0


if __name__ == "__main__":
    sys.exit(main())
