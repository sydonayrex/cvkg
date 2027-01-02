//! Chart data contracts.

/// A named series of numeric samples.
#[derive(Clone, Debug)]
pub struct ChartSeries {
    pub name: String,
    pub points: Vec<f32>,
}

impl ChartSeries {
    pub fn new(name: impl Into<String>, points: Vec<f32>) -> Self {
        Self {
            name: name.into(),
            points,
        }
    }
}

/// A chart made of one or more series.
#[derive(Clone, Debug)]
pub struct Chart {
    pub series: Vec<ChartSeries>,
}

impl Chart {
    pub fn new(series: Vec<ChartSeries>) -> Self {
        Self { series }
    }

    /// Returns the maximum sample value across all series.
    ///
    /// Returns `f32::NEG_INFINITY` when the chart has no samples or contains
    /// only `NaN` values (`f32::max` ignores `NaN` operands in favor of the
    /// non-`NaN` accumulator).
    pub fn max_value(&self) -> f32 {
        self.series
            .iter()
            .flat_map(|series| series.points.iter().copied())
            .fold(f32::NEG_INFINITY, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::{Chart, ChartSeries};

    #[test]
    fn max_value_handles_all_negative_series() {
        let chart = Chart::new(vec![ChartSeries::new("temp", vec![-5.0, -2.0, -9.0])]);
        assert_eq!(chart.max_value(), -2.0);
    }

    #[test]
    fn max_value_of_empty_chart_is_negative_infinity() {
        assert!(Chart::new(Vec::new()).max_value().is_infinite());
    }
}
