//! Play in a window of its own (`play/window.rs`): the Play menu's choice,
//! the game's OS window (an immediate egui viewport that draws the Scene
//! View's viewport, so the game is the same Play session), and what the
//! Scene View shows meanwhile.

use std::time::Instant;

use eframe::egui;
use eframe::egui_wgpu::RenderState;

use axcenity_locale::{tr, tr_args};

use super::EditorApp;
use crate::play::window::{self, GameWindow, PlayWindow, WindowKeys};
use crate::theme::{self, filled_icons, icons};
use crate::viewport::ViewportOutput;
use crate::widgets::{self, Role, Tip};

/// How many players the Play menu offers a button for (the Test tab's box
/// goes up to `play::multi::MAX_CLIENTS`).
const PLAYERS_IN_MENU: usize = 4;

impl EditorApp {
    /// Whether the game is showing in its own window now.
    pub(super) fn game_window_shown(&self) -> bool {
        self.game_window.is_some() && self.playing()
    }

    /// Opens the game's window for a Play that just started, if the Play
    /// menu asks for one. Run (no player), the MCP `game_run` tool and a
    /// game carried over a relaunch stay in the viewport.
    pub(super) fn open_game_window(&mut self) {
        // A game in a VR headset has no window: the Scene View mirrors it.
        self.game_window = (self.playing()
            && !self.running()
            && self.play_window.own_window()
            && !self.in_headset())
        .then(|| GameWindow::new(self.play_window));
    }

    /// The Play menu's pick: remembered for every Play after, and Play
    /// starts in it. During Play the game moves there (Run stays in the
    /// viewport, as its view is the editor's fly camera).
    pub(super) fn play_in(&mut self, mode: PlayWindow) {
        self.play_window = mode;
        if !self.playing() {
            self.play();
        } else if !self.running() {
            self.move_game_to(mode);
        }
    }

    /// Moves the game playing now to `mode`, for this Play only.
    fn move_game_to(&mut self, mode: PlayWindow) {
        if mode == PlayWindow::Headset {
            // It moves once the headset has answered (`headset_play.rs`).
            self.connect_headset();
            return;
        }
        self.cancel_headset();
        self.close_headset();
        if self.game_window.as_ref().map(|window| window.mode) == Some(mode) {
            if let Some(window) = &mut self.game_window {
                window.focus = true;
            }
            return;
        }
        // The cursor is let go in the old window (`hold_cursor`).
        self.game_window = mode.own_window().then(|| GameWindow::new(mode));
        self.game_window_keys = None;
        // The game no longer holds keys from the window it left.
        self.game_keys = crate::play::GameKeys::default();
    }

    /// The Play menu: where Play shows the game. Returns the mode picked.
    pub(super) fn play_window_menu(&mut self, ui: &mut egui::Ui) -> Option<PlayWindow> {
        let palette = theme::palette(ui.ctx());
        let mut picked = None;
        ui.label(
            egui::RichText::new(if self.playing() {
                "Move the game to"
            } else {
                "Play in"
            })
            .size(theme::type_scale::CAPTION)
            .color(palette.text_weak),
        );
        for mode in PlayWindow::ALL {
            let shown = self.shown_play_window();
            if ui
                .add_enabled(
                    mode.offered() && (!self.running() || !self.playing()),
                    egui::Button::selectable(shown == mode, mode.label()),
                )
                .tip(mode.hint())
                .on_disabled_hover_text(if mode.offered() {
                    "Run shows the server in the viewport."
                } else {
                    "VR headsets are played on Windows and Linux for now."
                })
                .clicked()
            {
                picked = Some(mode);
            }
        }
        ui.separator();
        self.play_players_row(ui);
        ui.separator();
        ui.add_enabled(
            !self.playing(),
            egui::Checkbox::new(&mut self.play_game_graphics, "Game's graphics settings"),
        )
        .tip(
            "Play draws with the graphics settings the built game starts with on this \
             computer, so its frame rate is the game's. Off, Play uses the editor's own \
             (Settings > Graphics).",
        )
        .on_disabled_hover_text("Takes effect when Play starts.");
        ui.separator();
        let unavailable = super::files::browser_play_unavailable();
        let building = self.browser_play_building();
        let clicked = ui
            .add_enabled(
                unavailable.is_none() && !building && !self.playing(),
                egui::Button::new(format!("{}  Play in Browser", icons::GLOBE)),
            )
            .tip(
                "Build the game for the web and open it in your browser, served from this \
                 computer only: a quick test of the web version. File > Build Game > Web \
                 makes the folder to upload.",
            )
            .on_disabled_hover_text(match (&unavailable, building) {
                (Some(why), _) => why.clone(),
                (None, true) => {
                    "Building for the browser: the status bar shows how far.".to_owned()
                }
                (None, false) => "Stop Play first.".to_owned(),
            })
            .clicked();
        if clicked {
            self.play_in_browser();
            ui.close();
        }
        picked
    }

    /// How many players Play runs, in the Play menu as in the Test tab:
    /// one button a count, so a game for two is found where Play is.
    pub(super) fn play_players_row(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        ui.label(
            egui::RichText::new(tr("Players"))
                .size(theme::type_scale::CAPTION)
                .color(palette.text_weak),
        );
        let playing = self.playing();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for count in 1..=PLAYERS_IN_MENU {
                let on = self.play_settings.clients == count;
                if ui
                    .add_enabled(!playing, egui::Button::selectable(on, count.to_string()))
                    .tip(if count == 1 {
                        tr("Play as one player.").to_owned()
                    } else {
                        tr_args(
                            "Play as {count} players at once, each in its own view, as players on other computers join.",
                            &[("count", &count)],
                        )
                    })
                    .on_disabled_hover_text(tr("Stop the game to change how many play."))
                    .clicked()
                {
                    self.play_settings.clients = count;
                }
            }
        });
        if self.play_settings.clients > 1 {
            ui.label(
                egui::RichText::new(tr(
                    "In Play, Viewing in the Test tab switches whose view you see and control.",
                ))
                .small()
                .color(palette.text_weak),
            );
        }
    }

    /// What the Scene View shows while the game plays in its own window.
    pub(super) fn game_window_placeholder(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0, palette.panel);
        let mode = self
            .game_window
            .as_ref()
            .map_or(PlayWindow::Windowed, |window| window.mode);
        let sentence = match mode {
            PlayWindow::Fullscreen | PlayWindow::WindowedFullscreen => {
                "Shift+F5 stops it from either window. Properties, the Explorer and the \
                 Console show the game as it plays."
            }
            _ => {
                "Closing that window or Shift+F5 stops it. Properties, the Explorer and the \
                 Console show the game as it plays."
            }
        };
        let mut show = false;
        let mut here = false;
        let mut stop = false;
        ui.add_space((rect.height() * 0.3 - 60.0).max(theme::space::L));
        ui.vertical_centered(|ui| {
            ui.set_max_width(rect.width().min(360.0));
            ui.label(
                egui::RichText::new(mode.icon())
                    .size(theme::type_scale::DISPLAY)
                    .color(palette.success),
            );
            ui.add_space(theme::space::XS);
            ui.label(
                egui::RichText::new(format!("Playing in its own window ({})", mode.label()))
                    .family(theme::medium_family())
                    .size(theme::type_scale::HEADING)
                    .color(palette.text_strong),
            );
            ui.add(egui::Label::new(egui::RichText::new(sentence).color(palette.text_weak)).wrap());
            ui.add_space(theme::space::M);
            ui.horizontal_wrapped(|ui| {
                show = ui
                    .add(widgets::button(
                        Role::Primary,
                        Some(icons::ARROW_SQUARE_OUT),
                        "Show Game",
                        &palette,
                    ))
                    .tip("Bring the game's window to the front.")
                    .clicked();
                here = ui
                    .add(widgets::button(
                        Role::Secondary,
                        Some(icons::CUBE),
                        "Play Here",
                        &palette,
                    ))
                    .tip(
                        "Move the game into this Scene View, for this Play. The Play menu \
                         still opens a window next time.",
                    )
                    .clicked();
                stop = ui
                    .add(widgets::button(
                        Role::Secondary,
                        Some(filled_icons::STOP),
                        "Stop",
                        &palette,
                    ))
                    .tip("Stop the game and go back to editing (Shift+F5).")
                    .clicked();
            });
        });
        if show && let Some(window) = &mut self.game_window {
            window.focus = true;
        }
        if here {
            self.move_game_to(PlayWindow::Viewport);
        }
        if stop {
            self.stop();
        }
    }

    /// Draws the game's own window, if this Play shows in one, and returns
    /// what happened in its viewport, handled as the Scene View's is. The
    /// window goes when Play stops: egui closes a viewport that isn't shown.
    pub(super) fn game_window_frame(
        &mut self,
        ctx: &egui::Context,
        render_state: Option<&RenderState>,
    ) -> Option<ViewportOutput> {
        if !self.playing() {
            self.game_window = None;
            self.game_window_keys = None;
            return None;
        }
        let window = self.game_window.as_mut()?;
        let id = window.viewport_id();
        let now = Instant::now();
        window.shown_at.get_or_insert(now);
        let hint = window.hint_strength(now);
        let mode = window.mode;
        if std::mem::take(&mut window.focus) {
            ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus);
        }
        let name = self
            .project
            .as_ref()
            .map_or("Game", |project| project.name.as_str());
        let title = format!("{name} - Playing - Axcenity");
        // The editor's window on the screen, so the game opens on its monitor.
        let editor = ctx.input(|input| input.viewport().outer_rect);
        let mut builder = window::builder(mode, &title, editor);
        if let Some(icon) = &self.window_icon {
            builder = builder.with_icon(icon.clone());
        }

        let (output, closed, keys) = ctx.show_viewport_immediate(id, builder, |ui, _class| {
            let ctx = ui.ctx().clone();
            ui.painter()
                .rect_filled(ctx.content_rect(), 0, egui::Color32::BLACK);
            self.drawing_game_window = true;
            let output = self.scene_pane(ui, render_state);
            self.drawing_game_window = false;
            if hint > 0.0 {
                paint_stop_hint(&ctx, mode, hint);
                ctx.request_repaint();
            }
            // Play, Pause, Stop and the editor's other keys work from here
            // too, as they do from the editor's panel windows.
            let focused = ctx.input(|input| input.viewport().focused == Some(true));
            if focused {
                self.shortcuts(&ctx);
            }
            // Read after the shortcuts took theirs, as the editor window's are.
            let (mut events, modifiers) =
                ctx.input(|input| (input.events.clone(), input.modifiers));
            let widget_has_keyboard = ctx.egui_wants_keyboard_input();
            // Tab and the arrows move the game UI's focus, as in the viewport.
            let widget_focused = ctx.memory(|memory| memory.focused().is_some());
            self.take_nav_events(widget_focused, &mut events);
            let keys = WindowKeys {
                events,
                modifiers,
                focused,
                widget_has_keyboard,
            };
            let closed = ctx.input(|input| input.viewport().close_requested());
            (output, closed, keys)
        });
        // The tool panel and overlays of the editor window place themselves
        // by the Scene View there, which isn't drawn now.
        self.viewport_rect = None;
        // Kept until the next game frame; a frame drawn twice adds to it.
        match &mut self.game_window_keys {
            Some(waiting) => {
                waiting.events.extend(keys.events);
                waiting.modifiers = keys.modifiers;
                waiting.focused = keys.focused;
                waiting.widget_has_keyboard = keys.widget_has_keyboard;
            }
            None => self.game_window_keys = Some(keys),
        }
        // Closing the game's window stops the game, as closing a player does.
        if closed {
            self.stop();
        }
        Some(output)
    }
}

/// For the first seconds, a pill at the top of the game's window saying how
/// to stop: in fullscreen nothing else on the screen says so.
fn paint_stop_hint(ctx: &egui::Context, mode: PlayWindow, strength: f32) {
    let text = match mode {
        PlayWindow::Windowed | PlayWindow::Viewport | PlayWindow::Headset => {
            "Shift+F5 or closing this window stops the game"
        }
        PlayWindow::Fullscreen | PlayWindow::WindowedFullscreen => "Shift+F5 stops the game",
    };
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("game window stop hint"),
    ));
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        egui::FontId::proportional(theme::type_scale::BODY),
        egui::Color32::WHITE.gamma_multiply(strength),
    );
    let screen = ctx.content_rect();
    let pill = egui::Rect::from_center_size(
        egui::pos2(screen.center().x, screen.top() + 28.0),
        galley.size() + egui::vec2(28.0, 14.0),
    );
    painter.rect_filled(
        pill,
        pill.height() / 2.0,
        egui::Color32::from_black_alpha((170.0 * strength) as u8),
    );
    painter.galley(
        pill.center() - galley.size() / 2.0,
        galley,
        egui::Color32::WHITE,
    );
}

#[cfg(test)]
#[path = "game_window_tests.rs"]
mod tests;
