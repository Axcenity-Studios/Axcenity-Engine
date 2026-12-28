//! The Coast tool's rock blocks on a cliff (`terrain::coast_rocks`): the
//! debris generator's Crags (`app/debris.rs`) building its face, its wet
//! band and its rubble, in a Model named [`CLIFF_ROCKS`], and the soil laid
//! over the top blocks.

use std::collections::HashMap;

use axcenity_core::material_value_attribute;
use axcenity_procedural::debris::{DebrisRecipe, Detail, Environment, Kind, Shape};
use axcenity_terrain::coast::{Coast, CoastPlan};
use axcenity_terrain::coast_rocks::{self, CoastRock, RockPlace};

use super::*;
use crate::app::debris::{DebrisFiles, debris_files_named, variant_recipe};

/// The Model a cliff's rocks stand in.
pub(in crate::app) const CLIFF_ROCKS: &str = "Cliff Rocks";

/// The rocks' look: the snow look's grey granite, with no snow on it
/// ([`ROCK_COVER`]); the mountain look's lichen drew them as green lumps
/// on a bare cliff.
const ROCK_LOOK: Environment = Environment::Snow;

/// How much of the look's cover (snow) settles on the rocks: none.
const ROCK_COVER: f32 = 0.0;

/// A paler base than the look's, so each block's own tint
/// (`CoastRock::tint`) can warm or grey it.
const ROCK_BASE: [f32; 3] = [1.2, 1.17, 1.12];

/// How many wide block shapes there are, and rubble shapes of each size:
/// few, reused and turned.
const BLOCK_SHAPES: u32 = 2;
const RUBBLE_SHAPES: u32 = 2;

/// The piece for `rock`: its kind, a key for its shape, its stem and
/// recipe. Coarse meshes (Low detail), the fine relief in their normal
/// maps: a cliff stands dozens of them.
fn piece_for(rock: &CoastRock) -> (Kind, u32, String, DebrisRecipe) {
    let (kind, variant, stem) = match rock.place {
        _ if rock.narrow => (Kind::Crag, BLOCK_SHAPES, "CliffCragNarrow".to_owned()),
        RockPlace::Top | RockPlace::Lower | RockPlace::Foot => {
            let variant = rock.pick % BLOCK_SHAPES;
            (Kind::Crag, variant, format!("CliffCrag{}", variant + 1))
        }
        RockPlace::Rubble => {
            let variant = rock.pick % RUBBLE_SHAPES;
            let (kind, name) = if rock.size.z > 3.0 {
                (Kind::Boulder, "CliffBoulder")
            } else {
                (Kind::Rock, "CliffStone")
            };
            (kind, variant, format!("{name}{}", variant + 1))
        }
    };
    let base = variant_recipe(kind, ROCK_LOOK, variant);
    let recipe = DebrisRecipe {
        // A narrow block is its own shape, not a wide one squeezed.
        shape: if rock.narrow {
            Shape {
                length: 0.6,
                ..base.shape
            }
        } else {
            base.shape
        },
        cover: ROCK_COVER,
        detail: Detail::Low,
        tint: ROCK_BASE,
        ..base
    };
    (kind, variant, stem, recipe)
}

/// How far `at` is from the line through `curve`, or `None` when its
/// nearest point is one of the line's ends with `at` past it (beside
/// another cliff that only meets this one's end).
fn distance_to(curve: &[Vec2], at: Vec2) -> Option<f32> {
    let n = curve.len();
    let mut best: Option<(f32, usize, f32)> = None;
    for (i, pair) in curve.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let span = b - a;
        let t = if span.length_squared() > 1e-12 {
            (at - a).dot(span) / span.length_squared()
        } else {
            0.0
        };
        let distance = (a + span * t.clamp(0.0, 1.0)).distance(at);
        if best.is_none_or(|(d, _, _)| distance < d) {
            best = Some((distance, i, t));
        }
    }
    let (distance, segment, t) = best?;
    let past = (segment == 0 && t < 0.0) || (segment + 2 == n && t > 1.0);
    (!past).then_some(distance)
}

impl EditorApp {
    /// Builds the face of the cliff `made` just shaped as `planned` into
    /// `terrain` from rock blocks, in a new [`CLIFF_ROCKS`] model, and lays
    /// the soil over the top ones, after taking away the rocks an earlier
    /// cliff stood within its band (shaping it again doesn't pile them
    /// up). Writes the pieces' models into the project the first time. How
    /// many it stood.
    pub(super) fn stand_cliff_rocks(
        &mut self,
        terrain: InstanceId,
        made: &Coast,
        planned: &CoastPlan,
    ) -> usize {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output.warning(
                "A cliff's rocks are models written into the project: save the project first, then shape the cliff again for its rocks.",
            );
            return 0;
        };
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return 0;
        };
        let Some(data) = self.world.terrain(terrain) else {
            return 0;
        };
        let rocks = coast_rocks::cliff_rocks(data, &placement, made, planned);
        let (inland, out) = made.band();
        self.take_cliff_rocks_along(&planned.curve, inland.max(out) + 2.0);
        if rocks.is_empty() {
            return 0;
        }
        let mut files: HashMap<String, (Kind, DebrisFiles)> = HashMap::new();
        for rock in &rocks {
            let (kind, _, stem, recipe) = piece_for(rock);
            if files.contains_key(&stem) {
                continue;
            }
            match debris_files_named(&project, &stem, || recipe) {
                Ok(made) => {
                    files.insert(stem, (kind, made));
                }
                Err(err) => {
                    self.output
                        .error(format!("Could not write the cliff's rocks: {err}"));
                    return 0;
                }
            }
        }
        let workspace = self.world.workspace();
        let Ok(model) = self.world.create(ClassName::Model) else {
            return 0;
        };
        let _ = self.world.set_name(model, CLIFF_ROCKS);
        let _ = self.world.set_parent(model, Some(workspace));
        let tint = material_value_attribute("Stone", "tint");
        let mut stood = 0;
        for rock in &rocks {
            let (.., stem, _) = piece_for(rock);
            let Some((kind, piece)) = files.get(&stem) else {
                continue;
            };
            let Ok(part) = self.world.create(ClassName::MeshPart) else {
                continue;
            };
            let size = Vector3::new(rock.size.x, rock.size.y, rock.size.z);
            let turn = rock.orientation();
            let middle = Vector3::new(rock.middle.x, rock.middle.y, rock.middle.z);
            let _ = self.world.set_name(part, "Cliff Rock");
            for (name, value) in
                super::super::debris::piece_properties(piece.mesh_id.clone(), *kind, size)
            {
                let _ = self.world.set_property(part, name, value);
            }
            let _ = self
                .world
                .set_property(part, "Position", Value::Vector3(middle));
            let _ = self.world.set_property(
                part,
                "Orientation",
                Value::Vector3(Vector3::new(turn.x, turn.y, turn.z)),
            );
            // Low by the water, their shadows are lost in the face's: not
            // worth drawing them again into the shadow maps.
            if matches!(rock.place, RockPlace::Foot | RockPlace::Rubble) {
                let _ = self
                    .world
                    .set_property(part, "CastShadow", Value::Bool(false));
            }
            let [r, g, b] = rock.tint;
            let _ =
                self.world
                    .set_attribute(part, &tint, Some(Value::Color3(Color3::new(r, g, b))));
            let _ = self.world.set_parent(part, Some(model));
            stood += 1;
        }
        // The soil over the top blocks, out to a ragged edge.
        if let Some(data) = self.world.terrain_mut(terrain) {
            coast_rocks::lay_soil(data, &placement, &rocks);
        }
        stood
    }

    /// Takes away the pieces of every [`CLIFF_ROCKS`] model in the
    /// Workspace standing within `reach` of the line through `curve`, and
    /// any such model left empty.
    fn take_cliff_rocks_along(&mut self, curve: &[Vec2], reach: f32) {
        let workspace = self.world.workspace();
        let models: Vec<InstanceId> = self
            .world
            .get(workspace)
            .map(|w| w.children().to_vec())
            .unwrap_or_default()
            .into_iter()
            .filter(|&id| self.world.get(id).is_some_and(|i| i.name() == CLIFF_ROCKS))
            .collect();
        for model in models {
            let pieces = self
                .world
                .get(model)
                .map(|m| m.children().to_vec())
                .unwrap_or_default();
            for piece in &pieces {
                let near = self
                    .world
                    .get(*piece)
                    .and_then(|p| p.property("Position"))
                    .and_then(Value::as_vector3)
                    .and_then(|at| distance_to(curve, Vec2::new(at.x, at.z)))
                    .is_some_and(|distance| distance <= reach);
                if near {
                    let _ = self.world.destroy(*piece);
                }
            }
            if self
                .world
                .get(model)
                .is_some_and(|m| m.children().is_empty())
            {
                let _ = self.world.destroy(model);
            }
        }
    }
}
