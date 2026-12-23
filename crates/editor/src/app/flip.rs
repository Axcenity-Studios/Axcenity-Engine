//! Flip (`docs/editor/transforms.md`, Flip): the selection mirrored left to
//! right, upside down or front to back about the middle of its box, as one
//! undo step.
//!
//! A part can't be turned inside out, so each is mirrored as a turn that
//! looks the same: `M · R · N`, where `M` mirrors the world along the axis
//! and `N` mirrors the part along a plane its shape is the same on both
//! sides of. Two mirrors make a proper turn (each flips handedness once).
//! A block, ball, cylinder or capsule is the same mirrored along any of its
//! axes; a wedge only left to right (its X); a corner wedge across its
//! diagonal, so its X and Z sizes swap. A MeshPart's model isn't known to
//! be the same both sides, so it's turned, not mirrored, and Output says so.

use axcenity_core::{ClassName, InstanceId, PartType, Value, Vector3, World};
use axcenity_locale::{tr, tr_args, tr_key};
use axcenity_render::glam::{Mat3, Quat, Vec3};

use super::*;

/// One of the three ways to flip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FlipAxis {
    /// Left to right: along X.
    X,
    /// Upside down: along Y.
    Y,
    /// Front to back: along Z.
    Z,
}

impl FlipAxis {
    pub const ALL: [FlipAxis; 3] = [FlipAxis::X, FlipAxis::Y, FlipAxis::Z];

    fn index(self) -> usize {
        match self {
            FlipAxis::X => 0,
            FlipAxis::Y => 1,
            FlipAxis::Z => 2,
        }
    }

    /// The menu's and the command palette's words (an English key).
    pub fn label(self) -> &'static str {
        match self {
            FlipAxis::X => tr_key("Flip Left to Right (X)"),
            FlipAxis::Y => tr_key("Flip Upside Down (Y)"),
            FlipAxis::Z => tr_key("Flip Front to Back (Z)"),
        }
    }
}

fn vec3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn vector3(v: Vec3) -> Vector3 {
    let tidy = |x: f32| (x * 10_000.0).round() / 10_000.0 + 0.0;
    Vector3::new(tidy(v.x), tidy(v.y), tidy(v.z))
}

fn mirror(axis: usize) -> Mat3 {
    let mut scale = Vec3::ONE;
    scale[axis] = -1.0;
    Mat3::from_diagonal(scale)
}

/// How a part of `shape` can be mirrored: the plane it's the same on both
/// sides of, as a mirror in its own axes, and whether its X and Z sizes
/// swap. `along` is the part's own axis nearest the world's flip axis.
/// `None`: it isn't known to be the same both sides.
fn own_mirror(shape: Option<PartType>, along: usize) -> Option<(Mat3, bool)> {
    match shape? {
        PartType::Block | PartType::Ball | PartType::Cylinder | PartType::Capsule => {
            Some((mirror(along), false))
        }
        PartType::Wedge => Some((mirror(0), false)),
        // Its X and Z swapped: the corner wedge seen in a mirror.
        PartType::CornerWedge => Some((Mat3::from_cols(Vec3::Z, Vec3::Y, Vec3::X), true)),
    }
}

/// The part's own axis (0, 1 or 2) nearest the world's `axis`.
fn nearest_axis(turn: Quat, axis: usize) -> usize {
    let mut world = Vec3::ZERO;
    world[axis] = 1.0;
    let local = turn.inverse() * world;
    let a = local.abs();
    if a.x >= a.y && a.x >= a.z {
        0
    } else if a.y >= a.z {
        1
    } else {
        2
    }
}

/// What Flip changes in a part: its new position, orientation and size,
/// and whether it was only turned (its shape isn't the same both sides).
pub(crate) fn flipped_part(
    position: Vec3,
    orientation: Vector3,
    size: Vec3,
    shape: Option<PartType>,
    axis: usize,
    middle: f32,
) -> (Vec3, Vector3, Vec3, bool) {
    let turn = axcenity_scene::rotation_from_orientation(orientation);
    let along = nearest_axis(turn, axis);
    let (own, swaps, turned_only) = match own_mirror(shape, along) {
        Some((own, swaps)) => (own, swaps, false),
        None => (mirror(along), false, true),
    };
    let new_turn = Quat::from_mat3(&(mirror(axis) * Mat3::from_quat(turn) * own)).normalize();
    let mut at = position;
    at[axis] = 2.0 * middle - at[axis];
    let size = if swaps {
        Vec3::new(size.z, size.y, size.x)
    } else {
        size
    };
    (
        at,
        axcenity_scene::orientation_from_rotation(new_turn),
        size,
        turned_only,
    )
}

/// The box round every part in `ids` (and inside them), its low and high
/// corners, from each part's turned corners.
fn bounds(world: &World, ids: &[InstanceId]) -> Option<(Vec3, Vec3)> {
    let mut low = Vec3::splat(f32::MAX);
    let mut high = Vec3::splat(f32::MIN);
    let mut any = false;
    for &id in ids {
        for id in std::iter::once(id).chain(world.descendants_iter(id)) {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let Some(Value::Vector3(at)) = instance.property("Position") else {
                continue;
            };
            let size = match instance.property("Size") {
                Some(Value::Vector3(size)) => vec3(*size),
                _ => Vec3::ZERO,
            };
            let turn = match instance.property("Orientation") {
                Some(Value::Vector3(o)) => axcenity_scene::rotation_from_orientation(*o),
                _ => Quat::IDENTITY,
            };
            for corner in 0..8 {
                let sign = Vec3::new(
                    if corner & 1 == 0 { -0.5 } else { 0.5 },
                    if corner & 2 == 0 { -0.5 } else { 0.5 },
                    if corner & 4 == 0 { -0.5 } else { 0.5 },
                );
                let p = vec3(*at) + turn * (size * sign);
                low = low.min(p);
                high = high.max(p);
                any = true;
            }
        }
    }
    any.then_some((low, high))
}

impl EditorApp {
    /// Mirrors the selection along `axis` about the middle of its box, as
    /// one undo step. Parts and what stands free in the world flip;
    /// sketches and what generators make are left as they are, and said.
    pub(super) fn flip_selected(&mut self, axis: FlipAxis) {
        let roots: Vec<InstanceId> = self
            .selection_roots()
            .into_iter()
            .filter(|&id| tree::check_editable(&self.world, id).is_ok())
            .collect();
        let Some((low, high)) = bounds(&self.world, &roots) else {
            self.output
                .info(tr("Flip: select the parts or models to flip first."));
            return;
        };
        let a = axis.index();
        let middle = (low[a] + high[a]) / 2.0;
        let before = self.world.clone();
        let (mut turned, mut left) = (0, 0);
        for &root in &roots {
            let inside: Vec<InstanceId> = std::iter::once(root)
                .chain(self.world.descendants_iter(root))
                .collect();
            for id in inside {
                match self.flip_one(id, a, middle) {
                    Flipped::Mirrored | Flipped::NotPlaced => {}
                    Flipped::Turned => turned += 1,
                    Flipped::Left => left += 1,
                }
            }
        }
        let label = match roots.as_slice() {
            [one] => format!("Flip {}", self.world.get(*one).map_or("", |i| i.name())),
            many => format!("Flip {} items", many.len()),
        };
        self.history.record_world(&mut self.world, label, before);
        self.history.seal();
        self.generate_frame();
        if turned > 0 {
            self.output.info(tr_args(
                "Flip: {count} mesh parts were turned, not mirrored: a model can't be mirrored \
                 yet.",
                &[("count", &turned)],
            ));
        }
        if left > 0 {
            self.output.info(tr_args(
                "Flip: {count} sketches or floor plans were left as they are: they can't be \
                 flipped yet.",
                &[("count", &left)],
            ));
        }
    }

    fn flip_one(&mut self, id: InstanceId, axis: usize, middle: f32) -> Flipped {
        let Some(instance) = self.world.get(id) else {
            return Flipped::NotPlaced;
        };
        let Some(Value::Vector3(position)) = instance.property("Position").cloned() else {
            return Flipped::NotPlaced;
        };
        let class = instance.class();
        if axcenity_core::spline::is_generated(&self.world, id) {
            return Flipped::NotPlaced;
        }
        // A sketch's and a floor plan's pieces are placed in their plane:
        // the whole is left as it is.
        let kept = |class: ClassName| matches!(class, ClassName::Sketch | ClassName::FloorPlan);
        if kept(class) || axcenity_core::spline::is_generator(class) {
            return Flipped::Left;
        }
        let mut up = instance.parent();
        while let Some(parent) = up.and_then(|id| self.world.get(id)) {
            if kept(parent.class()) {
                return Flipped::NotPlaced;
            }
            up = parent.parent();
        }
        let size = match instance.property("Size") {
            Some(Value::Vector3(size)) => Some(vec3(*size)),
            _ => None,
        };
        let Some(size) = size else {
            // What stands free in the world (a light not on a part) moves
            // to its mirrored place; what sits on a part goes with it.
            let free = matches!(
                axcenity_scene::mount_of(&self.world, instance),
                Some(axcenity_scene::Mount::Free { .. })
            );
            if free {
                let mut at = vec3(position);
                at[axis] = 2.0 * middle - at[axis];
                let _ = self
                    .world
                    .set_property(id, "Position", Value::Vector3(vector3(at)));
            }
            return Flipped::NotPlaced;
        };
        let orientation = match instance.property("Orientation") {
            Some(Value::Vector3(o)) => *o,
            _ => Vector3::new(0.0, 0.0, 0.0),
        };
        let shape = match instance.property("Shape") {
            Some(Value::PartType(shape)) => Some(*shape),
            _ if class == ClassName::Part => Some(PartType::Block),
            _ => None,
        };
        let (at, turn, size, turned_only) =
            flipped_part(vec3(position), orientation, size, shape, axis, middle);
        let _ = self
            .world
            .set_property(id, "Position", Value::Vector3(vector3(at)));
        let _ = self
            .world
            .set_property(id, "Orientation", Value::Vector3(turn));
        let _ = self
            .world
            .set_property(id, "Size", Value::Vector3(vector3(size)));
        if turned_only {
            Flipped::Turned
        } else {
            Flipped::Mirrored
        }
    }
}

enum Flipped {
    Mirrored,
    Turned,
    /// A sketch or a generator, left as it was.
    Left,
    /// Nothing of its own to move: it isn't placed in the world, or it
    /// goes with what it's on.
    NotPlaced,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a point given in a part's own half-sizes (−1 to 1 on each axis)
    /// is in the world.
    fn point(at: Vec3, orientation: Vector3, size: Vec3, local: Vec3) -> Vec3 {
        at + axcenity_scene::rotation_from_orientation(orientation) * (size * local * 0.5)
    }

    fn mirrored(p: Vec3, axis: usize, middle: f32) -> Vec3 {
        let mut p = p;
        p[axis] = 2.0 * middle - p[axis];
        p
    }

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-3
    }

    #[test]
    fn a_wedge_flipped_front_to_back_faces_the_other_way() {
        let at = Vec3::new(1.0, 0.5, 3.0);
        let size = Vec3::new(2.0, 1.0, 4.0);
        let (to, turn, new_size, turned) = flipped_part(
            at,
            Vector3::new(0.0, 0.0, 0.0),
            size,
            Some(PartType::Wedge),
            2,
            0.0,
        );
        assert!(!turned);
        assert!(close(to, Vec3::new(1.0, 0.5, -3.0)), "{to}");
        assert_eq!(new_size, size);
        // Its high back edge is where the mirror puts it.
        let edge = Vec3::new(0.0, 1.0, 1.0);
        let before = point(at, Vector3::new(0.0, 0.0, 0.0), size, edge);
        assert!(close(
            point(to, turn, new_size, edge),
            mirrored(before, 2, 0.0)
        ));
    }

    #[test]
    fn a_turned_corner_wedges_peak_lands_in_the_mirror_with_its_sizes_swapped() {
        let at = Vec3::new(4.0, 1.0, -2.0);
        let orientation = Vector3::new(0.0, 30.0, 0.0);
        let size = Vec3::new(2.0, 3.0, 5.0);
        let (to, turn, new_size, _) =
            flipped_part(at, orientation, size, Some(PartType::CornerWedge), 0, 1.0);
        assert_eq!(new_size, Vec3::new(5.0, 3.0, 2.0));
        // The peak, and the bottom's three corners round it.
        for local in [
            Vec3::new(1.0, 1.0, 1.0),
            Vec3::new(-1.0, -1.0, -1.0),
            Vec3::new(1.0, -1.0, -1.0),
            Vec3::new(-1.0, -1.0, 1.0),
        ] {
            let before = point(at, orientation, size, local);
            // A corner wedge's X and Z swap: the same corner is (z, y, x).
            let swapped = Vec3::new(local.z, local.y, local.x);
            let after = point(to, turn, new_size, swapped);
            assert!(
                close(after, mirrored(before, 0, 1.0)),
                "{local}: {after} vs {before}"
            );
        }
    }

    #[test]
    fn a_tilted_block_keeps_every_corner_in_the_mirror() {
        let at = Vec3::new(0.0, 2.0, 0.0);
        let orientation = Vector3::new(20.0, 45.0, 10.0);
        let size = Vec3::new(1.0, 2.0, 3.0);
        let (to, turn, new_size, turned) =
            flipped_part(at, orientation, size, Some(PartType::Block), 1, 0.0);
        assert!(!turned);
        let corners = |at, orientation, size| {
            (0..8)
                .map(|c| {
                    let s = |bit: i32| if c & bit == 0 { -1.0 } else { 1.0 };
                    point(at, orientation, size, Vec3::new(s(1), s(2), s(4)))
                })
                .collect::<Vec<_>>()
        };
        let after = corners(to, turn, new_size);
        for before in corners(at, orientation, size) {
            let want = mirrored(before, 1, 0.0);
            assert!(after.iter().any(|&p| close(p, want)), "{want} missing");
        }
    }

    #[test]
    fn flipping_a_row_of_parts_mirrors_it_about_its_middle_in_one_step() {
        let mut app = EditorApp::new(None);
        let workspace = app.world.workspace();
        let mut parts = Vec::new();
        for (x, shape) in [(0.0, PartType::Block), (6.0, PartType::Wedge)] {
            let part = app.world.create(ClassName::Part).unwrap();
            let v = |x, y, z| Value::Vector3(Vector3::new(x, y, z));
            app.world
                .set_property(part, "Position", v(x, 0.5, 0.0))
                .unwrap();
            app.world
                .set_property(part, "Size", v(2.0, 1.0, 2.0))
                .unwrap();
            app.world
                .set_property(part, "Shape", Value::PartType(shape))
                .unwrap();
            app.world.set_parent(part, Some(workspace)).unwrap();
            parts.push(part);
        }
        app.history.seal();
        app.selection = parts.clone();
        app.selected = parts.last().copied();
        let steps = app.history.step_numbers().0.len();
        app.flip_selected(FlipAxis::X);
        assert_eq!(app.history.step_numbers().0.len(), steps + 1);
        let x = |app: &EditorApp, id| match app.world.get(id).unwrap().property("Position") {
            Some(Value::Vector3(at)) => at.x,
            _ => panic!(),
        };
        // The box runs from -1 to 7: its middle is 3.
        assert!((x(&app, parts[0]) - 6.0).abs() < 1e-4);
        assert!((x(&app, parts[1]) - 0.0).abs() < 1e-4);
        app.undo();
        assert!((x(&app, parts[0]) - 0.0).abs() < 1e-4);
    }
}
