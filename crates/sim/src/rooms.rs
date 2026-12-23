//! Floor plan rooms, heard (Paul's building acoustics ask, 2026-12-23).
//! Where a floor plan's walls close a space, its size and surfaces are
//! known, so its reverb comes from them rather than from the rays' guess
//! (`acoustics.rs`): its volume (the space's floor times the walls'
//! height); its floor, walls and ceiling, each soaking up what its material
//! (or material file's `soundAbsorption`) says; and its doorways and
//! windows, which let out all the sound that reaches them as far as they
//! stand open. Eyring's formula gives the tail,
//! `RT60 = 0.161 V / (-S ln(1 - a))`, with `a` the surfaces' mean
//! absorption. The editor's acoustics view shows the same numbers.
//!
//! The space is the walls' middle lines brought in by half their
//! thickness (near enough for a room's size), the ceiling is taken to be
//! there (where there's sky overhead, the rays' sky check still fades the
//! reverb out), and furniture is the same clutter the rays add.

use std::collections::HashMap;

use axcenity_assets::Assets;
use axcenity_core::sound::{Reverb, SoundAction, UNITS_PER_METRE, absorption, emitter_position};
use axcenity_core::{ClassName, InstanceId, Material, Value, Vector3, World};
use axcenity_procedural::floor_plan::{self, Layout, OpeningKind, Plan};
use axcenity_procedural::rotation_from_orientation;
use glam::{Quat, Vec2, Vec3};

use crate::portals::Portal;

/// Absorption added for the air and what stands about in a room (as the
/// rays add).
const CLUTTER: f32 = 0.03;
/// The shortest and longest reverb tail it gives, in seconds.
const DECAY: (f64, f64) = (0.15, 6.0);
/// Calls between rebuilding the rooms when nothing was added or taken
/// away.
const REBUILD_EVERY: u32 = 120;
/// Units from a room's outline an opening's middle can be and still open
/// out of it (openings sit on their wall's middle line, as the outline
/// does).
const EDGE: f32 = 0.5;
/// Units above its ceiling and below its floor a point still counts as in
/// a room (a listener's head, a step on the floor).
const SLACK: f32 = 0.5;

/// One opening in a room's walls: how much sound it lets out.
#[derive(Clone, Debug, PartialEq)]
struct RoomOpening {
    id: InstanceId,
    /// Its size, in square units.
    area: f32,
    /// What its door or glass soaks up, shut.
    shut: f32,
    /// How open it stood when the rooms were built.
    aperture: f32,
}

/// One room a floor plan's walls close: where it is and how it sounds.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanRoomSound {
    /// The FloorPlan it's in.
    pub plan: InstanceId,
    /// Its outline on its plan (the walls' middle lines).
    pub outline: Vec<Vec2>,
    /// The height of its floor in the world and of its walls, in units.
    pub floor: f32,
    pub height: f32,
    /// Its volume in cubic metres and its surfaces in square metres.
    pub volume: f32,
    pub surface: f32,
    /// Its surfaces' mean absorption, its openings as they stand included.
    pub absorption: f32,
    /// Its reverb tail in seconds (RT60).
    pub decay: f64,
    /// The reverb it rings with.
    pub reverb: Reverb,
    /// What its floor, walls and ceiling soak up, in square units (its
    /// openings left out).
    surfaces_soak: f32,
    /// Its surfaces in square units.
    surface_units: f32,
    openings: Vec<RoomOpening>,
    /// Its plan's place and turn.
    origin: Vec3,
    turn: Quat,
}

impl PlanRoomSound {
    /// Whether the world point `at` is inside it.
    pub fn contains(&self, at: Vector3) -> bool {
        if at.y < self.floor - SLACK || at.y > self.floor + self.height + SLACK {
            return false;
        }
        let local = self.turn.inverse() * (Vec3::new(at.x, at.y, at.z) - self.origin);
        floor_plan::inside(&self.outline, Vec2::new(local.x, local.z))
    }

    /// Its outline in the world, at its floor's height.
    pub fn world_outline(&self) -> Vec<Vector3> {
        self.outline
            .iter()
            .map(|point| {
                let at = self.origin + self.turn * Vec3::new(point.x, 0.0, point.y);
                Vector3::new(at.x, self.floor, at.z)
            })
            .collect()
    }

    /// Recounts its absorption, decay and reverb with each opening as open
    /// as `aperture` says (`None`: as it stood when built).
    fn hear(&mut self, aperture: impl Fn(InstanceId) -> Option<f32>) {
        let let_out: f32 = self
            .openings
            .iter()
            .map(|opening| {
                let open = aperture(opening.id)
                    .unwrap_or(opening.aperture)
                    .clamp(0.0, 1.0);
                opening.area * (open + (1.0 - open) * opening.shut)
            })
            .sum();
        let mean =
            ((self.surfaces_soak + let_out) / self.surface_units + CLUTTER).clamp(0.01, 0.99);
        self.absorption = mean;
        self.decay = eyring(self.volume, self.surface, mean);
        self.reverb = Reverb {
            decay_time: self.decay,
            // As the rays' room: a small room's reflections come thick and
            // fast, a big hall's sparser.
            density: f64::from((1.1 - self.volume.cbrt() / 25.0).clamp(0.3, 1.0)),
            dry_level: 0.0,
            wet_level: -2.0,
        };
    }
}

/// Every floor plan room in the world, kept between frames.
#[derive(Debug, Default)]
pub struct PlanRooms {
    rooms: Vec<PlanRoomSound>,
    built: Option<u64>,
    calls: u32,
}

impl PlanRooms {
    /// Brings the rooms up to date: their shapes when something was added
    /// or taken away (and every so often anyway: a material can change
    /// without that), how open each doorway and window stands every call,
    /// from `portals` (`Occlusion::portals`, refreshed first).
    pub fn refresh(&mut self, world: &World, assets: &Assets, portals: &[Portal]) {
        self.calls += 1;
        let structure = world.structure_version();
        if self.built != Some(structure) || self.calls >= REBUILD_EVERY {
            self.rooms = build(world, assets);
            self.built = Some(structure);
            self.calls = 0;
        }
        if self.rooms.is_empty() {
            return;
        }
        let open: HashMap<InstanceId, f32> = portals
            .iter()
            .map(|portal| (portal.id, portal.aperture))
            .collect();
        for room in &mut self.rooms {
            room.hear(|id| open.get(&id).copied());
        }
    }

    /// The rooms as last refreshed.
    pub fn list(&self) -> &[PlanRoomSound] {
        &self.rooms
    }

    /// The room the world point `at` is in, if any: the smallest, if
    /// outlines overlap.
    pub fn at(&self, at: Vector3) -> Option<&PlanRoomSound> {
        self.rooms
            .iter()
            .filter(|room| room.contains(at))
            .min_by(|a, b| a.volume.total_cmp(&b.volume))
    }

    /// The reverb each playing spatial Sound in a room other than the one
    /// `listener` is in rings with: its own room's, which comes with it (a
    /// radio in the tiled bathroom rings like the bathroom, heard from the
    /// hall).
    pub fn sounds_elsewhere(
        &self,
        world: &World,
        listener: Vector3,
    ) -> HashMap<InstanceId, Reverb> {
        let mut elsewhere = HashMap::new();
        if self.rooms.is_empty() {
            return elsewhere;
        }
        let here = self.at(listener).map(|room| room as *const PlanRoomSound);
        for id in world.all_of(ClassName::Sound) {
            let Some(sound) = world.get(id) else {
                continue;
            };
            let on = |name| sound.property(name) == Some(&Value::Bool(true));
            if !on("Spatial") || !on("Playing") {
                continue;
            }
            if let Some(room) = self.at(emitter_position(world, id))
                && here != Some(room as *const PlanRoomSound)
            {
                elsewhere.insert(id, room.reverb);
            }
        }
        elsewhere
    }

    /// Writes into each [`SoundAction::PlayAt`] in `actions` played in a
    /// room other than the one `listener` is in that room's reverb (a step
    /// on the bathroom tiles rings like the bathroom). Call it before
    /// `hear_one_shots`, which may move where one is heard from.
    pub fn ring_one_shots(&self, listener: Vector3, actions: &mut [SoundAction]) {
        if self.rooms.is_empty() {
            return;
        }
        let here = self.at(listener).map(|room| room as *const PlanRoomSound);
        for action in actions {
            if let SoundAction::PlayAt {
                position, reverb, ..
            } = action
                && let Some(room) = self.at(*position)
                && here != Some(room as *const PlanRoomSound)
            {
                *reverb = Some(room.reverb);
            }
        }
    }
}

/// Eyring's reverb time in seconds for a room of `volume` cubic metres
/// with `surface` square metres soaking up `mean` of the sound on average:
/// `0.161 V / (-S ln(1 - a))`. Sabine's `0.161 V / (S a)` is the same for
/// small `a` and too long for a dead room.
pub fn eyring(volume: f32, surface: f32, mean: f32) -> f64 {
    let mean = f64::from(mean.clamp(0.001, 0.999));
    let taken = -f64::from(surface.max(1e-3)) * (1.0 - mean).ln();
    (0.161 * f64::from(volume.max(0.0)) / taken).clamp(DECAY.0, DECAY.1)
}

/// Every room of every floor plan in the Workspace.
fn build(world: &World, assets: &Assets) -> Vec<PlanRoomSound> {
    let mut rooms = Vec::new();
    for id in world.all_of(ClassName::FloorPlan) {
        if !world.is_descendant_of(id, world.workspace()) {
            continue;
        }
        if let Some(plan) = Plan::of(world, id) {
            rooms.extend(plan_rooms(assets, id, &plan));
        }
    }
    rooms
}

/// What a surface of `material`, or drawn with the material file
/// `variant`, soaks up of the sound reaching it.
fn soaks(assets: &Assets, material: Material, variant: Option<&str>) -> f32 {
    variant
        .and_then(|path| assets.material(path))
        .and_then(|file| file.sound_absorption)
        .unwrap_or_else(|| absorption(Some(material)))
}

fn plan_rooms(assets: &Assets, id: InstanceId, plan: &Plan) -> Vec<PlanRoomSound> {
    let settings = &plan.settings;
    let height = settings.wall_height;
    let half = settings.wall_thickness / 2.0;
    let walls = soaks(
        assets,
        settings.wall_material,
        settings.wall_variant.as_deref(),
    );
    // Each opening: its middle on the plan and what it lets out.
    let openings: Vec<(Vec2, RoomOpening)> = plan
        .openings
        .iter()
        .filter_map(|opening| {
            let wall = &plan.walls[plan.wall_index(opening.wall?)?];
            let hole = plan.hole(opening)?;
            let middle = wall.start + wall.direction() * ((hole.from + hole.to) / 2.0);
            let shut = match opening.kind {
                OpeningKind::Window => absorption(Some(Material::Glass)),
                OpeningKind::Door if opening.leaves > 0 => absorption(Some(Material::Wood)),
                _ => 1.0,
            };
            Some((
                middle,
                RoomOpening {
                    id: opening.id,
                    area: (hole.to - hole.from) * (hole.top - hole.sill),
                    shut,
                    aperture: floor_plan::aperture(opening),
                },
            ))
        })
        .collect();
    let metre = 1.0 / UNITS_PER_METRE;
    let layout = Layout::of(plan);
    layout
        .spaces(plan)
        .into_iter()
        .filter_map(|outline| {
            let perimeter: f32 = (0..outline.len())
                .map(|i| outline[i].distance(outline[(i + 1) % outline.len()]))
                .sum();
            let middle_area = area(&outline);
            // The inside, within the walls' faces.
            let floor_area = (middle_area - perimeter * half).max(middle_area * 0.3);
            if floor_area < 1.0 {
                return None;
            }
            let room = plan
                .rooms
                .iter()
                .find(|room| floor_plan::inside(&outline, room.point));
            let floor = room.map_or_else(
                || absorption(Some(Material::Wood)),
                |room| soaks(assets, room.floor_material, room.floor_variant.as_deref()),
            );
            let wall_area = perimeter * height;
            let in_walls: Vec<RoomOpening> = openings
                .iter()
                .filter(|(middle, _)| near_edge(&outline, *middle))
                .map(|(_, opening)| opening.clone())
                .collect();
            let open_area = in_walls
                .iter()
                .map(|opening| opening.area)
                .sum::<f32>()
                .min(wall_area * 0.9);
            // The ceiling is painted as the walls are.
            let surfaces_soak = floor_area * floor + (floor_area + wall_area - open_area) * walls;
            let surface_units = 2.0 * floor_area + wall_area;
            let mut room = PlanRoomSound {
                plan: id,
                outline,
                floor: settings.origin.y,
                height,
                volume: floor_area * height * metre.powi(3),
                surface: surface_units * metre.powi(2),
                absorption: 0.0,
                decay: 0.0,
                reverb: Reverb::preset("Room"),
                surfaces_soak,
                surface_units,
                openings: in_walls,
                origin: settings.origin,
                turn: rotation_from_orientation(Vec3::new(0.0, settings.turn, 0.0)),
            };
            room.hear(|_| None);
            Some(room)
        })
        .collect()
}

/// Whether `point` is within [`EDGE`] of an edge of `outline`.
fn near_edge(outline: &[Vec2], point: Vec2) -> bool {
    (0..outline.len()).any(|i| {
        let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
        let along = b - a;
        let t = if along.length_squared() > 1e-6 {
            ((point - a).dot(along) / along.length_squared()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (a + along * t).distance(point) <= EDGE
    })
}

/// The area inside `outline`.
fn area(outline: &[Vec2]) -> f32 {
    let n = outline.len();
    (0..n)
        .map(|i| outline[i].perp_dot(outline[(i + 1) % n]))
        .sum::<f32>()
        .abs()
        / 2.0
}
