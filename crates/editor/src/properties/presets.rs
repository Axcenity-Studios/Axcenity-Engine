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

use axcenity_core::{ClassName, Color3, EnumItem, Instance, Value};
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
    /// A colour, 0–255 a channel, as the panel shows it.
    Color([u8; 3]),
}

impl Setting {
    fn value(self) -> Value {
        match self {
            Setting::On(on) => Value::Bool(on),
            Setting::Number(number) => Value::Number(number),
            Setting::Color(rgb) => {
                let [r, g, b] = rgb.map(|channel| f32::from(channel) / 255.0);
                Value::Color3(Color3::new(r, g, b))
            }
        }
    }

    fn matches(self, value: Option<&Value>) -> bool {
        match (self, value) {
            (Setting::On(on), Some(Value::Bool(is))) => on == *is,
            (Setting::Number(number), Some(Value::Number(is))) => (number - is).abs() < 1.0e-6,
            (Setting::Color(rgb), Some(Value::Color3(is))) => {
                let shown = [is.r, is.g, is.b].map(|channel| (channel * 255.0).round());
                rgb.iter()
                    .zip(shown)
                    .all(|(want, is)| (f32::from(*want) - is).abs() < 0.5)
            }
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
            "Follows the light as eyes do, keeping a third of a dark room's darkness. New projects start here.",
        ),
        values: auto![0.0, -2.0, 4.0, 1.5, 0.5, 0.33, 0.0],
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

/// An Atmosphere's looks: its air's thickness, haze, glare around the
/// sun and distance haze. Clear is the class's own (Earth's air).
pub const ATMOSPHERE: &[Preset] = &[
    Preset {
        name: tr_key("Clear"),
        about: tr_key("Earth's clean air: a deep blue sky and far things only a little paler."),
        values: &[
            ("Density", Setting::Number(0.395)),
            ("Haze", Setting::Number(0.0)),
            ("Glare", Setting::Number(0.0)),
            ("AerialPerspective", Setting::Number(0.5)),
        ],
    },
    Preset {
        name: tr_key("Hazy"),
        about: tr_key(
            "A summer haze: a paler horizon, a soft glow round the sun and far hills fading.",
        ),
        values: &[
            ("Density", Setting::Number(0.395)),
            ("Haze", Setting::Number(2.0)),
            ("Glare", Setting::Number(1.0)),
            ("AerialPerspective", Setting::Number(1.5)),
        ],
    },
    Preset {
        name: tr_key("Dusty"),
        about: tr_key("Desert or smoky air: a whitish sky, a dim reddish sun and a short view."),
        values: &[
            ("Density", Setting::Number(0.45)),
            ("Haze", Setting::Number(5.0)),
            ("Glare", Setting::Number(2.5)),
            ("AerialPerspective", Setting::Number(2.5)),
        ],
    },
    Preset {
        name: tr_key("Thin Air"),
        about: tr_key(
            "High in the mountains: a darker blue sky, a sharp sun and a long, clear view.",
        ),
        values: &[
            ("Density", Setting::Number(0.25)),
            ("Haze", Setting::Number(0.0)),
            ("Glare", Setting::Number(0.5)),
            ("AerialPerspective", Setting::Number(0.25)),
        ],
    },
];

/// How an Atmosphere's sun colors as it sets (`SunsetWarmth`,
/// `SunsetTint`). Natural is the class's own.
pub const SUN_COLOR: &[Preset] = &[
    Preset {
        name: tr_key("Natural"),
        about: tr_key("As the air colors it: gold low down, orange-red at the horizon."),
        values: &[
            ("SunsetWarmth", Setting::Number(1.0)),
            ("SunsetTint", Setting::Color([255, 255, 255])),
        ],
    },
    Preset {
        name: tr_key("Golden"),
        about: tr_key("A long golden hour: warm yellow light with less red."),
        values: &[
            ("SunsetWarmth", Setting::Number(0.8)),
            ("SunsetTint", Setting::Color([255, 228, 170])),
        ],
    },
    Preset {
        name: tr_key("Soft Pink"),
        about: tr_key("A gentle pink and peach sunset."),
        values: &[
            ("SunsetWarmth", Setting::Number(0.7)),
            ("SunsetTint", Setting::Color([255, 200, 222])),
        ],
    },
    Preset {
        name: tr_key("Cool"),
        about: tr_key("A pale, cool sunset with little color, as on a cold day."),
        values: &[
            ("SunsetWarmth", Setting::Number(0.4)),
            ("SunsetTint", Setting::Color([222, 232, 255])),
        ],
    },
    Preset {
        name: tr_key("Fiery"),
        about: tr_key("A deep orange-red sunset."),
        values: &[
            ("SunsetWarmth", Setting::Number(1.8)),
            ("SunsetTint", Setting::Color([255, 205, 165])),
        ],
    },
];

/// Clouds' skies: how much of it is cloud and how thick. Partly Cloudy is
/// the class's own.
pub const CLOUDS: &[Preset] = &[
    Preset {
        name: tr_key("Clear"),
        about: tr_key("A few wisps."),
        values: &[
            ("Cover", Setting::Number(0.05)),
            ("Density", Setting::Number(0.4)),
        ],
    },
    Preset {
        name: tr_key("Fair"),
        about: tr_key("Small white clouds with blue between."),
        values: &[
            ("Cover", Setting::Number(0.25)),
            ("Density", Setting::Number(0.5)),
        ],
    },
    Preset {
        name: tr_key("Partly Cloudy"),
        about: tr_key("Half the sky, white on top and gray below."),
        values: &[
            ("Cover", Setting::Number(0.5)),
            ("Density", Setting::Number(0.7)),
        ],
    },
    Preset {
        name: tr_key("Cloudy"),
        about: tr_key("Mostly cloud, with gaps for the sun."),
        values: &[
            ("Cover", Setting::Number(0.75)),
            ("Density", Setting::Number(0.8)),
        ],
    },
    Preset {
        name: tr_key("Overcast"),
        about: tr_key("One thick gray layer: soft light and no sun."),
        values: &[
            ("Cover", Setting::Number(1.0)),
            ("Density", Setting::Number(0.9)),
        ],
    },
];

/// A Color Correction's looks. Neutral is the class's own (no change).
pub const GRADE: &[Preset] = &[
    Preset {
        name: tr_key("Neutral"),
        about: tr_key("No change to the picture."),
        values: &grade(0.0, 0.0, 0.0, [255, 255, 255]),
    },
    Preset {
        name: tr_key("Warm"),
        about: tr_key("A golden, late-afternoon tint."),
        values: &grade(0.0, 0.05, 0.1, [255, 240, 217]),
    },
    Preset {
        name: tr_key("Cool"),
        about: tr_key("A blue, early-morning tint."),
        values: &grade(0.0, 0.05, 0.0, [222, 237, 255]),
    },
    Preset {
        name: tr_key("Vivid"),
        about: tr_key("More contrast and stronger colors."),
        values: &grade(0.0, 0.2, 0.25, [255, 255, 255]),
    },
    Preset {
        name: tr_key("Faded"),
        about: tr_key("Lifted blacks and soft colors, like old film."),
        values: &grade(0.05, -0.2, -0.3, [255, 255, 255]),
    },
    Preset {
        name: tr_key("Black and White"),
        about: tr_key("No color, a little more contrast."),
        values: &grade(0.0, 0.1, -1.0, [255, 255, 255]),
    },
];

/// A Color Correction look's values, in the order every one sets them.
const fn grade(
    brightness: f64,
    contrast: f64,
    saturation: f64,
    tint: [u8; 3],
) -> [(&'static str, Setting); 4] {
    [
        ("Brightness", Setting::Number(brightness)),
        ("Contrast", Setting::Number(contrast)),
        ("Saturation", Setting::Number(saturation)),
        ("TintColor", Setting::Color(tint)),
    ]
}

/// The presets `class`'s section titled `title` has.
pub fn of(class: ClassName, title: &str) -> Option<&'static [Preset]> {
    match (class, title) {
        (ClassName::Lighting, "Exposure") => Some(EXPOSURE),
        (ClassName::Atmosphere, "Atmosphere") => Some(ATMOSPHERE),
        (ClassName::Atmosphere, "Sun Color") => Some(SUN_COLOR),
        (ClassName::Clouds, "Clouds") => Some(CLOUDS),
        (ClassName::ColorCorrectionEffect, "Color Correction") => Some(GRADE),
        _ => None,
    }
}

/// The Weather inspector's one-click presets (`core::weather`), with what
/// each is for, translated. They set the Workspace's wind too, so picking
/// one is an [`Edit::WeatherPreset`].
const WEATHER_ABOUT: [(&str, &str); 8] = [
    (
        tr_key("Clear"),
        tr_key("Nothing falls; the weather is off."),
    ),
    (tr_key("Drizzle"), tr_key("Light rain and damp surfaces.")),
    (
        tr_key("Rain"),
        tr_key("Steady rain, wet surfaces and a breeze."),
    ),
    (
        tr_key("Storm"),
        tr_key("Heavy rain, soaked surfaces and strong wind."),
    ),
    (
        tr_key("Light Snow"),
        tr_key("Gentle snow and a thin cover."),
    ),
    (tr_key("Heavy Snow"), tr_key("Thick snow and a deep cover.")),
    (
        tr_key("Blizzard"),
        tr_key("Driving snow, deep drifts and strong wind."),
    ),
    (
        tr_key("Wet After Rain"),
        tr_key("Nothing falls, but everything is still wet."),
    ),
];

/// Which weather preset a Weather's values are: what falls, how hard, how
/// wet and snowy (not the wind or how long changes take).
fn current_weather(weather: &Instance) -> &'static str {
    let number = |name| weather.property(name).and_then(Value::as_number);
    let falling = match weather.property("Precipitation") {
        Some(Value::EnumItem(item)) => item.item.as_str(),
        _ => "",
    };
    let close = |name, want: f64| number(name).is_some_and(|is| (is - want).abs() < 1.0e-6);
    axcenity_core::weather::WEATHER_PRESETS
        .iter()
        .find(|preset| {
            weather.property("Enabled") == Some(&Value::Bool(preset.enabled))
                && falling == preset.precipitation
                && close("Intensity", preset.intensity)
                && close("Wetness", preset.wetness)
                && close("SnowCover", preset.snow_cover)
                && close("SnowThickness", preset.snow_thickness)
        })
        .map_or(CUSTOM, |preset| preset.name)
}

/// The edits a weather preset makes to its Weather (the wind is the
/// Workspace's, set beside it): `None` for a name that isn't one.
pub fn weather_values(name: &str) -> Option<Vec<(&'static str, Value)>> {
    let preset = axcenity_core::weather::weather_preset(name)?;
    Some(vec![
        ("Enabled", Value::Bool(preset.enabled)),
        (
            "Precipitation",
            Value::EnumItem(EnumItem {
                enum_name: "Precipitation".to_owned(),
                item: preset.precipitation.to_owned(),
            }),
        ),
        ("Intensity", Value::Number(preset.intensity)),
        ("Wetness", Value::Number(preset.wetness)),
        ("SnowCover", Value::Number(preset.snow_cover)),
        ("SnowThickness", Value::Number(preset.snow_thickness)),
        ("TransitionTime", Value::Number(preset.transition_time)),
    ])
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
    if instance.class() == ClassName::Weather && title == "Weather" {
        return Some(PresetHeader {
            current: current_weather(instance),
            choices: WEATHER_ABOUT.to_vec(),
            pick: Box::new(|name| Some(Edit::WeatherPreset(name))),
        });
    }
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
