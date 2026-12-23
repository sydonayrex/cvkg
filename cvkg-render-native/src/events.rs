use std::path::PathBuf;

/// Normalise a winit physical-key debug string into the shared logical name.
///
/// Extracted from [`convert_keyboard_event`] so the platform boundary can be
/// unit-tested without constructing a `winit::event::KeyEvent` (which has
/// private platform-specific fields).
pub(crate) fn normalize_key_code(raw: &str) -> String {
    cvkg_core::normalize_key_name(raw).unwrap_or_else(|| raw.to_string())
}
use winit::event::{ElementState, Ime, KeyEvent};
use winit::keyboard::{ModifiersState, PhysicalKey};

/// Converts a winit keyboard event into a CVKG event.
pub fn convert_keyboard_event(
    event: KeyEvent,
    modifiers: &ModifiersState,
) -> Option<cvkg_core::Event> {
    // Unidentified physical keys (dead keys, some media/IME keys) still carry
    // a logical key; fall back to it instead of dropping the event.
    let code_name = match event.physical_key {
        PhysicalKey::Code(code) => format!("{code:?}"),
        _ => match &event.logical_key {
            winit::keyboard::Key::Character(text) if !text.is_empty() => text.to_string(),
            winit::keyboard::Key::Named(name) => format!("{name:?}"),
            _ => return None,
        },
    };
    {
        let cvkg_mods = cvkg_core::KeyModifiers {
            shift: modifiers.shift_key(),
            ctrl: modifiers.control_key(),
            alt: modifiers.alt_key(),
            meta: modifiers.super_key(),
        };
        let is_pressed = event.state == ElementState::Pressed;

        // Prefer layout-aware text for printable input. This fixes shifted symbols
        // and non-US layouts. Do not use it for command chords (ctrl/alt/meta),
        // where components should see key names for shortcuts/navigation.
        // The logical key carries the layout-aware character for both press
        // and release, so KeyDown and KeyUp agree on a key's name (pressed-key
        // tracking would otherwise stick: "A" down, "a" up).
        let logical_text = match &event.logical_key {
            winit::keyboard::Key::Character(text)
                if !text.is_empty() && !text.chars().any(|c| c.is_control()) =>
            {
                Some(text.to_string())
            }
            _ => None,
        };
        let key_str = if is_pressed {
            let has_command_mod = cvkg_mods.ctrl || cvkg_mods.alt || cvkg_mods.meta;
            let text = event
                .text
                .as_ref()
                .map(|s| s.as_str())
                .filter(|s| !s.is_empty() && !s.chars().any(|c| c.is_control()));
            if !has_command_mod {
                if let Some(text) = text {
                    text.to_string()
                } else {
                    normalize_key_code(&code_name)
                }
            } else {
                normalize_key_code(&code_name)
            }
        } else {
            logical_text.unwrap_or_else(|| normalize_key_code(&code_name))
        };

        if is_pressed {
            Some(cvkg_core::Event::KeyDown {
                key: key_str,
                modifiers: cvkg_mods,
            })
        } else {
            Some(cvkg_core::Event::KeyUp {
                key: key_str,
                modifiers: cvkg_mods,
            })
        }
    }
}

/// Converts a winit IME event into a CVKG event.
///
/// `Preedit` carries in-progress composition text and is forwarded as
/// [`cvkg_core::Event::ImePreedit`] so components can render it inline.
/// `Enabled`/`Disabled` only toggle IME session state and have no
/// component-visible payload, so they map to `None`.
pub fn convert_ime_event(event: Ime) -> Option<cvkg_core::Event> {
    match event {
        Ime::Commit(string) => Some(cvkg_core::Event::Ime(string)),
        Ime::Preedit(text, cursor) => Some(cvkg_core::Event::ImePreedit { text, cursor }),
        Ime::Enabled | Ime::Disabled => None,
    }
}

/// Converts a winit mouse event into a CVKG event.
pub fn convert_mouse_event(
    state: ElementState,
    position: [f32; 2],
    button: u32,
) -> cvkg_core::Event {
    match state {
        ElementState::Pressed => cvkg_core::Event::PointerDown {
            x: position[0],
            y: position[1],
            button,
            proximity_field: 0.0,
            tilt: None,
            azimuth: None,
            pressure: Some(1.0),
            barrel_rotation: None,
            pointer_precision: 0.0,
        },
        ElementState::Released => cvkg_core::Event::PointerUp {
            x: position[0],
            y: position[1],
            button,
            tilt: None,
            azimuth: None,
            pressure: Some(0.0),
            barrel_rotation: None,
            pointer_precision: 0.0,
        },
    }
}

/// Searches known asset directories for 'icon.png'.
/// Returns a winit Icon if found and decodable, None otherwise.
pub fn load_icon() -> Option<winit::window::Icon> {
    let base = std::env::current_dir().unwrap_or_else(|e| {
        tracing::warn!(
            "[Native] Failed to get current directory for icon search: {}",
            e
        );
        PathBuf::new()
    });

    let mut candidates = vec![
        base.join("icon.png"),
        base.join("crates/ulfhednar/icons/icon.png"),
        base.join("ulfhednar/icons/icon.png"),
        base.join("crates/ulfhednar/assets/icon.png"),
        base.join("ulfhednar/assets/icon.png"),
        base.join("assets/icon.png"),
    ];

    if let Ok(exe_path) = std::env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        candidates.push(exe_dir.join("icons/icon.png"));
        candidates.push(exe_dir.join("assets/icon.png"));
        candidates.push(exe_dir.join("icon.png"));
        if let Some(parent) = exe_dir.parent() {
            candidates.push(parent.join("icons/icon.png"));
            candidates.push(parent.join("assets/icon.png"));
            candidates.push(parent.join("icon.png"));
        }
    }

    for path in candidates {
        if !path.exists() {
            tracing::debug!("[Native] Icon candidate not found: {:?}", path);
            continue;
        }

        match image::open(&path) {
            Ok(img) => {
                let rgba = img.to_rgba8();
                let (width, height) = rgba.dimensions();
                match winit::window::Icon::from_rgba(rgba.into_raw(), width, height) {
                    Ok(icon) => {
                        tracing::info!("[Native] Successfully loaded app icon from: {:?}", path);
                        return Some(icon);
                    }
                    Err(e) => {
                        tracing::warn!("[Native] Icon format error at {:?}: {}", path, e);
                    }
                }
            }
            Err(e) => {
                tracing::warn!("[Native] Failed to open icon image at {:?}: {}", path, e);
            }
        }
    }

    tracing::warn!(
        "[Native] Failed to find icon.png in any search path (CWD: {:?})",
        base
    );
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // P1-5: native physical codes must produce the same logical key names as
    // web KeyboardEvent.key so shared shortcut handlers work on both targets.
    #[test]
    fn physical_codes_are_normalized_to_logical_keys() {
        assert_eq!(normalize_key_code("KeyA"), "a");
        assert_eq!(normalize_key_code("Digit1"), "1");
        assert_eq!(normalize_key_code("ShiftLeft"), "ShiftLeft"); // bare modifiers stay raw
        assert_eq!(normalize_key_code("Escape"), "Escape");
        assert_eq!(normalize_key_code("Space"), "Space");
        assert_eq!(normalize_key_code("CustomKey"), "CustomKey");
    }
}
