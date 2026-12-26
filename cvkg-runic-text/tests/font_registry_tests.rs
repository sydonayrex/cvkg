//! Integration test for the global custom-font registry.

use cvkg_runic_text::{
    clear_default_font_family, clear_fonts, effective_default_family, register_font_bytes,
    set_default_font_family, with_shared_engine,
};

#[test]
fn custom_font_registers_and_shapes() {
    clear_fonts();
    assert!(register_font_bytes(b"not a font").is_err());

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Fonts/Jupiteroid.ttf");
    let bytes = std::fs::read(path).expect("bundled font");
    register_font_bytes(&bytes).expect("valid font");
    set_default_font_family("Jupiteroid");
    assert_eq!(effective_default_family(), "Jupiteroid");

    let shaped = with_shared_engine(|engine| {
        let style = cvkg_runic_text::TextStyle::new(&effective_default_family(), 16.0);
        engine.shape_layout(
            &[cvkg_runic_text::TextSpan::new("Custom font", style)],
            None,
            cvkg_runic_text::TextAlign::Start,
            cvkg_runic_text::TextOverflow::Clip,
        )
    });
    assert!(shaped.is_ok() && !shaped.unwrap().glyphs.is_empty());

    clear_default_font_family();
    clear_fonts();
}
