//! The Expressions page's "Speak a line" section (`speech.rs`): a line to
//! type, the character's voice (with the voice add-on), Speak and Stop,
//! New take and Save line; without a voice, the pace and a recording to
//! time the line to.

use axcenity_locale::{tr, tr_args};
use eframe::egui;

use super::super::CharacterWorkspace;
use super::super::intent::Intent;
use super::super::speech::{Pace, SAMPLE_LINE};
use crate::theme::{self, icons};
use crate::voices;
use crate::widgets::{self, Role};
use axcenity_avatar::Voice;
use axcenity_voice::Model;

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
            "Put a word in *stars* to stress it. The expression picked below is the mood it's said in; with Neutral, the face follows what the line says.",
        ))
        .small()
        .color(palette.text_weak),
    );
    voice_picker(ui, workspace, &mut intents);
    let voiced = workspace.voice_choice().is_some();
    let making = workspace.speech.making.as_ref();
    ui.horizontal_wrapped(|ui| {
        let speaking = workspace.speaking() || making.is_some();
        let has_line = !text.trim().is_empty()
            || (!voiced && workspace.speech.recording.is_some());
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
        if voiced {
            if workspace.speech.voiced().is_some() && making.is_none() {
                if ui
                    .add(widgets::button(
                        Role::Secondary,
                        Some(icons::SHUFFLE),
                        tr("New take"),
                        &palette,
                    ))
                    .on_hover_text(tr("Have the voice say the line again, another way"))
                    .clicked()
                {
                    intents.push(Intent::NewTake(text.clone()));
                }
                if ui
                    .add(widgets::button(
                        Role::Secondary,
                        Some(icons::FLOPPY_DISK),
                        tr("Save line…"),
                        &palette,
                    ))
                    .on_hover_text(tr(
                        "Save the line as a sound with its lip sync, for a game to play with \
                         Face:PlayLipSync",
                    ))
                    .clicked()
                {
                    intents.push(Intent::SaveVoiceLine);
                }
            }
            return;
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
    if let Some(making) = making {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(tr_args(
                "The voice is saying the line… {seconds} s",
                &[("seconds", &making.started.elapsed().as_secs().to_string())],
            ));
        });
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(250));
    }
    kept_lines(ui, workspace, &mut intents);
    if !voiced {
        recording_row(ui, workspace, &mut intents);
    }
    let note = match (&workspace.speech.said, &workspace.speech.recording) {
        _ if making.is_some() => None,
        (Some(said), _) => {
            let seconds = format!("{:.1}", said.seconds);
            Some(if said.stressed.is_empty() {
                tr_args(
                    "{seconds} s long, no word stressed.",
                    &[("seconds", &seconds)],
                )
            } else {
                tr_args(
                    "{seconds} s long, stressing {words}.",
                    &[("seconds", &seconds), ("words", &said.stressed.join(", "))],
                )
            })
        }
        _ if voiced => Some(
            tr("Speak has the voice say the line (the first one takes a while), then the face says it with the voice.")
                .to_owned(),
        ),
        (None, None) => Some(
            tr("Without a voice or a recording, the face mouths the line silently.").to_owned(),
        ),
        (None, Some(_)) => {
            Some(tr("Speak times the line to the recording and plays it.").to_owned())
        }
    };
    if let Some(note) = note {
        ui.label(egui::RichText::new(note).small().color(palette.text_weak));
    }
    if let Some(said) = &workspace.speech.said
        && !said.moods.is_empty()
        && making.is_none()
    {
        ui.label(
            egui::RichText::new(tr_args(
                "The face follows the words: {moods}.",
                &[("moods", &said.moods.join(" → "))],
            ))
            .small()
            .color(palette.text_weak),
        );
    }
    intents
}

/// The lines the voice made while the character is open, newest first:
/// one picked plays again (and is the one Save line writes).
fn kept_lines(ui: &mut egui::Ui, workspace: &CharacterWorkspace, intents: &mut Vec<Intent>) {
    let lines = &workspace.speech.lines;
    if lines.is_empty() {
        return;
    }
    let palette = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(tr(
            "Lines the voice made, kept while this character is open: pick one to play it again.",
        ))
        .small()
        .color(palette.text_weak),
    );
    for (index, voiced) in lines.iter().enumerate() {
        let words: Vec<&str> = voiced.line.text.split_whitespace().collect();
        let mut said = words.iter().take(6).copied().collect::<Vec<_>>().join(" ");
        if words.len() > 6 {
            said.push('…');
        }
        let mood = if voiced.line.mood.is_empty() {
            "Neutral".to_owned()
        } else {
            voiced.line.mood.clone()
        };
        let voice = match voiced.line.voice.model {
            Model::Described => tr("described voice").to_owned(),
            _ => voiced.line.voice.voice.replace('_', " "),
        };
        let text = format!(
            "{}. “{said}” · {mood} · {voice} · {:.1} s",
            voiced.number, voiced.seconds
        );
        let current = index == workspace.speech.current;
        if ui
            .selectable_label(current, theme::with_icon(icons::PLAY, &text))
            .on_hover_text(tr("Play this line again, in the expression it was said in"))
            .clicked()
        {
            intents.push(Intent::PlayLine(index));
        }
    }
}

/// The character's voice: none, or one of the installed models' voices.
fn voice_picker(ui: &mut egui::Ui, workspace: &CharacterWorkspace, intents: &mut Vec<Intent>) {
    let palette = theme::palette(ui.ctx());
    let installed = &workspace.speech.installed;
    let current = workspace.description().voice.clone();
    let current_model = current
        .as_ref()
        .and_then(|voice| Model::from_id(&voice.model));
    // A new voice starts as a woman's or a man's, to match the body.
    let library = workspace.library();
    let feminine = library
        .base(&workspace.description().base)
        .and_then(|base| super::super::browser::feminine_body(workspace.description(), base));
    if installed.is_empty() && current.is_none() {
        ui.label(
            egui::RichText::new(tr(
                "To hear the line, install a voice in Settings ▸ Voices.",
            ))
            .small()
            .color(palette.text_weak),
        );
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Voice"));
        let shown = match current_model {
            Some(model) => voices::name(model),
            None => tr("None (mouth only)"),
        };
        egui::ComboBox::from_id_salt("character studio voice model")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(current.is_none(), tr("None (mouth only)"))
                    .clicked()
                {
                    intents.push(Intent::SetVoice(None));
                }
                for &model in installed {
                    if ui
                        .selectable_label(current_model == Some(model), voices::name(model))
                        .clicked()
                        && current_model != Some(model)
                    {
                        intents.push(Intent::SetVoice(Some(Voice {
                            model: model.id().to_owned(),
                            voice: voices::first_voice(model, feminine),
                        })));
                    }
                }
            });
        let (Some(model), Some(voice)) = (current_model, &current) else {
            return;
        };
        let presets = voices::presets(model);
        if presets.is_empty() {
            return;
        }
        egui::ComboBox::from_id_salt("character studio voice preset")
            .selected_text(voice.voice.replace('_', " "))
            .show_ui(ui, |ui| {
                for preset in presets {
                    if ui
                        .selectable_label(
                            voice.voice == preset.name,
                            format!("{} · {}", preset.name.replace('_', " "), preset.about),
                        )
                        .clicked()
                        && voice.voice != preset.name
                    {
                        intents.push(Intent::SetVoice(Some(Voice {
                            model: voice.model.clone(),
                            voice: preset.name.to_owned(),
                        })));
                    }
                }
            });
    });
    let Some(voice) = &current else {
        return;
    };
    match current_model {
        Some(model) if !installed.contains(&model) => {
            ui.colored_label(
                palette.warning,
                tr_args(
                    "This character's voice, {voice}, isn't installed on this computer: install it in Settings ▸ Voices.",
                    &[("voice", &voices::name(model))],
                ),
            );
        }
        None => {
            ui.colored_label(
                palette.warning,
                tr_args(
                    "This character's voice ({voice}) is one this editor doesn't know.",
                    &[("voice", &voice.model)],
                ),
            );
        }
        Some(Model::Described) => {
            // Typed into a box of its own and kept when it's left, so the
            // file (and undo) gets the description once, not each letter.
            let id = egui::Id::new("character studio voice description");
            let mut typed: String = ui
                .data(|data| data.get_temp(id))
                .unwrap_or_else(|| voice.voice.clone());
            let edit = ui.add(
                egui::TextEdit::multiline(&mut typed)
                    .desired_rows(2)
                    .desired_width(ui.available_width())
                    .hint_text(tr("What the voice sounds like: age, accent, pitch, tone")),
            );
            if edit.changed() {
                ui.data_mut(|data| data.insert_temp(id, typed.clone()));
            }
            if edit.lost_focus() {
                ui.data_mut(|data| data.remove::<String>(id));
                if typed.trim() != voice.voice && !typed.trim().is_empty() {
                    intents.push(Intent::SetVoice(Some(Voice {
                        model: voice.model.clone(),
                        voice: typed.trim().to_owned(),
                    })));
                }
            }
            ui.label(
                egui::RichText::new(tr(
                    "Describe a made-up voice, never a real person's. The expression picked below is the mood it speaks in.",
                ))
                .small()
                .color(palette.text_weak),
            );
        }
        Some(_) => {}
    }
}

/// A recording to time the line to (without a voice).
fn recording_row(ui: &mut egui::Ui, workspace: &CharacterWorkspace, intents: &mut Vec<Intent>) {
    let palette = theme::palette(ui.ctx());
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
}
