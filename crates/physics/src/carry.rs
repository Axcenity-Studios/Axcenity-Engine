//! Weight and load in the physics step (destruction D1): keeps a
//! [`load::Carrier`] for each Fracture with a `LoadStrength`, gathers what
//! pushes on its part or pieces after each step (contacts, the wheels of
//! cars, characters standing on it), and breaks the links the load
//! overloads. The load itself is worked out in [`load`].

use std::collections::{BTreeMap, BTreeSet};

use axcenity_core::{InstanceId, Value, World};
use rapier3d::glamx::Vec3;

use crate::load::{self, Carrier, MAX_BREAKS_PER_STEP, Pushes};
use crate::{Physics, STEP_SECONDS, fracture, progressive, to_vec3, to_vector3, vehicles};

impl Physics {
    /// After a sync: starts a Carrier for each breakable Fracture with a
    /// `LoadStrength` (again if its part changed size or the strength
    /// changed), forgets the rest, and notes which parts carry which.
    pub(crate) fn sync_carriers(&mut self, world: &World) {
        let wanted: BTreeSet<InstanceId> = self
            .breakables
            .values()
            .map(|breakable| breakable.fracture)
            .filter(|&fracture| load::load_strength(world, fracture).is_some())
            .collect();
        let progressive = &self.progressive;
        self.carriers.retain(|&fracture, carrier| {
            if !wanted.contains(&fracture)
                || load::load_strength(world, fracture) != Some(carrier.strength)
            {
                return false;
            }
            let split = progressive
                .get(&fracture)
                .is_some_and(progressive::Progressive::is_split);
            // A part that changed size before it broke starts again.
            split
                || world
                    .get(carrier.part)
                    .and_then(|part| part.property("Size"))
                    .and_then(Value::as_vector3)
                    == Some(carrier.size)
        });
        for fracture in wanted {
            if self.carriers.contains_key(&fracture) {
                continue;
            }
            if let Some(carrier) =
                Carrier::start(world, &self.assets, &mut self.piece_files, fracture)
            {
                self.carriers.insert(fracture, carrier);
            }
        }
        self.load_targets.clear();
        for (&fracture, carrier) in &self.carriers {
            match self.progressive.get(&fracture) {
                Some(state) if state.is_split() => {
                    for (index, piece) in state.indexed_pieces() {
                        if self.parts.contains_key(&piece) {
                            self.load_targets.insert(piece, (fracture, Some(index)));
                        }
                    }
                }
                _ => {
                    if self.parts.contains_key(&carrier.part) {
                        self.load_targets.insert(carrier.part, (fracture, None));
                    }
                }
            }
        }
    }

    /// After a step: adds up what pushes on each Carrier's pieces, and
    /// breaks the links its load overloads, the worst first, up to
    /// [`MAX_BREAKS_PER_STEP`] in each.
    pub(crate) fn carry_loads(&mut self, world: &mut World) {
        if self.carriers.is_empty() {
            return;
        }
        let pushes = self.gather_pushes();
        let gravity = self.rapier.gravity;
        let pull = gravity.length();
        let down = gravity.normalize_or(Vec3::NEG_Y);
        let mut carriers = std::mem::take(&mut self.carriers);
        let mut written = false;
        let mut changed = false;
        for (&fracture, carrier) in carriers.iter_mut() {
            let empty = Pushes::default();
            let pushed = carrier.push(pushes.get(&fracture).unwrap_or(&empty), STEP_SECONDS as f32);
            if !pushed && !carrier.fresh {
                continue;
            }
            carrier.fresh = false;
            let split = self
                .progressive
                .get(&fracture)
                .is_some_and(progressive::Progressive::is_split);
            // A loose part's pieces, once broken, are bodies of their own.
            if split && !carrier.anchored {
                continue;
            }
            // Which way is down in the part's space: an anchored part (and
            // its pieces) stays as it was; a loose one turns.
            let turn = if carrier.anchored {
                carrier.turn
            } else {
                self.parts
                    .get(&carrier.part)
                    .and_then(|body| self.rapier.colliders.get(body.collider))
                    .map_or(carrier.turn, |collider| collider.position().rotation)
            };
            let local_down = turn.inverse() * down;
            for _ in 0..MAX_BREAKS_PER_STEP {
                let (alive, standing, holding) = match self.progressive.get(&fracture) {
                    Some(state) => (state.alive().to_vec(), state.standing(), state.holding()),
                    None => (Vec::new(), Vec::new(), Vec::new()),
                };
                let Some((link, _)) =
                    carrier.overloaded(local_down, pull, &alive, &standing, &holding)
                else {
                    break;
                };
                // Breaking reads where the part is and how fast it moves.
                if !written {
                    self.write_to_world(world);
                    written = true;
                }
                carrier.fresh = true;
                changed = true;
                let progressive = world.get(fracture).is_some_and(progressive::is_progressive);
                if progressive && let Some(state) = self.progressive_state(world, fracture) {
                    let outcome = state.break_links(world, &[link]);
                    if outcome.first_break {
                        self.shattered.push(fracture);
                    }
                    continue;
                }
                // A Shatter part shatters where it gives, its pieces
                // falling as the part moved.
                let point = carrier.link_middle(link, turn, world);
                let velocity = world
                    .get(carrier.part)
                    .and_then(|part| part.property("AssemblyLinearVelocity"))
                    .and_then(Value::as_vector3)
                    .unwrap_or_default();
                if let Some(debris) = fracture::shatter(
                    world,
                    &self.assets,
                    &mut self.piece_files,
                    fracture,
                    to_vector3(point),
                    0.0,
                    velocity,
                ) {
                    self.shattered.push(fracture);
                    self.debris.push(debris);
                }
                break;
            }
        }
        self.carriers = carriers;
        // What broke is made of new and let-go bodies before the next step,
        // and cars parked on it wake to fall with it.
        if changed {
            for chassis in vehicles::chassis(&self.vehicles).collect::<Vec<_>>() {
                if let Some(body) = self.rapier.bodies.get_mut(chassis) {
                    body.wake_up(true);
                }
            }
            self.sync_from_world(world);
        }
    }

    /// What pushes on each Carrier's pieces in the step just taken, by
    /// Fracture: contact forces (the solver's impulses over the step),
    /// the wheels of cars, and the weight of characters standing on them.
    fn gather_pushes(&mut self) -> BTreeMap<InstanceId, Pushes> {
        let mut pushes: BTreeMap<InstanceId, Pushes> = BTreeMap::new();
        if self.load_targets.is_empty() {
            return pushes;
        }
        // A parked car's chassis sleeps and its wheels look at nothing, but
        // it still stands there: it keeps the loads from when it last did.
        let mut wheels = vehicles::ground_loads(&self.vehicles);
        for (seat, chassis, loads) in wheels.iter_mut() {
            let asleep = self
                .rapier
                .bodies
                .get(*chassis)
                .is_some_and(|body| body.is_sleeping());
            if loads.is_empty() && asleep {
                if let Some(kept) = self.parked.get(seat) {
                    loads.clone_from(kept);
                }
            } else {
                self.parked.insert(*seat, loads.clone());
            }
        }
        let seats: BTreeSet<InstanceId> = wheels.iter().map(|(seat, _, _)| *seat).collect();
        self.parked.retain(|seat, _| seats.contains(seat));
        let down = self.rapier.gravity.normalize_or(Vec3::NEG_Y);
        // The impulses add up over the step's substeps.
        let dt = STEP_SECONDS as f32;
        let mut add = |part: InstanceId, point: Vec3, force: Vec3| {
            let Some(&(fracture, piece)) = self.load_targets.get(&part) else {
                return;
            };
            let Some(carrier) = self.carriers.get(&fracture) else {
                return;
            };
            let piece = match piece {
                Some(piece) => piece,
                None => {
                    let Some(collider) = self
                        .parts
                        .get(&part)
                        .and_then(|body| self.rapier.colliders.get(body.collider))
                    else {
                        return;
                    };
                    carrier.nearest(collider.position().inverse_transform_point(point))
                }
            };
            pushes
                .entry(fracture)
                .or_default()
                .add(piece, force.dot(down));
        };
        for pair in self.rapier.contact_pairs() {
            if !pair.has_any_active_contact() {
                continue;
            }
            let (Some(&one), Some(&two)) = (
                self.owners.get(&pair.collider1),
                self.owners.get(&pair.collider2),
            ) else {
                continue;
            };
            if !self.load_targets.contains_key(&one) && !self.load_targets.contains_key(&two) {
                continue;
            }
            let Some(collider) = self.rapier.colliders.get(pair.collider1) else {
                continue;
            };
            for manifold in pair.manifolds() {
                let normal = manifold.data.normal;
                for contact in &manifold.points {
                    let impulse = contact.data.impulse;
                    if impulse.is_nan() || impulse <= 0.0 {
                        continue;
                    }
                    let point = *collider.position() * contact.local_p1;
                    // The second collider is pushed along the normal, the
                    // first back against it.
                    let force = normal * (impulse / dt);
                    add(one, point, -force);
                    add(two, point, force);
                }
            }
        }
        for (_, _, loads) in &wheels {
            for &(ground, point, force) in loads {
                if let Some(&part) = self.owners.get(&ground) {
                    add(part, point, force);
                }
            }
        }
        let pull = self.rapier.gravity;
        for (riders, ridden) in self.riders.standing() {
            if !self.load_targets.contains_key(ridden) {
                continue;
            }
            let mut mass = 0.0;
            let mut middle = Vec3::ZERO;
            for rider in riders {
                if let Some(collider) = self
                    .parts
                    .get(rider)
                    .and_then(|body| self.rapier.colliders.get(body.collider))
                {
                    mass += collider.mass();
                    middle += collider.position().translation * collider.mass();
                }
            }
            if mass > 0.0 {
                add(*ridden, middle / mass, pull * mass);
            }
        }
        pushes
    }
}

impl Carrier {
    /// The middle of link `link`'s two pieces in the world, with the part
    /// turned `turn` (where it was when it started, for an anchored part).
    fn link_middle(&self, link: usize, turn: rapier3d::glamx::Quat, world: &World) -> Vec3 {
        let position = world
            .get(self.part)
            .and_then(|part| part.property("Position"))
            .and_then(Value::as_vector3)
            .map_or(Vec3::ZERO, to_vec3);
        position + turn * self.link_local_middle(link)
    }
}
