//! Clothing that moves as cloth (`ClothSimulation`, advanced physics AP6):
//! a worn garment MeshPart with an enabled ClothSimulation inside has its
//! loose parts simulated after it's posed each update, so a skirt's hem, a
//! coat's tails or a cape swing, sway and settle as the character moves.
//!
//! The garment is skinned on the CPU ([`Posed::primitive`]) to where the
//! body puts each corner (its target). Corners at the same place (seams)
//! are one particle. Each particle may swing up to a radius from its target:
//! 0 where the garment lies on the body, growing with how far it hangs
//! away from the body's capsules ([`crate::body_capsules`]) when the cloth
//! starts, times `Looseness`. So what fits close never leaves the skin, and
//! nothing needs painting. Between, a few rounds of position-based
//! constraints keep each edge as long as it is on the skinned garment
//! (`Stiffness`), keep each particle within its radius, and push particles
//! out of the body's capsules. Gravity, `Damping` and the Workspace's
//! `GlobalWind` (`WindAffected`) act on the free ones.
//!
//! Where the body squeezes the cloth (inside a bent elbow or knee, at the
//! waist when it bends) it folds (`Folds`, [`Folds`]): each edge's length
//! now is measured against its length at rest, along the limb the corner
//! moves with, and the cloth it has to spare is pushed out into ridges
//! across the limb, as deep as a wave of that length must be to take it
//! up. The ridges keep their place on the cloth (their phase runs along
//! the skeleton, worked out once), so they deepen and flatten as the body
//! moves rather than slide.
//!
//! A corner lying on the body (within [`LOOSE_TIE`] of its skin) is tied
//! to the skin under it ([`Tied`]): it goes where that place on the posed
//! skin is, and nearer the skin where the garment's own skinning stretches
//! the cloth, since cloth can't stretch: a shirt's back is pulled taut
//! over shoulders reaching forward, not left standing off in lumps.
//!
//! The corners, in the world, go to `World::set_soft_shape(garment)`, one
//! point per corner of each primitive in turn; the scene draws those in
//! place of the GPU-skinned garment. A garment with nothing loose and no
//! folds writes nothing and is drawn skinned as before. It needs a
//! humanoid it's worn on (the body capsules); elsewhere nothing moves.
//! Only garments within [`NEAR`] of the viewer are simulated, at most
//! [`MOST_GARMENTS`] of them, the nearest: the others are drawn skinned.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axcenity_assets::{Model, Posed};
use axcenity_core::rope::SoftShape;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::{Mat4, Vec3};

use crate::body_capsules::Capsule;
use crate::body_shape::BodyShape;
use crate::retarget::HumanBone;

/// The height of the body the lengths here are for: a body of another
/// height (a character 5 units tall in a game) scales them, so cloth
/// hangs and swings alike at any size.
const BODY_HEIGHT: f32 = 1.75;
/// A corner hanging this far or less off the body stays on it.
const TIGHT: f32 = 0.03;
/// How much swing each unit a corner hangs off the body gives it, at
/// `Looseness` 1, and the most it can have.
const SWING_PER_GAP: f32 = 4.0;
const MOST_SWING: f32 = 1.5;
/// How far round a garment corner its body's skin is looked for (and the
/// size of the cells it's sorted into): past this, the capsules say how
/// far it hangs off.
const SKIN_SEARCH: f32 = 0.15;
/// A corner this far or less off the body's skin is tied to it
/// ([`Tied`]) whole, and one farther off than [`LOOSE_TIE`] not at all:
/// between, partly.
const TIE: f32 = 0.03;
const LOOSE_TIE: f32 = 0.05;
/// A tie moves its corner up to this far from where the garment's own
/// skinning puts it whole, and past [`LEAST_HELD`] not at all: across a
/// crease the skin closes over (the armpit, the inside of an elbow) a
/// corner tied to one side would be torn off the other.
const MOST_HELD: f32 = 0.02;
const LEAST_HELD: f32 = 0.04;
/// A garment this far from the viewer or nearer is tied to the skin
/// whole, and one farther than [`UNTIED`] not at all (it's drawn as its
/// own skinning and the cloth step puts it, saving the ties' cost):
/// between, partly, so nothing jumps. A game's third-person camera
/// follows 12 units behind its character; past 24 a character 5 units
/// tall is a sixth of the screen's height and a centimetre is a pixel.
const TIED: f32 = 16.0;
const UNTIED: f32 = 24.0;
/// How much less a corner is tied for being weighted to a shoulder or an
/// upper arm, all of it. Where a raised arm stretches the sleeve off the
/// back, tied whole the cloth drew a sharp crease from the armpit up the
/// rear of the shoulder (Paul, 2026-12-24); 30% of its own skinning keeps
/// the crease soft.
const ARM_LOOSENING: f32 = 0.3;
/// Over how many corners round one held off (or untied) the ties ease off.
const HELD_EASING: usize = 1;
/// How many times the stretch is averaged with its neighbours'.
const TAUT_SMOOTHING: usize = 3;
/// Where a garment's own skinning stretches it (each of a corner's sides
/// longer than when tied, on average over its neighbours), real cloth
/// can't follow: it is pulled taut, nearer the skin. A tied corner is
/// drawn in toward the skin by this much of how far it stood off for each
/// unit of stretch, to no less than [`TAUTEST`] of it. In a landing
/// crouch the default shirt's back was stretched by a twentieth (a third
/// in places) and kept the 2 to 5 cm it hangs off the back at rest, in
/// lumps and a diagonal ridge between the shoulder blades.
const TAUT: f32 = 10.0;
const TAUTEST: f32 = 0.2;
/// A tied corner is never drawn nearer the skin than this (or than it
/// was): what is worn under it stays under it.
const TAUT_GAP: f32 = 0.006;
/// The nearest a fold or the cloth's swing brings a tied corner to the
/// skin, for a body [`BODY_HEIGHT`] tall ([`SkinFloor`]), metres.
const FLOOR_GAP: f32 = 0.004;
/// How far along the skin from its tie a corner is still kept off it
/// ([`SkinFloor::reach`]), metres.
const FLOOR_REACH: f32 = 0.02;
/// A particle is also kept off the drawn skin within this of it at rest
/// that lies on another side of the body than the skin it's tied to
/// ([`Guard`]), metres.
const GUARD_REACH: f32 = 0.06;
/// Only a particle with at least this much of its corner's weight on a
/// shoulder or an upper arm has a guard: a sleeve. Kept off the other side
/// everywhere, the jeans' legs (off each other) and the shirts' sides (off
/// the arms) cost as much again and showed no less skin.
const GUARD_ARM: f32 = 0.05;
/// At most this many corners of that skin, the nearest at rest.
const GUARD_MOST: usize = 12;
/// Skin facing more than this far round from a particle's own (the cosine
/// between their ways out) is another side of the body: the side under an
/// arm from the arm.
const GUARD_TURN: f32 = 0.5;
/// Each update a guarded particle is kept this far off the nearest of its
/// guard's corners within [`GUARD_NEAR`] of it, along that corner's way
/// out, metres: 4 mm left the woman's side showing in specks through the
/// polo's sleeve with her arms up, 6 mm closed most of them.
const GUARD_GAP: f32 = 0.006;
/// How near a particle one of its guard's corners must be to keep it off,
/// metres.
const GUARD_NEAR: f32 = 0.04;
/// A particle this far behind the skin it's guarded from (metres) is past
/// it on the other side, not through it.
const GUARD_DEPTH: f32 = 0.04;
/// Where a garment's own skinning squeezes it (its sides shorter than
/// when tied, on average), it folds over itself: a corner is smoothed
/// toward its neighbours by this much for each unit of squeeze.
const SQUEEZE: f32 = 4.0;
const SQUEEZE_ROUNDS: usize = 4;
/// Corners smoothed less than this are left as they are.
const LEAST_SMOOTHING: f32 = 0.02;
/// Rounds of constraints each update.
const ROUNDS: usize = 4;
/// How far off a capsule's skin a particle is kept.
const MARGIN: f32 = 0.02;
/// The Workspace's default `Gravity`, which cloth falls at one g under:
/// the game's gravity is several times Earth's for jumps that feel right
/// (196.2 units a second squared, a unit 0.35 m: 7 g), and cloth under it
/// sagged off the body like wet cloth.
const DEFAULT_GRAVITY: f32 = 196.2;
const ONE_G: f32 = 9.81;
/// Speed lost a second at `Damping` 1.
const MOST_DAMPING: f32 = 6.0;
/// How strongly the wind pulls a free particle toward its own speed, a
/// second.
const WIND_PULL: f32 = 0.6;
/// A target further than this from its particle (a teleport, a
/// respawn) starts the cloth again where the body is.
const JUMP: f32 = 4.0;
/// How far any corner may move between updates before the cloth is
/// carried along with the body instead of left to catch up (on a body
/// [`BODY_HEIGHT`] tall: a sprinting hand moves about 15 cm a frame).
const CARRY: f32 = 0.4;
/// The longest update simulated: in a longer one the cloth is carried with
/// the body ([`CARRY`]) and steps this long.
const LONGEST_STEP: f32 = 1.0 / 30.0;
/// Garments this far from the viewer or nearer are simulated; one
/// already simulated stops past [`FAR`] (so one at the edge doesn't start
/// and stop every update).
pub(crate) const NEAR: f32 = 40.0;
const FAR: f32 = 44.0;
/// At most this many garments are simulated, the nearest the viewer: a
/// crowd's far ones are drawn skinned.
pub(crate) const MOST_GARMENTS: usize = 8;
/// A fold's wave is at least this many of the garment's edges long (so
/// it's drawn as a rounded ridge: on three, a fold was a bump a corner
/// wide and running sleeves looked lumpy) and this share of the body's
/// height.
const WAVE_EDGES: f32 = 5.0;
const WAVE_OF_HEIGHT: f32 = 0.02;
/// How many times the squeeze is averaged with its neighbours', so a fold
/// fades out over a few corners instead of stopping at one.
const SMOOTHING: usize = 4;
/// The most an edge counts as squeezed (a share of its length).
const MOST_SQUEEZE: f32 = 0.35;
/// The deepest a fold goes (halfway up its ridge; the ridge stands twice
/// this off the body), on a body [`BODY_HEIGHT`] tall. A garment's few
/// thousand corners make a fold three of its sides long, and deeper than
/// this its ridges read as lumps (Paul, 2026-12-24, on the shirt in a run).
const MOST_FOLD: f32 = 0.005;
/// How far from an open edge (a collar, a cuff, a hem) folds fade in.
const FOLD_EDGE: f32 = 0.04;
/// How many times a triangle turned inside out is smoothed
/// ([`Sim::untangle`]): most are set right in two or three.
const UNTANGLE_ROUNDS: usize = 4;
/// Seconds between remeasuring the rest shape while the garment's own
/// shapes change.
const REMEASURE: f32 = 0.5;

static VERSIONS: AtomicU64 = AtomicU64::new(1);

/// A ClothSimulation's settings, in range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GarmentSettings {
    pub enabled: bool,
    pub looseness: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub wind_affected: bool,
    /// How deep its folds are, from 0 (none) to 1.
    pub folds: f32,
}

impl GarmentSettings {
    pub fn of(instance: &axcenity_core::Instance) -> Self {
        let number = |name, default: f32| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
                .clamp(0.0, 1.0)
        };
        let flag = |name, default| {
            instance
                .property(name)
                .and_then(Value::as_bool)
                .unwrap_or(default)
        };
        Self {
            enabled: flag("Enabled", true),
            looseness: number("Looseness", 0.5),
            stiffness: number("Stiffness", 0.8),
            damping: number("Damping", 0.15),
            wind_affected: flag("WindAffected", true),
            folds: number("Folds", 1.0),
        }
    }
}

/// Each simulated garment, by MeshPart.
#[derive(Default)]
pub(crate) struct Garments {
    sims: HashMap<InstanceId, Sim>,
}

/// Whether a garment `distance` from the viewer is simulated, `was` it
/// last update: within [`NEAR`], or [`FAR`] once it is.
pub(crate) fn near(distance: f32, was: bool) -> bool {
    distance <= if was { FAR } else { NEAR }
}

/// How much a garment `distance` from the viewer is tied to the skin
/// ([`TIED`]).
pub(crate) fn tie_for(distance: f32) -> f32 {
    let t = ((UNTIED - distance) / (UNTIED - TIED)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One garment to step: its MeshPart, settings, the body it's worn on.
pub(crate) struct Worn {
    pub(crate) garment: InstanceId,
    pub(crate) settings: GarmentSettings,
    pub(crate) model: Arc<Model>,
    pub(crate) posed: Arc<Posed>,
    /// From the model's fitted space into the world.
    pub(crate) place: Mat4,
    pub(crate) body: Vec<Capsule>,
    /// The body's own skin, posed: what the garment hangs off
    /// ([`Skin::gaps`]). Without it, how far a corner hangs off the body is
    /// measured from the capsules alone.
    pub(crate) skin: Option<Skin>,
    /// How much it is tied to the skin ([`tie_for`]): 1 near the viewer,
    /// 0 far off.
    pub(crate) tie: f32,
    /// The body sliders of the body it's worn on (`BodyHeight`,
    /// `LegLength`, …), if any is set: the ties and the folds measure the
    /// cloth at rest on the body as these shape it ([`shaped_rest`]).
    pub(crate) shape: Option<BodyShape>,
    /// The body MeshPart it's worn on.
    pub(crate) on: InstanceId,
    /// How far out it is worn ([`crate::garment_layers::WEARING_ORDER`]):
    /// its cloth is kept outside the cloth of garments on the same body
    /// worn under it. `None` keeps it off nothing but the body.
    pub(crate) order: Option<f32>,
}

/// A posed body's corners, read once when a garment starts simulating.
#[derive(Clone)]
pub(crate) struct Skin {
    pub(crate) model: Arc<Model>,
    pub(crate) posed: Arc<Posed>,
    /// The body with every triangle, where `model` (as drawn) leaves out
    /// the skin under the clothes (`Assets::hide_regions`: the same
    /// corners, fewer triangles). Ties need the skin under the cloth: tied
    /// to the drawn body alone, a garment found almost none of it and was
    /// left as its skinning put it (the engine film of 2026-12-24).
    pub(crate) whole: Option<Arc<Model>>,
    /// From the body model's fitted space into the world.
    pub(crate) place: Mat4,
}

impl Skin {
    /// How far each of `points` is from the nearest of the body's corners
    /// (inf where none is within [`SKIN_SEARCH`]). The capsules sit well
    /// inside a body's back, belly and chest, so a shirt that fits looked
    /// 5 to 10 cm off them and swung (sagging and ballooning in a run).
    fn gaps(&self, points: &[Vec3], scale: f32) -> Vec<f32> {
        let search = SKIN_SEARCH * scale;
        let mut cells: HashMap<[i32; 3], Vec<Vec3>> = HashMap::new();
        let cell = |p: Vec3| (p / search).floor().as_ivec3().to_array();
        for index in 0..self.model.primitives.len() {
            for at in &self.posed.primitive(&self.model, index, 0).positions {
                let at = self.place.transform_point3(Vec3::from_array(*at));
                cells.entry(cell(at)).or_default().push(at);
            }
        }
        points
            .iter()
            .map(|&point| {
                let [x, y, z] = cell(point);
                let mut nearest = f32::INFINITY;
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            for at in cells.get(&[x + dx, y + dy, z + dz]).into_iter().flatten() {
                                nearest = nearest.min(at.distance_squared(point));
                            }
                        }
                    }
                }
                let nearest = nearest.sqrt();
                if nearest <= search {
                    nearest
                } else {
                    f32::INFINITY
                }
            })
            .collect()
    }
}

/// A garment's corners that lie on the body, each tied to a place on the
/// body's skin: a point of one of its triangles and an offset from it, in
/// the triangle's own frame. Each update the corner goes where that place
/// is on the posed skin, and where the garment's own skinning stretches
/// it, nearer the skin ([`TAUT`]): cloth can't stretch, so over a back
/// rounded in a crouch or shoulders reaching forward it is pulled taut.
/// Skinned alone, the default shirt kept the 2 to 5 cm it hangs off the
/// back at rest while its back was stretched by a twentieth, and showed
/// lumps and a diagonal ridge between the shoulder blades in a sprint and
/// a landing (Paul, 2026-12-24, from the third-person camera). Only the
/// body corners the ties use are posed, on the CPU.
pub(crate) struct Tied {
    /// The body model it was tied on ([`Model::key`]).
    model_key: u64,
    /// The body corners used, as (primitive, corner), and each one's place
    /// in the body's file, before its shapes and the pose move it.
    corners: Vec<(usize, usize)>,
    unshaped: Vec<Vec3>,
    /// Each body primitive's corners' places in `corners` (`u32::MAX` for
    /// one not used), to lean the used ones toward the body's shapes.
    used: Vec<Vec<u32>>,
    ties: Vec<Tie>,
    /// The tied particles kept off skin on another side of the body, and
    /// that skin's corners.
    guards: Arc<[Guard]>,
    watched: Vec<Watched>,
    /// How long each of the garment's sides ([`Sim::sides`]) was when tied.
    rests: Vec<f32>,
    /// Each particle's neighbours (those a side joins it to): particle
    /// `i`'s are `next[first[i]..first[i + 1]]`.
    first: Vec<u32>,
    next: Vec<u32>,
    /// How many times [`BODY_HEIGHT`] tall its body is.
    scale: f32,
    /// The garment's own corrective shapes
    /// ([`crate::correctives::GARMENT_CORRECTIVES`]), by morph target, and
    /// each one's weight when it was tied: a tie keeps the garment's place
    /// as it was then, so as one of them leans in or out the tie moves by
    /// what it moves the corner ([`Tied::own_lean`]). Without it the
    /// default shirt's back stayed folded in a landing however far its
    /// shape pulled it taut.
    own: Vec<(u16, f32)>,
}

/// A tied particle, its place on the skin and the skin's way out there.
type OnSkin = (u32, Vec3, Vec3);
/// A [`Watched`] skin corner's place and way out, as posed.
type Spot = (Vec3, Vec3);

struct Tie {
    particle: u32,
    /// Its triangle's corners (in [`Tied::corners`]) and the point's
    /// share of each.
    corners: [u32; 3],
    bary: Vec3,
    /// From that point to the garment's corner, in the triangle's frame.
    offset: Vec3,
    /// How much of the corner's place the tie gives (the rest is its own
    /// skinning).
    share: f32,
    /// Whether the skin there is drawn: every corner of its triangle is a
    /// corner of a triangle the body draws (not all hidden under the
    /// clothes, `Assets::hide_regions`).
    drawn: bool,
}

/// Drawn skin near a particle at rest on another side of the body than
/// the skin it's tied to, which it is kept off too ([`SkinFloor`]): a
/// sleeve is tied to the arm, and with the arm raised the side of the
/// chest behind the armpit, drawn near the sleeve's opening, came through
/// the polo's sleeve in specks (2026-12-30, every body hanging and reaching
/// up). Which of that skin is nearest is found each update, as posed: with
/// the arm raised the sleeve slides over the side of the chest, and the
/// skin nearest at rest is not the skin under it then.
pub(crate) struct Guard {
    particle: u32,
    /// The skin's corners, as [`Watched`] (in [`Tied::watched`]), the
    /// nearest at rest first.
    near: Box<[u32]>,
}

/// A drawn skin corner a [`Guard`] keeps a particle off: its place in
/// [`Tied::corners`], and the corners there of a drawn triangle round it,
/// for the skin's way out.
struct Watched {
    corner: u32,
    triangle: [u32; 3],
}

/// The skin round a particle at rest, to find a [`Guard`] in.
struct Near<'a> {
    /// The skin's corners in the world, sorted into cells of
    /// [`SKIN_SEARCH`], and the cell the particle is in.
    cells: &'a HashMap<[i32; 3], Vec<(usize, usize)>>,
    cell: [i32; 3],
    world: &'a [Vec<Vec3>],
    /// Each skin corner, whether a triangle the body draws has it.
    drawn: &'a [Vec<bool>],
    triangles: &'a Model,
    /// Each skin corner's triangles.
    around: &'a [Vec<Vec<u32>>],
}

impl Near<'_> {
    /// The drawn skin corners within `reach` of `point` (at most
    /// [`GUARD_MOST`], nearest first) that face it from another side of the
    /// body than `own` (the way out of the skin it's tied to), each as its
    /// primitive, the corner and a drawn triangle round it facing that way.
    fn other_side(&self, point: Vec3, own: Vec3, reach: f32) -> Vec<(usize, usize, [usize; 3])> {
        let [x, y, z] = self.cell;
        let mut found: Vec<(f32, usize, usize, [usize; 3])> = Vec::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    for &(index, corner) in self
                        .cells
                        .get(&[x + dx, y + dy, z + dz])
                        .into_iter()
                        .flatten()
                    {
                        let at = self.world[index][corner];
                        let d = at.distance(point);
                        if d > reach || !self.drawn[index].get(corner).copied().unwrap_or(false) {
                            continue;
                        }
                        let indices = &self.triangles.primitives[index].indices;
                        let facing = self.around[index][corner].iter().find_map(|&t| {
                            let three = [0, 1, 2].map(|k| indices[t as usize * 3 + k] as usize);
                            if !three
                                .iter()
                                .all(|&k| self.drawn[index].get(k).copied().unwrap_or(false))
                            {
                                return None;
                            }
                            let [a, b, c] = three.map(|k| self.world[index][k]);
                            let out = frame(a, b, c)?.z_axis;
                            (out.dot(own) <= GUARD_TURN && (point - at).dot(out) > 0.0)
                                .then_some(three)
                        });
                        if let Some(three) = facing {
                            found.push((d, index, corner, three));
                        }
                    }
                }
            }
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.truncate(GUARD_MOST);
        found
            .into_iter()
            .map(|(_, index, corner, three)| (index, corner, three))
            .collect()
    }
}

impl Tied {
    /// Ties each of `worn`'s particles (`corner_of`, joined by `sides`)
    /// lying within [`LOOSE_TIE`] of the body's skin to the nearest point
    /// of it, both as they rest (the pose undone: so a garment that starts
    /// mid-stride or in a crouch is tied as it fits the body, not as
    /// skinning bends it there); and each sleeve particle to the drawn skin
    /// on another side of the body within `guard` of it ([`Guard`]; 0 for
    /// none).
    fn new(
        skin: &Skin,
        worn: &Worn,
        corner_of: &[(usize, usize)],
        sides: &[[u32; 2]],
        scale: f32,
        guard: f32,
    ) -> Option<Self> {
        let model = &skin.model;
        let posed = skin.posed.primitives(model);
        let body_joints = skin.posed.joints();
        let garment_joints = worn.posed.joints();
        // At rest on the body as its sliders shape it.
        let body_rest = shaped_rest(model, worn.shape);
        let body_rest = body_rest.as_ref().map(|rest| rest.joints());
        let garment_rest = shaped_rest(&worn.model, worn.shape);
        let garment_rest = garment_rest.as_ref().map(|rest| rest.joints());
        let targets: Vec<Vec3> = corner_of
            .iter()
            .map(|&(index, corner)| {
                let primitive = &worn.model.primitives[index];
                let at = worn
                    .posed
                    .primitive(&worn.model, index, 0)
                    .positions
                    .get(corner)
                    .or_else(|| primitive.positions.get(corner))
                    .copied()
                    .unwrap_or_default();
                worn.place.transform_point3(unposed(
                    primitive,
                    corner,
                    garment_joints,
                    garment_rest,
                    at,
                ))
            })
            .collect();
        let targets = &targets[..];
        // The skin's corners in the world, sorted into cells.
        let search = SKIN_SEARCH * scale;
        let cell = |p: Vec3| (p / search).floor().as_ivec3().to_array();
        let mut cells: HashMap<[i32; 3], Vec<(usize, usize)>> = HashMap::new();
        let world: Vec<Vec<Vec3>> = posed
            .iter()
            .zip(&model.primitives)
            .map(|(posed, primitive)| {
                posed
                    .positions
                    .iter()
                    .enumerate()
                    .map(|(corner, &at)| {
                        skin.place.transform_point3(unposed(
                            primitive,
                            corner,
                            body_joints,
                            body_rest,
                            at,
                        ))
                    })
                    .collect()
            })
            .collect();
        for (index, points) in world.iter().enumerate() {
            for (corner, &at) in points.iter().enumerate() {
                cells.entry(cell(at)).or_default().push((index, corner));
            }
        }
        // Each skin corner's triangles, the ones under the clothes too.
        let triangles = skin
            .whole
            .as_deref()
            .filter(|whole| {
                whole.primitives.len() == model.primitives.len()
                    && whole
                        .primitives
                        .iter()
                        .zip(&model.primitives)
                        .all(|(whole, drawn)| whole.positions.len() == drawn.positions.len())
            })
            .unwrap_or(model);
        // Each skin corner, whether a triangle the body draws has it.
        let drawn: Vec<Vec<bool>> = model
            .primitives
            .iter()
            .map(|primitive| {
                let mut drawn = vec![false; primitive.positions.len()];
                for &corner in &primitive.indices {
                    if let Some(drawn) = drawn.get_mut(corner as usize) {
                        *drawn = true;
                    }
                }
                drawn
            })
            .collect();
        let around: Vec<Vec<Vec<u32>>> = triangles
            .primitives
            .iter()
            .zip(&world)
            .map(|(primitive, points)| {
                let mut around = vec![Vec::new(); points.len()];
                for (t, triangle) in primitive.indices.chunks_exact(3).enumerate() {
                    for &corner in triangle {
                        if let Some(list) = around.get_mut(corner as usize) {
                            list.push(t as u32);
                        }
                    }
                }
                around
            })
            .collect();
        let (tight, loose) = (TIE * scale, LOOSE_TIE * scale);
        let mut used: HashMap<(usize, usize), u32> = HashMap::new();
        let mut corners = Vec::new();
        let mut ties = Vec::new();
        let mut guards = Vec::new();
        let mut watched = Vec::new();
        let mut watch_of: HashMap<(usize, usize), u32> = HashMap::new();
        // How much of each particle's corner is weighted to a shoulder or an
        // upper arm (or the twist bones under one).
        let arm_bones: Vec<bool> = worn.model.rig.as_ref().map_or_else(Vec::new, |rig| {
            let roles = crate::retarget::HumanoidMap::detect(&rig.bones);
            let arm: Vec<usize> = [
                HumanBone::LeftShoulder,
                HumanBone::LeftUpperArm,
                HumanBone::RightShoulder,
                HumanBone::RightUpperArm,
            ]
            .into_iter()
            .filter_map(|role| roles.get(role))
            .collect();
            let lower: Vec<usize> = [HumanBone::LeftLowerArm, HumanBone::RightLowerArm]
                .into_iter()
                .filter_map(|role| roles.get(role))
                .collect();
            rig.bones
                .iter()
                .enumerate()
                .map(|(index, bone)| {
                    arm.contains(&index)
                        || (!lower.contains(&index)
                            && bone.parent.is_some_and(|parent| arm.contains(&parent)))
                })
                .collect()
        });
        let joint_bones: Vec<usize> = worn.model.rig.as_ref().map_or_else(Vec::new, |rig| {
            rig.joints.iter().map(|joint| joint.bone).collect()
        });
        let on_arm = |particle: usize| -> f32 {
            let Some(&(index, corner)) = corner_of.get(particle) else {
                return 0.0;
            };
            let primitive = &worn.model.primitives[index];
            let (Some(joints), Some(weights)) =
                (primitive.joints.get(corner), primitive.weights.get(corner))
            else {
                return 0.0;
            };
            let (mut arm, mut total) = (0.0, 0.0);
            for (&joint, &weight) in joints.iter().zip(weights) {
                total += weight;
                let bone = joint_bones.get(usize::from(joint));
                if bone
                    .and_then(|&bone| arm_bones.get(bone))
                    .copied()
                    .unwrap_or(false)
                {
                    arm += weight;
                }
            }
            if total > 0.0 { arm / total } else { 0.0 }
        };
        for (particle, &point) in targets.iter().enumerate() {
            // The nearest skin corner, then the nearest point of the
            // triangles round it.
            let [x, y, z] = cell(point);
            let mut nearest = None;
            let mut best = f32::INFINITY;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        for &(index, corner) in
                            cells.get(&[x + dx, y + dy, z + dz]).into_iter().flatten()
                        {
                            let d = world[index][corner].distance_squared(point);
                            if d < best {
                                best = d;
                                nearest = Some((index, corner));
                            }
                        }
                    }
                }
            }
            let Some((index, corner)) = nearest else {
                continue;
            };
            // Corners are a centimetre or two apart: one this far off has
            // no skin within reach.
            if best.sqrt() > loose + search * 0.5 {
                continue;
            }
            let indices = &triangles.primitives[index].indices;
            let mut found = None;
            let mut gap = f32::INFINITY;
            for &t in &around[index][corner] {
                let three = [0, 1, 2].map(|k| indices[t as usize * 3 + k] as usize);
                let [a, b, c] = three.map(|k| world[index][k]);
                let bary = closest_on_triangle(point, a, b, c);
                let on = a * bary.x + b * bary.y + c * bary.z;
                let d = on.distance(point);
                if d < gap {
                    gap = d;
                    found = Some((three, bary));
                }
            }
            let Some((three, bary)) = found else {
                continue;
            };
            if gap > loose {
                continue;
            }
            let [a, b, c] = three.map(|k| world[index][k]);
            let Some(frame) = frame(a, b, c) else {
                continue;
            };
            let on = a * bary.x + b * bary.y + c * bary.z;
            let offset = frame.transpose() * (point - on);
            let share = ((loose - gap) / (loose - tight)).clamp(0.0, 1.0);
            let share = share * share * (3.0 - 2.0 * share);
            let share = share * (1.0 - ARM_LOOSENING * on_arm(particle));
            let ids = three.map(|k| {
                *used.entry((index, k)).or_insert_with(|| {
                    corners.push((index, k));
                    corners.len() as u32 - 1
                })
            });
            ties.push(Tie {
                particle: particle as u32,
                corners: ids,
                bary,
                offset,
                share,
                drawn: three
                    .iter()
                    .all(|&k| drawn[index].get(k).copied().unwrap_or(true)),
            });
            let near = Near {
                cells: &cells,
                world: &world,
                drawn: &drawn,
                triangles,
                around: &around,
                cell: [x, y, z],
            };
            let near: Vec<u32> = if guard > 0.0 && on_arm(particle) >= GUARD_ARM {
                near.other_side(point, frame.z_axis, guard * scale)
            } else {
                Vec::new()
            }
            .into_iter()
            .map(|(other, corner, three)| {
                *watch_of.entry((other, corner)).or_insert_with(|| {
                    let [corner, a, b, c] = [corner, three[0], three[1], three[2]].map(|k| {
                        *used.entry((other, k)).or_insert_with(|| {
                            corners.push((other, k));
                            corners.len() as u32 - 1
                        })
                    });
                    watched.push(Watched {
                        corner,
                        triangle: [a, b, c],
                    });
                    watched.len() as u32 - 1
                })
            })
            .collect();
            if !near.is_empty() {
                guards.push(Guard {
                    particle: particle as u32,
                    near: near.into(),
                });
            }
        }
        if ties.is_empty() {
            return None;
        }
        let unshaped = corners
            .iter()
            .map(|&(index, corner)| Vec3::from_array(model.primitives[index].positions[corner]))
            .collect();
        let mut lookup: Vec<Vec<u32>> = model
            .primitives
            .iter()
            .map(|primitive| vec![u32::MAX; primitive.positions.len()])
            .collect();
        for (k, &(index, corner)) in corners.iter().enumerate() {
            lookup[index][corner] = k as u32;
        }
        let mut first = vec![0u32; targets.len() + 1];
        for &[a, b] in sides {
            first[a as usize + 1] += 1;
            first[b as usize + 1] += 1;
        }
        for i in 0..targets.len() {
            first[i + 1] += first[i];
        }
        let mut fill = first.clone();
        let mut next = vec![0u32; first[targets.len()] as usize];
        for &[a, b] in sides {
            for (from, to) in [(a, b), (b, a)] {
                next[fill[from as usize] as usize] = to;
                fill[from as usize] += 1;
            }
        }
        Some(Self {
            model_key: model.key(),
            first,
            next,
            corners,
            unshaped,
            used: lookup,
            ties,
            guards: guards.into(),
            watched,
            rests: sides
                .iter()
                .map(|&[a, b]| targets[a as usize].distance(targets[b as usize]))
                .collect(),
            scale,
            own: own_shapes(&worn.model)
                .map(|target| {
                    let weight = worn.posed.morph_weights().get(usize::from(target));
                    (target, weight.copied().unwrap_or(0.0))
                })
                .collect(),
        })
    }

    /// How far each particle's place moves by the garment's own corrective
    /// shapes leaning in since it was tied (posed, in the world): empty if
    /// none has. A particle of several corners takes its first corner's
    /// move (corners at one place move as one).
    fn own_lean(&self, worn: &Worn, particle_of: &[u32], count: usize) -> Vec<Vec3> {
        let weights = worn.posed.morph_weights();
        let joints = worn.posed.joints();
        let mut lean = Vec::new();
        let mut moved = Vec::new();
        let mut first = 0;
        for primitive in &worn.model.primitives {
            for morph in &primitive.morphs {
                let Some(&(_, was)) = self.own.iter().find(|(target, _)| *target == morph.target)
                else {
                    continue;
                };
                let now = weights
                    .get(usize::from(morph.target))
                    .copied()
                    .unwrap_or(0.0);
                let weight = now - was;
                if weight.abs() < 1e-4 || !weight.is_finite() {
                    continue;
                }
                if lean.is_empty() {
                    lean = vec![Vec3::ZERO; count];
                }
                moved.clear();
                moved.resize(count, false);
                for (&corner, delta) in morph.corners.iter().zip(&morph.positions) {
                    let corner = corner as usize;
                    let Some(&particle) = particle_of.get(first + corner) else {
                        continue;
                    };
                    let particle = particle as usize;
                    if particle >= count || moved[particle] {
                        continue;
                    }
                    moved[particle] = true;
                    let by = Vec3::from_array(*delta) * weight;
                    let posed = blend(primitive, corner, joints)
                        .map_or(by, |matrix| matrix.transform_vector3(by));
                    lean[particle] += worn.place.transform_vector3(posed);
                }
            }
            first += primitive.positions.len();
        }
        lean
    }

    /// Each of `values` with its neighbours': their least (`least`), or
    /// the average of it and them.
    fn smoothed(&self, values: &[f32], least: bool) -> Vec<f32> {
        (0..values.len())
            .map(|i| {
                let (Some(&from), Some(&to)) = (self.first.get(i), self.first.get(i + 1)) else {
                    return values[i];
                };
                let around = self.next[from as usize..to as usize]
                    .iter()
                    .map(|&n| values[n as usize]);
                if least {
                    around.fold(values[i], f32::min)
                } else {
                    (values[i] + around.sum::<f32>()) / (1 + to - from) as f32
                }
            })
            .collect()
    }

    /// How much each particle's sides are stretched where `targets` put
    /// them (below 0 squeezed), on average, smoothed over neighbours so it
    /// eases off over a few corners.
    fn stretch(&self, targets: &[Vec3], sides: &[[u32; 2]]) -> Vec<f32> {
        let count = targets.len();
        let mut stretch = vec![0.0f32; count];
        let mut around = vec![0.0f32; count];
        for (&[a, b], &rest) in sides.iter().zip(&self.rests) {
            let (a, b) = (a as usize, b as usize);
            if a >= count || b >= count || rest <= 1e-6 {
                continue;
            }
            let ratio = targets[a].distance(targets[b]) / rest - 1.0;
            for end in [a, b] {
                stretch[end] += ratio;
                around[end] += 1.0;
            }
        }
        for (stretch, around) in stretch.iter_mut().zip(&around) {
            if *around > 0.0 {
                *stretch /= around;
            }
        }
        for _ in 0..TAUT_SMOOTHING {
            stretch = self.smoothed(&stretch, false);
        }
        stretch
    }

    /// Moves each tied target to its place on `skin` as posed now, drawn in
    /// where the garment's skinning (`targets`, joined by `sides`)
    /// stretches it, less near an open edge (`reach`: [`Folds`]), where a
    /// collar or a cuff lies over the garment's own cloth. Returns each
    /// tied particle with its place on the skin and the skin's way out
    /// there ([`SkinFloor`]), and each [`Watched`] corner's place and way
    /// out as posed now.
    fn place(
        &self,
        skin: &Skin,
        targets: &mut [Vec3],
        sides: &[[u32; 2]],
        reach: Option<&[f32]>,
        fade: f32,
        lean: &[Vec3],
    ) -> (Vec<OnSkin>, Vec<Spot>) {
        let mut under = Vec::new();
        let mut on_drawn = Vec::new();
        if skin.model.key() != self.model_key {
            return (under, Vec::new());
        }
        let count = targets.len();
        // How far the garment's own skinning stretches it, without its own
        // shapes: one that smooths its folds away shortens its sides, and
        // read with it the cloth was pulled less taut than it is.
        let stretch = if lean.is_empty() {
            self.stretch(targets, sides)
        } else {
            let plain: Vec<Vec3> = targets.iter().zip(lean).map(|(at, by)| *at - *by).collect();
            self.stretch(&plain, sides)
        };
        // How much of its stand-off from the skin each particle keeps.
        let taut: Vec<f32> = stretch
            .iter()
            .map(|stretch| (1.0 - TAUT * stretch.max(0.0)).max(TAUTEST))
            .collect();
        // The used body corners leaned toward the body's shapes as they
        // are now (a slider in Character Studio, a blink), then posed.
        let mut shaped = self.unshaped.clone();
        let weights = skin.posed.morph_weights();
        for (index, primitive) in skin.model.primitives.iter().enumerate() {
            let Some(used) = self.used.get(index) else {
                continue;
            };
            for morph in &primitive.morphs {
                let weight = weights
                    .get(usize::from(morph.target))
                    .copied()
                    .unwrap_or(0.0);
                if weight == 0.0 || !weight.is_finite() {
                    continue;
                }
                for (&corner, delta) in morph.corners.iter().zip(&morph.positions) {
                    if let Some(&k) = used.get(corner as usize)
                        && k != u32::MAX
                    {
                        shaped[k as usize] += Vec3::from_array(*delta) * weight;
                    }
                }
            }
        }
        let joints = skin.posed.joints();
        let at: Vec<Vec3> = self
            .corners
            .iter()
            .zip(&shaped)
            .map(|(&(index, corner), &shaped)| {
                let posed = blend(&skin.model.primitives[index], corner, joints)
                    .map_or(shaped, |matrix| matrix.transform_point3(shaped));
                skin.place.transform_point3(posed)
            })
            .collect();
        // Each particle's place on the skin and how much of it it takes.
        let mut tied = vec![Vec3::ZERO; count];
        let mut share = vec![0.0f32; count];
        for tie in &self.ties {
            let particle = tie.particle as usize;
            if particle >= count {
                continue;
            }
            let [a, b, c] = tie.corners.map(|k| at[k as usize]);
            let Some(frame) = frame(a, b, c) else {
                continue;
            };
            let on = a * tie.bary.x + b * tie.bary.y + c * tie.bary.z;
            under.push((tie.particle, on, frame.z_axis));
            if tie.drawn {
                on_drawn.push((tie.particle, on, frame.z_axis));
            }
            let keep = reach
                .and_then(|reach| reach.get(particle))
                .copied()
                .unwrap_or(1.0);
            let taut = 1.0 - (1.0 - taut[particle]) * keep;
            // The garment's own shapes move the tie's offset, in the
            // triangle's frame (orthonormal: its transpose undoes it),
            // before the pull taut shortens it: added after, they undid
            // what the pull had already flattened.
            let mut offset =
                tie.offset + frame.transpose() * lean.get(particle).copied().unwrap_or_default();
            let least = offset.z.min(TAUT_GAP * self.scale);
            offset.z = (offset.z * taut).max(least);
            tied[particle] = on + frame * offset;
            let apart = tied[particle].distance(targets[particle]) / self.scale;
            let held = ((LEAST_HELD - apart) / (LEAST_HELD - MOST_HELD)).clamp(0.0, 1.0);
            share[particle] = fade * tie.share * held * held * (3.0 - 2.0 * held);
        }
        let spots = self
            .watched
            .iter()
            .map(|watched| {
                let [a, b, c] = watched.triangle.map(|k| at[k as usize]);
                let out = frame(a, b, c).map_or(Vec3::ZERO, |frame| frame.z_axis);
                (at[watched.corner as usize], out)
            })
            .collect();
        // Eased off round a corner its tie would tear away, so the cloth
        // there goes back to its own skinning in a few corners, not one.
        for _ in 0..HELD_EASING {
            share = self.smoothed(&share, true);
        }
        for _ in 0..HELD_EASING {
            share = self.smoothed(&share, false);
        }
        for ((target, tied), share) in targets.iter_mut().zip(&tied).zip(&share) {
            if *share > 0.0 {
                *target = target.lerp(*tied, *share);
            }
        }
        // The smoothing rounds a crinkle off, but it also cuts in toward
        // the skin: inside a sleeve bent at the elbow, a fisherman
        // sweater's went from 7 mm off the forearm to 1, and the forearm
        // showed through in specks in a run (2026-12-30). Where the skin
        // is drawn, no tied corner ends nearer it than it was, or than
        // [`FLOOR_GAP`]; where the clothes hide it (under a shirt), the
        // smoothing goes on as before, flattening flaps the cloth folds
        // in over itself.
        let mut floor = SkinFloor::default();
        floor.set(targets, &on_drawn, self.scale);
        self.unsqueeze(targets, &stretch, fade);
        floor.keep_off(targets, None);
        (under, spots)
    }

    /// Smooths `targets` where the garment's skinning squeezes it
    /// (`stretch` below 0: [`SQUEEZE`]).
    fn unsqueeze(&self, targets: &mut [Vec3], stretch: &[f32], fade: f32) {
        // The squeezed corners and how far each is smoothed.
        let squeezed: Vec<(usize, f32)> = stretch
            .iter()
            .enumerate()
            .map(|(i, stretch)| (i, fade * (-SQUEEZE * stretch).min(1.0)))
            .filter(|&(i, amount)| {
                amount > LEAST_SMOOTHING && self.first.get(i + 1) > self.first.get(i)
            })
            .collect();
        let mut moved = vec![Vec3::ZERO; squeezed.len()];
        for _ in 0..SQUEEZE_ROUNDS {
            for (to, &(i, amount)) in moved.iter_mut().zip(&squeezed) {
                let around = &self.next[self.first[i] as usize..self.first[i + 1] as usize];
                let mean =
                    around.iter().map(|&n| targets[n as usize]).sum::<Vec3>() / around.len() as f32;
                *to = targets[i].lerp(mean, amount);
            }
            for (&(i, _), &to) in squeezed.iter().zip(&moved) {
                targets[i] = to;
            }
        }
    }
}

/// The morph targets of `model` that are garment corrective shapes of its
/// own ([`crate::correctives::GARMENT_CORRECTIVES`]).
fn own_shapes(model: &Model) -> impl Iterator<Item = u16> + '_ {
    model
        .morph_targets
        .iter()
        .enumerate()
        .filter(|(_, target)| {
            crate::correctives::GARMENT_CORRECTIVES
                .iter()
                .any(|rule| rule.0 == target.name)
        })
        .filter_map(|(index, _)| u16::try_from(index).ok())
}

/// The blend of `joints` that moves corner `corner` of `primitive` (its
/// skin weights, made to add up to 1), or `None` if it has none.
fn blend(primitive: &axcenity_assets::Primitive, corner: usize, joints: &[Mat4]) -> Option<Mat4> {
    let (indices, weights) = (
        primitive.joints.get(corner)?,
        primitive.weights.get(corner)?,
    );
    let mut matrix = Mat4::ZERO;
    let mut total = 0.0;
    for (&joint, &weight) in indices.iter().zip(weights) {
        let Some(joint) = joints.get(usize::from(joint)) else {
            continue;
        };
        if weight > 0.0 {
            matrix += *joint * weight;
            total += weight;
        }
    }
    (total > 1e-6).then(|| matrix * (1.0 / total))
}

/// Corner `corner` of `primitive` posed at `at` by `joints`, put back
/// where it rests (its shapes kept).
fn unposed(
    primitive: &axcenity_assets::Primitive,
    corner: usize,
    joints: &[Mat4],
    rest: Option<&[Mat4]>,
    at: [f32; 3],
) -> Vec3 {
    let at = Vec3::from_array(at);
    let unposed = match blend(primitive, corner, joints) {
        Some(matrix) if matrix.determinant().abs() > 1e-9 => matrix.inverse().transform_point3(at),
        _ => at,
    };
    match rest.and_then(|rest| blend(primitive, corner, rest)) {
        Some(matrix) => matrix.transform_point3(unposed),
        None => unposed,
    }
}

/// `model` at rest on a body its sliders `shape` (legs shorter, a taller
/// spine, …), or `None` with no sliders set (the file's own rest). Cloth
/// measured at the file's rest on a shaped body reads as squeezed or
/// stretched all along a limb the sliders shortened or lengthened: on the
/// shortest legs (`BodyHeight` 0.82, `LegLength` 0.85, the thighs 0.7 as
/// long) the ties smoothed the whole of a pair of trousers as squeezed,
/// pulling it into the hips and thighs, and the skin showed through in
/// holes a hand wide (Paul, 2026-12-29).
pub(crate) fn shaped_rest(model: &Model, shape: Option<BodyShape>) -> Option<Posed> {
    let rig = model.rig.as_ref()?;
    let shape = shape?;
    let mut pose = rig.rest_pose();
    let scales = shape.apply(rig, &mut pose);
    model.pose_shaped(&pose, &scales)
}

/// A triangle's frame: along its first side, across it, out of it.
fn frame(a: Vec3, b: Vec3, c: Vec3) -> Option<glam::Mat3> {
    let along = (b - a).try_normalize()?;
    let out = (b - a).cross(c - a).try_normalize()?;
    Some(glam::Mat3::from_cols(along, out.cross(along), out))
}

/// The shares of `a`, `b` and `c` of the point of their triangle nearest
/// `p` (Ericson, Real-Time Collision Detection, 5.1.5).
pub(crate) fn closest_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return Vec3::X;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return Vec3::Y;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return Vec3::new(1.0 - v, v, 0.0);
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return Vec3::Z;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return Vec3::new(1.0 - w, 0.0, w);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return Vec3::new(0.0, 1.0 - w, w);
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    Vec3::new(1.0 - v - w, v, w)
}

impl Garments {
    /// The enabled ClothSimulations in the Workspace, as (ClothSimulation,
    /// garment MeshPart, the MeshPart it's worn on).
    /// Whether `garment` was simulated last update.
    pub(crate) fn simulates(&self, garment: InstanceId) -> bool {
        self.sims.contains_key(&garment)
    }

    pub(crate) fn wanted(world: &World) -> Vec<(InstanceId, InstanceId, InstanceId)> {
        world
            .all_of(ClassName::ClothSimulation)
            .filter(|&id| world.is_descendant_of(id, world.workspace()))
            .filter_map(|id| {
                let garment = world.get(id)?.parent()?;
                let body = world.get(garment)?.parent()?;
                (world.get(garment)?.class() == ClassName::MeshPart).then_some((id, garment, body))
            })
            .collect()
    }

    /// Steps each of `worn` by `dt` seconds and writes its corners into
    /// `world`; forgets the rest, and their shapes.
    pub(crate) fn step(&mut self, world: &mut World, worn: Vec<Worn>, dt: f64) {
        let stepped: HashSet<InstanceId> = worn.iter().map(|worn| worn.garment).collect();
        let gone: Vec<InstanceId> = self
            .sims
            .keys()
            .copied()
            .filter(|id| !stepped.contains(id))
            .collect();
        for id in gone {
            self.sims.remove(&id);
            if world.contains(id) {
                world.set_soft_shape(id, None);
            }
        }
        let workspace = world.workspace();
        let property = |name| world.get(workspace).and_then(|w| w.property(name).cloned());
        let gravity = property("Gravity")
            .and_then(|v| v.as_number())
            .unwrap_or(f64::from(DEFAULT_GRAVITY)) as f32;
        let wind = property("GlobalWind")
            .and_then(|v| v.as_vector3())
            .map_or(Vec3::ZERO, |w| Vec3::new(w.x, w.y, w.z));
        // The update as long as it was: the cloth's step takes at most
        // `LONGEST_STEP` of it and carries the rest with the body.
        let dt = (dt as f32).max(0.0);
        // Under-layers first, so a garment is kept outside their cloth as
        // it is this update.
        let mut worn = worn;
        worn.sort_by(|a, b| {
            (a.on.to_bits(), a.order.unwrap_or(f32::MIN))
                .partial_cmp(&(b.on.to_bits(), b.order.unwrap_or(f32::MIN)))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut layers: HashMap<InstanceId, Vec<(f32, crate::garment_layers::Under)>> =
            HashMap::new();
        for worn in worn {
            let sim = match self.sims.get_mut(&worn.garment) {
                Some(sim)
                    if sim.model_key == worn.model.key()
                        && sim.looseness == worn.settings.looseness
                        && sim.shape == worn.shape =>
                {
                    sim
                }
                _ => {
                    let Some(sim) = Sim::new(&worn) else {
                        self.sims.remove(&worn.garment);
                        world.set_soft_shape(worn.garment, None);
                        continue;
                    };
                    self.sims.entry(worn.garment).insert_entry(sim).into_mut()
                }
            };
            sim.tie(&worn);
            let mut floor = SkinFloor::default();
            let mut targets = sim.targets_on_skin(&worn, Some(&mut floor));
            if targets.len() != sim.x.len() {
                continue;
            }
            let folding = worn.settings.folds > 0.0;
            if folding {
                sim.fold(&mut targets, &worn, dt.min(LONGEST_STEP));
            }
            // Last, so neither the skinning nor a fold leaves the cloth
            // turned inside out.
            sim.untangle(&mut targets, &worn);
            // Neither a fold nor the smoothing takes the cloth into the
            // skin, and nor does the cloth's own swing.
            floor.keep_off(&mut targets, None);
            let wind = if worn.settings.wind_affected {
                wind
            } else {
                Vec3::ZERO
            };
            // One g at the default gravity, on a body of its height.
            let falls = gravity / DEFAULT_GRAVITY * ONE_G * sim.scale;
            sim.step(&targets, &worn, Vec3::new(0.0, -falls, 0.0), wind, dt);
            floor.keep_off(&mut sim.x, Some(&mut sim.previous));
            if !folding && !sim.radius.iter().any(|&r| r > 0.0) {
                world.set_soft_shape(worn.garment, None);
                continue;
            }
            if let Some(order) = worn.order {
                let worn_on = layers.entry(worn.on).or_default();
                let unders: Vec<&crate::garment_layers::Under> = worn_on
                    .iter()
                    .filter(|(under, _)| *under < order)
                    .map(|(_, under)| under)
                    .collect();
                if unders.is_empty() {
                    sim.over = None;
                } else {
                    if !sim.over.as_ref().is_some_and(|over| over.matches(&unders)) {
                        sim.over =
                            Some(crate::garment_layers::Over::new(&sim.x, &unders, sim.scale));
                    }
                    if let Some(over) = &sim.over {
                        over.keep_out(&mut sim.x, &mut sim.previous, &unders, sim.scale);
                    }
                }
                worn_on.push((
                    order,
                    crate::garment_layers::Under {
                        key: worn.garment.to_bits(),
                        points: sim.x.clone(),
                        triangles: Arc::clone(&sim.triangles),
                    },
                ));
            }
            let points: Vec<Vector3> = sim
                .particle_of
                .iter()
                .map(|&p| {
                    let at = sim.x[p as usize];
                    Vector3::new(at.x, at.y, at.z)
                })
                .collect();
            world.set_soft_shape(
                worn.garment,
                Some(Arc::new(SoftShape {
                    points,
                    version: VERSIONS.fetch_add(1, Ordering::Relaxed),
                    columns: 0,
                })),
            );
        }
    }

    #[cfg(test)]
    pub(crate) fn sim(&self, garment: InstanceId) -> Option<&Sim> {
        self.sims.get(&garment)
    }
}

/// How near the skin each tied particle of a garment may come in one
/// update: no nearer its skin than [`FLOOR_GAP`], or than its target was
/// before it folded if that was nearer (a garment whose own file lies
/// that close, or inside, is left as it was). The folds push cloth out
/// along the garment's own normals, and where the body squeezes it, under
/// an arm swung in a stride, those point along the skin or into it: with
/// the smoothing after them they took the cloth of a T-shirt's sleeve up
/// to 8 mm into the upper arm, and the arm showed through it in specks
/// (2026-12-29, the tucked T-shirt on the average man).
#[derive(Default)]
pub(crate) struct SkinFloor {
    /// Each tied particle, its place on the skin, the skin's way out
    /// there, and the least it may lie off it, along that way.
    under: Vec<(u32, Vec3, Vec3, f32)>,
    /// The guarded particles ([`Guard`]), and each watched skin corner's
    /// place and way out as posed now.
    guards: Arc<[Guard]>,
    spots: Vec<Vec3>,
    outs: Vec<Vec3>,
    /// How near a guard's skin a particle may come, and how far behind it
    /// one is past it rather than through it.
    gap: f32,
    depth: f32,
    /// How near a particle a guard's corner must be to keep it off.
    near: f32,
    /// How far from its place on the skin, along the skin, a particle may
    /// be and still be kept off it: farther, the skin there may curve
    /// away from that place's plane.
    reach: f32,
}

impl SkinFloor {
    /// Each particle of `under` (with its place on the skin and the way
    /// out there) kept no nearer that place than it lies at `targets`, or
    /// than [`FLOOR_GAP`] for a body `scale` times [`BODY_HEIGHT`] tall.
    pub(crate) fn set(&mut self, targets: &[Vec3], under: &[(u32, Vec3, Vec3)], scale: f32) {
        let gap = FLOOR_GAP * scale;
        self.reach = FLOOR_REACH * scale;
        self.under = under
            .iter()
            .filter_map(|&(particle, on, out)| {
                let target = *targets.get(particle as usize)?;
                let height = (target - on).dot(out);
                Some((particle, on, out, height.min(gap)))
            })
            .collect();
    }

    /// Each particle of `guards` kept [`GUARD_GAP`] off the nearest of its
    /// skin's corners, at `spots`, unless it is past it ([`GUARD_DEPTH`]).
    pub(crate) fn guard(&mut self, guards: &Arc<[Guard]>, spots: Vec<(Vec3, Vec3)>, scale: f32) {
        self.guards = Arc::clone(guards);
        (self.spots, self.outs) = spots.into_iter().unzip();
        self.gap = GUARD_GAP * scale;
        self.depth = GUARD_DEPTH * scale;
        self.near = GUARD_NEAR * scale;
    }

    /// Moves each of `points` that lies nearer the skin than it may out to
    /// that height, and `previous` with it, so the move adds no speed.
    pub(crate) fn keep_off(&self, points: &mut [Vec3], mut previous: Option<&mut Vec<Vec3>>) {
        let mut lift = |points: &mut [Vec3], particle: u32, by: Vec3| {
            points[particle as usize] += by;
            if let Some(previous) = previous
                .as_deref_mut()
                .and_then(|p| p.get_mut(particle as usize))
            {
                *previous += by;
            }
        };
        for &(particle, on, out, least) in &self.under {
            let Some(&point) = points.get(particle as usize) else {
                continue;
            };
            let off = point - on;
            let height = off.dot(out);
            if height >= least || (off - out * height).length() > self.reach {
                continue;
            }
            lift(points, particle, out * (least - height));
        }
        let near = self.near * self.near;
        for guard in self.guards.iter() {
            let Some(&point) = points.get(guard.particle as usize) else {
                continue;
            };
            // The nearest of its corners, in a plain loop: with iterator
            // adapters this was most of what the guards cost.
            let (mut best, mut nearest) = (near, usize::MAX);
            for &k in &guard.near {
                let d = self.spots[k as usize].distance_squared(point);
                if d < best {
                    best = d;
                    nearest = k as usize;
                }
            }
            let Some(&out) = self.outs.get(nearest) else {
                continue;
            };
            let height = (point - self.spots[nearest]).dot(out);
            if out == Vec3::ZERO || height >= self.gap || height < -self.depth {
                continue;
            }
            lift(points, guard.particle, out * (self.gap - height));
        }
    }
}

/// One garment's particles.
pub(crate) struct Sim {
    model_key: u64,
    looseness: f32,
    /// The body sliders it was measured on ([`Worn::shape`]): moved (a
    /// slider in Character Studio), it starts again.
    shape: Option<BodyShape>,
    /// Each corner's particle: the corners of each primitive in turn.
    particle_of: Vec<u32>,
    /// Each particle's first corner, as (primitive, corner).
    corner_of: Vec<(usize, usize)>,
    /// Particles joined by a triangle's side, one of them free to swing.
    edges: Vec<[u32; 2]>,
    /// Every pair of particles joined by a triangle's side.
    sides: Vec<[u32; 2]>,
    /// The garment's triangles that face with their normals at rest, by
    /// particle.
    triangles: Arc<[[u32; 3]]>,
    /// Its corners bound to the cloth of the garments worn under it
    /// ([`crate::garment_layers`]), once it has any.
    over: Option<crate::garment_layers::Over>,
    /// Each particle's neighbours along [`sides`](Self::sides).
    around: Vec<Vec<u32>>,
    /// How it folds, once worked out (`None` without a skeleton).
    pub(crate) folds: Option<Folds>,
    /// Seconds since the folds' rest shape was measured.
    measured: f32,
    /// The particles free to swing (radius above 0).
    free: Vec<u32>,
    pub(crate) x: Vec<Vec3>,
    previous: Vec<Vec3>,
    /// How far each particle may swing from its target.
    pub(crate) radius: Vec<f32>,
    /// How many times [`BODY_HEIGHT`] tall its body is.
    scale: f32,
    /// Where the body put each particle last update.
    last: Vec<Vec3>,
    /// Its corners that lie on the body, tied to the body's skin, once
    /// worked out (the first update it's near enough the viewer:
    /// `tie_tried`).
    tied: Option<Tied>,
    tie_tried: bool,
}

impl Sim {
    /// The garment `worn` as particles at its targets, or `None` if it has
    /// no corners or no body to hang off.
    pub(crate) fn new(worn: &Worn) -> Option<Self> {
        if worn.body.is_empty() {
            return None;
        }
        let mut particles: HashMap<[u32; 3], u32> = HashMap::new();
        let mut particle_of = Vec::new();
        let mut corner_of = Vec::new();
        let mut edges = HashSet::new();
        let mut triangles = Vec::new();
        let mut first_corner = 0;
        for (index, primitive) in worn.model.primitives.iter().enumerate() {
            for (corner, position) in primitive.positions.iter().enumerate() {
                let key = position.map(f32::to_bits);
                let particle = *particles.entry(key).or_insert_with(|| {
                    corner_of.push((index, corner));
                    corner_of.len() as u32 - 1
                });
                particle_of.push(particle);
            }
            for triangle in primitive.indices.chunks_exact(3) {
                let ends = [0, 1, 2].map(|k| particle_of[first_corner + triangle[k] as usize]);
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    let (pa, pb) = (ends[a], ends[b]);
                    if pa != pb {
                        edges.insert([pa.min(pb), pa.max(pb)]);
                    }
                }
                // Only those facing with their normals at rest: a few
                // turn against them by design (a hem or collar folded
                // back), and are left as they are.
                let [a, b, c] = [0, 1, 2].map(|k| {
                    let corner = triangle[k] as usize;
                    let at = primitive.positions.get(corner).copied().unwrap_or_default();
                    let normal = primitive.normals.get(corner).copied().unwrap_or_default();
                    (Vec3::from_array(at), Vec3::from_array(normal))
                });
                let facing = (b.0 - a.0).cross(c.0 - a.0);
                if facing.dot(a.1 + b.1 + c.1) > 0.0 {
                    triangles.push(ends);
                }
            }
            first_corner = particle_of.len();
        }
        if corner_of.is_empty() {
            return None;
        }
        let mut edges: Vec<[u32; 2]> = edges.into_iter().collect();
        edges.sort_unstable();
        let mut around = vec![Vec::new(); corner_of.len()];
        for &[a, b] in &edges {
            around[a as usize].push(b);
            around[b as usize].push(a);
        }
        let mut sim = Self {
            model_key: worn.model.key(),
            looseness: worn.settings.looseness,
            shape: worn.shape,
            particle_of,
            corner_of,
            sides: edges.clone(),
            triangles: triangles.into(),
            over: None,
            around,
            folds: None,
            measured: 0.0,
            edges,
            free: Vec::new(),
            x: Vec::new(),
            previous: Vec::new(),
            radius: Vec::new(),
            scale: 1.0,
            last: Vec::new(),
            tied: None,
            tie_tried: false,
        };
        let targets = sim.targets(worn);
        // How far each corner hangs off the skin, where the skin is near;
        // else off the capsules.
        let scale = body_scale(&worn.body);
        let skin = worn.skin.as_ref().map(|skin| skin.gaps(&targets, scale));
        sim.radius = targets
            .iter()
            .enumerate()
            .map(|(i, &at)| {
                let capsules = gap(at, &worn.body);
                let gap = skin.as_ref().map_or(capsules, |skin| skin[i].min(capsules));
                swing_for(gap / scale, worn.settings.looseness) * scale
            })
            .collect();
        sim.scale = scale;

        let targets = sim.targets(worn);
        // Only edges with a free end move anything.
        sim.edges
            .retain(|&[a, b]| sim.radius[a as usize] > 0.0 || sim.radius[b as usize] > 0.0);
        sim.free = (0..targets.len() as u32)
            .filter(|&i| sim.radius[i as usize] > 0.0)
            .collect();
        sim.x = targets.clone();
        sim.previous = targets.clone();
        sim.last = targets;
        sim.folds = Folds::new(&sim, worn);
        sim.tie(worn);
        Some(sim)
    }

    /// Ties the garment to the skin ([`Tied`]) the first time it's near
    /// enough the viewer to be.
    pub(crate) fn tie(&mut self, worn: &Worn) {
        if self.tie_tried || worn.tie <= 0.0 {
            return;
        }
        self.tie_tried = true;
        self.tied = worn.skin.as_ref().and_then(|skin| {
            Tied::new(
                skin,
                worn,
                &self.corner_of,
                &self.sides,
                self.scale,
                GUARD_REACH,
            )
        });
    }

    /// Each corner's particle (the corners of each primitive in turn).
    #[cfg(test)]
    pub(crate) fn particle_of(&self) -> &[u32] {
        &self.particle_of
    }

    /// Its cloth as the garments worn over it see it.
    #[cfg(test)]
    pub(crate) fn layer(&self) -> crate::garment_layers::Under {
        crate::garment_layers::Under {
            key: 0,
            points: self.x.clone(),
            triangles: Arc::clone(&self.triangles),
        }
    }

    /// How many of its corners are kept outside the garments under it.
    #[cfg(test)]
    pub(crate) fn kept_out(&self) -> usize {
        self.over
            .as_ref()
            .map_or(0, crate::garment_layers::Over::bound)
    }

    /// Leaves the garment untied from the skin (to time it without).
    #[cfg(test)]
    pub(crate) fn untie(&mut self) {
        self.tied = None;
        self.tie_tried = true;
    }

    /// Ties the garment to the skin as [`tie`](Self::tie) does, but with no
    /// [`Guard`] (to time and compare it without).
    #[cfg(test)]
    pub(crate) fn tie_unguarded(&mut self, worn: &Worn) {
        self.tie_tried = true;
        self.tied = worn
            .skin
            .as_ref()
            .and_then(|skin| Tied::new(skin, worn, &self.corner_of, &self.sides, self.scale, 0.0));
    }

    /// How many of its tied corners have a [`Guard`], how many skin corners
    /// they watch, and how many skin corners the ties pose in all.
    #[cfg(test)]
    pub(crate) fn guarded(&self) -> [usize; 3] {
        self.tied.as_ref().map_or([0; 3], |tied| {
            [tied.guards.len(), tied.watched.len(), tied.corners.len()]
        })
    }

    /// One update as [`GarmentCloth::step`] makes it, for a garment worn
    /// alone: its targets, folds, untangling, the skin floor before and
    /// after the cloth's step.
    #[cfg(test)]
    pub(crate) fn update(&mut self, worn: &Worn, gravity: Vec3, dt: f32) {
        self.tie(worn);
        let mut floor = SkinFloor::default();
        let mut targets = self.targets_on_skin(worn, Some(&mut floor));
        if worn.settings.folds > 0.0 {
            self.fold(&mut targets, worn, dt.min(LONGEST_STEP));
        }
        self.untangle(&mut targets, worn);
        floor.keep_off(&mut targets, None);
        self.step(&targets, worn, gravity, Vec3::ZERO, dt);
        floor.keep_off(&mut self.x, Some(&mut self.previous));
    }

    /// Every pair of particles joined by a triangle's side.
    #[cfg(test)]
    pub(crate) fn side_pairs(&self) -> &[[u32; 2]] {
        &self.sides
    }

    /// Moves `targets` out into the folds the body's squeezing makes this
    /// update, measuring the rest shape again (every [`REMEASURE`]
    /// seconds at most) when the garment's own shapes have changed.
    pub(crate) fn fold(&mut self, targets: &mut [Vec3], worn: &Worn, dt: f32) {
        self.measured += dt;
        let stale = self.folds.as_ref().is_some_and(|folds| {
            folds
                .weights
                .iter()
                .zip(worn.posed.morph_weights())
                .any(|(was, now)| (was - now).abs() > 0.02)
        });
        if stale && self.measured >= REMEASURE {
            self.folds = Folds::new(self, worn);
            self.measured = 0.0;
        }
        let Some(folds) = &mut self.folds else {
            return;
        };
        folds.measure(targets, worn.settings.folds);
        let posed: Vec<_> = (0..worn.model.primitives.len())
            .map(|index| worn.posed.primitive(&worn.model, index, 0))
            .collect();
        for (particle, target) in targets.iter_mut().enumerate() {
            let depth = folds.depth[particle];
            if depth <= 0.0 {
                continue;
            }
            let (index, corner) = self.corner_of[particle];
            let Some(normal) = posed[index].normals.get(corner) else {
                continue;
            };
            let out = worn
                .place
                .transform_vector3(Vec3::from_array(*normal))
                .normalize_or_zero();
            *target += out * (depth * (1.0 + folds.phase[particle].sin()));
        }
    }

    /// Smooths the corners of each triangle of `targets` turned inside
    /// out (facing against its corners' normals as skinned) toward their
    /// neighbours, a few times. Where the body squeezes cloth, under a
    /// lowered arm or between the legs, the garment's skinning and its
    /// folds crossed triangles over each other: drawn, they made a
    /// sawtooth edge (Paul, 2026-12-25, on the shirt under the arm in a
    /// landing).
    pub(crate) fn untangle(&self, targets: &mut [Vec3], worn: &Worn) {
        let count = targets.len().min(self.around.len());
        let posed: Vec<_> = (0..worn.model.primitives.len())
            .map(|index| worn.posed.primitive(&worn.model, index, 0))
            .collect();
        let outs: Vec<Vec3> = self
            .corner_of
            .iter()
            .map(|&(index, corner)| {
                posed[index]
                    .normals
                    .get(corner)
                    .map_or(Vec3::ZERO, |normal| {
                        worn.place.transform_vector3(Vec3::from_array(*normal))
                    })
            })
            .collect();
        let mut crossed = vec![false; count];
        let mut list = Vec::new();
        let mut moved = Vec::new();
        for _ in 0..UNTANGLE_ROUNDS {
            crossed.fill(false);
            for triangle in self.triangles.iter() {
                let [a, b, c] = triangle.map(|end| end as usize);
                if a >= count || b >= count || c >= count {
                    continue;
                }
                let facing = (targets[b] - targets[a]).cross(targets[c] - targets[a]);
                if facing.dot(outs[a] + outs[b] + outs[c]) < 0.0 {
                    crossed[a] = true;
                    crossed[b] = true;
                    crossed[c] = true;
                }
            }
            list.clear();
            list.extend((0..count).filter(|&i| crossed[i] && !self.around[i].is_empty()));
            if list.is_empty() {
                break;
            }
            moved.clear();
            moved.extend(list.iter().map(|&i| {
                let around = &self.around[i];
                let mean =
                    around.iter().map(|&n| targets[n as usize]).sum::<Vec3>() / around.len() as f32;
                targets[i].lerp(mean, 0.5)
            }));
            for (&i, &to) in list.iter().zip(&moved) {
                targets[i] = to;
            }
        }
    }

    /// Where the body puts each particle this update, in the world: where
    /// the garment's own skinning puts it, or, for a corner lying on the
    /// body, on the body's skin as it moves ([`Tied`]).
    pub(crate) fn targets(&self, worn: &Worn) -> Vec<Vec3> {
        self.targets_on_skin(worn, None)
    }

    /// [`targets`](Self::targets), and, given `floor`, how near the skin
    /// each tied particle may come this update ([`SkinFloor`]).
    fn targets_on_skin(&self, worn: &Worn, floor: Option<&mut SkinFloor>) -> Vec<Vec3> {
        let mut targets = self.skinned(worn);
        let (mut under, mut spots) = (Vec::new(), Vec::new());
        if let (Some(tied), Some(skin)) = (&self.tied, &worn.skin)
            && worn.tie > 0.0
        {
            let reach = self.folds.as_ref().map(|folds| &folds.reach[..]);
            let lean = tied.own_lean(worn, &self.particle_of, targets.len());
            (under, spots) = tied.place(skin, &mut targets, &self.sides, reach, worn.tie, &lean);
        }
        if let Some(floor) = floor {
            floor.set(&targets, &under, self.scale);
            if let Some(tied) = &self.tied {
                floor.guard(&tied.guards, spots, self.scale);
            }
        }
        targets
    }

    /// Where the garment's own skinning puts each particle this update.
    pub(crate) fn skinned(&self, worn: &Worn) -> Vec<Vec3> {
        let posed: Vec<_> = (0..worn.model.primitives.len())
            .map(|index| worn.posed.primitive(&worn.model, index, 0))
            .collect();
        self.corner_of
            .iter()
            .map(|&(index, corner)| {
                let at = posed[index]
                    .positions
                    .get(corner)
                    .or_else(|| worn.model.primitives[index].positions.get(corner))
                    .copied()
                    .unwrap_or_default();
                worn.place.transform_point3(Vec3::from_array(at))
            })
            .collect()
    }

    /// One update `dt` long toward `targets`.
    pub(crate) fn step(
        &mut self,
        targets: &[Vec3],
        worn: &Worn,
        gravity: Vec3,
        wind: Vec3,
        dt: f32,
    ) {
        let jumped = self
            .x
            .iter()
            .zip(targets)
            .zip(&self.radius)
            .any(|((x, t), r)| (*x - *t).length() > r + JUMP);
        if jumped || self.last.len() != targets.len() {
            self.x.copy_from_slice(targets);
            self.previous.copy_from_slice(targets);
            self.last = targets.to_vec();
            return;
        }
        // Where no time passed (a pose set while paused, a scrubbed
        // timeline), the body moved the cloth farther than a step can
        // follow (a short teleport, a cut to another pose) or the update
        // was longer than a step: the cloth goes along with the body as
        // it lies on it, keeping its swing, and settles from there. Left
        // where it was it stretched back to its old place in spikes.
        let moved = targets
            .iter()
            .zip(&self.last)
            .map(|(now, was)| now.distance_squared(*was))
            .fold(0.0, f32::max)
            .sqrt();
        if dt <= 0.0 || dt > LONGEST_STEP || moved > CARRY * self.scale {
            for ((x, previous), (now, was)) in self
                .x
                .iter_mut()
                .zip(&mut self.previous)
                .zip(targets.iter().zip(&self.last))
            {
                *x += *now - *was;
                *previous += *now - *was;
            }
        }
        self.last = targets.to_vec();
        if dt <= 0.0 {
            return;
        }
        let dt = dt.min(LONGEST_STEP);
        let settings = worn.settings;
        let keep = (1.0 - settings.damping * MOST_DAMPING * dt).clamp(0.0, 1.0);
        for (((x, previous), &target), &radius) in self
            .x
            .iter_mut()
            .zip(&mut self.previous)
            .zip(targets)
            .zip(&self.radius)
        {
            if radius <= 0.0 {
                *previous = target;
                *x = target;
                continue;
            }
            let velocity = (*x - *previous) * keep;
            let pull = (wind - velocity / dt) * (WIND_PULL * dt);
            *previous = *x;
            *x += velocity + pull * dt + gravity * (dt * dt);
        }
        let share = 0.2 + 0.8 * settings.stiffness;
        // Each edge as long as the body has it now.
        let rests: Vec<f32> = self
            .edges
            .iter()
            .map(|&[a, b]| targets[a as usize].distance(targets[b as usize]))
            .collect();
        for round in 0..ROUNDS {
            for (&[a, b], &rest) in self.edges.iter().zip(&rests) {
                let (a, b) = (a as usize, b as usize);
                let (free_a, free_b) = (self.radius[a] > 0.0, self.radius[b] > 0.0);
                let between = self.x[b] - self.x[a];
                let length = between.length();
                if length < 1e-6 {
                    continue;
                }
                let fix = between * ((length - rest) / length * share);
                match (free_a, free_b) {
                    (true, true) => {
                        self.x[a] += fix * 0.5;
                        self.x[b] -= fix * 0.5;
                    }
                    (true, false) => self.x[a] += fix,
                    _ => self.x[b] -= fix,
                }
            }
            for &i in &self.free {
                let i = i as usize;
                let radius = self.radius[i];
                let off = self.x[i] - targets[i];
                let far = off.length();
                if far > radius {
                    self.x[i] = targets[i] + off * (radius / far);
                }
                // Out of the body once the cloth has moved this update.
                if round + 1 < ROUNDS {
                    continue;
                }
                for capsule in &worn.body {
                    let skin = capsule.radius + MARGIN * self.scale;
                    let centre = closest(capsule, self.x[i]);
                    let out = self.x[i] - centre;
                    let gap = out.length();
                    // Only if the body itself keeps the corner outside.
                    if gap < skin
                        && (targets[i] - closest(capsule, targets[i])).length() >= skin * 0.9
                    {
                        let way = out.try_normalize().unwrap_or(targets[i] - centre);
                        self.x[i] = centre + way.normalize_or(Vec3::Y) * skin;
                    }
                }
                // Still within its swing: a capsule never throws a corner
                // farther from where the body has it.
                let off = self.x[i] - targets[i];
                let far = off.length();
                if far > radius {
                    self.x[i] = targets[i] + off * (radius / far);
                }
            }
        }
    }
}

/// How a garment folds where the body squeezes it ([`Sim::fold`]): its
/// rest shape and where its ridges run, worked out from the garment at
/// rest in its rig's rest pose, leaning toward the shapes it wears now.
pub(crate) struct Folds {
    /// The shape weights the rest shape was measured with.
    weights: Vec<f32>,
    /// Each particle's place along its ridges' wave, in radians: it runs
    /// along the skeleton, so ridges go across the limb, with a wobble so
    /// they don't make perfect rings.
    phase: Vec<f32>,
    /// Each particle's joint that moves it most (counted from 0 for this
    /// garment): squeezing is measured
    /// against the rest of that joint's cloth, so a limb made longer or
    /// shorter by the character's shape isn't taken for squeezed.
    joint: Vec<u16>,
    /// Each of those joints' ratios this update (kept to save
    /// allocating).
    ratios: Vec<Vec<f32>>,
    /// Each side's particles, length at rest, and how much it lies along
    /// the limb at each end (0 across it, 1 along it).
    sides: Vec<Side>,
    /// The wave's length.
    wave: f32,
    /// The deepest a fold goes ([`MOST_FOLD`] for the body's height).
    most: f32,
    /// How much of its fold each particle takes: less near an open edge
    /// ([`FOLD_EDGE`]).
    reach: Vec<f32>,
    /// How far each particle was pushed out by the last update's folds,
    /// halfway up a ridge.
    pub(crate) depth: Vec<f32>,
}

struct Side {
    ends: [u32; 2],
    rest: f32,
    along: [f32; 2],
}

impl Folds {
    /// `sim`'s folds, or `None` if its model has no skeleton.
    fn new(sim: &Sim, worn: &Worn) -> Option<Self> {
        let model = &worn.model;
        let rig = model.rig.as_ref()?;
        let mut rest = shaped_rest(model, worn.shape).unwrap_or_else(|| model.rest_posed());
        rest.set_morph_weights(worn.posed.morph_weights());
        let place = worn.place;
        let at: Vec<Vec3> = sim
            .corner_of
            .iter()
            .map(|&(index, corner)| {
                let at = rest
                    .primitive(model, index, 0)
                    .positions
                    .get(corner)
                    .copied()
                    .unwrap_or_default();
                place.transform_point3(Vec3::from_array(at))
            })
            .collect();
        let limbs = Limbs::of(rest.bones(), place);
        let mut lengths: Vec<f32> = sim
            .sides
            .iter()
            .map(|&[a, b]| at[a as usize].distance(at[b as usize]))
            .collect();
        let height = body_height(&worn.body);
        let wave = if lengths.is_empty() {
            1.0
        } else {
            let middle = lengths.len() / 2;
            let (_, median, _) = lengths.select_nth_unstable_by(middle, f32::total_cmp);
            (*median * WAVE_EDGES).max(height * WAVE_OF_HEIGHT)
        };
        let mut phase = Vec::with_capacity(at.len());
        let mut joint = Vec::with_capacity(at.len());
        let mut along_limb = Vec::with_capacity(at.len());
        for (particle, &(index, corner)) in sim.corner_of.iter().enumerate() {
            let primitive = &model.primitives[index];
            let joints = primitive.joints.get(corner).copied().unwrap_or_default();
            let weights = primitive.weights.get(corner).copied().unwrap_or_default();
            let point = at[particle];
            let (mut way, mut run, mut round, mut total) = (Vec3::ZERO, 0.0, 0.0, 0.0);
            let mut most = (0u16, 0.0);
            for (&j, &weight) in joints.iter().zip(&weights) {
                let Some(bone) = rig.joints.get(usize::from(j)).map(|joint| joint.bone) else {
                    continue;
                };
                if weight <= 0.0 || bone >= limbs.axis.len() {
                    continue;
                }
                let from = point - limbs.head[bone];
                way += limbs.axis[bone] * weight;
                run += (limbs.run[bone] + from.dot(limbs.axis[bone])) * weight;
                round += from.dot(limbs.side[bone]) * weight;
                total += weight;
                if weight > most.1 {
                    most = (j, weight);
                }
            }
            let (way, run, round) = if total > 1e-6 {
                (way.normalize_or(Vec3::Y), run / total, round / total)
            } else {
                (Vec3::Y, point.y, point.x)
            };
            let tau = std::f32::consts::TAU;
            phase.push(tau * run / wave + 0.8 * (tau * round / (2.5 * wave)).sin());
            joint.push(most.0);
            along_limb.push(way);
        }
        let sides = sim
            .sides
            .iter()
            .filter_map(|&[a, b]| {
                let (pa, pb) = (at[a as usize], at[b as usize]);
                let rest = pa.distance(pb);
                (rest > 1e-6).then(|| {
                    let dir = (pb - pa) / rest;
                    let along = [a, b].map(|end| dir.dot(along_limb[end as usize]).powi(2));
                    Side {
                        ends: [a, b],
                        rest,
                        along,
                    }
                })
            })
            .collect();
        // Folds fade out toward an open edge: a collar, a cuff or a
        // waistband lies on the body, and a fold pushed it off (a collar
        // stood off the neck with skin showing behind it).
        let mut uses: HashMap<[u32; 2], u32> = HashMap::new();
        let mut first = 0;
        for primitive in &model.primitives {
            for triangle in primitive.indices.chunks_exact(3) {
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    let pa = sim.particle_of[first + triangle[a] as usize];
                    let pb = sim.particle_of[first + triangle[b] as usize];
                    if pa != pb {
                        *uses.entry([pa.min(pb), pa.max(pb)]).or_default() += 1;
                    }
                }
            }
            first += primitive.positions.len();
        }
        let edge: Vec<Vec3> = uses
            .iter()
            .filter(|(_, count)| **count == 1)
            .flat_map(|(ends, _)| ends.map(|end| at[end as usize]))
            .collect();
        let fade = FOLD_EDGE * body_scale(&worn.body);
        let reach = at
            .iter()
            .map(|point| {
                let near = edge
                    .iter()
                    .map(|e| e.distance_squared(*point))
                    .fold(f32::INFINITY, f32::min)
                    .sqrt();
                let t = (near / fade).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            })
            .collect();
        // The joints counted from 0, in the order they're met.
        let mut number: HashMap<u16, u16> = HashMap::new();
        for joint in &mut joint {
            let next = number.len() as u16;
            *joint = *number.entry(*joint).or_insert(next);
        }
        Some(Self {
            weights: worn.posed.morph_weights().to_vec(),
            phase,
            joint,
            ratios: vec![Vec::new(); number.len()],
            sides,
            wave,
            most: MOST_FOLD * body_scale(&worn.body),
            reach,
            depth: vec![0.0; at.len()],
        })
    }

    /// Works out [`depth`](Self::depth) for the particles at `targets`,
    /// `strength` (`Folds`) of the full depth.
    fn measure(&mut self, targets: &[Vec3], strength: f32) {
        let count = targets.len().min(self.depth.len());
        // How long each particle's sides are now, for their rest, along
        // its limb.
        let mut weight = vec![0.0f32; count];
        let mut sum = vec![0.0f32; count];
        for side in &self.sides {
            let [a, b] = side.ends.map(|end| end as usize);
            if a >= count || b >= count {
                continue;
            }
            let ratio = targets[a].distance(targets[b]) / side.rest;
            for (end, along) in [(a, side.along[0]), (b, side.along[1])] {
                weight[end] += along;
                sum[end] += along * ratio;
            }
        }
        let ratio: Vec<Option<f32>> = (0..count)
            .map(|i| (weight[i] > 1e-3).then(|| sum[i] / weight[i]))
            .collect();
        // Against the middle of the joint's own cloth.
        for ratios in &mut self.ratios {
            ratios.clear();
        }
        for (i, ratio) in ratio.iter().enumerate() {
            if let Some(ratio) = ratio {
                self.ratios[usize::from(self.joint[i])].push(*ratio);
            }
        }
        let middle: Vec<f32> = self
            .ratios
            .iter_mut()
            .map(|ratios| {
                if ratios.is_empty() {
                    return 0.0;
                }
                let half = ratios.len() / 2;
                *ratios.select_nth_unstable_by(half, f32::total_cmp).1
            })
            .collect();
        let mut squeeze: Vec<f32> = (0..count)
            .map(
                |i| match (ratio[i], middle.get(usize::from(self.joint[i]))) {
                    (Some(ratio), Some(&middle)) if middle > 1e-6 => {
                        (1.0 - ratio / middle).clamp(0.0, MOST_SQUEEZE)
                    }
                    _ => 0.0,
                },
            )
            .collect();
        // Smoothed over neighbours, so a fold fades out.
        for _ in 0..SMOOTHING {
            let mut total = squeeze.clone();
            let mut neighbours = vec![1.0f32; count];
            for side in &self.sides {
                let [a, b] = side.ends.map(|end| end as usize);
                if a >= count || b >= count {
                    continue;
                }
                total[a] += squeeze[b];
                total[b] += squeeze[a];
                neighbours[a] += 1.0;
                neighbours[b] += 1.0;
            }
            for i in 0..count {
                squeeze[i] = total[i] / neighbours[i];
            }
        }
        // A wave `wave` long and `depth` high is longer than flat cloth by
        // about (pi depth / wave)^2 of it: as deep as takes up the squeeze.
        let full = self.wave / std::f32::consts::PI;
        for ((depth, squeeze), reach) in self.depth.iter_mut().zip(&squeeze).zip(&self.reach) {
            *depth = strength * (full * squeeze.sqrt()).min(self.most) * reach;
        }
    }
}

/// Each bone of a rest pose, in the world: where it starts, the way its
/// limb runs (toward the child that carries on its parent's way and most
/// of the skeleton), how far along the skeleton from its root it starts,
/// and a way across the limb.
struct Limbs {
    head: Vec<Vec3>,
    axis: Vec<Vec3>,
    run: Vec<f32>,
    side: Vec<Vec3>,
}

impl Limbs {
    fn of(bones: &[axcenity_assets::PosedBone], place: Mat4) -> Self {
        let head: Vec<Vec3> = bones
            .iter()
            .map(|bone| place.transform_point3(bone.position))
            .collect();
        let count = bones.len();
        let mut below = vec![1usize; count];
        for (index, bone) in bones.iter().enumerate().rev() {
            if let Some(parent) = bone.parent.filter(|&parent| parent < index) {
                below[parent] += below[index];
            }
        }
        let mut children = vec![Vec::new(); count];
        for (index, bone) in bones.iter().enumerate() {
            if let Some(parent) = bone.parent.filter(|&parent| parent < index) {
                children[parent].push(index);
            }
        }
        let from_parent = |index: usize| {
            bones[index]
                .parent
                .filter(|&parent| parent < index)
                .and_then(|parent| (head[index] - head[parent]).try_normalize())
        };
        let axis: Vec<Vec3> = (0..count)
            .map(|index| {
                let way = |child: usize| (head[child] - head[index]).try_normalize();
                let incoming = from_parent(index);
                let carrying_on: Vec<usize> = children[index]
                    .iter()
                    .copied()
                    .filter(|&child| {
                        incoming.is_none_or(|incoming| {
                            way(child).is_some_and(|w| w.dot(incoming) > 0.5)
                        })
                    })
                    .collect();
                let pick = if carrying_on.is_empty() {
                    &children[index]
                } else {
                    &carrying_on
                };
                pick.iter()
                    .copied()
                    .filter(|&child| way(child).is_some())
                    .max_by_key(|&child| below[child])
                    .and_then(way)
                    .or(incoming)
                    .unwrap_or(Vec3::Y)
            })
            .collect();
        let mut run = vec![0.0f32; count];
        for (index, bone) in bones.iter().enumerate() {
            if let Some(parent) = bone.parent.filter(|&parent| parent < index) {
                run[index] = run[parent] + head[index].distance(head[parent]);
            }
        }
        let side = axis
            .iter()
            .map(|axis| {
                let other = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
                axis.cross(other).normalize_or(Vec3::Z)
            })
            .collect();
        Self {
            head,
            axis,
            run,
            side,
        }
    }
}

/// How tall the body made of `capsules` is.
/// How many times [`BODY_HEIGHT`] tall the body made of `capsules` is (1
/// without capsules).
fn body_scale(capsules: &[Capsule]) -> f32 {
    let height = body_height(capsules);
    if height > 1e-3 {
        height / BODY_HEIGHT
    } else {
        1.0
    }
}

fn body_height(capsules: &[Capsule]) -> f32 {
    let (low, high) = capsules
        .iter()
        .flat_map(|capsule| {
            [
                capsule.a.y - capsule.radius,
                capsule.b.y - capsule.radius,
                capsule.a.y + capsule.radius,
                capsule.b.y + capsule.radius,
            ]
        })
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), y| {
            (low.min(y), high.max(y))
        });
    if high > low { high - low } else { 0.0 }
}

/// How far a corner at `at` may swing: by how far it hangs off `body`.
#[cfg(test)]
pub(crate) fn swing(at: Vec3, body: &[Capsule], looseness: f32) -> f32 {
    swing_for(gap(at, body), looseness)
}

/// How far a corner at `at` is off the skin of the nearest of `body`'s
/// capsules (inf for none).
fn gap(at: Vec3, body: &[Capsule]) -> f32 {
    body.iter()
        .map(|capsule| (at - closest(capsule, at)).length() - capsule.radius)
        .fold(f32::INFINITY, f32::min)
}

/// How far a corner `gap` off the body may swing.
fn swing_for(gap: f32, looseness: f32) -> f32 {
    if !gap.is_finite() {
        return 0.0;
    }
    (looseness * (gap - TIGHT) * SWING_PER_GAP).clamp(0.0, looseness * MOST_SWING)
}

/// The point on `capsule`'s line nearest `at`.
fn closest(capsule: &Capsule, at: Vec3) -> Vec3 {
    let line = capsule.b - capsule.a;
    let length = line.length_squared();
    if length < 1e-12 {
        return capsule.a;
    }
    let t = ((at - capsule.a).dot(line) / length).clamp(0.0, 1.0);
    capsule.a + line * t
}
