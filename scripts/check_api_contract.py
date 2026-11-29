#!/usr/bin/env python3
"""Enforce the public API contract described in docs/quality/api-stability.md.

The machine-readable mirror is scripts/api_contract.json. This script checks:

  1. contract manifest shape;
  2. workspace version + every path pin + every member package version;
  3. every workspace member is classified into exactly one stability tier;
  4. docs/quality/api-stability.md mirrors the manifest (tier table and the
     Stable symbol block);
  5. every Stable symbol still exists in cvkg-core with its declared kind;
  6. every #[deprecated] attribute carries `since`, a `note`, and an explicit
     `remove in X.Y.Z` version, except explicitly grandfathered legacy entries;
  7. every documented breaking change is traceable to a CHANGELOG section, and
     the current workspace version has a CHANGELOG section.

It is intentionally fail-closed for new violations: grandfathered deprecations
may only shrink. Exit status 1 means the public API contract is broken.
"""

from __future__ import annotations

import json
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "Cargo.toml"
CONTRACT_FILE = Path(__file__).resolve().parent / "api_contract.json"
DOC = ROOT / "docs" / "quality" / "api-stability.md"
SKIP_DIRS = {"target", ".git", "old", "pkg", "node_modules", ".hermes"}

TIER_KEYS = ("stable", "framework", "platform", "experimental")
KINDS = {"struct", "enum", "trait", "type", "union"}
SEMVER = re.compile(r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$")
IDENT = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*$")
REMOVAL = re.compile(r"remov\w*\s*(?:in|version|:)?\s*v?(\d+\.\d+\.\d+)", re.I)

SYMBOL_START = "<!-- stable-symbols:start -->"
SYMBOL_END = "<!-- stable-symbols:end -->"


def version_tuple(text: str) -> tuple[int, int, int]:
    core = text.split("-", 1)[0].split("+", 1)[0]
    return tuple(int(part) for part in core.split("."))  # type: ignore[return-value]


def load_contract(errors: list[str]) -> dict:
    try:
        contract = json.loads(CONTRACT_FILE.read_text())
    except (OSError, json.JSONDecodeError) as exc:
        errors.append(f"cannot read {CONTRACT_FILE.relative_to(ROOT)}: {exc}")
        return {}
    if contract.get("schema") != 1:
        errors.append("api_contract.json: 'schema' must be 1")
    tiers = contract.get("tiers")
    if not isinstance(tiers, dict) or set(tiers) != set(TIER_KEYS):
        errors.append(
            f"api_contract.json: 'tiers' must define exactly {', '.join(TIER_KEYS)}"
        )
        return contract
    seen: set[str] = set()
    for tier in TIER_KEYS:
        names = tiers.get(tier, [])
        if not isinstance(names, list) or not names:
            errors.append(f"api_contract.json: tier '{tier}' must be a non-empty list")
            continue
        for name in names:
            if not isinstance(name, str) or not IDENT.match(name.replace("-", "_")):
                errors.append(f"api_contract.json: invalid crate name {name!r} in '{tier}'")
            if name in seen:
                errors.append(f"api_contract.json: crate {name!r} appears in more than one tier")
            seen.add(name)
    symbols = contract.get("stable_symbols")
    if not isinstance(symbols, list) or not symbols:
        errors.append("api_contract.json: 'stable_symbols' must be a non-empty list")
    else:
        for symbol in symbols:
            if not isinstance(symbol, dict):
                errors.append(f"api_contract.json: bad stable symbol {symbol!r}")
                continue
            kind, name, crate = symbol.get("kind"), symbol.get("name"), symbol.get("crate")
            if kind not in KINDS:
                errors.append(f"api_contract.json: bad kind {kind!r} for stable symbol {name!r}")
            if not isinstance(name, str) or not IDENT.match(name):
                errors.append(f"api_contract.json: bad stable symbol name {name!r}")
            if not isinstance(crate, str):
                errors.append(f"api_contract.json: stable symbol {name!r} has no crate")
    return contract


def workspace_state(errors: list[str]) -> tuple[str, dict[str, tuple[Path, str]]]:
    data = tomllib.loads(MANIFEST.read_text())
    expected = data.get("workspace", {}).get("package", {}).get("version", "")
    if not SEMVER.match(expected):
        errors.append(f"Cargo.toml: invalid [workspace.package] version {expected!r}")
        return expected, {}

    members: dict[str, tuple[Path, str]] = {}
    for member in data.get("workspace", {}).get("members", []):
        manifest = ROOT / member / "Cargo.toml"
        if not manifest.exists():
            errors.append(f"Cargo.toml: workspace member {member!r} has no Cargo.toml")
            continue
        package = tomllib.loads(manifest.read_text()).get("package", {})
        name = package.get("name", "")
        version = package.get("version")
        if isinstance(version, dict):
            ok = version.get("workspace") is True
        else:
            ok = version == expected
        if not ok:
            errors.append(
                f"{manifest.relative_to(ROOT)}: package version {version!r} "
                f"does not match workspace version {expected}"
            )
        if name in members:
            errors.append(f"Cargo.toml: duplicate package name {name!r}")
        members[name] = (manifest.parent, name)

    # Same rule as scripts/check_version_pins.py: a path dep pinned to a stale
    # version resolves to the stale published crate once `path` is stripped.
    for manifest in sorted(ROOT.glob("**/Cargo.toml")):
        if SKIP_DIRS & set(manifest.parts):
            continue
        for lineno, line in enumerate(manifest.read_text().splitlines(), 1):
            if "cvkg" not in line or "path" not in line:
                continue
            match = re.search(r'version\s*=\s*"([^"]+)"', line)
            if match and match.group(1) != expected:
                errors.append(
                    f"{manifest.relative_to(ROOT)}:{lineno}: path pin {match.group(1)} "
                    f"!= workspace version {expected}: {line.strip()}"
                )
    return expected, members


def doc_tables(errors: list[str]) -> tuple[dict[str, set[str]], set[tuple[str, str]]]:
    try:
        text = DOC.read_text()
    except OSError as exc:
        errors.append(f"cannot read {DOC.relative_to(ROOT)}: {exc}")
        return {}, set()

    tiers: dict[str, set[str]] = {key: set() for key in TIER_KEYS}
    for line in text.splitlines():
        if not line.startswith("|"):
            continue
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if len(cells) < 4 or cells[0] not in {f"`{k}`" for k in TIER_KEYS}:
            continue
        tier = cells[0].strip("`")
        tiers[tier].update(re.findall(r"`([^`]+)`", cells[2]))

    if SYMBOL_START not in text or SYMBOL_END not in text:
        errors.append(
            f"{DOC.relative_to(ROOT)}: missing {SYMBOL_START} / {SYMBOL_END} markers"
        )
        return tiers, set()
    block = text.split(SYMBOL_START, 1)[1].split(SYMBOL_END, 1)[0]
    symbols: set[tuple[str, str]] = set()
    for line in block.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split()
        if len(parts) != 2:
            errors.append(
                f"{DOC.relative_to(ROOT)}: malformed stable symbol line {line!r} "
                "(expected 'kind Name')"
            )
            continue
        symbols.add((parts[0], parts[1]))
    return tiers, symbols


def source_files(members: dict[str, tuple[Path, str]]) -> list[tuple[Path, str]]:
    files: list[tuple[Path, str]] = []
    for directory in sorted({path for path, _ in members.values()}):
        for path in directory.rglob("*.rs"):
            if "src" not in path.parts or SKIP_DIRS & set(path.parts):
                continue
            files.append((path, path.relative_to(ROOT).as_posix()))
    return files


def check_stable_symbols(
    contract: dict, members: dict[str, tuple[Path, str]], errors: list[str]
) -> list[str]:
    names: list[str] = []
    for symbol in contract.get("stable_symbols", []):
        kind, name, crate = symbol.get("kind"), symbol.get("name"), symbol.get("crate")
        names.append(name or "")
        if crate not in members:
            errors.append(f"stable symbol {name!r}: crate {crate!r} is not a workspace member")
            continue
        directory = members[crate][0]
        pattern = re.compile(rf"\bpub\s+{re.escape(kind)}\s+{re.escape(name)}\b")
        hits = [
            path.relative_to(ROOT).as_posix()
            for path in (directory / "src").rglob("*.rs")
            if pattern.search(path.read_text(errors="ignore"))
        ]
        if not hits:
            errors.append(
                f"stable symbol {kind} {name} not found as 'pub {kind} {name}' "
                f"under {directory.relative_to(ROOT).as_posix()}/src"
            )
    return names


def check_deprecations(
    contract: dict, sources: list[tuple[Path, str]], current: str, errors: list[str]
) -> None:
    legacy = {
        (item.get("path", ""), item.get("note", ""))
        for item in contract.get("deprecation", {}).get("legacy", [])
    }
    stale = set(legacy)
    found = 0
    for path, relpath in sources:
        text = path.read_text(errors="ignore")
        for match in re.finditer(r"#\[deprecated(?P<attrs>[^\]]*)\]", text):
            found += 1
            attrs = match.group("attrs")
            line = text.count("\n", 0, match.start()) + 1
            since_match = re.search(r'since\s*=\s*"([^"]+)"', attrs)
            note_match = re.search(r'note\s*=\s*"([^"]*)"', attrs)
            since = since_match.group(1) if since_match else ""
            note = note_match.group(1) if note_match else ""
            key = (relpath, note)
            reasons = []
            if not SEMVER.match(since):
                reasons.append("missing/invalid `since = \"X.Y.Z\"`")
            elif version_tuple(since) > version_tuple(current):
                reasons.append(f"`since` {since} is newer than workspace version {current}")
            if not note.strip():
                reasons.append("missing `note`")
            removal = REMOVAL.search(note)
            if not removal:
                reasons.append('note must declare `remove in X.Y.Z`')
            elif since and version_tuple(removal.group(1))[:2] <= version_tuple(since)[:2]:
                reasons.append(
                    f"removal version {removal.group(1)} must be at least one minor "
                    f"release after `since` {since}"
                )
            if key in legacy:
                stale.discard(key)
                if reasons:
                    print(f"grandfathered {relpath}:{line}: {'; '.join(reasons)}")
                else:
                    print(
                        f"RESOLVED legacy deprecation {relpath}:{line} - "
                        "remove its entry from api_contract.json"
                    )
                continue
            if not reasons:
                continue
            errors.append(f"{relpath}:{line}: #[deprecated] {'; '.join(reasons)}")
    for item in sorted(stale):
        print(f"STALE legacy deprecation entry (not found in source): {item}")
    if found == 0:
        print("no #[deprecated] attributes found in workspace source")


def check_breaking_changes(
    contract: dict, current: str, stable_names: list[str], errors: list[str]
) -> None:
    changelog = ROOT / contract.get("changelog", "CHANGELOG.md")
    try:
        text = changelog.read_text()
    except OSError as exc:
        errors.append(f"cannot read {changelog.relative_to(ROOT)}: {exc}")
        return
    sections: dict[str, str] = {}
    matches = list(re.finditer(r"^##\s+v?(\d+\.\d+\.\d+)\b", text, re.M))
    for index, match in enumerate(matches):
        end = matches[index + 1].start() if index + 1 < len(matches) else len(text)
        sections[match.group(1)] = text[match.end():end]
    if current not in sections:
        errors.append(
            f"{changelog.relative_to(ROOT)}: no release section for current version "
            f"v{current} (add one before tagging)"
        )
    for entry in contract.get("breaking_changes", []):
        if not isinstance(entry, dict):
            errors.append(f"api_contract.json: bad breaking_changes entry {entry!r}")
            continue
        version, surface, change = entry.get("version"), entry.get("surface"), entry.get("change")
        keyword, rationale = entry.get("changelog_keyword"), entry.get("rationale")
        action = entry.get("action")
        for field, value in (
            ("version", version),
            ("surface", surface),
            ("change", change),
            ("changelog_keyword", keyword),
            ("rationale", rationale),
        ):
            if not isinstance(value, str) or not value.strip():
                errors.append(f"api_contract.json: breaking change missing '{field}': {entry!r}")
        if action not in {"changed", "removed"}:
            errors.append(f"api_contract.json: breaking change has invalid action {action!r}")
        if action == "removed" and surface in stable_names:
            errors.append(
                f"api_contract.json: {surface!r} is declared removed but is still a "
                "Stable symbol - update both lists together"
            )
        if not isinstance(version, str) or not SEMVER.match(version):
            continue
        if version not in sections:
            errors.append(
                f"{changelog.relative_to(ROOT)}: breaking change {surface} claims "
                f"v{version} but that release has no section"
            )
        elif isinstance(keyword, str) and keyword.lower() not in sections[version].lower():
            errors.append(
                f"{changelog.relative_to(ROOT)} v{version}: breaking change {surface} "
                f"is undocumented (expected keyword {keyword!r})"
            )


def main() -> int:
    errors: list[str] = []
    contract = load_contract(errors)
    if not contract:
        for error in errors:
            print(f"FAIL {error}")
        return 1
    current, members = workspace_state(errors)
    doc_tiers, doc_symbols = doc_tables(errors)

    manifest_tiers = contract.get("tiers", {})
    for tier in TIER_KEYS:
        declared = set(manifest_tiers.get(tier, []))
        documented = doc_tiers.get(tier, set())
        if declared != documented:
            for crate in sorted(documented - declared):
                errors.append(f"api-stability.md tier '{tier}' lists {crate!r} absent from manifest")
            for crate in sorted(declared - documented):
                errors.append(f"api_contract.json tier '{tier}' lists {crate!r} absent from docs")

    classified = set().union(*(set(v) for v in manifest_tiers.values())) if manifest_tiers else set()
    for crate in sorted(set(members) - classified):
        errors.append(f"workspace member {crate!r} has no stability tier")
    for crate in sorted(classified - set(members)):
        errors.append(f"tier entry {crate!r} is not a workspace member")

    manifest_symbols = {
        (s.get("kind"), s.get("name"))
        for s in contract.get("stable_symbols", [])
        if isinstance(s, dict)
    }
    for kind, name in sorted(doc_symbols - manifest_symbols):
        errors.append(f"api-stability.md stable symbol '{kind} {name}' absent from manifest")
    for kind, name in sorted(manifest_symbols - doc_symbols):
        errors.append(f"api_contract.json stable symbol '{kind} {name}' absent from docs")

    stable_names = check_stable_symbols(contract, members, errors)
    check_deprecations(contract, source_files(members), current, errors)
    check_breaking_changes(contract, current, stable_names, errors)

    if errors:
        print("\n".join(f"FAIL {error}" for error in errors))
        print(f"API contract check failed with {len(errors)} error(s).")
        return 1
    print(
        f"OK API contract v{current}: {len(members)} crates classified, "
        f"{len(manifest_symbols)} stable symbols present, {len(contract['breaking_changes'])} "
        "breaking changes documented"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
