//! The server's checks of where a device says its character went, beyond
//! speed (multiplayer readiness MP3b): through a wall, or kept in the air
//! longer than a jump lasts. A refused move is moved back
//! ([`CharacterCheck`](crate::CharacterCheck)); many in a row are
//! [`Strikes`], which flag the player.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_physics::{CastShape, QueryParams, RayHit, gravity, raycast, shapecast};
use axcenity_shield::MovementPolicy;

/// Why a device is flagged for its character's or parts' moves: what
/// follows "their device" in the log and the kick message.
pub const TOO_FAST: &str = "moved its character faster than it can go";
pub const THROUGH_WALL: &str = "moved its character through a wall";
pub const IN_THE_AIR: &str = "kept its character in the air";
pub const PART_TOO_FAST: &str = "moved a part faster than physics does";
/// An owned part's path through an anchored part or Terrain, when the
/// game's Shield policy checks parts for walls (Shield Phase 2a).
pub const PART_THROUGH_WALL: &str = "moved a part through a wall";
/// A seat claim the server refused: out of reach, `Disabled` or taken
/// (EA07-4).
pub const SEAT_REFUSED: &str = "claimed a seat it can't sit in";

/// How far into solid a move's path may go before it's through a wall:
/// room for a path that cuts a corner between two updates.
pub const WALL_DEPTH: f64 = 0.3;
/// How close to a part's side a character's middle may be inside it: a
/// character falling past an edge brushes it (MP1's bots, 0.06 units in).
/// Walls thinner than twice this aren't checked.
pub(crate) const SHALLOW: f32 = 0.25;

/// How far below its feet a character is still standing on something.
pub(crate) const SUPPORT_REACH: f64 = 1.5;
/// Seconds a character may seem in the air before the check starts, for
/// packets that arrive late.
pub(crate) const AIR_GRACE: f64 = 0.3;
/// Units over the highest a jump reaches.
pub(crate) const AIR_SLACK: f64 = 2.0;
/// The slowest a device's game may run against the server's clock while
/// its character falls (Shield Phase 11): a player's frame steps at most
/// 0.1 s, so a game at 2.5 frames a second, or one that hitches, falls
/// slower than real time, and was flagged for keeping its character in
/// the air off the edge of a map. The fall after a jump's top counts at
/// this share of the server's seconds: hovering at a jump's top is moved
/// back after about 1.3 s instead of 0.75 s.
pub(crate) const SLOWEST_FALL: f64 = 0.25;
/// Parts an unanchored part on a path is passed by, at most.
pub(crate) const SKIPS: usize = 4;

/// Whether the path from `was` to `to` (a character's root, where the
/// server had it and where the device says it went) goes through an
/// anchored solid part or Terrain, or ends inside one. Only deep counts:
/// more than [`WALL_DEPTH`] along the path and more than [`SHALLOW`] from
/// every side, since a character's middle brushes a part's edge as it
/// falls past it. `skip` is passed by: the players' characters. Parts the
/// path starts deep inside are passed by too, so a character stuck in a
/// part may walk out of it.
pub fn through_wall(
    world: &World,
    assets: &Assets,
    group: Option<String>,
    skip: Vec<InstanceId>,
    was: Vector3,
    to: Vector3,
) -> bool {
    wall_through(world, assets, group, skip, was, to).is_some()
}

/// [`through_wall`], with the part (or Terrain) that makes it a wall.
pub fn wall_through(
    world: &World,
    assets: &Assets,
    group: Option<String>,
    skip: Vec<InstanceId>,
    was: Vector3,
    to: Vector3,
) -> Option<InstanceId> {
    let path = Vector3::new(to.x - was.x, to.y - was.y, to.z - was.z);
    let length = path.x.hypot(path.y).hypot(path.z);
    if length <= f32::EPSILON {
        return None;
    }
    let along = |from: Vector3, by: f32| {
        let t = by / length;
        Vector3::new(
            from.x + path.x * t,
            from.y + path.y * t,
            from.z + path.z * t,
        )
    };
    let mut params = QueryParams {
        filter: skip,
        collision_group: group,
        respect_can_collide: true,
        characters: true,
        ..QueryParams::default()
    };
    let enters = wall_hit(world, assets, &mut params, was, path, true)?;
    // From the far end back: where the path leaves solid.
    let back = Vector3::new(-path.x, -path.y, -path.z);
    let leaves = wall_hit(world, assets, &mut params, to, back, false)?;
    if leaves.distance <= f32::EPSILON && deep_inside(world, assets, to, leaves.instance) {
        return Some(leaves.instance);
    }
    let inside = length - enters.distance - leaves.distance;
    if f64::from(inside) <= WALL_DEPTH {
        return None;
    }
    let entry = along(was, enters.distance);
    let exit = along(was, length - leaves.distance);
    if enters.instance == leaves.instance {
        let middle = along(entry, 0.5 * inside);
        deep_inside(world, assets, middle, enters.instance).then_some(enters.instance)
    } else {
        let depth = WALL_DEPTH as f32;
        if deep_inside(world, assets, along(entry, depth), enters.instance) {
            Some(enters.instance)
        } else {
            deep_inside(world, assets, along(exit, -depth), leaves.instance)
                .then_some(leaves.instance)
        }
    }
}

/// How long a part must stay where it is before the server trusts that a
/// device sees it in the same place (a lift a SplineFollower or a tween
/// moves is somewhere else on the device, by the player's latency).
pub(crate) const STILL_FOR: f64 = 2.0;
/// How many times a part may have moved, ever, and still count as one
/// that stays put the first time the wall check meets it: placing it
/// (loading, a Script building the map) moves it a few times.
pub(crate) const PLACED_MOVES: u64 = 8;

/// Which parts a character's wall check met have stayed put (Shield
/// Phase 11), by their `motion_revision`.
#[derive(Debug, Default)]
pub struct StillParts {
    seen: rustc_hash::FxHashMap<InstanceId, (u64, f64)>,
}

impl StillParts {
    /// Whether `part` has stayed put for [`STILL_FOR`] seconds by `now`,
    /// as far as the server knows: a part never moved since it was placed
    /// has; one that moved since it was last asked about hasn't. Terrain
    /// always has.
    pub fn still(&mut self, world: &World, part: InstanceId, now: f64) -> bool {
        let Some(instance) = world.get(part) else {
            return true;
        };
        let moves = instance.motion_revision();
        let (seen, since) = self.seen.entry(part).or_insert_with(|| {
            let since = if moves <= PLACED_MOVES {
                f64::NEG_INFINITY
            } else {
                now
            };
            (moves, since)
        });
        if *seen != moves {
            (*seen, *since) = (moves, now);
        }
        now - *since >= STILL_FOR
    }
}

/// [`through_wall`] for a character's move, checked the way its
/// controller probes the world (`axcenity_character::probe_heights`,
/// taken where the server has it), since a part none of its probes meets
/// never stops it (Shield Phase 11). The controller moves across first,
/// at the heights it was at, then up or down where it went:
///
/// - Across: its root's path, as before, and the level path at one of the
///   heights its walking probes look for walls at. A part between those
///   never stops it, so an honest character's body slips into it (the
///   crowd scene's Beacon, a ball at chest height, got a bot kicked).
/// - Up or down, over where it went: its feet's path when it falls, its
///   head's when it rises. A root that comes down no further than a
///   crouch lowers it may only have crouched, its feet still (once:
///   `lowered`, kept per character, is how much of that is used). A character sinking through a floor goes feet
///   first (the `noclip` bot); one whose root is in a lamp between its
///   feet and its head falls out of it (the crowd scene's Spotlight held
///   an honest bot there).
///
/// That holds for parts that stay put ([`StillParts`]). A moving part is
/// somewhere else on the device by the player's latency (a lift turning
/// back rises into the feet the device has still going down), so for one
/// the root's path alone decides, as it did before. So it does for every
/// part under `CollisionMode` "Sweep".
#[allow(clippy::too_many_arguments)]
pub fn character_through_wall(
    world: &World,
    assets: &Assets,
    controller: InstanceId,
    group: Option<String>,
    skip: &[InstanceId],
    still: &mut StillParts,
    lowered: &mut f32,
    now: f64,
    was: Vector3,
    to: Vector3,
) -> bool {
    // The part a path at `height` (where the root is at `was.y`) goes
    // through, passing by `also`.
    let path = |height: f32, from: Vector3, end: Vector3, also: &[InstanceId]| {
        let at = |p: Vector3| Vector3::new(p.x, p.y + height - was.y, p.z);
        let skip = skip.iter().chain(also).copied().collect();
        wall_through(world, assets, group.clone(), skip, at(from), at(end))
    };
    let Some(probes) = axcenity_character::probe_heights(world, controller) else {
        return path(was.y, was, to, &[]).is_some();
    };
    // The root's path through a moving part, or else whether it went
    // through one that stays put.
    let mut passed = Vec::new();
    let mut root_through_still = false;
    while passed.len() <= SKIPS
        && let Some(part) = path(was.y, was, to, &passed)
    {
        if !still.still(world, part, now) {
            return true;
        }
        root_through_still = true;
        passed.push(part);
    }
    let level = Vector3::new(to.x, was.y, to.z);
    if root_through_still
        && probes
            .walls
            .iter()
            .any(|&height| path(height, was, level, &[]).is_some())
    {
        return true;
    }
    if to.y == was.y {
        return false;
    }
    // Up or down, through a part that stays put: moving ones were the
    // root's.
    let end = if to.y < was.y {
        probes.feet
    } else {
        probes.head
    };
    let mut through = |from: f32, upto: f32| {
        let (from, upto) = (
            Vector3::new(level.x, from, level.z),
            Vector3::new(to.x, upto, to.z),
        );
        let mut passed = Vec::new();
        while passed.len() <= SKIPS
            && let Some(part) = path(end, from, upto, &passed)
        {
            if still.still(world, part, now) {
                return true;
            }
            passed.push(part);
        }
        false
    };
    if to.y > was.y {
        // Standing up gives back what a crouch used (below).
        *lowered = (*lowered - (to.y - was.y)).max(0.0);
        return through(was.y, to.y);
    }
    // A crouch (or a slide from a run) lowers the root toward the feet,
    // which stay where they were, while the server's copy stands and would
    // have them in the floor (2026-12-29). `lowered` is how far its moves
    // down have lowered the root that way, so its feet are that much
    // higher than the copy's; a crouch lowers it once, as far as
    // `crouch`, and a client that sinks a little at a time is still caught.
    let used = *lowered;
    if !through(was.y + used, to.y + used) {
        return false;
    }
    let crouched = (probes.crouch - used).clamp(0.0, was.y - to.y);
    if crouched <= 0.0 {
        return true;
    }
    if to.y + crouched < was.y && through(was.y + used, to.y + used + crouched) {
        return true;
    }
    *lowered = used + crouched;
    false
}

/// Whether `point` is inside `part` further than [`SHALLOW`] from it
/// along each axis: a ray from each of the six points that far away back
/// to it starts inside too.
fn deep_inside(world: &World, assets: &Assets, point: Vector3, part: InstanceId) -> bool {
    let params = QueryParams {
        filter: vec![part],
        include: true,
        ..QueryParams::default()
    };
    let axes = [
        (1.0, 0.0, 0.0),
        (-1.0, 0.0, 0.0),
        (0.0, 1.0, 0.0),
        (0.0, -1.0, 0.0),
        (0.0, 0.0, 1.0),
        (0.0, 0.0, -1.0),
    ];
    axes.into_iter().all(|(x, y, z)| {
        let out = Vector3::new(
            point.x + x * SHALLOW,
            point.y + y * SHALLOW,
            point.z + z * SHALLOW,
        );
        let back = Vector3::new(-x * SHALLOW, -y * SHALLOW, -z * SHALLOW);
        raycast(world, assets, out, back, &params).is_some_and(|hit| hit.distance <= f32::EPSILON)
    })
}

/// The first anchored solid part or Terrain along the ray, passing by
/// unanchored parts (which a character may push) and, when `escape`, any
/// it starts deep inside (only just inside is a way in); both are added
/// to `params`' filter.
fn wall_hit(
    world: &World,
    assets: &Assets,
    params: &mut QueryParams,
    origin: Vector3,
    direction: Vector3,
    escape: bool,
) -> Option<RayHit> {
    for _ in 0..=SKIPS {
        let hit = raycast(world, assets, origin, direction, params)?;
        let instance = world.get(hit.instance)?;
        let fixed = instance.class() == ClassName::Terrain
            || instance.property("Anchored").and_then(Value::as_bool) == Some(true);
        let stuck = escape
            && hit.distance <= f32::EPSILON
            && deep_inside(world, assets, origin, hit.instance);
        if fixed && !stuck {
            return Some(hit);
        }
        params.filter.push(hit.instance);
    }
    None
}

/// Whether the character whose root is at `at` stands on something, or
/// nearly: a solid part or Terrain within [`SUPPORT_REACH`] under its
/// lowest part. `character` (where the server has it) is passed by.
pub fn supported(world: &World, assets: &Assets, character: InstanceId, at: Vector3) -> bool {
    let Some((feet, width)) = feet_below(world, character) else {
        return true;
    };
    let params = QueryParams {
        filter: vec![character],
        respect_can_collide: true,
        ..QueryParams::default()
    };
    let down = Vector3::new(0.0, -(feet + SUPPORT_REACH) as f32, 0.0);
    // Under its middle first; then its width, for one on an edge.
    if raycast(world, assets, at, down, &params).is_some() {
        return true;
    }
    let radius = (0.5 * width).max(0.5) as f32;
    let ball = CastShape::Ball { center: at, radius };
    let down = Vector3::new(
        0.0,
        -(feet + SUPPORT_REACH - f64::from(radius)).max(0.1) as f32,
        0.0,
    );
    shapecast(world, assets, ball, down, &params).is_some()
}

/// How far below the lowest part fixed in place (anchored, or Terrain) a
/// character is lost: nothing is in reach that far down.
pub(crate) const BELOW_THE_WORLD: f64 = 100.0;

/// Whether every one of `points` is more than [`BELOW_THE_WORLD`] under
/// every anchored part
/// and Terrain in the Workspace (each taken as low as half its diagonal,
/// however it's turned), the players' `characters` aside. Never in a world
/// with none, which has no map to fall off.
pub fn below_the_world(world: &World, characters: &[InstanceId], points: &[Vector3]) -> bool {
    let theirs: std::collections::HashSet<InstanceId> = characters
        .iter()
        .flat_map(|&character| world.descendants_iter(character))
        .collect();
    let vector = |id: InstanceId, name: &str| world.get(id)?.property(name)?.as_vector3();
    let lowest = world
        .descendants_iter(world.workspace())
        .filter(|id| !theirs.contains(id))
        .filter(|&id| {
            world.get(id).is_some_and(|i| {
                i.class() == ClassName::Terrain
                    || (i.class().is_base_part()
                        && i.property("Anchored").and_then(Value::as_bool) == Some(true))
            })
        })
        .filter_map(|id| Some((vector(id, "Position")?, vector(id, "Size")?)))
        .map(|(p, s)| f64::from(p.y) - 0.5 * f64::from(s.x.hypot(s.y).hypot(s.z)))
        .fold(f64::INFINITY, f64::min);
    lowest.is_finite()
        && points
            .iter()
            .all(|at| f64::from(at.y) < lowest - BELOW_THE_WORLD)
}

/// How far its root is above the bottom of `character`'s lowest part, and
/// how wide its root is, as the server has them.
/// Whether `character`, its root at `at`, is beside a ladder or (with
/// `WallClimb` on its controller) a wall it climbs (advanced physics
/// AP2d): held there, it's supported however high it is.
pub fn clings(
    world: &World,
    assets: &Assets,
    character: InstanceId,
    controller: InstanceId,
    at: Vector3,
) -> bool {
    let Some((feet, _)) = feet_below(world, character) else {
        return false;
    };
    axcenity_character::climb::clings(
        world,
        assets,
        character,
        controller,
        at,
        half_width(world, character) as f32,
        feet as f32,
    )
}

/// How far across the ground `character`'s parts reach from its root,
/// however they're turned: a device measures its body by all of them
/// when it has no root part.
fn half_width(world: &World, character: InstanceId) -> f64 {
    let vector = |id: InstanceId, name: &str| world.get(id)?.property(name)?.as_vector3();
    let Some(root) =
        crate::ownership::root_of(world, character).and_then(|r| vector(r, "Position"))
    else {
        return 0.0;
    };
    world
        .descendants_iter(character)
        .filter(|&id| world.get(id).is_some_and(|i| i.class().is_base_part()))
        .filter_map(|id| Some((vector(id, "Position")?, vector(id, "Size")?)))
        .map(|(at, s)| {
            f64::from((at.x - root.x).hypot(at.z - root.z)) + 0.5 * f64::from(s.x.hypot(s.z))
        })
        .fold(0.0, f64::max)
}

fn feet_below(world: &World, character: InstanceId) -> Option<(f64, f64)> {
    let root = crate::ownership::root_of(world, character)?;
    let vector = |id: InstanceId, name: &str| world.get(id)?.property(name)?.as_vector3();
    let root_at = vector(root, "Position")?;
    let root_size = vector(root, "Size")?;
    let lowest = world
        .descendants_iter(character)
        .filter(|&id| world.get(id).is_some_and(|i| i.class().is_base_part()))
        .filter_map(|id| Some((vector(id, "Position")?, vector(id, "Size")?)))
        // Half its diagonal: low enough however it's turned.
        .map(|(at, s)| f64::from(at.y) - 0.5 * f64::from(s.x.hypot(s.y).hypot(s.z)))
        .fold(f64::INFINITY, f64::min);
    let feet = (f64::from(root_at.y) - lowest).max(0.0);
    Some((feet, f64::from(root_size.x.max(root_size.z))))
}

/// The highest a character may be `seconds` after it last stood at
/// `height`, with `jump_height`: a jump's arc, flat at its top for as long
/// as it rises, then falling at `Workspace.Gravity` for [`SLOWEST_FALL`]
/// of the time, with the policy's `tolerance` on the jump. `gravity_scale`
/// is the controller's `GravityScale`: it falls and launches by that share
/// of the pull. `None` when nothing pulls it down.
pub fn highest(
    world: &World,
    height: f64,
    jump_height: f64,
    gravity_scale: f64,
    seconds: f64,
    tolerance: f64,
) -> Option<f64> {
    let scale = gravity_scale.max(0.0);
    let fall = f64::from(gravity(world)) * scale;
    if fall <= 0.0 {
        return None;
    }
    let launch = (2.0 * f64::from(axcenity_physics::GRAVITY) * scale * jump_height.max(0.0)).sqrt();
    let rises = launch / fall;
    let top = height + launch * launch / (2.0 * fall) * tolerance + AIR_SLACK;
    let falling = (seconds - AIR_GRACE - rises).max(0.0) * SLOWEST_FALL;
    Some(top - 0.5 * fall * falling * falling)
}

/// Refused moves, forgiven over time: a device that keeps making them is
/// flagged once a second (or the rule's `flag_every_seconds`, Phase 5). How many it may make, and how fast they're
/// forgiven, is the game's Shield policy (`MovementPolicy`: by default
/// 40, 4 a second, so a lag spike's round trip of refusals, 18 at 300 ms,
/// is forgiven and a cheat going twice as fast as it may is flagged within
/// seconds).
#[derive(Clone, Copy, Debug, Default)]
pub struct Strikes {
    /// Strikes not yet forgiven.
    used: f64,
    at: f64,
    flagged: Option<f64>,
}

impl Strikes {
    /// A refusal no honest device earns (a seat out of reach) at `now`:
    /// every strike at once, so it's flagged (at most once every `every`
    /// seconds).
    pub fn strike_all(&mut self, now: f64, policy: &MovementPolicy, every: f64) -> bool {
        self.used = f64::from(policy.strikes) - 1.0;
        self.at = now;
        self.strike(now, policy, every)
    }

    /// One refused move at `now`: true when the device is to be flagged,
    /// at most once every `every` seconds (the refusing rule's
    /// `flag_every_seconds`; one count for all of a player's moves, as
    /// before Shield).
    pub fn strike(&mut self, now: f64, policy: &MovementPolicy, every: f64) -> bool {
        let forgiven = (now - self.at).max(0.0) * policy.strikes_back_per_second;
        self.used = (self.used - forgiven).max(0.0) + 1.0;
        self.at = now;
        if self.used < f64::from(policy.strikes) || self.flagged.is_some_and(|at| now - at < every)
        {
            return false;
        }
        self.flagged = Some(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lag_spikes_refusals_are_forgiven_but_a_cheats_are_flagged_once_a_second() {
        let policy = MovementPolicy::STANDARD;
        let mut strikes = Strikes::default();
        // A lag spike's 18 refusals (300 ms at 60 updates) every five
        // seconds: never flagged.
        for spike in 0..10 {
            for n in 0..18 {
                assert!(!strikes.strike(spike as f64 * 5.0 + n as f64 / 60.0, &policy, 1.0));
            }
        }
        // Every update refused for 5 seconds: flagged about once a second
        // once the strikes run out.
        let start = 60.0;
        let flags = (0..300)
            .filter(|&n| strikes.strike(start + n as f64 / 60.0, &policy, 1.0))
            .count();
        assert!((3..=5).contains(&flags), "{flags}");
    }

    #[test]
    fn a_games_policy_sets_how_many_strikes_and_how_fast_they_come_back() {
        // Shield Phase 2a: 3 strikes, one back a second.
        let policy = MovementPolicy {
            strikes: 3,
            strikes_back_per_second: 1.0,
            ..MovementPolicy::STANDARD
        };
        let mut strikes = Strikes::default();
        assert!(!strikes.strike(0.0, &policy, 1.0));
        assert!(!strikes.strike(0.0, &policy, 1.0));
        assert!(strikes.strike(0.0, &policy, 1.0), "the third");
        // Two seconds later two are forgiven: the next is the second again.
        let mut strikes = Strikes::default();
        for _ in 0..2 {
            assert!(!strikes.strike(0.0, &policy, 1.0));
        }
        assert!(!strikes.strike(2.0, &policy, 1.0));
        assert!(!strikes.strike(2.0, &policy, 1.0));
        assert!(strikes.strike(2.0, &policy, 1.0));
    }

    #[test]
    fn a_rules_flag_every_seconds_spaces_its_flags() {
        // Shield Phase 5: every update refused for 12 seconds, flagged
        // every 3 seconds instead of every second.
        let policy = MovementPolicy::STANDARD;
        let count = |every: f64| {
            let mut strikes = Strikes::default();
            (0..720)
                .filter(|&n| strikes.strike(n as f64 / 60.0, &policy, every))
                .count()
        };
        let (each_second, every_three) = (count(1.0), count(3.0));
        assert!((11..=12).contains(&each_second), "{each_second}");
        assert!((3..=4).contains(&every_three), "{every_three}");
    }

    /// A floor 60 units deep (its top at y = 0, its edge at z = -30), a
    /// wall a unit thick on it, and a slab a unit thick at x = 20.
    fn floor_and_wall() -> World {
        let mut world = World::new();
        for (position, size) in [
            (Vector3::new(0.0, -0.5, 0.0), Vector3::new(60.0, 1.0, 60.0)),
            (Vector3::new(0.0, 5.0, 10.0), Vector3::new(20.0, 10.0, 1.0)),
            (Vector3::new(20.0, 0.5, 0.0), Vector3::new(12.0, 1.0, 12.0)),
        ] {
            let id = world.create(ClassName::Part).unwrap();
            world.set_parent(id, Some(world.workspace())).unwrap();
            world
                .set_property(id, "Position", Value::Vector3(position))
                .unwrap();
            world
                .set_property(id, "Size", Value::Vector3(size))
                .unwrap();
            world
                .set_property(id, "Anchored", Value::Bool(true))
                .unwrap();
        }
        world
    }

    #[test]
    fn deep_paths_through_parts_are_walls_and_brushing_an_edge_is_not() {
        let world = floor_and_wall();
        let assets = Assets::default();
        let wall = |was: (f32, f32, f32), to: (f32, f32, f32)| {
            let v = |(x, y, z)| Vector3::new(x, y, z);
            through_wall(&world, &assets, None, Vec::new(), v(was), v(to))
        };
        // Across the wall in one update, and into it.
        assert!(wall((0.0, 3.0, 9.0), (0.0, 3.0, 11.0)));
        assert!(wall((0.0, 3.0, 9.3), (0.0, 3.0, 10.0)));
        // Up to it, and along it.
        assert!(!wall((0.0, 3.0, 9.0), (0.0, 3.0, 9.4)));
        assert!(!wall((-2.0, 3.0, 9.3), (2.0, 3.0, 9.3)));
        // Falling past the floor's edge, a twentieth of a unit inside it
        // (MP1's bots).
        assert!(!wall((5.0, 0.24, -29.95), (5.0, -0.7, -29.95)));
        assert!(!wall((5.0, -0.7, -29.95), (5.0, -3.0, -29.95)));
        // Sinking through the floor: the first step in is allowed, the
        // next isn't.
        assert!(!wall((5.0, 0.1, 0.0), (5.0, -0.2, 0.0)));
        assert!(wall((5.0, -0.2, 0.0), (5.0, -0.47, 0.0)));
        // Stuck deep inside the wall, it may walk out.
        assert!(!wall((0.0, 3.0, 10.0), (0.0, 3.0, 9.0)));
        // Down through a slab on the floor (a SpawnLocation), from just
        // inside its top to just inside the floor: each end is shallow,
        // the path isn't (the noclip bot).
        assert!(wall((20.0, 0.77, 0.0), (20.0, -0.03, 0.0)));
    }

    #[test]
    fn parts_placed_once_stay_put_and_moving_ones_count_only_after_resting() {
        let mut world = floor_and_wall();
        let floor = world.descendants(world.workspace())[0];
        let mut still = StillParts::default();
        assert!(still.still(&world, floor, 0.0), "placed, never moved");
        // A lift: moved every frame.
        let lift = world.create(ClassName::Part).unwrap();
        world.set_parent(lift, Some(world.workspace())).unwrap();
        for frame in 1..=PLACED_MOVES + 1 {
            let at = Vector3::new(0.0, frame as f32 * 0.1, 0.0);
            world
                .set_property(lift, "Position", Value::Vector3(at))
                .unwrap();
        }
        assert!(!still.still(&world, lift, 10.0), "it has moved");
        assert!(!still.still(&world, lift, 11.0), "not long enough yet");
        assert!(still.still(&world, lift, 10.0 + STILL_FOR), "it rested");
        world
            .set_property(
                lift,
                "Position",
                Value::Vector3(Vector3::new(0.0, 5.0, 0.0)),
            )
            .unwrap();
        assert!(!still.still(&world, lift, 20.0), "it moved again");
        // The floor, moved once by a Script: a mover for a while too.
        world
            .set_property(
                floor,
                "Position",
                Value::Vector3(Vector3::new(0.0, -1.0, 0.0)),
            )
            .unwrap();
        assert!(!still.still(&world, floor, 20.0));
        assert!(still.still(&world, floor, 20.0 + STILL_FOR));
    }

    #[test]
    fn a_jumps_arc_is_allowed_and_hovering_is_not() {
        let world = World::new();
        // JumpHeight 7.2: the top is reached in about a quarter second.
        let top = highest(&world, 0.0, 7.2, 1.0, 0.4, 1.15).unwrap();
        assert!(top > 7.2, "{top}");
        // Hovering at the top is refused within a second and a half
        // (Phase 11 lets a game at 2.5 frames a second fall).
        assert!(highest(&world, 0.0, 7.2, 1.0, 1.0, 1.15).unwrap() > top - 2.0);
        assert!(highest(&world, 0.0, 7.2, 1.0, 1.5, 1.15).unwrap() < 7.2);
        assert!(highest(&world, 10.0, 7.2, 1.0, 4.0, 1.15).unwrap() < 0.0);
    }
}
