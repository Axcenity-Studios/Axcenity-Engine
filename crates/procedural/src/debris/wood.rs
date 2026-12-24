//! Wood: sticks, branches and logs as tubes along wandering centre lines,
//! tapering, with knobbly bark, side limbs, and broken (splintered), sawn
//! (ringed) or pointed ends. Each tube's bark and each end is one chart of
//! the texture; simpler copies are the same tubes with fewer rings and
//! sides, so they share the texture.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use super::DebrisMesh;
use super::fungi::{self, Fungus};
use super::noise::{fbm, noise};
use super::recipe::{DebrisRecipe, Environment, Kind};
use crate::rng::Rng;

/// How a tube ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// Narrows to a point (a twig's tip).
    Tip,
    /// Snapped: a splintered, jagged face.
    Broken,
    /// Cut square across: a flat face showing the rings.
    Sawn,
    /// Starts inside the limb it grows from: no face.
    Hidden,
}

/// One limb: its centre line sampled densely, with the bark's frame and
/// radius at each sample.
#[derive(Clone, Debug)]
pub(super) struct Tube {
    pub points: Vec<Vec3>,
    /// Distance along the line at each point.
    pub along: Vec<f32>,
    /// Two directions across the line at each point, turning as little as
    /// they can along it.
    pub across: Vec<(Vec3, Vec3)>,
    pub radii: Vec<f32>,
    pub start: End,
    pub end: End,
    /// Its seed for bark bumps and splinters.
    pub seed: u64,
    /// How far a broken end's longest splinters reach, in radii.
    pub splinters: f32,
    /// How spiky a broken end is: 1 for a snapped stick's needle
    /// splinters, near 0 for a stump's blunt, stepped break.
    pub spikes: f32,
    /// How much of the far end's face has rotted out, as a share of the
    /// radius: 0 for solid wood, about 0.6 for a hollow stump, whose rim
    /// stands round a pit.
    pub hollow: f32,
    /// A broken stump whose top has slumped on one side: above height
    /// `below`, the wood is pressed down toward `below` by up to `share` of
    /// its height there, most on the side facing angle `toward` round the
    /// trunk (`Tube::settle`). A share of 0 leaves it standing.
    pub collapse: Collapse,
}

/// One side of a stump's top fallen in (`Tube::collapse`).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Collapse {
    pub below: f32,
    pub share: f32,
    pub toward: f32,
}

/// Samples along each centre line.
const LINE_SAMPLES: usize = 64;

impl Tube {
    /// Where a point of this limb's mesh ends up once its top has slumped
    /// (`collapse`); unchanged for most wood.
    pub(super) fn settle(&self, p: Vec3) -> Vec3 {
        let Collapse {
            below,
            share,
            toward,
        } = self.collapse;
        if share <= 0.0 || p.y <= below {
            return p;
        }
        let angle = p.z.atan2(p.x);
        // Most on one side, fading round to none on the other, with a
        // ragged edge.
        let facing = (0.5 + 0.5 * (angle - toward).cos()).powf(1.6);
        let ragged = 1.0
            + 0.25
                * noise(
                    Vec3::new(angle.cos() * 3.0, angle.sin() * 3.0, 0.0),
                    self.seed ^ 0xC011,
                );
        let k = (share * facing * ragged).clamp(0.0, 0.92);
        Vec3::new(p.x, below + (p.y - below) * (1.0 - k), p.z)
    }

    pub(super) fn length(&self) -> f32 {
        *self.along.last().unwrap_or(&0.0)
    }

    /// Works out its lengths along and its frames again after its points
    /// were moved.
    pub(super) fn refresh_frames(&mut self) {
        let count = self.points.len();
        let mut total = 0.0;
        for k in 0..count {
            if k > 0 {
                total += (self.points[k] - self.points[k - 1]).length();
            }
            self.along[k] = total;
        }
        let side = self.across[0].0;
        let first_dir = (self.points[1] - self.points[0]).normalize_or(Vec3::X);
        let mut n = side.reject_from_normalized(first_dir).normalize_or(Vec3::Y);
        for k in 0..count {
            let dir = if k + 1 < count {
                (self.points[k + 1] - self.points[k]).normalize_or(first_dir)
            } else {
                (self.points[k] - self.points[k - 1]).normalize_or(first_dir)
            };
            n = n.reject_from_normalized(dir).normalize_or(Vec3::Y);
            self.across[k] = (n, dir.cross(n));
        }
    }

    /// The radius averaged along it.
    pub(super) fn mean_radius(&self) -> f32 {
        self.radii.iter().sum::<f32>() / self.radii.len().max(1) as f32
    }

    /// Its point, frame, radius and direction a share `t` (0 to 1) along.
    pub(super) fn at(&self, t: f32) -> (Vec3, (Vec3, Vec3), f32, Vec3) {
        let x = t.clamp(0.0, 1.0) * (self.points.len() - 1) as f32;
        let i = (x.floor() as usize).min(self.points.len() - 2);
        let f = x - i as f32;
        let p = self.points[i].lerp(self.points[i + 1], f);
        let (n0, b0) = self.across[i];
        let (n1, b1) = self.across[i + 1];
        let n = n0.lerp(n1, f).normalize_or(n0);
        let b = b0.lerp(b1, f).normalize_or(b0);
        let r = self.radii[i] + (self.radii[i + 1] - self.radii[i]) * f;
        let dir = (self.points[i + 1] - self.points[i]).normalize_or(Vec3::X);
        (p, (n, b), r, dir)
    }

    /// The bark's height off the line at share `t` along and angle `angle`
    /// round it, as a share of the radius: knobs and ridges.
    pub(super) fn bark_relief(&self, t: f32, angle: f32) -> f32 {
        let length = self.length().max(1e-4);
        let r = self.mean_radius().max(1e-4);
        let around = Vec3::new(angle.cos(), angle.sin(), 0.0) * 1.2;
        let along = t * length / (r * 6.0);
        let p = around + Vec3::new(0.0, 0.0, along);
        // Ridges and knobs, and a cross-section that isn't a circle.
        // Ridges run along the grain, wavering, a few round the limb.
        let ridge = (angle * 5.0
            + 1.5 * noise(Vec3::new(0.0, 0.0, along * 0.5), self.seed ^ 0x2D6E))
        .sin()
        .abs();
        0.07 * fbm(p, self.seed, 3) + 0.05 * noise(p * 0.35, self.seed ^ 0x0FA1) + 0.035 * ridge
    }
}

/// The limbs `recipe` makes, lying along +X on the ground (+Y up).
pub(super) fn tubes(recipe: &DebrisRecipe) -> Vec<Tube> {
    let shape = &recipe.shape;
    let mut rng = Rng::new(recipe.seed, 0x51C4_0F0C);
    if recipe.kind == Kind::Stump {
        return stump(recipe, &mut rng);
    }
    let length = recipe.size;
    let thick = shape.thickness;
    // Driftwood is worn smooth and twisted by the water.
    let bend = if recipe.environment == Environment::Riverbed {
        (shape.bend * 1.6 + 0.2).min(1.2)
    } else {
        shape.bend
    };
    let (radius, taper, start, end) = match recipe.kind {
        // Most fallen trunks snapped; some were sawn.
        Kind::Log => (
            length * (0.035 + 0.05 * thick),
            0.12,
            if rng.unit() < 0.3 {
                End::Sawn
            } else {
                End::Broken
            },
            End::Broken,
        ),
        // A fallen branch snapped off at both ends: its fine tip broke
        // away in the fall.
        Kind::Branch => (
            length * (0.012 + 0.016 * thick),
            0.7,
            End::Broken,
            End::Broken,
        ),
        _ => (
            length * (0.01 + 0.018 * thick),
            0.5,
            End::Broken,
            End::Broken,
        ),
    };
    let main = line(
        &mut rng,
        Vec3::ZERO,
        Vec3::X,
        length,
        radius,
        taper,
        bend,
        (start, end),
    );
    let mut tubes = vec![main];
    let forks = shape.forks as usize;
    for k in 0..forks {
        let parent = tubes[0].clone();
        // Spread along the limb, each in its own stretch.
        let t = (0.15 + 0.7 * (k as f32 + rng.range(0.2, 0.8)) / forks as f32).min(0.9);
        let (p, _, r, dir) = parent.at(t);
        // Lying on the ground, a branch's limbs spread sideways, not up.
        let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        let sideways = dir.cross(Vec3::Y).normalize_or(Vec3::Z) * side;
        let angle = rng.range(25.0f32, 55.0).to_radians();
        let lift = rng.range(-0.08, 0.15);
        let out = (dir * angle.cos() + sideways * angle.sin() + Vec3::Y * lift).normalize();
        let (fork_length, fork_radius, fork_end) = match recipe.kind {
            // A log's limbs are snapped-off stubs.
            Kind::Log => (
                r * rng.range(1.2, 2.6),
                r * rng.range(0.2, 0.35),
                End::Broken,
            ),
            // A stick's are short broken twigs.
            Kind::Stick => (
                length * rng.range(0.08, 0.2),
                r * rng.range(0.45, 0.6),
                End::Broken,
            ),
            _ => (
                length * rng.range(0.22, 0.5) * (1.0 - 0.5 * t),
                r * rng.range(0.55, 0.75),
                if rng.unit() < 0.35 {
                    End::Tip
                } else {
                    End::Broken
                },
            ),
        };
        // Starting just inside the parent, so no gap shows.
        let foot = p - out * r * 0.6;
        let fork = line(
            &mut rng,
            foot,
            out,
            fork_length,
            fork_radius,
            0.6,
            bend,
            (End::Hidden, fork_end),
        );
        // A branch's longer limbs carry a twig or two.
        if recipe.kind == Kind::Branch && fork_length > length * 0.25 {
            let twigs = 1 + rng.below(2);
            for _ in 0..twigs {
                let t = rng.range(0.35, 0.75);
                let (p, _, r, dir) = fork.at(t);
                let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
                let sideways = dir.cross(Vec3::Y).normalize_or(Vec3::Z) * side;
                let out = (dir * 0.7 + sideways * 0.7 + Vec3::Y * 0.05).normalize();
                let twig_length = fork_length * rng.range(0.3, 0.5);
                let twig = line(
                    &mut rng,
                    p - out * r * 0.6,
                    out,
                    twig_length,
                    r * 0.6,
                    0.6,
                    bend,
                    (End::Hidden, End::Tip),
                );
                tubes.push(twig);
            }
        }
        tubes.push(fork);
    }
    // Snapped-off twigs: short broken nubs along a stick or branch, where
    // side shoots died and broke away.
    if matches!(recipe.kind, Kind::Stick | Kind::Branch) {
        let main = tubes[0].clone();
        let stubs = 2 + rng.below(3);
        for k in 0..stubs {
            let t = 0.12 + 0.76 * (k as f32 + rng.range(0.2, 0.8)) / stubs as f32;
            let (p, _, r, dir) = main.at(t);
            let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
            let sideways = dir.cross(Vec3::Y).normalize_or(Vec3::Z) * side;
            let out = (dir * 0.55 + sideways * 0.8 + Vec3::Y * rng.range(-0.1, 0.35)).normalize();
            let stub_radius = r * rng.range(0.3, 0.5);
            let stub_length = r * 0.6 + stub_radius * rng.range(2.0, 5.0);
            let stub = line(
                &mut rng,
                p - out * r * 0.6,
                out,
                stub_length,
                stub_radius,
                0.3,
                0.0,
                (End::Hidden, End::Broken),
            );
            tubes.push(stub);
        }
    }
    tubes
}

/// A stump: a short trunk standing up from the ground, flared at its foot,
/// snapped (most) or sawn across the top, and its roots: thick where they
/// leave the trunk, diving a little and then running over the ground,
/// tapering to points.
fn stump(recipe: &DebrisRecipe, rng: &mut Rng) -> Vec<Tube> {
    let shape = &recipe.shape;
    let size = recipe.size;
    // Height: 0.8 is a standing trunk, taller than it is wide. A low stump
    // has grown over a boulder or a mound (`perch`, 0 to 1): its core is
    // short and narrower and its roots arch out and down over the mound.
    let perch = smoothstep_f(0.55, 0.2, shape.height);
    let tall = (shape.height / 0.8).clamp(0.3, 2.5);
    let radius = size * (0.14 + 0.1 * shape.thickness) * (1.0 - 0.45 * perch);
    // A perched trunk still stands clear of its roots, a hub above them.
    let height = size * rng.range(0.42, 0.58) * tall * (1.0 + 0.4 * perch);
    let mound = Mound {
        height: size * 0.34 * perch,
        radius: size * 0.42,
    };
    let top = if rng.unit() < 0.35 {
        End::Sawn
    } else {
        End::Broken
    };
    // Most old stumps have rotted out in the middle.
    let hollow = if top == End::Broken || rng.unit() < 0.4 {
        rng.range(0.55, 0.75)
    } else {
        0.0
    };
    let base = mound.height - radius * 0.2;
    // A perched trunk reaches down into its mound, so no open end shows
    // between the roots.
    let sunk = mound.height * 0.5;
    let mut trunk = line(
        rng,
        Vec3::new(0.0, base - sunk, 0.0),
        Vec3::Y,
        height + sunk,
        radius,
        0.12,
        shape.bend * 0.15,
        (End::Hidden, top),
    );
    // A stump's top broke long ago and has weathered blunt: a stepped rim
    // of low broken staves, no needle spikes, and one side of it has
    // usually broken lower or fallen in.
    trunk.splinters = 0.4;
    trunk.spikes = 0.15;
    trunk.hollow = hollow;
    if top == End::Broken {
        let band = height * rng.range(0.3, 0.45);
        trunk.collapse = Collapse {
            below: base + height - band,
            share: rng.range(0.45, 0.8),
            toward: rng.range(0.0, TAU),
        };
    }
    // The flare where it meets the roots.
    for (k, r) in trunk.radii.iter_mut().enumerate() {
        let t = k as f32 / (LINE_SAMPLES - 1) as f32;
        let flare = (1.0 - t / 0.32).max(0.0);
        *r *= 1.0 + 0.6 * (1.0 - 0.6 * perch) * flare * flare;
    }
    let mut tubes = vec![trunk];
    let roots = (shape.forks as usize).max(3);
    let turn = rng.range(0.0, TAU);
    let wander = (shape.bend * 1.5 + 0.4).min(1.4);
    for k in 0..roots {
        let angle = turn + TAU * (k as f32 + rng.range(-0.25, 0.25)) / roots as f32;
        let out = Vec3::new(angle.cos(), 0.0, angle.sin());
        // Buttresses: the roots leave the trunk well up its side.
        let foot = out * radius * 0.6 + Vec3::Y * (base + radius * rng.range(0.65, 1.0));
        // Over a mound they head out more than down, to clear it.
        let dip = rng.range(-0.75, -0.4) * (1.0 - 0.55 * perch);
        let heading = (out + Vec3::Y * dip).normalize();
        let (root_length, root_radius) = (
            size * rng.range(0.45, 0.8) * (1.0 - 0.3 * perch) + mound.radius * perch * 0.5,
            radius * rng.range(0.42, 0.58),
        );
        let mut root = line(
            rng,
            foot,
            heading,
            root_length,
            root_radius,
            0.85 + 0.08 * perch,
            wander,
            (End::Hidden, End::Tip),
        );
        // Over a mound, roots snake: an S bend to one side and back, so
        // they wind round and under each other.
        if perch > 0.0 {
            let (amount, phase) = (rng.range(0.08, 0.17) * perch, rng.range(-0.6, 0.6));
            snake(&mut root, amount, phase);
        }
        // Over the ground, not into it: a root arches down from the trunk,
        // then up over the soil (or the mound) with a gap under it before
        // it dives.
        let arch = rng.range(0.8, 1.4) + perch * rng.range(0.6, 1.2);
        lay_along_ground(
            &mut root,
            root_radius,
            0.3 * (1.0 - 0.5 * perch),
            arch,
            mound,
        );
        // A side root or two, splitting off and spreading wider, and on a
        // perched stump a web of thin tendrils off those.
        let sides = 1 + (rng.unit() < 0.5 + 0.5 * perch) as usize;
        let tendrils = (perch * 3.0).round() as usize;
        for _ in 0..sides {
            let t = rng.range(0.3, 0.6);
            let (length, share, arch) = (
                root_length * rng.range(0.35, 0.55),
                rng.range(0.55, 0.75),
                rng.range(0.4, 0.9),
            );
            let rootlet = branch_root(rng, &root, (t, length, share), wander, arch, mound);
            for _ in 0..tendrils {
                let t = rng.range(0.25, 0.75);
                let length = rootlet.length() * rng.range(0.4, 0.7);
                let (share, arch) = (rng.range(0.45, 0.6), rng.range(0.3, 0.8));
                let tendril = branch_root(rng, &rootlet, (t, length, share), wander, arch, mound);
                tubes.push(tendril);
            }
            tubes.push(rootlet);
        }
        for _ in 0..tendrils {
            let t = rng.range(0.3, 0.7);
            let length = root_length * rng.range(0.25, 0.4);
            let (share, arch) = (rng.range(0.35, 0.5), rng.range(0.3, 0.8));
            let tendril = branch_root(rng, &root, (t, length, share), wander, arch, mound);
            tubes.push(tendril);
        }
        tubes.push(root);
    }
    tubes
}

/// A mound a perched stump stands on: a smooth dome `height` tall and
/// `radius` across from the stump's foot (`height` 0 for flat ground).
#[derive(Clone, Copy, Debug)]
struct Mound {
    height: f32,
    radius: f32,
}

impl Mound {
    /// The mound's surface height at `p` (its x and z).
    fn surface(self, p: Vec3) -> f32 {
        let d = (Vec2::new(p.x, p.z).length() / self.radius.max(1e-4)).min(1.0);
        self.height * (0.5 + 0.5 * (d * std::f32::consts::PI).cos())
    }
}

/// A thinner root splitting off `parent` a share `t` along it, `length`
/// long, `share` of its radius there, spreading out to one side and laid
/// over the ground with `arch`.
fn branch_root(
    rng: &mut Rng,
    parent: &Tube,
    (t, length, share): (f32, f32, f32),
    wander: f32,
    arch: f32,
    mound: Mound,
) -> Tube {
    let (at, _, r, dir) = parent.at(t);
    let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
    let heading = (dir + Vec3::Y.cross(dir) * side * rng.range(0.7, 1.2)).normalize();
    let radius = r * share;
    let mut root = line(
        rng,
        at - heading * radius,
        heading,
        length,
        radius,
        if mound.height > 0.0 { 0.9 } else { 0.85 },
        wander,
        (End::Hidden, End::Tip),
    );
    if mound.height > 0.0 {
        let (amount, phase) = (rng.range(0.05, 0.12), rng.range(-0.6, 0.6));
        snake(&mut root, amount, phase);
    }
    lay_along_ground(&mut root, radius, 0.0, arch, mound);
    root
}

/// Winds `root` sideways in an S: out to one side and back across, by
/// `amount` of its length, starting `phase` (radians) into the bend. Its
/// start stays where it leaves its parent.
fn snake(root: &mut Tube, amount: f32, phase: f32) {
    let count = root.points.len();
    let (first, last) = (root.points[0], root.points[count - 1]);
    let flat = Vec3::new(last.x - first.x, 0.0, last.z - first.z);
    let length = root.length();
    let side = flat.normalize_or(Vec3::X).cross(Vec3::Y);
    for (k, p) in root.points.iter_mut().enumerate() {
        let t = k as f32 / (count - 1) as f32;
        let hold = smoothstep_f(0.0, 0.2, t);
        *p += side
            * (amount * length * (TAU * t + phase).sin() - (phase).sin() * amount * length)
            * hold;
    }
    root.refresh_frames();
}

/// Bends `root` (of radius `radius`) down from where it starts until it's
/// part sunk, by a share `reach` along it, then lets it snake along the
/// surface, rising and dipping a little, and arch up off the soil by
/// `arch` radii in the middle of the rest (a hollow under it), before its
/// tip goes back in. The ground is `mound`'s surface.
fn lay_along_ground(root: &mut Tube, radius: f32, reach: f32, arch: f32, mound: Mound) {
    let start_y = root.points[0].y;
    let seed = root.seed;
    let perched = (mound.height / (mound.radius * 0.8).max(1e-4)).min(1.0);
    let count = root.points.len();
    for (k, p) in root.points.iter_mut().enumerate() {
        let t = k as f32 / (count - 1) as f32;
        let down = if reach > 0.0 {
            smoothstep_f(0.0, reach, t)
        } else {
            1.0
        };
        let ripple = noise(Vec3::new(t * 4.0, 0.5, 0.5), seed ^ 0x2007) * radius * 0.35;
        let span = ((t - reach) / (0.9 - reach)).clamp(0.0, 1.0);
        let lift = (span * std::f32::consts::PI).sin().max(0.0).powf(0.8) * arch * radius;
        // Off a mound, its tip goes on down into the soil instead of
        // lying on it.
        let dive = smoothstep_f(0.82, 1.0, t) * radius * 1.4 * perched;
        let floor = mound.surface(*p) - radius * 0.3 - dive;
        p.y = start_y + (floor - start_y) * down + (ripple + lift) * down;
    }
    root.refresh_frames();
}

/// One limb from `foot` heading `heading`, wandering by `bend`.
#[allow(clippy::too_many_arguments)]
fn line(
    rng: &mut Rng,
    foot: Vec3,
    heading: Vec3,
    length: f32,
    radius: f32,
    taper: f32,
    bend: f32,
    (start, end): (End, End),
) -> Tube {
    let seed = rng.next();
    let mut points = Vec::with_capacity(LINE_SAMPLES);
    let mut along = Vec::with_capacity(LINE_SAMPLES);
    let mut radii = Vec::with_capacity(LINE_SAMPLES);
    let mut p = foot;
    let step = length / (LINE_SAMPLES - 1) as f32;
    let side = heading.cross(Vec3::Y).normalize_or(Vec3::Z);
    // Knots: a few swellings along it, more and bigger on thin wood
    // (where each old side shoot left a knob).
    let thin = smoothstep_f(0.08, 0.02, radius / length.max(1e-4));
    let knots: Vec<(f32, f32)> = (0..rng.below(3) + 1 + (thin * 3.0) as usize)
        .map(|_| (rng.range(0.1, 0.9), rng.range(0.05, 0.18 + 0.12 * thin)))
        .collect();
    // Kinks: wood grows in yearly lengths, each heading off a little from
    // the last, so a stick turns at its nodes instead of curving evenly.
    let kinks: Vec<(f32, f32, f32)> = (0..(rng.below(3) + 1) * usize::from(bend > 0.05))
        .map(|_| {
            let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
            (
                rng.range(0.15, 0.85),
                side * rng.range(0.1, 0.32) * bend.min(1.0) * (0.5 + thin),
                rng.range(-0.05, 0.05),
            )
        })
        .collect();
    let mut heading = heading;
    for k in 0..LINE_SAMPLES {
        let t = k as f32 / (LINE_SAMPLES - 1) as f32;
        points.push(p);
        along.push(step * k as f32);
        let mut r = radius * (1.0 - taper * t);
        for &(at, swell) in &knots {
            let d = (t - at) * length / (radius * 4.0).max(1e-4);
            r *= 1.0 + swell * (-d * d).exp();
        }
        radii.push(r.max(radius * 0.08));
        // The heading wanders sideways and dips a little up and down.
        let wander = Vec3::new(t * length / (radius * 30.0 + length * 0.25), 0.0, 0.0);
        let sway = noise(wander, seed) * bend * 0.9;
        let dip = noise(wander + Vec3::Y * 7.3, seed) * bend * 0.12;
        let dir = (heading + side * sway + Vec3::Y * dip).normalize();
        p += dir * step;
        let next = (k + 1) as f32 / (LINE_SAMPLES - 1) as f32;
        for &(at, turn, rise) in &kinks {
            if t < at && next >= at {
                heading = (heading + side * turn + Vec3::Y * rise).normalize();
            }
        }
    }
    // Rotation-minimizing frames (each the last turned onto the next
    // direction).
    let mut across = Vec::with_capacity(LINE_SAMPLES);
    let first_dir = (points[1] - points[0]).normalize_or(heading);
    // Straight up (a stump's trunk), "up" across it is only rounding
    // error: turning that into a direction gave a flat, spiked first ring.
    let rejected = Vec3::Y.reject_from_normalized(first_dir);
    let mut n = if rejected.length_squared() > 1e-6 {
        rejected.normalize()
    } else {
        side
    };
    for k in 0..LINE_SAMPLES {
        let dir = if k + 1 < LINE_SAMPLES {
            (points[k + 1] - points[k]).normalize_or(heading)
        } else {
            (points[k] - points[k - 1]).normalize_or(heading)
        };
        n = n.reject_from_normalized(dir).normalize_or(side);
        across.push((n, dir.cross(n)));
    }
    Tube {
        points,
        along,
        across,
        radii,
        start,
        end,
        seed,
        splinters: 1.5,
        spikes: 1.0,
        hollow: 0.0,
        collapse: Collapse::default(),
    }
}

/// Where one chart is in the texture, in texels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Chart {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Its first coordinate runs down the texture rather than across.
    pub turned: bool,
}

impl Chart {
    /// The texture place of chart point `(s, t)` (each 0 to 1), 0 to 1.
    pub(super) fn uv(&self, s: f32, t: f32, size: f32) -> [f32; 2] {
        let (x, y) = if self.turned {
            (self.x + t * self.w, self.y + s * self.h)
        } else {
            (self.x + s * self.w, self.y + t * self.h)
        };
        [x / size, y / size]
    }

    /// The chart point a texel at `(x, y)` (texels) shows, which may be
    /// beyond 0 to 1 in the gutter.
    pub(super) fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let (fx, fy) = ((x - self.x) / self.w, (y - self.y) / self.h);
        if self.turned { (fy, fx) } else { (fx, fy) }
    }
}

/// A tube's charts: its bark (`s` round it, `t` along it), in pieces
/// along it, and its two ends' faces (`s`, `t` across the face).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct TubeCharts {
    pub bark: Vec<BarkPiece>,
    pub start: Option<Chart>,
    pub end: Option<Chart>,
}

/// One stretch of a tube's bark, from `from` to `to` along it (shares, 0
/// to 1), and its chart. A long, thin limb's bark is cut into several so
/// it packs into a square texture instead of one strip across it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BarkPiece {
    pub chart: Chart,
    pub from: f32,
    pub to: f32,
}

impl TubeCharts {
    /// The bark piece a texel at `(x, y)` is in or nearest, and the chart
    /// point it shows, `t` along the whole tube.
    pub(super) fn bark_point(&self, x: f32, y: f32) -> (f32, f32) {
        let distance = |c: &Chart| {
            let dx = (c.x - x).max(x - (c.x + c.w)).max(0.0);
            let dy = (c.y - y).max(y - (c.y + c.h)).max(0.0);
            dx * dx + dy * dy
        };
        let piece = self
            .bark
            .iter()
            .min_by(|a, b| distance(&a.chart).total_cmp(&distance(&b.chart)))
            .expect("every tube has bark");
        let (s, t) = piece.chart.point(x, y);
        (s, piece.from + t * (piece.to - piece.from))
    }
}

/// The most a bark piece is long for its girth, so it packs well.
const BARK_PIECE_ASPECT: f32 = 4.0;

/// Every chart of the texture, which is `size` texels square.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Layout {
    pub size: u32,
    pub gutter: f32,
    pub tubes: Vec<TubeCharts>,
    /// The fungi's charts, in [`fungi::Part::ALL`]'s order, when it has
    /// any.
    pub fungi: Option<[Chart; 3]>,
}

/// Packs the charts in rows, at about the detail's texels per unit, as
/// small a square as holds them.
pub(super) fn layout(recipe: &DebrisRecipe, tubes: &[Tube], fungi: &[Fungus]) -> Layout {
    let face = |end: End| matches!(end, End::Broken | End::Sawn);
    // Each chart's size in units: (width, height), and which tube and part.
    let mut wanted: Vec<(usize, u8, Vec2)> = Vec::new();
    // Each bark piece's stretch along its tube, in the order wanted.
    let mut stretches: Vec<(f32, f32)> = Vec::new();
    for (k, tube) in tubes.iter().enumerate() {
        let r = tube.mean_radius();
        let girth = TAU * r;
        let pieces = ((tube.length() / (girth * BARK_PIECE_ASPECT)).ceil() as usize).clamp(1, 8);
        for j in 0..pieces {
            let (from, to) = (j as f32 / pieces as f32, (j + 1) as f32 / pieces as f32);
            wanted.push((k, 0, Vec2::new(girth, tube.length() / pieces as f32)));
            stretches.push((from, to));
        }
        if face(tube.start) {
            let r = tube.radii[0];
            wanted.push((k, 1, Vec2::splat(2.0 * r)));
        }
        if face(tube.end) {
            let r = *tube.radii.last().unwrap();
            wanted.push((k, 2, Vec2::splat(2.0 * r)));
        }
    }
    if !fungi.is_empty() {
        let side = fungi::chart_size(fungi);
        for part in 3..6 {
            wanted.push((usize::MAX, part, Vec2::splat(side)));
        }
    }
    let area: f32 = wanted.iter().map(|(_, _, s)| s.x * s.y).sum();
    let tpu = recipe.detail.texels_per_unit();
    let side = ((area.sqrt() * tpu * 1.25 / 64.0).ceil() as u32 * 64).clamp(128, 2048);
    let gutter = (side as f32 / 128.0).max(2.0);
    let mut density = tpu;
    let mut packed = None;
    for _ in 0..40 {
        if let Some(charts) = shelf(&wanted, side as f32, gutter, density) {
            packed = Some(charts);
            break;
        }
        density *= 0.9;
    }
    let packed = packed.unwrap_or_else(|| {
        shelf(&wanted, side as f32, gutter, 1.0).expect("tiny charts always fit")
    });
    let mut out: Vec<TubeCharts> = tubes
        .iter()
        .map(|_| TubeCharts {
            bark: Vec::new(),
            start: None,
            end: None,
        })
        .collect();
    let mut stretches = stretches.into_iter();
    let mut fungus_charts = [Chart {
        x: 0.0,
        y: 0.0,
        w: 1.0,
        h: 1.0,
        turned: false,
    }; 3];
    for ((tube, part, _), chart) in wanted.iter().zip(packed) {
        match part {
            0 => {
                let (from, to) = stretches.next().expect("one stretch for each piece");
                out[*tube].bark.push(BarkPiece { chart, from, to });
            }
            1 => out[*tube].start = Some(chart),
            2 => out[*tube].end = Some(chart),
            _ => fungus_charts[*part as usize - 3] = chart,
        }
    }
    Layout {
        size: side,
        gutter,
        tubes: out,
        fungi: (!fungi.is_empty()).then_some(fungus_charts),
    }
}

/// Rows of charts, tallest first, each turned to lie long side across;
/// none if they don't fit at `density` texels per unit.
fn shelf(wanted: &[(usize, u8, Vec2)], side: f32, gutter: f32, density: f32) -> Option<Vec<Chart>> {
    let mut order: Vec<usize> = (0..wanted.len()).collect();
    let dims = |i: usize| {
        let s = wanted[i].2 * density;
        // Long side across.
        if s.y > s.x {
            (s.y, s.x, true)
        } else {
            (s.x, s.y, false)
        }
    };
    order.sort_by(|&a, &b| dims(b).1.total_cmp(&dims(a).1).then(a.cmp(&b)));
    let mut charts = vec![
        Chart {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
            turned: false
        };
        wanted.len()
    ];
    let (mut x, mut y, mut row) = (0.0f32, 0.0f32, 0.0f32);
    for i in order {
        let (w, h, turned) = dims(i);
        let (cw, ch) = (w.max(4.0) + 2.0 * gutter, h.max(4.0) + 2.0 * gutter);
        if cw > side {
            return None;
        }
        if x + cw > side {
            x = 0.0;
            y += row;
            row = 0.0;
        }
        if y + ch > side {
            return None;
        }
        // A turned chart's first coordinate (round the tube) runs down,
        // its width along the tube.
        let (w_inner, h_inner) = (cw - 2.0 * gutter, ch - 2.0 * gutter);
        charts[i] = Chart {
            x: x + gutter,
            y: y + gutter,
            w: w_inner,
            h: h_inner,
            turned,
        };
        x += cw;
        row = row.max(ch);
    }
    Some(charts)
}

/// Rings along a tube and sides round it at `density` (1 coarsest).
fn rings_and_sides(tube: &Tube, density: f32) -> (usize, usize) {
    let r = tube.mean_radius().max(1e-4);
    let length = tube.length();
    let sides = ((TAU * r * 12.0 * density) + 4.0).round().clamp(4.0, 48.0) as usize;
    let rings = ((length / (r * 3.0).max(length / 64.0)) * 0.5 * density + 2.0 * density)
        .round()
        .clamp(3.0, 192.0) as usize;
    (rings, sides)
}

/// The mesh of `tubes` at `density` (1 coarsest; the full copy uses the
/// detail's), its texture places from `layout`.
pub(super) fn mesh(tubes: &[Tube], layout: &Layout, density: f32) -> DebrisMesh {
    let size = layout.size as f32;
    let mut mesh = DebrisMesh::default();
    for (tube, charts) in tubes.iter().zip(&layout.tubes) {
        let (rings, sides) = rings_and_sides(tube, density);
        let row = sides + 1;
        // Each bark piece is its own run of rings (the rings where two
        // meet are doubled, each with its own texture places), its normals
        // smoothed over its triangles; then the doubled rings share theirs.
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for piece in &charts.bark {
            let piece_rings = ((rings as f32 * (piece.to - piece.from)).round() as usize).max(1);
            let first = mesh.positions.len();
            for ring in 0..=piece_rings {
                let t = piece.from + (piece.to - piece.from) * ring as f32 / piece_rings as f32;
                let (p, (n, b), r, _) = tube.at(t);
                // A tip narrows to a point over the last few rings.
                let tip = if tube.end == End::Tip {
                    tip_shape(t)
                } else {
                    1.0
                };
                let local = ring as f32 / piece_rings as f32;
                for side in 0..=sides {
                    let s = side as f32 / sides as f32;
                    let angle = s * TAU;
                    let radial = n * angle.cos() + b * angle.sin();
                    let relief = 1.0 + tube.bark_relief(t, angle);
                    mesh.positions
                        .push(tube.settle(p + radial * r * relief * tip).to_array());
                    mesh.normals.push(radial.to_array());
                    mesh.uvs.push(piece.chart.uv(s, local, size));
                }
            }
            let first_index = first as u32;
            let row_u = row as u32;
            for ring in 0..piece_rings as u32 {
                for side in 0..sides as u32 {
                    let a = first_index + ring * row_u + side;
                    let (b, c, d) = (a + 1, a + row_u, a + row_u + 1);
                    // Counter-clockwise seen from outside: round the limb
                    // (side) crossed with along it (ring) points out.
                    mesh.indices.extend([a, b, c, b, d, c]);
                }
            }
            // Smooth normals over the bark, from its triangles (so tapers
            // and knots shade right), seams kept together.
            smooth_normals(&mut mesh, first, piece_rings + 1, row);
            runs.push((first, piece_rings));
        }
        for pair in runs.windows(2) {
            let (before, before_rings) = pair[0];
            let (after, _) = pair[1];
            for side in 0..row {
                let i = before + before_rings * row + side;
                let j = after + side;
                let shared = (Vec3::from(mesh.normals[i]) + Vec3::from(mesh.normals[j]))
                    .normalize_or(Vec3::from(mesh.normals[i]));
                mesh.normals[i] = shared.to_array();
                mesh.normals[j] = shared.to_array();
            }
        }
        for (at_start, end, chart) in [
            (true, tube.start, charts.start),
            (false, tube.end, charts.end),
        ] {
            if let Some(chart) = chart {
                end_face(&mut mesh, tube, at_start, end, &chart, sides, size);
            }
        }
    }
    mesh
}

/// How much of its radius a tip keeps a share `t` along.
pub(super) fn tip_shape(t: f32) -> f32 {
    let from = 0.85;
    if t <= from {
        1.0
    } else {
        let u = (t - from) / (1.0 - from);
        (1.0 - u * u).max(0.02)
    }
}

fn smooth_normals(mesh: &mut DebrisMesh, first: usize, rings: usize, row: usize) {
    let count = rings * row;
    let mut sums = vec![Vec3::ZERO; count];
    let p = |i: usize| Vec3::from(mesh.positions[first + i]);
    for ring in 0..rings - 1 {
        for side in 0..row - 1 {
            let a = ring * row + side;
            let (b, c, d) = (a + 1, a + row, a + row + 1);
            for [i, j, k] in [[a, b, c], [b, d, c]] {
                let n = (p(j) - p(i)).cross(p(k) - p(i));
                sums[i] += n;
                sums[j] += n;
                sums[k] += n;
            }
        }
    }
    // The seam's two copies of each corner share their normal.
    for ring in 0..rings {
        let (a, b) = (ring * row, ring * row + row - 1);
        let both = sums[a] + sums[b];
        sums[a] = both;
        sums[b] = both;
    }
    for (i, sum) in sums.into_iter().enumerate() {
        if let Some(n) = sum.try_normalize() {
            mesh.normals[first + i] = n.to_array();
        }
    }
}

/// How far a broken end's face stands out along the limb at `(rho,
/// angle)` (rho 0 in the middle to 1 at the bark), as a share of the
/// radius: jagged splinters, longest in the middle.
pub(super) fn splinter(seed: u64, rho: f32, angle: f32, spikes: f32) -> f32 {
    // A snapped end isn't a point: an uneven, stepped plateau across most
    // of the face, long splinters standing out of it anywhere (near the
    // bark too), falling away only at the rim.
    let around = Vec3::new(angle.cos() * 2.2, angle.sin() * 2.2, rho * 1.5);
    let step = (noise(around * 0.7, seed ^ 0xB2) * 2.5).round() * 0.12;
    let jag = noise(around, seed ^ 0xB0).abs() * 1.3 + noise(around * 3.5, seed ^ 0xB1) * 0.3;
    let spike = smoothstep_f(0.55, 0.9, noise(around * 2.5, seed ^ 0xB3)) * 0.8;
    // A blunt break keeps the steps (broken staves) and loses the spikes.
    let steps = step * (2.0 - spikes);
    (1.0 - rho.powi(6)) * (0.2 + steps + (jag * 0.6 + spike) * spikes).max(0.0)
}

/// Where a point of an end's face is, at `(rho, angle)` of its chart (rho 0
/// in the middle to 1 at the bark): its share of the radius out from the
/// line, and how far it stands out along it, in units. A hollow end's
/// middle is a pit: the face falls steeply inside the rim, narrowing to a
/// rotten floor.
pub(super) fn face_shape(
    tube: &Tube,
    at_start: bool,
    end: End,
    rho: f32,
    angle: f32,
) -> (f32, f32) {
    let r = tube.radii[if at_start { 0 } else { tube.radii.len() - 1 }];
    let splinters = |rho: f32| match end {
        End::Broken => {
            splinter(tube.seed ^ at_start as u64, rho, angle, tube.spikes) * r * tube.splinters
        }
        _ => 0.0,
    };
    let hollow = if at_start { 0.0 } else { tube.hollow };
    if hollow <= 0.0 || rho >= hollow {
        return (rho, splinters(rho.min(1.0)));
    }
    // 0 at the rim's inner edge to 1 in the middle of the floor.
    let w = 1.0 - rho / hollow;
    let depth = r * hollow * 1.3;
    let fall = 1.0 - (1.0 - w).powi(2);
    let rough = noise(
        Vec3::new(angle.cos() * 2.0, angle.sin() * 2.0, w * 3.0),
        tube.seed ^ 0x401,
    ) * r
        * 0.08;
    (
        hollow * (1.0 - w) * (0.75 + 0.25 * (1.0 - w)) + 0.0,
        splinters(hollow) * (1.0 - fall) - depth * fall + rough * fall,
    )
}

fn smoothstep_f(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// An end's face: rings from the bark in to the middle, flat when sawn,
/// splintered when broken.
fn end_face(
    mesh: &mut DebrisMesh,
    tube: &Tube,
    at_start: bool,
    end: End,
    chart: &Chart,
    sides: usize,
    size: f32,
) {
    let t = if at_start { 0.0 } else { 1.0 };
    let (p, (n, b), r, dir) = tube.at(t);
    let outward = if at_start { -dir } else { dir };
    // Enough rings for a broken face's splinters to stand out, and for a
    // hollow's pit.
    let hollow = !at_start && tube.hollow > 0.0;
    let rings = if hollow {
        14usize
    } else if end == End::Broken {
        8
    } else {
        4
    };
    let first = mesh.positions.len() as u32;
    for ring in 0..=rings {
        let rho = 1.0 - ring as f32 / rings as f32;
        let count = if ring == rings { 1 } else { sides + 1 };
        for side in 0..count {
            let angle = side as f32 / sides as f32 * TAU;
            let radial = n * angle.cos() + b * angle.sin();
            let relief = if ring == 0 {
                1.0 + tube.bark_relief(t, angle)
            } else {
                1.0
            };
            let (out, stand) = face_shape(tube, at_start, end, rho, angle);
            let point = tube.settle(p + radial * r * out * relief + outward * stand);
            mesh.positions.push(point.to_array());
            mesh.normals.push(outward.to_array());
            // The face's chart: its middle at the chart's, the bark at its
            // edge.
            let s = 0.5 + 0.5 * rho * angle.cos();
            let tt = 0.5 + 0.5 * rho * angle.sin();
            mesh.uvs.push(chart.uv(s, tt, size));
        }
    }
    let row = (sides + 1) as u32;
    let centre = first + rings as u32 * row;
    for ring in 0..rings as u32 {
        for side in 0..sides as u32 {
            let a = first + ring * row + side;
            let b = a + 1;
            let mut tris: Vec<[u32; 3]> = Vec::new();
            if ring + 1 == rings as u32 {
                tris.push([a, b, centre]);
            } else {
                let (c, d) = (a + row, a + row + 1);
                tris.push([a, b, c]);
                tris.push([b, d, c]);
            }
            for mut tri in tris {
                // Facing out of the end.
                let [i, j, k] = tri.map(|i| Vec3::from(mesh.positions[i as usize]));
                if (j - i).cross(k - i).dot(outward) < 0.0 {
                    tri.swap(1, 2);
                }
                mesh.indices.extend(tri);
            }
        }
    }
    // A splintered or hollow face's normals from its own triangles.
    if end == End::Broken || hollow {
        let count = mesh.positions.len() - first as usize;
        let mut sums = vec![Vec3::ZERO; count];
        let triangles = rings * sides * 2 - sides;
        let start = mesh.indices.len() - triangles * 3;
        for tri in mesh.indices[start..].chunks_exact(3) {
            let [i, j, k] = [tri[0], tri[1], tri[2]].map(|i| i as usize);
            let [a, bb, c] = [i, j, k].map(|i| Vec3::from(mesh.positions[i]));
            let face = (bb - a).cross(c - a);
            for v in [i, j, k] {
                sums[v - first as usize] += face;
            }
        }
        for (k, sum) in sums.into_iter().enumerate() {
            if let Some(normal) = sum.try_normalize() {
                mesh.normals[first as usize + k] = normal.to_array();
            }
        }
    }
}

/// What `tube` collides as: straight pieces about four radii long (at most
/// six), each two rings of eight points round the limb, closed.
pub(super) fn collision(tube: &Tube) -> Vec<DebrisMesh> {
    const SIDES: usize = 8;
    let r = tube.mean_radius().max(1e-3);
    let pieces = ((tube.length() / (r * 4.0)).ceil() as usize).clamp(1, 6);
    let ring = |t: f32| -> Vec<Vec3> {
        let (p, (n, b), radius, _) = tube.at(t);
        let radius = if tube.end == End::Tip {
            radius * tip_shape(t)
        } else {
            radius
        };
        (0..SIDES)
            .map(|k| {
                let angle = k as f32 / SIDES as f32 * TAU;
                p + (n * angle.cos() + b * angle.sin()) * radius
            })
            .collect()
    };
    (0..pieces)
        .map(|k| {
            let (t0, t1) = (k as f32 / pieces as f32, (k + 1) as f32 / pieces as f32);
            let mut mesh = DebrisMesh::default();
            for p in ring(t0).into_iter().chain(ring(t1)) {
                mesh.positions.push(tube.settle(p).to_array());
                mesh.normals.push([0.0, 1.0, 0.0]);
                mesh.uvs.push([0.0, 0.0]);
            }
            let s = SIDES as u32;
            for i in 0..s {
                let j = (i + 1) % s;
                mesh.indices.extend([i, j, s + i, j, s + j, s + i]);
            }
            for i in 1..s - 1 {
                mesh.indices.extend([0, i + 1, i, s, s + i, s + i + 1]);
            }
            mesh
        })
        .collect()
}

/// How much finer than the coarsest the full copy of `recipe`'s wood is.
pub(super) fn density(recipe: &DebrisRecipe) -> f32 {
    recipe.detail.wood_density()
}
