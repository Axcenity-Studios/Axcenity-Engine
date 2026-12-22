//! Progressive fractures (advanced physics AP3b): a Fracture whose
//! `DamageMode` is Progressive breaks a little at a time.
//!
//! Each hit past `Threshold` damages the pieces near it: its force (speed
//! times the reduced mass, as for shattering) for a piece right there,
//! falling off to nothing at [`Progressive::radius`]. Damage adds up. A
//! piece past `Strength` breaks away from all its neighbours, and two
//! neighbours part when their damage together passes `ConnectionStrength`
//! times the face they share. The links (Generate's `.fracture.json`, AP3a)
//! that are left split the pieces into connected groups.
//!
//! The first break replaces the part with its pieces (in `<part>Pieces`,
//! as shattering does). A group holding a support of an anchored part stays
//! anchored; every other group is let go as one welded assembly (one
//! WeldConstraint per link of a spanning tree, so it's one rapier body),
//! never as loose pieces while they're joined. A part that isn't anchored
//! has no supports: its largest group carries on as the part did and the
//! rest are debris. At most `MaxReleasesPerStep` anchored pieces are let go
//! in one step; groups past it stay anchored until a later step. Let-go
//! groups fade out over the last second of `DebrisLifetime`, and past
//! `MaxActivePieces` the oldest go early.

use std::collections::{BTreeMap, BTreeSet};

use std::sync::Arc;

use axcenity_assets::{Assets, FractureGraph};
use axcenity_core::{ClassName, Instance, InstanceId, Value, World};
use rapier3d::glamx::Vec3;

use crate::fracture::{FADE_SECONDS, Layout, PieceFiles, debris_lifetime};
use crate::held::PieceBox;
use crate::{to_vec3, to_vector3};

/// How near an anchored part a piece is when the pieces' maker counts it
/// resting there (`axcenity_mesh_edit::SUPPORT_REACH`).
const MAKER_REACH: f32 = 0.05;

/// True if `fracture`'s `DamageMode` is Progressive.
pub(crate) fn is_progressive(fracture: &Instance) -> bool {
    matches!(
        fracture.property("DamageMode"),
        Some(Value::EnumItem(item)) if item.item == "Progressive"
    )
}

/// A Progressive Fracture's settings, read when it's first hit.
#[derive(Clone, Copy, Debug)]
struct Settings {
    strength: f32,
    connection: f32,
    max_releases: usize,
    /// 0: no limit.
    max_active: usize,
    lifetime: f64,
    /// `LoadStrength` (destruction D1): 0, or what the welds of let-go
    /// groups hold, per unit of their face.
    load: f32,
}

/// A Progressive Fracture's `Strength`: the damage that knocks a piece
/// loose.
pub(crate) fn strength_of(world: &World, fracture: InstanceId) -> f32 {
    Settings::of(world, fracture).strength
}

impl Settings {
    fn of(world: &World, fracture: InstanceId) -> Self {
        let number = |name, default: f64| {
            world
                .get(fracture)
                .and_then(|instance| instance.property(name))
                .and_then(Value::as_number)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
        };
        Self {
            strength: number("Strength", 200.0).max(0.0) as f32,
            connection: number("ConnectionStrength", 100.0).max(0.0) as f32,
            max_releases: number("MaxReleasesPerStep", 16.0).max(1.0) as usize,
            max_active: number("MaxActivePieces", 128.0).max(0.0) as usize,
            lifetime: debris_lifetime(world, fracture),
            load: crate::load::load_strength(world, fracture).unwrap_or(0.0),
        }
    }
}

/// A group of pieces let go, and how long ago.
struct Released {
    pieces: Vec<u32>,
    age: f64,
}

/// The pieces once the part has broken.
struct Split {
    model: InstanceId,
    /// By piece; `None` for one that's gone.
    pieces: Vec<Option<InstanceId>>,
    anchored: Vec<bool>,
    /// The WeldConstraint holding each linked pair of let-go pieces.
    welds: BTreeMap<(u32, u32), InstanceId>,
    released: Vec<Released>,
    /// Groups that lost their support but stay anchored for the budget,
    /// or pieces gone: settle again in the next step.
    waiting: bool,
    /// The hit that left groups waiting, and how far it reached, to throw
    /// them as it would have when they go.
    pending: Option<(Vec3, f32, f32)>,
}

/// A Progressive Fracture's damage and pieces.
pub(crate) struct Progressive {
    pub(crate) fracture: InstanceId,
    settings: Settings,
    layout: Layout,
    graph: Arc<FractureGraph>,
    /// Each link's face in the world's units.
    area: Vec<f32>,
    /// Each link's share of its strength: weak spots and `Variation`
    /// (destruction D1, [`crate::load::link_factors`]).
    factor: Vec<f32>,
    /// Each piece's volume in the world's units.
    volume: Vec<f32>,
    /// How far a hit's damage reaches: twice a piece's size on average.
    radius: f32,
    damage: Vec<f32>,
    alive: Vec<bool>,
    supports: Vec<bool>,
    /// Something a support rested on broke away or fell
    /// ([`Self::lose_supports`]): what's left must balance on the rest
    /// ([`crate::balance`]).
    lost_hold: bool,
    /// Where each support rests on what holds it, seen from above (x and
    /// z): empty for one resting on nothing found (its own outline).
    footprint: Vec<Vec<rapier3d::glamx::Vec2>>,
    /// Its supports are held from the side, not from below
    /// ([`Self::held_beside`]).
    beside: bool,
    /// The part's `Anchored` at the first hit.
    anchored_part: bool,
    split: Option<Split>,
    /// Anchored pieces it may still let go in this step.
    remaining: usize,
}

/// A support piece by its index and its box (`Progressive::support_boxes`).
pub(crate) type SupportBox = (usize, PieceBox);

/// What one hit or step did.
#[derive(Default)]
pub(crate) struct Outcome {
    /// The part broke for the first time.
    pub(crate) first_break: bool,
    /// Instances were made, let go or welded: physics must sync.
    pub(crate) changed: bool,
    /// The mass of the pieces anchored ones let go, by their share of the
    /// part's volume.
    pub(crate) released_mass: f32,
}

impl Progressive {
    /// The Fracture `fracture`'s state as its part is now. `None` if its
    /// pieces or their connections can't be read (it shatters instead).
    pub(crate) fn start(
        world: &World,
        assets: &Assets,
        files: &mut PieceFiles,
        fracture: InstanceId,
    ) -> Option<Self> {
        let layout = Layout::of(world, assets, files, fracture)?;
        let file = world.get(fracture)?.property("PiecesId")?.as_str()?;
        let graph = files.get(assets, file)?.graph.clone()?;
        // The graph must name the pieces the file has, in its order.
        if graph.pieces.len() != layout.placed.len()
            || graph
                .pieces
                .iter()
                .zip(&layout.placed)
                .any(|(piece, (object, _, _))| piece.name != *object)
        {
            return None;
        }
        let scale = layout.scale;
        let volume: Vec<f32> = graph
            .pieces
            .iter()
            .map(|piece| piece.volume * scale.x * scale.y * scale.z)
            .collect();
        let area = graph
            .links
            .iter()
            .map(|link| {
                let n = Vec3::from(link.normal);
                let stretched = Vec3::new(
                    scale.y * scale.z * n.x,
                    scale.x * scale.z * n.y,
                    scale.x * scale.y * n.z,
                );
                link.area * stretched.length()
            })
            .collect();
        let average = volume.iter().sum::<f32>() / volume.len().max(1) as f32;
        let radius = 2.0 * average.max(1e-9).cbrt();
        let factor = crate::load::link_factors(world, fracture, &graph, &layout.local, radius);
        let mut supports = vec![false; graph.pieces.len()];
        let mut held_beside = false;
        let mut footprint = vec![Vec::new(); graph.pieces.len()];
        for &piece in &graph.supports {
            supports[piece as usize] = true;
        }
        // A support touching anchored parts only from the side or above
        // rests on nothing (`crate::held`).
        if let Some(part) = world.get(layout.part)
            && let (Some(at), Some(size)) = (
                part.property("Position").and_then(Value::as_vector3),
                part.property("Size").and_then(Value::as_vector3),
            )
        {
            use crate::held::{Holders, TOUCH};
            let holders = Holders::near(world, to_vec3(at), to_vec3(size).length());
            let own = [layout.part];
            let boxes: Vec<PieceBox> = layout
                .placed
                .iter()
                .map(|(_, center, size)| PieceBox::new(*center, layout.turn, *size))
                .collect();
            // A part the pieces' maker found resting on nothing (it rests
            // on its lowest pieces) that has anchored parts a touch under
            // it ([`TOUCH`]) rests on those: a roof laid a little over its
            // walls. Until 2026-12-21 it rested on its lowest pieces, in
            // the air, and no blast took them away: the showcase's Desert
            // shed, roof 0.1 over its walls, kept its roof after its
            // walls were blown out.
            let on_nothing = boxes
                .iter()
                .zip(&supports)
                .all(|(piece, &support)| !support || !holders.hold(piece, MAKER_REACH, &own));
            // And so is one whose maker's supports are partly over
            // nothing while others touch anchored parts: its pieces were
            // cut where it rested on nothing, and it was laid on them
            // after. Until 2026-12-22 its supports over nothing held for
            // good: the showcase's Desert shed roof, cut while 0.1 over
            // its walls and then laid flush on them, hung in nine pieces
            // after its walls were blown out, held by the two in its
            // middle.
            let laid_after = boxes
                .iter()
                .zip(&supports)
                .any(|(piece, &support)| support && !holders.hold(piece, TOUCH, &own))
                && boxes
                    .iter()
                    .zip(&supports)
                    .any(|(piece, &support)| support && holders.hold(piece, TOUCH, &own));
            if on_nothing || laid_after {
                let resting: Vec<bool> = boxes
                    .iter()
                    .map(|piece| holders.hold_from_below(piece, TOUCH, &own))
                    .collect();
                if resting.contains(&true) {
                    supports = resting;
                }
            } else {
                // The maker counts a piece resting on an anchored part by
                // its corners near it, so a big piece over a small post
                // (none of its corners on the post's top) wasn't one, and
                // losing that post lost the part nothing: a roof on two
                // posts rested on one. A piece whose box rests on one is
                // a support too (2026-12-22).
                for (index, piece) in boxes.iter().enumerate() {
                    if holders.hold_from_below(piece, TOUCH, &own) {
                        supports[index] = true;
                    }
                }
            }
            let mut beside = Vec::new();
            for (index, piece) in boxes.iter().enumerate() {
                if supports[index]
                    && holders.hold(piece, TOUCH, &own)
                    && !holders.hold_from_below(piece, TOUCH, &own)
                {
                    supports[index] = false;
                    if holders.hold_beside(piece, &own) {
                        beside.push(index);
                    }
                }
            }
            // A part with nothing under it is held by what it's fixed
            // between: a lintel over a door by the wall on each side of it,
            // a rail by its posts. Until 2026-12-20 such a part had no
            // supports at all, so no blast took them away: a blast blew a
            // plank shed's walls out and its lintel stayed in the air,
            // holding up the roof (the showcase's re-shoot).
            if !supports.contains(&true) && !beside.is_empty() {
                for index in beside {
                    supports[index] = true;
                }
                held_beside = true;
            }
            // Where each support rests on what's under it, to balance on
            // ([`crate::balance`]).
            for (index, piece) in boxes.iter().enumerate() {
                if supports[index] {
                    footprint[index] = holders
                        .under(piece, TOUCH, &own)
                        .iter()
                        .flat_map(|holder| crate::balance::resting_on(piece, holder))
                        .collect();
                }
            }
        }
        let anchored_part = world
            .get(layout.part)?
            .property("Anchored")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Some(Self {
            fracture,
            settings: Settings::of(world, fracture),
            radius,
            damage: vec![0.0; graph.pieces.len()],
            alive: vec![true; graph.links.len()],
            area,
            factor,
            volume,
            lost_hold: false,
            footprint,
            supports,
            beside: held_beside,
            anchored_part,
            remaining: Settings::of(world, fracture).max_releases,
            graph,
            layout,
            split: None,
        })
    }

    /// The pieces in the game, once it has broken.
    pub(crate) fn pieces(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.split
            .iter()
            .flat_map(|split| split.pieces.iter().flatten().copied())
    }

    /// True once nothing of it is left to break or age.
    pub(crate) fn is_gone(&self, world: &World) -> bool {
        match &self.split {
            None => !world.contains(self.layout.part),
            Some(split) => !world.contains(split.model),
        }
    }

    /// Each piece's middle in the world now.
    fn centers(&self, world: &World) -> Vec<Option<Vec3>> {
        match &self.split {
            None => self
                .layout
                .placed
                .iter()
                .map(|(_, center, _)| Some(*center))
                .collect(),
            Some(split) => split
                .pieces
                .iter()
                .map(|piece| {
                    world
                        .get((*piece)?)?
                        .property("Position")
                        .and_then(Value::as_vector3)
                        .map(to_vec3)
                })
                .collect(),
        }
    }

    /// A new physics step: the budget of pieces to let go starts again.
    pub(crate) fn new_step(&mut self) {
        self.remaining = self.settings.max_releases;
    }

    /// A hit at `point` with `force`: damages the pieces near it, breaks
    /// what it breaks and lets go what no longer holds (within this step's
    /// `MaxReleasesPerStep`). `velocity` is the part's, for its pieces if
    /// it breaks now and isn't anchored.
    pub(crate) fn hit(
        &mut self,
        world: &mut World,
        point: Vec3,
        force: f32,
        velocity: Vec3,
    ) -> Outcome {
        self.hit_within(world, point, force, velocity, self.radius)
    }

    /// [`hit`](Self::hit), its damage reaching `radius` rather than the
    /// pieces' own reach: a blast's (destruction D3).
    pub(crate) fn hit_within(
        &mut self,
        world: &mut World,
        point: Vec3,
        force: f32,
        velocity: Vec3,
        within: f32,
    ) -> Outcome {
        self.hit_box(world, (point, point), force, velocity, within, false)
    }

    /// [`hit`](Self::hit) over the box `patch` (`low`, `high`) where what
    /// hit it touched: every piece within the pieces' reach of the box
    /// takes the damage by how near its side is. Until 2026-12-20 only the
    /// deepest touching point counted, by the pieces' middles, so a
    /// truck's bumper broke a fence's rail where it first touched and the
    /// rest of the rail across its width (a piece whose middle was past the
    /// bumper's end) stopped it dead (the showcase's re-shoot).
    pub(crate) fn hit_over(
        &mut self,
        world: &mut World,
        patch: (Vec3, Vec3),
        force: f32,
        velocity: Vec3,
    ) -> Outcome {
        self.hit_box(world, patch, force, velocity, self.radius, true)
    }

    /// The damage by how near each piece is to the box (`low`, `high`):
    /// to its middle, or with `from_side` to its side (a ball round it).
    fn hit_box(
        &mut self,
        world: &mut World,
        (low, high): (Vec3, Vec3),
        force: f32,
        velocity: Vec3,
        within: f32,
        from_side: bool,
    ) -> Outcome {
        let within = within.max(1e-6);
        let point = (low + high) * 0.5;
        let centers = self.centers(world);
        for (index, center) in centers.iter().enumerate() {
            if let Some(center) = center {
                // From the piece's side, not its middle: a bumper at the
                // end of a long rail piece hits that piece.
                let half = if from_side {
                    self.layout.placed[index].2.length() * 0.5
                } else {
                    0.0
                };
                let away = (center.distance(center.clamp(low, high)) - half).max(0.0);
                let reach = 1.0 - away / within;
                if reach > 0.0 {
                    self.damage[index] += force.max(0.0) * reach;
                }
            }
        }
        let mut broke = false;
        // A support struck past `Strength` holds nothing up (`settle`).
        // Until 2026-12-21 that was only looked at when a link broke, so a
        // support whose links had gone already stayed put however hard it
        // was hit: the end of a fence's bottom rail, alone after the
        // truck's first hit, stopped it dead at 49 units a second (the
        // showcase's PC re-shoot).
        for (index, support) in self.supports.iter_mut().enumerate() {
            if *support && centers[index].is_some() && self.damage[index] >= self.settings.strength
            {
                *support = false;
                broke = true;
            }
        }
        for (index, link) in self.graph.links.iter().enumerate() {
            if !self.alive[index] {
                continue;
            }
            let (a, b) = (self.damage[link.a as usize], self.damage[link.b as usize]);
            let gone = centers[link.a as usize].is_none() || centers[link.b as usize].is_none();
            if gone
                || a >= self.settings.strength
                || b >= self.settings.strength
                || a + b >= self.settings.connection * self.area[index] * self.factor[index]
            {
                self.alive[index] = false;
                broke = true;
            }
        }
        if !broke {
            return Outcome::default();
        }
        let mut outcome = Outcome::default();
        if self.split.is_none() {
            if !self.break_part(world, velocity) {
                return outcome;
            }
            outcome.first_break = true;
        }
        // What a blast lets go is thrown from as far as it reaches.
        let own = self.radius;
        self.radius = own.max(within / 2.0);
        outcome.released_mass = self.settle(world, Some((point, force)));
        self.radius = own;
        outcome.changed = true;
        outcome
    }

    /// Breaks every link, as a script's `Shatter` does, and lets everything
    /// go at once.
    pub(crate) fn shatter_all(&mut self, world: &mut World, point: Vec3, force: f32) -> Outcome {
        self.alive.iter_mut().for_each(|alive| *alive = false);
        // Nothing holds on, supports included.
        self.supports
            .iter_mut()
            .for_each(|support| *support = false);
        let mut outcome = Outcome::default();
        if self.split.is_none() {
            let velocity = world
                .get(self.layout.part)
                .and_then(|part| part.property("AssemblyLinearVelocity"))
                .and_then(Value::as_vector3)
                .map_or(Vec3::ZERO, to_vec3);
            if !self.break_part(world, velocity) {
                return outcome;
            }
            outcome.first_break = true;
        }
        self.remaining = usize::MAX;
        self.settle(world, Some((point, force)));
        self.remaining = 0;
        outcome.changed = true;
        outcome
    }

    /// The whole part's mass, as it was before it broke.
    pub(crate) fn mass(&self) -> f32 {
        self.layout.mass
    }

    /// True if groups wait to be let go in a later step.
    pub(crate) fn is_waiting(&self) -> bool {
        self.split.as_ref().is_some_and(|split| split.waiting)
    }

    /// Lets go groups still waiting for the budget. True if it changed
    /// anything.
    pub(crate) fn release_waiting(&mut self, world: &mut World) -> bool {
        let Some(split) = self.split.as_ref().filter(|split| split.waiting) else {
            return false;
        };
        match split.pending {
            Some((point, force, radius)) => {
                let own = self.radius;
                self.radius = radius;
                self.settle(world, Some((point, force)));
                self.radius = own;
            }
            None => {
                self.settle(world, None);
            }
        }
        true
    }

    /// Breaks the links `links` under load (destruction D1): the part
    /// breaks into its pieces if it hadn't, and what no longer holds is let
    /// go (within the step's budget), falling as it was, not thrown.
    pub(crate) fn break_links(&mut self, world: &mut World, links: &[usize]) -> Outcome {
        let mut broke = false;
        for &link in links {
            if let Some(alive) = self.alive.get_mut(link)
                && *alive
            {
                *alive = false;
                broke = true;
            }
        }
        let mut outcome = Outcome::default();
        if !broke {
            return outcome;
        }
        if self.split.is_none() {
            let velocity = world
                .get(self.layout.part)
                .and_then(|part| part.property("AssemblyLinearVelocity"))
                .and_then(Value::as_vector3)
                .map_or(Vec3::ZERO, to_vec3);
            if !self.break_part(world, velocity) {
                return outcome;
            }
            outcome.first_break = true;
        }
        self.settle(world, None);
        outcome.changed = true;
        outcome
    }

    /// The supports still standing, each with its box in the world: what
    /// they rest on is looked for round that ([`crate::held`]). Also the
    /// part and its pieces, which don't hold themselves up.
    pub(crate) fn support_boxes(&self, world: &World) -> (Vec<SupportBox>, Vec<InstanceId>) {
        let mut own = vec![self.layout.part];
        let boxes = match &self.split {
            None => self
                .layout
                .placed
                .iter()
                .enumerate()
                .filter(|(index, _)| self.supports[*index])
                .map(|(index, (_, center, size))| {
                    (index, PieceBox::new(*center, self.layout.turn, *size))
                })
                .collect(),
            Some(split) => {
                own.push(split.model);
                own.extend(split.pieces.iter().flatten());
                split
                    .pieces
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| self.supports[*index] && split.anchored[*index])
                    .filter_map(|(index, piece)| {
                        let instance = world.get((*piece)?)?;
                        let vector = |name| instance.property(name).and_then(Value::as_vector3);
                        let turn =
                            crate::orientation_to_quat(vector("Orientation").unwrap_or_default());
                        Some((
                            index,
                            PieceBox::new(
                                to_vec3(vector("Position")?),
                                turn,
                                to_vec3(vector("Size")?),
                            ),
                        ))
                    })
                    .collect()
            }
        };
        (boxes, own)
    }

    /// Whether its supports are held by what they're fixed between, from
    /// the side (a lintel, a rail), not by what's under them. Only those
    /// stay held by what's beside them once a blast took away what was
    /// under: counted for every part, a wall's top and the lintel beside
    /// it held each other up once the door under the lintel was blown
    /// away (the showcase's Desert shed, 2026-12-21).
    pub(crate) fn held_beside(&self) -> bool {
        self.beside
    }

    /// The supports `lost` rest on nothing any more (what they stood on
    /// broke away or fell): they hold nothing up. The part breaks into its
    /// pieces if it hadn't, and whatever no longer holds falls, as it was,
    /// not thrown (within the step's budget).
    pub(crate) fn lose_supports(&mut self, world: &mut World, lost: &[usize]) -> Outcome {
        let mut outcome = Outcome::default();
        let mut any = false;
        for &piece in lost {
            if let Some(support) = self.supports.get_mut(piece)
                && *support
            {
                *support = false;
                any = true;
            }
        }
        if !any {
            return outcome;
        }
        self.lost_hold = true;
        if self.split.is_none() {
            if !self.break_part(world, Vec3::ZERO) {
                return outcome;
            }
            outcome.first_break = true;
        }
        self.settle(world, None);
        outcome.changed = true;
        outcome
    }

    /// Which links still join their pieces.
    pub(crate) fn alive(&self) -> &[bool] {
        &self.alive
    }

    /// Which pieces still stand where the part was: all of them before it
    /// breaks; after, the anchored ones still in the game.
    pub(crate) fn standing(&self) -> Vec<bool> {
        match &self.split {
            None => vec![true; self.graph.pieces.len()],
            Some(split) => split
                .pieces
                .iter()
                .zip(&split.anchored)
                .map(|(piece, anchored)| piece.is_some() && *anchored)
                .collect(),
        }
    }

    /// Which supports still hold: those not past `Strength`.
    pub(crate) fn holding(&self) -> Vec<bool> {
        self.damage
            .iter()
            .map(|damage| *damage < self.settings.strength)
            .collect()
    }

    /// True once the part has broken into its pieces.
    pub(crate) fn is_split(&self) -> bool {
        self.split.is_some()
    }

    /// The pieces in the game with their index, once it has broken.
    pub(crate) fn indexed_pieces(&self) -> impl Iterator<Item = (usize, InstanceId)> + '_ {
        self.split.iter().flat_map(|split| {
            split
                .pieces
                .iter()
                .enumerate()
                .filter_map(|(index, piece)| Some((index, (*piece)?)))
        })
    }

    /// Replaces the part with its pieces, all anchored if it was, all
    /// moving at `velocity` if not. False if no piece could be made.
    fn break_part(&mut self, world: &mut World, velocity: Vec3) -> bool {
        let Some(model) = self.layout.model(world) else {
            return false;
        };
        let pieces: Vec<Option<InstanceId>> = (0..self.layout.placed.len())
            .map(|index| {
                self.layout
                    .make_piece(world, model, index, self.anchored_part, velocity)
            })
            .collect();
        if pieces.iter().all(Option::is_none) {
            let _ = world.destroy(model);
            return false;
        }
        self.layout.replace_part(world, model);
        self.split = Some(Split {
            model,
            anchored: vec![self.anchored_part; pieces.len()],
            pieces,
            welds: BTreeMap::new(),
            released: Vec::new(),
            waiting: false,
            pending: None,
        });
        true
    }

    /// Whether `group` balances on its supports that still hold: always,
    /// for a part held from the side or one that hasn't lost what a
    /// support rested on ([`crate::balance`]).
    fn balances(&self, group: &[u32]) -> bool {
        if self.beside || !self.lost_hold {
            return true;
        }
        let holds =
            |piece: usize| self.supports[piece] && self.damage[piece] < self.settings.strength;
        let footprint = |piece: usize| {
            if self.footprint[piece].is_empty() {
                let (_, center, size) = &self.layout.placed[piece];
                crate::balance::outline_of(&PieceBox::new(*center, self.layout.turn, *size))
                    .to_vec()
            } else {
                self.footprint[piece].clone()
            }
        };
        let holding: Vec<rapier3d::glamx::Vec2> = group
            .iter()
            .map(|&piece| piece as usize)
            .filter(|&piece| holds(piece))
            .flat_map(footprint)
            .collect();
        let volume: f32 = group.iter().map(|&piece| self.volume[piece as usize]).sum();
        let middle = group
            .iter()
            .map(|&piece| self.layout.placed[piece as usize].1 * self.volume[piece as usize])
            .fold(Vec3::ZERO, |sum, at| sum + at)
            / volume.max(1e-9);
        crate::balance::balances(middle, &holding)
    }

    /// The groups of pieces the living links join, each in order, in
    /// order of their first piece. Gone pieces are in none.
    fn groups(&self) -> Vec<Vec<u32>> {
        let split = self.split.as_ref();
        let here = |piece: usize| split.is_none_or(|split| split.pieces[piece].is_some());
        let mut around: Vec<Vec<u32>> = vec![Vec::new(); self.graph.pieces.len()];
        for (link, alive) in self.graph.links.iter().zip(&self.alive) {
            if *alive {
                around[link.a as usize].push(link.b);
                around[link.b as usize].push(link.a);
            }
        }
        let mut seen = vec![false; self.graph.pieces.len()];
        let mut groups = Vec::new();
        for start in 0..self.graph.pieces.len() {
            if seen[start] || !here(start) {
                continue;
            }
            seen[start] = true;
            let mut group = vec![start as u32];
            let mut next = 0;
            while next < group.len() {
                let piece = group[next] as usize;
                next += 1;
                for &other in &around[piece] {
                    if !seen[other as usize] && here(other as usize) {
                        seen[other as usize] = true;
                        group.push(other);
                    }
                }
            }
            group.sort_unstable();
            groups.push(group);
        }
        groups
    }

    /// Makes the pieces match the links: supported groups anchored, every
    /// other group let go (anchored ones within `budget`) and welded by a
    /// spanning tree of its links. `hit` is where and how hard, to throw
    /// what it lets go.
    /// Lets go what no longer holds, and gives the mass it let go of
    /// anchored pieces (by their share of the part's volume).
    fn settle(&mut self, world: &mut World, hit: Option<(Vec3, f32)>) -> f32 {
        let groups = self.groups();
        let centers = self.centers(world);
        let balanced: Vec<bool> = groups.iter().map(|group| self.balances(group)).collect();
        // A part that wasn't anchored keeps its largest group as the part.
        let kept = (!self.anchored_part).then(|| {
            groups
                .iter()
                .enumerate()
                .max_by(|(ia, a), (ib, b)| {
                    let volume = |group: &Vec<u32>| -> f32 {
                        group.iter().map(|&p| self.volume[p as usize]).sum()
                    };
                    volume(a).total_cmp(&volume(b)).then(ib.cmp(ia))
                })
                .map(|(index, _)| index)
        });
        let Some(split) = self.split.as_mut() else {
            return 0.0;
        };
        let whole_volume: f32 = self.volume.iter().sum();
        let mut released_volume = 0.0;
        let mut waiting = false;
        let mut free = vec![false; split.pieces.len()];
        let full = self.settings.max_releases;
        let remaining = &mut self.remaining;
        for (index, group) in groups.iter().enumerate() {
            // A support past its Strength is broken itself: it holds
            // nothing up. And what's left must balance on what holds it
            // ([`crate::balance`]).
            let supported = self.anchored_part
                && balanced[index]
                && group.iter().any(|&piece| {
                    self.supports[piece as usize]
                        && self.damage[piece as usize] < self.settings.strength
                });
            if supported {
                continue;
            }
            let anchored = group.iter().any(|&piece| split.anchored[piece as usize]);
            if anchored {
                // Let go within the step's budget; the first group in a
                // step goes however big it is.
                if group.len() > *remaining && *remaining < full {
                    waiting = true;
                    continue;
                }
                *remaining = remaining.saturating_sub(group.len());
                released_volume += group
                    .iter()
                    .map(|&piece| self.volume[piece as usize])
                    .sum::<f32>();
                let throw = hit.map_or(Vec3::ZERO, |(point, force)| {
                    let middle = group
                        .iter()
                        .filter_map(|&piece| centers[piece as usize])
                        .fold(Vec3::ZERO, |sum, c| sum + c)
                        / group.len() as f32;
                    // A blast pushes on what faces it: the force on what
                    // breaks off is the hit's, less farther from it, times
                    // that group's share of the part's face (its share by
                    // volume to the 2/3), over the group's own mass. Small
                    // bits fly faster than big lumps. Until 2026-12-20 it
                    // was the force over the whole part's mass for every
                    // group, so the bricks a blast knocked out of a big
                    // wall went at a walk and the wall looked only
                    // cracked. At most MAX_PUSH_SPEED, as for loose bodies.
                    let away = (middle - point).normalize_or(Vec3::Y);
                    let near = (1.0 - middle.distance(point) / (2.0 * self.radius)).clamp(0.0, 1.0);
                    let whole: f32 = self.volume.iter().sum();
                    let share = (group
                        .iter()
                        .map(|&piece| self.volume[piece as usize])
                        .sum::<f32>()
                        / whole.max(1e-9))
                    .clamp(1e-6, 1.0);
                    let speed = force.max(0.0) * near / self.layout.mass / share.cbrt();
                    away * speed.min(crate::blast::MAX_PUSH_SPEED)
                });
                for &piece in group {
                    let Some(id) = split.pieces[piece as usize] else {
                        continue;
                    };
                    let _ = world.set_property(id, "Anchored", Value::Bool(false));
                    let _ = world.set_property(
                        id,
                        "AssemblyLinearVelocity",
                        Value::Vector3(to_vector3(throw)),
                    );
                    split.anchored[piece as usize] = false;
                }
                split.released.push(Released {
                    pieces: group.clone(),
                    age: 0.0,
                });
            } else if kept != Some(Some(index))
                && !split
                    .released
                    .iter()
                    .any(|released| released.pieces.contains(&group[0]))
            {
                // A loose part's group broken off its largest.
                split.released.push(Released {
                    pieces: group.clone(),
                    age: 0.0,
                });
            }
            for &piece in group {
                free[piece as usize] = true;
            }
        }
        split.waiting = waiting;
        split.pending = match hit {
            Some((point, force)) if waiting => Some((point, force, self.radius)),
            _ if waiting => split.pending,
            _ => None,
        };

        // The welds a spanning tree of each let-go group's links needs.
        let mut wanted: BTreeSet<(u32, u32)> = BTreeSet::new();
        let mut around: Vec<Vec<u32>> = vec![Vec::new(); split.pieces.len()];
        for (link, alive) in self.graph.links.iter().zip(&self.alive) {
            if *alive && free[link.a as usize] && free[link.b as usize] {
                around[link.a as usize].push(link.b);
                around[link.b as usize].push(link.a);
            }
        }
        let mut seen = vec![false; split.pieces.len()];
        for group in &groups {
            let start = group[0] as usize;
            if !free[start] || seen[start] {
                continue;
            }
            seen[start] = true;
            let mut queue = vec![start as u32];
            let mut next = 0;
            while next < queue.len() {
                let piece = queue[next];
                next += 1;
                for &other in &around[piece as usize] {
                    if !seen[other as usize] {
                        seen[other as usize] = true;
                        wanted.insert((piece.min(other), piece.max(other)));
                        queue.push(other);
                    }
                }
            }
        }
        let stale: Vec<(u32, u32)> = split
            .welds
            .keys()
            .filter(|pair| !wanted.contains(pair))
            .copied()
            .collect();
        for pair in stale {
            if let Some(weld) = split.welds.remove(&pair)
                && world.contains(weld)
            {
                let _ = world.destroy(weld);
            }
        }
        for pair in wanted {
            if split.welds.contains_key(&pair) {
                continue;
            }
            let (Some(a), Some(b)) = (split.pieces[pair.0 as usize], split.pieces[pair.1 as usize])
            else {
                continue;
            };
            let Ok(weld) = world.create(ClassName::WeldConstraint) else {
                continue;
            };
            let _ = world.set_property(weld, "Part0", Value::Instance(Some(a)));
            let _ = world.set_property(weld, "Part1", Value::Instance(Some(b)));
            // Under load, a group let go keeps breaking where it's
            // overloaded, as the part did: its welds break past what their
            // face holds pulled (force) and bent (torque, as a beam's
            // section: stress × face × depth ÷ 6).
            if self.settings.load > 0.0
                && let Some(link) = self
                    .graph
                    .links
                    .iter()
                    .position(|link| (link.a.min(link.b), link.a.max(link.b)) == pair)
            {
                let holds = self.settings.load * self.factor[link];
                let area = self.area[link];
                let force = f64::from(holds * area);
                let torque = f64::from(holds * area * area.sqrt() / 6.0);
                let _ = world.set_property(weld, "BreakForce", Value::Number(force));
                let _ = world.set_property(weld, "BreakTorque", Value::Number(torque));
            }
            let _ = world.set_parent(weld, Some(a));
            split.welds.insert(pair, weld);
        }
        self.layout.mass * released_volume / whole_volume.max(1e-9)
    }

    /// Ages the let-go groups by `seconds`: fading them over their last
    /// second, destroying them at the end of `DebrisLifetime`, and the
    /// oldest early past `MaxActivePieces`. Forgets pieces a script
    /// destroyed.
    pub(crate) fn age(&mut self, world: &mut World, seconds: f64) {
        let settings = self.settings;
        let transparency = self.layout.transparency;
        let Some(split) = self.split.as_mut() else {
            return;
        };
        // A piece a script destroyed holds nothing up any more: what it
        // joined is looked at again in the next step.
        let mut lost = false;
        for piece in split.pieces.iter_mut() {
            if piece.is_some_and(|id| !world.contains(id)) {
                *piece = None;
                lost = true;
            }
        }
        if lost {
            for (link, alive) in self.graph.links.iter().zip(self.alive.iter_mut()) {
                if split.pieces[link.a as usize].is_none()
                    || split.pieces[link.b as usize].is_none()
                {
                    *alive = false;
                }
            }
            split.waiting = true;
        }
        split.welds.retain(|_, weld| world.contains(*weld));
        let mut active: usize = split
            .released
            .iter()
            .map(|released| released.pieces.len())
            .sum();
        let mut destroy: Vec<u32> = Vec::new();
        split.released.retain_mut(|released| {
            released.age += seconds;
            let over = settings.max_active > 0 && active > settings.max_active;
            if over || released.age >= settings.lifetime {
                active -= released.pieces.len();
                destroy.extend(&released.pieces);
                return false;
            }
            let fade = FADE_SECONDS.min(settings.lifetime);
            let faded = ((released.age - (settings.lifetime - fade)) / fade).clamp(0.0, 1.0);
            if faded > 0.0 {
                let now = transparency + (1.0 - transparency) * faded;
                for &piece in &released.pieces {
                    if let Some(id) = split.pieces[piece as usize] {
                        let _ = world.set_property(id, "Transparency", Value::Number(now));
                    }
                }
            }
            true
        });
        for piece in destroy {
            if let Some(id) = split.pieces[piece as usize].take()
                && world.contains(id)
            {
                let _ = world.destroy(id);
            }
        }
    }
}

/// The damage each piece has taken, by piece, for tests.
#[cfg(test)]
impl Progressive {
    pub(crate) fn damage(&self) -> &[f32] {
        &self.damage
    }

    pub(crate) fn piece_ids(&self) -> Vec<Option<InstanceId>> {
        self.split
            .as_ref()
            .map(|split| split.pieces.clone())
            .unwrap_or_default()
    }

    pub(crate) fn radius_for_tests(&self) -> f32 {
        self.radius
    }

    pub(crate) fn supports(&self) -> &[bool] {
        &self.supports
    }
}
