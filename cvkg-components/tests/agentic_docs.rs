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
use cvkg_components::agentic_docs::glue::{
    AssumptionChipState, AssumptionParameterChip, CheckpointBranchBar, CheckpointState,
    EvidenceKind, EvidenceLineageDrawer, EvidenceLink, HumanSignoffLockToggle, LockState,
    PublishSyncActionCard, PublishSyncState, SchemaGuardState, SchemaTypeGuardCard,
};
use cvkg_components::agentic_docs::office::{
    BrandGuardrailFlag, BrandTokenGuardrailBar, BoundGridFormulaCell, ExportFormat,
    ExportPreflightIssue, ExportRenditionInspector, FormulaCell, FormulaCellKind, RedlineDiffPill,
    RedlineKind, SectionedBriefBlock, SlideDeckFrameStrip, SlideFrame, TocClaimMap, TocClaimNode,
    BriefSection, BriefSectionAction, BriefSectionKind,
};
use cvkg_components::agent_run::ContextUsage;
use cvkg_core::{Never, Rect, Renderer, View};

#[test]
fn task44_all_twenty_primary_types_exported_from_root() {
    #[allow(unused_imports)]
    use cvkg_components::{
        AnomalyCalloutLayer, AssumptionParameterChip, BrandTokenGuardrailBar,
        BoundGridFormulaCell, ChartSpecCard, CheckpointBranchBar, ContextTokenMeter,
        CrossFilterBar, EvidenceLineageDrawer, ExportRenditionInspector, FreshnessBadge,
        HumanSignoffLockToggle, PublishSyncActionCard, QueryProvenanceDrawer, RationalePill,
        RedlineDiffPill, SchemaTypeGuardCard, SectionedBriefBlock, SlideDeckFrameStrip,
        TocClaimMap,
    };
    let _: Option<ContextTokenMeter> = None;
    let _: Option<ChartSpecCard> = None;
    let _: Option<RationalePill> = None;
    let _: Option<AnomalyCalloutLayer> = None;
    let _: Option<QueryProvenanceDrawer> = None;
    let _: Option<FreshnessBadge> = None;
    let _: Option<CrossFilterBar> = None;
    let _: Option<SectionedBriefBlock> = None;
    let _: Option<SlideDeckFrameStrip> = None;
    let _: Option<BoundGridFormulaCell> = None;
    let _: Option<BrandTokenGuardrailBar> = None;
    let _: Option<TocClaimMap> = None;
    let _: Option<RedlineDiffPill> = None;
    let _: Option<ExportRenditionInspector> = None;
    let _: Option<EvidenceLineageDrawer> = None;
    let _: Option<AssumptionParameterChip> = None;
    let _: Option<CheckpointBranchBar> = None;
    let _: Option<SchemaTypeGuardCard> = None;
    let _: Option<HumanSignoffLockToggle> = None;
    let _: Option<PublishSyncActionCard> = None;
}

/// Composed agentic brief tying canonical chart spec, brief AST, lineage, and
/// publish gate together in one headless frame.
struct ComposedAgenticBrief {
    chart: ChartSpecCard,
    brief: SectionedBriefBlock,
    lineage: EvidenceLineageDrawer,
    publish: PublishSyncActionCard,
}

impl View for ComposedAgenticBrief {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let gap = 8.0;
        let y0 = rect.y + gap;
        let chart_h = 190.0;
        let brief_h = 170.0;
        let lineage_h = 126.0;
        let publish_h = 96.0;
        let inner_w = rect.width - gap * 2.0;
        self.chart.render(renderer, Rect::new(rect.x + gap, y0, inner_w, chart_h));
        let y1 = y0 + chart_h + gap;
        self.brief.render(renderer, Rect::new(rect.x + gap, y1, inner_w, brief_h));
        let y2 = y1 + brief_h + gap;
        self.lineage.render(renderer, Rect::new(rect.x + gap, y2, inner_w, lineage_h));
        let y3 = y2 + lineage_h + gap;
        self.publish.render(renderer, Rect::new(rect.x + gap, y3, inner_w, publish_h));
    }
}

#[test]
fn task44_composed_agentic_brief_renders_legibly() {
    let spec = ChartSpec {
        title: "Revenue by Region (Q4 2026)".into(),
        query_id: "q_revenue_01".into(),
        encoding: ChartEncoding::Bar,
        series: vec![ChartSeries {
            name: "Revenue".into(),
            x: vec!["N".into(), "S".into(), "E".into(), "W".into()],
            y: vec![24.0, 38.0, 31.0, 19.0],
        }],
        loading: false,
    };
    let chart = ChartSpecCard::new(spec, true);
    let brief = SectionedBriefBlock::new(vec![
        BriefSection {
            kind: BriefSectionKind::ExecutiveSummary,
            title: "Executive Summary".into(),
            prose: "Revenue rose 12% while margin held steady.".into(),
            locked: true,
        },
        BriefSection {
            kind: BriefSectionKind::NextSteps,
            title: "Next Steps".into(),
            prose: "Verify EMEA figures before publication.".into(),
            locked: false,
        },
    ])
    .on_action(Arc::new(|_, _| {}));
    let lineage = EvidenceLineageDrawer::new(
        vec![
            EvidenceLink {
                target_type: "chart".into(),
                target_id: "q_revenue_01".into(),
                source_file: "data/sales_2026q4.csv".into(),
                query_id: Some("q_revenue_01".into()),
                ontology_entity: Some("Revenue".into()),
                kind: EvidenceKind::Verified,
            },
            EvidenceLink {
                target_type: "paragraph".into(),
                target_id: "brief:summary".into(),
                source_file: "notes/forecast.md".into(),
                query_id: None,
                ontology_entity: None,
                kind: EvidenceKind::Inferred,
            },
        ],
        0,
        true,
    );
    let publish = PublishSyncActionCard::new(
        "Shared Brief / Q4",
        PublishSyncState::AwaitingApproval,
        vec!["brief.md".into(), "chart.png".into()],
    )
    .on_approve(Arc::new(|| {}));

    let composed = ComposedAgenticBrief {
        chart,
        brief,
        lineage,
        publish,
    };
    let png = render_frame(&composed, 640, 660);
    assert_legible(&png, 350, 3.0);
    // Every vertical band must contain rendered content, proving no empty section.
    for (y, h) in [
        (8.0, 190.0),
        (206.0, 170.0),
        (384.0, 126.0),
        (518.0, 96.0),
    ] {
        assert_region_not_background(
            &png,
            Rect::new(8.0, y, 624.0, h),
            ide_background_rgba(),
            400,
        );
    }
    save_review_png("task44_composed_agentic_brief", &png);
}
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

#[test]
fn task42_sectioned_brief_block_ast_and_actions() {
    let sections = vec![
        BriefSection {
            kind: BriefSectionKind::ExecutiveSummary,
            title: "Executive Summary".into(),
            prose: "Revenue rose 12% while margin held steady.".into(),
            locked: false,
        },
        BriefSection {
            kind: BriefSectionKind::Assumptions,
            title: "Assumptions".into(),
            prose: "FX rate fixed at 1.08 USD/EUR.".into(),
            locked: true,
        },
        BriefSection {
            kind: BriefSectionKind::Risks,
            title: "Risks".into(),
            prose: "Warehouse lag may shift Q4 totals.".into(),
            locked: false,
        },
        BriefSection {
            kind: BriefSectionKind::NextSteps,
            title: "Next Steps".into(),
            prose: "Verify EMEA figures before publication.".into(),
            locked: false,
        },
    ];
    assert_eq!(BriefSectionKind::ExecutiveSummary.label(), "Executive Summary");
    let actions = Arc::new(std::sync::Mutex::new(Vec::new()));
    let cb_actions = actions.clone();
    let block = SectionedBriefBlock::new(sections).on_action(Arc::new(move |idx, action| {
        cb_actions.lock().unwrap().push((idx, action));
    }));
    let png = render_frame(&block, 460, 300);
    assert_legible(&png, 200, 3.0);
    save_review_png("task42_sectioned_brief_block", &png);
    let actions = actions.lock().unwrap();
    assert!(actions.is_empty(), "rendering must not emit actions");
    drop(actions);
    let _ = BriefSectionAction::Tighten;
}

#[test]
fn task42_slide_deck_frame_strip_and_bound_grid_visual() {
    let frames = vec![
        SlideFrame {
            title: "Q4 Overview".into(),
            bullets: vec!["Revenue +12%".into(), "Margin flat".into()],
            overflow: false,
            aspect_ratio: 16.0 / 9.0,
        },
        SlideFrame {
            title: "Regional Breakdown".into(),
            bullets: vec!["N 24".into(), "S 38".into(), "E 31".into(), "W 19".into()],
            overflow: true,
            aspect_ratio: 16.0 / 9.0,
        },
    ];
    let strip = SlideDeckFrameStrip::new(frames, 1, "Quarterly Master", true);
    let png = render_frame(&strip, 460, 160);
    assert_legible(&png, 120, 3.0);
    save_review_png("task42_slide_deck_frame_strip", &png);

    let cells = vec![
        FormulaCell {
            id: "A1".into(),
            raw: "Region".into(),
            value: "Region".into(),
            kind: FormulaCellKind::Static,
            citation: None,
        },
        FormulaCell {
            id: "B1".into(),
            raw: "=SUM(B2:B5)".into(),
            value: "112".into(),
            kind: FormulaCellKind::Formula,
            citation: None,
        },
        FormulaCell {
            id: "C1".into(),
            raw: "agent:forecast".into(),
            value: "128".into(),
            kind: FormulaCellKind::AgentDerived,
            citation: Some("q_forecast_09:row12".into()),
        },
    ];
    let grid = BoundGridFormulaCell::new(cells, 2);
    let png = render_frame(&grid, 460, 120);
    assert_legible(&png, 120, 3.0);
    save_review_png("task42_bound_grid_formula_cell", &png);
}

#[test]
fn task42_brief_actions_and_redline_accept_interact() {
    use cvkg_core::testing::MockRenderer;
    use cvkg_core::{Event, View};

    let click = |x: f32, y: f32| Event::PointerDown {
        x,
        y,
        button: 0,
        proximity_field: 0.0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    };

    let sections = vec![
        BriefSection {
            kind: BriefSectionKind::ExecutiveSummary,
            title: "Executive Summary".into(),
            prose: "Revenue rose 12%.".into(),
            locked: false,
        },
        BriefSection {
            kind: BriefSectionKind::Assumptions,
            title: "Assumptions".into(),
            prose: "FX fixed.".into(),
            locked: true,
        },
    ];
    let events = Arc::new(std::sync::Mutex::new(Vec::new()));
    let cb_events = events.clone();
    let block = SectionedBriefBlock::new(sections).on_action(Arc::new(move |idx, action| {
        cb_events.lock().unwrap().push((idx, action));
    }));
    let mut renderer = MockRenderer::new();
    block.render(&mut renderer, Rect::new(0.0, 0.0, 460.0, 180.0));
    // First unlocked section: REGEN button at x = 460-214 = 246, y = 24+41 = 65.
    renderer.dispatch(click(250.0, 70.0));
    let captured = events.lock().unwrap();
    assert_eq!(captured.len(), 1);
    assert_eq!(captured[0].0, 0);
    assert_eq!(captured[0].1, BriefSectionAction::Regenerate);
    drop(captured);

    let accepts = Arc::new(std::sync::Mutex::new(0usize));
    let cb_accepts = accepts.clone();
    let redline = RedlineDiffPill::new(
        RedlineKind::AgentRewrite,
        "paragraph 2",
        "Revenue grew.",
        "Revenue grew 12%.",
    )
    .on_accept(Arc::new(move || *cb_accepts.lock().unwrap() += 1));
    let mut renderer = MockRenderer::new();
    redline.render(&mut renderer, Rect::new(0.0, 0.0, 460.0, 72.0));
    renderer.dispatch(click(350.0, 18.0));
    assert_eq!(*accepts.lock().unwrap(), 1);
}

#[test]
fn task42_guardrail_toc_redline_export_visual() {
    let bar = BrandTokenGuardrailBar::new(
        "Quarterly Master",
        vec![
            BrandGuardrailFlag::Typography,
            BrandGuardrailFlag::Margin,
        ],
    );
    let png = render_frame(&bar, 460, 64);
    assert_legible(&png, 100, 3.0);
    save_review_png("task42_brand_token_guardrail_bar", &png);

    let toc = TocClaimMap::new(vec![
        TocClaimNode {
            label: "Executive Summary".into(),
            section_index: 0,
            evidence_node: "brief:summary".into(),
        },
        TocClaimNode {
            label: "Revenue KPI".into(),
            section_index: 1,
            evidence_node: "q_revenue_01".into(),
        },
        TocClaimNode {
            label: "Regional Chart".into(),
            section_index: 2,
            evidence_node: "chart:q_revenue_01".into(),
        },
    ], 1);
    let png = render_frame(&toc, 460, 120);
    assert_legible(&png, 120, 3.0);
    save_review_png("task42_toc_claim_map", &png);

    let redline = RedlineDiffPill::new(
        RedlineKind::AgentRewrite,
        "paragraph 2",
        "Revenue grew.",
        "Revenue grew 12%.",
    );
    let accepted = Arc::new(std::sync::Mutex::new(0usize));
    let accepted_cb = accepted.clone();
    let redline = redline
        .on_accept(Arc::new(move || *accepted_cb.lock().unwrap() += 1))
        .on_reject(Arc::new(|| {}));
    let png = render_frame(&redline, 460, 72);
    assert_legible(&png, 100, 3.0);
    save_review_png("task42_redline_diff_pill", &png);

    let inspector = ExportRenditionInspector::new(
        vec![ExportFormat::Docx, ExportFormat::Pptx, ExportFormat::Pdf],
        vec![
            ExportPreflightIssue::ClippedTable,
            ExportPreflightIssue::MissingFont,
        ],
        true,
    );
    assert_eq!(ExportFormat::Pptx.extension(), "pptx");
    assert_eq!(ExportPreflightIssue::OrphanedHeading.label(), "orphaned heading");
    let png = render_frame(&inspector, 460, 140);
    assert_legible(&png, 120, 3.0);
    save_review_png("task42_export_rendition_inspector", &png);
}

#[test]
fn task43_evidence_lineage_and_assumption_chip_visual() {
    let links = vec![
        EvidenceLink {
            target_type: "chart".into(),
            target_id: "q_revenue_01".into(),
            source_file: "data/sales_2026q4.csv".into(),
            query_id: Some("q_revenue_01".into()),
            ontology_entity: Some("Revenue".into()),
            kind: EvidenceKind::Verified,
        },
        EvidenceLink {
            target_type: "paragraph".into(),
            target_id: "brief:summary".into(),
            source_file: "notes/forecast.md".into(),
            query_id: None,
            ontology_entity: None,
            kind: EvidenceKind::Inferred,
        },
        EvidenceLink {
            target_type: "KPI".into(),
            target_id: "margin_pct".into(),
            source_file: "data/legacy.csv".into(),
            query_id: Some("q_margin_02".into()),
            ontology_entity: None,
            kind: EvidenceKind::Stale,
        },
        EvidenceLink {
            target_type: "table".into(),
            target_id: "region_grid".into(),
            source_file: String::new(),
            query_id: None,
            ontology_entity: None,
            kind: EvidenceKind::Unlinked,
        },
    ];
    assert_eq!(EvidenceKind::Verified.label(), "verified");
    assert_eq!(EvidenceKind::Unlinked.glyph(), "?");
    let drawer = EvidenceLineageDrawer::new(links, 2, true);
    let png = render_frame(&drawer, 460, 180);
    assert_legible(&png, 160, 3.0);
    save_review_png("task43_evidence_lineage_drawer", &png);

    let chip = AssumptionParameterChip::new(
        "FX rate",
        "1.08",
        "1.12",
        AssumptionChipState::Overridden,
    );
    assert_eq!(AssumptionChipState::Conflicting.label(), "conflicting");
    let png = render_frame(&chip, 420, 56);
    assert_legible(&png, 100, 3.0);
    save_review_png("task43_assumption_parameter_chip", &png);
}

#[test]
fn task43_checkpoint_schema_lock_publish_visual() {
    let bar = CheckpointBranchBar::new("v4", "ds-2026q4", CheckpointState::Checkpointed, "before chart swap");
    assert_eq!(CheckpointState::Diverged.label(), "diverged");
    let png = render_frame(&bar, 460, 56);
    assert_legible(&png, 100, 3.0);
    save_review_png("task43_checkpoint_branch_bar", &png);

    let guard = SchemaTypeGuardCard::new(
        "margin_pct",
        "f64",
        "String",
        SchemaGuardState::Coerced,
        "coerced 14 rows",
    );
    assert_eq!(SchemaGuardState::Blocked.label(), "blocked");
    let png = render_frame(&guard, 460, 76);
    assert_legible(&png, 100, 3.0);
    save_review_png("task43_schema_type_guard_card", &png);

    let lock = HumanSignoffLockToggle::new("Executive Summary", LockState::Locked);
    assert_eq!(LockState::NeedsReview.label(), "needs-review");
    let png = render_frame(&lock, 420, 56);
    assert_legible(&png, 100, 3.0);
    save_review_png("task43_human_signoff_lock_toggle", &png);

    let publish = PublishSyncActionCard::new(
        "Shared Brief / Q4",
        PublishSyncState::AwaitingApproval,
        vec!["brief.md".into(), "chart.png".into()],
    )
    .on_approve(Arc::new(|| {}));
    assert_eq!(PublishSyncState::DryRun.label(), "dry-run");
    let png = render_frame(&publish, 460, 120);
    assert_legible(&png, 120, 3.0);
    save_review_png("task43_publish_sync_action_card", &png);
}

#[test]
fn task43_glue_callbacks_interact() {
    use cvkg_core::testing::MockRenderer;
    use cvkg_core::{Event, View};

    let click = |x: f32, y: f32| Event::PointerDown {
        x,
        y,
        button: 0,
        proximity_field: 0.0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    };

    let toggles = Arc::new(std::sync::Mutex::new(0usize));
    let cb_toggles = toggles.clone();
    let lock = HumanSignoffLockToggle::new("Executive Summary", LockState::Unlocked)
        .on_toggle(Arc::new(move || *cb_toggles.lock().unwrap() += 1));
    let mut renderer = MockRenderer::new();
    lock.render(&mut renderer, Rect::new(0.0, 0.0, 420.0, 56.0));
    renderer.dispatch(click(365.0, 18.0));
    assert_eq!(*toggles.lock().unwrap(), 1);

    let approvals = Arc::new(std::sync::Mutex::new(0usize));
    let cb_approvals = approvals.clone();
    let publish = PublishSyncActionCard::new(
        "Shared Brief / Q4",
        PublishSyncState::AwaitingApproval,
        vec!["brief.md".into()],
    )
    .on_approve(Arc::new(move || *cb_approvals.lock().unwrap() += 1));
    let mut renderer = MockRenderer::new();
    publish.render(&mut renderer, Rect::new(0.0, 0.0, 460.0, 120.0));
    renderer.dispatch(click(390.0, 18.0));
    assert_eq!(*approvals.lock().unwrap(), 1);
}
