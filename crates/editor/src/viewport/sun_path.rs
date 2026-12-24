//! The sun's path through the day, drawn while Lighting is selected
//! (`docs/editor/measure.md`, "Sun study"): an arc across the sky round
//! what the camera looks at, with the hours marked, the sun where
//! ClockTime puts it, and the compass on the ground (north from
//! `NorthOffset`). In SunMode Simple it's the equinox day; in Geographic,
//! the real sun's path for the Date and place.

use axcenity_core::sun::{self, SunMode};
use axcenity_core::{Instance, Value};
use axcenity_render::glam::Vec3;
use eframe::egui::{self, Color32, Stroke};

use super::Screen;

/// How far from the middle of the view the arc is drawn, in units.
const RADIUS: f32 = 40.0;
/// Hours between points along the arc.
const STEP: f64 = 0.25;
const PATH_COLOR: Color32 = Color32::from_rgb(255, 196, 64);
const COMPASS_COLOR: Color32 = Color32::from_rgb(200, 210, 225);

/// The sun's direction (unit length) at each `STEP` of the day `lighting`
/// sets, with its hour, while it's above the horizon.
pub fn day_path(lighting: &Instance) -> Vec<(Vec3, f64)> {
    let mode = match lighting.property("SunMode") {
        Some(Value::EnumItem(item)) => SunMode::from_name(&item.item).unwrap_or_default(),
        _ => SunMode::Simple,
    };
    let date = match lighting.property("Date") {
        Some(Value::String(date)) => date.clone(),
        _ => sun::DEFAULT_DATE.to_owned(),
    };
    let place = sun::lighting_place(lighting);
    let declination = match lighting.property("SunDeclination") {
        Some(Value::Number(value)) if value.is_finite() => *value,
        _ => 0.0,
    };
    let count = (24.0 / STEP) as usize;
    (0..=count)
        .filter_map(|i| {
            let hour = i as f64 * STEP;
            let [x, y, z] = sun::lighting_sun_direction(mode, hour, &date, place, declination);
            (y > 1e-6).then(|| (Vec3::new(x as f32, y as f32, z as f32), hour))
        })
        .collect()
}

/// Draws the arc, its hours, the sun and the compass round `center`.
pub(super) fn paint(painter: &egui::Painter, screen: &Screen, lighting: &Instance, center: Vec3) {
    let shadow = Stroke::new(3.0_f32, Color32::from_black_alpha(110));
    let font = egui::FontId::proportional(crate::theme::type_scale::SMALL);
    let label = |at: Vec3, text: String, color: Color32| {
        if let Some(at) = screen.point(at) {
            let galley = painter.layout_no_wrap(text, font.clone(), color);
            let back = egui::Rect::from_center_size(at, galley.size() + egui::vec2(8.0, 4.0));
            painter.rect_filled(back, 3.0, crate::theme::overlay::LABEL_BACK);
            painter.galley(back.center() - galley.size() / 2.0, galley, color);
        }
    };

    // The compass: a ring on the ground and its four points.
    let north = match lighting.property("NorthOffset") {
        Some(Value::Number(degrees)) if degrees.is_finite() => (*degrees as f32).to_radians(),
        _ => 0.0,
    };
    let toward = |turn: f32| Vec3::new((north + turn).sin(), 0.0, -(north + turn).cos());
    let ring = Stroke::new(1.0_f32, COMPASS_COLOR.gamma_multiply(0.6));
    for i in 0..64 {
        let (a, b) = (i as f32, (i + 1) as f32);
        let step = std::f32::consts::TAU / 64.0;
        if let Some(line) = screen.line(
            center + toward(a * step) * RADIUS,
            center + toward(b * step) * RADIUS,
        ) {
            painter.line_segment(line, ring);
        }
    }
    for (turn, name) in [(0.0, "N"), (90.0, "E"), (180.0, "S"), (270.0, "W")] {
        let at = center + toward((turn as f32).to_radians()) * RADIUS;
        label(at, name.to_owned(), COMPASS_COLOR);
    }

    // The arc across the sky, each whole hour marked, every other labelled.
    let path = day_path(lighting);
    let stroke = Stroke::new(2.0_f32, PATH_COLOR);
    for pair in path.windows(2) {
        let ((a, first), (b, second)) = (pair[0], pair[1]);
        // A gap (the sun set and rose again) isn't joined.
        if second - first > STEP * 1.5 {
            continue;
        }
        if let Some(line) = screen.line(center + a * RADIUS, center + b * RADIUS) {
            painter.line_segment(line, shadow);
            painter.line_segment(line, stroke);
        }
    }
    for &(direction, hour) in &path {
        if hour.fract() != 0.0 {
            continue;
        }
        let at = center + direction * RADIUS;
        if let Some(point) = screen.point(at) {
            painter.circle_filled(point, 2.5, PATH_COLOR);
        }
        if (hour as u32).is_multiple_of(2) {
            label(at + Vec3::Y * 1.5, format!("{hour:02.0}:00"), PATH_COLOR);
        }
    }

    // The sun now.
    let [x, y, z] = sun::lighting_sun(lighting);
    if y > 0.0 {
        let at = center + Vec3::new(x as f32, y as f32, z as f32) * RADIUS;
        if let Some(point) = screen.point(at) {
            painter.circle_filled(point, 7.0, PATH_COLOR);
            painter.circle_stroke(point, 7.0, Stroke::new(1.5_f32, Color32::WHITE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{ClassName, EnumItem, World};

    #[test]
    fn the_day_path_is_the_suns_by_the_lightings_mode() {
        let mut world = World::new();
        let lighting = world.lighting();
        let simple = day_path(world.get(lighting).unwrap());
        // The equinox day: up from 6 to 18, highest at noon, toward +Z.
        assert_eq!(simple.first().map(|(_, hour)| *hour), Some(6.25));
        assert_eq!(simple.last().map(|(_, hour)| *hour), Some(17.75));
        let noon = simple.iter().find(|(_, hour)| *hour == 12.0).unwrap().0;
        assert!(noon.z > 0.0 && noon.x.abs() < 1e-5);

        // London's midsummer is long; its midwinter short.
        let set = |world: &mut World, name: &str, value: Value| {
            world.set_property(lighting, name, value).unwrap();
        };
        set(
            &mut world,
            "SunMode",
            Value::EnumItem(EnumItem {
                enum_name: "SunMode".to_owned(),
                item: "Geographic".to_owned(),
            }),
        );
        set(&mut world, "GeographicLatitude", Value::Number(51.48));
        set(&mut world, "Date", Value::String("2026-06-21".to_owned()));
        let summer = day_path(world.get(lighting).unwrap()).len();
        set(&mut world, "Date", Value::String("2026-12-21".to_owned()));
        let winter = day_path(world.get(lighting).unwrap()).len();
        // About 16½ hours against 7¾, at four points an hour.
        assert!((64..=68).contains(&summer), "{summer}");
        assert!((29..=33).contains(&winter), "{winter}");
        assert_eq!(world.get(lighting).unwrap().class(), ClassName::Lighting);
    }
}
