//! The Railing row in the Stairs, Ramp and Porch tools' "Next one"
//! settings (the building tools plan's step 8, approved by Paul
//! 2026-12-25): None, or a railing style, so railings come with the
//! stairs, ramp or porch as it's placed, as Revit's stair and railing
//! tools do. The styles are the railings' own (`RailingStyle`).

use axcenity_procedural::floor_plan::RailingStyle;
use eframe::egui;

use super::stair_pictures;
use crate::widgets::Tip;

/// What each style is, for its pill's tip.
fn tip(style: RailingStyle) -> &'static str {
    match style {
        RailingStyle::Porch => {
            "A wood cap rail and bottom rail with square balusters between posts."
        }
        RailingStyle::Turned => {
            "A moulded rail on turned balusters, with turned newel posts: a Victorian porch's."
        }
        RailingStyle::Modern => "A flat wood cap over square posts, with slim black pickets.",
        RailingStyle::Metal => "Black aluminium posts and rails with slim pickets.",
        RailingStyle::Cable => "Black posts and a top rail with steel cables strung between.",
        RailingStyle::Glass => "A glass panel between each pair of slim metal posts.",
        RailingStyle::Pipe => {
            "An industrial guard of round steel pipe: a top rail, a mid rail and a toe board."
        }
    }
}

/// A "Railing" row: None, then each style, as cards with a picture of
/// the railing it builds (the coordinator's review: "Porch" and "Turned"
/// mean little as words alone). `railing` is what the next one gets (None
/// for no railing); returns whether it changed. `none_tip` says what None
/// leaves off.
pub(super) fn railing_row(
    ui: &mut egui::Ui,
    railing: &mut Option<RailingStyle>,
    none_tip: &str,
) -> bool {
    let mut changed = false;
    ui.label(egui::RichText::new("Railing").strong());
    ui.horizontal_wrapped(|ui| {
        let choices = std::iter::once(None).chain(RailingStyle::ALL.map(Some));
        for choice in choices {
            let text: &str = match choice {
                Some(style) => tip(style),
                None => none_tip,
            };
            if stair_pictures::railing_button(ui, *railing == choice, choice)
                .tip(text)
                .clicked()
                && *railing != choice
            {
                *railing = choice;
                changed = true;
            }
        }
    });
    changed
}

/// The same row over an on/off switch and a style, as the Stairs and Ramp
/// tools keep them.
pub(super) fn railing_switch_row(
    ui: &mut egui::Ui,
    (on, style): (&mut bool, &mut RailingStyle),
    none_tip: &str,
) {
    let mut railing = on.then_some(*style);
    if railing_row(ui, &mut railing, none_tip) {
        *on = railing.is_some();
        if let Some(picked) = railing {
            *style = picked;
        }
    }
}
