//! Grass layers in the editor (foliage plan G1): adding one from a preset,
//! and the Grass brush's painted grass types (a GrassLayer with a
//! `PaintSlot`, which grows only where the brush painted it). The grass
//! itself is drawn by the renderer each frame, never an edit.

use super::*;
use crate::history::PropertyEdit;
use crate::terrain_studio::GrassPreset;
use crate::terrain_studio::grass::{GRASS_PRESETS, grass_layers, painted_grass};
use axcenity_core::MAX_GRASS_TYPES;

/// The wind a calm world gets when its first painted grass type is added,
/// so the grass sways at once: a light breeze (about 3 m/s at 5 units to
/// 1.75 m), mostly toward +X. Units a second.
pub(in crate::app) const GRASS_BREEZE: Vector3 = Vector3 {
    x: 8.0,
    y: 0.0,
    z: 3.0,
};

/// Whether the Workspace's `GlobalWind` is still.
pub(in crate::app) fn calm(world: &World) -> bool {
    world
        .get(world.workspace())
        .and_then(|w| w.property("GlobalWind"))
        .and_then(Value::as_vector3)
        .is_none_or(|wind| wind.x.hypot(wind.z) < 0.01)
}

/// Presets whose numbers have changed since a project could have saved
/// them: each with every number it had then and the preset it is now. A
/// layer of that name that still has all the old numbers was never touched,
/// so [`refresh_old_grass_presets`] gives it today's; one with any number
/// changed is the user's own and is left alone.
const OLD_GRASS_PRESETS: &[(&[(&str, f64)], &GrassPreset)] = &[
    (
        // Until 2026-12-29: a third of the floor bare between its clumps, so
        // a new project's Lowland Forest was tufts standing on dirt.
        &[
            ("BladeHeight", 1.1),
            ("Density", 7.0),
            ("Clumping", 0.65),
            ("ClumpSize", 5.0),
            ("Dryness", 0.25),
            ("ColorVariation", 0.6),
            ("Weeds", 0.14),
            ("Flowers", 0.02),
            ("SeedHeads", 0.03),
            ("DeadBrush", 0.12),
        ],
        &crate::terrain_studio::grass::FOREST_GRASS,
    ),
    (
        // Until later on 2026-12-29: short, grey-olive and a fifth straw
        // beside photos of a summer meadow.
        &[
            ("BladeHeight", 1.1),
            ("Density", 7.0),
            ("Clumping", 0.45),
            ("ClumpSize", 6.0),
            ("Dryness", 0.25),
            ("ColorVariation", 0.6),
            ("Weeds", 0.14),
            ("Flowers", 0.02),
            ("SeedHeads", 0.03),
            ("DeadBrush", 0.12),
        ],
        &crate::terrain_studio::grass::FOREST_GRASS,
    ),
    (
        // Until later on 2026-12-29: a few flowers sunk in the grass, where
        // photos of a flowering meadow show drifts of them standing over it.
        &[
            ("BladeHeight", 1.0),
            ("Density", 14.0),
            ("Flowers", 0.3),
            ("Weeds", 0.08),
            ("SeedHeads", 0.06),
            ("Dryness", 0.08),
            ("DeadBrush", 0.02),
        ],
        &crate::terrain_studio::grass::WILDFLOWERS,
    ),
    (
        // Until 2026-12-31: a field's tufts, only short, where a mown lawn
        // was asked for (leafy rows like a crop from the editor's view).
        &[
            ("BladeHeight", 0.35),
            ("Density", 30.0),
            ("Clumping", 0.1),
            ("Lean", 0.2),
            ("Dryness", 0.05),
            ("ColorVariation", 0.3),
            ("Weeds", 0.05),
            ("Flowers", 0.0),
            ("SeedHeads", 0.0),
            ("DeadBrush", 0.0),
        ],
        &crate::terrain_studio::grass::LAWN,
    ),
];

/// Gives every GrassLayer in `world` still set as an older version of a
/// preset made it (`OLD_GRASS_PRESETS`) that preset's numbers and colours
/// today, when a project opens. Returns the layers' names, one for each it changed.
pub(in crate::app) fn refresh_old_grass_presets(world: &mut World) -> Vec<String> {
    let layers: Vec<InstanceId> = world
        .descendants(world.root())
        .into_iter()
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::GrassLayer)
        })
        .collect();
    let mut changed = Vec::new();
    for layer in layers {
        let Some(instance) = world.get(layer) else {
            continue;
        };
        let untouched = |old: &[(&str, f64)]| {
            old.iter().all(|&(name, value)| {
                instance
                    .property(name)
                    .and_then(Value::as_number)
                    .is_some_and(|now| (now - value).abs() < 1e-6)
            })
        };
        let Some(&(_, preset)) = OLD_GRASS_PRESETS
            .iter()
            .find(|(old, preset)| instance.name() == preset.name && untouched(old))
        else {
            continue;
        };
        for (name, value) in preset.properties() {
            world
                .set_property(layer, name, value)
                .expect("a grass preset sets only GrassLayer properties");
        }
        changed.push(preset.name.to_owned());
    }
    changed
}

impl EditorApp {
    /// Adds a GrassLayer from `preset` to the end of `terrain`'s children,
    /// selected, as one undo step.
    pub(super) fn add_grass_layer(&mut self, terrain: InstanceId, preset: &GrassPreset) {
        let Some(layer) = self.new_grass_layer(terrain, preset) else {
            return;
        };
        let Some(place) = self.put_layer(terrain, layer) else {
            return;
        };
        self.history.record_tree(
            &mut self.world,
            format!("Add {}", preset.name),
            vec![Move {
                id: layer,
                before: None,
                after: Some(place),
            }],
        );
        self.select_from_viewport(Some(layer));
    }

    /// The Grass brush's type from `preset`: the terrain's painted layer
    /// of that name, or a new one in a free paint slot (with a breeze
    /// blowing, if the world was calm, so it sways), as one undo step.
    /// The brush then paints it. `None` when every slot is taken.
    pub(in crate::app) fn paint_grass_type(
        &mut self,
        terrain: InstanceId,
        preset: &GrassPreset,
    ) -> Option<InstanceId> {
        let existing = painted_grass(&self.world, terrain)
            .into_iter()
            .find(|&(id, _)| self.world.get(id).is_some_and(|l| l.name() == preset.name));
        if let Some((layer, _)) = existing {
            self.terrain.grass_type = Some(layer);
            return Some(layer);
        }
        let Some(slot) = self.free_grass_slot(terrain) else {
            self.output.info(format!(
                "A terrain keeps at most {MAX_GRASS_TYPES} painted grass types. Delete one in the \
                 Grass section (or set its PaintSlot to 0) to make room."
            ));
            return None;
        };
        let layer = self.new_grass_layer(terrain, preset)?;
        self.world
            .set_property(layer, "PaintSlot", Value::Number(slot as f64))
            .expect("GrassLayers have a PaintSlot");
        let place = self.put_layer(terrain, layer)?;
        let mut properties = Vec::new();
        let workspace = self.world.workspace();
        if calm(&self.world) {
            let before = self
                .world
                .get(workspace)
                .and_then(|w| w.property("GlobalWind").cloned())
                .unwrap_or(Value::Vector3(Vector3::new(0.0, 0.0, 0.0)));
            let after = Value::Vector3(GRASS_BREEZE);
            if self
                .world
                .set_property(workspace, "GlobalWind", after.clone())
                .is_ok()
            {
                properties.push(PropertyEdit {
                    id: workspace,
                    field: Field::Property("GlobalWind"),
                    before,
                    after,
                });
                self.output.info(
                    "Set a light breeze (Workspace.GlobalWind) so the grass sways. Change or \
                     still it in the Workspace's properties.",
                );
            }
        }
        self.history.record_tree_and_properties(
            &mut self.world,
            format!("Add {} Grass", preset.name),
            vec![Move {
                id: layer,
                before: None,
                after: Some(place),
            }],
            properties,
        );
        self.terrain.grass_type = Some(layer);
        Some(layer)
    }

    /// Remove or Thin grass here from the Scene View's right-click menu:
    /// picks the Grass brush on that terrain in its Thin mode (leaving
    /// nothing for Remove), and thins the grass under the click with one
    /// stamp, as one undo step. Dragging then goes on with the brush.
    pub(in crate::app) fn grass_picked(&mut self, pick: crate::viewport::GrassPick) {
        if self.playing() || self.world.terrain(pick.terrain).is_none() {
            return;
        }
        if self.terrain.target != Some(pick.terrain) {
            self.terrain.target = Some(pick.terrain);
            self.select_from_viewport(Some(pick.terrain));
        }
        self.terrain.pick(Some(TerrainTool::Grass));
        self.terrain.grass_mode = GrassMode::Thin;
        if pick.remove {
            self.terrain.grass_leave = 0.0;
        } else if self.terrain.grass_leave <= 0.0 {
            self.terrain.grass_leave = crate::terrain_studio::GRASS_THIN_LEAVE;
        }
        self.layout.open(Pane::Terrain);
        self.finish_stroke();
        let Some((operation, label)) =
            self.stroke_operation(pick.terrain, TerrainTool::Grass, pick.point, false)
        else {
            return;
        };
        self.terrain.stroke = Some(ActiveStroke {
            also: Vec::new(),
            added: None,
            terrain: pick.terrain,
            once: false,
            operation,
            stroke: Stroke::new(),
            recorder: EditRecorder::new(),
            label,
        });
        self.stroke_to(pick.point, 0.0);
        self.finish_stroke();
    }

    /// The Grass brush's type to paint with: the one picked, if it's still
    /// one of the terrain's painted types, else its first; with none, a
    /// Wild Meadow is added for it.
    pub(in crate::app) fn grass_type_to_paint(
        &mut self,
        terrain: InstanceId,
    ) -> Option<InstanceId> {
        let painted = painted_grass(&self.world, terrain);
        if let Some(picked) = self.terrain.grass_type
            && painted.iter().any(|&(id, _)| id == picked)
        {
            return Some(picked);
        }
        if let Some(&(first, _)) = painted.first() {
            self.terrain.grass_type = Some(first);
            return Some(first);
        }
        self.paint_grass_type(terrain, &GRASS_PRESETS[0])
    }

    /// A paint slot (1 to 8) no GrassLayer of `terrain` uses, preferring one
    /// with nothing painted in it (a deleted type's paint stays, so undoing
    /// the delete brings its grass back).
    pub(super) fn free_grass_slot(&self, terrain: InstanceId) -> Option<usize> {
        let used: Vec<usize> = grass_layers(&self.world, terrain)
            .into_iter()
            .filter_map(|id| axcenity_scene::grass_paint_slot(self.world.get(id)?))
            .collect();
        let free: Vec<usize> = (0..MAX_GRASS_TYPES)
            .filter(|slot| !used.contains(slot))
            .collect();
        let data = self.world.terrain(terrain);
        free.iter()
            .copied()
            .find(|&slot| data.is_none_or(|data| !data.has_grass_in(slot)))
            .or(free.first().copied())
            .map(|slot| slot + 1)
    }

    /// A new GrassLayer with `preset`'s look, named after it, not yet in
    /// the tree.
    pub(super) fn new_grass_layer(&mut self, terrain: InstanceId, preset: &GrassPreset) -> Option<InstanceId> {
        let layer = self.world.create(ClassName::GrassLayer).ok()?;
        for (property, value) in preset.properties() {
            self.world
                .set_property(layer, property, value)
                .expect("presets set GrassLayer properties");
        }
        let name = tree::unique_name(&self.world, terrain, preset.name);
        self.world.set_name(layer, name).expect("just made");
        Some(layer)
    }

    /// A GrassLayer from `preset` at the end of `terrain`'s children,
    /// growing only on its `ground` layer when that's named, its move added
    /// to `moves` (not an undo step by itself).
    pub(super) fn make_grass(
        &mut self,
        terrain: InstanceId,
        preset: &GrassPreset,
        ground: Option<&str>,
        moves: &mut Vec<Move>,
    ) -> Option<InstanceId> {
        let layer = self.new_grass_layer(terrain, preset)?;
        if let Some(ground) = ground {
            self.world
                .set_property(layer, "Layer", Value::String(ground.to_owned()))
                .expect("GrassLayers have a Layer");
        }
        let place = self.put_layer(terrain, layer)?;
        moves.push(Move {
            id: layer,
            before: None,
            after: Some(place),
        });
        Some(layer)
    }

    /// Puts `layer` at the end of `terrain`'s children.
    pub(super) fn put_layer(&mut self, terrain: InstanceId, layer: InstanceId) -> Option<Place> {
        let index = self.world.get(terrain).map_or(0, |t| t.children().len());
        let place = Place {
            parent: terrain,
            index,
        };
        history::put(&mut self.world, layer, Some(place))
            .ok()
            .map(|()| place)
    }

    /// Alt+click with the Grass brush: picks the painted type growing
    /// most at `point`.
    pub(super) fn sample_grass(&mut self, terrain: InstanceId, point: Vec3) {
        let (Some(placement), Some(data)) = (
            self.world.get(terrain).and_then(Placement::of),
            self.world.terrain(terrain),
        ) else {
            return;
        };
        let grid = placement.to_grid(data, point.x, point.z).round();
        if grid.x < 0.0 || grid.y < 0.0 {
            return;
        }
        let (x, z) = (grid.x as usize, grid.y as usize);
        let most = painted_grass(&self.world, terrain)
            .into_iter()
            .map(|(id, slot)| (id, data.grass_at(x, z, slot)))
            .filter(|&(_, amount)| amount > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((layer, _)) = most {
            self.terrain.grass_type = Some(layer);
        }
    }

    /// Sets the light breeze the Grass brush offers when the world is calm.
    pub(in crate::app) fn add_breeze(&mut self) {
        let workspace = self.world.workspace();
        self.change(
            workspace,
            Field::Property("GlobalWind"),
            "Set Wind".to_owned(),
            vec![Edit::Property("GlobalWind", Value::Vector3(GRASS_BREEZE))],
        );
    }
}
