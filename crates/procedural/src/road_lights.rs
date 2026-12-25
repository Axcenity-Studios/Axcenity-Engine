//! A road's streetlights standing on their own (`StreetLightsSeparate`,
//! `docs/architecture/splines.md`, Street kit's Streetlights): each one a
//! StreetFixture inside the road's TerrainPath, which keeps it when it
//! makes its pieces again (`core::spline::kept_in_generator`), so it can
//! be selected, moved, copied or deleted like any piece the Street kit
//! inserts, shining its own light. They follow the road as its separate
//! utility poles do ([`road_poles`](crate::road_poles)), by the same
//! records.
//!
//! Each time the road is made ([`stand`]):
//!
//! - Its spots are where its drawn streetlights stood
//!   (`road_props::streetlights`): on its sides, a spacing apart, none
//!   across a junction's mouth or under a gantry's leg. A spot's name
//!   starts with `S` so it's never a pole's.
//! - A streetlight still where the road last stood it (its `RoadSpot`
//!   says where) is moved to its spot's new place; one moved or turned by
//!   hand goes with its spot too, keeping the same way off it and the same
//!   turn against it. A spot the road has never stood one on gets one;
//!   one whose streetlight was deleted, or dragged out of the road, stays
//!   empty (`PlacedLights`). One whose spot is gone (a shorter road) goes,
//!   unless it was moved by hand.
//! - Every one of them, moved or not, is the road's kind of streetlight
//!   and shines its `StreetLightColor` (`LightColor`), so changing them
//!   for the road changes them all.
//!
//! Deleting the road deletes its streetlights with it, moved ones too.

use std::collections::{HashMap, HashSet};

use axcenity_core::{ClassName, InstanceId, Value, World};
use glam::DVec3;

use crate::add_instance;
use crate::junctions::Cuts;
use crate::paths::PathSettings;
use crate::road_poles::{
    Boxes, Record, carry, fixtures_in, record_of, set_if_changed, set_place, set_string, tidy,
    vector3, yaw_toward,
};
use crate::road_props::{Lights, PropSettings, streetlight_piece, streetlights};
use crate::rotation_from_orientation;

/// Whether `piece` is one of the Street kit's streetlights.
pub(crate) fn is_streetlight(piece: &str) -> bool {
    piece.starts_with("StreetLight")
}

/// The streetlights `road` holds, in order.
fn lights_in(world: &World, road: InstanceId) -> Vec<InstanceId> {
    fixtures_in(world, road, is_streetlight)
}

/// Stands `road`'s separate streetlights, as the module says. Does
/// nothing to a road whose streetlights are drawn with it but take away
/// the ones it stood, if it's just been switched back.
pub(crate) fn stand(
    world: &mut World,
    road: InstanceId,
    path: &PathSettings,
    props: Option<&PropSettings>,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
) {
    let props = props.filter(|p| p.separate_lights && p.lights != Lights::None);
    let piece = props.and_then(|p| streetlight_piece(p.lights, p.light_base));
    let (Some(props), Some(piece)) = (props, piece) else {
        // Turned off: the streetlights it stood go (none were put in by
        // hand).
        for light in lights_in(world, road) {
            if record_of(world, light).is_some() {
                let _ = world.destroy(light);
            }
        }
        set_string(world, road, "PlacedLights", String::new());
        return;
    };
    let placed_before: HashSet<String> = world
        .get(road)
        .and_then(|i| i.property("PlacedLights"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let mut placed = placed_before.clone();
    // Its streetlights by the spot each stands on (the first, if a copy
    // claims the same one).
    let mut by_spot: HashMap<String, InstanceId> = HashMap::new();
    for light in lights_in(world, road) {
        if let Some(record) = record_of(world, light) {
            by_spot.entry(record.spot).or_insert(light);
        }
    }
    let mut boxes = Boxes::default();
    let Some((center, size)) = boxes.of(piece) else {
        return;
    };
    let color = Value::Color3(props.light_color);
    let mut wanted: HashSet<String> = HashSet::new();
    for spot in streetlights(path, props, line, ring, cuts) {
        wanted.insert(spot.spot.clone());
        // Its own X away from the road, its arm reaching over it.
        let yaw = yaw_toward(-spot.inward);
        let turn = rotation_from_orientation(glam::Vec3::new(0.0, yaw as f32, 0.0)).as_dquat();
        let middle = spot.foot + turn * center;
        let record = Record {
            spot: spot.spot.clone(),
            position: DVec3::new(tidy(middle.x), tidy(middle.y), tidy(middle.z)),
            yaw,
            piece: piece.to_owned(),
        };
        let light = match by_spot.get(&spot.spot).copied() {
            Some(light) => {
                match record_of(world, light) {
                    Some(was) if was.untouched(world, light) => {
                        set_place(world, light, &record, size);
                    }
                    Some(was) => {
                        // Carried with its spot as the piece it was, so
                        // a change of kind doesn't read as a move.
                        let as_was = boxes.of(&was.piece).map_or(record.clone(), |(c, _)| {
                            let middle = spot.foot + turn * c;
                            Record {
                                position: DVec3::new(
                                    tidy(middle.x),
                                    tidy(middle.y),
                                    tidy(middle.z),
                                ),
                                piece: was.piece.clone(),
                                ..record.clone()
                            }
                        });
                        carry(world, light, &was, &as_was);
                        // The road's kind changed: so does a moved one,
                        // unless its piece was changed by hand.
                        let own = world
                            .get(light)
                            .and_then(|i| i.property("Piece"))
                            .and_then(Value::as_str)
                            .map(str::to_owned);
                        if was.piece != piece && own.as_deref() == Some(was.piece.as_str()) {
                            swap_piece(world, light, &was.piece, piece, &mut boxes);
                            set_string(world, light, "RoadSpot", record.text());
                        }
                    }
                    None => {}
                }
                Some(light)
            }
            // Deleted or taken out of the road: stays gone.
            None if placed_before.contains(&spot.spot) => None,
            None => {
                placed.insert(spot.spot.clone());
                let light = add_instance(
                    world,
                    road,
                    ClassName::StreetFixture,
                    "Streetlight",
                    Vec::new(),
                );
                if let Some(light) = light {
                    set_place(world, light, &record, size);
                }
                light
            }
        };
        if let Some(light) = light {
            set_if_changed(world, light, "LightColor", color.clone());
        }
    }
    // Streetlights whose spot is gone: those left as the road stood them
    // go, and can come back if the spot does; moved ones stay.
    for (spot, light) in &by_spot {
        if !wanted.contains(spot)
            && record_of(world, *light).is_some_and(|was| was.untouched(world, *light))
        {
            let _ = world.destroy(*light);
            placed.remove(spot);
        }
    }
    if placed != placed_before {
        let mut list: Vec<String> = placed.into_iter().collect();
        list.sort();
        set_string(world, road, "PlacedLights", list.join(" "));
    }
}

/// Makes the streetlight `light`, a `from` standing where it was put, a
/// `to` standing on the same foot, turned the same.
fn swap_piece(world: &mut World, light: InstanceId, from: &str, to: &str, boxes: &mut Boxes) {
    let (Some((from_center, _)), Some((to_center, to_size))) = (boxes.of(from), boxes.of(to))
    else {
        return;
    };
    let place = world.get(light).and_then(|instance| {
        let v = |name| instance.property(name).and_then(Value::as_vector3);
        Some((v("Position")?, v("Orientation")?))
    });
    let Some((position, orientation)) = place else {
        return;
    };
    let turn =
        rotation_from_orientation(glam::Vec3::new(orientation.x, orientation.y, orientation.z))
            .as_dquat();
    let foot =
        DVec3::new(position.x.into(), position.y.into(), position.z.into()) - turn * from_center;
    let middle = foot + turn * to_center;
    let tidy3 = |v: DVec3| DVec3::new(tidy(v.x), tidy(v.y), tidy(v.z));
    set_if_changed(world, light, "Piece", Value::String(to.to_owned()));
    set_if_changed(world, light, "Position", vector3(tidy3(middle)));
    set_if_changed(world, light, "Size", vector3(to_size));
}
