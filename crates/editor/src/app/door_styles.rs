//! Door styles in the Floor Plan panel (world building): a row of pictures
//! of how the selected doors' leaves are made: glass (a French door),
//! Shaker, flush, two, four or six raised panels, Craftsman, plank or
//! Dutch. Each pick is one undo step.

use super::*;
use crate::widgets::Tip;
use axcenity_procedural::floor_plan::{DoorStyle, Opening, OpeningKind};
use egui::{Painter, Rect, Stroke, pos2, vec2};

/// Points across and up a picture, and across a card.
const PICTURE: egui::Vec2 = vec2(44.0, 44.0);
const CARD_WIDTH: f32 = 64.0;

/// A style card's pick: glass, or a style for a leaf without it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Pick {
    Glass,
    Style(DoorStyle),
}

impl EditorApp {
    /// The style row for the doors among `openings` (the selected ones)
    /// that have leaves to make.
    pub(super) fn door_style_row(&mut self, ui: &mut egui::Ui, openings: &[Opening]) {
        let doors: Vec<Opening> = openings.iter().filter(|o| has_leaves(o)).cloned().collect();
        if doors.is_empty() {
            return;
        }
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("Style");
            let picks =
                std::iter::once(Pick::Glass).chain(DoorStyle::ALL.into_iter().map(Pick::Style));
            for choice in picks {
                let on = doors.iter().all(|o| pick_of(o) == choice);
                if style_button(ui, on, choice).tip(tip(choice)).clicked() {
                    pick = Some(choice);
                }
            }
        });
        if let Some(pick) = pick {
            self.set_door_styles(&doors, pick);
        }
    }

    /// Makes `doors` glass, or gives them `style`, as one undo step.
    pub(super) fn set_door_styles(&mut self, doors: &[Opening], pick: Pick) {
        let edits: Vec<(InstanceId, Vec<Edit>)> = doors
            .iter()
            .filter(|o| pick_of(o) != pick)
            .map(|o| {
                let mut edits = Vec::new();
                match pick {
                    Pick::Glass => edits.push(Edit::Property("Glazed", Value::Bool(true))),
                    Pick::Style(style) => {
                        if o.glazed {
                            edits.push(Edit::Property("Glazed", Value::Bool(false)));
                        }
                        if o.door_style != style {
                            edits.push(Edit::Property("DoorStyle", item(style.name())));
                        }
                    }
                }
                (o.id, edits)
            })
            .collect();
        let Some(&(first, _)) = edits.first() else {
            return;
        };
        let who = if edits.len() == 1 {
            self.world
                .get(first)
                .map_or(String::new(), |i| i.name().to_owned())
        } else {
            format!("{} Doors", edits.len())
        };
        let what = match pick {
            Pick::Glass => format!("Glaze {who}"),
            Pick::Style(style) => format!("Make {who} {}", style.label().to_lowercase()),
        };
        self.change_many(Field::Property("DoorStyle"), what, edits);
        self.generate_frame();
    }
}

/// Whether `opening` is a door with leaves made by the plan (not rolled
/// up, not a model).
fn has_leaves(opening: &Opening) -> bool {
    opening.kind == OpeningKind::Door
        && opening.leaves > 0
        && !opening.operation.rises()
        && opening.model.is_none()
}

fn pick_of(opening: &Opening) -> Pick {
    if opening.glazed {
        Pick::Glass
    } else {
        Pick::Style(opening.door_style)
    }
}

pub(super) fn tip(pick: Pick) -> &'static str {
    match pick {
        Pick::Glass => {
            "Glass in a frame, as a French door: Panes Across and Panes Up split it into panes."
        }
        Pick::Style(style) => style.tip(),
    }
}

pub(super) fn item(name: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "PlanDoorStyle".to_owned(),
        item: name.to_owned(),
    })
}

/// A style's card: a door in a wall, made that way.
pub(super) fn style_button(ui: &mut egui::Ui, on: bool, pick: Pick) -> egui::Response {
    let label = match pick {
        Pick::Glass => "Glass",
        Pick::Style(style) => style.label(),
    };
    super::option_pictures::card(ui, on, label, PICTURE, CARD_WIDTH, |painter, rect, _| {
        draw_style(painter, rect, pick);
    })
}

/// A leaf drawn `pick`'s way in a piece of wall filling `rect`.
pub(super) fn draw_style(painter: &Painter, rect: Rect, pick: Pick) {
    use super::option_pictures::{
        BRASS, TRIM, WALL, WOOD, WOOD_DARK, WOOD_LIGHT, block, glass_rect,
    };
    painter.rect_filled(rect.shrink(1.0), 3.0, WALL);
    // A quarter of its height each side (11 on a 44-point card).
    let half = rect.height() * 0.25;
    let leaf = Rect::from_min_max(
        pos2(rect.center().x - half, rect.min.y + 5.0),
        pos2(rect.center().x + half, rect.max.y - 1.0),
    );
    painter.rect_filled(leaf.expand(1.5), 0.0, TRIM);
    block(painter, leaf, WOOD);
    let (x0, x1, y0, y1) = (leaf.min.x, leaf.max.x, leaf.min.y, leaf.max.y);
    let at = |u: f32, v: f32| pos2(x0 + (x1 - x0) * u, y0 + (y1 - y0) * v);
    let span = |u0, v0, u1, v1| Rect::from_min_max(at(u0, v0), at(u1, v1));
    // A flat panel: a darker rect with a light lower edge.
    let flat = |r: Rect| {
        painter.rect_filled(r, 0.0, WOOD_DARK);
        painter.line_segment(
            [r.left_bottom(), r.right_bottom()],
            Stroke::new(0.8, WOOD_LIGHT),
        );
    };
    // A raised panel: its bevel round a lighter field.
    let raised = |r: Rect| {
        painter.rect_filled(r, 0.0, WOOD_DARK);
        painter.rect_filled(r.shrink(1.6), 0.0, WOOD_LIGHT);
    };
    let two = |v0: f32, v1: f32, fill: &dyn Fn(Rect)| {
        fill(span(0.16, v0, 0.46, v1));
        fill(span(0.54, v0, 0.84, v1));
    };
    match pick {
        Pick::Glass => {
            glass_rect(painter, span(0.16, 0.08, 0.84, 0.8));
            for v in [0.3, 0.55] {
                painter.line_segment([at(0.16, v), at(0.84, v)], Stroke::new(1.0, TRIM));
            }
        }
        Pick::Style(DoorStyle::Shaker) => {
            two(0.08, 0.46, &flat);
            two(0.56, 0.88, &flat);
        }
        Pick::Style(DoorStyle::Slab) => {}
        Pick::Style(DoorStyle::TwoPanel) => {
            raised(span(0.16, 0.08, 0.84, 0.48));
            raised(span(0.16, 0.58, 0.84, 0.88));
        }
        Pick::Style(DoorStyle::FourPanel) => {
            two(0.08, 0.5, &raised);
            two(0.6, 0.88, &raised);
        }
        Pick::Style(DoorStyle::SixPanel) => {
            two(0.07, 0.24, &raised);
            two(0.3, 0.6, &raised);
            two(0.68, 0.88, &raised);
        }
        Pick::Style(DoorStyle::Craftsman) => {
            let lights = span(0.16, 0.08, 0.84, 0.32);
            glass_rect(painter, lights);
            for u in [0.387, 0.613] {
                painter.line_segment([at(u, 0.08), at(u, 0.32)], Stroke::new(1.0, WOOD));
            }
            // The shelf over its dentils.
            painter.rect_filled(span(0.12, 0.33, 0.88, 0.36), 0.0, WOOD_DARK);
            for k in 0..5 {
                let u = 0.2 + 0.14 * k as f32;
                painter.rect_filled(span(u, 0.36, u + 0.06, 0.385), 0.0, WOOD_DARK);
            }
            two(0.42, 0.84, &flat);
        }
        Pick::Style(DoorStyle::Plank) => {
            for k in 1..5 {
                let u = k as f32 / 5.0;
                painter.line_segment([at(u, 0.0), at(u, 1.0)], Stroke::new(0.7, WOOD_DARK));
            }
        }
        Pick::Style(DoorStyle::Dutch) => {
            glass_rect(painter, span(0.16, 0.08, 0.84, 0.44));
            painter.line_segment([at(0.0, 0.52), at(1.0, 0.52)], Stroke::new(1.0, WOOD_DARK));
            painter.rect_filled(span(0.0, 0.5, 1.0, 0.56), 0.0, WOOD_LIGHT);
            two(0.64, 0.88, &flat);
        }
    }
    // The handle.
    painter.circle_filled(at(0.86, 0.6), 1.3, BRASS);
}
