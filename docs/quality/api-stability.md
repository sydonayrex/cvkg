# Public API stability and versioning policy

Release mechanics live in `docs/quality/release-policy.md`. The machine-readable
mirror of this page is `scripts/api_contract.json`, enforced by
`scripts/check_api_contract.py` in the manual `ci` workflow. Both files are
authoritative: the checker fails when they disagree.

Status: adopted for the 0.3.x line (2026-11-22), extended to 0.4.x for `v0.4.0`.
Applies to **every** workspace member (46 packages, including the three demos).
This page is a contract, not guidance: a statement here is binding only if the
checker verifies it, and the checker verifies everything below.

## Version scheme

- All `cvkg-*` crates share one version from `[workspace.package] version` in the
  root `Cargo.toml`. The checker reads that value and requires:
  - every path dependency on a workspace crate to be pinned to it (the
    `check_version_pins.py` rule — a stale pin resolves to the stale published
    crate once `path` is stripped);
  - every member's `[package] version` to be either `version.workspace = true`
    or the same literal value;
  - `CHANGELOG.md` to contain a release section for the current version.
- Bump the whole workspace together. Never bump a single crate in isolation.
- Because the workspace is pre-1.0, **minor** versions are the compatibility
  boundary; patch versions are corrections only.

## Stability contract

The `Contract key` column below is parsed by `scripts/check_api_contract.py` and
must match `scripts/api_contract.json` exactly. A crate may appear in exactly
one tier. Adding a workspace member without classifying it fails CI.

| Contract key | Tier | Crates / surfaces | Semver guarantee |
|---|---|---|---|
| `stable` | Core | `cvkg-core` | No breaking change in a patch **or minor** release. Additive changes only. No field removal, no signature change, no new required trait method without a default body. |
| `framework` | Framework | `cvkg`, `cvkg-vdom`, `cvkg-scene`, `cvkg-layout`, `cvkg-anim`, `cvkg-components`, `cvkg-genui`, `cvkg-themes`, `cvkg-macros`, `cvkg-compositor`, `cvkg-svg-serialize`, `cvkg-svg-filters`, `cvkg-gltf`, `cvkg-render-3d-hierarchy`, `cvkg-spatial`, `cvkg-materials`, `cvkg-scheduler`, `cvkg-test`, `cvkg-hooks`, `cvkg-blocks`, `cvkg-charts`, `cvkg-stl`, `cvkg-icons`, `cvkg-runic-text` | Additive within a minor release. Behavior changes (layout offsets, ARIA state, theme token values) require a release-note entry and a regression test. Removals require a deprecation cycle. |
| `platform` | Rendering / platform | `cvkg-render-gpu`, `cvkg-render-native`, `cvkg-render-software`, `cvkg-render-3d`, `cvkg-inputs`, `cvkg-webkit-server`, `cvkg-cli`, `cvkg-platform-core`, `cvkg-platform-native`, `cvkg-platform-web`, `cvkg-export-raster` | Public signatures follow Framework rules. Functionality may be feature/target-gated; target-specific stubs must return a descriptive error, never silently succeed. |
| `experimental` | Experimental | `cvkg-gallery`, `cvkg-game-hud`, `cvkg-certification`, `cvkg-flow`, `cvkg-physics`, `cvkg-accessibility`, `cvkg-reflect`, `cvkg-telemetry`, `adele-web-demo`, `niflheim-wasi-demo`, `niflheim-web-demo`, `berserker`, `ui-replicas` | No compatibility guarantee. APIs may be removed or rewired in any release, including patches. |

Rules that remove ambiguity:

- **Default tier.** A new workspace member is Framework unless it is explicitly
  listed in `stable`, `platform`, or `experimental` above. Demos and
  application binaries are always Experimental.
- **Generated items.** `cvkg-macros` inherits the tier of the item it generates;
  its crate-level Framework classification is only for manifest coverage.
- **Hidden items.** Anything `#[doc(hidden)]` or behind an off-by-default
  feature is Experimental regardless of its crate's tier.
- **Deprecation state.** A deprecated item is not Stable even if its crate is:
  callers must treat it as removed at the advertised removal version.

### Stable symbol set

These are the named `cvkg-core` items that carry the hard no-breaking-change
guarantee. The block below is parsed by the checker and must match
`stable_symbols` in `scripts/api_contract.json`; each entry must still resolve
to `pub <kind> <name>` under `cvkg-core/src`. Removing or renaming one is a
breaking change and requires a `breaking_changes` ledger entry plus a
`CHANGELOG.md` note in the releasing version.

<!-- stable-symbols:start -->
# format: <kind> <name>
trait View
trait Renderer
enum Event
struct Rect
struct Size
struct AriaProperties
struct KeyShortcut
enum SdfShape
<!-- stable-symbols:end -->

The checker verifies presence and kind. It does not parse full signatures:
field/signature changes to these items are caught by code review and the
`cargo check` / `cargo test` gates, and must be declared in the ledger when
breaking.

## Deprecation policy

1. Add `#[deprecated(since = "A.B.C", note = "... remove in X.Y.Z ...")]`.
   All three parts are mandatory for a new deprecation: `since` must be a valid
   version not newer than the workspace version; `note` must be non-empty and
   must name the removal version as `remove in X.Y.Z`.
2. **Minimum notice:** `X.Y` must be strictly greater than `A.B` — at least one
   minor release boundary must pass between deprecation and removal. Patch
   releases never remove a public item.
3. Keep the old behavior for that whole notice period. Migrate all in-tree
   callers in the same change; no new callers of a deprecated item.
   `cargo clippy --workspace --all-targets -- -D warnings` must stay clean.
4. Update this page and the migration note in
   `docs/quality/fix-plan-status-*.md`. Removal requires updating both the
   stable symbol block (if applicable) and the `breaking_changes` ledger in
   `scripts/api_contract.json`, with a matching `CHANGELOG.md` section.

The checker scans every workspace `.rs` file under `src/`. A `#[deprecated]`
missing any required part fails with `file:line`. Five pre-existing
deprecations in `cvkg-components` lack `since` and a removal version; they are
grandfathered by exact `path` + `note` in `api_contract.json` and listed as
follow-up work. The grandfather list may only shrink: fixing an entry makes the
checker print `RESOLVED`, and it must then be deleted from the manifest. Any
*new* non-conforming deprecation fails immediately.

## Breaking-change ledger

`scripts/api_contract.json` has a `breaking_changes` list. Each entry requires
`version`, `surface`, `change`, `action` (`changed` or `removed`), `rationale`,
and `changelog_keyword`. The checker requires the named release section to
exist in `CHANGELOG.md` and to contain the keyword, so a breaking change cannot
be shipped without a release note. An item both listed as a Stable symbol and
declared `removed` is a contract contradiction and fails the check.

An undocumented removal of a Stable symbol fails at the earlier presence check
because the symbol disappears from source while remaining in the contract.

## Behavior that is not API

Rolling a golden image, regenerating a shader variant, or changing a token
value is not a signature change, but it is a user-visible behavior change:
record it in the release notes and pin it with a test where practical.

## Known residual exceptions (not yet conforming)

- `View::on_key_event` is declared but has no production dispatch call site;
  until G1 is closed, do not treat it as a supported extension point.
- Native-only crates on wasm currently expose compile-check stubs; they are
  Experimental tier on that target and must error, never silently succeed.
- `AriaProperties` fields are emitted through `register_a11y` in components;
  the `aria_properties` trait hook is not yet consumed by the VDOM bridge.
