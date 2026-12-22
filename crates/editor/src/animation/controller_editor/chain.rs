//! The state machine as a chain of clips (Logic, after Paul's feedback):
//! "Start · Hero ▸ ChopTree → when it finishes → GetUp ⟲". A state is a
//! clip that plays; the rule between two clips says when to move on; and
//! what happens after the last clip is one setting (loop back to the
//! start, stay on the last clip, or go back to an earlier one). It's the
//! same file as the rules and the graph, written as ordinary transitions,
//! so nothing about the format changes. States that aren't in the chain
//! fold away under "Other states".

use super::*;
use crate::animation::graph::words;
use crate::theme;
use axcenity_locale::tr;

/// What happens when the chain's last clip ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// Back to the first clip, round and round.
    Loop,
    /// The last clip holds its final frame (or loops, if it's a looping
    /// clip).
    Stay,
    /// Back to this earlier clip of the chain (its state's name).
    Back(String),
}

/// How far apart new states are put in the graph.
const CHAIN_STEP: f32 = 220.0;

impl ControllerDoc {
    /// The states the character plays one after another from Start: each
    /// one's first rule to a state not played yet, in the file's order.
    pub fn chain(&self) -> Vec<usize> {
        let index_of = |name: &str| self.file.states.iter().position(|s| s.name == name);
        let Some(mut at) = index_of(&self.file.default_state) else {
            return Vec::new();
        };
        let mut chain = vec![at];
        loop {
            let name = &self.file.states[at].name;
            let next = self
                .file
                .transitions
                .iter()
                .filter(|t| t.from == *name && !t.generated)
                .filter_map(|t| index_of(&t.to))
                .find(|next| !chain.contains(next));
            match next {
                Some(next) => {
                    chain.push(next);
                    at = next;
                }
                None => return chain,
            }
        }
    }

    /// The rule from chain step `from` to the next step `to`, if any.
    fn chain_rule(&self, from: usize, to: usize) -> Option<usize> {
        let (from, to) = (&self.file.states[from].name, &self.file.states[to].name);
        self.file
            .transitions
            .iter()
            .position(|t| t.from == *from && t.to == *to && !t.generated)
    }

    /// What happens after the chain's last clip: read from its rules back
    /// to a clip earlier in the chain.
    pub fn chain_end(&self) -> End {
        let chain = self.chain();
        let Some(&last) = chain.last() else {
            return End::Stay;
        };
        let last = &self.file.states[last].name;
        let back = self
            .file
            .transitions
            .iter()
            .filter(|t| t.from == *last && !t.generated)
            .find_map(|t| {
                chain
                    .iter()
                    .position(|&step| self.file.states[step].name == t.to)
            });
        match back {
            Some(0) => End::Loop,
            Some(step) => End::Back(self.file.states[chain[step]].name.clone()),
            None => End::Stay,
        }
    }

    /// Sets what happens after the chain's last clip: its rules back into
    /// the chain are replaced by one that waits for the clip to finish.
    pub fn set_chain_end(&mut self, end: End) {
        let chain = self.chain();
        let Some(&last) = chain.last() else {
            return;
        };
        let names: Vec<String> = chain
            .iter()
            .map(|&step| self.file.states[step].name.clone())
            .collect();
        let from = self.file.states[last].name.clone();
        self.file
            .transitions
            .retain(|t| !(t.from == from && !t.generated && names.contains(&t.to)));
        let to = match end {
            End::Stay => return,
            End::Loop => names[0].clone(),
            End::Back(name) => name,
        };
        if let Some(to) = self.file.states.iter().position(|s| s.name == to) {
            let t = self.link(Node::State(last), to);
            self.file.transitions[t].exit_time = Some(1.0);
        }
        self.rules_open = None;
    }

    /// Adds a state playing `clip` after the chain's last clip, moving on
    /// to it when that clip finishes; what happens after the last clip
    /// stays the same. Returns the new state.
    pub fn then_play(&mut self, clip: &str) -> usize {
        let chain = self.chain();
        let end = self.chain_end();
        let at = chain
            .last()
            .map(|&last| self.file.states[last].position)
            .map_or([0.0, 0.0], |[x, y]| [x + CHAIN_STEP, y]);
        // The end rule comes from the new last clip instead.
        self.set_chain_end(End::Stay);
        // A state outside the chain already playing the clip (one per clip
        // was made with the state machine) is used, not copied.
        let plays = |motion: &axcenity_anim::Motion| matches!(motion, axcenity_anim::Motion::Clip(path) if path == clip);
        let existing = (0..self.file.states.len())
            .find(|state| !chain.contains(state) && plays(&self.file.states[*state].motion));
        let added = match existing {
            Some(state) => state,
            None => {
                self.apply(vec![GraphEvent::AddState(at, Some(clip.to_owned()), None)]);
                self.file.states.len() - 1
            }
        };
        if let Some(&last) = chain.last() {
            let t = self.link(Node::State(last), added);
            self.file.transitions[t].exit_time = Some(1.0);
        } else {
            self.file.default_state = self.file.states[added].name.clone();
        }
        self.set_chain_end(end);
        self.chain_step = Some(added);
        added
    }

    /// Picks the state called `name`: its card opens under the chain and
    /// the inspector shows it. Returns false if there's no such state.
    pub fn pick_state(&mut self, name: &str) -> bool {
        let Some(state) = self.file.states.iter().position(|s| s.name == name) else {
            return false;
        };
        self.chain_step = Some(state);
        self.rules_open = None;
        self.selected = Selected::Node(Node::State(state));
        true
    }

    /// The chain from Start, what happens after its last clip, the step or
    /// rule picked in it, and the states that aren't in it folded away.
    /// Returns a state whose Edit clip was pressed.
    pub(super) fn chain_ui(&mut self, ui: &mut egui::Ui, clips: &[String]) -> Option<usize> {
        let palette = theme::palette(ui.ctx());
        let chain = self.chain();
        let playing = self.live().state.map(|(state, _)| state);
        let end = self.chain_end();
        let mut open = None;
        ui.label(
            egui::RichText::new(
                tr("Clips play left to right from Start. Click a clip to change it, or the rule between two clips to say when to move on."),
            )
            .weak(),
        );
        ui.add_space(4.0);
        let machine = self
            .path
            .rsplit('/')
            .next()
            .unwrap_or(&self.path)
            .trim_end_matches(axcenity_anim::STATE_MACHINE_EXTENSION)
            .to_owned();
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(format!("{} Start", icons::FLAG))
                    .color(palette.success)
                    .strong(),
            )
            .on_hover_text(tr("Where the character starts when the game does"));
            ui.strong(&machine);
            for (step, &state) in chain.iter().enumerate() {
                ui.label(icons::CARET_RIGHT);
                let name = &self.file.states[state].name;
                let text = if playing == Some(state) {
                    egui::RichText::new(format!("{} {name}", icons::PLAY_CIRCLE))
                        .color(palette.success)
                } else {
                    egui::RichText::new(format!("{} {name}", icons::FILM_STRIP))
                };
                let picked = self.chain_step == Some(state) && self.rules_open.is_none();
                if ui
                    .selectable_label(picked, text)
                    .on_hover_text(tr("Change what it plays, or its rules"))
                    .clicked()
                {
                    self.chain_step = if picked { None } else { Some(state) };
                    self.rules_open = None;
                    // The inspector shows what's picked here too.
                    self.selected = match self.chain_step {
                        Some(state) => Selected::Node(Node::State(state)),
                        None => Selected::Controller,
                    };
                }
                if let Some(&next) = chain.get(step + 1)
                    && let Some(t) = self.chain_rule(state, next)
                {
                    let when = words::when_words(&self.file.transitions[t]);
                    let open = self.rules_open == Some(t);
                    let text = egui::RichText::new(format!("→ {when}")).small();
                    if ui
                        .selectable_label(open, text)
                        .on_hover_text(tr("When it moves on to the next clip: click to change"))
                        .clicked()
                    {
                        self.rules_open = if open { None } else { Some(t) };
                        self.chain_step = None;
                        self.selected = match self.rules_open {
                            Some(t) => Selected::Transition(t),
                            None => Selected::Controller,
                        };
                    }
                }
            }
            let end_text = match &end {
                End::Loop => format!("{} back to the start", icons::ARROWS_CLOCKWISE),
                End::Stay => format!("{} stays", icons::STOP),
                End::Back(name) => format!("{} back to {name}", icons::ARROW_U_UP_LEFT),
            };
            ui.label(egui::RichText::new(end_text).weak());
            let then = ui.menu_button(format!("{} {}", icons::PLUS, tr("Then play…")), |ui| {
                ui.label(egui::RichText::new(tr("Add a clip after the last one")).weak());
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.then_search)
                        .hint_text(format!("{} Search clips", icons::MAGNIFYING_GLASS))
                        .desired_width(220.0),
                );
                // Enter takes the first match (read before the field keeps
                // the keyboard again below).
                let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
                if !field.has_focus() {
                    field.request_focus();
                }
                let needle = self.then_search.trim().to_lowercase();
                let matches: Vec<&String> = clips
                    .iter()
                    .filter(|path| {
                        needle.is_empty() || files::clip_name(path).to_lowercase().contains(&needle)
                    })
                    .collect();
                let mut take = enter
                    .then(|| matches.first().map(|path| (*path).clone()))
                    .flatten();
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        if matches.is_empty() {
                            ui.weak(tr("No clip matches."));
                        }
                        for path in &matches {
                            if ui
                                .button(files::clip_name(path))
                                .on_hover_text(path.as_str())
                                .clicked()
                            {
                                take = Some((*path).clone());
                            }
                        }
                    });
                if let Some(path) = take {
                    self.then_play(&path);
                    self.then_search.clear();
                    ui.close();
                }
            });
            // Closed, the next time starts with an empty search.
            if then.inner.is_none() {
                self.then_search.clear();
            }
            then.response
                .on_hover_text(tr("Play another clip when the last one finishes"));
        });
        ui.add_space(4.0);
        if !chain.is_empty() {
            ui.label(tr("When the last clip ends:"));
            ui.horizontal(|ui| {
                let shown = match &end {
                    End::Loop => tr("Loop back to the start").to_owned(),
                    End::Stay => tr("Stay on the last clip").to_owned(),
                    End::Back(name) => format!("Go back to {name}"),
                };
                let mut picked = end.clone();
                egui::ComboBox::from_id_salt("chain end")
                    .selected_text(shown)
                    .width(ui.available_width().clamp(80.0, 200.0))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut picked, End::Loop, tr("Loop back to the start"))
                            .on_hover_text(tr(
                                "Play the chain again from the first clip, round and round",
                            ));
                        ui.selectable_value(&mut picked, End::Stay, tr("Stay on the last clip"))
                            .on_hover_text(tr(
                                "Hold the last clip's final frame (a looping clip keeps looping)",
                            ));
                        for &step in chain.iter().skip(1).take(chain.len().saturating_sub(2)) {
                            let name = self.file.states[step].name.clone();
                            ui.selectable_value(
                                &mut picked,
                                End::Back(name.clone()),
                                format!("Go back to {name}"),
                            )
                            .on_hover_text(tr("Play from this clip again, round and round"));
                        }
                    })
                    .response
                    .on_hover_text(tr(
                        "To end on a clip of your choosing, add it with Then play… and pick Stay",
                    ));
                if picked != end {
                    self.set_chain_end(picked);
                }
            });
        }
        ui.add_space(6.0);
        // The picked rule or clip, edited here, one at a time.
        if let Some(t) = self.rules_open
            && t < self.file.transitions.len()
        {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_max_width(420.0);
                ui.vertical(|ui| self.wire_editor_body(ui, t));
            });
        } else if let Some(state) = self.chain_step
            && state < self.file.states.len()
            && self.state_card(ui, state, clips, playing == Some(state))
        {
            open = Some(state);
        }
        ui.add_space(8.0);
        let others: Vec<usize> = (0..self.file.states.len())
            .filter(|state| !chain.contains(state))
            .collect();
        egui::CollapsingHeader::new(format!("Other states ({})", others.len()))
            // Each state machine keeps its own fold; a long list starts
            // folded.
            .id_salt(("chain other states", &self.path))
            .default_open(chain.is_empty() && others.len() <= 8)
            .icon(crate::widgets::chevron)
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(
                        tr("States the chain doesn't reach from Start: a rule from \"From any state\" or a script can still play them."),
                    )
                    .weak(),
                );
                for state in others {
                    if state >= self.file.states.len() {
                        break;
                    }
                    if self.state_card(ui, state, clips, playing == Some(state)) {
                        open = Some(state);
                    }
                    ui.add_space(6.0);
                }
                if !self.file.states.is_empty() {
                    self.any_state_card(ui);
                    ui.add_space(6.0);
                }
                self.add_state_menu(ui, clips);
            });
        open
    }
}
