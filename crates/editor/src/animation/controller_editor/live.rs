use super::*;
use axcenity_locale::tr;

impl ControllerDoc {
    /// Runs the preview's state machine on by `dt` seconds, rebuilding it
    /// when the controller or model changed. Returns the posed model.
    pub fn tick(&mut self, assets: &Assets, dt: f64) -> Result<Arc<Posed>, String> {
        let mesh_id = self
            .preview_model
            .clone()
            .ok_or(tr("Pick a model to preview on below."))?;
        let model = assets
            .model_blocking(&mesh_id)
            .ok_or_else(|| format!("`{mesh_id}` can't be loaded"))?;
        let rig = model
            .rig
            .clone()
            .ok_or_else(|| format!("`{mesh_id}` has no skeleton"))?;
        if self.bones.len() != rig.bones.len() {
            self.bones = axcenity_anim::bone_paths(&rig)
                .into_iter()
                .filter(|path| !path.is_empty())
                .collect();
        }
        if self.file.states.is_empty() {
            return Err(tr("Add a state to preview it.").to_owned());
        }
        let made_from = (model.key(), behaviour(&self.file), self.motion_set.written);
        if self
            .preview
            .as_ref()
            .is_none_or(|run| run.made_from != made_from)
        {
            let (mut compiled, mut problems) =
                Compiled::new(self.file.clone(), Some(&rig), |path| {
                    axcenity_anim::load_clip(assets, path)
                });
            // Motion Matching states play from their sets' databases (MM5).
            let model_key = model.key();
            let dbs = &mut self.motion_dbs;
            problems.extend(compiled.bind_motion_sets(&mut |set| {
                dbs.get(assets, set, &rig, model_key).map(|(db, _)| db)
            }));
            let compiled = Arc::new(compiled);
            // Keep playing where it was if that state is still there; keep
            // the parameters that still mean the same.
            let old = self.preview.take();
            let mut machine = Machine::new(&compiled);
            let mut parameters: BTreeMap<String, Parameter> = self
                .file
                .parameters
                .iter()
                .map(|def| (def.name().to_owned(), def.initial()))
                .collect();
            if let Some(old) = old {
                let name = old
                    .compiled
                    .state_name(old.machine.current.state)
                    .to_owned();
                if let Some(state) = compiled.state_index(&name) {
                    machine.current = Playing {
                        state,
                        phase: old.machine.current.phase,
                    };
                }
                for (name, value) in old.parameters {
                    if let Some(slot) = parameters.get_mut(&name)
                        && slot.kind() == value.kind()
                    {
                        *slot = value;
                    }
                }
            }
            let others = self.other_layers(assets, &rig, &mut problems);
            self.preview = Some(PreviewRun {
                made_from,
                compiled,
                machine,
                parameters,
                problems,
                held: 0.0,
                others,
            });
        }
        let run = self.preview.as_mut().expect("made above");
        // There's no controller here: a Motion Matching state means to move
        // as the Motion Set section's Preview moving says.
        run.machine.desired = run
            .compiled
            .matching(run.machine.current.state)
            .map(|(_, db)| {
                axcenity_anim::motion_match::Desired::ahead(
                    db,
                    self.motion_set.walk_speed,
                    self.motion_set.walk_turn.to_radians(),
                )
            });
        if self.playing {
            run.machine
                .advance(&run.compiled, Some(&rig), &run.parameters, dt);
            run.machine
                .evaluate(&run.compiled, Some(&rig), &mut run.parameters);
            if let Some(others) = &mut run.others {
                others.step(&rig, &mut run.parameters, dt);
            }
            // At the end of a clip no rule leaves (the chain's last, set to
            // stay), the preview plays it all again from Start after a
            // moment, instead of standing still until it's restarted.
            let state = run.machine.current.state;
            let name = run.compiled.state_name(state);
            let ended = run.machine.fade.is_none()
                && !run.compiled.looping(state, &run.parameters)
                && run.machine.current.phase >= 1.0
                && !self.file.transitions.iter().any(|t| t.from == name);
            run.held = if ended { run.held + dt } else { 0.0 };
            if run.held > END_HOLD {
                run.machine = Machine::new(&run.compiled);
                run.parameters = self
                    .file
                    .parameters
                    .iter()
                    .map(|def| (def.name().to_owned(), def.initial()))
                    .collect();
                run.held = 0.0;
                if let Some(others) = &mut run.others {
                    others.restart();
                }
            }
        }
        // Scrubbing a selected transition shows its two poses mixed.
        let pose = match self.selected {
            Selected::Transition(index) if self.scrub < 1.0 => {
                let transition = &self.file.transitions[index];
                let to = run.compiled.state_index(&transition.to);
                let from = match from_node(&self.file, &transition.from) {
                    Some(Node::State(state)) => Some(state),
                    _ => Some(run.machine.current.state),
                };
                match (from, to) {
                    (Some(from), Some(to)) => {
                        let phase = run.machine.current.phase;
                        let mixed = Machine {
                            current: Playing { state: to, phase },
                            fade: Some(Fade {
                                from: Playing { state: from, phase },
                                elapsed: 0.0,
                                duration: 1.0,
                                interruptible: true,
                                transition: Some(index),
                            }),
                            inertia: None,
                            matchers: run.machine.matchers.clone(),
                            desired: None,
                        };
                        mixed.pose_at(&run.compiled, &rig, &run.parameters, self.scrub)
                    }
                    _ => run.machine.pose(&run.compiled, &rig, &run.parameters),
                }
            }
            // The layers together, as Play shows them.
            _ if run.others.is_some() => {
                let others = run.others.as_ref().expect("checked");
                others.pose(&run.compiled, &run.machine, &rig, &run.parameters)
            }
            _ => run.machine.pose(&run.compiled, &rig, &run.parameters),
        };
        // A layer's transition being scrubbed shows what the layer moves:
        // the bones its mask picks.
        let mut pose = pose;
        let scrubbing = matches!(self.selected, Selected::Transition(_)) && self.scrub < 1.0;
        if scrubbing
            && let Some(layer) = self.open_layer()
            && !layer.mask.is_empty()
        {
            let (mask, _) = axcenity_anim::bone_mask(&rig, &layer.mask);
            let rest = rig.rest_pose();
            for (bone, picked) in mask.iter().enumerate() {
                if !picked {
                    pose[bone] = rest[bone];
                }
            }
        }
        model
            .pose(&pose)
            .map(Arc::new)
            .ok_or_else(|| "the model can't be posed".to_owned())
    }

    /// The file's other layers for the preview, when it has layers.
    fn other_layers(
        &self,
        assets: &Assets,
        rig: &axcenity_assets::Rig,
        problems: &mut Vec<String>,
    ) -> Option<OtherLayers> {
        let full = self.merged();
        if full.layers.is_empty() {
            return None;
        }
        let (compiled, found) = Compiled::new(behaviour(&full), Some(rig), |path| {
            axcenity_anim::load_clip(assets, path)
        });
        for problem in found {
            if !problems.contains(&problem) {
                problems.push(problem);
            }
        }
        let base = Machine::new(&compiled);
        let layers = compiled
            .layers()
            .iter()
            .map(|layer| Machine::new(&layer.machine))
            .collect();
        Some(OtherLayers {
            compiled: Arc::new(compiled),
            base,
            layers,
            open: self.open_layer_index(),
        })
    }

    /// What the graph shows of the preview: the state playing and the blend.
    pub fn live(&self) -> Live {
        let Some(run) = &self.preview else {
            return Live::default();
        };
        let current = run.machine.current;
        let through = if run.compiled.looping(current.state, &run.parameters) {
            current.phase.rem_euclid(1.0)
        } else {
            current.phase.min(1.0)
        };
        let state = self
            .file
            .states
            .iter()
            .position(|s| s.name == run.compiled.state_name(current.state));
        Live {
            state: state.map(|state| (state, through as f32)),
            fade: run.machine.fade.and_then(|fade| {
                let from = self
                    .file
                    .states
                    .iter()
                    .position(|s| s.name == run.compiled.state_name(fade.from.state))?;
                Some((from, fade.transition, fade.weight() as f32))
            }),
        }
    }

    /// Sets a parameter of the running preview, as its control would.
    #[cfg(test)]
    pub fn set_live_parameter(&mut self, name: &str, value: Parameter) {
        if let Some(run) = &mut self.preview {
            run.parameters.insert(name.to_owned(), value);
        }
    }

    /// Starts the preview again from the default state with the default
    /// parameters.
    pub fn restart(&mut self) {
        self.preview = None;
        self.playing = true;
    }

    /// The clip a Motion Matching state plays in the preview (MM5), if one
    /// does.
    #[cfg(test)]
    pub fn preview_matched_clip(&self) -> Option<String> {
        let run = self.preview.as_ref()?;
        let state = run.machine.current.state;
        let (_, db) = run.compiled.matching(state)?;
        let matcher = run.machine.matcher(state)?;
        Some(db.clips[matcher.clip].path.clone())
    }

    /// The preview's problems (a Motion Set that can't be used among them).
    #[cfg(test)]
    pub fn preview_problems(&self) -> Vec<String> {
        self.preview
            .as_ref()
            .map(|run| run.problems.clone())
            .unwrap_or_default()
    }

    /// Name of the state currently playing in the live preview, if running.
    pub fn live_state_name(&self) -> Option<&str> {
        let run = self.preview.as_ref()?;
        Some(run.compiled.state_name(run.machine.current.state))
    }
}

impl OtherLayers {
    /// Moves every layer but the open one on by `dt`, as the open one
    /// moves (without root motion, as Play's layers do).
    fn step(
        &mut self,
        rig: &axcenity_assets::Rig,
        parameters: &mut BTreeMap<String, Parameter>,
        dt: f64,
    ) {
        if self.open.is_some() {
            self.base.advance(&self.compiled, Some(rig), parameters, dt);
            self.base.evaluate(&self.compiled, Some(rig), parameters);
        }
        for (index, (layer, machine)) in self
            .compiled
            .layers()
            .iter()
            .zip(&mut self.layers)
            .enumerate()
        {
            if self.open != Some(index) {
                machine.advance(&layer.machine, None, parameters, dt);
                machine.evaluate(&layer.machine, None, parameters);
            }
        }
    }

    /// Every layer starts over, as the open one does.
    fn restart(&mut self) {
        self.base = Machine::new(&self.compiled);
        for (layer, machine) in self.compiled.layers().iter().zip(&mut self.layers) {
            *machine = Machine::new(&layer.machine);
        }
    }

    /// The pose of all the layers, the open one being `open` running
    /// `open_compiled`: the base layer, then each layer over it by its
    /// starting weight and mask. The open layer shows at full weight, so a
    /// layer that starts at 0 still shows while it's edited.
    fn pose(
        &self,
        open_compiled: &Compiled,
        open: &Machine,
        rig: &axcenity_assets::Rig,
        parameters: &BTreeMap<String, Parameter>,
    ) -> axcenity_assets::Pose {
        let mut pose = match self.open {
            None => open.pose(open_compiled, rig, parameters),
            Some(_) => self.base.pose(&self.compiled, rig, parameters),
        };
        for (index, (layer, machine)) in self.compiled.layers().iter().zip(&self.layers).enumerate()
        {
            let (over, cover, weight) = if self.open == Some(index) {
                let (over, cover) = open.layer_pose(open_compiled, rig, parameters);
                (over, cover, 1.0)
            } else {
                let (over, cover) = machine.layer_pose(&layer.machine, rig, parameters);
                (over, cover, layer.weight as f32)
            };
            layer.mix(&mut pose, &over, &cover, weight, rig);
        }
        pose
    }
}
