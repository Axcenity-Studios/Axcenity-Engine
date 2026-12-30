//! Seats (Phase 39). A character whose controller touches an empty Seat
//! that isn't `Disabled` sits on it, and `seat:Sit(controller)` (which
//! writes the seat's `Occupant`) sits it on any seat. While it sits, its
//! controller is in the built-in Seated mode: `Movement` reads
//! `"Seated"`, its parts are unanchored and welded to the seat, so physics
//! carries them with it, and move keys do nothing. Jump, `Sit = false`, a
//! new `Occupant`, or a new `Movement` stands it up a little in front of
//! the seat.
//!
//! A VehicleSeat is a Seat that drives its car (Phase 40): while the
//! character that receives input sits on it, the Move action sets its
//! `Throttle` and `Steer`, Jump holds its `HandBrake`, and the camera turns
//! with the car, so it stays behind it until the driver gets out. In a
//! VehicleSeat a new press of Interact (E) gets out, not Jump; in any seat
//! Interact does. Getting out lets go of all three, and a driver steps out
//! to the seat's left (its -X), or to an Attachment named `Exit` in the
//! seat, rather than in front of it into the car. Where that spot has no
//! room (a wall beside the door), any seat's character stands at the
//! nearest one round it that has (`clear_stand_point`).

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, PlayRequest, Value, Vector3, World};

use crate::{
    Body, Controllers, Eye, Mode, MoveInput, Orbit, controllers, is_driver, movement, take_jump,
    translate,
};

/// How close a body's box comes to a seat's to touch it, in units: more
/// than the gap walls leave, so walking into a seat touches it.
const TOUCH_REACH: f32 = 0.1;
/// Seconds after getting up before a touch sits a character back on the
/// same seat (and never while it still touches it): a car still rolling
/// as its driver gets out, or one that rolls back on a slope, would sit
/// them straight back in. Interact or a script still can.
const LEFT_SEAT_TIME: f32 = 1.5;
/// The gap between the seat and the box of a character that stands up.
const STAND_GAP: f32 = 0.5;
/// The Animator state a sitting character plays, when it has one.
const SIT_STATE: &str = "Sit";
const SEATED: &str = "Seated";

/// A controller that sits on a seat. Not saved.
pub(crate) struct Seated {
    seat: InstanceId,
    /// The WeldConstraints holding each body part to the seat.
    welds: Vec<InstanceId>,
    /// The Animator playing `Sit`, and the state to play when it stands.
    animator: Option<(InstanceId, String)>,
    /// A VehicleSeat's heading when the camera last turned with it, in
    /// radians (the camera's yaw that looks the way it faces).
    heading: Option<f32>,
}

/// A character that sat down (`seated`) or stood up, for the host to fire
/// `Seated(seated, seat)` on its controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeatChange {
    pub controller: InstanceId,
    pub seated: bool,
    pub seat: InstanceId,
}

impl Controllers {
    /// Stands up every character that was asked to, then sits the ones a
    /// script sat or that touch a free seat. `jump` is the held Jump of the
    /// controller that receives input, `active`.
    pub(crate) fn update_seats(
        &mut self,
        world: &mut World,
        assets: &Assets,
        active: Option<InstanceId>,
        jump: bool,
        interact: bool,
        seconds: f32,
    ) {
        let gone: Vec<InstanceId> = self
            .seated
            .keys()
            .copied()
            .filter(|&id| !is_driver(world, id))
            .collect();
        for id in gone {
            self.stand(world, assets, id);
        }
        let mut stood = Vec::new();
        for (&id, seated) in &self.seated {
            // In a car, Jump is the hand brake: only Interact gets out.
            let pressed = if is_vehicle_seat(world, seated.seat) {
                interact
            } else {
                jump || interact
            };
            let asked = take_jump(world, id) || (active == Some(id) && pressed);
            let in_seat = seat_in_workspace(world, seated.seat)
                && occupant(world, seated.seat) == Some(id)
                && flag(world, id, "Sit")
                && movement(world, id) == Some(Mode::Seated);
            if asked || !in_seat {
                stood.push(id);
            }
        }
        for &id in &stood {
            self.stand(world, assets, id);
        }
        for id in controllers(world) {
            if self.seated.contains_key(&id)
                || !is_driver(world, id)
                || self.moved_elsewhere(world, id)
            {
                continue;
            }
            let asked = seats(world)
                .into_iter()
                .find(|&seat| occupant(world, seat) == Some(id));
            // A while after getting up, and clear of the seat, it may sit
            // there again by touch.
            if let Some((seat, wait)) = self.left_seat.get_mut(&id) {
                *wait -= seconds;
                let seat = *seat;
                let clear = Body::read(world, id).is_none_or(|body| !touches(world, &body, seat));
                if (*wait <= 0.0 && clear) || !world.contains(seat) {
                    self.left_seat.remove(&id);
                }
            }
            let left = self.left_seat.get(&id).map(|&(seat, _)| seat);
            let touched = || {
                if stood.contains(&id) || movement(world, id) == Some(Mode::Custom) {
                    return None;
                }
                let body = Body::read(world, id)?;
                seats(world).into_iter().find(|&seat| {
                    Some(seat) != left && free(world, seat) && touches(world, &body, seat)
                })
            };
            match asked.or_else(touched) {
                Some(seat) => self.sit(world, assets, id, seat),
                // `Sit = true` without a seat does nothing.
                None if flag(world, id, "Sit") => {
                    let _ = world.set_property(id, "Sit", Value::Bool(false));
                }
                None => {}
            }
        }
        self.follow_anchored_seats(world);
    }

    /// Keeps each character on an anchored seat where the seat is now. A
    /// script, tween or SplineFollower moving an anchored seat (a Ferris
    /// wheel's car, a carousel horse) moves only that part: physics holds
    /// the welded body where it was, as it holds any part welded to one a
    /// script moves. So the character is put back on the seat's sit point,
    /// facing the way the seat does, on each step: it rides along a step
    /// behind the script, as a character standing on a moved platform does.
    /// An unanchored seat needs none of this: physics carries the welded
    /// body with it.
    fn follow_anchored_seats(&mut self, world: &mut World) {
        let anchored: Vec<(InstanceId, InstanceId)> = self
            .seated
            .iter()
            .filter(|(_, seated)| flag(world, seated.seat, "Anchored"))
            .map(|(&id, seated)| (id, seated.seat))
            .collect();
        for (id, seat) in anchored {
            let Some(body) = Body::read(world, id) else {
                continue;
            };
            let body = match seat_heading(world, seat) {
                Some(yaw) if self.turn(world, &body, id, yaw) => match Body::read(world, id) {
                    Some(body) => body,
                    None => continue,
                },
                _ => body,
            };
            let Some(point) = sit_point(world, seat) else {
                continue;
            };
            let (dx, dy, dz) = (
                point.x - body.pivot_x,
                point.y - body.feet_y,
                point.z - body.pivot_z,
            );
            if dx.abs().max(dy.abs()).max(dz.abs()) > 1e-4 {
                translate(world, &body.parts, dx, dy, dz);
            }
        }
    }

    /// For the controller that receives input, sitting on a VehicleSeat:
    /// sets the seat's `Throttle` and `Steer` from the Move action, and
    /// says how far the car turned since the last call (radians, for the
    /// camera's yaw).
    pub(crate) fn drive_seat(
        &mut self,
        world: &mut World,
        id: InstanceId,
        input: MoveInput,
    ) -> Option<f32> {
        let seated = self.seated.get_mut(&id)?;
        let last = seated.heading?;
        let axis = |positive: bool, negative: bool| f32::from(positive) - f32::from(negative);
        let throttle = (axis(input.forward, input.back) + input.stick[1]).clamp(-1.0, 1.0);
        let steer = (axis(input.right, input.left) + input.stick[0]).clamp(-1.0, 1.0);
        let _ = world.set_property(seated.seat, "Throttle", Value::Number(throttle.into()));
        let _ = world.set_property(seated.seat, "Steer", Value::Number(steer.into()));
        let _ = world.set_property(seated.seat, "HandBrake", Value::Bool(input.jump));
        let now = vehicle_heading(world, seated.seat)?;
        seated.heading = Some(now);
        let turned = (now - last + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        Some(turned)
    }

    /// True while `controller` sits on a seat.
    pub fn is_seated(&self, controller: InstanceId) -> bool {
        self.seated.contains_key(&controller)
    }

    /// The characters that sat down or stood up since the last call.
    pub fn take_seat_changes(&mut self) -> Vec<SeatChange> {
        std::mem::take(&mut self.seat_changes)
    }

    fn sit(&mut self, world: &mut World, assets: &Assets, id: InstanceId, seat: InstanceId) {
        let Some(body) = Body::read(world, id) else {
            return;
        };
        let Some(point) = sit_point(world, seat) else {
            return;
        };
        // Face the way the seat does before sitting down: a driver who got
        // in by a prompt from beside the car, or anyone who walked into a
        // seat sideways, would otherwise sit facing the way they came.
        let body = match seat_heading(world, seat) {
            Some(yaw) if self.turn(world, &body, id, yaw) => match Body::read(world, id) {
                Some(body) => body,
                None => return,
            },
            _ => body,
        };
        translate(
            world,
            &body.parts,
            point.x - body.pivot_x,
            point.y - body.feet_y,
            point.z - body.pivot_z,
        );
        let mut welds = Vec::new();
        for &part in &body.parts {
            let _ = world.set_property(part, "Anchored", Value::Bool(false));
            let Ok(weld) = world.create(ClassName::WeldConstraint) else {
                continue;
            };
            let _ = world.set_name(weld, "SeatWeld");
            let _ = world.set_property(weld, "Part0", Value::Instance(Some(seat)));
            let _ = world.set_property(weld, "Part1", Value::Instance(Some(part)));
            let _ = world.set_parent(weld, Some(seat));
            welds.push(weld);
        }
        if let Some(Value::String(name)) = world.get(id).and_then(|c| c.property("Movement"))
            && matches!(
                Mode::parse(Some(&Value::String(name.clone()))),
                Some(Mode::Walk | Mode::Run | Mode::Crouch)
            )
        {
            self.built_in.insert(id, name.clone());
        }
        let _ = world.set_property(id, "Movement", Value::String(SEATED.to_owned()));
        let _ = world.set_property(id, "Sit", Value::Bool(true));
        let _ = world.set_property(seat, "Occupant", Value::Instance(Some(id)));
        self.falls.remove(&id);
        let animator = sit_animator(world, assets, id).map(|(animator, back)| {
            play(world, animator, SIT_STATE);
            (animator, back)
        });
        // The camera starts behind a car, looking the way it faces.
        let heading = vehicle_heading(world, seat);
        if let Some(heading) = heading {
            let eye = Eye::of(world, id).unwrap_or(Eye::Follow);
            self.orbits
                .entry(id)
                .or_insert_with(|| Orbit::start(eye))
                .yaw = heading;
        }
        self.seated.insert(
            id,
            Seated {
                seat,
                welds,
                animator,
                heading,
            },
        );
        self.seat_changes.push(SeatChange {
            controller: id,
            seated: true,
            seat,
        });
    }

    fn stand(&mut self, world: &mut World, assets: &Assets, id: InstanceId) {
        let Some(seated) = self.seated.remove(&id) else {
            return;
        };
        self.left_seat.insert(id, (seated.seat, LEFT_SEAT_TIME));
        for weld in seated.welds {
            if world.contains(weld) {
                let _ = world.destroy(weld);
            }
        }
        if occupant(world, seated.seat) == Some(id) {
            let _ = world.set_property(seated.seat, "Occupant", Value::Instance(None));
        }
        if seated.heading.is_some() && world.contains(seated.seat) {
            for name in ["Throttle", "Steer"] {
                let _ = world.set_property(seated.seat, name, Value::Number(0.0));
            }
            let _ = world.set_property(seated.seat, "HandBrake", Value::Bool(false));
        }
        if world.contains(id) {
            let _ = world.set_property(id, "Sit", Value::Bool(false));
            if movement(world, id) == Some(Mode::Seated) {
                let name = self
                    .built_in
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| "Walk".to_owned());
                let _ = world.set_property(id, "Movement", Value::String(name));
            }
        }
        if let Some(body) = Body::read(world, id)
            && let Some((x, y, z)) = clear_stand_point(world, assets, seated.seat, &body)
        {
            translate(
                world,
                &body.parts,
                x - body.pivot_x,
                y - body.feet_y,
                z - body.pivot_z,
            );
        }
        // It starts in the air, so it lands wherever it stood up.
        self.falls.remove(&id);
        if let Some((animator, back)) = seated.animator
            && !back.is_empty()
        {
            play(world, animator, &back);
        }
        self.seat_changes.push(SeatChange {
            controller: id,
            seated: false,
            seat: seated.seat,
        });
    }
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world
        .get(id)
        .and_then(|instance| instance.property(name))
        .and_then(Value::as_bool)
        == Some(true)
}

/// Every Seat in the Workspace.
fn seats(world: &World) -> Vec<InstanceId> {
    world.all_below(world.workspace(), ClassName::is_seat)
}

fn seat_in_workspace(world: &World, seat: InstanceId) -> bool {
    world.get(seat).is_some_and(|i| i.class().is_seat())
        && world.is_descendant_of(seat, world.workspace())
}

fn occupant(world: &World, seat: InstanceId) -> Option<InstanceId> {
    world
        .get(seat)?
        .property("Occupant")?
        .as_instance()
        .filter(|&id| world.contains(id))
}

/// Empty and not Disabled: a touch sits on it.
fn free(world: &World, seat: InstanceId) -> bool {
    occupant(world, seat).is_none() && !flag(world, seat, "Disabled")
}

/// A seat's middle, the half size of the box around it as it's turned,
/// and its Orientation.
fn seat_box(world: &World, seat: InstanceId) -> Option<(Vector3, Vector3, Vector3)> {
    let instance = world.get(seat)?;
    let vector = |name| instance.property(name).and_then(Value::as_vector3);
    let (position, size, orientation) =
        (vector("Position")?, vector("Size")?, vector("Orientation")?);
    let mut half = Vector3::new(0.0, 0.0, 0.0);
    for axis in [
        Vector3::new(size.x.abs() * 0.5, 0.0, 0.0),
        Vector3::new(0.0, size.y.abs() * 0.5, 0.0),
        Vector3::new(0.0, 0.0, size.z.abs() * 0.5),
    ] {
        let turned = rotate(orientation, axis);
        half.x += turned.x.abs();
        half.y += turned.y.abs();
        half.z += turned.z.abs();
    }
    let all = [position, half, orientation];
    all.iter()
        .all(|v| crate::finite(*v))
        .then_some((position, half, orientation))
}

/// Whether the body's box comes within [`TOUCH_REACH`] of the seat's.
fn touches(world: &World, body: &Body, seat: InstanceId) -> bool {
    let Some((center, half, _)) = seat_box(world, seat) else {
        return false;
    };
    let reach = TOUCH_REACH;
    (body.pivot_x - center.x).abs() <= body.radius + half.x + reach
        && (body.pivot_z - center.z).abs() <= body.radius + half.z + reach
        && body.feet_y <= center.y + half.y + reach
        && body.feet_y + body.height >= center.y - half.y - reach
}

/// Where a sitting character's feet go: the SeatOffset Attachment, or the
/// middle of the seat's top face.
fn sit_point(world: &World, seat: InstanceId) -> Option<Vector3> {
    let offset = world.get(seat)?.property("SeatOffset")?.as_instance();
    if let Some(point) = offset.and_then(|a| axcenity_physics::joints::attachment_point(world, a)) {
        return Some(point);
    }
    let instance = world.get(seat)?;
    let size = instance.property("Size")?.as_vector3()?;
    let (center, _, orientation) = seat_box(world, seat)?;
    let up = rotate(orientation, Vector3::new(0.0, size.y.abs() * 0.5, 0.0));
    Some(Vector3::new(
        center.x + up.x,
        center.y + up.y,
        center.z + up.z,
    ))
}

/// Where a character that stands up goes: in front of the seat (the way
/// its front face looks, along the ground), clear of it, its feet as high
/// as they were on the seat.
fn stand_point(world: &World, seat: InstanceId, body: &Body) -> Option<(f32, f32, f32)> {
    if let Some(exit) = world
        .find_first_child(seat, "Exit")
        .filter(|&id| world.get(id).map(|i| i.class()) == Some(ClassName::Attachment))
        .and_then(|exit| axcenity_physics::joints::attachment_point(world, exit))
    {
        return Some((exit.x, exit.y, exit.z));
    }
    let (center, half, orientation) = seat_box(world, seat)?;
    // Out of a car to the seat's left, not forward into the dashboard.
    let out = if is_vehicle_seat(world, seat) {
        Vector3::new(-1.0, 0.0, 0.0)
    } else {
        Vector3::new(0.0, 0.0, -1.0)
    };
    let front = rotate(orientation, out);
    let len = front.x.hypot(front.z);
    let (fx, fz) = if len > 1e-3 {
        (front.x / len, front.z / len)
    } else {
        (0.0, -1.0)
    };
    let reach = half.x * fx.abs() + half.z * fz.abs() + body.radius + STAND_GAP;
    let feet = sit_point(world, seat).map_or(center.y + half.y, |point| point.y);
    Some((center.x + fx * reach, feet, center.z + fz * reach))
}

/// How far round a seat [`clear_stand_point`] looks for room to stand, in
/// units past where it would stand, and how far apart it looks.
const CLEAR_SEARCH: f32 = 12.0;
const CLEAR_STEP: f32 = 0.5;
/// How far above and below where the feet would be it looks for ground.
const CLEAR_STEP_UP: f32 = 2.0;
const CLEAR_DROP: f32 = 4.0;

/// Where a character that stands up goes ([`stand_point`]) when there's
/// room for it there; else the nearest spot round the seat that has room,
/// ground under it and nothing solid between it and the seat's vehicle
/// (not through a wall beside the door): out the other side, behind or
/// in front, further out each try. A car parked against a wall lets its
/// driver out the passenger's side, not into the wall or through it.
fn clear_stand_point(
    world: &World,
    assets: &Assets,
    seat: InstanceId,
    body: &Body,
) -> Option<(f32, f32, f32)> {
    let first = stand_point(world, seat, body)?;
    let skip = body.parts.clone();
    let room = |(x, y, z): (f32, f32, f32)| {
        let r = body.radius * 0.9;
        let mut points = Vec::new();
        for up in [0.4, body.height * 0.5, body.height - 0.3] {
            points.push(Vector3::new(x, y + up, z));
        }
        let mid = y + body.height * 0.5;
        for (dx, dz) in [(r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)] {
            points.push(Vector3::new(x + dx, mid, z + dz));
        }
        !axcenity_physics::inside_solids(world, assets, &points, &skip)
            .into_iter()
            .any(|inside| inside)
    };
    if room(first) {
        return Some(first);
    }
    let (center, half, orientation) = seat_box(world, seat)?;
    // The vehicle the seat is part of: its own parts may stand between
    // the seat and a spot, nothing else may.
    let vehicle = vehicle_of(world, seat);
    let mut own: Vec<InstanceId> = skip.clone();
    own.extend(world.descendants_iter(vehicle));
    // Its footprint along the ground, so a spot in a cabin's open
    // inside or under a bus isn't taken for outside it.
    let mut low = (f32::INFINITY, f32::INFINITY);
    let mut high = (f32::NEG_INFINITY, f32::NEG_INFINITY);
    for id in world.descendants_iter(vehicle) {
        let solid = world.get(id).is_some_and(|i| i.class().is_base_part());
        if let Some((c, h, _)) = seat_box(world, id).filter(|_| solid) {
            low = (low.0.min(c.x - h.x), low.1.min(c.z - h.z));
            high = (high.0.max(c.x + h.x), high.1.max(c.z + h.z));
        }
    }
    let outside = |(x, _, z): (f32, f32, f32)| {
        let r = body.radius;
        !(low.0 - r..=high.0 + r).contains(&x) || !(low.1 - r..=high.1 + r).contains(&z)
    };
    let open_to = |(x, y, z): (f32, f32, f32)| {
        let from = Vector3::new(x, y + body.height * 0.5, z);
        let to = Vector3::new(center.x, from.y, center.z);
        let toward = Vector3::new(to.x - from.x, 0.0, to.z - from.z);
        axcenity_physics::cast_ray_excluding(world, assets, from, toward, &own).is_none()
    };
    // The ground under a spot, from a step above where the feet would be
    // down to a fall's height below: a spot with none (off a quay's
    // edge) isn't taken.
    let on_ground = |(x, y, z): (f32, f32, f32)| {
        let from = Vector3::new(x, y + CLEAR_STEP_UP, z);
        let down = Vector3::new(0.0, -(CLEAR_STEP_UP + CLEAR_DROP), 0.0);
        axcenity_physics::cast_ray_excluding(world, assets, from, down, &own)
            .map(|hit| (x, hit.position.y + 0.05, z))
    };
    // Where it would have stood, on the ground there (a car that sank on
    // its springs puts its Exit a little under it).
    if let Some(spot) = on_ground(first).filter(|&spot| room(spot)) {
        return Some(spot);
    }
    // Out the way it would have stood first, then the other side, then
    // behind and in front, in the seat's own frame along the ground.
    let along = |v: Vector3| {
        let turned = rotate(orientation, v);
        let len = turned.x.hypot(turned.z);
        (len > 1e-3).then(|| (turned.x / len, turned.z / len))
    };
    let out = {
        let (dx, dz) = (first.0 - center.x, first.2 - center.z);
        let len = dx.hypot(dz);
        if len > 1e-3 {
            Some((dx / len, dz / len))
        } else {
            along(Vector3::new(-1.0, 0.0, 0.0))
        }
    }?;
    let ways = [
        out,
        (-out.0, -out.1),
        along(Vector3::new(0.0, 0.0, 1.0)).unwrap_or((out.1, -out.0)),
        along(Vector3::new(0.0, 0.0, -1.0)).unwrap_or((-out.1, out.0)),
    ];
    let start = half.x.max(half.z) + body.radius + STAND_GAP;
    let mut reach = 0.0;
    while reach <= CLEAR_SEARCH {
        for (dx, dz) in ways {
            let r = start + reach;
            let spot = (center.x + dx * r, first.1, center.z + dz * r);
            if !outside(spot) {
                continue;
            }
            if let Some(spot) = on_ground(spot).filter(|&spot| room(spot) && open_to(spot)) {
                return Some(spot);
            }
        }
        reach += CLEAR_STEP;
    }
    // Nowhere clear: where it would have stood, as before.
    Some(first)
}

/// The Model a seat is in (its car), the nearest one up from it, else the
/// seat alone: not a level's Model round everything.
fn vehicle_of(world: &World, seat: InstanceId) -> InstanceId {
    let mut at = world.get(seat).and_then(|i| i.parent());
    while let Some(id) = at {
        if id == world.workspace() {
            break;
        }
        if world.get(id).is_some_and(|i| i.class() == ClassName::Model) {
            return id;
        }
        at = world.get(id).and_then(|i| i.parent());
    }
    seat
}

fn is_vehicle_seat(world: &World, seat: InstanceId) -> bool {
    world.get(seat).map(|i| i.class()) == Some(ClassName::VehicleSeat)
}

/// The yaw of a camera looking the way a VehicleSeat faces (its -Z along
/// the ground), or `None` for a plain Seat.
fn vehicle_heading(world: &World, seat: InstanceId) -> Option<f32> {
    if !is_vehicle_seat(world, seat) {
        return None;
    }
    seat_heading(world, seat)
}

/// The way any seat faces (its -Z along the ground), as a yaw: 0 faces -Z,
/// turning toward -X as it grows (a character's facing and the camera's).
/// `None` for a seat on its side.
fn seat_heading(world: &World, seat: InstanceId) -> Option<f32> {
    let instance = world.get(seat)?;
    let orientation = instance.property("Orientation")?.as_vector3()?;
    let front = rotate(orientation, Vector3::new(0.0, 0.0, -1.0));
    if front.x.hypot(front.z) < 1e-3 {
        return None;
    }
    let heading = (-front.x).atan2(-front.z);
    heading.is_finite().then_some(heading)
}

/// `v` turned by an Orientation in degrees: Z first, then X, then Y.
fn rotate(orientation: Vector3, v: Vector3) -> Vector3 {
    let (sx, cx) = orientation.x.to_radians().sin_cos();
    let (sy, cy) = orientation.y.to_radians().sin_cos();
    let (sz, cz) = orientation.z.to_radians().sin_cos();
    let (x, y, z) = (v.x * cz - v.y * sz, v.x * sz + v.y * cz, v.z);
    let (y, z) = (y * cx - z * sx, y * sx + z * cx);
    Vector3::new(x * cy + z * sy, y, -x * sy + z * cy)
}

/// The character's Animator whose state machine has a `Sit` state, and the
/// state it's in (its starting state if it hasn't run yet).
fn sit_animator(world: &World, assets: &Assets, id: InstanceId) -> Option<(InstanceId, String)> {
    let holder = world.get(id)?.parent()?;
    world.descendants_iter(holder).find_map(|animator| {
        let instance = world.get(animator)?;
        if instance.class() != ClassName::Animator {
            return None;
        }
        let path = instance.property("StateMachine")?.as_str()?;
        if path.is_empty() {
            return None;
        }
        let file = axcenity_anim::read_state_machine(assets, path).ok()?;
        file.state(SIT_STATE)?;
        let current = world
            .animator(animator)
            .map(|state| state.current_state.clone())
            .filter(|state| !state.is_empty() && state != SIT_STATE);
        let back = current.or_else(|| file.starting_state().map(|state| state.name.clone()));
        Some((animator, back.unwrap_or_default()))
    })
}

fn play(world: &mut World, animator: InstanceId, state: &str) {
    if let Some(live) = world.animator_mut(animator) {
        live.play = Some(PlayRequest {
            state: state.to_owned(),
            blend: None,
        });
    }
}
