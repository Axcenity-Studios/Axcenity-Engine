//! A Mechanism's rows in the Properties panel, outside Play (mechanisms
//! M4): a button that shows it open or closed in the editor, and buttons
//! that put its Pivot on an edge of its part or point its slide a way.
//!
//! Anything else with Mechanisms inside (a cabinet Model, a car, a door
//! part) gets the assembly inspector (mechanisms M5): a row for each
//! Mechanism inside with how far open it is, as a slider you can drag,
//! and whether it's locked, plus Open all and Close all. That's how you
//! try out a product's configurations without pressing Play.

use axcenity_core::{ClassName, Instance, InstanceId, Value, World};
use axcenity_gameplay::mechanism::PivotPlace;
use axcenity_locale::tr;
use eframe::egui;

use super::Edit;
use crate::theme::{self, icons};
use crate::widgets::Tip;

/// Shows the rows for `mechanism`, setting `edit` to what was pressed.
pub(super) fn rows(ui: &mut egui::Ui, mechanism: &Instance, edit: &mut Option<Edit>) {
    let open = mechanism
        .property("Openness")
        .and_then(Value::as_number)
        .is_some_and(|n| n >= 0.5);
    let button = if open {
        ui.button(theme::with_icon(icons::DOOR, tr("Close")))
            .tip(tr(
                "Move it back shut here in the editor. It starts shut in Play.",
            ))
    } else {
        ui.button(theme::with_icon(icons::DOOR_OPEN, tr("Open")))
            .tip(tr("Move it open here in the editor to see how it moves. It starts open in Play until you Close it again."))
    };
    if button.clicked() {
        *edit = Some(Edit::MechanismOpen(!open));
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Hinge on"));
        for place in PivotPlace::HINGE {
            if ui
                .small_button(label(place))
                .tip(tr("Swing it on this edge of its part, toward the part's front. Makes or moves its Pivot Attachment."))
                .clicked()
            {
                *edit = Some(Edit::MechanismPivot(place.name()));
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Slide"));
        for place in PivotPlace::SLIDE {
            if ui
                .small_button(label(place))
                .tip(tr("Slide it this way, as seen from the part, by OpenAmount units. Makes or moves its Pivot Attachment."))
                .clicked()
            {
                *edit = Some(Edit::MechanismPivot(place.name()));
            }
        }
    });
}

/// The assembly inspector for `root`, if it has Mechanisms inside. Drawn
/// outside Play.
pub(super) fn assembly(
    ui: &mut egui::Ui,
    world: &World,
    root: InstanceId,
    edit: &mut Option<Edit>,
) {
    use axcenity_gameplay::mechanism;
    let inside = mechanism::inside(world, root);
    if inside.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(theme::with_icon(
            theme::class_icon(ClassName::Mechanism),
            tr("Moving parts"),
        ))
        .strong(),
    )
    .tip(tr("The Mechanisms inside it: drag a slider to see one part way open here in the editor. It starts that way in Play."));
    ui.horizontal(|ui| {
        if ui
            .small_button(theme::with_icon(icons::DOOR_OPEN, tr("Open all")))
            .tip(tr(
                "Move every Mechanism inside it open here in the editor.",
            ))
            .clicked()
        {
            *edit = Some(Edit::MechanismsAll(true));
        }
        if ui
            .small_button(theme::with_icon(icons::DOOR, tr("Close all")))
            .tip(tr(
                "Move every Mechanism inside it shut here in the editor.",
            ))
            .clicked()
        {
            *edit = Some(Edit::MechanismsAll(false));
        }
    });
    egui::Grid::new(("assembly", root))
        .num_columns(3)
        .striped(true)
        .show(ui, |ui| {
            for id in inside {
                let Some(instance) = world.get(id) else {
                    continue;
                };
                if ui
                    .link(mechanism::label(world, id))
                    .tip(tr("Select this Mechanism to set its pivot, how far it opens and how long it takes."))
                    .clicked()
                {
                    *edit = Some(Edit::Select(id));
                }
                let now = instance
                    .property("Openness")
                    .and_then(Value::as_number)
                    .filter(|n| n.is_finite())
                    .unwrap_or(0.0);
                // A scrub box like every other number in the panel.
                let mut percent = now * 100.0;
                let spec = axcenity_editor_kit::numeric::Scrub {
                    range: [0.0, 100.0],
                    unit: "%",
                    default: None,
                    scale: axcenity_editor_kit::numeric::Scale::Linear,
                };
                let height = ui.spacing().interact_size.y;
                let changed = ui
                    .allocate_ui(egui::vec2(OPENNESS_WIDTH, height), |ui| {
                        ui.set_max_width(OPENNESS_WIDTH);
                        axcenity_editor_kit::numeric::scrub_with(
                            ui,
                            ("openness", id),
                            &mut percent,
                            &spec,
                        )
                        .tip(tr("How far open it is: 0% shut, 100% open."))
                        .changed()
                    })
                    .inner;
                if changed {
                    *edit = Some(Edit::MechanismOpenness(id, percent / 100.0));
                }
                let mut locked = instance
                    .property("IsLocked")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if ui
                    .checkbox(&mut locked, theme::with_icon(icons::LOCK, tr("Locked")))
                    .tip(tr("Locked ones can't be opened in Play until a script unlocks them or a player holds their KeyItem."))
                    .changed()
                {
                    *edit = Some(Edit::MechanismLocked(id, locked));
                }
                ui.end_row();
            }
        });
}

/// The Moving parts list's openness box: room for the name and Locked
/// beside it in a narrow panel.
const OPENNESS_WIDTH: f32 = 80.0;

/// What a place's button says, translated.
fn label(place: PivotPlace) -> &'static str {
    match place {
        PivotPlace::LeftEdge | PivotPlace::Left => tr("Left"),
        PivotPlace::RightEdge | PivotPlace::Right => tr("Right"),
        PivotPlace::TopEdge => tr("Top"),
        PivotPlace::BottomEdge => tr("Bottom"),
        PivotPlace::Front => tr("Front"),
        PivotPlace::Back => tr("Back"),
        PivotPlace::Up => tr("Up"),
        PivotPlace::Down => tr("Down"),
    }
}
