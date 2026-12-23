//! A Camera's physical lens (engineering toolkit M5): focal length and
//! sensor size give the field of view, f-stop and focus give depth of
//! field, and shutter, ISO and f-stop give the exposure, as on a real
//! camera.
//!
//! A Camera's `LensMode` Simple keeps `FieldOfView` as it's typed. Physical
//! works it out from `FocalLength` (millimetres) and the sensor's height
//! (`SensorSize`, or `SensorWidth` and `SensorHeight` for Custom): the
//! vertical field of view is `2·atan(h / 2f)`. Its `FStop` and
//! `FocusDistance` (units) give a thin lens's circle of confusion, which the
//! renderer's depth of field blurs by. `ExposureMode` Manual sets the
//! exposure from `ShutterSpeed` (seconds), `ISO` and `FStop` by the EV100
//! formula instead of the scene's own. `ShutterAngle` (180° by default)
//! sets how long the motion blur effect's streaks are, as a share of a
//! frame.

use crate::units::METRES_PER_UNIT;
use crate::{Instance, Value};

/// A sensor size preset (`CameraSensorSize`): its width and height in
/// millimetres.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SensorSize {
    /// 36 × 24 mm, a full-frame stills camera.
    #[default]
    FullFrame,
    /// 24.89 × 18.66 mm, a Super 35 cinema camera's 4-perf gate.
    Super35,
    /// 23.6 × 15.7 mm, APS-C.
    ApsC,
    /// 17.3 × 13 mm, Micro Four Thirds.
    MicroFourThirds,
    /// 70.41 × 52.63 mm, the IMAX 15/70 film gate.
    Imax,
    /// `SensorWidth` × `SensorHeight`.
    Custom,
}

impl SensorSize {
    pub const NAMES: [&'static str; 6] = [
        "FullFrame",
        "Super35",
        "ApsC",
        "MicroFourThirds",
        "Imax",
        "Custom",
    ];

    /// The preset named `name`, if there's one.
    pub fn from_name(name: &str) -> Option<SensorSize> {
        Some(match name {
            "FullFrame" => SensorSize::FullFrame,
            "Super35" => SensorSize::Super35,
            "ApsC" => SensorSize::ApsC,
            "MicroFourThirds" => SensorSize::MicroFourThirds,
            "Imax" => SensorSize::Imax,
            "Custom" => SensorSize::Custom,
            _ => return None,
        })
    }

    /// Width and height in millimetres; `None` for Custom.
    pub fn millimetres(self) -> Option<(f64, f64)> {
        Some(match self {
            SensorSize::FullFrame => (36.0, 24.0),
            SensorSize::Super35 => (24.89, 18.66),
            SensorSize::ApsC => (23.6, 15.7),
            SensorSize::MicroFourThirds => (17.3, 13.0),
            SensorSize::Imax => (70.41, 52.63),
            SensorSize::Custom => return None,
        })
    }
}

/// The vertical field of view in degrees of a lens `focal` millimetres
/// long on a sensor `height` millimetres tall.
pub fn vertical_fov(focal: f64, height: f64) -> f64 {
    2.0 * (height / (2.0 * focal.max(1e-6))).atan().to_degrees()
}

/// The focal length in millimetres that sees `degrees` from top to bottom
/// on a sensor `height` millimetres tall.
pub fn focal_for_fov(degrees: f64, height: f64) -> f64 {
    height / (2.0 * (degrees.to_radians() / 2.0).tan().max(1e-9))
}

/// A thin lens's circle of confusion on the sensor, in millimetres: how
/// wide a point `distance` metres away is drawn by a lens `focal`
/// millimetres long at f-stop `f_stop` focused `focus` metres away.
/// 0 at the focus distance.
pub fn circle_of_confusion(focal: f64, f_stop: f64, focus: f64, distance: f64) -> f64 {
    let (f, s, d) = (focal / 1000.0, focus.max(1e-6), distance.max(1e-6));
    if s <= f {
        return 0.0;
    }
    let aperture = f / f_stop.max(0.1);
    1000.0 * aperture * f * (d - s).abs() / (d * (s - f))
}

/// The exposure value at ISO 100 of a shot at f-stop `f_stop`, `shutter`
/// seconds open and at `iso`: `log2(N² / t) − log2(ISO / 100)`.
pub fn ev100(f_stop: f64, shutter: f64, iso: f64) -> f64 {
    (f_stop * f_stop / shutter.max(1e-9)).log2() - (iso.max(1.0) / 100.0).log2()
}

/// The exposure multiplier for `ev100`, matched so that the engine's own
/// starting exposure (1) is a sunny-sixteen day: f/16, 1/100 s at ISO 100.
pub fn exposure_of_ev100(ev100: f64) -> f64 {
    let sunny = self::ev100(16.0, 1.0 / 100.0, 100.0);
    2f64.powf(sunny - ev100)
}

/// How long motion blur's streaks are as a share of a frame for a shutter
/// angle in degrees: 180° is half a frame, as cinema cameras shoot.
pub fn shutter_share(angle: f64) -> f64 {
    (angle / 360.0).clamp(0.0, 1.0)
}

/// How a Camera's view is exposed (`CameraExposureMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExposureMode {
    /// The scene's own exposure (Lighting and its effects).
    #[default]
    Auto,
    /// From `ShutterSpeed`, `ISO` and `FStop`.
    Manual,
}

/// A Camera's lens, read from its properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraLens {
    /// `LensMode` is Physical.
    pub physical: bool,
    /// `FieldOfView`, in degrees, as typed.
    pub field_of_view: f64,
    /// Millimetres.
    pub focal_length: f64,
    /// The sensor's width and height, in millimetres.
    pub sensor: (f64, f64),
    pub f_stop: f64,
    /// In units.
    pub focus_distance: f64,
    pub exposure: ExposureMode,
    /// Seconds.
    pub shutter_speed: f64,
    pub iso: f64,
    /// Degrees.
    pub shutter_angle: f64,
}

impl CameraLens {
    /// The lens of `camera`, a Camera Instance (defaults for what it lacks).
    pub fn of(camera: &Instance) -> CameraLens {
        let number = |name: &str, default: f64| {
            camera
                .property(name)
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
        };
        let item = |name: &str| match camera.property(name) {
            Some(Value::EnumItem(item)) => Some(item.item.clone()),
            _ => None,
        };
        let size = item("SensorSize")
            .and_then(|name| SensorSize::from_name(&name))
            .unwrap_or_default();
        let sensor = size.millimetres().unwrap_or((
            number("SensorWidth", 36.0).clamp(1.0, 200.0),
            number("SensorHeight", 24.0).clamp(1.0, 200.0),
        ));
        CameraLens {
            physical: item("LensMode").as_deref() == Some("Physical"),
            field_of_view: number("FieldOfView", 50.0).clamp(1.0, 120.0),
            focal_length: number("FocalLength", 35.0).clamp(1.0, 2000.0),
            sensor,
            f_stop: number("FStop", 2.8).clamp(0.5, 64.0),
            focus_distance: number("FocusDistance", 20.0).max(0.01),
            exposure: if item("ExposureMode").as_deref() == Some("Manual") {
                ExposureMode::Manual
            } else {
                ExposureMode::Auto
            },
            shutter_speed: number("ShutterSpeed", 1.0 / 50.0).clamp(1e-5, 60.0),
            iso: number("ISO", 100.0).clamp(25.0, 409_600.0),
            shutter_angle: number("ShutterAngle", 180.0).clamp(0.0, 360.0),
        }
    }

    /// The vertical field of view it draws, in degrees: worked out from
    /// the focal length and sensor when physical, else `FieldOfView`.
    pub fn vertical_fov(&self) -> f64 {
        if self.physical {
            vertical_fov(self.focal_length, self.sensor.1).clamp(1.0, 120.0)
        } else {
            self.field_of_view
        }
    }

    /// The exposure multiplier it draws with, when Manual.
    pub fn manual_exposure(&self) -> Option<f64> {
        (self.exposure == ExposureMode::Manual)
            .then(|| exposure_of_ev100(ev100(self.f_stop, self.shutter_speed, self.iso)))
    }

    /// The circle of confusion for something `distance` units away, as a
    /// share of the picture's height (0 unless physical).
    pub fn blur_share(&self, distance: f64) -> f64 {
        if !self.physical {
            return 0.0;
        }
        circle_of_confusion(
            self.focal_length,
            self.f_stop,
            self.focus_distance * METRES_PER_UNIT,
            distance * METRES_PER_UNIT,
        ) / self.sensor.1
    }

    /// `K` such that a point `d` units away blurs to `K·|d − s| / d` of the
    /// picture's height, `s` the focus distance: what the renderer's depth
    /// of field takes. 0 unless physical.
    pub fn blur_coefficient(&self) -> f64 {
        if !self.physical {
            return 0.0;
        }
        let f = self.focal_length / 1000.0;
        let s = self.focus_distance * METRES_PER_UNIT;
        if s <= f {
            return 0.0;
        }
        let aperture = f / self.f_stop;
        1000.0 * aperture * f / (s - f) / self.sensor.1
    }
}

/// The vertical field of view `camera` (a Camera Instance) draws with, in
/// degrees.
pub fn field_of_view_of(camera: &Instance) -> f32 {
    CameraLens::of(camera).vertical_fov() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClassName, EnumItem, World};

    fn near(a: f64, b: f64, within: f64) -> bool {
        (a - b).abs() <= within
    }

    #[test]
    fn known_lenses_see_their_published_fields_of_view() {
        // Full frame: a 50 mm sees 27.0° up and down, a 24 mm 53.1°, an
        // 85 mm 16.1°.
        assert!(near(vertical_fov(50.0, 24.0), 26.99, 0.01));
        assert!(near(vertical_fov(24.0, 24.0), 53.13, 0.01));
        assert!(near(vertical_fov(85.0, 24.0), 16.07, 0.01));
        // Super 35 with a 35 mm: 29.85°.
        assert!(near(vertical_fov(35.0, 18.66), 29.85, 0.01));
        assert!(near(
            focal_for_fov(vertical_fov(42.0, 24.0), 24.0),
            42.0,
            1e-9
        ));
    }

    #[test]
    fn the_circle_of_confusion_matches_the_thin_lens() {
        // A 50 mm at f/2 focused at 3 m: a point at 6 m blurs to
        // 50·25·3 / (6·2950) mm = 0.2119 mm; at 3 m it's sharp.
        assert!(near(
            circle_of_confusion(50.0, 2.0, 3.0, 6.0),
            0.21186,
            1e-4
        ));
        assert_eq!(circle_of_confusion(50.0, 2.0, 3.0, 3.0), 0.0);
        // Stopping down to f/8 makes it a quarter.
        assert!(near(
            circle_of_confusion(50.0, 8.0, 3.0, 6.0) * 4.0,
            circle_of_confusion(50.0, 2.0, 3.0, 6.0),
            1e-12
        ));
        // Far away it tends to A·f / (s − f).
        assert!(near(
            circle_of_confusion(50.0, 2.0, 3.0, 1e7),
            25.0 * 50.0 / 2950.0,
            1e-5
        ));
    }

    #[test]
    fn exposure_follows_the_ev100_formula() {
        assert!(near(ev100(16.0, 1.0 / 100.0, 100.0), 14.64, 0.01));
        assert!(near(ev100(1.0, 1.0, 100.0), 0.0, 1e-12));
        // One stop more light doubles the exposure.
        let base = exposure_of_ev100(ev100(8.0, 1.0 / 100.0, 100.0));
        let slower = exposure_of_ev100(ev100(8.0, 1.0 / 50.0, 100.0));
        let higher_iso = exposure_of_ev100(ev100(8.0, 1.0 / 100.0, 200.0));
        assert!(near(slower / base, 2.0, 1e-9));
        assert!(near(higher_iso / base, 2.0, 1e-9));
        assert!(near(
            exposure_of_ev100(ev100(16.0, 0.01, 100.0)),
            1.0,
            1e-12
        ));
        assert_eq!(shutter_share(180.0), 0.5);
    }

    #[test]
    fn a_camera_s_lens_is_read_from_its_properties() {
        let mut world = World::new();
        let id = world.create(ClassName::Camera).unwrap();
        let item = |enum_name: &str, item: &str| {
            Value::EnumItem(EnumItem {
                enum_name: enum_name.to_owned(),
                item: item.to_owned(),
            })
        };
        let simple = CameraLens::of(world.get(id).unwrap());
        assert!(!simple.physical);
        assert_eq!(field_of_view_of(world.get(id).unwrap()), 50.0);
        world
            .set_property(id, "LensMode", item("CameraLensMode", "Physical"))
            .unwrap();
        world
            .set_property(id, "FocalLength", Value::Number(50.0))
            .unwrap();
        assert!(near(
            f64::from(field_of_view_of(world.get(id).unwrap())),
            26.99,
            0.01
        ));
        world
            .set_property(id, "SensorSize", item("CameraSensorSize", "Imax"))
            .unwrap();
        let imax = CameraLens::of(world.get(id).unwrap());
        assert_eq!(imax.sensor, (70.41, 52.63));
        assert!(imax.vertical_fov() > 50.0);
        assert_eq!(imax.manual_exposure(), None);
        world
            .set_property(id, "ExposureMode", item("CameraExposureMode", "Manual"))
            .unwrap();
        assert!(
            CameraLens::of(world.get(id).unwrap())
                .manual_exposure()
                .is_some()
        );
        // The coefficient gives the same blur as the full formula.
        let lens = CameraLens::of(world.get(id).unwrap());
        let d = 60.0;
        let s = lens.focus_distance;
        assert!(near(
            lens.blur_coefficient() * (d - s).abs() / d,
            lens.blur_share(d),
            1e-9
        ));
    }
}
