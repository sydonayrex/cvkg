use cvkg_core::Rect;
use cvkg_core::{BidiDirection, mirror_rect};

#[test]
fn auto_direction_uses_first_strong_character() {
    assert_eq!(BidiDirection::Auto.resolve("hello"), BidiDirection::Ltr);
    assert_eq!(BidiDirection::Auto.resolve("مرحبا"), BidiDirection::Rtl);
    assert_eq!(BidiDirection::Auto.resolve("שלום"), BidiDirection::Rtl);
    assert_eq!(BidiDirection::Auto.resolve("123 hello"), BidiDirection::Ltr);
    assert_eq!(BidiDirection::Rtl.resolve("hello"), BidiDirection::Rtl);
}

#[test]
fn mirroring_flips_horizontal_position_within_the_container() {
    let mirrored = mirror_rect(Rect::new(10.0, 4.0, 20.0, 8.0), 100.0);
    assert_eq!(mirrored.x, 70.0);
    assert_eq!(mirrored.y, 4.0);
    assert_eq!(mirrored.width, 20.0);
    assert_eq!(mirrored.height, 8.0);
}

#[test]
fn split_runs_separates_ltr_and_rtl_segments() {
    use cvkg_core::split_runs;
    let runs = split_runs("abcمرحبا");
    assert_eq!(runs.len(), 2);
    assert_eq!((runs[0].start, runs[0].end), (0, 3));
    assert_eq!(runs[0].direction, cvkg_core::BidiDirection::Ltr);
    assert_eq!((runs[1].start, runs[1].end), (3, 13));
    assert_eq!(runs[1].direction, cvkg_core::BidiDirection::Rtl);
}

#[test]
fn split_runs_handles_neutral_digits_and_punctuation() {
    use cvkg_core::split_runs;
    // Neutrals attach to the preceding run; digits are LTR-strong.
    let runs = split_runs("مرحبا 123!");
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].direction, cvkg_core::BidiDirection::Rtl);
    assert_eq!(runs[1].direction, cvkg_core::BidiDirection::Ltr);
    // Full coverage, no gaps, no overlaps.
    assert_eq!(runs[0].start, 0);
    assert_eq!(runs.last().unwrap().end, "مرحبا 123!".len());
    for w in runs.windows(2) {
        assert_eq!(w[0].end, w[1].start);
    }
}

#[test]
fn split_runs_leading_neutrals_form_their_own_run() {
    use cvkg_core::split_runs;
    let runs = split_runs("  hello");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].direction, cvkg_core::BidiDirection::Ltr);
    assert_eq!((runs[0].start, runs[0].end), (0, "  hello".len()));
}

#[test]
fn split_runs_empty_and_neutral_only() {
    use cvkg_core::split_runs;
    assert!(split_runs("").is_empty());
    let runs = split_runs("...");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].direction, cvkg_core::BidiDirection::Ltr);
}

#[test]
fn split_runs_mixed_directions_stay_contiguous() {
    use cvkg_core::split_runs;
    let text = "hi שלום abc";
    let runs = split_runs(text);
    assert!(runs.len() >= 3);
    assert_eq!(runs[0].start, 0);
    assert_eq!(runs.last().unwrap().end, text.len());
    for w in runs.windows(2) {
        assert_eq!(w[0].end, w[1].start);
    }
}
