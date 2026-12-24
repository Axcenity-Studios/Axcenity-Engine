//! Terrain ▸ Street kit: a street kit piece (`procedural::street_kit::KIT`)
//! standing on its own, as a StreetFixture. Inserted with a pole selected,
//! a new pole stands a span further along the line and its lines are
//! strung back to the selected one, so a row of poles is built by
//! inserting again and again; moving either pole afterwards takes its
//! lines with it (`docs/architecture/splines.md`, Street kit).

use axcenity_procedural::street_kit::{self, KIT, standing::Standing};
use axcenity_render::glam::{DVec3, Vec3};

use axcenity_locale::tr;

use super::*;
use crate::widgets::Tip;

/// How far along a new pole stands from the selected one: a road's
/// `UtilityPoleSpacing` (115 units, 40 m).
pub(in crate::app) const POLE_SPAN: f64 = 115.0;

/// The Street kit menu's pieces, by their group, each a button with its
/// line on what it is. Returns the piece picked.
pub(in crate::app) fn street_kit_items(ui: &mut egui::Ui) -> Option<&'static str> {
    let mut picked = None;
    let mut group = "";
    for piece in KIT {
        if piece.group != group {
            if !group.is_empty() {
                ui.separator();
            }
            group = piece.group;
            ui.label(
                egui::RichText::new(tr(group))
                    .size(theme::type_scale::SMALL)
                    .weak(),
            );
        }
        if ui
            .button(theme::menu_item(
                ui.ctx(),
                icons::LIGHTNING,
                tr(label(piece.name)),
            ))
            .tip(tr(piece.about))
            .clicked()
        {
            picked = Some(piece.name);
            ui.close();
        }
    }
    picked
}

/// A piece's name as the menu shows it.
pub(in crate::app) fn label(piece: &str) -> &'static str {
    match piece {
        "WoodUtilityPole" => "Wooden pole",
        "WoodUtilityPoleTransformer" => "Wooden pole with transformer",
        "ConcreteUtilityPole" => "Concrete pole",
        "ConcreteUtilityPoleTransformer" => "Concrete pole with transformer",
        "PadMountTransformer" => "Pad-mounted transformer",
        "TelecomPedestal" => "Telecom pedestal",
        "SpliceBox" => "Splice box",
        "FiberHandhole" => "Fiber handhole",
        "FireHydrant" => "Fire hydrant",
        "HydrantMarker" => "Blue hydrant marker",
        "ValveLid" => "Valve lid",
        "CurbPaintFireLane" => "Curb paint: FIRE LANE",
        "CurbPaintNoParking" => "Curb paint: NO PARKING",
        "BusShelter" => "Bus shelter",
        "BusStopSign" => "Bus stop sign",
        "ArrivalSign" => "Arrival sign",
        "BusStopPad" => "Bus stop pad",
        "LitterBin" => "Litter bin",
        "WheelStop" => "Wheel stop",
        "CartCorral" => "Cart corral",
        "PayStation" => "Pay station",
        "EvCharger" => "EV charger",
        "LotLight" => "Parking lot light",
        "SpeedHump" => "Speed hump",
        "SpeedTable" => "Speed table",
        "ClearanceBar" => "Clearance bar",
        "PipeGuard" => "Pipe guard",
        "RailCrossing" => "Railroad crossing",
        "CrossingSignal" => "Crossing signal, gate up",
        "CrossingSignalGateDown" => "Crossing signal, gate down",
        "RelayBungalow" => "Relay bungalow",
        _ => "Street piece",
    }
}

/// The StreetFixture `id` is, or made (one of its pieces or lines).
fn fixture_of(world: &World, id: InstanceId) -> Option<InstanceId> {
    let instance = world.get(id)?;
    if instance.class() == ClassName::StreetFixture {
        return Some(id);
    }
    let parent = instance.parent()?;
    (world.get(parent)?.class() == ClassName::StreetFixture).then_some(parent)
}

/// Where a piece's foot is, in the world: the origin of its own space.
fn foot(standing: &Standing) -> Option<DVec3> {
    let model = street_kit::make(&standing.piece)?.model()?;
    let v = |v: [f32; 3]| DVec3::new(v[0].into(), v[1].into(), v[2].into());
    Some(
        standing
            .place(v(model.center), v(model.size))
            .point(DVec3::ZERO),
    )
}

/// Whether a piece has points lines are strung from (a pole).
fn has_lines(piece: &str) -> bool {
    street_kit::make(piece).is_some_and(|fixture| !fixture.points.is_empty())
}

/// The ground's height under `at` (what a ray straight down from high
/// above meets first, facing up), or `None` with nothing there.
fn ground_under(world: &World, at: DVec3) -> Option<f32> {
    let origin = Vec3::new(at.x as f32, at.y as f32 + 400.0, at.z as f32);
    let ray = axcenity_scene::Ray {
        origin,
        direction: Vec3::NEG_Y,
    };
    let hit = axcenity_scene::pick_hit(world, ray, None)?;
    (hit.normal.y >= 0.7).then(|| ray.at(hit.distance).y)
}

impl EditorApp {
    /// Inserts the street kit piece `piece` as a StreetFixture at its real
    /// size: a span further along from the pole `near` is (or made), its
    /// lines strung back to it, or in front of the camera.
    pub(in crate::app) fn insert_street_piece(&mut self, piece: &str, near: Option<InstanceId>) {
        if self.playing() {
            return;
        }
        let Some(model) = street_kit::make(piece).and_then(|fixture| fixture.model()) else {
            return;
        };
        let center = DVec3::new(
            model.center[0].into(),
            model.center[1].into(),
            model.center[2].into(),
        );
        let size = Vector3::new(model.size[0], model.size[1], model.size[2]);
        let after = near
            .and_then(|id| fixture_of(&self.world, id))
            .and_then(|id| Some((id, self.world.get(id).and_then(Standing::of)?)))
            .filter(|(_, standing)| has_lines(&standing.piece) && has_lines(piece));
        let (foot_at, yaw, lines_to) = match after {
            Some((id, standing)) => {
                let from = foot(&standing).unwrap_or(standing.position.as_dvec3());
                // On along the line: away from the pole the selected one's
                // lines run to, else along its own Z.
                let back = standing
                    .lines_to
                    .and_then(|to| self.world.get(to).and_then(Standing::of))
                    .and_then(|to| foot(&to));
                let turn = axcenity_procedural::rotation_from_orientation(standing.orientation);
                let way = back
                    .map(|back| (from - back).with_y(0.0))
                    .and_then(DVec3::try_normalize)
                    .unwrap_or_else(|| {
                        (turn.as_dquat() * DVec3::Z)
                            .with_y(0.0)
                            .normalize_or(DVec3::Z)
                    });
                let mut at = from + way * POLE_SPAN;
                if let Some(ground) = ground_under(&self.world, at) {
                    at.y = ground.into();
                }
                // Its Z along the line, as the selected pole's is.
                let yaw = (-way.x).atan2(-way.z).to_degrees() + 180.0;
                (at, yaw, Some(id))
            }
            None => {
                let spot = self.viewport.spawn_spot(&self.world);
                (spot.point.as_dvec3(), 0.0, None)
            }
        };
        let tidy = |v: f64| ((v * 1000.0).round() / 1000.0 + 0.0) as f32;
        let orientation = Vector3::new(0.0, tidy(yaw.rem_euclid(360.0)), 0.0);
        let turn = axcenity_procedural::rotation_from_orientation(Vec3::new(
            orientation.x,
            orientation.y,
            orientation.z,
        ))
        .as_dquat();
        let middle = foot_at + turn * center;
        let Ok(id) = self.world.create(ClassName::StreetFixture) else {
            return;
        };
        for (property, value) in [
            ("Piece", Value::String(piece.to_owned())),
            (
                "Position",
                Value::Vector3(Vector3::new(tidy(middle.x), tidy(middle.y), tidy(middle.z))),
            ),
            ("Orientation", Value::Vector3(orientation)),
            ("Size", Value::Vector3(size)),
            ("LinesTo", Value::Instance(lines_to)),
        ] {
            self.world
                .set_property(id, property, value)
                .expect("a StreetFixture has these");
        }
        let parent = lines_to
            .and_then(|to| self.world.get(to).and_then(|i| i.parent()))
            .unwrap_or(self.world.workspace());
        let name = tree::unique_name(&self.world, parent, label(piece));
        self.world.set_name(id, &name).expect("just created");
        let end = self.world.get(parent).map_or(0, |p| p.children().len());
        if self.place(
            id,
            Some(Place { parent, index: end }),
            format!("Insert {name}"),
        ) {
            self.select_from_viewport(Some(id));
        }
        self.generate_frame();
    }
}
