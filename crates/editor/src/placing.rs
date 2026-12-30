//! Dragging a part by its body to place it, like Studio: the part rests on
//! whatever surface is under the mouse (on top of the floor, against the
//! side of a wall, on a wedge's slope), without turning.
//!
//! The point where the part was grabbed stays under the mouse (sideways
//! along the surface), so the part doesn't jump when the drag starts. Over
//! empty sky the part stays where it last was.
//!
//! With "Snap move" on, the part's position lands on the world grid along
//! the surface, so parts line up. Its height off the surface always comes
//! from the surface. Surfaces that aren't flat or upright (slopes, balls)
//! have no grid, so there it follows the mouse exactly.
//!
//! With Surfaces on, a part near the edge of a face lines up with it: its
//! own faces snap flush with (or in line with) those of the parts around
//! it, along the surface, from up to `reach` units away. With Edges on, its
//! faces and middle also line up with the parts beside it (`edges::align`).
//! A selection or a Model dragged together counts as the one box around
//! it all ([`PlaceDrag::group`]): that box rests on the surface, lines up
//! and bumps into things, not only the part under the mouse. With Collisions
//! on, it won't go where it would be inside a solid part; it waits at the
//! last place it fit (see `snapping.rs`).

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, Value, Vector3, World};
use axcenity_render::glam::Vec3;
use axcenity_scene::Ray;

use crate::app::back_to_wall;
use crate::gizmo::{Pose, Snap};
use crate::snapping::points::{self, DragReport, Freedom, Sites};
use crate::snapping::{self, Obb, Obstacle, edges};

/// How close a surface's facing must be to an axis to count as flat or
/// upright for snapping (about 2.5°).
/// How far around a move markers show, as a multiple of the snap reach.
const MARKER_REACH: f32 = 5.0;
const AXIS_ALIGNED: f32 = 0.999;

/// A part being dragged by its body.
#[derive(Clone, Debug)]
pub struct PlaceDrag {
    pub part: InstanceId,
    /// Where the part was when the drag started.
    pub start: Vec3,
    /// From the point where the part was grabbed to its center.
    grab_offset: Vec3,
    /// Other parts being dragged along with it, which it can't rest on.
    pub skip: Vec<InstanceId>,
    /// The parts it can line up with or bump into (see `snapping::obstacles`).
    pub obstacles: Vec<Obstacle>,
    /// How far (units) it's pulled to line up with a face.
    pub reach: f32,
    /// Where it last fit, with Collisions on.
    last_free: Option<Vec3>,
    /// The `obstacles` that aren't walls, which a snap mustn't nudge it
    /// into (walls have their own, as drawn); found on the first move.
    neighbours: Option<Vec<Obstacle>>,
    /// The Attachments it can click to.
    pub sites: Box<Sites>,
    /// How far it has come and what it can click to, for drawing.
    pub report: Option<Box<DragReport>>,
    /// The boxes of everything dragged along (the part's own included) as
    /// the drag started, so a selection or a Model rests, lines up and
    /// bumps into things as one. Empty for the part alone.
    pub group: Vec<Obb>,
}

impl PlaceDrag {
    /// Starts dragging `part`, grabbed at the world point `grabbed`.
    pub fn start(world: &World, part: InstanceId, grabbed: Vec3) -> Option<PlaceDrag> {
        let position = world.get(part)?.property("Position")?.as_vector3()?;
        let start = Vec3::new(position.x, position.y, position.z);
        Some(PlaceDrag {
            part,
            start,
            grab_offset: start - grabbed,
            skip: Vec::new(),
            obstacles: Vec::new(),
            reach: 0.0,
            last_free: None,
            neighbours: None,
            sites: Box::default(),
            report: None,
            group: Vec::new(),
        })
    }

    /// The part's new Position for the mouse pointing along `ray`, or `None`
    /// if there's no surface under the mouse (the part then stays put).
    pub fn update(
        &mut self,
        world: &World,
        assets: &Assets,
        ray: Ray,
        snap: &Snap,
    ) -> Option<Value> {
        // Skip the part itself, so it looks for what's behind it. Surfaces
        // count as they're drawn: a MeshPart by its model, not its box.
        let mut skip = self.skip.clone();
        skip.push(self.part);
        let hit = axcenity_scene::pick_drawn(world, assets, ray, |id, _| !skip.contains(&id))?;
        let normal = hit.normal;
        // Only the sideways part of the grab offset: across the surface,
        // not off it.
        let sideways = self.grab_offset - normal * self.grab_offset.dot(normal);
        let on_surface = ray.at(hit.distance) + sideways;
        let mut position = on_surface;
        if snap.move_on && snap.move_step > 0.0 {
            snap_along_surface(&mut position, normal, snap.move_step);
        }
        // Lift the part off the surface so its box just touches it, or,
        // with others along, so the box around them all does.
        let lift = match edges::group(&self.group).filter(|_| self.group.len() > 1) {
            Some(outline) => outline.reach(normal) - (outline.center - self.start).dot(normal),
            None => axcenity_scene::part_half_extent(world, self.part, normal)?,
        };
        let free = on_surface + normal * lift;
        let mut position = position + normal * lift;
        let pose = world.get(self.part).and_then(Pose::of);
        if snap.surfaces {
            // Along the two ways across a flat or upright surface.
            let off = (0..3).find(|&i| normal[i].abs() > AXIS_ALIGNED);
            for i in (0..3).filter(|&i| Some(i) != off && off.is_some()) {
                let along = Vec3::AXES[i];
                let boxes = self.outline_at(position, pose);
                if let Some(shift) =
                    snapping::flush_moves(&boxes, along, 0.0, self.reach, &self.obstacles)
                {
                    position += along * shift;
                }
            }
        }
        // The outline lines up with the parts beside it, from where the
        // mouse has it (off the grid), along each way it found a line.
        let mut guides = Vec::new();
        let mut lined = Vec::new();
        if snap.edges
            && let Some(&outline) = self.outline_at(free, pose).first()
            && let Some(found) = edges::align(
                &outline,
                Freedom::Across(normal),
                &self.obstacles,
                self.reach,
                self.reach * edges::NEIGHBOURS,
            )
        {
            let lined_up = free + found.shift;
            for way in &found.ways {
                position += *way * (lined_up - position).dot(*way);
            }
            guides = found.guides;
            lined = found.lined;
            for guide in &mut guides {
                guide[0] += position - lined_up;
            }
        }
        let mut link = None;
        if snap.points {
            let by = position - self.start;
            let at = self.outline_at(position, pose);
            let own = points::own_points(&at, &self.sites.own, by);
            let around = points::nearby(&at, &self.obstacles, &self.sites.others, self.reach);
            if let Some(found) = points::nearest(&own, &around, Freedom::Across(normal), self.reach)
            {
                position += found.shift;
                link = Some(found.to);
                guides.clear();
            }
        }
        // Across a floor, near a wall it goes back against it, from
        // further than the faces above line up, and never into a wall.
        if snap.surfaces
            && normal.y > 0.5
            && let Some(moved) = self.against_a_wall(world, assets, position)
        {
            position = moved;
            link = None;
        }
        // Nor did the grid or a line-up nudge it into a neighbour the mouse
        // had it clear of: it sits flush against it instead.
        if snap.surfaces && normal.y > 0.5 {
            let (free_boxes, to_boxes) = (self.boxes_at(free, pose), self.boxes_at(position, pose));
            let obstacles = &self.obstacles;
            let neighbours = self.neighbours.get_or_insert_with(|| {
                obstacles
                    .iter()
                    .filter(|other| !back_to_wall::is_a_wall(world, other.id))
                    .copied()
                    .collect()
            });
            let back = snapping::out_of_neighbours(&free_boxes, &to_boxes, neighbours);
            if back != Vec3::ZERO {
                position += back;
                link = None;
            }
        }
        if snap.collisions {
            let from = self.boxes_at(self.start, pose);
            let to = self.boxes_at(position, pose);
            if snapping::collides(&from, &to, &self.obstacles) {
                position = self.last_free?;
                link = None;
                guides.clear();
            } else {
                self.last_free = Some(position);
            }
        }
        self.note_move(position, pose, link, snap);
        if let Some(report) = self.report.as_deref_mut() {
            report.guides = guides;
            report.lined = lined;
        }
        Some(Value::Vector3(Vector3::new(
            position.x, position.y, position.z,
        )))
    }

    /// Where the part goes, put at `position`, for what's dragged to sit
    /// back against a wall within [`back_to_wall::DRAG_REACH`] and out of
    /// every wall (`app/back_to_wall.rs`); `None` with none near.
    fn against_a_wall(&self, world: &World, assets: &Assets, position: Vec3) -> Option<Vec3> {
        let now = world.get(self.part)?.property("Position")?.as_vector3()?;
        let mut ids = vec![self.part];
        ids.extend(&self.skip);
        let mut body = back_to_wall::Body::of(world, &ids)?;
        body.shift(position - Vec3::new(now.x, now.y, now.z));
        let before = body.origin;
        back_to_wall::snap_to_wall(world, assets, &mut body, back_to_wall::DRAG_REACH)
            .then(|| position + body.origin - before)
    }

    /// The one box around everything being dragged with the part at
    /// `position`, for lining up: a big Model's corners, not each of its
    /// thousand parts'. Empty if the part has no box.
    fn outline_at(&self, position: Vec3, pose: Option<Pose>) -> Vec<Obb> {
        edges::group(&self.boxes_at(position, pose))
            .into_iter()
            .collect()
    }

    /// The boxes of everything being dragged with the part at `position`:
    /// the group's, moved as far as the part, or else the part's own.
    fn boxes_at(&self, position: Vec3, pose: Option<Pose>) -> Vec<Obb> {
        if self.group.is_empty() {
            return pose
                .map(|pose| vec![Obb::of(Pose { position, ..pose })])
                .unwrap_or_default();
        }
        let by = position - self.start;
        self.group.iter().map(|obb| obb.moved(by)).collect()
    }
}

impl PlaceDrag {
    /// Notes how far it's come, with the markers to show.
    fn note_move(&mut self, position: Vec3, pose: Option<Pose>, link: Option<Vec3>, snap: &Snap) {
        let at = pose.map(|pose| Obb::of(Pose { position, ..pose }));
        let targets = match at.filter(|_| snap.points) {
            Some(at) => {
                let radius = self.reach * MARKER_REACH;
                points::nearby(&[at], &self.obstacles, &self.sites.others, radius)
            }
            None => Vec::new(),
        };
        self.report = Some(Box::new(DragReport::new(
            self.start,
            position - self.start,
            at.as_ref(),
            targets,
            link,
        )));
    }
}

/// Rounds the two coordinates that run along a flat or upright surface to
/// the grid. The third (off the surface) is left alone. Nothing changes on
/// a slope.
fn snap_along_surface(position: &mut Vec3, normal: Vec3, step: f32) {
    let Some(off_surface) = (0..3).find(|&i| normal[i].abs() > AXIS_ALIGNED) else {
        return;
    };
    for i in (0..3).filter(|&i| i != off_surface) {
        position[i] = (position[i] / step).round() * step;
    }
}

#[cfg(test)]
mod tests {
    use axcenity_core::ClassName;

    use super::*;

    /// Assets with no models in them: these tests' parts are all Parts.
    fn no_models() -> Assets {
        Assets::new(env!("CARGO_MANIFEST_DIR"))
    }

    fn vector(v: Vec3) -> Value {
        Value::Vector3(Vector3::new(v.x, v.y, v.z))
    }

    fn part(world: &mut World, position: Vec3, size: Vec3) -> InstanceId {
        let id = world.create(ClassName::Part).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        world
            .set_property(id, "Position", vector(position))
            .unwrap();
        world.set_property(id, "Size", vector(size)).unwrap();
        id
    }

    /// A 40×1×40 floor with its top at y = 0, a 2-unit-thick wall standing
    /// on it at x = 10, and a 4×1×2 block on the floor at the origin.
    fn scene() -> (World, InstanceId) {
        let mut world = World::new();
        part(
            &mut world,
            Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(40.0, 1.0, 40.0),
        );
        part(
            &mut world,
            Vec3::new(10.0, 5.0, 0.0),
            Vec3::new(2.0, 10.0, 20.0),
        );
        let block = part(
            &mut world,
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::new(4.0, 1.0, 2.0),
        );
        (world, block)
    }

    fn straight_down(x: f32, z: f32) -> Ray {
        Ray {
            origin: Vec3::new(x, 50.0, z),
            direction: Vec3::NEG_Y,
        }
    }

    const NO_SNAP: Snap = Snap {
        move_on: false,
        move_step: 1.0,
        rotate_on: false,
        rotate_step: 15.0,
        surfaces: false,
        collisions: false,
        join: false,
        points: false,
        edges: false,
    };

    #[test]
    fn with_snap_points_a_body_drag_clicks_a_corner_to_a_nearby_corner_and_stays_on_the_floor() {
        let (mut world, block) = scene();
        let post = part(
            &mut world,
            Vec3::new(10.0, 2.0, 10.0),
            Vec3::new(4.0, 4.0, 4.0),
        );
        let grabbed = Vec3::new(0.0, 0.0, 0.0);
        let mut drag = PlaceDrag::start(&world, block, grabbed).unwrap();
        drag.obstacles = snapping::obstacles(&world, &[block]);
        drag.reach = 0.5;
        let snap = Snap {
            points: true,
            ..NO_SNAP
        };
        let size = world
            .get(block)
            .unwrap()
            .property("Size")
            .unwrap()
            .as_vector3()
            .unwrap();
        // Near where the block's corner meets the post's corner at (8, 8).
        let (x, z) = (8.0 - size.x / 2.0 + 0.2, 8.0 - size.z / 2.0 - 0.1);
        let value = drag.update(&world, &no_models(), straight_down(x, z), &snap);
        let at = value.unwrap().as_vector3().unwrap();
        assert!((at.x - (8.0 - size.x / 2.0)).abs() < 0.001, "x {}", at.x);
        assert!((at.z - (8.0 - size.z / 2.0)).abs() < 0.001, "z {}", at.z);
        assert!((at.y - size.y / 2.0).abs() < 0.001, "still on the floor");
        let report = drag.report.as_ref().unwrap();
        assert!(report.link.is_some());
        assert!(
            report
                .targets
                .iter()
                .any(|p| p.at == Vec3::new(8.0, 0.0, 8.0))
        );
        assert!(report.distance() > 1.0);
        let _ = post;
    }

    fn assert_at(value: Option<Value>, expected: Vec3) {
        let v = value
            .expect("a surface under the mouse")
            .as_vector3()
            .unwrap();
        let v = Vec3::new(v.x, v.y, v.z);
        assert!(v.abs_diff_eq(expected, 1e-4), "{v} is not {expected}");
    }

    #[test]
    fn the_grid_never_nudges_a_dragged_part_into_the_neighbour_it_was_let_go_beside() {
        let (mut world, block) = scene();
        // A bed whose side is at x -8.75, well away from the wall.
        part(
            &mut world,
            Vec3::new(-10.75, 1.0, 0.0),
            Vec3::new(4.0, 2.0, 6.0),
        );
        let mut drag = PlaceDrag::start(&world, block, Vec3::new(0.0, 1.0, 0.0)).unwrap();
        drag.obstacles = snapping::obstacles(&world, &[block]);
        let snap = Snap {
            move_on: true,
            surfaces: true,
            ..NO_SNAP
        };
        // Let go with its side 0.15 off the bed's: the grid's -7 would put
        // it 0.25 in, so it sits flush instead.
        let position = drag.update(&world, &no_models(), straight_down(-6.6, 0.0), &snap);
        assert_at(position, Vec3::new(-6.75, 0.5, 0.0));
        // Clear of it on the grid, the grid holds.
        let position = drag.update(&world, &no_models(), straight_down(-5.8, 0.0), &snap);
        assert_at(position, Vec3::new(-6.0, 0.5, 0.0));
        // On top of the bed it stands on it, off the grid's nudge too.
        let position = drag.update(&world, &no_models(), straight_down(-10.6, 0.3), &snap);
        assert_at(position, Vec3::new(-11.0, 2.5, 0.0));
    }

    #[test]
    fn dragging_over_the_floor_rests_the_part_on_top_of_it() {
        let (world, block) = scene();
        // Grabbed in the middle of its top.
        let mut drag = PlaceDrag::start(&world, block, Vec3::new(0.0, 1.0, 0.0)).unwrap();
        let position = drag.update(&world, &no_models(), straight_down(-6.3, 4.2), &NO_SNAP);
        assert_at(position, Vec3::new(-6.3, 0.5, 4.2));
    }

    #[test]
    fn the_point_grabbed_stays_under_the_mouse() {
        let (world, block) = scene();
        // Grabbed near its right end, 1.5 units right of its center.
        let mut drag = PlaceDrag::start(&world, block, Vec3::new(1.5, 1.0, 0.0)).unwrap();
        let position = drag.update(&world, &no_models(), straight_down(5.0, 0.0), &NO_SNAP);
        assert_at(position, Vec3::new(3.5, 0.5, 0.0));
    }

    #[test]
    fn dragging_onto_another_part_stacks_it_and_against_a_wall_puts_it_beside() {
        let (world, block) = scene();
        let mut drag = PlaceDrag::start(&world, block, Vec3::new(0.0, 1.0, 0.0)).unwrap();
        // On top of the 10-unit wall.
        let position = drag.update(&world, &no_models(), straight_down(10.0, 3.0), &NO_SNAP);
        assert_at(position, Vec3::new(10.0, 10.5, 3.0));
        // Pointing at the wall's side from the left: the block's right end
        // touches the wall (at x = 9), 2 units from its center. It was
        // grabbed half a unit above its center, which now runs along the
        // wall, so the center is half a unit below the mouse.
        let at_wall = Ray {
            origin: Vec3::new(-20.0, 4.0, 1.0),
            direction: Vec3::X,
        };
        let position = drag.update(&world, &no_models(), at_wall, &NO_SNAP);
        assert_at(position, Vec3::new(7.0, 3.5, 1.0));
    }

    #[test]
    fn over_empty_sky_there_is_nowhere_to_put_it() {
        let (world, block) = scene();
        let mut drag = PlaceDrag::start(&world, block, Vec3::new(0.0, 1.0, 0.0)).unwrap();
        let up = Ray {
            origin: Vec3::new(0.0, 5.0, 0.0),
            direction: Vec3::Y,
        };
        assert_eq!(drag.update(&world, &no_models(), up, &NO_SNAP), None);
    }

    #[test]
    fn snapping_puts_it_on_the_world_grid_along_the_surface() {
        let (world, block) = scene();
        let mut drag = PlaceDrag::start(&world, block, Vec3::new(0.0, 1.0, 0.0)).unwrap();
        // Across the floor: X and Z snap, the height comes from the floor.
        let position = drag.update(
            &world,
            &no_models(),
            straight_down(-6.3, 4.2),
            &Snap::default(),
        );
        assert_at(position, Vec3::new(-6.0, 0.5, 4.0));
        let half = Snap {
            move_step: 0.5,
            ..Snap::default()
        };
        let position = drag.update(&world, &no_models(), straight_down(-6.3, 4.2), &half);
        assert_at(position, Vec3::new(-6.5, 0.5, 4.0));
        // Against the wall: Y and Z snap, X comes from the wall.
        let at_wall = Ray {
            origin: Vec3::new(-20.0, 4.3, 1.4),
            direction: Vec3::X,
        };
        let position = drag.update(&world, &no_models(), at_wall, &Snap::default());
        assert_at(position, Vec3::new(7.0, 4.0, 1.0));
    }

    #[test]
    fn a_turned_part_rests_by_its_turned_size() {
        let (mut world, block) = scene();
        // Stood on its end: 4 units tall.
        world
            .set_property(block, "Orientation", vector(Vec3::new(0.0, 0.0, 90.0)))
            .unwrap();
        let mut drag = PlaceDrag::start(&world, block, Vec3::new(0.0, 2.5, 0.0)).unwrap();
        let position = drag.update(&world, &no_models(), straight_down(-3.0, -3.0), &NO_SNAP);
        assert_at(position, Vec3::new(-3.0, 2.0, -3.0));
    }

    /// The floor and the wall, as the viewport gives them when the block's
    /// drag starts.
    fn around_block(world: &World, block: InstanceId) -> Vec<Obstacle> {
        snapping::obstacles(world, &[block])
    }

    #[test]
    fn with_surfaces_it_lines_up_flush_with_a_wall_it_comes_near() {
        let (world, block) = scene();
        let mut drag = PlaceDrag::start(&world, block, Vec3::new(0.0, 1.0, 0.0)).unwrap();
        drag.obstacles = around_block(&world, block);
        drag.reach = 0.5;
        let surfaces = Snap {
            surfaces: true,
            ..NO_SNAP
        };
        // Its right face (8.7) is 0.3 from the wall's (9): pulled flush.
        let position = drag.update(&world, &no_models(), straight_down(6.7, 0.2), &surfaces);
        assert_at(position, Vec3::new(7.0, 0.5, 0.2));
        // Further off, it follows the mouse.
        let position = drag.update(&world, &no_models(), straight_down(5.0, 0.2), &surfaces);
        assert_at(position, Vec3::new(5.0, 0.5, 0.2));
    }

    #[test]
    fn with_edges_it_lines_up_with_a_shelf_beside_it_even_off_the_grid() {
        let (mut world, block) = scene();
        // A shelf off to the side, from x 2.5 to 8.5, not in the block's way.
        part(
            &mut world,
            Vec3::new(5.5, 1.0, 6.0),
            Vec3::new(6.0, 2.0, 1.0),
        );
        let mut drag = PlaceDrag::start(&world, block, Vec3::new(0.0, 1.0, 0.0)).unwrap();
        drag.obstacles = around_block(&world, block);
        drag.reach = 0.5;
        let edges = Snap {
            edges: true,
            ..NO_SNAP
        };
        // Its left face (2.3) is 0.2 from the shelf's (2.5): lined up.
        let position = drag.update(&world, &no_models(), straight_down(4.3, 3.2), &edges);
        assert_at(position, Vec3::new(4.5, 0.5, 3.2));
        let guides = &drag.report.as_ref().unwrap().guides;
        assert_eq!(guides.len(), 1);
        // The line runs from the block to the shelf, along x 2.5.
        assert!(guides[0].iter().all(|end| (end.x - 2.5).abs() < 1e-4));
        // With the grid on, the line still wins along X, and Z keeps the grid.
        let grid = Snap {
            move_on: true,
            ..edges
        };
        let position = drag.update(&world, &no_models(), straight_down(4.3, 3.2), &grid);
        assert_at(position, Vec3::new(4.5, 0.5, 3.0));
        assert!(
            (guides_of(&drag)[0][0].z - 3.0).abs() < 1e-4,
            "the guide follows it"
        );
        // Edges off: the grid alone.
        let position = drag.update(
            &world,
            &no_models(),
            straight_down(4.3, 3.2),
            &Snap {
                edges: false,
                ..grid
            },
        );
        assert_at(position, Vec3::new(4.0, 0.5, 3.0));
    }

    fn guides_of(drag: &PlaceDrag) -> Vec<[Vec3; 2]> {
        drag.report.as_ref().unwrap().guides.clone()
    }

    #[test]
    fn a_selection_dragged_together_rests_on_the_floor_as_one_box() {
        let (mut world, block) = scene();
        // A second part stacked on the block; it's the one grabbed.
        let top = part(
            &mut world,
            Vec3::new(0.0, 1.5, 0.0),
            Vec3::new(2.0, 1.0, 2.0),
        );
        let start_drag = |world: &World| {
            let mut drag = PlaceDrag::start(world, top, Vec3::new(0.0, 2.0, 0.0)).unwrap();
            drag.skip = vec![block];
            drag
        };
        // Alone, the grabbed part sits on the floor and the block under it
        // would go into it.
        let mut drag = start_drag(&world);
        let position = drag.update(&world, &no_models(), straight_down(-3.0, 3.0), &NO_SNAP);
        assert_at(position, Vec3::new(-3.0, 0.5, 3.0));
        // As a group, the block sits on the floor and the top stays on it.
        let mut drag = start_drag(&world);
        drag.group = [block, top]
            .iter()
            .map(|&id| Obb::of(Pose::of(world.get(id).unwrap()).unwrap()))
            .collect();
        let position = drag.update(&world, &no_models(), straight_down(-3.0, 3.0), &NO_SNAP);
        assert_at(position, Vec3::new(-3.0, 1.5, 3.0));
    }

    #[test]
    fn with_collisions_it_waits_where_it_last_fit_instead_of_going_into_the_wall() {
        let (world, block) = scene();
        let mut drag = PlaceDrag::start(&world, block, Vec3::new(0.0, 1.0, 0.0)).unwrap();
        drag.obstacles = around_block(&world, block);
        let collisions = Snap {
            collisions: true,
            ..NO_SNAP
        };
        let position = drag.update(&world, &no_models(), straight_down(5.0, 0.0), &collisions);
        assert_at(position, Vec3::new(5.0, 0.5, 0.0));
        // At 8 it would reach x = 10, into the wall (9 to 11).
        let position = drag.update(&world, &no_models(), straight_down(8.0, 0.0), &collisions);
        assert_at(position, Vec3::new(5.0, 0.5, 0.0));
        // Resting on the floor never counts as going into it.
        let position = drag.update(&world, &no_models(), straight_down(-3.0, 2.0), &collisions);
        assert_at(position, Vec3::new(-3.0, 0.5, 2.0));
    }
}
