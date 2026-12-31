//! Utility-first authoring with atomic, deduplicated compiled output.
//!
//! - **Utility-first:** compose single-purpose declarations directly on a view
//!   (`Utility::new().padding(8.0).gap(8.0).columns(3).fill_token("green-bg")`).
//! - **Atomic:** each declaration is one `Atom`; [`AtomRegistry`] interns atoms
//!   once and compiles a [`Utility`] into a [`CompiledStyle`] holding unique
//!   [`AtomId`]s plus a resolved style. Repeated declarations across hundreds
//!   of views share one interned entry.
//! - **Native foundation:** resolution targets CVKG's native solver (Taffy
//!   constraints/grid) and renderer draw primitives — no CSS runtime.

use crate::primitives::Constrained;
use crate::taffy_engine::{ChildLayoutConstraints, Grid};
use cvkg_core::Alignment;
use cvkg_core::LayoutView;
use cvkg_core::layout::EdgeInsets;
use std::collections::HashMap;

/// A single-purpose style declaration. Values use `u32` bit patterns so `Atom`
/// is `Copy + Eq + Hash` and can be interned without floating-point hashing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Atom {
    Padding(u32),
    PaddingX(u32),
    PaddingY(u32),
    Gap(u32),
    RowGap(u32),
    ColumnGap(u32),
    /// N equal fractional columns (`repeat(n, 1fr)`).
    Columns(usize),
    /// N equal fractional rows.
    Rows(usize),
    ColumnSpan(usize),
    RowSpan(usize),
    FlexGrow(u32),
    FlexShrink(u32),
    FlexBasis(u32),
    AlignSelf(u8),
    MinWidth(u32),
    MinHeight(u32),
    MaxWidth(u32),
    MaxHeight(u32),
    LineClamp(usize),
    Radius(u32),
    Fill(AtomColor),
    /// Hash of a semantic token name; resolved via [`TokenPalette`].
    FillToken(u64),
    /// Hash of a semantic token name + border width.
    BorderToken(u64, u32),
    Border(AtomColor, u32),
    InsetHairline(AtomColor, u32, u32),
    /// Semantic token hairline (token hash, width, inset).
    InsetHairlineToken(u64, u32, u32),
    /// Soft shadow declaration (color, y offset, blur, spread).
    Shadow(AtomColor, u32, u32, u32),
}

fn bits(v: f32) -> u32 {
    v.to_bits()
}

fn val(b: u32) -> f32 {
    f32::from_bits(b)
}

impl Atom {
    /// Padding on all sides.
    pub fn padding(v: f32) -> Self {
        Self::Padding(bits(v))
    }
    /// Horizontal padding.
    pub fn padding_x(v: f32) -> Self {
        Self::PaddingX(bits(v))
    }
    /// Vertical padding.
    pub fn padding_y(v: f32) -> Self {
        Self::PaddingY(bits(v))
    }
    /// Uniform gap.
    pub fn gap(v: f32) -> Self {
        Self::Gap(bits(v))
    }
    /// Row gap.
    pub fn row_gap(v: f32) -> Self {
        Self::RowGap(bits(v))
    }
    /// Column gap.
    pub fn column_gap(v: f32) -> Self {
        Self::ColumnGap(bits(v))
    }
    /// Flex grow factor.
    pub fn flex_grow(v: f32) -> Self {
        Self::FlexGrow(bits(v))
    }
    /// Flex shrink factor.
    pub fn flex_shrink(v: f32) -> Self {
        Self::FlexShrink(bits(v))
    }
    /// Flex basis in pixels.
    pub fn flex_basis(v: f32) -> Self {
        Self::FlexBasis(bits(v))
    }
    /// Minimum width in pixels.
    pub fn min_width(v: f32) -> Self {
        Self::MinWidth(bits(v))
    }
    /// Minimum height in pixels.
    pub fn min_height(v: f32) -> Self {
        Self::MinHeight(bits(v))
    }
    /// Maximum width in pixels.
    pub fn max_width(v: f32) -> Self {
        Self::MaxWidth(bits(v))
    }
    /// Maximum height in pixels.
    pub fn max_height(v: f32) -> Self {
        Self::MaxHeight(bits(v))
    }
    /// Corner radius in pixels.
    pub fn radius(v: f32) -> Self {
        Self::Radius(bits(v))
    }
    /// Border declaration (color, width).
    pub fn border(rgba: [f32; 4], width: f32) -> Self {
        Self::Border(
            AtomColor::new(rgba[0], rgba[1], rgba[2], rgba[3]),
            bits(width),
        )
    }
    /// Inset hairline declaration (color, width, inset).
    pub fn inset_hairline(rgba: [f32; 4], width: f32, inset: f32) -> Self {
        Self::InsetHairline(
            AtomColor::new(rgba[0], rgba[1], rgba[2], rgba[3]),
            bits(width),
            bits(inset),
        )
    }
}

/// Compact RGBA atom for fill/border declarations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AtomColor {
    r: u32,
    g: u32,
    b: u32,
    a: u32,
}

impl AtomColor {
    /// Build an atom color from 0..=1 channels.
    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self {
            r: r.to_bits(),
            g: g.to_bits(),
            b: b.to_bits(),
            a: a.to_bits(),
        }
    }

    /// Recover RGBA channels.
    pub fn to_array(self) -> [f32; 4] {
        [
            f32::from_bits(self.r),
            f32::from_bits(self.g),
            f32::from_bits(self.b),
            f32::from_bits(self.a),
        ]
    }
}

fn alignment_from_byte(byte: u8) -> Option<Alignment> {
    match byte {
        1 => Some(Alignment::Leading),
        2 => Some(Alignment::Center),
        3 => Some(Alignment::Trailing),
        4 => Some(Alignment::Top),
        5 => Some(Alignment::Bottom),
        6 => Some(Alignment::Stretch),
        _ => None,
    }
}

fn alignment_to_byte(a: Alignment) -> u8 {
    match a {
        Alignment::Leading => 1,
        Alignment::Center => 2,
        Alignment::Trailing => 3,
        Alignment::Top => 4,
        Alignment::Bottom => 5,
        Alignment::Stretch => 6,
    }
}

/// Stable 64-bit hash for a semantic token name (`var(--name)` analogue).
pub fn token_hash(name: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    name.hash(&mut h);
    h.finish()
}

/// Maps semantic token hashes to RGBA values.
#[derive(Clone, Debug, Default)]
pub struct TokenPalette {
    colors: HashMap<u64, [f32; 4]>,
}

impl TokenPalette {
    /// Empty palette.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a named color token.
    pub fn insert(&mut self, name: &str, rgba: [f32; 4]) {
        self.colors.insert(token_hash(name), rgba);
    }

    /// Resolve a named color token.
    pub fn get(&self, name: &str) -> Option<[f32; 4]> {
        self.colors.get(&token_hash(name)).copied()
    }

    /// Resolve a token hash produced by [`token_hash`].
    pub fn get_by_hash(&self, hash: u64) -> Option<[f32; 4]> {
        self.colors.get(&hash).copied()
    }
}

/// Utility-first authoring builder: a list of single-purpose atoms.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Utility {
    atoms: Vec<Atom>,
}

impl Utility {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append a raw atom.
    pub fn atom(mut self, atom: Atom) -> Self {
        self.atoms.push(atom);
        self
    }

    /// The authored declarations, in order (later declarations win).
    pub fn atoms(&self) -> &[Atom] {
        &self.atoms
    }

    pub fn padding(self, v: f32) -> Self {
        self.atom(Atom::padding(v))
    }
    pub fn padding_x(self, v: f32) -> Self {
        self.atom(Atom::padding_x(v))
    }
    pub fn padding_y(self, v: f32) -> Self {
        self.atom(Atom::padding_y(v))
    }
    pub fn gap(self, v: f32) -> Self {
        self.atom(Atom::gap(v))
    }
    pub fn row_gap(self, v: f32) -> Self {
        self.atom(Atom::row_gap(v))
    }
    pub fn column_gap(self, v: f32) -> Self {
        self.atom(Atom::column_gap(v))
    }
    pub fn columns(self, n: usize) -> Self {
        self.atom(Atom::Columns(n))
    }
    pub fn rows(self, n: usize) -> Self {
        self.atom(Atom::Rows(n))
    }
    pub fn col_span(self, n: usize) -> Self {
        self.atom(Atom::ColumnSpan(n))
    }
    pub fn row_span(self, n: usize) -> Self {
        self.atom(Atom::RowSpan(n))
    }
    pub fn grow(self, v: f32) -> Self {
        self.atom(Atom::flex_grow(v))
    }
    pub fn shrink(self, v: f32) -> Self {
        self.atom(Atom::flex_shrink(v))
    }
    pub fn basis(self, v: f32) -> Self {
        self.atom(Atom::flex_basis(v))
    }
    pub fn align_self(self, a: Alignment) -> Self {
        self.atom(Atom::AlignSelf(alignment_to_byte(a)))
    }
    pub fn min_width(self, v: f32) -> Self {
        self.atom(Atom::min_width(v))
    }
    pub fn min_height(self, v: f32) -> Self {
        self.atom(Atom::min_height(v))
    }
    pub fn max_width(self, v: f32) -> Self {
        self.atom(Atom::max_width(v))
    }
    pub fn max_height(self, v: f32) -> Self {
        self.atom(Atom::max_height(v))
    }
    pub fn line_clamp(self, lines: usize) -> Self {
        self.atom(Atom::LineClamp(lines))
    }
    pub fn radius(self, v: f32) -> Self {
        self.atom(Atom::radius(v))
    }
    pub fn fill(self, rgba: [f32; 4]) -> Self {
        self.atom(Atom::Fill(AtomColor::new(
            rgba[0], rgba[1], rgba[2], rgba[3],
        )))
    }
    pub fn fill_token(self, name: &str) -> Self {
        self.atom(Atom::FillToken(token_hash(name)))
    }
    pub fn border(self, rgba: [f32; 4], width: f32) -> Self {
        self.atom(Atom::border(rgba, width))
    }
    pub fn border_token(self, name: &str, width: f32) -> Self {
        self.atom(Atom::BorderToken(token_hash(name), bits(width)))
    }
    pub fn inset_hairline(self, rgba: [f32; 4], width: f32, inset: f32) -> Self {
        self.atom(Atom::inset_hairline(rgba, width, inset))
    }
    pub fn inset_hairline_token(self, name: &str, width: f32, inset: f32) -> Self {
        self.atom(Atom::InsetHairlineToken(
            token_hash(name),
            bits(width),
            bits(inset),
        ))
    }
    pub fn shadow(self, rgba: [f32; 4], y: f32, blur: f32, spread: f32) -> Self {
        self.atom(Atom::Shadow(
            AtomColor::new(rgba[0], rgba[1], rgba[2], rgba[3]),
            bits(y),
            bits(blur),
            bits(spread),
        ))
    }

    /// Resolve atoms directly to a [`ResolvedStyle`] (last declaration wins).
    pub fn resolve(&self) -> ResolvedStyle {
        let mut out = ResolvedStyle::default();
        for &atom in &self.atoms {
            out.apply(atom);
        }
        out
    }

    /// Apply this utility's constraints to a child layout view.
    pub fn to_constrained<V: LayoutView>(&self, inner: V) -> Constrained<V> {
        self.resolve().constrain(inner)
    }

    /// Build a native `Grid` from this utility's grid atoms, if any.
    pub fn to_grid(&self) -> Option<Grid> {
        self.resolve().to_grid()
    }
}

/// Resolved style ready for layout/surface consumption.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResolvedStyle {
    pub padding: EdgeInsets,
    pub gap: f32,
    pub row_gap: Option<f32>,
    pub column_gap: Option<f32>,
    pub grid_columns: Option<usize>,
    pub grid_rows: Option<usize>,
    pub column_span: usize,
    pub row_span: usize,
    pub constraints: ChildLayoutConstraints,
    pub line_clamp: Option<usize>,
    pub radius: f32,
    pub fill: Option<[f32; 4]>,
    pub fill_token: Option<u64>,
    pub border: Option<([f32; 4], f32)>,
    pub border_token: Option<(u64, f32)>,
    pub inset_hairline: Option<([f32; 4], f32, f32)>,
    pub inset_hairline_token: Option<(u64, f32, f32)>,
    pub shadow: Option<([f32; 4], f32, f32, f32)>,
}

impl ResolvedStyle {
    /// Apply one atom declaration.
    pub fn apply(&mut self, atom: Atom) {
        match atom {
            Atom::Padding(v) => self.padding = EdgeInsets::all(val(v)),
            Atom::PaddingX(v) => {
                let x = val(v);
                self.padding.leading = x;
                self.padding.trailing = x;
            }
            Atom::PaddingY(v) => {
                let y = val(v);
                self.padding.top = y;
                self.padding.bottom = y;
            }
            Atom::Gap(v) => self.gap = val(v),
            Atom::RowGap(v) => self.row_gap = Some(val(v)),
            Atom::ColumnGap(v) => self.column_gap = Some(val(v)),
            Atom::Columns(n) => self.grid_columns = Some(n.max(1)),
            Atom::Rows(n) => self.grid_rows = Some(n.max(1)),
            Atom::ColumnSpan(n) => self.column_span = n.max(1),
            Atom::RowSpan(n) => self.row_span = n.max(1),
            Atom::FlexGrow(v) => self.constraints.flex_grow = val(v),
            Atom::FlexShrink(v) => self.constraints.flex_shrink = val(v),
            Atom::FlexBasis(v) => self.constraints.flex_basis = Some(val(v)),
            Atom::AlignSelf(b) => self.constraints.align_self = alignment_from_byte(b),
            Atom::MinWidth(v) => self.constraints.min_width = Some(val(v)),
            Atom::MinHeight(v) => self.constraints.min_height = Some(val(v)),
            Atom::MaxWidth(v) => self.constraints.max_width = Some(val(v)),
            Atom::MaxHeight(v) => self.constraints.max_height = Some(val(v)),
            Atom::LineClamp(n) => self.line_clamp = Some(n.max(1)),
            Atom::Radius(v) => self.radius = val(v),
            Atom::Fill(c) => self.fill = Some(c.to_array()),
            Atom::FillToken(h) => self.fill_token = Some(h),
            Atom::Border(c, w) => {
                self.border = Some((c.to_array(), val(w)));
                self.border_token = None;
            }
            Atom::BorderToken(h, w) => self.border_token = Some((h, val(w))),
            Atom::InsetHairline(c, w, inset) => {
                self.inset_hairline = Some((c.to_array(), val(w), val(inset)));
                self.inset_hairline_token = None;
            }
            Atom::InsetHairlineToken(h, w, inset) => {
                self.inset_hairline_token = Some((h, val(w), val(inset)));
            }
            Atom::Shadow(c, y, blur, spread) => {
                self.shadow = Some((c.to_array(), val(y), val(blur), val(spread)));
            }
        }
    }

    /// Build a native `Grid` from grid atoms, if any were specified.
    pub fn to_grid(&self) -> Option<Grid> {
        if self.grid_columns.is_none() && self.grid_rows.is_none() {
            return None;
        }
        let columns = self
            .grid_columns
            .map(|n| Grid::columns_fr(n, 1.0))
            .unwrap_or_default();
        let rows = self
            .grid_rows
            .map(|n| Grid::columns_fr(n, 1.0))
            .unwrap_or_default();
        Some(Grid::new(
            columns,
            rows,
            self.column_gap.unwrap_or(self.gap),
            self.row_gap.unwrap_or(self.gap),
        ))
    }

    /// Resolve an `InsetHairlineToken` against `palette` (explicit wins).
    pub fn resolved_inset_hairline(&self, palette: &TokenPalette) -> Option<([f32; 4], f32, f32)> {
        self.inset_hairline.or_else(|| {
            self.inset_hairline_token
                .and_then(|(h, w, inset)| palette.get_by_hash(h).map(|c| (c, w, inset)))
        })
    }

    /// Apply resolved constraints to a child view.
    pub fn constrain<V: LayoutView>(&self, inner: V) -> Constrained<V> {
        let c = self.constraints;
        let mut out = Constrained::new(inner)
            .flex_grow(c.flex_grow)
            .flex_shrink(c.flex_shrink)
            .align_self(c.align_self.unwrap_or(cvkg_core::Alignment::Stretch));
        if let Some(v) = c.flex_basis {
            out = out.flex_basis(v);
        }
        if let Some(v) = c.min_width {
            out = out.min_width(v);
        }
        if let Some(v) = c.min_height {
            out = out.min_height(v);
        }
        if let Some(v) = c.max_width {
            out = out.max_width(v);
        }
        if let Some(v) = c.max_height {
            out = out.max_height(v);
        }
        if let Some(n) = self.line_clamp {
            out = out.line_clamp(n);
        }
        out
    }

    /// Resolve a `FillToken` against `palette` (explicit `Fill` wins).
    pub fn resolved_fill(&self, palette: &TokenPalette) -> Option<[f32; 4]> {
        self.fill
            .or_else(|| self.fill_token.and_then(|h| palette.get_by_hash(h)))
    }

    /// Resolve a `BorderToken` against `palette` (explicit `Border` wins).
    pub fn resolved_border(&self, palette: &TokenPalette) -> Option<([f32; 4], f32)> {
        self.border.or_else(|| {
            self.border_token
                .and_then(|(h, w)| palette.get_by_hash(h).map(|c| (c, w)))
        })
    }
}

/// Deduplicated atom identifier produced by [`AtomRegistry`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AtomId(pub u32);

/// Atomic compiler: interns declarations once and produces compact styles.
#[derive(Clone, Debug, Default)]
pub struct AtomRegistry {
    atoms: Vec<Atom>,
    index: HashMap<Atom, AtomId>,
}

impl AtomRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Intern a single atom, returning its unique id.
    pub fn intern(&mut self, atom: Atom) -> AtomId {
        if let Some(&id) = self.index.get(&atom) {
            return id;
        }
        let id = AtomId(self.atoms.len() as u32);
        self.atoms.push(atom);
        self.index.insert(atom, id);
        id
    }

    /// Look up an atom by id.
    pub fn atom(&self, id: AtomId) -> Option<Atom> {
        self.atoms.get(id.0 as usize).copied()
    }

    /// Number of unique interned atoms.
    pub fn unique_atom_count(&self) -> usize {
        self.atoms.len()
    }

    /// Compile an authored `Utility` into a deduplicated, sorted atom set and
    /// a resolved style.
    pub fn compile(&mut self, utility: &Utility) -> CompiledStyle {
        let mut ids: Vec<AtomId> = utility.atoms().iter().map(|&a| self.intern(a)).collect();
        ids.sort();
        ids.dedup();
        CompiledStyle {
            atoms: ids,
            resolved: utility.resolve(),
        }
    }
}

/// Atomic compiled output carried by a view.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompiledStyle {
    /// Unique atom ids referenced by this style (sorted, deduplicated).
    pub atoms: Vec<AtomId>,
    /// Resolved values for native layout/surface consumption.
    pub resolved: ResolvedStyle,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interning_deduplicates_atoms() {
        let mut reg = AtomRegistry::new();
        let styles: Vec<CompiledStyle> = (0..100)
            .map(|_| {
                reg.compile(
                    &Utility::new()
                        .padding(8.0)
                        .gap(8.0)
                        .columns(3)
                        .fill_token("green-bg"),
                )
            })
            .collect();
        assert_eq!(reg.unique_atom_count(), 4);
        assert!(styles.iter().all(|s| s.atoms.len() == 4));
        assert_eq!(styles[0], styles[99]);
    }

    #[test]
    fn utility_resolves_grid_and_constraints() {
        let u = Utility::new()
            .columns(3)
            .row_gap(12.0)
            .column_gap(8.0)
            .col_span(2)
            .grow(1.0)
            .min_width(0.0)
            .line_clamp(2);
        let r = u.resolve();
        let g = r.to_grid().expect("grid atoms");
        assert_eq!(g.columns.len(), 3);
        assert_eq!(g.column_gap, 8.0);
        assert_eq!(g.row_gap, 12.0);
        assert_eq!(r.column_span, 2);
        assert_eq!(r.constraints.flex_grow, 1.0);
        assert_eq!(r.constraints.min_width, Some(0.0));
        assert_eq!(r.line_clamp, Some(2));
    }

    #[test]
    fn utility_bridges_to_native_layout() {
        use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
        use cvkg_core::{Rect, Size};

        struct Fixed;
        impl LayoutView for Fixed {
            fn size_that_fits(
                &self,
                _p: SizeProposal,
                _s: &[&dyn LayoutView],
                _c: &mut LayoutCache,
            ) -> Size {
                Size {
                    width: 200.0,
                    height: 20.0,
                }
            }
            fn place_subviews(
                &self,
                _b: Rect,
                _s: &mut [&mut dyn LayoutView],
                _c: &mut LayoutCache,
            ) {
            }
        }

        let u = Utility::new().columns(3).gap(8.0).min_width(0.0).grow(1.0);
        assert_eq!(u.to_grid().map(|g| g.columns.len()), Some(3));
        let c = u.to_constrained(Fixed);
        assert_eq!(c.flex_weight(), 1.0);
        assert_eq!(<Constrained<Fixed> as LayoutView>::min_width(&c), Some(0.0));
        assert_eq!(
            c.size_that_fits(
                SizeProposal::new(Some(80.0), None),
                &[],
                &mut LayoutCache::new()
            )
            .width,
            200.0
        );
        let bounded = Utility::new().max_width(120.0).to_constrained(Fixed);
        assert_eq!(
            bounded
                .size_that_fits(
                    SizeProposal::new(Some(80.0), None),
                    &[],
                    &mut LayoutCache::new()
                )
                .width,
            120.0
        );
    }

    #[test]
    fn token_palette_resolves_fill() {
        let mut p = TokenPalette::new();
        p.insert("green-bg", [0.1, 0.2, 0.3, 1.0]);
        let r = Utility::new().fill_token("green-bg").resolve();
        assert_eq!(r.resolved_fill(&p), Some([0.1, 0.2, 0.3, 1.0]));
    }
}
