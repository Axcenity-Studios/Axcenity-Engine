//! Scene queries that do not step the simulation: raycasts, shape casts
//! and overlap queries for scripts, and collider outlines for the editor's
//! visual-debug overlays.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};

use axcenity_assets::Assets;
use axcenity_core::{CFrame, ClassName, Instance, InstanceId, TerrainData, Value, Vector3, World};
use rapier3d::glamx::{Quat, Vec3};
use rapier3d::math::Pose;
use rapier3d::parry::query::{self, ShapeCastOptions, ShapeCastStatus};
use rapier3d::parry::shape::{Ball, Cuboid, Cylinder, Shape};
use rapier3d::prelude::{Collider, ColliderBuilder, Ray};

use super::{Groups, PartState, to_vec3, to_vector3};
use crate::ball_tree::BallTree;
use crate::shapes::{self, Form};

/// Where a ray or a cast shape first meets a collider, including a sensor
/// (`CanCollide` off).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub instance: InstanceId,
    pub position: Vector3,
    pub normal: Vector3,
    pub distance: f32,
    /// False when the hit is a sensor (`CanCollide` off). The ray still
    /// reports it. A kinematic character ignores those hits.
    pub can_collide: bool,
    /// Where it stands, when it's a plant's crown (a MeshPart or a
    /// Terrain's colliding plant whose model has leaves,
    /// `Model::has_leaves`): the middle of the bottom of its box, the foot
    /// of its trunk. Rain and snow fall partly through a crown, so it's no
    /// whole roof to what's under it, and snow drifts against its trunk.
    pub plant: Option<Vector3>,
}

/// Marks a Terrain's colliding plant with leaves among the query colliders
/// kept in [`TerrainColliders`] (their `user_data`, which nothing else
/// reads there: a simulated collider's weights are set in another copy).
const LEAVES_MARK: u128 = 1 << 127;
/// A Terrain's tree's trunk ([`shapes::FoliagePiece::Trunk`]): solid, and
/// a plant to rain, snow and sound.
const TRUNK_MARK: u128 = (1 << 127) | 1;
/// A Terrain's tree's crown, its whole hull ([`shapes::FoliagePiece::Crown`]):
/// found only by queries asking for crowns ([`QueryParams::crowns`], the
/// weather's [`surface_hits`]), so it shelters what's under it from rain and
/// snow but stops no one walking under it and no camera.
const CROWN_MARK: u128 = (1 << 127) | 2;

/// Where `collider`, found for `state`, stands if it's a plant's crown (a
/// MeshPart's model with leaves, or a Terrain's plant marked
/// [`LEAVES_MARK`]): the middle of the bottom of its box.
pub(crate) fn leafy(state: &PartState, collider: &Collider) -> Option<Vector3> {
    let plant = match &state.shape {
        Form::Mesh(Some(model), _) => model.has_leaves(),
        Form::Terrain(_) => [LEAVES_MARK, TRUNK_MARK, CROWN_MARK].contains(&collider.user_data),
        _ => false,
    };
    plant.then(|| {
        let aabb = collider.compute_aabb();
        let middle = aabb.center();
        Vector3::new(middle.x, aabb.mins.y, middle.z)
    })
}

/// Which parts a query finds: scripts' `RaycastParams` and
/// `OverlapParams`. The default finds every part, as [`cast_ray`] does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QueryParams {
    /// `FilterDescendantsInstances`: these, and everything inside them.
    pub filter: Vec<InstanceId>,
    /// `FilterType` Include: only the parts in `filter` are found. Else
    /// (Exclude) they're passed by.
    pub include: bool,
    /// Only parts in groups that collide with this one are found; `None`
    /// finds every group.
    pub collision_group: Option<String>,
    /// Passes by parts with `CanCollide` off.
    pub respect_can_collide: bool,
    /// Passes by parts with `CanQuery` off. Scripts' queries do; the
    /// characters' probes don't, so a solid part always stops them.
    pub respect_can_query: bool,
    /// A character's own movement probe (and the server's check of one):
    /// parts marked [`axcenity_core::STOPS_CHARACTERS`] are solid to it
    /// although their `CanCollide` is off.
    pub characters: bool,
    /// The most parts an overlap query lists; 0 lists them all.
    pub max_parts: usize,
    /// Also finds a Terrain's trees' crowns, which only shelter (weather,
    /// a character's footsteps under a roof); their trunks are always found.
    pub crowns: bool,
}

/// [`QueryParams`] made ready to test parts against.
pub(crate) struct Filter<'a> {
    world: &'a World,
    params: &'a QueryParams,
    listed: HashSet<InstanceId>,
    groups: Option<Groups>,
}

impl<'a> Filter<'a> {
    pub(crate) fn new(world: &'a World, params: &'a QueryParams) -> Self {
        Self {
            world,
            params,
            // A part is in the filter when it or an ancestor is listed,
            // which is looked up per part found: listing every listed
            // Instance's descendants for each query cost more than the
            // query (Shield Phase 11: a movement check's rays pass by all
            // 64 players' characters).
            listed: params.filter.iter().copied().collect(),
            groups: params
                .collision_group
                .as_deref()
                .map(|name| Groups::of(world, name)),
        }
    }

    /// True if `id` or an Instance it's inside is in the filter.
    fn lists(&self, id: InstanceId) -> bool {
        if self.listed.is_empty() {
            return false;
        }
        let mut at = Some(id);
        while let Some(current) = at {
            if self.listed.contains(&current) {
                return true;
            }
            at = self.world.get(current).and_then(Instance::parent);
        }
        false
    }

    /// True if `state` is solid to this query: `CanCollide` on, or a wall
    /// that stops characters when the query is a character's.
    pub(crate) fn solid(&self, state: &PartState) -> bool {
        state.can_collide || (self.params.characters && state.stops_characters)
    }

    /// True if the query finds `id`. `solid` is false for a sensor.
    fn admits(&self, id: InstanceId, state: &PartState, solid: bool) -> bool {
        self.lists(id) == self.params.include
            && (solid || !self.params.respect_can_collide)
            && (state.can_query || !self.params.respect_can_query)
            && self
                .groups
                .is_none_or(|groups| groups.collide(state.groups))
    }
}

/// The room a query can touch: a capsule from `from` to `to`, `radius`
/// wide. Parts wholly outside it are passed by before their colliders are
/// built, which is most of what a query would otherwise cost.
#[derive(Clone, Copy)]
pub(crate) struct Reach {
    from: Vec3,
    to: Vec3,
    radius: f32,
}

impl Reach {
    /// A capsule round the box from `low` to `high`: along its longest
    /// side, as wide as the diagonal of the other two. The weather's rays
    /// run straight down from far above to far below a patch of ground, and
    /// the ball round their box reached hundreds of units round the patch,
    /// so each batch walked every tree and chunk there.
    fn around_box(low: Vec3, high: Vec3) -> Self {
        let size = high - low;
        let middle = (low + high) / 2.0;
        let axis = if size.y >= size.x && size.y >= size.z {
            Vec3::Y
        } else if size.x >= size.z {
            Vec3::X
        } else {
            Vec3::Z
        };
        let along = size.dot(axis) / 2.0;
        Self {
            from: middle - axis * along,
            to: middle + axis * along,
            radius: (size - axis * size.dot(axis)).length() / 2.0,
        }
    }

    /// A ray from `origin` along `direction`, its length how far it reaches.
    pub(crate) fn ray(origin: Vec3, direction: Vec3) -> Self {
        Self {
            from: origin,
            to: origin + direction,
            radius: 0.0,
        }
    }

    /// `shape` at `pose`, swept along `direction`.
    fn swept(shape: &dyn Shape, pose: &Pose, direction: Vec3) -> Self {
        let aabb = shape.compute_aabb(pose);
        let from = aabb.center();
        Self {
            from,
            to: from + direction,
            radius: aabb.half_extents().length(),
        }
    }

    /// Whether a ball at `center`, `radius` wide, can touch this.
    fn touches(&self, center: Vec3, radius: f32) -> bool {
        let along = self.to - self.from;
        let length = along.length_squared();
        let t = if length > 0.0 {
            ((center - self.from).dot(along) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let reach = self.radius + radius;
        (self.from + along * t - center).length_squared() <= reach * reach
    }

    /// The ball `instance`, a Part or MeshPart, fits in: its collider is
    /// inside the box its Size makes (a model fills that box). `None` for
    /// anything without a Position and a Size, which isn't a part.
    fn ball_of(instance: &Instance) -> Option<(Vec3, f32)> {
        let vector = |name| instance.property(name).and_then(Value::as_vector3);
        let (Some(position), Some(size)) = (vector("Position"), vector("Size")) else {
            return None;
        };
        let half = to_vec3(size).abs().max(Vec3::splat(shapes::MIN_SIZE)) / 2.0;
        Some((to_vec3(position), half.length() + BOUND_MARGIN))
    }
}

/// Added to a part's bounding ball, so rounding can't lose a grazing hit.
const BOUND_MARGIN: f32 = 0.01;

/// A Terrain's colliders in its own space, kept between queries.
struct TerrainColliders {
    uid: u64,
    revision: u64,
    size: [u32; 3],
    /// The colliding models' keys when these were built: a reloaded model
    /// builds them again.
    models: Vec<(String, Option<u64>)>,
    ground: Collider,
    /// Each colliding plant, with the center and radius of a ball around it.
    foliage: Vec<(Vec3, f32, Collider)>,
    /// Each tree's crown (colliding or not), the same way: only queries
    /// asking for crowns look among these ([`QueryParams::crowns`]).
    crowns: Crowns,
}

/// A Terrain's trees' crowns, found by where they stand: a forest has
/// thousands (Overgrown Street's Forest terrain 14,581), and walking them
/// all took about 0.4 ms a query, where a few rays round the camera need
/// only the few dozen near them.
struct Crowns {
    /// Each crown, with the center and radius of a ball around it, in the
    /// terrain's own space.
    all: Vec<(Vec3, f32, Collider)>,
    /// Which crowns' balls reach into each `CROWN_CELL` square of ground
    /// (x, z in cells).
    cells: HashMap<(i32, i32), Vec<u32>>,
}

/// The side of a [`Crowns`] square, in units: about a big tree's crown
/// across.
const CROWN_CELL: f32 = 16.0;

impl Crowns {
    fn new(all: Vec<(Vec3, f32, Collider)>) -> Self {
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (index, (center, radius, _)) in all.iter().enumerate() {
            let (low, high) = Self::cells_of(
                *center - Vec3::splat(*radius),
                *center + Vec3::splat(*radius),
            );
            for x in low.0..=high.0 {
                for z in low.1..=high.1 {
                    cells.entry((x, z)).or_default().push(index as u32);
                }
            }
        }
        Self { all, cells }
    }

    fn cells_of(low: Vec3, high: Vec3) -> ((i32, i32), (i32, i32)) {
        let cell = |value: f32| (value / CROWN_CELL).floor().clamp(-1.0e6, 1.0e6) as i32;
        ((cell(low.x), cell(low.z)), (cell(high.x), cell(high.z)))
    }

    /// The crowns whose squares `reach` (in the terrain's own space, as
    /// `pose` places it) passes over, each once.
    fn near(&self, pose: &Pose, reach: &Reach) -> Vec<&(Vec3, f32, Collider)> {
        if self.all.is_empty() {
            return Vec::new();
        }
        let back = pose.inverse();
        let (from, to) = (back * reach.from, back * reach.to);
        let (low, high) = Self::cells_of(
            from.min(to) - Vec3::splat(reach.radius),
            from.max(to) + Vec3::splat(reach.radius),
        );
        // A reach wider than the forest itself: walk them all.
        let span =
            (i64::from(high.0) - i64::from(low.0) + 1) * (i64::from(high.1) - i64::from(low.1) + 1);
        if span as usize >= self.cells.len() {
            return self.all.iter().collect();
        }
        let mut found: Vec<u32> = (low.0..=high.0)
            .flat_map(|x| (low.1..=high.1).map(move |z| (x, z)))
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .copied()
            .collect();
        found.sort_unstable();
        found.dedup();
        found
            .into_iter()
            .map(|index| &self.all[index as usize])
            .collect()
    }
}

/// How many Terrains' colliders are kept (the oldest goes first).
const KEPT_TERRAINS: usize = 8;

/// A Terrain's colliders. Its heightfield is every height sample copied and
/// its foliage is a convex hull per plant, far too much to build per ray,
/// and queries have only the world to go on, so they're kept here by the
/// terrain's identity and revision (a copy of a terrain gets its own uid).
fn terrain_colliders(
    data: &Arc<TerrainData>,
    size: Vec3,
    assets: &Assets,
) -> Arc<TerrainColliders> {
    static BUILT: LazyLock<Mutex<Vec<Arc<TerrainColliders>>>> = LazyLock::new(Mutex::default);
    let (uid, revision) = (data.uid(), data.revision());
    let bits = size.to_array().map(f32::to_bits);
    let found = BUILT.lock().ok().and_then(|built| {
        built
            .iter()
            .find(|kept| kept.uid == uid && kept.revision == revision && kept.size == bits)
            .cloned()
    });
    if let Some(kept) = found
        && kept
            .models
            .iter()
            .all(|(path, key)| assets.model_blocking(path).map(|model| model.key()) == *key)
    {
        return kept;
    }
    let shape = Form::Terrain(shapes::TerrainShape {
        data: data.clone(),
        foliage_models: Vec::new(),
    });
    // As `shapes::foliage_colliders` builds them, each plant with leaves
    // marked.
    let (crowns, foliage): (Vec<_>, Vec<_>) = shapes::foliage_pieces(data, size, assets, true)
        .into_iter()
        .map(|(pose, form, form_size, piece)| {
            let mut collider = shapes::collider(&form, form_size);
            collider.set_position(pose * *collider.position());
            collider.user_data = match piece {
                shapes::FoliagePiece::Trunk => TRUNK_MARK,
                shapes::FoliagePiece::Crown => CROWN_MARK,
                shapes::FoliagePiece::Whole
                    if matches!(&form, Form::Mesh(Some(model), _) if model.has_leaves()) =>
                {
                    LEAVES_MARK
                }
                shapes::FoliagePiece::Whole => 0,
            };
            let aabb = collider.compute_aabb();
            (aabb.center(), aabb.half_extents().length(), collider)
        })
        .partition(|(_, _, collider)| collider.user_data == CROWN_MARK);
    let colliders = Arc::new(TerrainColliders {
        uid,
        revision,
        size: bits,
        models: shapes::foliage_model_keys(data, assets),
        ground: shapes::collider(&shape, size),
        foliage,
        crowns: Crowns::new(crowns),
    });
    if let Ok(mut built) = BUILT.lock() {
        built.retain(|kept| kept.uid != uid);
        if built.len() >= KEPT_TERRAINS {
            built.remove(0);
        }
        built.push(colliders.clone());
    }
    colliders
}

/// Each collider a query can find inside `reach`, with its part, its state
/// and whether it's solid: a part's own, and a Terrain's colliding foliage.
///
/// Parts are visited in tree order (a walk of the Workspace), so ties go
/// to the same part every time. Their bounding balls come from
/// [`WorkspaceBounds`], so a part far from `reach` costs a revision check
/// instead of reading its Position and Size by name.
fn candidates(
    world: &World,
    assets: &Assets,
    filter: &Filter,
    reach: Reach,
    visit: impl FnMut(InstanceId, &PartState, &Collider, bool),
) {
    candidates_at(world, assets, filter, reach, None, visit);
}

/// A part's place at another moment: its Position and Orientation.
pub type PastPose = (Vector3, Vector3);

/// [`candidates`], with each part `rewound` gives a pose tested there
/// instead of where it is now (lag compensation, Phase 81).
pub(crate) fn candidates_at(
    world: &World,
    assets: &Assets,
    filter: &Filter,
    reach: Reach,
    rewound: Option<&dyn Fn(InstanceId) -> Option<PastPose>>,
    mut visit: impl FnMut(InstanceId, &PartState, &Collider, bool),
) {
    let mut bounds = WorkspaceBounds::take(world);
    bounds.update_tree(world);
    bounds.refresh(world);
    let WorkspaceBounds {
        entries,
        balls,
        terrains,
        stale,
        ..
    } = &mut bounds;
    // A stale tree is neither searched nor kept up to date here.
    let mut balls = balls.as_mut().filter(|_| !*stale);
    // Only the parts near the reach, from the tree, when there is one and
    // nothing is tested somewhere else than where it is now; in tree order
    // either way, so ties go to the same part as walking every one.
    let near = match (rewound, &balls) {
        (None, Some(tree)) => {
            let mut found = Vec::new();
            tree.near(reach.from, reach.to, reach.radius, &mut found);
            found.extend(terrains.iter().copied());
            found.sort_unstable();
            found.dedup();
            Some(found)
        }
        _ => None,
    };
    let rewound = rewound.unwrap_or(&|_| None);
    // A macro rather than a closure, so the walk of every part compiles to
    // the same loop as before the ball tree (PI-17).
    macro_rules! look {
        ($slot:expr, $entry:expr) => {{
            let (slot, entry): (usize, &mut BoundsEntry) = ($slot, $entry);
            let Some(instance) = world.get(entry.id) else {
                continue;
            };
            if entry.terrain {
                terrain_candidates(world, assets, filter, reach, entry.id, instance, &mut visit);
                continue;
            }
            // `refresh` brought every ball up to date already; this is for a
            // walk without the tree.
            if entry.revision != Some(instance.revision()) {
                entry.ball = Reach::ball_of(instance);
                entry.revision = Some(instance.revision());
                if let (Some(tree), Some((center, radius))) = (balls.as_mut(), entry.ball)
                    && tree.has(slot)
                {
                    tree.update(slot, center, radius);
                }
            }
            let Some((center, radius)) = entry.ball else {
                continue;
            };
            let then = rewound(entry.id);
            let center = then.map_or(center, |(position, _)| to_vec3(position));
            if !reach.touches(center, radius) {
                continue;
            }
            // Its own state and collider, read again only once it's revised;
            // whether it's carried, every time (an Inventory's `Equipped`
            // takes a Tool out of hand without changing its parts).
            let revision = instance.revision();
            if entry.own.as_ref().is_none_or(|(read, _)| *read != revision) {
                entry.own = Some((revision, own_of(world, instance, assets)));
            }
            let Some((own, posed)) = entry.own.as_ref().and_then(|(_, own)| own.as_ref()) else {
                continue;
            };
            // A mesh's shape is the assets', which can change under it.
            let kept = !matches!(own.shape, Form::Mesh(..));
            let Some(mut state) = own.clone().carried(world, entry.id) else {
                if !kept {
                    entry.own = None;
                }
                continue;
            };
            let solid = filter.solid(&state);
            if filter.admits(entry.id, &state, solid) {
                if let Some((position, orientation)) = then {
                    state.position = position;
                    state.orientation = orientation;
                    let mut collider = shapes::collider(&state.shape, to_vec3(state.size));
                    collider.set_position(state.pose() * *collider.position());
                    visit(entry.id, &state, &collider, solid);
                } else {
                    visit(entry.id, &state, posed, solid);
                }
            }
            if !kept {
                entry.own = None;
            }
        }};
    }
    match near {
        Some(slots) => {
            for slot in slots {
                look!(slot, &mut entries[slot]);
            }
        }
        None => {
            for (slot, entry) in entries.iter_mut().enumerate() {
                look!(slot, entry);
            }
        }
    }
    bounds.put_back();
}

/// The Workspace's Instances in tree order, each with the bounding ball
/// [`Reach`] tests (roadmap L4's measurement: S10k's characters cast
/// several rays a frame, and reading 10,000 parts' Position and Size by
/// name for each was 93% of the Characters step).
///
/// Kept per thread between queries, for a few Worlds by
/// [`World::identity`]. The list is walked again when the Workspace's
/// structure or a child order changes; a ball is worked out again when its
/// Instance's revision changes, so a moved part is never tested where it
/// was.
///
/// Once the same list has had [`BUILD_AFTER`] quiet queries, the balls go
/// into a [`BallTree`] that queries search instead of testing every ball,
/// kept up to date from [`World::revised_since`] (performance PI-17: one
/// character's two rays a frame tested 100,000 parts each). A Workspace
/// whose tree changes every frame, or where more than one part in
/// [`BUSY_SHARE`] moves between queries, keeps walking the list, as before.
#[derive(Default)]
struct WorkspaceBounds {
    world: u64,
    /// `(structure_version_of(workspace), child_order_version)` when
    /// `entries` was made.
    tree: Option<(u64, u64)>,
    entries: Vec<BoundsEntry>,
    /// Each entry's place in `entries`.
    slots: HashMap<InstanceId, usize>,
    /// The entries that are Terrains: queries look at each.
    terrains: Vec<usize>,
    /// The balls by place, once built.
    balls: Option<BallTree>,
    /// True while `balls` is behind the entries (many parts moved since a
    /// query): queries walk the list and leave the tree alone until it's
    /// refit.
    stale: bool,
    /// Queries of this list before `balls` is built.
    queries: u32,
    /// The World's `revision_version` when the balls were last brought up
    /// to date.
    revisions_read: Option<u64>,
}

/// How many quiet queries of the same Workspace tree come before the ball
/// tree is built: building costs about as much as a few walks.
const BUILD_AFTER: u32 = 4;

/// More than one part in this many changed since the last query, and the
/// query walks the list instead of refitting the tree (measured on the
/// stress scenes' 10,000 falling bodies, PI-17).
const BUSY_SHARE: usize = 8;

struct BoundsEntry {
    id: InstanceId,
    terrain: bool,
    /// The Instance revision `ball` is for; `None` until worked out.
    revision: Option<u64>,
    /// Center and radius; `None` for anything without a Position and a
    /// Size, which isn't a part.
    ball: Option<(Vec3, f32)>,
    /// The Instance revision `own` was read at, and its own state
    /// ([`PartState::read_own`]) with its collider where it is: `None`
    /// for anything that isn't a part. A change of collision groups is a
    /// change in the Workspace's tree, which makes the entries again.
    own: Option<(u64, Option<(PartState, Collider)>)>,
}

/// A part's own state and its collider, placed where the part is.
fn own_of(world: &World, instance: &Instance, assets: &Assets) -> Option<(PartState, Collider)> {
    let state = PartState::read_own(instance, world, assets)?;
    let mut collider = shapes::collider(&state.shape, to_vec3(state.size));
    collider.set_position(state.pose() * *collider.position());
    Some((state, collider))
}

/// How many Worlds' bounds a thread keeps (the oldest goes first): a game
/// test has a server and a client World, the editor its edit and Play ones.
const KEPT_WORLDS: usize = 4;

thread_local! {
    static KEPT_BOUNDS: std::cell::RefCell<Vec<WorkspaceBounds>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

impl WorkspaceBounds {
    /// This thread's bounds for `world`, taken out while a query runs, so a
    /// query made from inside another one (none is now) gets its own.
    fn take(world: &World) -> Self {
        let identity = world.identity();
        KEPT_BOUNDS
            .with_borrow_mut(|kept| {
                let found = kept.iter().position(|bounds| bounds.world == identity)?;
                Some(kept.remove(found))
            })
            .unwrap_or_else(|| Self {
                world: identity,
                ..Self::default()
            })
    }

    fn put_back(self) {
        KEPT_BOUNDS.with_borrow_mut(|kept| {
            kept.retain(|bounds| bounds.world != self.world);
            if kept.len() >= KEPT_WORLDS {
                kept.remove(0);
            }
            kept.push(self);
        });
    }

    /// Walks the Workspace again if anything in it was added, removed or
    /// reordered since the last walk.
    fn update_tree(&mut self, world: &World) {
        let tree = (
            world.structure_version_of(world.workspace()),
            world.child_order_version(),
        );
        if self.tree == Some(tree) {
            return;
        }
        self.tree = Some(tree);
        self.entries.clear();
        self.slots.clear();
        self.terrains.clear();
        self.balls = None;
        self.stale = false;
        self.queries = 0;
        self.revisions_read = None;
        for id in world.descendants_iter(world.workspace()) {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let terrain = instance.class() == ClassName::Terrain;
            if terrain {
                self.terrains.push(self.entries.len());
            }
            self.slots.insert(id, self.entries.len());
            self.entries.push(BoundsEntry {
                id,
                terrain,
                revision: None,
                ball: None,
                own: None,
            });
        }
    }

    /// Brings the balls of the parts revised since the last query up to
    /// date in the ball tree, or builds the tree once the list has been
    /// queried often enough.
    fn refresh(&mut self, world: &World) {
        let version = world.revision_version();
        let read = self.revisions_read.replace(version);
        // With many parts moving (a pile of falling bodies), refitting the
        // tree for each costs more than walking the list: walk it then,
        // and build the tree again only once it has been quiet a while.
        let most = self.entries.len() / BUSY_SHARE;
        let changes = read.and_then(|read| world.revised_since(read));
        let busy = changes.is_none_or(|ids| ids.len() > most);
        if busy {
            self.stale |= self.balls.is_some();
            self.queries = 0;
            return;
        }
        if self.balls.is_none() || self.stale {
            self.queries += 1;
            if self.queries < BUILD_AFTER {
                return;
            }
            // `read_ball` leaves a stale tree alone; it's refit whole.
            for slot in 0..self.entries.len() {
                self.read_ball(world, slot);
            }
            let balls = self.slot_balls();
            let refit = self.stale
                && self
                    .balls
                    .as_mut()
                    .is_some_and(|tree| tree.refit_all(&balls));
            if !refit {
                self.balls = Some(BallTree::build(&balls));
            }
            self.stale = false;
            return;
        }
        let mut rebuild = false;
        let ids = read.and_then(|read| world.revised_since(read));
        for id in ids.into_iter().flatten() {
            if let Some(&slot) = self.slots.get(&id) {
                rebuild |= self.read_ball(world, slot);
            }
        }
        if rebuild {
            self.build();
        }
    }

    /// Works out the ball of the entry at `slot` again if its Instance was
    /// revised, and moves it in the ball tree. True when the tree can't
    /// take the change (the part has a ball now and didn't, or the other
    /// way) and has to be built again.
    fn read_ball(&mut self, world: &World, slot: usize) -> bool {
        let entry = &mut self.entries[slot];
        let Some(instance) = world.get(entry.id) else {
            return false;
        };
        if entry.terrain || entry.revision == Some(instance.revision()) {
            return false;
        }
        entry.ball = Reach::ball_of(instance);
        entry.revision = Some(instance.revision());
        let Some(tree) = self.balls.as_mut().filter(|_| !self.stale) else {
            return false;
        };
        match entry.ball {
            Some((center, radius)) if tree.has(slot) => {
                tree.update(slot, center, radius);
                false
            }
            ball => ball.is_some() != tree.has(slot),
        }
    }

    fn build(&mut self) {
        self.balls = Some(BallTree::build(&self.slot_balls()));
    }

    /// Each entry's ball by place, Terrains left out (queries look at each
    /// of those).
    fn slot_balls(&self) -> Vec<Option<(Vec3, f32)>> {
        self.entries
            .iter()
            .map(|entry| if entry.terrain { None } else { entry.ball })
            .collect()
    }
}

/// The Terrain `id`'s ground and the colliding foliage inside `reach`.
fn terrain_candidates(
    world: &World,
    assets: &Assets,
    filter: &Filter,
    reach: Reach,
    id: InstanceId,
    instance: &Instance,
    visit: &mut impl FnMut(InstanceId, &PartState, &Collider, bool),
) {
    let Some(state) = PartState::read_terrain_ground(world, id, instance) else {
        return;
    };
    let Form::Terrain(terrain) = &state.shape else {
        return;
    };
    let colliders = terrain_colliders(&terrain.data, to_vec3(state.size), assets);
    let pose = state.pose();
    if filter.admits(id, &state, state.can_collide) {
        let mut ground = colliders.ground.clone();
        ground.set_position(pose * *ground.position());
        visit(id, &state, &ground, state.can_collide);
    }
    if filter.admits(id, &state, true) {
        let crowns = if filter.params.crowns {
            colliders.crowns.near(&pose, &reach)
        } else {
            Vec::new()
        };
        for (center, radius, collider) in colliders.foliage.iter().chain(crowns) {
            if reach.touches(pose * *center, *radius) {
                let mut extra = collider.clone();
                extra.set_position(pose * *extra.position());
                // Colliding foliage is a solid collider of its own.
                visit(id, &state, &extra, true);
            }
        }
    }
}

/// Casts from `origin` along `direction`. The direction's length is how far
/// the ray reaches. Hits sensors as well as solid colliders, so a part that
/// does not collide is still found. Does not move anything.
pub fn cast_ray(
    world: &World,
    assets: &Assets,
    origin: Vector3,
    direction: Vector3,
) -> Option<RayHit> {
    raycast(world, assets, origin, direction, &QueryParams::default())
}

/// Like [`cast_ray`], but parts in `skip` (and inside them) are not hit.
/// Navigation agents' sight skips both bodies this way. Does not move
/// anything.
pub fn cast_ray_excluding(
    world: &World,
    assets: &Assets,
    origin: Vector3,
    direction: Vector3,
    skip: &[InstanceId],
) -> Option<RayHit> {
    let params = QueryParams {
        filter: skip.to_vec(),
        ..QueryParams::default()
    };
    raycast(world, assets, origin, direction, &params)
}

/// The first part along a ray that `params` finds (`workspace:Raycast`).
/// The direction's length is how far it reaches. Does not move anything.
pub fn raycast(
    world: &World,
    assets: &Assets,
    origin: Vector3,
    direction: Vector3,
    params: &QueryParams,
) -> Option<RayHit> {
    raycast_in(world, assets, origin, direction, params, None)
}

/// [`raycast`] against the world as it was (lag compensation, Phase 81):
/// each part `rewound` gives a pose for is tested there, the rest where
/// they are now.
pub fn raycast_rewound(
    world: &World,
    assets: &Assets,
    origin: Vector3,
    direction: Vector3,
    params: &QueryParams,
    rewound: &dyn Fn(InstanceId) -> Option<PastPose>,
) -> Option<RayHit> {
    raycast_in(world, assets, origin, direction, params, Some(rewound))
}

fn raycast_in(
    world: &World,
    assets: &Assets,
    origin: Vector3,
    direction: Vector3,
    params: &QueryParams,
    rewound: Option<&dyn Fn(InstanceId) -> Option<PastPose>>,
) -> Option<RayHit> {
    let dir = to_vec3(direction);
    let max_toi = dir.length();
    if !finite(origin) || !max_toi.is_finite() || max_toi <= f32::EPSILON {
        return None;
    }
    let ray = Ray::new(to_vec3(origin), dir / max_toi);
    let filter = Filter::new(world, params);
    let reach = Reach::ray(ray.origin, dir);
    let mut best: Option<RayHit> = None;
    candidates_at(
        world,
        assets,
        &filter,
        reach,
        rewound,
        |id, state, collider, solid| {
            let Some(hit) =
                collider
                    .shape()
                    .cast_ray_and_get_normal(collider.position(), &ray, max_toi, true)
            else {
                return;
            };
            if best.is_some_and(|best| hit.time_of_impact >= best.distance) {
                return;
            }
            let point = ray.origin + ray.dir * hit.time_of_impact;
            best = Some(RayHit {
                instance: id,
                position: to_vector3(point),
                normal: to_vector3(hit.normal),
                distance: hit.time_of_impact,
                can_collide: solid,
                plant: leafy(state, collider),
            });
        },
    );
    best
}

/// For each path from its `.0` to its `.1`, the first solid surface on it
/// (particles' collisions, roadmap R17.4): parts with `CanCollide` on and a
/// Terrain's ground and colliding foliage, and its trees' crowns (marked
/// `can_collide` false: the weather's rays stop on them, particles don't),
/// passing by `skip` and what's inside it. A path that starts inside a
/// collider passes out of it rather than stopping there. The Workspace is
/// walked once for all the paths, so a few thousand cost about as much as
/// the colliders near them. Does not move anything.
pub fn surface_hits(
    world: &World,
    assets: &Assets,
    skip: Option<InstanceId>,
    paths: &[(Vector3, Vector3)],
) -> Vec<Option<RayHit>> {
    let mut hits = vec![None; paths.len()];
    let ends = || {
        paths
            .iter()
            .flat_map(|&(from, to)| [to_vec3(from), to_vec3(to)])
            .filter(|end| end.is_finite())
    };
    let (Some(low), Some(high)) = (ends().reduce(Vec3::min), ends().reduce(Vec3::max)) else {
        return hits;
    };
    let reach = Reach::around_box(low, high);
    let params = QueryParams {
        filter: skip.into_iter().collect(),
        respect_can_collide: true,
        crowns: true,
        ..QueryParams::default()
    };
    let filter = Filter::new(world, &params);
    let mut near = Vec::new();
    candidates(
        world,
        assets,
        &filter,
        reach,
        |id, state, collider, solid| {
            if solid {
                let plant = leafy(state, collider);
                near.push((id, collider.clone(), collider.compute_aabb(), plant));
            }
        },
    );
    if near.is_empty() {
        return hits;
    }
    for (hit, &(from, to)) in hits.iter_mut().zip(paths) {
        let (from, to) = (to_vec3(from), to_vec3(to));
        let length = (to - from).length();
        if !from.is_finite() || !length.is_finite() || length <= f32::EPSILON {
            continue;
        }
        let ray = Ray::new(from, (to - from) / length);
        let (path_low, path_high) = (from.min(to), from.max(to));
        for (id, collider, aabb, plant) in &near {
            if aabb.mins.cmpgt(path_high).any() || aabb.maxs.cmplt(path_low).any() {
                continue;
            }
            let Some(found) = first_surface(collider, &ray, from, length) else {
                continue;
            };
            if hit
                .as_ref()
                .is_some_and(|best: &RayHit| found.time_of_impact >= best.distance)
            {
                continue;
            }
            *hit = Some(RayHit {
                instance: *id,
                position: to_vector3(ray.origin + ray.dir * found.time_of_impact),
                normal: to_vector3(found.normal),
                distance: found.time_of_impact,
                // A tree's crown shelters from the weather but stops
                // nothing: particles colliding with surfaces pass it.
                can_collide: collider.user_data != CROWN_MARK,
                plant: *plant,
            });
        }
    }
    hits
}

/// Where `ray` (from `from`, `length` long) first meets `collider`'s
/// surface from outside. Started inside it, there's no surface to stop on,
/// so the ray passes out: a convex hull says so with a zero normal, or with
/// a hit right where the ray starts. A collider made of pieces (a model's
/// `_COL` objects, a decomposed mesh) is taken a piece at a time: started
/// inside its roof, the ray passes out of the roof and still lands on its
/// floor. Until 2026-12-14 the whole collider let the ray by, so looking
/// under a house's own porch roof found the ground under the house, and no
/// snow drifted in under any roof of a model with collision pieces.
fn first_surface(
    collider: &Collider,
    ray: &Ray,
    from: Vec3,
    length: f32,
) -> Option<rapier3d::parry::query::RayIntersection> {
    let cast = |shape: &dyn Shape, pose: &Pose| {
        let found = shape.cast_ray_and_get_normal(pose, ray, length, true)?;
        let inside = found.normal.length_squared() < 0.5
            || (found.time_of_impact <= f32::EPSILON && shape.contains_point(pose, from));
        (!inside).then_some(found)
    };
    let Some(pieces) = collider.shape().as_compound() else {
        return cast(collider.shape(), collider.position());
    };
    pieces
        .shapes()
        .iter()
        .filter_map(|(pose, shape)| cast(&**shape, &(*collider.position() * *pose)))
        .min_by(|a, b| a.time_of_impact.total_cmp(&b.time_of_impact))
}

/// The shape a [`shapecast`] sweeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CastShape {
    /// `workspace:Spherecast`: a ball of `radius` around `center`.
    Ball { center: Vector3, radius: f32 },
    /// `workspace:Blockcast`: a box of `size` placed at `cframe`.
    Block { cframe: CFrame, size: Vector3 },
    /// `workspace:Shapecast`: the part's own collider, where it is. The
    /// part never hits itself.
    Part(InstanceId),
    /// An upright cylinder around `center`, `height` tall: a character's
    /// body between its step height and its head (advanced physics AP2c).
    Cylinder {
        center: Vector3,
        radius: f32,
        height: f32,
    },
}

/// Sweeps `shape` along `direction` (its length is how far) and returns
/// the first part `params` finds that it meets, as a ray would. Parts the
/// shape is already inside at the start aren't hits. Does
/// not move anything.
pub fn shapecast(
    world: &World,
    assets: &Assets,
    shape: CastShape,
    direction: Vector3,
    params: &QueryParams,
) -> Option<RayHit> {
    let dir = to_vec3(direction);
    let max_toi = dir.length();
    if !max_toi.is_finite() || max_toi <= f32::EPSILON {
        return None;
    }
    let (cast, pose, itself) = query_shape(world, assets, shape)?;
    let velocity = dir / max_toi;
    let options = ShapeCastOptions {
        max_time_of_impact: max_toi,
        compute_impact_geometry_on_penetration: false,
        ..ShapeCastOptions::default()
    };
    let filter = Filter::new(world, params);
    let reach = Reach::swept(cast.as_ref(), &pose, dir);
    let mut best: Option<RayHit> = None;
    candidates(
        world,
        assets,
        &filter,
        reach,
        |id, state, collider, solid| {
            if Some(id) == itself {
                return;
            }
            let other = collider.position();
            let Ok(Some(hit)) = query::cast_shapes(
                &pose,
                velocity,
                cast.as_ref(),
                other,
                Vec3::ZERO,
                collider.shape(),
                options,
            ) else {
                return;
            };
            if hit.status == ShapeCastStatus::PenetratingOrWithinTargetDist
                || best.is_some_and(|best| hit.time_of_impact >= best.distance)
            {
                return;
            }
            best = Some(RayHit {
                instance: id,
                position: to_vector3(*other * hit.witness2),
                normal: to_vector3(other.rotation * hit.normal2),
                distance: hit.time_of_impact,
                can_collide: solid,
                plant: leafy(state, collider),
            });
        },
    );
    best
}

/// The parts whose bounding boxes overlap the box of `size` at `cframe`
/// (`workspace:GetPartBoundsInBox`). Terrains aren't listed. Does not move
/// anything.
pub fn parts_in_box(
    world: &World,
    assets: &Assets,
    cframe: CFrame,
    size: Vector3,
    params: &QueryParams,
) -> Vec<InstanceId> {
    let Some(cuboid) = box_shape(size) else {
        return Vec::new();
    };
    overlapping(world, assets, &cuboid, pose_of(cframe), None, true, params)
}

/// The parts whose bounding boxes are within `radius` of `center`
/// (`workspace:GetPartBoundsInRadius`). Terrains aren't listed. Does not
/// move anything.
pub fn parts_in_radius(
    world: &World,
    assets: &Assets,
    center: Vector3,
    radius: f32,
    params: &QueryParams,
) -> Vec<InstanceId> {
    if !(radius.is_finite() && radius >= 0.0) || !finite(center) {
        return Vec::new();
    }
    let pose = Pose::from_translation(to_vec3(center));
    overlapping(world, assets, &Ball::new(radius), pose, None, true, params)
}

/// The parts whose colliders overlap `part`'s (`workspace:GetPartsInPart`),
/// not counting the part itself. Terrains aren't listed. Does not move
/// anything.
pub fn parts_in_part(
    world: &World,
    assets: &Assets,
    part: InstanceId,
    params: &QueryParams,
) -> Vec<InstanceId> {
    let Some((shape, pose, itself)) = query_shape(world, assets, CastShape::Part(part)) else {
        return Vec::new();
    };
    overlapping(world, assets, shape.as_ref(), pose, itself, false, params)
}

/// The parts `params` finds that overlap `shape` at `pose`, each once, in
/// tree order. With `bounds`, a part counts by its bounding box.
fn overlapping(
    world: &World,
    assets: &Assets,
    shape: &dyn Shape,
    pose: Pose,
    itself: Option<InstanceId>,
    bounds: bool,
    params: &QueryParams,
) -> Vec<InstanceId> {
    let filter = Filter::new(world, params);
    let reach = Reach::swept(shape, &pose, Vec3::ZERO);
    let mut found: Vec<InstanceId> = Vec::new();
    candidates(world, assets, &filter, reach, |id, state, collider, _| {
        if Some(id) == itself
            || matches!(state.shape, Form::Terrain(_))
            || found.last() == Some(&id)
            || (params.max_parts > 0 && found.len() >= params.max_parts)
        {
            return;
        }
        let touches = if bounds {
            let aabb = collider.compute_aabb();
            let center = Pose::from_translation(aabb.center());
            query::intersection_test(&pose, shape, &center, &Cuboid::new(aabb.half_extents()))
        } else {
            query::intersection_test(&pose, shape, collider.position(), collider.shape())
        };
        if touches.is_ok_and(|touches| touches.intersecting) {
            found.push(id);
        }
    });
    found
}

/// The shape a query sweeps or tests, where it is, and the part it's made
/// from (which it never finds).
fn query_shape(
    world: &World,
    assets: &Assets,
    shape: CastShape,
) -> Option<(Box<dyn Shape>, Pose, Option<InstanceId>)> {
    match shape {
        CastShape::Ball { center, radius } => {
            (radius.is_finite() && radius > 0.0 && finite(center)).then(|| {
                let ball: Box<dyn Shape> = Box::new(Ball::new(radius));
                (ball, Pose::from_translation(to_vec3(center)), None)
            })
        }
        CastShape::Block { cframe, size } => {
            let cuboid: Box<dyn Shape> = Box::new(box_shape(size)?);
            Some((cuboid, pose_of(cframe), None))
        }
        CastShape::Cylinder {
            center,
            radius,
            height,
        } => (radius.is_finite()
            && radius > 0.0
            && height.is_finite()
            && height > 0.0
            && finite(center))
        .then(|| {
            let cylinder: Box<dyn Shape> = Box::new(Cylinder::new(0.5 * height, radius));
            (cylinder, Pose::from_translation(to_vec3(center)), None)
        }),
        CastShape::Part(id) => {
            let state = PartState::read(world, id, assets)?;
            if matches!(state.shape, Form::Terrain(_)) {
                return None;
            }
            let collider = shapes::collider(&state.shape, to_vec3(state.size));
            let pose = state.pose() * *collider.position();
            Some((collider.shape().clone_dyn(), pose, Some(id)))
        }
    }
}

/// A box of `size`, or `None` if a side isn't a positive finite number.
fn box_shape(size: Vector3) -> Option<Cuboid> {
    let size = to_vec3(size);
    (size.is_finite() && size.min_element() > 0.0).then(|| Cuboid::new(size / 2.0))
}

fn pose_of(cframe: CFrame) -> Pose {
    let [x, y, z, w] = cframe.rotation;
    let rotation = Quat::from_xyzw(x, y, z, w);
    let rotation = if rotation.is_finite() && rotation.length_squared() > 0.0 {
        rotation.normalize()
    } else {
        Quat::IDENTITY
    };
    Pose::from_parts(to_vec3(cframe.position), rotation)
}

pub(crate) fn finite(v: Vector3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

/// One collider's outline in world space, for the editor overlay.
#[derive(Clone, Debug, PartialEq)]
pub struct ColliderOutline {
    pub instance: InstanceId,
    /// False when the collider is a sensor: nothing bounces off it, but it
    /// still has the same shape.
    pub can_collide: bool,
    pub edges: Vec<(Vector3, Vector3)>,
    /// Used to hide far terrain chunks. For a part, its Position.
    pub center: Vector3,
    /// True for one chunk of a Terrain: the editor hides it when the camera
    /// is far away.
    pub chunk: bool,
}

/// Collider outlines for every Part, MeshPart and Terrain in the Workspace,
/// including sensors. Does not create a physics world or change the tree.
pub fn debug_colliders(world: &World, assets: &Assets) -> Vec<ColliderOutline> {
    let mut outlines = Vec::new();
    for id in world.descendants_iter(world.workspace()) {
        let Some(state) = PartState::read(world, id, assets) else {
            continue;
        };
        match &state.shape {
            Form::Terrain(terrain) => {
                let pose = state.pose();
                for chunk in shapes::terrain_chunks(&terrain.data, to_vec3(state.size)) {
                    outlines.push(ColliderOutline {
                        instance: id,
                        can_collide: state.can_collide,
                        edges: chunk
                            .edges
                            .into_iter()
                            .map(|(a, b)| (transform(pose, a), transform(pose, b)))
                            .collect(),
                        center: transform(pose, chunk.center),
                        chunk: true,
                    });
                }
                for (local, form, form_size) in
                    shapes::foliage_forms(&terrain.data, to_vec3(state.size), assets)
                {
                    let world = pose * local;
                    let edges = shapes::wireframe(&form, form_size)
                        .into_iter()
                        .map(|(a, b)| (transform(world, a), transform(world, b)))
                        .collect();
                    outlines.push(ColliderOutline {
                        instance: id,
                        can_collide: true,
                        edges,
                        center: transform(world, Vec3::ZERO),
                        chunk: false,
                    });
                }
            }
            form => {
                let pose = state.pose();
                let edges = shapes::wireframe(form, to_vec3(state.size))
                    .into_iter()
                    .map(|(a, b)| (transform(pose, a), transform(pose, b)))
                    .collect();
                outlines.push(ColliderOutline {
                    instance: id,
                    can_collide: state.can_collide,
                    edges,
                    center: state.position,
                    chunk: false,
                });
            }
        }
    }
    outlines
}

/// One solid collider, for seeing the world from above (the navigation
/// mesh). Sensors (`CanCollide` off) and visual foliage are not solids.
pub struct Solid {
    pub instance: InstanceId,
    /// The corners of the box around the collider, in world space.
    pub min: Vector3,
    pub max: Vector3,
    collider: rapier3d::prelude::Collider,
    /// A Terrain's ground: solid all the way down from its surface (unless
    /// it has holes, which can lead into caves under it).
    open_below: bool,
}

/// Where a vertical line passes through a [`Solid`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    /// Where the line enters from below: `f32::NEG_INFINITY` under terrain.
    pub bottom: f32,
    /// Where it leaves at the top.
    pub top: f32,
    /// Which way the surface faces at the top.
    pub normal: Vector3,
}

impl Solid {
    /// The part of the vertical line at (`x`, `z`) inside this solid, or
    /// `None` if the line misses it. Every Part, MeshPart and foliage
    /// collider is convex, so a line passes through it once.
    pub fn column(&self, x: f32, z: f32) -> Option<Column> {
        let reach = self.max.y - self.min.y + 2.0;
        let cast = |from: f32, dir: f32| {
            let ray = Ray::new(Vec3::new(x, from, z), Vec3::new(0.0, dir, 0.0));
            self.collider.shape().cast_ray_and_get_normal(
                self.collider.position(),
                &ray,
                reach,
                true,
            )
        };
        let from_top = self.max.y + 1.0;
        let top = cast(from_top, -1.0)?;
        let bottom = if self.open_below {
            f32::NEG_INFINITY
        } else {
            let from_bottom = self.min.y - 1.0;
            cast(from_bottom, 1.0).map_or(self.min.y, |hit| from_bottom + hit.time_of_impact)
        };
        Some(Column {
            bottom,
            top: from_top - top.time_of_impact,
            normal: to_vector3(top.normal),
        })
    }

    /// Whether `point` is inside this solid: inside a part's collider, or
    /// anywhere under a Terrain's ground (roadmap R18.2's invalid probes).
    pub fn contains(&self, point: Vector3) -> bool {
        let inside_box = point.x >= self.min.x
            && point.x <= self.max.x
            && point.z >= self.min.z
            && point.z <= self.max.z
            && point.y <= self.max.y
            && (self.open_below || point.y >= self.min.y);
        if !inside_box {
            return false;
        }
        if self.open_below {
            return self
                .column(point.x, point.z)
                .is_some_and(|column| point.y < column.top);
        }
        self.collider
            .shape()
            .contains_point(self.collider.position(), to_vec3(point))
    }
}

/// For each of `points`, whether it's inside a solid collider (a part with
/// `CanCollide` on, colliding foliage, or under a Terrain's ground), not
/// counting the parts in `skip`. The editor marks light probes baked there
/// invalid (roadmap R18.2). Does not create a physics world or change the
/// tree.
pub fn inside_solids(
    world: &World,
    assets: &Assets,
    points: &[Vector3],
    skip: &[InstanceId],
) -> Vec<bool> {
    let solids = solids(world, assets, skip);
    points
        .iter()
        .map(|&point| solids.iter().any(|solid| solid.contains(point)))
        .collect()
}

/// Every solid collider in the Workspace: Parts and MeshParts with
/// `CanCollide` on, Terrains and their colliding foliage, except the parts
/// in `skip`. Does not create a physics world or change the tree.
pub fn solids(world: &World, assets: &Assets, skip: &[InstanceId]) -> Vec<Solid> {
    let mut solids = Vec::new();
    for id in world.descendants_iter(world.workspace()) {
        if !skip.contains(&id) {
            solids.extend(part_solids(world, assets, id));
        }
    }
    solids
}

/// The solid colliders of one Part, MeshPart or Terrain, as [`solids`]
/// gives them: none for a sensor (`CanCollide` off) or anything else, and
/// one per piece for a part that collides as several pieces.
pub fn part_solids(world: &World, assets: &Assets, id: InstanceId) -> Vec<Solid> {
    let mut solids = Vec::new();
    let mut add = |collider: rapier3d::prelude::Collider, open_below| {
        let aabb = collider.compute_aabb();
        solids.push(Solid {
            instance: id,
            min: to_vector3(aabb.mins),
            max: to_vector3(aabb.maxs),
            collider,
            open_below,
        });
    };
    let Some(state) = PartState::read(world, id, assets) else {
        return solids;
    };
    let pose = state.pose();
    if state.can_collide {
        let mut collider = shapes::collider(&state.shape, to_vec3(state.size));
        collider.set_position(pose);
        if let Some(compound) = collider.shape().as_compound() {
            // A part made of pieces (a model's `_COL` pieces, a precise
            // decomposition, a merged building) is a solid per piece, so a
            // column through a house's floor and roof sees the room
            // between them instead of one block from floor to ridge.
            for (local, piece) in compound.shapes() {
                let piece = ColliderBuilder::new(piece.clone())
                    .position(*collider.position() * *local)
                    .build();
                add(piece, false);
            }
        } else {
            // Ground is solid all the way down, unless it has holes: then
            // there may be caves under it, so it's a sheet like a part.
            add(
                collider,
                matches!(&state.shape, Form::Terrain(terrain) if !terrain.data.has_holes()),
            );
        }
    }
    if let Form::Terrain(terrain) = &state.shape {
        // Colliding foliage is solid even when the ground isn't.
        for (local, form, form_size) in
            shapes::foliage_forms(&terrain.data, to_vec3(state.size), assets)
        {
            let mut collider = shapes::collider(&form, form_size);
            collider.set_position(pose * local * *collider.position());
            add(collider, false);
        }
    }
    solids
}

fn transform(pose: Pose, local: Vec3) -> Vector3 {
    to_vector3(pose * local)
}
