//! The Body page's Measurements section (Paul, 2026-12-22): the body's
//! height in centimetres and in feet and inches, and its arm, leg, hand
//! and foot lengths in centimetres, read from the body as drawn
//! (`measures.rs`). The height is typed in any unit by clicking it, and a
//! pin keeps it while other sliders change.

use axcenity_anim::{Measures, centimetres, feet_and_inches, parse_length};
use axcenity_locale::{tr, tr_args};
use eframe::egui;

use super::super::CharacterWorkspace;
use super::super::intent::Intent;
use super::row;
use crate::theme::{self, icons};
use crate::widgets;

/// Within this (metres), a limb's two sides read as one length.
const SAME_SIDES: f32 = 0.002;

/// The section, open at first. Nothing is drawn for a body that can't be
/// measured (no humanoid skeleton).
pub(super) fn section(ui: &mut egui::Ui, workspace: &CharacterWorkspace) -> Vec<Intent> {
    let mut intents = Vec::new();
    let Some(measures) = workspace.measures() else {
        return intents;
    };
    let title = tr("Measurements");
    widgets::section(icons::RULER, &title)
        .id_salt("character measurements")
        .default_open(true)
        .show(ui, |ui| {
            intents.extend(height_row(ui, workspace, &measures));
            let limbs = [
                (
                    tr("Arm length"),
                    tr("Shoulder joint to wrist joint, along the arm."),
                    measures.arm_sides,
                ),
                (
                    tr("Leg length"),
                    tr("Hip joint straight down to the floor."),
                    measures.leg_sides,
                ),
                (
                    tr("Hand length"),
                    tr("Wrist joint to the tip of the longest finger."),
                    measures.hand_sides,
                ),
                (
                    tr("Foot length"),
                    tr("Heel to the tip of the longest toe."),
                    measures.foot_sides,
                ),
            ];
            for (label, about, sides) in limbs {
                length_row(ui, &label, &about, sides);
            }
        });
    intents
}

/// The height: its value (click to type one) and the pin that keeps it.
fn height_row(
    ui: &mut egui::Ui,
    workspace: &CharacterWorkspace,
    measures: &Measures,
) -> Option<Intent> {
    let palette = theme::palette(ui.ctx());
    let typing_id = egui::Id::new("character measurements height typing");
    let mut out = None;
    ui.horizontal(|ui| {
        let width = row::label_width(ui.available_width());
        row::label(
            ui,
            &tr("Height"),
            None,
            &tr("From the soles to the top of the head, standing at rest."),
            width,
        );
        let kept = workspace.kept_height().is_some();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let tip = if kept {
                tr("Keeping this height while other sliders change (click to stop)")
            } else {
                tr("Keep this height while other sliders change")
            };
            let icon = if kept {
                icons::PUSH_PIN
            } else {
                icons::PUSH_PIN_SLASH
            };
            if row::pin(ui, icon, &tip, kept).clicked() {
                out = Some(Intent::KeepHeight(!kept));
            }
            let typing: Option<String> = ui.data(|data| data.get_temp(typing_id));
            match typing {
                Some(mut text) => {
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut text)
                            .desired_width(ui.available_width().max(60.0))
                            .hint_text(tr("180 cm, 1.8 m, 5'11\" or 71 in")),
                    );
                    edit.request_focus();
                    let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
                    let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
                    if escape {
                        ui.data_mut(|data| data.remove::<String>(typing_id));
                    } else if enter || edit.lost_focus() {
                        ui.data_mut(|data| data.remove::<String>(typing_id));
                        match parse_length(&text) {
                            Some(metres) => out = Some(Intent::SetHeight(metres)),
                            None if text.trim().is_empty() => {}
                            None => {
                                ui.data_mut(|data| {
                                    data.insert_temp(
                                        typing_id.with("note"),
                                        tr("Not a height: try 180 cm or 5'11\""),
                                    )
                                });
                            }
                        }
                    } else {
                        ui.data_mut(|data| data.insert_temp(typing_id, text));
                    }
                }
                None => {
                    let text = format!(
                        "{}  ·  {}",
                        centimetres(measures.height),
                        feet_and_inches(measures.height)
                    );
                    let value = ui
                        .add(
                            egui::Label::new(egui::RichText::new(text).color(palette.text_strong))
                                .sense(egui::Sense::click()),
                        )
                        .on_hover_text(tr(
                            "Click to type a height: 180 cm, 1.8 m, 5'11\" or 71 in",
                        ));
                    if value.clicked() {
                        ui.data_mut(|data| {
                            data.insert_temp(typing_id, centimetres(measures.height));
                            data.remove::<String>(typing_id.with("note"));
                        });
                    }
                }
            }
        });
    });
    let note: Option<String> = ui.data(|data| data.get_temp(typing_id.with("note")));
    if let Some(note) = note {
        ui.label(egui::RichText::new(note).small().color(palette.text_weak));
    }
    out
}

/// A limb's length in centimetres: one number, or left and right where
/// the two sides differ.
fn length_row(ui: &mut egui::Ui, label: &str, about: &str, sides: [f32; 2]) {
    let palette = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        let width = row::label_width(ui.available_width());
        row::label(ui, label, None, about, width);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // The pin's column, so the values line up with the height's.
            ui.add_space(row::MARK + ui.spacing().item_spacing.x);
            let [left, right] = sides;
            let text = if (left - right).abs() < SAME_SIDES {
                centimetres(0.5 * (left + right))
            } else {
                tr_args(
                    "left {left} · right {right}",
                    &[("left", &centimetres(left)), ("right", &centimetres(right))],
                )
            };
            ui.label(egui::RichText::new(text).color(palette.text_secondary));
        });
    });
}
