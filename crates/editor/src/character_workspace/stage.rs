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
                yaw: 12.0,
                pitch: 2.0,
                distance: 3.2,
                // The default character's head bone as the idle holds it.
                target: Vec3::new(0.0, HEIGHT * 0.89, -0.05),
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
/// the sun.
const FRONT_LIGHT_UP: f32 = 25.0;
const FRONT_LIGHT_ROUND: f32 = 30.0;
/// How far the front light is from the face, and its size, in units (about
/// 3 m off, a 1.4 m square: a softbox).
const FRONT_LIGHT_DISTANCE: f32 = 9.0;
const FRONT_LIGHT_SIZE: f32 = 2.5;
/// How bright the front light is: lamps fall off with the square of the
/// distance (plus 1), so at 8 units off this lights the face about a fifth
/// as strongly as the sun (3) does.
const FRONT_LIGHT_BRIGHTNESS: f32 = 1.2;

/// The soft front light of the Studio and Neutral stages: a softbox ahead
/// of the face, 25 degrees up and a little to the side away from the sun
/// (`sun`, toward it). The sun stands high, so without it both eyes sat in
/// the brows' shadow and nothing in front put a light in them: the iris
/// and pupil read as one dark disc (the faces work, 2026-12-24). Its
/// light fills the eye sockets and under the nose and puts a catchlight in
/// each eye; the exposure is lowered to match, so the skin isn't brighter
/// overall. The character capture's `studio-front` light is the
/// same (`player` `character_capture.rs`).
pub fn front_light(sun: Vec3) -> axcenity_render::Light {
    let face = Vec3::new(0.0, HEIGHT * 0.92, 0.0);
    // The character faces -Z; round toward the side the sun isn't on.
    let side = if sun.x > 0.0 { -1.0 } else { 1.0 };
    let (round, up) = (
        (side * FRONT_LIGHT_ROUND).to_radians(),
        FRONT_LIGHT_UP.to_radians(),
    );
    let out = Vec3::new(round.sin() * up.cos(), up.sin(), -round.cos() * up.cos());
    axcenity_render::Light {
        position: face + out * FRONT_LIGHT_DISTANCE,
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
        point_shadows: None,
    }
}

/// The exposure under the front light, so the skin is no brighter overall
/// for it: the light lifts the shade (the eye sockets, under the nose) and
/// the lit side gives back as much.
const FRONT_LIGHT_EXPOSURE: f32 = 0.88;

/// Whether `lighting` has the front light: the Studio and Neutral stages
/// (the others are outdoors, or night).
fn has_front_light(lighting: Lighting) -> bool {
    matches!(lighting, Lighting::Studio | Lighting::Neutral)
}

/// Adds the stage's own lights to `list`: the front light under the
/// Studio and Neutral lighting ([`front_light`]).
pub(super) fn stage_lights(list: &mut axcenity_render::DrawList, lighting: Lighting) {
    if has_front_light(lighting) {
        list.lights.push(front_light(list.sun.direction));
        list.post.exposure *= FRONT_LIGHT_EXPOSURE;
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
        }
        assert!(has_front_light(Lighting::Studio) && has_front_light(Lighting::Neutral));
        assert!(!has_front_light(Lighting::Sunset) && !has_front_light(Lighting::Daylight));
    }
}
