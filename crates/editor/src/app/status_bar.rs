//! The status bar (design system V22): a strip under the panels with the
//! newest Console message (click opens the Console at it), the error and
//! warning counts, background work (which moves here from the Busy toast)
//! and how many Instances are selected. Settings › Layout & ribbon hides it.
//! At its left, one sentence says what to do next with the tool in use
//! (`app/next_step.rs`). At its right end, while a part is dragged or
//! straight after, the Measurements box shows how far it went and takes an
//! exact number (`viewport/exact.rs`).

use eframe::egui;

use super::EditorApp;
use crate::output::{OutputKind, OutputLine};
use crate::theme::{self, icons, type_scale};
use crate::toast::Busy;
use crate::viewport;
use crate::widgets;
use axcenity_locale::tr;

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
    /// The Measurements box, while there's a drag it can show or change.
    pub measure: Option<Measurements>,
    /// What to do next with the tool in use (`app/next_step.rs`).
    pub next: Option<String>,
    /// The Console panel is open, so its chip shows as on.
    pub console_open: bool,
}

/// What the Measurements box shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Measurements {
    /// Distance, Size, Scale or Angle.
    pub name: &'static str,
    /// The amount so far, as shown, or what's typed over the drag.
    pub text: String,
    /// A drag is under way: typing goes to the drag, so the box only shows.
    pub live: bool,
}

/// What was clicked on the strip.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StatusClick {
    /// The message: open the Console at the newest line.
    pub message: bool,
    /// The error count: open the Console at the newest error.
    pub errors: bool,
    /// The warning count: open the Console.
    pub warnings: bool,
    /// A number typed into the Measurements box, with Enter.
    pub measured: Option<String>,
    /// The Console chip: show or hide the Console.
    pub console: bool,
}

/// How much of the strip's free width the next step takes when there's a
/// message beside it.
const NEXT_SHARE: f32 = 0.62;

/// How wide the Measurements box is, in points.
const MEASURE_WIDTH: f32 = 96.0;

/// The Measurements box: its name and the amount, which can be typed over
/// with Enter once the drag is let go. Returns what was typed.
fn measurements(ui: &mut egui::Ui, font: &egui::FontId, measure: &Measurements) -> Option<String> {
    let palette = theme::palette(ui.ctx());
    let edit_id = egui::Id::new("status measurements");
    let focused = ui.memory(|memory| memory.has_focus(edit_id));
    let mut text: String = if focused && !measure.live {
        ui.data(|data| data.get_temp(edit_id)).unwrap_or_default()
    } else {
        measure.text.clone()
    };
    let hint = if measure.live {
        tr("Type a number while dragging for an exact amount, then press Enter or let go.")
    } else {
        tr("Type an exact amount and press Enter to change the last drag.")
    };
    let response = ui
        .add_enabled(
            !measure.live,
            egui::TextEdit::singleline(&mut text)
                .id(edit_id)
                .font(font.clone())
                .desired_width(MEASURE_WIDTH)
                .vertical_align(egui::Align::Center)
                .margin(egui::vec2(4.0, 0.0)),
        )
        .on_hover_text(hint)
        .on_disabled_hover_text(hint);
    widgets::describe(
        &response,
        egui::WidgetType::TextEdit,
        None,
        format!("{} {}", measure.name, measure.text),
    );
    ui.label(
        egui::RichText::new(measure.name)
            .font(font.clone())
            .color(palette.text_secondary),
    );
    let entered = response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(edit_id, text.clone()));
    } else if response.gained_focus() || !focused {
        ui.data_mut(|data| data.remove::<String>(edit_id));
    }
    entered.then_some(text)
}

/// The Console chip at the right end: the Console isn't open when a project
/// opens, and this is where it's found. Returns whether it was clicked.
fn console_chip(ui: &mut egui::Ui, font: &egui::FontId, status: &Status) -> bool {
    let palette = theme::palette(ui.ctx());
    let open = status.console_open;
    // Closed, it takes the colour of what's waiting in it, so a failing
    // script shows even with the Console out of the way.
    let color = if open {
        palette.accent
    } else if status.errors > 0 {
        palette.error
    } else if status.warnings > 0 {
        palette.warning
    } else {
        palette.text_secondary
    };
    let text = egui::RichText::new(format!("{} {}", icons::TERMINAL_WINDOW, tr("Console")))
        .font(font.clone())
        .color(color);
    let hint = if open {
        tr("Hide the Console: script output, errors and commands.")
    } else {
        tr("Show the Console: script output, errors and commands.")
    };
    let response = ui
        .add(egui::Button::new(text).frame(false).selected(open))
        .on_hover_text(hint);
    widgets::describe(&response, egui::WidgetType::Button, None, tr("Console"));
    response.clicked()
}

/// Draws the strip into `ui`, which spans the window's width.
pub(crate) fn draw(ui: &mut egui::Ui, status: &Status) -> StatusClick {
    let mut click = StatusClick::default();
    let palette = theme::palette(ui.ctx());
    let font = egui::FontId::proportional(type_scale::CAPTION);
    ui.spacing_mut().item_spacing.x = theme::space::S;
    // The row is the strip's height, so its text and the Measurements box
    // centre in the strip rather than in a taller control row.
    ui.spacing_mut().interact_size.y = ui.available_height();
    ui.horizontal_centered(|ui| {
        ui.add_space(theme::space::S);
        // Right to left: the Console chip and the error and warning counts
        // beside it, the Measurements box, then work, then the selection;
        // the message takes what's left, on the left.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(theme::space::M);
            click.console = console_chip(ui, &font, status);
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
            if let Some(measure) = &status.measure {
                ui.add_space(theme::space::S);
                click.measured = measurements(ui, &font, measure);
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
                // What to do next comes first: most of the width, and the
                // newest message after it in what's left.
                if let Some(next) = &status.next {
                    let width = if status.last.is_some() {
                        ui.available_width() * NEXT_SHARE
                    } else {
                        ui.available_width()
                    };
                    let galley = widgets::elided(
                        ui,
                        format!("{} {next}", icons::CURSOR_CLICK),
                        font.clone(),
                        palette.text,
                        width.max(0.0),
                        1,
                    );
                    let response = ui.label(galley).on_hover_text(next);
                    widgets::describe(&response, egui::WidgetType::Label, None, next);
                    if status.last.is_some() {
                        ui.separator();
                    }
                }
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
        let measure = self.status_measurements();
        let next = self.next_step(ui.ctx());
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
            measure,
            next,
            console_open: self.layout.is_open(crate::layout::Pane::Console),
        };
        let click = draw(ui, &status);
        let last_kind = last.map(|line| line.kind);
        if let Some(text) = &click.measured {
            self.exact_redo(text);
        }
        if click.console {
            self.layout.toggle(crate::layout::Pane::Console);
        } else if click.errors || (click.message && last_kind == Some(OutputKind::Error)) {
            self.layout.open(crate::layout::Pane::Console);
            self.output.reveal_last_error();
        } else if click.message || click.warnings {
            self.layout.open(crate::layout::Pane::Console);
        }
    }

    /// The Measurements box's reading: the drag under way, or the one let
    /// go last while it can still be changed.
    fn status_measurements(&mut self) -> Option<Measurements> {
        if self
            .viewport
            .measurements()
            .is_some_and(|reading| !reading.live)
            && !self.exact_redo_ready()
        {
            return None;
        }
        let reading = self.viewport.measurements()?;
        let text = match reading.typed {
            Some(typed) => typed.to_owned(),
            None => viewport::exact::amount_text(reading.measure, reading.amount),
        };
        Some(Measurements {
            name: viewport::exact::name(reading.measure),
            text,
            live: reading.live,
        })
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
            repeats: 1,
        }
    }

    /// Where a text is drawn in the status bar, as `drawn` draws it.
    fn text_center(status: &Status, needle: &str) -> egui::Pos2 {
        let ctx = theme::test_context();
        let mut at = None;
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 200.0),
                )),
                ..Default::default()
            };
            let output = theme::run(&ctx, input, |ui| {
                egui::Panel::bottom("status")
                    .exact_size(HEIGHT)
                    .show(ui, |ui| {
                        draw(ui, status);
                    });
            });
            for clipped in &output.shapes {
                if let egui::Shape::Text(text) = &clipped.shape
                    && text.galley.text().contains(needle)
                {
                    at = Some(text.visual_bounding_rect().center());
                }
            }
        }
        at.unwrap_or_else(|| panic!("{needle} is drawn"))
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
                        click.console |= drawn.console;
                        if drawn.measured.is_some() {
                            click.measured = drawn.measured;
                        }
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
            measure: None,
            next: None,
            console_open: false,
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

    /// The Console isn't open when a project opens: the chip at the right
    /// end is where it's found.
    #[test]
    fn the_console_chip_shows_and_hides_the_console() {
        let status = Status::default();
        let (_, labels) = drawn(&status, Vec::new());
        assert!(labels.iter().any(|l| l.contains("Console")), "{labels:?}");
        let at = text_center(&status, "Console");
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let (click, _) = drawn(
            &status,
            vec![
                vec![egui::Event::PointerMoved(at)],
                vec![press(true)],
                vec![press(false)],
            ],
        );
        assert!(click.console, "the chip asks for the Console");
        assert!(!click.message && !click.errors && !click.warnings);
    }

    /// Closed, the chip takes the colour of the errors waiting in the
    /// Console; open, the accent.
    #[test]
    fn the_console_chip_is_red_while_errors_wait_in_it() {
        let ctx = theme::test_context();
        let palette = theme::palette(&ctx);
        let chip_color = |status: &Status| {
            let mut color = None;
            for _ in 0..2 {
                let output = theme::run(&ctx, Default::default(), |ui| {
                    egui::Panel::bottom("status")
                        .exact_size(HEIGHT)
                        .show(ui, |ui| {
                            draw(ui, status);
                        });
                });
                for clipped in &output.shapes {
                    if let egui::Shape::Text(text) = &clipped.shape
                        && text.galley.text().contains("Console")
                    {
                        color = text.galley.job.sections.first().map(|s| s.format.color);
                    }
                }
            }
            color.expect("the chip is drawn")
        };
        let errors = Status {
            errors: 2,
            ..Default::default()
        };
        assert_eq!(chip_color(&errors), palette.error);
        let warnings = Status {
            warnings: 1,
            ..Default::default()
        };
        assert_eq!(chip_color(&warnings), palette.warning);
        let open = Status {
            errors: 2,
            console_open: true,
            ..Default::default()
        };
        assert_eq!(chip_color(&open), palette.accent);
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

    #[test]
    fn the_measurements_box_shows_the_drag_then_takes_a_typed_amount() {
        let mut measure = Measurements {
            name: "Distance",
            text: "2.5m".to_owned(),
            live: true,
        };
        let live = Status {
            selected: 1,
            measure: Some(measure.clone()),
            ..Default::default()
        };
        let (click, labels) = drawn(&live, Vec::new());
        assert!(labels.iter().any(|l| l == "Distance"), "{labels:?}");
        assert!(labels.iter().any(|l| l.contains("2.5m")), "{labels:?}");
        assert_eq!(click.measured, None);

        // Let go: click the box, type over it and press Enter.
        measure.live = false;
        let after = Status {
            selected: 1,
            measure: Some(measure),
            ..Default::default()
        };
        let at = text_center(&after, "2.5m");
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let key = |key, modifiers| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        let (click, _) = drawn(
            &after,
            vec![
                vec![egui::Event::PointerMoved(at)],
                vec![press(true)],
                vec![press(false)],
                vec![key(egui::Key::A, egui::Modifiers::COMMAND)],
                vec![egui::Event::Text("3ft".to_owned())],
                vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
            ],
        );
        assert_eq!(click.measured.as_deref(), Some("3ft"));
    }

    /// With `AXCENITY_SNAPSHOTS`, saves `exact-numbers.png`: the number
    /// typed by the cursor over a drag, and the status bar's Measurements
    /// box at the bottom right.
    #[test]
    fn the_typed_number_shows_by_the_cursor_and_in_the_box() {
        let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
            return;
        };
        let status = Status {
            selected: 1,
            measure: Some(Measurements {
                name: "Distance",
                text: "2.5m".to_owned(),
                live: true,
            }),
            ..Default::default()
        };
        let path = std::path::PathBuf::from(folder).join("exact-numbers.png");
        crate::snapshot::snapshot(&path, egui::vec2(900.0, 220.0), vec![Vec::new(); 3], |ui| {
            egui::Panel::bottom("status")
                .exact_size(HEIGHT)
                .show(ui, |ui| {
                    draw(ui, &status);
                });
            egui::CentralPanel::default().show(ui, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter();
                painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(52, 58, 66));
                let cursor = egui::pos2(560.0, 90.0);
                painter.line_segment(
                    [egui::pos2(380.0, 96.0), cursor],
                    egui::Stroke::new(2.0, theme::overlay::MEASURE),
                );
                painter.circle_filled(cursor, 3.0, egui::Color32::WHITE);
                crate::viewport::exact::paint_label(
                    painter,
                    rect,
                    cursor,
                    crate::gizmo::Measure::Distance,
                    "2.5",
                );
            });
        });
    }

    #[test]
    fn the_next_step_comes_first_and_the_message_after_it() {
        let saved = line(OutputKind::Info, "Saved");
        let status = Status {
            last: Some(&saved),
            selected: 1,
            next: Some("Click a part to move it.".to_owned()),
            ..Default::default()
        };
        let (_, labels) = drawn(&status, Vec::new());
        let at = |wanted: &str| {
            labels
                .iter()
                .position(|l| l.contains(wanted))
                .unwrap_or_else(|| panic!("{wanted}: {labels:?}"))
        };
        at("Click a part to move it.");
        at("Saved");
    }

    /// With `AXCENITY_SNAPSHOTS`, saves `next-step-select.png` (the Select
    /// tool with a message beside it) and `next-step-dragging.png` (a Move
    /// drag, with the Measurements box).
    #[test]
    fn pictures_of_the_next_step() {
        let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
            return;
        };
        let folder = std::path::PathBuf::from(folder);
        let saved = line(OutputKind::Info, "Saved Touched");
        let select = Status {
            last: Some(&saved),
            next: Some(
                "Click something to select it. Shift or Ctrl+click adds more, \
                 Ctrl+Alt+drag selects in a box."
                    .to_owned(),
            ),
            ..Default::default()
        };
        let dragging = Status {
            selected: 1,
            next: Some(
                "Drag an arrow to move it along, or the part itself. \
                 Type a distance while dragging for an exact one."
                    .to_owned(),
            ),
            measure: Some(Measurements {
                name: "Distance",
                text: "1.25m".to_owned(),
                live: true,
            }),
            ..Default::default()
        };
        for (name, status) in [("select", &select), ("dragging", &dragging)] {
            let path = folder.join(format!("next-step-{name}.png"));
            crate::snapshot::snapshot(&path, egui::vec2(1100.0, 60.0), vec![Vec::new(); 3], |ui| {
                egui::Panel::bottom("status")
                    .exact_size(HEIGHT)
                    .show(ui, |ui| {
                        draw(ui, status);
                    });
            });
        }
    }
}
