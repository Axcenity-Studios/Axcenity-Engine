//! Drawing on any surface (the Sketch group's Line, Rectangle, Circle and
//! Arc, with no sketch being edited): the plane a shape drawn under the
//! mouse lies on. A flat face the Pull tool could take gives its own
//! plane (a part's face lined up with the part, a sketch solid's top lined
//! up with its sketch, a flat sketch shape its sketch's plane, so a shape
//! drawn inside it is a hole in it); any other part gives the plane of the
//! face under the mouse, and nothing gives the ground.

use axcenity_core::{InstanceId, World};
use axcenity_procedural::plan_sketches;
use axcenity_procedural::sketch as sketches;
use axcenity_render::glam::{Mat3, Quat, Vec3};

use super::super::pull::{self, Target};
use super::super::section::{self, SectionCut};

/// A plane to draw on, found under the mouse.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub origin: Vec3,
    pub turn: Quat,
    /// The flat sketch it is, to draw into rather than start a new one.
    pub sketch: Option<InstanceId>,
    /// The face's edges in the world, to snap to and show.
    pub loops: Vec<Vec<Vec3>>,
    /// The floor plan item (a wall, a room's floor) the face is on: a
    /// new sketch goes in it, to cut it and follow it before Bake
    /// (`procedural::plan_sketches`).
    pub host: Option<InstanceId>,
}

/// The surface `ray` meets first: see the module's notes. `grid` rounds
/// where a sketch on the ground starts.
pub fn surface_under(
    world: &World,
    ray: axcenity_scene::Ray,
    cut: Option<SectionCut>,
    grid: f32,
) -> Option<Surface> {
    if let Some(face) = pull::face_under(world, ray, cut) {
        let loops = face.loops.clone();
        match face.target {
            Target::Shape { sketch, .. } => {
                let (origin, turn) = sketches::frame(world, sketch);
                return Some(Surface {
                    origin,
                    turn,
                    sketch: Some(sketch),
                    loops,
                    host: plan_sketches::host_of(world, sketch),
                });
            }
            Target::Part { part, .. } => {
                let turn = super::turn_for(world, Some(part), face.normal);
                return Some(Surface {
                    origin: middle_of(world, part, face.anchor, turn),
                    turn,
                    sketch: None,
                    loops,
                    host: None,
                });
            }
            Target::Cap { extrude, .. } => {
                if let Some(sketch) = sketches::sketch_of(world, extrude) {
                    let (origin, turn) = sketches::frame(world, sketch);
                    let up = turn * Vec3::Y;
                    let origin = origin + up * (face.anchor - origin).dot(up);
                    // Its bottom: turned over, so the sketch faces out.
                    let turn = if face.normal.dot(up) > 0.0 {
                        turn
                    } else {
                        turn * Quat::from_rotation_x(std::f32::consts::PI)
                    };
                    // On a solid pulled out of a wall: on the wall too.
                    return Some(Surface {
                        origin,
                        turn,
                        sketch: None,
                        loops,
                        host: plan_sketches::host_of(world, sketch),
                    });
                }
            }
            Target::Side { .. } => {
                let corners = loops.first().map(Vec::as_slice).unwrap_or_default();
                let middle = if corners.is_empty() {
                    face.anchor
                } else {
                    corners.iter().copied().sum::<Vec3>() / corners.len() as f32
                };
                let host = match face.target {
                    Target::Side { extrude, .. } => sketches::sketch_of(world, extrude)
                        .and_then(|sketch| plan_sketches::host_of(world, sketch)),
                    _ => None,
                };
                return Some(Surface {
                    origin: middle,
                    turn: turn_up(face.normal),
                    sketch: None,
                    loops,
                    host,
                });
            }
            // A floor plan wall's face: a sketch on it goes in the wall.
            Target::PlanWall { wall, .. } => {
                let corners = loops.first().map(Vec::as_slice).unwrap_or_default();
                let middle = if corners.is_empty() {
                    face.anchor
                } else {
                    corners.iter().copied().sum::<Vec3>() / corners.len() as f32
                };
                return Some(Surface {
                    origin: middle,
                    turn: turn_up(face.normal),
                    sketch: None,
                    loops,
                    host: Some(wall),
                });
            }
        }
    }
    if let Some(hit) = section::pick_kept(world, ray, cut, |_| false) {
        let part = world
            .get(hit.part)
            .filter(|i| i.class().is_base_part())
            .map(|_| hit.part);
        let at = ray.at(hit.distance);
        let turn = super::turn_for(world, part, hit.normal);
        let origin = part.map_or(at, |part| middle_of(world, part, at, turn));
        return Some(Surface {
            origin,
            turn,
            sketch: None,
            loops: Vec::new(),
            // A floor plan's wall or floor: the sketch goes in it.
            host: plan_sketches::item_of(world, hit.part),
        });
    }
    // The ground, at Y = 0.
    if ray.direction.y.abs() < 1e-4 {
        return None;
    }
    let distance = -ray.origin.y / ray.direction.y;
    (distance > 0.0 && distance < 5000.0).then(|| {
        let at = ray.at(distance);
        let snap = |v: f32| super::round_to(v.into(), grid.max(0.0)) as f32;
        Surface {
            origin: Vec3::new(snap(at.x), 0.0, snap(at.z)),
            turn: Quat::IDENTITY,
            sketch: None,
            loops: Vec::new(),
            host: None,
        }
    })
}

/// The middle of `part` moved onto the plane through `at` that `turn`'s
/// up is square to, so the grid lines up with the part's face.
fn middle_of(world: &World, part: InstanceId, at: Vec3, turn: Quat) -> Vec3 {
    let Some(p) = world
        .get(part)
        .and_then(|i| i.property("Position")?.as_vector3())
    else {
        return at;
    };
    let center = Vec3::new(p.x, p.y, p.z);
    let up = turn * Vec3::Y;
    center + up * (at - center).dot(up)
}

/// A turn whose up is `normal`, its X kept level where it can be (along a
/// wall) and its Z then pointing up the wall, so a sketch on an upright
/// face stands the right way.
pub fn turn_up(normal: Vec3) -> Quat {
    let up = normal.normalize_or(Vec3::Y);
    let level = up.cross(Vec3::Y);
    let x = if level.length() > 1e-3 {
        level.normalize()
    } else {
        // Facing straight up or down: X stays X.
        Vec3::X
    };
    let z = x.cross(up).normalize();
    let x = up.cross(z);
    Quat::from_mat3(&Mat3::from_cols(x, up, z))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_up_a_wall_keeps_its_x_level() {
        for normal in [
            Vec3::X,
            -Vec3::Z,
            Vec3::new(1.0, 0.0, 1.0).normalize(),
            Vec3::Y,
            -Vec3::Y,
        ] {
            let turn = turn_up(normal);
            assert!((turn * Vec3::Y - normal).length() < 1e-5, "{normal}");
            if normal.y.abs() < 0.5 {
                assert!((turn * Vec3::X).y.abs() < 1e-5, "{normal}: X is level");
                assert!((turn * Vec3::Z).y > 0.99, "{normal}: Z is up the wall");
            }
        }
    }
}
