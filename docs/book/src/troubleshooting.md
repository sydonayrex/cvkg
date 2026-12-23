# Troubleshooting

The full guide is `docs/troubleshooting.md`; these are the frequent failures.

## The WASM target is missing

```text
error[E0463]: can't find crate for `core`
```

```bash
rustup target add wasm32-unknown-unknown
```

## `wasm-pack` is not installed

```bash
curl https://rustwasm.github.io/wasm-pack/installer/init.sh -sSf | sh
```

## More than one renderer feature

Enabling `native` and `web` together produces conflicting backends. Use exactly
one.

## Bus error / out of memory during tests

Debug info in a constrained environment. The workspace sets `debug = 0` for
`dev` and `debug = 1` for `test`; do not override those in member crates.

## A version mismatch between CVKG crates

Every `cvkg-*` dependency must use the same version. Check:

```bash
python3 scripts/check_version_pins.py
```

## Component does not appear

Unreferenced statements are dropped: make sure the component is a child of the
root (or referenced from it). In generative-UI programs, check
`orphans` in the parse result.

## Component name not found

Look it up in `COMPONENTS.md` or the gallery. The English alias may differ from
the original Norse name (for example `MediaTimeline` vs `Timeline`).

## GPU rendering fails in CI or a container

Use the software renderer (`cvkg-render-software`) or a headless backend; a
virtual display may be required for the native backend.

## Docs and code disagree on a version

`python3 scripts/check_msrv.py` and `python3 scripts/check_version_pins.py`
are the source of truth checks.

Next: [Appendix: audits and history](audits.md).
