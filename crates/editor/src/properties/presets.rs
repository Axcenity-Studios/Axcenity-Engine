//! Presets in a section's header (the inspector overhaul, Paul
//! 2026-12-24): one pick sets the section's settings together, as one undo
//! step, and the header says "Custom" once any of them is changed.
//!
//! Lighting's Exposure is the first. Its values come from the interior
//! lighting work: a new project starts on **Natural** (Dark Keep and
//! Brighten Speed 0.5, so rooms stay darker than the street, as Paul
//! asked), **Even** is the class's own defaults (every scene brought to
//! the same brightness), and **Interior** never keeps less of the dark
//! than Natural does.

use axcenity_core::{ClassName, Instance, Value};
use axcenity_locale::tr_key;

use super::{Edit, PresetHeader};

/// A preset: what it's called, what it's for, and what it sets.
pub struct Preset {
    pub name: &'static str,
    pub about: &'static str,
    pub values: &'static [(&'static str, Setting)],
}

/// One value a preset sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Setting {
    On(bool),
    Number(f64),
}

impl Setting {
    fn value(self) -> Value {
        match self {
            Setting::On(on) => Value::Bool(on),
            Setting::Number(number) => Value::Number(number),
        }
    }

    fn matches(self, value: Option<&Value>) -> bool {
        match (self, value) {
            (Setting::On(on), Some(Value::Bool(is))) => on == *is,
            (Setting::Number(number), Some(Value::Number(is))) => (number - is).abs() < 1.0e-6,
            _ => false,
        }
    }
}

/// What a preset that matches none says.
pub const CUSTOM: &str = tr_key("Custom");

/// Automatic exposure's settings, in the order every exposure preset sets
/// them.
const AUTO: [&str; 7] = [
    "ExposureCompensation",
    "MinExposure",
    "MaxExposure",
    "ExposureAdaptationSpeed",
    "ExposureBrightenSpeed",
    "ExposureDarkKeep",
    "LocalExposure",
];

/// An automatic exposure preset's values: Auto Exposure on, then
/// [`AUTO`]'s in order.
macro_rules! auto {
    ($($value:expr),* $(,)?) => {{
        const NUMBERS: [f64; 7] = [$($value),*];
        &[
            ("AutoExposure", Setting::On(true)),
            (AUTO[0], Setting::Number(NUMBERS[0])),
            (AUTO[1], Setting::Number(NUMBERS[1])),
            (AUTO[2], Setting::Number(NUMBERS[2])),
            (AUTO[3], Setting::Number(NUMBERS[3])),
            (AUTO[4], Setting::Number(NUMBERS[4])),
            (AUTO[5], Setting::Number(NUMBERS[5])),
            (AUTO[6], Setting::Number(NUMBERS[6])),
        ]
    }};
}

/// Lighting's exposure presets.
pub const EXPOSURE: &[Preset] = &[
    Preset {
        name: tr_key("Natural"),
        about: tr_key(
            "Follows the light as eyes do, keeping half of a dark room's darkness. New projects start here.",
        ),
        values: auto![0.0, -2.0, 2.0, 1.5, 0.5, 0.5, 0.0],
    },
    Preset {
        name: tr_key("Even"),
        about: tr_key("Brings every scene to the same brightness, bright or dark."),
        values: auto![0.0, -2.0, 2.0, 1.5, 0.0, 0.0, 0.0],
    },
    Preset {
        name: tr_key("Interior"),
        about: tr_key(
            "A wider range for rooms and windows, evening out bright and dark areas a little.",
        ),
        values: auto![0.0, -4.0, 4.0, 1.0, 0.5, 0.5, 0.3],
    },
    Preset {
        name: tr_key("Night"),
        about: tr_key("Keeps most of the dark, so night stays night, a little darker overall."),
        values: auto![-0.5, -6.0, 2.0, 0.8, 0.5, 0.7, 0.2],
    },
    Preset {
        name: tr_key("Fixed"),
        about: tr_key(
            "No automatic exposure: the picture keeps one brightness, set by Fixed Exposure.",
        ),
        values: &[("AutoExposure", Setting::On(false))],
    },
];

/// The presets `class`'s section titled `title` has.
pub fn of(class: ClassName, title: &str) -> Option<&'static [Preset]> {
    match (class, title) {
        (ClassName::Lighting, "Exposure") => Some(EXPOSURE),
        _ => None,
    }
}

/// Which of `presets` `instance`'s values are: the first whose every
/// value matches, or [`CUSTOM`].
pub fn current(instance: &Instance, presets: &[Preset]) -> &'static str {
    presets
        .iter()
        .find(|preset| {
            preset
                .values
                .iter()
                .all(|(name, setting)| setting.matches(instance.property(name)))
        })
        .map_or(CUSTOM, |preset| preset.name)
}

/// The edit picking `name` among `presets` makes: its values, as one undo
/// step of its own. Fixed also puts Fixed Exposure back to 1.
pub fn pick(presets: &[Preset], name: &str) -> Option<Edit> {
    let preset = presets.iter().find(|preset| preset.name == name)?;
    let mut values: Vec<(&'static str, Value)> = preset
        .values
        .iter()
        .map(|(name, setting)| (*name, setting.value()))
        .collect();
    if preset.name == "Fixed" {
        values.push(("Exposure", Value::Number(1.0)));
    }
    Some(Edit::Properties {
        label: "Use preset",
        values,
        whole: true,
    })
}

/// The dropdown the header of `instance`'s section `title` has, if any.
pub(super) fn header(instance: &Instance, title: &str) -> Option<PresetHeader> {
    let presets = of(instance.class(), title)?;
    Some(PresetHeader {
        current: current(instance, presets),
        choices: presets
            .iter()
            .map(|preset| (preset.name, preset.about))
            .collect(),
        pick: Box::new(move |name| pick(presets, name)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::World;

    /// A new project's Lighting reads as Natural, a fresh Lighting (the
    /// class's defaults, with Auto Exposure off) as Fixed; each preset
    /// picked reads as itself, and changing a value reads as Custom.
    #[test]
    fn each_exposure_preset_reads_as_itself_and_a_change_as_custom() {
        let mut world = World::new();
        let lighting = world.lighting();
        let read = |world: &World| current(world.get(lighting).unwrap(), EXPOSURE);
        assert_eq!(read(&world), "Fixed");
        for preset in EXPOSURE {
            let Some(Edit::Properties { values, whole, .. }) = pick(EXPOSURE, preset.name) else {
                panic!("{} picks nothing", preset.name);
            };
            assert!(whole, "a preset is its own undo step");
            for (name, value) in values {
                world.set_property(lighting, name, value).unwrap();
            }
            assert_eq!(read(&world), preset.name);
        }
        // Natural, the start of a new project.
        let Some(Edit::Properties { values, .. }) = pick(EXPOSURE, "Natural") else {
            unreachable!()
        };
        for (name, value) in values {
            world.set_property(lighting, name, value).unwrap();
        }
        assert_eq!(read(&world), "Natural");
        world
            .set_property(lighting, "ExposureDarkKeep", Value::Number(0.25))
            .unwrap();
        assert_eq!(read(&world), CUSTOM);
    }

    /// Even is the class's own automatic exposure values.
    #[test]
    fn even_is_the_class_defaults() {
        let defaults: std::collections::HashMap<_, _> = ClassName::Lighting
            .default_properties()
            .into_iter()
            .collect();
        let even = EXPOSURE
            .iter()
            .find(|preset| preset.name == "Even")
            .unwrap();
        for (name, setting) in even.values {
            if *name != "AutoExposure" {
                assert!(setting.matches(defaults.get(name)), "{name}");
            }
        }
    }
}
