# cvkg-blocks

A plain-data block graph.

## Purpose

`BlockGraph` stores named block nodes and directed links between them by index. It is data only: no rendering and no layout.

```rust
use cvkg_blocks::BlockGraph;

let mut graph = BlockGraph::new();
let source = graph.add("text");
let sink = graph.add("image");
graph.link(source, sink).unwrap();

assert_eq!(graph.nodes().len(), 2);
assert_eq!(graph.edges(), 1);
```

## API

| Type | Methods |
|---|---|
| `BlockGraph` | `new()`, `add(kind) -> usize`, `link(from, to)`, `nodes()`, `links()`, `edges()` |
| `BlockGraphError` | `UnknownFrom`, `UnknownTo` |

`link` returns an error when either id is not in the graph.

## Boundaries

No cycle check, weights or traversal helpers; consumers build what they need on `nodes()` and `links()`. Visual graph editing lives in `cvkg-flow`.

## Testing

```bash
cargo test -p cvkg-blocks
```
