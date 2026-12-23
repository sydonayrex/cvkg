# Generative UI

`cvkg-genui` is a dependency-light crate (`serde`, `serde_json`, `cvkg-core`)
for programs a model writes at runtime. It parses a compact statement language,
validates it against a declared library, evaluates it against reactive state,
and projects the result to generative UI protocol v1.0 envelopes when that protocol is needed.

## The pipeline

```text
source text
  -> parser (fences, comments, statements, streaming)
  -> materialization + schema validation (entry, props, errors)
  -> evaluator (expressions, built-ins, actions)
  -> runtime (state, forms, queries, mutations)
  -> host renderer (GenUiComponentRegistry) or protocol projection
```

## Declare a library

```rust
use cvkg_genui::GenUiLibrary;

let library = GenUiLibrary::from_library_json(&library_doc);
let param_map = library.compile(); // positional params + bindable props
let schema = library.to_json_schema();
let prompt = library.prompt(&Default::default());
```

`GenUiLibrary::prompt` produces a deterministic system prompt from the same
spec that validates the output, so the model and the parser never disagree.

## Parse and stream

```rust
use cvkg_genui::{parse, create_streaming_parser};

let result = parse(source, &param_map, library.root.as_deref());
assert!(result.root.is_some() || !result.meta.errors.is_empty());

let mut stream = create_streaming_parser(param_map.clone(), library.root.clone());
for chunk in chunks {
    stream.push(chunk, false);
}
let final_result = stream.get_result(true);
```

A parse result carries the entry tree, structured errors, unresolved names,
orphans, an `incomplete` flag, state defaults and `Query`/`Mutation`
statements.

## Run a program

```rust
use cvkg_genui::query::GenUiToolRegistry;
use cvkg_genui::runtime::{GenUiRuntime, GenUiRuntimeConfig};

let mut tools = GenUiToolRegistry::new();
tools.register("listTickets", |_args| {
    Ok(cvkg_genui::value::from_json(&serde_json::json!({ "rows": [] })))
});

let mut runtime = GenUiRuntime::new(GenUiRuntimeConfig::from_library(&library), tools);
runtime.load(source);

runtime.type_into("filter", "closed"); // a bindable Input writes $state
runtime.click("submit");                // runs the button's action plan
runtime.tick(30.0);                     // advances Query refreshSeconds timers
let events = runtime.take_events();     // host action events
```

State is a synchronous `$name` map with a revision counter; queries refetch when
their arguments change; mutations run only through `@Run` and reject a second
run while loading.

## Incremental edits

```rust
use cvkg_genui::merge::merge_statements;
use cvkg_genui::serialize::json_to_openui;

let merged = merge_statements(&current_program, &patch, "root");
let ejected = json_to_openui(&root_element, &param_map, None);
```

`name = null` deletes a statement; unreachable statements are garbage-collected
unless there is no `root`.

## Response envelope

```rust
use cvkg_genui::message::{build_message, parse_message, ParseMessageOptions};

let parsed = parse_message(&stored_response, ParseMessageOptions { streaming: true });
let content = parsed.content;   // program text, markers stripped
let context = parsed.context;   // optional JSON for the next turn
```

## Protocol projection (v1.0)

```rust
use cvkg_genui::a2ui::{project_program, ProjectionOptions};

let projection = project_program(&root_element, &ProjectionOptions::default());
for envelope in &projection.envelopes {
    // createSurface, updateComponents, updateDataModel
}
```

The module also parses renderer-to-agent action envelopes
(`parse_renderer_message`) and dispatches them into the runtime
(`dispatch_action`), and keeps a surface data model addressable by JSON
Pointer.

## Host rendering

The crate never depends on a renderer. Implement `GenUiComponentRegistry` in
your harness to turn evaluated elements into your own view type.

## Testing

The crate ships the generative UI 1.0 conformance fixtures as integration tests
(grammar, entry, errors, evaluation, state, actions, editing, streaming), the
interaction runner, streaming-equals-batch checks, renderer message cases
and unit tests:

```bash
cargo test -p cvkg-genui
```

Next: [Targets and platforms](targets.md).
