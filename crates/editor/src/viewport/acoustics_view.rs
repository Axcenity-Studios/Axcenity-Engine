//! The Acoustics view mode (View > View Mode > Acoustics; Paul's building
//! acoustics ask, 2026-12-23): each floor plan room's floor tinted by how
//! long it echoes (RT60, `sim::PlanRooms`, the same numbers Play hears),
//! its echo time written in its middle, and, with a Sound selected (or a
//! part holding one), how loud that Sound is over every room at ear
//! height instead (`sim::Hearing`: roll-off, walls and the way round
//! through doors). Both use the heatmaps' shared ramp
//! (`render_types::heat_ramp`). The loudness map is worked out a few
//! tiles a frame and kept until the Sound or the building changes.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Vector3, World};
use axcenity_locale::{tr, tr_args};
use axcenity_render::glam::Vec3;
use axcenity_render::heat_ramp::{HeatRamp, HeatScale};
use axcenity_sim::{Hearing, PlanRooms, Portals, SILENT_DB};
use eframe::egui::{self, Color32};

use crate::screen::Screen;

/// The echo times the ramp runs over, in seconds, by doublings: a dead
/// booth to a stone hall.
pub const ECHO: HeatScale = HeatScale {
    min: 0.25,
    max: 4.0,
    log: true,
};
/// The loudness the ramp runs over, in decibels below the Sound at its
/// side: from as quiet as a whisper heard across a room to full.
pub const LOUDNESS: HeatScale = HeatScale {
    min: -60.0,
    max: 0.0,
    log: false,
};
/// The ramp both maps use: hotter is longer or louder.
const RAMP: HeatRamp = HeatRamp::Turbo;
/// The side of a tile on a room's floor, in units.
const TILE: f32 = 2.0;
/// Ear height above a room's floor, in units (the default humanoid's
/// head).
const EAR: f32 = 4.5;
/// How much of each tile's colour shows over the floor.
const TINT: f32 = 0.55;
/// Tiles farther from the camera than this aren't drawn.
const DRAW_DISTANCE: f32 = 250.0;
/// Loudness tiles worked out a frame.
const TILES_PER_FRAME: usize = 64;
/// Most tiles over all rooms; past it, bigger tiles.
const MOST_TILES: usize = 4000;

/// One tile of a room's floor: its corners and middle, at floor height.
#[derive(Clone, Debug)]
struct Tile {
    corners: [Vec3; 4],
    middle: Vec3,
    room: usize,
}

/// What the view is showing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Showing {
    Echo,
    Loudness(InstanceId),
}

/// The view's rooms and maps, kept between frames.
#[derive(Default)]
pub(super) struct AcousticsView {
    portals: Portals,
    rooms: PlanRooms,
    tiles: Vec<Tile>,
    /// The rooms' structure when the tiles were laid.
    laid: Option<(u64, usize)>,
    /// The loudness map: the Sound and where it was, and each tile's
    /// level so far.
    loudness: Option<(InstanceId, Vector3, u64)>,
    levels: Vec<Option<f32>>,
    hearing: Hearing,
}

impl AcousticsView {
    /// Drops everything, while the view is off.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Brings the rooms, tiles and (with a Sound selected) the loudness
    /// map up to date. True while the loudness map is still being worked
    /// out, so the viewport asks for another frame.
    fn refresh(&mut self, world: &World, assets: &Assets, showing: Showing) -> bool {
        // Doors as they're saved: `IsOpen`.
        self.portals.refresh(world, assets, |_| None);
        self.rooms.refresh(world, assets, self.portals.list());
        let structure = world.structure_version();
        let key = (structure, self.rooms.list().len());
        if self.laid != Some(key) {
            self.tiles = tiles(&self.rooms);
            self.laid = Some(key);
            self.loudness = None;
        }
        let Showing::Loudness(sound) = showing else {
            self.loudness = None;
            return false;
        };
        let at = axcenity_core::sound::emitter_position(world, sound);
        let wanted = (sound, at, structure);
        if self.loudness != Some(wanted) {
            self.loudness = Some(wanted);
            self.levels = vec![None; self.tiles.len()];
            self.hearing = Hearing::default();
        }
        let mut done = 0;
        for (tile, level) in self.tiles.iter().zip(&mut self.levels) {
            if level.is_some() {
                continue;
            }
            if done == TILES_PER_FRAME {
                return true;
            }
            let ear = Vector3::new(tile.middle.x, tile.middle.y + EAR, tile.middle.z);
            let (heard, _) = self
                .hearing
                .level_at(world, assets, self.portals.list(), sound, ear);
            *level = Some(heard);
            done += 1;
        }
        false
    }

    /// Draws the view over `rect` for a camera at `eye`, and its legend
    /// at `legend_rect`'s top left.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn paint(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        legend_rect: egui::Rect,
        screen: &Screen,
        world: &World,
        assets: &Assets,
        selection: &[InstanceId],
        eye: Vec3,
    ) {
        let showing = selected_sound(world, selection).map_or(Showing::Echo, Showing::Loudness);
        if self.refresh(world, assets, showing) {
            ui.ctx().request_repaint();
        }
        let painter = ui.painter_at(rect);
        for (index, tile) in self.tiles.iter().enumerate() {
            if tile.middle.distance(eye) > DRAW_DISTANCE {
                continue;
            }
            let t = match showing {
                Showing::Echo => ECHO.t(self.rooms.list()[tile.room].decay as f32),
                Showing::Loudness(_) => match self.levels.get(index).copied().flatten() {
                    Some(level) if level > SILENT_DB => LOUDNESS.t(level),
                    // Out of earshot: left bare.
                    Some(_) => continue,
                    None => continue,
                },
            };
            let lift = Vec3::new(0.0, 0.08, 0.0);
            let points: Option<Vec<egui::Pos2>> = tile
                .corners
                .iter()
                .map(|&corner| screen.point(corner + lift))
                .collect();
            if let Some(points) = points {
                painter.add(egui::Shape::convex_polygon(
                    points,
                    color(t).gamma_multiply(TINT),
                    egui::Stroke::NONE,
                ));
            }
        }
        if showing == Showing::Echo {
            for room in self.rooms.list() {
                let outline = room.world_outline();
                let middle = outline
                    .iter()
                    .fold(Vec3::ZERO, |sum, p| sum + Vec3::new(p.x, p.y, p.z))
                    / outline.len().max(1) as f32;
                if middle.distance(eye) > DRAW_DISTANCE {
                    continue;
                }
                if let Some(at) = screen.point(middle + Vec3::new(0.0, 0.1, 0.0)) {
                    painter.text(
                        at,
                        egui::Align2::CENTER_CENTER,
                        seconds(room.decay),
                        egui::FontId::proportional(crate::theme::type_scale::BODY),
                        Color32::WHITE,
                    );
                }
            }
        }
        let (title, lines) = self.legend(world, showing);
        super::legend::show(ui, legend_rect, title, &lines);
    }

    /// The legend's title and lines for what's shown.
    fn legend(
        &self,
        world: &World,
        showing: Showing,
    ) -> (&'static str, Vec<(Option<Color32>, String)>) {
        if self.rooms.list().is_empty() {
            return (
                tr("Acoustics"),
                vec![(
                    None,
                    tr("No rooms yet: draw walls that close a room with the Floor Plan tools to see how it echoes.")
                        .to_owned(),
                )],
            );
        }
        match showing {
            Showing::Echo => (tr("Acoustics"), echo_lines(&self.rooms)),
            Showing::Loudness(sound) => {
                let name = world
                    .get(sound)
                    .map(|sound| sound.name().to_owned())
                    .unwrap_or_default();
                let worked = self.levels.iter().filter(|level| level.is_some()).count();
                (
                    tr("Acoustics"),
                    loudness_lines(&name, worked, self.levels.len()),
                )
            }
        }
    }
}

/// The ramp's colour at `t`, as the screen shows it. Its darkest tenth is
/// left out: near black reads as nothing over a dark floor.
pub fn color(t: f32) -> Color32 {
    let t = 0.1 + 0.9 * t.clamp(0.0, 1.0);
    let [r, g, b] = RAMP
        .sample(t)
        .map(|channel| (channel * 255.0).round() as u8);
    Color32::from_rgb(r, g, b)
}

/// `decay` seconds, as the view writes it.
fn seconds(decay: f64) -> String {
    // Two decimals under a second (0.25 s), one from there (1.5 s).
    let shown = if decay < 0.995 {
        format!("{decay:.2}").trim_end_matches('0').to_owned()
    } else {
        format!("{decay:.1}")
    };
    tr_args("{seconds} s", &[("seconds", &shown)])
}

/// The legend for echo times: a swatch for each doubling, what it means,
/// and how to see loudness.
pub fn echo_lines(rooms: &PlanRooms) -> Vec<(Option<Color32>, String)> {
    let mut lines = vec![(
        None,
        tr("How long each room echoes (RT60: the time a sound takes to die away), from its size, materials and open doors and windows.")
            .to_owned(),
    )];
    for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
        lines.push((Some(color(t)), seconds(f64::from(ECHO.value(t)))));
    }
    let count = rooms.list().len();
    lines.push((None, tr_args("{count} rooms", &[("count", &count)])));
    lines.push((
        None,
        tr("Select a Sound to see how loud it is in each room.").to_owned(),
    ));
    lines
}

/// The legend for a Sound's loudness.
pub fn loudness_lines(name: &str, worked: usize, tiles: usize) -> Vec<(Option<Color32>, String)> {
    let mut lines = vec![(
        None,
        tr_args(
            "How loud \"{name}\" is at ear height, through walls and round through doors, next to it at 0 dB.",
            &[("name", &name)],
        ),
    )];
    for t in [1.0, 0.75, 0.5, 0.25, 0.0] {
        lines.push((
            Some(color(t)),
            tr_args("{db} dB", &[("db", &format!("{:.0}", LOUDNESS.value(t)))]),
        ));
    }
    if worked < tiles {
        lines.push((
            None,
            tr_args(
                "Working it out: {percent}%",
                &[("percent", &(worked * 100 / tiles.max(1)))],
            ),
        ));
    }
    lines
}

/// The Sound selected, or the first Sound in a selected part or model.
fn selected_sound(world: &World, selection: &[InstanceId]) -> Option<InstanceId> {
    selection.iter().find_map(|&id| {
        let instance = world.get(id)?;
        if instance.class() == ClassName::Sound {
            return Some(id);
        }
        world.descendants(id).into_iter().find(|&child| {
            world
                .get(child)
                .is_some_and(|c| c.class() == ClassName::Sound)
        })
    })
}

/// Lays tiles over every room's floor: the squares of a grid on the
/// world's X and Z whose middles are inside it, bigger squares if there'd
/// be too many.
fn tiles(rooms: &PlanRooms) -> Vec<Tile> {
    let mut size = TILE;
    loop {
        let laid = lay(rooms, size);
        if laid.len() <= MOST_TILES {
            return laid;
        }
        size *= 1.5;
    }
}

fn lay(rooms: &PlanRooms, size: f32) -> Vec<Tile> {
    let mut tiles = Vec::new();
    for (index, room) in rooms.list().iter().enumerate() {
        let outline = room.world_outline();
        let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in &outline {
            low = low.min(Vec3::new(p.x, p.y, p.z));
            high = high.max(Vec3::new(p.x, p.y, p.z));
        }
        let floor = room.floor;
        let mut x = (low.x / size).floor() * size;
        while x < high.x {
            let mut z = (low.z / size).floor() * size;
            while z < high.z {
                let middle = Vec3::new(x + size / 2.0, floor, z + size / 2.0);
                if room.contains(Vector3::new(middle.x, floor + EAR / 2.0, middle.z)) {
                    tiles.push(Tile {
                        corners: [
                            Vec3::new(x, floor, z),
                            Vec3::new(x + size, floor, z),
                            Vec3::new(x + size, floor, z + size),
                            Vec3::new(x, floor, z + size),
                        ],
                        middle,
                        room: index,
                    });
                }
                z += size;
            }
            x += size;
        }
    }
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{EnumItem, Material, Value, Vector2};

    /// A floor plan house 20 by 20 split in two rooms by a wall at x 10
    /// with a door in it, and a ceiling on top, made.
    fn house() -> (World, Assets) {
        let assets = Assets::new(std::env::temp_dir());
        let mut world = World::new();
        let plan = world.create(ClassName::FloorPlan).unwrap();
        world.set_parent(plan, Some(world.workspace())).unwrap();
        world
            .set_property(plan, "WallMaterial", Value::Material(Material::Concrete))
            .unwrap();
        let wall = |world: &mut World, from: (f32, f32), to: (f32, f32)| {
            let wall = world.create(ClassName::PlanWall).unwrap();
            for (name, (x, z)) in [("Start", from), ("End", to)] {
                world
                    .set_property(wall, name, Value::Vector2(Vector2::new(x, z)))
                    .unwrap();
            }
            world.set_parent(wall, Some(plan)).unwrap();
            wall
        };
        let corners = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
        for i in 0..4 {
            wall(&mut world, corners[i], corners[(i + 1) % 4]);
        }
        let middle = wall(&mut world, (10.0, 0.0), (10.0, 20.0));
        let door = world.create(ClassName::PlanOpening).unwrap();
        for (name, value) in [
            ("Wall", Value::Instance(Some(middle))),
            (
                "Kind",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanOpeningKind".to_owned(),
                    item: "Door".to_owned(),
                }),
            ),
            ("Offset", Value::Number(10.0)),
            ("Width", Value::Number(4.0)),
            ("Height", Value::Number(7.5)),
        ] {
            world.set_property(door, name, value).unwrap();
        }
        world.set_parent(door, Some(plan)).unwrap();
        assert!(
            axcenity_procedural::Generators::default()
                .update(&mut world, &assets)
                .is_empty()
        );
        (world, assets)
    }

    /// A Sound in a small part at `at`, not playing: the map shows it
    /// anyway.
    fn speaker(world: &mut World, at: Vector3) -> InstanceId {
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        for (name, value) in [
            ("Position", Value::Vector3(at)),
            ("Size", Value::Vector3(Vector3::new(1.0, 1.0, 1.0))),
            ("Anchored", Value::Bool(false)),
        ] {
            world.set_property(part, name, value).unwrap();
        }
        let sound = world.create(ClassName::Sound).unwrap();
        world.set_parent(sound, Some(part)).unwrap();
        part
    }

    #[test]
    fn each_room_is_tiled_and_tinted_by_its_echo() {
        let (world, assets) = house();
        let mut view = AcousticsView::default();
        assert!(!view.refresh(&world, &assets, Showing::Echo));
        assert_eq!(view.rooms.list().len(), 2);
        // Two rooms of about 9.5 by 19 units within the walls, in 2-unit
        // tiles.
        assert!(view.tiles.len() > 60, "{}", view.tiles.len());
        assert!(view.tiles.iter().any(|tile| tile.room == 0));
        assert!(view.tiles.iter().any(|tile| tile.room == 1));
        let (title, lines) = view.legend(&world, Showing::Echo);
        assert_eq!(title, "Acoustics");
        assert!(lines.iter().any(|(_, text)| text == "2 rooms"), "{lines:?}");
        // The swatches run from a quarter second to four, each a doubling.
        let marks: Vec<&str> = lines
            .iter()
            .filter(|(swatch, _)| swatch.is_some())
            .map(|(_, text)| text.as_str())
            .collect();
        assert_eq!(marks, ["0.25 s", "0.5 s", "1.0 s", "2.0 s", "4.0 s"]);
        // With nothing built, it says how to make a room.
        let empty = AcousticsView::default().legend(&World::new(), Showing::Echo);
        assert!(empty.1[0].1.starts_with("No rooms yet"), "{:?}", empty.1);
    }

    #[test]
    fn a_selected_sound_maps_loudest_beside_it_and_quieter_through_the_wall() {
        let (mut world, assets) = house();
        let part = speaker(&mut world, Vector3::new(4.0, 4.0, 4.0));
        let sound = selected_sound(&world, &[part]).expect("the part's Sound");
        let mut view = AcousticsView::default();
        let mut frames = 0;
        while view.refresh(&world, &assets, Showing::Loudness(sound)) {
            frames += 1;
            assert!(frames < 100, "it finishes");
        }
        assert!(frames > 0, "worked out over a few frames");
        let level_near = |x: f32, z: f32| {
            view.tiles
                .iter()
                .zip(&view.levels)
                .min_by(|a, b| {
                    let d = |tile: &Tile| (tile.middle.x - x).powi(2) + (tile.middle.z - z).powi(2);
                    d(a.0).total_cmp(&d(b.0))
                })
                .and_then(|(_, level)| *level)
                .unwrap()
        };
        let beside = level_near(4.0, 4.0);
        let same_room = level_near(8.0, 16.0);
        let next_door = level_near(16.0, 4.0);
        assert!(beside > -6.0, "{beside}");
        assert!(same_room < beside, "{same_room} vs {beside}");
        assert!(
            next_door < same_room - 3.0,
            "the wall keeps it back: {next_door} vs {same_room}"
        );
        // Moving the Sound starts the map again.
        world
            .set_property(
                part,
                "Position",
                Value::Vector3(Vector3::new(16.0, 4.0, 4.0)),
            )
            .unwrap();
        assert!(view.refresh(&world, &assets, Showing::Loudness(sound)));
        let (_, lines) = view.legend(&world, Showing::Loudness(sound));
        assert!(
            lines
                .iter()
                .any(|(_, text)| text.starts_with("Working it out")),
            "{lines:?}"
        );
    }

    #[test]
    fn the_view_draws_its_tiles_and_legend() {
        let (world, assets) = house();
        let ctx = crate::theme::test_context();
        let mut view = AcousticsView::default();
        let camera = axcenity_render::Camera {
            position: Vec3::new(-6.0, 34.0, 34.0),
            look_at: Vec3::new(10.0, 0.0, 10.0),
            fov_y_degrees: 70.0,
        };
        let mut draw = || {
            crate::theme::run(&ctx, Default::default(), |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let rect = ui.max_rect();
                    let screen = Screen::new(camera, rect);
                    view.paint(
                        ui,
                        rect,
                        rect,
                        &screen,
                        &world,
                        &assets,
                        &[],
                        camera.position,
                    );
                });
            })
        };
        draw();
        let output = draw();
        let texts: Vec<String> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::epaint::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        assert!(texts.iter().any(|t| t == "Acoustics"), "{texts:?}");
        let tiles = output
            .shapes
            .iter()
            .filter(|shape| matches!(shape.shape, egui::epaint::Shape::Path(_)))
            .count();
        assert!(tiles > 30, "{tiles} tiles drawn");
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            let mut view = AcousticsView::default();
            crate::snapshot::snapshot(
                &std::path::Path::new(&folder).join("acoustics-view.png"),
                egui::vec2(640.0, 400.0),
                vec![Vec::new(); 2],
                |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        let rect = ui.max_rect();
                        let screen = Screen::new(camera, rect);
                        view.paint(
                            ui,
                            rect,
                            rect,
                            &screen,
                            &world,
                            &assets,
                            &[],
                            camera.position,
                        );
                    });
                },
            );
            let mut world = world.clone();
            let part = speaker(&mut world, Vector3::new(4.0, 4.0, 4.0));
            let mut view = AcousticsView::default();
            crate::snapshot::snapshot(
                &std::path::Path::new(&folder).join("acoustics-view-loudness.png"),
                egui::vec2(640.0, 400.0),
                vec![Vec::new(); 12],
                |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        let rect = ui.max_rect();
                        let screen = Screen::new(camera, rect);
                        view.paint(
                            ui,
                            rect,
                            rect,
                            &screen,
                            &world,
                            &assets,
                            &[part],
                            camera.position,
                        );
                    });
                },
            );
        }
    }
}
