# Contributing

## Workspace layout

The workspace is split by responsibility:

| Tier | Crates |
|---|---|
| Core | `cvkg-core`, `cvkg-scene`, `cvkg-spatial`, `cvkg-vdom` |
| Layout & motion | `cvkg-layout`, `cvkg-anim`, `cvkg-physics`, `cvkg-flow` |
| Rendering | `cvkg-render-gpu`, `cvkg-render-native`, `cvkg-render-software`, `cvkg-compositor`, `cvkg-runic-text` |
| UI | `cvkg-components`, `cvkg-themes`, `cvkg-icons`, `cvkg-charts`, `cvkg-genui` |
| Platform & tooling | `cvkg-cli`, `cvkg-platform-*`, `cvkg-inputs`, `cvkg-webkit-server` |
| Facade & demos | `cvkg`, `cvkg-gallery`, `demos/*` |

Dependencies point downward only: `cvkg-core` never depends on `cvkg-components`.

## Adding a component

1. Implement `View` in `cvkg-components` (manual, `#[derive(View)]` or
   `#[view_component]`). See `docs/howto/create-component.md`.
2. Keep the existing naming style: if the type has a Norse name, export an
   English alias in `cvkg-components/src/lib.rs` and add it to the prelude.
3. Re-export the module from `lib.rs`.
4. Add a gallery entry: a `ComponentMeta::new(...)` with a live showcase in
   `cvkg-gallery/src/canvas.rs`, or rely on the docs-only entry generated from
   the component index.
5. Add tests in `cvkg-components/tests/` (render, interaction, accessibility).
6. Regenerate the index and gallery docs:

   ```bash
   python3 tools/gen_component_index.py > COMPONENTS.md
   python3 scripts/generate_gallery_docs.py
   ```

7. Run the gates:

   ```bash
   cargo check --workspace
   cargo test -p cvkg-components
   cargo clippy --workspace --all-targets -- -D warnings
   cargo fmt -- --check
   python3 scripts/check_version_pins.py
   python3 scripts/check_msrv.py
   python3 scripts/check_api_contract.py
   ```

## API stability

Crates are classified into `stable`, `framework`, `platform` and
`experimental` tiers in `docs/quality/api-stability.md`, mirrored by
`scripts/api_contract.json`. Adding or removing anything in the `stable` tier
requires the documented deprecation or breaking-change process.

## Releases

The workspace shares one version (`[workspace.package] version`). Tags are
annotated `vX.Y.Z`. See `docs/quality/release-policy.md` for the full steps and
the consumer contract.

## Docs

The tutorial is this book (`docs/book/src`); reference material stays in
`docs/`; historical audits live in `docs/audits/`.

Next: [Troubleshooting](troubleshooting.md).
