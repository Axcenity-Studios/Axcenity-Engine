//! Review pins and dimensions (`docs/editor/annotations.md`): Pin puts an
//! Annotation above the selected object (about it) or where the view is
//! centred, and Keep as Dimensions turns the Measure tool's path into
//! Dimension lines. Each is one undo step, in the Workspace's Annotations
//! folder.

use axcenity_core::annotations::FOLDER;
use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_locale::{tr, tr_args};
use axcenity_render::glam::Vec3;

use super::*;

/// How far above an object's box a pin about it stands, in units.
const PIN_LIFT: f32 = 0.5;

fn tidy(v: Vec3) -> Vector3 {
    let round = |x: f32| (x * 1000.0).round() / 1000.0 + 0.0;
    Vector3::new(round(v.x), round(v.y), round(v.z))
}

/// Now in UTC, as `YYYY-MM-DDTHH:MM:SSZ`.
pub(crate) fn created_now() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Where a pin about `id` stands: just above the middle of its top, from
/// its box (`scene::instance_box`).
pub(crate) fn above(world: &axcenity_core::World, id: InstanceId) -> Option<Vec3> {
    let transform = axcenity_scene::instance_box(world, id)?;
    let top = (0..8)
        .map(|corner| {
            let half = |bit: i32| if corner & bit == 0 { -0.5 } else { 0.5 };
            transform
                .transform_point3(Vec3::new(half(1), half(2), half(4)))
                .y
        })
        .fold(f32::MIN, f32::max);
    let middle = transform.transform_point3(Vec3::ZERO);
    Some(Vec3::new(middle.x, top + PIN_LIFT, middle.z))
}

impl EditorApp {
    /// Who new pins are by: the signed-in account's name, else this
    /// computer's user.
    fn author(&self) -> String {
        if let Some(me) = &self.cloud.me {
            return me.name.clone();
        }
        if let Some(Some(account)) = &self.cloud.account {
            return account.username.clone();
        }
        std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .unwrap_or_default()
    }

    /// Pin: an Annotation above the selected object, about it, or where
    /// the view is centred with nothing selected. Selected, so its Label
    /// and Text can be typed in Properties.
    pub(super) fn add_pin(&mut self) -> Option<InstanceId> {
        let about = self
            .selected
            .filter(|&id| id != self.world.workspace() && self.world.get(id).is_some());
        let at = match about.and_then(|id| above(&self.world, id)) {
            Some(at) => at,
            None => {
                let spot = self.viewport.spawn_spot(&self.world);
                spot.point + spot.normal * PIN_LIFT
            }
        };
        let before = self.world.clone();
        let folder = self.annotations_folder();
        let pin = self.world.create(ClassName::Annotation).ok()?;
        let name = tree::unique_name(&self.world, folder, "Pin");
        let _ = self.world.set_name(pin, &name);
        let set = |world: &mut axcenity_core::World, property: &str, value: Value| {
            let _ = world.set_property(pin, property, value);
        };
        set(&mut self.world, "Position", Value::Vector3(tidy(at)));
        let adornee = about.filter(|id| {
            self.world
                .get(*id)
                .is_some_and(|instance| instance.class() != ClassName::Annotation)
        });
        set(&mut self.world, "Adornee", Value::Instance(adornee));
        let author = self.author();
        set(&mut self.world, "Author", Value::String(author));
        set(&mut self.world, "Created", Value::String(created_now()));
        let _ = self.world.set_parent(pin, Some(folder));
        self.history
            .record_world(&mut self.world, format!("Add {name}"), before);
        self.history.seal();
        self.select_from_viewport(Some(pin));
        self.output.info(tr(
            "Pinned. Type its Label and Text in Properties; set Status to Resolved when it's done.",
        ));
        Some(pin)
    }

    /// Keep as Dimensions: a Dimension for each segment of the Measure
    /// tool's path (and the closing one of a closed path), as one undo
    /// step. Returns how many.
    pub(super) fn keep_dimensions(&mut self) -> usize {
        let Some(tool) = &self.measure_tool else {
            self.output
                .info(tr("Turn on Measure and click two or more points first."));
            return 0;
        };
        let points = tool.points.clone();
        let closed = tool.closed;
        if points.len() < 2 {
            self.output
                .info(tr("Turn on Measure and click two or more points first."));
            return 0;
        }
        let mut segments: Vec<(Vec3, Vec3)> = points.windows(2).map(|w| (w[0], w[1])).collect();
        if closed && points.len() > 2 {
            segments.push((points[points.len() - 1], points[0]));
        }
        let before = self.world.clone();
        let folder = self.annotations_folder();
        for (start, end) in &segments {
            let Ok(line) = self.world.create(ClassName::Dimension) else {
                continue;
            };
            let name = tree::unique_name(&self.world, folder, "Dimension");
            let _ = self.world.set_name(line, &name);
            let _ = self
                .world
                .set_property(line, "Start", Value::Vector3(tidy(*start)));
            let _ = self
                .world
                .set_property(line, "End", Value::Vector3(tidy(*end)));
            let _ = self.world.set_parent(line, Some(folder));
        }
        let count = segments.len();
        let label = if count == 1 {
            tr("Keep a Dimension").to_string()
        } else {
            tr_args("Keep {count} Dimensions", &[("count", &count.to_string())])
        };
        self.history.record_world(&mut self.world, label, before);
        self.history.seal();
        count
    }

    /// The Workspace's Annotations folder, made if there isn't one yet
    /// (within the step being recorded).
    fn annotations_folder(&mut self) -> InstanceId {
        let workspace = self.world.workspace();
        let found = self.world.get(workspace).and_then(|w| {
            w.children().iter().copied().find(|&child| {
                self.world
                    .get(child)
                    .is_some_and(|c| c.class() == ClassName::Folder && c.name() == FOLDER)
            })
        });
        if let Some(folder) = found {
            return folder;
        }
        let folder = self
            .world
            .create(ClassName::Folder)
            .expect("folders can be made");
        let _ = self.world.set_name(folder, FOLDER);
        let _ = self.world.set_parent(folder, Some(workspace));
        folder
    }
}

#[cfg(test)]
#[path = "annotations_tests.rs"]
mod tests;
