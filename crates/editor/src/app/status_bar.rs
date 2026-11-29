//! The status bar (design system V22): a strip under the panels with the
//! newest Console message (click opens the Console at it), the error and
//! warning counts, background work (which moves here from the Busy toast)
//! and how many Instances are selected. Settings › Layout & ribbon hides it.

use eframe::egui;

use super::EditorApp;
use crate::output::{OutputKind, OutputLine};
use crate::theme::{self, icons, type_scale};
use crate::toast::Busy;
use crate::widgets;

/// The strip's height, in points.
pub(crate) const HEIGHT: f32 = 22.0;

/// What the strip shows, read from the app each frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Status<'a> {
    /// The newest line in the Console that isn't an echoed command.
    pub last: Option<&'a OutputLine>,
    pub errors: usize,
    pub warnings: usize,
    pub busy: Option<&'a Busy>,
    pub selected: usize,
}

/// What was clicked on the strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct StatusClick {
    /// The message: open the Console at the newest line.
    pub message: bool,
    /// The error count: open the Console at the newest error.
    pub errors: bool,
    /// The warning count: open the Console.
    pub warnings: bool,
}

/// Draws the strip into `ui`, which spans the window's width.
pub(crate) fn draw(ui: &mut egui::Ui, status: &Status) -> StatusClick {
    let mut click = StatusClick::default();
    let palette = theme::palette(ui.ctx());
    let font = egui::FontId::proportional(type_scale::CAPTION);
    ui.spacing_mut().item_spacing.x = theme::space::S;
    ui.horizontal_centered(|ui| {
        ui.add_space(theme::space::S);
        // Right to left: the counts, then work, then the selection; the
        // message takes what's left, on the left.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(theme::space::XS);
            let counts = [
                (status.errors, icons::X_CIRCLE, palette.error, "errors", 0),
                (
                    status.warnings,
                    icons::WARNING,
                    palette.warning,
                    "warnings",
                    1,
                ),
            ];
            for (count, icon, color, what, index) in counts.into_iter().rev() {
                let color = if count == 0 { palette.text_weak } else { color };
                let text = egui::RichText::new(format!("{icon} {count}"))
                    .font(font.clone())
                    .color(color);
                let response = ui
                    .add(egui::Button::new(text).frame(false))
                    .on_hover_text(format!(
                        "{count} {what} in the Console. Click to show them."
                    ));
                widgets::describe(
                    &response,
                    egui::WidgetType::Button,
                    None,
                    format!("{count} {what}"),
                );
                if response.clicked() {
                    if index == 0 {
                        click.errors = true;
                    } else {
                        click.warnings = true;
                    }
                }
            }
            if let Some(busy) = status.busy {
                let bar = egui::ProgressBar::new(busy.fraction.clamp(0.0, 1.0))
                    .desired_width(80.0)
                    .desired_height(6.0)
                    .corner_radius(theme::radius::CONTROL);
                ui.add(bar).on_hover_text(&busy.text);
                let width = (ui.available_width() * 0.4).clamp(60.0, 320.0);
                let galley = widgets::elided(
                    ui,
                    &busy.text,
                    font.clone(),
                    palette.text_secondary,
                    width,
                    1,
                );
                ui.label(galley).on_hover_text(&busy.text);
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
            }
            if status.selected > 0 {
                ui.label(
                    egui::RichText::new(format!("{} selected", status.selected))
                        .font(font.clone())
                        .color(palette.text_secondary),
                );
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let Some(line) = status.last else {
                    return;
                };
                let (icon, color) = match line.kind {
                    OutputKind::Error => (icons::X_CIRCLE, palette.error),
                    OutputKind::Warning => (icons::WARNING, palette.warning),
                    _ => (icons::INFO, palette.text_weak),
                };
                let text = line.text.lines().next().unwrap_or_default();
                let width = ui.available_width().max(0.0);
                let galley =
                    widgets::elided(ui, format!("{icon} {text}"), font.clone(), color, width, 1);
                let response = ui
                    .add(egui::Label::new(galley).sense(egui::Sense::click()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("The newest message in the Console. Click to show it.");
                widgets::describe(&response, egui::WidgetType::Button, None, text);
                click.message = response.clicked();
            });
        });
    });
    click
}

impl EditorApp {
    /// Whether the strip is drawn: with a project open and not turned off.
    pub(super) fn shows_status_bar(&self) -> bool {
        self.appearance.status_bar && self.project.is_some()
    }

    /// Draws the strip under the dock and acts on its clicks.
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let last = self
            .output
            .lines()
            .iter()
            .rev()
            .find(|line| line.kind != OutputKind::Command);
        let status = Status {
            last,
            errors: self.output.count(OutputKind::Error),
            warnings: self.output.count(OutputKind::Warning),
            busy: self.status_busy.as_ref(),
            selected: self.selection.len(),
        };
        let click = draw(ui, &status);
        if click.errors || (click.message && last.is_some_and(|l| l.kind == OutputKind::Error)) {
            self.layout.open(crate::layout::Pane::Console);
            self.output.reveal_last_error();
        } else if click.message || click.warnings {
            self.layout.open(crate::layout::Pane::Console);
        }
    }

    /// Hands this frame's background work to the strip, or to the Busy
    /// toast when the strip isn't shown.
    pub(super) fn place_busy(&mut self, busy: Option<Busy>) {
        if self.shows_status_bar() {
            self.status_busy = busy;
            self.toasts.busy = None;
        } else {
            self.status_busy = None;
            self.toasts.busy = busy;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(kind: OutputKind, text: &str) -> OutputLine {
        OutputLine {
            kind,
            text: text.to_owned(),
            location: None,
            trace: Vec::new(),
            time: 0,
        }
    }

    fn drawn(status: &Status, frames: Vec<Vec<egui::Event>>) -> (StatusClick, Vec<String>) {
        let ctx = theme::test_context();
        ctx.enable_accesskit();
        let mut click = StatusClick::default();
        let mut output = None;
        let frames = std::iter::once(Vec::new())
            .chain(frames)
            .chain(std::iter::once(Vec::new()));
        for events in frames {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 200.0),
                )),
                events,
                ..Default::default()
            };
            output = Some(theme::run(&ctx, input, |ui| {
                egui::Panel::bottom("status")
                    .exact_size(HEIGHT)
                    .show(ui, |ui| {
                        let drawn = draw(ui, status);
                        click.message |= drawn.message;
                        click.errors |= drawn.errors;
                        click.warnings |= drawn.warnings;
                    });
            }));
        }
        let output = output.unwrap();
        // What screen readers get, and every text drawn (plain labels
        // aren't in the AccessKit tree).
        let update = output.platform_output.accesskit_update.unwrap();
        let mut labels: Vec<String> = update
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label().map(str::to_owned))
            .collect();
        for clipped in &output.shapes {
            if let egui::Shape::Text(text) = &clipped.shape {
                labels.push(text.galley.text().to_owned());
            }
        }
        (click, labels)
    }

    #[test]
    fn the_strip_shows_the_newest_message_counts_work_and_selection() {
        let error = line(OutputKind::Error, "Script.lua:3: attempt to call nil");
        let busy = Busy {
            text: "Loading textures 2 of 5".to_owned(),
            fraction: 0.4,
        };
        let status = Status {
            last: Some(&error),
            errors: 2,
            warnings: 1,
            busy: Some(&busy),
            selected: 3,
        };
        let (_, labels) = drawn(&status, Vec::new());
        for wanted in [
            "Script.lua:3: attempt to call nil",
            "2 errors",
            "1 warnings",
            "3 selected",
        ] {
            assert!(
                labels.iter().any(|l| l.contains(wanted)),
                "{wanted}: {labels:?}"
            );
        }
        assert!(
            labels.iter().any(|l| l.contains("Loading textures")),
            "{labels:?}"
        );
    }

    #[test]
    fn clicking_the_message_asks_for_the_console() {
        let info = line(OutputKind::Info, "Saved");
        let status = Status {
            last: Some(&info),
            ..Default::default()
        };
        // The message starts at the left, after the margin.
        let at = egui::pos2(30.0, 200.0 - HEIGHT / 2.0);
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let (click, _) = drawn(
            &status,
            vec![
                vec![egui::Event::PointerMoved(at)],
                vec![press(true)],
                vec![press(false)],
            ],
        );
        assert!(click.message);
        assert!(!click.errors);
    }
}
