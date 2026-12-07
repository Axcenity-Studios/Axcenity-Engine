//! The state machine as rules in words (toolkit Phase 8): the Logic view's
//! **Rules**, beside the graph. Each state is a card: what it plays, and
//! the rules that leave it ("Go to Walk when Speed is more than 0.1").
//! Clicking a rule opens the same editor a wire's label opens in the
//! graph. It's the same file as the graph's, so either view can be used
//! and every change is the same undo step.

use super::*;
use crate::animation::graph::words;
use crate::theme;

/// How far apart new states are put in the graph.
const NEW_STATE_STEP: f32 = 220.0;

impl ControllerDoc {
    /// The rules, filling `ui` but for `reserve` points on its right.
    /// Returns a state whose clip was asked to be opened (its Edit clip
    /// button).
    pub fn rules_ui(&mut self, ui: &mut egui::Ui, clips: &[String], reserve: f32) -> Option<usize> {
        let mut open = None;
        // Room on the right for the live preview's card.
        let width = ui.available_width();
        let width = if width - reserve > 360.0 {
            width - reserve
        } else {
            width
        };
        let size = egui::vec2(width, ui.available_height());
        ui.allocate_ui(size, |ui| self.rules_list(ui, clips, &mut open));
        open
    }

    /// The cards, the Any State card and Add a state, scrolling.
    fn rules_list(&mut self, ui: &mut egui::Ui, clips: &[String], open: &mut Option<usize>) {
        egui::ScrollArea::vertical()
            .id_salt("state machine rules")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Each state plays a clip. Its rules say when to go to another state. The character starts in the one marked Start.",
                    )
                    .weak(),
                );
                ui.add_space(6.0);
                if self.file.states.is_empty() {
                    ui.label("No states yet: add one with a clip to play.");
                }
                let playing = self.live().state.map(|(state, _)| state);
                for index in 0..self.file.states.len() {
                    if index >= self.file.states.len() {
                        break;
                    }
                    if self.state_card(ui, index, clips, playing == Some(index)) {
                        *open = Some(index);
                    }
                    ui.add_space(6.0);
                }
                if !self.file.states.is_empty() {
                    self.any_state_card(ui);
                    ui.add_space(6.0);
                }
                self.add_state_menu(ui, clips);
            });
    }

    /// State `index`'s card: Start, its name, what it plays and its
    /// rules. Returns whether Edit clip was clicked.
    fn state_card(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        clips: &[String],
        playing: bool,
    ) -> bool {
        let palette = theme::palette(ui.ctx());
        let mut edit_clip = false;
        let mut deleted = false;
        let stroke = if playing {
            egui::Stroke::new(1.5_f32, palette.success)
        } else {
            egui::Stroke::new(1.0_f32, palette.border)
        };
        egui::Frame::new()
            .fill(palette.panel)
            .stroke(stroke)
            .corner_radius(theme::radius::CARD)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let name = self.file.states[index].name.clone();
                    if self.file.default_state == name {
                        ui.label(
                            egui::RichText::new(format!("{} Start", icons::FLAG))
                                .color(palette.success)
                                .strong(),
                        )
                        .on_hover_text("The character starts here");
                    } else if ui
                        .small_button(format!("{} Start here", icons::FLAG))
                        .on_hover_text("Make the character start in this state")
                        .clicked()
                    {
                        self.apply(vec![GraphEvent::SetDefault(index)]);
                    }
                    self.state_name(ui, index);
                    ui.label("plays");
                    self.state_motion(ui, index, clips);
                    if playing {
                        ui.label(
                            egui::RichText::new(format!("{} playing", icons::PLAY_CIRCLE))
                                .color(palette.success)
                                .small(),
                        );
                    }
                    if ui
                        .small_button(format!("{} Edit clip", icons::PENCIL_SIMPLE))
                        .on_hover_text("Open the clip this state plays")
                        .clicked()
                    {
                        edit_clip = true;
                    }
                    if ui
                        .small_button(icons::TRASH)
                        .on_hover_text("Delete this state and its rules")
                        .clicked()
                    {
                        deleted = true;
                    }
                });
                if deleted {
                    self.apply(vec![GraphEvent::Delete(Selected::Node(Node::State(index)))]);
                    self.rules_open = None;
                    return;
                }
                let name = self.file.states[index].name.clone();
                self.rules_from(ui, &name);
                self.add_rule_menu(ui, Node::State(index), &name);
            });
        edit_clip
    }

    /// The state's name, or a box to rename it in (double-click the name,
    /// or ✎).
    fn state_name(&mut self, ui: &mut egui::Ui, index: usize) {
        match &mut self.renaming {
            Some((renaming, text)) if *renaming == index => {
                let mut text = std::mem::take(text);
                let response = ui.add(egui::TextEdit::singleline(&mut text).desired_width(120.0));
                response.request_focus();
                let done = response.lost_focus();
                let cancel = ui.input(|input| input.key_pressed(egui::Key::Escape));
                if cancel {
                    self.renaming = None;
                } else if done {
                    match self.rename_state(index, &text) {
                        Ok(()) => self.renaming = None,
                        Err(problem) => {
                            ui.colored_label(ui.visuals().error_fg_color, problem);
                            self.renaming = Some((index, text));
                        }
                    }
                } else {
                    self.renaming = Some((index, text));
                }
            }
            _ => {
                let name = self.file.states[index].name.clone();
                let label = ui
                    .add(
                        egui::Label::new(egui::RichText::new(&name).strong())
                            .sense(egui::Sense::click()),
                    )
                    .on_hover_text("Double-click to rename");
                if label.double_clicked()
                    || ui
                        .small_button(icons::PENCIL_SIMPLE_LINE)
                        .on_hover_text("Rename")
                        .clicked()
                {
                    self.renaming = Some((index, name));
                }
            }
        }
    }

    /// What state `index` plays: a clip picked from `clips`, or what a
    /// blend tree or space blends (edited in the graph's inspector).
    fn state_motion(&mut self, ui: &mut egui::Ui, index: usize, clips: &[String]) {
        let state = &mut self.file.states[index];
        let Motion::Clip(clip) = &mut state.motion else {
            let what = match &state.motion {
                Motion::BlendTree(tree) => format!("a blend tree by {}", tree.parameter),
                Motion::BlendSpace(_) => "a blend space".to_owned(),
                _ => "a motion set".to_owned(),
            };
            ui.label(egui::RichText::new(what).italics())
                .on_hover_text("Edit it in the inspector, or in the Graph view");
            return;
        };
        let shown = if clip.is_empty() {
            "(pick a clip)".to_owned()
        } else {
            files::clip_name(clip).to_owned()
        };
        // A combo box doesn't wrap by itself: start a new row when what's
        // left of this one is too narrow for it.
        let left = |ui: &egui::Ui| ui.max_rect().right() - ui.cursor().min.x;
        if left(ui) < 110.0 {
            ui.end_row();
        }
        let width = (left(ui) - 30.0).clamp(80.0, 150.0);
        egui::ComboBox::from_id_salt(("rules state clip", index))
            .selected_text(format!("{} {shown}", icons::FILM_STRIP))
            .width(width)
            .show_ui(ui, |ui| {
                for path in clips {
                    ui.selectable_value(clip, path.clone(), files::clip_name(path));
                }
            });
    }

    /// The rules leaving the state called `from` (`ANY_STATE` for Any
    /// State): one line each, in words, opening its editor when clicked.
    fn rules_from(&mut self, ui: &mut egui::Ui, from: &str) {
        let rules: Vec<usize> = (0..self.file.transitions.len())
            .filter(|&t| self.file.transitions[t].from == from)
            .collect();
        for t in rules {
            let transition = &self.file.transitions[t];
            let to = transition.to.clone();
            let when = words::when_words(transition);
            let never = words::never(transition);
            let generated = transition.generated;
            ui.horizontal_wrapped(|ui| {
                ui.add_space(12.0);
                let verb = if generated {
                    icons::ARROW_U_UP_LEFT
                } else {
                    icons::ARROW_RIGHT
                };
                ui.label(verb);
                ui.label(if generated { "Back to" } else { "Go to" });
                ui.strong(&to);
                // "when Walk finishes", "always" and "never: say when" read
                // on their own.
                if !when.starts_with("when ") && when != "always" && !never {
                    ui.label("when");
                }
                let text = if never {
                    egui::RichText::new(&when).color(ui.visuals().warn_fg_color)
                } else {
                    egui::RichText::new(&when)
                };
                let open = self.rules_open == Some(t);
                let hover = if generated {
                    "Made by this state's Return setting"
                } else {
                    "Change when it happens"
                };
                if ui
                    .selectable_label(open, text)
                    .on_hover_text(hover)
                    .clicked()
                {
                    self.rules_open = if open { None } else { Some(t) };
                }
            });
            if self.rules_open == Some(t) {
                ui.indent(("rule editor", t), |ui| {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_max_width(320.0);
                        ui.vertical(|ui| self.wire_editor_body(ui, t));
                    });
                });
                if t >= self.file.transitions.len() {
                    self.rules_open = None;
                }
            }
        }
    }

    /// + Add a rule: a menu of the other states to go to.
    fn add_rule_menu(&mut self, ui: &mut egui::Ui, from: Node, name: &str) {
        let targets: Vec<(usize, String)> = self
            .file
            .states
            .iter()
            .enumerate()
            .filter(|(_, state)| state.name != name)
            .map(|(index, state)| (index, state.name.clone()))
            .collect();
        if targets.is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.menu_button(format!("{} Add a rule", icons::PLUS), |ui| {
                ui.label(egui::RichText::new("Go to…").weak());
                for (index, target) in targets {
                    if ui.button(&target).clicked() {
                        let t = self.link(from, index);
                        self.selected = Selected::Transition(t);
                        self.rules_open = Some(t);
                        ui.close();
                    }
                }
            });
        });
    }

    /// Any State's card: rules that can happen from every state.
    fn any_state_card(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        egui::Frame::new()
            .stroke(egui::Stroke::new(1.0_f32, palette.border))
            .corner_radius(theme::radius::CARD)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.strong("From any state");
                ui.label(egui::RichText::new("Rules that can happen whatever is playing").weak());
                self.rules_from(ui, ANY_STATE);
                self.add_rule_menu(ui, Node::Any, ANY_STATE);
            });
    }

    /// + Add a state: a menu of `clips`, and an empty state.
    fn add_state_menu(&mut self, ui: &mut egui::Ui, clips: &[String]) {
        let at = [
            self.file
                .states
                .iter()
                .map(|state| state.position[0])
                .fold(0.0_f32, f32::max)
                + NEW_STATE_STEP,
            0.0,
        ];
        ui.menu_button(format!("{} Add a state", icons::PLUS), |ui| {
            ui.label(egui::RichText::new("Plays…").weak());
            egui::ScrollArea::vertical()
                .max_height(260.0)
                .show(ui, |ui| {
                    for path in clips {
                        if ui.button(files::clip_name(path)).clicked() {
                            self.apply(vec![GraphEvent::AddState(at, Some(path.clone()), None)]);
                            ui.close();
                        }
                    }
                });
            ui.separator();
            if ui.button("Nothing yet").clicked() {
                self.apply(vec![GraphEvent::AddState(at, None, None)]);
                ui.close();
            }
        });
    }
}
