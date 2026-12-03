use cvkg_core::{Rect, Renderer, Size, SizeProposal, View};

#[derive(Clone)]
struct Dummy;
impl View for Dummy {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, _: &mut dyn Renderer, _: Rect) {}
    fn intrinsic_size(&self, _: &mut dyn Renderer, _: SizeProposal) -> Size {
        Size::ZERO
    }
}

#[test]
fn english_aliases_compile() {
    let _ = Dummy.glass(8.0, 1.0, 0.5);
    let _ = Dummy.glow("#ff00ff", 4.0, 1.0);
    let _ = Dummy.clip(0.5, 0.0);
    let _ = Dummy.shatter(8, 1.0);
    let _ = Dummy.shared_element("hero");
}

#[test]
fn english_aliases_match_norse_types() {
    fn takes_glass<M>(_: cvkg_core::ModifiedView<Dummy, M>) {}
    let _v = |v: Dummy| {
        let a = v.clone().bifrost(8.0, 1.0, 0.5);
        let b = v.glass(8.0, 1.0, 0.5);
        takes_glass(a);
        takes_glass(b);
    };
}
