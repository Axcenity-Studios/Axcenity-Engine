//! The Scatter pane's side of the app (`scatter_pane.rs` is the panel):
//! reading and saving the project's palettes, carrying out the pane's
//! actions, adding what's clicked in Assets, and the brush's strokes, each
//! one undo step named by what it did ("Scatter 12 Items", "Erase
//! Scatter").
//!
//! The brush paints onto the Terrain Studio's terrain (the selected one, or
//! the first) through the same viewport plumbing as a terrain brush: while
//! it's armed, `scatter_brush_view` gives the viewport its circle and the
//! mouse goes to `scatter_pointer`. Arming it puts a terrain tool down, and
//! picking a terrain tool puts it down.
//!
//! Paint decals arms the same brush to lay the palette's pictures as
//! ProjectedDecals instead: `decal_scatter.rs`.

use axcenity_core::FoliageSource;
use axcenity_locale::{tr, tr_args};
use axcenity_procedural::obstacles::{Obstacle, Obstacles};
use axcenity_project::{
    ScatterPalette, WORLD_PRESETS_FOLDER, list_scatter_palettes, save_scatter_palette,
};
use axcenity_render::glam::{Vec2, Vec3};
use axcenity_terrain::brush::{Brush, EditRecorder, Operation, Scatter, ScatterErase, Stroke};
use axcenity_terrain::keep_out::{KeepOut, PartBox};

use super::*;
use crate::scatter_pane::{
    FIRST_PALETTE, PaletteEntry, RADIUS_RANGE, ScatterAction, ScatterContext, ScatterMode,
    unique_name,
};
use crate::terrain_studio::ActiveStroke;
use crate::viewport::{TerrainBrush, TerrainPointer};

/// How much `[` and `]` change the brush's size.
const BRUSH_STEP: f32 = 1.15;
/// How much of the brush's radius fades toward its rim, thinning items there.
const FALLOFF: f32 = 0.3;

#[path = "decal_scatter.rs"]
mod decal_scatter;
#[path = "scatter_place.rs"]
mod scatter_place;

impl EditorApp {
    /// The Scatter panel.
    pub(super) fn scatter_pane(&mut self, ui: &mut egui::Ui) {
        self.refresh_scatter_palettes();
        let terrain = self
            .scatter_terrain()
            .and_then(|id| self.world.get(id))
            .map(|instance| instance.name().to_owned());
        let heights = self
            .scatter_terrain()
            .and_then(|id| self.world.get(id))
            .and_then(axcenity_terrain::Placement::of)
            .map(|placement| {
                (
                    placement.position.y,
                    placement.position.y + placement.size.y,
                )
            });
        let cx = ScatterContext {
            editing: self.project.is_some() && !self.playing(),
            terrain,
            heights,
        };
        let actions = self.scatter.show(ui, &cx);
        for action in actions {
            self.scatter_action(action);
        }
    }

    /// Opens the Scatter pane (the ribbon's Models group, universal search).
    pub(super) fn open_scatter(&mut self) {
        self.layout.open(Pane::Scatter);
    }

    /// Carries out one of the pane's actions.
    pub(in crate::app) fn scatter_action(&mut self, action: ScatterAction) {
        if self.playing() {
            return;
        }
        match action {
            ScatterAction::Paint(_) | ScatterAction::PaintDecals(_) | ScatterAction::Arm(_) => {
                let on = match action {
                    ScatterAction::Paint(on) | ScatterAction::PaintDecals(on) => on,
                    _ => true,
                };
                self.finish_scatter_stroke();
                self.scatter.outline.clear();
                self.scatter.mode = match action {
                    ScatterAction::Arm(mode) => mode,
                    _ => ScatterMode::Paint,
                };
                self.scatter.painting = on && self.scatter_terrain().is_some();
                self.scatter.decals =
                    self.scatter.painting && matches!(action, ScatterAction::PaintDecals(_));
                if self.scatter.painting {
                    // One brush at a time.
                    self.terrain.pick(None);
                }
            }
            // One kind of picking at a time.
            ScatterAction::Pick(on) => {
                self.scatter.picking = on;
                self.scatter.picking_decals &= !on;
            }
            ScatterAction::PickDecals(on) => {
                self.scatter.picking_decals = on;
                self.scatter.picking &= !on;
            }
            ScatterAction::Select(index) => {
                self.save_scatter_palette();
                if index < self.scatter.palettes.len() {
                    self.scatter.current = index;
                }
            }
            ScatterAction::New | ScatterAction::NewGroundClutter => {
                self.save_scatter_palette();
                let palette = if action == ScatterAction::New {
                    ScatterPalette::new(&unique_name(&self.scatter.palettes, FIRST_PALETTE, None))
                } else {
                    ScatterPalette::ground_clutter(&unique_name(
                        &self.scatter.palettes,
                        axcenity_project::GROUND_CLUTTER_PALETTE,
                        None,
                    ))
                };
                self.scatter.palettes.push(PaletteEntry {
                    file: None,
                    palette,
                });
                self.scatter.current = self.scatter.palettes.len() - 1;
                self.scatter.dirty = true;
                self.save_scatter_palette();
            }
            ScatterAction::Rename(name) => {
                let current = self.scatter.current;
                let name = unique_name(&self.scatter.palettes, &name, Some(current));
                if let Some(palette) = self.scatter.palette_mut() {
                    palette.name = name;
                    self.scatter.dirty = true;
                }
                self.save_scatter_palette();
            }
            ScatterAction::Delete => self.delete_scatter_palette(),
            ScatterAction::NewDebris(environment) => self.new_debris_palette(environment),
            ScatterAction::OpenTerrain => self.show_terrain_studio(),
            ScatterAction::ClearFromSelection => self.clear_plants_from_selection(),
        }
    }

    /// Reads the project's palettes again if the project changed since they
    /// were read (saving the one shown first). A project without any starts
    /// with an empty one, saved once it's edited.
    pub(in crate::app) fn refresh_scatter_palettes(&mut self) {
        let folder = self.project.as_ref().map(|project| project.folder.clone());
        if self.scatter.read_for.as_ref() == Some(&folder) {
            return;
        }
        self.save_scatter_palette();
        let mut palettes = Vec::new();
        if let Some(folder) = &folder {
            let (found, problems) = list_scatter_palettes(&folder.join(WORLD_PRESETS_FOLDER));
            for (file, problem) in problems {
                self.output.warning(format!(
                    "Couldn't read the scatter palette {}: {problem}",
                    file.display()
                ));
            }
            palettes.extend(found.into_iter().map(|(file, palette)| PaletteEntry {
                file: Some(file),
                palette,
            }));
        }
        if palettes.is_empty() {
            palettes.push(PaletteEntry {
                file: None,
                palette: ScatterPalette::new(FIRST_PALETTE),
            });
        }
        self.finish_scatter_stroke();
        self.scatter.palettes = palettes;
        self.scatter.current = 0;
        self.scatter.dirty = false;
        self.scatter.read_for = Some(folder);
    }

    /// Writes the palette shown to its file if it changed (renamed: to its
    /// new file, removing the old one).
    pub(in crate::app) fn save_scatter_palette(&mut self) {
        if !self.scatter.dirty {
            return;
        }
        self.scatter.dirty = false;
        // The folder the palettes were read for, which is the project's
        // unless it was just closed or switched.
        let Some(Some(project)) = self.scatter.read_for.clone() else {
            return;
        };
        let folder = project.join(WORLD_PRESETS_FOLDER);
        let current = self.scatter.current;
        let Some(entry) = self.scatter.palettes.get(current).cloned() else {
            return;
        };
        // Renamed: move its file first, so a change of case alone (one file
        // on Windows and macOS) keeps it.
        let file = folder.join(axcenity_project::scatter_palette_file_name(
            &entry.palette.name,
        ));
        if let Some(old) = &entry.file
            && *old != file
            && old.is_file()
        {
            let _ = std::fs::create_dir_all(&folder);
            let _ = std::fs::rename(old, &file);
        }
        match save_scatter_palette(&folder, &entry.palette) {
            Ok(file) => self.scatter.palettes[current].file = Some(file),
            Err(error) => self.output.error(format!(
                "Couldn't save the scatter palette {}: {error}",
                entry.palette.name
            )),
        }
    }

    /// Deletes the palette shown and its file; the last one left becomes an
    /// empty "Palette" again.
    fn delete_scatter_palette(&mut self) {
        let current = self.scatter.current;
        if current >= self.scatter.palettes.len() {
            return;
        }
        let entry = self.scatter.palettes.remove(current);
        if let Some(file) = &entry.file
            && let Err(error) = std::fs::remove_file(file)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            self.output.error(format!(
                "Couldn't delete the scatter palette {}: {error}",
                file.display()
            ));
        }
        self.scatter.dirty = false;
        if self.scatter.palettes.is_empty() {
            self.scatter.palettes.push(PaletteEntry {
                file: None,
                palette: ScatterPalette::new(FIRST_PALETTE),
            });
        }
        self.scatter.current = current.min(self.scatter.palettes.len() - 1);
        self.output.info(tr_args(
            "Deleted the scatter palette {name}.",
            &[("name", &entry.palette.name)],
        ));
    }

    /// Adds `source` (clicked in Assets) to the palette shown.
    pub(in crate::app) fn add_scatter_item(&mut self, source: FoliageSource) {
        self.refresh_scatter_palettes();
        if !self.scatter.add(source.clone()) {
            self.output.info(tr_args(
                "{name} is already in this palette.",
                &[("name", &source.name())],
            ));
        }
    }

    /// Alt+click with the brush: the painted item nearest `point`, within
    /// the brush's reach, goes into the palette shown (as a click on it in
    /// Assets does), so it can be painted elsewhere.
    pub(in crate::app) fn pick_scatter_item(&mut self, terrain: InstanceId, point: Vec3) {
        let Some(placement) = self
            .world
            .get(terrain)
            .and_then(axcenity_terrain::Placement::of)
        else {
            return;
        };
        let Some(data) = self.world.terrain(terrain) else {
            return;
        };
        let at = Vec2::new(point.x, point.z);
        let reach = self.scatter.radius.max(0.5);
        let nearest = data
            .foliage()
            .iter()
            .map(|instance| {
                let xz = placement.to_world_xz(data, Vec2::new(instance.x, instance.z));
                (xz.distance(at), &instance.source)
            })
            .filter(|(distance, _)| *distance <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, source)| source.clone());
        match nearest {
            Some(source) => {
                self.refresh_scatter_palettes();
                if self.scatter.add(source.clone()) {
                    self.output.info(tr_args(
                        "Picked up {name}: it's in this palette now.",
                        &[("name", &source.name())],
                    ));
                } else {
                    self.output.info(tr_args(
                        "{name} is already in this palette.",
                        &[("name", &source.name())],
                    ));
                }
            }
            None => self.output.info(tr(
                "Nothing painted there to pick up. Alt+click on a painted plant or prop.",
            )),
        }
    }

    /// Whether the Assets panel adds what's clicked to the palette.
    pub(in crate::app) fn scatter_picking(&self) -> bool {
        self.scatter.picking && !self.playing() && self.layout.is_open(Pane::Scatter)
    }

    /// The terrain strokes paint onto: the Terrain Studio's (the selected
    /// one, or the first), if there's one.
    pub(in crate::app) fn scatter_terrain(&self) -> Option<InstanceId> {
        let all = crate::terrain_studio::terrains(&self.world);
        self.terrain
            .target
            .filter(|target| all.contains(target))
            .or_else(|| all.first().copied())
    }

    /// True while the brush has the viewport's left button: armed, and no
    /// terrain brush held instead.
    pub(in crate::app) fn scatter_brushing(&self) -> bool {
        self.scatter.painting
            && !self.playing()
            && !self.terrain.brushing()
            && self.scatter_terrain().is_some()
    }

    /// The brush to show in the viewport, while it's armed.
    pub(in crate::app) fn scatter_brush_view(&self, ctx: &egui::Context) -> Option<TerrainBrush> {
        if !self.scatter_brushing() {
            return None;
        }
        // Single and Fill place at a point: a small mark, not the brush.
        let radius = match self.scatter.mode {
            ScatterMode::Paint => self.scatter.radius,
            _ => 0.3,
        };
        Some(TerrainBrush {
            terrain: self.scatter_terrain()?,
            radius,
            falloff: FALLOFF,
            square: false,
            color: self.scatter.brush_color(theme::palette(ctx).accent),
        })
    }

    /// Runs every frame: puts the brush down when it can't be used, `[`,
    /// `]` and Escape while it's armed, and saves an edited palette once
    /// the mouse is let go.
    pub(super) fn scatter_frame(&mut self, ctx: &egui::Context) {
        let open = self.layout.is_open(Pane::Scatter);
        if self.playing() || self.project.is_none() || !open {
            self.scatter.painting = false;
            self.scatter.picking = false;
            self.scatter.picking_decals = false;
            self.finish_scatter_stroke();
        }
        if !self.scatter.painting {
            self.scatter.outline.clear();
            self.scatter.hover = None;
        }
        // A terrain tool picked since the brush was armed puts it down.
        if self.scatter.painting && self.terrain.tool.is_some() {
            self.scatter.painting = false;
            self.finish_scatter_stroke();
        }
        if self.scatter.painting && self.scatter_terrain().is_none() {
            self.scatter.painting = false;
        }
        if self
            .scatter
            .stroke
            .as_ref()
            .is_some_and(|stroke| self.world.get(stroke.terrain).is_none())
        {
            self.scatter.stroke = None;
        }
        if self.scatter.painting && !ctx.egui_wants_keyboard_input() {
            let (smaller, bigger, escape) = ctx.input_mut(|input| {
                (
                    crate::shortcuts::consume(input, crate::shortcuts::Action::BrushSmaller),
                    crate::shortcuts::consume(input, crate::shortcuts::Action::BrushBigger),
                    crate::shortcuts::consume(input, crate::shortcuts::Action::PutBrushDown),
                )
            });
            let radius = &mut self.scatter.radius;
            if smaller {
                *radius = (*radius / BRUSH_STEP).max(RADIUS_RANGE.0);
            }
            if bigger {
                *radius = (*radius * BRUSH_STEP).min(RADIUS_RANGE.1);
            }
            // Fill's outline: Enter fills it, Backspace takes back its
            // last point and Escape starts it again before it puts the
            // brush down (shared tool rules 1, 3 and 5).
            let drawing =
                self.scatter.mode == ScatterMode::Fill && !self.scatter.outline.is_empty();
            let (enter, back) = if drawing {
                ctx.input_mut(|input| {
                    (
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
                    )
                })
            } else {
                (false, false)
            };
            if enter {
                self.fill_outline();
            }
            if back {
                self.scatter.outline.pop();
            }
            if escape && drawing {
                self.scatter.outline.clear();
            } else if escape {
                self.scatter.painting = false;
                self.finish_scatter_stroke();
            }
        }
        if self.scatter.dirty && !ctx.input(|input| input.pointer.any_down()) {
            self.save_scatter_palette();
        }
    }

    /// The boxes of the Workspace's anchored, colliding parts (not a
    /// character's), as scatter rules with `AvoidParts` keep off them.
    fn world_parts(&self) -> Vec<PartBox> {
        Obstacles::default()
            .update(&self.world)
            .iter()
            .map(Obstacle::as_box)
            .collect()
    }

    /// What plants of `sources` keep out of among `boxes`, with each
    /// model's size read from its file.
    fn plants_keep_out<'a>(
        &self,
        boxes: &[PartBox],
        sources: impl IntoIterator<Item = &'a FoliageSource>,
    ) -> KeepOut {
        let mut sizes: Vec<(FoliageSource, Vec3)> = Vec::new();
        for source in sources {
            if let FoliageSource::Model(path) = source
                && !sizes.iter().any(|(known, _)| known == source)
                && let Some(model) = self.assets.model_blocking(path)
            {
                sizes.push((source.clone(), Vec3::from(model.size)));
            }
        }
        KeepOut {
            boxes: boxes.to_vec(),
            sizes,
        }
    }

    /// Takes away the painted plants on every terrain that stand in or
    /// grow into the selected parts (and the parts inside selected models),
    /// such as a tree painted inside a house or through its walls, as one
    /// undo step. Plants placed by scatter rules keep out by themselves
    /// (`AvoidParts`), and plants placed as parts or models are left alone.
    pub(in crate::app) fn clear_plants_from_selection(&mut self) {
        let mut boxes = Vec::new();
        for &id in self.selection.iter() {
            let mut parts = self.world.all_below(id, |class| class.is_base_part());
            parts.push(id);
            boxes.extend(
                parts
                    .into_iter()
                    .filter_map(|part| self.world.get(part))
                    .filter_map(Obstacle::part_box)
                    .map(|part| part.as_box()),
            );
        }
        if boxes.is_empty() {
            self.output.info(axcenity_locale::tr(
                "Select the buildings (or other parts) to clear painted plants from first.",
            ));
            return;
        }
        let terrains = crate::terrain_studio::terrains(&self.world);
        let mut gone: Vec<(InstanceId, Vec<bool>)> = Vec::new();
        for &terrain in &terrains {
            let (Some(data), Some(placement)) = (
                self.world.terrain(terrain),
                self.world
                    .get(terrain)
                    .and_then(axcenity_terrain::Placement::of),
            ) else {
                continue;
            };
            let keep_out = self.plants_keep_out(
                &boxes,
                data.foliage().iter().map(|instance| &instance.source),
            );
            let all: Vec<&PartBox> = keep_out.boxes.iter().collect();
            let drop: Vec<bool> = data
                .foliage()
                .iter()
                .map(|instance| {
                    let at = placement.to_world_xz(
                        data,
                        axcenity_render::glam::Vec2::new(instance.x, instance.z),
                    );
                    placement.ground_y(data, at.x, at.y).is_some_and(|ground| {
                        keep_out.blocks(
                            &all,
                            (&instance.source, instance.scale),
                            at,
                            ground - instance.sink,
                        )
                    })
                })
                .collect();
            if drop.contains(&true) {
                gone.push((terrain, drop));
            }
        }
        let count: usize = gone
            .iter()
            .map(|(_, drop)| drop.iter().filter(|&&d| d).count())
            .sum();
        if count == 0 {
            self.output.info(axcenity_locale::tr(
                "No painted plants stand in or grow into the selection.",
            ));
            return;
        }
        let before = self.world.clone();
        for (terrain, drop) in gone {
            if let Some(data) = self.world.terrain_mut(terrain) {
                let mut index = 0;
                data.foliage_mut().retain(|_| {
                    let keep = !drop[index];
                    index += 1;
                    keep
                });
            }
        }
        self.history.record_world(
            &mut self.world,
            match count {
                1 => "Clear 1 Plant from Buildings".to_owned(),
                n => format!("Clear {n} Plants from Buildings"),
            },
            before,
        );
        self.output.info(tr_args(
            "Took away {count} painted plants that stood in or grew into the selection.",
            &[("count", &count)],
        ));
    }

    /// The brush the strokes use: the pane's size, full strength, a soft rim.
    fn scatter_brush(&self) -> Brush {
        Brush {
            radius: self.scatter.radius,
            strength: 1.0,
            falloff: FALLOFF,
            ..Brush::default()
        }
    }

    /// The mouse over the terrain while the brush is armed: starts,
    /// continues and ends strokes. Shift erases.
    pub(in crate::app) fn scatter_pointer(&mut self, pointer: TerrainPointer) {
        if self.playing() {
            return;
        }
        if self.scatter.decals {
            self.decal_pointer(pointer);
            return;
        }
        let Some(terrain) = self.scatter_terrain() else {
            return;
        };
        // Alt+click picks up what's painted there (shared rule 17), in
        // every mode.
        if pointer.picked {
            if let Some(point) = pointer.point {
                self.pick_scatter_item(terrain, point);
            }
            return;
        }
        if self.scatter.mode != ScatterMode::Paint {
            self.place_pointer(terrain, pointer);
            return;
        }
        if pointer.pressed
            && self.scatter.stroke.is_none()
            && let Some(point) = pointer.point
            && let Some(palette) = self.scatter.palette()
        {
            let erase = pointer
                .modifiers
                .shift
                .then_some(if self.scatter.erase_everything {
                    ScatterErase::Everything
                } else {
                    ScatterErase::Palette
                });
            let keep_out = (erase.is_none() && self.scatter.keep_off_parts).then(|| {
                let sources: Vec<&FoliageSource> =
                    palette.items.iter().map(|item| &item.source).collect();
                self.plants_keep_out(&self.world_parts(), sources)
            });
            let operation = Operation::Scatter(Scatter {
                items: palette.items.clone(),
                // The pane's density is per 100 square units.
                density: palette.density / 100.0,
                spacing: palette.spacing,
                erase,
                seed: self.scatter.seed,
                keep_out,
            });
            self.scatter.seed = self.scatter.seed.wrapping_add(1);
            self.scatter.stroke_start = self
                .world
                .terrain(terrain)
                .map_or(0, |data| data.foliage().len());
            self.scatter.stroke = Some(ActiveStroke {
                also: Vec::new(),
                added: None,
                terrain,
                operation,
                stroke: Stroke::new(),
                recorder: EditRecorder::new(),
                label: if erase.is_some() {
                    "Erase Scatter".to_owned()
                } else {
                    "Scatter".to_owned()
                },
                once: false,
            });
            self.scatter_stroke_to(point, pointer.seconds);
        } else if pointer.down
            && let Some(point) = pointer.point
        {
            self.scatter_stroke_to(point, pointer.seconds);
        }
        if pointer.released || !pointer.down {
            self.finish_scatter_stroke();
        }
    }

    fn scatter_stroke_to(&mut self, point: Vec3, seconds: f32) {
        let Some(mut active) = self.scatter.stroke.take() else {
            return;
        };
        let brush = self.scatter_brush();
        super::terrain::stroke_active(&mut self.world, &mut active, &brush, point, seconds);
        self.scatter.stroke = Some(active);
    }

    /// Ends the stroke under way, as one undo step if it changed anything,
    /// named by how many items it placed.
    pub(in crate::app) fn finish_scatter_stroke(&mut self) {
        self.finish_decal_stroke();
        let Some(mut active) = self.scatter.stroke.take() else {
            return;
        };
        if let Operation::Scatter(scatter) = &active.operation
            && scatter.erase.is_none()
        {
            let now = self
                .world
                .terrain(active.terrain)
                .map_or(0, |data| data.foliage().len());
            let placed = now.saturating_sub(self.scatter.stroke_start);
            active.label = match placed {
                1 => "Scatter 1 Item".to_owned(),
                n => format!("Scatter {n} Items"),
            };
        }
        self.record_stroke(active);
    }
}

#[cfg(test)]
#[path = "scatter_pane_tests.rs"]
mod tests;
