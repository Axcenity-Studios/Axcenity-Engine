//! The workspace's viewport: an orbit camera with view presets, lighting
//! and backdrop presets, a floor, and drawing the preview World.

use axcenity_core::{ClassName, Color3, InstanceId, PartType, Value, Vector3, World};
use axcenity_locale::tr;
use axcenity_render::Camera;
use axcenity_render::glam::Vec3;

/// The character is 5 units tall, feet at the origin, facing -Z.
pub(super) const HEIGHT: f32 = 5.0;

/// Where the camera looks from: turned `yaw` degrees round the character
/// (0 is in front), `pitch` degrees up, `distance` units from `target`,
/// which panning moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
}

impl Default for Orbit {
    fn default() -> Self {
        ViewPreset::FullBody.orbit()
    }
}

/// The view buttons (brief §3.1: front, side, rear and three-quarter,
/// full body and face).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewPreset {
    FullBody,
    Face,
    Front,
    ThreeQuarter,
    Side,
    Back,
}

impl ViewPreset {
    pub const ALL: [ViewPreset; 6] = [
        ViewPreset::FullBody,
        ViewPreset::Face,
        ViewPreset::Front,
        ViewPreset::ThreeQuarter,
        ViewPreset::Side,
        ViewPreset::Back,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ViewPreset::FullBody => tr("Full body"),
            ViewPreset::Face => tr("Face"),
            ViewPreset::Front => tr("Front"),
            ViewPreset::ThreeQuarter => tr("Three-quarter"),
            ViewPreset::Side => tr("Side"),
            ViewPreset::Back => tr("Back"),
        }
    }

    pub fn orbit(self) -> Orbit {
        let body = Vec3::new(0.0, HEIGHT * 0.5, 0.0);
        let full = |yaw: f32| Orbit {
            yaw,
            pitch: 6.0,
            distance: 13.5,
            target: body,
        };
        match self {
            ViewPreset::FullBody => Orbit {
                yaw: 25.0,
                ..full(0.0)
            },
            ViewPreset::Face => Orbit {
                yaw: 0.0,
                pitch: 0.0,
                distance: 3.2,
                // Straight on at the default character's eyes as the idle
                // holds them (`CharacterWorkspace::focus` finds them on the
                // character shown). Until 2026-12-24 it looked from 12
                // degrees round at the head bone, a tenth of a unit below
                // the eyes, so the face was seen from a little above. The
                // idle stands up straight since 2026-12-26 (its knees and
                // back were bent), the eyes 0.18 units higher.
                target: Vec3::new(0.0, HEIGHT * 0.945, -0.05),
            },
            ViewPreset::Front => full(0.0),
            ViewPreset::ThreeQuarter => full(45.0),
            ViewPreset::Side => full(90.0),
            ViewPreset::Back => full(180.0),
        }
    }
}

impl Orbit {
    pub fn camera(&self) -> Camera {
        let (yaw, pitch) = (self.yaw.to_radians(), self.pitch.to_radians());
        // The character faces -Z: yaw 0 looks at its front from -Z.
        let direction = Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        );
        Camera {
            position: self.target + direction * self.distance,
            look_at: self.target,
            fov_y_degrees: 30.0,
        }
    }

    /// Turns with a drag (`dx`, `dy` in points).
    pub fn turn(&mut self, dx: f32, dy: f32) {
        self.yaw = (self.yaw - dx * 0.4).rem_euclid(360.0);
        self.pitch = (self.pitch + dy * 0.3).clamp(-45.0, 80.0);
    }

    /// Zooms by a scroll (`scroll` points; up is closer).
    pub fn zoom(&mut self, scroll: f32) {
        self.distance = (self.distance * (1.0 - scroll * 0.0015)).clamp(1.2, 30.0);
    }

    /// Pans across the view by a drag (`dx`, `dy` in points), kept near
    /// the character.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let yaw = self.yaw.to_radians();
        let right = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let scale = self.distance * 0.0016;
        self.target += right * (-dx * scale) + Vec3::Y * (dy * scale);
        self.target = self.target.clamp(
            Vec3::new(-4.0, -0.5, -4.0),
            Vec3::new(4.0, HEIGHT + 1.0, 4.0),
        );
    }
}

/// Lighting presets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lighting {
    #[default]
    Studio,
    Daylight,
    Sunset,
    Night,
    /// Soft, even, white light for judging a face: the face preview's own,
    /// chosen on the Expressions page (not in [`Lighting::ALL`]: the
    /// bottom bar is full at 1440 points wide, so no chip is lit there
    /// while it's on).
    Neutral,
}

impl Lighting {
    pub const ALL: [Lighting; 4] = [
        Lighting::Studio,
        Lighting::Daylight,
        Lighting::Sunset,
        Lighting::Night,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Lighting::Studio => tr("Studio"),
            Lighting::Daylight => tr("Daylight"),
            Lighting::Sunset => tr("Sunset"),
            Lighting::Night => tr("Night"),
            Lighting::Neutral => tr("Neutral"),
        }
    }

    /// The time of day it sets on the preview's Lighting.
    fn clock_time(self) -> f64 {
        match self {
            Lighting::Studio => 14.5,
            Lighting::Daylight => 12.5,
            Lighting::Sunset => 18.1,
            Lighting::Night => 21.5,
            Lighting::Neutral => 14.5,
        }
    }
}

/// What's behind the character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backdrop {
    #[default]
    Grey,
    Light,
    Dark,
    Sky,
}

impl Backdrop {
    pub const ALL: [Backdrop; 4] = [
        Backdrop::Grey,
        Backdrop::Light,
        Backdrop::Dark,
        Backdrop::Sky,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Backdrop::Grey => tr("Gray"),
            Backdrop::Light => tr("Light"),
            Backdrop::Dark => tr("Dark"),
            Backdrop::Sky => tr("Sky"),
        }
    }

    /// Top, horizon and ground colours (sRGB), or `None` for the sky.
    fn colors(self) -> Option<[[f32; 3]; 3]> {
        match self {
            Backdrop::Grey => Some([[0.42, 0.44, 0.47], [0.55, 0.56, 0.58], [0.30, 0.30, 0.31]]),
            Backdrop::Light => Some([[0.82, 0.83, 0.85], [0.90, 0.90, 0.91], [0.62, 0.62, 0.63]]),
            Backdrop::Dark => Some([[0.08, 0.09, 0.10], [0.15, 0.16, 0.17], [0.06, 0.06, 0.07]]),
            Backdrop::Sky => None,
        }
    }

    fn floor(self) -> [f32; 3] {
        match self {
            Backdrop::Grey | Backdrop::Sky => [0.46, 0.47, 0.49],
            Backdrop::Light => [0.78, 0.78, 0.79],
            Backdrop::Dark => [0.16, 0.16, 0.17],
        }
    }
}

/// A round floor under the character, for its shadow.
pub(super) fn add_floor(world: &mut World) {
    let _ = add_floor_at(world, 0.0);
}

/// A round floor at `x` along the X axis (side by side, the second
/// character stands on one of its own); `None` if it could not be made.
pub(super) fn add_floor_at(world: &mut World, x: f32) -> Option<InstanceId> {
    let workspace = world.workspace();
    let floor = world.create(ClassName::Part).ok()?;
    let _ = world.set_name(floor, "Floor");
    for (name, value) in [
        ("Shape", Value::PartType(PartType::Cylinder)),
        ("Size", Value::Vector3(Vector3::new(0.4, 14.0, 14.0))),
        ("Position", Value::Vector3(Vector3::new(x, -0.2, 0.0))),
        ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 90.0))),
        ("Anchored", Value::Bool(true)),
    ] {
        let _ = world.set_property(floor, name, value);
    }
    let _ = world.set_parent(floor, Some(workspace));
    Some(floor)
}

/// Sets the preview's time of day and floor colour for the presets.
pub(super) fn apply(world: &mut World, lighting: Lighting, backdrop: Backdrop) {
    let light = world.lighting();
    let _ = world.set_property(light, "ClockTime", Value::Number(lighting.clock_time()));
    let ambient = match lighting {
        Lighting::Night => 0.35,
        // More fill and softer shadow edges: the face's forms read
        // without hard shade across them.
        Lighting::Neutral => 0.62,
        _ => 0.5,
    };
    // (Neutral's fill is grey; the others lean a little blue, as a sky's.)
    let blue = if lighting == Lighting::Neutral {
        1.0
    } else {
        1.05
    };
    let _ = world.set_property(
        light,
        "Ambient",
        Value::Color3(Color3::new(ambient, ambient, ambient * blue)),
    );
    // The Lighting class's defaults, but Neutral's softer shadows.
    let softness = if lighting == Lighting::Neutral {
        0.6
    } else {
        0.2
    };
    let _ = world.set_property(light, "ShadowSoftness", Value::Number(softness));
    let workspace = world.workspace();
    let floors: Vec<_> = world
        .get(workspace)
        .map(|workspace| workspace.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|child| world.get(*child).is_some_and(|part| part.name() == "Floor"))
        .collect();
    let [r, g, b] = backdrop.floor();
    for floor in floors {
        let _ = world.set_property(floor, "Color", Value::Color3(Color3::new(r, g, b)));
    }
}

/// How high over level the Studio and Neutral stages' front light stands,
/// seen from the face, in degrees, and how far round to the side away from
/// the sun: a portrait's key light, 30 degrees round and a little up.
const FRONT_LIGHT_UP: f32 = 15.0;
const FRONT_LIGHT_ROUND: f32 = 30.0;
/// How far the front light is from the face, and its size, in units (about
/// 2 m off, a 0.9 m square: a softbox). Near and large, so its light wraps
/// round the nose and cheeks and it is big enough to see in the eyes.
const FRONT_LIGHT_DISTANCE: f32 = 5.5;
const FRONT_LIGHT_SIZE: f32 = 2.5;
/// How bright the front light is: with the sun at half
/// (`FRONT_LIGHT_SUN`), it is the face's main light, so the sun's side no
/// longer outweighs the other.
const FRONT_LIGHT_BRIGHTNESS: f32 = 2.4;
/// The share of the sun the Studio and Neutral stages keep beside the
/// front light: enough to shape the head from above and light the body,
/// not so much that one side of the face is in shade.
const FRONT_LIGHT_SUN: f32 = 0.5;
/// The eyes' catchlight beside the front light ([`catchlight`]): how high
/// over level it stands, seen from the face, and how far round to the
/// front light's side, in degrees. At the front light's own height its
/// reflection sits in the iris's upper half, as the softbox's square did
/// (half its radius up, engine capture 2026-12-25); at 35 degrees up it
/// fell under the upper lid and didn't show. Half as far round as the
/// front light, so it sits nearer the iris's middle.
const CATCHLIGHT_UP: f32 = 15.0;
const CATCHLIGHT_ROUND: f32 = 15.0;
/// Its radius, in units, at the front light's distance: 0.09 radians
/// from the face, a round reflection about 4 pixels across in a 900-pixel
/// face picture, where the softbox's square was 10.
const CATCHLIGHT_RADIUS: f32 = 0.5;
/// How bright it is: its reflection about as bright as the softbox's was
/// (the highlight's peak keeps (alpha / widened alpha)² of a lamp's, see
/// `area_spread` in lighting.wgsl). It lights nothing else.
const CATCHLIGHT_BRIGHTNESS: f32 = 0.35;

/// The soft front light of the Studio and Neutral stages: a softbox ahead
/// of the face, 15 degrees up and 30 round to the side away from the sun
/// (`sun`, toward it). The sun stands high, so without it both eyes sat in
/// the brows' shadow and nothing in front lit them: the iris and pupil
/// read as one dark disc and the face was dim, its sun side outweighing
/// the other (the faces work, 2026-12-24). A first, weaker version (1.2
/// at 9 units, 25 degrees up, the exposure lowered to 0.88) only softened
/// the shade. Its reflection keeps out of the eyes, where the big square
/// read as a white patch over the iris (Paul, 2026-12-24); [`catchlight`]
/// gives them a small round one. The character capture's `studio-front`
/// light is the same (`player` `character_capture.rs`).
pub fn front_light(sun: Vec3) -> axcenity_render::Light {
    let out = toward(sun, FRONT_LIGHT_ROUND, FRONT_LIGHT_UP);
    axcenity_render::Light {
        position: face() + out * FRONT_LIGHT_DISTANCE,
        color: [1.0, 0.98, 0.95],
        brightness: FRONT_LIGHT_BRIGHTNESS,
        range: FRONT_LIGHT_DISTANCE * 3.0,
        cone: None,
        rect: Some(axcenity_render::RectArea {
            direction: -out,
            right: Vec3::Y.cross(-out),
            width: FRONT_LIGHT_SIZE,
            height: FRONT_LIGHT_SIZE,
        }),
        radius: 0.0,
        room: None,
        id: 0,
        carried: false,
        point_shadows: None,
        highlights: axcenity_render::Highlights::NotOnMirrors,
    }
}

/// The eyes' catchlight beside [`front_light`]: a small round lamp as high
/// and nearer straight ahead, seen only in the eyes (and other mirror-like
/// surfaces), so the light on the face is the front light's alone.
pub fn catchlight(sun: Vec3) -> axcenity_render::Light {
    let out = toward(sun, CATCHLIGHT_ROUND, CATCHLIGHT_UP);
    axcenity_render::Light {
        position: face() + out * FRONT_LIGHT_DISTANCE,
        color: [1.0, 0.98, 0.95],
        brightness: CATCHLIGHT_BRIGHTNESS,
        range: FRONT_LIGHT_DISTANCE * 3.0,
        cone: None,
        rect: None,
        radius: CATCHLIGHT_RADIUS,
        room: None,
        id: 0,
        carried: false,
        point_shadows: None,
        highlights: axcenity_render::Highlights::MirrorsOnly,
    }
}

/// Where the stage's lights aim: the face.
fn face() -> Vec3 {
    Vec3::new(0.0, HEIGHT * 0.92, 0.0)
}

/// The way from the face to a light `round` degrees round to the side the
/// sun (`sun`, toward it) isn't on and `up` degrees over level. The
/// character faces -Z.
fn toward(sun: Vec3, round: f32, up: f32) -> Vec3 {
    let side = if sun.x > 0.0 { -1.0 } else { 1.0 };
    let (round, up) = ((side * round).to_radians(), up.to_radians());
    Vec3::new(round.sin() * up.cos(), up.sin(), -round.cos() * up.cos())
}

/// Whether `lighting` has the front light: the Studio and Neutral stages
/// (the others are outdoors, or night).
fn has_front_light(lighting: Lighting) -> bool {
    matches!(lighting, Lighting::Studio | Lighting::Neutral)
}

/// Adds the stage's own lights to `list`: the front light and the eyes'
/// catchlight under the Studio and Neutral lighting ([`front_light`],
/// [`catchlight`]), with the sun at `FRONT_LIGHT_SUN` of its strength.
pub(super) fn stage_lights(list: &mut axcenity_render::DrawList, lighting: Lighting) {
    if has_front_light(lighting) {
        list.lights.push(front_light(list.sun.direction));
        list.lights.push(catchlight(list.sun.direction));
        list.sun.intensity *= FRONT_LIGHT_SUN;
    }
}

/// Paints the backdrop's colours into the draw list's sky (the sky preset
/// keeps the procedural sky).
pub(super) fn backdrop(list: &mut axcenity_render::DrawList, backdrop: Backdrop) {
    if let Some([top, horizon, ground]) = backdrop.colors() {
        list.sky.top_color = top;
        list.sky.horizon_color = horizon;
        list.sky.ground_color = ground;
        list.sky.image = None;
        list.sky.atmosphere = None;
    }
    list.fog = Default::default();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The front light stands ahead of the face (the character faces -Z),
    /// up and round to the side away from the sun, and shines at the face.
    #[test]
    fn the_front_light_is_ahead_of_the_face_away_from_the_sun() {
        for sun in [Vec3::new(0.5, 0.8, -0.3), Vec3::new(-0.5, 0.8, -0.3)] {
            let light = front_light(sun.normalize());
            let face = Vec3::new(0.0, HEIGHT * 0.92, 0.0);
            let out = (light.position - face).normalize();
            assert!(out.z < -0.7, "ahead of the face: {out}");
            assert!((out.y.asin().to_degrees() - FRONT_LIGHT_UP).abs() < 0.1);
            assert!(out.x * sun.x < 0.0, "away from the sun's side");
            let rect = light.rect.expect("a softbox");
            assert!(rect.direction.normalize().dot(-out) > 0.999);
            assert_eq!(light.highlights, axcenity_render::Highlights::NotOnMirrors);
        }
        assert!(has_front_light(Lighting::Studio) && has_front_light(Lighting::Neutral));
        assert!(!has_front_light(Lighting::Sunset) && !has_front_light(Lighting::Daylight));
    }

    /// The catchlight stands as high as the front light and nearer
    /// straight ahead, on its side, small and round, and lights only
    /// mirror-like surfaces.
    #[test]
    fn the_catchlight_is_small_beside_the_front_light_and_only_in_the_eyes() {
        for sun in [Vec3::new(0.5, 0.8, -0.3), Vec3::new(-0.5, 0.8, -0.3)] {
            let sun = sun.normalize();
            let (front, catch) = (front_light(sun), catchlight(sun));
            let out = (catch.position - face()).normalize();
            let front_out = (front.position - face()).normalize();
            assert!((out.y.asin().to_degrees() - CATCHLIGHT_UP).abs() < 0.1);
            assert!(
                (out.y - front_out.y).abs() < 1e-4,
                "as high as the front light"
            );
            assert!(out.x.abs() < front_out.x.abs(), "nearer straight ahead");
            assert!(out.x * front_out.x > 0.0, "on the front light's side");
            assert!(catch.rect.is_none() && catch.radius > 0.0);
            assert!(catch.radius < FRONT_LIGHT_SIZE * 0.25);
            assert_eq!(catch.highlights, axcenity_render::Highlights::MirrorsOnly);
        }
    }

    /// Under the Studio lighting the front light is the face's key: it is
    /// added and the sun kept at half; outdoors nothing changes.
    #[test]
    fn the_studio_keeps_half_the_sun_beside_its_front_light() {
        let empty = || {
            let mut list = axcenity_scene::build_draw_list(
                &World::new(),
                &axcenity_assets::Assets::default(),
                ViewPreset::Face.orbit().camera(),
            );
            list.sun.intensity = 3.0;
            list
        };
        let mut studio = empty();
        stage_lights(&mut studio, Lighting::Studio);
        assert_eq!(studio.lights.len(), 2);
        assert_eq!(studio.sun.intensity, 3.0 * FRONT_LIGHT_SUN);
        let mut outdoors = empty();
        stage_lights(&mut outdoors, Lighting::Daylight);
        assert!(outdoors.lights.is_empty());
        assert_eq!(outdoors.sun.intensity, 3.0);
    }
}
