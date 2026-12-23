# cvkg-genui

The generative UI program layer for CVKG: a dependency-light crate (`serde`, `serde_json`, `cvkg-core`) that turns a model-written program into a validated, evaluated element tree the host renders.

## What it does

- **Parse** (`parser`): fenced-program extraction, comment stripping, statement splitting with implicit string/bracket closing for streaming, entry selection (`root` or the first root-component call), orphans/unresolved metadata and structured error recovery.
- **Validate** (`validation`, `library`): components and calls checked against a declared library. The library compiles to a positional parameter map and can emit its JSON Schema and a deterministic system prompt.
- **Evaluate** (`evaluator`): expressions, built-ins, `@Each`, library functions, bindable props and deferred action plans.
- **Run** (`runtime`, `query`, `state`, `validation_rules`): a synchronous `$state` store, form fields, ordered actions with host events, and `Query`/`Mutation` lifecycles over a host tool registry.
- **Edit** (`merge`, `serialize`): patch merge by statement name, deletion, unreachable GC and ejection back to source.
- **Transport** (`message`, `a2ui`): the `]]>openui:` response envelope codec and the generative UI protocol (v1.0) projection core: agent-to-renderer envelopes and renderer-to-agent actions.

Rendering is a host concern: implement `registry::GenUiComponentRegistry` to map evaluated elements to your view type.

## Module map

| Module | Contents |
|---|---|
| `tokens`, `ast`, `expressions`, `statements` | Lexer, AST, Pratt parser, statement split/auto-close |
| `parser` | `parse`, `StreamParser`, fences and comments |
| `materialize`, `validation` | Schema-aware lowering, error objects, signatures |
| `library`, `prompt` | Library declarations, param compilation, prompt generation |
| `evaluator`, `builtins` | Runtime expression evaluation and built-in functions |
| `state`, `query`, `runtime` | State store, tool/query lifecycle, program runtime |
| `validation_rules` (+ `regex`) | Form validation rules and a small pattern engine |
| `merge`, `serialize` | Incremental edits and source ejection |
| `message`, `a2ui` | Envelope codec and protocol projection |
| `summary`, `registry` | Canonical tree summary and host rendering seam |

## Usage

```rust
use cvkg_genui::GenUiLibrary;

let library = GenUiLibrary::from_library_json(&library_doc);
let param_map = library.compile();
let result = cvkg_genui::parse(source, &param_map, library.root.as_deref());
```

Streaming:

```rust
let mut stream = cvkg_genui::create_streaming_parser(param_map.clone(), library.root.clone());
for chunk in chunks {
    stream.push(chunk, false);
}
let final_result = stream.get_result(true);
```

Running a program (state, forms, tools, actions):

```rust
use cvkg_genui::query::GenUiToolRegistry;
use cvkg_genui::runtime::{GenUiRuntime, GenUiRuntimeConfig};

let mut tools = GenUiToolRegistry::new();
tools.register("listTickets", |_args| {
    Ok(cvkg_genui::value::from_json(&serde_json::json!({ "rows": [] })))
});
let mut runtime = GenUiRuntime::new(GenUiRuntimeConfig::from_library(&library), tools);
runtime.load(source);
runtime.type_into("filter", "closed");
runtime.click("submit");
let events = runtime.take_events();
```

## Testing

`cargo test -p cvkg-genui` runs:

- the ported generative UI 1.0 conformance fixtures (`tests/fixtures/1.0`, from the MIT-licensed upstream fixture suite) across grammar, entry, errors, evaluation, state, actions, editing and streaming;
- the `interactions.json` runner (events, state, tool calls);
- a streaming-equals-batch property test over every fixture program;
- protocol projection, message codec, library/prompt, validation-rule and query lifecycle tests.

## Documentation

- [Tutorial: Generative UI](../docs/book/src/genui.md)
- [Tutorial book](../docs/book/src/SUMMARY.md)
- [API stability](../docs/quality/api-stability.md)
