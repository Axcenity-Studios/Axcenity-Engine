//! Chimneys (building assets): a **PlanChimney** stands at its `Point` on
//! the plan. Outside the building, it stands against the outside face of
//! the nearest wall from below the ground. Its base is wide for a
//! fireplace and sloped shoulders narrow it to its stack. Inside the
//! building, its stack comes up through the roof.
//!
//! How tall it is comes from the roofs round it (`roof_faces`), as building
//! codes ask: its top stands 3 ft over the highest point where the roof
//! meets it and 2 ft over any roof within 10 ft, plus `ExtraHeight`. On top
//! there's a concrete crown, `Corbel` courses stepping out under it, and
//! clay `Pots` or a square flue tile, with a metal rain `Cap` if asked.
//! Where the roof meets it, there's metal step flashing turned up its
//! sides and an apron on the roof below. On the high side of a stack wider
//! than 30 in there's a cricket, a little saddle that sends water round it.
//!
//! The roof is left whole inside the stack, so no hole is cut. The roof
//! construction thread can stop eaves and gutters short of the box that
//! [`chimney_footprint`] gives, and cut the slab round it.

use std::sync::Arc;

use axcenity_mesh_edit::profile::Body;

use super::*;
use crate::building::{Swept, TILE_SIZE, TexturePlace};

/// Units in a foot: 1 unit is 0.35 m.
const FOOT: f32 = 0.3048 / 0.35;
/// How far its top stands over where the roof meets it, and over any roof
/// within `NEAR` of it (3 ft, 2 ft and 10 ft).
const OVER_THROUGH: f32 = 3.0 * FOOT;
const OVER_NEAR: f32 = 2.0 * FOOT;
const NEAR: f32 = 10.0 * FOOT;
/// One course of the built-in Brick, mortar included: its photo's 28
/// courses repeat every `TILE_SIZE` (8 units) up a part.
const COURSE: f32 = TILE_SIZE / 28.0;
/// Where a bed joint's middle is in that photo: this far down from a
/// copy's top. A part's texture starts at its own corner, so each piece
/// is placed (`coursed`) to read the photo from the plan's 0, as a wall's
/// skin does (`wall_sides::lined_up_on_face`); then the joints are at
/// `-JOINT` plus whole courses, on the chimney and the wall alike.
const JOINT: f32 = 8.9 / 1024.0 * TILE_SIZE;
/// How far each corbel course steps out past the one under it (a quarter
/// brick, 56 mm), and how many there are.
const CORBEL_STEP: f32 = 0.056 / 0.35;
const CORBEL_COURSES: usize = 3;
/// The crown: how thick it is, and how far it reaches past the brick
/// under it (100 mm and 50 mm).
const CROWN: (f32, f32) = (0.1 / 0.35, 0.05 / 0.35);
/// A clay pot: its radius at the foot and how tall it is (220 mm and
/// 600 mm).
const POT: (f32, f32) = (0.125 / 0.35, 0.6 / 0.35);
/// Units between pots side by side, at least.
const POT_GAP: f32 = 0.25;
/// Every other pot a little taller, as a row of them seldom matches.
const POT_TALLER: f32 = 0.15;
/// The mortar bedding round a pot's foot (flaunching): how far out from
/// it and how high (70 mm, 60 mm).
const FLAUNCH: (f32, f32) = (0.07 / 0.35, 0.06 / 0.35);
/// A square flue tile: across, and how far it stands over the crown
/// (200 mm and 100 mm).
const FLUE: (f32, f32) = (0.2 / 0.35, 0.1 / 0.35);
/// Step flashing: how far up the stack it turns, how far out from the
/// stack's face it stands, and how far the apron reaches out over the
/// roof below (150 mm, 5 mm and 120 mm).
const FLASH_UP: f32 = 0.15 / 0.35;
const FLASH_OFF: f32 = 0.005 / 0.35;
/// Counter-flashing's top steps up the stack a course at a time.
const FLASH_STEP: f32 = COURSE;
/// Step flashing up a side the roof climbs along: one small L piece per
/// course of the covering, its leg this high up the stack (100 mm), each
/// running on under the next by a head lap (50 mm), its low end standing
/// this much farther out than its high end so it laps over the piece
/// below (3 mm). Where the covering has no courses, pieces as long as an
/// asphalt shingle's exposure (5 in).
const STEP_LEG: f32 = 0.1 / 0.35;
const STEP_HEADLAP: f32 = 0.05 / 0.35;
const STEP_LAP_OUT: f32 = 0.003 / 0.35;
const STEP_EXPOSURE: f32 = 0.127 / 0.35;
/// How far each step piece's shading turns from square to the stack
/// (radians, alternately one way and the other), so neighbouring pieces
/// read apart as they do in daylight.
const STEP_TURN: f32 = 0.12;
/// Counter flashing over the legs: how far out from the stack's face it
/// stands (10 mm), how far over the roof its foot stops (40 mm), and its
/// foot kicked out to shed water (15 mm down, 6 mm out).
const COUNTER_OFF: f32 = 0.01 / 0.35;
const COUNTER_CLEAR: f32 = 0.04 / 0.35;
const COUNTER_KICK: (f32, f32) = (0.015 / 0.35, 0.006 / 0.35);
const APRON: f32 = 0.12 / 0.35;
/// The apron on its downhill side, dressed down over the covering (250 mm).
const APRON_FRONT: f32 = 0.25 / 0.35;
/// A stack wider than this across its high side gets a cricket (30 in).
const CRICKET_WIDE: f32 = 2.5 * FOOT;
/// An outside chimney's base: how much wider than the stack it is, at
/// least, and how steep its shoulders are (rise over step).
const BASE_WIDER: f32 = 1.6;
const SHOULDER_STEEP: f32 = 1.2;
/// Units below the ground an outside chimney's base starts.
const BELOW_GROUND: f32 = 1.0;

/// One PlanChimney, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Chimney {
    pub id: InstanceId,
    pub at: Vec2,
    /// Across its face (along the wall), and front to back.
    pub width: f32,
    pub depth: f32,
    pub extra_height: f32,
    pub material: Material,
    pub variant: Option<String>,
    pub color: Color3,
    pub corbel: bool,
    pub pots: usize,
    pub cap: bool,
    /// A model drawn as the part above the roof instead of its own.
    pub model: Option<String>,
}

/// Where a chimney stands: its stack's middle on the plan, the way along
/// its face and out of it (out of the wall, for one outside), whether it's
/// outside, its stack's top (the crown's top) and the roof's highest and
/// lowest points round the stack.
struct Placed {
    middle: Vec2,
    along: Vec2,
    out: Vec2,
    outside: bool,
    top: f32,
    roof_high: Option<f32>,
    roof_low: Option<f32>,
}

/// Along a wall's outside face (from `a`, running `along`, `length`
/// long), the place nearest `at` for a chimney `half` across whose whole
/// width misses the doors and windows in that wall, so none is hidden
/// How tall its corbel courses stand, all of them.
/// The first bed joint at or over `y` (on the plan), for joints `every`
/// (a whole number of courses) apart.
fn on_joint(y: f32, every: f32) -> f32 {
    ((y + JOINT) / every).ceil() * every - JOINT
}

/// `block` (brick, upright) with its texture placed so its courses read
/// the photo from the plan's 0: down its sides from the top, as a wall's
/// skin does, so its joints are where [`on_joint`] puts them.
fn coursed(mut block: Block) -> Block {
    if let Look::Part {
        place,
        wedge: false,
        ..
    } = &mut block.look
    {
        let top = block.center.y + block.size.y / 2.0;
        *place = Some(TexturePlace {
            degrees: 0.0,
            offset: Vec2::new(0.0, (-top).rem_euclid(TILE_SIZE)),
        });
    }
    block
}

/// How wide a stack must be for `pots` pots side by side on its crown.
pub fn width_for_pots(pots: usize) -> f32 {
    pots as f32 * (POT.0 * 2.0 + POT_GAP)
}

fn corbels(chimney: &Chimney) -> f32 {
    if chimney.corbel {
        COURSE * CORBEL_COURSES as f32
    } else {
        0.0
    }
}

/// Where along a wall face (from `a`, running `along`, `length` long) an
/// outside chimney `half` wide each side stands nearest `at` clear of the
/// doors and windows in the wall behind it, on its level and the levels
/// below; `at` where none is clear.
fn clear_of_openings(
    plan: &Plan,
    (a, along): (Vec2, Vec2),
    at: f32,
    half: f32,
    length: f32,
) -> f32 {
    // A course or two of brick between it and a window's trim.
    let margin = CLEAR_OF_OPENINGS;
    let own = plan.openings.iter().filter_map(|opening| {
        let wall = plan.walls.iter().find(|w| Some(w.id) == opening.wall)?;
        let d = wall.direction();
        let middle = wall.start + d * opening.offset;
        let half = d * opening.width / 2.0;
        Some((middle - half, middle + half, wall.thickness))
    });
    let busy: Vec<(f32, f32)> = own
        .chain(plan.openings_below.iter().copied())
        .filter_map(|(from, to, thickness)| {
            let run = to - from;
            let parallel = run.perp_dot(along).abs() < 0.01 * run.length().max(1.0);
            let near = (from - a).perp_dot(along).abs() < thickness;
            (parallel && near).then(|| {
                let (low, high) = ((from - a).dot(along), (to - a).dot(along));
                (low.min(high) - margin, low.max(high) + margin)
            })
        })
        .collect();
    let clear = |x: f32| {
        x >= half - 1e-4
            && x <= length - half + 1e-4
            && busy
                .iter()
                .all(|&(low, high)| x + half <= low || x - half >= high)
    };
    std::iter::once(at)
        .chain(
            busy.iter()
                .flat_map(|&(low, high)| [low - half, high + half]),
        )
        .filter(|&x| clear(x))
        .min_by(|x, y| (x - at).abs().total_cmp(&(y - at).abs()))
        .unwrap_or(at)
}

/// Units an outside chimney keeps from the side of a door or window in
/// its wall (about 35 cm), so their trim and ledges stand clear of it.
const CLEAR_OF_OPENINGS: f32 = 1.0;

/// An outside chimney's base's width under a stack `width` across.
fn base_width(width: f32) -> f32 {
    (width * BASE_WIDER).max(width + BASE_WIDER)
}

/// The faces of every roof in `plan` that water lies on.
fn surfaces(plan: &Plan, layout: &Layout) -> Vec<RoofFace> {
    plan.roofs
        .iter()
        .flat_map(|roof| roof_faces(plan, &layout.roof_outlines(plan, roof), roof))
        .filter(|face| face.kind != FaceKind::GableEnd)
        .collect()
}

/// The roof's top over `p` on the plan: the highest face over it.
fn roof_at(faces: &[RoofFace], p: Vec2) -> Option<f32> {
    let mut best: Option<f32> = None;
    for face in faces {
        let [a, b, c] = face.corners.map(|v| (Vec2::new(v.x, v.z), v.y));
        let d = (b.0 - a.0).perp_dot(c.0 - a.0);
        if d.abs() < 1e-6 {
            continue;
        }
        let u = (p - a.0).perp_dot(c.0 - a.0) / d;
        let v = (b.0 - a.0).perp_dot(p - a.0) / d;
        if u < -1e-4 || v < -1e-4 || u + v > 1.0 + 1e-4 {
            continue;
        }
        let y = a.1 + (b.1 - a.1) * u + (c.1 - a.1) * v;
        best = Some(best.map_or(y, |old: f32| old.max(y)));
    }
    best
}

/// The face under `p` that's highest there, for its slope.
fn face_at(faces: &[RoofFace], p: Vec2) -> Option<&RoofFace> {
    let high = roof_at(faces, p)?;
    faces.iter().find(|face| {
        roof_at(std::slice::from_ref(*face), p).is_some_and(|y| (y - high).abs() < 1e-3)
    })
}

/// The point nearest `p` on the segment from `a` to `b`, and how far
/// along it that is (0 to 1).
fn nearest_on(a: Vec2, b: Vec2, p: Vec2) -> (Vec2, f32) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    (a + ab * t, t)
}

/// Whether `p` is inside the polygon `outline` (either way round).
fn inside(outline: &[Vec2], p: Vec2) -> bool {
    let mut odd = false;
    let n = outline.len();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            odd = !odd;
        }
    }
    odd
}

impl Chimney {
    /// Its stack's four corners on the plan, round its middle.
    fn corners(&self, middle: Vec2, along: Vec2, out: Vec2) -> [Vec2; 4] {
        let (a, o) = (along * self.width / 2.0, out * self.depth / 2.0);
        [
            middle - a - o,
            middle + a - o,
            middle + a + o,
            middle - a + o,
        ]
    }

    /// Where it stands in `plan`.
    fn place(&self, plan: &Plan, layout: &Layout, faces: &[RoofFace]) -> Option<Placed> {
        let outlines = layout.outlines(plan);
        let in_building = outlines.iter().any(|o| inside(o, self.at));
        // The outside faces of the walls, anticlockwise.
        let walls: Vec<Vec<Vec2>> = outlines
            .iter()
            .filter(|o| o.len() >= 3)
            .map(|o| cladding::wall_faces(plan, o, true))
            .collect();
        // The nearest outside face: which way it runs and where on it.
        let mut nearest: Option<(f32, Vec2, Vec2, f32, f32)> = None;
        for face in &walls {
            let n = face.len();
            for i in 0..n {
                let (a, b) = (face[i], face[(i + 1) % n]);
                let length = a.distance(b);
                if length < 0.01 {
                    continue;
                }
                let (point, t) = nearest_on(a, b, self.at);
                let gap = point.distance(self.at);
                if nearest.is_none_or(|(best, ..)| gap < best) {
                    nearest = Some((gap, a, (b - a) / length, t * length, length));
                }
            }
        }
        let (middle, along, out, outside) = match nearest {
            // Against the wall, kept on it: its face's middle as near the
            // point as the stack's width lets it be.
            Some((_, a, along, at, length)) if !in_building => {
                // Anticlockwise, the outside is on the right.
                let out = Vec2::new(along.y, -along.x);
                let half = base_width(self.width) / 2.0;
                let at = if length > half * 2.0 {
                    clear_of_openings(
                        plan,
                        (a, along),
                        at.clamp(half, length - half),
                        half,
                        length,
                    )
                } else {
                    length / 2.0
                };
                (a + along * at + out * (self.depth / 2.0), along, out, true)
            }
            Some((_, _, along, ..)) => (self.at, along, Vec2::new(along.y, -along.x), false),
            None if in_building => (self.at, Vec2::X, Vec2::NEG_Y, false),
            None => return None,
        };
        let corners = self.corners(middle, along, out);
        // The roof round the stack: at its corners, along its sides and in
        // its middle.
        let mut round = vec![middle];
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            for k in 0..8 {
                round.push(a.lerp(b, k as f32 / 8.0));
            }
        }
        let heights: Vec<f32> = round.iter().filter_map(|&p| roof_at(faces, p)).collect();
        let roof_high = heights.iter().copied().reduce(f32::max);
        let roof_low = heights.iter().copied().reduce(f32::min);
        // Any roof within 10 ft of the stack.
        let reach = NEAR + self.width.max(self.depth) / 2.0;
        let steps = (reach * 2.0).ceil() as i32;
        let mut near: Option<f32> = None;
        for i in -steps..=steps {
            for j in -steps..=steps {
                let offset = Vec2::new(i as f32, j as f32) * (reach / steps as f32);
                let p = middle + along * offset.x + out * offset.y;
                let local = Vec2::new(
                    (offset.x.abs() - self.width / 2.0).max(0.0),
                    (offset.y.abs() - self.depth / 2.0).max(0.0),
                );
                if local.length() > NEAR {
                    continue;
                }
                if let Some(y) = roof_at(faces, p) {
                    near = Some(near.map_or(y, |old: f32| old.max(y)));
                }
            }
        }
        let wall_top = plan.ground + plan.settings.wall_height;
        let least = match (roof_high, near) {
            (Some(high), Some(near)) => (high + OVER_THROUGH).max(near + OVER_NEAR),
            (None, Some(near)) => near + OVER_NEAR,
            (Some(high), None) => high + OVER_THROUGH,
            (None, None) => wall_top + OVER_THROUGH,
        };
        // Its corbel courses (or its crown) on the brick's joints: up to
        // the next one, so it still stands as high.
        let crown_and_corbels = CROWN.0 + corbels(self);
        let under = least + self.extra_height.max(0.0) - crown_and_corbels;
        let top = on_joint(under, COURSE) + crown_and_corbels;
        Some(Placed {
            middle,
            along,
            out,
            outside,
            top,
            roof_high,
            roof_low,
        })
    }
}

/// The chimney's stack on the plan (its four corners, anticlockwise or
/// clockwise) and how high its top is: the box the roof's eaves and
/// gutters keep out of.
pub fn chimney_footprint(
    plan: &Plan,
    layout: &Layout,
    chimney: &Chimney,
) -> Option<([Vec2; 4], f32)> {
    let faces = surfaces(plan, layout);
    let placed = chimney.place(plan, layout, &faces)?;
    Some((
        chimney.corners(placed.middle, placed.along, placed.out),
        placed.top,
    ))
}

/// What `chimney` makes in `plan`.
pub fn chimney_blocks(plan: &Plan, layout: &Layout, chimney: &Chimney) -> Vec<Block> {
    let faces = surfaces(plan, layout);
    let Some(placed) = chimney.place(plan, layout, &faces) else {
        return Vec::new();
    };
    let look = Look::Part {
        wedge: false,
        material: chimney.material,
        color: chimney.color,
        transparency: 0.0,
        place: None,
        variant: chimney.variant.clone(),
    };
    let Placed {
        middle,
        along,
        out,
        outside,
        top,
        roof_high,
        roof_low,
    } = placed;
    let turned = turn(along);
    let at = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
    let (w, d) = (chimney.width, chimney.depth);
    let mut blocks = Vec::new();
    // Where its stack starts: an outside one's on its shoulders, an inside
    // one's under the roof.
    let corbels = corbels(chimney);
    let crown_under = top - CROWN.0;
    let corbel_under = crown_under - corbels;
    let stack_foot = if outside {
        let ground = plan.ground - BELOW_GROUND;
        let base_w = base_width(w);
        let step = (base_w - w) / 2.0;
        let rise = step * SHOULDER_STEEP;
        // Shoulders under the eaves: well below the lowest roof over it,
        // and never under the first floor's ceiling's height.
        let shoulder = roof_low
            .map_or(plan.ground + plan.settings.wall_height * 0.7, |low| {
                low - rise - 1.5
            })
            .max(plan.ground + plan.settings.wall_height * 0.5)
            .min(corbel_under - rise - 1.0);
        let base_middle = middle;
        blocks.push(coursed(Block {
            name: "ChimneyBase",
            center: at(base_middle, (ground + shoulder) / 2.0),
            rotation: turned,
            size: Vec3::new(base_w, shoulder - ground, d),
            look: look.clone(),
        }));
        // A sloped shoulder each side, from the base's edge in to the
        // stack: a wedge whose tall side stands against the stack.
        for side in [-1.0f32, 1.0] {
            let toward = along * side;
            let z = Vec3::new(-toward.x, 0.0, -toward.y);
            let rotation = Quat::from_mat3(&glam::Mat3::from_cols(Vec3::Y.cross(z), Vec3::Y, z));
            blocks.push(Block {
                name: "ChimneyShoulder",
                center: at(
                    middle + toward * (w / 2.0 + step / 2.0),
                    shoulder + rise / 2.0,
                ),
                rotation,
                size: Vec3::new(d, rise, step),
                look: look.as_wedge(),
            });
        }
        shoulder
    } else {
        roof_low.unwrap_or(plan.ground + plan.settings.wall_height) - 1.5
    };
    // Above the roof, a model of its own in place of the stack's top.
    let model_from = roof_low.unwrap_or(stack_foot).max(stack_foot) - 0.5;
    if let Some(model) = &chimney.model {
        blocks.push(coursed(Block {
            name: "ChimneyStack",
            center: at(middle, (stack_foot + model_from) / 2.0),
            rotation: turned,
            size: Vec3::new(w, (model_from - stack_foot).max(0.05), d),
            look: look.clone(),
        }));
        blocks.push(Block {
            name: "Chimney",
            center: at(middle, (model_from + top) / 2.0),
            rotation: turn(out.perp()),
            size: Vec3::new(w, top - model_from, d),
            look: Look::Model(model.clone()),
        });
    } else {
        blocks.push(coursed(Block {
            name: "ChimneyStack",
            center: at(middle, (stack_foot + crown_under) / 2.0),
            rotation: turned,
            size: Vec3::new(w, crown_under - stack_foot, d),
            look: look.clone(),
        }));
        // Corbel courses, each a step further out than the one under it.
        let mut reach = 0.0;
        if chimney.corbel {
            for k in 0..CORBEL_COURSES {
                reach = CORBEL_STEP * (k + 1) as f32;
                let y = corbel_under + COURSE * k as f32;
                blocks.push(coursed(Block {
                    name: "ChimneyCorbel",
                    center: at(middle, y + COURSE / 2.0),
                    rotation: turned,
                    size: Vec3::new(w + reach * 2.0, COURSE, d + reach * 2.0),
                    look: look.clone(),
                }));
            }
        }
        let crown = Look::Part {
            wedge: false,
            material: Material::Concrete,
            color: Color3::new(0.5, 0.49, 0.46),
            transparency: 0.0,
            place: None,
            variant: None,
        };
        let crown_reach = reach + CROWN.1;
        blocks.push(Block {
            name: "ChimneyCrown",
            center: at(middle, crown_under + CROWN.0 / 2.0),
            rotation: turned,
            size: Vec3::new(w + crown_reach * 2.0, CROWN.0, d + crown_reach * 2.0),
            look: crown,
        });
        blocks.extend(flues(chimney, middle, along, top, turned));
    }
    // Flashing where the roof meets it, and a cricket on its high side.
    if roof_high.is_some() {
        // The covering's courses, for the step flashing.
        let exposure = plan
            .roofs
            .iter()
            .map(|roof| roof.covering.courses())
            .find(|&courses| courses > 0)
            .map_or(STEP_EXPOSURE, |courses| TILE_SIZE / courses as f32);
        blocks.extend(flashing(chimney, &faces, middle, along, out, exposure));
    }
    blocks
}

/// The flues on its crown (`top` high): clay pots or a flue tile, each
/// with a rain cap if it has one.
fn flues(chimney: &Chimney, middle: Vec2, along: Vec2, top: f32, turned: Quat) -> Vec<Block> {
    let mut blocks = Vec::new();
    let across = if chimney.pots > 0 {
        POT.0 * 2.0
    } else {
        FLUE.0
    };
    let room = ((chimney.width + 1e-3) / (across + POT_GAP))
        .floor()
        .max(1.0) as usize;
    let count = chimney.pots.clamp(1, 4).min(room);
    let spacing = chimney.width / count as f32;
    let clay = Color3::new(0.56, 0.28, 0.18);
    for i in 0..count {
        let x = -chimney.width / 2.0 + spacing * (i as f32 + 0.5);
        let foot = middle + along * x;
        let (cap_at, cap_half) = if chimney.pots > 0 {
            let tall = POT.1 * (1.0 + POT_TALLER * (i % 2) as f32);
            blocks.push(pot(foot, top, tall, clay));
            blocks.push(flaunching(foot, top));
            (top + tall, POT.0 * 1.15)
        } else {
            blocks.push(Block {
                name: "ChimneyFlue",
                center: Vec3::new(foot.x, top + FLUE.1 / 2.0, foot.y),
                rotation: turned,
                size: Vec3::new(FLUE.0, FLUE.1, FLUE.0),
                look: part(Material::Concrete, clay, 0.0),
            });
            // Its dark hole, a hair over its top.
            blocks.push(Block {
                name: "ChimneyFlue",
                center: Vec3::new(foot.x, top + FLUE.1 + 0.002, foot.y),
                rotation: turned,
                size: Vec3::new(FLUE.0 * 0.75, 0.004, FLUE.0 * 0.75),
                look: part(Material::SmoothPlastic, Color3::new(0.03, 0.03, 0.03), 0.0),
            });
            (top + FLUE.1, FLUE.0 / 2.0)
        };
        if chimney.cap {
            blocks.extend(rain_cap(foot, cap_at, cap_half, turned));
        }
    }
    blocks
}

/// A clay pot standing on the crown at `foot` (`top` high): a turned
/// shape, flared at its foot and rim, open at the top.
fn pot(foot: Vec2, top: f32, h: f32, color: Color3) -> Block {
    let r = POT.0;
    // Its outline from the foot up, as (radius, height), then down inside.
    let outline = [
        (r * 1.08, 0.0),
        (r * 1.0, h * 0.08),
        (r * 0.86, h * 0.35),
        (r * 0.84, h * 0.82),
        (r * 0.98, h * 0.9),
        (r * 1.0, h),
        (r * 0.82, h),
        (r * 0.74, h * 0.9),
        (r * 0.7, h * 0.4),
    ];
    let sides = 32;
    let mut mesh = Mesh::default();
    let point = |(radius, y): (f32, f32), k: usize| {
        let a = k as f32 / sides as f32 * std::f32::consts::TAU;
        Vec3::new(
            foot.x + radius * a.cos(),
            top + y,
            foot.y + radius * a.sin(),
        )
    };
    for pair in outline.windows(2) {
        // Shaded smooth round it: each corner's normal square to the
        // outline there, turned round the pot's axis. Going down inside
        // after its rim, the outline's normal looks in.
        let (dr, dy) = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
        let profile = Vec2::new(dy, -dr).normalize_or_zero();
        let normal = |k: usize| {
            let a = k as f32 / sides as f32 * std::f32::consts::TAU;
            Vec3::new(profile.x * a.cos(), profile.y, profile.x * a.sin())
        };
        for k in 0..sides {
            mesh.smooth_quad(
                [
                    point(pair[0], k),
                    point(pair[0], k + 1),
                    point(pair[1], k + 1),
                    point(pair[1], k),
                ],
                [normal(k), normal(k + 1), normal(k + 1), normal(k)],
            );
        }
    }
    // Its dark inside, a little way down.
    let inner = outline[outline.len() - 1];
    let ring: Vec<Vec3> = (0..sides).map(|k| point(inner, k)).collect();
    for k in 0..sides {
        let centre = Vec3::new(foot.x, top + inner.1, foot.y);
        mesh.triangle([centre, ring[k], ring[(k + 1) % sides]], Vec3::Y);
    }
    mesh.block("ChimneyPot", Material::Concrete, color, 0.0)
}

/// The mortar bedding a pot on the crown at `foot` (`top` high): a low
/// cone from round the crown up to the pot's foot.
fn flaunching(foot: Vec2, top: f32) -> Block {
    let (reach, high) = FLAUNCH;
    let (inner, outer) = (POT.0 * 1.0, POT.0 * 1.08 + reach);
    let sides = 20;
    let mut mesh = Mesh::default();
    let point = |radius: f32, y: f32, k: usize| {
        let a = k as f32 / sides as f32 * std::f32::consts::TAU;
        Vec3::new(
            foot.x + radius * a.cos(),
            top + y,
            foot.y + radius * a.sin(),
        )
    };
    for k in 0..sides {
        let quad = [
            point(outer, -0.005, k),
            point(outer, -0.005, k + 1),
            point(inner, high, k + 1),
            point(inner, high, k),
        ];
        let middle = quad.iter().copied().sum::<Vec3>() / 4.0;
        let out = middle - Vec3::new(foot.x, middle.y, foot.y);
        mesh.quad(quad, out + Vec3::Y * out.length());
    }
    mesh.block(
        "ChimneyFlaunching",
        Material::Concrete,
        Color3::new(0.5, 0.49, 0.46),
        0.0,
    )
}

/// A rain cap over a flue whose top is at `at` and `half` across: a
/// screened box under a low hipped lid.
fn rain_cap(foot: Vec2, at: f32, half: f32, turned: Quat) -> Vec<Block> {
    let metal = Color3::new(0.2, 0.2, 0.21);
    let screen = 0.18 / 0.35;
    let side = (half + 0.06) * 2.0;
    let lid_y = at + screen;
    let lid = {
        let mut mesh = Mesh::default();
        let x = turned * Vec3::X;
        let z = turned * Vec3::Z;
        let reach = side / 2.0 + 0.08;
        let c = Vec3::new(foot.x, lid_y, foot.y);
        let corner = |sx: f32, sz: f32| c + x * reach * sx + z * reach * sz;
        let peak = c + Vec3::Y * (reach * 0.45);
        let ring = [
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ];
        for k in 0..4 {
            let (a, b) = (ring[k], ring[(k + 1) % 4]);
            let want = ((a + b) / 2.0 - c).normalize_or_zero() + Vec3::Y;
            mesh.triangle([a, b, peak], want);
            mesh.triangle([a, b, peak], -want);
        }
        mesh.block("ChimneyCap", Material::Metal, metal, 0.0)
    };
    vec![
        Block {
            name: "ChimneyCap",
            center: Vec3::new(foot.x, at + screen / 2.0, foot.y),
            rotation: turned,
            size: Vec3::new(side, screen, side),
            look: part(Material::Metal, metal, 0.55),
        },
        lid,
    ]
}

/// Flashing round the stack where the roof meets it, as a roofer builds
/// it: up each side the roof climbs along, step flashing, one small L
/// piece per course of the covering (`exposure` up the slope), its foot
/// under the course (so not drawn) and its leg up the stack; an apron
/// over the roof below the downhill side and a pan behind the uphill one,
/// each turned up the stack; over all of them a counter flashing let into
/// the brick's bed joints, stepping up a course at a time with the roof;
/// and a cricket on the high side of a wide stack.
fn flashing(
    chimney: &Chimney,
    faces: &[RoofFace],
    middle: Vec2,
    along: Vec2,
    out: Vec2,
    exposure: f32,
) -> Vec<Block> {
    let corners = chimney.corners(middle, along, out);
    let mut mesh = Mesh::default();
    let mut cricket = Mesh::default();
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let length = a.distance(b);
        let samples = ((length / 0.1).ceil() as usize).clamp(4, 64);
        let side_middle = (a + b) / 2.0;
        let normal = (side_middle - middle).normalize_or_zero();
        let side_face = normal * FLASH_OFF;
        // Uphill, out of this side? Then a wide one gets a cricket.
        let uphill = face_at(faces, side_middle + normal * 0.3).map(|f| {
            let up = Vec2::new(f.up_slope.x, f.up_slope.z).normalize_or_zero();
            (up.dot(normal), f)
        });
        if let Some((facing, face)) = uphill
            && facing > 0.7
            && length > CRICKET_WIDE
            && let (Some(ha), Some(hb), Some(hm)) = (
                roof_at(faces, a),
                roof_at(faces, b),
                roof_at(faces, side_middle),
            )
        {
            let horizontal = Vec2::new(face.normal.x, face.normal.z).length();
            let rise = horizontal / face.normal.y.max(0.05);
            let half = length / 2.0;
            let ridge = Vec3::new(side_middle.x, hm + half * rise, side_middle.y);
            let tip = side_middle + normal * half;
            let tip = Vec3::new(
                tip.x,
                roof_at(faces, tip).unwrap_or(hm + half * rise),
                tip.y,
            );
            let (pa, pb) = (Vec3::new(a.x, ha, a.y), Vec3::new(b.x, hb, b.y));
            cricket.triangle([pa, ridge, tip], Vec3::Y);
            cricket.triangle([ridge, pb, tip], Vec3::Y);
        }
        let downhill = uphill.is_some_and(|(facing, _)| facing < -0.7);
        let behind = uphill.is_some_and(|(facing, _)| facing > 0.7);
        let side = (b - a).normalize_or_zero();
        let up = Vec3::new(normal.x, 0.0, normal.y);
        // Along the side (0 to 1), where the roof is under it.
        let roofed: Vec<(f32, f32)> = (0..=samples)
            .filter_map(|k| {
                let t = k as f32 / samples as f32;
                roof_at(faces, a.lerp(b, t)).map(|h| (t, h))
            })
            .collect();
        let at = |t: f32| a.lerp(b, t);
        // `off` out from the face at `t`, and as far on round a corner at
        // either end, so the pieces of two sides meet there over the
        // brick's corner rather than leaving a slot of it showing.
        let out_at = |t: f32, off: f32| {
            let round = if t <= 1e-4 {
                -1.0
            } else if t >= 1.0 - 1e-4 {
                1.0
            } else {
                0.0
            };
            at(t) + normal * off + side * off * round
        };
        let height = |t: f32| height_along(&roofed, t);
        if downhill || behind {
            // The apron below the stack (dressed farther down over the
            // covering and past the corners) or the pan behind it: out
            // over the roof, and turned up the stack's face.
            let (reach, past) = if downhill {
                (APRON_FRONT, APRON)
            } else {
                (APRON, 0.0)
            };
            let mut low = Vec::new();
            for k in 0..=samples {
                let p = a.lerp(b, k as f32 / samples as f32);
                let sideways = match k {
                    0 => -side * past,
                    k if k == samples => side * past,
                    _ => Vec2::ZERO,
                };
                let o = p + normal * reach + sideways;
                let (Some(h), apron) = (roof_at(faces, p), roof_at(faces, o)) else {
                    low.push(None);
                    continue;
                };
                let round = match k {
                    0 => -side * FLASH_OFF,
                    k if k == samples => side * FLASH_OFF,
                    _ => Vec2::ZERO,
                };
                low.push(Some((p + side_face + round, h, o, apron.unwrap_or(h))));
            }
            for pair in low.windows(2) {
                let (Some((p0, h0, o0, a0)), Some((p1, h1, o1, a1))) = (pair[0], pair[1]) else {
                    continue;
                };
                let top = h0.max(h1) + STEP_LEG;
                mesh.quad(
                    [
                        Vec3::new(p0.x, h0 - 0.02, p0.y),
                        Vec3::new(p1.x, h1 - 0.02, p1.y),
                        Vec3::new(p1.x, top, p1.y),
                        Vec3::new(p0.x, top, p0.y),
                    ],
                    up,
                );
                mesh.quad(
                    [
                        Vec3::new(p0.x, h0 + 0.008, p0.y),
                        Vec3::new(p1.x, h1 + 0.008, p1.y),
                        Vec3::new(o1.x, a1 + 0.008, o1.y),
                        Vec3::new(o0.x, a0 + 0.008, o0.y),
                    ],
                    Vec3::Y,
                );
            }
        } else if roofed.len() >= 2 {
            // Step flashing: a piece per course, each from where its
            // course starts up to where the next starts plus the head lap,
            // its low end out over the piece below.
            let course_of = |t: f32| -> f32 {
                let p = at(t);
                let Some(face) = face_at(faces, p) else {
                    return 0.0;
                };
                up_slope_of(face, Vec3::new(p.x, height(t), p.y)) / exposure
            };
            let (first, last) = (roofed[0].0, roofed[roofed.len() - 1].0);
            let mut breaks = vec![first];
            for pair in roofed.windows(2) {
                let (t0, t1) = (pair[0].0, pair[1].0);
                let (c0, c1) = (course_of(t0), course_of(t1));
                let (low, high) = (c0.min(c1), c0.max(c1));
                let mut line = low.floor() + 1.0;
                while line < high {
                    breaks.push(t0 + (t1 - t0) * (line - c0) / (c1 - c0));
                    line += 1.0;
                }
            }
            breaks.push(last);
            // Which way along the side is up the roof.
            let climbs = height(last) >= height(first);
            for (k, pair) in breaks.windows(2).enumerate() {
                let (mut t0, mut t1) = (pair[0], pair[1]);
                if t1 - t0 < 1e-4 {
                    continue;
                }
                // Run on under the next piece up by the head lap.
                let lap = STEP_HEADLAP / length.max(1e-3);
                if climbs {
                    t1 = (t1 + lap).min(last);
                } else {
                    t0 = (t0 - lap).max(first);
                }
                let off = |t: f32, high_end: bool| {
                    out_at(t, FLASH_OFF + if high_end { 0.0 } else { STEP_LAP_OUT })
                };
                let (p0, p1) = (off(t0, !climbs), off(t1, climbs));
                let (h0, h1) = (height(t0), height(t1));
                let turn = if k % 2 == 0 { STEP_TURN } else { -STEP_TURN };
                let lit = up * turn.cos() + Vec3::new(side.x, 0.0, side.y) * turn.sin();
                mesh.smooth_quad(
                    [
                        Vec3::new(p0.x, h0 - 0.02, p0.y),
                        Vec3::new(p1.x, h1 - 0.02, p1.y),
                        Vec3::new(p1.x, h1 + STEP_LEG, p1.y),
                        Vec3::new(p0.x, h0 + STEP_LEG, p0.y),
                    ],
                    [lit; 4],
                );
            }
        }
        // The counter flashing over them all: its top let into a bed
        // joint, stepping up a course at a time as the roof climbs along
        // the side, its foot following the roof a little over it and
        // kicked out.
        if roofed.len() >= 2 {
            let top_at = |t: f32| on_joint(height(t) + FLASH_UP, FLASH_STEP);
            let (first, last) = (roofed[0].0, roofed[roofed.len() - 1].0);
            let mut breaks = vec![first];
            for pair in roofed.windows(2) {
                let ((t0, h0), (t1, h1)) = (pair[0], pair[1]);
                let (y0, y1) = (h0 + FLASH_UP, h1 + FLASH_UP);
                if (y1 - y0).abs() < 1e-6 {
                    continue;
                }
                // Where it crosses each joint: there the top steps.
                let (low, high) = (y0.min(y1), y0.max(y1));
                let mut joint = on_joint(low, FLASH_STEP);
                while joint < high {
                    breaks.push(t0 + (t1 - t0) * (joint - y0) / (y1 - y0));
                    joint += FLASH_STEP;
                }
            }
            breaks.push(last);
            breaks.sort_by(f32::total_cmp);
            let (down, out_by) = (COUNTER_KICK.0, normal * COUNTER_KICK.1);
            for pair in breaks.windows(2) {
                let (t0, t1) = (pair[0], pair[1]);
                if t1 - t0 < 1e-4 {
                    continue;
                }
                let top = top_at((t0 + t1) / 2.0);
                let (q0, q1) = (out_at(t0, COUNTER_OFF), out_at(t1, COUNTER_OFF));
                let (f0, f1) = (
                    height(t0) + COUNTER_CLEAR + down,
                    height(t1) + COUNTER_CLEAR + down,
                );
                let point = |q: Vec2, y: f32| Vec3::new(q.x, y, q.y);
                mesh.quad(
                    [point(q0, f0), point(q1, f1), point(q1, top), point(q0, top)],
                    up,
                );
                mesh.quad(
                    [
                        point(q0 + out_by, f0 - down),
                        point(q1 + out_by, f1 - down),
                        point(q1, f1),
                        point(q0, f0),
                    ],
                    up - Vec3::Y,
                );
            }
        }
    }
    let mut blocks = Vec::new();
    if !mesh.is_empty() {
        blocks.push(sheet_metal(mesh.block(
            "ChimneyFlashing",
            Material::Plastic,
            FLASHING_TINT,
            0.0,
        )));
    }
    if !cricket.is_empty() {
        blocks.push(sheet_metal(cricket.block(
            "ChimneyCricket",
            Material::Plastic,
            FLASHING_TINT,
            0.0,
        )));
    }
    blocks
}

/// What the flashing's galvanized steel is tinted: a little darker than
/// new, as flashing a few winters old is (so its flat apron
/// doesn't mirror the sky as brightly as new zinc does).
const FLASHING_TINT: Color3 = Color3::new(0.68, 0.69, 0.7);

/// `block` (a flashing or a cricket) in the galvanized steel the
/// roadside steel is drawn in (`road_props::GALVANIZED_MATERIAL`: zinc
/// spangle, soft mottling, a dull sheen that varies with them, oxide runs
/// down the picture), written into a project by the editor the first time
/// a piece names it. Bare shiny Metal mirrored the sky and what's round it
/// (a cricket facing the stack showed its brick), and a flat grey read as
/// plastic. Its texture is laid on each face from where it is, U level
/// along the face and V down it, one copy every `TILE_SIZE` units, so the
/// pieces of a run share one sheet and its runs go down the slope.
fn sheet_metal(mut block: Block) -> Block {
    let center = block.center;
    if let Look::Swept(swept) = &mut block.look {
        let swept = Arc::make_mut(swept);
        swept.variant = Some(crate::road_props::GALVANIZED_MATERIAL.to_owned());
        let body = &mut swept.body;
        for (uv, (p, n)) in body
            .uvs
            .iter_mut()
            .zip(body.positions.iter().zip(&body.normals))
        {
            let (p, n) = (center + Vec3::from(*p), Vec3::from(*n));
            let u = Vec3::Y.cross(n).try_normalize().unwrap_or(Vec3::X);
            let down = u.cross(n);
            *uv = [p.dot(u) / TILE_SIZE, p.dot(down) / TILE_SIZE];
        }
    }
    block
}

/// The roof's height at `t` along a side, from the `roofed` samples (`t`
/// and the height there, in order) either side of it.
fn height_along(roofed: &[(f32, f32)], t: f32) -> f32 {
    let Some(k) = roofed.iter().position(|&(at, _)| at >= t) else {
        return roofed.last().map_or(0.0, |&(_, h)| h);
    };
    if k == 0 {
        return roofed[0].1;
    }
    let ((t0, h0), (t1, h1)) = (roofed[k - 1], roofed[k]);
    h0 + (h1 - h0) * ((t - t0) / (t1 - t0).max(1e-6))
}

/// How far up `face`'s slope `p` (on it) is from where its covering's
/// courses start: as the covering lays them (`roofing.rs`, from the eave
/// line less how far up it already is).
fn up_slope_of(face: &RoofFace, p: Vec3) -> f32 {
    let n = face.normal.normalize_or_zero();
    let v = (Vec3::Y - n * n.y).normalize_or_zero();
    (p - (face.eave[0] - v * face.climbed)).dot(v)
}

/// Faces (flat-shaded, or smooth with their own normals) gathered into
/// one swept block.
#[derive(Default)]
struct Mesh {
    body: Body,
    low: Option<Vec3>,
    high: Option<Vec3>,
}

impl Mesh {
    fn is_empty(&self) -> bool {
        self.body.indices.is_empty()
    }

    /// A face through `points` (a flat polygon), turned to face `want`.
    fn face(&mut self, points: &[Vec3], want: Vec3) {
        let mut points = points.to_vec();
        let mut n = Vec3::ZERO;
        for k in 1..points.len() - 1 {
            n += (points[k] - points[0]).cross(points[k + 1] - points[0]);
        }
        if n.length_squared() < 1e-12 {
            return;
        }
        if n.dot(want) < 0.0 {
            points.reverse();
            n = -n;
        }
        let n = n.normalize();
        let first = self.body.positions.len() as u32;
        for p in &points {
            self.body.positions.push(p.to_array());
            self.body.normals.push(n.to_array());
            self.body.uvs.push([0.0, 0.0]);
            self.low = Some(self.low.map_or(*p, |l| l.min(*p)));
            self.high = Some(self.high.map_or(*p, |h| h.max(*p)));
        }
        for k in 1..points.len() as u32 - 1 {
            self.body.indices.extend([first, first + k, first + k + 1]);
        }
    }

    fn quad(&mut self, points: [Vec3; 4], want: Vec3) {
        self.face(&points, want);
    }

    /// A quad shaded smooth: each corner with its own `normals`, turned to
    /// face the way they do.
    fn smooth_quad(&mut self, mut points: [Vec3; 4], mut normals: [Vec3; 4]) {
        let n = (points[1] - points[0]).cross(points[2] - points[0])
            + (points[2] - points[0]).cross(points[3] - points[0]);
        if n.length_squared() < 1e-12 {
            return;
        }
        if n.dot(normals.iter().copied().sum::<Vec3>()) < 0.0 {
            points.reverse();
            normals.reverse();
        }
        let first = self.body.positions.len() as u32;
        for (p, n) in points.iter().zip(normals) {
            self.body.positions.push(p.to_array());
            self.body.normals.push(n.normalize_or_zero().to_array());
            self.body.uvs.push([0.0, 0.0]);
            self.low = Some(self.low.map_or(*p, |l| l.min(*p)));
            self.high = Some(self.high.map_or(*p, |h| h.max(*p)));
        }
        self.body
            .indices
            .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }

    fn triangle(&mut self, points: [Vec3; 3], want: Vec3) {
        self.face(&points, want);
    }

    /// Its block, the positions moved round the block's centre.
    fn block(
        mut self,
        name: &'static str,
        material: Material,
        color: Color3,
        transparency: f32,
    ) -> Block {
        let (low, high) = (
            self.low.unwrap_or(Vec3::ZERO),
            self.high.unwrap_or(Vec3::ZERO),
        );
        let center = (low + high) / 2.0;
        for p in &mut self.body.positions {
            *p = (Vec3::from(*p) - center).to_array();
        }
        // One convex piece: its box.
        let (l, h) = (low - center, high - center);
        self.body.pieces = vec![
            (0..8)
                .map(|k| {
                    let pick = |bit: usize, a: f32, b: f32| if k & bit == 0 { a } else { b };
                    [pick(1, l.x, h.x), pick(2, l.y, h.y), pick(4, l.z, h.z)]
                })
                .collect(),
        ];
        Block {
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
                variant: None,
                transparency,
                wire: None,
                dull: false,
            })),
        }
    }
}
