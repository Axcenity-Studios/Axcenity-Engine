//! Weight and load (destruction D1): a Fracture with a `LoadStrength`
//! breaks where the load its pieces carry is more than the faces between
//! them hold, as a plank snaps under a heavy crate, a bridge under a truck,
//! or what is left above a hole in a wall.
//!
//! Each piece weighs its volume times its density times gravity, and takes
//! the push of whatever rests on it: parts touching it (the solver's
//! contact forces, smoothed over [`SMOOTHING_SECONDS`] so a bump isn't a
//! load; a hard hit is what `Threshold` is for), the wheels of cars on it
//! and characters standing on it. The load flows to the supports: from the
//! pieces farthest from one (along the links, by the distance between the
//! pieces' middles) to every neighbour nearer one, shared by how much each
//! of those links holds (its strength times its face). Each link then
//! carries a load and, from how far that load's middle is to the side of
//! it, a bending moment. Its stress is the load over its face (a face being
//! pressed together holds [`COMPRESSION`] + 1 times as much as one pulled or
//! sheared, as stone and wood do) plus 6 × moment ÷ (face × depth), the
//! bending stress of a beam, with the face's depth taken as the square root
//! of its area. A link whose stress passes `LoadStrength` (times its
//! [`link_factors`]) breaks, the worst first, and the load is worked out
//! again, up to [`MAX_BREAKS_PER_STEP`] times a step: a crack runs across a
//! plank within a step, and what no longer reaches a support falls.
//!
//! An anchored part's supports are the pieces Generate found resting on
//! something (AP3a); an unanchored one's are the pieces something pushes up
//! on. A Shatter Fracture shatters at the first link that breaks; a
//! Progressive one breaks there and lets go only what no longer holds.
//!
//! [`link_factors`] also make some links weaker than others: `Variation`
//! scatters every link's strength at random (from `Seed`), so it never
//! breaks the same tidy way, and each Attachment in the Fracture is a weak
//! spot, where links hold as little as [`WEAKEST`] of their strength.

use axcenity_assets::{Assets, FractureGraph};
use axcenity_core::{ClassName, InstanceId, Value, World};
use rapier3d::glamx::{Quat, Vec3};

use crate::fracture::{Layout, PieceFiles};
use crate::to_vec3;

/// Seconds over which pushes from outside build up to a load.
pub(crate) const SMOOTHING_SECONDS: f32 = 0.15;

/// How much more than its `LoadStrength` a face pressed together holds:
/// pieces resting on the ones below carry their weight easily; what hangs
/// off the side is what breaks.
pub(crate) const COMPRESSION: f32 = 9.0;

/// Links that may break under load in one step, in each Fracture.
pub(crate) const MAX_BREAKS_PER_STEP: usize = 8;

/// The share of its strength a link right at a weak spot keeps.
pub(crate) const WEAKEST: f32 = 0.2;

/// A Fracture's `LoadStrength`, or `None` if weight never breaks it.
pub(crate) fn load_strength(world: &World, fracture: InstanceId) -> Option<f32> {
    let strength = world
        .get(fracture)?
        .property("LoadStrength")
        .and_then(Value::as_number)
        .filter(|n| n.is_finite() && *n > 0.0)?;
    Some(strength as f32)
}

/// Each link's share of its strength: weaker near the Fracture's weak
/// spots (its Attachments, placed in the part's own space as an Attachment
/// in the part would be), and scattered by its `Variation` from `Seed`.
/// `local` are the pieces' middles in the part's space and `reach` how far
/// a weak spot weakens.
pub(crate) fn link_factors(
    world: &World,
    fracture: InstanceId,
    graph: &FractureGraph,
    local: &[Vec3],
    reach: f32,
) -> Vec<f32> {
    let number = |name| {
        world
            .get(fracture)
            .and_then(|instance| instance.property(name))
            .and_then(Value::as_number)
            .filter(|n| n.is_finite())
            .unwrap_or(0.0)
    };
    let variation = number("Variation").clamp(0.0, 1.0) as f32;
    let seed = number("Seed") as i64 as u64;
    let spots = weak_spots(world, fracture);
    graph
        .links
        .iter()
        .enumerate()
        .map(|(index, link)| {
            let middle = match (local.get(link.a as usize), local.get(link.b as usize)) {
                (Some(a), Some(b)) => (*a + *b) / 2.0,
                _ => return 1.0,
            };
            let mut factor = 1.0;
            for spot in &spots {
                let near = (middle.distance(*spot) / reach.max(1e-6)).clamp(0.0, 1.0);
                factor = f32::min(factor, WEAKEST + (1.0 - WEAKEST) * near);
            }
            if variation > 0.0 {
                let random = unit(seed, index as u64);
                factor *= 1.0 + variation * (2.0 * random - 1.0);
            }
            factor.max(0.05)
        })
        .collect()
}

/// The Fracture's weak spots: the Positions of the Attachments directly in
/// it, in its part's own space.
pub(crate) fn weak_spots(world: &World, fracture: InstanceId) -> Vec<Vec3> {
    let Some(instance) = world.get(fracture) else {
        return Vec::new();
    };
    instance
        .children()
        .iter()
        .filter_map(|&child| {
            let attachment = world.get(child)?;
            if attachment.class() != ClassName::Attachment {
                return None;
            }
            let position = attachment.property("Position")?.as_vector3()?;
            Some(to_vec3(position)).filter(|p| p.is_finite())
        })
        .collect()
}

/// A number from 0 to 1 for `index`, always the same for the same `seed`
/// (SplitMix64, as Generate's seeds are).
fn unit(seed: u64, index: u64) -> f32 {
    let mut z = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(index.wrapping_add(1).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// The load a Fracture with a `LoadStrength` carries, by piece, and what
/// its links hold.
pub(crate) struct Carrier {
    /// The part it was in when it started.
    pub(crate) part: InstanceId,
    /// Its `Size` and `LoadStrength` then: a part that changes size, or a
    /// strength changed, starts again.
    pub(crate) size: axcenity_core::Vector3,
    pub(crate) strength: f32,
    pub(crate) anchored: bool,
    /// Each piece's middle in the part's space, and its mass.
    pub(crate) local: Vec<Vec3>,
    mass: Vec<f32>,
    /// The links, their faces' areas and normals (from `a` to `b`) in the
    /// part's space, and how much stress each holds.
    links: Vec<(u32, u32)>,
    area: Vec<f32>,
    normal: Vec<Vec3>,
    holds: Vec<f32>,
    /// The pieces Generate found resting on something.
    supports: Vec<bool>,
    /// How the part was turned when it started (anchored parts stay so).
    pub(crate) turn: Quat,
    /// Smoothed pushes from outside, by piece: down onto it and up under it.
    pressing: Vec<f32>,
    holding: Vec<f32>,
    /// It must be looked at again: it just started, or something broke.
    pub(crate) fresh: bool,
}

/// What one link carries.
#[derive(Clone, Copy, Debug)]
struct Carried {
    /// Its share of the load handed on through it.
    load: f32,
    /// The bending moment where the load is handed on: the whole load
    /// times how far its middle is to the side.
    moment: f32,
    /// The faces of all the links the load is handed on through.
    section: f32,
    /// The piece it comes from.
    from: u32,
}

/// The pushes on a Carrier's pieces in one step, before smoothing.
#[derive(Clone, Default)]
pub(crate) struct Pushes {
    /// Down onto each piece, and up under it.
    pub(crate) down: Vec<f32>,
    pub(crate) up: Vec<f32>,
}

impl Pushes {
    pub(crate) fn add(&mut self, piece: usize, down: f32) {
        if self.down.len() <= piece {
            self.down.resize(piece + 1, 0.0);
            self.up.resize(piece + 1, 0.0);
        }
        if down >= 0.0 {
            self.down[piece] += down;
        } else {
            self.up[piece] -= down;
        }
    }
}

impl Carrier {
    /// The load state of the Fracture `fracture` in its part as it is now.
    /// `None` if it has no `LoadStrength`, or its pieces or their
    /// connections can't be read.
    pub(crate) fn start(
        world: &World,
        assets: &Assets,
        files: &mut PieceFiles,
        fracture: InstanceId,
    ) -> Option<Self> {
        let strength = load_strength(world, fracture)?;
        let layout = Layout::of(world, assets, files, fracture)?;
        let file = world.get(fracture)?.property("PiecesId")?.as_str()?;
        let graph = files.get(assets, file)?.graph.clone()?;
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
        let mass = volume.iter().map(|v| v * layout.density).collect();
        let (mut area, mut normal) = (Vec::new(), Vec::new());
        for link in &graph.links {
            let n = Vec3::from(link.normal);
            // A face's normal and area stretch with the inverse of the
            // scale, times its determinant.
            let stretched = Vec3::new(
                scale.y * scale.z * n.x,
                scale.x * scale.z * n.y,
                scale.x * scale.y * n.z,
            );
            area.push(link.area * stretched.length());
            normal.push(stretched.normalize_or(Vec3::Y));
        }
        let average = volume.iter().sum::<f32>() / volume.len().max(1) as f32;
        let reach = 2.0 * average.max(1e-9).cbrt();
        let factors = link_factors(world, fracture, &graph, &layout.local, reach);
        let holds = factors.iter().map(|factor| strength * factor).collect();
        let mut supports = vec![false; graph.pieces.len()];
        for &piece in &graph.supports {
            supports[piece as usize] = true;
        }
        let part = world.get(layout.part)?;
        let anchored = part
            .property("Anchored")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let size = part.property("Size").and_then(Value::as_vector3)?;
        let pieces = graph.pieces.len();
        Some(Self {
            part: layout.part,
            size,
            strength,
            anchored,
            local: layout.local.clone(),
            mass,
            links: graph.links.iter().map(|link| (link.a, link.b)).collect(),
            area,
            normal,
            holds,
            supports,
            turn: layout.turn,
            pressing: vec![0.0; pieces],
            holding: vec![0.0; pieces],
            fresh: true,
        })
    }

    /// The middle of link `link`'s two pieces in the part's space.
    pub(crate) fn link_local_middle(&self, link: usize) -> Vec3 {
        let (a, b) = self.links[link];
        (self.local[a as usize] + self.local[b as usize]) / 2.0
    }

    /// How many pieces it has.
    pub(crate) fn len(&self) -> usize {
        self.local.len()
    }

    /// The piece whose middle is nearest `local`, a point in the part's
    /// space.
    pub(crate) fn nearest(&self, local: Vec3) -> usize {
        let mut best = (0, f32::INFINITY);
        for (index, center) in self.local.iter().enumerate() {
            let distance = center.distance_squared(local);
            if distance < best.1 {
                best = (index, distance);
            }
        }
        best.0
    }

    /// Adds a step's pushes to the smoothed ones, `seconds` long. True if
    /// anything outside presses on it or holds it up.
    pub(crate) fn push(&mut self, pushes: &Pushes, seconds: f32) -> bool {
        let blend = (seconds / SMOOTHING_SECONDS).clamp(0.0, 1.0);
        let mut any = false;
        for piece in 0..self.len() {
            let down = pushes.down.get(piece).copied().unwrap_or(0.0);
            let up = pushes.up.get(piece).copied().unwrap_or(0.0);
            self.pressing[piece] += (down - self.pressing[piece]) * blend;
            self.holding[piece] += (up - self.holding[piece]) * blend;
            // Pushes that have died away to nothing are let go of.
            if self.pressing[piece] < 1e-3 {
                self.pressing[piece] = 0.0;
            }
            if self.holding[piece] < 1e-3 {
                self.holding[piece] = 0.0;
            }
            any |= self.pressing[piece] > 0.0 || self.holding[piece] > 0.0;
        }
        any
    }

    /// The link most overloaded, with its stress over what it holds (above
    /// 1), when the part's down (gravity's direction, in the part's own
    /// space) is `down` and gravity pulls `gravity` units a second squared.
    /// `alive` says which links still join their pieces, `present` which
    /// pieces still stand (anchored and in the game), and `holding` which
    /// supports still hold, for an anchored part. `None` if nothing is
    /// overloaded.
    pub(crate) fn overloaded(
        &self,
        down: Vec3,
        gravity: f32,
        alive: &[bool],
        present: &[bool],
        holding: &[bool],
    ) -> Option<(usize, f32)> {
        let flow = self.flow(down, gravity, alive, present, holding)?;
        let mut worst: Option<(usize, f32)> = None;
        for (index, carried) in flow.iter().enumerate() {
            let Some(carried) = carried else {
                continue;
            };
            let ratio = self.stress(index, carried, down);
            if ratio > 1.0 && worst.is_none_or(|(_, w)| ratio > w) {
                worst = Some((index, ratio));
            }
        }
        worst
    }

    /// A link's stress over what it holds.
    fn stress(&self, link: usize, carried: &Carried, down: Vec3) -> f32 {
        let area = self.area[link].max(1e-6);
        let holds = self.holds[link].max(1e-6);
        // The face's normal pointing from the piece the load comes from.
        let normal = if carried.from == self.links[link].0 {
            self.normal[link]
        } else {
            -self.normal[link]
        };
        let pressed = normal.dot(down).max(0.0);
        let direct = carried.load / (area * (1.0 + COMPRESSION * pressed));
        // The links a piece hands its load on through bend together, as
        // one section.
        let section = carried.section.max(1e-6);
        let bending = 6.0 * carried.moment / (section * section.sqrt());
        (direct + bending) / holds
    }

    /// Where the load goes, by link (`None` for links carrying nothing).
    /// `None` if nothing holds it up.
    fn flow(
        &self,
        down: Vec3,
        gravity: f32,
        alive: &[bool],
        present: &[bool],
        holding: &[bool],
    ) -> Option<Vec<Option<Carried>>> {
        let count = self.len();
        let here = |piece: usize| present.get(piece).copied().unwrap_or(true);
        let live = |link: usize| alive.get(link).copied().unwrap_or(true);
        // An anchored part stands on its supports; anything else on what
        // holds it up now.
        let weight: f32 = self.mass.iter().sum::<f32>() * gravity;
        let supports: Vec<bool> = (0..count)
            .map(|piece| {
                here(piece)
                    && if self.anchored {
                        self.supports[piece] && holding.get(piece).copied().unwrap_or(true)
                    } else {
                        self.holding[piece] > 1e-3 * weight.max(1e-3)
                    }
            })
            .collect();
        if !supports.contains(&true) {
            return None;
        }
        let mut around: Vec<Vec<(u32, usize)>> = vec![Vec::new(); count];
        for (index, &(a, b)) in self.links.iter().enumerate() {
            if live(index) && here(a as usize) && here(b as usize) {
                around[a as usize].push((b, index));
                around[b as usize].push((a, index));
            }
        }
        // How far each piece is from the nearest support, along its links
        // (Dijkstra's shortest paths; a few hundred pieces at most). Each
        // piece hands its load on to every neighbour nearer a support.
        let mut distance = vec![f32::INFINITY; count];
        let mut done = vec![false; count];
        for piece in 0..count {
            if supports[piece] {
                distance[piece] = 0.0;
            }
        }
        loop {
            let next = (0..count)
                .filter(|&piece| !done[piece] && distance[piece].is_finite())
                .min_by(|&a, &b| distance[a].total_cmp(&distance[b]).then(a.cmp(&b)));
            let Some(piece) = next else {
                break;
            };
            done[piece] = true;
            for &(other, _) in &around[piece] {
                let other = other as usize;
                let through = distance[piece] + self.local[piece].distance(self.local[other]);
                if through < distance[other] {
                    distance[other] = through;
                }
            }
        }
        let mut order: Vec<usize> = (0..count)
            .filter(|&piece| distance[piece].is_finite() && distance[piece] > 0.0)
            .collect();
        order.sort_by(|&a, &b| distance[b].total_cmp(&distance[a]).then(a.cmp(&b)));
        // Each piece's load and where its middle is.
        let mut load: Vec<f32> = (0..count)
            .map(|piece| self.mass[piece] * gravity + self.pressing[piece])
            .collect();
        let mut middle: Vec<Vec3> = self.local.clone();
        let mut flow: Vec<Option<Carried>> = vec![None; self.links.len()];
        let side = |v: Vec3| (v - down * v.dot(down)).length();
        // Shared by how much each link holds: its strength times its face.
        let holds = |link: usize| self.holds[link] * self.area[link];
        for piece in order {
            let nearer: Vec<(u32, usize)> = around[piece]
                .iter()
                .copied()
                .filter(|&(other, _)| distance[other as usize] < distance[piece])
                .collect();
            let total: f32 = nearer.iter().map(|&(_, link)| holds(link)).sum();
            let section: f32 = nearer.iter().map(|&(_, link)| self.area[link]).sum();
            if total <= 0.0 || load[piece] <= 0.0 {
                continue;
            }
            for (other, link) in nearer {
                let share = load[piece] * holds(link) / total;
                let face = (self.local[piece] + self.local[other as usize]) / 2.0;
                flow[link] = Some(Carried {
                    load: share,
                    moment: load[piece] * side(middle[piece] - face),
                    section,
                    from: piece as u32,
                });
                let other = other as usize;
                let both = load[other] + share;
                middle[other] = (middle[other] * load[other] + middle[piece] * share) / both;
                load[other] = both;
            }
        }
        Some(flow)
    }
}

#[cfg(test)]
impl Carrier {
    pub(crate) fn pressing(&self) -> &[f32] {
        &self.pressing
    }

    pub(crate) fn holding(&self) -> &[f32] {
        &self.holding
    }
}
