# Release policy

CVKG releases one version for the whole workspace. Application consumers pin one tag for every `cvkg-*` dependency.

## Version source

`[workspace.package] version` in the root `Cargo.toml` is the only source. Every path dependency between workspace crates uses that exact version. `scripts/check_version_pins.py` fails when a pin differs. CI runs the script before compilation.

## Tags

- Use annotated Git tags named `vX.Y.Z`.
- Never move, delete, or reuse a tag. A correction gets a new version.
- Store release notes with the source in `CHANGELOG.md`. GitHub Releases carry the same notes.
- List the crates included in the tag. A release contains the crates present at that tag, not crates proposed in open pull requests.

## Compatibility

Patch releases keep public signatures, feature defaults, supported targets, minimum Rust version, and documented behavior stable. Minor releases may require consumer action and must include migration notes. The Stability tiers in `docs/quality/api-stability.md` define which surfaces promise compatibility, and `scripts/api_contract.json` is their machine-readable mirror.

The contract is enforced, not descriptive: `python3 scripts/check_api_contract.py` runs in the `ci` job before compilation and fails when a workspace member is unclassified, the docs and manifest disagree, a Stable symbol is missing, a new `#[deprecated]` lacks `since` / `note` / `remove in X.Y.Z`, or a breaking change has no matching `CHANGELOG.md` section.

- A **breaking change** is any removal, rename, signature change, or field
  removal on a Stable symbol, or a removal on a Framework/Platform crate.
- Every breaking change needs an entry in the `breaking_changes` ledger in
  `scripts/api_contract.json` and a release note in the version that ships it.
- A deprecation must advertise a removal version at least one minor release
  after its `since` version; patch releases never remove a public item.
- Changing a tier, a Stable symbol, or a deprecation entry requires updating
  both `docs/quality/api-stability.md` and `scripts/api_contract.json` in the
  same commit.

## Consumer contract

Use the same tag or commit for every CVKG dependency in one dependency graph. Mixed Git sources can create duplicate crate instances and incompatible Rust types. Commit the application `Cargo.lock` and build with `cargo build --locked`.

## Release steps

1. Run `python3 scripts/check_version_pins.py`.
2. Run `python3 scripts/check_api_contract.py`.
3. Run `cargo check --workspace --all-targets` and `cargo test --workspace --tests --lib`.
4. Update `CHANGELOG.md`, `docs/quality/api-stability.md`, and
   `scripts/api_contract.json` if a tier, Stable symbol, or deprecation changes.
5. Tag the reviewed commit and push the tag.

## v0.4.0

`v0.4.0` is a minor release. It introduces new crates and features while
keeping the existing renderer split and the `State<T>` compatibility path.
Consumers must move all workspace pins to `0.4.0` in the same commit. The
release notes live in `CHANGELOG.md`; the fresh review lives in
`plans/cross-review-2026-11-22-rerun.md`.

## v0.4.1

`v0.4.1` is a patch correction to `v0.4.0`. It completes the gallery frame-path
migration from Task 18 and keeps all public signatures stable. The tag
`v0.4.0` is immutable; consumers on `0.4.0` should move all pins to `0.4.1`
together.

## v0.4.2

`v0.4.2` is a patch correction to `v0.4.1`. It addresses the residual
cross-review caveats without changing public signatures. The `v0.4.1` tag is
immutable; move all pins to `0.4.2` together.

## v0.4.3

`v0.4.3` is a patch correction to `v0.4.2`. It keeps all public signatures
stable and only refreshes the web accessibility bridge. The `v0.4.2` tag is
immutable; move all pins to `0.4.3` together.

## v0.4.4

`v0.4.4` is a patch correction to `v0.4.3`. It adds browser-runner and ignore
changes without touching public Rust APIs. The `v0.4.3` tag is immutable; move
all pins to `0.4.4` together.

## v0.4.5

`v0.4.5` is a patch correction to `v0.4.4`. It removes the WebKit/iPhone CI
proxy without changing Rust APIs. The `v0.4.4` tag is immutable; move all pins
to `0.4.5` together.

## v0.4.6

`v0.4.6` is a patch correction to `v0.4.5`. It adds missing tests for plan
tasks 9 and 10 without changing Rust APIs. The `v0.4.5` tag is immutable; move
all pins to `0.4.6` together.
