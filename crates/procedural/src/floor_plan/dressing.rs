//! What hangs inside a window (`Dressing`, `PlanWindowDressing`): a pair
//! of curtains on a rod over it, or a roller blind in its frame, half
//! drawn. From the street, glass in front of a dim, empty room reads as a
//! dark sheet; a curtain's folds or a blind's pale edge behind it make a
//! window look lived in (the whole-house pass, 2026-12-30). Each window
//! is a little different: how far its curtains are drawn, how far its
//! blind is down, its cloth's shade, and with Mixed which of the three
//! it has, all from where it is, so a house keeps its look each time it's
//! made.

use super::*;

/// Units a curtain rod stands over the hole's top.
const ROD_ABOVE: f32 = 0.35;
/// Units a rod and its curtains reach past each side of the hole, where
/// the curtains stack when they're open.
const ROD_PAST: f32 = 0.4;
/// Units square: the rod.
const ROD: f32 = 0.07;
/// Units the curtains hang in front of the frame's inside face: clear of
/// the stool, which stands 0.25 out.
const CURTAIN_OUT: f32 = 0.4;
/// Units under the sill a curtain stops, over the apron.
const CURTAIN_BELOW_SILL: f32 = 0.5;
/// Units thick: a curtain's cloth.
const CLOTH: f32 = 0.02;
/// About how wide each fold of a curtain is, flat, in units (10 cm).
const FOLD: f32 = 0.3;
/// Radians each fold's face turns from the wall's line: the pleats'
/// zigzag.
const FOLD_TURN: f32 = 0.6;
/// Units: a roller blind's box over it, and its bottom bar.
const BLIND_BOX: (f32, f32) = (0.14, 0.12);
const BLIND_BAR: f32 = 0.05;
/// Units in from the wall's middle a roller blind hangs: just inside a
/// window's sashes (0.15 deep), close to the glass, so daylight through
/// it falls on the blind and it reads pale from outside. Hung at the
/// frame's inside face, the head shaded it and it read as dark as the
/// room.
const BLIND_AT: f32 = 0.27;

/// What a window has inside (`PlanWindowDressing`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dressing {
    /// Nothing: the room behind the glass.
    #[default]
    None,
    /// A pair of curtains on a rod over it, drawn some way open.
    Curtains,
    /// A roller blind in its frame, some way down.
    Blinds,
    /// Each window curtains, a blind or nothing, as a lived-in house's
    /// are: what the Window tool gives a new house's windows.
    Mixed,
}

impl Dressing {
    pub const ALL: [Dressing; 4] = [
        Dressing::None,
        Dressing::Curtains,
        Dressing::Blinds,
        Dressing::Mixed,
    ];

    /// Its name, as `PlanWindowDressing` has it.
    pub fn name(self) -> &'static str {
        match self {
            Dressing::None => "None",
            Dressing::Curtains => "Curtains",
            Dressing::Blinds => "Blinds",
            Dressing::Mixed => "Mixed",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> Dressing {
        match value {
            Some(Value::EnumItem(item)) => Dressing::ALL
                .into_iter()
                .find(|dressing| dressing.name() == item.item)
                .unwrap_or_default(),
            _ => Dressing::default(),
        }
    }
}

/// A window's dressing as its PlanOpening asks for it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowDressing {
    pub kind: Dressing,
    /// The cloth's colour (`DressingColor`), each window's a shade off it.
    pub color: Color3,
}

impl WindowDressing {
    pub(super) fn of(item: &axcenity_core::Instance) -> WindowDressing {
        WindowDressing {
            kind: Dressing::of(item.property("Dressing")),
            color: color(item, "DressingColor", DRESSING_COLOR),
        }
    }
}

/// `DressingColor`'s default: a white linen, as most curtains and blinds
/// seen from the street are (behind glass, in a dimmer room, anything
/// darker read as part of the room).
pub const DRESSING_COLOR: Color3 = Color3::new(0.94, 0.92, 0.87);

/// A number from 0 to 1 that's the same for the same `seed` and `salt`.
fn hash(seed: f32, salt: f32) -> f32 {
    let s = ((seed + salt * 7.13) * 12.9898).sin() * 43_758.547;
    s - s.floor()
}

/// The window's span inside: its hole from `from` to `to` along `frame`
/// (`on_wall`, whose Z is toward the inside), the frame's own width
/// `edge`, its sill and top, and its frame's inside face `face` (Z).
pub(super) struct Span {
    pub from: f32,
    pub to: f32,
    pub edge: f32,
    pub sill: f32,
    pub top: f32,
    pub face: f32,
    /// The highest anything may reach: under the ceiling.
    pub ceiling: f32,
    /// Where the window is, for each one's own draw and shade.
    pub seed: f32,
}

/// What `dressing` hangs inside the window over `span`.
pub(super) fn dressing_blocks(
    out: &mut Vec<Block>,
    on_wall: &Frame,
    dressing: WindowDressing,
    span: &Span,
) {
    let kind = match dressing.kind {
        Dressing::Mixed => match hash(span.seed, 1.0) {
            r if r < 0.25 => Dressing::None,
            r if r < 0.65 => Dressing::Curtains,
            _ => Dressing::Blinds,
        },
        kind => kind,
    };
    // Each a shade lighter or darker, warmer or cooler.
    let shade = 0.93 + 0.12 * hash(span.seed, 2.0);
    let warm = 0.03 * (hash(span.seed, 3.0) - 0.5);
    let c = dressing.color;
    let cloth = part(
        Material::Fabric,
        Color3::new(
            (c.r * shade * (1.0 + warm)).min(1.0),
            (c.g * shade).min(1.0),
            (c.b * shade * (1.0 - warm)).min(1.0),
        ),
        0.0,
    );
    match kind {
        Dressing::None | Dressing::Mixed => {}
        Dressing::Curtains => curtains(out, on_wall, span, &cloth),
        Dressing::Blinds => blind(out, on_wall, span, &cloth),
    }
}

/// Two curtains on a rod over the hole, each drawn in from its side some
/// way over the glass, in folds.
fn curtains(out: &mut Vec<Block>, on_wall: &Frame, span: &Span, cloth: &Look) {
    let rod_y = (span.top + ROD_ABOVE).min(span.ceiling - ROD);
    if rod_y <= span.top {
        return;
    }
    let z = span.face + CURTAIN_OUT;
    let rod = part(Material::Metal, Color3::new(0.12, 0.1, 0.08), 0.0);
    let (left, right) = (span.from - ROD_PAST, span.to + ROD_PAST);
    out.extend(on_wall.block(
        "CurtainRod",
        (left - 0.08, right + 0.08),
        (rod_y - ROD / 2.0, rod_y + ROD / 2.0),
        (z - ROD / 2.0, z + ROD / 2.0),
        &rod,
    ));
    let bottom = (span.sill - CURTAIN_BELOW_SILL).max(0.1);
    let top = rod_y - ROD / 2.0;
    // Each side drawn over its half of the glass by a fifth of it to
    // two thirds, mostly the less.
    let half = (span.to - span.from) / 2.0 - span.edge;
    for (side, salt) in [(-1.0, 4.0), (1.0, 5.0)] {
        let drawn = 0.2 + 0.45 * hash(span.seed, salt).powf(1.4);
        let (outer, inner) = if side < 0.0 {
            (left, span.from + span.edge + half * drawn)
        } else {
            (right, span.to - span.edge - half * drawn)
        };
        let (a, b) = (outer.min(inner), outer.max(inner));
        folds(out, on_wall, (a, b), (bottom, top), z, cloth);
    }
}

/// A curtain from `x.0` to `x.1` along, `y` up, hung at `z`: flat strips
/// turned one way and the other in a zigzag, as pleats fall.
fn folds(
    out: &mut Vec<Block>,
    on_wall: &Frame,
    x: (f32, f32),
    y: (f32, f32),
    z: f32,
    cloth: &Look,
) {
    let wide = x.1 - x.0;
    let count = ((wide / FOLD).round() as usize).max(2);
    let step = wide / count as f32;
    // Each strip is as long as the slant across its step.
    let long = step / FOLD_TURN.cos();
    for i in 0..count {
        let middle = x.0 + step * (i as f32 + 0.5);
        let Some(block) = on_wall.block(
            "Curtain",
            (middle - long / 2.0, middle + long / 2.0),
            y,
            (z - CLOTH / 2.0, z + CLOTH / 2.0),
            cloth,
        ) else {
            continue;
        };
        let turn = if i % 2 == 0 { FOLD_TURN } else { -FOLD_TURN };
        out.push(Block {
            rotation: Quat::from_rotation_y(turn) * block.rotation,
            ..block
        });
    }
}

/// A roller blind in the frame: its box at the head, the cloth down some
/// way over the glass and a bar along its foot.
fn blind(out: &mut Vec<Block>, on_wall: &Frame, span: &Span, cloth: &Look) {
    let x = (span.from + span.edge, span.to - span.edge);
    let head = span.top - span.edge;
    let foot = span.sill + span.edge;
    if head - foot < BLIND_BOX.1 * 3.0 {
        return;
    }
    let z = BLIND_AT.min(span.face - BLIND_BOX.0 / 2.0);
    out.extend(on_wall.block(
        "BlindBox",
        x,
        (head - BLIND_BOX.1, head),
        (z - BLIND_BOX.0 / 2.0, z + BLIND_BOX.0 / 2.0),
        cloth,
    ));
    // A quarter to three quarters of the way down.
    let down = 0.25 + 0.5 * hash(span.seed, 6.0);
    let low = head - BLIND_BOX.1 - (head - BLIND_BOX.1 - foot) * down;
    out.extend(on_wall.block(
        "Blind",
        (x.0 + 0.03, x.1 - 0.03),
        (low, head - BLIND_BOX.1),
        (z - CLOTH / 2.0, z + CLOTH / 2.0),
        cloth,
    ));
    out.extend(on_wall.block(
        "BlindBar",
        (x.0 + 0.02, x.1 - 0.02),
        (low - BLIND_BAR, low),
        (z - BLIND_BAR / 2.0, z + BLIND_BAR / 2.0),
        cloth,
    ));
}
