//! One-click looks for water (2026-12-20): a calm lake, a sheltered
//! harbor, a river, a coastal sea (2026-12-21), the open ocean, a
//! stormy one, a pond (2026-12-30) and a northern sea (2026-12-31), each
//! a set of a Terrain's or WaterVolume's water properties (`docs/rendering/water.md`).
//! The editor's Water section and scripts (`ApplyWaterPreset`) apply the
//! same ones.
//!
//! They differ in more than wave height: the length of the biggest waves
//! sets the scale of everything the shader draws on them (the wind's
//! patches, the chop and the ripples), steepness (height for length)
//! decides whether crests break into whitecaps, and variation how much the
//! wind's slicks and gusts change the water from place to place.

use crate::{Color3, InstanceId, PropertyError, Value, Vector3, World};

/// One of the water presets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterPreset {
    pub name: &'static str,
    /// What it's for, for the editor's tooltip.
    pub about: &'static str,
    /// `WaterColor`: what deep water scatters.
    pub color: [f32; 3],
    pub clarity: f64,
    pub wave_height: f64,
    pub wave_length: f64,
    pub wave_speed: f64,
    pub wave_variation: f64,
    /// How fast the water flows along its `WaveDirection`, units a second
    /// (`WaterCurrent`).
    pub current: f64,
    /// `SwellHeight` and `SwellLength`: the long swell under the waves
    /// (none on a lake or a river).
    pub swell_height: f64,
    pub swell_length: f64,
    /// How far the swell's way is turned from the wind's (`WaveDirection`),
    /// degrees: swell comes from a storm elsewhere.
    pub swell_turn: f64,
    /// `WaterTurbidity` and `TurbidityColor`: what's held in the water.
    pub turbidity: f64,
    pub turbidity_color: [f32; 3],
    /// `DepthTint`: how much what's under takes the water's colour with depth.
    pub depth_tint: f64,
    /// `Disturbance`: small rings now and then on calm water.
    pub disturbance: f64,
}

/// The presets, in the order the editor shows them.
pub const WATER_PRESETS: [WaterPreset; 8] = [
    WaterPreset {
        name: "Calm Lake",
        about: "Still, clear water: low ripples, glassy slicks between the wind's cat's paws",
        color: [0.03, 0.11, 0.11],
        clarity: 6.0,
        wave_height: 0.05,
        wave_length: 4.0,
        wave_speed: 0.8,
        wave_variation: 0.9,
        current: 0.0,
        swell_height: 0.0,
        swell_length: 160.0,
        swell_turn: 0.0,
        turbidity: 0.03,
        turbidity_color: [0.4, 0.38, 0.3],
        depth_tint: 0.6,
        disturbance: 0.35,
    },
    WaterPreset {
        name: "Sheltered Harbor",
        about: "Murky water behind a breakwater: short, low chop and calm patches",
        color: [0.02, 0.09, 0.1],
        clarity: 3.0,
        wave_height: 0.12,
        wave_length: 6.0,
        wave_speed: 0.9,
        wave_variation: 0.85,
        current: 0.0,
        // What swell gets round the breakwater, low and slow.
        swell_height: 0.15,
        swell_length: 120.0,
        swell_turn: 30.0,
        turbidity: 0.2,
        turbidity_color: [0.3, 0.33, 0.29],
        depth_tint: 0.5,
        disturbance: 0.0,
    },
    WaterPreset {
        name: "River",
        about: "Shallow, greenish water flowing along WaveDirection, its ripples carried downstream",
        color: [0.04, 0.1, 0.08],
        clarity: 2.5,
        wave_height: 0.06,
        wave_length: 3.0,
        wave_speed: 1.1,
        wave_variation: 0.8,
        current: 3.0,
        swell_height: 0.0,
        swell_length: 160.0,
        swell_turn: 0.0,
        turbidity: 0.25,
        turbidity_color: [0.46, 0.4, 0.3],
        depth_tint: 0.4,
        disturbance: 0.1,
    },
    WaterPreset {
        name: "Coastal Sea",
        about: "Clear green-blue water near a shore: a long swell rolling in under short wind chop",
        color: [0.01, 0.07, 0.11],
        // Clear (2026-12-31, beside photos of sunny beaches): what's in it
        // barely dims the light over 80 units (28 m), so the water itself
        // soaks the light up, red first (the renderer's `WATER_PURE`): its
        // shallows over sand are nearly unseen at the edge, turquoise a
        // metre or two down and blue-green deeper. Until then clarity 5
        // with a depth tint of 0.8 painted the colour on, and the first
        // metres over a beach read grey-brown.
        clarity: 80.0,
        wave_height: 0.3,
        wave_length: 18.0,
        wave_speed: 1.0,
        wave_variation: 0.8,
        current: 0.0,
        swell_height: 0.9,
        swell_length: 150.0,
        swell_turn: -25.0,
        // A trace of pale silt: 0.05 of brown silt scattered a fifth of the
        // light a unit, and the first metres over a beach were grey-brown
        // haze rather than clear water over the sand (2026-12-30); 0.03 of
        // pale silt hazed the far sea pale (2026-12-31). The cloudier
        // choice is the Northern Sea.
        turbidity: 0.004,
        turbidity_color: [0.55, 0.6, 0.6],
        depth_tint: 0.0,
        disturbance: 0.0,
    },
    WaterPreset {
        name: "Northern Sea",
        about: "Gray-green sea near a cold shore: cloudier water under a steady swell",
        color: [0.03, 0.08, 0.08],
        // The Coastal Sea's cloudier choice (2026-12-31): silt and a depth
        // tint grey it toward green, and the bed fades within a few metres.
        clarity: 8.0,
        wave_height: 0.4,
        wave_length: 18.0,
        wave_speed: 1.0,
        wave_variation: 0.8,
        current: 0.0,
        swell_height: 1.1,
        swell_length: 160.0,
        swell_turn: -25.0,
        turbidity: 0.04,
        turbidity_color: [0.45, 0.5, 0.47],
        depth_tint: 0.5,
        disturbance: 0.0,
    },
    WaterPreset {
        name: "Open Ocean",
        about: "Deep blue sea: long swell with wind chop crossing it",
        color: [0.01, 0.07, 0.13],
        // Clearer still, its colour the water's own (as the Coastal Sea).
        clarity: 120.0,
        wave_height: 0.6,
        wave_length: 22.0,
        wave_speed: 1.0,
        wave_variation: 0.75,
        current: 0.0,
        swell_height: 1.4,
        swell_length: 240.0,
        swell_turn: 20.0,
        turbidity: 0.0,
        turbidity_color: [0.42, 0.36, 0.26],
        depth_tint: 0.0,
        disturbance: 0.0,
    },
    WaterPreset {
        name: "Stormy Ocean",
        about: "Gray-green, steep sea: high waves breaking into whitecaps in the gusts",
        color: [0.03, 0.07, 0.08],
        clarity: 3.0,
        wave_height: 1.6,
        wave_length: 26.0,
        wave_speed: 1.1,
        wave_variation: 0.9,
        current: 0.0,
        swell_height: 2.2,
        swell_length: 280.0,
        swell_turn: 15.0,
        turbidity: 0.15,
        turbidity_color: [0.5, 0.54, 0.5],
        depth_tint: 0.5,
        disturbance: 0.0,
    },
    // A pond or a small lake: dark green-brown over a soft bottom, its
    // colour mostly the sky's, the bank showing through only near the
    // edge. What a new terrain's painted lakes and rivers get while their
    // look is the default (`editor` app/terrain/water_looks.rs): beside it
    // the default's steel blue read as the least natural thing on a new
    // lake (2026-12-30 review).
    WaterPreset {
        name: "Pond",
        about: "Dark, still green-brown water over a soft bottom: the sky in it, the bank seen only at the edge",
        color: [0.03, 0.07, 0.04],
        clarity: 3.0,
        wave_height: 0.03,
        wave_length: 3.0,
        wave_speed: 0.6,
        wave_variation: 0.9,
        current: 0.0,
        swell_height: 0.0,
        swell_length: 160.0,
        swell_turn: 0.0,
        turbidity: 0.15,
        turbidity_color: [0.32, 0.3, 0.2],
        depth_tint: 0.7,
        disturbance: 0.5,
    },
];

/// The preset called `name`, ignoring case and spaces ("openocean" is
/// Open Ocean).
pub fn water_preset(name: &str) -> Option<&'static WaterPreset> {
    let squash = |text: &str| -> String {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let wanted = squash(name);
    WATER_PRESETS
        .iter()
        .find(|preset| squash(preset.name) == wanted)
}

impl WaterPreset {
    /// Whether `water`'s colour, clarity, silt and depth tint are this
    /// preset's (its waves aside): what it was given by a tool or a click.
    pub fn look_matches(&self, water: &crate::Instance) -> bool {
        let [r, g, b] = self.color;
        let number = |name: &str, value: f64| {
            water
                .property(name)
                .and_then(Value::as_number)
                .is_some_and(|have| (have - value).abs() < 1e-6)
        };
        water.property("WaterColor") == Some(&Value::Color3(Color3::new(r, g, b)))
            && number("WaterClarity", self.clarity)
            && number("WaterTurbidity", self.turbidity)
            && number("DepthTint", self.depth_tint)
    }

    /// The look properties a terrain's tools set from it: colour, silt and
    /// its colour, clarity and depth tint, not the waves.
    pub fn look(&self) -> [(&'static str, Value); 5] {
        let [r, g, b] = self.color;
        let [tr, tg, tb] = self.turbidity_color;
        [
            ("WaterColor", Value::Color3(Color3::new(r, g, b))),
            ("TurbidityColor", Value::Color3(Color3::new(tr, tg, tb))),
            ("WaterClarity", Value::Number(self.clarity)),
            ("WaterTurbidity", Value::Number(self.turbidity)),
            ("DepthTint", Value::Number(self.depth_tint)),
        ]
    }

    /// Sets `water`'s (a Terrain's or a WaterVolume's) look to this preset.
    /// Its WaveDirection stays, and its `WaterCurrent` flows along it at
    /// the preset's speed (none for still water).
    pub fn apply(&self, world: &mut World, water: InstanceId) -> Result<(), PropertyError> {
        let [r, g, b] = self.color;
        world.set_property(water, "WaterColor", Value::Color3(Color3::new(r, g, b)))?;
        let [r, g, b] = self.turbidity_color;
        world.set_property(water, "TurbidityColor", Value::Color3(Color3::new(r, g, b)))?;
        for (name, value) in [
            ("WaterClarity", self.clarity),
            ("WaveHeight", self.wave_height),
            ("WaveLength", self.wave_length),
            ("WaveSpeed", self.wave_speed),
            ("WaveVariation", self.wave_variation),
            ("SwellHeight", self.swell_height),
            ("SwellLength", self.swell_length),
            ("WaterTurbidity", self.turbidity),
            ("DepthTint", self.depth_tint),
            ("Disturbance", self.disturbance),
        ] {
            world.set_property(water, name, Value::Number(value))?;
        }
        let Some(instance) = world.get(water) else {
            return Ok(());
        };
        let wind = instance
            .property("WaveDirection")
            .and_then(Value::as_number)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        world.set_property(
            water,
            "SwellDirection",
            Value::Number(wind + self.swell_turn),
        )?;
        let Some(instance) = world.get(water) else {
            return Ok(());
        };
        if instance.property("WaterCurrent").is_none() {
            return Ok(());
        }
        let degrees = instance
            .property("WaveDirection")
            .and_then(Value::as_number)
            .filter(|value| value.is_finite())
            .unwrap_or(0.0);
        let (sin, cos) = degrees.to_radians().sin_cos();
        let current = Vector3::new(
            (cos * self.current) as f32,
            0.0,
            (sin * self.current) as f32,
        );
        world.set_property(water, "WaterCurrent", Value::Vector3(current))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ClassName;

    #[test]
    fn every_preset_is_found_by_its_name_and_sets_the_waters_look() {
        let mut world = World::new();
        let volume = world.create(ClassName::WaterVolume).unwrap();
        world
            .set_property(volume, "WaveDirection", Value::Number(90.0))
            .unwrap();
        for preset in &WATER_PRESETS {
            let squashed = preset.name.to_lowercase().replace(' ', "");
            assert_eq!(water_preset(&squashed), Some(preset));
            preset.apply(&mut world, volume).unwrap();
            let number = |name| {
                world
                    .get(volume)
                    .unwrap()
                    .property(name)
                    .and_then(Value::as_number)
            };
            assert_eq!(number("WaveHeight"), Some(preset.wave_height));
            assert_eq!(number("WaveLength"), Some(preset.wave_length));
            assert_eq!(number("WaveVariation"), Some(preset.wave_variation));
            assert_eq!(number("SwellHeight"), Some(preset.swell_height));
            // Turned from the wind's way (90°).
            assert_eq!(number("SwellDirection"), Some(90.0 + preset.swell_turn));
            let current = world
                .get(volume)
                .unwrap()
                .property("WaterCurrent")
                .and_then(Value::as_vector3)
                .unwrap();
            // Along WaveDirection (90°: +Z).
            assert!(current.x.abs() < 1e-5, "{}: {current:?}", preset.name);
            assert!((f64::from(current.z) - preset.current).abs() < 1e-5);
        }
        assert_eq!(water_preset("No Such Water"), None);
    }

    #[test]
    fn a_terrains_water_takes_a_preset_and_still_water_stops_its_current() {
        let mut world = World::new();
        let terrain = world.create(ClassName::Terrain).unwrap();
        world
            .set_property(
                terrain,
                "WaterCurrent",
                Value::Vector3(Vector3::new(4.0, 0.0, 0.0)),
            )
            .unwrap();
        water_preset("Stormy Ocean")
            .unwrap()
            .apply(&mut world, terrain)
            .unwrap();
        let instance = world.get(terrain).unwrap();
        assert_eq!(
            instance.property("WaveHeight").and_then(Value::as_number),
            Some(1.6)
        );
        assert_eq!(
            instance
                .property("WaterCurrent")
                .and_then(Value::as_vector3),
            Some(Vector3::new(0.0, 0.0, 0.0))
        );
    }

    #[test]
    fn steep_seas_are_the_ones_that_break() {
        // The shader's whitecaps start at a steepness (height for length) of
        // 0.028: only the storm should be past it.
        for preset in &WATER_PRESETS {
            let steep = preset.wave_height / preset.wave_length;
            assert_eq!(
                steep > 0.035,
                preset.name == "Stormy Ocean",
                "{}: {steep}",
                preset.name
            );
        }
    }
}
