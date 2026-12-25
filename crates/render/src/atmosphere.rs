//! Light scattered by the air: the sky an `Atmosphere` draws in place of the
//! gradient, and the color it gives the sun's light.
//!
//! A physically based model of Earth's air (after Hillaire, "A Scalable and
//! Production Ready Sky and Atmosphere Rendering Technique", 2020): air
//! molecules scatter blue light more than red (Rayleigh), dust and haze
//! scatter every color alike and mostly forward (Mie), and ozone absorbs a
//! little orange. Light from the sun that reaches a point of the air is
//! looked up in a precomputed transmittance table ([`Air`]); the sky along
//! each direction is the sun's and moon's light scattered toward the viewer
//! along that ray, once straight from the light and, from a second table,
//! after it has been scattered any number of times before (Hillaire's
//! multiple scattering, section 5.5). It runs on the CPU, only when the sky changes, and the
//! renderer draws the result as a sky image (`renderer/atmosphere_sky.rs`).
//!
//! Distances are in kilometres, and the geometry is in `f64`: a point on
//! the ground is 6360 km from the planet's middle, which `f32` can't place
//! to the metre.

use glam::Vec3;

/// The planet's radius and the top of its air, in km.
const GROUND_RADIUS: f64 = 6360.0;
const TOP_RADIUS: f64 = 6460.0;
/// How strongly air molecules scatter red, green and blue, per km at the
/// ground, and the height over which their density falls by e, in km.
/// Green is Earth's at 550 nm (Hillaire 2020's). Red and blue are what the
/// 1/λ⁴ of molecules gives each of the screen's colours over daylight's
/// whole spectrum (CIE 1931 matching functions, a 6,504 K sun, sRGB):
/// taken at one wavelength each, 680 and 440 nm, as until 2026-12-25, the
/// sky's light was much bluer than skylight is, and a white wall in the
/// shade drew blue (the coordinator's check against open shade).
const RAYLEIGH_SCATTERING: [f64; 3] = [7.130e-3, 13.558e-3, 32.247e-3];
const RAYLEIGH_HEIGHT: f64 = 8.0;
/// How strongly dust and haze scatter and absorb (every color alike), per
/// km at the ground, and the height over which they thin by e.
const MIE_SCATTERING: f64 = 3.996e-3;
const MIE_ABSORPTION: f64 = 0.444e-3;
const MIE_HEIGHT: f64 = 1.2;
/// How much more of the light dust scatters forward than back.
const MIE_FORWARD: f64 = 0.8;
/// How strongly ozone absorbs red, green and blue at its thickest, 25 km up,
/// thinning to nothing 15 km above and below.
const OZONE_ABSORPTION: [f64; 3] = [0.650e-3, 1.881e-3, 0.085e-3];
/// The height of the air above which the sky is seen with `altitude` 1, in km.
const VIEWER_HEIGHT: f64 = RAYLEIGH_HEIGHT;
/// The lowest the viewer stands, in km (2 m), so rays along the horizon
/// don't graze the ground.
const LOWEST_VIEWER: f64 = 0.002;
/// Steps along each ray through the air.
const TRANSMITTANCE_STEPS: u32 = 40;
const SKY_STEPS: u32 = 16;
/// The transmittance table's size: heights, and angles from straight up.
const TABLE_HEIGHTS: usize = 32;
const TABLE_ANGLES: usize = 256;
/// Scales the scattered light to the scene's: a noon sky about as bright
/// as the default gradient's. Until 2026-12-25 light scattered more than
/// once was left out and stood in this scale (4), so the sky's own light
/// was spread as single scattering spreads it: too dark round a low sun
/// and the twilight sky away from it, which drew a sunset deep red all
/// over (Paul: "not sure why it starts looking so red").
/// Now 2.6, so the clear sky lights the ground as brightly as it did with
/// 4 and single scattering (its light is a little bluer, as light
/// scattered again by air is).
const SKY_BRIGHTNESS: f32 = 2.6;
/// The multiple scattering table's size: heights by the sun's cosine from
/// straight up, as Hillaire's (32 × 32).
const MULTIPLE_HEIGHTS: usize = 32;
const MULTIPLE_ANGLES: usize = 32;
/// Each entry gathers the light scattered toward it from this many
/// directions round it (a grid of this many squared on the sphere), each
/// marched in `MULTIPLE_STEPS`.
const MULTIPLE_DIRECTIONS: usize = 8;
const MULTIPLE_STEPS: u32 = 20;
/// How much of the light reaching the ground it sends back up into the air
/// (a grassy, earthy ground's albedo, as Hillaire's).
const GROUND_ALBEDO: f64 = 0.3;

/// The air an `Atmosphere` draws the sky with, and where the sun and moon
/// are in it. A plain description: the renderer works out the sky from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atmosphere {
    /// Toward the sun and the moon. They don't need to be normalized.
    pub sun_direction: Vec3,
    pub moon_direction: Vec3,
    /// How bright the sun is (as `Sun::intensity`), and the moon's light as
    /// a share of the sun's.
    pub sun_intensity: f32,
    pub moon_brightness: f32,
    /// How thick the air is: 1 is Earth's, 0 none.
    pub density: f32,
    /// How high in the air the sky is seen from, from 0 (the ground) to 1
    /// (one height of the air up, where the sky above darkens).
    pub altitude: f32,
    /// Multiplies the whole sky's light (linear red, green and blue: 1 leaves
    /// it as it is).
    pub tint: [f32; 3],
    /// Multiplies the sky's light away from the sun, fading to no change
    /// toward it.
    pub decay: [f32; 3],
    /// Brightens the glow around the sun: 0 as the model has it.
    pub glare: f32,
    /// Extra dust and haze: 0 as Earth's air has it, 1 twice as much.
    pub haze: f32,
    /// How thick the air between the camera and what it sees is, for the
    /// distance haze (aerial perspective, RP6): 1 is the sky's air (at
    /// `AIR_METRES_PER_STUD`), 0 none, 10 ten times as much. 0.5 by default:
    /// on the PC's Desert Homestead stills 1 turned the far range lavender
    /// and 0.5 kept the ridges' detail while they still stepped back.
    pub aerial_perspective: f32,
    /// Light from a town or a lit shore below, cast up onto the air low
    /// in the sky (light pollution: linear red, green and blue at the
    /// horizon, fading out by `NIGHT_GLOW_HEIGHT` up). Black, by default,
    /// adds none. It's in the sky by day too, where it's lost in the
    /// daylight.
    pub night_glow: [f32; 3],
    /// How far the air's reddening of the sun's light goes, in its own
    /// light and in the sky it lights: 1 as the air makes it, 0 none (a
    /// white sun at any height, as bright), 2 twice as deep (an Atmosphere's
    /// `SunsetWarmth`). The sun's brightness through the air stays the
    /// same; only its color moves (`warmed`).
    pub sunset_warmth: f32,
}

/// How far up the sky (a direction's height, its y) the night glow fades
/// by `e`: about 7 degrees, as a town's glow hangs low over it.
const NIGHT_GLOW_HEIGHT: f32 = 0.12;

impl Default for Atmosphere {
    fn default() -> Self {
        Self {
            sun_direction: Vec3::new(0.5, 1.0, 0.25),
            moon_direction: Vec3::new(-0.5, -1.0, -0.25),
            sun_intensity: 3.0,
            moon_brightness: 0.08,
            density: 1.0,
            altitude: 0.0,
            tint: [1.0; 3],
            decay: [1.0; 3],
            glare: 0.0,
            haze: 0.0,
            aerial_perspective: 0.5,
            night_glow: [0.0; 3],
            sunset_warmth: 1.0,
        }
    }
}

/// How many metres of the sky's air a unit of the distance haze stands
/// for. A unit is 0.28 m, but nothing is drawn past 5000 units (1.4 km),
/// where Earth's air would take away only 5% of the blue: a landscape in
/// units is a smaller copy of a real one, so its air is thickened to
/// match, about 30% of the blue and 10% of the red at 5000 units.
const AIR_METRES_PER_STUD: f64 = 2.0;

impl Atmosphere {
    /// How much of the red, green and blue light coming from what the
    /// camera sees the air takes away per unit near the ground: molecules
    /// and dust at `density` and `haze` (scattered away or absorbed), times
    /// `aerial_perspective`. What it takes away is made up by the sky's own
    /// light along that way, so far things fade into the sky behind them.
    pub fn haze_extinction(&self) -> Vec3 {
        let (_, _, lost) = self.medium().at(0.0);
        let scale =
            AIR_METRES_PER_STUD / 1000.0 * f64::from(self.aerial_perspective).clamp(0.0, 10.0);
        let per_stud = lost.0.map(|c| (c * scale) as f32);
        if per_stud.iter().all(|c| c.is_finite()) {
            Vec3::from(per_stud)
        } else {
            Vec3::ZERO
        }
    }

    /// The share of a light's red, green and blue that crosses the air to
    /// the viewer from `direction`, scaled so a light straight overhead
    /// through Earth's air keeps its brightness (it's a little warmer).
    /// Toward 0 below the horizon.
    pub fn sunlight(&self, direction: Vec3) -> Vec3 {
        let up = direction.normalize_or(Vec3::Y).y as f64;
        let medium = self.medium();
        let through = transmittance_along(&medium, self.viewer_height(), up);
        (warmed(through, self.warmth()) * (1.0 / earth_overhead())).as_vec3()
    }

    /// `sunset_warmth`, kept from 0 to 2.
    fn warmth(&self) -> f64 {
        f64::from(self.sunset_warmth).clamp(0.0, 2.0)
    }

    /// The air's density and haze, as the transmittance table needs them.
    pub(crate) fn medium(&self) -> Medium {
        Medium {
            density: f64::from(self.density.max(0.0)),
            haze: f64::from(self.haze.max(0.0)),
        }
    }

    /// How high the viewer is, in km.
    fn viewer_height(&self) -> f64 {
        (f64::from(self.altitude.clamp(0.0, 1.0)) * VIEWER_HEIGHT).max(LOWEST_VIEWER)
    }
}

/// What the air is made of: how thick it is (1 is Earth's) and how much
/// extra haze it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Medium {
    density: f64,
    haze: f64,
}

impl Medium {
    /// Scattering by molecules, scattering by dust, and how much light is
    /// lost to everything (scattered away or absorbed), per km, `height` km
    /// above the ground.
    fn at(&self, height: f64) -> (Light, f64, Light) {
        let height = height.max(0.0);
        let molecules = (-height / RAYLEIGH_HEIGHT).exp() * self.density;
        let dust = (-height / MIE_HEIGHT).exp() * self.density * (1.0 + self.haze);
        let ozone = (1.0 - (height - 25.0).abs() / 15.0).max(0.0) * self.density;
        let rayleigh = Light(RAYLEIGH_SCATTERING) * molecules;
        let mie = MIE_SCATTERING * dust;
        let lost = rayleigh
            + Light::splat((MIE_SCATTERING + MIE_ABSORPTION) * dust)
            + Light(OZONE_ABSORPTION) * ozone;
        (rayleigh, mie, lost)
    }
}

/// Red, green and blue in `f64`, for adding up light along a ray.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Light(pub(crate) [f64; 3]);

impl Light {
    const ZERO: Light = Light([0.0; 3]);

    fn splat(value: f64) -> Self {
        Light([value; 3])
    }

    fn map(self, f: impl Fn(f64) -> f64) -> Self {
        Light(self.0.map(f))
    }

    fn zip(self, other: Light, f: impl Fn(f64, f64) -> f64) -> Self {
        Light([0, 1, 2].map(|i| f(self.0[i], other.0[i])))
    }

    pub(crate) fn as_vec3(self) -> Vec3 {
        let [r, g, b] = self.0.map(|c| c as f32);
        Vec3::new(r, g, b)
    }
}

impl std::ops::Add for Light {
    type Output = Light;
    fn add(self, other: Light) -> Light {
        self.zip(other, |a, b| a + b)
    }
}

impl std::ops::Mul for Light {
    type Output = Light;
    fn mul(self, other: Light) -> Light {
        self.zip(other, |a, b| a * b)
    }
}

impl std::ops::Mul<f64> for Light {
    type Output = Light;
    fn mul(self, by: f64) -> Light {
        self.map(|a| a * by)
    }
}

/// How far a ray from `radius` km from the planet's middle, at `up` (the
/// cosine of its angle from straight up), travels before leaving the top
/// of the air, or `None` if it hits the ground first.
fn ray_length(radius: f64, up: f64) -> Option<f64> {
    // |o + t d|² = r² is t² + 2bt + c = 0, with b = radius · up.
    let b = radius * up;
    let ground = (radius - GROUND_RADIUS) * (radius + GROUND_RADIUS);
    let to_ground = b * b - ground;
    if up < 0.0 && to_ground >= 0.0 && -b - to_ground.sqrt() > 0.0 {
        return None;
    }
    let top = (radius - TOP_RADIUS) * (radius + TOP_RADIUS);
    Some(-b + (b * b - top).max(0.0).sqrt())
}

/// The distances to sample along a ray of `length` in `steps` (more of them
/// near its start, where the air is thickest) and the length each stands for.
fn steps(length: f64, steps: u32) -> impl Iterator<Item = (f64, f64)> {
    (0..steps).map(move |i| {
        let s = (i as f64 + 0.5) / steps as f64;
        (length * s * s, length * 2.0 * s / steps as f64)
    })
}

/// The radius `t` km along a ray that starts `radius` km from the middle at
/// `up`, and the cosine from straight up there of a direction whose cosine
/// is `toward_up` at the start and `toward_ray` with the ray.
fn along(radius: f64, up: f64, t: f64, toward_up: f64, toward_ray: f64) -> (f64, f64) {
    let r = (radius * radius + t * t + 2.0 * radius * t * up).sqrt();
    (
        r,
        ((radius * toward_up + t * toward_ray) / r).clamp(-1.0, 1.0),
    )
}

/// The share of light that crosses the air from the top to a point
/// `height` km up, arriving at `up` from straight up: 0 if the ground is in
/// the way.
fn transmittance_along(medium: &Medium, height: f64, up: f64) -> Light {
    let radius = GROUND_RADIUS + height;
    let Some(length) = ray_length(radius, up) else {
        return Light::ZERO;
    };
    let mut depth = Light::ZERO;
    for (t, dt) in steps(length, TRANSMITTANCE_STEPS) {
        let (r, _) = along(radius, up, t, 0.0, 0.0);
        depth = depth + medium.at(r - GROUND_RADIUS).2 * dt;
    }
    depth.map(|d| (-d).exp())
}

/// `light` with its color taken `warmth` times as far from white as it is,
/// its luminance kept: 1 leaves it, 0 makes it grey, 2 squares each
/// channel's ratio to the luminance (as powers, so it stays positive).
fn warmed(light: Light, warmth: f64) -> Light {
    if (warmth - 1.0).abs() < 1e-9 {
        return light;
    }
    let [r, g, b] = light.0;
    let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    if luminance <= 1e-12 {
        return light;
    }
    let moved = light.map(|c| (c / luminance).max(0.0).powf(warmth));
    let [r, g, b] = moved.0;
    let moved_luminance = (0.2126 * r + 0.7152 * g + 0.0722 * b).max(1e-12);
    moved * (luminance / moved_luminance)
}

/// How bright (luminance) Earth's air's transmittance is straight up from
/// the ground.
fn earth_overhead() -> f64 {
    let earth = Medium {
        density: 1.0,
        haze: 0.0,
    };
    let [r, g, b] = transmittance_along(&earth, LOWEST_VIEWER, 1.0).0;
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// How much light is scattered by molecules at `cos` from the way it was
/// going, per steradian (Rayleigh).
fn rayleigh_phase(cos: f64) -> f64 {
    3.0 / (16.0 * std::f64::consts::PI) * (1.0 + cos * cos)
}

/// How much light is scattered by dust at `cos` from the way it was going,
/// per steradian, mostly forward (Cornette-Shanks).
fn mie_phase(cos: f64) -> f64 {
    let g = MIE_FORWARD;
    let k = 3.0 / (8.0 * std::f64::consts::PI) * (1.0 - g * g) / (2.0 + g * g);
    k * (1.0 + cos * cos) / (1.0 + g * g - 2.0 * g * cos).powf(1.5)
}

/// One air's transmittance table: the share of light that crosses it from
/// the top to each height, from each angle, so the sky's rays don't march
/// to the sun from every point along them.
pub(crate) struct Air {
    medium: Medium,
    /// Heights (rows) by angles from straight up (columns).
    table: Vec<Light>,
    /// The light scattered more than once that a point of the air scatters
    /// on, per unit of the sun's light, the same each way (Hillaire's
    /// Ψms): heights (rows) by the sun's cosine from straight up there
    /// (columns, -1 to 1).
    multiple: Vec<Light>,
}

impl Air {
    pub(crate) fn new(medium: Medium) -> Self {
        let mut table = Vec::with_capacity(TABLE_HEIGHTS * TABLE_ANGLES);
        for row in 0..TABLE_HEIGHTS {
            for column in 0..TABLE_ANGLES {
                table.push(transmittance_along(
                    &medium,
                    table_height(row as f64),
                    table_up(column as f64),
                ));
            }
        }
        let mut air = Self {
            medium,
            table,
            multiple: Vec::new(),
        };
        air.multiple = (0..MULTIPLE_HEIGHTS * MULTIPLE_ANGLES)
            .map(|at| {
                let (row, column) = (at / MULTIPLE_ANGLES, at % MULTIPLE_ANGLES);
                air.scattered_on(
                    multiple_height(row as f64),
                    column as f64 / (MULTIPLE_ANGLES - 1) as f64 * 2.0 - 1.0,
                )
            })
            .collect();
        air
    }

    /// Hillaire's Ψms at `height` km with the sun at `sun_up` from straight
    /// up: the light reaching the point scattered once on its way (from
    /// every direction round it, the ground's too), then that light's share
    /// the air round it sends back to it again and again, summed as a
    /// geometric series, `1 / (1 − f)`. Each scattering is taken to go every
    /// way alike, which for light scattered twice or more is close.
    fn scattered_on(&self, height: f64, sun_up: f64) -> Light {
        let radius = GROUND_RADIUS + height;
        let sun = (
            (1.0 - sun_up * sun_up).max(0.0).sqrt(),
            sun_up.clamp(-1.0, 1.0),
        );
        let every_way = 1.0 / (4.0 * std::f64::consts::PI);
        let mut second = Light::ZERO;
        let mut again = Light::ZERO;
        let n = MULTIPLE_DIRECTIONS;
        for i in 0..n {
            let up = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
            let across = (1.0 - up * up).max(0.0).sqrt();
            for j in 0..n {
                let turn = 2.0 * std::f64::consts::PI * (j as f64 + 0.5) / n as f64;
                // The sun lies in the x-y plane: its cosine with this way.
                let cos = across * turn.cos() * sun.0 + up * sun.1;
                let to_ground = ray_length(radius, up).is_none();
                let length = ray_length(radius, up).unwrap_or_else(|| {
                    let b = radius * up;
                    -b - (b * b - (radius - GROUND_RADIUS) * (radius + GROUND_RADIUS))
                        .max(0.0)
                        .sqrt()
                });
                let mut depth = Light::ZERO;
                let mut light = Light::ZERO;
                let mut kept = Light::ZERO;
                for (t, dt) in steps(length, MULTIPLE_STEPS) {
                    let (r, sun_there) = along(radius, up, t, sun.1, cos);
                    let (rayleigh, mie, lost) = self.medium.at(r - GROUND_RADIUS);
                    let scattering = rayleigh + Light::splat(mie);
                    let through = (depth + lost * (dt * 0.5)).map(|d| (-d).exp());
                    depth = depth + lost * dt;
                    let from_sun = self.transmittance(r - GROUND_RADIUS, sun_there);
                    light = light + through * scattering * from_sun * (every_way * dt);
                    kept = kept + through * scattering * dt;
                }
                if to_ground {
                    // The sunlit ground's light, sent back up.
                    let (_, sun_there) = along(radius, up, length, sun.1, cos);
                    let through = depth.map(|d| (-d).exp());
                    let lit = self.transmittance(0.0, sun_there) * sun_there.max(0.0);
                    light = light + through * lit * (GROUND_ALBEDO / std::f64::consts::PI);
                }
                second = second + light;
                again = again + kept;
            }
        }
        // Averages over the sphere: ∫ · dω / 4π.
        let share = 1.0 / (n * n) as f64;
        let (second, again) = (second * share, again * share);
        second.zip(again, |light, again| light / (1.0 - again.min(0.99)))
    }

    /// The multiple scattering table at `height` km with the sun at
    /// `sun_up`, between its entries.
    fn multiple(&self, height: f64, sun_up: f64) -> Light {
        let row = ((height.max(0.0) / (TOP_RADIUS - GROUND_RADIUS)).sqrt()
            * (MULTIPLE_HEIGHTS - 1) as f64)
            .min((MULTIPLE_HEIGHTS - 1) as f64);
        let column = ((sun_up.clamp(-1.0, 1.0) + 1.0) * 0.5 * (MULTIPLE_ANGLES - 1) as f64)
            .clamp(0.0, (MULTIPLE_ANGLES - 1) as f64);
        let (r0, c0) = (row.floor() as usize, column.floor() as usize);
        let (r1, c1) = (
            (r0 + 1).min(MULTIPLE_HEIGHTS - 1),
            (c0 + 1).min(MULTIPLE_ANGLES - 1),
        );
        let (tr, tc) = (row - r0 as f64, column - c0 as f64);
        let at = |r: usize, c: usize| self.multiple[r * MULTIPLE_ANGLES + c];
        let low = at(r0, c0) * (1.0 - tc) + at(r0, c1) * tc;
        let high = at(r1, c0) * (1.0 - tc) + at(r1, c1) * tc;
        low * (1.0 - tr) + high * tr
    }

    pub(crate) fn medium(&self) -> Medium {
        self.medium
    }

    /// The table's transmittance at `height` km and `up`, between its
    /// entries. Heights are spread out by their square root and angles
    /// gather around the horizon, where light changes fastest.
    fn transmittance(&self, height: f64, up: f64) -> Light {
        let row = ((height.max(0.0) / (TOP_RADIUS - GROUND_RADIUS)).sqrt()
            * (TABLE_HEIGHTS - 1) as f64)
            .min((TABLE_HEIGHTS - 1) as f64);
        let column = ((up.signum() * up.abs().sqrt() + 1.0) * 0.5 * (TABLE_ANGLES - 1) as f64)
            .clamp(0.0, (TABLE_ANGLES - 1) as f64);
        let (r0, c0) = (row.floor() as usize, column.floor() as usize);
        let (r1, c1) = (
            (r0 + 1).min(TABLE_HEIGHTS - 1),
            (c0 + 1).min(TABLE_ANGLES - 1),
        );
        let (tr, tc) = (row - r0 as f64, column - c0 as f64);
        let at = |r: usize, c: usize| self.table[r * TABLE_ANGLES + c];
        let low = at(r0, c0) * (1.0 - tc) + at(r0, c1) * tc;
        let high = at(r1, c0) * (1.0 - tc) + at(r1, c1) * tc;
        low * (1.0 - tr) + high * tr
    }

    /// The sky's light looking along `dir` (normalized, at or above the
    /// horizon) from `atmosphere`'s viewer, in the scene's linear light.
    pub(crate) fn radiance(&self, atmosphere: &Atmosphere, dir: Vec3) -> Vec3 {
        let height = atmosphere.viewer_height();
        let radius = GROUND_RADIUS + height;
        let up = f64::from(dir.y);
        let length = ray_length(radius, up).unwrap_or_else(|| {
            // To the ground.
            let b = radius * up;
            -b - (b * b - (radius - GROUND_RADIUS) * (radius + GROUND_RADIUS))
                .max(0.0)
                .sqrt()
        });
        let sun_scale = f64::from(atmosphere.sun_intensity.max(0.0)) / earth_overhead();
        let mut lights = Vec::with_capacity(2);
        for (toward, strength) in [
            (atmosphere.sun_direction, 1.0),
            (atmosphere.moon_direction, atmosphere.moon_brightness),
        ] {
            let toward = toward.normalize_or(Vec3::Y);
            // Lights far below the horizon don't reach the air the sky is seen through.
            if strength > 0.0 && toward.y > -0.35 {
                lights.push((toward, sun_scale * f64::from(strength)));
            }
        }
        let mut depth = Light::ZERO;
        let mut light = Light::ZERO;
        for (t, dt) in steps(length, SKY_STEPS) {
            let (r, _) = along(radius, up, t, 0.0, 0.0);
            let (rayleigh, mie, lost) = self.medium.at(r - GROUND_RADIUS);
            // To the viewer: halfway through this step's own air.
            let to_viewer = (depth + lost * (dt * 0.5)).map(|d| (-d).exp());
            depth = depth + lost * dt;
            for &(toward, strength) in &lights {
                let cos = f64::from(dir.dot(toward));
                let (_, toward_up) = along(radius, up, t, f64::from(toward.y), cos);
                let from_light = warmed(
                    self.transmittance(r - GROUND_RADIUS, toward_up),
                    atmosphere.warmth(),
                );
                let glow = 1.0 + f64::from(atmosphere.glare.max(0.0));
                let scattered =
                    rayleigh * rayleigh_phase(cos) + Light::splat(mie * mie_phase(cos) * glow);
                let again =
                    (rayleigh + Light::splat(mie)) * self.multiple(r - GROUND_RADIUS, toward_up);
                light = light + to_viewer * (from_light * scattered + again) * strength * dt;
            }
        }
        let away = (1.0 - dir.dot(atmosphere.sun_direction.normalize_or(Vec3::Y))) * 0.5;
        let tint = Vec3::from(atmosphere.tint).max(Vec3::ZERO);
        let decay = Vec3::ONE.lerp(Vec3::from(atmosphere.decay).max(Vec3::ZERO), away);
        let glow = Vec3::from(atmosphere.night_glow).max(Vec3::ZERO)
            * (-dir.y.max(0.0) / NIGHT_GLOW_HEIGHT).exp();
        light.as_vec3() * tint * decay * SKY_BRIGHTNESS + glow
    }
}

/// The height of multiple scattering table row `row`, in km: spread by
/// their square root, as the transmittance table's.
fn multiple_height(row: f64) -> f64 {
    let s = row / (MULTIPLE_HEIGHTS - 1) as f64;
    s * s * (TOP_RADIUS - GROUND_RADIUS)
}

/// The height of transmittance table row `row`, in km.
fn table_height(row: f64) -> f64 {
    let s = row / (TABLE_HEIGHTS - 1) as f64;
    s * s * (TOP_RADIUS - GROUND_RADIUS)
}

/// The cosine from straight up of transmittance table column `column`.
fn table_up(column: f64) -> f64 {
    let s = column / (TABLE_ANGLES - 1) as f64 * 2.0 - 1.0;
    s.signum() * s * s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn earth() -> Air {
        Air::new(Atmosphere::default().medium())
    }

    #[test]
    fn the_distance_haze_takes_away_blue_most_and_scales_with_its_thickness() {
        let air = Atmosphere {
            aerial_perspective: 1.0,
            ..Default::default()
        }
        .haze_extinction();
        assert!(
            Atmosphere::default()
                .haze_extinction()
                .abs_diff_eq(air * 0.5, 1e-9),
            "half the sky's air by default"
        );
        assert!(
            air.z > air.y && air.y > air.x,
            "blue, then green, then red: {air}"
        );
        // About 30% of the blue and 10% of the red at 5000 units.
        let lost = Vec3::ONE - (-air * 5000.0).exp();
        assert!(
            (lost.z - 0.31).abs() < 0.02 && (lost.x - 0.1).abs() < 0.02,
            "{lost}"
        );
        let thick = Atmosphere {
            aerial_perspective: 2.0,
            ..Default::default()
        };
        assert!(thick.haze_extinction().abs_diff_eq(air * 2.0, 1e-9));
        let hazy = Atmosphere {
            haze: 1.0,
            aerial_perspective: 1.0,
            ..Default::default()
        };
        assert!(hazy.haze_extinction().x > air.x, "dust thickens it");
        for none in [0.0, -1.0, f32::NAN] {
            let clear = Atmosphere {
                aerial_perspective: none,
                ..Default::default()
            };
            assert_eq!(clear.haze_extinction(), Vec3::ZERO, "{none}");
        }
    }

    /// `color`'s red over its blue.
    fn redness(color: Vec3) -> f32 {
        color.x / color.z.max(1e-6)
    }

    #[test]
    fn a_sun_overhead_keeps_its_color_and_a_low_one_reddens() {
        let atmosphere = Atmosphere::default();
        let overhead = atmosphere.sunlight(Vec3::Y);
        let luminance = overhead.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        assert!((luminance - 1.0).abs() < 0.01, "{overhead}");
        assert!(
            overhead.x > overhead.z && overhead.z > 0.8,
            "a little warm: {overhead}"
        );
        let low = atmosphere.sunlight(Vec3::new(1.0, 0.05, 0.0));
        assert!(redness(low) > 3.0 * redness(overhead), "{low}");
        assert!(low.x < overhead.x);
        // Under the horizon, the ground is in the way.
        assert_eq!(atmosphere.sunlight(Vec3::new(1.0, -0.2, 0.0)), Vec3::ZERO);
    }

    /// The clear sky's light on the ground (as `sky_colors` sums it) at
    /// the sun's height `sun_up`, with or without the light scattered more
    /// than once.
    fn sky_on_the_ground(air: &Air, sun_up: f32) -> Vec3 {
        let atmosphere = Atmosphere {
            sun_direction: Vec3::new((1.0 - sun_up * sun_up).sqrt(), sun_up, 0.0),
            ..Default::default()
        };
        let mut sum = Vec3::ZERO;
        let n = 16;
        for i in 0..n {
            for j in 0..n {
                // Cosine-weighted directions over the sky.
                let up = ((i as f32 + 0.5) / n as f32).sqrt();
                let across = (1.0 - up * up).sqrt();
                let turn = (j as f32 + 0.5) / n as f32 * std::f32::consts::TAU;
                sum += air.radiance(
                    &atmosphere,
                    Vec3::new(across * turn.cos(), up, across * turn.sin()),
                );
            }
        }
        sum / (n * n) as f32 * std::f32::consts::PI
    }

    #[test]
    fn light_scattered_again_lights_the_ground_as_the_old_scale_did() {
        // Light scattered more than once lights the ground about half as
        // much again in every color (2026-12-25: red 1.44 times, blue 1.77
        // times at a sun 45° up, before the scale went from 4 to 2.6), and
        // most where single scattering left the least: the sky away from a
        // low sun. With the scale it stood in until then (4), the ground's
        // light is within a fifth of as bright as it was.
        let air = earth();
        let old_scale = 4.0 / SKY_BRIGHTNESS;
        let luminance = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let mut single = Air::new(Atmosphere::default().medium());
        single
            .multiple
            .iter_mut()
            .for_each(|light| *light = Light::ZERO);
        for sun_up in [0.7, 0.4, 0.1] {
            let both = sky_on_the_ground(&air, sun_up);
            let once = sky_on_the_ground(&single, sun_up);
            assert!(
                both.x > 1.1 * once.x && both.z > 1.2 * once.z,
                "sun {sun_up}: {both} against {once}"
            );
            let (now, then) = (luminance(both), luminance(once) * old_scale);
            eprintln!("sun {sun_up}: the ground's sky light {now} against {then}");
            assert!(
                (now / then - 1.0).abs() < 0.2,
                "sun {sun_up}: {now} against {then}"
            );
        }
        // Away from a sun on the horizon the twilight sky is lit by light
        // scattered again, which the red sun's light has turned bluer on
        // the way: single scattering alone drew it red all over
        // ((0.073, 0.063, 0.058) against (0.078, 0.073, 0.082) now).
        let dusk = Atmosphere {
            sun_direction: Vec3::new(1.0, 0.02, 0.0),
            ..Default::default()
        };
        let away = Vec3::new(-1.0, 0.3, 0.0).normalize();
        let (with, without) = (air.radiance(&dusk, away), single.radiance(&dusk, away));
        assert!(
            redness(with) < 0.9 * redness(without) && luminance(with) > luminance(without),
            "{with} against {without}"
        );
    }

    #[test]
    fn sunset_warmth_takes_a_low_suns_color_from_white_to_deep_red() {
        let low = Vec3::new(1.0, 0.05, 0.0);
        let at = |warmth: f32| {
            Atmosphere {
                sunset_warmth: warmth,
                ..Default::default()
            }
            .sunlight(low)
        };
        let luminance = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let (white, natural, deep) = (at(0.0), at(1.0), at(2.0));
        assert!((white.x - white.z).abs() < 1e-4, "{white}");
        assert!(redness(deep) > 2.0 * redness(natural), "{deep} {natural}");
        for light in [white, deep] {
            assert!(
                (luminance(light) / luminance(natural) - 1.0).abs() < 1e-3,
                "{light}"
            );
        }
        // And the sky round a setting sun goes with it.
        let air = earth();
        let sky = |warmth: f32| {
            air.radiance(
                &Atmosphere {
                    sun_direction: Vec3::new(1.0, 0.03, 0.0),
                    sunset_warmth: warmth,
                    ..Default::default()
                },
                Vec3::new(1.0, 0.1, 0.0).normalize(),
            )
        };
        assert!(redness(sky(0.0)) < redness(sky(1.0)) && redness(sky(1.0)) < redness(sky(2.0)));
    }

    #[test]
    fn without_air_the_sun_is_white_from_every_height() {
        let space = Atmosphere {
            density: 0.0,
            ..Default::default()
        };
        let low = space.sunlight(Vec3::new(1.0, 0.05, 0.0));
        assert!((low.x - low.z).abs() < 1e-6, "{low}");
        let air = Air::new(space.medium());
        assert_eq!(air.radiance(&space, Vec3::Y), Vec3::ZERO);
    }

    #[test]
    fn the_table_matches_marching_to_the_sun() {
        let air = earth();
        for (height, up) in [(0.002, 1.0), (1.0, 0.3), (5.0, 0.02), (30.0, -0.05)] {
            let table = air.transmittance(height, up).as_vec3();
            let marched = transmittance_along(&air.medium(), height, up).as_vec3();
            assert!(
                (table - marched).abs().max_element() < 0.02,
                "{height} km at {up}: {table} vs {marched}"
            );
        }
    }

    #[test]
    fn a_noon_sky_is_blue_and_brightest_toward_the_horizon() {
        let air = earth();
        let atmosphere = Atmosphere {
            sun_direction: Vec3::new(0.3, 1.0, 0.0),
            ..Default::default()
        };
        let zenith = air.radiance(&atmosphere, Vec3::Y);
        let horizon = air.radiance(&atmosphere, Vec3::new(-1.0, 0.02, 0.0).normalize());
        assert!(zenith.z > zenith.y && zenith.y > zenith.x, "{zenith}");
        assert!(horizon.length() > zenith.length(), "{horizon} vs {zenith}");
        // About as bright as the default gradient's top (linear 0.05, 0.21, 0.79).
        let luminance = zenith.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        assert!((0.15..0.4).contains(&luminance), "{zenith}: {luminance}");
    }

    #[test]
    fn a_sunset_sky_reddens_toward_the_sun_and_night_is_dark() {
        let air = earth();
        let noon = Atmosphere {
            sun_direction: Vec3::new(0.3, 1.0, 0.0),
            ..Default::default()
        };
        let dusk = Atmosphere {
            sun_direction: Vec3::new(1.0, 0.03, 0.0),
            ..Default::default()
        };
        let toward_sun = Vec3::new(1.0, 0.05, 0.0).normalize();
        let noon_sky = air.radiance(&noon, toward_sun);
        let dusk_sky = air.radiance(&dusk, toward_sun);
        assert!(
            redness(dusk_sky) > 2.0 * redness(noon_sky),
            "{dusk_sky} vs {noon_sky}"
        );
        let night = Atmosphere {
            sun_direction: Vec3::new(1.0, -0.5, 0.0),
            moon_direction: Vec3::new(-1.0, 0.5, 0.0),
            ..Default::default()
        };
        let night_sky = air.radiance(&night, Vec3::Y);
        assert!(night_sky.length() < 0.1 * air.radiance(&noon, Vec3::Y).length());
        assert!(night_sky.length() > 0.0, "the moon lights the sky a little");
    }

    #[test]
    fn a_night_glow_lifts_the_horizon_and_leaves_the_sky_overhead_dark() {
        let air = earth();
        let night = Atmosphere {
            sun_direction: Vec3::new(1.0, -0.5, 0.0),
            moon_direction: Vec3::new(-1.0, 0.5, 0.0),
            ..Default::default()
        };
        let glowing = Atmosphere {
            night_glow: [0.012, 0.008, 0.006],
            ..night
        };
        let horizon = Vec3::new(0.0, 0.02, 1.0).normalize();
        let (dark, lit) = (
            air.radiance(&night, horizon),
            air.radiance(&glowing, horizon),
        );
        // Warm: it adds more red than blue (the moonlit horizon under it
        // is nearly white with the light scattered more than once).
        let added = lit - dark;
        assert!(
            added.x > 0.009 && added.x > added.z,
            "a warm glow on the horizon: {dark} to {lit}"
        );
        let (dark, lit) = (
            air.radiance(&night, Vec3::Y),
            air.radiance(&glowing, Vec3::Y),
        );
        assert!(
            (lit - dark).x < 0.0001,
            "none of it overhead: {dark} to {lit}"
        );
        let up_a_little = Vec3::new(0.0, 0.25, 1.0).normalize();
        let lifted = air.radiance(&glowing, up_a_little) - air.radiance(&night, up_a_little);
        assert!(
            lifted.x < 0.15 * 0.012 && lifted.x > 0.0,
            "it fades within a few degrees: {lifted}"
        );
    }

    #[test]
    fn haze_dims_the_sun_and_glare_brightens_its_glow() {
        let clear = Atmosphere::default();
        let hazy = Atmosphere {
            haze: 10.0,
            ..Default::default()
        };
        let low = Vec3::new(1.0, 0.1, 0.0);
        assert!(hazy.sunlight(low).y < clear.sunlight(low).y);
        let air = earth();
        let glare = Atmosphere {
            glare: 5.0,
            ..Default::default()
        };
        let near_sun = (clear.sun_direction.normalize() + Vec3::new(0.0, 0.0, 0.05)).normalize();
        assert!(air.radiance(&glare, near_sun).x > air.radiance(&clear, near_sun).x);
        // Tints multiply it.
        let tinted = Atmosphere {
            tint: [0.5, 1.0, 1.0],
            ..Default::default()
        };
        let plain = air.radiance(&clear, Vec3::Y);
        let half = air.radiance(&tinted, Vec3::Y);
        assert!((half.x - plain.x * 0.5).abs() < 1e-5);
    }
}
