//! `game:GetService("XRService")`: a game played in a VR headset, as its
//! LocalScripts see it (VR play, `docs/research/vr-play/README.md`).
//!
//! `Enabled` says whether the game is in a headset now. The transforms
//! are where the wearer's head and hands are in the world this frame,
//! `Vibrate` buzzes a controller, and `Teleported` fires when the
//! built-in teleport has moved them. `GetPinch` is how closed a hand's
//! pinch is (a bare hand's thumb and index, or a controller's trigger),
//! and `Pinched` fires as one closes. `MoveMode` and `TurnMode` are the
//! player's own settings (the same ones as `UserGameSettings.XRMoveMode`
//! and `XRTurnMode`, kept in their `vr.json`); `MovementEnabled` is the
//! game's: false turns the built-in moving and turning off, for a game
//! that moves its player another way.
//!
//! The host that plays the game in a headset hands the tracking in each
//! frame ([`XrTracked`]) and takes what scripts asked for
//! ([`XrVibration`]). Outside a headset the service is there all the
//! same, so a game needs no second code path: `Enabled` is false, the
//! transforms are nil and `Vibrate` does nothing.

use glam::{Quat, Vec3};
use mlua::{FromLua, Lua, MetaMethod, UserData, UserDataFields, UserDataMethods};

use crate::cframe::LuaCFrame;
use crate::events::{LuaSignal, Owner};
use crate::types::{EnumType, LuaEnumItem, type_name};
use crate::user_settings::enum_choice;
use crate::xr_settings::{UserXr, XrHand, XrMoveMode, XrTurnMode};

/// The service's name, and its signals' owner.
pub const XR_SERVICE: &str = "XRService";

/// The longest one `Vibrate` lasts, in seconds.
pub const XR_VIBRATE_SECONDS: f32 = 2.0;

/// Where something tracked is in the world: its place, and which way it
/// faces (-Z forward, +Y up).
pub type XrPose = (Vec3, Quat);

/// Where the wearer's head and hands are in the world this frame. `None`
/// for what the headset can't see just now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct XrTracked {
    /// The point between the eyes.
    pub head: Option<XrPose>,
    /// Left, then right: the hand's grip (in the closed hand, where a
    /// held thing sits), or a bare hand's palm.
    pub hands: [Option<XrPose>; 2],
    /// Left, then right: where the controller points, or a bare hand's
    /// ray.
    pub aims: [Option<XrPose>; 2],
    /// Left, then right: how closed the pinch is, 0 to 1: a bare hand's
    /// thumb and index tips, or the controller's trigger.
    pub pinches: [f32; 2],
}

/// A buzz a script asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XrVibration {
    pub hand: XrHand,
    /// 0 to 1.
    pub strength: f32,
    pub seconds: f32,
}

/// `XRService`, as LocalScripts see it. Holds nothing itself: its state
/// is the client interpreter's [`UserXr`].
#[derive(Clone, Copy)]
pub struct LuaXrService;

fn active(lua: &Lua) -> bool {
    lua.app_data_ref::<UserXr>().is_some_and(|xr| xr.active)
}

fn tracked(lua: &Lua) -> XrTracked {
    lua.app_data_ref::<UserXr>()
        .filter(|xr| xr.active)
        .map(|xr| xr.tracked)
        .unwrap_or_default()
}

fn transform(pose: Option<XrPose>) -> Option<LuaCFrame> {
    pose.map(|(position, rotation)| LuaCFrame::new(position, rotation))
}

/// The hand a method was given, which must be an `Enum.XRHand`.
fn hand(lua: &Lua, method: &str, value: mlua::Value) -> mlua::Result<XrHand> {
    LuaEnumItem::from_lua(value.clone(), lua)
        .ok()
        .filter(|item| item.enum_type == EnumType::XrHand)
        .and_then(|item| XrHand::from_name(item.name))
        .ok_or_else(|| {
            mlua::Error::runtime(format!(
                "XRService:{method} needs a hand, such as \
                 XRService:{method}(Enum.XRHand.Left), not a {}",
                type_name(lua, &value)
            ))
        })
}

/// A number `Vibrate` was given, or `otherwise` for nil.
fn amount(lua: &Lua, what: &str, value: mlua::Value, otherwise: f32) -> mlua::Result<f32> {
    match value {
        mlua::Value::Nil => Ok(otherwise),
        mlua::Value::Integer(n) => Ok(n as f32),
        mlua::Value::Number(n) if n.is_finite() => Ok(n as f32),
        ref other => Err(mlua::Error::runtime(format!(
            "XRService:Vibrate's {what} must be a number, not a {}",
            type_name(lua, other)
        ))),
    }
}

impl UserData for LuaXrService {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("Enabled", |lua, _| Ok(active(lua)));
        fields.add_field_method_get("MoveMode", |lua, _| {
            let mode = lua
                .app_data_ref::<UserXr>()
                .map(|xr| xr.settings.mode)
                .unwrap_or_default();
            Ok(LuaEnumItem {
                enum_type: EnumType::XrMoveMode,
                name: mode.name(),
            })
        });
        fields.add_field_method_set("MoveMode", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "XRMoveMode",
                EnumType::XrMoveMode,
                XrMoveMode::ALL,
                XrMoveMode::name,
                value,
            )?
            .unwrap_or_default();
            crate::xr_settings::change(lua, |settings| settings.mode = chosen);
            Ok(())
        });
        fields.add_field_method_get("TurnMode", |lua, _| {
            let turn = lua
                .app_data_ref::<UserXr>()
                .map(|xr| xr.settings.turn)
                .unwrap_or_default();
            Ok(LuaEnumItem {
                enum_type: EnumType::XrTurnMode,
                name: turn.name(),
            })
        });
        fields.add_field_method_set("TurnMode", |lua, _, value: mlua::Value| {
            let chosen = enum_choice(
                lua,
                "XRTurnMode",
                EnumType::XrTurnMode,
                XrTurnMode::ALL,
                XrTurnMode::name,
                value,
            )?
            .unwrap_or_default();
            crate::xr_settings::change(lua, |settings| settings.turn = chosen);
            Ok(())
        });
        fields.add_field_method_get("MovementEnabled", |lua, _| {
            Ok(lua
                .app_data_ref::<UserXr>()
                .is_none_or(|xr| !xr.movement_off))
        });
        fields.add_field_method_set("MovementEnabled", |lua, _, value: mlua::Value| {
            let mlua::Value::Boolean(on) = value else {
                return Err(mlua::Error::runtime(format!(
                    "XRService.MovementEnabled must be true or false, not a {}",
                    type_name(lua, &value)
                )));
            };
            if let Some(mut xr) = lua.app_data_mut::<UserXr>() {
                xr.movement_off = !on;
            }
            Ok(())
        });
        fields.add_field_method_get("Teleported", |_, _| {
            Ok(LuaSignal::named(Owner::Service(XR_SERVICE), "Teleported"))
        });
        fields.add_field_method_get("Pinched", |_, _| {
            Ok(LuaSignal::named(Owner::Service(XR_SERVICE), "Pinched"))
        });
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(MetaMethod::ToString, |_, _, ()| Ok(XR_SERVICE));
        methods.add_method("GetHeadTransform", |lua, _, ()| {
            Ok(transform(tracked(lua).head))
        });
        methods.add_method("GetHandTransform", |lua, _, value: mlua::Value| {
            let hand = hand(lua, "GetHandTransform", value)?;
            Ok(transform(tracked(lua).hands[hand.index()]))
        });
        methods.add_method("GetAimTransform", |lua, _, value: mlua::Value| {
            let hand = hand(lua, "GetAimTransform", value)?;
            Ok(transform(tracked(lua).aims[hand.index()]))
        });
        methods.add_method("GetPinch", |lua, _, value: mlua::Value| {
            let hand = hand(lua, "GetPinch", value)?;
            let pinch = tracked(lua).pinches[hand.index()];
            Ok(if pinch.is_finite() {
                pinch.clamp(0.0, 1.0)
            } else {
                0.0
            })
        });
        methods.add_method(
            "Vibrate",
            |lua, _, (value, strength, seconds): (mlua::Value, mlua::Value, mlua::Value)| {
                let hand = hand(lua, "Vibrate", value)?;
                let strength = amount(lua, "strength", strength, 0.5)?.clamp(0.0, 1.0);
                let seconds = amount(lua, "seconds", seconds, 0.1)?.clamp(0.0, XR_VIBRATE_SECONDS);
                if strength > 0.0
                    && seconds > 0.0
                    && let Some(mut xr) = lua.app_data_mut::<UserXr>()
                    && xr.active
                {
                    xr.vibrations.push(XrVibration {
                        hand,
                        strength,
                        seconds,
                    });
                }
                Ok(())
            },
        );
    }
}
