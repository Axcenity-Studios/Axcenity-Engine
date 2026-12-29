//! Terrain ▸ Street kit: a street kit piece (`procedural::street_kit::KIT`)
//! standing on its own, as a StreetFixture, picked in the Place panel
//! (`app/place_browser.rs`). Inserted with a pole selected,
//! a new pole stands a span further along the line and its lines are
//! strung back to the selected one, so a row of poles is built by
//! inserting again and again; moving either pole afterwards takes its
//! lines with it (`docs/architecture/splines.md`, Street kit).

use axcenity_procedural::street_kit::{self, standing::Standing};
use axcenity_render::glam::{DVec3, Vec3};

use super::*;
use crate::gizmo::Pose;
use crate::history::PropertyEdit;
use crate::snapping::{self, Obb};

/// How far along a new pole stands from the selected one: a road's
/// `UtilityPoleSpacing` (115 units, 40 m).
pub(in crate::app) const POLE_SPAN: f64 = 115.0;

/// A piece's name as the Place panel's tile shows it.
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
        "BikeRack" => "Bike rack",
        "ParkingMeter" => "Parking meter",
        "DoubleParkingMeter" => "Double parking meter",
        "RemovableBollard" => "Removable bollard",
        "RuralMailbox" => "Rural mailbox",
        "GalvanizedRuralMailbox" => "Rural mailbox, galvanized",
        "NewspaperBox" => "Newspaper box",
        "NewspaperBoxes" => "Newspaper boxes",
        "FarmGate" => "Farm gate",
        "WideFarmGate" => "Farm gate, wide",
        "CattleGuard" => "Cattle guard",
        "StreetLightCobraHead" => "Cobra-head streetlight",
        "StreetLightCobraHeadPlate" => "Cobra-head streetlight on a base plate",
        "StreetLightHighMast" => "High mast",
        "StreetLightLantern" => "Lantern streetlight",
        _ => "Street piece",
    }
}

/// The StreetFixture `id` is, or made (one of its pieces or lines).
pub(in crate::app) fn fixture_of(world: &World, id: InstanceId) -> Option<InstanceId> {
    let instance = world.get(id)?;
    if instance.class() == ClassName::StreetFixture {
        return Some(id);
    }
    let parent = instance.parent()?;
    (world.get(parent)?.class() == ClassName::StreetFixture).then_some(parent)
}

/// Where a piece's foot is, in the world: the origin of its own space.
pub(in crate::app) fn foot(standing: &Standing) -> Option<DVec3> {
    let model = street_kit::make(&standing.piece)?.model()?;
    let v = |v: [f32; 3]| DVec3::new(v[0].into(), v[1].into(), v[2].into());
    Some(
        standing
            .place(v(model.center), v(model.size))
            .point(DVec3::ZERO),
    )
}

/// Whether a piece has points lines are strung from (a pole).
pub(in crate::app) fn has_lines(piece: &str) -> bool {
    street_kit::make(piece).is_some_and(|fixture| !fixture.points.is_empty())
}

/// The ground's height under `at` (what a ray straight down from high
/// above meets first, facing up, other than a street piece: a pole's top
/// isn't ground), or `None` with nothing there.
fn ground_under(world: &World, at: DVec3) -> Option<f32> {
    let origin = Vec3::new(at.x as f32, at.y as f32 + 400.0, at.z as f32);
    let ray = axcenity_scene::Ray {
        origin,
        direction: Vec3::NEG_Y,
    };
    let hit = axcenity_scene::pick_hit_where(world, ray, |id| fixture_of(world, id).is_some())?;
    (hit.normal.y >= 0.7).then(|| ray.at(hit.distance).y)
}

/// How far above its foot a piece's box counts as standing in the way of
/// another, in units: the ground it stands on (and a pole's buried foot)
/// doesn't.
const ABOVE_GROUND: f64 = 0.05;
/// How much room a piece keeps round it from anything already standing
/// there, in units (about a metre): walking room, so a lamp doesn't stand
/// with its arm against a pole's crossarm.
pub(in crate::app) const CLEARANCE: f64 = 3.0;
/// How far above or below the first spot the ground beside it may be,
/// in units (about 2 m): further, it's another level (a roof, a ditch).
const LEVEL: f64 = 6.0;
/// How many steps a piece takes to each side, at most, looking for free
/// ground.
const FREE_STEPS: usize = 16;

/// Where a piece `(center, size)` (its model's box, its foot at its own
/// origin, not turned) stands nearest `foot` without going into a
/// StreetFixture or solid part already there, or within [`CLEARANCE`] of
/// one: `foot` itself if that's
/// free, else the nearest free spot on the same ground (within [`LEVEL`])
/// stepping sideways across the view (`forward`, the way the camera looks), half the piece's width
/// a step. `foot` if there's none within [`FREE_STEPS`].
fn free_ground(
    world: &World,
    foot: DVec3,
    forward: DVec3,
    (center, size): (DVec3, Vector3),
) -> DVec3 {
    let mut boxes: Vec<_> = snapping::obstacles(world, &[])
        .into_iter()
        .filter(|obstacle| obstacle.solid)
        .map(|obstacle| obstacle.obb)
        .collect();
    boxes.extend(
        world
            .descendants(world.workspace())
            .into_iter()
            .filter_map(|id| world.get(id))
            .filter(|instance| instance.class() == ClassName::StreetFixture)
            .filter_map(Pose::of)
            .map(Obb::of),
    );
    let size = DVec3::new(size.x.into(), size.y.into(), size.z.into());
    let free = |at: DVec3| {
        // Only what stands above its foot.
        let bottom = (at.y + center.y - size.y / 2.0).max(at.y + ABOVE_GROUND);
        let top = at.y + center.y + size.y / 2.0;
        if top <= bottom {
            return true;
        }
        let middle = (at + center).with_y((bottom + top) / 2.0).as_vec3();
        let mine = Obb {
            center: middle,
            axes: [Vec3::X, Vec3::Y, Vec3::Z],
            half: (size + DVec3::new(CLEARANCE, 0.0, CLEARANCE) * 2.0)
                .with_y(top - bottom)
                .as_vec3()
                / 2.0,
        };
        !boxes
            .iter()
            .any(|other| snapping::overlap(&mine, other, -snapping::PENETRATION))
    };
    if free(foot) {
        return foot;
    }
    let across = DVec3::Y
        .cross(forward.with_y(0.0))
        .try_normalize()
        .unwrap_or(DVec3::X);
    let step = (size.x.max(size.z) / 2.0).max(1.0);
    let beneath = ground_under(world, foot);
    (1..=FREE_STEPS)
        .flat_map(|n| [n as f64, -(n as f64)])
        .filter_map(|n| {
            let mut at = foot + across * step * n;
            // With no ground under the first spot either, it stays level.
            at.y = match ground_under(world, at) {
                Some(ground) => ground.into(),
                None if beneath.is_none() => foot.y,
                None => return None,
            };
            ((at.y - foot.y).abs() <= LEVEL).then_some(at)
        })
        .find(|&at| free(at))
        .unwrap_or(foot)
}

/// What a `piece` standing with its foot at `foot`, turned `yaw` degrees,
/// would go into, by name: a StreetFixture already standing there, or a
/// solid part someone placed (not a road's or a building's own pieces,
/// which it may stand on or beside). Only what's above its foot counts,
/// so the ground under it doesn't.
pub(in crate::app) fn blocked_by(
    world: &World,
    piece: &str,
    foot: DVec3,
    yaw: f64,
) -> Option<String> {
    let model = street_kit::make(piece)?.model()?;
    let v = |v: [f32; 3]| DVec3::new(v[0].into(), v[1].into(), v[2].into());
    let (center, size) = (v(model.center), v(model.size));
    let bottom = (center.y - size.y / 2.0).max(ABOVE_GROUND);
    let top = center.y + size.y / 2.0;
    if top <= bottom {
        return None;
    }
    let turn = axcenity_procedural::rotation_from_orientation(Vec3::new(0.0, yaw as f32, 0.0));
    let middle = foot + turn.as_dquat() * center.with_y((bottom + top) / 2.0);
    let mine = Obb {
        center: middle.as_vec3(),
        axes: [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| turn * axis),
        half: size.with_y(top - bottom).as_vec3() / 2.0,
    };
    let made = |id: InstanceId| {
        world
            .get(id)
            .and_then(|instance| instance.parent())
            .and_then(|parent| world.get(parent))
            .is_some_and(|parent| axcenity_core::spline::is_generator(parent.class()))
    };
    let parts = snapping::obstacles(world, &[])
        .into_iter()
        .filter(|obstacle| obstacle.solid && !made(obstacle.id))
        .map(|obstacle| (obstacle.id, obstacle.obb));
    let fixtures = world
        .descendants(world.workspace())
        .into_iter()
        .filter_map(|id| Some((id, world.get(id)?)))
        .filter(|(_, instance)| instance.class() == ClassName::StreetFixture)
        .filter_map(|(id, instance)| Some((id, Obb::of(Pose::of(instance)?))));
    parts
        .chain(fixtures)
        .find(|(_, other)| snapping::overlap(&mine, other, -snapping::PENETRATION))
        .and_then(|(id, _)| world.get(id).map(|instance| instance.name().to_owned()))
}

impl EditorApp {
    /// Inserts the street kit piece `piece` as a StreetFixture at its real
    /// size: a span further along from the pole `near` is (or made), its
    /// lines strung back to it, or in front of the camera, on free ground
    /// beside anything already standing there ([`free_ground`]).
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
        // The pole strung on from the selected one, if any: the new one
        // goes halfway between the two, splitting the line.
        let mut split = None;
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
                let next = next_pole(&self.world, id, from);
                split = next.map(|(next, _)| next);
                let way = match next {
                    Some((_, ahead)) => (ahead - from).with_y(0.0).try_normalize(),
                    None => back
                        .map(|back| (from - back).with_y(0.0))
                        .and_then(DVec3::try_normalize),
                }
                .unwrap_or_else(|| {
                    (turn.as_dquat() * DVec3::Z)
                        .with_y(0.0)
                        .normalize_or(DVec3::Z)
                });
                let mut at = match next {
                    Some((_, ahead)) => (from + ahead) / 2.0,
                    None => from + way * POLE_SPAN,
                };
                if let Some(ground) = ground_under(&self.world, at) {
                    at.y = ground.into();
                }
                // Its Z along the line, as the selected pole's is.
                let yaw = (-way.x).atan2(-way.z).to_degrees() + 180.0;
                (at, yaw, Some(id))
            }
            None => {
                let spot = self.viewport.spawn_spot(&self.world);
                let camera = self.viewport.render_camera();
                let foot = free_ground(
                    &self.world,
                    spot.point.as_dvec3(),
                    (camera.look_at - camera.position).as_dvec3(),
                    (center, size),
                );
                (foot, 0.0, None)
            }
        };
        self.put_street_piece(piece, foot_at, yaw, lines_to, split);
    }

    /// Puts the street kit piece `piece` as a StreetFixture at its real
    /// size with its foot at `foot_at`, turned `yaw` degrees, its lines
    /// strung back to `lines_to`, and the pole `split` (strung on from
    /// `lines_to`) strung to it instead, as one undo step; selects it.
    /// False if it couldn't be.
    pub(in crate::app) fn put_street_piece(
        &mut self,
        piece: &str,
        foot_at: DVec3,
        yaw: f64,
        lines_to: Option<InstanceId>,
        split: Option<InstanceId>,
    ) -> bool {
        if self.playing() {
            return false;
        }
        let Some(model) = street_kit::make(piece).and_then(|fixture| fixture.model()) else {
            return false;
        };
        let center = DVec3::new(
            model.center[0].into(),
            model.center[1].into(),
            model.center[2].into(),
        );
        let size = Vector3::new(model.size[0], model.size[1], model.size[2]);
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
            return false;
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
        let place = Some(Place { parent, index: end });
        if let Err(err) = history::put(&mut self.world, id, place) {
            self.output.error(format!("Could not do that: {err}"));
            let _ = self.world.destroy(id);
            return false;
        }
        let moves = vec![Move {
            id,
            before: None,
            after: place,
        }];
        let rejoined = split
            .into_iter()
            .filter_map(|next| restring(&mut self.world, next, Some(id)));
        let properties = rejoined.collect();
        self.history.record_tree_and_properties(
            &mut self.world,
            format!("Insert {name}"),
            moves,
            properties,
        );
        self.select_from_viewport(Some(id));
        self.generate_frame();
        true
    }

    /// Deletes the pole `id` standing on its own (not one of a road's,
    /// which restrings itself) as one step, joining the pole strung on
    /// from it to the one it was strung from when that span isn't too
    /// long (`road_poles::LONGEST_SPAN`). False, with nothing done, when
    /// `id` isn't such a pole or no pole is strung on from it.
    pub(in crate::app) fn delete_rejoining_poles(&mut self, id: InstanceId, name: &str) -> bool {
        let Some(instance) = self.world.get(id) else {
            return false;
        };
        let in_road = instance
            .parent()
            .and_then(|parent| self.world.get(parent))
            .is_some_and(|parent| parent.class() == ClassName::TerrainPath);
        let Some(standing) = Standing::of(instance).filter(|s| has_lines(&s.piece)) else {
            return false;
        };
        if in_road {
            return false;
        }
        let from = foot(&standing).unwrap_or(standing.position.as_dvec3());
        let Some((next, ahead)) = next_pole(&self.world, id, from) else {
            return false;
        };
        let back = standing.lines_to.filter(|&to| {
            self.world
                .get(to)
                .and_then(Standing::of)
                .and_then(|to| foot(&to))
                .is_some_and(|behind| {
                    (ahead - behind).with_y(0.0).length()
                        <= POLE_SPAN * axcenity_procedural::road_poles::LONGEST_SPAN
                })
        });
        let before = history::place_of(&self.world, id);
        if let Err(err) = history::put(&mut self.world, id, None) {
            self.output.error(format!("Could not do that: {err}"));
            return true;
        }
        let moves = vec![Move {
            id,
            before,
            after: None,
        }];
        let properties = restring(&mut self.world, next, back).into_iter().collect();
        self.history.record_tree_and_properties(
            &mut self.world,
            format!("Delete {name}"),
            moves,
            properties,
        );
        self.forget_selection_outside_tree();
        true
    }
}

/// The road setting that turns an older road's poles (drawn as part of
/// it) into separate poles that can be moved one by one.
const SEPARATE: &str = "UtilityPolesSeparate";

/// `edit` of `id`, also making an older road's poles separate when it
/// changes how they're set up: the first edit of a road's poles switches
/// them over, as the Properties panel's Make poles separate does.
pub(in crate::app) fn separate_poles_on_edit(world: &World, id: InstanceId, edit: Edit) -> Edit {
    let Edit::Property(name @ ("UtilityPoles" | "UtilityPoleSides" | "UtilityPoleSpacing"), value) =
        &edit
    else {
        return edit;
    };
    let older = world.get(id).is_some_and(|road| {
        road.class() == ClassName::TerrainPath
            && road.property(SEPARATE) == Some(&Value::Bool(false))
    });
    if !older {
        return edit;
    }
    Edit::Properties {
        label: "Change utility poles",
        values: vec![(name, value.clone()), (SEPARATE, Value::Bool(true))],
        whole: false,
    }
}

/// The pole strung on from the pole `id` (whose foot is at `from`): the
/// nearest one whose lines run to it, and its foot.
fn next_pole(world: &World, id: InstanceId, from: DVec3) -> Option<(InstanceId, DVec3)> {
    world
        .descendants(world.workspace())
        .into_iter()
        .filter_map(|other| Some((other, Standing::of(world.get(other)?)?)))
        .filter(|(other, standing)| *other != id && standing.lines_to == Some(id))
        .filter_map(|(other, standing)| Some((other, foot(&standing)?)))
        .min_by(|a, b| a.1.distance(from).total_cmp(&b.1.distance(from)))
}

/// Strings the pole `id`'s lines to `to` instead, done; the change, for
/// its undo step.
fn restring(world: &mut World, id: InstanceId, to: Option<InstanceId>) -> Option<PropertyEdit> {
    let before = world.get(id)?.property("LinesTo")?.clone();
    let after = Value::Instance(to);
    world.set_property(id, "LinesTo", after.clone()).ok()?;
    Some(PropertyEdit {
        id,
        field: Field::Property("LinesTo"),
        before,
        after,
    })
}
