//! Selecting, editing, moving and deleting single plants on terrains in the
//! Scene View (Paul 2026-12-29: "I also am not able to specifically click
//! items in terrain like bushes grass trees etc remove or edit them in the
//! scene view tab"). The plants are a terrain's painted foliage and what its
//! scatter rules placed, not Instances, so they're selected beside the
//! Instance selection (`PlantSelection`), picked by
//! `axcenity_scene::pick_plant` (`viewport/plants.rs`).
//!
//! A painted plant is edited in place. A plant a scatter rule placed is
//! made the terrain's own the first time it's edited or moved: its spot is
//! taken from the rules for good (`TerrainData::remove_generated`, saved as
//! `removed-plants.json`) and it carries on as painted foliage, so the
//! rules running again (a sculpt, a changed rule, a road laid and taken
//! away) never put it back where it was or undo the change. Deleting one
//! only takes its spot from the rules. Each change is one undo step.
//!
//! The single trees of tree lines and scatters (SplineScatters' pieces)
//! are selected beside them too: `plant_selection/pieces.rs`.

use axcenity_core::{ClassName, FoliageInstance, FoliageSource, MAX_FOLIAGE_INSTANCES, Value};
use axcenity_locale::{tr, tr_args};
use axcenity_render::glam::Vec2;
use axcenity_scene::{PlantRef, find_plant};

use super::*;
use crate::viewport::{BoxMode, PlantDrag, same_plant};

mod pieces;
pub(crate) use pieces::ScatterPiece;

/// Up to this many selected plants are looked for again every frame, so
/// one deleted or undone away lets go at once; a bigger selection (a box
/// over a forest) is checked as it's used.
const CHECKED_EACH_FRAME: usize = 400;

/// The plants selected on terrains, beside the Instance selection.
#[derive(Default)]
pub(crate) struct PlantSelection {
    /// The selected plants, in the order they were picked.
    pub picked: Vec<PlantRef>,
    /// The Instance selection as it was when the plants were picked: once
    /// it's changed by anything else (an Explorer click, Insert, undo), the
    /// plants let go.
    with: Vec<InstanceId>,
    /// The world before the edit being made in the Plant panel or the drag
    /// under way, and its undo step's name, until it ends.
    before: Option<(World, String)>,
    /// Where on the ground a drag started, and each dragged plant's
    /// offset from it (world X, Z).
    drag: Option<(Vec2, Vec<Vec2>)>,
    /// The ground a Remove an area box reached with Grass on, as each
    /// terrain's sample indices (`z * size_x + x`): Delete takes the grass
    /// there away with the plants (`TerrainData::thinned`).
    pub grass: Vec<(InstanceId, Vec<u32>)>,
    /// The single pieces of tree lines and scatters selected
    /// (`plant_selection/pieces.rs`).
    pub pieces: Vec<ScatterPiece>,
    /// The pieces drag under way: the pieces selected when it started, and
    /// each line it moves (`pieces::DraggedLine`).
    piece_drag: Option<pieces::PieceDragState>,
}

impl PlantSelection {
    /// Whether any plant, piece of a line or grass is selected.
    pub fn any(&self) -> bool {
        !self.picked.is_empty() || !self.grass.is_empty() || !self.pieces.is_empty()
    }

    /// Lets go of every plant, piece and grass.
    fn clear(&mut self) {
        self.picked.clear();
        self.grass.clear();
        self.pieces.clear();
    }
}

/// One change the Plant panel makes to every selected plant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PlantEdit {
    Scale(f32),
    /// The turn about the up axis, in radians.
    Yaw(f32),
    Lean(f32),
    Sink(f32),
    Collide(bool),
    Shadow(bool),
}

impl PlantEdit {
    fn apply(self, instance: &mut FoliageInstance) {
        match self {
            PlantEdit::Scale(scale) => instance.scale = scale.max(0.01),
            PlantEdit::Yaw(yaw) => instance.yaw = yaw,
            PlantEdit::Lean(lean) => instance.lean = lean.clamp(0.0, 1.0),
            PlantEdit::Sink(sink) => instance.sink = sink,
            PlantEdit::Collide(on) => instance.collide = on,
            PlantEdit::Shadow(on) => instance.shadow = on,
        }
    }

    fn label(self) -> &'static str {
        match self {
            PlantEdit::Scale(_) => "Resize Plant",
            PlantEdit::Yaw(_) => "Turn Plant",
            PlantEdit::Lean(_) => "Lean Plant",
            PlantEdit::Sink(_) => "Sink Plant",
            PlantEdit::Collide(_) => "Change Plant Collide",
            PlantEdit::Shadow(_) => "Change Plant Shadow",
        }
    }
}

/// The name a plant shows: its model's file name without `.glb`, or the
/// built-in's.
pub(crate) fn plant_name(instance: &FoliageInstance) -> String {
    let name = instance.source.name();
    name.rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_owned()
}

impl EditorApp {
    /// Lets go of the plants once the Instance selection has been changed
    /// by something else, and drops those no longer there (deleted, or
    /// undone away). Called once a frame.
    pub(super) fn plants_frame(&mut self) {
        if !self.plants.any() {
            return;
        }
        if self.selection != self.plants.with || self.playing() {
            self.plants.clear();
            self.plants.before = None;
            self.plants.drag = None;
            self.plants.piece_drag = None;
            return;
        }
        // Only a small selection is checked every frame; a box over a
        // forest is checked as it's used.
        if self.plants.picked.len() <= CHECKED_EACH_FRAME {
            let world = &self.world;
            self.plants
                .picked
                .retain(|plant| find_plant(world, plant).is_some());
        }
    }

    /// A plant clicked in the Scene View: it becomes the selection, or with
    /// Shift or Ctrl (Cmd) it's added to the selected plants, or taken out
    /// if it was in them.
    pub(super) fn select_plant_clicked(&mut self, plant: PlantRef, modifiers: egui::Modifiers) {
        if modifiers.shift || modifiers.command {
            if let Some(at) = self
                .plants
                .picked
                .iter()
                .position(|known| same_plant(known, &plant))
            {
                self.plants.picked.remove(at);
            } else {
                self.plants.picked.push(plant);
            }
        } else {
            self.select_many(Vec::new());
            self.plants.clear();
            self.plants.picked = vec![plant];
        }
        self.plants.with = self.selection.clone();
    }

    /// A click on a part or on nothing: without Shift or Ctrl the plants
    /// let go too.
    pub(super) fn plants_part_clicked(&mut self, modifiers: egui::Modifiers) {
        if !(modifiers.shift || modifiers.command) {
            self.plants.clear();
        }
    }

    /// The Instance selection was changed by a click that keeps the
    /// plants (Shift or Ctrl on a part): they stay selected beside it.
    pub(super) fn plants_follow_selection(&mut self) {
        self.plants.with = self.selection.clone();
    }

    /// The plants a selection box reached, by its mode, after the
    /// Instances it reached have been selected.
    pub(super) fn select_boxed_plants(&mut self, plants: Vec<PlantRef>, mode: BoxMode) {
        match mode {
            BoxMode::Replace => self.plants.picked = plants,
            BoxMode::Add => {
                for plant in plants {
                    if !self
                        .plants
                        .picked
                        .iter()
                        .any(|known| same_plant(known, &plant))
                    {
                        self.plants.picked.push(plant);
                    }
                }
            }
            BoxMode::Remove => self
                .plants
                .picked
                .retain(|known| !plants.iter().any(|plant| same_plant(known, plant))),
        }
        self.plants.with = self.selection.clone();
    }

    /// Selects nothing but these plants (for tests and Escape's opposite).
    #[cfg(test)]
    pub(super) fn select_plants(&mut self, plants: Vec<PlantRef>) {
        self.select_many(Vec::new());
        self.plants.picked = plants;
        self.plants.with = Vec::new();
    }

    /// Takes the selected plants away, as one undo step: painted ones from
    /// the terrain's list, ones the scatter rules placed from their spots,
    /// which the rules leave empty from then on, single trees of tree lines
    /// by where they grew on their lines (`RemovedSpots`), and the grass on the
    /// ground a Remove an area box reached (thinned to nothing, which
    /// regrowing never undoes). Returns false when nothing is selected.
    pub(super) fn delete_plants(&mut self) -> bool {
        if !self.plants.any() || self.playing() {
            return false;
        }
        let before = self.world.clone();
        let mut grass = false;
        for (terrain, samples) in std::mem::take(&mut self.plants.grass) {
            let Some(data) = self.world.terrain_mut(terrain) else {
                continue;
            };
            let (size_x, _) = data.size();
            let mut rect: Option<axcenity_core::SampleRect> = None;
            for &at in &samples {
                let (x, z) = (at as usize % size_x, at as usize / size_x);
                let one = axcenity_core::SampleRect {
                    x0: x,
                    z0: z,
                    x1: x + 1,
                    z1: z + 1,
                };
                rect = Some(rect.map_or(one, |rect| rect.union(one)));
            }
            let Some(rect) = rect else { continue };
            let thinned = data.thinned_mut_in(rect);
            for at in samples {
                if let Some(value) = thinned.get_mut(at as usize) {
                    grass |= *value < u8::MAX;
                    *value = u8::MAX;
                }
            }
        }
        // Pieces of tree lines: their spots are written on the lines.
        let mut gone = self.delete_pieces();
        let mut from_rules = 0;
        for plant in std::mem::take(&mut self.plants.picked) {
            let Some(instance) = find_plant(&self.world, &plant) else {
                continue;
            };
            let Some(data) = self.world.terrain_mut(plant.terrain) else {
                continue;
            };
            if plant.painted {
                if let Some(at) = data.foliage().iter().position(|known| *known == instance) {
                    data.foliage_mut().remove(at);
                    gone += 1;
                }
            } else if data.remove_generated(&instance) {
                gone += 1;
                from_rules += 1;
            }
        }
        self.plants.with = self.selection.clone();
        if gone == 0 && !grass {
            return true;
        }
        self.history.record_world(
            &mut self.world,
            match (gone, grass) {
                (0, _) => "Delete Grass".to_owned(),
                (1, false) => "Delete Plant".to_owned(),
                (n, false) => format!("Delete {n} Plants"),
                (1, true) => "Delete Plant and Grass".to_owned(),
                (n, true) => format!("Delete {n} Plants and Grass"),
            },
            before,
        );
        if from_rules == 1 {
            self.output.info(tr(
                "Deleted a plant a scatter rule placed: the rule leaves that spot empty from \
                 now on. Undo puts it back.",
            ));
        } else if from_rules > 1 {
            self.output.info(tr_args(
                "Deleted {count} plants the scatter rules placed: the rules leave those spots \
                 empty from now on. Undo puts them back.",
                &[("count", &from_rules)],
            ));
        }
        true
    }

    /// The selected plants as their terrains hold them now, each with the
    /// plant it is (a generated one made painted first when `own` is true,
    /// so it can be changed). Returns them in the selection's order; a plant
    /// that can't be made the terrain's own (its list full) is left out,
    /// and Output says so.
    fn own_plants(&mut self) -> Vec<(InstanceId, usize)> {
        let mut owned = Vec::new();
        let mut full = false;
        for plant in &mut self.plants.picked {
            let Some(instance) = find_plant(&self.world, plant) else {
                continue;
            };
            let Some(data) = self.world.terrain_mut(plant.terrain) else {
                continue;
            };
            if plant.painted {
                if let Some(at) = data.foliage().iter().position(|known| *known == instance) {
                    owned.push((plant.terrain, at));
                }
                continue;
            }
            if data.foliage().len() >= MAX_FOLIAGE_INSTANCES {
                full = true;
                continue;
            }
            data.remove_generated(&instance);
            data.foliage_mut().push(instance.clone());
            owned.push((plant.terrain, data.foliage().len() - 1));
            plant.painted = true;
            plant.instance = instance;
        }
        if full {
            self.output.warning(tr_args(
                "Some plants weren't changed: a terrain holds at most {count} painted plants.",
                &[("count", &MAX_FOLIAGE_INSTANCES)],
            ));
        }
        owned
    }

    /// Opens the undo step a Plant panel edit or a drag adds to, if none is.
    fn begin_plant_step(&mut self, label: &str) {
        if self.plants.before.is_none() {
            self.plants.before = Some((self.world.clone(), label.to_owned()));
        }
    }

    /// Ends the open plant edit's undo step, if any.
    pub(super) fn end_plant_step(&mut self) {
        if let Some((before, label)) = self.plants.before.take() {
            self.history.record_world(&mut self.world, label, before);
        }
    }

    /// Changes every selected plant as `edit` says. Several frames of one
    /// drag in the panel are one undo step, ended by [`end_plant_step`].
    pub(super) fn edit_plants(&mut self, edit: PlantEdit) {
        if self.playing() || self.plants.picked.is_empty() {
            return;
        }
        self.begin_plant_step(edit.label());
        for (terrain, at) in self.own_plants() {
            if let Some(data) = self.world.terrain_mut(terrain)
                && let Some(instance) = data.foliage_mut().get_mut(at)
            {
                edit.apply(instance);
            }
        }
        self.refresh_plant_refs();
    }

    /// Points each selected plant at what its terrain now holds where it
    /// was (after an edit changed its values).
    fn refresh_plant_refs(&mut self) {
        // Edits keep a plant's sample, so its source and place still name it.
        for plant in &mut self.plants.picked {
            if let Some(now) = find_plant(&self.world, plant) {
                plant.instance = now;
            }
        }
    }

    /// The selected plants dragged along the ground by one of them: each
    /// goes as far as the mouse has gone on the ground, keeping its place
    /// beside the one grabbed. The drag is one undo step.
    pub(super) fn drag_plants(&mut self, drag: PlantDrag) {
        if self.playing() {
            return;
        }
        let moved = Vec2::new(drag.to.x - drag.from.x, drag.to.z - drag.from.z);
        if self.plants.drag.is_none() {
            self.begin_plant_step("Move Plants");
            self.own_plants();
            let world_xz = |world: &World, plant: &PlantRef| {
                let placement = world
                    .get(plant.terrain)
                    .and_then(axcenity_terrain::Placement::of)?;
                let data = world.terrain(plant.terrain)?;
                let instance = find_plant(world, plant)?;
                Some(placement.to_world_xz(data, Vec2::new(instance.x, instance.z)))
            };
            let grabbed = self
                .plants
                .picked
                .iter()
                .find(|plant| {
                    plant.terrain == drag.grabbed.terrain
                        && plant.instance.source == drag.grabbed.instance.source
                        && plant.instance.x.to_bits() == drag.grabbed.instance.x.to_bits()
                        && plant.instance.z.to_bits() == drag.grabbed.instance.z.to_bits()
                })
                .and_then(|plant| world_xz(&self.world, plant))
                .unwrap_or(Vec2::new(drag.from.x, drag.from.z));
            let offsets = self
                .plants
                .picked
                .iter()
                .map(|plant| world_xz(&self.world, plant).map_or(Vec2::ZERO, |xz| xz - grabbed))
                .collect();
            self.plants.drag = Some((grabbed, offsets));
        }
        let Some((grabbed, offsets)) = self.plants.drag.clone() else {
            return;
        };
        for (index, offset) in offsets.into_iter().enumerate() {
            let Some(plant) = self.plants.picked.get(index).cloned() else {
                continue;
            };
            let Some(instance) = find_plant(&self.world, &plant) else {
                continue;
            };
            let Some(placement) = self
                .world
                .get(plant.terrain)
                .and_then(axcenity_terrain::Placement::of)
            else {
                continue;
            };
            let Some(data) = self.world.terrain_mut(plant.terrain) else {
                continue;
            };
            let Some(at) = data.foliage().iter().position(|known| *known == instance) else {
                continue;
            };
            let target = grabbed + moved + offset;
            let (size_x, size_z) = data.size();
            let grid = placement.to_grid(data, target.x, target.y);
            let (x, z) = (
                grid.x.clamp(0.0, (size_x - 1) as f32),
                grid.y.clamp(0.0, (size_z - 1) as f32),
            );
            if (x, z) == (instance.x, instance.z) {
                continue;
            }
            let moved = &mut data.foliage_mut()[at];
            moved.x = x;
            moved.z = z;
            // Found from now on where it went.
            self.plants.picked[index].instance = moved.clone();
        }
        if drag.done {
            self.plants.drag = None;
            self.end_plant_step();
        }
    }

    /// The ScatterRule on or in `terrain` (directly or in a Biome) that
    /// names `plant`'s source in its Models, for "Placed by".
    pub(super) fn rule_of_plant(&self, plant: &PlantRef) -> Option<InstanceId> {
        self.world
            .all_below(plant.terrain, |class| class == ClassName::ScatterRule)
            .into_iter()
            .find(|&rule| {
                let Some(Value::String(models)) = self
                    .world
                    .get(rule)
                    .and_then(|rule| rule.property("Models"))
                else {
                    return false;
                };
                models
                    .split(['\n', ';', ','])
                    .filter_map(|entry| FoliageSource::from_entry(entry.trim()))
                    .any(|source| source == plant.instance.source)
            })
    }

    /// The Properties panel while only plants are selected: what they are,
    /// where they came from, their size, turn, lean, sink, collide and
    /// shadow, and Delete.
    pub(super) fn plant_panel(&mut self, ui: &mut egui::Ui) {
        let Some(first) = self.plants.picked.last().cloned() else {
            return;
        };
        let Some(instance) = find_plant(&self.world, &first) else {
            return;
        };
        let palette = theme::palette(ui.ctx());
        let count = self.plants.picked.len();
        let title = if count == 1 {
            plant_name(&instance)
        } else {
            tr_args("{count} plants", &[("count", &count)])
        };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(icons::TREE).color(palette.text_weak));
            ui.label(egui::RichText::new(title).strong());
        });
        let from_rules = self
            .plants
            .picked
            .iter()
            .filter(|plant| !plant.painted)
            .count();
        let note = if from_rules == 0 && count == 1 {
            tr("Painted on the terrain. Drag it to move it along the ground, or press Delete.")
        } else if from_rules == 0 {
            tr("Painted on the terrain. Drag them to move them along the ground, or press Delete.")
        } else if count == 1 {
            tr(
                "Placed by a scatter rule. Changing, moving or deleting it makes it the terrain's \
                own, and the rule leaves its spot alone from then on.",
            )
        } else {
            tr(
                "Some were placed by scatter rules. Changing, moving or deleting them makes them \
                the terrain's own, and the rules leave their spots alone from then on.",
            )
        };
        ui.label(egui::RichText::new(note).color(palette.text_weak).small());
        if from_rules > 0
            && count == 1
            && let Some(rule) = self.rule_of_plant(&first)
        {
            let name = self
                .world
                .get(rule)
                .map(|rule| rule.name().to_owned())
                .unwrap_or_default();
            if ui
                .link(tr_args("Select its rule, {name}", &[("name", &name)]))
                .clicked()
            {
                self.select_many(vec![rule]);
                return;
            }
        }
        // Where the selected plants differ, a box says Mixed until a value
        // is typed, which every one of them then takes (2026-12-29 review:
        // 44 plants showed one plant's size as if it were all of theirs).
        let mixed = self.mixed_plant_values(&instance);
        if count > 1 {
            ui.label(
                egui::RichText::new(tr_args(
                    "A value typed or a slider moved here is given to all {count} plants.",
                    &[("count", &count)],
                ))
                .color(palette.text_weak)
                .small(),
            );
        }
        ui.add_space(theme::space::XS);
        let mut edits = Vec::new();
        crate::responsive::form(ui, "plant panel", |ui| {
            ui.label(tr("Size"));
            if mixed.scale {
                if let Some(scale) = mixed_number(ui, "plant size", "×") {
                    edits.push(PlantEdit::Scale(scale.clamp(0.05, 5.0)));
                }
            } else {
                let mut scale = instance.scale;
                // By how many times: 60 points is 1.5 times bigger, however
                // big it is (the plant walk: 60 points took 1 to 3.7).
                let spec = axcenity_editor_kit::numeric::Scrub {
                    range: [0.05, 5.0],
                    unit: "×",
                    default: Some(1.0),
                    scale: axcenity_editor_kit::numeric::Scale::Times,
                };
                if axcenity_editor_kit::numeric::scrub_with(ui, "plant size", &mut scale, &spec)
                    .changed()
                {
                    edits.push(PlantEdit::Scale(scale));
                }
            }
            ui.end_row();
            ui.label(tr("Turn"));
            if mixed.yaw {
                if let Some(degrees) = mixed_number(ui, "plant turn", "°") {
                    edits.push(PlantEdit::Yaw(degrees.rem_euclid(360.0).to_radians()));
                }
            } else {
                let mut degrees = instance.yaw.to_degrees().rem_euclid(360.0);
                if axcenity_editor_kit::numeric::slider(
                    ui,
                    "plant turn",
                    &mut degrees,
                    0.0..=360.0,
                    "°",
                )
                .changed()
                {
                    edits.push(PlantEdit::Yaw(degrees.to_radians()));
                }
            }
            ui.end_row();
            ui.label(tr("Align to slope"));
            if mixed.lean {
                if let Some(lean) = mixed_number(ui, "plant lean", "%") {
                    edits.push(PlantEdit::Lean(lean.clamp(0.0, 100.0) / 100.0));
                }
            } else {
                let mut lean = instance.lean * 100.0;
                if axcenity_editor_kit::numeric::slider(
                    ui,
                    "plant lean",
                    &mut lean,
                    0.0..=100.0,
                    "%",
                )
                .changed()
                {
                    edits.push(PlantEdit::Lean(lean / 100.0));
                }
            }
            ui.end_row();
            ui.label(tr("Sink"));
            if mixed.sink {
                if let Some(sink) = mixed_number(ui, "plant sink", "units") {
                    edits.push(PlantEdit::Sink(sink.clamp(-2.0, 5.0)));
                }
            } else {
                let mut sink = instance.sink;
                if axcenity_editor_kit::numeric::slider(
                    ui,
                    "plant sink",
                    &mut sink,
                    -2.0..=5.0,
                    "units",
                )
                .changed()
                {
                    edits.push(PlantEdit::Sink(sink));
                }
            }
            ui.end_row();
            ui.label(tr("Solid"));
            if let Some(collide) = mixed_toggle(ui, instance.collide, mixed.collide) {
                edits.push(PlantEdit::Collide(collide));
            }
            ui.end_row();
            ui.label(tr("Casts shadow"));
            if let Some(shadow) = mixed_toggle(ui, instance.shadow, mixed.shadow) {
                edits.push(PlantEdit::Shadow(shadow));
            }
            ui.end_row();
        });
        for edit in edits {
            self.edit_plants(edit);
        }
        // A drag in a box goes on until the button is let go: one step.
        if self.plants.before.is_some()
            && self.plants.drag.is_none()
            && !ui.ctx().egui_is_using_pointer()
        {
            self.end_plant_step();
        }
        ui.add_space(theme::space::S);
        let delete = if count == 1 {
            tr("Delete Plant").to_owned()
        } else {
            tr_args("Delete {count} Plants", &[("count", &count)])
        };
        if ui
            .add(crate::widgets::button(
                crate::widgets::Role::Secondary,
                Some(icons::TRASH),
                &delete,
                &palette,
            ))
            .clicked()
        {
            self.delete_plants();
        }
    }
}

/// Which of the Plant panel's values differ among the selected plants.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct MixedPlants {
    pub scale: bool,
    pub yaw: bool,
    pub lean: bool,
    pub sink: bool,
    pub collide: bool,
    pub shadow: bool,
}

impl EditorApp {
    /// Which values the selected plants don't share with `shown` (the one
    /// the panel shows), looking at up to [`CHECKED_EACH_FRAME`] of them.
    pub(crate) fn mixed_plant_values(&self, shown: &FoliageInstance) -> MixedPlants {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        let mut mixed = MixedPlants::default();
        for plant in self.plants.picked.iter().take(CHECKED_EACH_FRAME) {
            let Some(other) = find_plant(&self.world, plant) else {
                continue;
            };
            mixed.scale |= !near(other.scale, shown.scale);
            mixed.yaw |= !near(
                other.yaw.to_degrees().rem_euclid(360.0),
                shown.yaw.to_degrees().rem_euclid(360.0),
            );
            mixed.lean |= !near(other.lean, shown.lean);
            mixed.sink |= !near(other.sink, shown.sink);
            mixed.collide |= other.collide != shown.collide;
            mixed.shadow |= other.shadow != shown.shadow;
        }
        mixed
    }
}

/// A box saying Mixed, for a value the selected plants don't share: a
/// number typed into it (Enter, or leaving it) is returned for all of them.
fn mixed_number(ui: &mut egui::Ui, id_salt: &str, suffix: &str) -> Option<f32> {
    let id = ui.make_persistent_id(("mixed plant value", id_salt));
    let mut text = ui
        .data_mut(|data| data.get_temp::<String>(id))
        .unwrap_or_default();
    let response = ui
        .add(
            egui::TextEdit::singleline(&mut text)
                .hint_text(tr("Mixed"))
                .desired_width(f32::INFINITY),
        )
        .on_hover_text(tr(
            "The selected plants differ here. Type a value to give it to all of them.",
        ));
    if response.lost_focus() && !text.trim().is_empty() {
        let typed = text
            .trim()
            .trim_end_matches(suffix)
            .trim()
            .parse::<f32>()
            .ok();
        ui.data_mut(|data| data.remove::<String>(id));
        return typed.filter(|value| value.is_finite());
    }
    ui.data_mut(|data| data.insert_temp(id, text));
    None
}

/// A switch, or for a setting the selected plants don't share, a switch
/// that's off with Mixed beside it: switching it gives all of them the
/// new setting.
fn mixed_toggle(ui: &mut egui::Ui, value: bool, mixed: bool) -> Option<bool> {
    let mut on = value && !mixed;
    let mut changed = false;
    ui.horizontal(|ui| {
        changed = crate::widgets::toggle(ui, &mut on).changed();
        if mixed {
            let palette = theme::palette(ui.ctx());
            ui.label(egui::RichText::new(tr("Mixed")).color(palette.text_weak));
        }
    });
    changed.then_some(on)
}
