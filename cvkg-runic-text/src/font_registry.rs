//! Global font registry shared by all CVKG renderers and text measurement paths.
//!
//! Applications register their own TrueType/OpenType fonts once (from bytes or a
//! file path), and every renderer picks them up automatically. Registered fonts
//! are selectable through `TextStyle::family` / `Text::family`, and an optional
//! default family override lets an app replace CVKG's built-in UI face globally.
//!
//! ```no_run
//! use cvkg_runic_text::{register_font_bytes, set_default_font_family};
//! let bytes = std::fs::read("MyFont.ttf").unwrap();
//! register_font_bytes(&bytes).unwrap();
//! set_default_font_family("MyFont");
//! ```

use std::path::Path;
use std::sync::{Mutex, OnceLock};

use crate::{FontLoadError, TextEngine};

/// Snapshot of user-registered font configuration.
#[derive(Debug, Clone, Default)]
struct FontConfig {
    fonts: Vec<Vec<u8>>,
    default_family: Option<String>,
    load_system_fonts: bool,
    /// Bumped whenever config changes so cached engines are invalidated.
    revision: u64,
}

static CONFIG: OnceLock<Mutex<FontConfig>> = OnceLock::new();
static ENGINE: OnceLock<Mutex<(u64, TextEngine)>> = OnceLock::new();
static BUNDLED_REGISTERED: OnceLock<()> = OnceLock::new();


/// Register every font bundled in `cvkg-runic-text/Fonts` into the global
/// registry. Idempotent and called automatically by [`with_shared_engine`], so
/// applications have all bundled families (Crimson Pro, G.I. 400/530/750,
/// Jupiteroid, Lanix Ox, Lato, Napalm, Noto, Oserif, Oswald) by default
/// without calling any setup function.
pub fn register_bundled_fonts() {
    BUNDLED_REGISTERED.get_or_init(|| {
        let mut cfg = config().lock().unwrap_or_else(|e| e.into_inner());
        for (_, bytes) in crate::engine::bundled_fonts() {
            cfg.fonts.push(bytes.to_vec());
        }
        cfg.revision += 1;
    });
}

fn ensure_bundled_fonts() {
    register_bundled_fonts();
}

fn config() -> &'static Mutex<FontConfig> {
    CONFIG.get_or_init(|| Mutex::new(FontConfig::default()))
}

fn engine_slot() -> &'static Mutex<(u64, TextEngine)> {
    ENGINE.get_or_init(|| Mutex::new((0, TextEngine::new_light())))
}

/// Register a custom font from raw TrueType/OpenType bytes.
///
/// The bytes are validated (SFNT signature) and stored in the global registry.
/// All renderers and text measurement paths see the font on their next frame.
pub fn register_font_bytes(bytes: &[u8]) -> Result<(), FontLoadError> {
    let _ = crate::load_font_bytes(bytes)?;
    let mut cfg = config().lock().unwrap_or_else(|e| e.into_inner());
    cfg.fonts.push(bytes.to_vec());
    cfg.revision += 1;
    Ok(())
}

/// Register a custom font from a file path.
pub fn register_font_file(path: &Path) -> Result<(), FontLoadError> {
    let bytes = std::fs::read(path)?;
    register_font_bytes(&bytes)
}

/// Register several custom fonts at once.
pub fn register_fonts(files: &[&Path]) -> Result<(), FontLoadError> {
    for path in files {
        register_font_file(path)?;
    }
    Ok(())
}

/// Set the default UI font family used by renderers when no explicit family is
/// given on a `TextStyle` or `Text` view.
///
/// Call [`clear_default_font_family`] to restore the bundled default (`Jupiteroid`).
pub fn set_default_font_family(family: impl Into<String>) {
    let mut cfg = config().lock().unwrap_or_else(|e| e.into_inner());
    cfg.default_family = Some(family.into());
    cfg.revision += 1;
}

/// Restore the bundled default font family (`Jupiteroid`).
pub fn clear_default_font_family() {
    let mut cfg = config().lock().unwrap_or_else(|e| e.into_inner());
    cfg.default_family = None;
    cfg.revision += 1;
}

/// Current default font family override, if any.
pub fn default_font_family() -> Option<String> {
    config()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .default_family
        .clone()
}

/// Opt in to scanning OS font directories in addition to bundled and registered fonts.
pub fn set_load_system_fonts(enabled: bool) {
    let mut cfg = config().lock().unwrap_or_else(|e| e.into_inner());
    if cfg.load_system_fonts != enabled {
        cfg.load_system_fonts = enabled;
        cfg.revision += 1;
    }
}

/// Return the default family name for renderer text shaping.
pub fn effective_default_family() -> String {
    default_font_family().unwrap_or_else(|| "Jupiteroid".to_string())
}

/// Run `f` with a mutable reference to the shared `TextEngine`, rebuilding it
/// automatically when the registry changes.
///
/// The lock is held for the duration of `f`; callers should not perform
/// recursive calls into the registry from inside the closure.
pub fn with_shared_engine<R>(f: impl FnOnce(&mut TextEngine) -> R) -> R {
    ensure_bundled_fonts();
    let cfg = config().lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut slot = engine_slot().lock().unwrap_or_else(|e| e.into_inner());
    if slot.0 != cfg.revision {
        let mut engine = TextEngine::new_light();
        for font in &cfg.fonts {
            engine.load_font_data(font.clone());
        }
        if cfg.load_system_fonts {
            engine.load_system_fonts();
        }
        *slot = (cfg.revision, engine);
    }
    f(&mut slot.1)
}

/// Clear all registered fonts and restore defaults (primarily for tests).
pub fn clear_fonts() {
    let mut cfg = config().lock().unwrap_or_else(|e| e.into_inner());
    cfg.fonts.clear();
    cfg.default_family = None;
    cfg.load_system_fonts = false;
    cfg.revision += 1;
}
