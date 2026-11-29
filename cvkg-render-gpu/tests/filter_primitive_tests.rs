use cvkg_render_gpu::filter::{FilterPrimitive, SvgFilterGraph};

#[test]
fn fe_merge_composites_two_layers() {
    let graph = SvgFilterGraph {
        primitives: vec![FilterPrimitive::Merge {
            inputs: vec!["shadow".into(), "source".into()],
            result: "merged".into(),
        }],
        input: "source".into(),
        output: "merged".into(),
    };

    match &graph.primitives[0] {
        FilterPrimitive::Merge { inputs, result } => {
            assert_eq!(inputs.len(), 2);
            assert_eq!(inputs[0], "shadow");
            assert_eq!(inputs[1], "source");
            assert_eq!(result, "merged");
        }
        other => panic!("expected feMerge, got {other:?}"),
    }
}

#[test]
fn fe_drop_shadow_uses_dx_and_dy() {
    let graph = SvgFilterGraph {
        primitives: vec![FilterPrimitive::DropShadow {
            dx: 3.0,
            dy: -4.0,
            std_deviation: 2.0,
            flood_color: [0.0, 0.0, 0.0, 0.5],
            input: "source".into(),
            result: "shadow".into(),
        }],
        input: "source".into(),
        output: "shadow".into(),
    };

    match &graph.primitives[0] {
        FilterPrimitive::DropShadow { dx, dy, .. } => {
            assert_eq!(*dx, 3.0);
            assert_eq!(*dy, -4.0);
        }
        other => panic!("expected feDropShadow, got {other:?}"),
    }
}
