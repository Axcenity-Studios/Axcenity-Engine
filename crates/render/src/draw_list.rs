//! Everything the renderer needs to draw one frame.
//!
//! Conventions:
//! - Y is up, and the coordinate system is right-handed.
//! - Colors are sRGB from 0 to 1, as people pick them. The renderer converts
//!   them to linear light itself.

use std::fmt;
use std::sync::Arc;

use glam::{Mat3, Mat4, Quat, Vec2, Vec3};

pub use axcenity_render_types::{Camera, View};

use crate::{Atmosphere, ToneMapping};

#[derive(Clone, Debug)]
pub struct DrawList {
    /// The sky behind the scene, which also lights and is reflected by it.
    pub sky: Sky,
    /// Air that hides what's far away: items, terrain, sprites and the sky
    /// fade into it with distance.
    pub fog: Fog,
    /// A layer of cloud high above, drawn in the sky, whose shadows fall
    /// on the world.
    pub clouds: Clouds,
    /// How wet and snow-covered surfaces are, which every lit item and
    /// the terrain show.
    pub weather: Weather,
    /// Optional 2D world-space weather field around the camera carrying
    /// sky-visibility ceiling heights, manual interior/exterior masks, and
    /// dynamic snow footprint depression depths.
    pub weather_field: Option<Arc<WeatherField>>,
    /// Boxes that set the weather inside them by hand (the world's
    /// WeatherVolumes), in the order they apply: lowest priority first, so
    /// where two overlap the later one wins. At most [`MAX_WEATHER_BOXES`]
    /// are drawn: the nearest to the camera.
    pub weather_boxes: Vec<WeatherBox>,
    /// Rings spreading on water from what moves through its surface (a
    /// wading character's legs, a boat, a dropped crate): water surfaces
    /// ripple and foam with them. At most [`MAX_WATER_RIPPLES`] are drawn:
    /// the nearest to the camera.
    pub water_ripples: Vec<WaterRipple>,
    /// Boats' wakes on water: the foam and waves a hull leaves behind it
    /// as it goes (a ferry's). At most [`MAX_WATER_WAKES`] are drawn, the
    /// nearest to the camera, with [`MAX_WATER_WAKE_POINTS`] of their
    /// trails' points between them.
    pub water_wakes: Vec<WaterWake>,
    /// What stands or moves among plants (a character, a crate, a car's
    /// wheels) and the trails they leave: grass and swaying plants bend
    /// aside round them and spring back after. At most
    /// [`MAX_PLANT_TOUCHES`] are drawn: the nearest to the camera.
    pub plant_touches: Vec<PlantTouch>,
    /// The time of year (Lighting's `Season`): leaves turn and fall, and
    /// low plants and grass dry. The default is high summer, which changes
    /// nothing.
    pub season: Season,
    /// The wind (the Workspace's `GlobalWind`), in units a second. Items
    /// with a [`DrawItem::sway`] bend along its level part.
    pub wind: Vec3,
    pub camera: Camera,
    /// The camera's roll and how the picture is framed around it (a
    /// headset eye's). The default is a desktop camera's.
    pub view: View,
    pub sun: Sun,
    pub ambient: AmbientLight,
    pub shadows: Shadows,
    /// Point and spot lights. When there are more than the renderer can
    /// handle, the ones closest to the camera are used.
    pub lights: Vec<Light>,
    pub post: PostProcessing,
    /// Lines drawn along the edges of everything solid, found on screen
    /// (Lighting's `OutlineEffect`). `None` draws none, and costs nothing.
    pub edges: Option<Edges>,
    /// The finished picture's colors changed after tone mapping
    /// (Lighting's `ColorCorrectionEffect`). `None` leaves them as they are,
    /// and costs nothing.
    pub grading: Option<ColorGrading>,
    /// Depth of field, a vignette, film grain, chromatic aberration and
    /// sharpening (Lighting's lens effects). The default has none, and
    /// costs nothing.
    pub lens: LensEffects,
    pub items: Vec<DrawItem>,
    /// Items kept between frames by whoever made them, in groups of nearby
    /// items (see [`ItemChunk`]): a painted forest has tens of thousands,
    /// which cost more to list again each frame than to draw.
    pub chunks: Vec<ItemChunk>,
    /// Pictures that always face the camera, such as particles, drawn
    /// after every item. They aren't lit or shadowed.
    pub sprites: Vec<Sprite>,
    /// Particle emitters whose particles live and move on the GPU, drawn
    /// like sprites just before [`DrawList::sprites`]. Only drawn where
    /// [`crate::Capabilities::compute_shaders`] holds.
    pub particle_emitters: Vec<ParticleEmitter>,
    /// Grass layers, placed and drawn on the GPU after the solid items.
    /// Only drawn where [`crate::Capabilities::compute_shaders`] holds.
    pub grass: Vec<GrassField>,
    /// Boxes that project pictures onto the solid surfaces inside them
    /// (`ProjectedDecal`s), drawn over solid items before see-through ones.
    /// The graphics settings' quality limits how many and how far
    /// ([`crate::EffectiveGraphics::decals`]), and Low draws none.
    pub decals: Vec<crate::Decal>,
    /// Screen-space UI, drawn after the 3D scene.
    pub ui: Vec<UiDrawItem>,
    /// The project's own fonts, which UI text can name besides the built-in
    /// ones. Each is loaded the first time it's seen.
    pub fonts: Vec<crate::UiFont>,
    /// Baked reflections of parts of the world, reflected by what's inside
    /// their boxes in place of the sky. Only drawn while the reflection
    /// quality bakes environment maps (Medium and above).
    pub reflection_probes: Vec<ReflectionProbe>,
    /// Grids of baked light, which light what's inside their boxes in place
    /// of the sky's diffuse light.
    pub light_probe_volumes: Vec<LightProbeVolume>,
    /// Seconds since the caller started counting, which surface shaders
    /// read to move ([`Material::surface_shader`]). Kept small (the player
    /// and the editor count from when they started), as an `f32` loses
    /// precision as it grows.
    pub time: f32,
    /// The editor's measuring grid. `None` draws none, and costs nothing;
    /// a built game never has one.
    pub grid: Option<GridPlane>,
    /// Planes that cut the scene open (the editor's section planes and
    /// box): only what's on the kept side of every one is drawn, and the
    /// insides of solid items they cut through are filled flat. `None`
    /// cuts nothing, and costs nothing; a built game never has one.
    pub section: Option<Section>,
    /// The [`DrawItem::id`]s of items drawn only into shadows: they cast
    /// them as any item does, but no camera or probe sees them (the
    /// player's own body in first person, whose head the camera is
    /// inside of; the camera sees a copy without the head). Empty, the
    /// default, leaves every item as it is; 0 is never in it.
    pub shadow_only: Vec<u64>,
    /// The light bounced round the rooms round the camera, where the host
    /// works it out (`Lighting.RoomBounce`). `None` adds none.
    pub room_light: Option<RoomLight>,
    /// The rooms lamps' light stays in ([`Light::room`]), where the host
    /// finds them (a floor plan's rooms). Empty keeps every lamp's light
    /// going as far as its range, through walls, as it always did.
    pub lamp_rooms: Vec<LampRoom>,
}

/// The most corners a [`LampRoom`]'s outline has: a room with more keeps
/// its lamps' light unbounded, as before rooms.
pub const MAX_ROOM_CORNERS: usize = 32;
/// The most ways out of a [`LampRoom`] ([`LampRoom::openings`]): the rest
/// are left shut.
pub const MAX_ROOM_OPENINGS: usize = 24;

/// A room a lamp's light stays in: it lights what's inside the room's
/// walls and between its floor and ceiling, and past them only what it
/// can reach through one of the room's openings (a door as far as it
/// stands open, a window, a stairwell, the gap over a low wall), in a
/// wedge from the lamp through the opening with a soft edge. So a lamp
/// with no shadow map doesn't light the room next door or upstairs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LampRoom {
    /// Its walls' middle lines seen from above, world X and Z, as many
    /// corners as [`MAX_ROOM_CORNERS`].
    pub outline: Vec<[f32; 2]>,
    /// Its floor's top and its ceiling's underside (world Y); a room
    /// open to the roof has an infinite ceiling.
    pub floor: f32,
    pub ceiling: f32,
    /// Its ways out, as many as [`MAX_ROOM_OPENINGS`].
    pub openings: Vec<LampOpening>,
    /// For a lamp outdoors (a porch or garden lamp by a house) instead:
    /// the rooms of [`DrawList::lamp_rooms`] it keeps out of, as many as
    /// [`MAX_ROOMS_KEPT_OUT`]. Inside one it lights only what comes in
    /// through that room's openings; everywhere else, everything in its
    /// range. When it lists any, the outline, floor, ceiling and openings
    /// are unused.
    pub keeps_out_of: Vec<u32>,
}

/// The most rooms a lamp outdoors keeps out of ([`LampRoom::keeps_out_of`]):
/// the nearest, the rest are lit through their walls.
pub const MAX_ROOMS_KEPT_OUT: usize = 8;

/// A way out of a [`LampRoom`]: a flat four-sided hole, `corner` and the
/// two sides from it (`along` and `up`, square to each other), and how
/// open it stands, from 0 (shut: a door's leaf) to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LampOpening {
    pub corner: Vec3,
    pub along: Vec3,
    pub up: Vec3,
    pub open: f32,
}

/// The most planes a [`Section`] has: a box's six.
pub const MAX_SECTION_PLANES: usize = 6;

/// Planes that cut the scene open ([`DrawList::section`]). What lies on
/// the far side of any of them isn't drawn; shadows and lighting stay as
/// they are, so the inside is lit as it will be.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    /// At most [`MAX_SECTION_PLANES`]; the rest are left out.
    pub planes: Vec<SectionPlane>,
}

/// One cut: it keeps the points `p` where `normal · p <= offset`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionPlane {
    /// Points out of what's kept, one unit long.
    pub normal: Vec3,
    pub offset: f32,
}

impl Section {
    /// Everything below the height `y`.
    pub fn below(y: f32) -> Section {
        Section {
            planes: vec![SectionPlane {
                normal: Vec3::Y,
                offset: y,
            }],
        }
    }

    /// Everything inside the box from `min` to `max` (world axes).
    pub fn inside(min: Vec3, max: Vec3) -> Section {
        let (min, max) = (min.min(max), min.max(max));
        let planes = [
            (Vec3::X, max.x),
            (Vec3::NEG_X, -min.x),
            (Vec3::Y, max.y),
            (Vec3::NEG_Y, -min.y),
            (Vec3::Z, max.z),
            (Vec3::NEG_Z, -min.z),
        ];
        Section {
            planes: planes
                .into_iter()
                .map(|(normal, offset)| SectionPlane { normal, offset })
                .collect(),
        }
    }

    /// The planes the shaders cut by: the first [`MAX_SECTION_PLANES`],
    /// each with its normal made one unit long, leaving out any that isn't
    /// a plane (no direction, or not a finite number).
    pub fn cuts(&self) -> impl Iterator<Item = SectionPlane> + '_ {
        self.planes
            .iter()
            .filter_map(|plane| {
                let normal = plane.normal.normalize_or_zero();
                (normal != Vec3::ZERO && normal.is_finite() && plane.offset.is_finite()).then_some(
                    SectionPlane {
                        normal,
                        offset: plane.offset,
                    },
                )
            })
            .take(MAX_SECTION_PLANES)
    }

    /// Whether `point` is drawn: on the kept side of every plane, as the
    /// shaders test it (`sectioned_out` in lighting.wgsl).
    pub fn keeps(&self, point: Vec3) -> bool {
        self.cuts()
            .all(|plane| plane.normal.dot(point) <= plane.offset)
    }

    /// Whether the box from `min` to `max`, placed in the world by
    /// `transform`, is cut away whole: every corner past the same plane.
    /// What's cut away whole can be left out of the draw list, so it
    /// casts no shadow either.
    pub fn hides_box(&self, transform: Mat4, min: Vec3, max: Vec3) -> bool {
        let corners: [Vec3; 8] = std::array::from_fn(|i| {
            transform.transform_point3(Vec3::new(
                if i & 1 == 0 { min.x } else { max.x },
                if i & 2 == 0 { min.y } else { max.y },
                if i & 4 == 0 { min.z } else { max.z },
            ))
        });
        self.cuts().any(|plane| {
            corners
                .iter()
                .all(|corner| plane.normal.dot(*corner) > plane.offset)
        })
    }

    /// The stretch of the ray from `origin` along `direction` that's kept:
    /// from how far to how far along it, or `None` if none of it is. With
    /// no planes, all of it (0 to infinity).
    pub fn clip(&self, origin: Vec3, direction: Vec3) -> Option<(f32, f32)> {
        let (mut near, mut far) = (0.0f32, f32::INFINITY);
        for plane in self.cuts() {
            let toward = plane.normal.dot(direction);
            // How far inside the plane the origin is (negative: outside).
            let inside = plane.offset - plane.normal.dot(origin);
            if toward.abs() < 1e-6 {
                if inside < 0.0 {
                    return None;
                }
                continue;
            }
            let at = inside / toward;
            if toward > 0.0 {
                far = far.min(at);
            } else {
                near = near.max(at);
            }
        }
        (near <= far).then_some((near, far))
    }
}

/// A flat rectangle of evenly spaced lines, hidden by what stands in front
/// of it: the editor's measuring grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridPlane {
    /// The Y of the rectangle.
    pub height: f32,
    /// Its smallest X and Z.
    pub min: [f32; 2],
    /// Its largest X and Z.
    pub max: [f32; 2],
    /// Units between lines.
    pub spacing: f32,
    /// How many lines to each heavier line.
    pub major_every: f32,
    /// How far from the camera the lines have faded out; 0 never.
    pub fade_distance: f32,
    /// The lines' linear color.
    pub color: [f32; 3],
    /// How solid the lines are, as a multiple of the usual soft look.
    pub strength: f32,
    /// A place whose color the lines near it take on.
    pub tint: Option<GridTint>,
    /// Places left without lines, each its smallest X and Z then its
    /// largest: ground something else draws, such as a Terrain, which a
    /// flat grid would float over or poke through. One with no area leaves
    /// nothing out.
    pub cuts: [[f32; 4]; GRID_CUTS],
    /// Whether the lines are also drawn on the terrain in view, on its own
    /// surface (each chunk's triangles, so they follow its height) and
    /// hidden by whatever lies on it.
    pub on_terrain: bool,
}

/// How many places a [`GridPlane`] can leave out.
pub const GRID_CUTS: usize = 4;

/// A place on a [`GridPlane`] whose color nearby lines take on: a selected
/// or glowing part standing on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridTint {
    /// Its X and Z.
    pub at: [f32; 2],
    /// How far from it (units) the lines are back to their own color.
    pub radius: f32,
    /// How much of its color the lines right by it take, 0 to 1.
    pub amount: f32,
    /// Its linear color.
    pub color: [f32; 3],
}

/// A box of the world lit by a grid of probes baked inside it, in place of
/// the sky's diffuse light (a `LightProbeVolume`).
#[derive(Clone, Debug, PartialEq)]
pub struct LightProbeVolume {
    /// The middle of its box.
    pub center: Vec3,
    /// How its box is turned.
    pub rotation: Quat,
    /// Half its box's size along its own axes.
    pub half_size: Vec3,
    /// How far inside its box's faces, in units, its light fades in from
    /// what's around it.
    pub blend_distance: f32,
    pub probes: LightProbeGrid,
}

/// The light a volume's probes saw. The probes stand in a grid filling the
/// box, each in the middle of its cell: probe `(x, y, z)` of `counts` is at
/// `((x + 0.5) / counts.x - 0.5, …)` times the box's size, in the box's own
/// space.
#[derive(Clone)]
pub struct LightProbeGrid {
    /// Different for every bake, so the renderer uploads each one once.
    pub key: u64,
    /// How many probes stand along the box's own X, Y and Z.
    pub counts: [u32; 3],
    /// Each probe's light, X first, then Y, then Z: the light reaching it as
    /// four spherical harmonics coefficients (the constant one, then along
    /// Y, Z and X), each linear red, green and blue, already blurred over a
    /// hemisphere and divided by π.
    pub probes: Arc<Vec<[[f32; 3]; 4]>>,
    /// The probes that stood inside a solid when baked, by their place in
    /// `probes`: surfaces leave them out of their blend (roadmap R18.2).
    pub invalid: Arc<Vec<u32>>,
    /// The share of each probe's light that came from the sky, kept apart
    /// so it can follow the sky drawn now (roadmap R18.3). `None` keeps all
    /// the light as baked.
    pub sky: Option<ProbeSky>,
}

/// The sky's share of a light probe grid's light, and the sky it came
/// from.
#[derive(Clone, Debug, PartialEq)]
pub struct ProbeSky {
    /// The sky's average light when baked, linear red, green and blue, as
    /// the renderer measures it ([`TextureRenderer::sky_band0`]): the
    /// sky's share is scaled by the sky drawn now over this, per channel.
    ///
    /// [`TextureRenderer::sky_band0`]: crate::TextureRenderer::sky_band0
    pub band0: [f32; 3],
    /// Each probe's light from the sky, as [`LightProbeGrid::probes`].
    pub probes: Arc<Vec<[[f32; 3]; 4]>>,
}

impl fmt::Debug for LightProbeGrid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [x, y, z] = self.counts;
        write!(f, "LightProbeGrid #{} ({x}×{y}×{z})", self.key)
    }
}

impl PartialEq for LightProbeGrid {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

/// A box of the world that reflects what was baked from its middle, in
/// place of the sky (a `ReflectionProbe`).
#[derive(Clone, Debug, PartialEq)]
pub struct ReflectionProbe {
    /// The middle of its box, where it was baked from.
    pub center: Vec3,
    /// How its box is turned.
    pub rotation: Quat,
    /// Half its box's size along its own axes.
    pub half_size: Vec3,
    /// How far inside its box's faces, in units, it fades in from what's
    /// around it.
    pub blend_distance: f32,
    pub image: ProbeImage,
}

/// What a reflection probe saw from the middle of its box: six square
/// faces of a cube in linear light.
#[derive(Clone)]
pub struct ProbeImage {
    /// Different for every bake, so the renderer filters each one once.
    pub key: u64,
    /// Each face's width and height in pixels.
    pub size: u32,
    /// Red, green and blue for each pixel of the faces +X, -X, +Y, -Y, +Z
    /// and -Z in turn, each as a cubemap keeps it (looking out from the
    /// middle, rows from the top).
    pub rgb: Arc<Vec<f32>>,
}

impl fmt::Debug for ProbeImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ProbeImage #{} ({}² × 6)", self.key, self.size)
    }
}

impl PartialEq for ProbeImage {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

/// A picture in the 3D scene that always faces the camera, such as one
/// particle. It's hidden behind solid items, and never hides anything.
#[derive(Clone, Debug)]
pub struct Sprite {
    pub position: Vec3,
    /// How many units across it is.
    pub size: f32,
    /// How far it's turned around the line of sight, in degrees.
    pub rotation_degrees: f32,
    /// An sRGB color that tints the texture.
    pub color: [f32; 3],
    /// 1 is solid, 0 invisible. Multiplies the texture's alpha.
    pub opacity: f32,
    /// Multiplies the color: 1 shows it as it is; above 1 glows and blooms.
    pub brightness: f32,
    /// 0 blends it over what's behind, like paint; 1 adds its light, like
    /// fire. In between mixes the two.
    pub light_emission: f32,
    /// How far the scene's light shows on it, 0 to 1: at 0 it's its color
    /// whatever the hour, and at 1 it's lit as a pale matte thing in the
    /// open is, by the sun through the clouds, the sky and the ambient
    /// light (one light for the whole scene: it isn't shadowed, and lamps
    /// don't light it). Dust and smoke go dark at night with it.
    pub light_influence: f32,
    /// Its picture, whose alpha is its shape. `None` is a plain square.
    pub texture: Option<Arc<dyn TextureSource>>,
    /// Shows one frame of the picture cut into a grid (a flipbook, roadmap
    /// R17.2c) in place of the whole of it.
    pub frame: Option<FlipbookFrame>,
}

/// One frame of a picture cut into `grid` × `grid` frames, counted left to
/// right, then top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlipbookFrame {
    pub grid: u32,
    pub frame: u32,
}

/// Which of a flipbook's frames a particle shows as it ages (roadmap
/// R17.2c, `ParticleEmitter.FlipbookMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlipbookMode {
    /// The frames in order at the frame rate, then again from the first.
    #[default]
    Loop,
    /// Every frame once over the particle's life, whatever the frame rate.
    OneShot,
    /// The frames in order at the frame rate, then back again.
    PingPong,
    /// A frame picked at random, again at the frame rate.
    Random,
}

impl FlipbookMode {
    /// The number particles.wgsl's `flipbook_frame` reads.
    pub fn code(self) -> u32 {
        match self {
            FlipbookMode::Loop => 0,
            FlipbookMode::OneShot => 1,
            FlipbookMode::PingPong => 2,
            FlipbookMode::Random => 3,
        }
    }
}

/// A particle picture cut into frames, shown one at a time (roadmap
/// R17.2c).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flipbook {
    /// Frames along each side: 2, 4 or 8.
    pub grid: u32,
    pub mode: FlipbookMode,
    /// Frames a second (not used by `OneShot`).
    pub framerate: f32,
    /// Each particle starts on a frame of its own instead of the first
    /// (`Loop` and `PingPong`).
    pub start_random: bool,
}

impl Flipbook {
    /// The frame a particle `age` seconds into a `life` of seconds shows,
    /// with `seed` a number that stays the same over its life: the same
    /// sum as particles.wgsl's `flipbook_frame`.
    pub fn frame(&self, age: f32, life: f32, seed: u32) -> u32 {
        let grid = self.grid.clamp(1, 8);
        let frames = grid * grid;
        let start = if self.start_random {
            pcg(seed ^ FLIPBOOK_SALT) % frames
        } else {
            0
        };
        let rate = if self.framerate.is_finite() {
            self.framerate.max(0.0)
        } else {
            0.0
        };
        let steps = (age.max(0.0) * rate).floor().min(16_777_216.0) as u32;
        match self.mode {
            FlipbookMode::OneShot => {
                let t = (age / life.max(1e-4)).clamp(0.0, 1.0);
                ((t * frames as f32).floor() as u32).min(frames - 1)
            }
            FlipbookMode::Loop => (start + steps) % frames,
            FlipbookMode::PingPong => {
                if frames == 1 {
                    return 0;
                }
                let round = 2 * frames - 2;
                let k = (start + steps) % round;
                if k < frames { k } else { round - k }
            }
            FlipbookMode::Random => pcg(seed ^ pcg(steps)) % frames,
        }
    }
}

/// Mixed into a particle's seed for its flipbook's first frame, so it
/// doesn't follow its curves' spreads.
const FLIPBOOK_SALT: u32 = 0x68e3_1da4;

/// A particle emitter whose particles the renderer keeps, moves and sorts
/// on the GPU (compute shaders), for counts too large to send as
/// [`Sprite`]s each frame. The caller decides when particles are born, as
/// for sprites; the renderer moves them as `scene`'s particles move (see
/// `docs/rendering/particles.md`) and draws each as a sprite.
#[derive(Clone, Debug)]
pub struct ParticleEmitter {
    /// Stays the same for as long as its particles should live: the
    /// renderer keeps them by it, and frees them in the first frame drawn
    /// without it.
    pub key: u64,
    /// Counts up each time the caller moves particles on. Drawing the same
    /// step again (a second view, a still) doesn't move them again.
    pub step: u64,
    /// The seconds this step moves particles on by.
    pub seconds: f32,
    /// How many particles it holds, a power of two. A birth past it takes
    /// the oldest particle's place. A new capacity starts it empty.
    pub capacity: u32,
    /// Particles born before this step (counting on past `u32::MAX`).
    pub born: u32,
    /// Particles born this step, at most `capacity`.
    pub births: u32,
    /// Where they're born: the transform that stretches the 1×1×1 cube
    /// (centered on the origin) to fill the emitter's part.
    pub spawn: Mat4,
    /// The way they head when born, in world space, one unit long.
    pub direction: Vec3,
    /// The most they head away from `direction`, in radians.
    pub spread: f32,
    /// Units a second when born.
    pub speed: f32,
    /// Each lives from 0.8 to 1.2 times this, in seconds.
    pub lifetime: f32,
    /// Units a second, each second.
    pub acceleration: Vec3,
    /// How fast they slow toward `air`: `v = air + (v − air) / (1 + drag·dt)`.
    pub drag: f32,
    /// The air's speed: still, or the wind.
    pub air: Vec3,
    /// Where in the spawn box they're born (roadmap R17.2).
    pub shape: SpawnShape,
    /// Which way they head from it (roadmap R17.2b).
    pub in_out: ShapeInOut,
    /// Added to every new particle's velocity: the emitter's own velocity
    /// times its `VelocityInheritance` (roadmap R17.2b).
    pub inherit: Vec3,
    /// Lands its particles on what the depth prepass shows in front of
    /// them (roadmap R17.4b), or `None` to let them pass through.
    pub collision: Option<ParticleCollision>,
    pub look: ParticleLook,
}

/// How GPU particles land on surfaces, as `scene`'s colliding particles
/// do on the CPU (`ParticleEmitter.Bounce`, `LifetimeLoss`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParticleCollision {
    /// How much of their speed into a surface they keep, back out of it.
    pub bounce: f32,
    /// How much of their life each landing takes.
    pub lifetime_loss: f32,
}

/// The shape particles are born in, filling the spawn transform's 1×1×1
/// cube (roadmap R17.2, `ParticleEmitter.Shape` and `ShapeStyle`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpawnShape {
    pub kind: SpawnKind,
    /// Only on the shape's surface, not anywhere inside it.
    pub surface: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpawnKind {
    /// The whole cube (the surface: its six faces, by their area).
    #[default]
    Box,
    /// The ball inside the cube (its surface: the sphere).
    Sphere,
    /// The upright cylinder inside the cube, along its Y (its surface:
    /// the round side).
    Cylinder,
    /// The flat disc across the cube's middle, facing its Y (its surface:
    /// the rim).
    Disc,
}

/// Which way particles head from their spawn shape (roadmap R17.2b,
/// `ParticleEmitter.ShapeInOut`), within the spread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShapeInOut {
    /// Along the direction for a box; away from the middle for a sphere,
    /// and from the upright axis for a cylinder or disc.
    #[default]
    Outward,
    /// The other way.
    Inward,
    /// Either, at random.
    InAndOut,
}

impl ShapeInOut {
    /// The number particles.wgsl's `born` reads.
    pub fn code(self) -> u32 {
        match self {
            ShapeInOut::Outward => 0,
            ShapeInOut::Inward => 1,
            ShapeInOut::InAndOut => 2,
        }
    }
}

impl SpawnShape {
    /// The way out of the shape from a point born at `inside` (in the
    /// centered unit cube), before the spawn transform: from the middle for
    /// a sphere, from the upright axis for a cylinder or disc, and `None`
    /// for a box (which heads along the direction) or at the middle itself.
    /// The same as particles.wgsl's `born`.
    pub fn outward(self, inside: Vec3) -> Option<Vec3> {
        let out = match self.kind {
            SpawnKind::Box => return None,
            SpawnKind::Sphere => inside,
            SpawnKind::Cylinder | SpawnKind::Disc => Vec3::new(inside.x, 0.0, inside.z),
        };
        (out.length_squared() > 1e-12).then_some(out)
    }

    /// The number particles.wgsl's `born` reads for the kind.
    pub fn code(self) -> u32 {
        match self.kind {
            SpawnKind::Box => 0,
            SpawnKind::Sphere => 1,
            SpawnKind::Cylinder => 2,
            SpawnKind::Disc => 3,
        }
    }

    /// Where a particle is born in the centered 1×1×1 cube, from three
    /// random numbers from 0 up to 1, for a spawn transform that stretches
    /// the cube by `scale`: the same sum as particles.wgsl's `born`.
    pub fn point(self, random: [f32; 3], scale: Vec3) -> Vec3 {
        let [a, b, c] = random;
        let tau = std::f32::consts::TAU;
        match self.kind {
            SpawnKind::Box if self.surface => {
                // A face, by its area, then a point on it.
                let areas = [scale.y * scale.z, scale.x * scale.z, scale.x * scale.y];
                let total: f32 = areas.iter().map(|area| area.abs()).sum();
                if total.is_nan() || total <= 0.0 {
                    return Vec3::new(a, b, c) - 0.5;
                }
                let mut pick = a * total;
                let mut axis = 2;
                for (index, area) in areas.iter().enumerate() {
                    if pick < area.abs() {
                        axis = index;
                        break;
                    }
                    pick -= area.abs();
                }
                let side = if pick < areas[axis].abs() / 2.0 {
                    -0.5
                } else {
                    0.5
                };
                let (u, v) = (b - 0.5, c - 0.5);
                match axis {
                    0 => Vec3::new(side, u, v),
                    1 => Vec3::new(u, side, v),
                    _ => Vec3::new(u, v, side),
                }
            }
            SpawnKind::Box => Vec3::new(a, b, c) - 0.5,
            SpawnKind::Sphere => {
                let z = 1.0 - 2.0 * a;
                let across = (1.0 - z * z).max(0.0).sqrt();
                let around = b * tau;
                let radius = if self.surface { 0.5 } else { 0.5 * c.cbrt() };
                Vec3::new(across * around.cos(), z, across * around.sin()) * radius
            }
            SpawnKind::Cylinder | SpawnKind::Disc => {
                let around = a * tau;
                let radius = if self.surface { 0.5 } else { 0.5 * b.sqrt() };
                let y = if self.kind == SpawnKind::Disc {
                    0.0
                } else {
                    c - 0.5
                };
                Vec3::new(around.cos() * radius, y, around.sin() * radius)
            }
        }
    }
}

/// How a [`ParticleEmitter`]'s particles look over their lives: each pair
/// goes from the first value when born to the second when it dies.
#[derive(Clone, Debug)]
pub struct ParticleLook {
    /// Units across.
    pub size: [f32; 2],
    /// sRGB colors that tint the texture.
    pub color: [[f32; 3]; 2],
    /// 0 is solid, 1 invisible.
    pub transparency: [f32; 2],
    /// The turn when born, in degrees, and how fast it turns, in degrees a
    /// second.
    pub rotation_degrees: f32,
    pub spin_degrees: f32,
    /// As [`Sprite::brightness`].
    pub brightness: f32,
    /// As [`Sprite::light_emission`].
    pub light_emission: f32,
    /// As [`Sprite::light_influence`].
    pub light_influence: f32,
    /// As [`Sprite::texture`].
    pub texture: Option<Arc<dyn TextureSource>>,
    /// Size, transparency and color over life (roadmap R17.1), in place of
    /// the pairs above; `None` blends the pairs.
    pub curves: Option<Arc<ParticleCurves>>,
    /// The texture's frames, shown one at a time (roadmap R17.2c); `None`
    /// shows the whole of it.
    pub flipbook: Option<Flipbook>,
}

/// How many evenly spaced times over a particle's life [`ParticleCurves`]
/// holds, from birth to death.
pub const CURVE_ENTRIES: usize = 32;

/// A particle's size, transparency and color over its life, sampled at
/// [`CURVE_ENTRIES`] times from birth (0) to death (1), with straight
/// lines between: the table particles.wgsl reads, and the CPU's particles
/// too ([`sample`](Self::sample)), so the two look alike.
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleCurves {
    /// Size (units), its envelope, transparency and its envelope. A
    /// particle's value is the entry's plus its envelope times a spread
    /// from −1 to 1 picked once for it.
    pub shape: [[f32; 4]; CURVE_ENTRIES],
    /// sRGB color.
    pub color: [[f32; 3]; CURVE_ENTRIES],
    /// What `Speed` is multiplied by as they move (roadmap R17.2's
    /// `SpeedOverLife`); 1 when it isn't set.
    pub speed: [f32; CURVE_ENTRIES],
}

impl ParticleCurves {
    /// The table of `at(time)`'s shape and color at each entry's time.
    pub fn from_fn(at: impl Fn(f32) -> ([f32; 4], [f32; 3])) -> Self {
        let mut curves = Self {
            shape: [[0.0; 4]; CURVE_ENTRIES],
            color: [[0.0; 3]; CURVE_ENTRIES],
            speed: [1.0; CURVE_ENTRIES],
        };
        for entry in 0..CURVE_ENTRIES {
            let (shape, color) = at(entry as f32 / (CURVE_ENTRIES - 1) as f32);
            curves.shape[entry] = shape;
            curves.color[entry] = color;
        }
        curves
    }

    /// The size, transparency and sRGB color at `time` (0 to 1) for a
    /// particle whose two spreads (from −1 to 1) are `spread`, as
    /// particles.wgsl's `write` works them out.
    pub fn sample(&self, time: f32, spread: [f32; 2]) -> (f32, f32, [f32; 3]) {
        let x = if time.is_nan() {
            0.0
        } else {
            time.clamp(0.0, 1.0)
        } * (CURVE_ENTRIES - 1) as f32;
        let index = (x.floor() as usize).min(CURVE_ENTRIES - 1);
        let next = (index + 1).min(CURVE_ENTRIES - 1);
        let along = x - index as f32;
        let mix = |a: f32, b: f32| a + (b - a) * along;
        let (a, b) = (self.shape[index], self.shape[next]);
        let shape = [0, 1, 2, 3].map(|i| mix(a[i], b[i]));
        let (a, b) = (self.color[index], self.color[next]);
        let color = [0, 1, 2].map(|i| mix(a[i], b[i]));
        (
            (shape[0] + shape[1] * spread[0]).max(0.0),
            (shape[2] + shape[3] * spread[1]).clamp(0.0, 1.0),
            color,
        )
    }

    /// The speed multiplier at `time` (0 to 1), as particles.wgsl's
    /// `simulate` works it out.
    pub fn speed_at(&self, time: f32) -> f32 {
        curve_at(&self.speed, time)
    }

    /// A particle's two spreads, from −1 to 1, from a number that stays
    /// the same over its life (`pcg`, as particles.wgsl's).
    pub fn spreads(seed: u32) -> [f32; 2] {
        let first = pcg(seed);
        let second = pcg(first);
        [first, second].map(|n| (n >> 8) as f32 / 16_777_216.0 * 2.0 - 1.0)
    }
}

/// `table`'s value at `time` (0 to 1), blending the two nearest entries.
pub fn curve_at(table: &[f32; CURVE_ENTRIES], time: f32) -> f32 {
    let x = if time.is_nan() {
        0.0
    } else {
        time.clamp(0.0, 1.0)
    } * (CURVE_ENTRIES - 1) as f32;
    let index = (x.floor() as usize).min(CURVE_ENTRIES - 1);
    let next = (index + 1).min(CURVE_ENTRIES - 1);
    table[index] + (table[next] - table[index]) * (x - index as f32)
}

/// The PCG hash particles.wgsl uses for its random numbers.
fn pcg(v: u32) -> u32 {
    let state = v.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

impl Default for ParticleLook {
    fn default() -> Self {
        Self {
            size: [1.0; 2],
            color: [[1.0; 3]; 2],
            transparency: [0.0, 1.0],
            rotation_degrees: 0.0,
            spin_degrees: 0.0,
            brightness: 1.0,
            light_emission: 0.0,
            light_influence: 0.0,
            texture: None,
            curves: None,
            flipbook: None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum UiDrawItem {
    Rectangle(UiRectangle),
    Image(UiImage),
    Text(UiText),
}

#[derive(Clone, Copy, Debug, Default)]
pub struct UiRectangle {
    pub position: [f32; 2],
    pub size: [f32; 2],
    pub color: [f32; 4],
    /// The color at the bottom of a vertical gradient. The same as `color`
    /// when the rectangle is a flat fill.
    pub color_end: [f32; 4],
    pub border_color: [f32; 4],
    pub border_width: f32,
    pub border_radius: f32,
    /// Each side's own border (top, right, bottom, left), which replaces
    /// `border_color` and `border_width`. Where two sides meet, the corner
    /// is split on the diagonal.
    pub border_sides: Option<[UiBorderSide; 4]>,
    /// Drawn as a soft shadow in `color` instead of a box (CSS `box-shadow`).
    pub shadow: Option<UiShadow>,
    /// Only the part inside this is drawn (CSS `overflow: hidden` on an
    /// element around it).
    pub clip: Option<UiClip>,
    /// How far it's turned, in degrees clockwise, around the middle of
    /// its box (`position` and `size` are the box before it's turned). A
    /// shadow turns with it, around the same point.
    pub rotation_degrees: f32,
}

/// The rounded box a UI item is cut to: what's outside it isn't drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiClip {
    /// Its top left corner, in pixels, before it's turned.
    pub position: [f32; 2],
    pub size: [f32; 2],
    /// How round its corners are, in pixels. Text is cut to the box's
    /// square corners.
    pub radius: f32,
    /// How far the box is turned, in degrees clockwise around its middle
    /// (inside a turned element). Text is cut to the box around it.
    pub rotation_degrees: f32,
}

/// `point` turned `degrees` clockwise on screen (y down) around `centre`.
pub fn turn_point(point: [f32; 2], centre: [f32; 2], degrees: f32) -> [f32; 2] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let [dx, dy] = [point[0] - centre[0], point[1] - centre[1]];
    [
        centre[0] + dx * cos - dy * sin,
        centre[1] + dx * sin + dy * cos,
    ]
}

/// Whether a turn of `degrees` turns anything: not a whole number of turns.
pub fn is_turned(degrees: f32) -> bool {
    let turn = degrees.rem_euclid(360.0);
    degrees.is_finite() && turn > 0.01 && turn < 359.99
}

/// The upright box (left, top, right, bottom) around `[x, y, w, h]`
/// turned `degrees` around its middle.
pub fn turned_bounds([x, y, w, h]: [f32; 4], degrees: f32) -> [f32; 4] {
    if !is_turned(degrees) {
        return [x, y, x + w, y + h];
    }
    let centre = [x + w * 0.5, y + h * 0.5];
    let corners = [[x, y], [x + w, y], [x, y + h], [x + w, y + h]]
        .map(|corner| turn_point(corner, centre, degrees));
    let mut bounds = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for [cx, cy] in corners {
        bounds = [
            bounds[0].min(cx),
            bounds[1].min(cy),
            bounds[2].max(cx),
            bounds[3].max(cy),
        ];
    }
    bounds
}

impl UiClip {
    /// The part of `self` that's also inside `other`, rounded as the
    /// smaller of the two (the inner one, when one is inside the other).
    /// Two boxes turned differently can't be cut to one box: the smaller
    /// of the two is kept.
    pub fn intersect(self, other: UiClip) -> UiClip {
        let area = |clip: UiClip| clip.size[0] * clip.size[1];
        if (self.rotation_degrees - other.rotation_degrees).abs() > 0.01 {
            return if area(self) <= area(other) {
                self
            } else {
                other
            };
        }
        if is_turned(self.rotation_degrees) {
            // Cut in the turned boxes' own frame: unturn both around the
            // same point, cut, and turn the result back.
            let pivot = self.centre();
            let upright = |clip: UiClip| {
                let centre = turn_point(clip.centre(), pivot, -clip.rotation_degrees);
                UiClip {
                    position: [
                        centre[0] - clip.size[0] * 0.5,
                        centre[1] - clip.size[1] * 0.5,
                    ],
                    rotation_degrees: 0.0,
                    ..clip
                }
            };
            let cut = upright(self).intersect(upright(other));
            let centre = turn_point(cut.centre(), pivot, self.rotation_degrees);
            return UiClip {
                position: [centre[0] - cut.size[0] * 0.5, centre[1] - cut.size[1] * 0.5],
                rotation_degrees: self.rotation_degrees,
                ..cut
            };
        }
        let left = self.position[0].max(other.position[0]);
        let top = self.position[1].max(other.position[1]);
        let right = (self.position[0] + self.size[0]).min(other.position[0] + other.size[0]);
        let bottom = (self.position[1] + self.size[1]).min(other.position[1] + other.size[1]);
        let radius = if area(self) <= area(other) {
            self.radius
        } else {
            other.radius
        };
        UiClip {
            position: [left, top],
            size: [(right - left).max(0.0), (bottom - top).max(0.0)],
            radius,
            rotation_degrees: 0.0,
        }
    }

    /// The middle of its box.
    pub fn centre(&self) -> [f32; 2] {
        [
            self.position[0] + self.size[0] * 0.5,
            self.position[1] + self.size[1] * 0.5,
        ]
    }

    /// Whether a point is inside it, rounded corners and all.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let [x, y] = turn_point([x, y], self.centre(), -self.rotation_degrees);
        let [w, h] = self.size;
        let half = [w * 0.5, h * 0.5];
        let radius = self.radius.clamp(0.0, half[0].min(half[1]));
        let dx = (x - self.position[0] - half[0]).abs() - (half[0] - radius);
        let dy = (y - self.position[1] - half[1]).abs() - (half[1] - radius);
        if dx > radius || dy > radius {
            return false;
        }
        dx <= 0.0 || dy <= 0.0 || dx * dx + dy * dy <= radius * radius
    }
}

/// One side of a [`UiRectangle`]'s border.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiBorderSide {
    pub width: f32,
    pub color: [f32; 4],
}

/// A [`UiRectangle`] drawn as a shadow of its rounded box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiShadow {
    /// How far the shadow is moved, in pixels.
    pub offset: [f32; 2],
    /// How far it fades out over, in pixels. 0 is a hard edge.
    pub blur: f32,
    /// How much bigger the shadow is than the box (smaller, when inset).
    pub spread: f32,
    /// Drawn inside the box, around a hole the box's shape moved by
    /// `offset` and shrunk by `spread`, rather than behind it.
    pub inset: bool,
}

/// A picture in a UI rectangle. `texture` is filled in by `scene` from
/// `path` before drawing; the UI crate only knows the project-relative path.
#[derive(Clone, Debug)]
pub struct UiImage {
    pub position: [f32; 2],
    pub size: [f32; 2],
    pub tint: [f32; 4],
    pub border_radius: f32,
    pub path: String,
    pub texture: Option<Arc<dyn TextureSource>>,
    /// Drawn in nine pieces (CSS `border-image`) instead of stretched whole.
    pub slice: Option<UiSlice>,
    /// Only the part inside this is drawn.
    pub clip: Option<UiClip>,
    /// How far it's turned, in degrees clockwise around its middle.
    pub rotation_degrees: f32,
}

/// How a [`UiImage`] is cut into nine pieces: the corners keep their size,
/// and the edges and middle stretch or repeat to fill the rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiSlice {
    /// Where the image is cut, in its own pixels from its top, right,
    /// bottom and left.
    pub insets: [f32; 4],
    /// How thick each side is drawn on screen, in pixels (top, right,
    /// bottom, left): the corners' size.
    pub widths: [f32; 4],
    /// Whether the middle is drawn too (CSS `fill`).
    pub fill: bool,
    /// Edges and the middle are tiled at the corners' scale, from the top
    /// left, instead of stretched.
    pub repeat: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UiText {
    pub position: [f32; 2],
    pub size: [f32; 2],
    /// What it says, already in the case CSS `text-transform` asks for.
    pub text: String,
    pub font_size: f32,
    pub font_family: String,
    pub color: [f32; 4],
    /// Where each line goes across the box.
    pub align: TextAlign,
    /// Where the lines sit up and down in the box (CSS `vertical-align`).
    pub vertical_align: VerticalAlign,
    /// CSS `font-weight`, 100 to 900: 400 is normal and 700 bold. The
    /// renderer picks the family's nearest face, and thickens it when the
    /// family has nothing bold enough.
    pub weight: u16,
    /// CSS `font-style: italic`. Slanted when the family has no italic face.
    pub italic: bool,
    pub underline: bool,
    pub line_through: bool,
    /// An outline around each letter (CSS `-webkit-text-stroke`).
    pub stroke: Option<TextStroke>,
    /// Copies drawn behind the text, first one on top (CSS `text-shadow`).
    pub shadows: Vec<TextShadow>,
    /// Extra room after each letter, in pixels (CSS `letter-spacing`).
    pub letter_spacing: f32,
    /// From one line to the next, in pixels (CSS `line-height`). `None` is
    /// 1.2 times the font size.
    pub line_height: Option<f32>,
    /// False keeps each line on one line (CSS `white-space: nowrap`).
    pub wrap: bool,
    /// `TextScaled`: drawn at the largest size up to `font_size` that fits
    /// the box.
    pub scaled: bool,
    /// Rich text: the pieces of `text` in their own styles, in order, which
    /// together say `text`. Empty draws `text` in the fields above.
    pub spans: Vec<TextSpan>,
    /// Only the part inside this box is drawn (its corners are square for text).
    pub clip: Option<UiClip>,
    /// How far it's turned, in degrees clockwise around the middle of its
    /// box. Turned text is drawn upright off screen, then turned.
    pub rotation_degrees: f32,
}

/// A piece of rich text (`RichText`) and the style its tags give it.
/// Alignment, spacing, line height, wrapping and shadows stay the whole
/// text's.
#[derive(Clone, Debug, PartialEq)]
pub struct TextSpan {
    pub text: String,
    pub font_family: String,
    /// In pixels, like [`UiText::font_size`]. `TextScaled` text scales it
    /// with the rest.
    pub font_size: f32,
    pub weight: u16,
    pub italic: bool,
    pub underline: bool,
    pub line_through: bool,
    pub color: [f32; 4],
    pub stroke: Option<TextStroke>,
}

impl Default for UiText {
    fn default() -> Self {
        Self {
            position: [0.0; 2],
            size: [0.0; 2],
            text: String::new(),
            font_size: 16.0,
            font_family: "Montserrat".to_owned(),
            color: [1.0; 4],
            align: TextAlign::Left,
            vertical_align: VerticalAlign::Top,
            weight: 400,
            italic: false,
            underline: false,
            line_through: false,
            stroke: None,
            shadows: Vec::new(),
            letter_spacing: 0.0,
            line_height: None,
            wrap: true,
            scaled: false,
            spans: Vec::new(),
            clip: None,
            rotation_degrees: 0.0,
        }
    }
}

/// Where lines of UI text sit up and down in their box (CSS `vertical-align`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VerticalAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

/// An outline around UI text's letters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStroke {
    /// In pixels.
    pub width: f32,
    pub color: [f32; 4],
}

/// A copy of UI text drawn behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextShadow {
    /// Right and down, in pixels.
    pub offset: [f32; 2],
    /// How soft it is, in pixels. 0 is sharp.
    pub blur: f32,
    pub color: [f32; 4],
}

/// Where lines of UI text go across their box (CSS `text-align`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// A light infinitely far away that shines in one direction, like the sun.
#[derive(Clone, Copy, Debug)]
pub struct Sun {
    /// The direction from the scene *toward* the sun. Doesn't need to be normalized.
    pub direction: Vec3,
    pub color: [f32; 3],
    pub intensity: f32,
}

/// Fog: what's far from the camera fades into the fog's own light. Two
/// kinds can be combined, and the default is neither:
///
/// - **Distance fog** (Lighting's `FogStart`, `FogEnd` and `FogColor`): none
///   nearer than `start` units, all fog from `end` on, straight between.
/// - **Height fog** (an Atmosphere's): `density` of the light is lost per
///   unit at and below `height`, thinning by `e` every `falloff` units above
///   it, from `height_start` units from the camera on (nearer is clear of
///   it). Its sun scatters in it, brightest looking toward the sun, which is
///   what the graphics settings' volumetric fog shadows (sun shafts).
///
/// The sky is fogged as if it were [`Fog::SKY_DISTANCE`] units away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    /// The fog's own light (sRGB), or `None` for the sky's color around the
    /// horizon, so far items fade into the sky behind them.
    pub color: Option<[f32; 3]>,
    pub start: f32,
    /// Infinite for no distance fog.
    pub end: f32,
    /// How much light height fog takes away per unit at and below
    /// `height`: 0 for none.
    pub density: f32,
    pub height: f32,
    pub falloff: f32,
    /// How many units from the camera height fog starts: the way nearer is
    /// clear of it (0: from the camera).
    pub height_start: f32,
    /// How much of the sun's light the height fog scatters toward the
    /// camera (0 none, 1 all of it), and how much of that goes forward,
    /// away from the sun (0 the same every way, toward 1 a tight glow
    /// around it).
    pub sun_scattering: f32,
    pub forward_scattering: f32,
    /// Dust, mist or haze filling boxes (GraphicsVolumes' FogEffects with
    /// a Density, or marked Interior), on top of the fog above: up to
    /// [`MAX_DUST_BOXES`], lowest priority first.
    pub dust: DustBoxes,
}

/// The most boxes of dust drawn at once. Must match `MAX_DUST` in fog.wgsl.
pub const MAX_DUST_BOXES: usize = 8;

/// Up to [`MAX_DUST_BOXES`] boxes of dust, in the order they apply (lowest
/// priority first: an interior clears the outdoor air and the boxes before
/// it). A fixed array, so [`Fog`] stays `Copy`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DustBoxes {
    boxes: [Dust; MAX_DUST_BOXES],
    count: usize,
}

impl DustBoxes {
    /// One box of dust.
    pub fn one(dust: Dust) -> Self {
        let mut boxes = Self::default();
        boxes.push(dust);
        boxes
    }

    /// Adds `dust` after the others, if there's room: `false` if not.
    pub fn push(&mut self, dust: Dust) -> bool {
        if self.count == MAX_DUST_BOXES {
            return false;
        }
        self.boxes[self.count] = dust;
        self.count += 1;
        true
    }

    pub fn iter(&self) -> impl Iterator<Item = &Dust> {
        self.boxes[..self.count].iter()
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn first(&self) -> Option<&Dust> {
        self.iter().next()
    }
}

impl FromIterator<Dust> for DustBoxes {
    /// The first [`MAX_DUST_BOXES`] of them.
    fn from_iter<I: IntoIterator<Item = Dust>>(iter: I) -> Self {
        let mut boxes = Self::default();
        for dust in iter {
            if !boxes.push(dust) {
                break;
            }
        }
        boxes
    }
}

/// Dust or mist filling a box, such as the air of a room: light passing
/// through it is lost at `density` per unit, and `color` of what's lost is
/// scattered, lit by the sun and its shadows (shafts of light, through the
/// volumetric fog), lamps and the light around it. It thins to nothing
/// over `edge` units at the box's faces (half outside them, half inside).
/// An `interior` box clears the air outside it from inside it (the
/// world's height fog and the boxes before it), so a room keeps its own
/// air, `density` of it (0 for clear air).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dust {
    pub density: f32,
    /// How much of the light lost is scattered (sRGB).
    pub color: [f32; 3],
    /// How much of the scattered light goes forward, away from the light
    /// (Henyey-Greenstein g, 0 the same every way).
    pub forward_scattering: f32,
    /// The box: the world to its own space (rotation and position, in
    /// units, its middle at 0), and half its size.
    pub to_box: Mat4,
    pub half_size: Vec3,
    pub edge: f32,
    /// Units above the box's bottom over which it thins by `e` (haze lying
    /// low), or 0 for the same all the way up.
    pub falloff: f32,
    /// Whether it clears the air outside it from inside it (an interior).
    pub interior: bool,
}

impl Default for Dust {
    /// No dust: a box of nothing at the world's middle.
    fn default() -> Self {
        Self {
            density: 0.0,
            color: [0.75; 3],
            forward_scattering: 0.6,
            to_box: Mat4::IDENTITY,
            half_size: Vec3::ONE,
            edge: 0.0,
            falloff: 0.0,
            interior: false,
        }
    }
}

impl Dust {
    /// Whether it changes anything: it takes away light, or it's an
    /// interior clearing the air outside.
    pub fn is_drawn(&self) -> bool {
        self.density.is_finite()
            && (self.density > 0.0 || self.interior)
            && self.half_size.is_finite()
            && self.half_size.min_element() > 0.0
            && self.to_box.is_finite()
    }
}

impl Fog {
    /// How far away the sky is taken to be, in units: as far as the camera
    /// sees.
    pub const SKY_DISTANCE: f32 = 5000.0;

    /// Whether any fog is drawn.
    pub fn is_drawn(&self) -> bool {
        self.has_distance_fog() || self.has_height_fog() || self.has_dust()
    }

    pub fn has_dust(&self) -> bool {
        self.dust.iter().any(Dust::is_drawn)
    }

    pub fn has_distance_fog(&self) -> bool {
        self.end.is_finite() && self.start.is_finite()
    }

    pub fn has_height_fog(&self) -> bool {
        self.density.is_finite()
            && self.density > 0.0
            && self.height.is_finite()
            && self.falloff.is_finite()
    }
}

impl Default for Fog {
    /// No fog.
    fn default() -> Self {
        Self {
            color: Some([0.75; 3]),
            start: 0.0,
            end: f32::INFINITY,
            density: 0.0,
            height: 0.0,
            falloff: 50.0,
            height_start: 0.0,
            sun_scattering: 0.0,
            forward_scattering: 0.0,
            dust: DustBoxes::default(),
        }
    }
}

/// A layer of cloud (a `Clouds`), between [`Clouds::BOTTOM`] and
/// [`Clouds::TOP`] units up, drawn in the sky and lit by the sun, which
/// it shades on the ground. The wind carries it along. The default is
/// none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clouds {
    /// How much of the sky is cloud, from 0 (none) to 1 (overcast).
    pub cover: f32,
    /// How thick the clouds are, from 0 (none) to 1: thicker clouds are
    /// whiter on top, darker underneath, and cast deeper shadows.
    pub density: f32,
    /// The clouds' own color (sRGB), which the sun and sky light.
    pub color: [f32; 3],
    /// Units a second the clouds drift: a `Clouds`' own `Speed` toward its
    /// `Direction`, plus the Workspace's `GlobalWind`. Only its level part
    /// moves them.
    pub wind: Vec3,
}

impl Clouds {
    /// The cloud layer's bottom and top, in units above the world's origin.
    pub const BOTTOM: f32 = 800.0;
    pub const TOP: f32 = 1200.0;

    /// Whether any cloud is drawn.
    pub fn is_drawn(&self) -> bool {
        self.cover.is_finite() && self.cover > 0.0 && self.density.is_finite() && self.density > 0.0
    }

    /// Whether the clouds drift, so a host should keep drawing frames.
    pub fn is_moving(&self) -> bool {
        self.is_drawn() && self.wind.is_finite() && (self.wind.x != 0.0 || self.wind.z != 0.0)
    }

    /// These clouds while rain or snow falls `falling` hard (0 to 1): they
    /// close up to an overcast as it falls harder, and thicken to at least
    /// [`Clouds::FALLING_DENSITY`] times it, so the sun hardly gets through
    /// and the light is the sky's, soft and from all round. Until
    /// 2026-12-25 the rain fell from whatever clouds the world had: in
    /// Paul's Overgrown Street (Cover 0.8, Density 0.28) the sun lit the
    /// rainy street in bright patches and a character's shadow side was
    /// near black. No clouds stay none (the world chose a clear sky).
    pub fn under_falling(self, falling: f32) -> Self {
        let falling = if falling.is_finite() {
            falling.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if falling <= 0.0 || !self.is_drawn() {
            return self;
        }
        Self {
            cover: self.cover + (1.0 - self.cover.min(1.0)) * falling,
            density: self.density.max(Self::FALLING_DENSITY * falling),
            ..self
        }
    }

    /// The least density of clouds rain or snow falls from, hardest.
    pub const FALLING_DENSITY: f32 = 0.7;
}

impl Default for Clouds {
    /// No clouds.
    fn default() -> Self {
        Self {
            cover: 0.0,
            density: 0.7,
            color: [1.0; 3],
            wind: Vec3::ZERO,
        }
    }
}

/// Screen-space outlines: lines where the depth or the facing of what's
/// drawn changes sharply (around every silhouette and along creases), found
/// in the depth and normal prepass, so they need no setup per material
/// (`docs/rendering/stylized.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edges {
    /// sRGB.
    pub color: [f32; 3],
    /// How thick the lines are, in pixels of a view 1080 pixels tall
    /// (scaled with the view's height, and never under one pixel).
    pub thickness: f32,
}

impl Default for Edges {
    fn default() -> Self {
        Self {
            color: [0.0; 3],
            thickness: 1.0,
        }
    }
}

/// The most colors a [`ColorGrading::palette`] holds; more are left out.
pub const MAX_PALETTE_COLORS: usize = 64;

/// Changes to the finished picture's colors, made after tone mapping on
/// sRGB-encoded values (as the screen shows them), in this order:
/// brightness, contrast, the curve, saturation, split toning, tint, the
/// lookup table, posterizing and the palette (`docs/rendering/post.md`).
/// The default changes nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorGrading {
    /// Added to every channel: -1 is black, 1 is white.
    pub brightness: f32,
    /// Spreads (above 0) or squeezes (down to -1, flat grey) colors away
    /// from or toward mid-grey.
    pub contrast: f32,
    /// More (above 0) or less (down to -1, grey) colorful.
    pub saturation: f32,
    /// sRGB, multiplying every color. White changes nothing.
    pub tint: [f32; 3],
    /// Split toning (sRGB): the dark colors multiplied by `shadow_tint`,
    /// the light ones by `highlight_tint`, each first scaled to the
    /// brightness of white so it shifts the hue and leaves the brightness.
    /// White changes nothing.
    pub shadow_tint: [f32; 3],
    pub highlight_tint: [f32; 3],
    /// Where split toning's shadows end and highlights begin: above 0 more
    /// of the picture takes the highlight tint, below it the shadow tint
    /// (-1 to 1).
    pub balance: f32,
    /// An S-curve on each channel (-1 to 1): above 0 it deepens what's
    /// darker than `curve_pivot` and lifts what's lighter, rolling into
    /// black and white without clipping; below 0 it flattens toward the
    /// pivot. 0 changes nothing.
    pub curve: f32,
    /// The shade (sRGB, 0 to 1) the curve turns about, which it keeps.
    pub curve_pivot: f32,
    /// A table every color is looked up in.
    pub lookup: Option<ColorLookup>,
    /// How many levels each channel is cut down to, 2 or more. 0 (or 1)
    /// leaves them smooth.
    pub posterize: u32,
    /// sRGB colors each pixel is snapped to the nearest of, up to
    /// [`MAX_PALETTE_COLORS`]. Empty leaves colors as they are.
    pub palette: Vec<[f32; 3]>,
}

impl Default for ColorGrading {
    fn default() -> Self {
        Self {
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            tint: [1.0; 3],
            shadow_tint: [1.0; 3],
            highlight_tint: [1.0; 3],
            balance: 0.0,
            curve: 0.0,
            curve_pivot: 0.5,
            lookup: None,
            posterize: 0,
            palette: Vec::new(),
        }
    }
}

/// Effects of a camera's lens on the picture, each `None` when the world
/// has none (`docs/rendering/post.md`). Each is drawn only while its
/// graphics setting allows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LensEffects {
    pub depth_of_field: Option<DepthOfField>,
    pub vignette: Option<Vignette>,
    pub film_grain: Option<FilmGrain>,
    /// How far red and blue part at the screen's edges: 1 is 1% of the
    /// screen's width each way at the left and right edges.
    pub chromatic_aberration: Option<f32>,
    /// How much the edges between colors are sharpened: 0 none, 1 strong.
    pub sharpen: Option<f32>,
    /// How much of what moves across the view in a frame streaks behind
    /// it: 0 none, 1 the whole way it moved (a camera's shutter open the
    /// whole frame).
    pub motion_blur: Option<f32>,
    /// Shafts of light streaming from the sun past what's in front of it.
    pub sun_rays: Option<SunRays>,
    /// Ghosts and a halo of the brightest lights, and smudges on the lens
    /// they light up. Drawn from the bloom, so only while bloom is on.
    pub lens_flare: Option<LensFlare>,
    /// How much of motion blur's streaks the camera's own motion makes, 0
    /// to 1: at 1 (or `None`) everything streaks as the camera turns and
    /// moves; at 0 only what moves in the world does (parts, characters,
    /// plants in the wind), so turning the view leaves the world sharp.
    pub motion_blur_camera: Option<f32>,
}

/// A lens flare: the bloom's light mirrored through the middle of the
/// picture as tinted ghosts and a halo ring, and smudges on the lens lit
/// by it (post.wgsl's `lens_flare`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensFlare {
    /// How bright the ghosts and halo are, 0 to 1.
    pub intensity: f32,
    /// How brightly smudges on the lens light up around bright lights, 0
    /// (a clean lens) to 1.
    pub dirt: f32,
}

/// Screen-space sun shafts (god rays): bright sky near the sun smeared
/// toward it, so gaps between leaves or a window's frame cast beams.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunRays {
    /// How bright the shafts are, 0 to 1.
    pub intensity: f32,
    /// How far they reach from the sun, 0 to 1 (1 the whole picture).
    pub spread: f32,
}

/// Blur by distance from the camera: sharp from `focus_distance -
/// in_focus_radius` to `focus_distance + in_focus_radius` units, blurring
/// toward the camera by `near_intensity` and away from it by
/// `far_intensity` (each 0 none, 1 full).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DepthOfField {
    pub focus_distance: f32,
    pub in_focus_radius: f32,
    pub near_intensity: f32,
    pub far_intensity: f32,
    /// Focus on what's in the middle of the view, easing to it as a
    /// camera's focus does, in place of `focus_distance`.
    pub auto_focus: bool,
    /// The shape a blurred point of light takes (bokeh): 0 round, or the
    /// aperture's blade count, 3 to 12 (a hexagon at 6), as a real lens's
    /// iris makes it.
    pub blades: u32,
    /// The blades' turn, in degrees.
    pub blade_rotation: f32,
    /// A physical camera's lens (`core::optics`), in place of the in-focus
    /// range and intensities: a point `d` units away blurs to `k·|d − s| /
    /// d` of the picture's height across, `s` being `focus_distance`.
    /// `None` uses the range.
    pub lens: Option<f32>,
}

/// The picture darkened (or tinted) toward its corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vignette {
    /// How much of `color` the corners take, 0 to 1.
    pub intensity: f32,
    /// Where the darkening starts, as a share of the way from the middle to
    /// a corner (0 to 1).
    pub size: f32,
    /// sRGB.
    pub color: [f32; 3],
}

/// Moving noise over the picture, as on film.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilmGrain {
    /// How strong the noise is, 0 to 1.
    pub intensity: f32,
    /// Each grain's size, in pixels of a view 1080 pixels tall (scaled with
    /// the view's height, never under one pixel).
    pub size: f32,
}

/// A color lookup table: a cube of `size` entries a side mapping each
/// sRGB-encoded color to another, read between entries (trilinear).
#[derive(Clone)]
pub struct ColorLookup {
    /// Different for every table, so the renderer uploads each one once.
    pub key: u64,
    /// Entries a side, 2 or more.
    pub size: u32,
    /// Red, green and blue for each entry, sRGB-encoded, red changing
    /// fastest, then green, then blue: `size³ × 3` values.
    pub rgb: Arc<Vec<f32>>,
}

impl fmt::Debug for ColorLookup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let size = self.size;
        write!(f, "ColorLookup #{} ({size}×{size}×{size})", self.key)
    }
}

impl PartialEq for ColorLookup {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

/// The time of year as the shaders show it (Lighting's `Season`; scene's
/// `season.rs` works it out), each value from 0 to 1. The default, all 0,
/// is high summer and changes nothing (`docs/rendering/seasons.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Season {
    /// How far a deciduous tree's leaves have turned to their autumn
    /// colours, each cluster at its own time; past half bare, what's left
    /// is brown.
    pub turned: f32,
    /// The share of a deciduous tree's leaf clusters that have fallen. Only
    /// a tree with foliage data (Tree Studio's) drops its leaves; any other
    /// leaf only changes colour.
    pub bare: f32,
    /// How dry low plants and grass are: straw where they were green.
    pub dry: f32,
    /// How fresh leaves are: spring's light yellow-green.
    pub fresh: f32,
    /// How far lying snow ([`Weather::snow`]) takes all this toward deep
    /// winter (a Season's `FollowsWeather`, times its `Strength`): 0 not
    /// at all, 1 fully once the snow covers half of what faces up.
    pub follows_snow: f32,
    /// How thickly fallen leaves lie on the ground (terrain facing up),
    /// thickest under crowns, and the share of them still bright (autumn
    /// colours; the rest brown). Snow covers them, rain darkens them.
    pub litter: f32,
    pub litter_fresh: f32,
}

/// Deep winter, which lying snow takes a [`Season`] toward: every
/// deciduous cluster turned, all but a few fallen, low plants dry.
const WINTER: [f32; 4] = [1.0, 0.95, 0.75, 0.0];

/// The snow cover from which a [`Season`] that follows it starts toward
/// winter, and by which it's there.
const SNOW_TO_WINTER: (f32, f32) = (0.05, 0.5);

impl Season {
    /// The values for the frame's uniform with `snow` lying (the eased
    /// [`Weather::snow`]): turned, bare, dry and fresh, each held to 0 to 1
    /// (0 for a value that isn't a number).
    pub fn uniform(&self, snow: f32) -> [f32; 4] {
        let share = |value: f32| {
            if value.is_nan() {
                0.0
            } else {
                value.clamp(0.0, 1.0)
            }
        };
        let (from, to) = SNOW_TO_WINTER;
        let t = share((snow - from) / (to - from));
        let winter = share(self.follows_snow) * t * t * (3.0 - 2.0 * t);
        let own = [self.turned, self.bare, self.dry, self.fresh].map(share);
        std::array::from_fn(|i| share(own[i] + (WINTER[i] - own[i]) * winter))
    }
}

/// Default side length of the square world-space weather field around the camera.
pub const WEATHER_FIELD_SIZE: u32 = 64;

/// Default snow layer thickness in units when a [`Weather`] doesn't override it.
pub const DEFAULT_SNOW_THICKNESS: f32 = 0.35;

/// The share of the snow's thickness lying in the open and under a whole
/// canopy when nothing says (`Weather::snow_shares`).
pub const DEFAULT_SNOW_SHARES: [f32; 2] = [1.0, 0.35];

/// How wet and snow-covered surfaces are (Lighting's `Weather`): parts,
/// models and terrain all read it. The default is dry, with no snow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    /// From 0 (dry) to 1 (soaked): wet surfaces are darker and glossier.
    /// Undersides stay drier.
    pub wetness: f32,
    /// From 0 (none) to 1: how much snow lies on surfaces facing up. More
    /// cover whitens flat tops fully and reaches further down slopes; walls
    /// stay bare.
    pub snow: f32,
    /// Snow layer thickness in units (0 to 2; 0 uses [`DEFAULT_SNOW_THICKNESS`]
    /// when `snow > 0`). Snow on terrain rises that far, and footprints
    /// press that deep into it.
    pub snow_thickness: f32,
    /// The share of `snow_thickness` (and of `snow`) lying in the open and
    /// under a whole canopy of crowns, each 0 to 1 ([`DEFAULT_SNOW_SHARES`]
    /// unless a Climate sets them): deep open snow with a thin coat under
    /// the trees while it falls, and the shade's snow left after the
    /// open's has melted in spring.
    pub snow_shares: [f32; 2],
    /// How hard rain falls now, from 0 to 1: drops ring the puddles and
    /// dimple the film of water on surfaces facing up. Surfaces stay wet
    /// (`wetness`) after it stops.
    pub rain: f32,
    /// How hard snow falls now, from 0 to 1. Lying snow (`snow`) is fresher,
    /// brighter and softer while it does.
    pub snowfall: f32,
    /// How often lightning flashes, from 0 (never) to 1: the chance of a
    /// flash in each 2.6 seconds (`lightning` in lighting.wgsl). A flash
    /// lights what's open to the sky and glows inside the clouds; it's
    /// worked out from [`DrawList::time`], so every pass sees the same one.
    pub lightning: f32,
}

impl Default for Weather {
    fn default() -> Self {
        Weather {
            wetness: 0.0,
            snow: 0.0,
            snow_thickness: 0.0,
            snow_shares: DEFAULT_SNOW_SHARES,
            rain: 0.0,
            snowfall: 0.0,
            lightning: 0.0,
        }
    }
}

impl Weather {
    /// Whether surfaces are dry and bare, so the shaders skip the weather.
    pub fn is_clear(&self) -> bool {
        !(self.wetness > 0.0 || self.snow > 0.0)
    }
}

/// World-space 2D grid around the camera carrying sky-visibility ceiling
/// heights, manual interior/exterior paint overrides, and snow footprint
/// depression depths.
///
/// Cell `(x, z)` covers world coordinates `[origin[0] + x * cell_size, ...)`
/// and is stored at index `z * size + x` as `[roof_y, manual_mask, footprint_depth, bank]`:
/// - `roof_y`: highest solid blocker Y seen from above (`-1e9` if open sky).
/// - `manual_mask`: `0.0` = auto, `-1.0` = painted Interior, `+1.0` = painted Exterior.
/// - `footprint_depth`: `0.0` = untouched snow, `1.0` = deeply compressed footprint/trail.
/// - `bank`: how far what stands here rises over the ground round it, in units (spread a
///   couple of cells outward), for the snow that drifts against it; `0.0` on open ground.
///
/// `footprint_depth` is the average over the cell, which is what the terrain's
/// corners (a unit apart) are pressed down by; the shapes of the prints are in
/// [`WeatherField::prints`], which the shading reads.
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherField {
    /// World X and Z of cell `(0, 0)`'s corner.
    pub origin: [f32; 2],
    /// World units per cell (typically `1.0`).
    pub cell_size: f32,
    /// Number of cells along X and Z (typically [`WEATHER_FIELD_SIZE`]).
    pub size: u32,
    /// `size * size` cells, row-major (`z * size + x`).
    pub cells: Vec<[f32; 4]>,
    /// The fine map of what's pressed into the snow, while anything is.
    pub prints: Option<WeatherPrints>,
    /// The coarser field past this one ([`WeatherFar`]), so drifts and
    /// shelter show at any distance.
    pub far: Option<WeatherFar>,
    /// Where the wind is kept off round the camera ([`WindShelter`]), over
    /// the same cells as this field's. `None` in calm, and then all the
    /// wind blows everywhere.
    pub shelter: Option<WindShelter>,
}

/// Shelter from the wind (climate stage 4, 2026-12-06): how much of the
/// wind each [`WeatherField`] cell is out of, behind a wall, a house or a
/// hedge upwind of it, and up to what height. Plants and grass sway less
/// there (lighting.wgsl's `wind_open`). Two cells to an entry: each its
/// shelter (0 to 1) and the world height it reaches up to.
#[derive(Clone, Debug, PartialEq)]
pub struct WindShelter {
    /// The field's cells, row-major, two to an entry (so half as many).
    pub cells: Arc<Vec<[f32; 4]>>,
    /// Which shelter this is (one per host) and how many times its cells
    /// have changed: the renderer writes them again only when either does.
    pub key: u64,
    pub version: u64,
}

/// The daylight and lamplight bounced round the rooms round the camera
/// (`Lighting.RoomBounce`): for each cell of a square of the world, what
/// the walls, floor and ceiling of the room over it take of light that
/// came in and was bounced on round it, as the share of the sky's light
/// on open ground (`sky`) and of the sun's square to it (`sun`), and
/// lamps' light as it is (`lamps`), each RGB. lighting.wgsl's
/// `room_bounce` adds it where neither ray traced GI nor light probes
/// light a surface, between the room's floor and ceiling only.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomLight {
    /// World X and Z of cell `(0, 0)`'s corner; cells are 1 unit.
    pub origin: [f32; 2],
    /// Cells along X and Z.
    pub size: u32,
    /// Three entries a cell, row-major: the sky's share and the floor's
    /// height, the sun's share and the ceiling's height, the lamps' light
    /// and 0. A cell in no room has no light and its floor at
    /// [`RoomLight::NO_ROOM`].
    pub cells: Arc<Vec<[f32; 4]>>,
    /// Which this is (one per host) and how many times it has changed:
    /// the renderer writes it again only when either does.
    pub key: u64,
    pub version: u64,
}

impl RoomLight {
    /// The floor of a cell in no room: nothing is over it.
    pub const NO_ROOM: f32 = 1.0e9;

    /// True when its dimensions are valid and its cells match them.
    pub fn is_valid(&self) -> bool {
        self.size > 0
            && self.origin[0].is_finite()
            && self.origin[1].is_finite()
            && self.cells.len() == 3 * (self.size as usize) * (self.size as usize)
    }

    /// How much `position` is in a room, 0 to 1: the four nearest cells'
    /// share of a room whose floor and ceiling it's between (half a unit
    /// either way to spare), blended by how near each is. Automatic white
    /// balance takes the light's colour out only in a room.
    pub fn inside_at(&self, position: Vec3) -> f32 {
        if !self.is_valid() || !position.is_finite() {
            return 0.0;
        }
        let size = self.size as i64;
        let at = [
            position.x - self.origin[0] - 0.5,
            position.z - self.origin[1] - 0.5,
        ];
        let base = at.map(|c| c.floor());
        let f = [at[0] - base[0], at[1] - base[1]];
        let mut inside = 0.0;
        for corner in 0..4 {
            let (dx, dz) = (corner & 1, corner >> 1);
            let (x, z) = (base[0] as i64 + dx, base[1] as i64 + dz);
            if x < 0 || z < 0 || x >= size || z >= size {
                continue;
            }
            let index = 3 * (z * size + x) as usize;
            let (floor, ceiling) = (self.cells[index][3], self.cells[index + 1][3]);
            if floor >= Self::NO_ROOM * 0.5
                || position.y < floor - 0.5
                || position.y > ceiling + 0.5
            {
                continue;
            }
            let wx = if dx == 1 { f[0] } else { 1.0 - f[0] };
            let wz = if dz == 1 { f[1] } else { 1.0 - f[1] };
            inside += wx * wz;
        }
        inside
    }
}

/// The far weather field (2026-12-06): the same cells as a
/// [`WeatherField`]'s (roof height, canopy, the snow's bank and the
/// ground's hollows) for a wider square round the camera at a coarser
/// step, read by the shaders wherever the near field doesn't reach, so the
/// snow drifts against a house and thins under a tree however far away it
/// is, not only once the near field gets there. Its cells change only when
/// the scene finds something new (`version`).
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherFar {
    /// World X and Z of cell `(0, 0)`'s corner.
    pub origin: [f32; 2],
    /// World units per cell.
    pub cell_size: f32,
    /// Cells along X and Z.
    pub size: u32,
    /// `size * size` cells, row-major, as a [`WeatherField`]'s.
    pub cells: Arc<Vec<[f32; 4]>>,
    /// Which far field this is (one per host) and how many times its
    /// cells have changed: the renderer writes them again only when either
    /// does.
    pub key: u64,
    pub version: u64,
}

impl WeatherFar {
    /// True when its dimensions are valid and its cells match them.
    pub fn is_valid(&self) -> bool {
        self.size > 0
            && self.cell_size > 0.0
            && self.cell_size.is_finite()
            && self.origin[0].is_finite()
            && self.origin[1].is_finite()
            && self.cells.len() == (self.size as usize) * (self.size as usize)
    }
}

impl WeatherField {
    /// How much of the wind blows at world `position`, 0 to 1, by its
    /// [`WindShelter`]: as lighting.wgsl's `wind_open` works it out (keep
    /// them matching), for what bends plants on the CPU's say (the ray
    /// traced copies of swaying items). 1 without shelter.
    pub fn wind_open(&self, position: Vec3) -> f32 {
        const EDGE: f32 = 4.0;
        let Some(shelter) = self.shelter.as_ref() else {
            return 1.0;
        };
        let size = self.size as i32;
        if size <= 0 || self.cell_size <= 0.0 || shelter.cells.len() * 2 != (size * size) as usize {
            return 1.0;
        }
        let gx = (position.x - self.origin[0]) / self.cell_size - 0.5;
        let gz = (position.z - self.origin[1]) / self.cell_size - 0.5;
        let edge = gx.min(gz).min((size - 1) as f32 - gx.max(gz));
        let fade = (edge / EDGE).clamp(0.0, 1.0);
        if fade <= 0.0 || !fade.is_finite() {
            return 1.0;
        }
        let cell = |ix: i32, iz: i32| {
            let index = (iz.clamp(0, size - 1) * size + ix.clamp(0, size - 1)) as usize;
            let entry = shelter.cells[index / 2];
            let (kept, top) = if index.is_multiple_of(2) {
                (entry[0], entry[1])
            } else {
                (entry[2], entry[3])
            };
            let t = ((position.y - (top - 0.5)) / 2.5).clamp(0.0, 1.0);
            kept * (1.0 - t * t * (3.0 - 2.0 * t))
        };
        let (x0, z0) = (gx.floor(), gz.floor());
        let (tx, tz) = (gx - x0, gz - z0);
        let (x0, z0) = (x0 as i32, z0 as i32);
        let s0 = cell(x0, z0) + (cell(x0 + 1, z0) - cell(x0, z0)) * tx;
        let s1 = cell(x0, z0 + 1) + (cell(x0 + 1, z0 + 1) - cell(x0, z0 + 1)) * tx;
        1.0 - (s0 + (s1 - s0) * tz).clamp(0.0, 1.0) * fade
    }

    /// True when the field has valid dimensions and matching cell data.
    pub fn is_valid(&self) -> bool {
        self.size > 0
            && self.cell_size > 0.0
            && self.cell_size.is_finite()
            && self.origin[0].is_finite()
            && self.origin[1].is_finite()
            && self.cells.len() == (self.size as usize) * (self.size as usize)
    }
}

/// Side of the snow print map in cells, and its cells to a unit: 64 units
/// around the camera at an eighth of a unit a cell.
pub const WEATHER_PRINT_SIZE: u32 = 512;
pub const WEATHER_PRINT_CELLS_PER_STUD: f32 = 8.0;
/// How many levels a print cell's two numbers have to one whole depth, and
/// the most a level can be: each is 12 bits. Must match `PRINT_LEVELS` in
/// lighting.wgsl.
pub const WEATHER_PRINT_LEVELS: f32 = 1024.0;
pub const WEATHER_PRINT_MOST: u32 = 4095;

/// The snow's prints as the shaders read them: [`WeatherPrintCells`], which
/// change only when something presses the snow or the map moves, and how far
/// the snow has filled them in since, which changes every frame.
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherPrints {
    /// How much every print has filled in, in whole depths, on the clock the
    /// cells were stamped by: a cell pressed to `press` shows as deep as
    /// `press - fill`, and not at all from 0 down.
    pub fill: f32,
    pub cells: Arc<WeatherPrintCells>,
}

/// A fine world-space grid of what's pressed into the snow, around the
/// camera (footprints, ruts, the hollow a thing lies in).
///
/// Cell `(x, z)` covers `1 / cells_per_stud` units from
/// `origin + (x, z) / cells_per_stud` and is at `z * size + x`, as one
/// `f32` holding two whole numbers from 0 to [`WEATHER_PRINT_MOST`]:
/// `press + 4096 * rim` ([`pack`](Self::pack)). Both are in
/// [`WEATHER_PRINT_LEVELS`] to a whole depth and are stamped as their value
/// plus [`WeatherPrints::fill`] at the time, so they needn't change as the
/// snow fills the print in. `press` is how far the snow is pressed down, as
/// a share of its depth; `rim` is how high the snow pushed out round a deep
/// print stands, as a share of the most it can. 0 is untouched snow.
#[derive(Clone, Debug)]
pub struct WeatherPrintCells {
    /// Which map this is: a new number for each one made, so a renderer
    /// that has another's cells uploads these whole.
    pub key: u64,
    /// Goes up each time `cells` change.
    pub version: u64,
    /// World X and Z of cell `(0, 0)`'s corner.
    pub origin: [f32; 2],
    /// Cells to a unit (typically [`WEATHER_PRINT_CELLS_PER_STUD`]).
    pub cells_per_stud: f32,
    /// Cells along X and Z (typically [`WEATHER_PRINT_SIZE`]).
    pub size: u32,
    /// `size * size` cells, row-major.
    pub cells: Vec<f32>,
    /// For each row, the `version` at which it last changed, so a renderer
    /// uploads only the rows that changed since the version it has.
    pub row_versions: Vec<u64>,
}

impl WeatherPrintCells {
    /// A cell's two numbers as the one `f32` it's kept as. An `f32` holds
    /// whole numbers up to 2^24 exactly.
    pub fn pack(press: u32, rim: u32) -> f32 {
        (press.min(WEATHER_PRINT_MOST) + rim.min(WEATHER_PRINT_MOST) * 4096) as f32
    }

    /// A cell's `(press, rim)`.
    pub fn unpack(cell: f32) -> (u32, u32) {
        let packed = cell as u32;
        (packed & 0xFFF, packed >> 12)
    }

    /// True when the map has valid dimensions and matching cell data.
    pub fn is_valid(&self) -> bool {
        let cells = (self.size as usize) * (self.size as usize);
        self.size > 0
            && self.size.is_multiple_of(4)
            && self.cells_per_stud > 0.0
            && self.cells_per_stud.is_finite()
            && self.origin[0].is_finite()
            && self.origin[1].is_finite()
            && self.cells.len() == cells
            && self.row_versions.len() == self.size as usize
    }
}

/// The same map with the same cells: its `key` and `version` say so, so the
/// megabyte of cells isn't compared.
impl PartialEq for WeatherPrintCells {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.version == other.version
    }
}

/// The most [`WaterRipple`]s drawn at once. Must match `MAX_WATER_RIPPLES`
/// in lighting.wgsl.
pub const MAX_WATER_RIPPLES: usize = 48;

/// A ring spreading on water from where something moved through its
/// surface, `age` seconds ago (water.wgsl's `water_ripples`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterRipple {
    /// Where it started, on the water's surface.
    pub center: Vec3,
    /// Seconds since it started; gone after [`WATER_RIPPLE_LIFE`].
    pub age: f32,
    /// How high its first crest is, in units (a few hundredths for a
    /// wading leg, a tenth or more for a boat).
    pub height: f32,
    /// How wide what made it is at the waterline, in units: a wider thing
    /// starts a wider ring with longer waves.
    pub size: f32,
}

/// How long a [`WaterRipple`] lasts, in seconds.
pub const WATER_RIPPLE_LIFE: f32 = 3.0;

/// The most [`WaterWake`]s drawn at once, and the most points of their
/// trails between them. Must match `MAX_WATER_WAKES` and
/// `MAX_WATER_WAKE_POINTS` in lighting.wgsl.
pub const MAX_WATER_WAKES: usize = 4;
pub const MAX_WATER_WAKE_POINTS: usize = 128;

/// How long a [`WaterWake`]'s trail shows, in seconds: its foam and waves
/// have faded by then.
pub const WATER_WAKE_LIFE: f32 = 200.0;

/// A boat's wake (water.wgsl's `water_wakes`): its hull's white water and
/// the waves it sends out in a V behind it, from where its leading end has
/// been. All in units, on the water's surface.
#[derive(Clone, Debug, PartialEq)]
pub struct WaterWake {
    /// Its leading end (its bow) now.
    pub bow: Vec3,
    /// The way it's going, along the water (or last went): X and Z, a unit
    /// long.
    pub heading: [f32; 2],
    /// Its length at the waterline, and its width (its beam).
    pub length: f32,
    pub beam: f32,
    /// How fast it goes, units a second.
    pub speed: f32,
    /// How hard its propellers stir the water behind it, 0 to 1: speeding
    /// up or slowing down, or holding against a slip.
    pub churn: f32,
    /// Where its bow has been, newest first (up to [`WATER_WAKE_LIFE`]
    /// seconds ago).
    pub trail: Vec<WakePoint>,
}

/// A place a [`WaterWake`]'s bow went through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WakePoint {
    pub at: Vec3,
    /// How many seconds ago.
    pub age: f32,
    /// How fast it went then, units a second.
    pub speed: f32,
}

/// The most [`PlantTouch`]es drawn at once. Must match `MAX_PLANT_TOUCHES`
/// in lighting.wgsl.
pub const MAX_PLANT_TOUCHES: usize = 32;

/// Something among plants that pushes them aside (lighting.wgsl's
/// `plant_touch_at`): an upright capsule along the ground from `from` to
/// `to` (world X and Z; the same for something standing still), between
/// world heights `bottom` and `top`, `radius` units round its line. Grass
/// blades and swaying plants' corners inside it, or near enough that their
/// tips reach it, bend away from its line; along a trail (`trodden`) they
/// lie over the way it went too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlantTouch {
    pub from: Vec2,
    pub to: Vec2,
    pub bottom: f32,
    pub top: f32,
    pub radius: f32,
    /// How hard it presses, 0 to 1: 1 while it's there, less as plants
    /// spring back after it's gone.
    pub strength: f32,
    /// A stretch of the trail something left as it went from `from` to
    /// `to`, rather than the thing itself.
    pub trodden: bool,
}

impl PlantTouch {
    /// Whether every value is a number and it presses at all.
    pub fn is_valid(&self) -> bool {
        self.from.is_finite()
            && self.to.is_finite()
            && self.bottom.is_finite()
            && self.top.is_finite()
            && self.top >= self.bottom
            && self.radius.is_finite()
            && self.radius > 0.0
            && self.strength.is_finite()
            && self.strength > 0.0
    }

    /// The level box round it, as (min X, min Z) and (max X, max Z).
    pub fn level_bounds(&self) -> (Vec2, Vec2) {
        let grow = Vec2::splat(self.radius);
        (self.from.min(self.to) - grow, self.from.max(self.to) + grow)
    }
}

/// The most [`WeatherBox`]es drawn at once. Must match `MAX_WEATHER_BOXES`
/// in lighting.wgsl.
pub const MAX_WEATHER_BOXES: usize = 8;

/// A box that sets the weather inside it by hand, in place of the shelter
/// found from roofs, interiors and painted cells ([`WeatherField`]): how
/// much of the world's wetness and snow ([`Weather`]) surfaces inside it
/// have. A porch that stays dry under open sky, or a shed the snow blows
/// into under its roof.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherBox {
    /// Turns world space to the box's own: units from its middle, along
    /// its sides.
    pub to_box: Mat4,
    /// Half its size, in units.
    pub half_size: Vec3,
    /// Units over which it fades across its faces, half outside them and
    /// half inside. 0 switches at the faces.
    pub blend: f32,
    /// How much of the world's wetness is inside, from 0 (dry) through 1
    /// (as wet as under open sky) to 2 (the result is held to fully wet).
    pub wetness: f32,
    /// How much of the world's snow lies inside, from 0 (none) through 1
    /// (as under open sky) to 2 (twice as deep; the cover is no whiter
    /// than whole).
    pub snow: f32,
}

impl Default for WeatherBox {
    /// A shelter 20 × 12 × 20 units around the origin: dry and bare inside.
    fn default() -> Self {
        Self {
            to_box: Mat4::IDENTITY,
            half_size: Vec3::new(10.0, 6.0, 10.0),
            blend: 1.0,
            wetness: 0.0,
            snow: 0.0,
        }
    }
}

/// Light that reaches every surface equally, standing in for light bounced
/// around the scene.
#[derive(Clone, Copy, Debug)]
pub struct AmbientLight {
    pub color: [f32; 3],
    pub intensity: f32,
    /// How strongly screen-space ambient occlusion darkens this light and
    /// the sky's in the corners and creases between solid items, from 0
    /// (not at all) to 2. 1 is normal. Only drawn while the graphics
    /// settings' ambient occlusion is on.
    pub occlusion: f32,
    /// How much a roof over a surface (the weather field's, `weather_field`)
    /// hides the sky's light and this light from it, from 0 (not at all) to
    /// 1 (Lighting's `SkyOcclusion`): rooms aren't lit as if they stood in
    /// the open where nothing else (light probes) says what lights them.
    pub sky_occlusion: f32,
}

/// A procedural sky: a gradient from the ground up through the horizon to
/// the top of the sky, with the sun in it. Surfaces are lit by it and metal
/// and glossy surfaces reflect it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sky {
    /// sRGB colors, like every color in the draw list.
    pub top_color: [f32; 3],
    pub horizon_color: [f32; 3],
    pub ground_color: [f32; 3],
    /// How strongly the sky lights and is reflected by surfaces. 0 leaves
    /// only the sun, the ambient light and point lights.
    pub environment_intensity: f32,
    /// A picture of the whole sky, drawn and reflected in place of the
    /// colors above while the reflection quality bakes environment maps.
    pub image: Option<SkyImage>,
    /// Air that scatters the sun's and moon's light, drawn and lit in
    /// place of the colors above (but not of an image).
    pub atmosphere: Option<Atmosphere>,
    /// How much of their light the colors above or an image give: 1 by
    /// day, less at night, so a sky picture darkens as the sun sets too
    /// (its colors stay the picture's). Not applied to an atmosphere, which
    /// works out its own.
    pub daylight: f32,
    /// How bright the stars are, from 0 (by day) to 1. Drawn over the
    /// colors or an atmosphere, never over an image.
    pub stars: f32,
    /// The ground round the camera's average albedo (linear), when the
    /// host works it out (`Lighting.GroundFromWorld`): the light it
    /// bounces up then stands in for `ground_color`'s, eased over a few
    /// seconds as the camera moves from one ground to another. `None`
    /// keeps `ground_color`'s.
    pub world_ground: Option<[f32; 3]>,
}

impl Default for Sky {
    fn default() -> Self {
        Self {
            top_color: [0.25, 0.5, 0.9],
            horizon_color: [0.63, 0.8, 0.95],
            ground_color: [0.35, 0.33, 0.3],
            environment_intensity: 0.6,
            image: None,
            atmosphere: None,
            daylight: 1.0,
            stars: 0.0,
            world_ground: None,
        }
    }
}

/// A high dynamic range picture of the whole sky, wrapped around the world
/// (equirectangular): left to right goes once around, with its middle
/// toward -Z and its edges toward +Z, and top to bottom from straight up to
/// straight down.
#[derive(Clone)]
pub struct SkyImage {
    /// Different for every image, so the renderer bakes each one once.
    pub key: u64,
    pub width: u32,
    pub height: u32,
    /// Linear light, which can be brighter than 1: red, green and blue for
    /// each pixel, rows from the top.
    pub rgb: Arc<Vec<f32>>,
}

impl fmt::Debug for SkyImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SkyImage #{} ({}×{})", self.key, self.width, self.height)
    }
}

impl PartialEq for SkyImage {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

/// A light at one point that shines on what's near it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub position: Vec3,
    pub color: [f32; 3],
    /// 1 is a modest lamp; the sun's intensity is 3 for comparison.
    pub brightness: f32,
    /// How far the light reaches, in units. It fades smoothly to nothing there.
    pub range: f32,
    /// `None` shines in every direction (a point light), `Some` in a cone.
    pub cone: Option<Cone>,
    /// `Some` for a rect light: it shines from a rectangle centered on
    /// `position`, out of its front only. Ignored with a `cone`.
    pub rect: Option<RectArea>,
    /// A point or spot light's bulb, in units (its `SourceRadius`): 0 shines
    /// from one point, as lights always did; bigger spreads its highlights
    /// over the bulb's reflection and wraps its light a little round what
    /// it lights. Unused by a rect light, whose size is its rectangle.
    pub radius: f32,
    /// `Some` if a point light (or a rect light) casts shadows (a
    /// PointLight's `Shadows`), from `position`. Only the nearest few to
    /// the camera do, as the graphics settings allow. A spot light's
    /// shadows are its cone's.
    pub point_shadows: Option<PointShadows>,
    /// The room in [`DrawList::lamp_rooms`] its light stays in, if it's
    /// in one: what lets its light out is the room's openings alone.
    /// `None` lights everything in its range, as lamps always did.
    pub room: Option<u32>,
    /// Which light it is from frame to frame (its Instance's), so a lamp
    /// keeps its shadow map while it holds one; 0 for one with no ID,
    /// known by where it is.
    pub id: u64,
    /// Carried or driven by a player (in a character, a Tool or a vehicle
    /// with a seat): a torch or headlights, which keep their shadow map
    /// whatever else is in view.
    pub carried: bool,
    /// Which surfaces show its highlight: [`Highlights::Everywhere`], as a
    /// real lamp, unless a studio splits a face's light from the eyes'
    /// catchlight.
    pub highlights: Highlights,
}

/// Which surfaces show a lamp's highlight. A portrait's big softbox lights
/// the face well but shows in each eye as a big square; a photographer
/// gives the eyes a small round catchlight of their own. So the softbox can
/// keep out of mirror-like surfaces, and a small lamp can light nothing but
/// a highlight on them. Mirror-like is roughness below about 0.2
/// (`MIRROR_ROUGHNESS` in lighting.wgsl): an eye (0.08), polished stone or
/// glass, not skin, cloth or hair (0.45 and up). Only surfaces see the
/// difference: fog, bounced light and the path tracer take the lamp as it
/// is, or not at all for [`Highlights::MirrorsOnly`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Highlights {
    /// On every surface, as a real lamp's.
    #[default]
    Everywhere,
    /// Not on mirror-like surfaces: it lights them as it did, without its
    /// reflection, and shines on rougher ones as before.
    NotOnMirrors,
    /// Only its reflection in mirror-like surfaces, and no other light: a
    /// catchlight.
    MirrorsOnly,
}

impl Highlights {
    /// How lighting.wgsl reads it (`Light.shadow.w`).
    pub(crate) fn code(self) -> f32 {
        match self {
            Highlights::Everywhere => 0.0,
            Highlights::NotOnMirrors => 1.0,
            Highlights::MirrorsOnly => 2.0,
        }
    }
}

/// The rectangle a rect light shines from, like a window or a softbox.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectArea {
    /// The way its front faces. Doesn't need to be normalized.
    pub direction: Vec3,
    /// Along its width, square to `direction`. Doesn't need to be
    /// normalized.
    pub right: Vec3,
    /// Its width (along `right`) and height, in units.
    pub width: f32,
    pub height: f32,
}

/// How a point light casts shadows, on every side of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointShadows {
    /// Units from the light before anything casts a shadow, along each
    /// world axis: +X, -X, +Y, -Y, +Z, -Z. So the part the light sits on
    /// doesn't shade everything on its side.
    pub near: [f32; 6],
}

/// The shape of a spot light's beam.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    /// The way the beam points. Doesn't need to be normalized.
    pub direction: Vec3,
    /// The full width of the beam, in degrees, from 1 to 179. The edge
    /// fades over the outer `softness` of it.
    pub angle_degrees: f32,
    /// How much of the beam's half angle, from its edge in, it fades over:
    /// 0 a hard edge, 1 fading all the way from its middle. A SpotLight's
    /// `ConeSoftness`; 0.2 (the outer fifth) is how every beam faded before
    /// there was a choice. The inner edge is the editor's inner cone.
    pub softness: f32,
    /// `Some` if the beam casts shadows (a SpotLight's `Shadows`). Only the
    /// nearest few to the camera do, as the graphics settings allow.
    pub shadows: Option<SpotShadows>,
}

/// How a spot light's beam casts shadows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpotShadows {
    /// Units along the beam before anything casts a shadow, so the part the
    /// light sits on doesn't shade its own beam.
    pub near: f32,
}

/// What's done to the scene after it's drawn in high dynamic range, where
/// brightness can go past 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PostProcessing {
    /// Off draws the scene as it is, with anything brighter than 1 clipped
    /// to white and no bloom.
    pub enabled: bool,
    /// Multiplies the scene's brightness before tone mapping. Not used
    /// while `auto_exposure` is on, which sets the exposure itself.
    pub exposure: f32,
    /// Exposure that follows how bright the scene is
    /// (`Lighting.AutoExposure`), or `None` for `exposure` as it is.
    pub auto_exposure: Option<AutoExposure>,
    /// The curve that brings bright light down to what a screen can show.
    pub tone_mapping: ToneMapping,
    pub bloom_enabled: bool,
    /// How much of the bloom is added to the scene.
    pub bloom_intensity: f32,
    /// Only light brighter than this blooms.
    pub bloom_threshold: f32,
}

impl Default for PostProcessing {
    fn default() -> Self {
        Self {
            enabled: true,
            exposure: 1.0,
            auto_exposure: None,
            tone_mapping: ToneMapping::Classic,
            bloom_enabled: true,
            bloom_intensity: 0.35,
            bloom_threshold: 1.0,
        }
    }
}

/// How automatic exposure adapts (`Lighting`'s `ExposureCompensation`,
/// `MinExposure`, `MaxExposure`, `ExposureAdaptationSpeed`,
/// `ExposureBrightenSpeed`, `ExposureDarkKeep` and `LocalExposure`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoExposure {
    /// Stops added to the exposure it picks: 1 twice as bright, -1 half.
    pub compensation: f32,
    /// How far it may darken a bright scene, in stops (0 or below).
    pub min_stops: f32,
    /// How far it may brighten a dark scene, in stops (0 or above).
    pub max_stops: f32,
    /// How quickly it follows a change: about this share of the way each
    /// second, more as the gap is larger (1 adapts mostly in a second).
    pub speed: f32,
    /// How quickly it brightens when the light falls (walking from the
    /// street into a forest or a house), in the same measure; 0 brightens
    /// at `speed`. Eyes darken in a moment and brighten slowly.
    pub brighten_speed: f32,
    /// The share of a dark scene's darkness it keeps, 0 to 1: 0 brings
    /// every scene to the key (as before 2026-12-06), 0.5 brightens a
    /// scene two stops under the key by one. A room or a deep forest stays
    /// darker than the street, as it does to an eye.
    pub dark_keep: f32,
    /// How much of the gap between the picture's bright and dark areas it
    /// evens out, 0 to 1 (local exposure): 0 exposes the whole picture
    /// alike (the default), 0.5 brings an area four stops brighter than the
    /// picture's mean two stops down and one four stops darker two up, each
    /// keeping its own detail. Bright snow beside a dark wood at night then
    /// shows both.
    pub local: f32,
    /// Automatic white balance, 0 (off, the default) to 1: how much of
    /// the light's colour, metered from the near-grey parts of the picture,
    /// is taken out, as eyes and cameras adapt to the light they're in
    /// (`Lighting.AutoWhiteBalance` and `WhiteBalanceStrength`). At most a
    /// stop either way, eased at `speed`.
    pub white_balance: f32,
}

impl Default for AutoExposure {
    fn default() -> Self {
        Self {
            compensation: 0.0,
            min_stops: -2.0,
            max_stops: 2.0,
            speed: 1.5,
            brighten_speed: 0.0,
            dark_keep: 0.0,
            local: 0.0,
            white_balance: 0.0,
        }
    }
}

/// Shadows cast by the sun. They're drawn only near the camera, in
/// cascades: the nearest part of the view gets the sharpest shadow map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadows {
    /// Off for low-end machines: nothing is drawn into a shadow map.
    pub enabled: bool,
    /// How far from the camera shadows reach, in units.
    pub distance: f32,
    /// How soft shadow edges are, from 0 (crisp everywhere) to 1 (very
    /// soft). Edges are always sharpest where a caster touches what it
    /// shades, and soften with the distance between them, like real ones.
    pub softness: f32,
}

impl Default for Shadows {
    fn default() -> Self {
        Self {
            enabled: true,
            distance: 150.0,
            softness: 0.2,
        }
    }
}

/// A group of nearby items kept between frames. A group no view reaches
/// is passed over whole, so a frame's cost follows what's near what it
/// sees and not everything painted. Never holds water.
#[derive(Clone, Debug)]
pub struct ItemChunk {
    /// The middle of a ball holding every item, as far as each can sway.
    pub center: Vec3,
    pub radius: f32,
    /// The farthest [`DrawItem::cull_distance`] of its items, or 0 if one
    /// of them is drawn at any distance.
    pub cull_distance: f32,
    pub items: Arc<[DrawItem]>,
}

impl ItemChunk {
    /// A group of `items`, its ball and reach worked out from them.
    pub fn of(items: Vec<DrawItem>) -> Self {
        let mut low = Vec3::splat(f32::INFINITY);
        let mut high = Vec3::splat(f32::NEG_INFINITY);
        let mut widest = 0.0f32;
        for item in &items {
            let (center, radius) = item.resting_ball();
            low = low.min(center);
            high = high.max(center);
            widest = widest.max(radius + item.sway.map_or(0.0, |sway| sway.reach()));
        }
        let unlimited = items.iter().any(|item| item.cull_distance <= 0.0);
        Self {
            center: (low + high) * 0.5,
            radius: (high - low).length() * 0.5 + widest,
            cull_distance: if unlimited {
                0.0
            } else {
                items
                    .iter()
                    .map(|item| item.cull_distance)
                    .fold(0.0, f32::max)
            },
            items: items.into(),
        }
    }
}

impl DrawItem {
    /// The ball its shape fills where it rests: every shape fits the
    /// 1×1×1 cube its transform scales.
    pub fn resting_ball(&self) -> (Vec3, f32) {
        let axes = [
            self.transform.x_axis.truncate(),
            self.transform.y_axis.truncate(),
            self.transform.z_axis.truncate(),
        ];
        let corner = axes[0].length_squared() + axes[1].length_squared() + axes[2].length_squared();
        (self.transform.w_axis.truncate(), corner.sqrt() * 0.5)
    }
}

#[derive(Clone, Debug)]
pub struct DrawItem {
    pub shape: Shape,
    /// Places the shape in the world. Shapes are 1×1×1 and centered on the
    /// origin, so the transform's scale is the size.
    pub transform: Mat4,
    pub material: Material,
    /// Units one copy of the textures covers, for a built-in shape. 0 keeps
    /// the mesh's own coordinates (imported models, and parts with no maps).
    pub uv_tile: f32,
    /// False draws the item without it casting a sun shadow. It is still
    /// shaded by other items' shadows.
    pub casts_shadow: bool,
    /// The same every frame for the same thing drawn, and different for
    /// every other (`scene` hashes the Instance's ID), so a mesh with
    /// levels of detail ([`MeshSource::lod`]) keeps its level and
    /// cross-fades when it switches. 0 is none: the level is picked afresh
    /// each frame, with no fade.
    pub id: u64,
    /// Units from the camera past which the item isn't drawn, fading out
    /// over the last tenth (painted foliage). 0 draws it at any distance.
    pub cull_distance: f32,
    /// How much bigger than it is the item counts as on screen when its
    /// level of detail is picked: 1 as it is, 2 keeps each finer level
    /// twice as far, below 1 drops to simpler ones sooner (a MeshPart's
    /// `DetailScale`; weapons POC E6). Nothing else uses it.
    pub lod_bias: f32,
    /// Where an animated mesh's joints are this frame: the GPU moves each
    /// corner by the joints it's weighted to ([`MeshSource::skin_joints`]).
    /// `None` draws the mesh as it is. Items posed alike share one `Arc`, so
    /// its joints are uploaded once.
    pub skin: Option<Arc<Skin>>,
    /// How the item sways in [`DrawList::wind`] (plants), or `None` to keep
    /// it still. Its shadow sways with it.
    pub sway: Option<Sway>,
    /// How it meets decals: a surface they land on, a character's, or a
    /// decal itself (see [`crate::DecalRole`]).
    pub decal_role: crate::DecalRole,
    /// Whether rain and snow reach its own surface (a part's
    /// `WeatherSurface`): as the weather field says, never, or always.
    pub weather: WeatherSurface,
}

/// Whether rain and snow reach a draw item's own surface, whatever the
/// weather field over it says (a part's `WeatherSurface`). Only the item's
/// own pixels: what it shelters (the ground under a roof) stays sheltered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WeatherSurface {
    /// As the weather field says: sheltered under a roof, open to the sky.
    #[default]
    Auto,
    /// Never: dry and bare, as in a room, even out in the open.
    Interior,
    /// Always: wet and snowed on, as in the open, even under a roof.
    Exterior,
    /// As `Exterior`, and drawn only while snow lies: a bank of snow
    /// heaped along a curb, round a tree or by a door, faded in (dithered,
    /// as an item at its cull distance) as the world's snow
    /// ([`Weather::snow`]) comes, and not drawn at all without it.
    SnowBank,
}

/// How a plant bends in the wind. Its corners move by their height above
/// `base`: not at all at the ground, most at `base + height`. A plant drawn
/// as several items gives each the same values, so its pieces bend as one.
///
/// What hangs (drapes, washing on a line) sways the other way up: a
/// negative `height`, with `base` where it hangs from, keeps its top still
/// and moves its foot most ([`Sway::hanging`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sway {
    /// The world height of the ground the plant stands on, in units (or of
    /// what a hanging thing hangs from).
    pub base: f32,
    /// How tall the plant is, in units. Negative for something that hangs
    /// that far down from `base`.
    pub height: f32,
    /// How far it gives: 1 is grass, which leans about a quarter of its
    /// height in a strong wind. 0 keeps it still.
    pub strength: f32,
    /// How far each corner shivers on top of the bend, in units (leaves on
    /// a branch), from 0 up to just under 1. Needs a `strength` above 0.
    pub flutter: f32,
}

impl Sway {
    /// The sway of something hanging `length` units down from `top` (a
    /// world height): its top stays put and its foot swings.
    pub fn hanging(top: f32, length: f32, strength: f32, flutter: f32) -> Self {
        Self {
            base: top,
            height: -length.abs(),
            strength,
            flutter,
        }
    }

    /// The farthest a corner can move from where it rests, in units, in a
    /// wind of any speed with something pushing through the plant (see
    /// `swayed` in shader.wgsl): [`wind_reach`](Self::wind_reach) and
    /// [`touch_reach`](Self::touch_reach).
    pub fn reach(&self) -> f32 {
        self.wind_reach() + self.touch_reach()
    }

    /// The farthest the wind alone moves a corner from where it rests, in
    /// units, at any speed.
    pub fn wind_reach(&self) -> f32 {
        if self.is_still() {
            0.0
        } else {
            self.height.abs() * self.strength * SWAY_REACH + self.flutter.max(0.0) * FLUTTER_REACH
        }
    }

    /// The farthest something pushing through the plant moves a corner
    /// aside, in units ([`PlantTouch`], shader.wgsl's `touched_plant`):
    /// [`TOUCH_REACH`] of its height. Nothing for what hangs or doesn't
    /// lean.
    pub fn touch_reach(&self) -> f32 {
        if self.is_still() || self.strength <= 0.0 || self.height <= 0.0 {
            0.0
        } else {
            self.height * TOUCH_REACH
        }
    }

    /// The farthest a corner moves from where it rests, in units, in a
    /// level wind of `speed` units a second: its lean and its flutter both
    /// grow with the wind as `swayed` in shader.wgsl has them.
    pub fn reach_in(&self, speed: f32) -> f32 {
        self.wind_reach() * (1.0 - (-speed.max(0.0) / SWAY_WIND).exp())
    }

    /// Whether the item doesn't move at all: neither leans nor flutters.
    pub fn is_still(&self) -> bool {
        !((self.strength > 0.0 || self.flutter > 0.0)
            && self.height.abs() > 0.0
            && self.base.is_finite())
    }
}

/// The most a plant of strength 1 leans, as a share of its height, with
/// its gusts and flutter at their strongest. Matches `swayed` in
/// shader.wgsl: its lean (at most `SWAY_LEAN`) times its gusts and flutter
/// (at most 1.2 + 0.15).
const SWAY_REACH: f32 = 0.25 * 1.35;
/// The wind speed, in units a second, at which a plant leans about two
/// thirds of the most it can. Matches `SWAY_WIND` in sway.wgsl.
const SWAY_WIND: f32 = 20.0;
/// The farthest something pushing through a plant moves a corner aside,
/// as a share of the plant's height. Matches `TOUCH_REACH` in shader.wgsl.
pub const TOUCH_REACH: f32 = 0.35;
/// The farthest a corner shivers per unit of [`Sway::flutter`]. Matches
/// `swayed` in shader.wgsl: two waves of at most 1 on each level axis and
/// 0.6 of one upward, about 1.2 together.
const FLUTTER_REACH: f32 = 1.3;

/// One pose of an animated mesh, for skinning on the GPU: how far it
/// leans toward each of its blend shapes ([`MeshSource::morphs`]), then
/// where each joint moves the corners weighted to it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skin {
    joints: Vec<Mat4>,
    /// The matching turn for normals (each joint's inverse transpose), so
    /// they stay perpendicular to stretched surfaces.
    normals: Vec<Mat3>,
    /// One weight per blend shape target ([`MorphView::target`] indexes
    /// them), applied before the joints. Empty for none.
    morph_weights: Vec<f32>,
    /// How strongly each of a face's wrinkle regions shows
    /// ([`SkinShading::wrinkles`]), in 255ths, or `None` for a skin whose
    /// model has no wrinkle map.
    wrinkles: Option<[u8; WRINKLE_REGIONS]>,
}

impl Skin {
    /// `joints` are from a corner's place in the mesh to its posed place,
    /// both in the mesh's own space (before the item's transform), in the
    /// order [`MeshSource::skin_joints`] indexes them.
    pub fn new(joints: Vec<Mat4>) -> Self {
        let normals = joints
            .iter()
            .map(|joint| Mat3::from_mat4(*joint).inverse().transpose())
            .collect();
        Self {
            joints,
            normals,
            morph_weights: Vec::new(),
            wrinkles: None,
        }
    }

    /// Leans the mesh toward its blend shapes by `weights` (one per
    /// target, [`MorphView::target`] order), before the joints move it.
    /// A skin with weights and no joints only morphs.
    pub fn set_morph_weights(&mut self, weights: &[f32]) {
        self.morph_weights.clear();
        self.morph_weights.extend_from_slice(weights);
    }

    pub fn morph_weights(&self) -> &[f32] {
        &self.morph_weights
    }

    /// Shows each of the face's wrinkle regions by `weights` (0 to 1, in
    /// the order the wrinkle map's region index counts them,
    /// [`SkinShading::wrinkles`]), or none with `None`. The weights ride
    /// with the pose, not the material, so a face that moves every frame
    /// keeps its one material.
    pub fn set_wrinkles(&mut self, weights: Option<&[f32; WRINKLE_REGIONS]>) {
        self.wrinkles = weights
            .map(|weights| weights.map(|weight| (weight.clamp(0.0, 1.0) * 255.0).round() as u8));
    }

    /// The wrinkle regions' weights in 255ths ([`Skin::set_wrinkles`]).
    pub fn wrinkles(&self) -> Option<&[u8; WRINKLE_REGIONS]> {
        self.wrinkles.as_ref()
    }

    /// Changes this to another pose, reusing its buffers: `normals` are
    /// `joints`' inverse transposes, already worked out by the caller (an
    /// animated model's pose keeps them). A host keeps one `Skin` per
    /// animated mesh and calls this each frame instead of [`Skin::new`].
    pub fn set_pose(&mut self, joints: &[Mat4], normals: &[Mat3]) {
        debug_assert_eq!(joints.len(), normals.len());
        self.joints.clear();
        self.joints.extend_from_slice(joints);
        self.normals.clear();
        self.normals.extend_from_slice(normals);
    }

    pub fn joints(&self) -> &[Mat4] {
        &self.joints
    }

    /// A copy of this pose with every joint in `squashed` (indices into
    /// [`joints`](Self::joints)) shrinking what it moves to `point`, in the
    /// mesh's own space: corners wholly on those joints all land there, so
    /// their triangles have no area and draw nothing, and corners partly on
    /// them are drawn that much of the way toward it. A first-person
    /// player's camera sees their body this way without its head. Normals
    /// and blend shapes are kept; indices past the joints are passed over.
    pub fn with_joints_squashed(&self, squashed: &[usize], point: Vec3) -> Self {
        let mut skin = self.clone();
        let squash = Mat4::from_translation(point) * Mat4::from_scale(Vec3::ZERO);
        for &joint in squashed {
            if let Some(matrix) = skin.joints.get_mut(joint) {
                *matrix = squash;
            }
        }
        skin
    }

    pub(crate) fn normals(&self) -> &[Mat3] {
        &self.normals
    }
}

/// What to draw: a built-in mesh, each fitting the 1×1×1 cube centered on
/// the origin, or a mesh of the caller's (an imported model).
#[derive(Clone, Debug)]
pub enum Shape {
    Block,
    Sphere,
    /// Lies along the X axis, with flat ends at x = ±0.5.
    Cylinder,
    /// A ramp: full bottom and back (+Z) faces, and a slope rising from the
    /// bottom front edge to the top back edge.
    Wedge,
    /// A corner wedge: full bottom face, rising to a point at the top back
    /// right corner (+X, +Y, +Z).
    CornerWedge,
    /// Uploaded to the GPU the first time it's drawn, and kept while it's
    /// drawn. `Arc` shares one copy of the data between draw items.
    Mesh(Arc<dyn MeshSource>),
}

/// Built-in shapes are equal by kind, meshes by [`MeshSource::key`].
impl PartialEq for Shape {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Shape::Mesh(a), Shape::Mesh(b)) => a.key() == b.key(),
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

/// Triangles to draw that the caller owns, such as part of an imported
/// model. Like the built-in shapes, they should fit the 1×1×1 cube centered
/// on the origin; the draw item's transform sizes them.
///
/// A trait, so callers hand over their own data without copying it each frame.
/// [`MeshSource::anchors`] of a corner that moves with its own blend shapes.
pub const NO_ANCHOR: u32 = u32::MAX;

/// Whether `mesh` is a hairstyle's strands ([`MeshSource::anchors`]).
pub fn is_strands(mesh: &dyn MeshSource) -> bool {
    !mesh.anchors().is_empty()
}

/// `mesh`, or for strands its first simpler copy that isn't strands (the
/// hairstyle's own mesh): what's drawn of it where strands can't be, such
/// as in the ray traced scene or a picture made on the CPU.
pub fn without_strands(mesh: &Arc<dyn MeshSource>) -> Option<&Arc<dyn MeshSource>> {
    if !is_strands(mesh.as_ref()) {
        return Some(mesh);
    }
    (1..=mesh.lod_count())
        .filter_map(|level| mesh.lod(level))
        .find(|copy| !is_strands(copy.as_ref()))
}

pub trait MeshSource: Send + Sync {
    /// The same for the same mesh, and different for every other mesh: the
    /// renderer keeps one GPU copy per key.
    fn key(&self) -> u64;
    fn positions(&self) -> &[[f32; 3]];
    /// One per position, one unit long.
    fn normals(&self) -> &[[f32; 3]];
    /// Texture coordinates, one per position, or empty for none. (0, 0) is
    /// the top left of the texture.
    fn uvs(&self) -> &[[f32; 2]];
    /// Tangents for normal maps, one per position, or empty for none: the
    /// direction texture coordinate U grows along the surface (one unit
    /// long), and in `w` 1 or -1, the side of the normal the texture's "up"
    /// is on (`cross(normal, tangent) * w` points up the texture).
    fn tangents(&self) -> &[[f32; 4]] {
        &[]
    }
    /// Three per triangle, counter-clockwise seen from outside.
    fn indices(&self) -> &[u32];
    /// How big the mesh was before its corners were fitted into the unit
    /// box (a model's own size, `Model::size`), or 1 each way for a mesh
    /// that wasn't (the default). Snow tells which of its faces look up by
    /// it (`snow_caps::ledges`): fitted, a wide low model's gentle slopes
    /// turn steep (a roof's ridge tiles stood bare in the snow).
    fn native_size(&self) -> [f32; 3] {
        [1.0; 3]
    }
    /// A plant's packed data per corner (foliage W3, ADR-0053), one per
    /// position, or empty for none (the default): `[0]` how open it is to
    /// the sky (1 open, darker deep in a crown), `[1]` how much of the
    /// wind's lean it takes (0 stays put, 1 the whole lean, in place of
    /// leaning by height), `[2]` how much of its item's flutter it takes,
    /// and `[3]` a shade mask (a leaf's tint, bark's weathering). Each is 0
    /// to 1; outside that is clamped.
    fn foliage(&self) -> &[[f32; 4]] {
        &[]
    }
    /// One per position, or empty: where water gathers on the mesh (a
    /// road's surface and curbs, from its model's `COLOR_0` marked
    /// `axcenity_lowness`). `[0]` how low the corner lies, 0 (the crown)
    /// to 1 (a curb's foot, the dip round a manhole), where rain puddles
    /// first; `[1]` how worn by wheels it is; the rest unused. Each is 0
    /// to 1; outside that is clamped. Left out for a mesh with
    /// [`foliage`](Self::foliage).
    fn lowness(&self) -> &[[f32; 4]] {
        &[]
    }
    /// For an animated mesh, one per position: up to 4 joints of the
    /// item's [`Skin`] the corner moves with, and in [`skin_weights`] how
    /// much each counts (all 0 for a corner that never moves). Empty for a
    /// mesh that isn't animated, which is the default.
    ///
    /// [`skin_weights`]: MeshSource::skin_weights
    fn skin_joints(&self) -> &[[u16; 4]] {
        &[]
    }
    fn skin_weights(&self) -> &[[f32; 4]] {
        &[]
    }
    /// How many blend shapes move this mesh's corners ([`MeshSource::morph`]).
    /// A mesh with none keeps the default.
    fn morph_count(&self) -> usize {
        0
    }
    /// Blend shape `index` (below [`MeshSource::morph_count`]): the corners
    /// it moves and how, at weight 1. An item's [`Skin`] says how far it
    /// leans toward each target.
    fn morph(&self, index: usize) -> Option<MorphView<'_>> {
        let _ = index;
        None
    }
    /// For a hairstyle's strands (`docs/rendering/hair.md`, "Strands"), one
    /// per position: the corner of this mesh whose blend shapes the corner
    /// moves with, or [`NO_ANCHOR`] for one that moves with its own. The
    /// corners with anchors are the strands' (drawn wider than they are,
    /// at least about a pixel, by their tangent's `w`); those without come
    /// first and are drawn by no triangle. Empty for a mesh without strands,
    /// which is the default.
    fn anchors(&self) -> &[u32] {
        &[]
    }
    /// Changes when the corners do (an animated, posed mesh), with the same
    /// key and indices: the renderer then rewrites its copy's corners in
    /// place. A mesh that never changes keeps the default.
    fn version(&self) -> u64 {
        0
    }
    /// How many simpler copies of this mesh there are ([`MeshSource::lod`]).
    /// A mesh with none keeps the default.
    fn lod_count(&self) -> usize {
        0
    }
    /// Simpler copy `level` of this mesh (1 is the first), with fewer
    /// triangles than the level before, drawn in its place when it's small
    /// on screen: the renderer asks only for the level it draws. Each copy
    /// has its own key, fits the same box, and has no copies of its own.
    /// Asked for once per draw, so keep the copies rather than making one
    /// each time.
    fn lod(&self, level: usize) -> Option<&Arc<dyn MeshSource>> {
        let _ = level;
        None
    }
    /// What stands in for this mesh where it's far and the picture can't
    /// tell (a model's `_PROXY` objects): the farthest shadow cascade and
    /// the ray traced scene use it in place of an item drawn at
    /// [`STAND_IN_LEVEL`] or a simpler copy. A mesh with none keeps the
    /// default. Asked for once per draw, so keep the stand-in rather than
    /// making one each time.
    fn stand_in(&self) -> StandIn<'_> {
        StandIn::Own
    }
    /// This mesh's triangles in clusters, simpler and simpler, with the
    /// error each level makes (docs/rendering/virtual-geometry.md): where
    /// the GPU can draw them, the camera draws only the clusters fine
    /// enough for the pixels they cover, in place of the simpler copies.
    /// Its indices point into this mesh's corners. A mesh with none keeps
    /// the default, as do the simpler copies.
    fn clusters(&self) -> Option<&Arc<crate::clusters::ClusterMesh>> {
        None
    }
}

/// The level of detail ([`MeshSource::lod`]) from which a mesh's
/// [`MeshSource::stand_in`] takes its place in the farthest shadow cascade
/// (by its size in that map) and in the ray traced scene (by the level the
/// camera draws it at).
pub const STAND_IN_LEVEL: usize = 2;

/// What stands in for a mesh far away ([`MeshSource::stand_in`]).
#[derive(Clone, Copy, Default)]
pub enum StandIn<'a> {
    /// Nothing: its own mesh, or the simpler copy it's drawn with.
    #[default]
    Own,
    /// This mesh, drawn with the item's material (a cut-out's holes too):
    /// it fits the same box and has no copies or stand-in of its own.
    Mesh(&'a Arc<dyn MeshSource>),
    /// This stand-in of another of the same model's meshes covers this one
    /// too (a tree's bark stand-in covers its trunk's base): left out where
    /// stand-ins are used, once that one is on the GPU.
    Covered(&'a Arc<dyn MeshSource>),
}

/// One blend shape of a mesh, as the caller holds it: the corners it moves,
/// in rising order, and how far each moves (and how its normal changes) at
/// weight 1, in the mesh's own space.
#[derive(Clone, Copy, Debug)]
pub struct MorphView<'a> {
    /// Which of the [`Skin::morph_weights`] leans the mesh toward it.
    pub target: u16,
    pub corners: &'a [u32],
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
}

/// An image the caller owns, to put on a surface ([`Material`]'s textures).
pub trait TextureSource: Send + Sync {
    /// The same for the same image, and different for every other image.
    fn key(&self) -> u64;
    /// Width and height in pixels.
    fn size(&self) -> (u32, u32);
    /// 4 bytes per pixel (red, green, blue, alpha), rows from the top.
    /// Color textures (base color, emission) are sRGB-encoded like the
    /// colors; the others hold plain values (128 is 0.5).
    fn rgba(&self) -> &[u8];
    /// Its mip levels made ahead in BC7 blocks (a cooked texture), largest
    /// first (at [`size`](Self::size)), each half the last, down to 1×1.
    /// Surface textures are uploaded from these when the GPU reads BC7,
    /// with no mips to make and a quarter of the bytes; otherwise, and
    /// when this is empty (the default), from [`rgba`](Self::rgba), which
    /// must still work.
    fn bc7_levels(&self) -> &[Vec<u8>] {
        &[]
    }
    /// The `level`th of [`bc7_levels`](Self::bc7_levels) decoded to RGBA
    /// like [`rgba`](Self::rgba), and not kept: the renderer reads a leaf
    /// cut-out's levels with it, on a thread of its own, to keep its
    /// coverage as it's drawn smaller (`renderer/cut_out_levels.rs`).
    /// `None` (the default) when it can't, and the renderer works the levels
    /// out from [`rgba`](Self::rgba) instead.
    fn bc7_level_rgba(&self, _level: usize) -> Option<Vec<u8>> {
        None
    }
    /// A normal map's mip levels made ahead in BC5 blocks, red and green
    /// only, like [`bc7_levels`](Self::bc7_levels) otherwise. Blue is
    /// worked out from them when drawn (`MapsUniform::specular`'s y), so
    /// give these only for a texture used as a [`NormalMap`], with a key of
    /// its own. Uploaded like BC7 levels, which come first if both are
    /// given.
    fn bc5_levels(&self) -> &[Vec<u8>] {
        &[]
    }
    /// How many of the largest levels [`bc7_levels`](Self::bc7_levels) or
    /// [`bc5_levels`](Self::bc5_levels) leave out: they start that many
    /// levels down from [`size`](Self::size). 0 (the default) when they
    /// hold every level. The renderer reads the rest with
    /// [`read_left_out`](Self::read_left_out) when a view wants them.
    fn levels_left_out(&self) -> u32 {
        0
    }
    /// The left-out levels from `from` on, largest first, read from
    /// storage, or `None` if they can't be. Slow: the renderer calls it on
    /// a thread of its own.
    fn read_left_out(&self, _from: u32) -> Option<Vec<Vec<u8>>> {
        None
    }
    /// Whether its texels are values to read exactly rather than a picture
    /// (a water surface's ground map, [`crate::WaterGround`]): then it's
    /// drawn at its own size whatever the texture quality, and the texture
    /// budget never shrinks it.
    fn exact(&self) -> bool {
        false
    }
}

// So `Shape` and `Material` can derive `Debug`, which needs every field to
// be printable. Only the key is shown: the data could be huge.
impl fmt::Debug for dyn MeshSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Mesh #{}", self.key())
    }
}

impl fmt::Debug for dyn TextureSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (width, height) = self.size();
        write!(f, "Texture #{} ({width}×{height})", self.key())
    }
}

/// Physically based material fields. Presets such as plastic or metal are
/// just values for these.
#[derive(Clone, Debug)]
pub struct Material {
    pub base_color: [f32; 3],
    /// Multiplies `base_color` and `opacity`, placed by the mesh's texture
    /// coordinates.
    pub base_color_texture: Option<Arc<dyn TextureSource>>,
    /// 0 for non-metals such as plastic, 1 for metal.
    pub metalness: f32,
    /// 0 is mirror-smooth, 1 is fully matte.
    pub roughness: f32,
    /// Light the surface gives off by itself.
    pub emissive: [f32; 3],
    /// 1 is solid, 0 is invisible. Anything below 1 is blended over what's
    /// behind it.
    pub opacity: f32,
    /// Pixels whose opacity (with the texture's) is below this aren't drawn
    /// at all, for cut-out leaves and fences. 0 cuts nothing.
    pub alpha_cutoff: f32,
    /// More textures, placed like `base_color_texture`.
    pub maps: TextureMaps,
    /// Multiplies the texture coordinates, after [`DrawItem::uv_tile`]: 2
    /// repeats the textures twice as often.
    pub uv_scale: [f32; 2],
    /// Turns the scaled texture coordinates around their origin, in
    /// radians, as glTF's `KHR_texture_transform` does (counter-clockwise
    /// in the texture, which turns the image clockwise).
    pub uv_rotation: f32,
    /// Added to the texture coordinates last, in copies of the texture:
    /// 0.5 shifts the textures by half.
    pub uv_offset: [f32; 2],
    /// Draws the backs of triangles too, lit like their fronts (leaves,
    /// paper, cloth). Off, backs aren't drawn at all.
    pub double_sided: bool,
    /// For a terrain chunk: its blended layers, which replace everything
    /// above but `opacity` (terrain is always solid).
    pub terrain: Option<TerrainSurface>,
    /// A WGSL `surface` function that works out the item's surface in
    /// place of the standard one (a material file's shader). One with an
    /// error draws in glowing magenta checks, and is reported once
    /// ([`crate::TextureRenderer::take_shader_errors`]).
    pub surface_shader: Option<crate::SurfaceShader>,
    /// Values its surface shader reads with `parameter(i)` (a material
    /// file's `parameters`, in name order), so materials that differ only
    /// in them share the shader's pipelines. Unused ones are 0.
    pub surface_parameters: [[f32; 4]; SURFACE_PARAMETERS],
    /// Draws the item as water (a material file's `water`): waves, what's
    /// under it seen through it, reflections and foam, in place of the
    /// standard surface and any surface shader. Its `base_color` tints
    /// what's seen through it. Draw it on [`crate::water_surface`] so the
    /// waves have corners to move.
    pub water: Option<crate::Water>,
    /// What lies under its water, which calms its waves where it's
    /// shallow (a WaterVolume's ground map). Without one, the depth is
    /// read from what's on the screen.
    pub water_ground: Option<crate::WaterGround>,
    /// How far up from the ground a terrain it stands in blends over it,
    /// in units (a part's `TerrainBlend`): the terrain's own look covers
    /// it where it meets the ground and fades out over this height, so a
    /// rock or a wall seems to grow out of the ground rather than stand
    /// on it. Only a solid, still item of the standard material blends
    /// (renderer/terrain_blend.rs); 0, the default, blends nothing.
    pub terrain_blend: f32,
    /// How it's lit. Water and terrain ignore it.
    pub shading: Shading,
    /// How much light from behind passes through it, from 0 (none) to 1,
    /// for thin things like leaves. Only the standard shading has it.
    pub translucency: f32,
    /// What lets light through (`translucency` above 0) is thin cloth (an
    /// awning, a blind, a lampshade: a material file's `translucency`), lit
    /// as a drape is whether or not it hangs, never as a leaf: no crown,
    /// no leaf green in the light through it, no Season.
    pub thin_cloth: bool,
    /// Thin cloth that's glass (a material file's `glass`): its colour is
    /// the light through it, its face keeping almost none of the light on
    /// it but its gloss (shader.wgsl's `lit_thin_cloth`, `THIN_GLASS_DIFFUSE`).
    pub thin_glass: bool,
    /// A leaf (`translucency` above 0) with a sheen of its own, such as
    /// ivy: lit as a leaf even when it hangs, at its own roughness rather
    /// than a leaf's least.
    pub glossy_leaf: bool,
    /// A leaf that stays on all year (needles, holly): Lighting's `Season`
    /// neither turns nor drops it. A glossy leaf is taken as one too.
    pub evergreen: bool,
    /// How much earlier (up to 1) or later (down to -1) a deciduous leaf's
    /// species turns its autumn colours than the Season says (twice as far
    /// along at 1, half at -1). It drops its leaves with the rest.
    pub season_shift: f32,
    /// A clear varnish over the surface (car paint, lacquered wood): 0 is
    /// none, 1 a whole coat. The coat reflects light and the sky sharply,
    /// on its own smooth normal (normal maps bump only what's under it),
    /// and dims what's under it by what it reflects. Standard shading
    /// only; water and terrain ignore it.
    pub clear_coat: f32,
    /// How blurred the coat's reflection is: 0 mirror-smooth, 1 matte.
    pub clear_coat_roughness: f32,
    /// For a wire's tube, its radius in units (0: not a wire). Far away,
    /// where the tube would be thinner than a pixel and break into dots,
    /// it's drawn a pixel wide and blended by how much of that pixel the
    /// real wire covers (shader.wgsl's `wire_spread`), so it stays a smooth
    /// line that thins into the sky; it's drawn with the see-through items
    /// for that, and still casts a solid shadow. The mesh's normals must
    /// point out from the tube's middle. A solid material of the standard
    /// shading only.
    pub wire_radius: f32,
    /// How brightly it shines straight back toward a light near the eye
    /// (sign sheeting, lane studs, reflectors), 0 (none) to 1: lamps
    /// close to the camera, such as a car's headlights, light it up many
    /// times over; the sun only a little. Standard shading only
    /// (`docs/rendering/retroreflection.md`).
    pub retroreflection: f32,
    /// A line around its silhouette (an inverted hull), for solid items.
    /// Water and terrain ignore it.
    pub outline: Option<Outline>,
    /// How its maps hide that they repeat. Standard shading only.
    pub variety: Variety,
    /// How weathered it looks (a Weathering over it): moss, damp, rust,
    /// peeling paint and grime laid over the surface by where it is
    /// (`aging.wgsl`). Standard shading only; leaves, water and terrain
    /// ignore it.
    pub aging: Option<Aging>,
    /// The inside of a mouth (a character's teeth, gums and tongue): the
    /// deeper behind the lips, the less light reaches it, as the lips and
    /// cheeks keep it out. Standard shading only (`docs/rendering/skin.md`).
    pub mouth_shade: Option<MouthShade>,
}

/// How the inside of a mouth darkens with depth ([`Material::mouth_shade`]):
/// behind `front` along the mesh's own +Z (forward), in its units, as
/// bright as it is to `from` behind it (the front teeth), then darker, to
/// `darkest` of the light from `to` behind it on. Its ambient light,
/// probes and reflections (as occlusion) take all of that; light from the
/// sun and lamps a share of it and, like a crack's micro-shadowing, less
/// the more head-on it arrives, so a lamp shining straight into an open
/// mouth still lights the teeth it reaches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MouthShade {
    pub darkest: f32,
    pub front: f32,
    pub from: f32,
    pub to: f32,
}

/// How a [`Material`]'s maps hide that they repeat across a big surface
/// (`docs/rendering/pipeline.md`, "Hiding repeats"). Both 0 (the
/// default) reads the maps as they are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Variety {
    /// 0 to 1: each stretch of the surface (a few copies of the maps
    /// across) reads every map from another place of them, the stretches
    /// blending into each other, so no copy lines up with the next. Only
    /// moved, never turned, so wood grain keeps its direction; but joints
    /// (bricks, tiles, planks) would no longer line up, so those leave it
    /// at 0. It reads each map twice.
    pub shuffle: f32,
    /// 0 to 1: lighter and darker patches over the surface, by where it is
    /// in the world (about 30 units across), so a wall or a floor isn't one
    /// even tone. Joints stay where they are.
    pub patches: f32,
}

/// A Weathering's look on one material (`docs/rendering/weathering.md`):
/// the share of the surface each covers where it's most likely, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aging {
    /// Green moss and lichen on what faces up, near the ground and in
    /// cracks, where water stays.
    pub moss: f32,
    /// Darker, damp masonry and wood rising from the ground.
    pub damp: f32,
    /// Rust on metallic pixels, from edges, cracks and the ground up.
    pub rust: f32,
    /// Paint flaked off, showing what's under it (`wood_under`).
    pub peel: f32,
    /// Dirt streaked down walls by the rain, splashed up near the ground
    /// and settled in cracks and under shelter.
    pub grime: f32,
    /// The ground's height (world units) that damp and splash rise from:
    /// the bottom of what the Weathering is in. `None`: the item's own
    /// bottom.
    pub ground: Option<f32>,
    /// How high damp rises from the ground, in units.
    pub damp_height: f32,
    /// Moves every patch, so two things don't age alike.
    pub seed: f32,
    /// Bare grey wood under the paint, not pale plaster.
    pub wood_under: bool,
    /// Painted sheet steel under the paint: no flakes, rust kept to its
    /// edges and foot (with `rust`'s share), even where it isn't metallic.
    pub steel_under: bool,
    /// The way that wood's grain runs (world, either way along it), as
    /// long as half its piece is along it: paint on wood cracks along and
    /// across the grain into small flakes, each board losing its own share
    /// and more near its ends, and the bare wood shows grain lines and
    /// cracks along it. `None`: round flakes, as on plaster.
    pub grain: Option<[f32; 3]>,
}

impl Aging {
    /// Whether it changes nothing.
    pub fn is_none(&self) -> bool {
        self.moss <= 0.0
            && self.damp <= 0.0
            && self.rust <= 0.0
            && self.peel <= 0.0
            && self.grime <= 0.0
    }
}

/// A material's outline: its item is drawn again behind itself, back faces
/// only, pushed out along its normals by the same number of pixels however
/// far away it is (`docs/rendering/stylized.md`). Smooth meshes (spheres,
/// characters) get an unbroken line; a hard-edged one opens at its corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    /// In pixels of a view 1080 pixels tall, scaled with the view's height
    /// (and never under one pixel). 0 draws none.
    pub width: f32,
    /// sRGB, drawn as it is (unlit, but fogged).
    pub color: [f32; 3],
}

impl Default for Outline {
    fn default() -> Self {
        Self {
            width: 2.0,
            color: [0.0; 3],
        }
    }
}

/// How a [`Material`] is lit. Every model takes the same lights, shadows,
/// fog and post-processing, in the same pass
/// (`docs/rendering/stylized.md`).
#[derive(Clone, Debug, Default)]
pub enum Shading {
    /// Physically based (the default).
    #[default]
    Standard,
    /// The surface's color (and glow) as it is, whatever the light.
    Unlit,
    /// Cel shading: see [`Toon`].
    Toon(Toon),
    /// Skin: light spreads under the surface and comes back out softened
    /// and redder, with two specular lobes. See [`SkinShading`].
    Skin(SkinShading),
    /// Hair cards: light along the strands, a white highlight shifted
    /// toward the root, a coloured one toward the tip and light through
    /// from behind. See [`HairShading`].
    Hair(HairShading),
    /// Fabric: a sheen that brightens at grazing angles and an optional
    /// anisotropic highlight. See [`ClothShading`].
    Cloth(ClothShading),
}

/// Hair shading (characters' `hair` model, ADR-0036;
/// `docs/rendering/hair.md`): a Marschner-style model (Karis's
/// approximation, SIGGRAPH 2016) lit along the strand, not the surface's
/// normal. The strand runs along the texture's +V, or as its `flow` map
/// says. Its colour is the material's, moved along the two-pigment
/// absorption curve by `melanin` and `redness` (and by the root, tip and
/// streak values, where `data` says a pixel is a root, a tip or a
/// streak). Every value at its neutral setting draws the material as
/// made. A cut-out hair card is drawn with hashed alpha under TAA and
/// with graded coverage under MSAA.
#[derive(Clone, Debug)]
pub struct HairShading {
    /// The card atlas's data, placed like the base colour map and read as
    /// plain values: red root (0) to tip (1), green a value per strand or
    /// card (0 to 1, varies the highlights' shift), blue the streak mask,
    /// alpha the strands' own ambient occlusion. It takes the metalness
    /// map's place (hair isn't metal). `None`: halfway along every strand,
    /// no streaks, no occlusion of its own.
    pub data: Option<Arc<dyn TextureSource>>,
    /// The strands' direction in the card's tangent space (red along the
    /// texture's U, green along its V, each 0.5 + 0.5 × the direction),
    /// from root to tip. It takes the specular map's place. `None`: along
    /// +V.
    pub flow: Option<Arc<dyn TextureSource>>,
    /// Darker (to 1) or lighter (to -1) than the material's colour, along
    /// the melanin absorption curve: absorption times 8 at 1, an eighth at
    /// -1.
    pub melanin: f32,
    /// More (to 1) or less (to -1) pheomelanin than the colour has: red to
    /// ash.
    pub redness: f32,
    /// A dye's colour (sRGB) and how much of the natural colour it
    /// replaces, 0 to 1.
    pub dye: [f32; 3],
    pub dye_amount: f32,
    /// Lighter toward the tips, 0 to 1 (a melanin offset down to -1.5 at
    /// the tip).
    pub tip_lightening: f32,
    /// A melanin offset at the root (-1 to 1, 0 none), fading out over
    /// `root_length` of the strand (0 to 1).
    pub root_melanin: f32,
    pub root_length: f32,
    /// How much of the streak mask shows, 0 to 1, and the streaks'
    /// melanin offset (-1 lighter to 1 darker).
    pub streaks: f32,
    pub streak_melanin: f32,
    /// The secondary (coloured) highlight's strength, 1 as made, 0 to 2.
    pub secondary: f32,
    /// Multiplies the cuticle's tilt, which shifts the highlights along
    /// the strand: 0 to 2, 1 human hair's.
    pub shift: f32,
    /// Multiplies the colour after melanin and dye (sRGB; white leaves it).
    pub tint: [f32; 3],
    /// A shell over something solid (a hair cap, or cards lying on the
    /// scalp): its light fades out over the solid's terminator, by the
    /// mesh's own (outward) normal, so light from behind the head doesn't
    /// come through it. A single-sided hair material is always one; a
    /// double-sided one is one when its file says so (glTF `extras`
    /// `axcenity_hair_shell: true`). Loose cards (a ponytail's, flyaways)
    /// aren't, so light from behind comes through them.
    pub shell: bool,
}

impl Default for HairShading {
    fn default() -> Self {
        Self {
            data: None,
            flow: None,
            melanin: 0.0,
            redness: 0.0,
            dye: [1.0; 3],
            dye_amount: 0.0,
            tip_lightening: 0.0,
            root_melanin: 0.0,
            root_length: 0.15,
            streaks: 0.0,
            streak_melanin: 0.0,
            secondary: 1.0,
            shift: 1.0,
            tint: [1.0; 3],
            shell: false,
        }
    }
}

/// Cloth shading (characters' `cloth` model, ADR-0036;
/// `docs/rendering/cloth.md`): the material's diffuse and specular light
/// under a sheen layer (the Charlie distribution with Neubelt's
/// visibility, as glTF's `KHR_materials_sheen` defines it), which
/// brightens toward grazing angles and takes from the layer under it what
/// it reflects. The specular highlight can be stretched along a direction
/// (anisotropic GGX), for satin, silk and brushed fibres.
#[derive(Clone, Debug)]
pub struct ClothShading {
    /// The sheen's colour (sRGB); black draws none.
    pub sheen_colour: [f32; 3],
    /// How wide the sheen spreads, 0 to 1 (Charlie's roughness).
    pub sheen_roughness: f32,
    /// How much the highlight stretches, -1 to 1: positive along the
    /// direction, negative across it, 0 none.
    pub anisotropy: f32,
    /// Turns the direction from the texture's U (the mesh's tangent), in
    /// radians, counter-clockwise.
    pub anisotropy_rotation: f32,
}

impl Default for ClothShading {
    fn default() -> Self {
        Self {
            sheen_colour: [0.0; 3],
            sheen_roughness: 0.5,
            anisotropy: 0.0,
            anisotropy_rotation: 0.0,
        }
    }
}

/// Skin shading (characters' `skin` model, ADR-0036;
/// `docs/rendering/skin.md`). Its diffuse light is lit by a blurred copy of
/// the normal map (a pore is smaller than the distance light travels under
/// skin) and spread across the line where light ends by a table
/// pre-integrated from human skin's diffusion profile, further in red than
/// in green and blue; its shadows' edges are redder too. Its specular
/// light is two GGX lobes (a sharp and a broad one) on the full normal
/// map, widened where the normal changes faster than a pixel can show, so
/// pores don't glitter. Metalness and the specular map are left out: skin
/// reflects 2.8% head-on, in white.
#[derive(Clone, Debug)]
pub struct SkinShading {
    /// How far light spreads under the surface, as a multiple of human
    /// skin's at the engine's scale (a unit is 0.35 m): 0 spreads none
    /// (diffuse light is Lambert's, on the full normal map), 2 twice as
    /// far.
    pub scatter: f32,
    /// A second normal map placed like the material's own, blended with it
    /// by `normal_blend` before anything is lit: a body's defined one
    /// (lean and muscular, as the retired realistic base had), the
    /// material's own being the
    /// smooth one. It takes the specular map's place, and is read at the
    /// own map's scale and green convention.
    pub defined_normal: Option<Arc<dyn TextureSource>>,
    /// 0 draws the material's own normal map, 1 `defined_normal`, and
    /// between them a blend. Without a `defined_normal` it changes nothing.
    pub normal_blend: f32,
    /// Makeup and markings (ADR-0042), drawn into the albedo and roughness
    /// before light: `None` draws the skin as made.
    pub layers: Option<Box<SkinLayers>>,
    /// A second colour map placed like the material's own and how much of
    /// it shows (0 to 1, in linear light): a skin between two photographed
    /// ages (ADR-0048). It takes the occlusion map's place, so a skin with
    /// an occlusion map of its own draws its colour map alone.
    pub second_colour: Option<(Arc<dyn TextureSource>, f32)>,
    /// A face's wrinkles (`docs/rendering/skin.md`, wrinkles): fine folds
    /// that show as its expression moves the skin, each region by its
    /// weight in the pose ([`Skin::set_wrinkles`]). `None` draws none.
    pub wrinkles: Option<Wrinkles>,
}

/// How many wrinkle regions a face has: eight places (the forehead in
/// three, between the brows, the nose, beside the nose, the eye's outer
/// corner, under the eye), each on two sides.
pub const WRINKLE_REGIONS: usize = 16;

/// A face's wrinkle map ([`SkinShading::wrinkles`]), placed like the
/// material's base colour map. Red and green hold each wrinkle's slope at
/// full strength in tangent space (0.5 flat, 0 and 1 `slope` either way),
/// blue which region a texel belongs to (`15 × (r + 1)` for region `r`, 0
/// for none; the nearest texel's, never blended), and alpha how much of
/// the light its crease takes at full strength. It takes the specular map's place,
/// so a skin with a defined normal map draws no wrinkles.
#[derive(Clone, Debug)]
pub struct Wrinkles {
    pub map: Arc<dyn TextureSource>,
    /// The slope red and green 0 and 1 stand for.
    pub slope: f32,
}

impl Default for SkinShading {
    fn default() -> Self {
        Self {
            scatter: 1.0,
            defined_normal: None,
            normal_blend: 0.0,
            layers: None,
            second_colour: None,
            wrinkles: None,
        }
    }
}

/// How many makeup layers [`SkinLayers::makeup`] holds, in the order they
/// are drawn: foundation, blush, eyeshadow, eyeliner, lip colour, brow
/// fill.
pub const SKIN_MAKEUP_LAYERS: usize = 6;

/// A skin's makeup and markings (ADR-0042, `docs/rendering/skin.md`):
/// three masks placed like the base colour map, one layer to a channel,
/// and each layer's values. Drawn in the order of the skin references:
/// markings in the skin (freckles, moles, a scar), then makeup over it
/// from foundation up to brow fill, all under the specular light. The
/// masks take the metalness, emissive and opacity maps' places, which
/// skin with layers doesn't read.
#[derive(Clone, Debug)]
pub struct SkinLayers {
    /// Foundation, blush, eyeshadow, eyeliner (red to alpha); lips, brow
    /// fill, scar (red to blue); freckles, their ranks, moles, their
    /// ranks. Read as plain values, not sRGB.
    pub masks: [Arc<dyn TextureSource>; 3],
    /// In drawing order (see [`SKIN_MAKEUP_LAYERS`]).
    pub makeup: [Makeup; SKIN_MAKEUP_LAYERS],
    pub freckles: Spots,
    pub moles: Spots,
    /// How much of the scar's mask shows, 0 to 1.
    pub scar: f32,
}

/// One makeup layer: off at opacity 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Makeup {
    /// Its colour (sRGB, as written); `None` is the skin's own tone, the
    /// albedo blurred (foundation that evens the tone).
    pub colour: Option<[f32; 3]>,
    /// How much it covers where its mask is whole, 0 to 1.
    pub opacity: f32,
    /// Its roughness where it covers; `None` keeps the skin's.
    pub roughness: Option<f32>,
}

/// A marking made of spots: each spot of the mask has a rank, and the
/// spots whose rank, offset by `seed`, is below `amount` show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spots {
    /// The share of the spots shown, 0 to 1.
    pub amount: f32,
    /// How dark they are, 0 to 1.
    pub opacity: f32,
    /// Which spots show, 0 to 1: the description's seed times the golden
    /// ratio, its fraction.
    pub seed: f32,
}

/// Toon shading: each light's share (how squarely it falls, times its
/// shadow) is cut into flat bands, with a rim light around the outline and
/// a sharp highlight. Metalness and roughness are left out.
#[derive(Clone, Debug)]
pub struct Toon {
    /// How many bands from dark to fully lit, at least 1 (two-tone).
    pub steps: u32,
    /// An image whose colors, left to right along its middle row, are the
    /// light from none to full, in place of `steps`. sRGB, read without
    /// blending its pixels. It takes the specular map's place, so a toon
    /// material has no specular map.
    pub ramp: Option<Arc<dyn TextureSource>>,
    /// 0 is a hard edge between bands (the shadow's too), 1 a smooth blend.
    pub softness: f32,
    /// How bright the rim light is, 0 for none.
    pub rim: f32,
    /// How big the highlight is, 0 for none, 1 a wide one.
    pub highlight: f32,
}

impl Default for Toon {
    fn default() -> Self {
        Self {
            steps: 3,
            ramp: None,
            softness: 0.05,
            rim: 0.3,
            highlight: 0.2,
        }
    }
}

/// How many values a surface shader can read with `parameter(i)`
/// ([`Material::surface_parameters`]).
pub const SURFACE_PARAMETERS: usize = 8;

impl Material {
    /// Whether it's a leaf Lighting's `Season` turns and drops: a standard
    /// one that lets light through, neither glossy nor evergreen (shader.wgsl's
    /// `deciduous_leaf`).
    pub fn is_deciduous_leaf(&self) -> bool {
        self.water.is_none()
            && matches!(self.shading, Shading::Standard)
            && self.translucency > 0.0
            && !self.glossy_leaf
            && !self.evergreen
    }
}

impl Default for Material {
    fn default() -> Self {
        Self {
            base_color: [0.64, 0.64, 0.64],
            base_color_texture: None,
            metalness: 0.0,
            roughness: 0.5,
            emissive: [0.0, 0.0, 0.0],
            opacity: 1.0,
            alpha_cutoff: 0.0,
            maps: TextureMaps::default(),
            uv_scale: [1.0, 1.0],
            uv_rotation: 0.0,
            uv_offset: [0.0, 0.0],
            double_sided: false,
            terrain: None,
            surface_shader: None,
            surface_parameters: [[0.0; 4]; SURFACE_PARAMETERS],
            water: None,
            water_ground: None,
            terrain_blend: 0.0,
            shading: Shading::Standard,
            translucency: 0.0,
            thin_cloth: false,
            thin_glass: false,
            glossy_leaf: false,
            evergreen: false,
            season_shift: 0.0,
            clear_coat: 0.0,
            clear_coat_roughness: 0.05,
            wire_radius: 0.0,
            retroreflection: 0.0,
            outline: None,
            variety: Variety::default(),
            aging: None,
            mouth_shade: None,
        }
    }
}

/// The textures of a material besides its base color. Each is optional;
/// without one, the material's own value is used everywhere.
#[derive(Clone, Debug)]
pub struct TextureMaps {
    /// Bumps and grooves, as surface directions.
    pub normal: Option<NormalMap>,
    /// Multiplies [`Material::metalness`].
    pub metalness: Option<ChannelMap>,
    /// Multiplies [`Material::roughness`].
    pub roughness: Option<ChannelMap>,
    /// How much ambient light reaches each point: 1 everywhere, 0 deep in
    /// cracks. Sunlight isn't affected.
    pub occlusion: Option<ChannelMap>,
    /// How strongly `occlusion` darkens, from 0 (not at all) to 1.
    pub occlusion_strength: f32,
    /// sRGB colors that multiply [`Material::emissive`].
    pub emissive: Option<Arc<dyn TextureSource>>,
    /// Replaces the base color texture's alpha as the opacity (which still
    /// multiplies [`Material::opacity`]).
    pub opacity: Option<ChannelMap>,
    /// How strongly non-metal parts reflect, per color, as plain values:
    /// 0.5 is the usual 4% of light, 0 none, 1 twice that. For older
    /// materials' specular maps.
    pub specular: Option<Arc<dyn TextureSource>>,
    /// Light is high: drawn as depth by parallax occlusion mapping near
    /// the camera, `parallax_depth` units from its lightest to its
    /// darkest. Standard shading only, and only without an `opacity` map
    /// (it's read in that map's place).
    pub height: Option<ChannelMap>,
    pub parallax_depth: f32,
    /// Fine grain up close, repeated many times over the other maps
    /// (`DetailMap`). Standard shading only, and only without a
    /// `specular` map (it's read in that map's place).
    pub detail: Option<DetailMap>,
}

/// A detail map: a small texture tiled many times over a material's own
/// maps, so a surface seen up close keeps fine grain (wood fibres, pores
/// in stone, the weave of cloth) where its own maps have blurred. It's
/// packed as Unity HDRP's detail maps are: red is brightness (0.5 changes
/// nothing; below darkens, above brightens), green the normal's Y, blue
/// smoothness (0.5 changes nothing; above is smoother) and alpha the
/// normal's X. Its smaller mipmaps fade it out by themselves (they
/// average to no change), so it shows only where it's fine enough to.
#[derive(Clone, Debug)]
pub struct DetailMap {
    pub texture: Arc<dyn TextureSource>,
    /// How many times it repeats over one copy of the other maps.
    pub tiling: f32,
    /// 0 changes nothing, 1 as painted, up to 2.
    pub strength: f32,
}

impl Default for TextureMaps {
    fn default() -> Self {
        Self {
            normal: None,
            metalness: None,
            roughness: None,
            occlusion: None,
            occlusion_strength: 1.0,
            emissive: None,
            opacity: None,
            specular: None,
            height: None,
            parallax_depth: 0.0,
            detail: None,
        }
    }
}

/// A tangent-space normal map: red is the U direction, green the texture's
/// "up", blue straight out of the surface, each from 0 (-1) to 255 (+1).
#[derive(Clone, Debug)]
pub struct NormalMap {
    pub texture: Arc<dyn TextureSource>,
    /// Scales how far the normals tip (1 as authored, 0 flat).
    pub scale: f32,
    /// True for maps whose green points down the texture (DirectX's
    /// convention) rather than up (OpenGL's and glTF's).
    pub flip_green: bool,
}

/// One channel of a texture, used as a number from 0 to 1.
#[derive(Clone, Debug)]
pub struct ChannelMap {
    pub texture: Arc<dyn TextureSource>,
    pub channel: Channel,
    /// Use 1 minus the value: a glossiness or smoothness map as roughness.
    pub invert: bool,
}

/// A color channel of a texture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Channel {
    #[default]
    Red,
    Green,
    Blue,
    Alpha,
}

/// One terrain chunk's material: up to eight layers, blended by weights
/// that vary across the chunk. The mesh's texture coordinates place the
/// weight textures; the layers' own textures are placed in the world.
#[derive(Clone, Debug)]
pub struct TerrainSurface {
    /// Shared by every chunk of the terrain.
    pub layers: Arc<TerrainLayers>,
    /// The weights of layers 1 to 4 (red, green, blue, alpha) and 5 to 8,
    /// as plain values adding up to 1 at each texel.
    pub weights: [Arc<dyn TextureSource>; 2],
    /// The chunk's ground heights, which what stands on it blends into it
    /// by ([`Material::terrain_blend`]). `None` blends nothing into it.
    pub ground: Option<TerrainGround>,
}

/// A terrain chunk's ground, sample for sample, for what stands on it to
/// blend into it ([`Material::terrain_blend`]).
#[derive(Clone, Debug)]
pub struct TerrainGround {
    /// Each sample's height, from 0 at [`TerrainLayers::height_range`]'s
    /// first to 1 at its second, in 24 bits ([`terrain_ground_texel`]).
    /// Texel (0, 0) is the chunk's first sample (the one its weights'
    /// first texel is), rows from the lowest world Z. Read
    /// [exactly](TextureSource::exact).
    pub heights: Arc<dyn TextureSource>,
    /// The world X and Z of texel (0, 0)'s sample, and the units between
    /// samples along X and Z.
    pub origin: [f32; 2],
    pub cell: [f32; 2],
}

/// A [`TerrainGround::heights`] texel for `height` (0 to 1): red the
/// highest 8 of its 24 bits, then green, then blue; alpha 255.
pub fn terrain_ground_texel(height: f32) -> [u8; 4] {
    let bits = (height.clamp(0.0, 1.0) * 16_777_215.0).round() as u32;
    [(bits >> 16) as u8, (bits >> 8) as u8, bits as u8, 255]
}

/// A grass layer (`GrassLayer` in a Terrain, foliage plan G1–G2): ground
/// cover the GPU places around the camera and draws each frame, grass
/// tufts mixed with broadleaf weeds, flowers, seed heads and dead brush.
/// Its ground is the terrain's own, sample for sample.
#[derive(Clone, Debug)]
pub struct GrassField {
    /// The same for the same layer from frame to frame.
    pub id: u64,
    /// The [`TerrainLayers::id`] of the terrain it grows in, whose ground
    /// takes on the grass's colour where the grass thins out with distance
    /// (`under_grass` in terrain.wgsl). 0 for none.
    pub terrain: u64,
    pub ground: Arc<GrassGround>,
    pub look: GrassLook,
}

/// Where a grass layer grows: a grid of samples over the ground.
#[derive(Clone, Debug, Default)]
pub struct GrassGround {
    /// Changes whenever `samples` (or anything else here) does, so the GPU
    /// copy is sent again only then.
    pub key: u64,
    pub samples_x: u32,
    pub samples_z: u32,
    /// The world X and Z of sample (0, 0), and units between samples.
    pub origin: [f32; 2],
    pub cell: [f32; 2],
    /// The lowest and highest ground, world Y.
    pub height_range: [f32; 2],
    /// Row by row (X fastest): the ground's world Y, then how much grows
    /// there from 0 to 1. Written as -1 minus that when the cell from the
    /// sample to +X and +Z is a hole, so nothing grows in it.
    pub samples: Vec<[f32; 2]>,
    /// Row by row beside `samples`: how far the grass there is mown, 0
    /// (its full height) to 255 (cut to nothing). Empty when none of it
    /// is, as for a terrain nothing mowed.
    pub mown: Vec<u8>,
    /// Row by row, on a grid `edge_split` times finer than `samples`'
    /// (`(samples_x - 1) * edge_split + 1` a row, from the same corner):
    /// how far (units, seen from above) each spot is from the nearest
    /// part that keeps the grass off, below 0 under one (minus how far in
    /// from its edge). Between spots it's read as a slope, so the grass
    /// stops at a part's very edge rather than at the last sample short
    /// of it. Empty when no part is near.
    pub edge: Vec<f32>,
    /// How many spots of `edge` a side each of `samples`' cells has (0 is
    /// read as 1).
    pub edge_split: u32,
}

/// How a grass layer looks. Lengths in units; colors sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrassLook {
    /// A tuft's height, and a blade's width at its foot.
    pub blade_height: f32,
    pub blade_width: f32,
    /// Tufts a square unit where it grows fully.
    pub density: f32,
    /// 0 to 1: gathers it into thick patches with bare ground between,
    /// `clump_size` units across.
    pub clumping: f32,
    pub clump_size: f32,
    /// 0 to 1: how far blades lean out, and how much they bend over.
    pub lean: f32,
    pub curvature: f32,
    /// How far it gives in the wind: 1 is grass (as `Sway::strength`).
    pub wind_response: f32,
    pub root_color: [f32; 3],
    pub tip_color: [f32; 3],
    /// Dead and dry blades' color.
    pub dry_color: [f32; 3],
    /// How strong its colors are: 1 as picked, 0 grey (the dry and flower
    /// colors change less); and how bright, 1 as picked. Saturation is
    /// below 1 by default, which tones a layer's green down to sit with the
    /// rest of a scene (2026-12-04: grass was brighter and greener than
    /// anything round it; 0.75 with brightness 0.9 went murky).
    pub saturation: f32,
    pub brightness: f32,
    /// 0 to 1: how much each patch's tone and hue drift.
    pub color_variation: f32,
    /// 0 to 1: how much of it has dried (dead blades, browned tips),
    /// varying in patches.
    pub dryness: f32,
    /// 0 to 1: how much light comes through a blade.
    pub translucency: f32,
    /// 0 to 1 each: shares of the tufts that are broadleaf weeds, flowers,
    /// seed heads and dead brush, each gathered in its own patches.
    pub weeds: f32,
    pub flowers: f32,
    pub seed_heads: f32,
    pub dead_brush: f32,
    /// The color of the flowers that aren't white or yellow.
    pub flower_color: [f32; 3],
    /// Where it's mown to a lawn, whether the mower's passes show as
    /// stripes of lighter and darker green, and which way they run
    /// (degrees from the world's X axis toward Z).
    pub mowing_stripes: bool,
    pub stripe_angle: f32,
    /// The farthest it's drawn, in units.
    pub max_distance: f32,
    /// The same seed and ground give the same layout.
    pub seed: u32,
}

impl Default for GrassLook {
    /// A wild meadow.
    fn default() -> Self {
        Self {
            blade_height: 1.4,
            blade_width: 0.045,
            density: 12.0,
            clumping: 0.45,
            clump_size: 6.0,
            lean: 0.45,
            curvature: 0.5,
            wind_response: 1.0,
            root_color: [0.16, 0.22, 0.08],
            tip_color: [0.42, 0.52, 0.2],
            dry_color: [0.66, 0.58, 0.4],
            saturation: 0.85,
            brightness: 1.0,
            color_variation: 0.5,
            dryness: 0.15,
            translucency: 0.35,
            weeds: 0.08,
            flowers: 0.04,
            seed_heads: 0.04,
            dead_brush: 0.04,
            flower_color: [0.55, 0.38, 0.72],
            mowing_stripes: false,
            stripe_angle: 0.0,
            max_distance: 200.0,
            seed: 1,
        }
    }
}

/// Wind ripples on a terrain layer: small, irregular crests across the way
/// the wind blew, drawn in the shader over the layer's own maps (sand,
/// snow, a beach). Two or three sizes on top of one another, broken up and
/// forking, gone on steep and sheltered (lee) faces, and faded out by
/// pixel size, so they never shimmer far off (terrain_ripples.wgsl).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ripples {
    /// 0 to 1: how deep they are; 0 draws none. At 1 a crest stands about
    /// an eighth of `scale` above its trough.
    pub strength: f32,
    /// Units from one crest to the next of the main ripples.
    pub scale: f32,
    /// The way the wind that made them blew, in degrees around the up
    /// axis, as the landscape generator's dune direction: 0 blows toward
    /// +X, 90 toward +Z. Crests run across it, gentle on the side it came
    /// from and steeper on the side it went to.
    pub direction_degrees: f32,
    /// 0 to 1: how irregular they are: bent crests, crests that fork and
    /// end, patches where they fade.
    pub breakup: f32,
    /// Degrees from flat past which they're gone (they fade over the last
    /// ten): a slip face's sand slides, it holds no ripples.
    pub max_slope_degrees: f32,
}

impl Ripples {
    /// None drawn: every layer's until a creator asks for them.
    pub const OFF: Ripples = Ripples {
        strength: 0.0,
        scale: 0.4,
        direction_degrees: 0.0,
        breakup: 0.5,
        max_slope_degrees: 28.0,
    };

    /// Whether any are drawn.
    pub fn is_on(&self) -> bool {
        self.strength > 0.0
    }
}

impl Default for Ripples {
    fn default() -> Self {
        Self::OFF
    }
}

/// What a terrain is drawn with, besides each chunk's weights.
#[derive(Clone, Debug)]
pub struct TerrainLayers {
    /// The same for the same terrain from frame to frame, so its GPU copy
    /// is updated in place.
    pub id: u64,
    /// Changes whenever anything else here does.
    pub key: u64,
    /// At most eight; more are left out.
    pub layers: Vec<TerrainLayer>,
    pub view: TerrainView,
    /// The world Y of the bottom and top of the terrain's height range,
    /// for the Height view.
    pub height_range: [f32; 2],
    /// The world X and Z of the terrain's corner, and the units between
    /// samples, for the Grid view.
    pub grid_origin: [f32; 2],
    pub grid_cell: [f32; 2],
    /// Placed in the item's mesh's own space, not the world's: a painted
    /// part's layers (`SurfacePaint`), which go where the part goes and
    /// tile along each of its sides. Its mesh must be at the part's size
    /// (the transform only turns and moves it). Snow doesn't lift it.
    pub on_mesh: bool,
    /// A painted part's Weathering ([`Aging`], aging.wgsl's `aged_by`),
    /// one per layer in order: each layer's shares, blended as its paint
    /// is, and the place (ground, damp height, seed, what's under the
    /// paint) from the first. Empty for none, as on a terrain.
    pub aging: Vec<Aging>,
    /// How far each of the terrain's samples is from its water, for its
    /// layers' [`TerrainLayer::shore_wetness`]; `None` when no layer uses
    /// it or the terrain has no water.
    pub shore: Option<Arc<ShoreField>>,
}

/// How each sample of a terrain lies against the terrain's nearest water
/// (its flood and painted water): its ground's height above that water's
/// surface (below 0 under it) and how far off the water is across the
/// ground, both in units. Samples with no water within `reach` are
/// [`ShoreField::DRY`] above it and `reach` off.
#[derive(Clone, Debug, PartialEq)]
pub struct ShoreField {
    /// Changes whenever anything here does.
    pub key: u64,
    pub samples_x: u32,
    pub samples_z: u32,
    /// The world X and Z of sample (0, 0), and units between samples.
    pub origin: [f32; 2],
    pub cell: [f32; 2],
    /// How far across the ground water is looked for, in units.
    pub reach: f32,
    /// Row by row (X fastest): height above the water, units to it.
    pub samples: Vec<[f32; 2]>,
}

impl ShoreField {
    /// The height above water of a sample with none within reach.
    pub const DRY: f32 = 1.0e4;
}

/// How a terrain is shown: shaded, or one of the editor's views of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TerrainView {
    #[default]
    Shaded,
    /// Colored by height, blue low to white high.
    Height,
    /// Colored by steepness, green flat to red steep.
    Slope,
    /// Each layer in its own color, blended by its weights.
    Weights,
    /// Shaded, with lines along the grid of samples.
    Grid,
}

/// One material layer of a terrain. Maps are optional, as on other
/// materials; without one, the plain value is used everywhere.
#[derive(Clone, Debug)]
pub struct TerrainLayer {
    /// An sRGB tint that multiplies the base color texture.
    pub color: [f32; 3],
    pub base_color_texture: Option<Arc<dyn TextureSource>>,
    pub normal: Option<NormalMap>,
    /// Multiply `metalness` and `roughness`.
    pub metalness_map: Option<ChannelMap>,
    pub roughness_map: Option<ChannelMap>,
    pub occlusion: Option<ChannelMap>,
    /// Light is high: where layers meet, the higher one shows through.
    pub height: Option<ChannelMap>,
    pub metalness: f32,
    pub roughness: f32,
    /// Units one copy of the textures covers.
    pub tile_size: f32,
    /// The textures' turn around the up axis.
    pub rotation_degrees: f32,
    /// Also project the textures from the sides, for cliffs.
    pub triplanar: bool,
    /// 0 to 1: how much a larger, turned copy is mixed in to hide repeats.
    pub anti_tiling: f32,
    /// 0 to 1: how much its colour, saturation and roughness drift in
    /// patches tens of units across, so a field isn't one flat tone (RP4).
    pub macro_variation: f32,
    /// Units above the nearest water ([`TerrainLayers::shore`]) the ground
    /// stays damp: darker toward the top of the band, then glossy wet mud
    /// at the waterline, with an uneven edge. 0 keeps it dry.
    pub shore_wetness: f32,
    /// An sRGB tint it takes under that water (algae, silt), more with
    /// depth; white leaves it as it is.
    pub submerged_color: [f32; 3],
    /// 0 to 1: how sharply its height map decides where it meets others.
    pub height_blend: f32,
    /// Units its height map's darkest point sits below its lightest,
    /// drawn as depth by parallax occlusion mapping near the camera; 0
    /// draws it flat.
    pub parallax_depth: f32,
    /// Wind ripples drawn over its own maps (terrain_ripples.wgsl);
    /// [`Ripples::OFF`] draws none.
    pub ripples: Ripples,
    /// Its sRGB color in the Weights view.
    pub debug_color: [f32; 3],
    /// Read at the mesh's own texture coordinates, which a painted part's
    /// mesh carries in its tangents' `xy` already placed by its material,
    /// in place of placing it by position (`tile_size`, `rotation_degrees`
    /// and `triplanar` are then not used): the part's own look under its
    /// paint, drawn as it is without paint.
    pub mesh_uv: bool,
}
