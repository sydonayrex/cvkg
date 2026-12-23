#!/usr/bin/env python3
"""Generate COMPONENTS.md - the curated CVKG component index.

Only types that actually implement ``View`` (directly or through the
``view_component!`` macro) are listed, under their standard English alias when
one exists. Aliases are read from ``pub type`` and ``pub use ... as ...``
declarations, so the index cannot drift from the code.

Usage:
    cd /D/rex/projects/cvkg
    python3 tools/gen_component_index.py > COMPONENTS.md
"""

import os
import re
import sys

ROOT = os.path.join(os.path.dirname(__file__), "..")
COMPONENTS_SRC = os.path.join(ROOT, "cvkg-components", "src")

# Top-level modules grouped into readable sections. Anything not listed falls
# under "Core Components"; subdirectories use their own name.
CATEGORIES = {
    "interactive": "Interactive Controls",
    "container": "Containers & Layout",
    "layout": "Containers & Layout",
    "feedback": "Feedback",
    "visual": "Visuals & Media",
    "chrome": "Chrome & Navigation",
    "game": "Game UI",
    "gpu_charts": "Charts",
    "landing": "Landing Pages",
    "effects": "Animation & Effects",
    "anim": "Animation & Effects",
    "accessibility": "Accessibility",
    "hlin_accessibility": "Accessibility",
    "a11y_inspector": "Accessibility",
    "a11y_beacon": "Accessibility",
    "devtools": "DevTools",
    "agent_chat": "AI & Agents",
    "ai_components": "AI & Agents",
    "ai_workflow_builder": "AI & Agents",
    "multi_agent_orchestrator": "AI & Agents",
    "prompt_forge": "AI & Agents",
    "docking_workspace": "Workspace & Docking",
    "data_grid": "Data Display",
    "form_controls": "Forms",
    "advanced_forms": "Forms",
    "form_binder": "Forms",
    "form_validation": "Forms",
    "dialog": "Overlays",
    "popover": "Overlays",
    "hover_card": "Overlays",
    "context_menu": "Overlays",
    "dropdown_menu": "Overlays",
    "tooltip": "Overlays",
    "toast": "Feedback",
    "sonner": "Feedback",
    "alert": "Feedback",
    "calendar": "Forms",
    "datepicker": "Forms",
    "file_tree": "Navigation",
    "breadcrumb": "Navigation",
    "navigation": "Navigation",
    "theme": "Theming",
    "theme_switch": "Theming",
    "njord_theme": "Theming",
    "shapes": "Primitives",
    "primitive": "Primitives",
    "layout_primitives": "Primitives",
    "grid": "Primitives",
    "gradient": "Primitives",
    "integration": "Integration",
    "ornamental": "Ornamental",
    "computed_signal": "Reactive State",
    "collaboration": "Collaboration",
}

CATEGORY_ORDER = [
    "Primitives",
    "Containers & Layout",
    "Interactive Controls",
    "Forms",
    "Data Display",
    "Charts",
    "Navigation",
    "Chrome & Navigation",
    "Overlays",
    "Feedback",
    "Visuals & Media",
    "Animation & Effects",
    "Theming",
    "Accessibility",
    "DevTools",
    "AI & Agents",
    "Workspace & Docking",
    "Collaboration",
    "Game UI",
    "Landing Pages",
    "Integration",
    "Ornamental",
    "Reactive State",
    "Core Components",
]


def read(path):
    with open(path, encoding="utf-8", errors="ignore") as handle:
        return handle.read()


def collect():
    """Return (descriptions, view types, aliases) from the component sources."""
    descriptions = {}
    views = set()
    aliases = {}
    modules = {}

    for dirpath, dirs, files in os.walk(COMPONENTS_SRC):
        dirs[:] = sorted(d for d in dirs if not d.startswith("_") and d != "__pycache__")
        for fname in sorted(files):
            if not fname.endswith(".rs"):
                continue
            path = os.path.join(dirpath, fname)
            rel = os.path.relpath(path, COMPONENTS_SRC).replace(os.sep, "/")
            module = rel[:-3]
            if module.endswith("/mod"):
                module = module[:-4]
            text = read(path)
            stripped = re.sub(r"/\*.*?\*/", "", text, flags=re.DOTALL)

            # Doc comment + pub struct/enum definitions.
            pattern = re.compile(
                r"(?P<doc>(?:///[^\n]*\n\s*)*)pub\s+(?:struct|enum)\s+(?P<name>\w+)"
            )
            for match in pattern.finditer(stripped):
                name = match.group("name")
                doc = []
                for line in (match.group("doc") or "").split("\n"):
                    line = re.sub(r"^\s*///\s?", "", line).strip()
                    if line and not line.startswith("#"):
                        doc.append(line)
                descriptions.setdefault(name, " ".join(doc))
                modules.setdefault(name, module)

            # Direct View implementations.
            for match in re.finditer(
                r"impl(?:<[^>]*>)?\s+(?:[\w:]+::)?View\s+for\s+(\w+)", stripped
            ):
                views.add(match.group(1))

            # `pub type English = Norse...` aliases.
            for match in re.finditer(r"pub\s+type\s+(\w+)\s*=\s*([\w:]+)", stripped):
                english, target = match.group(1), match.group(2)
                target = target.rsplit("::", 1)[-1]
                if english != target:
                    aliases[english] = target

            # `pub use Norse as English;` aliases.
            for match in re.finditer(r"pub\s+use\s+([\w:]+)\s+as\s+(\w+)\s*;", stripped):
                target, english = match.group(1).rsplit("::", 1)[-1], match.group(2)
                if english != target:
                    aliases[english] = target

    return descriptions, views, aliases, modules


def first_sentence(text, limit=140):
    text = text.strip()
    if not text:
        return ""
    # Stop at the first sentence period that is followed by a space or end.
    match = re.search(r"\.(?:\s|$)", text)
    if match:
        text = text[: match.start() + 1]
    if len(text) > limit:
        text = text[: limit - 1].rstrip() + "..."
    return text


def category_for(module):
    head = module.split("/")[0]
    if head in CATEGORIES:
        return CATEGORIES[head]
    if "/" in module:
        return CATEGORIES.get(module.split("/")[0], "Core Components")
    return CATEGORIES.get(head, "Core Components")


def main():
    descriptions, views, aliases, modules = collect()

    # Reverse alias map: Norse type -> English names.
    english = {}
    for eng, norse in aliases.items():
        english.setdefault(norse, []).append(eng)

    entries = []
    for name in sorted(views):
        if name.startswith("_") or name in ("Never",):
            continue
        module = modules.get(name, "")
        if not module:
            continue
        alias_names = sorted(english.get(name, []))
        display = alias_names[0] if alias_names else name
        entries.append(
            {
                "display": display,
                "norse": name,
                "aliases": alias_names[1:],
                "module": module,
                "description": first_sentence(descriptions.get(name, "")),
                "category": category_for(module),
            }
        )

    # One row per display name; keep the first (alphabetical by Norse) and note
    # when several types share an English name.
    seen = {}
    unique = []
    for entry in entries:
        key = entry["display"].lower()
        if key in seen:
            seen[key]["aliases"].append(entry["norse"])
            continue
        seen[key] = entry
        unique.append(entry)

    by_category = {}
    for entry in unique:
        by_category.setdefault(entry["category"], []).append(entry)

    ordered = [c for c in CATEGORY_ORDER if c in by_category]
    ordered += sorted(c for c in by_category if c not in CATEGORY_ORDER)

    out = []
    out.append("# CVKG Component Index")
    out.append("")
    out.append(
        f"*Auto-generated by `tools/gen_component_index.py` from the code. "
        f"Total: {len(unique)} components.*"
    )
    out.append("")
    out.append(
        "Every entry implements `cvkg_core::View`. Standard English names come "
        "first; the Norse type name follows in parentheses when an alias exists."
    )
    out.append("")
    for category in ordered:
        rows = sorted(by_category[category], key=lambda e: e["display"].lower())
        out.append(f"## {category}")
        out.append("")
        out.append("| Component | Description | Module |")
        out.append("|---|---|---|")
        for entry in rows:
            names = [f"**{entry['display']}**"]
            if entry["display"] != entry["norse"]:
                names.append(f"({entry['norse']})")
            for extra in entry["aliases"]:
                names.append(f"also `{extra}`")
            description = (entry["description"] or "*no description*").replace("|", "\\|")
            out.append(f"| {' '.join(names)} | {description} | `{entry['module']}` |")
        out.append("")
    out.append("## How to Use")
    out.append("")
    out.append("- Import everything through the prelude: `use cvkg::prelude::*;`")
    out.append("- Add a component's source to your project: `cvkg component add <Name>`")
    out.append("- Browse components with live variants: run the gallery (`cargo run -p cvkg-gallery`).")
    out.append("- Agent-oriented quickstart: `docs/ai-agent-quickstart.md`.")
    out.append("")
    sys.stdout.write("\n".join(out))


if __name__ == "__main__":
    main()
