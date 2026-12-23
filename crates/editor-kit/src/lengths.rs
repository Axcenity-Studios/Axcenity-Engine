//! The unit the editor shows lengths in (Settings > Units, saved between
//! runs; `docs/editor/units.md`). Like the interface language, it is one
//! setting for the whole editor, read wherever a length is written:
//! the movement guide, the measuring grid's numbers, floor plan and sketch
//! sizes. What's stored never changes: lengths stay in units.

use std::sync::atomic::{AtomicU8, Ordering};

use axcenity_core::units::{LengthUnit, format_area, format_length, format_volume};

/// The chosen unit, as its place in [`LengthUnit::ALL`].
static SHOWN: AtomicU8 = AtomicU8::new(0);

/// Shows lengths in `unit` from now on.
pub fn set(unit: LengthUnit) {
    let at = LengthUnit::ALL.iter().position(|u| *u == unit).unwrap_or(0);
    SHOWN.store(at as u8, Ordering::Relaxed);
}

/// The unit lengths are shown in.
pub fn shown() -> LengthUnit {
    LengthUnit::ALL
        .get(usize::from(SHOWN.load(Ordering::Relaxed)))
        .copied()
        .unwrap_or_default()
}

/// `units` (a length in world units) as text in the chosen unit: `5`
/// with Units chosen, `1.75 m`, `5' 8 7/8"`.
pub fn text(units: f64) -> String {
    format_length(units, shown())
}

/// `square_units` (an area in square world units) as text for the chosen
/// unit: `12.5 units²`, `4 m²`, `43.06 ft²`.
pub fn area_text(square_units: f64) -> String {
    format_area(square_units, shown())
}

/// `cubic_units` (a volume in cubic world units) as text for the chosen
/// unit: `8 units³`, `0.34 m³`, `12.1 ft³`.
pub fn volume_text(cubic_units: f64) -> String {
    format_volume(cubic_units, shown())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_show_in_the_chosen_unit_until_another_is_chosen() {
        set(LengthUnit::Metres);
        assert_eq!(text(5.0), "1.75 m");
        set(LengthUnit::Units);
        assert_eq!(text(5.0), "5");
        assert_eq!(shown(), LengthUnit::Units);
    }
}
