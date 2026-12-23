//! Touch screens in the player: whether this device has one, the
//! `--touch` mouse-as-finger switch for trying a phone game on a computer,
//! the player's own touch control edits (`touch_controls.json` in the
//! game's player data folder, beside `graphics.json`), and how a held
//! control becomes input the game understands.
//!
//! The controls themselves (`ui::TouchControls`) live in [`PlayerInput`],
//! which hands them every finger the game's GUI didn't take (`lib.rs`'s
//! `process_touches`) and presses what they hold each frame
//! ([`PlayerInput::press_touch_controls`]).
//!
//! [`PlayerInput`]: crate::input::PlayerInput
//! [`PlayerInput::press_touch_controls`]: crate::input::PlayerInput::press_touch_controls

use axcenity_platform::fs;
use std::path::Path;

use axcenity_core::KeyCode;
use axcenity_core::input::{Input, InputMap};
use axcenity_core::touch::{ControlEdit, Corner, TouchControl, TouchEdits, TouchKind, TouchLayout};

/// The player's edits file's name in the game's player data folder.
pub const FILE_NAME: &str = "touch_controls.json";

/// The environment switch that does what `--touch` does.
pub const MOUSE_AS_TOUCH: &str = "AXCENITY_MOUSE_AS_TOUCH";

/// How far a finger turns the camera, against the mouse: one pixel of a
/// finger's drag on a screen 1080 pixels on its short side turns it as far
/// as this many pixels of mouse movement.
pub const LOOK_SCALE: f32 = 0.6;

/// True on a phone or tablet, whose screen is its only input.
pub const TOUCH_DEVICE: bool = cfg!(any(target_os = "android", target_os = "ios"));

/// Whether this device's screen is its input: [`TOUCH_DEVICE`], unless the
/// host says otherwise ([`set_touch_screen`]).
static TOUCH_SCREEN: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(TOUCH_DEVICE);

/// The host's answer, before [`crate::run`]: whether the device's screen is
/// its input (a web page asks the browser: a phone's has no mouse).
pub fn set_touch_screen(on: bool) {
    TOUCH_SCREEN.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether this device's screen is its input: a phone or tablet, or a web
/// page on one. Its touch controls show; it has no keyboard or mouse.
pub fn touch_screen() -> bool {
    TOUCH_SCREEN.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether the left mouse button is a finger this run: `--touch`, or
/// `AXCENITY_MOUSE_AS_TOUCH=1`.
pub fn mouse_as_touch(flag: bool) -> bool {
    flag || std::env::var(MOUSE_AS_TOUCH).is_ok_and(|value| value == "1" || value == "true")
}

/// The game's touch layout: the project's (`touch_controls.json` in the
/// game, over the defaults), with a button for each action a script bound
/// with `createTouchButton` that the layout doesn't already have. Those go
/// in a column down the right edge, under the top corner.
pub fn game_layout(project: &TouchLayout, script_buttons: &[(String, String)]) -> TouchLayout {
    let mut layout = project.clone();
    let mut row = 0;
    for (action, title) in script_buttons {
        if layout
            .controls
            .iter()
            .any(|control| control.action == *action)
        {
            continue;
        }
        layout.controls.push(TouchControl {
            name: action.clone(),
            kind: TouchKind::Button,
            action: action.clone(),
            label: title.clone(),
            corner: Corner::TopRight,
            offset: [0.1, 0.3 + 0.15 * row as f32],
            size: 0.12,
            show: Default::default(),
            toggle: false,
            visible: true,
        });
        row += 1;
    }
    layout
}

/// What a held control presses for the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Press {
    /// A button on the touch controls' own controller (`core::touch::TOUCH_PAD`).
    Pad(KeyCode),
    /// A keyboard key, for an action with no controller button.
    Key(KeyCode),
}

/// What holding `action`'s touch button presses: its first controller
/// button, else its first key. `None` for an action the input map doesn't
/// have (a script's touch button) or that's bound to neither.
pub fn press_for(map: &InputMap, action: &str) -> Option<Press> {
    let action = map.action(action)?;
    let key = |input: &Input| match input {
        Input::Key(key) if !key.is_stick() => Some(*key),
        _ => None,
    };
    action
        .inputs
        .iter()
        .filter_map(key)
        .find(|key| key.is_gamepad())
        .map(Press::Pad)
        .or_else(|| {
            action
                .inputs
                .iter()
                .filter_map(key)
                .find(|key| !key.is_gamepad())
                .map(Press::Key)
        })
}

/// The stick a touch stick for `action` pushes: the controller stick the
/// action is bound to, `Thumbstick1` if it's bound to none.
pub fn stick_for(map: &InputMap, action: &str) -> KeyCode {
    map.action(action)
        .and_then(|action| {
            action.inputs.iter().find_map(|input| match input {
                Input::Key(key) if key.is_stick() => Some(*key),
                _ => None,
            })
        })
        .unwrap_or(KeyCode::Thumbstick1)
}

/// The player's edits saved in `folder`, or none.
pub fn load_edits(folder: Option<&Path>) -> TouchEdits {
    folder
        .and_then(|folder| fs::read_to_string(folder.join(FILE_NAME)).ok())
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .map(|json| edits_from_json(&json))
        .unwrap_or_default()
}

/// Keeps `edits` in `folder` for the next start (a failure is only logged).
pub fn save_edits(folder: Option<&Path>, edits: &TouchEdits) {
    let Some(folder) = folder else {
        return;
    };
    let text = serde_json::to_string_pretty(&edits_to_json(edits)).expect("plain values");
    if let Err(err) =
        fs::create_dir_all(folder).and_then(|()| fs::write(folder.join(FILE_NAME), text))
    {
        log::warn!("couldn't save the touch controls: {err}");
    }
}

fn edits_to_json(edits: &TouchEdits) -> serde_json::Value {
    let controls: serde_json::Map<String, serde_json::Value> = edits
        .controls
        .iter()
        .map(|(name, edit)| {
            (
                name.clone(),
                serde_json::json!({
                    "corner": edit.corner.name(),
                    "offset": edit.offset,
                    "size": edit.size,
                    "visible": edit.visible,
                }),
            )
        })
        .collect();
    let mut json = serde_json::json!({ "controls": controls });
    if let Some(opacity) = edits.opacity {
        json["opacity"] = serde_json::json!(opacity);
    }
    json
}

/// Reads what it can: a control whose entry is damaged is left out.
fn edits_from_json(json: &serde_json::Value) -> TouchEdits {
    let number = |value: &serde_json::Value| value.as_f64().map(|n| n as f32);
    let mut edits = TouchEdits {
        opacity: json.get("opacity").and_then(number),
        ..TouchEdits::default()
    };
    let Some(controls) = json.get("controls").and_then(serde_json::Value::as_object) else {
        return edits;
    };
    for (name, entry) in controls {
        let corner = entry
            .get("corner")
            .and_then(serde_json::Value::as_str)
            .and_then(Corner::from_name);
        let offset = entry
            .get("offset")
            .and_then(serde_json::Value::as_array)
            .and_then(|pair| match pair.as_slice() {
                [x, y] => Some([number(x)?, number(y)?]),
                _ => None,
            });
        let size = entry.get("size").and_then(number);
        let visible = entry
            .get("visible")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        if let (Some(corner), Some(offset), Some(size)) = (corner, offset, size) {
            edits.controls.insert(
                name.clone(),
                ControlEdit {
                    corner,
                    offset,
                    size,
                    visible,
                },
            );
        }
    }
    edits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_players_edits_are_kept_for_the_next_start() {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-touch-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(
            load_edits(Some(&folder)),
            TouchEdits::default(),
            "none saved"
        );
        let mut layout = TouchLayout {
            opacity: 0.8,
            ..TouchLayout::default()
        };
        layout.controls[1].place_at([300.0, 500.0], 1920.0, 1080.0, [0.0; 4]);
        layout.controls[2].visible = false;
        let edits = layout.edits_from(&TouchLayout::default());
        save_edits(Some(&folder), &edits);
        assert_eq!(load_edits(Some(&folder)), edits);
        // A damaged control is left out, the rest kept.
        fs::write(
            folder.join(FILE_NAME),
            r#"{"opacity": 0.5, "controls": {"Jump": {"corner": "up"},
                "Crouch": {"corner": "top-left", "offset": [0.1, 0.2], "size": 0.2}}}"#,
        )
        .unwrap();
        let read = load_edits(Some(&folder));
        assert_eq!(read.opacity, Some(0.5));
        assert_eq!(read.controls.keys().collect::<Vec<_>>(), ["Crouch"]);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_button_presses_its_actions_controller_button_else_its_key() {
        let mut map = InputMap::default();
        assert_eq!(press_for(&map, "Jump"), Some(Press::Pad(KeyCode::ButtonA)));
        assert_eq!(
            press_for(&map, "Primary"),
            Some(Press::Pad(KeyCode::ButtonR2))
        );
        map.rebind("Jump", vec![Input::Key(KeyCode::F)]).unwrap();
        assert_eq!(press_for(&map, "Jump"), Some(Press::Key(KeyCode::F)));
        assert_eq!(press_for(&map, "Reload"), None, "a script's action");
        assert_eq!(stick_for(&map, "Move"), KeyCode::Thumbstick1);
        assert_eq!(stick_for(&map, "Look"), KeyCode::Thumbstick2);
    }

    #[test]
    fn script_touch_buttons_join_the_layout_once() {
        let project = TouchLayout::default();
        let buttons = [
            ("Reload".to_owned(), "Reload".to_owned()),
            ("Jump".to_owned(), "Jump".to_owned()),
            ("Dash".to_owned(), "Go!".to_owned()),
        ];
        let layout = game_layout(&project, &buttons);
        assert_eq!(layout.controls.len(), project.controls.len() + 2);
        let dash = layout.control("Dash").unwrap();
        assert_eq!(
            (dash.label.as_str(), dash.corner),
            ("Go!", Corner::TopRight)
        );
        assert!(dash.offset[1] > layout.control("Reload").unwrap().offset[1]);
    }
}
