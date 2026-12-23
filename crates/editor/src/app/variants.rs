//! Variant sets in the Layers panel (engineering toolkit M6,
//! `core::variants`, `docs/editor/layers.md`): design options switched as
//! one. A set lists its Variants with a choice of which is active; making
//! one active is one undo step. **Record** on the active Variant notes how
//! the world is, and **Stop** turns every property changed meanwhile into
//! that Variant's overrides (one undo step), so an option is made by
//! simply editing the scene.

use super::*;
use axcenity_core::variants::{self, Layers};
use axcenity_locale::{tr, tr_args};

/// What the variants section asked for.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) enum VariantAction {
    NewSet,
    NewVariant(InstanceId),
    /// Make the Variant named so active in the set (`None`: none).
    Activate(InstanceId, Option<String>),
    Record(InstanceId),
    StopRecording,
}

/// A Variant being recorded: it, and the world as it was when recording
/// began.
pub(crate) struct Recording {
    pub variant: InstanceId,
    pub before: World,
}

impl EditorApp {
    /// The variants section, over the Layers panel's list.
    pub(in crate::app) fn variants_section(&mut self, ui: &mut egui::Ui, editable: bool) {
        let mut action = None;
        let recording = self.variant_recording.as_ref().map(|r| r.variant);
        egui::CollapsingHeader::new(theme::with_icon(icons::SWAP, tr("Variants")))
            .id_salt("variant sets")
            .default_open(true)
            .show(ui, |ui| {
                ui.add_enabled_ui(editable, |ui| {
                    if ui
                        .button(theme::with_icon(icons::PLUS, tr("New Variant Set")))
                        .on_hover_text(tr(
                            "Design options switched as one: each Variant of a set changes properties and layers, and one is active at a time",
                        ))
                        .clicked()
                    {
                        action = Some(VariantAction::NewSet);
                    }
                    for set in variants::sets(&self.world) {
                        let Some(name) = self.world.get(set).map(|s| s.name().to_owned()) else {
                            continue;
                        };
                        let active = variants::active(&self.world, set);
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.strong(&name);
                            if widgets::icon_button(ui, icons::PLUS, tr("New Variant"), false)
                                .clicked()
                            {
                                action = Some(VariantAction::NewVariant(set));
                            }
                        });
                        if ui
                            .radio(active.is_none(), tr("None"))
                            .on_hover_text(tr("As the scene was built, with none of the set's Variants"))
                            .clicked()
                        {
                            action = Some(VariantAction::Activate(set, None));
                        }
                        for variant in variants::variants(&self.world, set) {
                            let Some(label) =
                                self.world.get(variant).map(|v| v.name().to_owned())
                            else {
                                continue;
                            };
                            let count = variants::overrides(&self.world, variant).len();
                            ui.horizontal(|ui| {
                                let on = active == Some(variant);
                                if ui
                                    .radio(on, &label)
                                    .on_hover_text(tr_args(
                                        "{count} changes",
                                        &[("count", &count.to_string())],
                                    ))
                                    .clicked()
                                {
                                    action = Some(VariantAction::Activate(set, Some(label.clone())));
                                }
                                if recording == Some(variant) {
                                    if ui
                                        .button(theme::with_icon(icons::STOP, tr("Stop")))
                                        .on_hover_text(tr(
                                            "Keep what you changed since Record as this Variant's changes",
                                        ))
                                        .clicked()
                                    {
                                        action = Some(VariantAction::StopRecording);
                                    }
                                } else if recording.is_none()
                                    && ui
                                        .small_button(theme::with_icon(icons::RECORD, tr("Record")))
                                        .on_hover_text(tr(
                                            "Make this Variant active, then edit the scene: what you change until Stop becomes part of it",
                                        ))
                                        .clicked()
                                {
                                    action = Some(VariantAction::Record(variant));
                                }
                            });
                        }
                    }
                });
            });
        if let Some(action) = action {
            self.variant_action(action);
            ui.ctx().request_repaint();
        }
    }

    /// Does what the variants section asked.
    pub(in crate::app) fn variant_action(&mut self, action: VariantAction) {
        if self.playing() {
            return;
        }
        match action {
            VariantAction::NewSet => {
                let parent = self.world.data_layer_service();
                let name = unused_name(&self.world, parent, tr("Options"));
                self.make_variant_part(
                    ClassName::VariantSet,
                    parent,
                    &name,
                    format!("New variant set {name}"),
                );
            }
            VariantAction::NewVariant(set) => {
                let name = unused_name(&self.world, set, tr("Option"));
                self.make_variant_part(
                    ClassName::Variant,
                    set,
                    &name,
                    format!("New variant {name}"),
                );
            }
            VariantAction::Activate(set, name) => self.activate_variant(set, name.as_deref()),
            VariantAction::Record(variant) => {
                let Some(set) = self.world.get(variant).and_then(|v| v.parent()) else {
                    return;
                };
                let name = self.world.get(variant).map(|v| v.name().to_owned());
                self.activate_variant(set, name.as_deref());
                self.variant_recording = Some(Recording {
                    variant,
                    before: self.world.clone(),
                });
            }
            VariantAction::StopRecording => self.stop_recording_variant(),
        }
    }

    fn make_variant_part(
        &mut self,
        class: ClassName,
        parent: InstanceId,
        name: &str,
        label: String,
    ) {
        let before = self.world.clone();
        let made = (|| -> anyhow::Result<()> {
            let id = self.world.create(class)?;
            self.world.set_name(id, name)?;
            self.world.set_parent(id, Some(parent))?;
            Ok(())
        })();
        match made {
            Ok(()) => self.history.record_world(&mut self.world, label, before),
            Err(err) => {
                self.world = before;
                self.output.error(format!("Couldn't make that: {err:#}"));
            }
        }
    }

    /// Makes the Variant `name` of `set` active (none for `None`), as one
    /// undo step, and shows or hides the layers it switches in this view.
    pub(in crate::app) fn activate_variant(&mut self, set: InstanceId, name: Option<&str>) {
        let before = self.world.clone();
        let touched = |world: &World| -> Vec<String> {
            variants::active(world, set)
                .and_then(|v| world.get(v))
                .map(|v| {
                    ["ShowLayers", "HideLayers"]
                        .iter()
                        .filter_map(|list| match v.property(list) {
                            Some(Value::String(list)) => Some(list.clone()),
                            _ => None,
                        })
                        .flat_map(|list| {
                            variants::names(&list)
                                .map(str::to_owned)
                                .collect::<Vec<_>>()
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let mut layers = touched(&self.world);
        match variants::activate(&mut self.world, set, name, Layers::Editing) {
            Ok(false) => {}
            Ok(true) => {
                layers.extend(touched(&self.world));
                let set_name = self.world.get(set).map_or("", |s| s.name()).to_owned();
                let label = match name {
                    Some(name) => format!("Show {set_name}: {name}"),
                    None => format!("Show {set_name} without a variant"),
                };
                self.history.record_world(&mut self.world, label, before);
                // While editing, a layer a Variant switches off is hidden
                // here as it would be in the game.
                let mut view = self.layer_view.clone();
                for layer in layers {
                    let on = axcenity_core::data_layers::layer(&self.world, &layer)
                        .and_then(|id| self.world.get(id))
                        .is_none_or(|l| l.property("ActiveOnStart") != Some(&Value::Bool(false)));
                    if on {
                        view.hidden.remove(&layer);
                    } else {
                        view.hidden.insert(layer);
                    }
                }
                if view != self.layer_view {
                    self.set_layer_view(view);
                }
            }
            Err(err) => self
                .output
                .warning(format!("Couldn't switch variants: {err}")),
        }
    }

    /// Ends recording: every property changed since Record becomes an
    /// override of the Variant, as one undo step.
    pub(in crate::app) fn stop_recording_variant(&mut self) {
        let Some(Recording { variant, before }) = self.variant_recording.take() else {
            return;
        };
        if !self.world.contains(variant) {
            return;
        }
        let changes = changed_properties(&before, &self.world);
        if changes.is_empty() {
            self.output.info(tr(
                "Nothing changed while recording, so the Variant is as it was.",
            ));
            return;
        }
        let undo_before = self.world.clone();
        let mut kept = 0;
        for (id, property, was, now) in changes {
            if variants::record(&mut self.world, variant, id, property, &was, now).is_some() {
                kept += 1;
            }
        }
        let name = self.world.get(variant).map_or("", |v| v.name()).to_owned();
        self.history
            .record_world(&mut self.world, format!("Record {name}"), undo_before);
        self.output
            .info(format!("{name} now changes {kept} properties."));
    }
}

/// The properties of Instances in both worlds that differ, as (Instance,
/// property, was, now), leaving out the variants themselves, data layers,
/// what generators make, and values an override can't hold.
pub(in crate::app) fn changed_properties(
    before: &World,
    after: &World,
) -> Vec<(InstanceId, &'static str, Value, Value)> {
    let skip = |class: ClassName| {
        matches!(
            class,
            ClassName::VariantSet
                | ClassName::Variant
                | ClassName::VariantOverride
                | ClassName::DataLayer
                | ClassName::DataLayerService
        )
    };
    let mut changes = Vec::new();
    for id in after.all_where(|class| !skip(class)) {
        if axcenity_core::spline::is_generated(after, id) {
            continue;
        }
        let (Some(now), Some(was)) = (after.get(id), before.get(id)) else {
            continue;
        };
        if now.class() != was.class() {
            continue;
        }
        for (name, value) in now.properties() {
            if let Some(old) = was.property(name)
                && old != value
                && value.is_attribute()
            {
                changes.push((id, name, old.clone(), value.clone()));
            }
        }
    }
    changes
}

/// `stem`, or `stem 2`, `stem 3`… : the first no child of `parent` has.
fn unused_name(world: &World, parent: InstanceId, stem: &str) -> String {
    let taken = |name: &str| world.find_first_child(parent, name).is_some();
    if !taken(stem) {
        return stem.to_owned();
    }
    (2..)
        .map(|n| format!("{stem} {n}"))
        .find(|name| !taken(name))
        .expect("some number is free")
}

#[cfg(test)]
#[path = "variants_tests.rs"]
mod tests;
