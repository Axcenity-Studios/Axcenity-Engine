//! The Expressions page's "Speak a line" section (`speech.rs`): a line to
//! type, Speak and Stop, the pace, and a recording to time the line to.

use axcenity_locale::{tr, tr_args};
use eframe::egui;

use super::super::CharacterWorkspace;
use super::super::intent::Intent;
use super::super::speech::{Pace, SAMPLE_LINE};
use crate::theme::{self, icons};
use crate::widgets::{self, Role};

/// Draws the section.
pub(super) fn section(ui: &mut egui::Ui, workspace: &CharacterWorkspace) -> Vec<Intent> {
    let palette = theme::palette(ui.ctx());
    let mut intents = Vec::new();
    widgets::section_label(ui, tr("Speak a line"));
    let id = egui::Id::new("character studio speech line");
    let mut text: String = ui
        .data(|data| data.get_temp(id))
        .unwrap_or_else(|| SAMPLE_LINE.to_owned());
    let edit = ui.add(
        egui::TextEdit::multiline(&mut text)
            .desired_rows(2)
            .desired_width(ui.available_width())
            .hint_text(tr("A line for the character to say")),
    );
    if edit.changed() {
        ui.data_mut(|data| data.insert_temp(id, text.clone()));
    }
    ui.label(
        egui::RichText::new(tr(
            "Put a word in *stars* to stress it. The expression picked below is the mood it's said in.",
        ))
        .small()
        .color(palette.text_weak),
    );
    ui.horizontal_wrapped(|ui| {
        let speaking = workspace.speaking();
        let has_line = !text.trim().is_empty() || workspace.speech.recording.is_some();
        if speaking {
            if ui
                .add(widgets::button(Role::Secondary, Some(icons::STOP), tr("Stop"), &palette))
                .on_hover_text(tr("Stop the line"))
                .clicked()
            {
                intents.push(Intent::StopSpeaking);
            }
        } else if ui
            .add_enabled(
                has_line,
                widgets::button(Role::Primary, Some(icons::PLAY), tr("Speak"), &palette),
            )
            .on_hover_text(tr(
                "The face says the line: its mouth follows the sounds, with the stressed words and the pauses",
            ))
            .clicked()
        {
            intents.push(Intent::Speak(text.clone()));
        }
        let mut pace = workspace.speech.pace;
        if widgets::segmented(
            ui,
            &mut pace,
            &[
                (Pace::Slow, None, tr("Slow")),
                (Pace::Normal, None, tr("Normal")),
                (Pace::Fast, None, tr("Fast")),
            ],
        ) {
            intents.push(Intent::SpeechPace(pace));
        }
    });
    ui.horizontal_wrapped(|ui| match &workspace.speech.recording {
        Some(recording) => {
            ui.label(theme::with_icon(
                icons::FILE_AUDIO,
                &format!("{} ({:.1} s)", recording.name, recording.seconds()),
            ));
            if widgets::icon_button(ui, icons::X, tr("Say lines without the recording"), false)
                .clicked()
            {
                intents.push(Intent::SetRecording(None));
            }
        }
        None => {
            if ui
                .add(widgets::button(
                    Role::Secondary,
                    Some(icons::FILE_AUDIO),
                    tr("Time to a recording…"),
                    &palette,
                ))
                .on_hover_text(tr(
                    "Pick a recording of the line: the mouth keeps time with it and it plays",
                ))
                .clicked()
            {
                intents.push(Intent::PickRecording);
            }
        }
    });
    let note = match (&workspace.speech.said, &workspace.speech.recording) {
        (Some(said), _) => {
            let seconds = format!("{:.1}", said.seconds);
            if said.stressed.is_empty() {
                tr_args(
                    "{seconds} s long, no word stressed.",
                    &[("seconds", &seconds)],
                )
            } else {
                tr_args(
                    "{seconds} s long, stressing {words}.",
                    &[("seconds", &seconds), ("words", &said.stressed.join(", "))],
                )
            }
        }
        (None, None) => {
            tr("No voice is built in yet: without a recording the face mouths the line silently.")
                .to_owned()
        }
        (None, Some(_)) => tr("Speak times the line to the recording and plays it.").to_owned(),
    };
    ui.label(egui::RichText::new(note).small().color(palette.text_weak));
    intents
}
