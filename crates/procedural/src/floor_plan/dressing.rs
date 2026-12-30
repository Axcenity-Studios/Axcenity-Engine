//! What hangs inside a window (`Dressing`, `PlanWindowDressing`):
//! curtains either side, a sheer across it, a roller blind some way down,
//! or with Mixed each window one or two of those or nothing. From the
//! street, glass in front of a dim, empty room reads as a dark sheet;
//! pale cloth just behind the glass, where daylight lands on it, makes a
//! window look lived in (the whole-house pass, 2026-12-30).
//!
//! Each piece hangs a few centimetres behind the glass, inside the frame,
//! and is two sheets back to back: a pale lining toward the street,
//! whatever the room side's colour, as real curtains and blinds have,
//! and `DressingColor` toward the room. The cloth is a material file that
//! lets light through ([`CURTAIN_CLOTH`]), so from inside by day it glows
//! a little. Each sheet is one mesh, simplified with distance and not
//! drawn at all past [`DRESSING_DRAWN`], so a street of houses costs
//! little: see [`dressing_blocks`].
//!
//! Each window is a little different: how far its curtains come in, how
//! far its blind is down, its cloth's shade, and with Mixed what it has,
//! all hashed from where it is, so a house keeps its look each time it's
//! made.

use std::f32::consts::TAU;
use std::sync::Arc;

use axcenity_mesh_edit::profile::Body;

use super::*;

/// The material file curtains, sheers and blinds are drawn in: a woven
/// cloth (the built-in Fabric's photograph) that its colour dyes and that
/// lets light through. The editor writes it into the project.
pub const CURTAIN_CLOTH: &str = "assets/materials/finishes/Curtain cloth.material.json";

/// Units from a window's middle that its dressing is drawn within: 120 m.
/// Past it a window's dressing costs nothing (`Model::drawn_within`). From
/// about 25 m each sheet is one flat piece ([`flat_sheet`]): drawn in folds
/// that far off, the folds sparkled, and with nothing from 40 m a lit
/// window went plainer as you walked away.
pub const DRESSING_DRAWN: f32 = 345.0;

/// The parts a window's dressing is made of (none collides: `lib.rs`).
pub const DRESSING_PARTS: [&str; 7] = [
    "Curtain",
    "CurtainLining",
    "Sheer",
    "Blind",
    "BlindLining",
    "BlindBar",
    "CurtainRod",
];

/// Units in from the wall's middle each hangs. A double-hung window's
/// inner sash is 0.15 deep with its glass in its middle (0.075): a sheer
/// hangs about 5 cm behind that glass, a blind 6 cm, curtains 8 cm, so
/// daylight through the glass falls on them. (Hung out at the frame's
/// inside face, 15 cm and more back, the window's head shaded them and
/// they read as dark as the room.)
const SHEER_AT: f32 = 0.22;
const BLIND_AT: f32 = 0.25;
const CURTAIN_AT: f32 = 0.31;
/// Units between a piece's two sheets, its lining and its face.
const CLOTH: f32 = 0.012;
/// About how wide one fold of a curtain is (10 cm), and how far its
/// cloth swings either way of its line (1.4 cm).
const FOLD: f32 = 0.3;
const FOLD_DEPTH: f32 = 0.04;
/// A sheer's folds are wider and shallower.
const SHEER_FOLD: f32 = 0.45;
const SHEER_DEPTH: f32 = 0.02;
/// Points across each fold.
const FOLD_POINTS: usize = 6;
/// How see-through a sheer is.
const SHEER_TRANSPARENCY: f32 = 0.55;
/// Units: a roller blind's bottom bar, and a curtain rod's thickness.
const BLIND_BAR: f32 = 0.05;
const ROD: f32 = 0.05;
/// The pale lining on a curtain's and a blind's street side.
const LINING: Color3 = Color3::new(0.92, 0.89, 0.82);
/// A sheer's white.
const SHEER: Color3 = Color3::new(0.96, 0.95, 0.92);

/// What a window has inside (`PlanWindowDressing`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dressing {
    /// Nothing: the room behind the glass.
    #[default]
    None,
    /// Curtains either side, some with a sheer between.
    Curtains,
    /// A roller blind, some way down.
    Blinds,
    /// Each window curtains, a sheer, a blind, two of those or nothing,
    /// as a lived-in house's are: what the Window tool gives a new
    /// house's windows.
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
    /// The cloth's room side (`DressingColor`), each window's a shade off
    /// it.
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

/// `DressingColor`'s default: a white linen.
pub const DRESSING_COLOR: Color3 = Color3::new(0.94, 0.92, 0.87);

/// A number from 0 to 1 that's the same for the same `seed` and `salt`.
fn hash(seed: f32, salt: f32) -> f32 {
    let s = ((seed + salt * 7.13) * 12.9898).sin() * 43_758.547;
    s - s.floor()
}

/// The window's span: its hole from `from` to `to` along `on_wall`
/// (whose Z is toward the inside, from the wall's middle), the frame's
/// own width `edge`, its sill and top, and its frame's inside face.
pub(super) struct Span {
    pub from: f32,
    pub to: f32,
    pub edge: f32,
    pub sill: f32,
    pub top: f32,
    pub face: f32,
    /// Where the window is, for each one's own look.
    pub seed: f32,
}

/// What a window ends up with.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pieces {
    /// Each curtain's share of the glass's width, from its side.
    curtains: Option<f32>,
    sheer: bool,
    /// How far down the blind is, from the head.
    blind: Option<f32>,
}

impl Pieces {
    fn of(kind: Dressing, seed: f32) -> Pieces {
        // A quarter to a third of the glass each side; now and then a
        // pair nearly closed.
        let share = if hash(seed, 4.0) < 0.12 {
            0.42 + 0.05 * hash(seed, 5.0)
        } else {
            0.25 + 0.08 * hash(seed, 5.0)
        };
        let blind = 0.25 + 0.5 * hash(seed, 6.0);
        let sheer = hash(seed, 7.0) < 0.4;
        let curtains = Pieces {
            curtains: Some(share),
            sheer,
            blind: None,
        };
        let blinds = Pieces {
            blind: Some(blind),
            ..Pieces::default()
        };
        match kind {
            Dressing::None => Pieces::default(),
            Dressing::Curtains => curtains,
            Dressing::Blinds => blinds,
            Dressing::Mixed => match hash(seed, 1.0) {
                r if r < 0.2 => Pieces::default(),
                r if r < 0.55 => curtains,
                r if r < 0.7 => Pieces {
                    sheer: true,
                    ..Pieces::default()
                },
                r if r < 0.85 => blinds,
                _ => Pieces {
                    curtains: Some(share),
                    sheer: false,
                    blind: Some(blind),
                },
            },
        }
    }
}

/// What `dressing` hangs inside the window over `span`. Its triangles:
/// a curtain is two sheets of `FOLD_POINTS` points a fold, 2 × 3 × 6 × 2
/// = 72 triangles for a third of a 1 m window; a pair, a sheer and a
/// blind together under 400, a house of twenty windows under 5,000 up
/// close, fewer as the simplified copies take over, none past
/// [`DRESSING_DRAWN`].
pub(super) fn dressing_blocks(
    out: &mut Vec<Block>,
    on_wall: &Frame,
    dressing: WindowDressing,
    span: &Span,
) {
    let pieces = Pieces::of(dressing.kind, span.seed);
    if pieces == Pieces::default() {
        return;
    }
    let x = (span.from + span.edge, span.to - span.edge);
    let y = (span.sill + span.edge, span.top - span.edge);
    if x.1 - x.0 < 0.5 || y.1 - y.0 < 0.5 {
        return;
    }
    // Inside the frame, short of its inside face.
    let at = |z: f32| z.min(span.face - 0.05);
    // Each window's cloth a shade lighter or darker, warmer or cooler.
    let shade = 0.93 + 0.12 * hash(span.seed, 2.0);
    let warm = 0.03 * (hash(span.seed, 3.0) - 0.5);
    let c = dressing.color;
    let face = Color3::new(
        (c.r * shade * (1.0 + warm)).min(1.0),
        (c.g * shade).min(1.0),
        (c.b * shade * (1.0 - warm)).min(1.0),
    );
    let lining = Color3::new(
        (LINING.r * shade).min(1.0),
        (LINING.g * shade).min(1.0),
        (LINING.b * shade).min(1.0),
    );
    let cloth =
        |color: Color3| part(Material::Fabric, color, 0.0).with_variant(Some(CURTAIN_CLOTH));
    let wide = x.1 - x.0;
    if pieces.sheer {
        let sheet = Sheet {
            x,
            y,
            z: at(SHEER_AT),
            fold: SHEER_FOLD,
            depth: SHEER_DEPTH,
        };
        for inward in [false, true] {
            if let Some(mut block) = sheet.block(on_wall, inward, "Sheer", &cloth(SHEER)) {
                if let Look::Swept(swept) = &mut block.look {
                    Arc::make_mut(swept).transparency = SHEER_TRANSPARENCY;
                }
                out.push(block);
            }
        }
    }
    if let Some(down) = pieces.blind {
        let z = at(BLIND_AT);
        let low = y.1 - (y.1 - y.0) * down;
        let sheet = Sheet {
            x: (x.0 + 0.02, x.1 - 0.02),
            y: (low, y.1),
            z,
            fold: 0.0,
            depth: 0.0,
        };
        out.extend(sheet.block(on_wall, false, "BlindLining", &cloth(lining)));
        out.extend(sheet.block(on_wall, true, "Blind", &cloth(face)));
        out.extend(on_wall.block(
            "BlindBar",
            (x.0 + 0.01, x.1 - 0.01),
            (low - BLIND_BAR, low),
            (z - BLIND_BAR / 2.0, z + BLIND_BAR / 2.0),
            &part(Material::SmoothPlastic, lining, 0.0),
        ));
    }
    if let Some(share) = pieces.curtains {
        let z = at(CURTAIN_AT);
        let rod = part(Material::Metal, Color3::new(0.12, 0.1, 0.08), 0.0);
        out.extend(on_wall.block(
            "CurtainRod",
            x,
            (y.1 - ROD, y.1),
            (z - ROD / 2.0, z + ROD / 2.0),
            &rod,
        ));
        for (side, inner) in [(x.0, x.0 + wide * share), (x.1, x.1 - wide * share)] {
            let sheet = Sheet {
                x: (side.min(inner), side.max(inner)),
                y: (y.0, y.1 - ROD),
                z,
                fold: FOLD,
                depth: FOLD_DEPTH,
            };
            out.extend(sheet.block(on_wall, false, "CurtainLining", &cloth(lining)));
            out.extend(sheet.block(on_wall, true, "Curtain", &cloth(face)));
        }
    }
}

/// A hanging sheet of cloth from `x.0` to `x.1` along and `y` up, its
/// line `z` in from the wall's middle, in folds about `fold` wide
/// swinging `depth` either way of it (flat with no folds).
struct Sheet {
    x: (f32, f32),
    y: (f32, f32),
    z: f32,
    fold: f32,
    depth: f32,
}

impl Sheet {
    /// One side of it as a mesh block named `name` in `look`: the side
    /// facing into the room if `inward` (its sheet `CLOTH` / 2 further
    /// in), else the side facing the glass.
    fn block(
        &self,
        on_wall: &Frame,
        inward: bool,
        name: &'static str,
        look: &Look,
    ) -> Option<Block> {
        let wide = self.x.1 - self.x.0;
        if wide < 0.05 || self.y.1 - self.y.0 < 0.05 {
            return None;
        }
        let folds = if self.fold > 0.0 {
            (wide / self.fold).round().max(1.0) as usize
        } else {
            0
        };
        let columns = (folds * FOLD_POINTS).max(1) + 1;
        let z = self.z + if inward { CLOTH / 2.0 } else { -CLOTH / 2.0 };
        // The side it shows: into the room (+Z) or toward the glass.
        let toward = if inward { 1.0 } else { -1.0 };
        let mut body = Body {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            indices: Vec::new(),
            pieces: Vec::new(),
        };
        let mut run = 0.0;
        let mut last: Option<Vec2> = None;
        for i in 0..columns {
            let t = i as f32 / (columns - 1) as f32;
            let along = self.x.0 + wide * t;
            let phase = t * folds as f32 * TAU;
            let swing = self.depth * phase.sin();
            // How fast it swings across as it runs along, for the normal.
            let slope = if folds > 0 {
                self.depth * phase.cos() * folds as f32 * TAU / wide
            } else {
                0.0
            };
            let p = on_wall.origin + on_wall.x * along + on_wall.z * (z + swing);
            let n = (on_wall.z - on_wall.x * slope).normalize_or_zero() * toward;
            if let Some(q) = last {
                run += p.distance(q);
            }
            last = Some(p);
            for up in [self.y.0, self.y.1] {
                body.positions.push([p.x, up, p.y]);
                body.normals.push([n.x, 0.0, n.y]);
                body.uvs.push([run / 4.0, up / 4.0]);
            }
        }
        // Each column's bottom `2i` and top `2i + 1`: two triangles to the
        // next, wound anticlockwise seen from the side it shows. Seen from
        // +Z with Y up, X runs right when the frame is right-handed.
        let right = on_wall.x.perp_dot(on_wall.z) > 0.0;
        for i in 0..columns as u32 - 1 {
            let (a, b, c, d) = (2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3);
            if right == inward {
                body.indices.extend([a, c, d, a, d, b]);
            } else {
                body.indices.extend([a, d, c, a, b, d]);
            }
        }
        sweeps::block_of(name, body, &[], false, look)
    }
}

/// A sheet's far copy: one flat piece over it, two triangles between its
/// end columns (each on the sheet's plane, where a fold starts and ends),
/// wound as its first fold is and lit as that faces. `body` is a sheet
/// `Sheet::block` made.
pub(crate) fn flat_sheet(body: &Body) -> Option<Body> {
    let last = u32::try_from(body.positions.len()).ok()?.checked_sub(2)?;
    if last < 2 || body.indices.len() < 6 {
        return None;
    }
    // The first fold's corners 2 and 3 become the far end's.
    let end = |i: u32| if i >= 2 { i - 2 + last } else { i };
    let corners = [0, 1, last, last + 1];
    let at = |i: u32| Vec3::from(body.positions[i as usize]);
    let indices: Vec<u32> = body.indices[..6].iter().map(|&i| end(i)).collect();
    let pick = |i: u32| corners.iter().position(|&c| c == i).unwrap() as u32;
    let [a, b, c] = [0, 1, 2].map(|k| at(indices[k]));
    let normal = (b - a).cross(c - a).normalize_or_zero().to_array();
    Some(Body {
        positions: corners.map(|i| body.positions[i as usize]).to_vec(),
        normals: vec![normal; 4],
        uvs: corners.map(|i| body.uvs[i as usize]).to_vec(),
        indices: indices.into_iter().map(pick).collect(),
        pieces: Vec::new(),
    })
}
