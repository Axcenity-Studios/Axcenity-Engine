//! `game:GetService("GuiService")`: the player's game UI settings, for a
//! settings menu (see [`axcenity_core::UiSettings`]).
//!
//! `TextScale`, `HighContrast` and `ReducedMotion` change every HUD and
//! menu the next time the UI is drawn, and never the 3D world; `Captions`
//! (on to start with) shows the words of speech and announcements heard,
//! and `CaptionSounds` (off) sound effects' captions too. They belong to
//! the world, so both sides see the same ones, and a save slot keeps them
//! (as the settings `UI/TextScale`, `UI/HighContrast`, `UI/ReducedMotion`,
//! `UI/Captions` and `UI/CaptionSounds`).
//!
//! `MenuIsOpen` and `LeaveGame` are the game menu's (the templates'
//! `GameMenu`, `docs/project/templates.md`), and belong to the player's
//! device, so LocalScripts only: while a menu is open the cursor is free,
//! the character stands still, ProximityPrompts and the engine's overlays
//! (hotbar, chat, leaderboard) hide, and input reaches scripts as
//! `gameProcessedEvent`. `LeaveGame` asks the host to end the game
//! ([`ScriptRuntime::take_leave_request`](crate::ScriptRuntime::take_leave_request)).
//!
//! `TouchControlsEnabled` and `EditTouchControls` are the on-screen touch
//! controls' (`ui::TouchControls`), also LocalScripts only: a game that
//! draws its own turns the engine's off, and a settings menu opens the
//! player's edit mode, where they move, size and hide them.
//!
//! `CutsceneIsPlaying` (read only, either side) is true while a Sequence
//! with `LockPlayerInput` plays or is paused, when hosts draw none of the
//! engine's overlays but the dialogue box, so a game's own HUD can hide
//! too (the game menu's button does).

use axcenity_core::{TEXT_SCALE_RANGE, UI_SETTING_PREFIX, Value};
use mlua::{MetaMethod, UserData, UserDataFields, UserDataMethods};

use crate::instance::{world, world_mut};
use crate::types::type_name;

/// `GuiService`, as scripts see it. Holds nothing itself.
#[derive(Clone, Copy)]
pub struct LuaGuiService;

/// The game menu's state on the player's device, kept in the client
/// interpreter's app data.
#[derive(Default)]
pub struct GameMenuState {
    /// `GuiService.MenuIsOpen`.
    pub open: bool,
    /// True once `GuiService:LeaveGame()` was called, until the host
    /// takes it.
    pub leave: bool,
    /// `GuiService.TouchControlsEnabled` set to false: the game draws its
    /// own touch controls, or none.
    pub touch_controls_off: bool,
    /// True once `GuiService:EditTouchControls()` was called, until the
    /// host takes it.
    pub edit_touch_controls: bool,
}

/// Sets the game UI setting `property` to `value`. An error saying what it
/// takes when it doesn't fit, and nothing changes.
fn set(lua: &mlua::Lua, property: &str, value: &mlua::Value) -> mlua::Result<()> {
    let given = match value {
        mlua::Value::Integer(n) => Some(Value::Number(*n as f64)),
        mlua::Value::Number(n) => Some(Value::Number(*n)),
        mlua::Value::Boolean(on) => Some(Value::Bool(*on)),
        _ => None,
    };
    let mut settings = world(lua)?.ui_settings();
    let name = format!("{UI_SETTING_PREFIX}{property}");
    if let Some(given) = &given
        && settings.set(&name, given) == Ok(true)
    {
        world_mut(lua)?.set_ui_settings(settings);
        return Ok(());
    }
    let (min, max) = TEXT_SCALE_RANGE;
    let what = match property {
        "TextScale" => format!("a number from {min} to {max}"),
        _ => "true or false".to_owned(),
    };
    let not = match value {
        mlua::Value::Integer(n) => n.to_string(),
        mlua::Value::Number(n) => n.to_string(),
        other => format!("a {}", type_name(lua, other)),
    };
    Err(mlua::Error::runtime(format!(
        "GuiService.{property} must be {what}, not {not}"
    )))
}

impl UserData for LuaGuiService {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("TextScale", |lua, _| {
            Ok(world(lua)?.ui_settings().text_scale)
        });
        fields.add_field_method_get("HighContrast", |lua, _| {
            Ok(world(lua)?.ui_settings().high_contrast)
        });
        fields.add_field_method_get("ReducedMotion", |lua, _| {
            Ok(world(lua)?.ui_settings().reduced_motion)
        });
        fields.add_field_method_get("Captions", |lua, _| Ok(world(lua)?.ui_settings().captions));
        fields.add_field_method_get("CaptionSounds", |lua, _| {
            Ok(world(lua)?.ui_settings().caption_sounds)
        });
        for property in [
            "TextScale",
            "HighContrast",
            "ReducedMotion",
            "Captions",
            "CaptionSounds",
        ] {
            fields.add_field_method_set(property, move |lua, _, value: mlua::Value| {
                set(lua, property, &value)
            });
        }
        fields.add_field_method_get("CutsceneIsPlaying", |lua, _| {
            let sequences = crate::sequence::shared(lua)?;
            let world = world(lua)?;
            Ok(sequences.borrow().input_locked(&world))
        });
        fields.add_field_method_get("MenuIsOpen", |lua, _| {
            crate::sides::check(lua, "MenuIsOpen")?;
            Ok(lua
                .app_data_ref::<GameMenuState>()
                .is_some_and(|menu| menu.open))
        });
        fields.add_field_method_set("MenuIsOpen", |lua, _, value: mlua::Value| {
            crate::sides::check(lua, "MenuIsOpen")?;
            let mlua::Value::Boolean(open) = value else {
                return Err(mlua::Error::runtime(format!(
                    "GuiService.MenuIsOpen must be true or false, not a {}",
                    type_name(lua, &value)
                )));
            };
            if let Some(mut menu) = lua.app_data_mut::<GameMenuState>() {
                menu.open = open;
            }
            Ok(())
        });
        fields.add_field_method_get("TouchControlsEnabled", |lua, _| {
            crate::sides::check(lua, "TouchControlsEnabled")?;
            Ok(lua
                .app_data_ref::<GameMenuState>()
                .is_none_or(|menu| !menu.touch_controls_off))
        });
        fields.add_field_method_set("TouchControlsEnabled", |lua, _, value: mlua::Value| {
            crate::sides::check(lua, "TouchControlsEnabled")?;
            let mlua::Value::Boolean(on) = value else {
                return Err(mlua::Error::runtime(format!(
                    "GuiService.TouchControlsEnabled must be true or false, not a {}",
                    type_name(lua, &value)
                )));
            };
            if let Some(mut menu) = lua.app_data_mut::<GameMenuState>() {
                menu.touch_controls_off = !on;
            }
            Ok(())
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok("GuiService"));
        methods.add_method("LeaveGame", |lua, _, ()| {
            crate::sides::check(lua, "LeaveGame")?;
            if let Some(mut menu) = lua.app_data_mut::<GameMenuState>() {
                menu.leave = true;
            }
            Ok(())
        });
        methods.add_method("EditTouchControls", |lua, _, ()| {
            crate::sides::check(lua, "EditTouchControls")?;
            if let Some(mut menu) = lua.app_data_mut::<GameMenuState>() {
                menu.edit_touch_controls = true;
            }
            Ok(())
        });
    }
}
