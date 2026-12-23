//! Grid items get real sizes from their child LayoutViews.

use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{Rect, Size};
use cvkg_layout::{Grid, GridTrack};

struct Fixed {
    size: Size,
}

impl LayoutView for Fixed {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        self.size
    }

    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn LayoutView],
        _cache: &mut LayoutCache,
    ) {
    }
}

#[test]
fn grid_cells_are_sized_from_child_intrinsics() {
    let grid = Grid {
        columns: vec![GridTrack::Flex(1.0), GridTrack::Flex(1.0)],
        rows: vec![GridTrack::Fixed(48.0)],
        column_gap: 0.0,
        row_gap: 0.0,
    };
    let a = Fixed {
        size: Size {
            width: 10.0,
            height: 10.0,
        },
    };
    let b = Fixed {
        size: Size {
            width: 10.0,
            height: 10.0,
        },
    };
    let layouts: Vec<&dyn LayoutView> = vec![&a, &b];
    let mut cache = LayoutCache::new();
    let rects = grid.compute_layout_rects_local(
        Rect::new(0.0, 0.0, 400.0, 100.0),
        &layouts,
        &[None, None],
        &mut cache,
    );
    assert_eq!(rects.len(), 2);
    assert!(
        rects[0].width > 0.0 && rects[0].height > 0.0,
        "first cell has no size: {rects:?}"
    );
    assert!(
        rects[1].x >= rects[0].width - 0.5,
        "second cell is not beside the first: {rects:?}"
    );
}
