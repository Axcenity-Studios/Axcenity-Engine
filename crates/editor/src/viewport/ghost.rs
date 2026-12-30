//! Ghosts: a see-through picture of what a click would make, before it's
//! made (shared tool rule 9, `/mnt/project-files/tools-ux-plan`). Blue
//! where it fits; red, with a one-line reason by it, where it can't go
//! ("Overlaps Window2", "Too steep: 14%, at most 10%"). Nothing is added until the click.
//!
//! Any placing tool can use it:
//!
//! 1. [`Scratch::of`] copies what the click reads (a floor plan and its
//!    items, a road and the roads it meets) into a throwaway [`World`],
//!    without the pieces their generators made.
//! 2. The tool adds or changes the would-be instances there
//!    ([`Scratch::add`]), as the click would in the real world, and makes
//!    them ([`Scratch::make`]: only those, through
//!    `Generators::make_only`).
//! 3. [`Scratch::draw_items`] gives what they look like: the new pieces
//!    ([`Ghost::pieces`], drawn see-through in the verdict's colour) and
//!    what the click changes by itself ([`Ghost::around`]: a wall with the
//!    door's hole, drawn as it would look, over the real one it
//!    [`hides`](Ghost::hides)).
//! 4. The tool's own checks give the [`Verdict`]; [`GhostCache`] keeps the
//!    ghost while what the click would do stays the same.
//!
//! The viewport adds a ghost to the frame ([`Ghost::add_to`]) and paints
//! its label and reason over it ([`Ghost::paint`]).

use std::collections::{HashMap, HashSet};

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_procedural::Generators;
use axcenity_render::glam::{Mat4, Vec3};
use axcenity_render::{Camera, DrawItem, DrawList};
use eframe::egui;

use crate::screen::Screen;

/// A ghost that fits: the blue of what's selected, a touch lighter.
pub const FITS: egui::Color32 = egui::Color32::from_rgb(70, 165, 255);
/// A ghost that can't go where it is.
pub const BLOCKED: egui::Color32 = crate::theme::overlay::WARNING;
/// How see-through a ghost's pieces are.
const OPACITY: f32 = 0.42;
/// How much of its colour a ghost gives off, so it reads in shade too.
const GLOW: f32 = 0.35;

/// Whether what a click would make can go where it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Verdict {
    #[default]
    Fits,
    /// It can't, and why, in one short line.
    Blocked(String),
}

impl Verdict {
    pub fn fits(&self) -> bool {
        matches!(self, Verdict::Fits)
    }

    pub fn reason(&self) -> Option<&str> {
        match self {
            Verdict::Fits => None,
            Verdict::Blocked(reason) => Some(reason),
        }
    }

    /// The colour its ghost and lines are drawn in.
    pub fn color(&self) -> egui::Color32 {
        if self.fits() { FITS } else { BLOCKED }
    }
}

/// What a click would make, as it would look, and whether it can.
#[derive(Clone, Default)]
pub struct Ghost {
    /// What the click makes, in the world: drawn see-through in the
    /// verdict's colour, casting no shadow.
    pub pieces: Vec<DrawItem>,
    /// Pieces drawn red whatever the verdict: the stretches of something
    /// long (a road) that can't go where they are, when the rest can.
    pub blocked_pieces: Vec<DrawItem>,
    /// What the click changes by itself, as it would look afterwards:
    /// drawn as it is, in place of the drawing of [`hides`](Self::hides).
    pub around: Vec<DrawItem>,
    /// Instances in the real world whose pieces [`around`](Self::around)
    /// stands in for this frame.
    pub hides: Vec<InstanceId>,
    /// Instances in the real world drawn as a ghost where they are, in the
    /// verdict's colour: a road whose point is being dragged, which the
    /// generators lay again as it moves.
    pub tints: Vec<InstanceId>,
    pub verdict: Verdict,
    /// Its size or what it does ("3′ × 6′8″", "up 9′ · 14 steps"), and
    /// where in the world to show it.
    pub label: Option<(Vec3, String)>,
    /// Lines that belong to it drawn in the verdict's colour, such as a
    /// door's swing, in the world.
    pub lines: Vec<Vec<Vec3>>,
    /// Where the reason goes when there's no label: by the mouse, if
    /// `None`.
    pub anchor: Option<Vec3>,
    // Stair handles and railings at creation:
    /// Something it can go with but shouldn't ("Too steep: treads 8″, at
    /// least 10″"), shown in red under its label; the click still adds it,
    /// as the Code Checks would flag it.
    pub warning: Option<String>,
    /// Its see-through pieces drawn a little nearer the eye than they are,
    /// each along its own line of sight (so on screen exactly where it
    /// is): a road's, whose ground isn't cut down to it until it's laid,
    /// so bumps a unit or so over its surface hid holes in it, and where
    /// the two lay level they flickered (Paul 2026-12-30).
    pub nearer: bool,
}

/// How much nearer the eye [`Ghost::nearer`] draws its pieces: this
/// share of how far they are, and at least [`NEARER_LEAST`] units.
const NEARER_SHARE: f32 = 0.03;
const NEARER_LEAST: f32 = 1.5;

/// `item` drawn [`NEARER_SHARE`] nearer `eye`: scaled about the eye, so
/// each corner moves along its own line of sight.
fn drawn_nearer(item: &mut DrawItem, eye: Vec3) {
    let middle = item.transform.transform_point3(Vec3::ZERO);
    let away = middle.distance(eye);
    if away <= NEARER_LEAST * 2.0 {
        return;
    }
    let scale = 1.0 - (away * NEARER_SHARE).max(NEARER_LEAST) / away;
    item.transform = Mat4::from_translation(eye)
        * Mat4::from_scale(Vec3::splat(scale))
        * Mat4::from_translation(-eye)
        * item.transform;
}

impl Ghost {
    /// The meshes its see-through pieces draw (with their levels of
    /// detail), by [`axcenity_render::MeshSource::key`].
    pub fn mesh_keys(&self) -> Vec<u64> {
        let mut keys = Vec::new();
        for item in self.pieces.iter().chain(&self.blocked_pieces) {
            if let axcenity_render::Shape::Mesh(source) = &item.shape {
                keys.push(source.key());
                keys.extend(
                    (1..=source.lod_count()).filter_map(|level| Some(source.lod(level)?.key())),
                );
            }
        }
        keys
    }

    /// Puts the ghost in this frame: hides what [`around`](Self::around)
    /// stands in for, draws that, then the see-through pieces.
    pub fn add_to(&self, list: &mut DrawList, world: &World) {
        if !self.hides.is_empty() {
            let hidden = Matcher::of(world, &self.hides);
            list.items.retain(|item| !hidden.matches(item));
        }
        list.items.extend(self.around.iter().cloned());
        let linear =
            |color: egui::Color32| [color.r(), color.g(), color.b()].map(|c| f32::from(c) / 255.0);
        let (color, red) = (linear(self.verdict.color()), linear(BLOCKED));
        if !self.tints.is_empty() {
            let tinted = Matcher::of(world, &self.tints);
            for item in list.items.iter_mut().filter(|item| tinted.matches(item)) {
                tint(item, color);
            }
        }
        let eye = list.camera.position;
        let nearer = self.nearer;
        let tinted = |pieces: &[DrawItem], color: [f32; 3]| {
            pieces
                .iter()
                .map(|piece| {
                    let mut piece = piece.clone();
                    tint(&mut piece, color);
                    if nearer {
                        drawn_nearer(&mut piece, eye);
                    }
                    piece
                })
                .collect::<Vec<_>>()
        };
        list.items.extend(tinted(&self.pieces, color));
        list.items.extend(tinted(&self.blocked_pieces, red));
    }

    /// Paints its lines, its label and, when it can't go there, the reason
    /// in red: at its label, its anchor, or else at `pointer`.
    pub fn paint(&self, painter: &egui::Painter, screen: &Screen, pointer: Option<egui::Pos2>) {
        let color = self.verdict.color();
        for line in &self.lines {
            let points: Vec<egui::Pos2> = line.iter().filter_map(|&p| screen.point(p)).collect();
            if points.len() >= 2 {
                painter.add(egui::Shape::line(points, egui::Stroke::new(2.0, color)));
            }
        }
        let label_at = self
            .label
            .as_ref()
            .and_then(|(at, text)| Some((screen.point(*at)?, text)));
        if let Some((at, text)) = label_at {
            plate(painter, at, text, egui::Color32::from_black_alpha(180));
        }
        if let Some(reason) = self.verdict.reason().or(self.warning.as_deref()) {
            let at = match label_at {
                // Under the label.
                Some((at, _)) => Some(at + egui::vec2(0.0, 22.0)),
                None => self
                    .anchor
                    .and_then(|at| screen.point(at))
                    .or(pointer.map(|p| p + egui::vec2(0.0, 30.0))),
            };
            if let Some(at) = at {
                plate(painter, at, reason, BLOCKED.gamma_multiply(0.92));
            }
        }
    }
}

/// `text` on a rounded plate of `back` centred on `at`.
fn plate(painter: &egui::Painter, at: egui::Pos2, text: &str, back: egui::Color32) {
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    let galley = painter.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE);
    let rect = egui::Rect::from_center_size(at, galley.size() + egui::vec2(10.0, 5.0));
    painter.rect_filled(rect, 3.0, back);
    painter.galley(
        rect.min + egui::vec2(5.0, 2.5),
        galley,
        egui::Color32::WHITE,
    );
}

/// Makes `item` a see-through ghost in `color`: its own colours gone (a
/// cut-out keeps its shape, so a tree's ghost keeps its leaves), giving off
/// a little of the colour, casting no shadow.
pub fn tint(item: &mut DrawItem, color: [f32; 3]) {
    let material = &mut item.material;
    let opacity = material.opacity.min(OPACITY);
    if material.alpha_cutoff > 0.0 && material.opacity > 0.0 {
        material.alpha_cutoff *= opacity / material.opacity;
    }
    material.opacity = opacity;
    material.base_color = color;
    material.emissive = color.map(|c| c * GLOW);
    material.metalness = 0.0;
    material.roughness = 0.6;
    // Its texture only for a cut-out's shape: its colours are the ghost's.
    if material.alpha_cutoff <= 0.0 {
        material.base_color_texture = None;
    }
    material.maps = Default::default();
    material.terrain = None;
    material.water = None;
    material.surface_shader = None;
    material.aging = None;
    item.casts_shadow = false;
}

/// Finds the draw items of what some instances made: by their draw ID
/// (MeshParts) or else by where they stand (Parts, whose items have none).
struct Matcher {
    ids: HashSet<u64>,
    spots: Vec<Vec3>,
}

impl Matcher {
    /// For `roots` and everything inside them.
    fn of(world: &World, roots: &[InstanceId]) -> Matcher {
        let mut ids = HashSet::new();
        let mut spots = Vec::new();
        for &root in roots {
            for part in std::iter::once(root).chain(world.descendants_iter(root)) {
                ids.extend(axcenity_scene::item_ids(part));
                if let Some(at) = axcenity_scene::instance_box(world, part)
                    .filter(|_| world.get(part).is_some_and(|i| i.class().is_part()))
                {
                    spots.push(at.w_axis.truncate());
                }
            }
        }
        Matcher { ids, spots }
    }

    fn matches(&self, item: &DrawItem) -> bool {
        if item.id != 0 {
            return self.ids.contains(&item.id);
        }
        let at = item.transform.w_axis.truncate();
        self.spots.iter().any(|spot| spot.distance(at) < 0.002)
    }
}

/// A throwaway world to make a would-be piece in: copies of some of the
/// real world's instances, without what generators made, and the
/// generators that make what's added to it.
pub struct Scratch {
    pub world: World,
    /// Each copied instance in the real world and its copy here.
    copies: HashMap<InstanceId, InstanceId>,
    generators: Generators,
}

impl Scratch {
    /// `roots` and everything in them but the pieces generators made,
    /// copied into a world of their own (each at the top of its
    /// Workspace). An object value pointing at something copied points at
    /// its copy.
    pub fn of(world: &World, roots: &[InstanceId]) -> Scratch {
        let mut scratch = World::new();
        let workspace = scratch.workspace();
        let mut copies = HashMap::new();
        for &root in roots {
            let made = |world: &World, id: InstanceId| !made_by_a_generator(world, id);
            if let Ok((copy, map)) = scratch.copy_from_with(world, root, made) {
                let _ = scratch.set_parent(copy, Some(workspace));
                copies.extend(map);
            }
        }
        Scratch {
            world: scratch,
            copies,
            generators: Generators::default(),
        }
    }

    /// The copy of the real world's `id`, if it was copied.
    pub fn copy_of(&self, id: InstanceId) -> Option<InstanceId> {
        self.copies.get(&id).copied()
    }

    /// A new `class` named `name` with `properties` inside the copy of the
    /// real `parent`, as a click would add it there. An object value
    /// naming something in the real world names its copy.
    pub fn add(
        &mut self,
        parent: InstanceId,
        class: ClassName,
        name: &str,
        properties: Vec<(&'static str, Value)>,
    ) -> Option<InstanceId> {
        let parent = self.copy_of(parent)?;
        self.add_new(Some(parent), class, name, properties)
    }

    /// A new `class` named `name` with `properties` inside `parent`, an
    /// instance of this world (its Workspace when `None`): what a tool
    /// would add that has no real parent to copy, such as a new road.
    pub fn add_new(
        &mut self,
        parent: Option<InstanceId>,
        class: ClassName,
        name: &str,
        properties: Vec<(&'static str, Value)>,
    ) -> Option<InstanceId> {
        let parent = parent.unwrap_or(self.world.workspace());
        let id = self.world.create(class).ok()?;
        let _ = self.world.set_name(id, name);
        for (property, value) in properties {
            let value = match value {
                Value::Instance(Some(real)) => Value::Instance(self.copy_of(real)),
                value => value,
            };
            let _ = self.world.set_property(id, property, value);
        }
        self.world.set_parent(id, Some(parent)).ok()?;
        Some(id)
    }

    /// Makes what each of `ids` (instances here) makes, and nothing else.
    pub fn make(&mut self, assets: &Assets, ids: &[InstanceId]) -> Vec<String> {
        let mut problems = Vec::new();
        for &id in ids {
            problems.extend(self.generators.make_only(&mut self.world, assets, id));
        }
        problems
    }

    /// What `of` (instances here) and everything in them look like, seen
    /// from `camera`, in the world.
    pub fn draw_items(&self, assets: &Assets, camera: Camera, of: &[InstanceId]) -> Vec<DrawItem> {
        if of.is_empty() {
            return Vec::new();
        }
        let list = axcenity_scene::build_draw_list(&self.world, assets, camera);
        let wanted = Matcher::of(&self.world, of);
        list.items
            .into_iter()
            .filter(|item| wanted.matches(item))
            .collect()
    }
}

/// Whether `id` is a piece a generator made (and so isn't copied: the
/// copy makes its own).
fn made_by_a_generator(world: &World, id: InstanceId) -> bool {
    let Some(instance) = world.get(id) else {
        return false;
    };
    let parent = instance.parent().and_then(|parent| world.get(parent));
    parent.is_some_and(|parent| axcenity_core::spline::is_generator(parent.class()))
        && !axcenity_core::spline::kept_in_generator(instance.class())
}

/// The ghost of what a click would do, kept while that stays the same.
#[derive(Default)]
pub struct GhostCache {
    key: Option<u64>,
    ghost: Option<Ghost>,
    /// The world its pieces were made in: its models stay in `Assets`
    /// while it's kept.
    scratch: Option<Scratch>,
}

impl GhostCache {
    /// The ghost for `key` (a hash of what the click would do): `build`'s,
    /// made only when the key changed.
    pub fn update(&mut self, key: u64, build: impl FnOnce() -> Option<(Ghost, Option<Scratch>)>) {
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        let (ghost, scratch) = build().map_or((None, None), |(g, s)| (Some(g), s));
        self.ghost = ghost;
        self.scratch = scratch;
    }

    /// No ghost: nothing would be made.
    pub fn clear(&mut self) {
        self.key = None;
        self.ghost = None;
        self.scratch = None;
    }

    pub fn ghost(&self) -> Option<&Ghost> {
        self.ghost.as_ref()
    }

    /// The key of the ghost kept, if one was asked for.
    pub fn key(&self) -> Option<u64> {
        self.key
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::Vector2;

    fn plan_with_wall(world: &mut World) -> (InstanceId, InstanceId) {
        let plan = world.create(ClassName::FloorPlan).unwrap();
        world.set_parent(plan, Some(world.workspace())).unwrap();
        let wall = world.create(ClassName::PlanWall).unwrap();
        world
            .set_property(wall, "Start", Value::Vector2(Vector2::new(0.0, 0.0)))
            .unwrap();
        world
            .set_property(wall, "End", Value::Vector2(Vector2::new(20.0, 0.0)))
            .unwrap();
        world.set_parent(wall, Some(plan)).unwrap();
        (plan, wall)
    }

    fn camera() -> Camera {
        Camera {
            position: Vec3::new(10.0, 20.0, 40.0),
            look_at: Vec3::new(10.0, 0.0, 0.0),
            fov_y_degrees: 60.0,
        }
    }

    fn assets() -> Assets {
        Assets::new(std::env::temp_dir().join("axcenity-ghosts"))
    }

    #[test]
    fn a_scratch_copy_leaves_out_what_generators_made_and_makes_only_whats_asked() {
        let mut world = World::new();
        let (plan, wall) = plan_with_wall(&mut world);
        let assets = assets();
        Generators::default().update(&mut world, &assets);
        let made = axcenity_core::spline::made_children(&world, wall).len();
        assert!(made > 0, "the real wall made its pieces");

        let mut scratch = Scratch::of(&world, &[plan]);
        let copy = scratch.copy_of(wall).expect("the wall was copied");
        assert!(axcenity_core::spline::made_children(&scratch.world, copy).is_empty());
        let door = scratch
            .add(
                plan,
                ClassName::PlanOpening,
                "Door",
                vec![
                    ("Wall", Value::Instance(Some(wall))),
                    ("Offset", Value::Number(10.0)),
                ],
            )
            .expect("added in the copy");
        assert_eq!(
            scratch.world.get(door).unwrap().property("Wall"),
            Some(&Value::Instance(Some(copy))),
            "it names the copy of the wall"
        );
        scratch.make(&assets, &[door]);
        assert!(!axcenity_core::spline::made_children(&scratch.world, door).is_empty());
        assert!(
            axcenity_core::spline::made_children(&scratch.world, copy).is_empty(),
            "the wall wasn't made"
        );
        let camera = camera();
        assert!(!scratch.draw_items(&assets, camera, &[door]).is_empty());
        assert!(scratch.draw_items(&assets, camera, &[copy]).is_empty());
        // The real world is as it was.
        assert_eq!(world.get(plan).unwrap().children().len(), 1);
    }

    #[test]
    fn a_ghost_hides_what_it_stands_in_for_and_tints_its_pieces() {
        let mut world = World::new();
        let (_, wall) = plan_with_wall(&mut world);
        let assets = assets();
        Generators::default().update(&mut world, &assets);
        let mut list = axcenity_scene::build_draw_list(&world, &assets, camera());
        let before = list.items.len();
        assert!(before > 0);
        let mut piece = list.items[0].clone();
        piece.material.opacity = 1.0;
        piece.casts_shadow = true;
        let ghost = Ghost {
            pieces: vec![piece],
            hides: vec![wall],
            verdict: Verdict::Blocked("No".to_owned()),
            ..Ghost::default()
        };
        ghost.add_to(&mut list, &world);
        assert_eq!(list.items.len(), 1, "the wall's own pieces are hidden");
        let shown = &list.items[0];
        assert!(shown.material.opacity < 0.5 && !shown.casts_shadow);
        assert!(
            shown.material.base_color[0] > shown.material.base_color[2],
            "red"
        );
    }

    #[test]
    fn the_cache_builds_again_only_when_the_key_changes() {
        let mut cache = GhostCache::default();
        let mut built = 0;
        for key in [1, 1, 2, 2, 1] {
            cache.update(key, || {
                built += 1;
                Some((Ghost::default(), None))
            });
        }
        assert_eq!(built, 3);
        cache.clear();
        assert!(cache.ghost().is_none());
    }
}
