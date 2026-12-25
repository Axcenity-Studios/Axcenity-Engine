//! Shaped openings (world building): a PlanOpening's `Top` gives its hole
//! a shallow (segmental) arch, a half round, a pointed (Gothic) arch, or
//! makes the whole hole a circle (an ellipse when it isn't square).
//! `TopRise` is how far an arch rises over the straight sides below it.
//!
//! A shaped hole is still cut out of its wall as its box (`Plan::hole`,
//! from `from` to `to` along and `sill` to `top` up), so every wall piece
//! cut round holes keeps working. What the shape leaves of the box is
//! filled back in with spandrels: the box minus the shape, pushed through
//! the wall (and through each skin on its faces), as one mesh each.
//!
//! An arched window or door is its usual rectangular self up to the
//! arch's spring line (where the curve starts), the head of its frame
//! there a transom bar, with a curved frame round the arch and fixed glass
//! in it (a fanlight), its bars clipped to the curve. A door's casing
//! follows the arch. A circle is one fixed light in a round frame: only
//! a rectangular window opens, so a circle window doesn't, and a door
//! takes a circle as a half round.

use std::sync::Arc;

use axcenity_mesh_edit::profile::{self, Body, Extrusion};
use glam::DVec2;

use super::*;
use crate::building::{Swept, TILE_SIZE};

/// Points along a half circle (fewer along a flatter arch).
const STEPS: usize = 24;
/// Two points closer than this, or a point this close to a box's side,
/// are on it.
const ON: f32 = 1e-3;
/// The lowest rise an arch is drawn with: flatter is flat.
const FLATTEST: f32 = 0.05;

/// The shape of an opening's top (`PlanOpeningTop`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpeningTop {
    /// Square, as every opening was before.
    #[default]
    Flat,
    /// A shallow arc of a circle (a segmental arch).
    Segmental,
    /// A half round (a half ellipse when it rises more or less than half
    /// its width).
    Round,
    /// Two arcs meeting in a point (a Gothic or lancet arch).
    Pointed,
    /// The whole opening a circle, or an ellipse in a box that isn't
    /// square.
    Circle,
    /// Any outline of points and bent edges in its box (`ShapePoints`,
    /// [`super::free_shape`]).
    Free,
}

impl OpeningTop {
    pub const ALL: [OpeningTop; 6] = [
        OpeningTop::Flat,
        OpeningTop::Segmental,
        OpeningTop::Round,
        OpeningTop::Pointed,
        OpeningTop::Circle,
        OpeningTop::Free,
    ];

    /// Its name, as `PlanOpeningTop` has it.
    pub fn name(self) -> &'static str {
        match self {
            OpeningTop::Flat => "Flat",
            OpeningTop::Segmental => "Segmental",
            OpeningTop::Round => "Round",
            OpeningTop::Pointed => "Pointed",
            OpeningTop::Circle => "Circle",
            OpeningTop::Free => "Free",
        }
    }

    /// Its name for people.
    pub fn label(self) -> &'static str {
        match self {
            OpeningTop::Flat => "Flat",
            OpeningTop::Segmental => "Shallow arch",
            OpeningTop::Round => "Half round",
            OpeningTop::Pointed => "Pointed",
            OpeningTop::Circle => "Circle",
            OpeningTop::Free => "Free shape",
        }
    }

    /// Whether its top is an arch over straight sides (which `TopRise`
    /// sets the height of).
    pub fn is_arch(self) -> bool {
        matches!(
            self,
            OpeningTop::Segmental | OpeningTop::Round | OpeningTop::Pointed
        )
    }

    /// The rise an arch of this shape `width` wide has when `TopRise` is
    /// 0 (the default): a sixth of its width for a shallow arch, half for
    /// a half round, three quarters for a pointed arch.
    pub fn natural_rise(self, width: f32) -> f32 {
        match self {
            OpeningTop::Segmental => width / 6.0,
            OpeningTop::Round => width / 2.0,
            OpeningTop::Pointed => width * 0.75,
            OpeningTop::Flat | OpeningTop::Circle | OpeningTop::Free => 0.0,
        }
    }

    pub(in crate::floor_plan) fn of(value: Option<&Value>) -> OpeningTop {
        match value {
            Some(Value::EnumItem(item)) => OpeningTop::ALL
                .into_iter()
                .find(|top| top.name() == item.item)
                .unwrap_or_default(),
            _ => OpeningTop::default(),
        }
    }
}

/// How far `opening`'s arch rises in a hole `width` wide and `height`
/// tall: its `TopRise` (its shape's natural rise when 0), no more than the
/// hole is tall, and for a shallow arch no more than half its width (a
/// half round). 0 for a flat top or a circle.
pub(in crate::floor_plan) fn rise_of(top: OpeningTop, wanted: f32, width: f32, height: f32) -> f32 {
    if !top.is_arch() {
        return 0.0;
    }
    let wanted = if wanted > 0.0 {
        wanted
    } else {
        top.natural_rise(width)
    };
    let most = match top {
        OpeningTop::Segmental => width / 2.0,
        _ => f32::MAX,
    };
    let rise = wanted.min(most).min(height);
    if rise < FLATTEST { 0.0 } else { rise }
}

impl Hole {
    /// Whether it's anything but a plain box.
    pub fn is_shaped(&self) -> bool {
        match self.shape {
            OpeningTop::Flat => false,
            OpeningTop::Circle => true,
            OpeningTop::Free => self.free.is_some(),
            _ => self.rise > 0.0,
        }
    }

    /// Where its arch starts: the top of its straight sides (its top for
    /// a flat hole, its sill for a circle).
    pub fn spring(&self) -> f32 {
        match self.shape {
            OpeningTop::Circle | OpeningTop::Free => self.sill,
            _ => self.top - self.rise,
        }
    }

    /// The box under its arch (itself when it's flat): where a shaped
    /// window or door is its usual rectangular self. None for a circle,
    /// or an arch with too little straight side under it.
    pub fn below_arch(&self) -> Option<Hole> {
        if !self.is_shaped() {
            return Some(*self);
        }
        if matches!(self.shape, OpeningTop::Circle | OpeningTop::Free)
            || self.spring() - self.sill < 0.3
        {
            return None;
        }
        Some(Hole {
            top: self.spring(),
            shape: OpeningTop::Flat,
            rise: 0.0,
            free: None,
            ..*self
        })
    }

    /// Its shape, along its wall and up (X along from the wall's Start,
    /// Y up from the floor), anticlockwise: a rectangle when it's flat.
    pub fn outline(&self) -> Vec<Vec2> {
        let (from, to, sill, top) = (self.from, self.to, self.sill, self.top);
        if !self.is_shaped() {
            return vec![
                Vec2::new(from, sill),
                Vec2::new(to, sill),
                Vec2::new(to, top),
                Vec2::new(from, top),
            ];
        }
        if let (OpeningTop::Free, Some(free)) = (self.shape, &self.free) {
            // A shape that crosses itself is its box.
            return free.outline((from, to, sill, top)).unwrap_or_else(|| {
                vec![
                    Vec2::new(from, sill),
                    Vec2::new(to, sill),
                    Vec2::new(to, top),
                    Vec2::new(from, top),
                ]
            });
        }
        if self.shape == OpeningTop::Circle {
            let middle = Vec2::new((from + to) / 2.0, (sill + top) / 2.0);
            let radii = Vec2::new((to - from) / 2.0, (top - sill) / 2.0);
            // Its four extremes are points, so it touches its box there.
            let count = STEPS * 2;
            return (0..count)
                .map(|i| {
                    let angle = std::f32::consts::TAU * i as f32 / count as f32;
                    middle + radii * Vec2::new(angle.cos(), angle.sin())
                })
                .collect();
        }
        let spring = self.spring();
        let mut out = vec![Vec2::new(from, sill), Vec2::new(to, sill)];
        if spring - sill > ON {
            out.push(Vec2::new(to, spring));
        }
        out.extend(arch(self.shape, (from, to), spring, self.rise));
        if spring - sill > ON {
            out.push(Vec2::new(from, spring));
        }
        out
    }
}

/// The curve of an arch from `span.1` (its right springing point) over to
/// `span.0`, rising `rise` over `spring`: its points strictly between the
/// two springing points, then the left one, so a caller adds the right
/// one first.
fn arch(shape: OpeningTop, span: (f32, f32), spring: f32, rise: f32) -> Vec<Vec2> {
    let (from, to) = span;
    let half = (to - from) / 2.0;
    let middle = (from + to) / 2.0;
    let mut out = Vec::new();
    match shape {
        OpeningTop::Round => {
            // Half an ellipse, `half` across and `rise` up.
            for i in 1..=STEPS {
                let angle = std::f32::consts::PI * i as f32 / STEPS as f32;
                out.push(Vec2::new(
                    middle + half * angle.cos(),
                    spring + rise * angle.sin(),
                ));
            }
        }
        OpeningTop::Segmental => {
            // An arc of the circle through both springing points and the
            // crown: its radius and how far round it goes.
            let radius = (half * half + rise * rise) / (2.0 * rise);
            let centre = Vec2::new(middle, spring + rise - radius);
            // Half the angle it turns through (no more than a half round:
            // its rise is at most its half width).
            let reach = (half / radius).clamp(-1.0, 1.0).asin();
            let steps = ((STEPS as f32 * reach / std::f32::consts::PI).ceil() as usize * 2).max(4);
            for i in 1..=steps {
                // From the right springing point round to the left one.
                let angle =
                    std::f32::consts::FRAC_PI_2 - reach + 2.0 * reach * i as f32 / steps as f32;
                out.push(centre + radius * Vec2::new(angle.cos(), angle.sin()));
            }
        }
        OpeningTop::Pointed => {
            // Two arcs, each centred on the spring line, meeting at the
            // crown: the right one centred left of the middle, its radius
            // from there to its springing point. Rising less than half its
            // width, it's an equilateral arch squashed down to its rise
            // (two arcs left alone would bulge over their crown).
            let tall = rise.max(half * 3f32.sqrt());
            let squash = rise / tall;
            let offset = (tall * tall - half * half) / (2.0 * half);
            let radius = half + offset;
            let steps = STEPS / 2;
            let crown_angle = tall.atan2(offset);
            // The right arc, from the right springing point up to the
            // crown, then the left arc down, mirrored.
            let mut right: Vec<Vec2> = (1..=steps)
                .map(|i| {
                    let angle = crown_angle * i as f32 / steps as f32;
                    let p = Vec2::new(-offset, 0.0) + radius * Vec2::new(angle.cos(), angle.sin());
                    Vec2::new(middle + p.x, spring + p.y * squash)
                })
                .collect();
            if let Some(crown) = right.last_mut() {
                *crown = Vec2::new(middle, spring + rise);
            }
            let left: Vec<Vec2> = right
                .iter()
                .rev()
                .skip(1)
                .map(|p| Vec2::new(2.0 * middle - p.x, p.y))
                .chain([Vec2::new(from, spring)])
                .collect();
            out.extend(right);
            out.extend(left);
            return out;
        }
        OpeningTop::Flat | OpeningTop::Circle | OpeningTop::Free => {}
    }
    // The last point is the left springing point, exactly.
    if let Some(last) = out.last_mut() {
        *last = Vec2::new(from, spring);
    }
    out
}

/// What `shape` (inside the box `rect`, its from, to, bottom and top)
/// leaves of the box: each region an outline, anticlockwise. Where the
/// shape touches the box's sides it splits what's left into separate
/// regions (an arch's two spandrels, a circle's four corners); a shape
/// that doesn't touch them leaves the box with a hole in it (an outline
/// and the shape turned clockwise).
pub(crate) fn leftover(rect: (f32, f32, f32, f32), shape: &[Vec2]) -> Vec<Vec<Vec2>> {
    let (x0, x1, y0, y1) = rect;
    let (w, h) = (x1 - x0, y1 - y0);
    if w <= ON || h <= ON || shape.len() < 3 {
        return Vec::new();
    }
    // Into the box, and onto its sides where it's that close.
    let snap = |v: f32, low: f32, high: f32| {
        let v = v.clamp(low, high);
        if (v - low).abs() < ON {
            low
        } else if (high - v).abs() < ON {
            high
        } else {
            v
        }
    };
    let mut shape: Vec<Vec2> = shape
        .iter()
        .map(|p| Vec2::new(snap(p.x, x0, x1), snap(p.y, y0, y1)))
        .collect();
    shape.dedup_by(|a, b| a.distance(*b) < ON);
    if shape.len() > 1 && shape[0].distance(shape[shape.len() - 1]) < ON {
        shape.pop();
    }
    if shape.len() < 3 {
        return Vec::new();
    }
    if signed_area_of(&shape) < 0.0 {
        shape.reverse();
    }
    let on_side = |p: Vec2| p.x == x0 || p.x == x1 || p.y == y0 || p.y == y1;
    let perimeter = 2.0 * (w + h);
    // How far round the box's sides, anticlockwise from its bottom left.
    let round = |p: Vec2| {
        if p.y == y0 && p.x < x1 {
            p.x - x0
        } else if p.x == x1 && p.y < y1 {
            w + (p.y - y0)
        } else if p.y == y1 && p.x > x0 {
            w + h + (x1 - p.x)
        } else {
            2.0 * w + h + (y1 - p.y)
        }
    };
    let corners = [
        (0.0, Vec2::new(x0, y0)),
        (w, Vec2::new(x1, y0)),
        (w + h, Vec2::new(x1, y1)),
        (2.0 * w + h, Vec2::new(x0, y1)),
    ];
    let touching: Vec<usize> = (0..shape.len()).filter(|&i| on_side(shape[i])).collect();
    let box_outline = vec![
        Vec2::new(x0, y0),
        Vec2::new(x1, y0),
        Vec2::new(x1, y1),
        Vec2::new(x0, y1),
    ];
    if touching.len() < 2 {
        let mut hole = shape.clone();
        hole.reverse();
        return vec![box_outline, hole];
    }
    let n = shape.len();
    let mut out = Vec::new();
    for k in 0..touching.len() {
        let (i, j) = (touching[k], touching[(k + 1) % touching.len()]);
        // The shape's side from i round to j.
        let mut chain = vec![shape[i]];
        let mut at = i;
        while at != j {
            at = (at + 1) % n;
            chain.push(shape[at]);
        }
        if chain.len() == 2 && on_side((chain[0] + chain[1]) / 2.0) {
            // Along the box's side: nothing between them.
            let (a, b) = (chain[0], chain[1]);
            if a.x == b.x || a.y == b.y {
                continue;
            }
        }
        // Then back from j to i the other way round the box (clockwise),
        // through the corners between.
        let (from, to) = (round(shape[j]), round(shape[i]));
        let span = (from - to).rem_euclid(perimeter);
        if span < ON {
            continue;
        }
        let mut between: Vec<(f32, Vec2)> = corners
            .iter()
            .map(|&(t, corner)| ((from - t).rem_euclid(perimeter), corner))
            .filter(|&(gone, _)| gone > ON && gone < span - ON)
            .collect();
        between.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut region = chain;
        region.extend(between.into_iter().map(|(_, corner)| corner));
        let area = signed_area_of(&region);
        if area.abs() < 1e-5 {
            continue;
        }
        if area < 0.0 {
            region.reverse();
        }
        out.push(region);
    }
    out
}

/// The area `points` close round, positive when anticlockwise.
fn signed_area_of(points: &[Vec2]) -> f32 {
    let n = points.len();
    (0..n)
        .map(|i| points[i].perp_dot(points[(i + 1) % n]))
        .sum::<f32>()
        / 2.0
}

/// Somewhere flat on the plan to push outlines through: X along `x` from
/// `origin`, Y up, pushed `out` (square to `x`).
#[derive(Clone, Copy)]
pub(in crate::floor_plan) struct Sheet {
    pub origin: Vec2,
    pub x: Vec2,
    pub out: Vec2,
}

impl Sheet {
    /// `sides` (outlines on the sheet, anticlockwise, and holes in them
    /// clockwise) pushed from `near` to `far` out of it, as a block named
    /// `name` drawn as `look` says (a plain part's material, colour and
    /// transparency): None when `look` isn't one or there's nothing to
    /// push. Its faces on the sheet's two sides are textured straight on,
    /// lined up with the wall pieces' (`wall_sides::lined_up_on_face`).
    pub fn push(
        &self,
        name: &'static str,
        sides: &[Vec<Vec2>],
        (near, far): (f32, f32),
        look: &Look,
    ) -> Option<Block> {
        let Look::Part {
            material,
            color,
            variant,
            transparency,
            ..
        } = look
        else {
            return None;
        };
        if far - near < 0.005 {
            return None;
        }
        let sides: Vec<Vec<DVec2>> = sides
            .iter()
            .filter(|side| side.len() >= 3)
            .map(|side| side.iter().map(|p| p.as_dvec2()).collect())
            .collect();
        if sides.is_empty() {
            return None;
        }
        let mut body = profile::extrude(
            &sides,
            &Extrusion {
                bottom: f64::from(near),
                top: f64::from(far),
                tile: f64::from(TILE_SIZE),
                ..Extrusion::default()
            },
        )
        .ok()?;
        self.place(&mut body);
        of_body(
            name,
            body,
            (*material, *color, *transparency),
            variant.clone(),
        )
    }

    /// `body` (pushed up off the sheet: its X along, its Y out, its Z up)
    /// moved onto the plan, its faces on the sheet textured straight on.
    fn place(&self, body: &mut Body) {
        let x = Vec3::new(self.x.x, 0.0, self.x.y);
        let out = Vec3::new(self.out.x, 0.0, self.out.y);
        let origin = Vec3::new(self.origin.x, 0.0, self.origin.y);
        let onto = |p: [f32; 3]| origin + x * p[0] + out * p[1] + Vec3::Y * p[2];
        let turn = |v: [f32; 3]| x * v[0] + out * v[1] + Vec3::Y * v[2];
        for (k, p) in body.positions.iter_mut().enumerate() {
            let q = onto(*p);
            *p = q.into();
            let normal = turn(body.normals[k]);
            body.normals[k] = normal.into();
            // On the sheet's faces: across from where the line crosses the
            // plan's origin, down from its ground, in tiles.
            if normal.dot(out).abs() > 0.9 {
                body.uvs[k] = [
                    Vec2::new(q.x, q.z).dot(self.x) / TILE_SIZE,
                    -q.y / TILE_SIZE,
                ];
            }
        }
        for piece in &mut body.pieces {
            for p in piece.iter_mut() {
                *p = onto(*p).into();
            }
        }
        // A mirror turns triangles inside out: turn them back.
        if x.cross(out).dot(Vec3::Y) < 0.0 {
            for triangle in body.indices.chunks_exact_mut(3) {
                triangle.swap(1, 2);
            }
        }
    }
}

/// A solid on the plan as a block round its box's centre, as a MeshPart's
/// model is.
fn of_body(
    name: &'static str,
    mut body: Body,
    (material, color, transparency): (Material, Color3, f32),
    variant: Option<String>,
) -> Option<Block> {
    if body.indices.is_empty() {
        return None;
    }
    let (low, high) = body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    );
    let center = (low + high) / 2.0;
    let around = |p: &mut [f32; 3]| *p = (Vec3::from(*p) - center).into();
    body.positions.iter_mut().for_each(around);
    body.pieces.iter_mut().flatten().for_each(around);
    Some(Block {
        name,
        center,
        rotation: Quat::IDENTITY,
        size: (high - low).max(Vec3::splat(0.01)),
        look: Look::Swept(Arc::new(Swept {
            body,
            path: Vec::new(),
            closed: false,
            material,
            color,
            variant,
            transparency,
            wire: None,
            dull: false,
        })),
    })
}

/// The wall at `index` filled back in round its shaped `hole`: what the
/// shape leaves of the hole's box, through the wall, in its look.
pub(in crate::floor_plan) fn wall_spandrel(
    plan: &Plan,
    index: usize,
    hole: &Hole,
    look: &Look,
) -> Option<Block> {
    if !hole.is_shaped() {
        return None;
    }
    let wall = &plan.walls[index];
    let d = wall.direction();
    let regions = leftover((hole.from, hole.to, hole.sill, hole.top), &hole.outline());
    let half = wall.thickness / 2.0;
    Sheet {
        origin: wall.start,
        x: d,
        out: d.perp(),
    }
    .push("Wall", &regions, (-half, half), look)
}

/// The curve along the inside of an arch's frame `frame` wide, as
/// [`arch`] gives it: none when the frame fills the arch.
fn inner_arch(hole: &Hole, frame: f32) -> Option<Vec<Vec2>> {
    let rise = hole.rise - frame;
    let span = (hole.from + frame, hole.to - frame);
    (rise > FLATTEST && span.1 - span.0 > FLATTEST)
        .then(|| arch(hole.shape, span, hole.spring(), rise))
}

/// Where a door casing's inner edge runs over a shaped door, along and
/// up: up from `sill` at `left`, round the arch (`reveal` outside its
/// frame's inner edge) and down at `right`. None for a flat top.
pub(super) fn casing_path(
    hole: &Hole,
    frame: f32,
    (left, right): (f32, f32),
    reveal: f32,
) -> Option<Vec<Vec2>> {
    if !hole.shape.is_arch() || !hole.is_shaped() {
        return None;
    }
    let spring = hole.spring();
    let rise = hole.rise - frame + reveal;
    let mut curve = arch(hole.shape, (left, right), spring, rise);
    // From its left springing point over to its right one.
    curve.reverse();
    let mut path = vec![Vec2::new(left, hole.sill)];
    path.extend(curve);
    path.push(Vec2::new(right, spring));
    path.push(Vec2::new(right, hole.sill));
    Some(path)
}

/// Bars on `light` (an outline along and up) at `xs` up it and `ys`
/// across it, clipped to it, `BAR` wide and `deep` across the wall.
fn clipped_bars(
    sheet: &Sheet,
    light: &[Vec2],
    (xs, ys): (&[f32], &[f32]),
    deep: (f32, f32),
    look: &Look,
    out: &mut Vec<Block>,
) {
    let frame = Frame {
        origin: sheet.origin,
        x: sheet.x,
        z: sheet.out,
    };
    let n = light.len();
    // Where the line at `c` (along X when `upright`) crosses the light's
    // sides, in pairs: the stretches of it inside.
    let crossings = |c: f32, upright: bool| {
        let mut hits: Vec<f32> = (0..n)
            .filter_map(|i| {
                let (a, b) = (light[i], light[(i + 1) % n]);
                let (ka, kb, va, vb) = if upright {
                    (a.x, b.x, a.y, b.y)
                } else {
                    (a.y, b.y, a.x, b.x)
                };
                if (ka <= c) == (kb <= c) {
                    return None;
                }
                Some(va + (vb - va) * (c - ka) / (kb - ka))
            })
            .collect();
        hits.sort_by(f32::total_cmp);
        hits.chunks_exact(2)
            .map(|p| (p[0], p[1]))
            .collect::<Vec<_>>()
    };
    for &x in xs {
        for (low, high) in crossings(x, true) {
            out.extend(frame.block(
                "Bar",
                (x - BAR / 2.0, x + BAR / 2.0),
                (low, high),
                deep,
                look,
            ));
        }
    }
    for &y in ys {
        for (low, high) in crossings(y, false) {
            out.extend(frame.block(
                "Bar",
                (low, high),
                (y - BAR / 2.0, y + BAR / 2.0),
                deep,
                &across_grain(look),
            ));
        }
    }
}

/// Where the bars between `wanted` panes go across `span`, as
/// `glazing` spaces them.
fn bar_lines(span: (f32, f32), wanted: u32) -> Vec<f32> {
    let most = ((span.1 - span.0) / (SMALLEST_PANE + BAR)).floor().max(1.0) as u32;
    let count = wanted.clamp(1, most.min(12));
    let step = (span.1 - span.0) / count as f32;
    (1..count).map(|i| span.0 + step * i as f32).collect()
}

/// What a shaped window or door is made of besides its walls, for
/// [`super::opening_blocks`]: on `sheet` (its wall, `out` the way in),
/// its frame `frame` wide and `across` deep, its glass and trim.
pub(super) struct Lights<'a> {
    pub sheet: Sheet,
    pub hole: Hole,
    pub frame: f32,
    pub across: (f32, f32),
    pub glass: &'a Look,
    pub trim: &'a Look,
    pub panes: (u32, u32),
}

impl Lights<'_> {
    /// Over an arched window's or door's rectangular part (the box under
    /// its spring line, whose head is the transom): the frame round the
    /// arch and its fixed glass (a fanlight), with the panes' upright
    /// bars carried up into it.
    pub fn arch_head(&self, out: &mut Vec<Block>) {
        let hole = &self.hole;
        let (from, to, spring) = (hole.from, hole.to, hole.spring());
        let mut outer = vec![Vec2::new(to, spring)];
        outer.extend(arch(hole.shape, (from, to), spring, hole.rise));
        let Some(inner) = inner_arch(hole, self.frame) else {
            out.extend(self.sheet.push("Frame", &[outer], self.across, self.trim));
            return;
        };
        let (left, right) = (from + self.frame, to - self.frame);
        // The frame: up the outside of the arch and back down its inside,
        // open at the spring line, where the transom is.
        let mut ring = outer;
        ring.push(Vec2::new(left, spring));
        ring.extend(inner.iter().rev().skip(1).copied());
        ring.push(Vec2::new(right, spring));
        out.extend(
            self.sheet
                .push("Frame", &[tidy(ring)], self.across, self.trim),
        );
        let mut light = vec![Vec2::new(right, spring)];
        light.extend(inner);
        let light = tidy(light);
        let thin = (-GLASS / 2.0, GLASS / 2.0);
        out.extend(
            self.sheet
                .push("Glass", std::slice::from_ref(&light), thin, self.glass),
        );
        let xs = bar_lines((left, right), self.panes.0);
        clipped_bars(
            &self.sheet,
            &light,
            (&xs, &[]),
            (-BAR_DEPTH / 2.0, BAR_DEPTH / 2.0),
            self.trim,
            out,
        );
    }

    /// A circle, a free shape (or an arch with no straight sides to speak
    /// of): one fixed light in a frame following its shape, its panes'
    /// bars clipped to it.
    pub fn whole(&self, out: &mut Vec<Block>) {
        let shape = self.hole.outline();
        let shape_d: Vec<DVec2> = shape.iter().map(|p| p.as_dvec2()).collect();
        // The inside of its frame: the shape grown in by the frame's
        // width, or half that where it's too narrow (a star's points), or
        // none, glass to the shape's edge, where even that crosses itself
        // or leaves no glass.
        let inside = |by: f32| {
            let inner: Vec<Vec2> = profile::offset(&shape_d, -f64::from(by))
                .into_iter()
                .map(|p| p.as_vec2())
                .collect();
            let fits = inner.len() >= 3
                && signed_area_of(&inner) > 0.05 * signed_area_of(&shape).abs()
                && !super::free_shape::crosses_itself(&inner)
                && inner.iter().all(|&p| inside_outline(&shape, p));
            fits.then_some(inner)
        };
        let Some(inner) = inside(self.frame).or_else(|| inside(self.frame / 2.0)) else {
            let thin = (-GLASS / 2.0, GLASS / 2.0);
            out.extend(self.sheet.push("Glass", &[shape], thin, self.glass));
            return;
        };
        let mut hole = inner.clone();
        hole.reverse();
        out.extend(
            self.sheet
                .push("Frame", &[shape, hole], self.across, self.trim),
        );
        let thin = (-GLASS / 2.0, GLASS / 2.0);
        out.extend(
            self.sheet
                .push("Glass", std::slice::from_ref(&inner), thin, self.glass),
        );
        let (low, high) = inner.iter().fold(
            (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
            |(low, high), &p| (low.min(p), high.max(p)),
        );
        let xs = bar_lines((low.x, high.x), self.panes.0);
        let ys = bar_lines((low.y, high.y), self.panes.1);
        clipped_bars(
            &self.sheet,
            &inner,
            (&xs, &ys),
            (-BAR_DEPTH / 2.0, BAR_DEPTH / 2.0),
            self.trim,
            out,
        );
    }
}

/// Whether `point` is inside the closed outline `points` (even-odd).
fn inside_outline(points: &[Vec2], point: Vec2) -> bool {
    let n = points.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        if (a.y > point.y) != (b.y > point.y)
            && point.x < a.x + (b.x - a.x) * (point.y - a.y) / (b.y - a.y)
        {
            inside = !inside;
        }
    }
    inside
}

/// `points` without repeats, anticlockwise.
fn tidy(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.dedup_by(|a, b| a.distance(*b) < ON);
    while points.len() > 1 && points[0].distance(points[points.len() - 1]) < ON {
        points.pop();
    }
    if signed_area_of(&points) < 0.0 {
        points.reverse();
    }
    points
}

/// A skin's fill round a shaped hole in `face` (its `shape` along the
/// face and up): what the shape, grown by `clear`, leaves of the box
/// `rect` the skin is cut round (from, to, bottom, top), from `near` to
/// `far` out of the face, named and drawn as the skin is.
pub(in crate::floor_plan) fn skin_fill(
    face: &super::finish::Face,
    shape: &[Vec2],
    rect: (f32, f32, f32, f32),
    clear: f32,
    (name, depth, look): (&'static str, (f32, f32), &Look),
) -> Option<Block> {
    let length = face.a.distance(face.b);
    if length < ON || rect.3 - rect.2 < ON {
        return None;
    }
    let d = (face.b - face.a) / length;
    let shape_d: Vec<DVec2> = tidy(shape.to_vec()).iter().map(|p| p.as_dvec2()).collect();
    let grown: Vec<Vec2> = profile::offset(&shape_d, f64::from(clear))
        .into_iter()
        .map(|p| p.as_vec2())
        .collect();
    let regions = leftover(rect, &grown);
    Sheet {
        origin: face.a,
        x: d,
        out: d.perp(),
    }
    .push(name, &regions, depth, look)
}
