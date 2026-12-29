//! The ground round the camera, for the light it bounces up
//! (`Lighting.GroundFromWorld`, `Sky::world_ground`): the average albedo
//! of what tops each cell of the weather's sky grid (64 by 64 units round
//! the camera, cast down from the sky, `WeatherState::ground_cells`), each
//! cell's colour taken from what's drawn there (its part's material, or
//! its terrain chunk's layers by their share of its weights) as the ray
//! traced scene takes a hit's (`axcenity_render::Albedos`, whose textures'
//! averages are worked out on a thread of their own: a cell whose texture
//! isn't ready waits for a later frame).
//!
//! Until 2026-12-29 every surface facing down a little took the ground's
//! light from Lighting's `GroundColor`, a dark grey (about 10% albedo,
//! where open ground is about 20%), whatever it stood on: a wall in the
//! shade over a lawn was lit by the sky's blue light and half the bounce
//! it should have (the road thread's noise wall).
//!
//! A cell's colour is worked out once for what tops it and kept while that
//! stays (`GroundCell::part` and its height), at most [`CELLS_A_FRAME`]
//! new ones a frame, so a frame whose ground is known costs a pass over
//! the 4,096 cells.

use std::collections::{HashMap, HashSet};

use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{Albedos, DrawItem, DrawList};

/// A cell of the sky grid with what tops it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GroundCell {
    /// Its world cell: X and Z, 1 unit each.
    pub cell: [i32; 2],
    /// The top's world Y.
    pub top: f32,
    /// The part or terrain it is.
    pub part: InstanceId,
}

/// The most cells whose colour is worked out in a frame.
const CELLS_A_FRAME: usize = 512;

/// The fewest cells with a colour known for the ground to be said.
const FEWEST_CELLS: usize = 64;

/// Each cell's colour, kept between frames.
#[derive(Debug, Default)]
pub(crate) struct GroundBounce {
    albedos: Albedos,
    /// By world cell: what topped it (part and its height in quarter
    /// units) and its colour.
    known: HashMap<[i32; 2], (InstanceId, i32, Vec3)>,
}

impl GroundBounce {
    /// The average albedo (linear) of `cells`, from what `list` draws
    /// there. `None` while too few are known.
    pub(crate) fn albedo(
        &mut self,
        cells: &[GroundCell],
        list: &DrawList,
        world: &World,
    ) -> Option<Vec3> {
        let height = |top: f32| (top * 4.0).round() as i32;
        let wanted: Vec<&GroundCell> = cells
            .iter()
            .filter(|cell| {
                self.known
                    .get(&cell.cell)
                    .is_none_or(|&(part, top, _)| part != cell.part || top != height(cell.top))
            })
            .take(CELLS_A_FRAME)
            .collect();
        if !wanted.is_empty() {
            let parts: HashSet<InstanceId> = wanted.iter().map(|cell| cell.part).collect();
            let found = Found::of(&parts, list, world);
            for cell in wanted {
                let middle = [cell.cell[0] as f32 + 0.5, cell.cell[1] as f32 + 0.5];
                // A texture still being worked out: the cell waits.
                if let Some(albedo) = found.albedo(&mut self.albedos, cell.part, middle, world) {
                    self.known
                        .insert(cell.cell, (cell.part, height(cell.top), albedo));
                }
            }
        }
        // Only the cells round the camera now.
        let here: HashSet<[i32; 2]> = cells.iter().map(|cell| cell.cell).collect();
        self.known.retain(|cell, _| here.contains(cell));
        let mut sum = Vec3::ZERO;
        let mut count = 0;
        for cell in cells {
            if let Some(&(part, top, albedo)) = self.known.get(&cell.cell)
                && part == cell.part
                && top == height(cell.top)
            {
                sum += albedo;
                count += 1;
            }
        }
        (count >= FEWEST_CELLS).then(|| sum / count as f32)
    }
}

/// The draw items of the parts and terrains wanted, found in one pass over
/// the list.
struct Found<'a> {
    /// A part's first item.
    parts: HashMap<InstanceId, &'a DrawItem>,
    /// Each wanted terrain's chunks.
    terrains: HashMap<InstanceId, Vec<&'a DrawItem>>,
}

impl<'a> Found<'a> {
    fn of(wanted: &HashSet<InstanceId>, list: &'a DrawList, world: &World) -> Self {
        let mut parts = HashMap::new();
        let mut terrains: HashMap<InstanceId, Vec<&DrawItem>> = HashMap::new();
        let mut by_item: HashMap<u64, InstanceId> = HashMap::new();
        let mut by_layers: HashMap<u64, InstanceId> = HashMap::new();
        for &id in wanted {
            match world.get(id).map(|instance| instance.class()) {
                Some(ClassName::Terrain) => {
                    by_layers.insert(crate::terrain::layers_id(id), id);
                }
                Some(_) => {
                    by_item.insert(crate::item_id(id), id);
                }
                None => {}
            }
        }
        let items = list
            .items
            .iter()
            .chain(list.chunks.iter().flat_map(|chunk| chunk.items.iter()));
        for item in items {
            if let Some(terrain) = &item.material.terrain {
                if let Some(&id) = by_layers.get(&terrain.layers.id) {
                    terrains.entry(id).or_default().push(item);
                }
            } else if item.id != 0
                && let Some(&id) = by_item.get(&item.id)
            {
                parts.entry(id).or_insert(item);
            }
        }
        Self { parts, terrains }
    }

    /// The albedo of `part` at world X and Z `at`: its drawn material's,
    /// the terrain chunk's under `at`, or failing those its `Color`. `None`
    /// while a texture of it is being worked out.
    fn albedo(
        &self,
        albedos: &mut Albedos,
        part: InstanceId,
        at: [f32; 2],
        world: &World,
    ) -> Option<Vec3> {
        if let Some(chunks) = self.terrains.get(&part) {
            let under = chunks.iter().find(|item| {
                let Some(ground) = item
                    .material
                    .terrain
                    .as_ref()
                    .and_then(|terrain| terrain.ground.as_ref())
                else {
                    return false;
                };
                let (width, depth) = ground.heights.size();
                let reach = |axis: usize, samples: u32| {
                    let from = ground.origin[axis];
                    let to = from + ground.cell[axis] * samples.saturating_sub(1) as f32;
                    (from..=to).contains(&at[axis])
                };
                reach(0, width) && reach(1, depth)
            });
            if let Some(item) = under.or(chunks.first()) {
                return albedos.of(&item.material);
            }
        }
        if let Some(item) = self.parts.get(&part) {
            return albedos.of(&item.material);
        }
        let color = world
            .get(part)
            .and_then(|instance| instance.property("Color"))
            .and_then(Value::as_color3)
            .map_or([0.5; 3], |color| [color.r, color.g, color.b]);
        Some(Vec3::from(color.map(linear)))
    }
}

/// An sRGB channel in linear light.
fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{Color3, Vector3};
    use axcenity_render::Camera;

    use axcenity_assets::Assets;

    /// A terrain of one layer of `color` (sRGB), 64 units across, and a
    /// 20 × 20 slab of `slab` beside it.
    fn ground(color: Color3, slab: Color3) -> (World, InstanceId, InstanceId) {
        let mut world = World::new();
        let terrain = world.create(ClassName::Terrain).unwrap();
        world.set_parent(terrain, Some(world.workspace())).unwrap();
        world
            .set_property(
                terrain,
                "Size",
                Value::Vector3(Vector3::new(64.0, 20.0, 64.0)),
            )
            .unwrap();
        let layer = world.create(ClassName::TerrainLayer).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        world
            .set_property(layer, "Color", Value::Color3(color))
            .unwrap();
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        for (name, value) in [
            ("Size", Value::Vector3(Vector3::new(20.0, 1.0, 20.0))),
            ("Position", Value::Vector3(Vector3::new(100.0, 0.0, 0.0))),
            ("Color", Value::Color3(slab)),
            ("Anchored", Value::Bool(true)),
        ] {
            world.set_property(part, name, value).unwrap();
        }
        (world, terrain, part)
    }

    fn list_of(world: &World) -> DrawList {
        crate::build_draw_list(
            world,
            &Assets::default(),
            Camera {
                position: axcenity_render::glam::Vec3::new(0.0, 30.0, 0.0),
                look_at: axcenity_render::glam::Vec3::new(0.0, 0.0, -1.0),
                fov_y_degrees: 70.0,
            },
        )
    }

    /// 16 × 16 cells from `from`, all topped by `part`.
    fn cells(part: InstanceId, from: [i32; 2], top: f32) -> Vec<GroundCell> {
        (0..256)
            .map(|i| GroundCell {
                cell: [from[0] + i % 16, from[1] + i / 16],
                top,
                part,
            })
            .collect()
    }

    fn srgb(c: f32) -> f32 {
        linear(c)
    }

    /// Over a lawn the ground is the lawn's green, over the road slab the
    /// road's grey, each in linear light as the renderer lights with it.
    #[test]
    fn the_ground_is_the_colour_drawn_where_the_camera_is() {
        let grass = Color3::new(0.3, 0.45, 0.15);
        let asphalt = Color3::new(0.25, 0.25, 0.26);
        let (world, terrain, road) = ground(grass, asphalt);
        let list = list_of(&world);
        let mut ground = GroundBounce::default();
        let lawn = ground
            .albedo(&cells(terrain, [-8, -8], 0.0), &list, &world)
            .expect("the lawn is known");
        let want = Vec3::new(srgb(0.3), srgb(0.45), srgb(0.15));
        assert!((lawn - want).abs().max_element() < 0.02, "{lawn} vs {want}");
        let slab = ground
            .albedo(&cells(road, [92, -8], 0.5), &list, &world)
            .expect("the road is known");
        let want = Vec3::new(srgb(0.25), srgb(0.25), srgb(0.26));
        assert!((slab - want).abs().max_element() < 0.02, "{slab} vs {want}");
    }

    /// Too few cells known says nothing (the fixed GroundColor stays); a
    /// frame works out at most `CELLS_A_FRAME` new cells, and a cell whose
    /// top hasn't changed isn't worked out again.
    #[test]
    fn the_ground_is_worked_out_a_little_a_frame_and_kept() {
        let (world, terrain, road) = ground(Color3::new(0.8, 0.7, 0.5), Color3::new(0.2, 0.2, 0.2));
        let list = list_of(&world);
        let mut ground = GroundBounce::default();
        let few = &cells(terrain, [0, 0], 0.0)[..FEWEST_CELLS - 1];
        assert_eq!(ground.albedo(few, &list, &world), None);
        // 32 × 32 cells: two frames to know them all.
        let mut ground = GroundBounce::default();
        let mut many: Vec<GroundCell> = (0..1024)
            .map(|i| GroundCell {
                cell: [i % 32 - 16, i / 32 - 16],
                top: 0.0,
                part: terrain,
            })
            .collect();
        ground.albedo(&many, &list, &world).unwrap();
        assert_eq!(ground.known.len(), CELLS_A_FRAME);
        ground.albedo(&many, &list, &world).unwrap();
        assert_eq!(ground.known.len(), 1024);
        // The road slab laid over a quarter of them: those are worked out
        // again, and the ground darkens by a quarter of the difference.
        let sand = ground.albedo(&many, &list, &world).unwrap();
        for cell in many.iter_mut().take(256) {
            cell.part = road;
            cell.top = 0.5;
        }
        let mixed = ground.albedo(&many, &list, &world).unwrap();
        let road_albedo = Vec3::splat(srgb(0.2));
        let want = sand * 0.75 + road_albedo * 0.25;
        assert!(
            (mixed - want).abs().max_element() < 0.01,
            "{mixed} vs {want}"
        );
        // Cells no longer round the camera are forgotten.
        ground.albedo(&many[..512], &list, &world).unwrap();
        assert_eq!(ground.known.len(), 512);
    }
}

#[cfg(test)]
mod cost {
    use super::*;
    use axcenity_assets::Assets;
    use axcenity_core::{Color3, Vector3};
    use axcenity_render::Camera;

    /// What a frame costs once the ground round the camera is known (all
    /// 4,096 cells), and while the camera walks on (a row of 64 new cells
    /// a frame): run with `--release --ignored --nocapture`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn ground_bounce_cost() {
        let mut world = World::new();
        let terrain = world.create(ClassName::Terrain).unwrap();
        world.set_parent(terrain, Some(world.workspace())).unwrap();
        let layer = world.create(ClassName::TerrainLayer).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        world
            .set_property(layer, "Color", Value::Color3(Color3::new(0.4, 0.5, 0.2)))
            .unwrap();
        // 2,000 parts among the items, as a street's.
        for i in 0..2000 {
            let part = world.create(ClassName::Part).unwrap();
            world.set_parent(part, Some(world.workspace())).unwrap();
            let at = Vector3::new((i % 50) as f32 * 3.0, 1.0, (i / 50) as f32 * 3.0);
            world
                .set_property(part, "Position", Value::Vector3(at))
                .unwrap();
        }
        let list = crate::build_draw_list(
            &world,
            &Assets::default(),
            Camera {
                position: axcenity_render::glam::Vec3::new(0.0, 30.0, 0.0),
                look_at: axcenity_render::glam::Vec3::new(0.0, 0.0, -1.0),
                fov_y_degrees: 70.0,
            },
        );
        let grid = |shift: i32| -> Vec<GroundCell> {
            (0..4096)
                .map(|i| GroundCell {
                    cell: [i % 64 + shift, i / 64],
                    top: 0.0,
                    part: terrain,
                })
                .collect()
        };
        let mut ground = GroundBounce::default();
        for _ in 0..8 {
            ground.albedo(&grid(0), &list, &world);
        }
        let frames = 200;
        let start = std::time::Instant::now();
        for _ in 0..frames {
            std::hint::black_box(ground.albedo(&grid(0), &list, &world));
        }
        let still = start.elapsed() / frames;
        let start = std::time::Instant::now();
        for shift in 1..=frames as i32 {
            std::hint::black_box(ground.albedo(&grid(shift), &list, &world));
        }
        let walking = start.elapsed() / frames;
        eprintln!(
            "ground bounce: {still:?} a frame known, {walking:?} a frame walking ({} items)",
            list.items.len() + list.chunks.iter().map(|c| c.items.len()).sum::<usize>()
        );
    }
}
