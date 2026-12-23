#!/usr/bin/env python3
"""Validate the tutorial book: SUMMARY links, orphan chapters and code fences."""

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BOOK = ROOT / "docs" / "book" / "src"
SUMMARY = BOOK / "SUMMARY.md"


def main() -> int:
    problems = []
    if not SUMMARY.is_file():
        print("missing docs/book/src/SUMMARY.md")
        return 1
    text = SUMMARY.read_text()
    linked = []
    for line in text.splitlines():
        if "](" not in line:
            continue
        target = line.split("](", 1)[1].split(")", 1)[0]
        linked.append(target)
        if not (BOOK / target).is_file():
            problems.append(f"SUMMARY links missing chapter: {target}")

    chapters = sorted(p.name for p in BOOK.glob("*.md") if p.name != "SUMMARY.md")
    for chapter in chapters:
        if chapter not in linked:
            problems.append(f"chapter not in SUMMARY: {chapter}")

    for chapter in chapters:
        body = (BOOK / chapter).read_text()
        if body.count("```") % 2 != 0:
            problems.append(f"unbalanced code fence: {chapter}")
        if not body.lstrip().startswith("# "):
            problems.append(f"chapter has no H1 title: {chapter}")

    for problem in problems:
        print(problem)
    if problems:
        return 1
    print(f"OK book: {len(chapters)} chapters, all linked, fences balanced")
    return 0


if __name__ == "__main__":
    sys.exit(main())
