//! The buttons along the Spline being edited (Paul, 2026-12-29: the road's
//! curve and the line he clicked to pick a stretch lay on top of each
//! other, so "the line tool simply clickable buttons along the roadway").
//! The curve only shows the shape now. Each stretch between two points has
//! a small bar beside its middle, the same size at any distance, with what
//! is done to a stretch most, each in one click: **Add a point here**, a
//! **Curve or Straight** toggle showing which it is, and **Break here**
//! (**Remove this stretch** at an open end). A road's bar sits on its
//! sidewalk side, clear of its markings. A stretch too short on the screen
//! for the bar gets one button that opens the same choices; one shorter
//! still gets none. A click on the bar's edge picks the stretch: Shift or
//! Ctrl adds it to the stretches picked or takes it away (shared rule 7),
//! and its Curve, Straight and Break then act on all of them
//! (`app/road_segments.rs`).
//!
//! A bar gives way to the points, which win every click near them, and to
//! the Move, Resize and Turn handles: it isn't shown where it would sit on
//! one.

use axcenity_core::{InstanceId, Value, World};
use axcenity_editor_tools::gizmo;
use axcenity_locale::{tr, tr_args};
use axcenity_render::glam::Vec3;
use eframe::egui;

use super::{SplineAction, StretchAct};
use crate::screen::Screen;
use crate::theme::{self, icons};
use crate::widgets::Tip;

/// How far beside its stretch's middle a plain Spline's bar sits, in
/// points (a road's sits on its sidewalk instead).
const BESIDE: f32 = 22.0;
/// How wide and tall each button is, in points, at any distance: no
/// smaller than the 24 points a pointer target needs to be easy to hit
/// (WCAG 2.2, target size).
pub(super) const SIZE: f32 = 24.0;
/// The bar's three buttons, side by side.
const BAR: egui::Vec2 = egui::vec2(SIZE * 3.0 + 8.0, SIZE + 4.0);
/// The shortest stretch on the screen, in points, that gets the whole bar,
/// and the shortest that gets one button.
const BAR_SHORTEST: f32 = 140.0;
const SHORTEST: f32 = 48.0;
/// How far a bar keeps from a point and from a handle, in points, past
/// what grabs them.
const CLEAR: f32 = 6.0;
/// How far from a handle a press still grabs it, in points (as
/// `gizmo`'s own reach).
const HANDLE_REACH: f32 = 8.0;

/// A stretch's buttons: the point the stretch starts at, where they go on
/// the screen, the middle of the stretch in the world (where Add a point
/// puts it), whether it's at an end of an open Spline, and whether there's
/// room for the whole bar.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct StretchButton {
    pub(super) start: InstanceId,
    pub(super) at: egui::Pos2,
    pub(super) middle: Vec3,
    pub(super) end: bool,
    pub(super) bar: bool,
}

impl StretchButton {
    /// How much of the screen the buttons take.
    fn size(&self) -> egui::Vec2 {
        if self.bar {
            BAR
        } else {
            egui::vec2(SIZE, SIZE)
        }
    }
}

/// How far from a road's line its buttons go: on its sidewalk (between
/// the curb and the back of the walk), or just past its edge when it has
/// none. `None` for a Spline that lays no road.
fn sidewalk_reach(world: &World, editing: InstanceId) -> Option<f32> {
    let road = world
        .get(editing)?
        .children()
        .iter()
        .find_map(|&child| axcenity_procedural::PathSettings::of(world.get(child)?))?;
    let edge = road.width / 2.0;
    let span = road.span();
    Some(if span > edge + 1.0 {
        (edge + span) / 2.0
    } else {
        span + 1.5
    })
}

/// The buttons the stretches of `editing` get in `rect`, keeping clear of
/// its points, of `clear_of` (more places to keep off, such as a raised
/// point's height knob) and of the transform `handles`.
pub(super) fn buttons(
    rect: egui::Rect,
    screen: &Screen,
    world: &World,
    editing: InstanceId,
    clear_of: &[egui::Pos2],
    handles: &[gizmo::Shape],
) -> Vec<StretchButton> {
    let ids = crate::splines::points(world, editing);
    let points: Vec<egui::Pos2> = ids
        .iter()
        .filter_map(|&id| {
            let p = world.get(id)?.property("Position")?.as_vector3()?;
            screen.point(Vec3::new(p.x, p.y, p.z))
        })
        .chain(clear_of.iter().copied())
        .collect();
    let closed = world.get(editing).and_then(|s| s.property("Closed")) == Some(&Value::Bool(true));
    let stretches = ids
        .iter()
        .filter(|&&start| crate::splines::stretch_ends(world, start).is_some())
        .count();
    let reach = sidewalk_reach(world, editing);
    let others = if reach.is_some() {
        other_roads(world, editing)
    } else {
        Vec::new()
    };
    ids.iter()
        .enumerate()
        .filter_map(|(index, &start)| {
            crate::splines::stretch_ends(world, start)?;
            let line = crate::splines::stretch_line(world, start);
            let middle = middle_of(screen, &line)?;
            let at = match reach {
                Some(reach) => on_sidewalk(screen, &line, reach, &others)?,
                None => beside(&middle)?,
            };
            let mut button = StretchButton {
                start,
                at,
                middle: middle.at,
                end: !closed && (index == 0 || index + 1 == stretches),
                bar: middle.length >= BAR_SHORTEST,
            };
            let half = button.size().max_elem() / 2.0;
            let fits = |button: &StretchButton| {
                let room = button.size() / 2.0;
                rect.shrink2(room).contains(button.at)
                    && points
                        .iter()
                        .all(|p| p.distance(button.at) > crate::splines::GRAB_POINTS + half + CLEAR)
                    && handles
                        .iter()
                        .all(|shape| shape.distance_to(button.at) > HANDLE_REACH + half + CLEAR)
            };
            if !fits(&button) && button.bar {
                // The one button takes less room.
                button.bar = false;
            }
            fits(&button).then_some(button)
        })
        .collect()
}

/// The middle of a stretch's line, by its length on the screen.
struct Middle {
    /// Where it is in the world.
    at: Vec3,
    /// Where it is on the screen, and which way across the curve there.
    shown: egui::Pos2,
    across: egui::Vec2,
    /// How long the stretch is on the screen, in points.
    length: f32,
}

/// The middle of a stretch's `line` (its length halved as seen on the
/// screen). `None` when it's too short on the screen or off it.
fn middle_of(screen: &Screen, line: &[Vec3]) -> Option<Middle> {
    let shown: Vec<(Vec3, egui::Pos2)> = line
        .iter()
        .filter_map(|&p| Some((p, screen.point(p)?)))
        .collect();
    let length: f32 = shown.windows(2).map(|w| w[0].1.distance(w[1].1)).sum();
    if shown.len() < 2 || length < SHORTEST {
        return None;
    }
    let mut left = length / 2.0;
    for pair in shown.windows(2) {
        let ((a, sa), (b, sb)) = (pair[0], pair[1]);
        let step = sa.distance(sb);
        if step >= left && step > 0.0 {
            let t = left / step;
            let along = (sb - sa) / step;
            return Some(Middle {
                at: a.lerp(b, t),
                shown: sa + (sb - sa) * t,
                across: egui::vec2(-along.y, along.x),
                length,
            });
        }
        left -= step;
    }
    None
}

/// Where a plain Spline's buttons go: beside the curve on the side
/// that's up on the screen.
fn beside(middle: &Middle) -> Option<egui::Pos2> {
    let side = if middle.across.y > 0.0 {
        -middle.across
    } else {
        middle.across
    };
    Some(middle.shown + side * BESIDE)
}

/// Every other road's line, flat, and how far from it its pieces reach.
fn other_roads(world: &World, editing: InstanceId) -> Vec<(Vec<Vec3>, f32)> {
    crate::splines::splines(world)
        .into_iter()
        .filter(|&spline| spline != editing)
        .filter_map(|spline| {
            let road = world
                .get(spline)?
                .children()
                .iter()
                .find_map(|&child| axcenity_procedural::PathSettings::of(world.get(child)?))?;
            let line = axcenity_core::spline::SplineCurve::of(world, spline)?
                .polyline(2.0)
                .into_iter()
                .map(|p| Vec3::new(p.x, 0.0, p.z))
                .collect();
            Some((line, road.span()))
        })
        .collect()
}

/// How far, flat, `at` is inside the pieces of the nearest of `others`
/// (above 0 when it's on one of them).
fn inside_others(at: Vec3, others: &[(Vec<Vec3>, f32)]) -> f32 {
    let flat = Vec3::new(at.x, 0.0, at.z);
    others
        .iter()
        .map(|(line, span)| {
            let away = line
                .windows(2)
                .map(|w| {
                    let (a, b) = (w[0], w[1]);
                    let ab = b - a;
                    let t = if ab.length_squared() > 0.0 {
                        ((flat - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    flat.distance(a + ab * t)
                })
                .fold(f32::INFINITY, f32::min);
            span + 1.0 - away
        })
        .fold(f32::NEG_INFINITY, f32::max)
}

/// Where a road's buttons go: on its sidewalk (`reach` from its line), on
/// the side nearer the bottom of the screen, by the middle of the stretch
/// `line`, or slid along it to where no other road's pieces are (so they
/// keep off a junction's crosswalks and the road it meets).
fn on_sidewalk(
    screen: &Screen,
    line: &[Vec3],
    reach: f32,
    others: &[(Vec<Vec3>, f32)],
) -> Option<egui::Pos2> {
    let length: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    if line.len() < 2 || length <= 0.0 {
        return None;
    }
    // Where `along` of the way down the line is, and which way it runs.
    let at = |along: f32| {
        let mut left = along * length;
        for w in line.windows(2) {
            let step = w[0].distance(w[1]);
            if step >= left && step > 0.0 {
                let flat = Vec3::new(w[1].x - w[0].x, 0.0, w[1].z - w[0].z);
                return (w[0].lerp(w[1], left / step), flat.normalize_or_zero());
            }
            left -= step;
        }
        let n = line.len();
        let flat = Vec3::new(
            line[n - 1].x - line[n - 2].x,
            0.0,
            line[n - 1].z - line[n - 2].z,
        );
        (line[n - 1], flat.normalize_or_zero())
    };
    let mut best: Option<(f32, egui::Pos2)> = None;
    for along in [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74, 0.18, 0.82] {
        let (middle, way) = at(along);
        if way == Vec3::ZERO {
            continue;
        }
        let side = Vec3::new(-way.z, 0.0, way.x) * reach;
        let mut sides: Vec<(Vec3, egui::Pos2)> = [middle + side, middle - side]
            .into_iter()
            .filter_map(|p| Some((p, screen.point(p)?)))
            .collect();
        // Nearer the bottom of the screen first.
        sides.sort_by(|a, b| b.1.y.total_cmp(&a.1.y));
        for (place, shown) in sides {
            let inside = inside_others(place, others);
            if inside <= 0.0 {
                return Some(shown);
            }
            if best.is_none_or(|(least, _)| inside < least) {
                best = Some((inside, shown));
            }
        }
    }
    best.map(|(_, shown)| shown)
}

/// Shows the buttons of `editing`'s stretches, those in `picked` lit, and
/// what was clicked on them or their menus.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    ui: &egui::Ui,
    rect: egui::Rect,
    screen: &Screen,
    world: &World,
    editing: InstanceId,
    picked: &[InstanceId],
    clear_of: &[egui::Pos2],
    handles: &[gizmo::Shape],
    drawn: &mut Vec<(InstanceId, &'static str, egui::Rect)>,
) -> Option<SplineAction> {
    let straight = |id: InstanceId| {
        world
            .get(id)
            .is_some_and(|point| point.property("Straight") == Some(&Value::Bool(true)))
    };
    let mut action = None;
    for button in buttons(rect, screen, world, editing, clear_of, handles) {
        let lit = picked.contains(&button.start);
        let mut clicked = None;
        egui::Area::new(egui::Id::new(("spline stretch button", button.start)))
            .order(egui::Order::Middle)
            .pivot(egui::Align2::CENTER_CENTER)
            .fixed_pos(button.at)
            .constrain_to(rect)
            .movable(false)
            .interactable(true)
            .show(ui.ctx(), |ui| {
                let fill = if lit {
                    theme::overlay::SELECTED.gamma_multiply(0.35)
                } else {
                    egui::Color32::from_black_alpha(190)
                };
                egui::Frame::new()
                    .fill(fill)
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_white_alpha(70)))
                    .corner_radius(SIZE / 2.0 + 2.0)
                    .inner_margin(2.0)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        ui.horizontal(|ui| {
                            clicked = if button.bar {
                                bar(ui, &button, &straight, drawn)
                            } else {
                                one_button(ui, &button, picked, &straight, drawn)
                            };
                        });
                    });
            });
        action = action.or(clicked);
    }
    action
}

/// "Join these two tracks" (or roads, not `railway`), standing at the gap
/// `at` between the selected road's end and another's (`app/roads.rs`
/// `track_join_for`): what a click on it does.
pub(super) fn join_tracks_button(
    ui: &egui::Ui,
    rect: egui::Rect,
    screen: &Screen,
    at: axcenity_render::glam::Vec3,
    railway: bool,
) -> Option<SplineAction> {
    let at = screen.point(at)?;
    if !rect.contains(at) {
        return None;
    }
    // How far above the gap the button stands, in points.
    const ABOVE: f32 = 18.0;
    let mut action = None;
    egui::Area::new(egui::Id::new("join two tracks"))
        .order(ui.layer_id().order)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(at - egui::vec2(0.0, ABOVE))
        .constrain_to(rect)
        .movable(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let (text, tip) = if railway {
                    (
                        tr("Join these two tracks"),
                        tr("Make the two tracks one: the gap closes, and the stations and trains on both stay on it. One undo step."),
                    )
                } else {
                    (
                        tr("Join these two roads"),
                        tr("Make the two roads one: the gap closes and one road runs through, with this road's settings. One undo step."),
                    )
                };
                if ui.button(text).tip(tip).clicked()
                {
                    action = Some(SplineAction::JoinTracks);
                }
            });
        });
    // A dot on the gap, so it's plain where the button joins them.
    ui.painter_at(rect).circle_stroke(
        at,
        6.0,
        egui::Stroke::new(2.0, ui.visuals().selection.stroke.color),
    );
    action
}

/// "Move it clear", standing at the crossing `at` where the selected
/// street crosses a track under trains stopped at a station: what a click
/// on it does.
pub(super) fn move_clear_button(
    ui: &egui::Ui,
    rect: egui::Rect,
    screen: &Screen,
    at: axcenity_render::glam::Vec3,
) -> Option<SplineAction> {
    let at = screen.point(at)?;
    if !rect.contains(at) {
        return None;
    }
    // How far above the crossing the button stands, in points.
    const ABOVE: f32 = 18.0;
    let mut action = None;
    egui::Area::new(egui::Id::new("move a street clear of stopped trains"))
        .order(ui.layer_id().order)
        .pivot(egui::Align2::CENTER_BOTTOM)
        .fixed_pos(at - egui::vec2(0.0, ABOVE))
        .constrain_to(rect)
        .movable(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(tr("Trains stopping here would block this street."));
                if ui
                    .button(tr("Move it clear"))
                    .tip(tr("Turn this stretch so it crosses the track where stopped trains leave it clear. One undo step."))
                    .clicked()
                {
                    action = Some(SplineAction::MoveClear);
                }
            });
        });
    ui.painter_at(rect)
        .circle_stroke(at, 6.0, egui::Stroke::new(2.0, ui.visuals().warn_fg_color));
    action
}

/// About how big "Finish the route to …" is (points), and how far from it
/// the pointer must be for it to come up.
const OFFER_SIZE: egui::Vec2 = egui::vec2(260.0, 32.0);
const OFFER_CLEAR: f32 = 16.0;

/// "Finish the route to …" standing at the middle of the gap, or, with
/// the route worked out, a card there to build it or not (and why not):
/// what a click does.
pub(super) fn route_buttons(
    ui: &egui::Ui,
    rect: egui::Rect,
    screen: &Screen,
    route: &super::RouteView,
) -> Option<SplineAction> {
    let at = screen.point(route.at)?;
    if !rect.contains(at) {
        return None;
    }
    // Beside the route once it's shown (the side lower on the screen),
    // reaching away from it, so it doesn't cover the strip it's about.
    let (pivot, place) = match route.outline {
        Some(_) => {
            let aside = route
                .aside
                .iter()
                .filter_map(|&p| screen.point(p))
                .max_by(|a, b| a.y.total_cmp(&b.y))
                .unwrap_or(at);
            let away = aside - at;
            let pivot = egui::Align2([
                if away.x.abs() < away.y.abs() * 0.5 {
                    egui::Align::Center
                } else if away.x > 0.0 {
                    egui::Align::Min
                } else {
                    egui::Align::Max
                },
                egui::Align::Min,
            ]);
            (pivot, aside + away.normalized() * 12.0)
        }
        None => (egui::Align2::CENTER_BOTTOM, at - egui::vec2(0.0, 18.0)),
    };
    let id = egui::Id::new("finish the route");
    // The offer never comes up under the pointer: in the town block walk
    // (2026-12-30) it stood where the next click went and took it. It
    // waits until the pointer is away from where it stands, then stays.
    if route.outline.is_none() {
        let offer = id.with((route.at.x.to_bits(), route.at.z.to_bits()));
        let shown = id.with("shown");
        let was = ui.ctx().data(|data| data.get_temp::<egui::Id>(shown));
        if was != Some(offer) {
            let stands = egui::Rect::from_center_size(
                place - egui::vec2(0.0, OFFER_SIZE.y * 0.5),
                OFFER_SIZE,
            )
            .expand(OFFER_CLEAR);
            if ui
                .ctx()
                .pointer_latest_pos()
                .is_some_and(|pointer| stands.contains(pointer))
            {
                return None;
            }
            ui.ctx().data_mut(|data| data.insert_temp(shown, offer));
        }
    }
    let palette = theme::palette(ui.ctx());
    let mut action = None;
    egui::Area::new(id)
        .order(ui.layer_id().order)
        .pivot(pivot)
        .fixed_pos(place)
        .constrain_to(rect)
        .movable(false)
        .interactable(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| match &route.outline {
                None => {
                    if ui
                        .button(tr_args("Finish the route to {road}", &[("road", &route.name)]))
                        .tip(tr(
                            "Work out the shortest way on to that end that this kind of road can take, and show it first.",
                        ))
                        .clicked()
                    {
                        action = Some(SplineAction::FinishRoute);
                    }
                }
                Some(outline) => {
                    if let Some(why) = outline.blocked {
                        ui.label(tr_args("This route can't be built: {why}", &[("why", &why.text())]));
                    }
                    if let Some(speed) = route.slower {
                        ui.label(tr_args(
                            "Trains slow to {speed} km/h on this route's curves.",
                            &[("speed", &format!("{speed:.0}"))],
                        ));
                    }
                    // Too steep: shaping the ground to fit, with how far it
                    // digs and builds up, or why it can't help.
                    let mut offers_shaping = false;
                    match &route.shape {
                        Some(Ok(shape)) if shape.shaped => {
                            ui.label(tr_args(
                                "The ground is shaped to fit: it cuts up to {cut} deep and banks up to {bank} high.",
                                &[("cut", &shape.cut), ("bank", &shape.bank)],
                            ));
                        }
                        Some(Ok(shape)) => {
                            ui.label(tr_args(
                                "Shaping the ground would cut up to {cut} deep and bank up to {bank} high.",
                                &[("cut", &shape.cut), ("bank", &shape.bank)],
                            ));
                            offers_shaping = true;
                        }
                        Some(Err(why)) => {
                            ui.label(why);
                        }
                        None => {}
                    }
                    ui.horizontal(|ui| {
                        if offers_shaping
                            && ui
                                .add(crate::widgets::button(
                                    crate::widgets::Role::Primary,
                                    None,
                                    tr("Shape the ground to fit"),
                                    &palette,
                                ))
                                .tip(tr(
                                    "Cut and fill the ground along the route so it climbs no steeper than this kind of road allows. It's shown first, and built with the road in one undo step.",
                                ))
                                .clicked()
                        {
                            action = Some(SplineAction::ShapeRouteGround);
                        }
                        if !offers_shaping
                            && ui
                            .add_enabled(
                                outline.blocked.is_none(),
                                // The main button, unless it can't be
                                // pressed (a filled one looks pressable).
                                crate::widgets::button(
                                    if outline.blocked.is_none() {
                                        crate::widgets::Role::Primary
                                    } else {
                                        crate::widgets::Role::Secondary
                                    },
                                    None,
                                    tr("Build this route"),
                                    &palette,
                                ),
                            )
                            .tip(tr("Lay the road along it, one undo step. Drag its points afterwards to change it."))
                            .clicked()
                        {
                            action = Some(SplineAction::BuildRoute);
                        }
                        if ui.button(tr("Cancel")).clicked() {
                            action = Some(SplineAction::CancelRoute);
                        }
                    });
                }
            });
        });
    action
}

/// A round icon button, `on` drawn picked.
fn icon(ui: &mut egui::Ui, glyph: &str, on: bool, tip: &str) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(glyph).size(theme::size::ICON_MEDIUM))
            .selected(on)
            .frame(on)
            .corner_radius(SIZE / 2.0)
            .min_size(egui::vec2(SIZE, SIZE)),
    )
    .tip(tip)
}

/// The whole bar: Add a point here, Curve or Straight, Break here. A click
/// with Shift or Ctrl held picks the stretch instead (or takes it away).
fn bar(
    ui: &mut egui::Ui,
    button: &StretchButton,
    straight: &dyn Fn(InstanceId) -> bool,
    drawn: &mut Vec<(InstanceId, &'static str, egui::Rect)>,
) -> Option<SplineAction> {
    let mut chosen = None;
    let adding = ui.input(|input| input.modifiers.shift || input.modifiers.command);
    let start = button.start;
    let plus = icon(ui, icons::PLUS_CIRCLE, false, tr("Add a point here"));
    drawn.push((start, icons::PLUS_CIRCLE, plus.rect));
    if plus.clicked() {
        chosen = Some(SplineAction::Add {
            after: start,
            at: button.middle,
        });
    }
    let is_straight = straight(start);
    let (glyph, tip) = if is_straight {
        (
            icons::LINE_SEGMENT,
            tr("Straight. Click to curve it through the points at its ends."),
        )
    } else {
        (
            icons::BEZIER_CURVE,
            tr("Curved. Click to make it run straight between its points."),
        )
    };
    let toggle = icon(ui, glyph, false, tip);
    drawn.push((start, glyph, toggle.rect));
    if toggle.clicked() {
        chosen = Some(SplineAction::OnStretch {
            start,
            act: StretchAct::Straight(!is_straight),
        });
    }
    let (glyph, tip) = if button.end {
        (
            icons::SCISSORS,
            tr("Remove this stretch: the road gets shorter here."),
        )
    } else {
        (
            icons::SCISSORS,
            tr("Break here: the road splits into two, each keeping its settings."),
        )
    };
    let cut = icon(ui, glyph, false, tip);
    drawn.push((start, glyph, cut.rect));
    if cut.clicked() {
        chosen = Some(SplineAction::OnStretch {
            start,
            act: StretchAct::Break,
        });
    }
    // Shift or Ctrl and a click picks the stretch (or takes it away), so
    // Curve, Straight and Break act on several.
    if adding && chosen.is_some() {
        chosen = Some(SplineAction::Segment { start, add: true });
    }
    chosen
}

/// The one button of a stretch too short for the bar: it picks the
/// stretch (Shift or Ctrl adds it to the stretches picked or takes it
/// away) and opens the bar's choices.
fn one_button(
    ui: &mut egui::Ui,
    button: &StretchButton,
    picked: &[InstanceId],
    straight: &dyn Fn(InstanceId) -> bool,
    drawn: &mut Vec<(InstanceId, &'static str, egui::Rect)>,
) -> Option<SplineAction> {
    let mut clicked = None;
    let response = icon(
        ui,
        icons::DOTS_THREE,
        false,
        tr(
            "This stretch: add a point, curve it, straighten it or break it. Shift or Ctrl picks more than one.",
        ),
    );
    drawn.push((button.start, icons::DOTS_THREE, response.rect));
    if response.clicked() {
        let add = ui.input(|input| input.modifiers.shift || input.modifiers.command);
        clicked = Some(SplineAction::Segment {
            start: button.start,
            add,
        });
    }
    egui::Popup::menu(&response)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let chosen = menu(ui, button, picked, straight);
            if chosen.is_some() {
                ui.close();
                clicked = chosen;
            }
        });
    clicked
}

/// The one button's menu: what it does, for the stretches `picked` (or
/// this one).
fn menu(
    ui: &mut egui::Ui,
    button: &StretchButton,
    picked: &[InstanceId],
    straight: &dyn Fn(InstanceId) -> bool,
) -> Option<SplineAction> {
    let mut chosen = None;
    if ui
        .button(theme::with_icon(icons::PLUS_CIRCLE, tr("Add a point here")))
        .tip(tr("A new point in the middle of this stretch, to drag."))
        .clicked()
    {
        chosen = Some(SplineAction::Add {
            after: button.start,
            at: button.middle,
        });
    }
    ui.separator();
    let all = if picked.is_empty() {
        vec![button.start]
    } else {
        picked.to_vec()
    };
    let all_straight = all.iter().all(|&id| straight(id));
    let none_straight = !all.iter().any(|&id| straight(id));
    if ui
        .selectable_label(
            none_straight,
            theme::with_icon(icons::BEZIER_CURVE, tr("Curve")),
        )
        .tip(tr("Bend smoothly through the points at its ends."))
        .clicked()
    {
        chosen = Some(SplineAction::Straighten(false));
    }
    if ui
        .selectable_label(
            all_straight,
            theme::with_icon(icons::LINE_SEGMENT, tr("Straight")),
        )
        .tip(tr(
            "Run in a straight line between its points; the curves either side leave along it.",
        ))
        .clicked()
    {
        chosen = Some(SplineAction::Straighten(true));
    }
    ui.separator();
    let (icon, label, tip) = if button.end {
        (
            icons::SCISSORS,
            tr("Remove this stretch"),
            tr("Take this stretch off the end: the road gets shorter there."),
        )
    } else {
        (
            icons::SCISSORS,
            tr("Break here"),
            tr("Take this stretch out: the road splits into two there, each keeping its settings."),
        )
    };
    if ui.button(theme::with_icon(icon, label)).tip(tip).clicked() {
        chosen = Some(SplineAction::Break);
    }
    chosen
}
