//! The wind dial, under the view cube while editing: the Workspace's
//! `GlobalWind` (the wind that bends grass and trees, blows particles, rain
//! and snow and carries the clouds) shown and set in the Scene view, so the
//! world's wind is one drag away (`docs/rendering/wind.md`).
//!
//! The dial is a compass lying on the ground, turned with the camera so its
//! directions match the world behind it: up on the dial is away from the
//! camera, and N, E, S and W sit where north (−Z), east (+X), south (+Z)
//! and west (−X) are. It's seen from above at the camera's own pitch, but
//! never flatter than [`MIN_TILT`], so it stays a dial to drag on when the
//! camera looks level. A tapered pennant runs from the middle the way the
//! wind blows, longer the stronger it is, and streaks drift over the dial
//! with it.
//!
//! Drag anywhere on the dial to blow the wind that way, as strong as the
//! pointer is far from the middle (the scale is squared, so light winds
//! get most of the dial: the rim is [`MAX_SPEED`]). Shift keeps the
//! strength and turns only the direction, Ctrl snaps to the eight compass
//! points, the wheel makes it stronger or weaker, a double-click calms it,
//! and right-click has exact values and Hide. The wind's upward part is
//! never changed here. A drag is one undo step.

use axcenity_core::Vector3;
use axcenity_locale::{tr, tr_args};
use axcenity_render::glam::{Vec2, Vec3};
use eframe::egui;

use crate::theme;
use crate::widgets::Tip;

/// The dial's reach from its middle to its rim, in points, across.
const RADIUS: f32 = 38.0;
/// Room around the rim for the compass letters, in points.
const RIM_ROOM: f32 = 14.0;
/// The readout's height under the dial, in points.
const READOUT_HEIGHT: f32 = 20.0;
/// The flattest the dial is seen, in degrees above the ground: a level
/// camera would see the ground edge-on, and the editor's usual camera, a
/// little above level, would see a sliver to aim at.
const MIN_TILT: f32 = 52.0;
/// The wind at the rim, in units a second. Plants lean nine tenths of
/// their most at 46 (`SWAY_WIND` in sway.wgsl is 20), so the rim is a gale.
pub(super) const MAX_SPEED: f32 = 60.0;
/// Within this share of the reach from the middle, the wind is calm.
const CALM_REACH: f32 = 0.08;
/// How much one wheel notch changes the wind, in units a second.
const SPEED_PER_NOTCH: f32 = 1.0;
/// One mouse wheel notch, in egui's scroll points (as in the viewport).
const POINTS_PER_NOTCH: f32 = 40.0;
/// Where the dial's top is, below the viewport's top, with the view cube
/// above it, with the cube folded into its button, and alone.
pub(super) const TOP_UNDER_CUBE: f32 = 142.0;
pub(super) const TOP_UNDER_TAB: f32 = 44.0;
pub(super) const TOP_ALONE: f32 = 12.0;
/// How far its middle is in from the viewport's right edge: the view
/// cube's (`view_cube::INSET`), so they stand in one column.
const INSET: f32 = 74.0;

/// What the dial did this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindDialAction {
    /// Set the Workspace's `GlobalWind` to this.
    Set(Vector3),
    /// Hide the dial (its right-click menu's Hide).
    Hide,
}

/// The ground as the dial shows it: the camera's level right and level
/// forward on the ground (X and Z), and how much the dial's up and down is
/// squashed by looking at it from above.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ground {
    right: Vec2,
    away: Vec2,
    squash: f32,
}

impl Ground {
    /// The dial for a camera looking along `forward`.
    fn of(forward: Vec3) -> Ground {
        let level = Vec2::new(forward.x, forward.z);
        // Straight down, the camera's level forward is lost: take north.
        let away = if level.length() > 1e-4 {
            level.normalize()
        } else {
            Vec2::new(0.0, -1.0)
        };
        let right = Vec2::new(-away.y, away.x);
        let pitch = (-forward.y).clamp(-1.0, 1.0).asin().to_degrees();
        let squash = pitch.clamp(MIN_TILT, 90.0).to_radians().sin();
        Ground {
            right,
            away,
            squash,
        }
    }

    /// Where the point `at` on the ground (X and Z, 1 at the rim) is on
    /// screen, from the dial's middle.
    fn screen_offset(&self, at: Vec2) -> egui::Vec2 {
        egui::vec2(
            at.dot(self.right) * RADIUS,
            -at.dot(self.away) * RADIUS * self.squash,
        )
    }

    /// The point on the ground (X and Z, 1 at the rim) at `offset` from the
    /// dial's middle on screen.
    fn ground_at(&self, offset: egui::Vec2) -> Vec2 {
        let across = offset.x / RADIUS;
        let along = -offset.y / (RADIUS * self.squash);
        self.right * across + self.away * along
    }
}

/// How far from the middle a wind of `speed` reaches, from 0 to 1 at the
/// rim: the square root, so light winds get most of the dial.
pub(super) fn reach(speed: f32) -> f32 {
    (speed.max(0.0) / MAX_SPEED).sqrt().min(1.0)
}

/// The wind speed at `reach` from the middle (1 is the rim), rounded to
/// half a unit a second; calm near the middle.
pub(super) fn speed_at(reach: f32) -> f32 {
    if reach < CALM_REACH {
        return 0.0;
    }
    (MAX_SPEED * reach.min(1.0).powi(2) * 2.0).round() / 2.0
}

/// The wind the dial sets when the pointer is at `at` on the ground (X and
/// Z, 1 at the rim), from `wind` now. `keep_speed` (Shift) turns it without
/// changing its strength, and `snap` (Ctrl) turns it to the nearest of the
/// eight compass points. Its upward part stays as it is.
fn wind_toward(at: Vec2, wind: Vector3, keep_speed: bool, snap: bool) -> Vector3 {
    let now = Vec2::new(wind.x, wind.z).length();
    let speed = if keep_speed {
        now
    } else {
        speed_at(at.length())
    };
    if speed == 0.0 || at.length() < 1e-4 {
        return Vector3::new(0.0, wind.y, 0.0);
    }
    // Degrees turned from north (−Z) toward east (+X): a compass bearing.
    let mut bearing = at.x.atan2(-at.y).to_degrees();
    bearing = if snap {
        (bearing / 45.0).round() * 45.0
    } else {
        bearing.round()
    };
    level_wind(bearing, speed, wind.y)
}

/// The wind of `speed` blowing toward the compass `bearing` (degrees from
/// north toward east), with `rise` upward, its parts rounded to hundredths.
pub(super) fn level_wind(bearing: f32, speed: f32, rise: f32) -> Vector3 {
    let radians = bearing.to_radians();
    let tidy = |value: f32| (value * 100.0).round() / 100.0;
    Vector3::new(
        tidy(radians.sin() * speed),
        rise,
        tidy(-radians.cos() * speed),
    )
}

/// The compass bearing `wind` blows toward, in degrees from north (−Z)
/// toward east (+X), 0 to 360.
pub(super) fn bearing(wind: Vector3) -> f32 {
    let degrees = wind.x.atan2(-wind.z).to_degrees();
    (degrees + 360.0) % 360.0
}

/// The compass point nearest the `bearing` (degrees from north): N, NE, E…
pub(super) fn compass_point(bearing: f32) -> &'static str {
    const POINTS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let step = ((bearing.rem_euclid(360.0) / 45.0).round() as usize) % 8;
    POINTS[step]
}

/// A word for a wind of `speed` units a second, by how much it moves
/// plants (`SWAY_WIND` 20 leans them about two thirds of their most).
pub(super) fn strength_name(speed: f32) -> &'static str {
    match speed {
        speed if speed < 0.5 => tr("Calm"),
        speed if speed < 6.0 => tr("Light air"),
        speed if speed < 15.0 => tr("Breeze"),
        speed if speed < 30.0 => tr("Windy"),
        speed if speed < 45.0 => tr("Strong wind"),
        _ => tr("Gale"),
    }
}

/// The readout under the dial: "Breeze 12 to NE", or "Calm".
pub(super) fn readout(wind: Vector3) -> String {
    let speed = Vec2::new(wind.x, wind.z).length();
    if speed < 0.05 {
        return tr("Calm").to_owned();
    }
    let shown = if speed >= 10.0 {
        format!("{speed:.0}")
    } else {
        format!("{speed:.1}")
    };
    tr_args(
        "{strength} {speed} to {direction}",
        &[
            ("strength", &strength_name(speed)),
            ("speed", &shown),
            ("direction", &compass_point(bearing(wind))),
        ],
    )
}

/// Draws the dial in `rect`'s right column for a camera looking along
/// `forward`, its top `top` points down (one of the `TOP_` consts),
/// showing `wind`, and returns what was changed on it. Its fold button sits
/// beside its top right (`scene_folds`).
pub(super) fn show(
    ui: &egui::Ui,
    rect: egui::Rect,
    forward: Vec3,
    wind: Vector3,
    top: f32,
) -> Option<WindDialAction> {
    let width = 2.0 * (RADIUS + RIM_ROOM);
    let height = width + READOUT_HEIGHT;
    // Too short a viewport has no room for it under the cube.
    if rect.height() < top + height {
        return None;
    }
    let mut action = None;
    crate::scene_folds::fold_corner(
        ui.ctx(),
        crate::scene_folds::WIND_DIAL,
        egui::pos2(rect.right() - 4.0, rect.top() + top),
        egui::Align2::RIGHT_TOP,
        rect,
        ui.layer_id().order,
        tr("Fold the wind dial away"),
    );
    egui::Area::new(egui::Id::new("wind dial"))
        .order(ui.layer_id().order)
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(egui::pos2(rect.right() - INSET, rect.top() + top))
        .constrain_to(rect)
        .movable(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            let (area, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
            let middle = egui::pos2(area.center().x, area.top() + RIM_ROOM + RADIUS);
            let dial = egui::Rect::from_center_size(middle, egui::Vec2::splat(2.0 * RADIUS + 8.0));
            let response = ui
                .interact(dial, ui.id().with("dial"), egui::Sense::click_and_drag())
                .tip(tr(
                    "The wind (Workspace GlobalWind), seen on the ground. Drag the way it should \
                     blow; farther from the middle is stronger. Shift turns it only, Ctrl snaps \
                     to N, NE, E…, the wheel makes it stronger or weaker, a double-click calms \
                     it. Right-click for exact values.",
                ));
            let ground = Ground::of(forward);
            let held = response.is_pointer_button_down_on() || response.dragged();
            let modifiers = ui.input(|input| input.modifiers);
            let mut shown = wind;
            if response.double_clicked() {
                shown = Vector3::new(0.0, wind.y, 0.0);
            } else if held && let Some(pointer) = response.interact_pointer_pos() {
                let at = ground.ground_at(pointer - middle);
                shown = wind_toward(at, wind, modifiers.shift, modifiers.command);
            } else if response.hovered() {
                let wheel = ui.input(|input| input.smooth_scroll_delta.y);
                if wheel != 0.0 {
                    shown = stronger(wind, wheel / POINTS_PER_NOTCH * SPEED_PER_NOTCH, &ground);
                }
            }
            if shown != wind {
                action = Some(WindDialAction::Set(shown));
            }
            let _ = response.context_menu(|ui| {
                if let Some(menu) = exact_menu(ui, shown) {
                    action = Some(menu);
                }
            });
            let lively = response.hovered() || held;
            paint(ui, middle, &ground, shown, lively);
            paint_readout(ui, middle, &ground, shown, lively);
            if lively && Vec2::new(shown.x, shown.z).length() > 0.0 {
                // The streaks drift and the pennant flaps while it's in hand.
                ui.ctx().request_repaint();
            }
        });
    action
}

/// `wind` made `more` units a second stronger (weaker when negative). A
/// calm one starts blowing away from the camera.
fn stronger(wind: Vector3, more: f32, ground: &Ground) -> Vector3 {
    let level = Vec2::new(wind.x, wind.z);
    let speed = (level.length() + more).clamp(0.0, MAX_SPEED.max(level.length()));
    let speed = (speed * 2.0).round() / 2.0;
    if speed == 0.0 {
        return Vector3::new(0.0, wind.y, 0.0);
    }
    let way = if level.length() > 1e-4 {
        level.normalize()
    } else {
        ground.away
    };
    level_wind(way.x.atan2(-way.y).to_degrees(), speed, wind.y)
}

/// The right-click menu: the wind's strength, bearing and rise as numbers,
/// Calm and Hide.
fn exact_menu(ui: &mut egui::Ui, wind: Vector3) -> Option<WindDialAction> {
    let mut speed = Vec2::new(wind.x, wind.z).length();
    let mut toward = bearing(wind).round();
    let mut rise = wind.y;
    let mut changed = false;
    egui::Grid::new("wind dial values")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label(tr("Strength"));
            changed |= ui
                .add(
                    egui::DragValue::new(&mut speed)
                        .range(0.0..=500.0)
                        .speed(0.5)
                        .suffix(" /s"),
                )
                .tip(tr(
                    "How fast the wind blows along the ground, in units a second.",
                ))
                .changed();
            ui.end_row();
            ui.label(tr("Toward"));
            changed |= ui
                .add(
                    egui::DragValue::new(&mut toward)
                        .range(0.0..=360.0)
                        .speed(1.0)
                        .suffix("°"),
                )
                .tip(tr(
                    "The compass bearing it blows toward: 0° north (−Z), 90° east (+X).",
                ))
                .changed();
            ui.end_row();
            ui.label(tr("Rise"));
            changed |= ui
                .add(egui::DragValue::new(&mut rise).speed(0.5).suffix(" /s"))
                .tip(tr(
                    "Its upward part, in units a second. It lifts particles, rain and snow; \
                     plants only bend to the level part.",
                ))
                .changed();
            ui.end_row();
        });
    let mut action = changed.then(|| WindDialAction::Set(level_wind(toward, speed, rise)));
    ui.separator();
    if ui.button(tr("Calm")).clicked() {
        action = Some(WindDialAction::Set(Vector3::new(0.0, wind.y, 0.0)));
        ui.close();
    }
    if ui
        .button(tr("Hide Wind Dial"))
        .tip(tr("Show it again with Viewport > Wind Dial."))
        .clicked()
    {
        action = Some(WindDialAction::Hide);
        ui.close();
    }
    action
}

/// The points of the ellipse a ring `reach` from the dial's middle makes on
/// screen.
fn ring(middle: egui::Pos2, ground: &Ground, reach: f32) -> Vec<egui::Pos2> {
    (0..48)
        .map(|step| {
            let angle = step as f32 / 48.0 * std::f32::consts::TAU;
            middle + ground.screen_offset(Vec2::new(angle.cos(), angle.sin()) * reach)
        })
        .collect()
}

/// Draws the dial: the disc with its compass, the streaks, and the pennant
/// blowing with `wind`. `lively` while it's hovered or held.
fn paint(ui: &egui::Ui, middle: egui::Pos2, ground: &Ground, wind: Vector3, lively: bool) {
    let palette = theme::palette(ui.ctx());
    let painter = ui.painter();
    let rim = if lively {
        palette.accent
    } else {
        palette.border_strong
    };
    painter.add(egui::Shape::convex_polygon(
        ring(middle, ground, 1.0),
        palette.elevated.gamma_multiply(0.82),
        egui::Stroke::new(1.0_f32, rim),
    ));
    // Rings at 10 and 30 units a second, faint.
    for speed in [10.0, 30.0] {
        painter.add(egui::Shape::closed_line(
            ring(middle, ground, reach(speed)),
            egui::Stroke::new(1.0_f32, palette.border.gamma_multiply(0.7)),
        ));
    }
    // The compass: a tick every 45°, letters at the four main points.
    for step in 0..8 {
        let bearing = step as f32 * 45.0;
        let way = compass_way(bearing);
        let inner = if step % 2 == 0 { 0.84 } else { 0.9 };
        painter.line_segment(
            [
                middle + ground.screen_offset(way * inner),
                middle + ground.screen_offset(way),
            ],
            egui::Stroke::new(1.0_f32, palette.text_weak),
        );
        if step % 2 == 0 {
            let at = middle + ground.screen_offset(way) + label_push(ground, way);
            let color = if step == 0 {
                palette.accent_text
            } else {
                palette.text_secondary
            };
            painter.text(
                at,
                egui::Align2::CENTER_CENTER,
                compass_point(bearing),
                egui::FontId::proportional(theme::type_scale::MICRO),
                color,
            );
        }
    }
    let level = Vec2::new(wind.x, wind.z);
    let speed = level.length();
    let time = ui.input(|input| input.time) as f32;
    if speed > 0.0 {
        let way = level / speed;
        paint_streaks(
            painter,
            middle,
            ground,
            way,
            speed,
            time,
            palette.text_secondary,
        );
        paint_pennant(ui, middle, ground, way, reach(speed), speed, time, lively);
    }
    // The mast the pennant flies from.
    painter.circle(
        middle,
        3.0,
        palette.text_strong,
        egui::Stroke::new(1.0_f32, palette.app_bg),
    );
}

/// The way on the ground (X and Z) of the compass `bearing`.
fn compass_way(bearing: f32) -> Vec2 {
    let radians = bearing.to_radians();
    Vec2::new(radians.sin(), -radians.cos())
}

/// How far past the rim a compass letter sits, on screen: out from the
/// middle along its own direction.
fn label_push(ground: &Ground, way: Vec2) -> egui::Vec2 {
    let out = ground.screen_offset(way);
    let length = out.length().max(1e-3);
    out / length * 8.0
}

/// Short streaks drifting over the dial the way the wind blows, faster the
/// stronger it is, fading toward the rim.
fn paint_streaks(
    painter: &egui::Painter,
    middle: egui::Pos2,
    ground: &Ground,
    way: Vec2,
    speed: f32,
    time: f32,
    color: egui::Color32,
) {
    let across = Vec2::new(-way.y, way.x);
    let drift = time * (0.15 + speed / MAX_SPEED * 0.9);
    for (index, side) in [-0.55_f32, -0.18, 0.22, 0.6].into_iter().enumerate() {
        let along = ((index as f32 * 0.37 + drift).fract()) * 2.4 - 1.2;
        let half = 0.12 + 0.12 * reach(speed);
        let start = way * (along - half) + across * side;
        let end = way * (along + half) + across * side;
        let outside = start.length().max(end.length());
        if outside > 0.92 {
            continue;
        }
        let fade = ((1.0 - outside / 0.92) * 2.0).min(1.0);
        painter.line_segment(
            [
                middle + ground.screen_offset(start),
                middle + ground.screen_offset(end),
            ],
            egui::Stroke::new(1.5_f32, color.gamma_multiply(fade)),
        );
    }
}

/// The pennant: a strip from the mast `length` along `way` (1 is the
/// rim), wide at the mast and tapering, in three bands, waving more the
/// stronger the wind, with a handle at its tip.
#[allow(clippy::too_many_arguments)] // where, which way, how far, and its look
fn paint_pennant(
    ui: &egui::Ui,
    middle: egui::Pos2,
    ground: &Ground,
    way: Vec2,
    length: f32,
    speed: f32,
    time: f32,
    lively: bool,
) {
    let palette = theme::palette(ui.ctx());
    let painter = ui.painter();
    let across = Vec2::new(-way.y, way.x);
    let length = length.max(0.3);
    // A slack pennant droops and waves widely; a taut one barely ripples.
    let slack = 1.0 - (speed / MAX_SPEED).min(1.0);
    let wave = 0.035 + 0.05 * slack;
    let flap = time * (4.0 + 10.0 * (1.0 - slack));
    const STEPS: usize = 12;
    let point = |t: f32, side: f32| {
        let width = 0.2 * (1.0 - 0.75 * t);
        let sway = (t * 7.0 - flap).sin() * wave * t;
        let at = way * (length * t) + across * (sway + side * width);
        middle + ground.screen_offset(at)
    };
    let bands = [
        palette.accent,
        theme::mix(palette.accent, palette.text_strong, 0.55),
        palette.accent,
    ];
    let mut mesh = egui::Mesh::default();
    for step in 0..STEPS {
        let t0 = step as f32 / STEPS as f32;
        let t1 = (step + 1) as f32 / STEPS as f32;
        let color = bands[(step * bands.len()) / STEPS];
        let first = mesh.vertices.len() as u32;
        for at in [
            point(t0, -1.0),
            point(t0, 1.0),
            point(t1, 1.0),
            point(t1, -1.0),
        ] {
            mesh.colored_vertex(at, color);
        }
        mesh.add_triangle(first, first + 1, first + 2);
        mesh.add_triangle(first, first + 2, first + 3);
    }
    painter.add(egui::Shape::mesh(mesh));
    let tip = middle + ground.screen_offset(way * length);
    let radius = if lively { 4.5 } else { 3.5 };
    painter.circle(
        tip,
        radius,
        palette.accent_solid,
        egui::Stroke::new(1.0_f32, palette.app_bg),
    );
}

/// The readout under the dial: how strong and which way, on a small plate.
fn paint_readout(ui: &egui::Ui, middle: egui::Pos2, ground: &Ground, wind: Vector3, lively: bool) {
    let palette = theme::palette(ui.ctx());
    let painter = ui.painter();
    let below = middle
        + egui::vec2(
            0.0,
            RADIUS * ground.squash + RIM_ROOM + READOUT_HEIGHT / 2.0,
        );
    let color = if lively {
        palette.text_strong
    } else {
        palette.text_secondary
    };
    let galley = painter.layout_no_wrap(
        readout(wind),
        egui::FontId::proportional(theme::type_scale::CAPTION),
        color,
    );
    let plate = egui::Rect::from_center_size(
        below,
        galley.size() + egui::vec2(theme::space::S, theme::space::XXS),
    );
    painter.rect_filled(
        plate,
        theme::radius::CONTROL,
        palette.surface.gamma_multiply(0.85),
    );
    painter.galley(
        plate.min + egui::vec2(theme::space::XS, theme::space::XXS / 2.0),
        galley,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vector3, b: Vector3) -> bool {
        (a.x - b.x).abs() < 0.02 && (a.y - b.y).abs() < 0.02 && (a.z - b.z).abs() < 0.02
    }

    #[test]
    fn up_on_the_dial_is_away_from_the_camera() {
        let still = Vector3::new(0.0, 0.0, 0.0);
        // Looking north (−Z), a little down.
        let ground = Ground::of(Vec3::new(0.0, -0.4, -1.0).normalize());
        let up = ground.ground_at(egui::vec2(0.0, -RADIUS * ground.squash));
        let wind = wind_toward(up, still, false, false);
        assert!(close(wind, Vector3::new(0.0, 0.0, -MAX_SPEED)), "{wind:?}");
        let right = ground.ground_at(egui::vec2(RADIUS * 0.5, 0.0));
        let wind = wind_toward(right, still, false, false);
        assert!(wind.x > 0.0 && wind.z.abs() < 0.01, "east: {wind:?}");
        // Looking east (+X), up on the dial blows east and right blows south.
        let ground = Ground::of(Vec3::new(1.0, -0.3, 0.0).normalize());
        let up = ground.ground_at(egui::vec2(0.0, -RADIUS * ground.squash * 0.5));
        assert!(wind_toward(up, still, false, false).x > 0.0);
        let right = ground.ground_at(egui::vec2(RADIUS * 0.5, 0.0));
        assert!(wind_toward(right, still, false, false).z > 0.0);
    }

    #[test]
    fn the_screen_and_the_ground_turn_into_each_other() {
        let ground = Ground::of(Vec3::new(0.3, -0.5, 0.8).normalize());
        for at in [Vec2::new(0.4, -0.2), Vec2::new(-0.9, 0.1), Vec2::ZERO] {
            let back = ground.ground_at(ground.screen_offset(at));
            assert!((back - at).length() < 1e-4, "{at} came back {back}");
        }
    }

    #[test]
    fn a_level_camera_still_sees_a_dial_and_straight_down_a_circle() {
        let level = Ground::of(Vec3::new(0.0, 0.0, -1.0));
        assert!((level.squash - MIN_TILT.to_radians().sin()).abs() < 1e-4);
        let up = Ground::of(Vec3::new(0.0, 0.6, -1.0).normalize());
        assert_eq!(up.squash, level.squash, "looking up, as flat as level");
        let down = Ground::of(Vec3::new(0.0, -1.0, 0.0));
        assert!((down.squash - 1.0).abs() < 1e-4);
        assert_eq!(
            down.away,
            Vec2::new(0.0, -1.0),
            "straight down, north is up"
        );
    }

    #[test]
    fn the_middle_is_calm_and_the_rim_a_gale() {
        assert_eq!(speed_at(0.0), 0.0);
        assert_eq!(speed_at(CALM_REACH * 0.5), 0.0);
        assert_eq!(speed_at(1.0), MAX_SPEED);
        assert_eq!(speed_at(3.0), MAX_SPEED, "past the rim is still the rim");
        // Half way out is a quarter of the most: light winds get room.
        assert_eq!(speed_at(0.5), MAX_SPEED / 4.0);
        for speed in [1.0, 7.5, 20.0, 42.0] {
            assert_eq!(speed_at(reach(speed)), speed);
        }
        assert_eq!(reach(500.0), 1.0, "a wind past the rim's sits on it");
    }

    #[test]
    fn dragging_keeps_the_rise_and_shift_keeps_the_strength() {
        let wind = Vector3::new(10.0, 3.0, 0.0);
        let north = Vec2::new(0.0, -0.9);
        let turned = wind_toward(north, wind, false, false);
        assert_eq!(turned.y, 3.0, "the upward part stays");
        assert!(turned.z < -40.0, "{turned:?}");
        let turned = wind_toward(north, wind, true, false);
        assert!(close(turned, Vector3::new(0.0, 3.0, -10.0)), "{turned:?}");
        // At the middle it's calm, but still rises.
        assert_eq!(
            wind_toward(Vec2::ZERO, wind, false, false),
            Vector3::new(0.0, 3.0, 0.0)
        );
    }

    #[test]
    fn ctrl_snaps_to_the_eight_compass_points() {
        let still = Vector3::new(0.0, 0.0, 0.0);
        let nearly_north_east = Vec2::new(0.5, -0.62);
        let snapped = wind_toward(nearly_north_east, still, false, true);
        assert!((bearing(snapped) - 45.0).abs() < 0.1, "{snapped:?}");
        assert!(
            (snapped.x + snapped.z).abs() < 0.02,
            "as much east as north"
        );
    }

    #[test]
    fn bearings_compass_points_and_names() {
        assert_eq!(bearing(Vector3::new(0.0, 0.0, -1.0)), 0.0);
        assert!((bearing(Vector3::new(1.0, 0.0, 0.0)) - 90.0).abs() < 1e-3);
        assert!((bearing(Vector3::new(0.0, 0.0, 1.0)) - 180.0).abs() < 1e-3);
        assert!((bearing(Vector3::new(-1.0, 0.0, 0.0)) - 270.0).abs() < 1e-3);
        assert_eq!(compass_point(0.0), "N");
        assert_eq!(compass_point(130.0), "SE");
        assert_eq!(compass_point(350.0), "N");
        assert_eq!(compass_point(-90.0), "W");
        assert_eq!(readout(Vector3::new(0.0, 5.0, 0.0)), "Calm");
        assert_eq!(readout(Vector3::new(12.0, 0.0, 0.0)), "Breeze 12 to E");
        assert_eq!(readout(Vector3::new(0.0, 0.0, 4.5)), "Light air 4.5 to S");
        assert_eq!(strength_name(50.0), "Gale");
        let wind = level_wind(90.0, 20.0, 1.0);
        assert!(close(wind, Vector3::new(20.0, 1.0, 0.0)), "{wind:?}");
    }

    #[test]
    fn the_wheel_strengthens_the_way_it_blows_or_away_from_the_camera() {
        let ground = Ground::of(Vec3::new(1.0, -0.5, 0.0).normalize());
        let calm = Vector3::new(0.0, 2.0, 0.0);
        let started = stronger(calm, 1.0, &ground);
        assert!(close(started, Vector3::new(1.0, 2.0, 0.0)), "{started:?}");
        let wind = Vector3::new(0.0, 0.0, 10.0);
        let more = stronger(wind, 2.0, &ground);
        assert!(close(more, Vector3::new(0.0, 0.0, 12.0)), "{more:?}");
        assert_eq!(stronger(wind, -20.0, &ground), Vector3::new(0.0, 0.0, 0.0));
        // A wind set past the rim isn't cut back by a notch up.
        let gale = Vector3::new(100.0, 0.0, 0.0);
        assert!(close(stronger(gale, 1.0, &ground), gale));
        assert!(close(
            stronger(gale, -1.0, &ground),
            Vector3::new(99.0, 0.0, 0.0)
        ));
    }

    #[test]
    fn the_dial_draws_with_and_without_wind() {
        let forward = Vec3::new(-0.4, -0.5, -0.8).normalize();
        let mut draw = |ui: &mut egui::Ui| {
            let wind = Vector3::new(14.0, 0.0, -9.0);
            assert_eq!(show(ui, ui.max_rect(), forward, wind, TOP_ALONE), None);
        };
        let ctx = theme::test_context();
        let _ = theme::run(&ctx, Default::default(), |ui| {
            let calm = Vector3::new(0.0, 0.0, 0.0);
            assert_eq!(show(ui, ui.max_rect(), forward, calm, TOP_UNDER_CUBE), None);
        });
        match std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from) {
            Some(folder) => crate::snapshot::snapshot(
                &folder.join("wind-dial.png"),
                egui::vec2(
                    2.0 * INSET,
                    2.0 * (RADIUS + RIM_ROOM) + READOUT_HEIGHT + 24.0,
                ),
                vec![Vec::new(); 2],
                &mut draw,
            ),
            None => {
                let ctx = theme::test_context();
                let _ = theme::run(&ctx, Default::default(), |ui| draw(ui));
            }
        }
    }

    #[test]
    fn pressing_on_the_dial_blows_the_wind_that_way() {
        let ctx = theme::test_context();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0));
        // Looking north and down: up on the dial is north.
        let forward = Vec3::new(0.0, -0.6, -1.0).normalize();
        let still = Vector3::new(0.0, 0.0, 0.0);
        let middle = egui::pos2(screen.right() - INSET, TOP_ALONE + RIM_ROOM + RADIUS);
        let ground = Ground::of(forward);
        let north = middle + egui::vec2(0.0, -RADIUS * ground.squash * 0.8);
        let input = |events: Vec<egui::Event>| egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let frame = |events: Vec<egui::Event>| {
            let mut action = None;
            let _ = theme::run(&ctx, input(events), |ui| {
                action = show(ui, screen, forward, still, TOP_ALONE);
            });
            action
        };
        assert_eq!(frame(Vec::new()), None);
        assert_eq!(frame(vec![egui::Event::PointerMoved(north)]), None);
        let pressed = frame(vec![egui::Event::PointerButton {
            pos: north,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }]);
        let Some(WindDialAction::Set(wind)) = pressed else {
            panic!("{pressed:?}");
        };
        assert!(wind.z < -30.0 && wind.x.abs() < 0.5, "{wind:?}");
        assert_eq!(wind.y, 0.0);
    }
}
