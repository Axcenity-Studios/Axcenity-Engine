//! Annotations and dimensions in the world (engineering toolkit M9,
//! `docs/editor/annotations.md`): review pins and measured lines that are
//! saved with the world and shared like any Instance, shown only while
//! editing.
//!
//! An `Annotation` is a pin at `Position`, about `Adornee` when it's set,
//! with a short `Label`, a longer `Text`, a `Status`
//! (`Enum.AnnotationStatus`), a `Color`, free `Metadata` (JSON text for
//! tools and scripts), and who made it when (`Author`, `Created`). A
//! `Dimension` is a measured line from `Start` to `End`, drawn `Offset`
//! away from them, labelled with its length in the shown unit or its own
//! `Text`. The editor keeps both in the Workspace's [`FOLDER`].

use crate::{ClassName, InstanceId, Value, World};

/// The folder in the Workspace that new annotations and dimensions go in.
pub const FOLDER: &str = "Annotations";

/// Where a review stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Open,
    InProgress,
    Resolved,
}

impl Status {
    pub const NAMES: [&'static str; 3] = ["Open", "InProgress", "Resolved"];

    pub fn from_name(name: &str) -> Option<Status> {
        match name {
            "Open" => Some(Status::Open),
            "InProgress" => Some(Status::InProgress),
            "Resolved" => Some(Status::Resolved),
            _ => None,
        }
    }
}

/// A pin, as the editor draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub id: InstanceId,
    pub position: [f32; 3],
    pub label: String,
    pub status: Status,
    pub color: [f32; 3],
    pub adornee: Option<InstanceId>,
}

/// A dimension line, as the editor draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: InstanceId,
    pub start: [f32; 3],
    pub end: [f32; 3],
    pub offset: [f32; 3],
    /// Its own text, or `None` for its length.
    pub text: Option<String>,
    pub color: [f32; 3],
}

impl Line {
    /// How long it is, in units.
    pub fn length(&self) -> f32 {
        let d = [0, 1, 2].map(|i| self.end[i] - self.start[i]);
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    }
}

fn vector(instance: &crate::Instance, name: &str) -> [f32; 3] {
    instance
        .property(name)
        .and_then(Value::as_vector3)
        .map_or([0.0; 3], |v| [v.x, v.y, v.z])
}

fn color(instance: &crate::Instance) -> [f32; 3] {
    instance
        .property("Color")
        .and_then(Value::as_color3)
        .map_or([1.0; 3], |c| [c.r, c.g, c.b])
}

fn text(instance: &crate::Instance, name: &str) -> String {
    instance
        .property(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Every Annotation in the Workspace, in tree order.
pub fn pins(world: &World) -> Vec<Pin> {
    world
        .descendants_iter(world.workspace())
        .filter_map(|id| {
            let instance = world.get(id)?;
            (instance.class() == ClassName::Annotation).then(|| Pin {
                id,
                position: vector(instance, "Position"),
                label: text(instance, "Label"),
                status: match instance.property("Status") {
                    Some(Value::EnumItem(item)) => Status::from_name(&item.item),
                    _ => None,
                }
                .unwrap_or_default(),
                color: color(instance),
                adornee: instance.property("Adornee").and_then(Value::as_instance),
            })
        })
        .collect()
}

/// Every Dimension in the Workspace, in tree order.
pub fn lines(world: &World) -> Vec<Line> {
    world
        .descendants_iter(world.workspace())
        .filter_map(|id| {
            let instance = world.get(id)?;
            (instance.class() == ClassName::Dimension).then(|| {
                let own = text(instance, "Text");
                Line {
                    id,
                    start: vector(instance, "Start"),
                    end: vector(instance, "End"),
                    offset: vector(instance, "Offset"),
                    text: (!own.is_empty()).then_some(own),
                    color: color(instance),
                }
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "annotations_tests.rs"]
mod tests;
