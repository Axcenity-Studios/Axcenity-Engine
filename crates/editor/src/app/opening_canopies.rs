//! Awnings and canopies in the Floor Plan panel (world building): a row
//! of pictures of what hangs over the selected doors and windows outside
//! (a canvas awning, plain or striped, a metal canopy on tie rods, a door
//! hood on brackets, a flat canopy on chains), and for a canvas awning its
//! valance (scalloped or straight), closed sides and colours. Each pick is
//! one undo step; dragging a colour is one too.

use super::*;
use crate::widgets::Tip;
use axcenity_core::Color3;
use axcenity_procedural::floor_plan::{CanopyStyle, Opening, OpeningKind, Valance};
use egui::{Color32, Painter, Rect, Shape, Stroke, pos2, vec2};

/// Points across and up a picture, and across a card.
const PICTURE: egui::Vec2 = vec2(44.0, 44.0);
const CARD_WIDTH: f32 = 64.0;

const CLOTH: Color32 = Color32::from_rgb(46, 104, 78);
const CREAM: Color32 = Color32::from_rgb(236, 228, 208);
const STEEL: Color32 = Color32::from_rgb(40, 42, 46);

impl EditorApp {
    /// The awning rows for `openings` (the selected ones): doors and
    /// windows take one.
    pub(super) fn opening_canopy_rows(&mut self, ui: &mut egui::Ui, openings: &[Opening]) {
        let chosen: Vec<Opening> = openings
            .iter()
            .filter(|o| o.kind != OpeningKind::Opening)
            .cloned()
            .collect();
        if chosen.is_empty() {
            return;
        }
        let mut style_pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("Awning");
            for style in CanopyStyle::ALL {
                let on = chosen.iter().all(|o| o.canopy.style == style);
                if style_button(ui, on, style).tip(style.tip()).clicked() {
                    style_pick = Some(style);
                }
            }
        });
        let fabric: Vec<Opening> = chosen
            .iter()
            .filter(|o| o.canopy.style.is_fabric())
            .cloned()
            .collect();
        let mut valance_pick = None;
        let mut sides_pick = None;
        if !fabric.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Valance");
                for valance in Valance::ALL {
                    let on = fabric.iter().all(|o| o.canopy.valance == valance);
                    if valance_button(ui, on, valance).tip(valance.tip()).clicked() {
                        valance_pick = Some(valance);
                    }
                }
                let mut closed = fabric.iter().all(|o| o.canopy.sides);
                if ui
                    .checkbox(&mut closed, "Closed sides")
                    .tip("Cloth down each end of the awning, hiding its arms.")
                    .changed()
                {
                    sides_pick = Some(closed);
                }
            });
        }
        let mut color_pick = None;
        let shown: Vec<&Opening> = chosen
            .iter()
            .filter(|o| o.canopy.style != CanopyStyle::None)
            .collect();
        if let Some(first) = shown.first() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Color");
                let mut rgb = rgb_of(first.canopy.color);
                if ui
                    .color_edit_button_rgb(&mut rgb)
                    .tip("The awning's cloth, the canopy's metal or the hood's cap.")
                    .changed()
                {
                    color_pick = Some(("CanopyColor", rgb));
                }
                if shown.iter().any(|o| o.canopy.style == CanopyStyle::Striped) {
                    ui.label("Stripes");
                    let mut rgb = rgb_of(first.canopy.stripe_color);
                    if ui
                        .color_edit_button_rgb(&mut rgb)
                        .tip("A striped awning's other stripes.")
                        .changed()
                    {
                        color_pick = Some(("CanopyStripeColor", rgb));
                    }
                }
            });
        }
        if let Some(style) = style_pick {
            self.set_opening_canopies(&chosen, style);
        }
        if let Some(valance) = valance_pick {
            let what = format!(
                "Give {} a {} valance",
                self.canopy_name(&fabric),
                valance.name().to_lowercase()
            );
            let value = item("PlanValance", valance.name());
            self.set_canopy_property(&fabric, "CanopyValance", value, what);
        }
        if let Some(closed) = sides_pick {
            let who = self.canopy_name(&fabric);
            let what = if closed {
                format!("Close the sides of {who}'s awning")
            } else {
                format!("Open the sides of {who}'s awning")
            };
            self.set_canopy_property(&fabric, "CanopySides", Value::Bool(closed), what);
        }
        if let Some((property, [r, g, b])) = color_pick {
            let owned: Vec<Opening> = shown.into_iter().cloned().collect();
            let what = format!("Color {}'s awning", self.canopy_name(&owned));
            self.set_canopy_property(&owned, property, Value::Color3(Color3::new(r, g, b)), what);
        }
    }

    /// Hangs `style` over `openings`, as one undo step.
    pub(super) fn set_opening_canopies(&mut self, openings: &[Opening], style: CanopyStyle) {
        let changed: Vec<Opening> = openings
            .iter()
            .filter(|o| o.canopy.style != style && o.kind != OpeningKind::Opening)
            .cloned()
            .collect();
        if changed.is_empty() {
            return;
        }
        let who = self.canopy_name(&changed);
        let what = match style {
            CanopyStyle::None => format!("Take the awning off {who}"),
            style => format!("Hang {} over {who}", canopy_words(style)),
        };
        self.set_canopy_property(&changed, "Canopy", item("PlanCanopy", style.name()), what);
    }

    /// Sets `property` to `value` on `openings`, as one undo step named
    /// `what`.
    fn set_canopy_property(
        &mut self,
        openings: &[Opening],
        property: &'static str,
        value: Value,
        what: String,
    ) {
        let edits: Vec<(InstanceId, Vec<Edit>)> = openings
            .iter()
            .map(|o| (o.id, vec![Edit::Property(property, value.clone())]))
            .collect();
        if edits.is_empty() {
            return;
        }
        self.change_many(Field::Property(property), what, edits);
        self.generate_frame();
    }

    /// The name an undo step gives `openings`.
    fn canopy_name(&self, openings: &[Opening]) -> String {
        match openings {
            [one] => self
                .world
                .get(one.id)
                .map_or(String::new(), |i| i.name().to_owned()),
            many => format!("{} Openings", many.len()),
        }
    }
}

/// How an undo step names `style` hung over something.
fn canopy_words(style: CanopyStyle) -> &'static str {
    match style {
        CanopyStyle::None => "nothing",
        CanopyStyle::Fabric => "an awning",
        CanopyStyle::Striped => "a striped awning",
        CanopyStyle::Metal => "a metal canopy",
        CanopyStyle::Hood => "a door hood",
        CanopyStyle::Chains => "a canopy on chains",
    }
}

fn rgb_of(color: Color3) -> [f32; 3] {
    [color.r, color.g, color.b]
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A style's card: a window in a wall with that hung over it, seen from
/// the side a little so its depth shows.
fn style_button(ui: &mut egui::Ui, on: bool, style: CanopyStyle) -> egui::Response {
    super::option_pictures::card(
        ui,
        on,
        style.label(),
        PICTURE,
        CARD_WIDTH,
        |painter, rect, _| {
            let window = draw_window(painter, rect);
            draw_canopy(painter, window, style);
        },
    )
}

/// A valance's card: an awning's front with that valance.
fn valance_button(ui: &mut egui::Ui, on: bool, valance: Valance) -> egui::Response {
    super::option_pictures::card(
        ui,
        on,
        valance.name(),
        PICTURE,
        CARD_WIDTH,
        |painter, rect, _| {
            let window = draw_window(painter, rect);
            draw_fabric(painter, window, valance, false);
        },
    )
}

/// A piece of wall filling `rect` with a window low in it: the window's rect.
fn draw_window(painter: &Painter, rect: Rect) -> Rect {
    use super::option_pictures::{TRIM, WALL, glass_rect};
    painter.rect_filled(rect.shrink(1.0), 3.0, WALL);
    let window = Rect::from_center_size(rect.center() + vec2(0.0, 6.0), vec2(16.0, 18.0));
    painter.rect_filled(window.expand(1.5), 0.0, TRIM);
    glass_rect(painter, window);
    window
}

/// A canvas awning over `window`, seen from in front: its sloping top,
/// the valance (`valance`) under it and an arm at each end.
fn draw_fabric(painter: &Painter, window: Rect, valance: Valance, striped: bool) {
    let (left, right) = (window.min.x - 5.0, window.max.x + 5.0);
    let (top, front) = (window.min.y - 12.0, window.min.y - 5.0);
    let line = super::option_pictures::outline();
    // The arms, from the wall beside the window up to the front.
    for (x, out) in [(left + 1.0, -1.0), (right - 1.0, 1.0)] {
        painter.line_segment(
            [pos2(x, window.min.y + 6.0), pos2(x + out * 2.0, front)],
            Stroke::new(1.2, STEEL),
        );
    }
    let slope = [
        pos2(left + 2.0, top),
        pos2(right - 2.0, top),
        pos2(right, front),
        pos2(left, front),
    ];
    painter.add(Shape::convex_polygon(slope.to_vec(), CLOTH, line));
    let stripes = 6;
    let width = (right - left) / stripes as f32;
    for k in 0..stripes {
        let (x0, x1) = (left + width * k as f32, left + width * (k + 1) as f32);
        let fill = if striped && k % 2 == 1 { CREAM } else { CLOTH };
        if striped && k % 2 == 1 {
            let t = |x: f32| left + 2.0 + (x - left) * (right - left - 4.0) / (right - left);
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(t(x0), top),
                    pos2(t(x1), top),
                    pos2(x1, front),
                    pos2(x0, front),
                ],
                fill,
                Stroke::NONE,
            ));
        }
        // The valance's piece under this stripe.
        let mut points = vec![pos2(x0, front)];
        match valance {
            Valance::Straight => points.extend([pos2(x0, front + 5.0), pos2(x1, front + 5.0)]),
            Valance::Scalloped => {
                for i in 0..=6 {
                    let t = i as f32 / 6.0;
                    let dip = (std::f32::consts::PI * t).sin();
                    points.push(pos2(x0 + (x1 - x0) * t, front + 3.0 + 3.0 * dip));
                }
            }
        }
        points.push(pos2(x1, front));
        painter.add(Shape::convex_polygon(points, fill, Stroke::NONE));
    }
    painter.line_segment([pos2(left, front), pos2(right, front)], line);
}

/// `style` over `window`.
fn draw_canopy(painter: &Painter, window: Rect, style: CanopyStyle) {
    use super::option_pictures::{TRIM, TRIM_SHADE};
    let line = super::option_pictures::outline();
    let (left, right) = (window.min.x - 5.0, window.max.x + 5.0);
    let (top, front) = (window.min.y - 12.0, window.min.y - 5.0);
    match style {
        CanopyStyle::None => {}
        CanopyStyle::Fabric => draw_fabric(painter, window, Valance::Scalloped, false),
        CanopyStyle::Striped => draw_fabric(painter, window, Valance::Scalloped, true),
        CanopyStyle::Metal | CanopyStyle::Chains => {
            let sheet = if style == CanopyStyle::Metal {
                Color32::from_rgb(120, 126, 132)
            } else {
                STEEL
            };
            let low = if style == CanopyStyle::Metal {
                front
            } else {
                top + 3.0
            };
            // Rods or chains from high on the wall to the front.
            for x in [left + 3.0, right - 3.0] {
                let from = pos2(x, top - 8.0);
                let to = pos2(x + if x < window.center().x { -2.0 } else { 2.0 }, low);
                if style == CanopyStyle::Metal {
                    painter.line_segment([from, to], Stroke::new(1.0, STEEL));
                } else {
                    for k in 0..5 {
                        let t = (k as f32 + 0.5) / 5.0;
                        painter.circle_stroke(from + (to - from) * t, 1.1, Stroke::new(0.8, STEEL));
                    }
                }
            }
            painter.add(Shape::convex_polygon(
                vec![
                    pos2(left + 2.0, top),
                    pos2(right - 2.0, top),
                    pos2(right, low),
                    pos2(left, low),
                ],
                sheet,
                line,
            ));
            painter.rect_filled(
                Rect::from_min_max(pos2(left, low), pos2(right, low + 2.0)),
                0.0,
                sheet.gamma_multiply(0.8),
            );
            if style == CanopyStyle::Metal {
                for k in 1..5 {
                    let x = left + (right - left) * k as f32 / 5.0;
                    painter.line_segment(
                        [pos2(x, top + 0.5), pos2(x, low)],
                        Stroke::new(0.6, Color32::from_black_alpha(90)),
                    );
                }
            }
        }
        CanopyStyle::Hood => {
            let hood = Rect::from_min_max(pos2(left - 1.0, top + 2.0), pos2(right + 1.0, front));
            painter.rect_filled(hood, 0.0, TRIM);
            painter.rect_stroke(hood, 0.0, line, egui::StrokeKind::Middle);
            painter.rect_filled(
                Rect::from_min_max(pos2(left - 2.0, top), pos2(right + 2.0, top + 2.0)),
                0.0,
                Color32::from_rgb(70, 110, 90),
            );
            // A curved bracket under each end.
            for (x, way) in [(left, 1.0), (right, -1.0)] {
                let mut points = vec![pos2(x, front), pos2(x + way * 4.0, front)];
                for i in 1..6 {
                    let a = std::f32::consts::FRAC_PI_2 * i as f32 / 6.0;
                    points.push(pos2(x + way * 4.0 * a.cos(), front + 7.0 * a.sin()));
                }
                points.push(pos2(x, front + 7.0));
                painter.add(Shape::convex_polygon(points, TRIM_SHADE, Stroke::NONE));
            }
        }
    }
}
