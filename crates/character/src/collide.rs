//! Moving a character's body through the world: each slice of a move is
//! swept against solid parts, steps up what it may, slides along walls,
//! finds the ground under it or flies, and rides what it stands on.

use crate::*;

/// One slice of a step: across, then up or down. Loose parts it walks
/// into are noted in `pushing`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn move_slice(
    world: &mut World,
    assets: &Assets,
    body: &mut Body,
    limits: &Limits,
    fall: &mut Fall,
    pushing: &mut push::Pushing,
    (dx, dz): (f32, f32),
    dt: f32,
) {
    let (dx, dz) = walls(world, assets, body, limits, pushing, dx, dz);
    body.shift(world, dx, 0.0, dz);
    let ahead = heading(dx, dz);
    if fall.grounded {
        match ground(world, assets, body, limits, ahead, dx.hypot(dz)) {
            Some(dy) => {
                body.shift(world, 0.0, dy, 0.0);
                return;
            }
            // Walked off an edge.
            None => {
                fall.grounded = false;
                fall.velocity = 0.0;
                fall.airborne = true;
            }
        }
    }
    fly(world, assets, body, fall, ahead, limits, dt);
}

/// The first solid hit along a ray, passing through sensors (`CanCollide`
/// off), the character's own body and parts in collision groups that don't
/// collide with it.
pub(crate) fn solid_hit(
    world: &World,
    assets: &Assets,
    body: &Body,
    origin: Vector3,
    direction: Vector3,
) -> Option<RayHit> {
    let params = QueryParams {
        filter: body.parts.clone(),
        collision_group: Some(body.group.clone()),
        respect_can_collide: true,
        characters: true,
        ..QueryParams::default()
    };
    raycast(world, assets, origin, direction, &params)
}

/// The first solid under a falling body's foot at `origin`. A foot
/// already inside a part lands on its top when that's no more than `step`
/// above (it fell past a ledge's side and drifted into it), and otherwise
/// passes it by (another player's character it was pushed into on this
/// device). Before, the probe stopped there, found no ground, and the
/// character fell through the floor (MP3b's bots).
pub(crate) fn landing_hit(
    world: &World,
    assets: &Assets,
    body: &Body,
    origin: Vector3,
    direction: Vector3,
    step: f32,
) -> Option<RayHit> {
    let mut params = QueryParams {
        filter: body.parts.clone(),
        collision_group: Some(body.group.clone()),
        respect_can_collide: true,
        characters: true,
        ..QueryParams::default()
    };
    for _ in 0..4 {
        let hit = raycast(world, assets, origin, direction, &params)?;
        if hit.distance > 0.0 {
            return Some(hit);
        }
        let only = QueryParams {
            filter: vec![hit.instance],
            include: true,
            ..QueryParams::default()
        };
        let above = Vector3::new(origin.x, origin.y + step, origin.z);
        if let Some(top) = raycast(world, assets, above, Vector3::new(0.0, -step, 0.0), &only)
            && top.distance > 0.0
        {
            return Some(top);
        }
        params.filter.push(hit.instance);
    }
    None
}

/// A horizontal ray from the middle of the body at height `y`, reaching the
/// move plus the body's radius.
pub(crate) fn ray_across(
    world: &World,
    assets: &Assets,
    body: &Body,
    y: f32,
    dx: f32,
    dz: f32,
) -> Option<RayHit> {
    let len = dx.hypot(dz);
    let reach = len + body.radius;
    let origin = Vector3::new(body.pivot_x, y, body.pivot_z);
    let direction = Vector3::new(dx / len * reach, 0.0, dz / len * reach);
    solid_hit(world, assets, body, origin, direction)
}

/// Heights above the step limit where anything that isn't walkable ground
/// is a wall: just above a step, the middle, and just under the top.
pub(crate) fn wall_heights(body: &Body, limits: &Limits) -> Vec<f32> {
    let lowest = body.feet_y + limits.step + 2.0 * SKIN;
    let top = body.feet_y + body.height - SKIN;
    let mut heights: Vec<f32> = Vec::new();
    for y in [lowest, body.feet_y + body.height * 0.5, top] {
        if y >= lowest && y <= top && heights.last().is_none_or(|last| y - last > SKIN) {
            heights.push(y);
        }
    }
    heights
}

/// The move left after walls and slopes too steep to climb, which stop the
/// character and let it slide along them. A low face it can stand on top
/// of is a step, and does not stop it. Loose parts among the walls go
/// into `pushing` (the rays reach only as far as this move takes the body).
pub(crate) fn walls(
    world: &World,
    assets: &Assets,
    body: &Body,
    limits: &Limits,
    pushing: &mut push::Pushing,
    dx: f32,
    dz: f32,
) -> (f32, f32) {
    let (mut dx, mut dz) = if limits.sweep {
        sweep(world, assets, body, limits, pushing, dx, dz)
    } else {
        (dx, dz)
    };
    for y in wall_heights(body, limits) {
        if heading(dx, dz).is_none() {
            return (dx, dz);
        }
        if let Some(hit) = ray_across(world, assets, body, y, dx, dz)
            && !limits.walkable(hit.normal)
        {
            pushing.note(world, &hit, dx, dz);
            (dx, dz) = slide(dx, dz, dx.hypot(dz), body.radius, hit);
        }
    }
    let Some(ahead) = heading(dx, dz) else {
        return (dx, dz);
    };
    if let Some(hit) = ray_across(world, assets, body, body.feet_y + SKIN, dx, dz)
        && !limits.walkable(hit.normal)
        // A loose part this character pushes is pushed, not stepped onto.
        && (pushing.takes(world, hit.instance) || !can_step(world, assets, body, limits, hit, ahead))
    {
        pushing.note(world, &hit, dx, dz);
        (dx, dz) = slide(dx, dz, dx.hypot(dz), body.radius, hit);
    }
    (dx, dz)
}

/// True when the low face that `hit` found has walkable ground on top of
/// it, no higher above the feet than the step limit.
pub(crate) fn can_step(
    world: &World,
    assets: &Assets,
    body: &Body,
    limits: &Limits,
    hit: RayHit,
    (ux, uz): (f32, f32),
) -> bool {
    let up = limits.step + SKIN;
    // Just past the face, looking down for its top.
    let origin = Vector3::new(
        hit.position.x + ux * 2.0 * SKIN,
        body.feet_y + up,
        hit.position.z + uz * 2.0 * SKIN,
    );
    let Some(top) = solid_hit(world, assets, body, origin, Vector3::new(0.0, -up, 0.0)) else {
        return false;
    };
    // A ray that starts inside something has found a face taller than a step.
    top.distance > 0.0 && limits.walkable(top.normal) && top.position.y - body.feet_y <= limits.step
}

/// The body's shape where the wall rays are (an upright cylinder from
/// just over the step limit to the head, as wide as the rays reach)
/// swept along the move: up to three walls slid along, as the rays do,
/// and a fourth stops it. It catches what passes between the rays: a thin
/// rail, a pillar off to the side, an edge (`CollisionMode` Sweep, AP2c).
/// Walkable ground it meets (a ramp's face) is left to the feet. A wall
/// it already touches at the start isn't a hit (the rays after it still
/// stop those).
pub(crate) fn sweep(
    world: &World,
    assets: &Assets,
    body: &Body,
    limits: &Limits,
    pushing: &mut push::Pushing,
    dx: f32,
    dz: f32,
) -> (f32, f32) {
    let lowest = body.feet_y + limits.step + 2.0 * SKIN;
    let top = body.feet_y + body.height - SKIN;
    // A little inside the rays' reach, so a body the move left at the
    // rays' distance from a wall doesn't start the next sweep inside it.
    let radius = body.radius - SKIN;
    if top - lowest <= SKIN || radius <= SKIN {
        return (dx, dz);
    }
    let shape = CastShape::Cylinder {
        center: Vector3::new(body.pivot_x, 0.5 * (lowest + top), body.pivot_z),
        radius,
        height: top - lowest,
    };
    let mut params = QueryParams {
        filter: body.parts.clone(),
        collision_group: Some(body.group.clone()),
        respect_can_collide: true,
        characters: true,
        ..QueryParams::default()
    };
    let (mut dx, mut dz) = (dx, dz);
    let mut walls = 0;
    for _ in 0..8 {
        let len = dx.hypot(dz);
        if len < 1e-6 {
            break;
        }
        let Some(hit) = shapecast(world, assets, shape, Vector3::new(dx, 0.0, dz), &params) else {
            break;
        };
        if limits.walkable(hit.normal) {
            params.filter.push(hit.instance);
            continue;
        }
        pushing.note(world, &hit, dx, dz);
        // Stop SKIN short of the wall across it, however slanted the move.
        let nlen = hit.normal.x.hypot(hit.normal.z);
        let into = if nlen < 1e-4 {
            1.0
        } else {
            -(dx * hit.normal.x + dz * hit.normal.z) / (len * nlen)
        };
        let allowed = (hit.distance - SKIN / into.max(0.1)).clamp(0.0, len);
        walls += 1;
        if walls == 4 {
            return (dx / len * allowed, dz / len * allowed);
        }
        (dx, dz) = slide_from(dx, dz, len, allowed, hit.normal);
    }
    (dx, dz)
}

pub(crate) fn slide(dx: f32, dz: f32, len: f32, radius: f32, hit: RayHit) -> (f32, f32) {
    let allowed = (hit.distance - radius - SKIN).clamp(0.0, len);
    slide_from(dx, dz, len, allowed, hit.normal)
}

/// The move `allowed` of the way to a wall with `normal`, and the rest
/// slid along it.
pub(crate) fn slide_from(dx: f32, dz: f32, len: f32, allowed: f32, normal: Vector3) -> (f32, f32) {
    let moved_x = dx / len * allowed;
    let moved_z = dz / len * allowed;
    let nlen = normal.x.hypot(normal.z);
    if nlen < 1e-4 {
        return (moved_x, moved_z);
    }
    let nx = normal.x / nlen;
    let nz = normal.z / nlen;
    // Whatever is left after reaching the wall slides along it.
    let remain_x = dx - moved_x;
    let remain_z = dz - moved_z;
    let into = remain_x * nx + remain_z * nz;
    if into >= 0.0 {
        return (moved_x, moved_z);
    }
    (
        moved_x + remain_x - into * nx,
        moved_z + remain_z - into * nz,
    )
}

/// How far to move the feet up (positive) or down to stay on the ground
/// after moving `moved` units across, or `None` when there's no ground in
/// reach: the character walked off an edge.
pub(crate) fn ground(
    world: &World,
    assets: &Assets,
    body: &Body,
    limits: &Limits,
    ahead: Option<(f32, f32)>,
    moved: f32,
) -> Option<f32> {
    let up = limits.step + SKIN;
    // Far enough down to follow the steepest walkable slope, and to step
    // down a ledge no taller than a step.
    let down = limits.step.max(moved * limits.slope_tan) + SKIN;
    let mut best: Option<f32> = None;
    for (x, z) in body.ground_points(ahead) {
        let origin = Vector3::new(x, body.feet_y + up, z);
        let direction = Vector3::new(0.0, -(up + down), 0.0);
        let Some(hit) = solid_hit(world, assets, body, origin, direction) else {
            continue;
        };
        // Starting inside something means a ledge taller than a step.
        if hit.distance <= 0.0 {
            continue;
        }
        let dy = hit.position.y - body.feet_y;
        // Moving onto ground steeper than the limit is refused. Ground the
        // feet are already on is kept, so a character that landed on a
        // steep slope stands still.
        if dy > limits.step || (dy.abs() > SKIN && !limits.walkable(hit.normal)) {
            continue;
        }
        best = Some(best.map_or(dy, |best| best.max(dy)));
    }
    best
}

/// Rises or falls under gravity for `dt` seconds, stopping under a ceiling
/// and landing on whatever solid is below.
pub(crate) fn fly(
    world: &mut World,
    assets: &Assets,
    body: &mut Body,
    fall: &mut Fall,
    ahead: Option<(f32, f32)>,
    limits: &Limits,
    dt: f32,
) {
    let step = limits.step;
    let start = fall.velocity;
    fall.velocity -= gravity(world) * limits.gravity_scale * dt;
    if limits.terminal > 0.0 {
        fall.velocity = fall.velocity.max(-limits.terminal);
    }
    let dy = (start + fall.velocity) * 0.5 * dt;
    if dy > 0.0 {
        let origin = Vector3::new(body.pivot_x, body.feet_y + body.height - SKIN, body.pivot_z);
        let rise = match solid_hit(
            world,
            assets,
            body,
            origin,
            Vector3::new(0.0, dy + SKIN, 0.0),
        ) {
            Some(hit) => {
                fall.velocity = 0.0;
                (hit.distance - 2.0 * SKIN).clamp(0.0, dy)
            }
            None => dy,
        };
        body.shift(world, 0.0, rise, 0.0);
    } else if dy < 0.0 {
        let mut landing: Option<f32> = None;
        for (x, z) in body.ground_points(ahead) {
            let origin = Vector3::new(x, body.feet_y + SKIN, z);
            let direction = Vector3::new(0.0, dy - SKIN, 0.0);
            if let Some(hit) = landing_hit(world, assets, body, origin, direction, step) {
                let to = hit.position.y - body.feet_y;
                landing = Some(landing.map_or(to, |landing| landing.max(to)));
            }
        }
        match landing {
            Some(to) => {
                body.shift(world, 0.0, to, 0.0);
                if fall.airborne {
                    fall.landed = Some(-fall.velocity);
                }
                fall.grounded = true;
                fall.airborne = false;
                fall.velocity = 0.0;
            }
            None => {
                body.shift(world, 0.0, dy, 0.0);
                fall.airborne = true;
            }
        }
    }
}

/// The part right under the middle of the body's feet, if any: what a
/// script, a tween or a SplineFollower moves (Phase 73), or what physics
/// moves (AP2a). Physics leaves out the contacts between a character and
/// a part it rides ([`Controllers::riders`]), so the character, held still
/// for physics, doesn't press into it or stop it rising. A part the feet
/// are inside (another character pressed into this one) is passed by.
pub(crate) fn standing_on(world: &World, assets: &Assets, body: &Body) -> Option<InstanceId> {
    let origin = Vector3::new(body.pivot_x, body.feet_y + SKIN, body.pivot_z);
    let direction = Vector3::new(0.0, -(4.0 * SKIN + 0.1), 0.0);
    let mut params = QueryParams {
        filter: body.parts.clone(),
        collision_group: Some(body.group.clone()),
        respect_can_collide: true,
        characters: true,
        ..QueryParams::default()
    };
    for _ in 0..4 {
        let hit = raycast(world, assets, origin, direction, &params)?;
        if hit.distance > 0.0 {
            return Some(hit.instance);
        }
        // The feet are inside it (another player's character pressed
        // into this one, as two made on a small SpawnLocation are): it
        // isn't ground to ride, or each carries the other wherever it goes.
        params.filter.push(hit.instance);
    }
    None
}

/// How far a part physics moves will go in `dt` at the speed it had at
/// the last step; `None` for an anchored part (a script or a tween moves
/// it, and it's ridden as before, a step behind) or a still one.
pub(crate) fn lead(world: &World, part: InstanceId, dt: f32) -> Option<Vector3> {
    if flag(world, part, "Anchored") {
        return None;
    }
    let velocity = world
        .get(part)?
        .property("AssemblyLinearVelocity")
        .and_then(Value::as_vector3)?;
    let ahead = Vector3::new(velocity.x * dt, velocity.y * dt, velocity.z * dt);
    let far = (ahead.x * ahead.x + ahead.y * ahead.y + ahead.z * ahead.z).sqrt();
    (finite(ahead) && far > 1e-6 && far < MAX_CARRY).then_some(ahead)
}

/// Moves the body as far as the part under it moved (and round it, as far
/// as it turned) since `footing` was taken.
/// Moves `body` with the part it stands on, as far as the part moved since
/// the last step, and returns how far that was (nothing when the part is
/// gone, or jumped further than `MAX_CARRY` and doesn't carry its riders
/// however far it goes).
pub(crate) fn carry(world: &mut World, body: &mut Body, footing: &Footing) -> Vector3 {
    let none = Vector3::new(0.0, 0.0, 0.0);
    let Some(now) = Footing::of(world, footing.part) else {
        return none;
    };
    let turn = (now.yaw - footing.yaw).to_radians();
    let (sin, cos) = turn.sin_cos();
    // Where the feet were from the part, turned with it.
    let x = body.pivot_x - footing.position.x;
    let y = body.feet_y - footing.position.y;
    let z = body.pivot_z - footing.position.z;
    let to = Vector3::new(
        now.position.x + x * cos + z * sin,
        now.position.y + y,
        now.position.z - x * sin + z * cos,
    );
    let (dx, dy, dz) = (to.x - body.pivot_x, to.y - body.feet_y, to.z - body.pivot_z);
    if !now.carries && (dx * dx + dy * dy + dz * dz).sqrt() > MAX_CARRY {
        return none;
    }
    body.shift(world, dx, dy, dz);
    Vector3::new(dx, dy, dz)
}

pub(crate) fn translate(world: &mut World, parts: &[InstanceId], dx: f32, dy: f32, dz: f32) {
    for &id in parts {
        let Some(position) = world
            .get(id)
            .and_then(|instance| instance.property("Position"))
            .and_then(Value::as_vector3)
        else {
            continue;
        };
        if !finite(position) {
            continue;
        }
        let next = Vector3::new(position.x + dx, position.y + dy, position.z + dz);
        let _ = world.set_property(id, "Position", Value::Vector3(next));
    }
}
