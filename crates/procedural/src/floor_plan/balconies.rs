//! Balconies standing out from an outside wall of a floor (a PlanBalcony,
//! building gap list group 8): a cantilevered slab, a deck hung on
//! brackets, or a Juliet rail across a door. Railed round with the railing
//! kit's styles (`railings::railing_along`), so its rail is a stair's or a
//! porch's.

use super::railings::{INSET, RailingLook, Style, railing_along};
use super::*;

/// What a balcony is (`PlanBalconyKind`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BalconyKind {
    /// A concrete slab out from the floor, its edge thin.
    #[default]
    Slab,
    /// A deck hung off the wall on steel brackets under it.
    Brackets,
    /// No floor: a rail across the wall's opening, a little out from it.
    Juliet,
}

impl BalconyKind {
    pub const ALL: [BalconyKind; 3] = [
        BalconyKind::Slab,
        BalconyKind::Brackets,
        BalconyKind::Juliet,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BalconyKind::Slab => "Slab",
            BalconyKind::Brackets => "Brackets",
            BalconyKind::Juliet => "Juliet",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> BalconyKind {
        match value {
            Some(Value::EnumItem(item)) => BalconyKind::ALL
                .into_iter()
                .find(|kind| kind.name() == item.item)
                .unwrap_or_default(),
            _ => BalconyKind::default(),
        }
    }
}

/// How a bracketed balcony's brackets are made (`PlanBalconyBrackets`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BalconyBrackets {
    /// Welded triangles of square steel tube.
    #[default]
    Welded,
    /// Wrought iron scrolls: a curved brace from the leg's foot out under
    /// the arm, curled at its tip, and a little volute inside.
    Scroll,
}

impl BalconyBrackets {
    pub const ALL: [BalconyBrackets; 2] = [BalconyBrackets::Welded, BalconyBrackets::Scroll];

    pub fn name(self) -> &'static str {
        match self {
            BalconyBrackets::Welded => "Welded",
            BalconyBrackets::Scroll => "Scroll",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> BalconyBrackets {
        match value {
            Some(Value::EnumItem(item)) => BalconyBrackets::ALL
                .into_iter()
                .find(|kind| kind.name() == item.item)
                .unwrap_or_default(),
            _ => BalconyBrackets::default(),
        }
    }
}

/// A balcony on a wall of the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Balcony {
    pub id: InstanceId,
    pub wall: Option<InstanceId>,
    pub kind: BalconyKind,
    /// A bracketed deck's brackets.
    pub brackets: BalconyBrackets,
    /// Its middle along its wall.
    pub offset: f32,
    /// Along the wall, and out from its face.
    pub width: f32,
    pub depth: f32,
    pub railing: Style,
    pub railing_height: f32,
    pub material: Material,
    pub variant: Option<String>,
    pub color: Color3,
    /// Its railing's and brackets' metal, when the style is metal.
    pub metal_color: Color3,
    pub flip: bool,
}

/// Units: a slab's thickness (12 cm: a thin cantilevered edge) and how far
/// its top steps down from the floor inside (35 mm, to keep rain out).
const SLAB: f32 = 0.35;
const STEP_DOWN: f32 = 0.1;
/// A bracketed deck's steel frame: a channel round its edge and joists
/// under its boards, how deep and thick (7 cm by 8 mm), and the most
/// between joists (55 cm).
const FRAME: f32 = 0.2;
const FRAME_THICK: f32 = 0.025;
const JOISTS_APART: f32 = 1.6;
/// Its boards on the frame: thick, wide and the gap between (28 by 140
/// mm, 6 mm apart), running along the wall.
const BOARD: f32 = 0.08;
const BOARD_WIDE: f32 = 0.4;
const BOARD_GAP: f32 = 0.017;
/// A deck's wood boards when its Material isn't wood or metal: a
/// weathered hardwood.
const DECK_WOOD: Color3 = Color3 {
    r: 0.47,
    g: 0.33,
    b: 0.22,
};
/// A Juliet rail's line out from the wall's face when no opening is
/// behind it (14 cm), and how far into an opening's reveal it stands
/// when one is (9 cm, clear of its posts' plates).
const JULIET_OUT: f32 = 0.4;
const JULIET_IN: f32 = 0.25;
/// Units thick: a balcony railing's unseen guard.
const GUARD: f32 = 0.1;
/// A bracket's square steel tube (35 mm) and the most between brackets.
const STEEL: f32 = 0.1;
const BRACKETS_APART: f32 = 5.0;
/// A bracket's plate on the wall, thick.
const PLATE: f32 = 0.03;
/// The drip groove under a slab's edge: in from the edge, and its size.
const DRIP_IN: f32 = 0.1;
const DRIP: f32 = 0.03;
/// A glass railing (`Style::Glass`): slim round posts (42 mm across) at
/// most 1.2 m apart, a round handrail on them, and 10 mm panes held off
/// the posts by clamps, from a hair over the floor to under the rail.
const GLASS_POST: f32 = 2.1; // cm radius
const GLASS_BAY: f32 = 3.4;
const GLASS_THICK: f32 = 0.03;
const CLAMP: (f32, f32, f32) = (0.13, 0.16, 0.09);
const STAINLESS: Color3 = Color3 {
    r: 0.72,
    g: 0.73,
    b: 0.74,
};

/// Where a balcony is on its plan: its wall's index, its middle on the
/// wall's outside face, along the wall and out, and its width there.
pub struct Placed {
    pub index: usize,
    pub origin: Vec2,
    pub x: Vec2,
    pub y: Vec2,
    pub width: f32,
}

impl Placed {
    /// A point `p` (across, out) on the plan.
    pub fn at(&self, p: Vec2) -> Vec2 {
        self.origin + self.x * p.x + self.y * p.y
    }

    fn point(&self, p: Vec2, y: f32) -> Vec3 {
        let q = self.at(p);
        Vec3::new(q.x, y, q.y)
    }
}

/// Why a balcony can't go where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BalconyMisfit {
    NoWall,
    /// Its wall has rooms both sides (or none).
    NotOutside,
    TooWide {
        width: f32,
        room: f32,
    },
}

/// Where `balcony` stands on `plan`, its width kept inside its wall.
pub fn place_balcony(
    plan: &Plan,
    layout: &Layout,
    balcony: &Balcony,
) -> Result<Placed, BalconyMisfit> {
    let index = balcony
        .wall
        .and_then(|wall| plan.wall_index(wall))
        .ok_or(BalconyMisfit::NoWall)?;
    let host = &plan.walls[index];
    let length = host.length();
    let room = (length - 2.0 * host.thickness).max(0.0);
    let width = balcony.width.min(room);
    if width < balcony.width - 0.02 {
        return Err(BalconyMisfit::TooWide {
            width: balcony.width,
            room,
        });
    }
    let half = width / 2.0 + host.thickness;
    let middle = if length > 2.0 * half {
        balcony.offset.clamp(half, length - half)
    } else {
        length / 2.0
    };
    let d = host.direction();
    let at = host.start + d * middle;
    let reach = d.perp() * (host.thickness / 2.0 + 0.25);
    let spaces = layout.spaces(plan);
    let closed = |point: Vec2| spaces.iter().any(|space| inside(space, point));
    let (plus, minus) = (closed(at + reach), closed(at - reach));
    if plus == minus {
        return Err(BalconyMisfit::NotOutside);
    }
    let out = if plus { -d.perp() } else { d.perp() } * if balcony.flip { -1.0 } else { 1.0 };
    let face = host.thickness / 2.0 + cladding::outside_reach(plan, index);
    Ok(Placed {
        index,
        origin: at + out * face,
        x: d,
        y: out,
        width,
    })
}

/// What's wrong with where `balcony` is, if anything.
pub fn balcony_misfit(plan: &Plan, layout: &Layout, balcony: &Balcony) -> Option<BalconyMisfit> {
    place_balcony(plan, layout, balcony).err()
}

/// The parts of `balcony`.
pub fn balcony_blocks(plan: &Plan, layout: &Layout, balcony: &Balcony) -> Vec<Block> {
    let Ok(placed) = place_balcony(plan, layout, balcony) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let (w, depth) = (placed.width / 2.0, balcony.depth.max(0.5));
    let look = part(balcony.material, balcony.color, 0.0).with_variant(balcony.variant.as_deref());
    let steel = part(Material::Metal, balcony.metal_color, 0.0);
    let ring = |a: Vec2, b: Vec2| {
        let mut ring: Vec<Vec2> = [a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)]
            .into_iter()
            .map(|p| placed.at(p))
            .collect();
        if area(&ring) < 0.0 {
            ring.reverse();
        }
        ring
    };
    // A box from `a` to `b` (across, out) on the plan, `low` to `high` up.
    let slab = |name: &'static str, a: Vec2, b: Vec2, (low, high): (f32, f32), look: &Look| {
        let (p, q) = (placed.point(a, low), placed.point(b, high));
        let middle = (p + q) / 2.0;
        bays::oriented(
            name,
            middle,
            (Vec3::new(placed.x.x, 0.0, placed.x.y), Vec3::Y),
            Vec3::new((b.x - a.x).abs(), high - low, (b.y - a.y).abs()),
            look,
        )
    };
    let floor = -STEP_DOWN;
    match balcony.kind {
        BalconyKind::Slab => {
            out.extend(stairs::holed_slab(
                "BalconySlab",
                &ring(Vec2::new(-w, 0.0), Vec2::new(w, depth)),
                (floor - SLAB, SLAB),
                &[],
                &look,
            ));
            // A drip groove under its three open edges: a shaded strip
            // just under the slab, in from its edge.
            let c = balcony.color;
            let groove = part(
                Material::Concrete,
                Color3::new(c.r * 0.8, c.g * 0.8, c.b * 0.8),
                0.0,
            );
            let low = floor - SLAB - 0.006;
            for (a, b) in [
                (
                    Vec2::new(-w + DRIP_IN, 0.0),
                    Vec2::new(-w + DRIP_IN + DRIP, depth - DRIP_IN),
                ),
                (
                    Vec2::new(-w + DRIP_IN, depth - DRIP_IN - DRIP),
                    Vec2::new(w - DRIP_IN, depth - DRIP_IN),
                ),
                (
                    Vec2::new(w - DRIP_IN - DRIP, 0.0),
                    Vec2::new(w - DRIP_IN, depth - DRIP_IN),
                ),
            ] {
                out.push(slab("BalconyDrip", a, b, (low, low + 0.004), &groove));
            }
        }
        BalconyKind::Brackets => {
            deck(&mut out, balcony, (w, depth), floor, &steel, &slab);
            let top = floor - BOARD - FRAME;
            match balcony.brackets {
                BalconyBrackets::Welded => brackets(&mut out, &placed, (w, depth), top, &steel),
                BalconyBrackets::Scroll => {
                    scroll_brackets(&mut out, &placed, (w, depth), top, &steel)
                }
            }
        }
        BalconyKind::Juliet => {}
    }
    // Its railing, in from its edges, round its open sides (across, for
    // a Juliet).
    let mut rail = RailingLook::new(balcony.railing_height, Material::Metal, balcony.metal_color);
    rail.style = balcony.railing;
    if matches!(
        balcony.railing,
        Style::Porch | Style::Turned | Style::Modern
    ) {
        rail.material = balcony.material;
        rail.color = balcony.color;
        rail.variant = balcony.variant.clone();
    }
    let path: Vec<Vec3> = match balcony.kind {
        // Fixed into the reveal of the opening behind it, if there is one
        // (its posts against the jambs); else standing a little out from
        // the wall, its ends returned into it.
        BalconyKind::Juliet => match reveal(plan, &placed) {
            Some((from, to)) => [
                Vec2::new(from + INSET, -JULIET_IN),
                Vec2::new(to - INSET, -JULIET_IN),
            ]
            .into_iter()
            .map(|p| placed.point(p, 0.0))
            .collect(),
            None => [
                Vec2::new(-w + INSET, INSET),
                Vec2::new(-w + INSET, JULIET_OUT + INSET),
                Vec2::new(w - INSET, JULIET_OUT + INSET),
                Vec2::new(w - INSET, INSET),
            ]
            .into_iter()
            .map(|p| placed.point(p, 0.0))
            .collect(),
        },
        _ => [
            Vec2::new(-w + INSET, INSET),
            Vec2::new(-w + INSET, depth - INSET),
            Vec2::new(w - INSET, depth - INSET),
            Vec2::new(w - INSET, INSET),
        ]
        .into_iter()
        .map(|p| placed.point(p, floor))
        .collect(),
    };
    // The railing kit lays its own unseen guards (`railings`' `RailGuard`);
    // a balcony's glass railing, built here, gets them here.
    if balcony.railing == Style::Glass {
        glass_railing(&mut out, &placed, &path, balcony);
        guards(&mut out, &path, balcony.railing_height);
    } else {
        out.extend(railing_along(&path, &rail));
    }
    out
}

/// Unseen guards a railing's height along `path`'s sides, that a glass
/// railing is walked into: its rails are swept round the balcony's
/// corners, and a MeshPart collides as its model's hull, so they'd floor
/// the balcony over at the bottom rail and roof it at the top (the
/// railing's own parts don't collide, `lib.rs`). Named `RailGuard`, as the
/// railing kit's guards are (which the kit's railings get from it), so
/// they're treated alike: solid to people only.
fn guards(out: &mut Vec<Block>, path: &[Vec3], height: f32) {
    let unseen = part(Material::SmoothPlastic, Color3::new(1.0, 1.0, 1.0), 1.0);
    for pair in path.windows(2) {
        let up = Vec3::Y * height / 2.0;
        out.extend(super::railings::beam(
            "RailGuard",
            pair[0] + up,
            pair[1] + up,
            (GUARD, height),
            &unseen,
        ));
    }
}

/// The across-the-wall span (from, to) of the opening behind a balcony's
/// middle, if one is.
fn reveal(plan: &Plan, placed: &Placed) -> Option<(f32, f32)> {
    let wall = &plan.walls[placed.index];
    let middle = (placed.origin - wall.start).dot(wall.direction());
    let sign = placed.x.dot(wall.direction()).signum();
    plan.holes(placed.index)
        .into_iter()
        .find(|hole| hole.from <= middle && middle <= hole.to)
        .map(|hole| {
            let (a, b) = ((hole.from - middle) * sign, (hole.to - middle) * sign);
            (a.min(b), a.max(b))
        })
}

/// Builds one slab block: its name, a corner, the opposite corner, its
/// bottom and top heights, and its look.
type SlabMaker<'a> = dyn Fn(&'static str, Vec2, Vec2, (f32, f32), &Look) -> Block + 'a;

/// A bracketed balcony's deck: a steel channel round its edge and joists
/// out from the wall under boards along it, their tops the floor.
fn deck(
    out: &mut Vec<Block>,
    balcony: &Balcony,
    (w, depth): (f32, f32),
    floor: f32,
    steel: &Look,
    slab: &SlabMaker<'_>,
) {
    let boards = match balcony.material {
        Material::Wood | Material::WoodPlanks => {
            part(balcony.material, balcony.color, 0.0).with_variant(balcony.variant.as_deref())
        }
        Material::Metal => part(Material::Metal, balcony.metal_color, 0.0),
        _ => part(Material::Wood, DECK_WOOD, 0.0),
    };
    let under = floor - BOARD;
    let frame = (under - FRAME, under);
    let t = FRAME_THICK;
    // The channel round its three open edges, and a ledger on the wall.
    for (a, b) in [
        (Vec2::new(-w, depth - t), Vec2::new(w, depth)),
        (Vec2::new(-w, 0.0), Vec2::new(-w + t, depth - t)),
        (Vec2::new(w - t, 0.0), Vec2::new(w, depth - t)),
        (Vec2::new(-w + t, 0.0), Vec2::new(w - t, t)),
    ] {
        out.push(slab("BalconyFrame", a, b, frame, steel));
    }
    let bays = ((2.0 * w / JOISTS_APART).ceil() as usize).max(1);
    for k in 1..bays {
        let x = -w + 2.0 * w * k as f32 / bays as f32;
        out.push(slab(
            "BalconyFrame",
            Vec2::new(x - t, t),
            Vec2::new(x + t, depth - t),
            frame,
            steel,
        ));
    }
    // Boards from the wall out, the last trimmed to the edge, each a
    // touch lighter or darker than the next.
    let mut y = 0.01;
    let mut k = 0;
    while y < depth - 0.05 {
        let to = (y + BOARD_WIDE).min(depth);
        let mut tone = boards.clone();
        if let Look::Part { color, .. } = &mut tone {
            let f = [1.0, 0.94, 1.05, 0.97, 1.02][k % 5];
            *color = Color3::new(color.r * f, color.g * f, color.b * f);
        }
        out.push(slab(
            "BalconyBoard",
            Vec2::new(-w, y),
            Vec2::new(w, to),
            (under, floor),
            &tone,
        ));
        y = to + BOARD_GAP;
        k += 1;
    }
}

/// A bracketed deck's brackets: welded triangles of square tube, an arm
/// under the frame out from the wall, a leg down the wall on a plate, and
/// a strut between them, short and shallow as a balcony's are.
fn brackets(out: &mut Vec<Block>, placed: &Placed, (w, depth): (f32, f32), top: f32, steel: &Look) {
    let count = ((2.0 * w / BRACKETS_APART).ceil() as usize + 1).max(2);
    let (from, to) = (-w + 0.4, w - 0.4);
    let arm = depth * 0.85;
    let drop = (depth * 0.35).clamp(0.6, 1.4);
    let side = Vec3::new(placed.x.x, 0.0, placed.x.y);
    let bar = |out: &mut Vec<Block>, a: Vec3, b: Vec3| {
        let along = (b - a).normalize_or_zero();
        let up = side.cross(along).normalize_or_zero();
        out.push(bays::oriented(
            "BalconyBracket",
            (a + b) / 2.0,
            (along, up),
            Vec3::new(a.distance(b), STEEL, STEEL),
            steel,
        ));
    };
    let s = STEEL / 2.0;
    for k in 0..count {
        let x = from + (to - from) * k as f32 / (count - 1) as f32;
        let at = |out_by: f32, y: f32| placed.point(Vec2::new(x, out_by), y);
        // Arm, leg, then the strut from the leg's foot to under the arm,
        // each running into the others' middles where they're welded.
        bar(out, at(PLATE, top - s), at(arm, top - s));
        bar(out, at(PLATE + s, top), at(PLATE + s, top - drop));
        bar(
            out,
            at(PLATE + s, top - drop + s),
            at(arm * 0.7, top - STEEL),
        );
        out.push(bays::oriented(
            "BalconyBracket",
            at(PLATE / 2.0 + 0.002, top - drop / 2.0),
            (side, Vec3::Y),
            Vec3::new(STEEL * 2.0, drop + STEEL, PLATE),
            steel,
        ));
    }
}

/// Cm: a scroll bracket's round bar (25 mm).
const SCROLL_BAR: f32 = 1.25;

/// A bracketed deck's brackets as wrought iron scrolls: an arm under the
/// frame out from the wall and a leg down it on a plate, joined by a
/// scroll from the leg's foot bowing in to run out under the arm, its end
/// curled up and back into it near the tip, and a little volute off the
/// leg inside.
fn scroll_brackets(
    out: &mut Vec<Block>,
    placed: &Placed,
    (w, depth): (f32, f32),
    top: f32,
    steel: &Look,
) {
    use fixture_shapes::{CM, Face, Piece, tube};
    use glam::{DQuat, DVec2, DVec3};
    let count = ((2.0 * w / BRACKETS_APART).ceil() as usize + 1).max(2);
    let (from, to) = (-w + 0.4, w - 0.4);
    let arm = f64::from(depth * 0.85);
    let drop = f64::from((depth * 0.4).clamp(0.7, 1.5));
    let bar = f64::from(SCROLL_BAR * CM);
    let face = Face {
        origin: placed.origin,
        x: -placed.y.perp(),
        out: placed.y,
    };
    let piece = Piece {
        face,
        u: 0.0,
        y: 0.0,
    };
    let local = |p: Vec3| {
        let q = Vec2::new(p.x, p.z) - face.origin;
        DVec3::new(
            f64::from(q.dot(face.x) / CM),
            f64::from(p.y / CM),
            f64::from(q.dot(face.out) / CM),
        )
    };
    // A curl continuing from `end`, setting off along `heading` and
    // turning left (anticlockwise, out from the wall and up) or right, its
    // radius closing from `r` to a quarter of it over `turns`.
    let curl = |end: DVec2, heading: DVec2, r: f64, turns: f64, left: bool| {
        let n = if left {
            heading.perp()
        } else {
            -heading.perp()
        };
        let centre = end + n * r;
        let start = (end - centre).to_angle();
        let sign = if left { 1.0 } else { -1.0 };
        let steps = (turns * 28.0).ceil() as usize;
        (1..=steps)
            .map(|i| {
                let t = i as f64 / steps as f64;
                let a = start + sign * t * turns * std::f64::consts::TAU;
                centre + DVec2::from_angle(a) * r * (1.0 - 0.75 * t)
            })
            .collect::<Vec<_>>()
    };
    for k in 0..count {
        let x = from + (to - from) * k as f32 / (count - 1) as f32;
        // (out from the leg's middle, up from the arm's) to the plan: the
        // leg against the plate.
        let at = |p: DVec2| {
            local(placed.point(
                Vec2::new(x, PLATE + (bar + p.x) as f32),
                top - SCROLL_BAR * CM + p.y as f32,
            ))
        };
        let solid = |out: &mut Vec<Block>, points: &[DVec2]| {
            let path: Vec<DVec3> = points.iter().map(|&p| at(p)).collect();
            if let Some(body) = tube(SCROLL_BAR, &path, 0.0, false) {
                out.extend(piece.solid("BalconyBracket", body, DQuat::IDENTITY, steel));
            }
        };
        // The arm under the frame and the leg down the wall.
        solid(out, &[DVec2::new(0.0, 0.0), DVec2::new(arm, 0.0)]);
        solid(out, &[DVec2::new(0.0, bar), DVec2::new(0.0, -drop)]);
        // The scroll: from the leg's foot, rising steeply, it bows in
        // towards the corner and runs out flat under the arm into a curl
        // up and back near its tip (the curl's top touching the arm, where
        // it's welded).
        let r = (arm.min(drop) * 0.16).max(2.0 * bar);
        let tip = DVec2::new(arm * 0.92 - r, -2.0 * r);
        let foot = DVec2::new(bar, -drop);
        let (along, up) = (tip.x - foot.x, tip.y - foot.y);
        let bend = [
            foot,
            foot + DVec2::new(0.2 * along, 0.65 * up),
            tip - DVec2::new(0.5 * along, 0.0),
            tip,
        ];
        let mut scroll: Vec<DVec2> = (0..=24)
            .map(|i| {
                let t = f64::from(i) / 24.0;
                let u = 1.0 - t;
                bend[0] * u * u * u
                    + bend[1] * 3.0 * u * u * t
                    + bend[2] * 3.0 * u * t * t
                    + bend[3] * t * t * t
            })
            .collect();
        scroll.extend(curl(tip, DVec2::X, r, 1.25, true));
        solid(out, &scroll);
        // A little volute inside, its outer end on the leg, curling up
        // and in round a centre out from it (so it never crosses back
        // through the leg).
        let v = r * 0.9;
        let centre = DVec2::new(v + bar, -drop * 0.5);
        let volute: Vec<DVec2> = (0..=40)
            .map(|i| {
                let t = f64::from(i) / 40.0;
                let a = std::f64::consts::PI - t * 1.5 * std::f64::consts::TAU;
                centre + DVec2::from_angle(a) * (v + bar) * (1.0 - 0.7 * t)
            })
            .collect();
        solid(out, &volute);
        // The plate on the wall the leg is bolted through.
        let s = STEEL / 2.0;
        let side = Vec3::new(placed.x.x, 0.0, placed.x.y);
        out.push(bays::oriented(
            "BalconyBracket",
            placed.point(Vec2::new(x, PLATE / 2.0 + 0.002), top - drop as f32 / 2.0),
            (side, Vec3::Y),
            Vec3::new(STEEL * 2.0, drop as f32 + s, PLATE),
            steel,
        ));
    }
}

/// A glass railing along `path` (on the plan, the floor under each point):
/// slim round posts at its corners and at most `GLASS_BAY` apart, a round
/// handrail over them, and a pane in each bay held off the posts by
/// clamps.
fn glass_railing(out: &mut Vec<Block>, placed: &Placed, path: &[Vec3], balcony: &Balcony) {
    use fixture_shapes::{CM, Face, Piece, tube};
    use glam::{DQuat, DVec3};
    // Stainless, as glass railings' fittings are, whatever the paint of
    // the balcony's other metal.
    let metal = part(Material::Metal, STAINLESS, 0.0);
    let glass = part(Material::Glass, Color3::new(0.82, 0.9, 0.88), 0.45);
    let height = balcony.railing_height;
    let radius = GLASS_POST * CM;
    // A piece's frame on the plan: x along the wall, out its out.
    let face = Face {
        origin: placed.origin,
        x: -placed.y.perp(),
        out: placed.y,
    };
    let piece = Piece {
        face,
        u: 0.0,
        y: 0.0,
    };
    let local = |p: Vec3| {
        let q = Vec2::new(p.x, p.z) - face.origin;
        DVec3::new(
            f64::from(q.dot(face.x) / CM),
            f64::from(p.y / CM),
            f64::from(q.dot(face.out) / CM),
        )
    };
    let solid = |out: &mut Vec<Block>, name, cm: &[DVec3], r: f32, look: &Look| {
        if let Some(body) = tube(r, cm, 0.0, false) {
            out.extend(piece.solid(name, body, DQuat::IDENTITY, look));
        }
    };
    // Posts: at each point, and between where a stretch is long.
    let mut posts: Vec<Vec3> = Vec::new();
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let n = (a.distance(b) / GLASS_BAY).ceil().max(1.0) as usize;
        for k in 0..n {
            posts.push(a.lerp(b, k as f32 / n as f32));
        }
    }
    posts.extend(path.last().copied());
    let top = |p: Vec3| p + Vec3::Y * (height - radius);
    for &p in &posts {
        solid(out, "Post", &[local(p), local(top(p))], GLASS_POST, &metal);
    }
    // The handrail, one tube along the posts' tops.
    let rail: Vec<DVec3> = path
        .iter()
        .map(|&p| local(top(p) + Vec3::Y * radius))
        .collect();
    solid(out, "Handrail", &rail, GLASS_POST, &metal);
    // A pane in each bay, clamped twice to each post beside it.
    let gap = radius + CLAMP.2;
    for pair in posts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let span = b - a;
        let length = span.length();
        if length < 2.0 * gap + 0.1 {
            continue;
        }
        let along = span / length;
        let (low, high) = (0.12, height - 0.35);
        let middle = (a + b) / 2.0 + Vec3::Y * ((low + high) / 2.0);
        out.push(bays::oriented(
            "Glass",
            middle,
            (along, Vec3::Y),
            Vec3::new(length - 2.0 * gap, high - low, GLASS_THICK),
            &glass,
        ));
        for (end, toward) in [(a, along), (b, -along)] {
            for y in [low + 0.3, high - 0.3] {
                out.push(bays::oriented(
                    "RailClamp",
                    end + toward * (radius + CLAMP.0 / 2.0 - 0.01) + Vec3::Y * y,
                    (toward, Vec3::Y),
                    Vec3::new(CLAMP.0, CLAMP.1, CLAMP.2),
                    &metal,
                ));
            }
        }
    }
}
