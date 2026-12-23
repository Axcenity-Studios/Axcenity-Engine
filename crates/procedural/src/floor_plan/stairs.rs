//! What a PlanStair makes (world building stage 3), and the holes stairs
//! cut in floors and ceilings.
//!
//! Stairs climb `Rise` (by default to the floor of the level above: the
//! plan's `WallHeight` and `FloorThickness`) in risers all the same
//! height, none taller than `StepHeight`. The last riser reaches the floor
//! above, so there's one tread fewer than risers. Straight, L and U
//! stairs are solid steps standing on the floor; L and U ones climb half
//! way to a landing and turn there (a quarter or half turn, `Turn` Left
//! or Right as seen walking up them). A spiral winds once round a post at
//! `Start`, its treads reaching out to `End`.
//!
//! A level above is a FloorPlan inside this one: its floors leave a
//! stairwell over each of these stairs ([`Stair::well`]), and so do this
//! plan's ceilings. Floors and ceilings with a hole in them are cut into
//! convex pieces ([`holed_slab`]).

use super::*;

/// Units thick: a spiral's treads.
const TREAD: f32 = 0.3;
/// Units across: a spiral's post.
const POST: f32 = 0.6;
/// The narrowest a spiral may be, in units from its post's middle.
const SMALLEST_SPIRAL: f32 = 1.5;

/// The shape of a PlanStair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StairShape {
    Straight,
    /// A quarter turn at a landing half way up.
    L,
    /// A half turn at a landing half way up, the second flight running
    /// back beside the first.
    U,
    Spiral,
}

impl StairShape {
    pub const ALL: [StairShape; 4] = [
        StairShape::Straight,
        StairShape::L,
        StairShape::U,
        StairShape::Spiral,
    ];

    /// Its name, as `PlanStairShape` has it.
    pub fn name(self) -> &'static str {
        match self {
            StairShape::Straight => "Straight",
            StairShape::L => "L",
            StairShape::U => "U",
            StairShape::Spiral => "Spiral",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> StairShape {
        match value {
            Some(Value::EnumItem(item)) => StairShape::ALL
                .into_iter()
                .find(|shape| shape.name() == item.item)
                .unwrap_or(StairShape::Straight),
            _ => StairShape::Straight,
        }
    }
}

/// One PlanStair, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Stair {
    pub id: InstanceId,
    pub start: Vec2,
    pub end: Vec2,
    pub shape: StairShape,
    /// It turns left (seen walking up), or winds that way.
    pub turn_left: bool,
    pub width: f32,
    /// Units it climbs.
    pub rise: f32,
    pub step_height: f32,
    pub material: Material,
    /// A material file it's drawn with instead, if any.
    pub variant: Option<String>,
    pub color: Color3,
}

impl Stair {
    /// How many risers it has, each `rise / risers` tall.
    pub fn risers(&self) -> u32 {
        (self.rise / self.step_height).ceil().clamp(2.0, 400.0) as u32
    }

    /// The way up its first flight, and that flight's length.
    fn first_flight(&self) -> Option<(Vec2, f32)> {
        let run = self.end - self.start;
        let length = run.length();
        (length > 0.1).then(|| (run / length, length))
    }

    /// The way it turns at its landing, from going `d`.
    fn turn(&self, d: Vec2) -> Vec2 {
        turn_of(self.turn_left, d)
    }

    /// The treads of an L's or U's two flights: as many as there are
    /// risers less two (the landing and the last riser up to the floor).
    fn split(&self) -> (u32, u32) {
        let treads = self.risers() - 2;
        let first = treads / 2;
        (first, treads - first)
    }

    /// The hole it needs in the floor above, on its plan, corners
    /// anticlockwise: see [`well`].
    pub fn well(&self) -> Option<[Vec2; 4]> {
        well(
            self.shape,
            self.turn_left,
            (self.start, self.end),
            self.width,
        )
    }
}

/// The way stairs going `d` turn at their landing.
fn turn_of(turn_left: bool, d: Vec2) -> Vec2 {
    // With Y down on the plan (as the editor shows it), a turn to the
    // left is towards `-perp`.
    if turn_left { -d.perp() } else { d.perp() }
}

/// The hole stairs of `shape` from `start` (to `end`, `width` wide) need
/// in the floor above, on their plan, corners anticlockwise: over the
/// whole of straight, U and spiral stairs, and over an L's landing and
/// upper flight. `None` if they're too short to be stairs.
pub fn well(
    shape: StairShape,
    turn_left: bool,
    (start, end): (Vec2, Vec2),
    w: f32,
) -> Option<[Vec2; 4]> {
    let run = end - start;
    let length = run.length();
    if length <= 0.1 {
        return None;
    }
    let d = run / length;
    let t = turn_of(turn_left, d);
    let (frame, x, z) = match shape {
        StairShape::Straight => (
            Frame {
                origin: start,
                x: d,
                z: d.perp(),
            },
            (0.0, length),
            (-w / 2.0, w / 2.0),
        ),
        StairShape::L => (
            Frame {
                origin: end,
                x: d,
                z: t,
            },
            (0.0, w),
            (-w / 2.0, w / 2.0 + length),
        ),
        StairShape::U => (
            Frame {
                origin: end,
                x: d,
                z: t,
            },
            (-length, w),
            (-w / 2.0, w * 1.5),
        ),
        StairShape::Spiral => {
            let reach = length.max(SMALLEST_SPIRAL);
            (
                Frame {
                    origin: start,
                    x: Vec2::X,
                    z: Vec2::Y,
                },
                (-reach, reach),
                (-reach, reach),
            )
        }
    };
    let at = |a: f32, b: f32| frame.origin + frame.x * a + frame.z * b;
    let mut corners = [at(x.0, z.0), at(x.1, z.0), at(x.1, z.1), at(x.0, z.1)];
    if area(&corners) < 0.0 {
        corners.reverse();
    }
    Some(corners)
}

/// Solid steps for a flight from `from` going `d` for `length`, `width`
/// wide: `treads` of them, the first one's top `first + 1` risers up.
#[allow(clippy::too_many_arguments)]
fn flight(
    out: &mut Vec<Block>,
    from: Vec2,
    d: Vec2,
    length: f32,
    width: f32,
    (treads, first): (u32, u32),
    riser: f32,
    look: &Look,
) {
    if treads == 0 {
        return;
    }
    let frame = Frame {
        origin: from,
        x: d,
        z: d.perp(),
    };
    let going = length / treads as f32;
    for k in 0..treads {
        let top = (first + k + 1) as f32 * riser;
        out.extend(frame.block(
            "Step",
            (going * k as f32, going * (k + 1) as f32),
            (0.0, top),
            (-width / 2.0, width / 2.0),
            look,
        ));
    }
}

/// What `stair` makes, on the plan.
pub fn stair_blocks(stair: &Stair) -> Vec<Block> {
    let Some((d, length)) = stair.first_flight() else {
        return Vec::new();
    };
    let look = part(stair.material, stair.color, 0.0).with_variant(stair.variant.as_deref());
    let risers = stair.risers();
    let riser = stair.rise / risers as f32;
    let w = stair.width;
    let mut out = Vec::new();
    match stair.shape {
        StairShape::Straight => {
            flight(
                &mut out,
                stair.start,
                d,
                length,
                w,
                (risers - 1, 0),
                riser,
                &look,
            );
        }
        StairShape::L | StairShape::U => {
            let (first, second) = stair.split();
            let t = stair.turn(d);
            flight(
                &mut out,
                stair.start,
                d,
                length,
                w,
                (first, 0),
                riser,
                &look,
            );
            let landing = Frame {
                origin: stair.end,
                x: d,
                z: t,
            };
            let top = (first + 1) as f32 * riser;
            let (across, from, way) = if stair.shape == StairShape::L {
                (
                    (-w / 2.0, w / 2.0),
                    stair.end + d * w / 2.0 + t * w / 2.0,
                    t,
                )
            } else {
                ((-w / 2.0, w * 1.5), stair.end + t * w, -d)
            };
            out.extend(landing.block("Landing", (0.0, w), (0.0, top), across, &look));
            flight(
                &mut out,
                from,
                way,
                length,
                w,
                (second, first + 1),
                riser,
                &look,
            );
        }
        StairShape::Spiral => {
            let reach = length.max(SMALLEST_SPIRAL);
            let treads = risers - 1;
            let step = std::f32::consts::TAU / risers as f32;
            // A left turn seen from above with Y down is clockwise with
            // Y up, the way angles run.
            let sign = if stair.turn_left { -1.0 } else { 1.0 };
            let first = d.y.atan2(d.x);
            let half = (reach * (step / 2.0).tan() * 1.05).min(reach);
            for k in 0..treads {
                let angle = first + sign * step * (k as f32 + 0.5);
                let out_from_post = Vec2::new(angle.cos(), angle.sin());
                let frame = Frame {
                    origin: stair.start,
                    x: out_from_post,
                    z: out_from_post.perp(),
                };
                let top = (k + 1) as f32 * riser;
                out.extend(frame.block(
                    "Step",
                    (POST / 2.0, reach),
                    ((top - TREAD).max(0.0), top),
                    (-half, half),
                    &look,
                ));
            }
            let post = Frame {
                origin: stair.start,
                x: Vec2::X,
                z: Vec2::Y,
            };
            out.extend(post.block(
                "Post",
                (-POST / 2.0, POST / 2.0),
                (0.0, stair.rise),
                (-POST / 2.0, POST / 2.0),
                &look,
            ));
        }
    }
    out.truncate(MAX_BLOCKS);
    out
}

/// The part of the convex polygon `piece` to the left of `a` to `b`
/// (seen with Y up).
fn clip(piece: &[Vec2], a: Vec2, b: Vec2) -> Vec<Vec2> {
    let side = |p: Vec2| (b - a).perp_dot(p - a);
    let mut out = Vec::new();
    for i in 0..piece.len() {
        let (p, q) = (piece[i], piece[(i + 1) % piece.len()]);
        let (sp, sq) = (side(p), side(q));
        if sp >= 0.0 {
            out.push(p);
        }
        if (sp >= 0.0) != (sq >= 0.0) {
            out.push(p + (q - p) * (sp / (sp - sq)));
        }
    }
    out
}

/// The convex `piece` with the convex `hole` (both anticlockwise) taken
/// out, as convex pieces.
fn subtract(piece: Vec<Vec2>, hole: &[Vec2; 4]) -> Vec<Vec<Vec2>> {
    let mut inside = piece;
    let mut out = Vec::new();
    for i in 0..4 {
        let (a, b) = (hole[i], hole[(i + 1) % 4]);
        let outer = clip(&inside, b, a);
        if outer.len() >= 3 && area(&outer).abs() > 1e-4 {
            out.push(outer);
        }
        inside = clip(&inside, a, b);
        if inside.len() < 3 {
            break;
        }
    }
    out
}

/// A slab over `outline` (anticlockwise) from `bottom`, `thickness`
/// thick, with `holes` (stairwells) left out.
pub(super) fn holed_slab(
    name: &'static str,
    outline: &[Vec2],
    (bottom, thickness): (f32, f32),
    holes: &[[Vec2; 4]],
    look: &Look,
) -> Vec<Block> {
    let (low, high) = outline.iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(low, high), p| (low.min(*p), high.max(*p)),
    );
    let holes: Vec<&[Vec2; 4]> = holes
        .iter()
        .filter(|hole| {
            hole.iter().any(|p| p.x > low.x)
                && hole.iter().any(|p| p.x < high.x)
                && hole.iter().any(|p| p.y > low.y)
                && hole.iter().any(|p| p.y < high.y)
        })
        .collect();
    if holes.is_empty() {
        return slab_blocks(
            name,
            outline,
            bottom,
            thickness,
            is_rectangle(outline),
            look,
        );
    }
    let mut pieces: Vec<Vec<Vec2>> = triangulate(outline)
        .into_iter()
        .map(|triangle| triangle.to_vec())
        .collect();
    for hole in holes {
        pieces = pieces
            .into_iter()
            .flat_map(|piece| subtract(piece, hole))
            .collect();
    }
    let wedge = as_wedge(look);
    let lift = |p: Vec2| Vec3::new(p.x, bottom + thickness / 2.0, p.y);
    let mut out = Vec::new();
    for piece in pieces {
        for i in 1..piece.len() - 1 {
            let (a, b, c) = (piece[0], piece[i], piece[i + 1]);
            if (b - a).perp_dot(c - a).abs() < 1e-4 {
                continue;
            }
            for (center, rotation, size) in triangle_wedges(lift(a), lift(b), lift(c), thickness) {
                out.push(Block {
                    name,
                    center,
                    rotation,
                    size,
                    look: wedge.clone(),
                });
            }
        }
    }
    out
}
