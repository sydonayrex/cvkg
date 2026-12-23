# cvkg-genui

The generative-UI program layer for CVKG: a dependency-light crate
(`serde`, `serde_json`, `cvkg-core`) that turns a model-written,
generative UI language program into a validated, evaluated element tree the
host renders.

## What it does

- **Parse** (`parser`): fenced-program extraction, comment stripping, statement
  splitting with implicit string/bracket closing for streaming, entry
  selection (`root` or the first root-component call), orphans/unresolved
  metadata and structured error recovery.
- **Validate** (`validation`, `library`): components and calls checked against a
  declared library; the library compiles to a positional parameter map and can
  emit its JSON Schema and a deterministic system prompt.
- **Evaluate** (`evaluator`): expressions, built-ins, `@Each`, library
  functions, bindable props and deferred action plans.
- **Run** (`runtime`, `query`, `state`, `validation_rules`): a synchronous
  `$state` store, form fields, ordered actions with host events, and
  `Query`/`Mutation` lifecycles over a host tool registry.
- **Edit** (`merge`, `serialize`): patch merge by statement name, deletion,
  unreachable GC and ejection back to source.
- **Transport** (`message`, `a2ui`): the `]]>openui:` response envelope codec
  and the generative UI protocol projection core (agent-to-renderer envelopes and
  renderer-to-agent actions).

Rendering is a host concern: implement `registry::GenUiComponentRegistry` to
map evaluated elements to your view type.

## Testing

`cargo test -p cvkg-genui` runs the ported generative UI 1.0 conformance fixtures
(`tests/fixtures/1.0`, from the MIT-licensed upstream fixture suite), the
interactions runner, a streaming-equals-batch property test, protocol projection
tests, and the message/library/validation unit tests.
