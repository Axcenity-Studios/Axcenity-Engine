//! The game's touch controls, `touch_controls.json` (optional): how its
//! maker changes the on-screen stick and buttons phone and tablet players
//! get ([`TouchLayout`], `core::touch`). Without the file a game gets
//! [`TouchLayout::default_for`] its input map.
//!
//! Each entry changes the default control of its `name`, or adds a new
//! one; `"remove": true` takes a default away, and `"replace": true` starts
//! from no controls at all. Places and sizes are in short sides (the
//! screen's shorter edge is 1), from a corner.
//!
//! ```json
//! {
//!   "opacity": 0.7,
//!   "controls": [
//!     { "name": "Jump", "label": "Hop", "size": 0.26 },
//!     { "name": "Crouch", "remove": true },
//!     { "name": "Dash", "action": "Dash", "label": "Dash",
//!       "corner": "bottom-right", "offset": [0.45, 0.45], "size": 0.14 }
//!   ]
//! }
//! ```
//!
//! A control's `action` is an input map action (`Jump`, `Move`...) or one
//! a script binds with `ContextActionService:BindAction`. `kind` is
//! `button` (the default) or `stick`; `show` is `always`, `tool` (while a
//! Tool is in hand) or `prompt` (while a ProximityPrompt shows); `toggle`
//! makes a button stay held until it's tapped again; `visible: false`
//! hides it until the player shows it in their edit mode.

use axcenity_core::input::InputMap;
use axcenity_core::touch::{
    Corner, TouchControl, TouchKind, TouchLayout, TouchShow, clamp_opacity, clamp_size,
};

use super::*;

pub const TOUCH_CONTROLS_FILE: &str = "touch_controls.json";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TouchFile {
    #[serde(default)]
    replace: bool,
    opacity: Option<f32>,
    #[serde(default)]
    controls: Vec<ControlEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ControlEntry {
    name: String,
    #[serde(default)]
    remove: bool,
    kind: Option<String>,
    action: Option<String>,
    label: Option<String>,
    corner: Option<String>,
    offset: Option<[f32; 2]>,
    size: Option<f32>,
    show: Option<String>,
    toggle: Option<bool>,
    visible: Option<bool>,
}

/// Reads a game's touch controls file, on top of the defaults for `map`.
/// A wrong value is an error naming the control.
pub fn parse_touch_controls(text: &str, map: &InputMap) -> Result<TouchLayout, String> {
    let file: TouchFile = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let mut layout = TouchLayout::default_for(map);
    if file.replace {
        layout.controls.clear();
    }
    if let Some(opacity) = file.opacity {
        layout.opacity = clamp_opacity(opacity);
    }
    for entry in file.controls {
        let name = entry.name.trim().to_owned();
        if name.is_empty() {
            return Err("a control has no name".to_owned());
        }
        if entry.remove {
            layout.controls.retain(|control| control.name != name);
            continue;
        }
        let bad =
            |what: &str, value: &str| format!("control \"{name}\": \"{value}\" isn't a {what}");
        let control = match layout.control_mut(&name) {
            Some(control) => control,
            None => {
                if entry.corner.is_none() || entry.offset.is_none() {
                    return Err(format!(
                        "control \"{name}\" is new, so it needs a \"corner\" and an \"offset\""
                    ));
                }
                layout.controls.push(TouchControl {
                    name: name.clone(),
                    kind: TouchKind::Button,
                    action: name.clone(),
                    label: name.clone(),
                    corner: Corner::BottomRight,
                    offset: [0.0, 0.0],
                    size: 0.14,
                    show: TouchShow::Always,
                    toggle: false,
                    visible: true,
                });
                layout.controls.last_mut().expect("just pushed")
            }
        };
        if let Some(kind) = &entry.kind {
            control.kind =
                TouchKind::from_name(kind).ok_or_else(|| bad("kind (button or stick)", kind))?;
        }
        if let Some(action) = entry.action {
            control.action = action;
        }
        if let Some(label) = entry.label {
            control.label = label;
        }
        if let Some(corner) = &entry.corner {
            control.corner = Corner::from_name(corner).ok_or_else(|| {
                bad(
                    "corner (top-left, top-right, bottom-left or bottom-right)",
                    corner,
                )
            })?;
        }
        if let Some(offset) = entry.offset {
            if !offset.iter().all(|n| n.is_finite()) {
                return Err(format!(
                    "control \"{name}\": its offset must be two numbers"
                ));
            }
            control.offset = offset;
        }
        if let Some(size) = entry.size {
            control.size = clamp_size(size);
        }
        if let Some(show) = &entry.show {
            control.show = TouchShow::from_name(show)
                .ok_or_else(|| bad("time to show (always, tool or prompt)", show))?;
        }
        if let Some(toggle) = entry.toggle {
            control.toggle = toggle;
        }
        if let Some(visible) = entry.visible {
            control.visible = visible;
        }
    }
    Ok(layout)
}

/// The touch controls in `folder`'s `touch_controls.json`, for a game whose
/// input map is `map`. No file is the defaults; a damaged one is too, and
/// is added to `problems`.
pub fn load_touch_controls(
    folder: &Path,
    map: &InputMap,
    problems: &mut Vec<LoadError>,
) -> TouchLayout {
    let path = folder.join(TOUCH_CONTROLS_FILE);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return TouchLayout::default_for(map),
        Err(source) => {
            problems.push(LoadError::Read { path, source });
            return TouchLayout::default_for(map);
        }
    };
    match parse_touch_controls(&text, map) {
        Ok(layout) => layout,
        Err(message) => {
            problems.push(LoadError::TouchControls { path, message });
            TouchLayout::default_for(map)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_changes_adds_and_removes_controls() {
        let text = r#"{
            "opacity": 0.8,
            "controls": [
                { "name": "Jump", "label": "Hop", "size": 0.26 },
                { "name": "Crouch", "remove": true },
                { "name": "Dash", "label": "Dash", "corner": "top-right",
                  "offset": [0.2, 0.3], "show": "tool", "toggle": true }
            ]
        }"#;
        let layout = parse_touch_controls(text, &InputMap::default()).unwrap();
        assert_eq!(layout.opacity, 0.8);
        let jump = layout.control("Jump").unwrap();
        assert_eq!((jump.label.as_str(), jump.size), ("Hop", 0.26));
        assert!(layout.control("Crouch").is_none());
        let dash = layout.control("Dash").unwrap();
        assert_eq!(dash.action, "Dash");
        assert_eq!(dash.corner, Corner::TopRight);
        assert_eq!(dash.offset, [0.2, 0.3]);
        assert_eq!(dash.show, TouchShow::Tool);
        assert!(dash.toggle);
        // Everything else is the defaults.
        assert_eq!(
            layout.control("Move"),
            TouchLayout::default().control("Move")
        );
    }

    #[test]
    fn replace_starts_from_nothing_and_mistakes_name_the_control() {
        let text = r#"{ "replace": true, "controls": [
            { "name": "Steer", "kind": "stick", "action": "Move",
              "corner": "bottom-left", "offset": [0.3, 0.3] } ] }"#;
        let layout = parse_touch_controls(text, &InputMap::default()).unwrap();
        assert_eq!(layout.controls.len(), 1);
        assert_eq!(layout.controls[0].kind, TouchKind::Stick);

        let map = InputMap::default();
        let new_without_place = r#"{ "controls": [ { "name": "Dash" } ] }"#;
        let error = parse_touch_controls(new_without_place, &map).unwrap_err();
        assert!(error.contains("\"Dash\" is new"), "{error}");
        let bad_corner = r#"{ "controls": [ { "name": "Jump", "corner": "middle" } ] }"#;
        let error = parse_touch_controls(bad_corner, &map).unwrap_err();
        assert!(
            error.contains("\"Jump\"") && error.contains("middle"),
            "{error}"
        );
        assert!(parse_touch_controls(r#"{ "colour": 1 }"#, &map).is_err());
    }

    #[test]
    fn no_file_is_the_defaults_and_a_damaged_one_is_reported() {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-touch-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let map = InputMap::default();
        let mut problems = Vec::new();
        assert_eq!(
            load_touch_controls(&folder, &map, &mut problems),
            TouchLayout::default()
        );
        assert!(problems.is_empty());
        fs::write(folder.join(TOUCH_CONTROLS_FILE), "{ nope").unwrap();
        assert_eq!(
            load_touch_controls(&folder, &map, &mut problems),
            TouchLayout::default()
        );
        assert!(matches!(problems[..], [LoadError::TouchControls { .. }]));
        let _ = fs::remove_dir_all(&folder);
    }
}
