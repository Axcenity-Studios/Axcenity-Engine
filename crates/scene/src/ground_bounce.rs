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
//! new ones an update, from what each part and terrain was drawn as
//! (one pass over the draw list for those not met yet). The ground is
//! looked at one frame in [`EVERY`].

use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{Albedos, DrawItem, DrawList};
use rustc_hash::{FxHashMap, FxHashSet};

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

/// The most cells whose colour is worked out in an update.
const CELLS_A_FRAME: usize = 512;

/// The fewest cells with a colour known for the ground to be said.
const FEWEST_CELLS: usize = 64;

/// The ground is looked at again one frame in this many (about 8 times a
/// second at 60): the renderer eases toward it over about 2 seconds, so
/// nothing shows the gap, and the frames between cost nothing.
const EVERY: u32 = 8;

/// What each part was drawn as is forgotten every this many updates (about
/// 8 seconds at 60 frames a second), so a part painted another colour
/// counts as that before long.
const FORGET_COLOURS: u32 = 64;

/// What a part or terrain round the camera was drawn as.
#[derive(Debug)]
enum Drawn {
    /// A part's albedo.
    Part(Vec3),
    /// A terrain's chunks met so far: each one's ground (X and Z from, to)
    /// and its albedo.
    Terrain(Vec<([f32; 4], Vec3)>),
}

impl Drawn {
    fn at(&self, at: [f32; 2]) -> Option<Vec3> {
        match self {
            Drawn::Part(albedo) => Some(*albedo),
            Drawn::Terrain(chunks) => chunks
                .iter()
                .find(|(reach, _)| {
                    (reach[0]..=reach[2]).contains(&at[0]) && (reach[1]..=reach[3]).contains(&at[1])
                })
                .map(|&(_, albedo)| albedo),
        }
    }
}

/// Each cell's colour, kept between frames.
#[derive(Debug)]
pub(crate) struct GroundBounce {
    albedos: Albedos,
    /// By world cell: what topped it (part and its height in quarter
    /// units) and its colour.
    known: FxHashMap<[i32; 2], (InstanceId, i32, Vec3)>,
    /// What each part and terrain was drawn as, so a cell topped by one
    /// already met needs no pass over the draw list.
    drawn: FxHashMap<InstanceId, Drawn>,
    /// Frames asked, and the updates made.
    frames: u32,
    updates: u32,
    /// The last update's answer, said on the frames between.
    last: Option<Vec3>,
    /// One frame in this many updates ([`EVERY`]; tests take every one).
    every: u32,
}

impl Default for GroundBounce {
    fn default() -> Self {
        Self {
            albedos: Albedos::default(),
            known: FxHashMap::default(),
            drawn: FxHashMap::default(),
            frames: 0,
            updates: 0,
            last: None,
            every: EVERY,
        }
    }
}

impl GroundBounce {
    /// One that looks at the ground every frame.
    #[cfg(test)]
    fn each_frame() -> Self {
        Self {
            every: 1,
            ..Self::default()
        }
    }

    /// The average albedo (linear) of the ground round the camera, `cells`
    /// (asked for only on the frames that look again), from what `list`
    /// draws there. `None` while too few are known.
    pub(crate) fn albedo(
        &mut self,
        cells: impl FnOnce() -> Vec<GroundCell>,
        list: &DrawList,
        world: &World,
    ) -> Option<Vec3> {
        self.frames = self.frames.wrapping_add(1);
        if self.updates > 0 && !self.frames.is_multiple_of(self.every) {
            return self.last;
        }
        self.updates = self.updates.wrapping_add(1);
        if self.updates.is_multiple_of(FORGET_COLOURS) {
            self.drawn.clear();
        }
        let cells = cells();
        let height = |top: f32| (top * 4.0).round() as i32;
        let middle = |cell: &GroundCell| [cell.cell[0] as f32 + 0.5, cell.cell[1] as f32 + 0.5];
        let mut sum = Vec3::ZERO;
        let mut count = 0;
        let mut wanted = Vec::new();
        for cell in &cells {
            let top = height(cell.top);
            let albedo = match self.known.get(&cell.cell) {
                Some(&(part, was, albedo)) if part == cell.part && was == top => Some(albedo),
                _ => {
                    let albedo = self
                        .drawn
                        .get(&cell.part)
                        .and_then(|drawn| drawn.at(middle(cell)));
                    match albedo {
                        Some(albedo) => {
                            self.known.insert(cell.cell, (cell.part, top, albedo));
                        }
                        None if wanted.len() < CELLS_A_FRAME => wanted.push(*cell),
                        None => {}
                    }
                    albedo
                }
            };
            if let Some(albedo) = albedo {
                sum += albedo;
                count += 1;
            }
        }
        if !wanted.is_empty() {
            self.meet(&wanted, list, world);
            for cell in &wanted {
                // A texture still being worked out: the cell waits.
                if let Some(albedo) = self
                    .drawn
                    .get(&cell.part)
                    .and_then(|drawn| drawn.at(middle(cell)))
                {
                    self.known
                        .insert(cell.cell, (cell.part, height(cell.top), albedo));
                    sum += albedo;
                    count += 1;
                }
            }
        }
        // Forget cells left behind, now and then.
        if self.known.len() > 2 * cells.len().max(FEWEST_CELLS) {
            let (mut low, mut high) = ([i32::MAX; 2], [i32::MIN; 2]);
            for cell in &cells {
                for axis in 0..2 {
                    low[axis] = low[axis].min(cell.cell[axis]);
                    high[axis] = high[axis].max(cell.cell[axis]);
                }
            }
            self.known.retain(|cell, _| {
                (low[0]..=high[0]).contains(&cell[0]) && (low[1]..=high[1]).contains(&cell[1])
            });
        }
        self.last = (count >= FEWEST_CELLS).then(|| sum / count as f32);
        self.last
    }

    /// The albedo (linear) of each of `wanted`'s parts or terrains as drawn
    /// in `list` at its cell (`GroundCell::cell`, its top unused), or
    /// `None` while that isn't known (a texture still being worked out).
    /// What each was drawn as is forgotten now and then, as for the
    /// ground ([`FORGET_COLOURS`]).
    pub(crate) fn albedos_of(
        &mut self,
        wanted: &[GroundCell],
        list: &DrawList,
        world: &World,
    ) -> Vec<Option<Vec3>> {
        self.updates = self.updates.wrapping_add(1);
        if self.updates.is_multiple_of(FORGET_COLOURS) {
            self.drawn.clear();
        }
        let middle = |cell: &GroundCell| [cell.cell[0] as f32 + 0.5, cell.cell[1] as f32 + 0.5];
        let unmet: Vec<GroundCell> = wanted
            .iter()
            .filter(|cell| {
                self.drawn
                    .get(&cell.part)
                    .and_then(|drawn| drawn.at(middle(cell)))
                    .is_none()
            })
            .take(CELLS_A_FRAME)
            .copied()
            .collect();
        if !unmet.is_empty() {
            self.meet(&unmet, list, world);
        }
        wanted
            .iter()
            .map(|cell| {
                self.drawn
                    .get(&cell.part)
                    .and_then(|drawn| drawn.at(middle(cell)))
            })
            .collect()
    }

    /// Finds what the parts and terrains topping `wanted` are drawn as, in
    /// one pass over `list`: a part's first item, or a terrain's chunks
    /// under the cells wanted.
    fn meet(&mut self, wanted: &[GroundCell], list: &DrawList, world: &World) {
        let mut by_item: FxHashMap<u64, InstanceId> = FxHashMap::default();
        let mut by_layers: FxHashMap<u64, InstanceId> = FxHashMap::default();
        let ids: FxHashSet<InstanceId> = wanted.iter().map(|cell| cell.part).collect();
        for &id in &ids {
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
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for cell in wanted {
            for axis in 0..2 {
                low[axis] = low[axis].min(cell.cell[axis] as f32);
                high[axis] = high[axis].max(cell.cell[axis] as f32 + 1.0);
            }
        }
        let mut parts: FxHashMap<InstanceId, &DrawItem> = FxHashMap::default();
        let mut terrains: FxHashMap<InstanceId, Vec<([f32; 4], &DrawItem)>> = FxHashMap::default();
        let items = list
            .items
            .iter()
            .chain(list.chunks.iter().flat_map(|chunk| chunk.items.iter()));
        for item in items {
            if let Some(terrain) = &item.material.terrain {
                let Some(&id) = by_layers.get(&terrain.layers.id) else {
                    continue;
                };
                let Some(ground) = &terrain.ground else {
                    continue;
                };
                let (width, depth) = ground.heights.size();
                let reach = [
                    ground.origin[0],
                    ground.origin[1],
                    ground.origin[0] + ground.cell[0] * width.saturating_sub(1) as f32,
                    ground.origin[1] + ground.cell[1] * depth.saturating_sub(1) as f32,
                ];
                let near = reach[0] <= high[0]
                    && reach[2] >= low[0]
                    && reach[1] <= high[1]
                    && reach[3] >= low[1];
                if near {
                    terrains.entry(id).or_default().push((reach, item));
                }
            } else if item.id != 0
                && let Some(&id) = by_item.get(&item.id)
            {
                parts.entry(id).or_insert(item);
            }
        }
        for &id in &ids {
            let drawn = if let Some(chunks) = terrains.get(&id) {
                let mut met = match self.drawn.remove(&id) {
                    Some(Drawn::Terrain(met)) => met,
                    _ => Vec::new(),
                };
                for &(reach, item) in chunks {
                    if met.iter().any(|(had, _)| *had == reach) {
                        continue;
                    }
                    if let Some(albedo) = self.albedos.of(&item.material) {
                        met.push((reach, albedo));
                    }
                }
                Drawn::Terrain(met)
            } else if by_layers.values().any(|&terrain| terrain == id) {
                // None of its chunks is drawn near: its cells wait.
                self.drawn
                    .entry(id)
                    .or_insert_with(|| Drawn::Terrain(Vec::new()));
                continue;
            } else if let Some(item) = parts.get(&id) {
                match self.albedos.of(&item.material) {
                    Some(albedo) => Drawn::Part(albedo),
                    None => continue,
                }
            } else {
                // Not drawn this frame (culled, or drawn by another name):
                // its Color.
                let color = world
                    .get(id)
                    .and_then(|instance| instance.property("Color"))
                    .and_then(Value::as_color3)
                    .map_or([0.5; 3], |color| [color.r, color.g, color.b]);
                Drawn::Part(Vec3::from(color.map(linear)))
            };
            self.drawn.insert(id, drawn);
        }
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
        let mut ground = GroundBounce::each_frame();
        let lawn = ground
            .albedo(|| cells(terrain, [-8, -8], 0.0), &list, &world)
            .expect("the lawn is known");
        let want = Vec3::new(srgb(0.3), srgb(0.45), srgb(0.15));
        assert!((lawn - want).abs().max_element() < 0.02, "{lawn} vs {want}");
        let slab = ground
            .albedo(|| cells(road, [92, -8], 0.5), &list, &world)
            .expect("the road is known");
        let want = Vec3::new(srgb(0.25), srgb(0.25), srgb(0.26));
        assert!((slab - want).abs().max_element() < 0.02, "{slab} vs {want}");
    }

    /// The ground is looked at one frame in [`EVERY`]: the frames between
    /// say the last answer and read no cells.
    #[test]
    fn the_ground_is_looked_at_one_frame_in_eight() {
        let (world, terrain, _) = ground(Color3::new(0.8, 0.7, 0.5), Color3::new(0.2, 0.2, 0.2));
        let list = list_of(&world);
        let mut ground = GroundBounce::default();
        let looked = std::cell::Cell::new(0);
        let mut said = Vec::new();
        for _ in 0..16 {
            said.push(ground.albedo(
                || {
                    looked.set(looked.get() + 1);
                    cells(terrain, [-8, -8], 0.0)
                },
                &list,
                &world,
            ));
        }
        assert_eq!(looked.get(), 3, "the first frame, the 8th and the 16th");
        assert!(
            said.iter()
                .all(|albedo| albedo.is_some() && *albedo == said[0])
        );
    }

    /// Too few cells known says nothing (the fixed GroundColor stays); a
    /// frame works out at most `CELLS_A_FRAME` new cells, and a cell whose
    /// top hasn't changed isn't worked out again.
    #[test]
    fn the_ground_is_worked_out_a_little_a_frame_and_kept() {
        let (world, terrain, road) = ground(Color3::new(0.8, 0.7, 0.5), Color3::new(0.2, 0.2, 0.2));
        let list = list_of(&world);
        let mut ground = GroundBounce::each_frame();
        let few = &cells(terrain, [0, 0], 0.0)[..FEWEST_CELLS - 1];
        assert_eq!(ground.albedo(|| few.to_vec(), &list, &world), None);
        // 32 × 32 cells: two frames to know them all.
        let mut ground = GroundBounce::each_frame();
        let mut many: Vec<GroundCell> = (0..1024)
            .map(|i| GroundCell {
                cell: [i % 32 - 16, i / 32 - 16],
                top: 0.0,
                part: terrain,
            })
            .collect();
        ground.albedo(|| many.clone(), &list, &world).unwrap();
        assert_eq!(ground.known.len(), CELLS_A_FRAME);
        ground.albedo(|| many.clone(), &list, &world).unwrap();
        assert_eq!(ground.known.len(), 1024);
        // The road slab laid over a quarter of them: those are worked out
        // again, and the ground darkens by a quarter of the difference.
        let sand = ground.albedo(|| many.clone(), &list, &world).unwrap();
        for cell in many.iter_mut().take(256) {
            cell.part = road;
            cell.top = 0.5;
        }
        let mixed = ground.albedo(|| many.clone(), &list, &world).unwrap();
        let road_albedo = Vec3::splat(srgb(0.2));
        let want = sand * 0.75 + road_albedo * 0.25;
        assert!(
            (mixed - want).abs().max_element() < 0.01,
            "{mixed} vs {want}"
        );
        // Cells no longer round the camera are forgotten once the camera
        // has moved off.
        ground
            .albedo(|| cells(road, [500, 500], 0.5), &list, &world)
            .unwrap();
        assert_eq!(ground.known.len(), 256);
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
        let mut ground = GroundBounce::each_frame();
        for _ in 0..8 {
            ground.albedo(|| grid(0), &list, &world);
        }
        let frames = 200;
        let start = std::time::Instant::now();
        for _ in 0..frames {
            std::hint::black_box(ground.albedo(|| grid(0), &list, &world));
        }
        let still = start.elapsed() / frames;
        let start = std::time::Instant::now();
        for shift in 1..=frames as i32 {
            std::hint::black_box(ground.albedo(|| grid(shift), &list, &world));
        }
        let walking = start.elapsed() / frames;
        eprintln!(
            "ground bounce: {still:?} a frame known, {walking:?} a frame walking ({} items)",
            list.items.len() + list.chunks.iter().map(|c| c.items.len()).sum::<usize>()
        );
    }
}
