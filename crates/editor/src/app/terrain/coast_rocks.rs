//! The Coast tool's rocks on a cliff (`terrain::coast_rocks`): the debris
//! generator's granite rock faces (`app/debris.rs`) stood along its top edge
//! and against its face, in a Model named [`CLIFF_ROCKS`].

use std::collections::HashMap;

use axcenity_procedural::debris::{DebrisRecipe, Environment, Kind};
use axcenity_terrain::coast::{Coast, CoastPlan};
use axcenity_terrain::coast_rocks::{self, CoastRock};

use super::*;
use crate::app::debris::{DebrisFiles, VARIANTS, debris_files_named, variant_recipe};

/// The Model a cliff's rocks stand in.
pub(in crate::app) const CLIFF_ROCKS: &str = "Cliff Rocks";

/// The rocks' look: the snow look's grey granite, with no snow on it
/// ([`ROCK_COVER`]); the mountain look's lichen drew them as green lumps
/// on a bare cliff.
const ROCK_LOOK: Environment = Environment::Snow;

/// How much of the look's cover (snow) settles on the rocks: none.
const ROCK_COVER: f32 = 0.0;

/// The piece for `rock`: one of [`VARIANTS`] rock faces (Outcrops; a
/// boulder read as a stone dropped on top), its stem and recipe.
fn piece_for(rock: &CoastRock) -> (u32, String, DebrisRecipe) {
    let variant = rock.pick % VARIANTS;
    let stem = match variant {
        0 => "CliffRock".to_owned(),
        n => format!("CliffRock{}", n + 1),
    };
    let recipe = DebrisRecipe {
        cover: ROCK_COVER,
        ..variant_recipe(Kind::Outcrop, ROCK_LOOK, variant)
    };
    (variant, stem, recipe)
}

/// The Size and Orientation to give a piece whose model is `natural` in
/// size to stand as `rock`: its height the rock's, scaled evenly (so it
/// keeps its shape), but a little wider or narrower toward the rock's
/// box, and turned so its wider side runs along the cliff.
fn fit(rock: &CoastRock, natural: Vector3) -> (Vector3, Vector3) {
    let scale = rock.size.y / natural.y.max(1e-3);
    let near =
        |want: f32, has: f32| has * scale * (want / (has * scale).max(1e-3)).clamp(0.75, 1.4);
    let turn = rock.orientation();
    if natural.z > natural.x {
        // Its Z along the cliff and its X toward the water: a quarter
        // turn more about Y, and leaned about Z instead of X.
        let size = Vector3::new(
            near(rock.size.z, natural.x),
            rock.size.y,
            near(rock.size.x, natural.z),
        );
        (size, Vector3::new(0.0, turn.y + 90.0, -rock.lean))
    } else {
        let size = Vector3::new(
            near(rock.size.x, natural.x),
            rock.size.y,
            near(rock.size.z, natural.z),
        );
        (size, Vector3::new(turn.x, turn.y, turn.z))
    }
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
    /// Stands rocks on the cliff `made` just shaped as `planned` into
    /// `terrain`, in a new [`CLIFF_ROCKS`] model, after taking away the
    /// rocks an earlier cliff stood within its band (shaping it again
    /// doesn't pile them up). Writes the pieces' models into the project
    /// the first time. How many it stood.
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
        let mut files: HashMap<u32, DebrisFiles> = HashMap::new();
        for rock in &rocks {
            let (variant, stem, recipe) = piece_for(rock);
            if files.contains_key(&variant) {
                continue;
            }
            match debris_files_named(&project, &stem, || recipe) {
                Ok(made) => {
                    files.insert(variant, made);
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
        let mut stood = 0;
        for rock in &rocks {
            let (variant, ..) = piece_for(rock);
            let Some(piece) = files.get(&variant) else {
                continue;
            };
            let Ok(part) = self.world.create(ClassName::MeshPart) else {
                continue;
            };
            let (size, turn) = fit(rock, piece.size);
            let middle = Vector3::new(rock.middle.x, rock.middle.y, rock.middle.z);
            let _ = self.world.set_name(part, "Cliff Rock");
            for (name, value) in
                super::super::debris::piece_properties(piece.mesh_id.clone(), Kind::Outcrop, size)
            {
                let _ = self.world.set_property(part, name, value);
            }
            let _ = self
                .world
                .set_property(part, "Position", Value::Vector3(middle));
            let _ = self
                .world
                .set_property(part, "Orientation", Value::Vector3(turn));
            let _ = self.world.set_parent(part, Some(model));
            stood += 1;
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
