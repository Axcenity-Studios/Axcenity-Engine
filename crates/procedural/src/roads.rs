//! What a TerrainPath lays on the ground: its road's surface (asphalt or
//! concrete), the paint on it (a centre line, lines between lanes, edge
//! lines), a concrete curb and gutter along each edge and a sidewalk
//! behind each curb. Each is a profile swept along the road's line
//! ([`road_line`]: its Spline's curve, or the ground beside it smoothed
//! with `FollowGround`) by `mesh_edit::profile::sweep`, so one piece runs
//! the road's whole length, mitred round every bend.
//!
//! The profile is drawn across the line, X to its right and Y up from it.
//! The surface's top stands [`SURFACE_RISE`] above the line, where Apply
//! lays the ground ([`PathSettings::ground_offset`]), and every piece
//! reaches [`BURY`] below it, so a road over ground Apply hasn't shaped yet
//! shows no gap under its edge. A path with no surface, curbs or sidewalk
//! (a trail or a gravel path, painted on the ground) makes nothing here.

use axcenity_assets::{Assets, Model, Primitive};
use axcenity_core::{Color3, InstanceId, Material, Value, World};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3, Vec3};

use crate::paths::{CURB_WIDTH, GUTTER, Line, PathSettings, SURFACE_RISE, Surface, road_line};
use crate::sketch::material_look;
use crate::{NEXT_MODEL, Outcome, add_result, vector3};

/// Units every piece reaches below the road's line.
const BURY: f64 = 0.8;
/// Units between the points the road's line is swept through.
const SPACING: f32 = 1.0;
/// Units across a painted line (about 12 cm), and how far it stands
/// above the surface.
const LINE_WIDTH: f64 = 0.35;
const LINE_RISE: f64 = 0.02;
/// Units between the middles of a double line's two lines.
const DOUBLE_GAP: f64 = 0.7;
/// A dashed line's dash and the gap after it (3 m and 9 m).
const DASH: f64 = 8.6;
const DASH_GAP: f64 = 25.7;
/// Units in from the edge of the surface (or the gutter) an edge line runs.
const EDGE_LINE_IN: f64 = 0.5;
/// Units the gutter's outer edge sinks below the surface, so water runs to
/// the curb.
const GUTTER_FALL: f64 = 0.06;
/// Units one copy of a texture covers.
const TILE: f64 = 8.0;

/// Colours (sRGB) of what a road is made of.
const ASPHALT: Color3 = Color3::new(0.27, 0.27, 0.28);
const CONCRETE: Color3 = Color3::new(0.62, 0.62, 0.6);
const CURB: Color3 = Color3::new(0.66, 0.65, 0.62);
const SIDEWALK: Color3 = Color3::new(0.7, 0.69, 0.66);
const WHITE_PAINT: Color3 = Color3::new(0.9, 0.9, 0.88);

/// One piece a road is made of, before it's a MeshPart.
struct Piece {
    name: &'static str,
    body: Body,
    material: Material,
    color: Color3,
    variant: String,
    collides: bool,
    shadow: bool,
}

/// The cross-sections of everything `path` lays on the ground, each as
/// (piece name, closed outline, whether it's mirrored to the line's left).
/// Exposed for tests.
pub(crate) fn outlines(path: &PathSettings) -> Vec<(&'static str, Vec<DVec2>, bool)> {
    let half = f64::from(path.width) / 2.0;
    let top = f64::from(SURFACE_RISE);
    let gutter = if path.curbs {
        f64::from(GUTTER).min(half)
    } else {
        0.0
    };
    let mut out = Vec::new();
    if path.surface != Surface::None && half - gutter > 0.0 {
        let edge = half - gutter;
        out.push(("Surface", rectangle(-edge, edge, -BURY, top), false));
    }
    let curb_top = top + f64::from(path.curb_height);
    if path.curbs {
        let (inner, face, back) = (half - gutter, half, half + f64::from(CURB_WIDTH));
        // The gutter falling to the curb, the curb's face with a small
        // chamfer at its top, its top and its back, down to the bottom.
        let curb = vec![
            DVec2::new(inner, -BURY),
            DVec2::new(back, -BURY),
            DVec2::new(back, curb_top),
            DVec2::new(face + 0.06, curb_top),
            DVec2::new(face, curb_top - 0.06),
            DVec2::new(face, top - GUTTER_FALL),
            DVec2::new(inner, top),
        ];
        for flip in [false, true] {
            out.push(("Curbs", curb.clone(), flip));
        }
    }
    if path.sidewalk > 0.0 {
        let from = if path.curbs {
            half + f64::from(CURB_WIDTH)
        } else {
            half
        };
        let walk_top = if path.curbs { curb_top } else { top + 0.03 };
        let walk = rectangle(from, from + f64::from(path.sidewalk), -BURY, walk_top);
        for flip in [false, true] {
            out.push(("Sidewalks", walk.clone(), flip));
        }
    }
    out
}

/// The painted lines on `path`'s surface: each line's middle (units right
/// of the road's line), whether it's dashed, and its colour.
pub(crate) fn painted_lines(path: &PathSettings) -> Vec<(f64, bool, Color3)> {
    if path.surface == Surface::None {
        return Vec::new();
    }
    let half = f64::from(path.width) / 2.0;
    let usable = half - if path.curbs { f64::from(GUTTER) } else { 0.0 };
    if usable <= LINE_WIDTH {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let center = path.center_color;
    match path.center_line {
        Line::None => {}
        Line::Dashed => lines.push((0.0, true, center)),
        Line::Solid => lines.push((0.0, false, center)),
        Line::DoubleSolid => {
            lines.push((-DOUBLE_GAP / 2.0, false, center));
            lines.push((DOUBLE_GAP / 2.0, false, center));
        }
    }
    // Between lanes going the same way, each side of the middle.
    let lanes = path.lanes_each_way.max(1);
    let edge = if path.edge_lines {
        usable - EDGE_LINE_IN
    } else {
        usable
    };
    for k in 1..lanes {
        let at = edge * f64::from(k) / f64::from(lanes);
        lines.push((at, true, WHITE_PAINT));
        lines.push((-at, true, WHITE_PAINT));
    }
    if path.edge_lines && edge > LINE_WIDTH {
        lines.push((edge, false, WHITE_PAINT));
        lines.push((-edge, false, WHITE_PAINT));
    }
    lines
}

fn rectangle(left: f64, right: f64, bottom: f64, top: f64) -> Vec<DVec2> {
    vec![
        DVec2::new(left, bottom),
        DVec2::new(right, bottom),
        DVec2::new(right, top),
        DVec2::new(left, top),
    ]
}

/// The stretches of `path` (open) from `from` to `to` units along it.
fn cut(path: &[DVec3], from: f64, to: f64) -> Vec<DVec3> {
    let mut out = Vec::new();
    let mut walked = 0.0;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = a.distance(b);
        let (start, end) = (walked, walked + length);
        walked = end;
        if end < from || length <= 0.0 {
            continue;
        }
        if start > to {
            break;
        }
        let at = |d: f64| a.lerp(b, ((d - start) / length).clamp(0.0, 1.0));
        if out.is_empty() {
            out.push(at(from.max(start)));
        }
        out.push(at(to.min(end)));
    }
    out
}

fn add(into: &mut Body, part: Body) {
    let base = into.positions.len() as u32;
    into.positions.extend(part.positions);
    into.normals.extend(part.normals);
    into.uvs.extend(part.uvs);
    into.indices
        .extend(part.indices.into_iter().map(|i| i + base));
    into.pieces.extend(part.pieces);
}

/// The pieces `path` lays along `line` (world points), or why it can't.
fn pieces(path: &PathSettings, line: &[DVec3], closed: bool) -> Result<Vec<Piece>, String> {
    let how = |flip| Sweep {
        closed,
        flip,
        tile: TILE,
        ..Sweep::default()
    };
    let mut pieces: Vec<Piece> = Vec::new();
    for (name, outline, flip) in outlines(path) {
        let part = profile::sweep(&outline, line, &how(flip))?;
        if let Some(piece) = pieces.iter_mut().find(|p| p.name == name) {
            add(&mut piece.body, part);
            continue;
        }
        let (material, color, variant) = match name {
            "Surface" if path.surface == Surface::Asphalt => {
                (Material::Concrete, ASPHALT, path.surface_variant.clone())
            }
            "Surface" => (Material::Concrete, CONCRETE, path.surface_variant.clone()),
            "Curbs" => (Material::Concrete, CURB, String::new()),
            _ => (Material::Concrete, SIDEWALK, String::new()),
        };
        pieces.push(Piece {
            name,
            body: part,
            material,
            color,
            variant,
            collides: true,
            shadow: name != "Surface",
        });
    }
    // Paint: one piece per colour, each line (or dash) its own sweep.
    let length: f64 = line.windows(2).map(|p| p[0].distance(p[1])).sum();
    let mut open = line.to_vec();
    if closed && let Some(&first) = line.first() {
        open.push(first);
    }
    let top = f64::from(SURFACE_RISE);
    for (middle, dashed, color) in painted_lines(path) {
        let outline = rectangle(
            middle - LINE_WIDTH / 2.0,
            middle + LINE_WIDTH / 2.0,
            top - 0.05,
            top + LINE_RISE,
        );
        let mut runs = Vec::new();
        if dashed {
            let mut at = 0.0;
            while at < length {
                runs.push(cut(&open, at, (at + DASH).min(length)));
                at += DASH + DASH_GAP;
            }
        } else if closed {
            runs.push(line.to_vec());
        } else {
            runs.push(open.clone());
        }
        let name = if color == WHITE_PAINT {
            "WhiteLines"
        } else {
            "CenterLine"
        };
        for run in runs {
            if run.len() < 2 || run.windows(2).all(|p| p[0].distance(p[1]) < 1e-3) {
                continue;
            }
            let how = Sweep {
                closed: closed && !dashed,
                ..how(false)
            };
            let part = profile::sweep(&outline, &run, &how)?;
            if let Some(piece) = pieces.iter_mut().find(|p| p.name == name) {
                add(&mut piece.body, part);
                continue;
            }
            pieces.push(Piece {
                name,
                body: part,
                material: Material::Plastic,
                color,
                variant: String::new(),
                collides: false,
                shadow: false,
            });
        }
    }
    Ok(pieces)
}

/// A TerrainPath's road: MeshParts named Surface, Curbs, Sidewalks,
/// CenterLine and WhiteLines (as it has them), anchored, along its line.
pub(crate) fn make_road(world: &mut World, assets: &Assets, id: InstanceId) -> Outcome {
    let nothing = (Vec::new(), Vec::new(), None);
    let Some(instance) = world.get(id) else {
        return nothing;
    };
    let name = instance.name().to_owned();
    let Some(path) = PathSettings::of(instance) else {
        return nothing;
    };
    if !path.builds() {
        return nothing;
    }
    let closed = crate::paths::spline_of(world, id)
        .and_then(|spline| world.get(spline))
        .is_some_and(|spline| spline.property("Closed") == Some(&Value::Bool(true)));
    let Some(line) = road_line(world, id, SPACING) else {
        return nothing;
    };
    let line: Vec<DVec3> = line.into_iter().map(Vec3::as_dvec3).collect();
    if line.len() < 2 {
        return nothing;
    }
    let pieces = match pieces(&path, &line, closed) {
        Ok(pieces) => pieces,
        Err(why) => {
            return (
                Vec::new(),
                Vec::new(),
                Some(format!("The road of `{name}` can't be made: {why}.")),
            );
        }
    };
    let (mut results, mut models) = (Vec::new(), Vec::new());
    for piece in pieces {
        let primitive = Primitive::new(
            piece.body.positions,
            piece.body.normals,
            piece.body.uvs,
            piece.body.indices,
            material_look(piece.material, piece.color),
        );
        let model = match Model::from_primitives_with_collision(vec![primitive], piece.body.pieces)
        {
            Ok(model) => model,
            Err(err) => {
                return (
                    results,
                    models,
                    Some(format!("The road of `{name}` can't be made: {err:?}.")),
                );
            }
        };
        let model_id = format!(
            ":runtime/road{}.glb",
            NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let (center, size) = (Vec3::from(model.center), Vec3::from(model.size));
        assets.insert(&model_id, model);
        let mut properties = vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Position", Value::Vector3(vector3(center))),
            ("Size", Value::Vector3(vector3(size))),
            ("Material", Value::Material(piece.material)),
            ("Color", Value::Color3(piece.color)),
            ("CanCollide", Value::Bool(piece.collides)),
            ("CastShadow", Value::Bool(piece.shadow)),
        ];
        if !piece.variant.is_empty() {
            properties.push(("MaterialVariant", Value::String(piece.variant)));
        }
        results.extend(add_result(world, id, piece.name, properties));
        models.push(model_id);
    }
    (results, models, None)
}
