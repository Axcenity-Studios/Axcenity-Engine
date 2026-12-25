//! DXF floor plans read as an [`Underlay`]: every line, polyline, arc,
//! circle, ellipse and spline of the drawing's model space (blocks placed
//! by INSERT included, turned, scaled and arrayed as placed) as polylines
//! on the drawing's layers, flat on the ground. Reading is the `dxf`
//! crate's (MIT, IxMilia); this turns its entities into lines.
//!
//! A DXF file can come from anyone, so it's read as untrusted input: a
//! size limit before reading, a cap on lines and points, a depth limit on
//! blocks inside blocks (and a block that places itself), and a panic in
//! the reader caught as a damaged file ([`read_bytes`]). Text, hatches,
//! dimensions and 3D solids aren't lines to trace and are left out, said
//! in [`Drawing::warnings`].

use std::f64::consts::TAU;
use std::path::Path;

use dxf::entities::{Entity, EntityType};
use dxf::enums::Units;

use crate::underlay::{Drawing, DrawingLayer, Polyline, Underlay};
use crate::{ConvertError, ConvertOptions};

/// The biggest DXF file read: 256 MiB (a large site plan is tens).
pub const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
/// The most points kept from one drawing.
const MAX_POINTS: usize = 4_000_000;
/// How deep blocks may sit inside blocks.
const MAX_BLOCK_DEPTH: usize = 12;
/// The most copies an INSERT's rows and columns make.
const MAX_ARRAY: i64 = 10_000;
/// Segments a whole circle is drawn with.
const CIRCLE_SEGMENTS: f64 = 72.0;

/// The DXF format.
pub struct Dxf;

impl Underlay for Dxf {
    fn name(&self) -> &'static str {
        "DXF"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["dxf"]
    }

    fn read(&self, path: &Path, _options: &ConvertOptions) -> Result<Drawing, ConvertError> {
        let size = std::fs::metadata(path)
            .map_err(|_| ConvertError::Damaged("DXF"))?
            .len();
        if size > MAX_FILE_BYTES {
            return Err(ConvertError::TooBig("DXF", MAX_FILE_BYTES / (1024 * 1024)));
        }
        let bytes = std::fs::read(path).map_err(|_| ConvertError::Damaged("DXF"))?;
        read_bytes(&bytes)
    }
}

/// A DXF drawing from its bytes. A file that isn't DXF, is cut short or
/// trips the reader is [`ConvertError::Damaged`]; one with nothing to
/// trace is [`ConvertError::NoLines`].
pub fn read_bytes(bytes: &[u8]) -> Result<Drawing, ConvertError> {
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(ConvertError::TooBig("DXF", MAX_FILE_BYTES / (1024 * 1024)));
    }
    // The reader is someone else's and reads files from anywhere: a panic
    // in it is a bad file, never a crashed editor. Nothing it touched is
    // used after one, so it's unwind safe.
    let loaded = std::panic::catch_unwind(|| {
        let mut reader = std::io::Cursor::new(bytes);
        dxf::Drawing::load(&mut reader)
    });
    let drawing = match loaded {
        Ok(Ok(drawing)) => drawing,
        Ok(Err(_)) | Err(_) => return Err(ConvertError::Damaged("DXF")),
    };
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| lines_of(&drawing)))
        .map_err(|_| ConvertError::Damaged("DXF"))?;
    if out.polylines.is_empty() {
        return Err(ConvertError::NoLines);
    }
    Ok(out)
}

/// How many metres a drawing unit is, for the units the header names.
fn metres_per_unit(units: Units) -> Option<f64> {
    Some(match units {
        Units::Inches | Units::USSurveyInch => 0.0254,
        Units::Feet => 0.3048,
        Units::USSurveyFeet => 1200.0 / 3937.0,
        Units::Yards | Units::USSurveyYard => 0.9144,
        Units::Millimeters => 0.001,
        Units::Centimeters => 0.01,
        Units::Decimeters => 0.1,
        Units::Meters => 1.0,
        Units::Decameters => 10.0,
        Units::Hectometers => 100.0,
        Units::Kilometers => 1000.0,
        Units::Mils => 0.0000254,
        Units::Microinches => 0.0000000254,
        Units::Microns => 0.000001,
        _ => return None,
    })
}

/// An AutoCAD colour index's colour (the first nine; greys for the rest
/// of the 250-255 band; a middle grey otherwise).
fn index_color(index: u8) -> [u8; 3] {
    match index {
        1 => [255, 0, 0],
        2 => [255, 255, 0],
        3 => [0, 255, 0],
        4 => [0, 255, 255],
        5 => [0, 0, 255],
        6 => [255, 0, 255],
        7 => [255, 255, 255],
        8 => [128, 128, 128],
        9 => [192, 192, 192],
        250..=255 => {
            let v = 51 + (index - 250) * 40;
            [v, v, v]
        }
        _ => [160, 160, 160],
    }
}

/// Where a block's lines go: `x' = a·x + b·y + e`, `y' = c·x + d·y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Affine([f64; 6]);

impl Affine {
    const IDENTITY: Affine = Affine([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    fn apply(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let [a, b, c, d, e, f] = self.0;
        [a * x + b * y + e, c * x + d * y + f]
    }

    /// `self` after `inner`: `inner` applied first.
    fn then(&self, inner: &Affine) -> Affine {
        let [a, b, c, d, e, f] = self.0;
        let [p, q, r, s, t, u] = inner.0;
        Affine([
            a * p + b * r,
            a * q + b * s,
            c * p + d * r,
            c * q + d * s,
            a * t + b * u + e,
            c * t + d * u + f,
        ])
    }

    /// Moved by `x`, `y`, turned `degrees`, scaled `sx`, `sy` (in that
    /// order read from the right: scale first).
    fn placed(x: f64, y: f64, degrees: f64, sx: f64, sy: f64) -> Affine {
        let (sin, cos) = degrees.to_radians().sin_cos();
        Affine([cos * sx, -sin * sy, sin * sx, cos * sy, x, y])
    }

    fn translate(x: f64, y: f64) -> Affine {
        Affine([1.0, 0.0, 0.0, 1.0, x, y])
    }
}

/// Builds the drawing's polylines.
struct Lines<'a> {
    drawing: &'a dxf::Drawing,
    out: Drawing,
    points: usize,
    /// Entity kinds left out, with how many of each.
    /// Each kind left out (one, many) and how many.
    skipped: Vec<((&'static str, &'static str), usize)>,
    /// The drawing was too big and was cut short.
    capped: bool,
    deep: bool,
}

fn lines_of(drawing: &dxf::Drawing) -> Drawing {
    let mut lines = Lines {
        drawing,
        out: Drawing {
            metres_per_file_unit: metres_per_unit(drawing.header.default_drawing_units),
            ..Drawing::default()
        },
        points: 0,
        skipped: Vec::new(),
        capped: false,
        deep: false,
    };
    for layer in drawing.layers() {
        lines.layer_index(&layer.name);
        if let Some(index) = layer.color.index() {
            let at = lines.layer_index(&layer.name);
            lines.out.layers[at].color = Some(index_color(index));
        }
    }
    let mut stack = Vec::new();
    for entity in drawing.entities() {
        if entity.common.is_in_paper_space {
            continue;
        }
        lines.entity(entity, &Affine::IDENTITY, None, &mut stack);
        if lines.capped {
            break;
        }
    }
    // Layers nothing is drawn on are left out, the rest renumbered.
    let mut used = vec![false; lines.out.layers.len()];
    for polyline in &lines.out.polylines {
        used[polyline.layer] = true;
    }
    let mut new_index = vec![0; used.len()];
    let mut kept = Vec::new();
    for (index, layer) in lines.out.layers.drain(..).enumerate() {
        if used[index] {
            new_index[index] = kept.len();
            kept.push(layer);
        }
    }
    lines.out.layers = kept;
    for polyline in &mut lines.out.polylines {
        polyline.layer = new_index[polyline.layer];
    }
    if !lines.skipped.is_empty() {
        let list: Vec<String> = lines
            .skipped
            .iter()
            .map(|&((one, many), count)| format!("{count} {}", if count == 1 { one } else { many }))
            .collect();
        let were = if let [(_, 1)] = lines.skipped.as_slice() {
            "was"
        } else {
            "were"
        };
        lines.out.warnings.push(format!(
            "only lines are traced, so {} {were} left out",
            list.join(", ")
        ));
    }
    if lines.capped {
        lines.out.warnings.push(format!(
            "it has more than {MAX_POINTS} points, so only the first were read"
        ));
    }
    if lines.deep {
        lines.out.warnings.push(format!(
            "blocks inside blocks deeper than {MAX_BLOCK_DEPTH}, or a block that places itself, were left out"
        ));
    }
    lines.out
}

impl Lines<'_> {
    fn layer_index(&mut self, name: &str) -> usize {
        let name = if name.is_empty() { "0" } else { name };
        if let Some(index) = self.out.layers.iter().position(|layer| layer.name == name) {
            return index;
        }
        self.out.layers.push(DrawingLayer {
            name: name.to_owned(),
            color: None,
        });
        self.out.layers.len() - 1
    }

    fn skip(&mut self, kind: (&'static str, &'static str)) {
        match self.skipped.iter_mut().find(|(seen, _)| *seen == kind) {
            Some((_, count)) => *count += 1,
            None => self.skipped.push((kind, 1)),
        }
    }

    /// Adds a polyline through `points` (drawing units, before `place`).
    fn push(&mut self, layer: usize, points: Vec<[f64; 2]>, closed: bool, place: &Affine) {
        let points: Vec<[f64; 2]> = points
            .into_iter()
            .map(|p| place.apply(p))
            .filter(|p| p[0].is_finite() && p[1].is_finite())
            .collect();
        if points.len() < 2 {
            return;
        }
        if self.points + points.len() > MAX_POINTS {
            self.capped = true;
            return;
        }
        self.points += points.len();
        self.out.polylines.push(Polyline {
            layer,
            points,
            closed,
        });
    }

    /// The layer an entity draws on: its own, or (on layer "0" inside a
    /// block) the INSERT's that placed it, as CAD programs show it.
    fn layer_of(&mut self, entity: &Entity, inherited: Option<usize>) -> usize {
        let own = entity.common.layer.as_str();
        match inherited {
            Some(layer) if own.is_empty() || own == "0" => layer,
            _ => self.layer_index(own),
        }
    }

    fn entity(
        &mut self,
        entity: &Entity,
        place: &Affine,
        inherited: Option<usize>,
        stack: &mut Vec<String>,
    ) {
        if self.capped {
            return;
        }
        let layer = self.layer_of(entity, inherited);
        match &entity.specific {
            EntityType::Line(line) => self.push(
                layer,
                vec![[line.p1.x, line.p1.y], [line.p2.x, line.p2.y]],
                false,
                place,
            ),
            EntityType::LwPolyline(polyline) => {
                let corners: Vec<([f64; 2], f64)> = polyline
                    .vertices
                    .iter()
                    .map(|v| ([v.x, v.y], v.bulge))
                    .collect();
                let closed = polyline.is_closed();
                self.push(layer, with_bulges(&corners, closed), closed, place);
            }
            EntityType::Polyline(polyline) => {
                if polyline.is_polyface_mesh() || polyline.is_3d_polygon_mesh() {
                    self.skip(("3D mesh", "3D meshes"));
                    return;
                }
                let corners: Vec<([f64; 2], f64)> = polyline
                    .vertices()
                    .map(|v| ([v.location.x, v.location.y], v.bulge))
                    .collect();
                let closed = polyline.is_closed();
                self.push(layer, with_bulges(&corners, closed), closed, place);
            }
            EntityType::Arc(arc) => {
                let start = arc.start_angle.to_radians();
                let mut end = arc.end_angle.to_radians();
                while end <= start {
                    end += TAU;
                }
                let points = arc_points([arc.center.x, arc.center.y], arc.radius, start, end);
                self.push(layer, points, false, place);
            }
            EntityType::Circle(circle) => {
                let mut points =
                    arc_points([circle.center.x, circle.center.y], circle.radius, 0.0, TAU);
                points.pop();
                self.push(layer, points, true, place);
            }
            EntityType::Ellipse(ellipse) => {
                let center = [ellipse.center.x, ellipse.center.y];
                let major = [ellipse.major_axis.x, ellipse.major_axis.y];
                let ratio = ellipse.minor_axis_ratio;
                let minor = [-major[1] * ratio, major[0] * ratio];
                let start = ellipse.start_parameter;
                let mut end = ellipse.end_parameter;
                while end <= start {
                    end += TAU;
                }
                let steps = (((end - start) / TAU) * CIRCLE_SEGMENTS)
                    .ceil()
                    .clamp(4.0, 360.0);
                let points = (0..=steps as usize)
                    .map(|k| {
                        let t = start + (end - start) * k as f64 / steps;
                        let (sin, cos) = t.sin_cos();
                        [
                            center[0] + major[0] * cos + minor[0] * sin,
                            center[1] + major[1] * cos + minor[1] * sin,
                        ]
                    })
                    .collect();
                self.push(layer, points, false, place);
            }
            EntityType::Spline(spline) => {
                // Fit points lie on the curve; else its control points'
                // curve, approximated by de Boor at the knots' spacing.
                let points: Vec<[f64; 2]> = if spline.fit_points.len() >= 2 {
                    spline.fit_points.iter().map(|p| [p.x, p.y]).collect()
                } else {
                    let control: Vec<[f64; 2]> =
                        spline.control_points.iter().map(|p| [p.x, p.y]).collect();
                    bspline(
                        &control,
                        &spline.knot_values,
                        spline.degree_of_curve.clamp(1, 10) as usize,
                    )
                };
                self.push(layer, points, spline.is_closed(), place);
            }
            EntityType::Insert(insert) => {
                if stack.len() >= MAX_BLOCK_DEPTH || stack.contains(&insert.name) {
                    self.deep = true;
                    return;
                }
                let Some(block) = self.drawing.blocks().find(|b| b.name == insert.name) else {
                    return;
                };
                let base = Affine::translate(-block.base_point.x, -block.base_point.y);
                let columns = i64::from(insert.column_count.max(1));
                let rows = i64::from(insert.row_count.max(1));
                if columns * rows > MAX_ARRAY {
                    self.deep = true;
                    return;
                }
                stack.push(insert.name.clone());
                for row in 0..rows {
                    for column in 0..columns {
                        // Array spacing is along the insert's own turned axes.
                        let (sin, cos) = insert.rotation.to_radians().sin_cos();
                        let dx = column as f64 * insert.column_spacing;
                        let dy = row as f64 * insert.row_spacing;
                        let at = [
                            insert.location.x + dx * cos - dy * sin,
                            insert.location.y + dx * sin + dy * cos,
                        ];
                        let local = Affine::placed(
                            at[0],
                            at[1],
                            insert.rotation,
                            insert.x_scale_factor,
                            insert.y_scale_factor,
                        )
                        .then(&base);
                        let inner = place.then(&local);
                        for child in &block.entities {
                            self.entity(child, &inner, Some(layer), stack);
                            if self.capped {
                                break;
                            }
                        }
                    }
                }
                stack.pop();
            }
            EntityType::Text(_) | EntityType::MText(_) | EntityType::Attribute(_) => {
                self.skip(("text", "texts"))
            }
            EntityType::RotatedDimension(_)
            | EntityType::RadialDimension(_)
            | EntityType::DiameterDimension(_)
            | EntityType::AngularThreePointDimension(_)
            | EntityType::OrdinateDimension(_)
            | EntityType::Leader(_) => self.skip(("dimension", "dimensions")),
            EntityType::Solid(_) | EntityType::Face3D(_) => {
                self.skip(("filled shape", "filled shapes"))
            }
            _ => self.skip(("other shape", "other shapes")),
        }
    }
}

/// The points along an arc of `radius` round `center` from `start` to
/// `end` (radians), with a segment for every 5 degrees or so.
fn arc_points(center: [f64; 2], radius: f64, start: f64, end: f64) -> Vec<[f64; 2]> {
    let radius = radius.abs();
    let steps = (((end - start) / TAU) * CIRCLE_SEGMENTS)
        .ceil()
        .clamp(1.0, 720.0) as usize;
    (0..=steps)
        .map(|k| {
            let t = start + (end - start) * k as f64 / steps as f64;
            [center[0] + radius * t.cos(), center[1] + radius * t.sin()]
        })
        .collect()
}

/// A polyline's points with each bulged segment (a bulge is the tangent
/// of a quarter of the arc's angle) drawn as an arc.
fn with_bulges(corners: &[([f64; 2], f64)], closed: bool) -> Vec<[f64; 2]> {
    let mut points = Vec::with_capacity(corners.len());
    let count = corners.len();
    for k in 0..count {
        let (from, bulge) = corners[k];
        points.push(from);
        let last = k + 1 == count;
        if last && !closed {
            break;
        }
        let to = corners[(k + 1) % count].0;
        if bulge.abs() > 1e-9 && bulge.is_finite() {
            let angle = 4.0 * bulge.atan();
            let chord = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2)).sqrt();
            if chord < 1e-12 {
                continue;
            }
            // The centre is off the chord's middle, to its left for a
            // positive (counter-clockwise) bulge under a half circle.
            let radius = (chord / 2.0 * (1.0 + bulge * bulge) / (2.0 * bulge)).abs();
            let offset = chord / 2.0 * (1.0 - bulge * bulge) / (2.0 * bulge);
            let middle = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
            let along = [(to[0] - from[0]) / chord, (to[1] - from[1]) / chord];
            let left = [-along[1], along[0]];
            let center = [middle[0] + left[0] * offset, middle[1] + left[1] * offset];
            let start = (from[1] - center[1]).atan2(from[0] - center[0]);
            let steps = ((angle.abs() / TAU) * CIRCLE_SEGMENTS)
                .ceil()
                .clamp(2.0, 360.0) as usize;
            for s in 1..steps {
                let t = start + angle * s as f64 / steps as f64;
                points.push([center[0] + radius * t.cos(), center[1] + radius * t.sin()]);
            }
        }
    }
    points
}

/// Points along the B-spline of `control` points, `degree` and `knots`
/// (a uniform clamped spline when the knots don't fit).
fn bspline(control: &[[f64; 2]], knots: &[f64], degree: usize) -> Vec<[f64; 2]> {
    let n = control.len();
    if n < 2 {
        return control.to_vec();
    }
    let degree = degree.min(n - 1);
    let knots: Vec<f64> = if knots.len() == n + degree + 1 && knots.iter().all(|k| k.is_finite()) {
        knots.to_vec()
    } else {
        (0..n + degree + 1)
            .map(|i| i.saturating_sub(degree).min(n - degree) as f64)
            .collect()
    };
    let (low, high) = (knots[degree], knots[n]);
    if high <= low {
        return control.to_vec();
    }
    let samples = (n * 8).clamp(8, 2000);
    (0..=samples)
        .map(|s| {
            let t = low + (high - low) * s as f64 / samples as f64;
            de_boor(control, &knots, degree, t.min(high - 1e-12 * (high - low)))
        })
        .collect()
}

/// The point at `t` on a B-spline (de Boor's algorithm).
fn de_boor(control: &[[f64; 2]], knots: &[f64], degree: usize, t: f64) -> [f64; 2] {
    let n = control.len();
    let mut span = degree;
    while span + 1 < n && knots[span + 1] <= t {
        span += 1;
    }
    let mut d: Vec<[f64; 2]> = (0..=degree).map(|j| control[j + span - degree]).collect();
    for r in 1..=degree {
        for j in (r..=degree).rev() {
            let i = j + span - degree;
            let denominator = knots[i + degree + 1 - r] - knots[i];
            let alpha = if denominator.abs() < 1e-12 {
                0.0
            } else {
                (t - knots[i]) / denominator
            };
            d[j] = [
                (1.0 - alpha) * d[j - 1][0] + alpha * d[j][0],
                (1.0 - alpha) * d[j - 1][1] + alpha * d[j][1],
            ];
        }
    }
    d[degree]
}

#[cfg(test)]
#[path = "dxf_tests.rs"]
mod tests;
