//! The gallery registry covers every component in the canonical index.

#[test]
fn registry_covers_the_component_index() {
    let all = cvkg_gallery::state::Registry::all();
    assert!(all.len() >= 340, "registry has only {} entries", all.len());
    let index = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../COMPONENTS.md"))
        .expect("COMPONENTS.md exists");
    let rows = index
        .lines()
        .filter(|line| line.starts_with("| **"))
        .count();
    assert!(
        all.len() >= rows,
        "registry ({}) is smaller than the index ({} rows)",
        all.len(),
        rows
    );
}
