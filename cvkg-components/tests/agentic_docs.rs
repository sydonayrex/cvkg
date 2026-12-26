//! Headless behavioral and visual validation for Wave 10 agentic data-viz,
//! office production, and cross-cutting glue components.

#[path = "common/ide_visual.rs"]
mod ide_visual;

use cvkg_components::agentic_docs::chart_spec::{
    ChartEncoding, ChartSeries, ChartSpec, ChartSpecCard, RationalePill, DataToChartRationale,
    AnomalyCallout, AnomalyCalloutKind, AnomalyCalloutLayer, QueryProvenance, QueryProvenanceDrawer,
    FreshnessBadge, FreshnessState, SnapshotFreshness, CrossFilterBar, CrossFilterSelection,
};
use cvkg_components::agentic_docs::context_meter::{
    ContextMeterPalette, ContextMeterState, ContextTokenMeter,
};
use cvkg_components::agent_run::ContextUsage;
use cvkg_core::Rect;
use ide_visual::{
    assert_legible, assert_region_not_background, ide_background_rgba, render_frame, save_review_png,
};
use std::sync::Arc;

#[test]
fn task41_context_token_meter_states_and_visual() {
    assert_eq!(
        ContextMeterState::from_usage(&ContextUsage {
            input_tokens: 100,
            output_tokens: 20,
            window_tokens: 1000,
            ..Default::default()
        }),
        ContextMeterState::Low
    );
    assert_eq!(
        ContextMeterState::from_usage(&ContextUsage {
            input_tokens: 450,
            output_tokens: 50,
            window_tokens: 1000,
            ..Default::default()
        }),
        ContextMeterState::Moderate
    );
    assert_eq!(
        ContextMeterState::from_usage(&ContextUsage {
            input_tokens: 750,
            output_tokens: 50,
            window_tokens: 1000,
            ..Default::default()
        }),
        ContextMeterState::High
    );
    assert_eq!(
        ContextMeterState::from_usage(&ContextUsage {
            input_tokens: 950,
            output_tokens: 50,
            window_tokens: 1000,
            ..Default::default()
        }),
        ContextMeterState::Critical
    );
    let full = ContextUsage {
        input_tokens: 1000,
        output_tokens: 20,
        window_tokens: 1000,
        ..Default::default()
    };
    assert!(full.is_full());
    assert_eq!(ContextMeterState::from_usage(&full), ContextMeterState::Critical);
    assert_eq!(ContextMeterState::Critical.label(), "critical");
    assert_eq!(ContextMeterState::Critical.glyph(), "!");
    assert_ne!(
        ContextMeterPalette::default().critical,
        ContextMeterPalette::default().low
    );
    let custom = ContextMeterPalette::default().with_low([0.2, 0.8, 0.4, 1.0]);
    assert_eq!(custom.low, [0.2, 0.8, 0.4, 1.0]);

    let meter = ContextTokenMeter::new(full, true);
    let png = render_frame(&meter, 420, 96);
    assert_legible(&png, 120, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 420.0, 96.0),
        ide_background_rgba(),
        400,
    );
    save_review_png("task41_context_token_meter", &png);
}

#[test]
fn task41_chart_spec_card_and_rationale_pill_visual() {
    let spec = ChartSpec {
        title: "Revenue by Region".into(),
        query_id: "q_revenue_01".into(),
        encoding: ChartEncoding::Bar,
        series: vec![ChartSeries {
            name: "Revenue".into(),
            x: vec!["N".into(), "S".into(), "E".into(), "W".into()],
            y: vec![24.0, 38.0, 31.0, 19.0],
        }],
        loading: false,
    };
    let card = ChartSpecCard::new(spec.clone(), true);
    let png = render_frame(&card, 460, 220);
    assert_legible(&png, 180, 3.0);
    save_review_png("task41_chart_spec_card", &png);

    let loading = ChartSpecCard::new(
        ChartSpec {
            loading: true,
            ..spec.clone()
        },
        false,
    );
    let png_loading = render_frame(&loading, 460, 220);
    save_review_png("task41_chart_spec_card_loading", &png_loading);
    assert_legible(&png_loading, 80, 3.0);

    let rationale = DataToChartRationale {
        encoding: ChartEncoding::Bar,
        reason: "Categorical comparison across 4 regions".into(),
        alternatives: vec![ChartEncoding::Line],
    };
    let swaps = Arc::new(std::sync::Mutex::new(Vec::new()));
    let swaps_cb = swaps.clone();
    let pill = RationalePill::new(rationale).on_swap(Arc::new(move |enc| {
        swaps_cb.lock().unwrap().push(enc);
    }));
    let png_pill = render_frame(&pill, 460, 56);
    assert_legible(&png_pill, 100, 3.0);
    save_review_png("task41_rationale_pill", &png_pill);
}

#[test]
fn task41_anomaly_provenance_freshness_crossfilter_visual() {
    let anomalies = vec![
        AnomalyCallout {
            kind: AnomalyCalloutKind::Outlier,
            index: 2,
            label: "spike".into(),
            band: None,
        },
        AnomalyCallout {
            kind: AnomalyCalloutKind::ConfidenceBand,
            index: 3,
            label: "95% CI".into(),
            band: Some((0.25, 0.75)),
        },
    ];
    let layer = AnomalyCalloutLayer::new(anomalies.clone());
    assert_eq!(anomalies[0].kind.label(), "outlier");
    let png = render_frame(&layer, 460, 140);
    assert_legible(&png, 120, 3.0);
    save_review_png("task41_anomaly_callout_layer", &png);

    let prov = QueryProvenance {
        query_id: "q_revenue_01".into(),
        sql: "SELECT region, sum(amount) FROM sales GROUP BY region".into(),
        row_count: 4,
        predicates: vec!["period=2026Q4".into()],
    };
    let drawer = QueryProvenanceDrawer::new(prov.clone(), true);
    assert_eq!(prov.row_count, 4);
    let png = render_frame(&drawer, 460, 130);
    assert_legible(&png, 140, 3.0);
    save_review_png("task41_query_provenance_drawer", &png);

    let fresh = SnapshotFreshness {
        captured_at: "2026-12-26 10:15 UTC".into(),
        lag_secs: 42,
        max_lag_secs: 300,
    };
    assert_eq!(fresh.state(), FreshnessState::Fresh);
    let stale = SnapshotFreshness {
        lag_secs: 900,
        ..fresh.clone()
    };
    assert_eq!(stale.state(), FreshnessState::Stale);
    let badge = FreshnessBadge::new(fresh.clone(), true);
    let png = render_frame(&badge, 420, 56);
    assert_legible(&png, 100, 3.0);
    save_review_png("task41_freshness_badge", &png);

    let bar = CrossFilterBar::new(
        "region",
        vec!["N".into(), "S".into(), "E".into(), "W".into()],
        CrossFilterSelection {
            dimension: "region".into(),
            values: vec!["N".into(), "E".into()],
        },
    );
    assert_eq!(
        CrossFilterSelection {
            dimension: "region".into(),
            values: vec!["N".into()],
        }
        .toggle("E")
        .values,
        vec!["E".to_string(), "N".to_string()]
    );
    let png = render_frame(&bar, 460, 56);
    assert_legible(&png, 100, 3.0);
    save_review_png("task41_cross_filter_bar", &png);
}
