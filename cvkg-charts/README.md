# cvkg-charts

Chart data contracts.

## Purpose

The data types shared by chart producers and renderers: a named series of numeric samples and a chart made of one or more series.

```rust
use cvkg_charts::{Chart, ChartSeries};

let chart = Chart::new(vec![
    ChartSeries::new("revenue", vec![12.0, 18.0, 15.0]),
    ChartSeries::new("cost", vec![8.0, 9.0, 11.0]),
]);
assert_eq!(chart.max_value(), 18.0);
```

## API

| Type | Members |
|---|---|
| `ChartSeries` | `name: String`, `points: Vec<f32>`, `new(name, points)` |
| `Chart` | `series: Vec<ChartSeries>`, `new(series)`, `max_value()` |

## Boundaries

Data only. Drawing lives in `cvkg-components`' chart views and `cvkg-render-gpu`'s GPU chart paths; this crate has no renderer dependency.

## Testing

```bash
cargo test -p cvkg-charts
```
