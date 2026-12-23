# cvkg-hooks

Lightweight lifecycle hooks.

## Purpose

`Hook` holds an ordered set of callbacks and runs them on demand. It is the small building block behind mount, update and unmount-style hooks without pulling in a runtime.

```rust
use cvkg_hooks::Hook;

let mut hook = Hook::new();
hook.subscribe(|| println!("first"));
hook.subscribe(|| println!("second"));
hook.run(); // first, then second
```

## Boundaries

No scheduling, threading or state management: callbacks run synchronously, in subscription order, on `run()`. Higher-level reactivity lives in `cvkg-vdom`'s signals.

## API

| Type | Methods |
|---|---|
| `Hook` | `new()`, `subscribe(callback)`, `run()` |

`Hook` is `Default` and holds boxed `FnMut` callbacks.

## Testing

```bash
cargo test -p cvkg-hooks
```
