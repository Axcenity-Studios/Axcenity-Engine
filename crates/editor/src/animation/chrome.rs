use super::*;
use axcenity_locale::tr;

/// What draws the Sequencer inside the Animation workspace, when it's
/// shown there.
pub type SequencerUi<'a> = dyn FnMut(&mut egui::Ui, &World) + 'a;

/// What draws the Rig view: the Model Studio on the model whose path it's
/// given (a `MeshId`), in its armature modes.
pub type RigUi<'a> = dyn FnMut(&mut egui::Ui, &str) + 'a;

impl AnimationStudio {
    /// Whether the Animation tab takes K, Delete and Ctrl+C/X/V this frame:
    /// a property clip is shown and the mouse is over it, as drawn last
    /// pass. The app leaves those keys alone then.
    pub fn wants_keys(&self, ctx: &egui::Context) -> bool {
        let Some((rect, pass)) = self.clip.drawn else {
            return false;
        };
        let keyed = match &self.clip.doc {
            Some(Clip::Property(_)) => true,
            Some(Clip::Take(_)) => self.clip.bones.selected.is_some(),
            None => false,
        };
        self.view == View::Clip
            && keyed
            && ctx.cumulative_pass_nr() <= pass + 1
            && ctx
                .input(|input| input.pointer.latest_pos())
                .is_some_and(|pointer| rect.contains(pointer))
            && !ctx.egui_wants_keyboard_input()
    }

    /// Whether Delete is the outline's this frame: the mouse is over it, as
    /// drawn last pass, and nothing is being typed. The Explorer's Delete
    /// then leaves the selection alone.
    pub fn outline_has_pointer(&self, ctx: &egui::Context) -> bool {
        let Some((rect, pass)) = self.outline_drawn else {
            return false;
        };
        ctx.cumulative_pass_nr() <= pass + 1
            && ctx
                .input(|input| input.pointer.latest_pos())
                .is_some_and(|pointer| rect.contains(pointer))
            && !ctx.egui_wants_keyboard_input()
    }

    /// Whether the transport's keys (Space, the arrows, Home and End) are
    /// the clip's this frame: a clip is open and the mouse is over it, as
    /// drawn last pass, nothing is being typed, no menu is open, and no
    /// widget has the keyboard (one tabbed to keeps Space and the arrows).
    pub fn wants_transport_keys(&self, ctx: &egui::Context) -> bool {
        let Some((rect, pass)) = self.clip.drawn else {
            return false;
        };
        self.view == View::Clip
            && self.clip.doc.is_some()
            && ctx.cumulative_pass_nr() <= pass + 1
            && ctx
                .input(|input| input.pointer.latest_pos())
                .is_some_and(|pointer| rect.contains(pointer))
            && super::transport::keys_free(ctx)
    }

    /// The project's state machines and clips, as last scanned, for the
    /// start screen.
    pub fn library(&self) -> Vec<String> {
        let mut paths = self.files.controllers.clone();
        paths.extend(self.files.clips.iter().cloned());
        paths
    }

    /// The clip or state machine open, if any.
    pub fn open_file(&self) -> Option<String> {
        match self.view {
            View::StateMachine => self.controller_path().or_else(|| self.clip_path()),
            _ => self.clip_path().or_else(|| self.controller_path()),
        }
    }

    /// The model the Rig view edits (a `MeshId`): the open keyed clip's
    /// skinned preview, or a linked clip's preview model, or else the
    /// followed object's body, or the followed MeshPart's own model.
    fn rig_target(
        &self,
        world: &World,
        assets: &Assets,
        subject: Option<&Subject>,
    ) -> Option<String> {
        let from_clip = match &self.clip.doc {
            Some(Clip::Property(_)) => self
                .clip
                .objects
                .rig()
                .and_then(|_| self.clip.objects.mesh_id()),
            Some(Clip::Take(doc)) => doc.preview_model.clone(),
            None => None,
        };
        from_clip.filter(|id| !id.is_empty()).or_else(|| {
            let object = subject?.object;
            let body = character_body(world, assets, object).unwrap_or(object);
            let mesh = world.get(body)?.property("MeshId")?.as_str()?.to_owned();
            (!mesh.is_empty()).then_some(mesh)
        })
    }

    /// The object being followed, if any.
    pub fn followed(&self) -> Option<InstanceId> {
        self.subject
    }

    /// Draws the unified Animation workspace: `Rig` (drawn by `rig_ui`),
    /// `Animate`, `Logic` and the embedded `Sequencer` (drawn by
    /// `sequencer_ui`).
    #[allow(clippy::too_many_arguments)]
    pub fn show_with_sequencer(
        &mut self,
        ui: &mut egui::Ui,
        project: Option<&Path>,
        assets: &Assets,
        render_state: Option<&RenderState>,
        selected: Option<InstanceId>,
        world: &mut World,
        stylesheets: &[axcenity_ui::Stylesheet],
        output: &mut Output,
        mut sequencer_ui: Option<&mut SequencerUi<'_>>,
        mut rig_ui: Option<&mut RigUi<'_>>,
    ) -> Vec<StudioAction> {
        let mut actions = Vec::new();
        let Some(project) = project else {
            ui.weak(tr("Open a project to animate its models, Parts and UI."));
            return actions;
        };
        self.rescan_if_due(project);
        self.follow(project, assets, world, selected, output, &mut actions);
        let subject = self.subject.and_then(|id| Subject::of(world, id));
        if let Some(subject) = &subject {
            self.read_outline(project, subject);
        }
        // A view whose own document isn't open shows its start screen
        // (Animate: clips to open or make; Logic: New state machine), never
        // the other view: a header button always goes where it says.
        if self.view != View::Clip {
            self.clip.drawn = None;
        }

        let narrow = ui.available_width() < OUTLINE_BELOW;
        let used = self.used_files(project, world);
        let (mut go, pick, new) = egui::Panel::top("animation breadcrumb")
            .show(ui, |ui| {
                self.breadcrumb(ui, subject.as_ref(), narrow, &used)
            })
            .inner;
        if !narrow && let Some(subject) = &subject {
            let mut open = self.docked.outline;
            let clicked = panels::panel(ui, Edge::Left, "animation outline", &mut open, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("animation outline scroll")
                    .show(ui, |ui| self.outline(ui, subject))
                    .inner
            });
            self.docked.outline = open;
            go = go.or(clicked.flatten());
        }
        if let Some(pick) = pick {
            self.act(pick, project, assets, world, output, &mut actions);
        }
        match new {
            Some(New::Clip) => self.new_clip_dialog(assets),
            Some(New::PropertyClip) => self.new_property_clip_dialog(subject.as_ref()),
            Some(New::StateMachine) => {
                self.dialog = Some(new_controller_dialog(subject.as_ref()));
            }
            None => {}
        }

        // What Animate would animate when nothing is open.
        let animatable = subject
            .as_ref()
            .map(|s| (s.object, s.name.clone()))
            .or_else(|| {
                let id = selected.and_then(|id| animatable_of(world, assets, id))?;
                Some((id, world.get(id)?.name().to_owned()))
            });
        let mut started = None;
        let mut mocap_open = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let open = match self.view {
                    View::Clip => self.clip.doc.is_some(),
                    View::StateMachine => self.machine.doc.is_some(),
                    View::Sequencer | View::Rig | View::Mocap => true,
                };
                if !open {
                    egui::ScrollArea::vertical()
                        .id_salt("animation empty")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add_space(theme::space::M);
                                ui.vertical(|ui| {
                                    started = empty_state(
                                        ui,
                                        animatable.as_ref(),
                                        &self.start,
                                        self.view == View::StateMachine,
                                    );
                                });
                            });
                        });
                    return;
                }
                match self.view {
                    View::Clip => {
                        let root = match &subject {
                            Some(subject) => Root::Followed(subject.object),
                            None => Root::Selected,
                        };
                        let select = selected.and_then(|id| animatable_of(world, assets, id));
                        self.clip_body(
                            ui,
                            project,
                            assets,
                            render_state,
                            world,
                            (root, select),
                            stylesheets,
                            output,
                            &mut actions,
                        );
                    }
                    View::StateMachine => {
                        if let Some(asked) = self.machine_body(
                            ui,
                            project,
                            assets,
                            render_state,
                            world,
                            output,
                            &mut actions,
                        ) {
                            go = Some(asked);
                        }
                    }
                    View::Rig => {
                        let target = self.rig_target(world, assets, subject.as_ref());
                        match (target, rig_ui.as_mut()) {
                            (Some(mesh_id), Some(draw_rig)) => draw_rig(ui, &mesh_id),
                            (Some(_), None) => {
                                ui.weak(tr("Rigging needs the Model Studio."));
                            }
                            (None, _) => {
                                ui.add_space(theme::space::M);
                                ui.weak(
                                    tr("Select a character or a skinned MeshPart (or open a clip that poses one) to edit its skeleton and skin weights here."),
                                );
                            }
                        }
                    }
                    View::Mocap => {
                        let body = animatable.as_ref().map(|(id, _)| *id);
                        if let Some(path) = self.mocap.show(
                            ui,
                            project,
                            assets,
                            render_state,
                            world,
                            body,
                            output,
                            &mut actions,
                        ) {
                            mocap_open = Some(path);
                        }
                    }
                    View::Sequencer => {
                        egui::Panel::top("animation sequencer bar").show(ui, |ui| {
                            responsive::toolbar(ui, |ui| {
                                ui.strong(format!("{} Sequencer", icons::FILM_SLATE));
                                ui.separator();
                                if ui
                                    .button(format!("{} Focus Scene View", icons::CUBE))
                                    .on_hover_text(
                                        tr("Focus the Scene View to watch cinematics alongside this timeline"),
                                    )
                                    .clicked()
                                {
                                    actions.push(StudioAction::ShowScene);
                                }
                            });
                        });
                        egui::CentralPanel::default()
                            .frame(egui::Frame::NONE)
                            .show(ui, |ui| {
                                if let Some(draw_seq) = sequencer_ui.as_mut() {
                                    draw_seq(ui, world);
                                } else {
                                    ui.weak(tr("Open a sequence in the Sequencer tab."));
                                }
                            });
                    }
                }
            });
        if let Some(path) = mocap_open {
            self.view = View::Clip;
            started = Some(Started::Open(path));
        }
        if self.mocap.saved_since_scan() {
            self.scanned = None;
        }
        match started {
            Some(Started::Go(asked)) => go = Some(asked),
            Some(Started::New(New::PropertyClip)) => {
                self.new_property_clip_dialog(subject.as_ref());
            }
            Some(Started::New(New::StateMachine)) => {
                self.dialog = Some(new_controller_dialog(subject.as_ref()));
            }
            Some(Started::New(_)) => {}
            Some(Started::Open(path)) => {
                self.act(
                    Pick::Open(path),
                    project,
                    assets,
                    world,
                    output,
                    &mut actions,
                );
                ui.ctx().request_repaint();
            }
            Some(Started::Object(key)) => actions.push(StudioAction::SelectObject(key)),
            None => {}
        }
        if let Some(go) = go {
            // "Animate" with nothing followed animates what's selected.
            if go == Go::Animate && self.subject.is_none() {
                if let Some((object, _)) = animatable {
                    actions.push(StudioAction::Animate(object));
                }
            } else {
                self.go(go, project, assets, world, output, &mut actions);
            }
            ui.ctx().request_repaint();
        }
        self.finish(
            ui,
            project,
            assets,
            subject.as_ref(),
            world,
            output,
            &mut actions,
        );
        actions
    }

    /// The breadcrumb, then the library picker (marking files not in
    /// `used`) and New. When `narrow`, the first crumb drops down the
    /// outline. Returns where a crumb or the outline went, what was picked,
    /// and what New was asked to make.
    pub(super) fn breadcrumb(
        &mut self,
        ui: &mut egui::Ui,
        subject: Option<&Subject>,
        narrow: bool,
        used: &HashSet<String>,
    ) -> (Option<Go>, Option<Pick>, Option<New>) {
        let crumbs = self.crumbs(subject);
        let mut go = None;
        let mut new = None;
        let pick = responsive::toolbar(ui, |ui| {
            // The outline's button, where a left panel's always is.
            if !narrow && subject.is_some() {
                let open = &mut self.docked.outline;
                let tip = if *open {
                    tr("Collapse the outline of clips and states (or drag its edge closed)")
                } else {
                    tr("Show the outline of clips and states")
                };
                if widgets::icon_button(ui, icons::TREE_VIEW, tip, *open).clicked() {
                    *open = !*open;
                }
                ui.separator();
            }
            // Unified workspace mode sub-tabs: Rig | Animate | Logic | Sequencer
            if ui
                .selectable_label(self.view == View::Rig, format!("{} Rig", icons::BONE))
                .on_hover_text(
                    tr("The model's skeleton and skin weights: add and extrude bones, paint weights, test a pose"),
                )
                .clicked()
            {
                self.view = View::Rig;
            }
            if ui
                .selectable_label(
                    self.view == View::Clip,
                    format!("{} Animate", icons::FILM_STRIP),
                )
                .on_hover_text(tr(
                    "Pose, key and play clips: the 3D preview, bones, Hands, Pose and the timeline",
                ))
                .clicked()
            {
                self.view = View::Clip;
                // Nothing open: open the followed object's own clip.
                if self.clip.doc.is_none()
                    && let Some(animation) =
                        subject.and_then(|s| s.animations.iter().find(|a| !a.clip.is_empty()))
                {
                    go = Some(Go::Animation(animation.clip.clone()));
                }
            }
            if ui
                .selectable_label(
                    self.view == View::StateMachine,
                    format!("{} Logic", icons::GRAPH),
                )
                .on_hover_text(tr(
                    "State Machine node graph, live parameters, and corner 3D preview",
                ))
                .clicked()
            {
                if subject.is_some_and(|s| !s.state_machine.is_empty())
                    && self.machine.doc.is_none()
                {
                    go = Some(Go::StateMachine);
                } else {
                    self.view = View::StateMachine;
                }
            }
            if ui
                .selectable_label(
                    self.view == View::Sequencer,
                    format!("{} Sequencer", icons::FILM_SLATE),
                )
                .on_hover_text(tr(
                    "Multi-track cinematic timeline synced to the Scene View",
                ))
                .clicked()
            {
                self.view = View::Sequencer;
            }
            if ui
                .selectable_label(
                    self.view == View::Mocap,
                    format!("{} Mocap", icons::VIRTUAL_REALITY),
                )
                .on_hover_text(
                    tr("Motion capture: connect a VR headset, watch the character copy you, record takes onto it"),
                )
                .clicked()
            {
                self.view = View::Mocap;
            }
            ui.separator();
            let visuals = ui.visuals().clone();
            let palette = theme::palette(ui.ctx());
            for (index, crumb) in crumbs.iter().enumerate() {
                if index > 0 {
                    ui.label(egui::RichText::new(icons::CARET_RIGHT).color(palette.text_muted));
                }
                let last = index + 1 == crumbs.len();
                let text = egui::RichText::new(&crumb.text);
                let text = if last { text.strong() } else { text };
                if index == 0
                    && narrow
                    && let Some(subject) = subject
                {
                    // The outline, folded into the first crumb.
                    let icon = crumb
                        .kind
                        .map_or_else(|| egui::RichText::new(""), |kind| kind.rich_icon(&visuals));
                    let menu = ui.menu_button((icon, text, icons::CARET_DOWN), |ui| {
                        ui.set_min_width(220.0);
                        let clicked = self.outline(ui, subject);
                        if clicked.is_some() {
                            ui.close();
                        }
                        clicked
                    });
                    if let Some(Some(clicked)) = menu.inner {
                        go = Some(clicked);
                    }
                    menu.response.on_hover_text(tr("What its Animator has"));
                    continue;
                }
                if let Some(kind) = crumb.kind {
                    ui.label(kind.rich_icon(&visuals));
                }
                match &crumb.go {
                    Some(target) => {
                        if ui
                            .add(egui::Button::new(text).frame(false))
                            .on_hover_text(tr("Go back up to it"))
                            .clicked()
                        {
                            go = Some(target.clone());
                        }
                    }
                    None => {
                        ui.add(egui::Label::new(text).truncate());
                    }
                }
            }
            if let Some(path) = self.clip_path().filter(|_| self.view == View::Clip) {
                self.badge(&path).show(ui);
            }
            ui.separator();
            let open = match self.view {
                View::Clip => self.clip_path(),
                View::StateMachine => self.controller_path(),
                View::Sequencer | View::Rig | View::Mocap => None,
            };
            let mut paths = self.files.controllers.clone();
            paths.extend(self.files.clips.iter().cloned());
            let pick = picker(
                ui,
                &mut self.search,
                &mut self.library_kind,
                &paths,
                open.as_deref(),
                used,
            );
            crate::widgets::menu_button(ui, Some(icons::PLUS), tr("New"), |ui| {
                let visuals = ui.visuals().clone();
                let item =
                    |kind: AnimKind, text: &str| (kind.rich_icon(&visuals), format!("  {text}"));
                if ui
                    .button(item(AnimKind::Clip, tr("Keyed clip…")))
                    .on_hover_text(tr(
                        "Make a clip that keys Parts, Models and UI elements (doors, props, menus)",
                    ))
                    .clicked()
                {
                    new = Some(New::PropertyClip);
                    ui.close();
                }
                if ui
                    .button(item(AnimKind::Clip, tr("Clip from a take…")))
                    .on_hover_text(tr("Make a clip from a take of a model in the project"))
                    .clicked()
                {
                    new = Some(New::Clip);
                    ui.close();
                }
                if ui
                    .button(item(AnimKind::StateMachine, tr("State machine…")))
                    .on_hover_text(tr(
                        "Make a state machine: states, transitions and parameters",
                    ))
                    .clicked()
                {
                    new = Some(New::StateMachine);
                    ui.close();
                }
            });
            pick
        });
        (go, pick, new)
    }

    /// The outline of what the followed object's Animator has: its State
    /// Machine's states and its Animations, each of which folds. Returns
    /// where a click went.
    pub(super) fn outline(&mut self, ui: &mut egui::Ui, subject: &Subject) -> Option<Go> {
        self.outline_drawn = Some((
            ui.max_rect().intersect(ui.clip_rect()),
            ui.ctx().cumulative_pass_nr(),
        ));
        let mut go = None;
        let visuals = ui.visuals().clone();
        let row = |ui: &mut egui::Ui, kind: AnimKind, text: &str, selected: bool| {
            ui.add(
                egui::Button::selectable(selected, (kind.rich_icon(&visuals), format!("  {text}")))
                    .truncate(),
            )
        };
        ui.add(egui::Label::new(egui::RichText::new(&subject.name).strong()).truncate());
        let Some(_) = subject.animator else {
            ui.weak(tr("No Animator yet."));
            if ui
                .button((
                    AnimKind::Animator.rich_icon(&visuals),
                    format!("  Animate {}", subject.name),
                ))
                .on_hover_text(tr(
                    "Give it an Animator, a clip and an Animation playing it",
                ))
                .clicked()
            {
                go = Some(Go::Animate);
            }
            return go;
        };
        ui.horizontal(|ui| {
            ui.label(AnimKind::Animator.rich_icon(&visuals));
            ui.weak(AnimKind::Animator.label());
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.outline_search)
                    .hint_text(format!("{} Filter…", icons::MAGNIFYING_GLASS))
                    .desired_width(ui.available_width() - 22.0),
            );
            if !self.outline_search.is_empty()
                && ui
                    .small_button(icons::X)
                    .on_hover_text(tr("Clear filter"))
                    .clicked()
            {
                self.outline_search.clear();
            }
        });
        ui.add_space(4.0);
        let needle = self.outline_search.trim().to_lowercase();
        let matches_filter =
            |name: &str| needle.is_empty() || name.to_lowercase().contains(&needle);

        let clip = self.clip_path();
        let showing_clip = self.view == View::Clip;
        if !subject.state_machine.is_empty() {
            let open = self.view == View::StateMachine
                && self.controller_path().as_deref() == Some(subject.state_machine.as_str());
            ui.horizontal(|ui| {
                if posing::fold_toggle(ui, Some(self.outline_folds.states)) {
                    self.outline_folds.states = !self.outline_folds.states;
                }
                if row(ui, AnimKind::StateMachine, "States", open)
                    .on_hover_text(format!(
                        "{}\nThe state machine picks which state plays, by its rules. Each state plays a clip.",
                        subject.state_machine
                    ))
                    .clicked()
                {
                    go = Some(Go::StateMachine);
                }
            });
            let folded = self.outline_folds.states;
            ui.indent("outline states", |ui| {
                if folded {
                    return;
                }
                for (state, clips) in self.states_of(&subject.state_machine) {
                    if !matches_filter(&state) {
                        continue;
                    }
                    let first = clips.first().cloned();
                    let open = showing_clip
                        && first.is_some()
                        && clip == first
                        && self.from_state.as_deref() == Some(state.as_str());
                    // A state, then (dimmer) the clip it plays: a state isn't
                    // a clip, it's when the state machine plays one.
                    let label = match &first {
                        Some(path) if axcenity_anim::files::clip_name(path) != state => format!(
                            "{state}  ▸ {}",
                            axcenity_anim::files::clip_name(path)
                        ),
                        _ => state.clone(),
                    };
                    let response = row(ui, AnimKind::StateMachine, &label, open);
                    match &first {
                        Some(path) => {
                            let response = response.on_hover_text(format!(
                                "State {state}: plays the clip {path} while the state machine is in it"
                            ));
                            if response.clicked() {
                                go = Some(Go::OutlineState(state.clone(), path.clone()));
                            }
                        }
                        None => {
                            response.on_hover_text(tr("This state plays no clip"));
                        }
                    }
                }
            });
        }
        ui.add_space(4.0);
        ui.separator();
        ui.horizontal(|ui| {
            if posing::fold_toggle(ui, Some(self.outline_folds.animations)) {
                self.outline_folds.animations = !self.outline_folds.animations;
            }
            ui.weak(tr("Clips & Animations"))
                .on_hover_text(tr("Animations play one clip each, by AutoPlay or from a script, outside the state machine"));
        });
        let shown = if self.outline_folds.animations {
            &[][..]
        } else {
            &subject.animations[..]
        };
        // Delete over the outline deletes the open Animation (the row
        // shown selected), as its menu's Delete does.
        let delete_key = self.outline_has_pointer(ui.ctx())
            && ui.input_mut(|input| {
                crate::shortcuts::consume(input, crate::shortcuts::Action::Delete)
            });
        for animation in shown {
            if !matches_filter(&animation.name) {
                continue;
            }
            let open = showing_clip
                && !animation.clip.is_empty()
                && clip.as_deref() == Some(animation.clip.as_str())
                && self.from_state.is_none();
            if open && delete_key {
                go = Some(Go::DeleteAnimation(animation.id));
            }
            let response = row(ui, AnimKind::Animation, &animation.name, open);
            response.context_menu(|ui| {
                if let Some(asked) = animation_menu(ui, animation) {
                    go = Some(asked);
                }
            });
            if animation.clip.is_empty() {
                response.on_hover_text(tr("It has no Clip: pick one in Properties"));
                continue;
            }
            let response = response.on_hover_text(format!(
                "Plays the clip {}{}",
                animation.clip,
                if animation.auto_play {
                    " when the game starts (AutoPlay)"
                } else {
                    " when a script plays it"
                }
            ));
            if response.clicked() {
                go = Some(Go::Animation(animation.clip.clone()));
            }
            // A state machine poses the body every frame, so an AutoPlay
            // Animation beside it never shows: offer to make it a state.
            let state = (animation.auto_play && !subject.state_machine.is_empty())
                .then(|| {
                    self.states_of(&subject.state_machine)
                        .into_iter()
                        .find(|(_, clips)| clips.contains(&animation.clip))
                        .map(|(state, _)| state)
                })
                .flatten();
            if let Some(state) = state {
                // Added as a state already: say where it plays now.
                ui.indent(("autoplay as state", animation.id), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} The state {state} plays it: give it a rule in Logic.",
                            icons::CHECK
                        ))
                        .small()
                        .weak(),
                    );
                });
            } else if animation.auto_play && !subject.state_machine.is_empty() {
                ui.indent(("autoplay hidden", animation.id), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} The state machine plays over it in Play.",
                            icons::WARNING
                        ))
                        .small()
                        .color(theme::palette(ui.ctx()).warning),
                    );
                    if ui
                        .small_button(format!("{} Add as a state", icons::PLUS))
                        .on_hover_text(tr("Add a state that plays this clip to the state machine, then give it a rule there"))
                        .clicked()
                    {
                        go = Some(Go::AddAsState(animation.clip.clone()));
                    }
                });
            }
        }
        if subject.animations.is_empty() {
            ui.weak(tr("None yet."));
        }
        if ui
            .button(format!("{} New Animation", icons::PLUS))
            .on_hover_text(tr("Make another clip for it, and an Animation playing it"))
            .clicked()
        {
            go = Some(Go::Animate);
        }
        go
    }
}

/// An Animation row's right-click menu: Rename and Duplicate its clip with
/// it, or Delete it.
fn animation_menu(ui: &mut egui::Ui, animation: &SubjectAnimation) -> Option<Go> {
    let mut go = None;
    let has_clip = !animation.clip.is_empty();
    if ui
        .add_enabled(
            has_clip,
            egui::Button::new(format!("{} Rename", icons::PENCIL_SIMPLE)),
        )
        .on_hover_text(tr(
            "Rename its clip; the Animations and state machines playing it follow",
        ))
        .clicked()
    {
        go = Some(Go::RenameClip(animation.clip.clone()));
        ui.close();
    }
    if ui
        .add_enabled(
            has_clip,
            egui::Button::new(format!("{} Duplicate", icons::COPY)),
        )
        .on_hover_text(tr("Copy its clip, with an Animation playing the copy"))
        .clicked()
    {
        go = Some(Go::DuplicateAnimation(animation.id));
        ui.close();
    }
    if ui
        .add(
            egui::Button::new(format!("{} Delete", icons::TRASH))
                .shortcut_text(crate::shortcuts::Action::Delete.menu_text(ui.ctx())),
        )
        .on_hover_text(tr(
            "Delete the Animation, and its clip if nothing else plays it. Undo puts them back.",
        ))
        .clicked()
    {
        go = Some(Go::DeleteAnimation(animation.id));
        ui.close();
    }
    go
}
