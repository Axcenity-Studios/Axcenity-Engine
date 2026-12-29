//! The unit the editor shows lengths in (Settings > Units, saved between
//! runs; `docs/editor/units.md`). Like the interface language, it is one
//! setting for the whole editor, read wherever a length is written:
//! the movement guide, the measuring grid's numbers, floor plan and sketch
//! sizes. What's stored never changes: lengths stay in units.

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

use axcenity_core::units::{LengthUnit, format_area, format_length, format_volume};
use eframe::egui;

/// The chosen unit, as its place in [`LengthUnit::ALL`].
static SHOWN: AtomicU8 = AtomicU8::new(0);

/// Shows lengths in `unit` from now on.
pub fn set(unit: LengthUnit) {
    let at = LengthUnit::ALL.iter().position(|u| *u == unit).unwrap_or(0);
    SHOWN.store(at as u8, Ordering::Relaxed);
}

thread_local! {
    /// A unit [`showing`] picked for this thread alone.
    static ON_THIS_THREAD: Cell<Option<LengthUnit>> = const { Cell::new(None) };
}

/// Runs `f` with lengths shown in `unit` on this thread only, so a test or
/// a snapshot can draw in feet while others draw at the same time.
pub fn showing<R>(unit: LengthUnit, f: impl FnOnce() -> R) -> R {
    let before = ON_THIS_THREAD.replace(Some(unit));
    let result = f();
    ON_THIS_THREAD.set(before);
    result
}

/// The unit lengths are shown in.
pub fn shown() -> LengthUnit {
    if let Some(unit) = ON_THIS_THREAD.get() {
        return unit;
    }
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

/// `drag` (over a length in world units) showing its value in the chosen
/// unit and reading a typed length, with or without a unit (a bare number
/// is in the chosen unit; [`crate::number_math::parse_length`]). For a box
/// without `+=` math; [`crate::number_math::add_length`] has it. With
/// Units chosen it is `drag` as it was.
pub fn drag(drag: egui::DragValue<'_>) -> egui::DragValue<'_> {
    let unit = shown();
    if unit == LengthUnit::Units {
        return drag;
    }
    drag.custom_formatter(|value, _| text(value))
        .custom_parser(
            move |typed| match crate::number_math::parse_length(typed, unit)? {
                crate::number_math::Change::Set(value) => Some(value),
                _ => None,
            },
        )
}

/// How many world units one of the chosen unit is, and the word a box
/// shows after a number in it ("units", "m", "ft"), for a slider or scrub
/// box over a length.
pub fn unit() -> (f64, &'static str) {
    let unit = shown();
    let word = match unit {
        LengthUnit::Units => "units",
        LengthUnit::FeetAndInches => "ft",
        unit => unit.key(),
    };
    (unit.in_units(), word)
}

/// The suffix a length box adds after its number: " units" with Units
/// chosen (its number has none), nothing with any other unit (the number
/// says it).
pub fn box_suffix() -> &'static str {
    if shown() == LengthUnit::Units {
        " units"
    } else {
        ""
    }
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
