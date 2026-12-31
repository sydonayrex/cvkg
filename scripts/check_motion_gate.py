#!/usr/bin/env python3
"""Enforce the CVKG procedural motion gate and direction integration.

Checks:
1. Production code in `cvkg-components/src` routes reduced motion through the
   canonical `spring_hook::motion_gate` / `MotionGate`, not direct
   `cvkg_core::is_reduced_motion()` calls.
2. `cvkg-anim` exposes the beat-driven cut clock (`BeatTable`, `Shot`,
   `ScreeningHarness`) and caller-declared `MotionIntent` gate.
3. `docs/ANIMATION_VOCABULARY.md` documents the motion gate so the docs cannot
   drift from the implemented API.
"""
from __future__ import annotations

import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
ERRORS: list[str] = []


def check_component_gate() -> None:
    src = ROOT / "cvkg-components" / "src"
    for path in sorted(src.rglob("*.rs")):
        rel = path.relative_to(ROOT).as_posix()
        if rel.endswith("spring_hook.rs"):
            continue
        for lineno, line in enumerate(path.read_text().splitlines(), 1):
            stripped = line.strip()
            if stripped.startswith("//"):
                continue
            if "is_reduced_motion()" in stripped:
                ERRORS.append(
                    f"{rel}:{lineno}: use spring_hook::motion_gate(intent) "
                    "instead of direct is_reduced_motion()"
                )


def check_anim_api() -> None:
    lib = (ROOT / "cvkg-anim" / "src" / "lib.rs").read_text()
    for symbol in ["pub mod cut;", "pub mod direction;", "MotionIntent", "BeatTable"]:
        if symbol not in lib:
            ERRORS.append(f"cvkg-anim/src/lib.rs missing {symbol}")
    # Motion intent must be caller-declared, not inferred from Animation variants.
    for forbidden in ["fn motion_intent(&self)", "pub fn motion_intent(animation"]:
        if forbidden in lib or forbidden in (ROOT / "cvkg-anim" / "src" / "direction.rs").read_text():
            ERRORS.append(
                "static Animation-variant motion_intent classifier reintroduced; "
                "declare MotionIntent at the call site (MotionGate/ActiveAnimation::with_intent)"
            )
            break
    cut = (ROOT / "cvkg-anim" / "src" / "cut.rs").read_text()
    for symbol in ["pub struct Shot", "pub struct ScreeningHarness", "pub fn demo_procedural_short"]:
        if symbol not in cut:
            ERRORS.append(f"cvkg-anim/src/cut.rs missing {symbol}")


def check_vocabulary_doc() -> None:
    doc = (ROOT / "docs" / "ANIMATION_VOCABULARY.md").read_text()
    for term in ["MotionIntent", "MotionGate", "is_justified", "BeatTable"]:
        if term not in doc:
            ERRORS.append(f"docs/ANIMATION_VOCABULARY.md missing {term}")


def main() -> int:
    check_component_gate()
    check_anim_api()
    check_vocabulary_doc()
    if ERRORS:
        for error in ERRORS:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    print("motion gate OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
