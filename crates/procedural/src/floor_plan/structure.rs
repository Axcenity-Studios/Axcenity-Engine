//! Columns and beams (world building; Paul's building list, item 7): a
//! **PlanColumn** stands at its `Point` on the plan, from `Base` up to
//! `Height` (0: as high as the plan's walls), square or round, with a
//! base and a cap unless `Trim` is off; a **PlanBeam** runs from `Start`
//! to `End` with its top at `Top` (0: the walls' tops), `Depth` deep and
//! `Width` wide, for a porch's header, an open plan's span or exposed
//! ceiling beams.
//!
//! A column with no height of its own stands up under the lowest beam
//! passing over it (or stairs or a ramp, `undersides::over`), else up to
//! the walls' tops, so a porch's posts carry its header.
//!
//! A round column is turned (`mesh_edit::profile::revolve`) from one
//! section: a torus-like base, a shaft narrowing a little towards its top
//! (entasis, as classical columns do), and a cap. A square one is three
//! boxes. Both collide as their pieces do.

use std::sync::Arc;

use axcenity_mesh_edit::profile;
use glam::DVec2;

use super::*;
use crate::building::Swept;

/// What a column's shaft is like across.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnShape {
    Square,
    Round,
}

impl ColumnShape {
    pub const ALL: [ColumnShape; 2] = [ColumnShape::Square, ColumnShape::Round];

    pub fn name(self) -> &'static str {
        match self {
            ColumnShape::Square => "Square",
            ColumnShape::Round => "Round",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> ColumnShape {
        match value {
            Some(Value::EnumItem(item)) if item.item == "Round" => ColumnShape::Round,
            _ => ColumnShape::Square,
        }
    }
}

/// One PlanColumn, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub id: InstanceId,
    pub at: Vec2,
    /// Units up its foot stands.
    pub base: f32,
    /// Its own height; 0 for as high as the plan's walls.
    pub height: f32,
    pub width: f32,
    pub shape: ColumnShape,
    /// Whether it has a base and a cap.
    pub trim: bool,
    pub material: Material,
    /// A material file it's drawn with instead, if any.
    pub variant: Option<String>,
    pub color: Color3,
}

impl Column {
    /// How high its top is, on the plan: its own height's, or else up
    /// under the lowest beam over it, or else the walls' tops.
    pub fn top(&self, plan: &Plan) -> f32 {
        if self.height > 0.0 {
            return self.base + self.height;
        }
        let under_beam = plan
            .beams
            .iter()
            .filter(|beam| beam.over(self.at, self.width / 2.0))
            .map(|beam| beam.top(plan) - beam.depth)
            .filter(|&bottom| bottom > self.base)
            .fold(f32::MAX, f32::min);
        // Stair styles and undersides: or up under stairs or a ramp over
        // it (a support placed by hand), if they're lower.
        let under_beam = under_beam.min(super::undersides::over(
            plan,
            self.at,
            self.base,
            self.width / 2.0,
        ));
        let top = if under_beam < f32::MAX {
            under_beam
        } else {
            plan.settings.wall_height
        };
        top.max(self.base + 0.1)
    }
}

/// One PlanBeam, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Beam {
    pub id: InstanceId,
    pub start: Vec2,
    pub end: Vec2,
    /// How high its top is; 0 for the walls' tops.
    pub top: f32,
    pub depth: f32,
    pub width: f32,
    pub material: Material,
    /// A material file it's drawn with instead, if any.
    pub variant: Option<String>,
    pub color: Color3,
}

impl Beam {
    /// Whether it passes over `at`, within `reach` of its side.
    fn over(&self, at: Vec2, reach: f32) -> bool {
        let line = self.end - self.start;
        let along = ((at - self.start).dot(line) / line.length_squared().max(1e-6)).clamp(0.0, 1.0);
        (self.start + line * along).distance(at) <= self.width / 2.0 + reach
    }

    /// How high its top is, on the plan.
    pub fn top(&self, plan: &Plan) -> f32 {
        if self.top > 0.0 {
            self.top
        } else {
            plan.settings.wall_height
        }
    }
}

/// How much wider than the shaft a column's base and cap are.
pub(super) const FLARE: f32 = 1.3;
/// A column's base and cap, as parts of its width tall.
const BASE_HEIGHT: f32 = 0.45;
const CAP_HEIGHT: f32 = 0.35;
/// A round shaft's top, as a part of its foot's width (entasis).
const NARROWING: f32 = 0.88;

/// The pieces `column` is made of.
pub fn column_blocks(plan: &Plan, column: &Column) -> Vec<Block> {
    let look = part(column.material, column.color, 0.0).with_variant(column.variant.as_deref());
    let (low, high) = (column.base, column.top(plan));
    let w = column.width;
    // Trims fit only if the shaft keeps some height between them.
    let trims = column.trim && high - low > (BASE_HEIGHT + CAP_HEIGHT) * w * 1.5;
    let (base, cap) = if trims {
        (BASE_HEIGHT * w, CAP_HEIGHT * w)
    } else {
        (0.0, 0.0)
    };
    let at = column.at;
    match column.shape {
        ColumnShape::Square => {
            let block = |name, (from, to): (f32, f32), across: f32| Block {
                name,
                center: Vec3::new(at.x, (from + to) / 2.0, at.y),
                rotation: Quat::IDENTITY,
                size: Vec3::new(across, to - from, across),
                look: look.clone(),
            };
            let mut out = vec![block("Column", (low + base, high - cap), w)];
            if trims {
                out.push(block("ColumnBase", (low, low + base), w * FLARE));
                out.push(block("ColumnCap", (high - cap, high), w * FLARE));
            }
            out
        }
        ColumnShape::Round => {
            let r = (w / 2.0) as f64;
            let (base, cap, h) = (base as f64, cap as f64, (high - low) as f64);
            let wide = r * FLARE as f64;
            let top = r * NARROWING as f64;
            // From the axis at the top, out and down, back in at the foot.
            let mut section = vec![DVec2::new(0.0, h)];
            if trims {
                section.extend([
                    DVec2::new(wide, h),
                    DVec2::new(wide, h - cap * 0.45),
                    DVec2::new(top * 1.08, h - cap),
                    DVec2::new(top, h - cap * 1.1),
                    DVec2::new(r, base * 1.1),
                    DVec2::new(r * 1.12, base),
                    DVec2::new(wide, base * 0.55),
                    DVec2::new(wide, 0.0),
                ]);
            } else {
                section.extend([DVec2::new(top, h), DVec2::new(r, 0.0)]);
            }
            section.push(DVec2::ZERO);
            turned("Column", &section, Vec3::new(at.x, low, at.y), &look)
                .into_iter()
                .collect()
        }
    }
}

/// `section` turned round the upright line through `foot`, as a block
/// named `name` drawn as `look` says, colliding as its hull.
fn turned(name: &'static str, section: &[DVec2], foot: Vec3, look: &Look) -> Option<Block> {
    let Look::Part {
        material,
        color,
        variant,
        ..
    } = look
    else {
        return None;
    };
    let mut body = profile::revolve(section, 4.0).ok()?;
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    if low.x > high.x {
        return None;
    }
    let middle = (low + high) / 2.0;
    for p in &mut body.positions {
        *p = (Vec3::from(*p) - middle).into();
    }
    body.pieces = vec![body.positions.clone()];
    Some(Block {
        name,
        center: foot + middle,
        rotation: Quat::IDENTITY,
        size: (high - low).max(Vec3::splat(0.01)),
        look: Look::Swept(Arc::new(Swept {
            body,
            path: vec![
                Vec3::new(0.0, low.y - middle.y, 0.0),
                Vec3::new(0.0, high.y - middle.y, 0.0),
            ],
            closed: false,
            material: *material,
            color: *color,
            variant: variant.clone(),
            transparency: 0.0,
            wire: None,
            dull: false,
        })),
    })
}

/// The piece `beam` is.
pub fn beam_blocks(plan: &Plan, beam: &Beam) -> Vec<Block> {
    let look = part(beam.material, beam.color, 0.0).with_variant(beam.variant.as_deref());
    let y = beam.top(plan) - beam.depth / 2.0;
    let at = |p: Vec2| Vec3::new(p.x, y, p.y);
    railings::beam(
        "Beam",
        at(beam.start),
        at(beam.end),
        (beam.width, beam.depth),
        &look,
    )
    .into_iter()
    .collect()
}
