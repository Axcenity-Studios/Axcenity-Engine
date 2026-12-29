//! View › Layout (design system V17): switch to a preset or a saved
//! layout, save the current one by name, delete saved ones. The layouts
//! themselves are in `layout/presets.rs`.

use super::*;
use crate::dialog::{self, Button, Enter, Kind, Tone};
use crate::layout::{Preset, SavedLayouts};
use axcenity_locale::tr;

/// The name being typed in Save Current Layout…, and why the last one was
/// refused.
#[derive(Default)]
pub(super) struct LayoutName {
    pub text: String,
    pub problem: Option<&'static str>,
}

/// Storage key: "answered" once the simple layout's offer was taken or
/// turned down.
pub(super) const SIMPLE_LAYOUT_KEY: &str = "simple layout offer";

/// The saved layout an editor's own layout is kept as when it takes the
/// simple one, to switch back to in View › Layout.
const PREVIOUS_LAYOUT: &str = axcenity_locale::tr_key("My previous layout");

impl EditorApp {
    /// Offers the simple starting layout (2026-12-29) once, in the
    /// bottom-right corner, to an editor whose saved layout is another:
    /// nobody's layout changes without asking.
    pub(super) fn offer_simple_layout(&mut self) {
        if self.simple_layout_answered
            || self.layout.is_preset(Preset::Default)
            || self.toasts.offer.is_some()
        {
            return;
        }
        self.toasts.offer = Some(crate::toast::Offer {
            action: crate::toast::OfferAction::SimpleLayout,
            text: tr(
                "The editor has a simpler layout: the Scene View, the Explorer and \
                 Properties.",
            )
            .to_owned(),
            button: tr("Try the simpler layout").to_owned(),
            decline: Some(tr("Keep mine").to_owned()),
        });
    }

    /// Takes the simple layout (keeping the old one as a saved layout to
    /// switch back to) or keeps this one; either way it isn't offered again.
    pub(super) fn answer_simple_layout(&mut self, take: bool) {
        self.toasts.offer = None;
        self.simple_layout_answered = true;
        if take {
            if !self.layout.is_preset(Preset::Default) {
                let _ = self.saved_layouts.save(tr(PREVIOUS_LAYOUT), &self.layout);
            }
            self.layout.use_preset(Preset::Default);
            self.toasts.success(tr(
                "Switched to the simpler layout. Your old one is in View › Layout › My previous \
                 layout.",
            ));
        } else {
            self.toasts.success(tr(
                "Kept your layout. The simpler one is in View › Layout › Simple.",
            ));
        }
    }

    /// The Layout submenu: Default and the presets, then the saved ones
    /// (each with ×), then Save Current Layout….
    pub(super) fn layout_menu(&mut self, ui: &mut egui::Ui) {
        for preset in Preset::ALL {
            let choice = widgets::menu_choice(
                self.layout.is_preset(preset),
                theme::with_icon(preset.icon(), preset.label()),
            );
            if ui.add(choice).on_hover_text(preset.about()).clicked() {
                self.layout.use_preset(preset);
                ui.close();
            }
        }
        if !self.saved_layouts.0.is_empty() {
            ui.separator();
        }
        let mut delete = None;
        for (name, text) in &self.saved_layouts.0 {
            ui.horizontal(|ui| {
                let choice = widgets::menu_choice(
                    self.layout.is_saved(text),
                    theme::with_icon(icons::BOOKMARK_SIMPLE, name),
                );
                if ui
                    .add(choice)
                    .on_hover_text("Switch to this saved layout.")
                    .clicked()
                {
                    self.pending_layout = Some(name.clone());
                    ui.close();
                }
                if widgets::icon_button(ui, icons::X, "Delete this saved layout", false).clicked() {
                    delete = Some(name.clone());
                }
            });
        }
        if let Some(name) = delete {
            self.saved_layouts.delete(&name);
        }
        if let Some(name) = self.pending_layout.take() {
            self.use_saved_layout(&name);
        }
        ui.separator();
        if ui
            .button(theme::with_icon(icons::FLOPPY_DISK, "Save Current Layout…"))
            .on_hover_text("Keep where the panels are now, by name, to switch back to later.")
            .clicked()
        {
            self.layout_name = Some(LayoutName::default());
            ui.close();
        }
    }

    pub(super) fn use_saved_layout(&mut self, name: &str) {
        if let Some(text) = self.saved_layouts.get(name) {
            let text = text.to_owned();
            self.layout.use_saved(&text);
        }
    }

    /// Saves the current layout as `name`, or says why it can't.
    pub(super) fn save_layout(&mut self, name: &str) -> Result<(), &'static str> {
        self.saved_layouts.save(name, &self.layout)
    }

    /// The Save Current Layout… box, while it's open.
    pub(super) fn save_layout_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut name) = self.layout_name.take() else {
            return;
        };
        let mut close = false;
        let mut save = false;
        let ((), dismissed) = dialog::modal(ctx, "save layout", dialog::WIDTH, |ui| {
            let palette = theme::palette(ui.ctx());
            dialog::header(
                ui,
                icons::FLOPPY_DISK,
                Tone::Question,
                "Save Current Layout",
                Some("It's listed in View › Layout. Saving with a name already there replaces it."),
            );
            let field = ui.add(dialog::text_field(&mut name.text).hint_text("Name"));
            if name.text.is_empty() && !field.has_focus() {
                field.request_focus();
            }
            if let Some(problem) = name.problem {
                ui.colored_label(palette.error, problem);
            }
            match dialog::buttons(
                ui,
                &[
                    Button::cancel(),
                    Button::new(icons::FLOPPY_DISK, "Save", Kind::Main),
                ],
                Enter::FromField,
            ) {
                Some(1) => save = true,
                Some(_) => close = true,
                None => {}
            }
        });
        if save {
            match self.save_layout(&name.text) {
                Ok(()) => close = true,
                Err(problem) => name.problem = Some(problem),
            }
        }
        if !close && !dismissed {
            self.layout_name = Some(name);
        }
    }
}

/// Where saved layouts are kept in eframe's storage.
pub(super) const SAVED_LAYOUTS_KEY: &str = "saved layouts";

pub(super) fn load_saved_layouts(storage: &dyn eframe::Storage) -> SavedLayouts {
    storage
        .get_string(SAVED_LAYOUTS_KEY)
        .map(|text| SavedLayouts::from_text(&text))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toast::{Clicks, OfferAction};

    fn offered(app: &EditorApp) -> Option<OfferAction> {
        app.toasts.offer.as_ref().map(|offer| offer.action)
    }

    /// An editor with a layout of its own is offered the simple one once;
    /// taking it keeps the old one as a saved layout.
    #[test]
    fn the_simple_layout_is_offered_once_and_the_old_one_is_kept() {
        let mut app = EditorApp::new(None);
        app.layout = crate::layout::Layout::busy();
        app.offer_simple_layout();
        assert_eq!(offered(&app), Some(OfferAction::SimpleLayout));
        app.follow_offer(Clicks {
            accepted: true,
            ..Default::default()
        });
        assert!(app.layout.is_preset(Preset::Default));
        assert!(!app.layout.is_open(crate::layout::Pane::Console));
        let previous = app.saved_layouts.get(PREVIOUS_LAYOUT).expect("kept");
        assert!(crate::layout::Layout::from_text(previous).is_open(crate::layout::Pane::Console));
        assert_eq!(offered(&app), None);
        // Answered: never again, even with another layout.
        app.layout = crate::layout::Layout::busy();
        app.offer_simple_layout();
        assert_eq!(offered(&app), None);
    }

    /// Keep mine keeps the layout, and an editor already on the simple
    /// layout is never asked.
    #[test]
    fn keep_mine_keeps_the_layout() {
        let mut app = EditorApp::new(None);
        app.offer_simple_layout();
        assert_eq!(offered(&app), None, "already simple");
        app.layout = crate::layout::Layout::busy();
        app.offer_simple_layout();
        app.follow_offer(Clicks {
            dismissed: true,
            ..Default::default()
        });
        assert!(app.layout.is_open(crate::layout::Pane::Console));
        assert!(app.simple_layout_answered);
        assert_eq!(offered(&app), None);
    }
}
