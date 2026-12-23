//! A Mechanism's rows in the Properties panel, outside Play (mechanisms
//! M4): a button that shows it open or closed in the editor, and buttons
//! that put its Pivot on an edge of its part or point its slide a way.

use axcenity_core::{Instance, Value};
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
