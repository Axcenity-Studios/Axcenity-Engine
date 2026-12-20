//! A selected Fracture's pieces and connections, drawn over the view
//! (advanced physics AP3d): a line between each two pieces that share a
//! face, a dot on each piece, and a ring on the pieces that stand on an
//! anchored part (its supports). What a Progressive Fracture breaks along,
//! shown before Play. Nothing is drawn while playing or for a Fracture
//! that hasn't been generated.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Instance, InstanceId, Value, Vector3, World};
use axcenity_physics::{FractureConnections, fracture_connections};
use axcenity_render::glam::Vec3;
use eframe::egui;

use crate::screen::Screen;
use crate::theme::overlay;

/// The connections of the last Fracture shown, kept until it or its part
/// changes, or a file is loaded again (reading them reads the pieces file).
#[derive(Clone, Default)]
pub struct FractureView {
    kept: Option<(Key, Option<FractureConnections>)>,
}

/// What the connections depend on.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    fracture: InstanceId,
    pieces_id: String,
    part: InstanceId,
    pose: [Option<Vector3>; 3],
    shape: Option<Value>,
    assets: u64,
}

impl Key {
    fn of(world: &World, assets: &Assets, fracture: InstanceId) -> Option<Self> {
        let instance = world.get(fracture)?;
        let part_id = instance.parent()?;
        let part = world.get(part_id)?;
        let vector = |name| part.property(name).and_then(Value::as_vector3);
        Some(Self {
            fracture,
            pieces_id: instance
                .property("PiecesId")
                .and_then(Value::as_str)?
                .to_owned(),
            part: part_id,
            pose: [vector("Position"), vector("Orientation"), vector("Size")],
            shape: part.property("Shape").cloned(),
            assets: assets.generation(),
        })
    }
}

impl FractureView {
    /// The connections of the Fracture `fracture`, read again only when
    /// something they depend on changed.
    pub fn connections(
        &mut self,
        world: &World,
        assets: &Assets,
        fracture: InstanceId,
    ) -> Option<&FractureConnections> {
        let key = Key::of(world, assets, fracture)?;
        if self.kept.as_ref().is_none_or(|(kept, _)| *kept != key) {
            let read = fracture_connections(world, assets, fracture);
            self.kept = Some((key, read));
        }
        self.kept.as_ref()?.1.as_ref()
    }
}

/// The Fracture to show for `selection`: a selected Fracture, or the one in
/// a selected part. The first one found, in selection order.
pub fn shown(world: &World, selection: &[InstanceId]) -> Option<InstanceId> {
    let is_fracture = |id: InstanceId| {
        world
            .get(id)
            .is_some_and(|instance| instance.class() == ClassName::Fracture)
    };
    selection.iter().find_map(|&id| {
        if is_fracture(id) {
            return Some(id);
        }
        world
            .get(id)
            .map(Instance::children)?
            .iter()
            .copied()
            .find(|&child| is_fracture(child))
    })
}

/// At most this many Fractures are drawn for a selection at once (a big
/// Model made breakable can have hundreds of parts).
pub const MOST_SHOWN: usize = 64;

/// Every Fracture to show for `selection`: [`shown`]'s, and for a selected
/// Model or Folder each Fracture in the parts below it, so a Model just
/// made breakable shows its pieces without picking a part. In selection
/// order, each once, at most [`MOST_SHOWN`].
pub fn all_shown(world: &World, selection: &[InstanceId]) -> Vec<InstanceId> {
    let mut found = Vec::new();
    for &id in selection {
        let Some(instance) = world.get(id) else {
            continue;
        };
        let more = if matches!(instance.class(), ClassName::Model | ClassName::Folder) {
            world.all_below(id, |class| class == ClassName::Fracture)
        } else {
            shown(world, &[id]).into_iter().collect()
        };
        for fracture in more {
            if found.len() == MOST_SHOWN {
                return found;
            }
            if !found.contains(&fracture) {
                found.push(fracture);
            }
        }
    }
    found
}

/// Draws `view`: links first, then the pieces over them.
pub fn paint(painter: &egui::Painter, screen: &Screen, view: &FractureConnections) {
    let at = |piece: u32| {
        view.pieces
            .get(piece as usize)
            .map(|p| Vec3::new(p.x, p.y, p.z))
    };
    let link = egui::Stroke::new(1.5, overlay::SELECTED.gamma_multiply(0.7));
    for &(a, b) in &view.links {
        if let (Some(a), Some(b)) = (at(a), at(b))
            && let Some(line) = screen.line(a, b)
        {
            painter.line_segment(line, link);
        }
    }
    for index in 0..view.pieces.len() as u32 {
        if let Some(point) = at(index).and_then(|p| screen.point(p)) {
            painter.circle_filled(point, 2.5, overlay::SELECTED);
        }
    }
    let support = egui::Stroke::new(2.0, overlay::ATTACHMENT);
    for &piece in &view.supports {
        if let Some(point) = at(piece).and_then(|p| screen.point(p)) {
            painter.circle_stroke(point, 6.0, support);
        }
    }
}

/// One line for Properties: how many pieces, connections and supports, or
/// what to do when the pieces have no connections.
pub fn summary(view: &FractureConnections) -> String {
    if !view.connected {
        return format!(
            "{} pieces, without connections: Generate again to break them a little at a time",
            view.pieces.len()
        );
    }
    let supports = match view.supports.len() {
        0 => "no supports (nothing anchored under it)".to_owned(),
        1 => "1 support".to_owned(),
        n => format!("{n} supports"),
    };
    format!(
        "{} pieces, {} connections, {supports}",
        view.pieces.len(),
        view.links.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selected_part_shows_its_fracture() {
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        let other = world.create(ClassName::Part).unwrap();
        world.set_parent(other, Some(world.workspace())).unwrap();
        assert_eq!(shown(&world, &[part]), None);
        let fracture = world.create(ClassName::Fracture).unwrap();
        world.set_parent(fracture, Some(part)).unwrap();
        assert_eq!(shown(&world, &[other, part]), Some(fracture));
        assert_eq!(shown(&world, &[fracture]), Some(fracture));
    }

    #[test]
    fn a_selected_model_shows_every_fracture_in_its_parts() {
        let mut world = World::new();
        let model = world.create(ClassName::Model).unwrap();
        world.set_parent(model, Some(world.workspace())).unwrap();
        let mut fractures = Vec::new();
        for _ in 0..3 {
            let part = world.create(ClassName::Part).unwrap();
            world.set_parent(part, Some(model)).unwrap();
            let fracture = world.create(ClassName::Fracture).unwrap();
            world.set_parent(fracture, Some(part)).unwrap();
            fractures.push(fracture);
        }
        assert_eq!(shown(&world, &[model]), None, "one part's, as before");
        let mut all = all_shown(&world, &[model, fractures[1]]);
        all.sort();
        fractures.sort();
        assert_eq!(all, fractures);
    }

    #[test]
    fn the_summary_says_what_holds_it_or_what_to_do() {
        let view = FractureConnections {
            pieces: vec![Vector3::new(0.0, 0.0, 0.0); 3],
            links: vec![(0, 1), (1, 2)],
            supports: vec![0],
            connected: true,
        };
        assert_eq!(summary(&view), "3 pieces, 2 connections, 1 support");
        let old = FractureConnections {
            connected: false,
            ..view
        };
        assert!(summary(&old).contains("Generate again"));
    }
}
