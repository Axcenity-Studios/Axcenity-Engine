//! Porches (world building; Paul's 2026-12-23 building realism list,
//! item 4): a **PlanPorch** runs along the outside of a wall from its
//! `Start` to its `End` and reaches `Depth` out from the wall's face.
//! It makes everything a porch is built from at once:
//!
//! - a **deck** at the floor (its top level with the rooms' floors),
//!   its boards running out from the wall, closed in under its edges by a
//!   **skirt** down into the ground (`Skirt`), or standing on **piers**
//!   under its posts;
//! - **steps** down from the middle of its front to the ground, when the
//!   deck stands higher over the ground there than one step;
//! - **posts** along its front (`PostSpacing` apart at most, an odd
//!   number of bays so the steps meet the middle one) carrying a **beam**;
//! - a **shed roof** from the wall, under the main roof's eaves, falling
//!   `RoofPitch` degrees out over the beam, in the main roof's material,
//!   with metal flashing where it meets the wall and boards up its sides;
//!   flattened if it would bring the beam lower than [`HEADROOM`] over
//!   the deck;
//! - along its outer eave the main roof's fascia, gutter and what's
//!   under its eaves, with a downspout past each end of the deck down to
//!   the ground ([`super::roof_edges::Eaves`]). The main roof's own
//!   downspouts over a porch roof stop on it.
//!
//! Its side away from the house is found from the walls: the side of
//! `Start`–`End` outside the building it runs along.

use super::roof_edges::Eaves;
use super::roofs::{Roof, RoofShape, UnderEaves};
use super::*;

/// One PlanPorch, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Porch {
    pub id: InstanceId,
    pub start: Vec2,
    pub end: Vec2,
    /// Units out from the wall's face to its posts' outside.
    pub depth: f32,
    pub deck: bool,
    /// Closed in under the deck's edges; off, piers under its posts.
    pub skirt: bool,
    pub steps: bool,
    pub deck_material: Material,
    pub deck_variant: Option<String>,
    pub deck_color: Color3,
    /// The most units between its posts' middles.
    pub post_spacing: f32,
    pub post_width: f32,
    pub post_shape: ColumnShape,
    pub post_material: Material,
    pub post_variant: Option<String>,
    pub post_color: Color3,
    pub roof: bool,
    /// Radians its roof falls, at most.
    pub roof_pitch: f32,
}

/// Units: how thick the deck is, and how far its edge reaches past the
/// posts' outside.
const DECK: f32 = 0.35;
const DECK_NOSE: f32 = 0.1;
/// Units: how thick the skirt under the deck is, and how far into the
/// ground under it it reaches.
const SKIRT: f32 = 0.1;
const BELOW_GROUND: f32 = 0.5;
/// The tallest a step down from the deck may be, how deep each tread
/// is, and the widest the steps are.
const STEP_HEIGHT: f32 = 0.6;
const TREAD: f32 = 1.0;
const STEPS_WIDTH: f32 = 4.0;
/// How deep its beam is.
const BEAM: f32 = 0.8;
/// Units from the deck up to the beam's underside, at least: the roof
/// is flattened to keep it.
pub const HEADROOM: f32 = 6.5;
/// The flattest its roof gets, in radians (1 degree).
const FLATTEST: f32 = 0.017_453;
/// How thick its roof is.
const ROOF: f32 = 0.35;
/// Units its roof's top stays under the main roof's eaves.
const UNDER_EAVES: f32 = 0.4;
/// Units under a fascia's top that a soffit is, at least (as in
/// `roof_edges`).
const SOFFIT_DROP: f32 = 0.68;
/// Units its roof reaches past the deck's ends, at least: its downspouts
/// come down past them.
const SIDE: f32 = 0.8;

/// Where a porch is, worked out from its plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Its corner at the wall's face and its `Start` end.
    origin: Vec2,
    /// Along the wall (from `Start`'s end to `End`'s), and out from it.
    along: Vec2,
    out: Vec2,
    /// Units along the wall, and out from its face to its posts'
    /// outside.
    pub length: f32,
    pub depth: f32,
    /// Its roof: how far it reaches past the deck's ends (`side`) and
    /// past the posts (`overhang`), the height of its top at the wall's
    /// face, and the radians it falls.
    side: f32,
    overhang: f32,
    tie: f32,
    pitch: f32,
    roof: bool,
}

impl Placed {
    /// The point `u` along it and `v` out from the wall's face.
    pub fn at(&self, u: f32, v: f32) -> Vec2 {
        self.origin + self.along * u + self.out * v
    }

    /// `p` as along and out.
    fn local(&self, p: Vec2) -> (f32, f32) {
        let d = p - self.origin;
        (d.dot(self.along), d.dot(self.out))
    }

    /// The deck's outline, on the plan (anticlockwise).
    pub fn deck_outline(&self) -> [Vec2; 4] {
        let (l, d) = (self.length, self.depth + DECK_NOSE);
        [
            self.at(l, 0.0),
            self.at(0.0, 0.0),
            self.at(0.0, d),
            self.at(l, d),
        ]
    }

    /// How high its roof's top is over `v` out from the wall.
    fn roof_top(&self, v: f32) -> f32 {
        self.tie - v * self.pitch.tan()
    }

    /// How high its roof's underside is over `v` out from the wall.
    fn underside(&self, v: f32) -> f32 {
        self.roof_top(v) - ROOF / self.pitch.cos()
    }

    /// Its roof's top over `p`, if its roof covers it.
    pub fn roof_over(&self, p: Vec2) -> Option<f32> {
        let (u, v) = self.local(p);
        (self.roof
            && u > -self.side
            && u < self.length + self.side
            && v > -0.5
            && v < self.depth + self.overhang)
            .then(|| self.roof_top(v.max(0.0)))
    }

    /// The top of its beam, over its posts.
    fn beam_top(&self, width: f32) -> f32 {
        self.underside(self.depth - width)
    }
}

/// The roof whose eaves a porch's roof tucks under and copies: the plan's
/// first.
pub(super) fn main_roof(plan: &Plan) -> Option<&Roof> {
    plan.roofs.first()
}

/// Where `porch` is on `plan`: along the outside of the wall under its
/// line (on that wall's outline, from the wall's face), else out to the
/// right of `Start`–`End`.
pub fn place(plan: &Plan, layout: &Layout, porch: &Porch) -> Option<Placed> {
    let (mut a, mut b) = (porch.start, porch.end);
    if a.distance(b) < 0.5 {
        return None;
    }
    // The outline edge it runs along, and the wall there.
    let middle = (a + b) / 2.0;
    let line = (b - a).normalize();
    let outlines = layout.outlines(plan);
    let mut found = None;
    for outline in &outlines {
        let n = outline.len();
        for i in 0..n {
            let (p, q) = (outline[i], outline[(i + 1) % n]);
            let d = (q - p).normalize_or_zero();
            let Some(wall) = foundation::wall_along(plan, p, q) else {
                continue;
            };
            let reach = plan.walls[wall].thickness.max(1.0);
            if d.perp_dot(line).abs() > 0.05 || (middle - p).perp_dot(d).abs() > reach {
                continue;
            }
            let along = (middle - p).dot(d);
            if along < -reach || along > p.distance(q) + reach {
                continue;
            }
            found = Some((outline, i, wall));
        }
    }
    let (along, out, face, wall_top);
    match found {
        Some((outline, i, wall)) => {
            let n = outline.len();
            let (p, q) = (outline[i], outline[(i + 1) % n]);
            along = (q - p).normalize();
            // Anticlockwise: the outside is each edge's right.
            out = -along.perp();
            let wall = &plan.walls[wall];
            face = wall.thickness / 2.0;
            wall_top = wall.height;
            // Onto the edge's line, Start's end first along it.
            let onto = |x: Vec2| p + along * (x - p).dot(along);
            (a, b) = (onto(a), onto(b));
            if (b - a).dot(along) < 0.0 {
                std::mem::swap(&mut a, &mut b);
            }
            // At a corner: out to the corner's outside where it turns
            // away (convex), back to the other wall's face where it turns
            // in.
            let length = p.distance(q);
            let turn = |prev: Vec2, here: Vec2, next: Vec2| {
                if (here - prev).perp_dot(next - here) > 0.0 {
                    face
                } else {
                    -face
                }
            };
            if (a - p).dot(along).abs() < face + JOIN {
                a = p - along * turn(outline[(i + n - 1) % n], p, q);
            }
            if (b - p).dot(along) > length - face - JOIN {
                b = q + along * turn(p, q, outline[(i + 2) % n]);
            }
        }
        None => {
            along = line;
            out = -line.perp();
            face = 0.0;
            wall_top = plan.settings.wall_height;
        }
    }
    let length = (b - a).dot(along);
    if length < 0.5 {
        return None;
    }
    let roof = main_roof(plan);
    // Its top at the wall: under the main roof's eaves (their soffit,
    // gutter or rafters' tails), or under a flat roof's slab.
    let tie = match roof {
        Some(roof) => {
            let base = if roof.base > 0.0 { roof.base } else { wall_top };
            match roof.shape {
                RoofShape::Flat => base - UNDER_EAVES,
                _ => {
                    base - (roof.overhang.max(0.0) * roof.pitch.tan()).max(SOFFIT_DROP)
                        - UNDER_EAVES
                }
            }
        }
        None => wall_top - UNDER_EAVES,
    };
    let overhang = roof.map_or(1.0, |r| r.overhang.max(0.0));
    let depth = porch.depth;
    // Flattened to keep the headroom under the beam.
    let room = tie - ROOF / porch.roof_pitch.cos() - BEAM - HEADROOM;
    let flattest = (room / depth).atan();
    let pitch = porch.roof_pitch.min(flattest).max(FLATTEST);
    Some(Placed {
        origin: a + out * face,
        along,
        out,
        length,
        depth,
        side: overhang.max(SIDE),
        overhang,
        tie,
        pitch,
        roof: porch.roof,
    })
}

/// Every porch on `plan` that has a roof, placed.
pub(super) fn roofed(plan: &Plan) -> Vec<Placed> {
    if !plan.porches.iter().any(|p| p.roof) {
        return Vec::new();
    }
    let layout = Layout::of(plan);
    plan.porches
        .iter()
        .filter(|p| p.roof)
        .filter_map(|p| place(plan, &layout, p))
        .collect()
}

/// A box `size` big round `center`, its X along `x` and Y along `y`
/// (square to each other).
fn oriented(
    name: &'static str,
    center: Vec3,
    (x, y): (Vec3, Vec3),
    size: Vec3,
    look: &Look,
) -> Block {
    let z = x.cross(y);
    Block {
        name,
        center,
        rotation: Quat::from_mat3(&glam::Mat3::from_cols(x, y, z)),
        size,
        look: look.clone(),
    }
}

/// What `porch` makes.
pub fn porch_blocks(plan: &Plan, layout: &Layout, porch: &Porch) -> Vec<Block> {
    let Some(at) = place(plan, layout, porch) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let deck = part(porch.deck_material, porch.deck_color, 0.0)
        .with_variant(porch.deck_variant.as_deref());
    let (l, d, w) = (at.length, at.depth, porch.post_width.min(at.depth / 2.0));
    let lowest = |points: &[Vec2]| {
        points
            .iter()
            .map(|&p| plan.ground_at(p))
            .fold(f32::MAX, f32::min)
    };
    // Along a stretch, every unit or so.
    let along_line = |p: Vec2, q: Vec2| {
        let n = (p.distance(q).ceil() as usize).clamp(1, 64);
        (0..=n)
            .map(|k| p.lerp(q, k as f32 / n as f32))
            .collect::<Vec<_>>()
    };

    // The posts: an odd number of bays when there are steps, so they meet
    // the middle one.
    let span = (l - w).max(0.0);
    let mut bays = ((span / porch.post_spacing).ceil() as usize).max(1);
    let middle_bay = (at.at(l / 2.0, d), at.at(l / 2.0, d + DECK_NOSE + TREAD));
    let rise = -lowest(&[middle_bay.0, middle_bay.1]);
    let steps = porch.deck && porch.steps && rise > STEP_HEIGHT;
    if steps && bays.is_multiple_of(2) {
        bays += 1;
    }
    let bay = span / bays as f32;
    let post_spots: Vec<f32> = (0..=bays).map(|k| w / 2.0 + bay * k as f32).collect();

    if porch.deck {
        // Its boards run out from the wall.
        let (from, to) = (0.0, d + DECK_NOSE);
        let middle = at.at(l / 2.0, (from + to) / 2.0);
        out.push(Block {
            name: "Deck",
            center: lift(middle, -DECK / 2.0),
            rotation: turn(at.along),
            size: Vec3::new(l, DECK, to - from),
            look: deck.clone(),
        });
        let below = -DECK;
        let skirt_look = plan
            .settings
            .plinth
            .as_ref()
            .map(|(_, layer)| {
                part(layer.material, layer.color, 0.0).with_variant(layer.variant.as_deref())
            })
            .or_else(|| {
                plan.settings
                    .foundation
                    .as_ref()
                    .map(|f| part(f.material, f.color, 0.0))
            })
            .unwrap_or_else(|| part(Material::Concrete, Color3::new(0.62, 0.62, 0.6), 0.0));
        if porch.skirt {
            // Round its three open sides, under the deck's edge.
            let sides = [
                ((0.0, d - SKIRT), (l, d)),
                ((0.0, 0.0), (SKIRT, d - SKIRT)),
                ((l - SKIRT, 0.0), (l, d - SKIRT)),
            ];
            for ((u0, v0), (u1, v1)) in sides {
                let (p, q) = (at.at(u0, (v0 + v1) / 2.0), at.at(u1, (v0 + v1) / 2.0));
                let (p2, q2) = (at.at((u0 + u1) / 2.0, v0), at.at((u0 + u1) / 2.0, v1));
                let mut under = along_line(p, q);
                under.extend(along_line(p2, q2));
                let bottom = lowest(&under).min(below) - BELOW_GROUND;
                if below - bottom < 0.01 {
                    continue;
                }
                let centre = at.at((u0 + u1) / 2.0, (v0 + v1) / 2.0);
                out.push(Block {
                    name: "Skirt",
                    center: lift(centre, (below + bottom) / 2.0),
                    rotation: turn(at.along),
                    size: Vec3::new(u1 - u0, below - bottom, v1 - v0),
                    look: skirt_look.clone(),
                });
            }
        } else {
            // A pier under each post.
            let pier = w * 1.4;
            for &u in &post_spots {
                let centre = at.at(u, d - w / 2.0);
                let corners = [
                    centre + (at.along + at.out) * pier / 2.0,
                    centre - (at.along + at.out) * pier / 2.0,
                    centre + (at.along - at.out) * pier / 2.0,
                    centre - (at.along - at.out) * pier / 2.0,
                ];
                let bottom = lowest(&corners).min(below) - BELOW_GROUND;
                out.push(Block {
                    name: "Pier",
                    center: lift(centre, (below + bottom) / 2.0),
                    rotation: turn(at.along),
                    size: Vec3::new(pier, below - bottom, pier),
                    look: skirt_look.clone(),
                });
            }
        }
        if steps {
            // Down from the deck's front, each the same height, each
            // filled in down into the ground.
            let count = (rise / STEP_HEIGHT).ceil() as usize;
            let step = rise / count as f32;
            let width = STEPS_WIDTH.min(bay - w - 0.4).max(1.0);
            for k in 1..count {
                let top = -(k as f32) * step;
                let (v0, v1) = (
                    d + DECK_NOSE + TREAD * (k - 1) as f32,
                    d + DECK_NOSE + TREAD * k as f32,
                );
                let corners = [
                    at.at(l / 2.0 - width / 2.0, v0),
                    at.at(l / 2.0 + width / 2.0, v0),
                    at.at(l / 2.0 - width / 2.0, v1),
                    at.at(l / 2.0 + width / 2.0, v1),
                ];
                let bottom = lowest(&corners).min(top) - BELOW_GROUND;
                out.push(Block {
                    name: "Step",
                    center: lift(at.at(l / 2.0, (v0 + v1) / 2.0), (top + bottom) / 2.0),
                    rotation: turn(at.out),
                    size: Vec3::new(v1 - v0, top - bottom, width),
                    look: deck.clone(),
                });
            }
        }
    }

    // The posts up to the beam, and the beam along them.
    let beam_top = at.beam_top(w);
    let post_top = beam_top - BEAM;
    for &u in &post_spots {
        let column = Column {
            id: porch.id,
            at: at.at(u, d - w / 2.0),
            base: 0.0,
            height: post_top.max(0.5),
            width: w,
            shape: porch.post_shape,
            trim: true,
            material: porch.post_material,
            variant: porch.post_variant.clone(),
            color: porch.post_color,
        };
        out.extend(structure::column_blocks(plan, &column));
    }
    let beam = Beam {
        id: porch.id,
        start: at.at(0.0, d - w / 2.0),
        end: at.at(l, d - w / 2.0),
        top: beam_top,
        depth: BEAM,
        width: w,
        material: porch.post_material,
        variant: porch.post_variant.clone(),
        color: porch.post_color,
    };
    out.extend(structure::beam_blocks(plan, &beam));

    if porch.roof {
        roof_blocks(&mut out, plan, &at, porch);
        super::roof_edges::line_undersides(&mut out, plan);
    }
    out.truncate(MAX_BLOCKS);
    out
}

/// The porch's roof: its slab, flashing where it meets the wall, boards up
/// its sides, and its eave's trims.
fn roof_blocks(out: &mut Vec<Block>, plan: &Plan, at: &Placed, porch: &Porch) {
    let main = main_roof(plan);
    let look = main.map_or_else(
        || part(Material::Slate, Color3::new(0.32, 0.3, 0.32), 0.0),
        // Roofing materials: the main roof's covering.
        super::roofing::look,
    );
    let (l, d, side, o) = (at.length, at.depth, at.side, at.overhang);
    let (cos, sin) = (at.pitch.cos(), at.pitch.sin());
    let along = Vec3::new(at.along.x, 0.0, at.along.y);
    let out_from = Vec3::new(at.out.x, 0.0, at.out.y);
    // Down the slope, and square to it, upwards.
    let slope = out_from * cos - Vec3::Y * sin;
    let mut up = along.cross(slope);
    if up.y < 0.0 {
        up = -up;
    }
    let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    // From a little into the wall out past the posts by the overhang.
    let (v0, v1) = (-0.1, d + o);
    let vm = (v0 + v1) / 2.0;
    let on_top = |u: f32, v: f32| lift(at.at(u, v), at.roof_top(v));
    let span = (v1 - v0) / cos;
    // Roofing materials: its courses run from its eave, as the main roof's.
    out.push(super::roofing::lay_from_eave(
        &oriented(
            "Roof",
            on_top(l / 2.0, vm) - up * (ROOF / 2.0),
            (along, up),
            Vec3::new(l + 2.0 * side, ROOF, span),
            &look,
        ),
        on_top(0.0, v1),
        -slope,
    ));
    // Flashing up the wall's face over the roof's top edge.
    let metal = part(Material::Metal, Color3::new(0.22, 0.23, 0.25), 0.0);
    out.push(Block {
        name: "Flashing",
        center: lift(at.at(l / 2.0, 0.03), at.tie + 0.15),
        rotation: turn(at.along),
        size: Vec3::new(l + 2.0 * side, 0.5, 0.04),
        look: metal,
    });
    let roof = main.cloned().unwrap_or(Roof {
        id: porch.id,
        shape: RoofShape::Shed,
        pitch: at.pitch,
        height: 0.0,
        lower_pitch: 0.0,
        break_height: 0.0,
        parapet: 0.0,
        overhang: o,
        thickness: ROOF,
        material: Material::Slate,
        variant: None,
        color: Color3::new(0.32, 0.3, 0.32),
        base: 0.0,
        fascia: true,
        gutters: true,
        splash_blocks: true,
        under_eaves: UnderEaves::Boxed,
        ridge_caps: false,
        flashing: false,
        brackets: None,
        gable_accent: None,
        covering: super::roofing::Covering::Plain,
        belly_band: false,
        gutter_layout: super::roof_edges::GutterLayout::Automatic,
        outline: Vec::new(),
        ridge_turned: false,
    });
    // No eave brackets or gable ornaments under a porch's own roof.
    let roof = Roof {
        brackets: None,
        gable_accent: None,
        ..roof
    };
    if roof.fascia {
        // Boards up its sides, over the slab's ends, as deep out as the
        // eave's fascia, which runs on to their faces.
        let trim = part(Material::Plastic, plan.settings.trim_color, 0.0);
        for u in [-side - 0.1, l + side + 0.1] {
            out.push(oriented(
                "RakeBoard",
                on_top(u, vm) + up * (0.05 - 0.3),
                (along, up),
                Vec3::new(0.2, 0.6, span),
                &trim,
            ));
        }
    }
    // Its eave: along the posts' outside, its ends past the deck's.
    let outer = [
        at.at(l + side, 0.0),
        at.at(-side, 0.0),
        at.at(-side, d),
        at.at(l + side, d),
    ];
    let eaves = Eaves {
        outer: &outer,
        ends: &[true, true, false, true],
        overhang: o,
        top: at.roof_top(d + o),
        base: at.underside(d),
        pitch: at.pitch,
        porch: true,
    };
    eaves.blocks(out, plan, &roof);
}
