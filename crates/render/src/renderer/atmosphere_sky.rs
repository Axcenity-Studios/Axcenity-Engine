//! What the sky looks like this frame (`SkyLook`): the gradient's colors,
//! dimmed at night, or an atmosphere's sky worked out on the CPU
//! (`crate::atmosphere`) only when the air or the sun and moon move.
//!
//! Above Low reflection quality, an atmosphere's sky is a sky image (the
//! environment maps bake and draw it, `environment.rs`), with the sun or
//! moon and the stars drawn over it. At Low, its colors straight up, along
//! the horizon and on the ground stand in for the gradient's.

use std::f32::consts::PI;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use glam::Vec3;

use crate::atmosphere::{Air, Atmosphere};
use crate::draw_list::{Sky, SkyImage};

use super::lighting::linear_color;

/// An atmosphere's sky image size: 1.4 degrees a pixel.
pub(super) const SKY_WIDTH: u32 = 256;
pub(super) const SKY_HEIGHT: u32 = 128;
/// How finely the sun's and moon's directions are told apart before the
/// sky is worked out again: about a tenth of a degree.
const DIRECTION_STEPS: f32 = 512.0;

/// The sky drawn and lit this frame.
#[derive(Clone, Debug)]
pub(super) struct SkyLook {
    /// The gradient's top, horizon and ground colors, in linear light.
    pub colors: [Vec3; 3],
    /// The sky image drawn and reflected in place of the colors, while the
    /// environment maps are on.
    pub image: Option<SkyImage>,
    /// True when `image` is an atmosphere's, which has no sun, moon or
    /// stars of its own.
    pub scattered: bool,
    /// The color around the horizon that height fog fades into (linear
    /// light): the sky drawn there, so far things melt into it. That's
    /// `colors[1]`, unless a creator's sky image is drawn (above Low
    /// reflection quality), whose band just above the horizon it is.
    pub fog_horizon: Vec3,
    /// With an atmosphere, the sky just above the horizon looking toward
    /// each eighth of the way around (from +X toward +Z, as `sky_colors`
    /// looks): the light a very long way through the air gives, which
    /// far things fade into (aerial perspective, RP6). A creator's sky
    /// image drawn in place of the atmosphere's makes it `fog_horizon` all
    /// the way round, as the fog is.
    pub air_horizon: Option<[Vec3; AIR_DIRECTIONS]>,
}

/// How many ways around the horizon the air's light is looked at for the
/// distance haze. Must match `AIR_DIRECTIONS` in fog.wgsl.
pub(super) const AIR_DIRECTIONS: usize = 8;

/// How high above the horizon the band of a creator's sky image that
/// height fog fades into reaches, in degrees: the sky seen behind far
/// things.
const HORIZON_BAND_DEGREES: f32 = 6.0;

/// Keeps an atmosphere's air and sky between frames.
#[derive(Default)]
pub(super) struct AtmosphereSky {
    /// The transmittance table for the air last drawn.
    air: Option<Air>,
    /// The sky last worked out: its key, the image (when one was wanted)
    /// and its colors.
    sky: Option<(u64, Option<SkyImage>, SkyColors)>,
    /// How many times a sky has been worked out, for tests.
    pub(super) skies: u32,
    /// A creator's sky image's band above the horizon, by its key.
    image_horizon: Option<(u64, Vec3)>,
}

impl AtmosphereSky {
    /// What `sky` looks like, with an image for the environment maps when
    /// `maps` (the reflection quality is above Low).
    pub(super) fn look(&mut self, sky: &Sky, maps: bool) -> SkyLook {
        let mut look = self.drawn(sky, maps);
        match (&look.image, look.scattered) {
            // A creator's picture is drawn only with the maps; it dims at
            // night as the frame dims it (`picture_light` in scene.rs).
            (Some(image), false) if maps => {
                let horizon = match self.image_horizon {
                    Some((key, horizon)) if key == image.key => horizon,
                    _ => {
                        let horizon = band_above_horizon(image);
                        self.image_horizon = Some((image.key, horizon));
                        horizon
                    }
                };
                let daylight = if sky.daylight.is_finite() {
                    sky.daylight.clamp(0.0, 1.0)
                } else {
                    1.0
                };
                look.fog_horizon = horizon * daylight;
                if look.air_horizon.is_some() {
                    look.air_horizon = Some([look.fog_horizon; AIR_DIRECTIONS]);
                }
            }
            _ => self.image_horizon = None,
        }
        look
    }

    fn drawn(&mut self, sky: &Sky, maps: bool) -> SkyLook {
        let ground = linear_color(sky.ground_color);
        let Some(atmosphere) = &sky.atmosphere else {
            self.air = None;
            self.sky = None;
            let daylight = if sky.daylight.is_finite() {
                sky.daylight.max(0.0)
            } else {
                1.0
            };
            let colors = [sky.top_color, sky.horizon_color, sky.ground_color]
                .map(|color| linear_color(color) * daylight);
            return SkyLook {
                colors,
                image: sky.image.clone(),
                scattered: false,
                fog_horizon: colors[1],
                air_horizon: None,
            };
        };
        // A sky image is drawn in place of the atmosphere's.
        let wants_image = maps && sky.image.is_none();
        let key = sky_key(atmosphere, ground, wants_image);
        if self.sky.as_ref().map(|(made, ..)| *made) != Some(key) {
            let medium = atmosphere.medium();
            if self.air.as_ref().map(Air::medium) != Some(medium) {
                self.air = Some(Air::new(medium));
            }
            let air = self.air.as_ref().expect("made above");
            let colors = sky_colors(air, atmosphere, ground);
            let image = wants_image.then(|| SkyImage {
                key,
                width: SKY_WIDTH,
                height: SKY_HEIGHT,
                rgb: Arc::new(sky_pixels(air, atmosphere, colors.colors[2])),
            });
            self.sky = Some((key, image, colors));
            self.skies += 1;
        }
        let (_, image, SkyColors { colors, around }) = self.sky.as_ref().expect("made above");
        match &sky.image {
            Some(own) => SkyLook {
                colors: *colors,
                image: Some(own.clone()),
                scattered: false,
                fog_horizon: colors[1],
                air_horizon: Some([colors[1]; AIR_DIRECTIONS]),
            },
            None => SkyLook {
                colors: *colors,
                image: image.clone(),
                scattered: image.is_some(),
                fog_horizon: colors[1],
                air_horizon: Some(*around),
            },
        }
    }
}

/// The average of `image` (equirectangular, rows from straight up) from
/// the horizon to [`HORIZON_BAND_DEGREES`] above it: at least its row
/// just above the horizon.
fn band_above_horizon(image: &SkyImage) -> Vec3 {
    let (width, height) = (image.width as usize, image.height as usize);
    if width == 0 || image.rgb.len() < width * height * 3 {
        return Vec3::ZERO;
    }
    // Row r's middle is 90° − (r + ½) × 180° / height up.
    let up = |row: usize| 90.0 - (row as f32 + 0.5) * 180.0 / height as f32;
    let above = height.saturating_sub(1) / 2;
    let rows: Vec<usize> = (0..height)
        .filter(|&row| (0.0..=HORIZON_BAND_DEGREES).contains(&up(row)))
        .collect();
    let rows = if rows.is_empty() { vec![above] } else { rows };
    let mut sum = Vec3::ZERO;
    for &row in &rows {
        for column in 0..width {
            let at = (row * width + column) * 3;
            let pixel = Vec3::from_slice(&image.rgb[at..at + 3]);
            if pixel.is_finite() {
                sum += pixel.max(Vec3::ZERO);
            }
        }
    }
    sum / (rows.len() * width) as f32
}

/// Different for every sky an atmosphere draws (and every sky image's key,
/// almost surely): its air, the sun and moon to about a tenth of a degree,
/// the ground's color, and whether an image is made.
fn sky_key(atmosphere: &Atmosphere, ground: Vec3, image: bool) -> u64 {
    let mut hasher = DefaultHasher::new();
    "atmosphere sky".hash(&mut hasher);
    for direction in [atmosphere.sun_direction, atmosphere.moon_direction] {
        let direction = direction.normalize_or(Vec3::Y) * DIRECTION_STEPS;
        direction
            .to_array()
            .map(|c| c.round() as i32)
            .hash(&mut hasher);
    }
    let numbers = [
        atmosphere.sun_intensity,
        atmosphere.moon_brightness,
        atmosphere.density,
        atmosphere.altitude,
        atmosphere.glare,
        atmosphere.haze,
        atmosphere.sunset_warmth,
    ];
    let colors = [
        atmosphere.tint,
        atmosphere.decay,
        atmosphere.night_glow,
        ground.to_array(),
    ];
    for number in numbers.into_iter().chain(colors.into_iter().flatten()) {
        number.to_bits().hash(&mut hasher);
    }
    image.hash(&mut hasher);
    hasher.finish()
}

/// An atmosphere's colors for the gradient's place, and its sky just above
/// the horizon each way round.
struct SkyColors {
    /// Straight up, around the horizon (averaged) and on the ground.
    colors: [Vec3; 3],
    /// `SkyLook::air_horizon`.
    around: [Vec3; AIR_DIRECTIONS],
}

/// The atmosphere's colors straight up, around the horizon (averaged) and
/// on the ground, for the gradient's place.
fn sky_colors(air: &Air, atmosphere: &Atmosphere, ground_color: Vec3) -> SkyColors {
    let top = air.radiance(atmosphere, Vec3::Y);
    let around: [Vec3; AIR_DIRECTIONS] = std::array::from_fn(|i| {
        let angle = i as f32 / AIR_DIRECTIONS as f32 * 2.0 * PI;
        air.radiance(
            atmosphere,
            Vec3::new(angle.cos(), 0.05, angle.sin()).normalize(),
        )
    });
    let horizon = around.iter().sum::<Vec3>() / around.len() as f32;
    let sky_light = sky_on_ground(air, atmosphere);
    let mut sunlight = Vec3::ZERO;
    for (toward, strength) in [
        (atmosphere.sun_direction, 1.0),
        (atmosphere.moon_direction, atmosphere.moon_brightness),
    ] {
        let toward = toward.normalize_or(Vec3::Y);
        sunlight +=
            atmosphere.sunlight(toward) * toward.y.max(0.0) * atmosphere.sun_intensity * strength;
    }
    let ground = ground_color * (sky_light + sunlight) / PI;
    SkyColors {
        colors: [top, horizon, ground],
        around,
    }
}

/// The sky's light on level ground (irradiance, linear): the sky looked at
/// `GROUND_LOOKS` ways spread over the hemisphere by their cosine, so
/// each counts as much. Until 2026-12-29 it was taken as pi times the
/// average of the sky straight up and just above the horizon, which the
/// glow around a high sun brightens: 2.3 times the sky's real light on the
/// ground, so the ground lit what faced it as if under a far brighter (and
/// bluer) sky.
fn sky_on_ground(air: &Air, atmosphere: &Atmosphere) -> Vec3 {
    let [rings, around] = GROUND_LOOKS;
    let mut sum = Vec3::ZERO;
    for ring in 0..rings {
        // Equal shares of the cosine-weighted hemisphere: sin² of the angle
        // from straight up is spread evenly.
        let sin = ((ring as f32 + 0.5) / rings as f32).sqrt();
        let cos = (1.0 - sin * sin).sqrt();
        for step in 0..around {
            // Each ring turned half a step from the last, so the looks
            // don't line up.
            let angle = (step as f32 + 0.5 * (ring % 2) as f32) / around as f32 * 2.0 * PI;
            sum += air.radiance(
                atmosphere,
                Vec3::new(sin * angle.cos(), cos, sin * angle.sin()),
            );
        }
    }
    sum * PI / (rings * around) as f32
}

/// The rings from straight up to the horizon and the looks around each
/// that `sky_on_ground` takes: 512 looks, about a fiftieth of the image's.
const GROUND_LOOKS: [u32; 2] = [16, 32];

/// The atmosphere's sky as a `SKY_WIDTH` × `SKY_HEIGHT` image's linear rgb
/// (see `SkyImage`). Below the horizon it fades into `ground` as the
/// gradient does.
///
/// Each column is worked out on its own thread of the renderer's pool: a
/// moving sun (a time-lapse, a fast day cycle) makes a new sky nearly every
/// frame, and the 16,000 looks through the air cost 25 to 30 ms on one
/// thread (docs/rendering/sky.md). The columns come back in order, so the
/// image is the same however the work was shared.
fn sky_pixels(air: &Air, atmosphere: &Atmosphere, ground: Vec3) -> Vec<f32> {
    let (width, height) = (SKY_WIDTH, SKY_HEIGHT);
    let columns: Vec<u32> = (0..width).collect();
    let columns = super::parallel::map_each(&columns, true, |&x| {
        let level = super::environment::pixel_direction(x, height / 2, width, height);
        let along_horizon = air.radiance(atmosphere, Vec3::new(level.x, 0.0, level.z).normalize());
        (0..height)
            .map(|y| {
                let dir = super::environment::pixel_direction(x, y, width, height);
                if dir.y >= 0.0 {
                    air.radiance(atmosphere, dir)
                } else {
                    let t = (-dir.y / 0.2).clamp(0.0, 1.0);
                    along_horizon.lerp(ground, t * t * (3.0 - 2.0 * t))
                }
            })
            .collect::<Vec<Vec3>>()
    });
    let mut rgb = vec![0.0; (width * height * 3) as usize];
    for (x, column) in columns.iter().enumerate() {
        for (y, color) in column.iter().enumerate() {
            let at = (y * width as usize + x) * 3;
            rgb[at..at + 3].copy_from_slice(&color.to_array());
        }
    }
    rgb
}

#[cfg(test)]
mod tests {
    use super::super::environment::{clouded, image_light, irradiance};
    use super::*;
    use crate::draw_list::Clouds;

    /// The light on a white wall in the shade, facing away from a sun 60°
    /// up: half the sky's (cosine-weighted, over the half it faces) and
    /// half the sunlit ground's, as `environment_diffuse` blends them, with
    /// Lighting's default GroundColor. Real open shade is about 7,500 to
    /// 12,000 K; with the sky's colours taken at three single wavelengths
    /// (until 2026-12-25) it was about 30,000 K (red over blue 0.42), and
    /// a white house drew blue in its shade.
    #[test]
    fn a_white_wall_in_the_shade_is_no_bluer_than_open_shade_can_be() {
        let e = 60.0f32.to_radians();
        let a = Atmosphere {
            sun_direction: Vec3::new(e.cos() * 0.89, e.sin(), e.cos() * 0.45),
            ..Default::default()
        };
        let air = Air::new(a.medium());
        let toward = a.sun_direction.normalize();
        let away = -Vec3::new(toward.x, 0.0, toward.z).normalize();
        let (mut on_ground, mut on_wall) = (Vec3::ZERO, Vec3::ZERO);
        let steps = 32;
        let around = 2 * steps;
        let solid_angle = (PI / 2.0 / steps as f32) * (2.0 * PI / around as f32);
        for i in 0..steps {
            let theta = (i as f32 + 0.5) / steps as f32 * PI / 2.0;
            for k in 0..around {
                let phi = (k as f32 + 0.5) / around as f32 * 2.0 * PI;
                let d = Vec3::new(
                    theta.sin() * phi.cos(),
                    theta.cos(),
                    theta.sin() * phi.sin(),
                );
                let light = air.radiance(&a, d) * theta.sin() * solid_angle;
                on_ground += light * d.y;
                on_wall += light * d.dot(away).max(0.0);
            }
        }
        let sun = a.sunlight(toward) * a.sun_intensity * toward.y;
        let ground = linear_color(Sky::default().ground_color) * (on_ground + sun) / PI;
        let wall = on_wall + ground * PI * 0.5;
        // 20,000 K at the most: red over blue 0.45 (linear sRGB).
        assert!(
            wall.x / wall.z > 0.45,
            "{wall:?}: red over blue {}",
            wall.x / wall.z
        );
    }

    /// The light of the template's sky (sun 45.6 degrees up, Lighting's
    /// GroundColor) on a white wall facing away from the sun, and on level
    /// ground in the shade, as the frame's harmonics give it: clear, and
    /// under `clouds`.
    fn shade_light(clouds: &Clouds) -> [Vec3; 2] {
        let e = 45.6f32.to_radians();
        let a = Atmosphere {
            sun_direction: Vec3::new(-0.51 * e.cos(), e.sin(), 0.86 * e.cos()),
            ..Default::default()
        };
        let air = Air::new(a.medium());
        let colors = sky_colors(&air, &a, linear_color(Sky::default().ground_color));
        let pixels = sky_pixels(&air, &a, colors.colors[2]);
        let (clear, grid) = image_light(SKY_WIDTH, SKY_HEIGHT, &pixels, Some(colors.colors[2]));
        let toward = a.sun_direction.normalize();
        let sun = a.sunlight(toward) * a.sun_intensity * toward.y;
        let lit = clouded(&clear, &grid, clouds, sun);
        let away = -Vec3::new(toward.x, 0.0, toward.z).normalize();
        [irradiance(&lit, away) * PI, irradiance(&lit, Vec3::Y) * PI]
    }

    /// A wall facing away from the sun takes the sky over the half it
    /// faces and the ground under it, nothing of the sky from below the
    /// horizon: within a few percent of the sky worked out ray by ray with
    /// the ground's light below it. Until 2026-12-29 the band the sky
    /// image fades into the ground over gave it 28% more, all blue.
    #[test]
    fn a_wall_takes_no_sky_from_below_the_horizon() {
        let e = 45.6f32.to_radians();
        let a = Atmosphere {
            sun_direction: Vec3::new(-0.51 * e.cos(), e.sin(), 0.86 * e.cos()),
            ..Default::default()
        };
        let air = Air::new(a.medium());
        let toward = a.sun_direction.normalize();
        let away = -Vec3::new(toward.x, 0.0, toward.z).normalize();
        let colors = sky_colors(&air, &a, linear_color(Sky::default().ground_color));
        let ground = colors.colors[2];
        let (steps, around) = (32, 64);
        let solid_angle = (PI / 2.0 / steps as f32) * (2.0 * PI / around as f32);
        let mut on_wall = ground * PI * 0.5;
        for i in 0..steps {
            let theta = (i as f32 + 0.5) / steps as f32 * PI / 2.0;
            for k in 0..around {
                let phi = (k as f32 + 0.5) / around as f32 * 2.0 * PI;
                let d = Vec3::new(
                    theta.sin() * phi.cos(),
                    theta.cos(),
                    theta.sin() * phi.sin(),
                );
                on_wall += air.radiance(&a, d) * theta.sin() * solid_angle * d.dot(away).max(0.0);
            }
        }
        let [wall, _] = shade_light(&Clouds::default());
        let off = (wall / on_wall - Vec3::ONE).abs().max_element();
        assert!(off < 0.04, "harmonics {wall:?}, ray by ray {on_wall:?}");
    }

    /// The ground's light is the sunlight and the sky's light on it, the
    /// sky's added up over the hemisphere: for the template's sun, the
    /// sun's light over the sky's is about 3.4 on green (the sky's measured
    /// share of the light on level ground at that height is a sixth to a
    /// quarter). Until 2026-12-29 the sky's was taken as 2.3 times what it
    /// is.
    #[test]
    fn the_ground_is_lit_by_the_skys_real_light() {
        let e = 45.6f32.to_radians();
        let a = Atmosphere {
            sun_direction: Vec3::new(-0.51 * e.cos(), e.sin(), 0.86 * e.cos()),
            ..Default::default()
        };
        let air = Air::new(a.medium());
        let toward = a.sun_direction.normalize();
        let sun = a.sunlight(toward) * a.sun_intensity * toward.y;
        let sky = sky_on_ground(&air, &a);
        let share = sky.y / (sky.y + sun.y);
        assert!(
            (0.15..0.3).contains(&share),
            "sky {sky:?}, sun {sun:?}: sky's share {share}"
        );
    }

    /// Fair-weather clouds (the template's, a third of the sky) light the
    /// shade with their white: a white wall in the shade goes from a clear
    /// sky's blue (about 13,000 K, red over blue under 0.5) to about
    /// 8,000 K (camera presets give 7,000 to 8,000 K for shade; red over
    /// blue 0.65 or more), and level shade gets a little brighter, as broken
    /// cloud makes it. No clouds change nothing.
    #[test]
    fn fair_weather_clouds_whiten_the_shade() {
        let [clear_wall, clear_ground] = shade_light(&Clouds::default());
        let [wall, ground] = shade_light(&Clouds {
            cover: 0.3,
            ..Default::default()
        });
        println!(
            "clear wall {clear_wall:?} ground {clear_ground:?}; clouded wall {wall:?} ground {ground:?}"
        );
        assert!(clear_wall.x / clear_wall.z < 0.5, "{clear_wall:?}");
        assert!(
            wall.x / wall.z > 0.65,
            "{wall:?}: red over blue {}",
            wall.x / wall.z
        );
        assert!(
            ground.y > clear_ground.y && ground.y < clear_ground.y * 1.6,
            "{clear_ground:?} -> {ground:?}"
        );
    }

    /// Under a closed, thick layer the sky's light is the overcast's grey,
    /// as `under_clouds` (lighting.wgsl) made it before the clouds were
    /// laid over the harmonics: overcast projects keep their look.
    #[test]
    fn an_overcast_lights_as_it_did() {
        let [clear_wall, clear_ground] = shade_light(&Clouds::default());
        let clouds = Clouds {
            cover: 1.0,
            density: 1.0,
            ..Default::default()
        };
        let [wall, ground] = shade_light(&clouds);
        let thick = super::super::clouds::thickness(&clouds);
        let grey = |light: Vec3| light.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let before = grey(clear_ground) * (1.0 + (0.8 - 1.0) * thick);
        println!(
            "overcast wall {wall:?} (clear {clear_wall:?}), ground {ground:?} (under_clouds gave {before})"
        );
        assert!(
            (ground.y / before - 1.0).abs() < 0.1,
            "{ground:?} against {before}"
        );
        assert!((ground.x / ground.z - 1.0).abs() < 0.05, "{ground:?}");
    }

    fn atmosphere_sky(sun: Vec3) -> Sky {
        Sky {
            atmosphere: Some(Atmosphere {
                sun_direction: sun,
                moon_direction: -sun,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn without_an_atmosphere_the_colors_are_the_skys_dimmed_by_daylight() {
        let mut sky = AtmosphereSky::default();
        let day = Sky::default();
        let look = sky.look(&day, true);
        // Within a rounding: the compiler may fold `powf` differently here.
        assert!(look.colors[0].abs_diff_eq(linear_color(day.top_color), 1e-6));
        assert!(look.image.is_none() && !look.scattered);
        let night = Sky {
            daylight: 0.25,
            ..Default::default()
        };
        let dimmed = sky.look(&night, true).colors[1];
        assert!(
            dimmed.abs_diff_eq(linear_color(day.horizon_color) * 0.25, 1e-6),
            "{dimmed}"
        );
        assert_eq!(sky.skies, 0);
    }

    #[test]
    fn an_atmosphere_is_worked_out_once_until_the_sun_moves() {
        let mut sky = AtmosphereSky::default();
        let noon = atmosphere_sky(Vec3::new(0.2, 1.0, 0.1));
        let look = sky.look(&noon, true);
        let image = look.image.expect("an image for the environment maps");
        assert!(look.scattered);
        assert_eq!(image.rgb.len(), (SKY_WIDTH * SKY_HEIGHT * 3) as usize);
        for _ in 0..5 {
            assert_eq!(sky.look(&noon, true).image.unwrap().key, image.key);
        }
        assert_eq!(sky.skies, 1);
        // A hundredth of a degree is the same sky; a degree isn't.
        let nudged = atmosphere_sky(Vec3::new(0.2002, 1.0, 0.1));
        sky.look(&nudged, true);
        assert_eq!(sky.skies, 1);
        let moved = atmosphere_sky(Vec3::new(0.22, 1.0, 0.1));
        assert_ne!(sky.look(&moved, true).image.unwrap().key, image.key);
        assert_eq!(sky.skies, 2);
    }

    #[test]
    fn at_low_an_atmosphere_gives_colors_and_no_image() {
        let mut sky = AtmosphereSky::default();
        let look = sky.look(&atmosphere_sky(Vec3::new(0.2, 1.0, 0.1)), false);
        assert!(look.image.is_none() && !look.scattered);
        let [top, horizon, ground] = look.colors;
        assert!(top.z > top.x, "a blue sky: {top}");
        assert!(horizon.length() > 0.0 && ground.length() > 0.0);
    }

    #[test]
    fn a_sky_image_is_drawn_in_place_of_an_atmosphere() {
        let mut sky = AtmosphereSky::default();
        let own = SkyImage {
            key: 7,
            width: 2,
            height: 1,
            rgb: Arc::new(vec![1.0; 6]),
        };
        let mut both = atmosphere_sky(Vec3::Y);
        both.image = Some(own);
        let look = sky.look(&both, true);
        assert_eq!(look.image.unwrap().key, 7);
        assert!(!look.scattered);
    }

    #[test]
    fn the_distance_haze_fades_into_the_sky_just_above_the_horizon_each_way() {
        let mut sky = AtmosphereSky::default();
        // The sun low toward +X.
        let look = sky.look(&atmosphere_sky(Vec3::new(1.0, 0.1, 0.0)), true);
        let around = look.air_horizon.expect("an atmosphere has air");
        // Toward the sun the air glows brighter than away from it.
        assert!(around[0].length() > around[4].length() * 1.5, "{around:?}");
        let mean = around.iter().sum::<Vec3>() / AIR_DIRECTIONS as f32;
        assert!(
            mean.abs_diff_eq(look.colors[1], 1e-5),
            "the horizon's average"
        );
        // A creator's picture in its place: the picture's horizon all round,
        // as the fog has it.
        let mut pictured = atmosphere_sky(Vec3::new(1.0, 0.1, 0.0));
        pictured.image = Some(SkyImage {
            key: 4,
            width: 2,
            height: 2,
            rgb: Arc::new(vec![0.3; 12]),
        });
        let look = sky.look(&pictured, true);
        assert_eq!(look.air_horizon, Some([look.fog_horizon; AIR_DIRECTIONS]));
        // No atmosphere, no air.
        assert_eq!(sky.look(&Sky::default(), true).air_horizon, None);
    }

    #[test]
    fn height_fog_fades_into_a_creators_sky_image_around_the_horizon() {
        // Rows of 10° each from straight up: blue sky, a grey band just
        // above the horizon, green ground below.
        let rows = 18;
        let mut rgb = Vec::new();
        for row in 0..rows {
            let color = match row {
                0..=7 => [0.1, 0.2, 0.9],
                8 => [0.5, 0.5, 0.5],
                _ => [0.0, 0.6, 0.0],
            };
            rgb.extend([color, color].concat());
        }
        let own = SkyImage {
            key: 9,
            width: 2,
            height: rows,
            rgb: Arc::new(rgb),
        };
        let mut sky = AtmosphereSky::default();
        let mut both = atmosphere_sky(Vec3::new(0.2, 1.0, 0.1));
        both.image = Some(own.clone());
        let look = sky.look(&both, true);
        assert_eq!(look.fog_horizon, Vec3::splat(0.5), "the picture's horizon");
        assert_ne!(look.fog_horizon, look.colors[1]);
        // At Low the colors are drawn, and the fog takes theirs.
        let low = sky.look(&both, false);
        assert_eq!(low.fog_horizon, low.colors[1]);
        // At dusk the picture dims, and so does its fog.
        both.daylight = 0.5;
        assert_eq!(sky.look(&both, true).fog_horizon, Vec3::splat(0.25));
        // Without an atmosphere, the same; an atmosphere's own sky keeps
        // its horizon.
        let plain = Sky {
            image: Some(own),
            ..Sky::default()
        };
        assert_eq!(sky.look(&plain, true).fog_horizon, Vec3::splat(0.5));
        let scattered = sky.look(&atmosphere_sky(Vec3::new(0.2, 1.0, 0.1)), true);
        assert_eq!(scattered.fog_horizon, scattered.colors[1]);
    }

    #[test]
    fn below_the_horizon_the_image_fades_into_the_ground() {
        let mut sky = AtmosphereSky::default();
        let look = sky.look(&atmosphere_sky(Vec3::new(0.2, 1.0, 0.1)), true);
        let image = look.image.unwrap();
        let pixel = |x: u32, y: u32| {
            let at = ((y * SKY_WIDTH + x) * 3) as usize;
            Vec3::from_slice(&image.rgb[at..at + 3])
        };
        let bottom = pixel(10, SKY_HEIGHT - 1);
        assert!((bottom - look.colors[2]).abs().max_element() < 1e-5);
        let top = pixel(10, 0);
        assert!(top.z > top.x);
    }
}
