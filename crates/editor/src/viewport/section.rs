//! Section views in the Scene view (Model > Measure > Section;
//! `docs/editor/measure.md`, "Section views"): the scene cut open at a
//! height, or to a box, so the inside of a building shows. The renderer
//! does the cutting and fills what it opens (`DrawList::section`); this
//! leaves out what's cut away whole, picks only what's kept, and draws the
//! box's edges.

use std::collections::{HashMap, HashSet};

use axcenity_core::{InstanceId, World};
use axcenity_render::glam::{Mat4, Vec3};
use axcenity_render::{DrawItem, DrawList, Section, Shape};
use eframe::egui::{self, Color32, Stroke};

use super::Screen;

/// The edges of a section box.
const BOX_COLOR: Color32 = Color32::from_rgb(120, 190, 255);

/// How the Scene view is cut open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SectionCut {
    /// Everything above this height is cut away: a plan view.
    Below(f32),
    /// Only what's inside this box (world axes) is kept.
    Inside { min: Vec3, max: Vec3 },
}

impl SectionCut {
    /// The planes the renderer cuts by.
    pub fn section(self) -> Section {
        match self {
            SectionCut::Below(height) => Section::below(height),
            SectionCut::Inside { min, max } => Section::inside(min, max),
        }
    }
}

/// Each model's box in its own space, by mesh, so a frame doesn't read
/// every corner of every model again.
#[derive(Default)]
pub(crate) struct MeshBoxes(HashMap<u64, (Vec3, Vec3)>);

/// About as many models as a big place has: past this the boxes are
/// worked out again, so models no longer drawn don't pile up.
const MOST_BOXES: usize = 8192;

impl MeshBoxes {
    fn of(&mut self, shape: &Shape) -> (Vec3, Vec3) {
        let Shape::Mesh(mesh) = shape else {
            // Blocks, balls, cylinders and wedges are made one unit across.
            return (Vec3::splat(-0.5), Vec3::splat(0.5));
        };
        if self.0.len() >= MOST_BOXES {
            self.0.clear();
        }
        *self.0.entry(mesh.key()).or_insert_with(|| {
            mesh.positions().iter().fold(
                (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
                |(low, high), &corner| {
                    let corner = Vec3::from(corner);
                    (low.min(corner), high.max(corner))
                },
            )
        })
    }
}

/// Cuts `list` open by `cut`: the renderer cuts what the planes go
/// through, and what's cut away whole is left out, so it casts no shadow
/// into what's kept. Posed (skinned) items stay, as their corners move.
///
/// What `whole` names ([`whole_items`]) isn't cut through: what the cut
/// would go through is left out whole too, so a staircase shows its steps
/// up to the cut, not their insides filling the stairwell like a box.
pub(crate) fn cut_open(list: &mut DrawList, cut: SectionCut, boxes: &mut MeshBoxes, whole: &Whole) {
    let section = cut.section();
    list.items.retain(|item| {
        if item.skin.is_some() {
            return true;
        }
        let (min, max) = boxes.of(&item.shape);
        // A mesh with no corners has nothing to draw either way.
        if !min.cmple(max).all() {
            return true;
        }
        if whole.names(item) {
            return keeps_box(&section, item.transform, min, max);
        }
        !section.hides_box(item.transform, min, max)
    });
    list.section = Some(section);
}

/// Whether all of the box from `min` to `max`, placed by `transform`, is
/// kept by `section`.
fn keeps_box(section: &Section, transform: Mat4, min: Vec3, max: Vec3) -> bool {
    (0..8).all(|i| {
        let corner = transform.transform_point3(Vec3::new(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        ));
        section
            .cuts()
            .all(|plane| plane.normal.dot(corner) <= plane.offset + 1e-3)
    })
}

/// What a cut leaves out whole rather than slicing ([`cut_open`]): every
/// floor plan stair's parts (its steps, railings and landings), which a
/// slice would show as a solid block. Models are known by their
/// [`DrawItem::id`]; plain parts, drawn with none, by where they're placed.
#[derive(Default)]
pub(crate) struct Whole {
    ids: HashSet<u64>,
    /// Plain parts' placements, by their middle to a hundredth of a unit.
    placed: HashMap<[i32; 3], Vec<Mat4>>,
}

impl Whole {
    fn key(transform: &Mat4) -> [i32; 3] {
        let at = transform.w_axis.truncate() * 100.0;
        [
            at.x.round() as i32,
            at.y.round() as i32,
            at.z.round() as i32,
        ]
    }

    fn names(&self, item: &DrawItem) -> bool {
        if item.id != 0 {
            return self.ids.contains(&item.id);
        }
        self.placed
            .get(&Self::key(&item.transform))
            .is_some_and(|placed| {
                placed
                    .iter()
                    .any(|transform| transform.abs_diff_eq(item.transform, 1e-4))
            })
    }
}

/// [`Whole`] for `world`: its floor plan stairs' parts.
pub(crate) fn whole_items(world: &World) -> Whole {
    let mut whole = Whole::default();
    let workspace = world.workspace();
    let stairs = world.descendants_iter(workspace).filter(|&id| {
        world
            .get(id)
            .is_some_and(|i| i.class() == axcenity_core::ClassName::PlanStair)
    });
    for part in stairs.flat_map(|stair| world.descendants(stair)) {
        let Some(instance) = world.get(part) else {
            continue;
        };
        if instance.class() == axcenity_core::ClassName::Part
            && let Some(transform) = axcenity_scene::instance_box(world, part)
        {
            whole
                .placed
                .entry(Whole::key(&transform))
                .or_default()
                .push(transform);
        } else {
            whole.ids.insert(axcenity_scene::item_id(part));
        }
    }
    whole
}

/// The nearest part along `ray` that's kept by `cut` (with no cut, the
/// nearest), leaving out what `skip` names: a click goes through what's
/// cut away to what's inside.
pub(crate) fn pick_kept(
    world: &World,
    ray: axcenity_scene::Ray,
    cut: Option<SectionCut>,
    skip: impl Fn(InstanceId) -> bool,
) -> Option<axcenity_scene::Hit> {
    let Some(cut) = cut else {
        return axcenity_scene::pick_hit_where(world, ray, skip);
    };
    let (near, far) = cut.section().clip(ray.origin, ray.direction)?;
    let start = axcenity_scene::Ray {
        origin: ray.at(near),
        direction: ray.direction,
    };
    axcenity_scene::pick_hit_where(world, start, skip)
        .map(|hit| axcenity_scene::Hit {
            distance: hit.distance + near,
            ..hit
        })
        .filter(|hit| hit.distance <= far)
}

/// Draws a section box's twelve edges, so it's clear where the cut is.
pub(super) fn paint(painter: &egui::Painter, screen: &Screen, cut: SectionCut) {
    let SectionCut::Inside { min, max } = cut else {
        return;
    };
    let corner = |i: usize| {
        Vec3::new(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        )
    };
    let shadow = Stroke::new(3.0_f32, Color32::from_black_alpha(110));
    let stroke = Stroke::new(1.5_f32, BOX_COLOR);
    for a in 0..8 {
        // Each edge once: to the corners one step further along an axis.
        for bit in [1, 2, 4] {
            if a & bit == 0
                && let Some(line) = screen.line(corner(a), corner(a | bit))
            {
                painter.line_segment(line, shadow);
                painter.line_segment(line, stroke);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{ClassName, Value, Vector3};
    use axcenity_render::glam::{Mat4, Quat};
    use axcenity_render::{Camera, DrawItem, Material};

    fn block_at(y: f32) -> DrawItem {
        DrawItem {
            lod_bias: 1.0,
            shape: Shape::Block,
            transform: Mat4::from_scale_rotation_translation(
                Vec3::splat(2.0),
                Quat::IDENTITY,
                Vec3::new(0.0, y, 0.0),
            ),
            material: Material::default(),
            uv_tile: 0.0,
            casts_shadow: true,
            id: 0,
            cull_distance: 0.0,
            skin: None,
            sway: None,
            decal_role: Default::default(),
            weather: Default::default(),
        }
    }

    #[test]
    fn what_is_cut_away_whole_is_left_out_and_what_is_cut_through_stays() {
        let camera = Camera {
            position: Vec3::new(0.0, 10.0, 10.0),
            look_at: Vec3::ZERO,
            fov_y_degrees: 70.0,
        };
        let mut list = axcenity_scene::build_draw_list(
            &World::new(),
            &axcenity_assets::Assets::default(),
            camera,
        );
        list.items = vec![block_at(0.0), block_at(3.5), block_at(8.0)];
        cut_open(
            &mut list,
            SectionCut::Below(4.0),
            &mut MeshBoxes::default(),
            &Whole::default(),
        );
        let heights: Vec<f32> = list
            .items
            .iter()
            .map(|item| item.transform.w_axis.y)
            .collect();
        assert_eq!(heights, [0.0, 3.5], "the block over the cut is left out");
        assert_eq!(list.section, Some(Section::below(4.0)));
    }

    #[test]
    fn a_stairs_steps_through_the_cut_are_left_out_whole_and_those_under_it_stay() {
        let camera = Camera {
            position: Vec3::new(0.0, 10.0, 10.0),
            look_at: Vec3::ZERO,
            fov_y_degrees: 70.0,
        };
        let mut list = axcenity_scene::build_draw_list(
            &World::new(),
            &axcenity_assets::Assets::default(),
            camera,
        );
        // Steps 2 tall at 1, 2.5 (under the cut at 4) and 3.5 (through
        // it), and a wall through it.
        let step = |y: f32, id: u64| DrawItem { id, ..block_at(y) };
        list.items = vec![step(1.0, 1), step(2.5, 2), step(3.5, 3), step(3.5, 9)];
        let whole = Whole {
            ids: [1, 2, 3].into_iter().collect(),
            ..Default::default()
        };
        cut_open(
            &mut list,
            SectionCut::Below(4.0),
            &mut MeshBoxes::default(),
            &whole,
        );
        let ids: Vec<u64> = list.items.iter().map(|item| item.id).collect();
        assert_eq!(
            ids,
            [1, 2, 9],
            "the step through the cut goes; the wall is cut"
        );
    }

    #[test]
    fn a_click_goes_through_what_is_cut_away() {
        let mut world = World::new();
        let workspace = world.workspace();
        let part = |world: &mut World, y: f32| {
            let id = world.create(ClassName::Part).unwrap();
            world.set_parent(id, Some(workspace)).unwrap();
            world
                .set_property(id, "Size", Value::Vector3(Vector3::new(4.0, 1.0, 4.0)))
                .unwrap();
            world
                .set_property(id, "Position", Value::Vector3(Vector3::new(0.0, y, 0.0)))
                .unwrap();
            id
        };
        let floor = part(&mut world, 0.0);
        let ceiling = part(&mut world, 6.0);
        let down = axcenity_scene::Ray {
            origin: Vec3::new(0.0, 20.0, 0.0),
            direction: Vec3::NEG_Y,
        };
        let pick = |cut| pick_kept(&world, down, cut, |_| false).map(|hit| hit.part);
        assert_eq!(pick(None), Some(ceiling));
        assert_eq!(pick(Some(SectionCut::Below(3.0))), Some(floor));
        let hit = pick_kept(&world, down, Some(SectionCut::Below(3.0)), |_| false).unwrap();
        assert!(
            (hit.distance - 19.5).abs() < 1e-4,
            "measured from the camera"
        );
        // A box that keeps neither: nothing is picked.
        let beside = SectionCut::Inside {
            min: Vec3::new(10.0, -1.0, 10.0),
            max: Vec3::new(12.0, 8.0, 12.0),
        };
        assert_eq!(pick(Some(beside)), None);
    }
}
