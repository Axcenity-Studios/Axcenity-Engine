use super::water_looks;
use super::*;
use crate::shortcuts::{self, Action};

/// The samples along a side `length` units long that keep cells square
/// with `samples` across `width` units.
pub(super) fn samples_along(samples: usize, width: f32, length: f32) -> usize {
    if width <= 0.0 || !width.is_finite() || !length.is_finite() {
        return samples;
    }
    let cells = (samples - 1) as f32 * length / width;
    (cells.round() as usize + 1).clamp(MIN_TERRAIN_SAMPLES, MAX_TERRAIN_SAMPLES)
}

impl EditorApp {
    /// 1 to 0 pick tools, `[` and `]` size the brush, Escape puts it down.
    pub(super) fn terrain_keys(&mut self, ctx: &egui::Context) {
        if self.terrain.tool.is_none() || ctx.egui_wants_keyboard_input() {
            return;
        }
        let (tool, smaller, bigger, escape) = ctx.input_mut(|input| {
            let tools: Vec<Action> = TerrainTool::all().map(Action::TerrainTool).collect();
            let tool = match shortcuts::consume_first(input, &tools) {
                Some(Action::TerrainTool(tool)) => Some(tool),
                _ => None,
            };
            (
                tool,
                shortcuts::consume(input, Action::BrushSmaller),
                shortcuts::consume(input, Action::BrushBigger),
                shortcuts::consume(input, Action::PutBrushDown),
            )
        });
        if let Some(tool) = tool {
            self.terrain.pick(Some(tool));
        }
        let brush = &mut self.terrain.brush;
        if smaller {
            brush.radius = (brush.radius / BRUSH_STEP).max(0.5);
        }
        if bigger {
            brush.radius = (brush.radius * BRUSH_STEP).min(256.0);
        }
        // The River tool: Enter digs the river clicked so far, Backspace
        // takes back its last point.
        if self.terrain.tool == Some(TerrainTool::River) {
            let (enter, back) = ctx.input_mut(|input| {
                (
                    input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                    input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
                )
            });
            if enter && let Some(terrain) = self.terrain.target {
                self.finish_river(terrain);
            }
            if back {
                self.terrain.river.points.pop();
                self.river_view.key.clear();
            }
        }
        // The Coast tool the same: Enter shapes it, Backspace takes back a
        // point.
        if self.terrain.tool == Some(TerrainTool::Coast) {
            let (enter, back) = ctx.input_mut(|input| {
                (
                    input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                    input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
                )
            });
            if enter && let Some(terrain) = self.terrain.target {
                self.finish_coast(terrain);
            }
            if back {
                self.terrain.coast.points.pop();
                self.coast_view.key.clear();
            }
        }
        // Esc first lets go of a half-made grade or river, then puts the
        // tool down (shared rule 3).
        if escape && !self.cancel_grade() && !self.cancel_river() && !self.cancel_coast() {
            self.terrain.pick(None);
        }
    }

    /// The brush to show in the viewport, while one is being used.
    pub(in crate::app) fn terrain_brush_view(&self, ctx: &egui::Context) -> Option<TerrainBrush> {
        if self.playing() || !self.terrain.brushing() {
            return None;
        }
        let terrain = self.terrain.target?;
        self.world.get(terrain)?;
        let brush = &self.terrain.brush;
        // The Grade tool shows a ramp's width, or just the corner for a pad.
        let (radius, falloff, square) = match self.terrain.tool {
            Some(TerrainTool::Grade) => match self.terrain.grade.shape {
                crate::terrain_studio::GradeShape::Ramp => {
                    (self.terrain.grade.width / 2.0, 0.0, false)
                }
                crate::terrain_studio::GradeShape::Pad => (0.5, 0.0, true),
            },
            Some(TerrainTool::River) => (self.terrain.river.width / 2.0, 0.0, false),
            Some(TerrainTool::Mouth) => (self.terrain.mouth.width / 2.0, 0.0, false),
            Some(TerrainTool::Coast) => (2.0, 0.0, false),
            _ => (brush.radius, brush.falloff, brush.shape == Shape::Square),
        };
        Some(TerrainBrush {
            terrain,
            radius,
            falloff,
            square,
            color: self
                .terrain
                .brush_color(&self.world, theme::palette(ctx).accent),
        })
    }

    /// The mouse over the terrain while a brush is held: starts, continues
    /// and ends strokes, and Alt+click picks up what's there.
    pub(in crate::app) fn terrain_pointer(&mut self, pointer: TerrainPointer) {
        if self.playing() {
            return;
        }
        let (Some(terrain), Some(tool)) = (self.terrain.target, self.terrain.tool) else {
            return;
        };
        if pointer.picked {
            if let Some(point) = pointer.point {
                self.sample_terrain(terrain, tool, point);
            }
            return;
        }
        if tool == TerrainTool::Grade {
            self.grade_pointer(terrain, pointer);
            return;
        }
        if tool == TerrainTool::River {
            self.river_pointer(terrain, pointer);
            return;
        }
        if tool == TerrainTool::Mouth {
            self.mouth_pointer(terrain, pointer);
            return;
        }
        if tool == TerrainTool::Coast {
            self.coast_pointer(terrain, pointer);
            return;
        }
        if pointer.pressed
            && self.terrain.stroke.is_none()
            && let Some(point) = pointer.point
            && let Some((operation, label)) =
                self.stroke_operation(terrain, tool, point, pointer.modifiers.shift)
        {
            // Painting a grass layer grows grass blades there too.
            let (also, added) = self.blades_for(terrain, &operation);
            self.terrain.stroke = Some(ActiveStroke {
                also,
                added,
                terrain,
                once: matches!(operation, Operation::Stamp(_)),
                operation,
                stroke: Stroke::new(),
                recorder: EditRecorder::new(),
                label,
            });
            self.stroke_to(point, pointer.seconds);
        } else if pointer.down
            && let Some(point) = pointer.point
        {
            self.stroke_to(point, pointer.seconds);
        }
        if pointer.released || !pointer.down {
            self.finish_stroke();
        }
    }

    /// The level (world Y) of the painted water over or right beside
    /// `point`, if any: a dug pond's stroke that starts in it keeps its
    /// level.
    /// How far under the ground where its stroke starts a dug pond's
    /// water stands on `terrain` (`brush::pond_below`, by its samples'
    /// spacing).
    pub(crate) fn pond_below(&self, terrain: InstanceId) -> f32 {
        let cell = self
            .world
            .get(terrain)
            .and_then(Placement::of)
            .zip(self.world.terrain(terrain))
            .map_or(2.0, |(placement, data)| {
                placement.cell_size(data).max_element()
            });
        axcenity_terrain::brush::pond_below(cell)
    }

    fn painted_water_at(&self, terrain: InstanceId, point: Vec3) -> Option<f32> {
        self.painted_water_near(terrain, point, 0.0)
    }

    /// The highest painted water in the cells round `point` and up to
    /// `reach` units farther.
    fn painted_water_near(&self, terrain: InstanceId, point: Vec3, reach: f32) -> Option<f32> {
        let placement = self.world.get(terrain).and_then(Placement::of)?;
        let data = self.world.terrain(terrain)?;
        let grid = placement.to_grid(data, point.x, point.z).floor();
        let (size_x, size_z) = data.size();
        let cells = 1 + (reach / placement.cell_size(data).min_element().max(0.01)).ceil() as isize;
        let mut found: Option<f32> = None;
        for dz in -cells..=cells {
            for dx in -cells..=cells {
                let (x, z) = (grid.x as isize + dx, grid.y as isize + dz);
                if x < 0 || z < 0 || x as usize >= size_x || z as usize >= size_z {
                    continue;
                }
                if let Some(level) = data.water_at(x as usize, z as usize) {
                    let level = placement.world_y(level);
                    found = Some(found.map_or(level, |held| held.max(level)));
                }
            }
        }
        found
    }

    /// What a stroke of `tool` does, starting at `point`, and its undo
    /// step's name. Shift does the opposite.
    pub(super) fn stroke_operation(
        &mut self,
        terrain: InstanceId,
        tool: TerrainTool,
        point: Vec3,
        shift: bool,
    ) -> Option<(Operation, String)> {
        let studio = &self.terrain;
        Some(match tool {
            TerrainTool::Raise if shift => (Operation::Lower, "Lower Terrain".to_owned()),
            TerrainTool::Raise => (Operation::Raise, "Raise Terrain".to_owned()),
            TerrainTool::Smooth => (Operation::Smooth, "Smooth Terrain".to_owned()),
            TerrainTool::Flatten => {
                let target = if studio.flatten_from_stroke {
                    point.y
                } else {
                    studio.flatten_height
                };
                (
                    Operation::Flatten {
                        target,
                        mode: studio.flatten_mode,
                    },
                    "Flatten Terrain".to_owned(),
                )
            }
            TerrainTool::Sculpt => {
                let mode = match (studio.sculpt, shift) {
                    (SculptMode::Hill, true) => SculptMode::Basin,
                    (SculptMode::Basin, true) => SculptMode::Hill,
                    (SculptMode::Ridge, true) => SculptMode::Valley,
                    (SculptMode::Valley, true) => SculptMode::Ridge,
                    (mode, _) => mode,
                };
                (
                    Operation::Sculpt {
                        mode,
                        step: studio.terrace_step,
                    },
                    format!("Sculpt {}", mode.label()),
                )
            }
            TerrainTool::Stamp => {
                if studio.stamp_image.is_some() && studio.stamp.image.is_none() {
                    self.load_stamp_image();
                }
                let mut stamp = self.terrain.stamp.clone();
                if shift {
                    stamp.height = -stamp.height;
                }
                (Operation::Stamp(stamp), "Stamp Terrain".to_owned())
            }
            TerrainTool::Noise => {
                let sign = if shift { -1.0 } else { 1.0 };
                (
                    Operation::Noise {
                        amplitude: studio.noise_amplitude * sign,
                        scale: studio.noise_scale,
                        seed: studio.noise_seed,
                    },
                    "Roughen Terrain".to_owned(),
                )
            }
            TerrainTool::Holes if shift => (
                Operation::Holes { fill: true },
                "Fill Terrain Holes".to_owned(),
            ),
            TerrainTool::Holes => (
                Operation::Holes { fill: false },
                "Cut Terrain Holes".to_owned(),
            ),
            TerrainTool::Water if shift => {
                // Dug, the ground where its water is taken away is filled
                // back in to a bank, so no dry pit is left under the
                // water's level.
                let dug = studio
                    .water_dig
                    .then(|| self.painted_water_near(terrain, point, studio.brush.radius))
                    .flatten();
                (
                    Operation::Water {
                        level: dug.unwrap_or(0.0),
                        erase: true,
                        dig: if dug.is_some() { 1.0 } else { 0.0 },
                    },
                    "Remove Terrain Water".to_owned(),
                )
            }
            TerrainTool::Water if studio.water_dig => {
                // Dug: the water just under the ground where the stroke
                // starts, or level with the water it starts in, so a pond
                // painted on grows at its own level.
                let level = self
                    .painted_water_at(terrain, point)
                    .unwrap_or_else(|| point.y - self.pond_below(terrain));
                (
                    Operation::Water {
                        level,
                        erase: false,
                        dig: studio.pond_depth.max(0.1),
                    },
                    "Paint Terrain Water".to_owned(),
                )
            }
            TerrainTool::Water => {
                let level = if studio.water_from_stroke {
                    point.y + studio.water_depth
                } else {
                    studio.water_level
                };
                (
                    Operation::Water {
                        level,
                        erase: false,
                        dig: 0.0,
                    },
                    "Paint Terrain Water".to_owned(),
                )
            }
            TerrainTool::Grass if studio.grass_mode == GrassMode::Thin => {
                let leave = if shift {
                    1.0
                } else {
                    (studio.grass_leave / 100.0).clamp(0.0, 1.0)
                };
                let label = if shift {
                    "Bring Back Grass"
                } else if leave <= 0.0 {
                    "Remove Grass"
                } else {
                    "Thin Grass"
                };
                (Operation::Thin { leave }, label.to_owned())
            }
            // Erasing every type needs no type picked (and adds none).
            TerrainTool::Grass if shift && studio.grass_erase_all => (
                Operation::Grass {
                    slot: 0,
                    erase: true,
                    all: true,
                },
                "Erase Grass".to_owned(),
            ),
            TerrainTool::Grass => {
                let layer = self.grass_type_to_paint(terrain)?;
                let name = self
                    .world
                    .get(layer)
                    .map_or("Grass".to_owned(), |l| l.name().to_owned());
                let slot = self
                    .world
                    .get(layer)
                    .and_then(axcenity_scene::grass_paint_slot)?;
                let all = shift && self.terrain.grass_erase_all;
                let label = match (shift, all) {
                    (false, _) => format!("Paint {name}"),
                    (true, true) => "Erase Grass".to_owned(),
                    (true, false) => format!("Erase {name}"),
                };
                (
                    Operation::Grass {
                        slot,
                        erase: shift,
                        all,
                    },
                    label,
                )
            }
            TerrainTool::Paint if shift => (
                Operation::Erase {
                    locked: studio.locked,
                },
                "Erase Terrain Paint".to_owned(),
            ),
            TerrainTool::Paint => {
                let layers = materials::layers(&self.world, terrain);
                let Some(&layer) = layers.get(studio.paint_layer) else {
                    self.output
                        .info("Add a layer to the terrain first: painting puts a layer down.");
                    return None;
                };
                let name = self
                    .world
                    .get(layer)
                    .map_or("Layer".to_owned(), |l| l.name().to_string());
                (
                    Operation::Paint {
                        layer: studio.paint_layer,
                        mode: studio.paint_mode,
                        locked: studio.locked,
                    },
                    format!("Paint {name}"),
                )
            }
            TerrainTool::Grade
            | TerrainTool::River
            | TerrainTool::Mouth
            | TerrainTool::Coast
            | TerrainTool::Auto
            | TerrainTool::Generate
            | TerrainTool::Erode
            | TerrainTool::Masks => {
                return None;
            }
        })
    }

    /// Moves the stroke under way to `point`, stamping along the way.
    pub(super) fn stroke_to(&mut self, point: Vec3, seconds: f32) {
        let Some(mut active) = self.terrain.stroke.take() else {
            return;
        };
        let brush = self.terrain.brush.clone();
        stroke_active(&mut self.world, &mut active, &brush, point, seconds);
        self.terrain.stroke = Some(active);
    }

    /// Ends the stroke under way, as one undo step if it changed anything.
    pub(super) fn finish_stroke(&mut self) {
        if let Some(active) = self.terrain.stroke.take() {
            self.record_stroke(active);
        }
    }

    /// Makes `active`'s changes one undo step, named by its label, if it
    /// changed anything. True if it did.
    pub(in crate::app) fn record_stroke(&mut self, mut active: ActiveStroke) -> bool {
        let painted_water = matches!(
            active.operation,
            axcenity_terrain::brush::Operation::Water { erase: false, .. }
        );
        // New painted water's waterline a little uneven, in the same step.
        if painted_water {
            self.roughen_waterline(
                active.terrain,
                axcenity_terrain::waterline::Waterline::Lake,
                &mut active.recorder,
            );
        }
        let Some(edit) = self
            .world
            .terrain(active.terrain)
            .and_then(|data| active.recorder.finish(data))
        else {
            // Nothing painted: the grass layer it added for its blades goes.
            if let Some(added) = active.added {
                let _ = self.world.destroy(added);
            }
            return false;
        };
        let before = history::snapshot(&self.world, active.terrain);
        // Water painted on a terrain whose look is still the default takes
        // a pond's, in the same undo step.
        if painted_water
            && water_looks::preset_if_default(&mut self.world, active.terrain, water_looks::INLAND)
        {
            self.output.info(water_looks::INLAND_NOTE);
        }
        // And reeds, tufts and stones along its banks, the first time.
        let mut planted = if painted_water {
            self.plant_banks(active.terrain)
        } else {
            Vec::new()
        };
        let planting = !planted.is_empty();
        // The grass layer a stroke added for its blades, in its step.
        if let Some(added) = active.added {
            planted.push(grass_blades::added_move(&self.world, added));
        }
        let after = history::snapshot(&self.world, active.terrain);
        self.history.record_terrain_and_tree(
            &mut self.world,
            active.terrain,
            active.label,
            TerrainChange::Stroke(edit),
            before,
            after,
            planted,
        );
        if planting {
            self.generate_frame();
        }
        true
    }

    /// Alt+click: Flatten and Water take the height there, Paint the
    /// layer showing, Grass the type growing most.
    pub(super) fn sample_terrain(&mut self, terrain: InstanceId, tool: TerrainTool, point: Vec3) {
        match tool {
            TerrainTool::Flatten => {
                self.terrain.flatten_height = point.y;
                self.terrain.flatten_from_stroke = false;
            }
            TerrainTool::Water => {
                // A level picked is poured at, not dug under.
                self.terrain.water_level = point.y;
                self.terrain.water_from_stroke = false;
                self.terrain.water_dig = false;
            }
            TerrainTool::Grade => {
                self.terrain.grade.pad_height = point.y;
                self.terrain.grade.pad_from_click = false;
            }
            TerrainTool::Grass => self.sample_grass(terrain, point),
            TerrainTool::Paint => {
                let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
                    return;
                };
                let Some(data) = self.world.terrain(terrain) else {
                    return;
                };
                let rules = MaterialRules::of(&self.world, terrain);
                if let Some(layer) =
                    materials::dominant_layer(data, &placement, &rules, point.x, point.z)
                {
                    self.terrain.paint_layer = layer;
                }
            }
            _ => {}
        }
    }
}

/// Moves `active` to `point` with `brush`, stamping `world`'s terrain along
/// the way and keeping what each stamp changes for undo.
pub(in crate::app) fn stroke_active(
    world: &mut World,
    active: &mut ActiveStroke,
    brush: &Brush,
    point: Vec3,
    seconds: f32,
) {
    let placement = world.get(active.terrain).and_then(Placement::of);
    let stamps = if active.once {
        // A stamp happens once, where the click was.
        let first = active.stroke.advance(point, f32::MAX, seconds, None);
        first.into_iter().take(1).collect()
    } else {
        // Scatter doesn't repeat while held still: that would pile items.
        let repeat = match active.operation {
            Operation::Scatter(_) => None,
            _ => Some(STROKE_REPEAT),
        };
        active
            .stroke
            .advance(point, brush.spacing_studs(), seconds, repeat)
    };
    if let (Some(placement), Some(data)) = (placement, world.terrain_mut(active.terrain)) {
        for center in stamps {
            for rect in brush::affected_rects(data, &placement, brush, center) {
                active.recorder.before_change(data, rect);
            }
            brush::apply(data, &placement, brush, &active.operation, center);
            // Blades fade over the whole brush, not only its rim, so a
            // painted patch thins out at its edge instead of ending at once.
            let soft = Brush {
                falloff: 1.0,
                ..brush.clone()
            };
            for also in &active.also {
                let erasing = matches!(also, Operation::Grass { erase: true, .. });
                brush::apply(data, &placement, if erasing { brush } else { &soft }, also, center);
            }
        }
    }
}
