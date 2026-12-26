# Custom fonts

CVKG bundles UI fonts (Jupiteroid, Noto Sans, Noto Sans Mono, Noto Serif, G.I.)
so apps render deterministically out of the box. To use your own typeface,
register it once from bytes or a file path.

## Register a font

```rust
// From a file path
cvkg::register_font_file(std::path::Path::new("fonts/MyFont.ttf"))?;

// Or from bytes (embedded or downloaded)
let bytes = std::fs::read("fonts/MyFont.ttf")?;
cvkg::register_font_bytes(&bytes)?;
```

Both functions return `Result<(), cvkg::runic_text::FontLoadError>`, which is
`Io` when the file cannot be read or `Parse` when the bytes lack a TrueType or
OpenType signature (`0x00010000`, `OTTO`, `true`, or `typ1`). Check or propagate
it before setting the family; an unregistered family falls back to a bundled
font rather than failing at render time.

Registration is global. All renderers (`GpuRenderer`, `SoftwareRenderer`,
`VNodeRenderer`), text measurement, and `Text::family(...)` use the same shared
`TextEngine`, so a single call applies to both layout sizing and rendering.

```mermaid
graph LR
    App["Your app<br/>register_font_bytes / register_font_file"] --> Config["Global FontConfig<br/>font bytes + default family"]
    Config --> Engine["Shared TextEngine<br/>via with_shared_engine"]
    Engine --> Gpu["GpuRenderer<br/>shape + rasterize"]
    Engine --> Soft["SoftwareRenderer<br/>shape + rasterize"]
    Engine --> Vdom["VNodeRenderer<br/>shape_rich_text"]
    Engine --> Measure["Text measurement<br/>cvkg-components, measure_text"]

    classDef input fill:#0d4a4f,stroke:#33ffff,color:#e8f0f7
    classDef core fill:#1b2733,stroke:#33ffff,color:#e8f0f7
    classDef sink fill:#18202b,stroke:#3a4552,color:#c9d4e0
    class App input
    class Config,Engine core
    class Gpu,Soft,Vdom,Measure sink
```

## Choose it as the default

```rust
cvkg::set_default_font_family("MyFont");
```

Views that do not specify a family now use `MyFont`. Individual views can still
override it:

```rust
Text::new("Heading").family("MyFont")
```

Call `cvkg::clear_default_font_family()` to restore the bundled default
(`Jupiteroid`), or `cvkg::clear_fonts()` to reset the whole registry.

## Per-renderer configuration

With the `gpu` feature enabled, `GpuRenderer` also accepts fonts declaratively
through `RendererConfig`:

```rust
use cvkg::render::RendererConfig;

let config = RendererConfig::default()
    .with_font_bytes(std::fs::read("fonts/MyFont.ttf")?)
    .with_default_font_family("MyFont");
renderer.set_config(config);
```

## System fonts

System font discovery is off by default to keep headless/CI renders
deterministic. Opt in with:

```rust
cvkg::set_load_system_fonts(true);
```

## Low-level API

`cvkg::runic_text` re-exports `cvkg_runic_text`, including `TextEngine`,
`load_font_file`, `load_font_bytes`, and `with_shared_engine`. For direct
integration tests or custom shaping pipelines:

```rust
cvkg::runic_text::with_shared_engine(|engine| {
    // &mut TextEngine with all registered fonts loaded
});
```

Note that `load_font_file` / `load_font_bytes` only validate the font magic
bytes and return a `FontHandle`; they do **not** register the font. Use
`register_font_file` / `register_font_bytes` to make a font available to CVKG.
