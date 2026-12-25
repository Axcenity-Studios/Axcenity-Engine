//! A length (and an angle) typed while a line of points is drawn: the
//! floor plan's Wall and Railing tools, and any tool that clicks a run of
//! points on the ground.
//!
//! - **What it takes.** It starts only on a digit, a decimal point or a
//!   minus sign, and then takes only what a length needs: digits, math
//!   (`+ - * / ( )`), the short units (`m`, `cm`, `mm`, `in`, `ft`, `u`,
//!   `'`, `"`) and `<` for an angle. So W, A, S, D, Q and E always move
//!   the camera, and nothing is typed while the right mouse button looks
//!   round.
//! - **What it means.** `12` is 12 in the unit lengths are shown in;
//!   `3.5m`, `12ft 6in` and `2*4` work too. `12<90` is 12 long at 90° to
//!   the line before (at a corner) or to the plan's X axis (for a first
//!   line), turned towards the mouse's side.
//! - **Tab.** Tab goes from the length on to the angle ([`take_tab`]),
//!   Shift+Tab back.
//! - **What it shows.** [`label`] is the ghost line's length and its angle
//!   to the line before (or the X axis), or what's being typed.
//!
//! A tool keeps the text in a `String`, calls [`take_typing`] each frame
//! it takes keys, and on Enter turns it into a [`TypedLine`] with
//! [`TypedLine::of`].

use axcenity_render::glam::Vec2;
use eframe::egui;

/// Whether `c` goes into the box after `typed`.
pub fn takes_char(typed: &str, c: char) -> bool {
    if typed.is_empty() {
        return c.is_ascii_digit() || c == '.' || c == '-';
    }
    c.is_ascii_digit()
        || matches!(
            c,
            '.' | ',' | '+' | '-' | '*' | '/' | '(' | ')' | ' ' | '\'' | '"' | '′' | '″' | '<' | '°'
        )
        // The short units: none of them a camera key.
        || matches!(c.to_ascii_lowercase(), 'm' | 'c' | 'i' | 'n' | 'f' | 't' | 'u')
}

/// Takes this frame's typing into `typed`: the characters [`takes_char`]
/// lets in, and Backspace while there's text. Everything else is left for
/// the camera and the editor. Nothing is taken while the right mouse
/// button is held (looking round).
pub fn take_typing(ui: &egui::Ui, typed: &mut String) {
    if ui.input(|input| input.pointer.secondary_down()) {
        return;
    }
    ui.input_mut(|input| {
        input.events.retain(|event| match event {
            egui::Event::Text(text) => {
                let before = typed.len();
                for c in text.chars().filter(|c| !c.is_control()) {
                    if takes_char(typed, c) {
                        typed.push(c);
                    }
                }
                typed.len() == before
            }
            egui::Event::Key {
                key: egui::Key::Backspace,
                pressed: true,
                ..
            } if !typed.is_empty() => {
                typed.pop();
                false
            }
            _ => true,
        })
    });
}

/// Tab and Shift+Tab while a line's length is typed (shared tool rule 8:
/// Tab moves to the next value, length then angle): Tab goes on to its
/// angle (`12` becomes `12<`, so what's typed next is the angle),
/// Shift+Tab goes back to its length, forgetting the angle. Nothing is
/// taken before a length is typed, so Tab means nothing else then.
pub fn take_tab(ui: &egui::Ui, typed: &mut String) {
    if typed.is_empty() {
        return;
    }
    ui.input_mut(|input| {
        if input.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab) {
            if let Some(at) = typed.find('<') {
                typed.truncate(at);
            }
        } else if input.consume_key(egui::Modifiers::NONE, egui::Key::Tab) && !typed.contains('<') {
            typed.push('<');
        }
    });
}

/// A typed length in units: math with lengths in any unit (`3.5m`,
/// `12ft 6in`, `2*4`), a bare number in the unit lengths are shown in
/// (Settings > Units). `None` unless it works out to more than 0.
pub fn length_of(text: &str) -> Option<f32> {
    let has_unit = text
        .chars()
        .any(|c| c.is_alphabetic() || matches!(c, '\'' | '"' | '′' | '″'));
    let mut value = axcenity_core::formula::evaluate(text)?;
    if !has_unit {
        value *= axcenity_editor_kit::lengths::shown().in_units();
    }
    (value > 0.0 && value < 100_000.0).then_some(value as f32)
}

/// A typed length, and the angle it was typed at, if any.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypedLine {
    pub length: f32,
    /// Degrees from the line before (or the X axis).
    pub degrees: Option<f32>,
}

impl TypedLine {
    /// `text` (`12`, `3.5m`, `12<90`), or `None` if it isn't a length
    /// (and an angle).
    pub fn of(text: &str) -> Option<TypedLine> {
        let (length, degrees) = match text.split_once('<') {
            Some((length, angle)) => {
                let angle = angle.trim().trim_end_matches('°');
                let degrees = axcenity_core::formula::evaluate(angle)? as f32;
                if !degrees.is_finite() {
                    return None;
                }
                (length, Some(degrees))
            }
            None => (text, None),
        };
        Some(TypedLine {
            length: length_of(length)?,
            degrees,
        })
    }

    /// Which way it runs: `degrees` turned from `reference` towards
    /// `toward` (where the mouse is, from the line's start), or along
    /// `toward` with no angle typed (along `reference` with no mouse).
    pub fn direction(&self, reference: Vec2, toward: Option<Vec2>) -> Vec2 {
        let toward = toward.and_then(Vec2::try_normalize);
        match self.degrees {
            None => toward.unwrap_or(reference),
            Some(degrees) => {
                // Turned the way the mouse is from the reference.
                let side = match toward {
                    Some(way) if reference.perp_dot(way) < 0.0 => -1.0,
                    _ => 1.0,
                };
                let turn = Vec2::from_angle(side * degrees.to_radians());
                turn.rotate(reference).normalize_or(Vec2::X)
            }
        }
    }
}

/// Degrees between `reference` and `way` (0 to 180).
pub fn degrees_between(reference: Vec2, way: Vec2) -> f32 {
    reference.angle_to(way).abs().to_degrees()
}

/// The angle as shown: whole degrees, or one decimal where it isn't.
pub fn angle_text(degrees: f32) -> String {
    let tenths = (degrees * 10.0).round() / 10.0;
    if tenths.fract().abs() < 1e-3 {
        format!("{tenths:.0}°")
    } else {
        format!("{tenths:.1}°")
    }
}

/// A ghost line's label: what's being typed, or its length and its angle
/// to `reference` (the line before, else the X axis).
pub fn label(typed: &str, (from, to): (Vec2, Vec2), reference: Vec2) -> String {
    if !typed.is_empty() {
        // A plain bar for the caret: "▏" isn't in the editor's font, so
        // it showed as an empty box.
        return format!("{typed}| ⏎");
    }
    let length = axcenity_editor_kit::lengths::text(f64::from(from.distance(to)));
    match (to - from).try_normalize() {
        Some(way) => format!("{length}  {}", angle_text(degrees_between(reference, way))),
        None => length,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_label_has_a_caret_the_font_can_draw() {
        let label = label("12", (Vec2::ZERO, Vec2::X), Vec2::X);
        assert_eq!(label, "12| ⏎");
    }

    fn typed(keys: &str) -> String {
        let mut out = String::new();
        for c in keys.chars() {
            if takes_char(&out, c) {
                out.push(c);
            }
        }
        out
    }

    #[test]
    fn the_box_starts_on_a_number_and_leaves_the_camera_keys_alone() {
        // Flying round: nothing starts.
        assert_eq!(typed("dssssswaqe"), "");
        // A length, then the camera keys while it's typed.
        assert_eq!(typed("12wasd"), "12");
        assert_eq!(typed("12ft 6in"), "12ft 6in");
        assert_eq!(typed("3.5m"), "3.5m");
        assert_eq!(typed(".5*4"), ".5*4");
        assert_eq!(typed("-2+14<90"), "-2+14<90");
        assert_eq!(typed("m12"), "12");
    }

    #[test]
    fn a_typed_line_has_a_length_and_maybe_an_angle() {
        assert_eq!(
            TypedLine::of("12"),
            Some(TypedLine {
                length: length_of("12").unwrap(),
                degrees: None
            })
        );
        let line = TypedLine::of("12<90").unwrap();
        assert_eq!(line.length, length_of("12").unwrap());
        assert_eq!(line.degrees, Some(90.0));
        assert_eq!(TypedLine::of("12<45°").unwrap().degrees, Some(45.0));
        assert_eq!(TypedLine::of("12<"), None);
        assert_eq!(TypedLine::of("<90"), None);
        // At 90° to a line back along -X, on the mouse's side.
        let back = Vec2::NEG_X;
        let up = line.direction(back, Some(Vec2::new(1.0, 1.0)));
        assert!((up - Vec2::Y).length() < 1e-5, "{up}");
        let down = line.direction(back, Some(Vec2::new(1.0, -1.0)));
        assert!((down - Vec2::NEG_Y).length() < 1e-5, "{down}");
        // No angle: towards the mouse.
        let free = TypedLine::of("3").unwrap();
        assert_eq!(free.direction(back, Some(Vec2::new(0.0, 2.0))), Vec2::Y);
    }

    #[test]
    fn angles_show_in_whole_degrees_or_tenths() {
        assert_eq!(angle_text(90.0), "90°");
        assert_eq!(angle_text(33.333), "33.3°");
        assert!((degrees_between(Vec2::NEG_X, Vec2::Y) - 90.0).abs() < 1e-4);
        assert!((degrees_between(Vec2::X, Vec2::new(1.0, 1.0)) - 45.0).abs() < 1e-4);
    }
}
