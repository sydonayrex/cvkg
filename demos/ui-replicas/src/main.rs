fn main() -> anyhow::Result<()> {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "demos/ui-replicas/out".to_string());
    for path in ui_replicas::render_all(std::path::Path::new(&out))? {
        println!("wrote {}", path.display());
    }
    Ok(())
}
