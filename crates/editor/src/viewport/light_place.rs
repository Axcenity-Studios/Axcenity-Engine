//! Placing a light with the Lighting tool: the ribbon's Lighting menu picks
//! a Point, Spot or Rect light, and a click in the Scene view puts one there
//! on its own (no part), as Unreal's Place Actors does. Where it goes and
//! which way it faces come from the surface under the mouse
//! ([`placement`]); the app inserts it.

use axcenity_core::ClassName;
use axcenity_render::glam::{Quat, Vec3};
use axcenity_scene::Ray;
use eframe::egui;

use super::Viewport;
use super::section::SectionCut;
use crate::screen::Screen;

/// Units above a floor a light clicked onto it goes, shining down on the
/// spot clicked, about a ceiling's height.
pub const ABOVE_FLOOR: f32 = 3.0;
/// Units off a wall or ceiling a point light goes, a hand's width (10 cm),
/// so it lights the surface instead of sitting in it: a wall lamp on the
/// wall, a ceiling light under the ceiling.
pub const OFF_WALL: f32 = 0.3;
/// Units off a wall or ceiling a spot or rect light goes, shining out of it.
pub const OFF_FACE: f32 = 0.1;
/// How far in front of the camera a light goes when the click meets
/// nothing, in units.
const IN_AIR: f32 = 20.0;

/// Where the click to place a light landed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightDrop {
    /// The point on the surface clicked, or in the air in front of the camera.
    pub point: Vec3,
    /// The way that surface faces, one unit long; `None` in the air.
    pub normal: Option<Vec3>,
}

/// Where a light of `class` dropped at `drop` stands and how it's turned
/// (its Direction is down, -Y, unturned). On a floor it goes
/// [`ABOVE_FLOOR`] up, unturned, so a spot or rect shines down on the spot
/// clicked; on a wall or ceiling just off it ([`OFF_WALL`] for a point
/// light, [`OFF_FACE`] for the others), turned to shine out of it; in the
/// air where it is, unturned.
pub fn placement(class: ClassName, drop: &LightDrop) -> (Vec3, Quat) {
    let Some(normal) = drop.normal.map(|normal| normal.normalize_or(Vec3::Y)) else {
        return (drop.point, Quat::IDENTITY);
    };
    if normal.y > 0.7 {
        return (drop.point + Vec3::Y * ABOVE_FLOOR, Quat::IDENTITY);
    }
    let off = if class == ClassName::PointLight {
        OFF_WALL
    } else {
        OFF_FACE
    };
    let turn = Quat::from_rotation_arc(Vec3::NEG_Y, normal);
    (drop.point + normal * off, turn)
}

/// [`placement`] in a view cut open at a height (a house opened for
/// placing inside, `app/inside_cutaway.rs`): a light clicked onto a floor
/// stands [`OFF_WALL`] under the cut rather than over it, so it doesn't
/// float over the cut walls, about a metre up in a storey cut 1.2 m over
/// its floor.
pub fn placement_under(
    class: ClassName,
    drop: &LightDrop,
    cut: Option<SectionCut>,
) -> (Vec3, Quat) {
    let (mut at, turn) = placement(class, drop);
    if let Some(SectionCut::Below(top)) = cut
        && drop.normal.is_some_and(|normal| normal.y > 0.7)
    {
        let under = top - OFF_WALL;
        if at.y > under {
            at.y = under.max(drop.point.y + OFF_WALL);
        }
    }
    (at, turn)
}

/// How far round the spot under it a new `class` light, `height` units off
/// the surface, reaches on that surface at its class's defaults: a point
/// or rect light's `Range` sphere cut by the surface, a spot light's
/// 60° cone where it meets it (no further than its range).
pub(crate) fn reach_on_surface(class: ClassName, height: f32) -> f32 {
    let (range, half_angle) = match class {
        ClassName::SpotLight => (32.0_f32, Some(30.0_f32.to_radians())),
        ClassName::RectLight => (24.0, None),
        _ => (16.0, None),
    };
    let cut = (range * range - height * height).max(0.0).sqrt();
    half_angle.map_or(cut, |half| (height * half.tan()).min(cut))
}

/// Where `ray` meets something to place on: a part (or Terrain) the view
/// isn't cut away from (`cut`, so a light goes into a building cut open
/// rather than on its roof), else the ground plane at Y = 0, else the air
/// in front of the camera.
fn drop_for(world: &axcenity_core::World, ray: Ray, cut: Option<SectionCut>) -> LightDrop {
    if let Some(hit) = super::section::pick_kept(world, ray, cut, |_| false) {
        return LightDrop {
            point: ray.at(hit.distance),
            normal: Some(hit.normal),
        };
    }
    if ray.direction.y < -1e-4 {
        let distance = -ray.origin.y / ray.direction.y;
        if distance > 0.0 && distance < 2_000.0 {
            return LightDrop {
                point: ray.at(distance),
                normal: Some(Vec3::Y),
            };
        }
    }
    LightDrop {
        point: ray.at(IN_AIR),
        normal: None,
    }
}

impl Viewport {
    /// With the Lighting tool placing a `class` light: shows where it would
    /// go under the mouse, and on a click says where. Alt+left-drag still
    /// orbits.
    pub(super) fn light_place_input(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: egui::Rect,
        screen: &Screen,
        world: &axcenity_core::World,
        class: ClassName,
    ) -> Option<LightDrop> {
        let (pointer, alt) = ui.input(|input| (input.pointer.latest_pos(), input.modifiers.alt));
        let pointer = pointer.filter(|_| response.contains_pointer())?;
        let drop = drop_for(world, screen.ray(pointer), self.section);
        let (at, turn) = placement_under(class, &drop, self.section);
        let painter = ui.painter_at(rect);
        let color = super::SELECTION_COLOR;
        if let (Some(spot), Some(light)) = (screen.point(drop.point), screen.point(at)) {
            painter.circle_stroke(spot, 6.0, egui::Stroke::new(1.5_f32, color));
            painter.line_segment(
                [spot, light],
                egui::Stroke::new(1.0_f32, color.gamma_multiply(0.6)),
            );
            // Its reach where it lands, laid on the surface: how far round
            // the spot the new light will light, at its class's defaults.
            if let Some(normal) = drop.normal {
                let radius = reach_on_surface(class, (at - drop.point).dot(normal).abs());
                let u = normal.any_orthonormal_vector();
                let v = normal.cross(u);
                let ring: Vec<egui::Pos2> = (0..=64)
                    .filter_map(|i| {
                        let turn = i as f32 / 64.0 * std::f32::consts::TAU;
                        let on = drop.point + normal * 0.02;
                        screen.point(on + (u * turn.cos() + v * turn.sin()) * radius)
                    })
                    .collect();
                painter.add(egui::Shape::line(
                    ring,
                    egui::Stroke::new(1.5_f32, color.gamma_multiply(0.8)),
                ));
            }
            painter.circle_filled(light, 7.0, egui::Color32::from_black_alpha(150));
            painter.circle_stroke(light, 7.0, egui::Stroke::new(2.0_f32, color));
            if class != ClassName::PointLight {
                let tip = at + turn * Vec3::NEG_Y * (screen.studs_per_point(at) * 30.0);
                if let Some(tip) = screen.point(tip) {
                    painter.arrow(light, tip - light, egui::Stroke::new(1.5_f32, color));
                }
            }
            let name = match class {
                ClassName::SpotLight => axcenity_locale::tr("Click to place a Spot Light"),
                ClassName::RectLight => axcenity_locale::tr("Click to place a Rect Light"),
                _ => axcenity_locale::tr("Click to place a Point Light"),
            };
            // What a click does, until a light has been placed: then the
            // label would only cover the room being aimed at.
            if !self.light_placed {
                super::move_overlay::paint_number(
                    &painter,
                    rect,
                    light + egui::vec2(0.0, 24.0),
                    name.to_owned(),
                );
            }
            // A house opened for placing inside: which floor, small, to
            // the side (the status line says the keys).
            if let Some(floor) = &self.inside_floor {
                side_label(&painter, light, floor.clone());
            }
        }
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        (response.clicked_by(egui::PointerButton::Primary) && !alt).then_some(drop)
    }
}

/// `text` small, just right of `at`, on a dark back: the floor a house is
/// opened to, by the light being placed.
fn side_label(painter: &egui::Painter, at: egui::Pos2, text: String) {
    let galley = painter.layout_no_wrap(
        text,
        egui::FontId::proportional(crate::theme::type_scale::SMALL),
        egui::Color32::WHITE,
    );
    let size = galley.size() + egui::vec2(8.0, 4.0);
    let back = egui::Rect::from_min_size(at + egui::vec2(14.0, -size.y / 2.0), size);
    painter.rect_filled(back, 2.0, egui::Color32::from_black_alpha(170));
    painter.galley(
        back.min + egui::vec2(4.0, 2.0),
        galley,
        egui::Color32::WHITE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drop(point: Vec3, normal: Option<Vec3>) -> LightDrop {
        LightDrop { point, normal }
    }

    #[test]
    fn a_light_clicked_on_a_floor_goes_above_it_shining_down() {
        let (at, turn) = placement(
            ClassName::SpotLight,
            &drop(Vec3::new(2.0, 0.0, 5.0), Some(Vec3::Y)),
        );
        assert_eq!(at, Vec3::new(2.0, ABOVE_FLOOR, 5.0));
        assert!((turn * Vec3::NEG_Y).abs_diff_eq(Vec3::NEG_Y, 1e-6));
    }

    #[test]
    fn in_a_house_cut_open_a_light_clicked_on_its_floor_stands_under_the_cut() {
        let floor = drop(Vec3::new(2.0, 1.6, 5.0), Some(Vec3::Y));
        let (at, _) = placement_under(ClassName::PointLight, &floor, Some(SectionCut::Below(4.4)));
        assert!((at.y - (4.4 - OFF_WALL)).abs() < 1e-5, "{at}");
        // With room under the cut, or no cut, where it always goes.
        let (at, _) = placement_under(ClassName::PointLight, &floor, Some(SectionCut::Below(9.0)));
        assert_eq!(at.y, 1.6 + ABOVE_FLOOR);
        let (at, _) = placement_under(ClassName::PointLight, &floor, None);
        assert_eq!(at.y, 1.6 + ABOVE_FLOOR);
        // A wall's light stays where it was clicked.
        let wall = drop(Vec3::new(5.0, 4.3, 0.0), Some(Vec3::NEG_X));
        let (at, _) = placement_under(ClassName::PointLight, &wall, Some(SectionCut::Below(4.4)));
        assert_eq!(at.y, 4.3);
    }

    #[test]
    fn a_light_clicked_on_a_wall_or_ceiling_goes_just_off_it_shining_out() {
        let wall = drop(Vec3::new(5.0, 2.0, 0.0), Some(Vec3::NEG_X));
        let (at, turn) = placement(ClassName::RectLight, &wall);
        assert!(
            at.abs_diff_eq(Vec3::new(5.0 - OFF_FACE, 2.0, 0.0), 1e-6),
            "{at}"
        );
        assert!((turn * Vec3::NEG_Y).abs_diff_eq(Vec3::NEG_X, 1e-5));
        let (at, _) = placement(ClassName::PointLight, &wall);
        assert!(
            at.abs_diff_eq(Vec3::new(5.0 - OFF_WALL, 2.0, 0.0), 1e-6),
            "{at}"
        );
        // A ceiling faces down: a spot under it shines straight down.
        let ceiling = drop(Vec3::new(0.0, 4.0, 0.0), Some(Vec3::NEG_Y));
        let (at, turn) = placement(ClassName::SpotLight, &ceiling);
        assert!(
            at.abs_diff_eq(Vec3::new(0.0, 4.0 - OFF_FACE, 0.0), 1e-6),
            "{at}"
        );
        assert!((turn * Vec3::NEG_Y).abs_diff_eq(Vec3::NEG_Y, 1e-5));
    }

    #[test]
    fn a_click_on_nothing_falls_to_the_ground_or_hangs_in_front_of_the_camera() {
        let world = axcenity_core::World::new();
        let down = Ray {
            origin: Vec3::new(0.0, 10.0, 0.0),
            direction: Vec3::new(0.0, -1.0, 1.0).normalize(),
        };
        let landed = drop_for(&world, down, None);
        assert!(
            landed.point.abs_diff_eq(Vec3::new(0.0, 0.0, 10.0), 1e-4),
            "{}",
            landed.point
        );
        assert_eq!(landed.normal, Some(Vec3::Y));
        let up = Ray {
            origin: Vec3::ZERO,
            direction: Vec3::Y,
        };
        let air = drop_for(&world, up, None);
        assert_eq!((air.point, air.normal), (Vec3::new(0.0, IN_AIR, 0.0), None));
    }
}
