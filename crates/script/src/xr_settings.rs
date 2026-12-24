//! The player's VR settings, as LocalScripts see them on
//! `UserGameSettings`: how they move and turn in a headset and what keeps
//! it comfortable (`XRMoveMode`, `XRTurnMode` and the rest), and whether
//! the game is being played in one (`XRActive`).
//!
//! They are the player's, for their machine, as the display mode is: a
//! host that plays in a headset hands them in ([`UserXr`]), takes a
//! script's change, applies it at once and keeps it (the player's
//! `vr.json`). A game's settings menu shows them; the default game menu's
//! VR page does.

use mlua::{Lua, UserDataFields};

use crate::types::{EnumType, LuaEnumItem, type_name};
use crate::user_settings::{LuaUserGameSettings, enum_choice};

/// Makes a settings enum: its items in order, each with its name in the
/// `Enum` of the same items.
macro_rules! choices {
    ($(#[$meta:meta])* $name:ident { $($(#[$item_meta:meta])* $item:ident),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum $name {
            $($(#[$item_meta])* $item,)+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$item,)+];

            /// Its item name.
            pub fn name(self) -> &'static str {
                match self {
                    $($name::$item => stringify!($item),)+
                }
            }

            /// The item named `name` (as [`Self::name`] writes it).
            pub fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|item| item.name() == name)
            }

            pub(crate) fn names() -> Vec<&'static str> {
                Self::ALL.iter().map(|item| item.name()).collect()
            }
        }
    };
}

choices! {
    /// Which built-in way the move stick moves someone in a headset
    /// (`Enum.XRMoveMode`).
    XrMoveMode {
        /// Point where to stand, and be there.
        #[default]
        Teleport,
        /// Walk on the stick.
        Smooth,
    }
}

choices! {
    /// How a teleport arrives (`Enum.XRTeleportStyle`).
    XrTeleportStyle {
        /// The view fades out, and in again there.
        #[default]
        Blink,
        /// The view glides there fast.
        Dash,
    }
}

choices! {
    /// Which way forward on the stick walks, moving smoothly
    /// (`Enum.XRMoveDirection`).
    XrMoveDirection {
        /// The way the wearer looks.
        #[default]
        Head,
        /// The way the hand on the move stick points.
        Hand,
    }
}

choices! {
    /// How the turn stick turns the wearer (`Enum.XRTurnMode`).
    XrTurnMode {
        /// A fixed angle at a flick.
        #[default]
        Snap,
        /// Round at a steady speed while it's held.
        Smooth,
    }
}

choices! {
    /// How far the edges of the view darken while the world moves past
    /// (`Enum.XRVignette`).
    XrVignette {
        Off,
        #[default]
        Light,
        Strong,
    }
}

choices! {
    /// A hand (`Enum.XRHand`).
    XrHand {
        #[default]
        Left,
        Right,
    }
}

impl XrHand {
    /// 0 for the left, 1 for the right.
    pub fn index(self) -> usize {
        match self {
            XrHand::Left => 0,
            XrHand::Right => 1,
        }
    }
}

/// The limits each number is held to.
pub const XR_REACH: (f32, f32) = (2.0, 20.0);
pub const XR_SNAP_DEGREES: (f32, f32) = (15.0, 90.0);
pub const XR_TURN_SPEED: (f32, f32) = (30.0, 360.0);

/// How someone moves in a headset. A new game starts on Teleport with
/// 45° snap turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XrSettings {
    pub mode: XrMoveMode,
    pub arrive: XrTeleportStyle,
    /// How far a teleport reaches across the ground, in metres.
    pub reach: f32,
    pub steer: XrMoveDirection,
    pub turn: XrTurnMode,
    /// A snap turn's angle, in degrees.
    pub snap_degrees: f32,
    /// A smooth turn's speed with the stick held over, in degrees a
    /// second.
    pub turn_speed: f32,
    pub vignette: XrVignette,
    /// The hand that holds the move stick: the other turns. A
    /// left-handed wearer's choice is the right.
    pub move_hand: XrHand,
    /// The wearer plays sitting down: their eyes are lifted to where a
    /// standing character's are, and crouching for real does nothing.
    pub seated: bool,
    /// A see-through hand beside each bare hand shows the gestures it can
    /// make, until each has been done a few times. On for a new game;
    /// someone who knows them turns it off.
    pub hand_guides: bool,
}

impl Default for XrSettings {
    fn default() -> Self {
        Self {
            mode: XrMoveMode::Teleport,
            arrive: XrTeleportStyle::Blink,
            reach: 8.0,
            steer: XrMoveDirection::Head,
            turn: XrTurnMode::Snap,
            snap_degrees: 45.0,
            turn_speed: 120.0,
            vignette: XrVignette::Light,
            move_hand: XrHand::Left,
            seated: false,
            hand_guides: true,
        }
    }
}

/// The VR settings LocalScripts see and change, kept in the client
/// interpreter's app data. `active` is true only while the host plays the
/// game in a headset.
#[derive(Default)]
pub struct UserXr {
    pub settings: XrSettings,
    pub active: bool,
    /// True once a script has changed a setting since the host last took
    /// them.
    pub changed: bool,
    /// Where the wearer's head and hands are this frame (`XRService`).
    pub tracked: crate::xr_service::XrTracked,
    /// Buzzes scripts asked for since the host last took them.
    pub vibrations: Vec<crate::xr_service::XrVibration>,
    /// `XRService.MovementEnabled` set false: the game moves its player
    /// itself.
    pub movement_off: bool,
}

fn xr(lua: &Lua) -> XrSettings {
    lua.app_data_ref::<UserXr>()
        .map(|xr| xr.settings)
        .unwrap_or_default()
}

/// Changes the settings with `apply`, and marks them changed if they
/// did.
pub(crate) fn change(lua: &Lua, apply: impl FnOnce(&mut XrSettings)) {
    if let Some(mut xr) = lua.app_data_mut::<UserXr>() {
        let before = xr.settings;
        apply(&mut xr.settings);
        if xr.settings != before {
            xr.changed = true;
        }
    }
}

/// A number property set to `value`, held within `limits`; nil is `new`.
fn number(
    lua: &Lua,
    property: &str,
    (least, most): (f32, f32),
    new: f32,
    value: mlua::Value,
) -> mlua::Result<f32> {
    match value {
        mlua::Value::Nil => Ok(new),
        mlua::Value::Integer(n) => Ok((n as f32).clamp(least, most)),
        mlua::Value::Number(n) if n.is_finite() => Ok((n as f32).clamp(least, most)),
        ref other => Err(mlua::Error::runtime(format!(
            "UserGameSettings.{property} must be a number from {least} to {most}, \
             or nil for {new}, not {}",
            type_name(lua, other)
        ))),
    }
}

/// A true-or-false property set to `value`; nil is `new`.
fn boolean(lua: &Lua, property: &str, new: bool, value: mlua::Value) -> mlua::Result<bool> {
    match value {
        mlua::Value::Nil => Ok(new),
        mlua::Value::Boolean(on) => Ok(on),
        ref other => Err(mlua::Error::runtime(format!(
            "UserGameSettings.{property} must be true or false, not a {}",
            type_name(lua, other)
        ))),
    }
}

/// One enum property: reads as its item, and takes an item or nil (a
/// new game's choice).
macro_rules! enum_property {
    ($fields:ident, $property:literal, $enum_type:ident, $type:ty, $field:ident) => {
        $fields.add_field_method_get($property, |lua, _| {
            Ok(LuaEnumItem {
                enum_type: EnumType::$enum_type,
                name: xr(lua).$field.name(),
            })
        });
        $fields.add_field_method_set($property, |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                $property,
                EnumType::$enum_type,
                <$type>::ALL,
                <$type>::name,
                value,
            )?
            .unwrap_or_default();
            change(lua, |settings| settings.$field = chosen);
            Ok(())
        });
    };
}

/// Adds the `XR` properties to `UserGameSettings`.
pub(crate) fn add_fields<F: UserDataFields<LuaUserGameSettings>>(fields: &mut F) {
    fields.add_field_method_get("XRActive", |lua, _| {
        Ok(lua.app_data_ref::<UserXr>().is_some_and(|xr| xr.active))
    });
    enum_property!(fields, "XRMoveMode", XrMoveMode, XrMoveMode, mode);
    enum_property!(
        fields,
        "XRTeleportStyle",
        XrTeleportStyle,
        XrTeleportStyle,
        arrive
    );
    enum_property!(
        fields,
        "XRMoveDirection",
        XrMoveDirection,
        XrMoveDirection,
        steer
    );
    enum_property!(fields, "XRTurnMode", XrTurnMode, XrTurnMode, turn);
    enum_property!(fields, "XRVignette", XrVignette, XrVignette, vignette);
    enum_property!(fields, "XRMoveHand", XrHand, XrHand, move_hand);

    let new = XrSettings::default();
    fields.add_field_method_get("XRTeleportReach", |lua, _| Ok(f64::from(xr(lua).reach)));
    fields.add_field_method_set("XRTeleportReach", move |lua, _, value: mlua::Value| {
        let chosen = number(lua, "XRTeleportReach", XR_REACH, new.reach, value)?;
        change(lua, |settings| settings.reach = chosen);
        Ok(())
    });
    fields.add_field_method_get("XRSnapAngle", |lua, _| Ok(f64::from(xr(lua).snap_degrees)));
    fields.add_field_method_set("XRSnapAngle", move |lua, _, value: mlua::Value| {
        let chosen = number(lua, "XRSnapAngle", XR_SNAP_DEGREES, new.snap_degrees, value)?;
        change(lua, |settings| settings.snap_degrees = chosen);
        Ok(())
    });
    fields.add_field_method_get("XRTurnSpeed", |lua, _| Ok(f64::from(xr(lua).turn_speed)));
    fields.add_field_method_set("XRTurnSpeed", move |lua, _, value: mlua::Value| {
        let chosen = number(lua, "XRTurnSpeed", XR_TURN_SPEED, new.turn_speed, value)?;
        change(lua, |settings| settings.turn_speed = chosen);
        Ok(())
    });
    fields.add_field_method_get("XRSeated", |lua, _| Ok(xr(lua).seated));
    fields.add_field_method_set("XRSeated", move |lua, _, value: mlua::Value| {
        let chosen = boolean(lua, "XRSeated", new.seated, value)?;
        change(lua, |settings| settings.seated = chosen);
        Ok(())
    });
    fields.add_field_method_get("XRHandGuides", |lua, _| Ok(xr(lua).hand_guides));
    fields.add_field_method_set("XRHandGuides", move |lua, _, value: mlua::Value| {
        let chosen = boolean(lua, "XRHandGuides", new.hand_guides, value)?;
        change(lua, |settings| settings.hand_guides = chosen);
        Ok(())
    });
}
