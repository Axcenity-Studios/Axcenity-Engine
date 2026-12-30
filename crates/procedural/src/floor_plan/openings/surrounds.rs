//! Heads and sills outside (the building list's heads and sills, Paul's
//! 2026-12-25 list): what crowns a door or window on the outside of its
//! wall, and what a window stands on.
//!
//! Masonry ones (a soldier course, a flat arch, a stone lintel or one with
//! a keystone; a stone sill or a brick one) are cut into the wall's outside
//! layer: the cladding and plinth skins leave a band for each
//! ([`Surround::bands`], `cladding::skin`), so they stand flush with the
//! wall's bricks the way a mason lays them, the wall's bricks stopping at
//! their edges. Their bricks are real shapes: each its own little block,
//! drawn with one brick of the wall's texture (traced from the photo, see
//! [`Bricks`]) and turned the way the brick lies, over a bed of mortar a
//! little back from their faces. Crowns and pediments are trim laid on the
//! wall's face over the opening, in the plan's trim look.
//!
//! Distances out of the wall here are "out": from the wall's own outer
//! face, outward.

use std::sync::Arc;

use axcenity_mesh_edit::profile::Body;

use super::*;
use crate::building::{Swept, TILE_SIZE};
use crate::floor_plan::wall_sides::{Finish, Units};

/// What crowns an opening outside (`HeadStyle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Head {
    /// By its wall: a soldier course on brick, a lintel on stone, none
    /// on anything else.
    #[default]
    Auto,
    None,
    /// A course of bricks standing on end.
    Soldier,
    /// A gauged flat arch, its bricks fanning from under its middle.
    FlatArch,
    /// A cast stone block.
    Lintel,
    /// A stone lintel with a keystone standing proud at its middle.
    Keystone,
    /// A cap of trim: a frieze under a cornice.
    Crown,
    /// A crown with a low triangle over it.
    Pediment,
    /// A small cap: a flat head board as wide as a door's casing under a
    /// small cornice, as over a Colonial door.
    Cap,
}

impl Head {
    pub const ALL: [Head; 9] = [
        Head::Auto,
        Head::None,
        Head::Soldier,
        Head::FlatArch,
        Head::Lintel,
        Head::Keystone,
        Head::Crown,
        Head::Pediment,
        Head::Cap,
    ];

    /// Its `PlanOpeningHead` item.
    pub fn name(self) -> &'static str {
        match self {
            Head::Auto => "Auto",
            Head::None => "None",
            Head::Soldier => "Soldier",
            Head::FlatArch => "FlatArch",
            Head::Lintel => "Lintel",
            Head::Keystone => "Keystone",
            Head::Crown => "Crown",
            Head::Pediment => "Pediment",
            Head::Cap => "Cap",
        }
    }

    /// What the editor calls it.
    pub fn label(self) -> &'static str {
        match self {
            Head::Auto => "Match wall",
            Head::None => "No head",
            Head::Soldier => "Soldier course",
            Head::FlatArch => "Flat arch",
            Head::Lintel => "Stone lintel",
            Head::Keystone => "Keystone",
            Head::Crown => "Crown",
            Head::Pediment => "Pediment",
            Head::Cap => "Cap",
        }
    }

    /// One line on what it looks like, for a tooltip.
    pub fn tip(self) -> &'static str {
        match self {
            Head::Auto => "A soldier course on brick, a stone lintel on stone, none on siding.",
            Head::None => "Nothing over it but its frame or casing.",
            Head::Soldier => "A row of bricks standing on end, flush with the wall.",
            Head::FlatArch => "A Georgian flat arch: bricks fanning out from under its middle.",
            Head::Lintel => "A cast stone block over it, a little proud of the wall.",
            Head::Keystone => "A stone lintel with a keystone standing out at its middle.",
            Head::Crown => "A cap of trim over it: a flat frieze under a cornice.",
            Head::Pediment => "A crown with a low triangle on top, as on a Classical house.",
            Head::Cap => {
                "A flat head board over the casing under a small cornice, as on a Colonial door."
            }
        }
    }

    pub fn of(value: Option<&Value>) -> Head {
        match value {
            Some(Value::EnumItem(item)) => Head::ALL
                .into_iter()
                .find(|head| head.name() == item.item)
                .unwrap_or_default(),
            _ => Head::default(),
        }
    }
}

/// What a window stands on outside (`SillStyle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sill {
    /// By its wall: brick on brick, stone on stone, the ledge on anything
    /// else.
    #[default]
    Auto,
    /// The wooden ledge under its frame.
    Ledge,
    /// A cast stone sill sloping out, its ends run into the wall.
    Stone,
    /// Bricks on edge (a rowlock), sloping out.
    Brick,
    None,
}

impl Sill {
    pub const ALL: [Sill; 5] = [
        Sill::Auto,
        Sill::Ledge,
        Sill::Stone,
        Sill::Brick,
        Sill::None,
    ];

    /// Its `PlanOpeningSill` item.
    pub fn name(self) -> &'static str {
        match self {
            Sill::Auto => "Auto",
            Sill::Ledge => "Ledge",
            Sill::Stone => "Stone",
            Sill::Brick => "Brick",
            Sill::None => "None",
        }
    }

    /// What the editor calls it.
    pub fn label(self) -> &'static str {
        match self {
            Sill::Auto => "Match wall",
            Sill::Ledge => "Wood ledge",
            Sill::Stone => "Stone sill",
            Sill::Brick => "Brick sill",
            Sill::None => "No sill",
        }
    }

    /// One line on what it looks like, for a tooltip.
    pub fn tip(self) -> &'static str {
        match self {
            Sill::Auto => "Brick on brick, stone on stone, the wood ledge on siding.",
            Sill::Ledge => "A painted wood ledge under the frame.",
            Sill::Stone => "Cast stone sloping out, its ends running into the wall.",
            Sill::Brick => "Bricks on edge sloping out, flush with the wall's ends.",
            Sill::None => "The frame sits on the wall.",
        }
    }

    pub fn of(value: Option<&Value>) -> Sill {
        match value {
            Some(Value::EnumItem(item)) => Sill::ALL
                .into_iter()
                .find(|sill| sill.name() == item.item)
                .unwrap_or_default(),
            _ => Sill::default(),
        }
    }
}

/// A band of a wall's outside an opening's head or sill takes: from and to
/// along the wall (from its `Start`, as a [`Hole`]'s) and up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Band {
    pub from: f32,
    pub to: f32,
    pub low: f32,
    pub high: f32,
}

/// An opening's head and sill, worked out (never Auto), and the bands of
/// the wall's outside layer they take.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surround {
    pub head: Head,
    pub sill: Sill,
    pub bands: [Option<Band>; 3],
}

impl Surround {
    /// The bands, in order.
    pub fn bands(&self) -> impl Iterator<Item = Band> + '_ {
        self.bands.iter().flatten().copied()
    }
}

/// What a wall's outside is, for Auto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Brick,
    Stone,
    Other,
}

/// A brick's face in its texture: `[u0, v0, u1, v1]`, a copy from 0 to 1,
/// V down from its top.
type Rect = [f32; 4];

/// The bricks a wall is laid in: where whole bricks are in its texture,
/// and their size.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bricks {
    faces: Vec<Rect>,
    /// A brick's face: its length and height, and a course (a brick and
    /// its bed joint).
    length: f32,
    height: f32,
    course: f32,
    /// A spot in the texture that's all mortar (`[u, v]`, a copy from 0
    /// to 1): what a head's or sill's joints read, so they're the wall's
    /// own mortar in its colour and light, not a pale outline round them.
    mortar: [f32; 2],
    material: Material,
    variant: Option<String>,
    color: Color3,
}

/// Whole bricks of the built-in Brick's photo (`assets/surfaces/
/// brick_color.jpg`, 1024 pixels to a copy), traced from it: their faces'
/// corners in pixels, left, top, right, bottom.
const BUILT_IN_BRICKS: [[u16; 4]; 24] = [
    [457, 10, 556, 39],
    [296, 119, 393, 154],
    [560, 156, 659, 190],
    [914, 192, 1012, 227],
    [104, 266, 204, 294],
    [297, 266, 395, 294],
    [616, 266, 716, 294],
    [352, 377, 452, 405],
    [864, 377, 964, 405],
    [352, 596, 452, 629],
    [911, 631, 1010, 666],
    [48, 668, 147, 702],
    [102, 704, 203, 739],
    [297, 704, 397, 739],
    [511, 704, 605, 739],
    [914, 704, 1012, 739],
    [153, 741, 254, 770],
    [914, 778, 1014, 806],
    [154, 815, 252, 844],
    [666, 815, 764, 844],
    [105, 853, 200, 880],
    [562, 889, 657, 917],
    [864, 889, 964, 917],
    [508, 926, 610, 953],
];

/// Pixels in from a traced brick's edges, clear of the mortar's.
const TRACED_INSET: f32 = 3.0;
/// A spot of the built-in Brick's photo in the middle of a long bed
/// joint, its pixels all mortar for 6 either side and 2 up and down.
const BUILT_IN_MORTAR: [f32; 2] = [644.5, 626.5];

impl Bricks {
    /// The built-in Brick's: a 0.78 by 0.23 unit face, 28 courses to a
    /// copy (8 units).
    fn built_in(material: Material, variant: Option<String>, color: Color3) -> Bricks {
        let px = 1.0 / 1024.0;
        Bricks {
            faces: BUILT_IN_BRICKS
                .iter()
                .map(|&[l, t, r, b]| {
                    [
                        (l as f32 + TRACED_INSET) * px,
                        (t as f32 + TRACED_INSET) * px,
                        (r as f32 - TRACED_INSET) * px,
                        (b as f32 - TRACED_INSET) * px,
                    ]
                })
                .collect(),
            length: 99.5 * px * TILE_SIZE,
            height: 29.0 * px * TILE_SIZE,
            course: TILE_SIZE / 28.0,
            mortar: BUILT_IN_MORTAR.map(|p| p * px),
            material,
            variant,
            color,
        }
    }

    /// The Red brick finish's: its relief's traced bricks (`units.rs`),
    /// measured from them: the usual brick's size (the most common one;
    /// the ends of a copy's rows are cut short) and the rows' spacing.
    fn finish(variant: Option<String>, color: Color3) -> Bricks {
        let bounds: Vec<(Vec2, Vec2)> = Units::Brick
            .shapes()
            .iter()
            .map(|shape| {
                shape.iter().fold(
                    (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
                    |(lo, hi), &p| (lo.min(p), hi.max(p)),
                )
            })
            .collect();
        // The most common size, to a hundredth of a unit.
        let key = |(lo, hi): &(Vec2, Vec2)| {
            let size = (*hi - *lo) * 100.0;
            (size.x.round() as i32, size.y.round() as i32)
        };
        let mut sizes: Vec<(i32, i32)> = bounds.iter().map(key).collect();
        sizes.sort_unstable();
        let usual = sizes
            .chunk_by(|a, b| a == b)
            .max_by_key(|run| run.len())
            .map_or((70, 13), |run| run[0]);
        let whole: Vec<(Vec2, Vec2)> = bounds
            .iter()
            .filter(|b| {
                let (x, y) = key(b);
                (x - usual.0).abs() <= 1 && (y - usual.1).abs() <= 1
            })
            .copied()
            .collect();
        let (length, height) = (usual.0 as f32 / 100.0, usual.1 as f32 / 100.0);
        // A course: the rows' foot to foot.
        let mut feet: Vec<f32> = whole.iter().map(|(lo, _)| lo.y).collect();
        feet.sort_by(f32::total_cmp);
        let course = feet
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|step| *step > height)
            .fold(f32::MAX, f32::min);
        let course = if course < f32::MAX {
            course
        } else {
            height * 1.15
        };
        let inset = 0.01;
        let faces: Vec<Rect> = whole
            .iter()
            .map(|(lo, hi)| {
                [
                    (lo.x + inset) / TILE_SIZE,
                    1.0 - (hi.y - inset) / TILE_SIZE,
                    (hi.x - inset) / TILE_SIZE,
                    1.0 - (lo.y + inset) / TILE_SIZE,
                ]
            })
            .take(48)
            .collect();
        // Under the middle of a brick, halfway down its bed joint.
        let mortar = whole.first().map_or([0.5, 0.5], |(lo, hi)| {
            let x = (lo.x + hi.x) / 2.0;
            let y = lo.y - (course - height) / 2.0;
            [x / TILE_SIZE, 1.0 - y / TILE_SIZE]
        });
        Bricks {
            faces,
            length,
            height,
            course,
            mortar,
            material: Material::Brick,
            variant,
            color,
        }
    }

    /// A bed or head joint's thickness.
    fn joint(&self) -> f32 {
        self.course - self.height
    }

    /// The `k`th brick's face, any of them.
    fn face(&self, k: usize) -> Rect {
        if self.faces.is_empty() {
            return [0.1, 0.1, 0.2, 0.15];
        }
        // Stepped by a prime, so neighbours aren't neighbours in the photo.
        self.faces[(k * 7 + 3) % self.faces.len()]
    }
}

/// The wall at `index`'s outside: what it is, how deep its layer is cut
/// in behind its face and how far its face (with its bricks' relief)
/// stands out, and its bricks.
struct Outside {
    kind: Kind,
    /// Out of the wall's face: the layer's back (negative, in the wall),
    /// its mortar's face and its bricks' faces.
    back: f32,
    mortar: f32,
    front: f32,
    bricks: Bricks,
}

/// How far mortar is raked back from bricks with no relief of their own.
const RAKED: f32 = 0.02;
/// How far masonry stands out of a wall with no outside layer.
const ON_BARE_WALL: f32 = 0.04;
/// The built-in brick colour, for brick heads on a wall that isn't brick.
const BRICK_RED: Color3 = Color3::new(0.56, 0.3, 0.24);

/// Whether the wall at `index` is brick or stone outside.
pub(crate) fn masonry(plan: &Plan, index: usize) -> bool {
    outside(plan, index).kind != Kind::Other
}

fn outside(plan: &Plan, index: usize) -> Outside {
    let wall = &plan.walls[index];
    let finish = wall_sides::outside_finish(plan, index).map(|side| side.finish);
    let layer = cladding::outside_layer(plan, index);
    let stone = |m: Material| matches!(m, Material::Slate | Material::Granite | Material::Marble);
    let kind = match (&finish, &layer) {
        (Some(Finish::Brick | Finish::OldBrick), _) => Kind::Brick,
        (Some(Finish::Fieldstone), _) => Kind::Stone,
        (Some(_), _) => Kind::Other,
        (None, Some(layer)) if layer.material == Material::Brick => Kind::Brick,
        (None, Some(layer)) if stone(layer.material) => Kind::Stone,
        (None, Some(_)) => Kind::Other,
        (None, None) if plan.settings.wall_material == Material::Brick => Kind::Brick,
        (None, None) if stone(plan.settings.wall_material) => Kind::Stone,
        (None, None) => Kind::Other,
    };
    let bricks = match (&finish, &layer) {
        (Some(Finish::Brick), Some(layer)) => Bricks::finish(layer.variant.clone(), layer.color),
        (_, Some(layer)) if kind == Kind::Brick => {
            Bricks::built_in(layer.material, layer.variant.clone(), layer.color)
        }
        (_, None) if kind == Kind::Brick => Bricks::built_in(
            plan.settings.wall_material,
            plan.settings.wall_variant.clone(),
            plan.settings.wall_color,
        ),
        _ => Bricks::built_in(Material::Brick, None, BRICK_RED),
    };
    match &layer {
        Some(layer) => {
            let front = cladding::outside_reach(plan, index);
            // In a layer with relief (bricks standing out of their
            // mortar) its units reach as far out as the layer's; on a
            // flat one (stucco, a plain brick colour) they stand proud of
            // it, in a bed flush with its face.
            let relief = front > cladding::PROUD + 1e-4;
            Outside {
                kind,
                back: -layer.thickness.min(wall.thickness / 2.0),
                mortar: if relief { cladding::PROUD } else { front },
                front: if relief { front } else { front + ON_FLAT },
                bricks,
            }
        }
        None => Outside {
            kind,
            back: 0.0,
            mortar: ON_BARE_WALL - RAKED,
            front: ON_BARE_WALL,
            bricks,
        },
    }
}

// Sizes (units; a unit is 0.35 m).
/// How far a head's or sill's units stand proud of a flat outside layer.
const ON_FLAT: f32 = 0.03;
/// How far a soldier course or brick sill runs past each side of its
/// opening, at least.
const BRICK_PAST: f32 = 0.25;
/// A flat arch: at least this tall, and how far its ends lean out from
/// upright.
const FLAT_ARCH_TALL: f32 = 0.8;
const FLAT_ARCH_SKEW: f32 = 0.35;
/// A flat arch's fine (gauged) joints.
const GAUGED_JOINT: f32 = 0.012;
/// A stone lintel: at least this tall, how far it bears on the wall each
/// side and how far it stands proud of the bricks.
const LINTEL_TALL: f32 = 0.55;
const LINTEL_PAST: f32 = 0.45;
const STONE_PROUD: f32 = 0.03;
/// A keystone: its width at its foot and top, how far it rises over the
/// lintel and how far it stands out past it.
const KEY: (f32, f32) = (0.36, 0.6);
const KEY_RISE: f32 = 0.4;
const KEY_PROUD: f32 = 0.06;
/// How much a stone's edges are worn round (a chamfer).
const WORN: f32 = 0.02;
/// A stone sill: how tall at the wall, how far past the window's sides
/// its ends (horns) run into the wall, how far it reaches out past the
/// bricks, and its top's fall per unit out.
const STONE_SILL: f32 = 0.32;
const SILL_PAST: f32 = 0.35;
const SILL_OUT: f32 = 0.17;
const SILL_FALL: f32 = 0.18;
/// Its drip (throat): a groove under the nose, how far behind the front
/// it starts, how wide and how deep (25, 10 and 10 mm), so rain drops off
/// there rather than running back to the wall.
const DRIP: (f32, f32, f32) = (0.07, 0.03, 0.03);
/// A brick sill: how far it reaches out past the wall's bricks, and how
/// deep each brick on edge is (a brick's width, 102 mm).
const BRICK_SILL_OUT: f32 = 0.15;
const BRICK_ON_EDGE: f32 = 0.29;
/// A trim head's sizes: its frieze's height and how far out it stands
/// from the wall's face, how far past the opening (or its casing) it runs,
/// its cornice's size against [`CORNICE`], and whether a pediment tops it.
#[derive(Clone, Copy)]
struct Trimmed {
    frieze: (f32, f32),
    past: f32,
    cornice: f32,
    pediment: bool,
}

/// A crown: a 15 cm frieze under the full cornice, 0.22 past each side.
const CROWN: Trimmed = Trimmed {
    frieze: (0.42, 0.05),
    past: 0.22,
    cornice: 1.0,
    pediment: false,
};
/// A cap: a 10 cm head board as wide as the casing and as proud as a flat
/// casing, under a cornice 0.85 the crown's (9 cm tall, reaching 7 cm
/// out): 0.56 in all, which fits over a transom under a 2.7 m storey.
const CAP: Trimmed = Trimmed {
    frieze: (0.3, 0.08),
    past: 0.0,
    cornice: 0.85,
    pediment: false,
};

impl Head {
    /// Its trim's sizes, for a crown, pediment or cap.
    fn trimmed(self) -> Option<Trimmed> {
        match self {
            Head::Crown => Some(CROWN),
            Head::Pediment => Some(Trimmed {
                pediment: true,
                ..CROWN
            }),
            Head::Cap => Some(CAP),
            _ => None,
        }
    }
}
/// A pediment's slope (degrees).
const PEDIMENT_PITCH: f32 = 22.0;
/// Cast stone's colour.
const STONE: Color3 = Color3::new(0.78, 0.75, 0.68);
/// Mortar's colour.
const MORTAR: Color3 = Color3::new(0.74, 0.72, 0.68);

/// The cornice over a crown, out of the frieze's face and up from its top:
/// a bed moulding, the corona (its drip face) and a cap falling back to
/// the wall, each convex.
const CORNICE: [&[(f32, f32)]; 3] = [
    &[(0.0, 0.0), (0.06, 0.0), (0.13, 0.07), (0.0, 0.07)],
    &[(0.0, 0.07), (0.24, 0.07), (0.24, 0.21), (0.0, 0.21)],
    &[(0.0, 0.21), (0.27, 0.21), (0.27, 0.25), (0.0, 0.31)],
];

/// The full cornice's top at the wall.
fn cornice_tall() -> f32 {
    0.31
}

/// How tall a trim head `size` over `from` to `to` stands, with its
/// pediment.
fn crown_tall(from: f32, to: f32, size: Trimmed) -> f32 {
    let mut tall = size.frieze.0 + cornice_tall() * size.cornice;
    if size.pediment {
        let half = (to - from) / 2.0 + size.past + CORNICE[1][1].0 * size.cornice;
        tall += half * PEDIMENT_PITCH.to_radians().tan() + 0.16 / PEDIMENT_PITCH.to_radians().cos();
    }
    tall
}

/// Where an opening's head starts: over its frame, or a door's casing.
fn head_foot(opening: &Opening, hole: &Hole) -> (f32, f32, f32) {
    let past = if opening.kind == OpeningKind::Door {
        super::casing_reach(opening)
    } else {
        0.0
    };
    (hole.from - past, hole.to + past, hole.top + past)
}

/// Its head and sill, worked out against its wall at `index`, and the
/// bands of the wall's outside they take.
pub(crate) fn surround(plan: &Plan, index: usize, opening: &Opening, hole: &Hole) -> Surround {
    if opening.kind == OpeningKind::Opening || opening.model.is_some() {
        return Surround::default();
    }
    let out = outside(plan, index);
    let head = match opening.head_style {
        Head::Auto => match out.kind {
            Kind::Brick => Head::Soldier,
            Kind::Stone => Head::Lintel,
            Kind::Other => Head::None,
        },
        head => head,
    };
    // An arch takes no head yet: its ring is to come.
    let head = if hole.is_shaped() { Head::None } else { head };
    let sill = match (opening.kind, opening.sill_style) {
        (OpeningKind::Window, Sill::Auto) => match out.kind {
            Kind::Brick => Sill::Brick,
            Kind::Stone => Sill::Stone,
            Kind::Other => Sill::Ledge,
        },
        (OpeningKind::Window, sill) => sill,
        _ => Sill::None,
    };
    let mut bands = [None; 3];
    let (from, to, foot) = head_foot(opening, hole);
    let middle = (hole.from + hole.to) / 2.0;
    match head {
        Head::Soldier => {
            let (a, b) = soldier_span(&out.bricks, from, to);
            bands[0] = Some(Band {
                from: a,
                to: b,
                low: foot,
                high: foot + out.bricks.length + out.bricks.joint(),
            });
        }
        Head::FlatArch => {
            let tall = flat_arch_tall(&out.bricks);
            let lean = tall * FLAT_ARCH_SKEW;
            bands[0] = Some(Band {
                from: from - lean,
                to: to + lean,
                low: foot,
                high: foot + tall,
            });
        }
        Head::Lintel | Head::Keystone => {
            let tall = lintel_tall(&out.bricks);
            bands[0] = Some(Band {
                from: from - LINTEL_PAST,
                to: to + LINTEL_PAST,
                low: foot,
                high: foot + tall,
            });
            if head == Head::Keystone {
                bands[1] = Some(Band {
                    from: middle - KEY.1 / 2.0,
                    to: middle + KEY.1 / 2.0,
                    low: foot + tall,
                    high: foot + tall + KEY_RISE,
                });
            }
        }
        _ => {}
    }
    // A head too tall for the wall over the opening isn't made: it would
    // stand up past the wall's top.
    let head_top = match head {
        Head::Crown | Head::Pediment | Head::Cap => {
            foot + head
                .trimmed()
                .map_or(0.0, |size| crown_tall(from, to, size))
        }
        _ => bands[..2]
            .iter()
            .flatten()
            .map(|b| b.high)
            .fold(foot, f32::max),
    };
    let wall = &plan.walls[index];
    let under = wall.top_at(from).min(wall.top_at(to)) - cladding::TOP_LIP - 0.02;
    let head = if head_top > under {
        bands[0] = None;
        bands[1] = None;
        Head::None
    } else {
        head
    };
    let has_room = |tall: f32| hole.sill > tall + 0.1;
    let sill = match sill {
        Sill::Stone if !has_room(STONE_SILL) => Sill::Ledge,
        Sill::Brick if !has_room(brick_sill_tall()) => Sill::Ledge,
        sill => sill,
    };
    match sill {
        Sill::Stone => {
            bands[2] = Some(Band {
                from: hole.from - SILL_PAST,
                to: hole.to + SILL_PAST,
                low: hole.sill - STONE_SILL,
                high: hole.sill,
            })
        }
        Sill::Brick => {
            let (a, b) = soldier_span(&out.bricks, hole.from, hole.to);
            bands[2] = Some(Band {
                from: a,
                to: b,
                low: hole.sill - brick_sill_tall(),
                high: hole.sill,
            })
        }
        _ => {}
    }
    Surround { head, sill, bands }
}

/// A row of bricks on end over (or under) `from` to `to`: a whole number
/// of courses wide, reaching past each side by about one.
fn soldier_span(bricks: &Bricks, from: f32, to: f32) -> (f32, f32) {
    let count = ((to - from + 2.0 * BRICK_PAST) / bricks.course)
        .round()
        .max(1.0);
    let middle = (from + to) / 2.0;
    let half = count * bricks.course / 2.0;
    (middle - half, middle + half)
}

/// A flat arch's height: whole courses, at least [`FLAT_ARCH_TALL`].
fn flat_arch_tall(bricks: &Bricks) -> f32 {
    (FLAT_ARCH_TALL / bricks.course).ceil() * bricks.course
}

/// A lintel's height: whole courses, at least [`LINTEL_TALL`].
fn lintel_tall(bricks: &Bricks) -> f32 {
    (LINTEL_TALL / bricks.course).ceil() * bricks.course
}

/// A brick sill's height at the wall: a brick on edge and its fall.
fn brick_sill_tall() -> f32 {
    BRICK_ON_EDGE + (BRICK_SILL_OUT + 0.1) * SILL_FALL
}

/// Faces gathered into one mesh, each with its own texture coordinates.
#[derive(Default)]
struct Mesh {
    body: Body,
    low: Option<Vec3>,
    high: Option<Vec3>,
}

impl Mesh {
    /// A flat face through `points` (with `uvs`), turned to face `want`.
    fn face(&mut self, points: &[Vec3], uvs: &[Vec2], want: Vec3) {
        let mut n = Vec3::ZERO;
        for k in 1..points.len() - 1 {
            n += (points[k] - points[0]).cross(points[k + 1] - points[0]);
        }
        if n.length_squared() < 1e-12 {
            return;
        }
        let flip = n.dot(want) < 0.0;
        let n = if flip { -n } else { n }.normalize();
        let first = self.body.positions.len() as u32;
        for (p, uv) in points.iter().zip(uvs) {
            self.body.positions.push(p.to_array());
            self.body.normals.push(n.to_array());
            self.body.uvs.push(uv.to_array());
            self.low = Some(self.low.map_or(*p, |l| l.min(*p)));
            self.high = Some(self.high.map_or(*p, |h| h.max(*p)));
        }
        for k in 1..points.len() as u32 - 1 {
            if flip {
                self.body.indices.extend([first, first + k + 1, first + k]);
            } else {
                self.body.indices.extend([first, first + k, first + k + 1]);
            }
        }
    }

    /// Its block, drawn with `material`, `color` and `variant`; `None`
    /// when it has no faces.
    fn block(
        mut self,
        name: &'static str,
        (material, color, variant): (Material, Color3, Option<String>),
    ) -> Option<Block> {
        let (low, high) = (self.low?, self.high?);
        let center = (low + high) / 2.0;
        for p in &mut self.body.positions {
            *p = (Vec3::from(*p) - center).to_array();
        }
        // One convex piece: its box (what it's picked and collides by).
        let (l, h) = (low - center, high - center);
        self.body.pieces = vec![
            (0..8)
                .map(|k| {
                    let pick = |bit: usize, a: f32, b: f32| if k & bit == 0 { a } else { b };
                    [pick(1, l.x, h.x), pick(2, l.y, h.y), pick(4, l.z, h.z)]
                })
                .collect(),
        ];
        Some(Block {
            name,
            center,
            rotation: Quat::IDENTITY,
            size: (high - low).max(Vec3::splat(0.01)),
            look: Look::Swept(Arc::new(Swept {
                body: self.body,
                path: vec![low - center, high - center],
                closed: false,
                material,
                color,
                variant,
                transparency: 0.0,
                wire: None,
                dull: false,
            })),
        })
    }
}

/// Where a point `along` the wall, `up` and `out` of its outer face is on
/// the plan, for the opening's wall.
#[derive(Clone, Copy)]
struct OnWall {
    start: Vec2,
    d: Vec2,
    /// Out of the building.
    out: Vec2,
    /// The wall's outer face, out from its middle line.
    face: f32,
}

impl OnWall {
    fn at(&self, along: f32, up: f32, out: f32) -> Vec3 {
        let p = self.start + self.d * along + self.out * (self.face + out);
        Vec3::new(p.x, up, p.y)
    }

    fn out3(&self) -> Vec3 {
        Vec3::new(self.out.x, 0.0, self.out.y)
    }

    fn d3(&self) -> Vec3 {
        Vec3::new(self.d.x, 0.0, self.d.y)
    }
}

/// How a solid's faces take the texture.
#[derive(Clone, Copy)]
enum Paint {
    /// One brick's face (`rect`), its length running along the wall
    /// (`upright` false) or up (true); every face reads the same brick,
    /// distances as the texture's own (a copy is `TILE_SIZE`).
    Brick { rect: Rect, upright: bool },
    /// Every corner at one spot of the texture (`[u, v]`): a solid of one
    /// colour from it, the joints' mortar.
    Spot([f32; 2]),
    /// Planar, as the wall's skins are.
    Planar,
}

impl Paint {
    /// Texture coordinates at a face's corner `p` (along, up, out), the
    /// face looking along `normal` (along, up, out), measured from the
    /// face's corner `origin`.
    fn uv(self, p: Vec3, origin: Vec3, normal: Vec3) -> Vec2 {
        // The face's own two directions: across and down it.
        let (across, down) = if normal.z.abs() > 0.7 {
            (p.x - origin.x, origin.y - p.y)
        } else if normal.y.abs() > 0.7 {
            (p.x - origin.x, p.z - origin.z)
        } else {
            (p.z - origin.z, origin.y - p.y)
        };
        match self {
            Paint::Spot([u, v]) => Vec2::new(u, v),
            Paint::Planar => {
                let (across, down) = if normal.z.abs() > 0.7 {
                    (p.x, -p.y)
                } else if normal.y.abs() > 0.7 {
                    (p.x, p.z)
                } else {
                    (p.z, -p.y)
                };
                Vec2::new(across, down) / TILE_SIZE
            }
            Paint::Brick { rect, upright } => {
                let [u0, v0, u1, v1] = rect;
                let (along_brick, across_brick) = if upright {
                    (down.abs(), across.abs())
                } else {
                    (across.abs(), down.abs())
                };
                Vec2::new(
                    (u0 + along_brick / TILE_SIZE).min(u1),
                    (v0 + across_brick / TILE_SIZE).min(v1),
                )
            }
        }
    }
}

/// A convex prism: `section` (anticlockwise in out and up) carried along
/// the wall from `x.0` to `x.1`, its ends closed.
fn prism_along(mesh: &mut Mesh, on: &OnWall, x: (f32, f32), section: &[(f32, f32)], paint: Paint) {
    let n = section.len();
    let local = |along: f32, (out, up): (f32, f32)| Vec3::new(along, up, out);
    let put = |p: Vec3| on.at(p.x, p.y, p.z);
    let world_normal = |l: Vec3| on.d3() * l.x + Vec3::Y * l.y + on.out3() * l.z;
    for i in 0..n {
        let (a, b) = (section[i], section[(i + 1) % n]);
        // Outward in the section (anticlockwise: the edge's right).
        let edge = Vec2::new(b.0 - a.0, b.1 - a.1);
        let normal = Vec3::new(0.0, -edge.x, edge.y).normalize_or_zero();
        let corners = [local(x.0, a), local(x.1, a), local(x.1, b), local(x.0, b)];
        let origin = Vec3::new(x.0, a.1.max(b.1), a.0.min(b.0));
        let uvs: Vec<Vec2> = corners
            .iter()
            .map(|&p| paint.uv(p, origin, normal))
            .collect();
        let points: Vec<Vec3> = corners.iter().map(|&p| put(p)).collect();
        mesh.face(&points, &uvs, world_normal(normal));
    }
    for (along, sign) in [(x.0, -1.0), (x.1, 1.0)] {
        let corners: Vec<Vec3> = section.iter().map(|&s| local(along, s)).collect();
        let normal = Vec3::new(sign, 0.0, 0.0);
        let top = section.iter().map(|s| s.1).fold(f32::MIN, f32::max);
        let back = section.iter().map(|s| s.0).fold(f32::MAX, f32::min);
        let origin = Vec3::new(along, top, back);
        let uvs: Vec<Vec2> = corners
            .iter()
            .map(|&p| paint.uv(p, origin, normal))
            .collect();
        let points: Vec<Vec3> = corners.iter().map(|&p| put(p)).collect();
        mesh.face(&points, &uvs, world_normal(normal));
    }
}

/// A convex prism: `outline` (on the wall's face, along and up) carried
/// out from `out.0` to `out.1`, its back and front closed.
fn prism_out(mesh: &mut Mesh, on: &OnWall, outline: &[Vec2], out: (f32, f32), paint: Paint) {
    let n = outline.len();
    let put = |p: Vec3| on.at(p.x, p.y, p.z);
    let world_normal = |l: Vec3| on.d3() * l.x + Vec3::Y * l.y + on.out3() * l.z;
    let left = outline.iter().map(|p| p.x).fold(f32::MAX, f32::min);
    let top = outline.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    // Its front and back, across from its left and down from its top.
    for (z, sign) in [(out.1, 1.0), (out.0, -1.0)] {
        let corners: Vec<Vec3> = outline.iter().map(|p| Vec3::new(p.x, p.y, z)).collect();
        let normal = Vec3::new(0.0, 0.0, sign);
        let origin = Vec3::new(left, top, z);
        let uvs: Vec<Vec2> = corners
            .iter()
            .map(|&p| paint.uv(p, origin, normal))
            .collect();
        let points: Vec<Vec3> = corners.iter().map(|&p| put(p)).collect();
        mesh.face(&points, &uvs, world_normal(normal));
    }
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let edge = b - a;
        // Anticlockwise: outward is the edge's right.
        let normal = Vec3::new(edge.y, -edge.x, 0.0).normalize_or_zero();
        let corners = [
            Vec3::new(a.x, a.y, out.0),
            Vec3::new(b.x, b.y, out.0),
            Vec3::new(b.x, b.y, out.1),
            Vec3::new(a.x, a.y, out.1),
        ];
        let origin = Vec3::new(a.x.min(b.x), a.y.max(b.y), out.0);
        let uvs: Vec<Vec2> = corners
            .iter()
            .map(|&p| paint.uv(p, origin, normal))
            .collect();
        let points: Vec<Vec3> = corners.iter().map(|&p| put(p)).collect();
        mesh.face(&points, &uvs, world_normal(normal));
    }
}

/// A box from `x` along, `y` up and `z` out: a prism of its section.
fn box_along(
    mesh: &mut Mesh,
    on: &OnWall,
    x: (f32, f32),
    y: (f32, f32),
    z: (f32, f32),
    paint: Paint,
) {
    prism_along(
        mesh,
        on,
        x,
        &[(z.0, y.0), (z.1, y.0), (z.1, y.1), (z.0, y.1)],
        paint,
    );
}

/// A solid through `rings` (each the same number of corners, local along,
/// up and out), side by side in order: a face between each two
/// neighbours' edges, and each end ring closed. Each ring is convex.
fn loft(mesh: &mut Mesh, on: &OnWall, rings: &[Vec<Vec3>], paint: Paint) {
    let put = |p: Vec3| on.at(p.x, p.y, p.z);
    let world = |l: Vec3| on.d3() * l.x + Vec3::Y * l.y + on.out3() * l.z;
    let centre = |ring: &[Vec3]| ring.iter().copied().sum::<Vec3>() / ring.len() as f32;
    let middle = rings.iter().map(|r| centre(r)).sum::<Vec3>() / rings.len() as f32;
    let mut face = |corners: &[Vec3], want: Vec3| {
        let mut n = Vec3::ZERO;
        for k in 1..corners.len() - 1 {
            n += (corners[k] - corners[0]).cross(corners[k + 1] - corners[0]);
        }
        let n = if n.dot(want) < 0.0 { -n } else { n }.normalize_or_zero();
        if n == Vec3::ZERO {
            return;
        }
        let top = corners.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let left = corners.iter().map(|p| p.x).fold(f32::MAX, f32::min);
        let back = corners.iter().map(|p| p.z).fold(f32::MAX, f32::min);
        let origin = Vec3::new(left, top, back);
        let uvs: Vec<Vec2> = corners.iter().map(|&p| paint.uv(p, origin, n)).collect();
        let points: Vec<Vec3> = corners.iter().map(|&p| put(p)).collect();
        mesh.face(&points, &uvs, world(n));
    };
    for pair in rings.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let n = a.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let quad = [a[i], a[j], b[j], b[i]];
            let at = quad.iter().copied().sum::<Vec3>() / 4.0;
            // Out from the solid's middle line through these two rings.
            let axis = (centre(b) - centre(a)).normalize_or_zero();
            let off = at - centre(a);
            face(&quad, off - axis * off.dot(axis));
        }
    }
    if let (Some(first), Some(last)) = (rings.first(), rings.last()) {
        face(first, centre(first) - middle);
        face(last, centre(last) - middle);
    }
}

/// A block of stone with its outline `outline` (along and up, convex) from
/// `back` out to `front`, its front edges worn by `worn`.
fn worn_slab(mesh: &mut Mesh, on: &OnWall, outline: &[Vec2], (back, front): (f32, f32), worn: f32) {
    let ring =
        |points: &[Vec2], out: f32| points.iter().map(|p| Vec3::new(p.x, p.y, out)).collect();
    let face = inset(outline, worn);
    loft(
        mesh,
        on,
        &[
            ring(outline, back),
            ring(outline, front - worn),
            ring(&face, front),
        ],
        Paint::Planar,
    );
}

/// The convex polygon `outline` (anticlockwise) with each side moved in by
/// `by`.
fn inset(outline: &[Vec2], by: f32) -> Vec<Vec2> {
    let n = outline.len();
    let side = |i: usize| {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let d = (b - a).normalize_or_zero();
        // Inward for anticlockwise: the edge's left.
        let inward = d.perp();
        (a + inward * by, d)
    };
    (0..n)
        .map(|i| {
            let (p, d) = side((i + n - 1) % n);
            let (q, e) = side(i);
            // Where the two moved sides cross.
            let cross = d.perp_dot(e);
            if cross.abs() < 1e-6 {
                q
            } else {
                p + d * ((q - p).perp_dot(e) / cross)
            }
        })
        .collect()
}

/// A section (out and up) run along the wall from `x.0` to `x.1`, its ends
/// worn: over `worn` at each end its corners out at `front` come back by
/// `worn` (none do where `front` is past the section).
fn worn_along(
    mesh: &mut Mesh,
    on: &OnWall,
    x: (f32, f32),
    section: &[(f32, f32)],
    (front, worn): (f32, f32),
) {
    let ring = |along: f32, back_by: f32| -> Vec<Vec3> {
        section
            .iter()
            .map(|&(out, up)| Vec3::new(along, up, out.min(front - back_by)))
            .collect()
    };
    loft(
        mesh,
        on,
        &[
            ring(x.0, worn),
            ring(x.0 + worn, 0.0),
            ring(x.1 - worn, 0.0),
            ring(x.1, worn),
        ],
        Paint::Planar,
    );
}

/// How far a bed of mortar sits behind the mortar's face.
const BED_BACK: f32 = 0.004;

/// A bed of mortar behind band `b`, from the layer's back to its mortar's
/// face, a hair past the band all round so it closes the gap the skins
/// leave round it (`cladding::SHORT`): where it shows it's the joint
/// round a stone, or between bricks.
fn bed(on: &OnWall, outside: &Outside, b: Band, name: &'static str) -> Option<Block> {
    let past = cladding::SHORT;
    let x = (b.from - past, b.to + past);
    let y = (b.low - past, b.high + past);
    // A hair behind the mortar's face, so its edge past the band isn't in
    // one plane with the skin round it.
    let z = (outside.back, outside.mortar - BED_BACK);
    if outside.kind == Kind::Brick {
        // The wall's own mortar: the brick texture at a spot of its
        // mortar, in the wall's colour.
        let bricks = &outside.bricks;
        let mut mortar = Mesh::default();
        box_along(&mut mortar, on, x, y, z, Paint::Spot(bricks.mortar));
        return mortar.block(
            name,
            (bricks.material, bricks.color, bricks.variant.clone()),
        );
    }
    let frame = Frame {
        origin: on.start,
        x: on.d,
        z: -on.out,
    };
    frame.block(
        name,
        x,
        y,
        (-(on.face + z.1), -(on.face + z.0)),
        &part(Material::Concrete, MORTAR, 0.0),
    )
}

/// The head and sill outside `opening` (its hole `hole`, on the wall at
/// `index`, the building's outside `out_side` of its middle line: `-n`).
pub(super) fn surround_blocks(
    plan: &Plan,
    index: usize,
    opening: &Opening,
    hole: &Hole,
    out_side: Vec2,
) -> Vec<Block> {
    let surround = hole.surround;
    if surround.head == Head::None && matches!(surround.sill, Sill::None | Sill::Ledge) {
        return Vec::new();
    }
    let wall = &plan.walls[index];
    let on = OnWall {
        start: wall.start,
        d: wall.direction(),
        out: out_side,
        face: wall.thickness / 2.0,
    };
    let outside = outside(plan, index);
    let bricks = &outside.bricks;
    let brick_look = (bricks.material, bricks.color, bricks.variant.clone());
    let stone_look = (Material::Concrete, STONE, None);
    // The joints between bricks: the wall's own mortar on a brick wall
    // (as `bed`'s), else cast mortar.
    let (joint_paint, joint_look) = if outside.kind == Kind::Brick {
        (Paint::Spot(bricks.mortar), brick_look.clone())
    } else {
        (Paint::Planar, (Material::Concrete, MORTAR, None))
    };
    let mut out = Vec::new();
    let (from, to, foot) = head_foot(opening, hole);
    let middle = (hole.from + hole.to) / 2.0;
    let band = |k: usize| surround.bands[k];
    match surround.head {
        Head::Soldier => {
            if let Some(b) = band(0) {
                let mut units = Mesh::default();
                let joint = bricks.joint();
                let count = ((b.to - b.from) / bricks.course).round().max(1.0) as usize;
                let pitch = (b.to - b.from) / count as f32;
                for k in 0..count {
                    let x0 = b.from + pitch * k as f32 + joint / 2.0;
                    let paint = Paint::Brick {
                        rect: bricks.face(k),
                        upright: true,
                    };
                    box_along(
                        &mut units,
                        &on,
                        (x0, x0 + pitch - joint),
                        (b.low + joint / 2.0, b.high - joint / 2.0),
                        (outside.back, outside.front),
                        paint,
                    );
                }
                out.extend(units.block("SoldierCourse", brick_look.clone()));
                out.extend(bed(&on, &outside, b, "HeadMortar"));
            }
        }
        Head::FlatArch => {
            if let Some(b) = band(0) {
                out.extend(flat_arch(&on, &outside, (from, to), b, brick_look.clone()));
                out.extend(bed(&on, &outside, b, "HeadMortar"));
            }
        }
        Head::Lintel | Head::Keystone => {
            if let Some(b) = band(0) {
                let front = outside.front + STONE_PROUD;
                let mut stone = Mesh::default();
                // Its front edges worn a little.
                worn_slab(
                    &mut stone,
                    &on,
                    &[
                        Vec2::new(b.from, b.low),
                        Vec2::new(b.to, b.low),
                        Vec2::new(b.to, b.high),
                        Vec2::new(b.from, b.high),
                    ],
                    (outside.back, front),
                    WORN,
                );
                out.extend(stone.block("Lintel", stone_look.clone()));
                out.extend(bed(&on, &outside, b, "HeadMortar"));
                if surround.head == Head::Keystone {
                    let mut key = Mesh::default();
                    // A wedge, wider at its top, from the lintel's foot up
                    // past its top, standing out past its face.
                    let top = b.high + KEY_RISE;
                    let outline = [
                        Vec2::new(middle - KEY.0 / 2.0, b.low),
                        Vec2::new(middle + KEY.0 / 2.0, b.low),
                        Vec2::new(middle + KEY.1 / 2.0, top),
                        Vec2::new(middle - KEY.1 / 2.0, top),
                    ];
                    worn_slab(
                        &mut key,
                        &on,
                        &outline,
                        (outside.back, front + KEY_PROUD),
                        WORN,
                    );
                    out.extend(key.block("Keystone", stone_look.clone()));
                    // Mortar beside its top, where it rises over the lintel.
                    if let Some(k) = band(1) {
                        out.extend(bed(&on, &outside, k, "HeadMortar"));
                    }
                }
            }
        }
        Head::Crown | Head::Pediment | Head::Cap => {
            let trim = trim_look(&plan.settings, Material::Wood);
            if let Some(size) = surround.head.trimmed() {
                out.extend(crown(
                    &on,
                    outside.front.max(0.0),
                    (from - size.past, to + size.past),
                    foot,
                    size,
                    &trim,
                ));
            }
        }
        Head::Auto | Head::None => {}
    }
    match surround.sill {
        Sill::Stone => {
            if let Some(b) = band(2) {
                let front = outside.front + SILL_OUT;
                let drop = (front - outside.front.min(0.0)) * SILL_FALL;
                let face = outside.front.min(0.0);
                let top = |z: f32| b.high - (z - face).max(0.0) * SILL_FALL;
                let (throat, wide, deep) = (front - DRIP.0, front - DRIP.0 - DRIP.1, DRIP.2);
                let mut stone = Mesh::default();
                // Sloping out from under the frame, its nose's edges worn,
                // and under the nose the drip. Each loft is convex, so it's
                // three: the nose, the stone over the drip, and the rest.
                worn_along(
                    &mut stone,
                    &on,
                    (b.from, b.to),
                    &[
                        (throat, b.low),
                        (front - WORN, b.low),
                        (front, b.low + WORN),
                        (front, b.high - drop - WORN),
                        (front - WORN, b.high - drop + WORN * SILL_FALL),
                        (throat, top(throat)),
                    ],
                    (front, WORN),
                );
                worn_along(
                    &mut stone,
                    &on,
                    (b.from, b.to),
                    &[
                        (wide, b.low + deep),
                        (throat, b.low + deep),
                        (throat, top(throat)),
                        (wide, top(wide)),
                    ],
                    (f32::MAX, WORN),
                );
                worn_along(
                    &mut stone,
                    &on,
                    (b.from, b.to),
                    &[
                        (outside.back, b.low),
                        (wide, b.low),
                        (wide, top(wide)),
                        (face, b.high),
                        (outside.back, b.high),
                    ],
                    (f32::MAX, WORN),
                );
                out.extend(stone.block("StoneSill", stone_look.clone()));
                out.extend(bed(&on, &outside, b, "SillMortar"));
            }
        }
        Sill::Brick => {
            if let Some(b) = band(2) {
                let joint = bricks.joint();
                let front = outside.front + BRICK_SILL_OUT;
                let wall_top = b.high;
                let fall = |z: f32| (z - outside.front.min(0.0)).max(0.0) * SILL_FALL;
                let count = ((b.to - b.from) / bricks.course).round().max(1.0) as usize;
                let pitch = (b.to - b.from) / count as f32;
                let mut units = Mesh::default();
                for k in 0..count {
                    let x0 = b.from + pitch * k as f32 + joint / 2.0;
                    let paint = Paint::Brick {
                        rect: bricks.face(k + 11),
                        upright: true,
                    };
                    prism_along(
                        &mut units,
                        &on,
                        (x0, x0 + pitch - joint),
                        &[
                            (outside.back, b.low),
                            (front, b.low),
                            (front, wall_top - fall(front) - joint / 2.0),
                            (outside.front.min(0.0), wall_top - joint / 2.0),
                            (outside.back, wall_top - joint / 2.0),
                        ],
                        paint,
                    );
                }
                let mut joints = Mesh::default();
                let recess = front - RAKED;
                prism_along(
                    &mut joints,
                    &on,
                    (b.from, b.to),
                    &[
                        (outside.back, b.low),
                        (recess, b.low),
                        (recess, wall_top - fall(recess) - joint),
                        (outside.front.min(0.0), wall_top - joint),
                        (outside.back, wall_top - joint),
                    ],
                    joint_paint,
                );
                out.extend(units.block("BrickSill", brick_look.clone()));
                out.extend(joints.block("SillJoints", joint_look.clone()));
                out.extend(bed(&on, &outside, b, "SillMortar"));
            }
        }
        Sill::Auto | Sill::Ledge | Sill::None => {}
    }
    out
}

/// `outline` turned anticlockwise (along, up), if it isn't.
fn anticlockwise(mut outline: Vec<Vec2>) -> Vec<Vec2> {
    let area: f32 = (0..outline.len())
        .map(|i| outline[i].perp_dot(outline[(i + 1) % outline.len()]))
        .sum();
    if area < 0.0 {
        outline.reverse();
    }
    outline
}

/// A gauged flat arch over `from` to `to` in band `b`: an odd number of
/// bricks fanning from a point under its middle, its ends leaning out by
/// [`FLAT_ARCH_SKEW`], with the wall's bricks cut to its leaning ends.
fn flat_arch(
    on: &OnWall,
    outside: &Outside,
    (from, to): (f32, f32),
    b: Band,
    look: (Material, Color3, Option<String>),
) -> Vec<Block> {
    let bricks = &outside.bricks;
    let tall = b.high - b.low;
    let middle = (from + to) / 2.0;
    let half = (to - from) / 2.0;
    // Where the bricks' joints meet, under the middle.
    let depth = half / FLAT_ARCH_SKEW;
    let mut count = ((to - from) / bricks.course).round().max(3.0) as usize;
    if count.is_multiple_of(2) {
        count += 1;
    }
    let pitch = (to - from) / count as f32;
    let top_x = |x: f32| middle + (x - middle) * (depth + tall) / depth;
    let mut units = Mesh::default();
    for k in 0..count {
        let (x0, x1) = (from + pitch * k as f32, from + pitch * (k + 1) as f32);
        let g = GAUGED_JOINT / 2.0;
        let outline = vec![
            Vec2::new(x0 + g, b.low + g),
            Vec2::new(x1 - g, b.low + g),
            Vec2::new(top_x(x1) - g, b.high - g),
            Vec2::new(top_x(x0) + g, b.high - g),
        ];
        prism_out(
            &mut units,
            on,
            &outline,
            (outside.back, outside.front),
            Paint::Brick {
                rect: bricks.face(k + 5),
                upright: true,
            },
        );
    }
    // Rubbed bricks: a little brighter than the wall's.
    let (material, color, variant) = look;
    let bright = Color3::new((color.r * 1.1).min(1.0), (color.g * 1.05).min(1.0), color.b);
    let mut out = Vec::new();
    out.extend(units.block("FlatArch", (material, bright, variant.clone())));
    // The wall's bricks cut to its ends: a triangle each side, in the
    // wall's own brick.
    let mut cut = Mesh::default();
    for (x, sign) in [(from, -1.0f32), (to, 1.0)] {
        let lean = top_x(x);
        let outline = vec![
            Vec2::new(x + sign * 0.0, b.low),
            Vec2::new(lean, b.high),
            Vec2::new(lean, b.low),
        ];
        let outline: Vec<Vec2> = if sign < 0.0 {
            vec![outline[2], outline[0], outline[1]]
        } else {
            outline
        };
        prism_out(
            &mut cut,
            on,
            &anticlockwise(outline),
            (outside.back, outside.front - 0.002),
            Paint::Planar,
        );
    }
    out.extend(cut.block("ArchCut", (material, color, variant)));
    out
}

/// A crown over an opening on the wall's face (`face` out of the wall),
/// from `x.0` to `x.1`, its foot at `foot`: a frieze board under a
/// cornice, `size` big, and with its pediment a low triangle over that.
fn crown(
    on: &OnWall,
    face: f32,
    x: (f32, f32),
    foot: f32,
    size: Trimmed,
    trim: &Look,
) -> Vec<Block> {
    let pediment = size.pediment;
    let Look::Part {
        material,
        color,
        variant,
        ..
    } = trim
    else {
        return Vec::new();
    };
    let look = (*material, *color, variant.clone());
    let mut mesh = Mesh::default();
    let frieze_front = face + size.frieze.1;
    box_along(
        &mut mesh,
        &on.clone(),
        x,
        (foot, foot + size.frieze.0),
        (face - 0.005, frieze_front),
        Paint::Planar,
    );
    let top = foot + size.frieze.0;
    // The cornice reaches past the frieze's ends as far as it stands out,
    // its ends closed like a return.
    let reach = CORNICE[1][1].0 * size.cornice;
    let span = (x.0 - reach, x.1 + reach);
    for piece in CORNICE {
        let section: Vec<(f32, f32)> = piece
            .iter()
            .map(|&(o, u)| {
                (
                    frieze_front - 0.005 + o * size.cornice,
                    top + u * size.cornice,
                )
            })
            .collect();
        prism_along(&mut mesh, on, span, &section, Paint::Planar);
    }
    let mut out = Vec::new();
    if pediment {
        // A triangle over the cornice, its raking cornice along both
        // slopes: each slope a prism mitred plumb at the peak.
        let base = top + cornice_tall() * size.cornice;
        let half = (span.1 - span.0) / 2.0;
        let middle = (span.0 + span.1) / 2.0;
        let rise = half * PEDIMENT_PITCH.to_radians().tan();
        let mut gable = Mesh::default();
        prism_out(
            &mut gable,
            on,
            &[
                Vec2::new(span.0 + 0.1, base),
                Vec2::new(span.1 - 0.1, base),
                Vec2::new(middle, base + rise - 0.1),
            ],
            (face - 0.005, frieze_front),
            Paint::Planar,
        );
        // The raking moulding, square to its slope.
        let thick = 0.16;
        let (sin, cos) = PEDIMENT_PITCH.to_radians().sin_cos();
        let lift = thick / cos;
        for side in [-1.0f32, 1.0] {
            let foot_x = middle + side * half;
            let outline = vec![
                Vec2::new(foot_x, base - 0.02),
                Vec2::new(middle, base + rise - 0.02),
                Vec2::new(middle, base + rise + lift),
                Vec2::new(foot_x + side * thick * sin, base + lift),
            ];
            let _ = cos;
            prism_out(
                &mut gable,
                on,
                &anticlockwise(outline),
                (face - 0.005, frieze_front + reach),
                Paint::Planar,
            );
        }
        out.extend(gable.block("Pediment", look.clone()));
    }
    out.extend(mesh.block("Crown", look));
    out
}
