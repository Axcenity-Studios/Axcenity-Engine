//! Garage doors in the Floor Plan panel (world building): for the selected
//! doors that rise out of their doorway, a row of pictures of how they
//! open (rolling up into a box, or sections riding up tracks), and for a
//! sectional door a row of its panels (short, long or flush) and whether
//! its top section is a row of windows. Each pick is one undo step.

use super::*;
use crate::widgets::Tip;
use axcenity_procedural::floor_plan::{DoorOperation, GarageStyle, Opening, OpeningKind};
use egui::{Painter, Rect, Stroke, pos2, vec2};

/// Points across and up a picture, and across a card.
const PICTURE: egui::Vec2 = vec2(48.0, 40.0);
const CARD_WIDTH: f32 = 64.0;

/// A garage door card's pick.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pick {
    Operation(DoorOperation),
    Style(GarageStyle),
}

/// The ways a garage door opens, in the order the row shows them.
const OPERATIONS: [DoorOperation; 2] = [DoorOperation::Sectional, DoorOperation::RollUp];

impl EditorApp {
    /// The garage door rows for the doors among `openings` (the selected
    /// ones) that rise out of their doorway.
    pub(super) fn garage_door_rows(&mut self, ui: &mut egui::Ui, openings: &[Opening]) {
        let doors: Vec<Opening> = openings.iter().filter(|o| is_garage(o)).cloned().collect();
        if doors.is_empty() {
            return;
        }
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("Garage door");
            for operation in OPERATIONS {
                let on = doors.iter().all(|o| o.operation == operation);
                let choice = Pick::Operation(operation);
                if garage_button(ui, on, choice, false)
                    .tip(tip(choice))
                    .clicked()
                {
                    pick = Some(choice);
                }
            }
        });
        let sectional: Vec<Opening> = doors
            .iter()
            .filter(|o| o.operation == DoorOperation::Sectional)
            .cloned()
            .collect();
        let mut windows = None;
        if !sectional.is_empty() {
            let lit = sectional.iter().all(|o| o.garage_windows);
            ui.horizontal_wrapped(|ui| {
                ui.label("Panels");
                for style in GarageStyle::ALL {
                    let on = sectional.iter().all(|o| o.garage_style == style);
                    let choice = Pick::Style(style);
                    if garage_button(ui, on, choice, lit)
                        .tip(tip(choice))
                        .clicked()
                    {
                        pick = Some(choice);
                    }
                }
            });
            let mut on = lit;
            if ui
                .checkbox(&mut on, "Window row")
                .tip("A row of windows across the door's top section.")
                .changed()
            {
                windows = Some(on);
            }
        }
        match pick {
            Some(Pick::Operation(operation)) => self.set_garage_operations(&doors, operation),
            Some(Pick::Style(style)) => self.set_garage_styles(&sectional, style),
            None => {}
        }
        if let Some(on) = windows {
            self.set_garage_windows(&sectional, on);
        }
    }

    /// Makes `doors` open `operation`'s way, as one undo step.
    pub(super) fn set_garage_operations(&mut self, doors: &[Opening], operation: DoorOperation) {
        let edits = edits(
            doors,
            |o| o.operation != operation,
            |_| Edit::Property("Operation", item("PlanDoorOperation", operation.name())),
        );
        let way = match operation {
            DoorOperation::RollUp => "roll up",
            _ => "open in sections",
        };
        self.change_garages(
            Field::Property("Operation"),
            |who| format!("Make {who} {way}"),
            edits,
        );
    }

    /// Gives `doors` `style`'s panels, as one undo step.
    pub(super) fn set_garage_styles(&mut self, doors: &[Opening], style: GarageStyle) {
        let edits = edits(
            doors,
            |o| o.garage_style != style,
            |_| Edit::Property("GarageStyle", item("PlanGarageStyle", style.name())),
        );
        let label = style.label().to_lowercase();
        self.change_garages(
            Field::Property("GarageStyle"),
            |who| format!("Give {who} {label}"),
            edits,
        );
    }

    /// Gives `doors` a row of windows, or takes it away, as one undo step.
    pub(super) fn set_garage_windows(&mut self, doors: &[Opening], on: bool) {
        let edits = edits(
            doors,
            |o| o.garage_windows != on,
            |_| Edit::Property("GarageWindows", Value::Bool(on)),
        );
        self.change_garages(
            Field::Property("GarageWindows"),
            |who| {
                if on {
                    format!("Give {who} a window row")
                } else {
                    format!("Take {who}'s window row away")
                }
            },
            edits,
        );
    }

    fn change_garages(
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
            format!("{} Doors", edits.len())
        };
        self.change_many(field, what(who), edits);
        self.generate_frame();
    }
}

/// One edit for each of `doors` that `needs` it.
fn edits(
    doors: &[Opening],
    needs: impl Fn(&Opening) -> bool,
    edit: impl Fn(&Opening) -> Edit,
) -> Vec<(InstanceId, Vec<Edit>)> {
    doors
        .iter()
        .filter(|o| needs(o))
        .map(|o| (o.id, vec![edit(o)]))
        .collect()
}

/// Whether `opening` is a garage door the plan makes: a door that rises
/// out of its doorway, not a model.
fn is_garage(opening: &Opening) -> bool {
    opening.kind == OpeningKind::Door && opening.operation.rises() && opening.model.is_none()
}

fn tip(pick: Pick) -> &'static str {
    match pick {
        Pick::Operation(DoorOperation::RollUp) => {
            "One curtain of slats rolling up into a box over the doorway"
        }
        Pick::Operation(_) => {
            "Hinged sections riding up tracks and back under the ceiling, as most garage doors do"
        }
        Pick::Style(style) => style.tip(),
    }
}

fn item(enum_name: &str, name: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: name.to_owned(),
    })
}

/// A garage door card: the door drawn `pick`'s way, with its window row
/// when `lit`.
pub(super) fn garage_button(ui: &mut egui::Ui, on: bool, pick: Pick, lit: bool) -> egui::Response {
    let label = match pick {
        Pick::Operation(DoorOperation::RollUp) => "Roll-up",
        Pick::Operation(_) => "Sectional",
        Pick::Style(style) => style.label(),
    };
    super::option_pictures::card(ui, on, label, PICTURE, CARD_WIDTH, |painter, rect, _| {
        draw_garage(painter, rect, pick, lit);
    })
}

/// A garage door drawn `pick`'s way in a piece of wall filling `rect`.
fn draw_garage(painter: &Painter, rect: Rect, pick: Pick, lit: bool) {
    use super::option_pictures::{TRIM, TRIM_SHADE, WALL, block, glass_rect};
    painter.rect_filled(rect.shrink(1.0), 3.0, WALL);
    let door = Rect::from_min_max(
        pos2(rect.min.x + 7.0, rect.min.y + 8.0),
        pos2(rect.max.x - 7.0, rect.max.y - 1.0),
    );
    painter.rect_filled(door.expand(1.5), 0.0, TRIM_SHADE);
    block(painter, door, TRIM);
    let (x0, x1, y0, y1) = (door.min.x, door.max.x, door.min.y, door.max.y);
    let at = |u: f32, v: f32| pos2(x0 + (x1 - x0) * u, y0 + (y1 - y0) * v);
    let joint = Stroke::new(0.8, TRIM_SHADE);
    match pick {
        Pick::Operation(DoorOperation::RollUp) => {
            // Its slats, and the box over it.
            for k in 1..12 {
                let v = k as f32 / 12.0;
                painter.line_segment([at(0.0, v), at(1.0, v)], Stroke::new(0.5, TRIM_SHADE));
            }
            painter.rect_filled(
                Rect::from_min_max(pos2(x0 - 1.5, y0 - 5.0), pos2(x1 + 1.5, y0 - 1.5)),
                0.0,
                TRIM_SHADE,
            );
        }
        Pick::Operation(_) | Pick::Style(_) => {
            let style = match pick {
                Pick::Style(style) => style,
                _ => GarageStyle::ShortPanel,
            };
            let rows = 4;
            let panels = match style {
                GarageStyle::ShortPanel => 4,
                GarageStyle::LongPanel => 2,
                GarageStyle::Flush => 0,
            };
            for row in 0..rows {
                let (v0, v1) = (row as f32 / rows as f32, (row + 1) as f32 / rows as f32);
                if row > 0 {
                    painter.line_segment([at(0.0, v0), at(1.0, v0)], joint);
                }
                // Short panels' places for its window row on top.
                let count = if row == 0 && lit && panels == 0 {
                    4
                } else {
                    panels
                };
                let gap = 0.06;
                let each = (1.0 - gap * (count as f32 + 1.0)) / count.max(1) as f32;
                for k in 0..count {
                    let u = gap + (each + gap) * k as f32;
                    let r = Rect::from_min_max(at(u, v0 + 0.06), at(u + each, v1 - 0.06));
                    if row == 0 && lit {
                        glass_rect(painter, r);
                    } else {
                        painter.rect_stroke(
                            r,
                            0.0,
                            Stroke::new(0.8, TRIM_SHADE),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
                if style == GarageStyle::Flush && !(row == 0 && lit) {
                    let v = (v0 + v1) / 2.0;
                    painter.line_segment([at(0.0, v), at(1.0, v)], Stroke::new(0.4, TRIM_SHADE));
                }
            }
        }
    }
}
