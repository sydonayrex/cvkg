# Introduction

CVKG is a hardware-accelerated UI framework for Rust: a declarative view
system, a flexbox/grid layout engine, GPU and software renderers, spring
physics animation, an OKLCH design system, and a large component library.

This book is the single tutorial path through the project. It goes from a
running counter to the parts you need for a real application:

1. build a view and run it;
2. lay it out;
3. make it reactive;
4. find and compose components;
5. build forms, theme it, make it accessible;
6. test it, target the web or desktop, and contribute a component.

Deeper reference material lives beside this book:

- `COMPONENTS.md` (repository root) for every component;
- `docs/quality/api-stability.md` for what is guaranteed stable;
- `docs/ai-agent-quickstart.md` for an agent-oriented summary;
- `docs/audits/` for point-in-time audits and history.

## Prerequisites

- Rust 1.101 or later (`rust-version` in `Cargo.toml`).
- Linux system libraries for the native backend; see
  [Getting started](getting-started.md).

## How to read this book

Every chapter is self-contained and ends with the command that verifies it.
Code examples assume `use cvkg::prelude::*;`.
