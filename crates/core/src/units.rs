//! The world's unit and the lengths it's shown in (`docs/editor/units.md`).
//!
//! A unit is 0.35 m: the 1.75 m default humanoid is 5 units tall, and
//! physics, characters and every saved world are tuned to that. Code that
//! turns metres into units, or units into metres, uses [`UNITS_PER_METRE`]
//! rather than its own copy.
//!
//! [`LengthUnit`] is how a person wants lengths shown (the editor's
//! Settings > Units). It never changes what's stored: positions and sizes
//! stay in units. [`format_length`] writes a length in units as text in a
//! [`LengthUnit`]; [`suffix_factor`] says how many units a suffix typed in a
//! number box (`2m`, `30 cm`, `6'`, `4"`) stands for.

/// How many units make a metre (5 units = 1.75 m).
pub const UNITS_PER_METRE: f64 = 5.0 / 1.75;

/// How many metres a unit is (0.35).
pub const METRES_PER_UNIT: f64 = 1.75 / 5.0;

/// Metres in an inch (exact, by definition).
const METRES_PER_INCH: f64 = 0.0254;

/// How lengths are shown and what a bare number in a box means.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LengthUnit {
    /// The world's own units, to 3 decimals (as before units existed).
    #[default]
    Units,
    Millimetres,
    Centimetres,
    Metres,
    Inches,
    Feet,
    /// Feet and inches to the nearest sixteenth: `5' 6 1/2"`.
    FeetAndInches,
}

impl LengthUnit {
    /// Every unit, in menu order.
    pub const ALL: [LengthUnit; 7] = [
        LengthUnit::Units,
        LengthUnit::Millimetres,
        LengthUnit::Centimetres,
        LengthUnit::Metres,
        LengthUnit::Inches,
        LengthUnit::Feet,
        LengthUnit::FeetAndInches,
    ];

    /// The name a menu shows.
    pub fn label(self) -> &'static str {
        match self {
            LengthUnit::Units => "Units",
            LengthUnit::Millimetres => "Millimetres",
            LengthUnit::Centimetres => "Centimetres",
            LengthUnit::Metres => "Metres",
            LengthUnit::Inches => "Inches",
            LengthUnit::Feet => "Feet",
            LengthUnit::FeetAndInches => "Feet and inches",
        }
    }

    /// How it's saved in the editor's settings (stable, unlike the label).
    pub fn key(self) -> &'static str {
        match self {
            LengthUnit::Units => "units",
            LengthUnit::Millimetres => "mm",
            LengthUnit::Centimetres => "cm",
            LengthUnit::Metres => "m",
            LengthUnit::Inches => "in",
            LengthUnit::Feet => "ft",
            LengthUnit::FeetAndInches => "ft-in",
        }
    }

    /// The unit saved as `key`, if it's one.
    pub fn from_key(key: &str) -> Option<LengthUnit> {
        LengthUnit::ALL.into_iter().find(|unit| unit.key() == key)
    }

    /// How many units one of this is (1 for [`LengthUnit::Units`]; a
    /// foot for [`LengthUnit::FeetAndInches`]).
    pub fn in_units(self) -> f64 {
        let metres = match self {
            LengthUnit::Units => return 1.0,
            LengthUnit::Millimetres => 0.001,
            LengthUnit::Centimetres => 0.01,
            LengthUnit::Metres => 1.0,
            LengthUnit::Inches => METRES_PER_INCH,
            LengthUnit::Feet | LengthUnit::FeetAndInches => 12.0 * METRES_PER_INCH,
        };
        metres * UNITS_PER_METRE
    }
}

/// A length typed with `suffix` after it (any case, spaces trimmed), as a
/// number of units per one of it: `m` is 2.857…, `u` is 1. `None` for a
/// suffix that isn't a length.
pub fn suffix_factor(suffix: &str) -> Option<f64> {
    let unit = match suffix.trim().to_ascii_lowercase().as_str() {
        "u" | "unit" | "units" | "stud" | "studs" => LengthUnit::Units,
        "mm" => LengthUnit::Millimetres,
        "cm" => LengthUnit::Centimetres,
        "m" => LengthUnit::Metres,
        "in" | "inch" | "inches" | "\"" | "″" => LengthUnit::Inches,
        "ft" | "foot" | "feet" | "'" | "′" => LengthUnit::Feet,
        _ => return None,
    };
    Some(unit.in_units())
}

/// `units` (a length in world units) written in `unit`: `1.75 m`, `350 mm`,
/// `5' 9"`. Units keep 3 decimals and no suffix, as lengths always showed;
/// millimetres are whole, centimetres have 1 decimal, metres and feet 3,
/// inches 2; trailing zeros go. Feet and inches round to the nearest
/// sixteenth of an inch.
pub fn format_length(units: f64, unit: LengthUnit) -> String {
    match unit {
        LengthUnit::Units => trimmed(units, 3),
        LengthUnit::Millimetres => format!("{} mm", trimmed(units / unit.in_units(), 0)),
        LengthUnit::Centimetres => format!("{} cm", trimmed(units / unit.in_units(), 1)),
        LengthUnit::Metres => format!("{} m", trimmed(units / unit.in_units(), 3)),
        LengthUnit::Inches => format!("{}\"", trimmed(units / unit.in_units(), 2)),
        LengthUnit::Feet => format!("{}'", trimmed(units / unit.in_units(), 3)),
        LengthUnit::FeetAndInches => feet_and_inches(units),
    }
}

/// `square_units` (an area in square world units) written for `unit`:
/// square units with Units chosen, square metres with any metric unit,
/// square inches with Inches and square feet with either feet choice, as
/// plans give areas. Two decimals, trailing zeros dropped.
pub fn format_area(square_units: f64, unit: LengthUnit) -> String {
    let (per, suffix) = match unit {
        LengthUnit::Units => (1.0, " units²"),
        LengthUnit::Millimetres | LengthUnit::Centimetres | LengthUnit::Metres => {
            (UNITS_PER_METRE, " m²")
        }
        LengthUnit::Inches => (LengthUnit::Inches.in_units(), " in²"),
        LengthUnit::Feet | LengthUnit::FeetAndInches => (LengthUnit::Feet.in_units(), " ft²"),
    };
    format!("{}{suffix}", trimmed(square_units / (per * per), 2))
}

/// `cubic_units` (a volume in cubic world units) written for `unit`, in
/// the same units as [`format_area`]: cubic units, m³, in³ or ft³.
pub fn format_volume(cubic_units: f64, unit: LengthUnit) -> String {
    let (per, suffix) = match unit {
        LengthUnit::Units => (1.0, " units³"),
        LengthUnit::Millimetres | LengthUnit::Centimetres | LengthUnit::Metres => {
            (UNITS_PER_METRE, " m³")
        }
        LengthUnit::Inches => (LengthUnit::Inches.in_units(), " in³"),
        LengthUnit::Feet | LengthUnit::FeetAndInches => (LengthUnit::Feet.in_units(), " ft³"),
    };
    format!("{}{suffix}", trimmed(cubic_units / (per * per * per), 2))
}

/// `value` rounded to `decimals`, without trailing zeros or a sign on 0.
fn trimmed(value: f64, decimals: i32) -> String {
    let scale = 10f64.powi(decimals);
    let rounded = (value * scale).round() / scale;
    if rounded == 0.0 || !rounded.is_finite() {
        return "0".to_owned();
    }
    let text = format!("{rounded:.0$}", decimals.max(0) as usize);
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

/// `5' 6 1/2"`, `0' 3/4"` or `-2' 0"`, to the nearest sixteenth.
fn feet_and_inches(units: f64) -> String {
    let sixteenths = (units / LengthUnit::Inches.in_units() * 16.0).round() as i64;
    let sign = if sixteenths < 0 { "-" } else { "" };
    let sixteenths = sixteenths.abs();
    let feet = sixteenths / (12 * 16);
    let rest = sixteenths % (12 * 16);
    let (inches, fraction) = (rest / 16, rest % 16);
    let fraction = if fraction == 0 {
        String::new()
    } else {
        // Reduced: 8/16 is 1/2.
        let shift = fraction.trailing_zeros();
        format!("{}/{}", fraction >> shift, 16 >> shift)
    };
    match (inches, fraction.is_empty()) {
        (0, false) => format!("{sign}{feet}' {fraction}\""),
        (_, false) => format!("{sign}{feet}' {inches} {fraction}\""),
        (_, true) => format!("{sign}{feet}' {inches}\""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn a_humanoid_is_five_units_and_one_point_seven_five_metres() {
        assert!(close(1.75 * UNITS_PER_METRE, 5.0));
        assert!(close(UNITS_PER_METRE * METRES_PER_UNIT, 1.0));
        assert!(close(LengthUnit::Metres.in_units(), UNITS_PER_METRE));
        assert!(close(
            LengthUnit::Millimetres.in_units() * 1000.0,
            UNITS_PER_METRE
        ));
        assert!(close(
            LengthUnit::Feet.in_units(),
            12.0 * LengthUnit::Inches.in_units()
        ));
        assert!(close(
            LengthUnit::Inches.in_units() / UNITS_PER_METRE,
            0.0254
        ));
    }

    #[test]
    fn areas_and_volumes_use_square_and_cubic_units() {
        let metre = UNITS_PER_METRE;
        assert_eq!(format_area(12.5, LengthUnit::Units), "12.5 units²");
        assert_eq!(format_area(metre * metre * 4.0, LengthUnit::Metres), "4 m²");
        assert_eq!(format_area(metre * metre, LengthUnit::Millimetres), "1 m²");
        let foot = LengthUnit::Feet.in_units();
        assert_eq!(
            format_area(foot * foot * 100.0, LengthUnit::FeetAndInches),
            "100 ft²"
        );
        assert_eq!(format_volume(8.0, LengthUnit::Units), "8 units³");
        assert_eq!(
            format_volume(metre.powi(3) * 2.5, LengthUnit::Centimetres),
            "2.5 m³"
        );
        let inch = LengthUnit::Inches.in_units();
        assert_eq!(
            format_volume(inch.powi(3) * 3.0, LengthUnit::Inches),
            "3 in³"
        );
    }

    #[test]
    fn lengths_are_written_in_the_chosen_unit() {
        let five = 5.0;
        assert_eq!(format_length(five, LengthUnit::Units), "5");
        assert_eq!(format_length(1.23456, LengthUnit::Units), "1.235");
        assert_eq!(format_length(five, LengthUnit::Metres), "1.75 m");
        assert_eq!(format_length(five, LengthUnit::Centimetres), "175 cm");
        assert_eq!(format_length(five, LengthUnit::Millimetres), "1750 mm");
        assert_eq!(format_length(five, LengthUnit::Inches), "68.9\"");
        assert_eq!(format_length(five, LengthUnit::FeetAndInches), "5' 8 7/8\"");
        assert_eq!(format_length(-0.0001, LengthUnit::Metres), "0 m");
        assert_eq!(format_length(-0.0001, LengthUnit::Units), "0");
        let six_foot_six_and_a_half = (6.0 * 12.0 + 6.5) * LengthUnit::Inches.in_units();
        assert_eq!(
            format_length(six_foot_six_and_a_half, LengthUnit::FeetAndInches),
            "6' 6 1/2\""
        );
        let three_quarters = 0.75 * LengthUnit::Inches.in_units();
        assert_eq!(
            format_length(three_quarters, LengthUnit::FeetAndInches),
            "0' 3/4\""
        );
        assert_eq!(
            format_length(
                -LengthUnit::Feet.in_units() * 2.0,
                LengthUnit::FeetAndInches
            ),
            "-2' 0\""
        );
    }

    #[test]
    fn every_unit_is_saved_by_a_key_it_can_be_read_back_from() {
        for unit in LengthUnit::ALL {
            assert_eq!(LengthUnit::from_key(unit.key()), Some(unit));
        }
        assert_eq!(LengthUnit::from_key("furlongs"), None);
    }

    #[test]
    fn typed_suffixes_are_lengths() {
        assert!(close(suffix_factor("m").unwrap(), UNITS_PER_METRE));
        assert!(close(
            suffix_factor(" CM ").unwrap(),
            UNITS_PER_METRE / 100.0
        ));
        assert!(close(
            suffix_factor("'").unwrap(),
            LengthUnit::Feet.in_units()
        ));
        assert!(close(
            suffix_factor("\"").unwrap(),
            LengthUnit::Inches.in_units()
        ));
        assert_eq!(suffix_factor("u"), Some(1.0));
        assert_eq!(suffix_factor("kg"), None);
    }
}
