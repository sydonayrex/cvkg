# CI Plan

**Audit recommendation #11.** Required CI infrastructure for the CVKG workspace.

## Toolchain matrix

| Tier | Channel | Platform | Purpose |
|------|---------|----------|---------|
| **Required** | `stable` (latest) | ubuntu-latest | Primary validation. Gates all merges. |
| **Informational** | `beta` | ubuntu-latest | Early warning for upcoming breakage. Non-blocking. |
| **Deferred** | `nightly` | — | Not included. CVKG uses Rust 2024 edition features (let chains, etc.) that are stable since Rust 1.85+. Nightly would add MSRV churn without benefit. |

## Required checks (gating, all must pass)

1. `cargo check --workspace` — zero compilation errors
2. `cargo test --workspace` — zero test failures
3. `cargo clippy --workspace --all-targets -- -D warnings` — zero clippy warnings (deny by default)
4. `cargo fmt -- --check` — zero formatting violations

## optional / informational checks (non-gating)

| Check | Reason deferred |
|-------|-----------------|
| `cargo audit` (security) | Requires `cargo-audit` install step; adds ~30s to CI. Add once workflow is stable. |
| Cross-platform (macOS, Windows) | System dependency matrix (GTK, webkit) makes multi-OS CI complex. Add in follow-up. |
| `cargo-deny` (license) | Not urgent; triage when publishing to crates.io. |
| MSRV pin | Declared in `[workspace.package] rust-version` (1.95) and verified against README/onboarding by `scripts/check_msrv.py`. |

## Trigger events

- `workflow_dispatch` only — CI runs are launched manually from the Actions tab.
  Push and pull-request triggers were intentionally disabled at the user's
  request; run the workflow explicitly when you want a gate result.

## Concurrency

Cancel in-progress runs for the same branch/PR to avoid wasting CI minutes on superseded commits.
