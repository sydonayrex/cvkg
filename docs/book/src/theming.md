# Theming and design tokens

The theme engine lives in `cvkg-themes` and is built on OKLCH: a perceptual
color space where changing lightness keeps hue and chroma consistent.

## Themes

```rust
use cvkg_themes::Theme;

let light = Theme::light();
let dark = Theme::dark();
let toggled = dark.toggle();
```

Ready-made themes include `dark()`, `light()`, `business_light()` and
`marketing_light()`; `from_seed(OklchColor)` derives a whole palette from one
brand color.

## Brand-driven themes

```rust
use cvkg_themes::ThemeBuilder;

let theme = ThemeBuilder::from_brand_hex("#0057B8").build();
```

`ThemeBuilder` also exposes `primary_hex`, `from_theme` and the scale
overrides.

## What a theme carries

| Field | Purpose |
|---|---|
| `SemanticColors` | surface, text, accent, border, state colors |
| `TypographyScale` | font sizes and line heights |
| `RadiusScale` | corner radii |
| `SpacingScale` | spacing steps |
| `MotionScale` | durations and easing |
| `Density` | compact / default / spacious multipliers |
| `AccessibilityOverrides` | high contrast, reduced transparency |

`Theme::is_dark()`, `Theme::glassmorphism_enabled()` and
`Theme::validate_accessibility()` (APCA contrast results) are available at
runtime.

## Tokens

A theme exports design tokens for other tools:

```bash
cvkg tokens --format css --output tokens.css     # CSS custom properties
cvkg tokens --format figma --output tokens.json  # Figma Tokens
cvkg tokens --format swift --output Theme.swift  # Swift constants
cvkg tokens --format json --output tokens.json   # plain JSON
```

The CSS output is ready for Tailwind v4's `@theme` directive. See
`docs/design-token-export.md` for the formats.

## Gallery

The gallery renders every showcase in light, dark and high-contrast modes and
lets you scale the viewport. Use it to check a theme change against real
components:

```bash
cargo run -p cvkg-gallery
```

Next: [Accessibility](accessibility.md).
