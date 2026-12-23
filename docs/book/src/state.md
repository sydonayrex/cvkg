# State and reactivity

CVKG has two layers of state:

| Layer | Type | Use it for |
|---|---|---|
| App-facing signals | `Signal<T>` (`cvkg-vdom`) | ordinary app state in views |
| Engine primitives | `State<T>` / `Binding<T>` (`cvkg-core`) | shared state across threads, engine authors |

## Signals

```rust
let count: Signal<i32> = use_signal(|| 0);
count.get();      // read
count.set(1);     // write, notifies subscribers
count.clone();    // cheap handle for closures
```

`create_effect` subscribes to the signals read inside it:

```rust
let count = use_signal(|| 0);
let seen = count.clone();
create_effect(move || {
    println!("count is {}", seen.get());
});
```

Inside a `View::body`, reading a signal registers the render as a subscriber,
so a `set` marks the view dirty and the VDOM diffs the result.

## Engine state

```rust
let count: State<u32> = State::new(0);
count.get();
count.set(42);       // atomic write + subscriber notification
```

`Binding<T>` is a read/write handle sharing the same storage as its
`State<T>`. See `docs/state-management.md` for the full pipeline from signal
to VDOM patch.

## Rules of thumb

- Keep state outside `body()`; `body()` must be pure.
- Clone handles into closures instead of capturing the whole component.
- Derive display values from state in `body()` instead of storing both.
- Prefer `Signal` in application code; reach for `State`/`Binding` when a
  value crosses a thread or you are writing engine-level code.

## Computed values

`ComputedSignal` caches a value derived from other signals; it recomputes only
when a dependency changes.

Next: [Components and the prelude](components.md).
