//! Action mapping system.

use crate::backend::InputEvent;
use std::collections::HashMap;

/// A binding from a physical input to an action.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Binding {
    /// A button press.
    Button(u32),
    /// An axis value.
    Axis(u32),
    /// An axis range trigger (activates when axis is in [min, max]).
    AxisRange(u32, f32, f32),
    /// A chord (all sub-bindings must be active).
    Chord(Vec<Binding>),
}

/// Per-action configuration.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ActionConfig {
    /// Binding for this action.
    pub binding: Binding,
    /// Axis sensitivity multiplier (default 1.0).
    pub sensitivity: f32,
    /// Invert axis direction.
    pub invert: bool,
}

impl Default for ActionConfig {
    fn default() -> Self {
        Self {
            binding: Binding::Button(0),
            sensitivity: 1.0,
            invert: false,
        }
    }
}

impl From<Binding> for ActionConfig {
    fn from(binding: Binding) -> Self {
        Self {
            binding,
            ..Default::default()
        }
    }
}

/// Maps abstract action names to physical input bindings.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ActionMap {
    bindings: HashMap<String, ActionConfig>,
}

impl ActionMap {
    /// Creates an empty action map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds an action name to a physical input with default config.
    pub fn bind(&mut self, action: impl Into<String>, binding: Binding) {
        self.bindings.insert(action.into(), binding.into());
    }

    /// Binds an action name to a physical input with custom config.
    pub fn bind_with_config(&mut self, action: impl Into<String>, config: ActionConfig) {
        self.bindings.insert(action.into(), config);
    }

    /// Sets the sensitivity multiplier for an action.
    pub fn set_sensitivity(&mut self, action: &str, sensitivity: f32) {
        if let Some(config) = self.bindings.get_mut(action) {
            config.sensitivity = sensitivity;
        }
    }

    /// Sets the invert flag for an action.
    pub fn set_invert(&mut self, action: &str, invert: bool) {
        if let Some(config) = self.bindings.get_mut(action) {
            config.invert = invert;
        }
    }

    /// Evaluates an input event against all bindings.
    /// Returns the names of actions that were triggered.
    ///
    /// Note: chord bindings are evaluated against an EMPTY held-set in this
    /// method (no state context). Because of this, chord bindings will never
    /// fire from `evaluate`. Use [`evaluate_with_state`] for chord support.
    pub fn evaluate(&self, event: &InputEvent) -> Vec<String> {
        let mut triggered = Vec::new();
        for (name, config) in &self.bindings {
            if Self::matches_event(&config.binding, event) {
                triggered.push(name.clone());
            }
        }
        triggered
    }

    /// Evaluates an input event against all bindings, taking the current
    /// [`InputState`](crate::InputState) into account.
    ///
    /// Chord bindings are checked against the held-set in `state` (gamepad
    /// buttons currently pressed / axes currently in range / keys currently
    /// held / mouse buttons currently held). Non-chord bindings continue to
    /// fire per-event (button event with pressure > 0, axis event, etc.).
    pub fn evaluate_with_state(
        &self,
        event: &InputEvent,
        state: &crate::InputState,
    ) -> Vec<String> {
        let mut triggered = Vec::new();
        for (name, config) in &self.bindings {
            if Self::matches_event(&config.binding, event) {
                triggered.push(name.clone());
            }
        }
        // Additionally, check chord bindings against the held-set.
        for (name, config) in &self.bindings {
            if !triggered.contains(name)
                && let Binding::Chord(subs) = &config.binding
                && !subs.is_empty()
                && subs.iter().all(|s| Self::sub_binding_held(s, state))
            {
                triggered.push(name.clone());
            }
        }
        triggered
    }

    /// Evaluates an axis event and returns the adjusted value (sensitivity + invert applied).
    pub fn evaluate_axis(&self, action: &str, raw_value: f32) -> Option<f32> {
        let config = self.bindings.get(action)?;
        match config.binding {
            Binding::Axis(_) | Binding::AxisRange(_, _, _) => {
                let mut value = raw_value * config.sensitivity;
                if config.invert {
                    value = -value;
                }
                Some(value.clamp(-1.0, 1.0))
            }
            _ => None,
        }
    }

    /// Checks if a binding matches an event (per-event, non-chord semantics).
    fn matches_event(binding: &Binding, event: &InputEvent) -> bool {
        match (binding, event) {
            (
                Binding::Button(btn),
                InputEvent::GamepadButton {
                    button, pressure, ..
                },
            ) => *btn == *button && *pressure > 0.0,
            (Binding::Axis(axis), InputEvent::GamepadAxis { axis: a, .. }) => axis == a,
            (
                Binding::AxisRange(axis, min, max),
                InputEvent::GamepadAxis { axis: a, value, .. },
            ) => axis == a && *value >= *min && *value <= *max,
            // Chords require held-state context and are evaluated in
            // `evaluate_with_state`; a single event can never satisfy a chord.
            (Binding::Chord(_), _) => false,
            _ => false,
        }
    }

    /// Returns true if a sub-binding is currently satisfied by the held set in `state`.
    fn sub_binding_held(sub: &Binding, state: &crate::InputState) -> bool {
        match sub {
            Binding::Button(btn) => state
                .gamepads
                .values()
                .any(|gp| Self::gamepad_button_held(gp, *btn)),
            Binding::Axis(axis) => state.gamepads.values().any(|gp| {
                // A pure-Axis sub-binding without a range is satisfied by *any*
                // non-zero value for that axis index. We translate the raw
                // integer index to the equivalent `GamepadAxis` variant.
                if let Some(key) = Self::axis_index_to_variant(*axis) {
                    gp.axes.get(&key).copied().unwrap_or(0.0) != 0.0
                } else {
                    // Unknown axis index — fall back to non-ranged trigger via Raw.
                    gp.axes.values().any(|v| *v != 0.0)
                }
            }),
            Binding::AxisRange(axis, min, max) => state.gamepads.values().any(|gp| {
                Self::axis_index_to_variant(*axis)
                    .and_then(|key| gp.axes.get(&key).copied())
                    .is_some_and(|v| v >= *min && v <= *max)
            }),
            Binding::Chord(nested) => nested.iter().all(|s| Self::sub_binding_held(s, state)),
        }
    }

    /// Translates a raw gamepad axis index into a typed `GamepadAxis` variant.
    fn axis_index_to_variant(idx: u32) -> Option<crate::GamepadAxis> {
        match idx {
            0 => Some(crate::GamepadAxis::LeftStickX),
            1 => Some(crate::GamepadAxis::LeftStickY),
            2 => Some(crate::GamepadAxis::RightStickX),
            3 => Some(crate::GamepadAxis::RightStickY),
            4 => Some(crate::GamepadAxis::LeftTrigger),
            5 => Some(crate::GamepadAxis::RightTrigger),
            other => Some(crate::GamepadAxis::Raw(other)),
        }
    }

    /// Returns true if the given gamepad button input index is currently pressed.
    fn gamepad_button_held(gp: &crate::GamepadState, btn_index: u32) -> bool {
        let expected: Option<crate::GamepadButton> = match btn_index {
            0 => Some(crate::GamepadButton::South),
            1 => Some(crate::GamepadButton::East),
            2 => Some(crate::GamepadButton::West),
            3 => Some(crate::GamepadButton::North),
            4 => Some(crate::GamepadButton::LeftBumper),
            5 => Some(crate::GamepadButton::RightBumper),
            6 => Some(crate::GamepadButton::LeftTrigger),
            7 => Some(crate::GamepadButton::RightTrigger),
            8 => Some(crate::GamepadButton::Select),
            9 => Some(crate::GamepadButton::Start),
            10 => Some(crate::GamepadButton::LeftStick),
            11 => Some(crate::GamepadButton::RightStick),
            12 => Some(crate::GamepadButton::DpadUp),
            13 => Some(crate::GamepadButton::DpadDown),
            14 => Some(crate::GamepadButton::DpadLeft),
            15 => Some(crate::GamepadButton::DpadRight),
            16 => Some(crate::GamepadButton::Home),
            other => Some(crate::GamepadButton::Raw(other)),
        };
        if let Some(button) = expected {
            gp.buttons.get(&button).copied().unwrap_or(0.0) > 0.0
        } else {
            false
        }
    }
}

/// Deadzone math utilities.
pub mod deadzone {
    /// Applies a linear deadzone to a single axis value.
    ///
    /// Values within `threshold` of 0.0 are clamped to 0.0.
    /// Values at full deflection (±1.0) are preserved.
    pub fn apply(value: f32, threshold: f32) -> f32 {
        // A threshold at or above full deflection has no usable range.
        if threshold.is_nan() || threshold >= 1.0 {
            return 0.0;
        }
        if value.abs() <= threshold {
            0.0
        } else {
            // Rescale so that threshold maps to 0.0 and 1.0 maps to 1.0
            let sign = value.signum();
            let magnitude = (value.abs() - threshold) / (1.0 - threshold);
            sign * magnitude.clamp(0.0, 1.0)
        }
    }

    /// Applies a radial deadzone to a 2D stick.
    ///
    /// If the stick magnitude is below `threshold`, returns (0.0, 0.0).
    /// Otherwise rescales so the output fills the full circle.
    pub fn radial(x: f32, y: f32, threshold: f32) -> (f32, f32) {
        // NaN passthrough
        if x.is_nan() || y.is_nan() {
            return (f32::NAN, f32::NAN);
        }
        if threshold.is_nan() || threshold >= 1.0 {
            return (0.0, 0.0);
        }
        let mag = (x * x + y * y).sqrt();
        if mag <= threshold || mag == 0.0 {
            (0.0, 0.0)
        } else {
            // Rescale: threshold maps to 0.0, 1.0 maps to 1.0
            // Ensure output never exceeds unit circle
            let new_mag = ((mag - threshold) / (1.0 - threshold)).min(1.0);
            let scale = new_mag / mag;
            (x * scale, y * scale)
        }
    }
}

#[cfg(test)]
mod deadzone_tests {
    use super::deadzone;

    #[test]
    fn threshold_at_full_deflection_is_safe() {
        assert_eq!(deadzone::apply(0.5, 1.0), 0.0);
        assert_eq!(deadzone::apply(0.5, 2.0), 0.0);
        assert_eq!(deadzone::radial(0.5, 0.5, 1.0), (0.0, 0.0));
        assert!(
            deadzone::apply(f32::NAN, 0.2).is_nan(),
            "NaN passes through like radial"
        );
    }

    #[test]
    fn normal_threshold_rescales() {
        assert_eq!(deadzone::apply(0.2, 0.2), 0.0);
        assert!((deadzone::apply(1.0, 0.2) - 1.0).abs() < 1e-6);
        let (x, y) = deadzone::radial(1.0, 0.0, 0.5);
        assert!(x > 0.99 && y.abs() < 1e-6);
    }
}

#[cfg(all(test, feature = "serde"))]
mod serde_tests {
    use super::*;

    #[test]
    fn test_serde_roundtrip_json() {
        let mut map = ActionMap::new();
        map.bind("jump", Binding::Button(0));
        map.bind("fire", Binding::Button(1));
        map.bind_with_config(
            "steer",
            ActionConfig {
                binding: Binding::Axis(0),
                sensitivity: 0.5,
                invert: true,
            },
        );

        let json = serde_json::to_string(&map).expect("serialize");
        let deserialized: ActionMap = serde_json::from_str(&json).expect("deserialize");

        assert_eq!(map, deserialized);
    }

    #[test]
    fn test_serde_roundtrip_toml() {
        let mut map = ActionMap::new();
        map.bind("pause", Binding::Button(9));

        let toml_str = toml::to_string(&map).expect("serialize to toml");
        let deserialized: ActionMap = toml::from_str(&toml_str).expect("deserialize from toml");

        assert_eq!(map, deserialized);
    }
}

#[cfg(test)]
mod action_audit_tests {
    use super::*;
    use crate::{DeviceId, GamepadAxis, GamepadButton, GamepadState, InputState};

    fn gamepad_state(
        button: Option<GamepadButton>,
        axis: Option<(GamepadAxis, f32)>,
    ) -> InputState {
        let mut state = InputState::new();
        let mut gp = GamepadState::new();
        gp.connected = true;
        if let Some(b) = button {
            gp.buttons.insert(b, 1.0);
        }
        if let Some((a, v)) = axis {
            gp.axes.insert(a, v);
        }
        state.gamepads.insert(DeviceId(0), gp);
        state
    }

    #[test]
    fn chord_binding_never_matches_single_event() {
        let mut map = ActionMap::new();
        map.bind(
            "combo",
            Binding::Chord(vec![Binding::Button(0), Binding::Button(1)]),
        );
        let event = InputEvent::GamepadButton {
            device: DeviceId(0),
            button: 0,
            pressure: 1.0,
        };
        assert!(map.evaluate(&event).is_empty());

        let state = gamepad_state(Some(GamepadButton::South), None);
        // Only one of the chord buttons is held: chord must not fire.
        assert!(map.evaluate_with_state(&event, &state).is_empty());
    }

    #[test]
    fn chord_axis_range_requires_actual_held_range() {
        let mut map = ActionMap::new();
        map.bind(
            "aim",
            Binding::Chord(vec![Binding::Button(0), Binding::AxisRange(1, 0.5, 1.0)]),
        );
        let event = InputEvent::GamepadButton {
            device: DeviceId(0),
            button: 0,
            pressure: 1.0,
        };
        let outside = gamepad_state(
            Some(GamepadButton::South),
            Some((GamepadAxis::LeftStickY, 0.2)),
        );
        assert!(map.evaluate_with_state(&event, &outside).is_empty());

        let inside = gamepad_state(
            Some(GamepadButton::South),
            Some((GamepadAxis::LeftStickY, 0.8)),
        );
        assert_eq!(
            map.evaluate_with_state(&event, &inside),
            vec!["aim".to_string()]
        );
    }

    #[test]
    fn chord_matches_when_all_parts_held() {
        let mut map = ActionMap::new();
        map.bind(
            "combo",
            Binding::Chord(vec![Binding::Button(0), Binding::Button(1)]),
        );
        let mut state = InputState::new();
        let mut gp = GamepadState::new();
        gp.buttons.insert(GamepadButton::South, 1.0);
        gp.buttons.insert(GamepadButton::East, 1.0);
        state.gamepads.insert(DeviceId(0), gp);
        let event = InputEvent::GamepadButton {
            device: DeviceId(0),
            button: 0,
            pressure: 1.0,
        };
        assert_eq!(
            map.evaluate_with_state(&event, &state),
            vec!["combo".to_string()]
        );
    }

    #[test]
    fn empty_chord_never_triggers() {
        let mut map = ActionMap::new();
        map.bind("empty_combo", Binding::Chord(vec![]));
        let state = InputState::new();
        let event = InputEvent::GamepadButton {
            device: DeviceId(0),
            button: 0,
            pressure: 1.0,
        };
        assert!(map.evaluate_with_state(&event, &state).is_empty());
    }
}
