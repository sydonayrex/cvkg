#!/usr/bin/env python3
"""
CVKG Workspace Publisher Script
Determines the dependency order of workspace crates and publishes them sequentially.
Handles relaxing version constraints in dev-dependencies during the upload phase.
"""

import os
import re
import sys
import glob
import time
import tomllib
import argparse
import subprocess
from datetime import datetime, timezone

def extract_deps_from_toml(data):
    deps = set()

    def collect(table):
        if not isinstance(table, dict):
            return
        for section in ("dependencies", "build-dependencies"):
            sec = table.get(section)
            if isinstance(sec, dict):
                for dep_name in sec:
                    if dep_name == "cvkg" or dep_name.startswith("cvkg-"):
                        deps.add(dep_name)

    collect(data)
    targets = data.get("target")
    if isinstance(targets, dict):
        for target_cfg in targets.values():
            collect(target_cfg)

    return deps

def get_workspace_crates(root_dir):
    root_cargo = os.path.join(root_dir, "Cargo.toml")
    with open(root_cargo, "rb") as f:
        root_data = tomllib.load(f)

    workspace = root_data.get("workspace", {})
    workspace_version = workspace.get("package", {}).get("version", "0.1.0")
    members = workspace.get("members", [])

    member_dirs = []
    for member in members:
        pattern = os.path.join(root_dir, member)
        matches = sorted(glob.glob(pattern))
        if matches:
            member_dirs.extend(matches)
        elif os.path.isdir(pattern):
            member_dirs.append(pattern)

    crates = {}
    all_workspace_packages = set()
    for member_dir in member_dirs:
        cargo_path = os.path.join(member_dir, "Cargo.toml")
        if not os.path.isfile(cargo_path):
            continue
        try:
            with open(cargo_path, "rb") as f:
                data = tomllib.load(f)

            pkg = data.get("package", {})
            crate_name = pkg.get("name")
            if not crate_name:
                continue
            all_workspace_packages.add(crate_name)

            publish = pkg.get("publish", True)
            if publish is False or (isinstance(publish, list) and len(publish) == 0):
                continue

            deps = extract_deps_from_toml(data)
            crates[crate_name] = {
                "path": member_dir,
                "deps": deps,
            }
        except Exception as e:
            print(f"Warning: Could not parse {cargo_path}: {e}", file=sys.stderr)

    private_crates = all_workspace_packages - set(crates.keys())
    return crates, private_crates, workspace_version

def topological_sort(crates):
    in_degree = {name: 0 for name in crates}
    adj = {name: [] for name in crates}

    for name, info in crates.items():
        for dep in info['deps']:
            if dep in crates:
                adj[dep].append(name)
                in_degree[name] += 1

    queue = [name for name, deg in in_degree.items() if deg == 0]
    order = []

    while queue:
        queue.sort()
        curr = queue.pop(0)
        order.append(curr)
        for neighbor in adj[curr]:
            in_degree[neighbor] -= 1
            if in_degree[neighbor] == 0:
                queue.append(neighbor)

    if len(order) != len(crates):
        remaining = [name for name, deg in in_degree.items() if deg > 0]
        raise ValueError(f"Cycle detected or unresolvable dependencies in: {remaining}")

    return order

def prepare_for_publish(cargo_path, workspace_packages, private_crates, workspace_version):
    """Relax version constraints and strip private dev-dependencies."""
    with open(cargo_path, 'r', encoding='utf-8') as f:
        content = f.read()

    backup_path = cargo_path + ".bak"
    with open(backup_path, 'w', encoding='utf-8') as f:
        f.write(content)

    lines = content.splitlines()
    new_lines = []
    in_dev_deps = False
    table_dep = None
    skip_private_table = False
    workspace = set(workspace_packages)
    private = set(private_crates)
    version_req = f">={workspace_version}"

    for line in lines:
        stripped = line.strip()
        indent = line[: len(line) - len(line.lstrip())]

        # Section headers switch the parsing mode.
        if stripped.startswith('[') and stripped.endswith(']'):
            in_dev_deps = 'dev-dependencies' in stripped
            table_dep = None
            skip_private_table = False
            if in_dev_deps:
                match = re.search(r'dev-dependencies\.([A-Za-z0-9_-]+)', stripped)
                if match:
                    table_dep = match.group(1)
                    if table_dep in private:
                        skip_private_table = True
                        continue
            new_lines.append(line)
            continue

        if skip_private_table:
            continue

        if not in_dev_deps:
            new_lines.append(line)
            continue

        # Table form: [dev-dependencies.cvkg-x] followed by version/workspace.
        if table_dep is not None:
            if table_dep in private:
                continue
            if table_dep in workspace and re.match(
                r'^(version|workspace)\s*=', stripped
            ):
                new_lines.append(f'{indent}version = "{version_req}"')
                continue
            new_lines.append(line)
            continue

        # Inline form: cvkg-x = "..." or cvkg-x = { ... }.
        name_match = re.match(r'([A-Za-z0-9_-]+)\s*=', stripped)
        name = name_match.group(1) if name_match else None
        if name and name in private:
            continue
        if name and name in workspace:
            if re.search(r'\bworkspace\s*=\s*true\b', stripped):
                new_lines.append(
                    re.sub(r'\bworkspace\s*=\s*true\b', f'version = "{version_req}"', line)
                )
                continue
            if re.search(r'version\s*=\s*"', stripped):
                new_lines.append(
                    re.sub(r'version\s*=\s*"[^"]*"', f'version = "{version_req}"', line)
                )
                continue
            if stripped.endswith('"'):
                new_lines.append(
                    re.sub(r'=\s*".*"$', f'= "{version_req}"', line)
                )
                continue
        new_lines.append(line)

    with open(cargo_path, 'w', encoding='utf-8') as f:
        f.write('\n'.join(new_lines) + ('\n' if content.endswith('\n') else ''))

def restore_cargo_toml(cargo_path):
    backup_path = cargo_path + ".bak"
    if os.path.exists(backup_path):
        if os.path.exists(cargo_path):
            os.remove(cargo_path)
        os.rename(backup_path, cargo_path)

def main():
    parser = argparse.ArgumentParser(description="Publish CVKG workspace crates in dependency order.")
    parser.add_argument("--dry-run", action="store_true", help="Perform a dry-run publish.")
    parser.add_argument("--no-verify", action="store_true", help="Do not verify contents of the package (useful for local dry-runs).")
    parser.add_argument("--allow-dirty", action="store_true", help="Allow publishing with a dirty git working tree.")
    parser.add_argument("--token", type=str, help="API token to use when publishing.")
    parser.add_argument("--yes", action="store_true", help="Skip confirmation prompt.")

    args = parser.parse_args()
    workspace_root = os.path.abspath(os.path.dirname(__file__))

    git_status = subprocess.run(
        ["git", "status", "--porcelain"],
        cwd=workspace_root,
        capture_output=True,
        text=True,
    )
    if git_status.returncode == 0 and git_status.stdout.strip():
        if not args.allow_dirty:
            print(
                "Error: Git working tree is dirty. Commit or stash changes, or pass --allow-dirty.",
                file=sys.stderr,
            )
            sys.exit(1)
        print("Warning: Git working tree is dirty (--allow-dirty specified).", file=sys.stderr)

    try:
        crates, private_crates, workspace_version = get_workspace_crates(workspace_root)
        order = topological_sort(crates)
    except Exception as e:
        print(f"Error sorting workspace: {e}", file=sys.stderr)
        sys.exit(1)

    print(f"Resolved Publishing Order (workspace version {workspace_version}):")
    for i, name in enumerate(order, 1):
        print(f"  {i:2d}. {name}")

    print(f"\nPrivate / Non-publishable Crates: {sorted(private_crates)}")
    print("  (These will be stripped from dev-dependencies)")

    cmd_base = ["cargo", "publish"]
    if args.no_verify:
        cmd_base.append("--no-verify")
    if args.allow_dirty:
        cmd_base.append("--allow-dirty")
    if args.dry_run:
        cmd_base.append("--dry-run")
    publish_env = os.environ.copy()
    if args.token:
        publish_env["CARGO_REGISTRY_TOKEN"] = args.token

    print(f"\nCommand: {' '.join(cmd_base)}")

    if not args.yes:
        confirm = input("Proceed? [y/N]: ").strip().lower()
        if confirm != 'y':
            print("Aborted.")
            sys.exit(0)

    for name in order:
        crate_info = crates[name]
        path = crate_info['path']
        cargo_path = os.path.join(path, "Cargo.toml")

        print(f"\nPublishing {name} from {path}...")

        prepare_for_publish(cargo_path, set(crates.keys()), private_crates, workspace_version)

        try:
            max_retries = 5
            for attempt in range(max_retries):
                res = subprocess.run(cmd_base, cwd=path, env=publish_env, capture_output=True, text=True)
                if res.stdout:
                    print(res.stdout)
                if res.stderr:
                    print(res.stderr, file=sys.stderr)

                if res.returncode == 0:
                    print(f"  -> {name} published successfully")
                    break

                combined = res.stdout + res.stderr
                if any(x in combined for x in ["already uploaded", "already published", "already exists"]):
                    print(f"  -> {name} already published, skipping.")
                    break

                rate_limit_match = re.search(
                    r'try again after ([A-Za-z]+,\s+\d+\s+[A-Za-z]+\s+\d+\s+[\d:]+\s+GMT)',
                    combined
                )
                if rate_limit_match and attempt < max_retries - 1:
                    retry_str = rate_limit_match.group(1)
                    try:
                        retry_dt = datetime.strptime(retry_str, "%a, %d %b %Y %H:%M:%S GMT").replace(tzinfo=timezone.utc)
                        now = datetime.now(timezone.utc)
                        wait = max(0, (retry_dt - now).total_seconds()) + 5
                    except ValueError:
                        wait = 30
                    print(f"  Rate-limited. Retrying in {wait:.0f}s... ({attempt + 2}/{max_retries})")
                    time.sleep(wait)
                    continue

                print(f"Error: Failed to publish {name}", file=sys.stderr)
                sys.exit(res.returncode)
        finally:
            restore_cargo_toml(cargo_path)

    print("\nAll crates processed successfully!")

if __name__ == "__main__":
    main()