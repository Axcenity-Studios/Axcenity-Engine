//! Making a solid from a finished sketch: the Sketch panel's Extrude, Cut,
//! Sweep, Revolve and Loft. Drawing never makes one; the user picks what to
//! make once the sketch is ready, and it stays open to adjust until kept
//! (`super::super::shaping`). With several shapes, a new feature is made
//! from the picked one (its `Shapes`); Cut starts shallow, with Through
//! all to go right through what the sketch is on.

use axcenity_core::{ClassName, InstanceId, Value};
use axcenity_procedural::plan_sketches;
use axcenity_procedural::sketch as sketches;

use super::*;

/// How deep a new Cut goes when what it's on is thicker than twice this,
/// in units: a hole, not right through by accident.
const FIRST_CUT_DEPTH: f64 = 1.0;

impl EditorApp {
    /// `class` (an Extrude, Sweep, Revolve or Loft) added to `sketch`, made
    /// from the picked shape when the sketch has several, selected, and left
    /// open to adjust. A `cut` Extrude cuts into what the sketch is on.
    pub(in crate::app) fn make_from_sketch(
        &mut self,
        sketch: InstanceId,
        class: ClassName,
        cut: bool,
    ) {
        let shapes = self.picked_shapes_of(sketch);
        self.begin_shaping(sketch);
        let base = if cut { "Cut" } else { class.as_str() };
        let name = tree::unique_name(&self.world, sketch, base);
        let id = self
            .world
            .create(class)
            .expect("sketch features can be made");
        self.world.set_name(id, &name).expect("just made");
        if let Some(shapes) = &shapes {
            let _ = self
                .world
                .set_property(id, "Shapes", Value::String(shapes.clone()));
        }
        if cut {
            let thick = self.thickness_under(sketch);
            let depth = match thick {
                Some(thick) if thick < FIRST_CUT_DEPTH * 2.0 => thick / 2.0,
                _ => FIRST_CUT_DEPTH,
            };
            let _ = self.world.set_property(id, "Distance", number(-depth));
            let _ = self
                .world
                .set_property(id, "Operation", item("ExtrudeOperation", "Cut"));
        }
        self.place_in_sketch(sketch, vec![id], format!("Add {name}"));
        self.select_from_viewport(Some(id));
    }

    /// The `Shapes` a new feature of `sketch` gets: the picked shape's name
    /// when the sketch has more than one outermost shape, else none (every
    /// shape).
    pub(super) fn picked_shapes_of(&self, sketch: InstanceId) -> Option<String> {
        let outlines = sketches::outlines(&self.world, sketch);
        let closed: Vec<&(InstanceId, Vec<DVec2>)> =
            outlines.iter().filter(|(_, o)| o.len() >= 3).collect();
        let outer = closed
            .iter()
            .filter(|(id, o)| {
                !closed.iter().any(|(other, around)| {
                    other != id && axcenity_mesh_edit::profile::contains(around, o[0])
                })
            })
            .count();
        if outer < 2 {
            return None;
        }
        let picked = crate::viewport::sketch::sized_profile(&self.world, sketch, self.selected)?;
        Some(self.world.get(picked)?.name().to_owned())
    }

    /// How thick what `sketch` lies on is, straight through under the
    /// middle of its shapes, in units: the part or floor plan wall or floor
    /// right under its plane. `None` with nothing there.
    pub(super) fn thickness_under(&self, sketch: InstanceId) -> Option<f64> {
        let points: Vec<DVec2> = sketches::outlines(&self.world, sketch)
            .into_iter()
            .flat_map(|(_, o)| o)
            .collect();
        if points.is_empty() {
            return None;
        }
        let middle = points.iter().copied().sum::<DVec2>() / points.len() as f64;
        let (host, anchor, up) = crate::viewport::pull::host_under(&self.world, sketch, middle);
        let host = host?;
        // From far below, looking up at it alone: where its underside is.
        const FAR: f32 = 10_000.0;
        let ray = axcenity_scene::Ray {
            origin: anchor - up * FAR,
            direction: up,
        };
        let world = &self.world;
        let plan = plan_sketches::item_of(world, host) == Some(host);
        let hit = axcenity_scene::pick_hit_where(world, ray, |id| {
            if plan {
                plan_sketches::item_of(world, id) != Some(host)
            } else {
                id != host
            }
        })?;
        Some(f64::from(FAR - hit.distance).max(0.0))
    }

    /// Through all: the Cut `extrude` made as deep as what its sketch lies
    /// on is thick, so it goes right through.
    pub(in crate::app) fn cut_through_all(&mut self, extrude: InstanceId) {
        let Some(sketch) = sketches::sketch_of(&self.world, extrude) else {
            return;
        };
        match self.thickness_under(sketch) {
            Some(thick) if thick > 1e-4 => {
                // A hair more, so no skin is left at the bottom.
                self.set_sketch_property(extrude, "Distance", number(-(thick + 0.01)));
            }
            _ => self.output.info(
                "Through all: the sketch isn't on a part or wall, so there's nothing to cut \
                 through. Drag the arrow or type a depth instead.",
            ),
        }
    }

    /// Takes away `sketch` if nothing was drawn in it (a New Sketch left
    /// empty): the step that made it, if that's the newest, else as a step
    /// of its own.
    pub(super) fn drop_if_empty(&mut self, sketch: InstanceId) {
        let empty = self
            .world
            .get(sketch)
            .is_some_and(|s| s.class() == ClassName::Sketch && s.children().is_empty());
        if !empty {
            return;
        }
        let name = self.world.get(sketch).map_or("", |s| s.name()).to_owned();
        if self.viewport.sketch.placed == Some((sketch, self.history.top_step())) {
            let start = self.history.top_step().saturating_sub(1);
            for restored in self.history.take_back_above(&mut self.world, start) {
                self.apply_restored(restored);
            }
        } else {
            let before = self.world.clone();
            let _ = self.world.set_parent(sketch, None);
            let _ = self.world.destroy(sketch);
            self.history
                .record_world(&mut self.world, format!("Remove empty {name}"), before);
        }
        self.viewport.sketch.placed = None;
        if self.selected == Some(sketch) {
            self.select_from_viewport(None);
        }
        self.forget_selection_outside_tree();
        self.output.info(format!(
            "{name} had nothing drawn in it, so it was taken away."
        ));
    }
}
