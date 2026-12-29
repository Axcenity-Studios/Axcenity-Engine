//! Window grilles in the Floor Plan panel (world building): a row of
//! pictures of how the selected openings' glass is divided (a grid, a
//! Prairie margin, wooden diamonds, leaded diamonds or stained glass), and
//! for stained glass a row of its patterns. Each pick is one undo step.

use super::*;
use crate::widgets::Tip;
use axcenity_procedural::floor_plan::{
    DoorOperation, DoorStyle, Grille, Opening, OpeningKind, StainedPattern,
};
use egui::{Color32, Painter, Rect, Stroke, pos2, vec2};

/// Points across and up a picture, and across a card.
const PICTURE: egui::Vec2 = vec2(40.0, 44.0);
const CARD_WIDTH: f32 = 64.0;

/// A grille or pattern card's pick.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pick {
    Grille(Grille),
    Pattern(StainedPattern),
}

impl EditorApp {
    /// The grille rows for the openings among `openings` (the selected
    /// ones) with glass of their own.
    pub(super) fn opening_grille_rows(&mut self, ui: &mut egui::Ui, openings: &[Opening]) {
        let glazed: Vec<Opening> = openings.iter().filter(|o| has_glass(o)).cloned().collect();
        if glazed.is_empty() {
            return;
        }
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("Grille");
            for grille in Grille::ALL {
                let on = glazed.iter().all(|o| o.grille == grille);
                let choice = Pick::Grille(grille);
                if grille_button(ui, on, choice).tip(grille.tip()).clicked() {
                    pick = Some(choice);
                }
            }
        });
        let stained: Vec<Opening> = glazed
            .iter()
            .filter(|o| o.grille == Grille::Stained)
            .cloned()
            .collect();
        if !stained.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Pattern");
                for pattern in StainedPattern::ALL {
                    let on = stained.iter().all(|o| o.stained == pattern);
                    let choice = Pick::Pattern(pattern);
                    if grille_button(ui, on, choice).tip(pattern.tip()).clicked() {
                        pick = Some(choice);
                    }
                }
            });
        }
        match pick {
            Some(Pick::Grille(grille)) => self.set_grilles(&glazed, grille),
            Some(Pick::Pattern(pattern)) => self.set_stained_patterns(&stained, pattern),
            None => {}
        }
    }

    /// Divides `openings`' glass as `grille` says, as one undo step.
    pub(super) fn set_grilles(&mut self, openings: &[Opening], grille: Grille) {
        let edits: Vec<(InstanceId, Vec<Edit>)> = openings
            .iter()
            .filter(|o| o.grille != grille)
            .map(|o| {
                let value = item("PlanGrille", grille.name());
                (o.id, vec![Edit::Property("Grille", value)])
            })
            .collect();
        let what = |who: String| match grille {
            Grille::Grid => format!("Give {who} a grid"),
            Grille::Stained => format!("Give {who} stained glass"),
            _ => format!("Give {who} {} glass", grille.label().to_lowercase()),
        };
        self.change_glass(Field::Property("Grille"), what, edits);
    }

    /// Gives `openings`' stained glass `pattern`, as one undo step.
    pub(super) fn set_stained_patterns(&mut self, openings: &[Opening], pattern: StainedPattern) {
        let edits: Vec<(InstanceId, Vec<Edit>)> = openings
            .iter()
            .filter(|o| o.stained != pattern)
            .map(|o| {
                let value = item("PlanStainedPattern", pattern.name());
                (o.id, vec![Edit::Property("StainedPattern", value)])
            })
            .collect();
        let label = pattern.label().to_lowercase();
        self.change_glass(
            Field::Property("StainedPattern"),
            |who| format!("Give {who} the {label} pattern"),
            edits,
        );
    }

    fn change_glass(
        &mut self,
        field: Field,
        what: impl Fn(String) -> String,
        edits: Vec<(InstanceId, Vec<Edit>)>,
    ) {
        let Some(&(first, _)) = edits.first() else {
            return;
        };
        let who = if edits.len() == 1 {
            self.world
                .get(first)
                .map_or(String::new(), |i| i.name().to_owned())
        } else {
            format!("{} Openings", edits.len())
        };
        self.change_many(field, what(who), edits);
        self.generate_frame();
    }
}

/// Whether `opening` has glass the plan makes: a window (not a model), or
/// a door whose leaves are glass or have lights.
fn has_glass(opening: &Opening) -> bool {
    if opening.model.is_some() {
        return false;
    }
    match opening.kind {
        OpeningKind::Window => true,
        OpeningKind::Door => {
            opening.leaves > 0
                && opening.operation != DoorOperation::RollUp
                && (opening.glazed
                    || matches!(opening.door_style, DoorStyle::Craftsman | DoorStyle::Dutch))
        }
        OpeningKind::Opening => false,
    }
}

fn item(enum_name: &str, name: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: name.to_owned(),
    })
}

/// A grille's or a pattern's card: a window, its glass divided that way.
pub(super) fn grille_button(ui: &mut egui::Ui, on: bool, pick: Pick) -> egui::Response {
    let label = match pick {
        Pick::Grille(grille) => grille.label(),
        Pick::Pattern(pattern) => pattern.label(),
    };
    super::option_pictures::card(ui, on, label, PICTURE, CARD_WIDTH, |painter, rect, _| {
        draw_grille(painter, rect, pick);
    })
}

// A stained card's colours.
const PALE: Color32 = Color32::from_rgb(214, 226, 210);
const AMBER: Color32 = Color32::from_rgb(236, 150, 44);
const RUBY: Color32 = Color32::from_rgb(160, 24, 36);
const BLUE: Color32 = Color32::from_rgb(30, 64, 160);
const GOLD: Color32 = Color32::from_rgb(250, 196, 60);
const STRAW: Color32 = Color32::from_rgb(242, 226, 150);
const SKY: Color32 = Color32::from_rgb(110, 160, 224);
const LEAD: Color32 = Color32::from_rgb(52, 54, 58);

/// A window drawn with `pick`'s glass in a piece of wall filling `rect`.
fn draw_grille(painter: &Painter, rect: Rect, pick: Pick) {
    use super::option_pictures::{TRIM, WALL, glass_rect};
    painter.rect_filled(rect.shrink(1.0), 3.0, WALL);
    let frame = Rect::from_min_max(
        pos2(rect.min.x + 6.0, rect.min.y + 4.0),
        pos2(rect.max.x - 6.0, rect.max.y - 4.0),
    );
    painter.rect_filled(frame, 0.0, TRIM);
    let light = frame.shrink(2.5);
    glass_rect(painter, light);
    let painter = painter.with_clip_rect(light);
    let (x0, x1, y0, y1) = (light.min.x, light.max.x, light.min.y, light.max.y);
    let at = |u: f32, v: f32| pos2(x0 + (x1 - x0) * u, y0 + (y1 - y0) * v);
    let wood = Stroke::new(1.6, TRIM);
    let lead = Stroke::new(0.8, LEAD);
    // Lines crossing in diamonds `n` across, as wide as `stroke`.
    let diamonds = |n: f32, stroke: Stroke| {
        let step = (x1 - x0) / n;
        let tall = step * 1.5;
        let mut x = x0 - (y1 - y0) / tall * step;
        while x < x1 + step {
            let rise = (y1 - y0) / tall * step;
            painter.line_segment([pos2(x, y1), pos2(x + rise, y0)], stroke);
            painter.line_segment([pos2(x, y0), pos2(x + rise, y1)], stroke);
            x += step;
        }
    };
    let fill = |r: Rect, color: Color32| painter.rect_filled(r, 0.0, color);
    match pick {
        Pick::Grille(Grille::Grid) => {
            painter.line_segment([at(0.5, 0.0), at(0.5, 1.0)], wood);
            for v in [1.0 / 3.0, 2.0 / 3.0] {
                painter.line_segment([at(0.0, v), at(1.0, v)], wood);
            }
        }
        Pick::Grille(Grille::Prairie) => {
            for u in [0.18, 0.82] {
                painter.line_segment([at(u, 0.0), at(u, 1.0)], wood);
            }
            for v in [0.13, 0.87] {
                painter.line_segment([at(0.0, v), at(1.0, v)], wood);
            }
        }
        Pick::Grille(Grille::Diamond) => diamonds(2.0, wood),
        Pick::Grille(Grille::Leaded) => diamonds(4.0, lead),
        Pick::Grille(Grille::Stained) | Pick::Pattern(StainedPattern::Border) => {
            let r = |u0, v0, u1, v1| Rect::from_min_max(at(u0, v0), at(u1, v1));
            fill(r(0.0, 0.0, 1.0, 1.0), PALE);
            for i in 0..4 {
                let (v0, v1) = (0.14 + 0.18 * i as f32, 0.32 + 0.18 * i as f32);
                let (a, b) = if i % 2 == 0 {
                    (RUBY, BLUE)
                } else {
                    (BLUE, RUBY)
                };
                fill(r(0.0, v0, 0.18, v1), a);
                fill(r(0.82, v0, 1.0, v1), b);
            }
            for i in 0..2 {
                let (u0, u1) = (0.18 + 0.32 * i as f32, 0.5 + 0.32 * i as f32);
                let (a, b) = if i % 2 == 0 {
                    (BLUE, RUBY)
                } else {
                    (RUBY, BLUE)
                };
                fill(r(u0, 0.0, u1, 0.14), a);
                fill(r(u0, 0.86, u1, 1.0), b);
            }
            for (u, v) in [(0.0, 0.0), (0.82, 0.0), (0.0, 0.86), (0.82, 0.86)] {
                fill(r(u, v, u + 0.18, v + 0.14), AMBER);
            }
            for u in [0.18, 0.5, 0.82] {
                painter.line_segment([at(u, 0.0), at(u, 1.0)], lead);
            }
            for i in 0..=4 {
                let v = 0.14 + 0.18 * i as f32;
                painter.line_segment([at(0.0, v.min(0.86)), at(1.0, v.min(0.86))], lead);
            }
        }
        Pick::Pattern(StainedPattern::Lozenge) => {
            fill(light, PALE);
            let middle = light.center();
            let (w, h) = ((x1 - x0) * 0.2, (y1 - y0) * 0.2);
            let lozenge = |scale: f32, color: Color32| {
                let points = vec![
                    pos2(middle.x, middle.y - h * scale),
                    pos2(middle.x + w * scale, middle.y),
                    pos2(middle.x, middle.y + h * scale),
                    pos2(middle.x - w * scale, middle.y),
                ];
                painter.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
            };
            lozenge(2.0, RUBY);
            lozenge(1.0, AMBER);
            diamonds(4.0, lead);
        }
        Pick::Pattern(StainedPattern::Sunrise) => {
            fill(light, SKY);
            let o = at(0.5, 1.0);
            let reach = (x1 - x0) * 0.5;
            let rays = 9;
            for i in 0..rays {
                let a0 = std::f32::consts::PI * i as f32 / rays as f32;
                let a1 = std::f32::consts::PI * (i + 1) as f32 / rays as f32;
                let point = |a: f32, r: f32| pos2(o.x + a.cos() * r, o.y - a.sin() * r);
                let far = reach * 3.0;
                let color = if i % 2 == 0 { SKY } else { BLUE };
                painter.add(egui::Shape::convex_polygon(
                    vec![o, point(a0, far), point(a1, far)],
                    color,
                    Stroke::NONE,
                ));
                let inner = if i % 2 == 0 { STRAW } else { AMBER };
                painter.add(egui::Shape::convex_polygon(
                    vec![o, point(a0, reach * 0.9), point(a1, reach * 0.9)],
                    inner,
                    Stroke::NONE,
                ));
                painter.line_segment([o, point(a0, far)], lead);
            }
            painter.circle_filled(o, reach * 0.32, GOLD);
            painter.circle_stroke(o, reach * 0.32, lead);
            painter.circle_stroke(o, reach * 0.9, lead);
        }
    }
}
