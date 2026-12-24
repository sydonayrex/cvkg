use cvkg_core::Rect;

/// Anchor describing where an overlay should attach relative to a trigger rect.
///
/// The resolver uses `rect` as the trigger bounds in viewport coordinates and
/// `placement` as the preferred edge/corner. If the preferred position would
/// overflow the viewport, the resolver flips to the opposite vertical side when
/// there is room and then clamps to the viewport bounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayAnchor {
    /// Trigger rectangle in viewport coordinates.
    pub rect: Rect,
    /// Preferred placement relative to the trigger.
    pub placement: OverlayPlacement,
}

/// Preferred overlay placement relative to an anchor rect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayPlacement {
    /// Below the anchor, left edges aligned.
    BottomStart,
    /// Below the anchor, right edges aligned.
    BottomEnd,
    /// Above the anchor, left edges aligned.
    TopStart,
    /// Above the anchor, right edges aligned.
    TopEnd,
}

/// Resolves an overlay rectangle for `anchor` and `content` size within `viewport`.
///
/// This is pure layout math (no renderer/state) so menus, tooltips, and pickers
/// can share the same flip/clamp behavior and tests can exercise it directly.
pub fn resolve_overlay_rect(anchor: OverlayAnchor, content: (f32, f32), viewport: Rect) -> Rect {
    let (cw, ch) = content;
    let mut x = match anchor.placement {
        OverlayPlacement::BottomStart | OverlayPlacement::TopStart => anchor.rect.x,
        OverlayPlacement::BottomEnd | OverlayPlacement::TopEnd => {
            anchor.rect.x + anchor.rect.width - cw
        }
    };
    let below = anchor.rect.y + anchor.rect.height;
    let mut y = match anchor.placement {
        OverlayPlacement::BottomStart | OverlayPlacement::BottomEnd => below,
        OverlayPlacement::TopStart | OverlayPlacement::TopEnd => anchor.rect.y - ch,
    };
    // Flip vertically when the preferred side overflows but the opposite side fits.
    if y + ch > viewport.y + viewport.height && anchor.rect.y - ch >= viewport.y {
        y = anchor.rect.y - ch;
    }
    if y < viewport.y && below + ch <= viewport.y + viewport.height {
        y = below;
    }
    // Clamp to the viewport so the overlay stays reachable on small screens.
    if x + cw > viewport.x + viewport.width {
        x = viewport.x + viewport.width - cw;
    }
    if x < viewport.x {
        x = viewport.x;
    }
    if y + ch > viewport.y + viewport.height {
        y = viewport.y + viewport.height - ch;
    }
    if y < viewport.y {
        y = viewport.y;
    }
    Rect::new(x, y, cw, ch)
}
