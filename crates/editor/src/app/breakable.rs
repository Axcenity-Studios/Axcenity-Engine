//! Make Breakable (destruction D2): parts, or every part in a Model, get a
//! Fracture set up for their Material (`core::breakable`: glass shatters,
//! wood snaps, brick crumbles) with its pieces cut, and the welds and
//! joints between them get the strength of what they join, so a structure
//! comes apart at its joints. One undo step.
//!
//! [`EditorApp::refresh_fractures`] keeps every Fracture's pieces up to
//! date while editing: one with none yet gets them, and one whose part or
//! settings changed since its pieces were cut (`mesh_edit::signature`,
//! saved in its `.fracture.json`) gets them again, once the change has
//! settled. Never an undo step: only the settings are.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use axcenity_assets::{FractureGraph, fracture_graph_path};
use axcenity_core::{Instance, Material, Value, Vector3, breakable};

use super::*;

/// How long a Fracture's part or settings must stay as they are before its
/// pieces are cut again: dragging a part's size cuts once, at the end.
pub(super) const SETTLE: Duration = Duration::from_millis(400);

/// What changed since each Fracture's pieces were cut, and since when.
#[derive(Default)]
pub(crate) struct FractureRefresh {
    /// By Fracture: what its pieces were cut for (read from its
    /// `.fracture.json` once, then kept), or `None` if they weren't made
    /// by a version that says (left alone).
    pub(super) made_for: BTreeMap<InstanceId, (String, Option<String>)>,
    /// By Fracture: what it is now, and since when, while it differs.
    pub(super) changed: BTreeMap<InstanceId, (String, Instant)>,
}

/// Whether Make Breakable is offered for `id`: a part with no Fracture, or
/// a Model or Folder with such a part in it.
pub(crate) fn can_make_breakable(world: &World, id: InstanceId) -> bool {
    !breakable_parts(world, &[id]).is_empty()
}

/// Whether `id` is breakable already, with nothing left for Make Breakable
/// to set up: a part with a Fracture, or a Model or Folder whose parts all
/// have theirs. The Explorer then shows Make Breakable greyed out, so the
/// menu keeps its shape (an item missing moved the next one, Report a Bug,
/// under the pointer).
pub(crate) fn already_breakable(world: &World, id: InstanceId) -> bool {
    !can_make_breakable(world, id)
        && world.get(id).is_some_and(|instance| {
            let class = instance.class();
            (class.is_base_part() || matches!(class, ClassName::Model | ClassName::Folder))
                && !world
                    .all_below(id, |class| class == ClassName::Fracture)
                    .is_empty()
        })
}

/// The parts Make Breakable would set up for `ids`: each one that's a Part
/// or MeshPart, and the ones below each Model or Folder, without a
/// Fracture of their own yet. In order, each once.
fn breakable_parts(world: &World, ids: &[InstanceId]) -> Vec<InstanceId> {
    let mut parts = BTreeSet::new();
    for &id in ids {
        let Some(instance) = world.get(id) else {
            continue;
        };
        let below = if instance.class().is_base_part() {
            vec![id]
        } else if matches!(instance.class(), ClassName::Model | ClassName::Folder) {
            world.all_below(id, |class| class.is_base_part())
        } else {
            Vec::new()
        };
        for part in below {
            if fits(world, part) {
                parts.insert(part);
            }
        }
    }
    parts.into_iter().collect()
}

/// A Part or MeshPart (not a Terrain, a seat or a wheel) with no Fracture.
fn fits(world: &World, part: InstanceId) -> bool {
    let Some(instance) = world.get(part) else {
        return false;
    };
    matches!(instance.class(), ClassName::Part | ClassName::MeshPart)
        && !instance.children().iter().any(|&child| {
            world
                .get(child)
                .is_some_and(|child| child.class() == ClassName::Fracture)
        })
}

/// A Vector3 property, if it's there.
fn vector(instance: &Instance, name: &str) -> Option<Vector3> {
    instance.property(name).and_then(Value::as_vector3)
}

/// The box a part fills in the world: its middle and half size, turned.
fn world_box(world: &World, part: InstanceId) -> Option<([f32; 3], [f32; 3])> {
    let instance = world.get(part)?;
    let (position, size) = (vector(instance, "Position")?, vector(instance, "Size")?);
    let turn = vector(instance, "Orientation").unwrap_or_default();
    let [x, y, z] = [turn.x, turn.y, turn.z].map(f32::to_radians);
    // Turned Y, then X, then Z (as Orientation is).
    let (sx, cx, sy, cy, sz, cz) = (x.sin(), x.cos(), y.sin(), y.cos(), z.sin(), z.cos());
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    let times = |a: [[f32; 3]; 3], b: [[f32; 3]; 3]| {
        let mut m = [[0.0; 3]; 3];
        for (i, row) in m.iter_mut().enumerate() {
            for (j, cell) in row.iter_mut().enumerate() {
                *cell = (0..3).map(|k| a[i][k] * b[k][j]).sum();
            }
        }
        m
    };
    let r = times(times(ry, rx), rz);
    let half = [size.x / 2.0, size.y / 2.0, size.z / 2.0].map(f32::abs);
    let reach = [0, 1, 2].map(|i| (0..3).map(|j| r[i][j].abs() * half[j]).sum::<f32>());
    Some(([position.x, position.y, position.z], reach))
}

/// About how much face two parts touch over: the overlap of their boxes'
/// two largest sides, or a quarter of the smaller part's smallest face if
/// they don't overlap (a weld across a gap).
fn touching_area(world: &World, a: InstanceId, b: InstanceId) -> f32 {
    let (Some((ca, ha)), Some((cb, hb))) = (world_box(world, a), world_box(world, b)) else {
        return 1.0;
    };
    let mut overlap = [0, 1, 2].map(|i| {
        let low = (ca[i] - ha[i]).max(cb[i] - hb[i]);
        let high = (ca[i] + ha[i]).min(cb[i] + hb[i]);
        (high - low).max(0.0)
    });
    overlap.sort_by(f32::total_cmp);
    let area = overlap[1] * overlap[2];
    if area > 0.01 {
        return area;
    }
    let smallest = |h: [f32; 3]| {
        let mut sides = h.map(|half| 2.0 * half);
        sides.sort_by(f32::total_cmp);
        sides[0] * sides[1]
    };
    0.25 * smallest(ha).min(smallest(hb))
}

fn material_of(world: &World, part: InstanceId) -> Material {
    world
        .get(part)
        .and_then(|part| part.property("Material"))
        .and_then(Value::as_material)
        .unwrap_or(Material::Plastic)
}

impl EditorApp {
    /// Make Breakable on `ids` (from the Explorer or the viewport): sets up
    /// a Fracture for each part (see the module), cuts its pieces, and
    /// gives the welds and joints at those parts the strength of what they
    /// join, as one undo step. Says in Output what it did or why it
    /// couldn't.
    pub(super) fn make_breakable(&mut self, ids: Vec<InstanceId>) {
        if self.playing() {
            return;
        }
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output
                .warning("Open or save a project first: the pieces are saved in it.");
            return;
        };
        let parts = breakable_parts(&self.world, &ids);
        if parts.is_empty() {
            self.output.warning(
                "Nothing to make breakable: pick parts, or a Model with parts, that don't have \
                 a Fracture yet.",
            );
            return;
        }
        let before = self.world.clone();
        let mut made = 0;
        let mut problems = Vec::new();
        for (index, &part) in parts.iter().enumerate() {
            match self.set_up_fracture(&folder, part, index as u32 + 1) {
                Ok(()) => made += 1,
                Err(why) => problems.push(why),
            }
        }
        let joints = strengthen_joints(&mut self.world, &parts);
        if made == 0 {
            self.world = before;
            for problem in problems {
                self.output.error(problem);
            }
            return;
        }
        let label = if made == 1 {
            "Make Breakable".to_owned()
        } else {
            format!("Make {made} Parts Breakable")
        };
        self.history.record_world(&mut self.world, label, before);
        self.history.seal();
        let joints = match joints {
            0 => String::new(),
            1 => " 1 weld or joint between them breaks under load too.".to_owned(),
            n => format!(" {n} welds and joints between them break under load too."),
        };
        self.output.info(format!(
            "Made {made} part{} breakable, each by its Material: glass and ice shatter, wood, \
             brick, stone and metal break a piece at a time and fall where nothing holds them \
             up, and weight and hits break them.{joints} Put Attachments in a Fracture to mark \
             weak spots.",
            if made == 1 { "" } else { "s" },
        ));
        for problem in problems {
            self.output.warning(problem);
        }
    }

    /// A Fracture in `part` set up for its Material and size, with its
    /// pieces cut.
    fn set_up_fracture(
        &mut self,
        folder: &std::path::Path,
        part: InstanceId,
        seed: u32,
    ) -> Result<(), String> {
        let instance = self
            .world
            .get(part)
            .ok_or_else(|| "The part has gone".to_owned())?;
        let name = instance.name().to_owned();
        let size = vector(instance, "Size").unwrap_or(Vector3::new(4.0, 1.0, 2.0));
        let shape = instance.property("Shape").and_then(Value::as_part_type);
        let material = material_of(&self.world, part);
        let fracture = self
            .world
            .create(ClassName::Fracture)
            .map_err(|err| format!("Couldn't make {name} breakable: {err:#}"))?;
        for (property, value) in breakable::properties(material, size, shape, seed) {
            let _ = self.world.set_property(fracture, property, value);
        }
        let _ = self.world.set_parent(fracture, Some(part));
        match axcenity_mesh_edit::generate(&self.world, &self.assets, folder, fracture) {
            Ok(path) => {
                let _ = self
                    .world
                    .set_property(fracture, "PiecesId", Value::String(path));
                Ok(())
            }
            Err(why) => {
                let _ = self.world.destroy(fracture);
                Err(format!("Couldn't make {name} breakable: {why}"))
            }
        }
    }

    /// Cuts the pieces of every Fracture that has none, or whose part or
    /// settings changed since they were cut (see the module), once the
    /// change has settled. Called every frame while editing; not during
    /// Play, a drag, or without a project.
    pub(super) fn refresh_fractures(&mut self) {
        if self.play.is_some() || self.viewport.is_dragging() {
            return;
        }
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let fractures: Vec<InstanceId> = self.world.all_of(ClassName::Fracture).collect();
        let refresh = &mut self.fracture_refresh;
        refresh.made_for.retain(|id, _| self.world.contains(*id));
        refresh.changed.retain(|id, _| self.world.contains(*id));
        let mut due = Vec::new();
        for fracture in fractures {
            let Some(now) = axcenity_mesh_edit::signature(&self.world, fracture) else {
                continue;
            };
            let pieces_id = self
                .world
                .get(fracture)
                .and_then(|f| f.property("PiecesId"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let made_for = if pieces_id.is_empty() {
                // Not cut yet: cut it.
                Some(String::new())
            } else {
                let known = refresh
                    .made_for
                    .get(&fracture)
                    .filter(|(file, _)| *file == pieces_id)
                    .map(|(_, made_for)| made_for.clone());
                known.unwrap_or_else(|| {
                    let read = read_made_for(&folder, &pieces_id);
                    refresh
                        .made_for
                        .insert(fracture, (pieces_id.clone(), read.clone()));
                    read
                })
            };
            // Pieces from before their files said what they were cut for
            // are left as they are: Generate makes them anew.
            let Some(made_for) = made_for else {
                continue;
            };
            if made_for == now {
                refresh.changed.remove(&fracture);
                continue;
            }
            match refresh.changed.get(&fracture) {
                Some((seen, since)) if *seen == now => {
                    if since.elapsed() >= SETTLE {
                        due.push(fracture);
                    }
                }
                _ => {
                    refresh.changed.insert(fracture, (now, Instant::now()));
                }
            }
        }
        for fracture in due {
            self.fracture_refresh.changed.remove(&fracture);
            match axcenity_mesh_edit::generate(&self.world, &self.assets, &folder, fracture) {
                Ok(path) => {
                    let made_for = axcenity_mesh_edit::signature(&self.world, fracture);
                    self.fracture_refresh
                        .made_for
                        .insert(fracture, (path.clone(), made_for));
                    let unchanged = self
                        .world
                        .get(fracture)
                        .and_then(|f| f.property("PiecesId"))
                        .and_then(Value::as_str)
                        == Some(path.as_str());
                    if !unchanged {
                        // Its first pieces: the file it names, set as the
                        // spline generators set what they make.
                        self.world.unrecorded(|world| {
                            let _ = world.set_property(fracture, "PiecesId", Value::String(path));
                        });
                    }
                }
                Err(why) => {
                    // Say it once; it's tried again when something changes.
                    let now = axcenity_mesh_edit::signature(&self.world, fracture);
                    self.fracture_refresh
                        .made_for
                        .insert(fracture, (String::new(), now));
                    self.output.warning(why);
                }
            }
        }
    }
}

/// What the pieces file `pieces_id` was cut for, from its `.fracture.json`:
/// `None` if it doesn't say (made before destruction D2) or can't be read.
fn read_made_for(folder: &std::path::Path, pieces_id: &str) -> Option<String> {
    let path = fracture_graph_path(pieces_id)?;
    let text = std::fs::read_to_string(folder.join(path)).ok()?;
    let graph = FractureGraph::from_json(&text).ok()?;
    (!graph.made_for.is_empty()).then_some(graph.made_for)
}

/// Gives each weld and joint at one of `parts` whose `BreakForce` and
/// `BreakTorque` are both 0 the strength of what it joins
/// (`breakable::joint_strength`). Returns how many it set.
fn strengthen_joints(world: &mut World, parts: &[InstanceId]) -> usize {
    let parts: BTreeSet<InstanceId> = parts.iter().copied().collect();
    let joints: Vec<InstanceId> = world.all_below(world.workspace(), |class| {
        class == ClassName::WeldConstraint || class.is_joint()
    });
    let mut set = 0;
    for joint in joints {
        let Some(instance) = world.get(joint) else {
            continue;
        };
        // A weld joins its Part0 and Part1; a joint the parts its
        // Attachments are in.
        let end = |name| match instance.property(name) {
            Some(Value::Instance(Some(id))) => world.get(*id).and_then(|end| match end.class() {
                ClassName::Attachment => end.parent(),
                _ => Some(*id),
            }),
            _ => None,
        };
        let ends = if instance.class() == ClassName::WeldConstraint {
            (end("Part0"), end("Part1"))
        } else {
            (end("Attachment0"), end("Attachment1"))
        };
        let (Some(a), Some(b)) = ends else {
            continue;
        };
        if !parts.contains(&a) && !parts.contains(&b) {
            continue;
        }
        let number = |name| instance.property(name).and_then(Value::as_number);
        if number("BreakForce").is_none()
            || number("BreakForce") != Some(0.0)
            || number("BreakTorque") != Some(0.0)
        {
            continue;
        }
        let area = touching_area(world, a, b);
        let (force, torque) =
            breakable::joint_strength(material_of(world, a), material_of(world, b), area);
        let _ = world.set_property(joint, "BreakForce", Value::Number(force));
        let _ = world.set_property(joint, "BreakTorque", Value::Number(torque));
        set += 1;
    }
    set
}
