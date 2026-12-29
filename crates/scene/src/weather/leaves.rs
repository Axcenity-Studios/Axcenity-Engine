//! Falling leaves (climate stage 3): while a Season's `FallingLeaves` is
//! above 0, leaves drop from the crowns round the camera (the sky grid's
//! canopy cells), flutter and tumble down on the wind, and settle on the
//! ground under them, where they lie a while and fade into the litter the
//! terrain shows (lighting.wgsl's `leaf_litter`). Their colours follow how
//! far the leaves have turned (`LeafColor`).
//!
//! Stage 4 (2026-12-06): the wind moves them on the ground too. Where it
//! blows hard enough, lying leaves slide and tumble along flat ground in
//! gusts that roll downwind, now and then hop up into it, and pile against
//! a step or a wall they can't climb; where the wind blows over the
//! litter, more are picked up from it. Behind what shelters them (a wall,
//! a house, a hedge upwind: `shelter.rs`) the wind doesn't reach them and
//! they lie still, as falling ones drop straight down there.

use std::sync::{Arc, OnceLock};

use axcenity_core::{ClassName, Value, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{FlipbookFrame, Sprite, TextureSource};

use super::SkyGrid;
use super::shelter::ShelterGrid;
use crate::particles::Random;

/// The most leaves in the air and lying at once.
const MOST_LEAVES: usize = 360;
/// Leaves let go a second at `FallingLeaves` 1 over a crown round the
/// camera.
const LEAVES_A_SECOND: f32 = 30.0;
/// How far round the camera leaves fall (units): past it they're gone.
const REACH: f32 = 26.0;
/// How fast a leaf sinks through still air, units a second, slowest and
/// fastest (a leaf sinks about a metre a second).
const SINK: (f32, f32) = (2.2, 3.6);
/// How far a leaf swings side to side as it falls (units a second), and
/// how much of the wind it takes.
const SWING: f32 = 1.4;
const CATCHES_WIND: f32 = 0.85;
/// A leaf's size across, in units, smallest and largest.
const SIZE: (f32, f32) = (0.22, 0.38);
/// Seconds a leaf lies before it fades into the litter, and the fade.
const LIES: f32 = 14.0;
const FADES: f32 = 3.0;
/// The wind (units a second, past any shelter) at which a lying leaf of
/// average grip starts to slide (about 2.5 m/s), how fast it goes for each
/// unit a second over that, and at how many times that wind it hops up.
const SLIDES_AT: f32 = 8.0;
const SLIDE: f32 = 0.35;
const HOPS_AT: f32 = 1.8;
/// How fast a hop throws a leaf up (units a second), and how quickly
/// that dies away (a second).
const HOP: f32 = 3.0;
const HOP_FADES: f32 = 4.0;
/// The highest step (units) a sliding leaf rides up; higher stops it.
const STEP: f32 = 0.4;
/// Leaves picked up off the litter a second, at `LeafLitter` 1 and twice
/// the sliding wind; at most this share of `MOST_LEAVES` lie blown at once.
const PICKED_UP: f32 = 24.0;
const MOST_PICKED: f32 = 0.5;
/// Seconds a leaf picked up off the litter takes to show.
const SHOWS: f32 = 0.6;

/// One leaf.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leaf {
    pub(crate) position: Vec3,
    /// How fast it sinks, its swing's own pace and phase.
    sink: f32,
    swing: f32,
    phase: f32,
    /// Its spin (degrees) and how fast it turns (degrees a second).
    spin: f32,
    spin_rate: f32,
    /// Its shape (the picture's column), size and colour.
    shape: u32,
    size: f32,
    color: [f32; 3],
    /// Seconds since it landed, `None` while it's in the air.
    pub(crate) lying: Option<f32>,
    /// How hard it holds to the ground (about 1): the wind it takes to
    /// slide it, as a share of [`SLIDES_AT`].
    grip: f32,
    /// How fast a hop still lifts it, units a second.
    rise: f32,
    /// Seconds since it was picked up off the litter, `None` for one that
    /// fell from a crown (shown at once).
    picked: Option<f32>,
}

/// What the Season says about falling leaves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LeafFall {
    /// How many leaves fall now, 0 to 1.
    pub(crate) falling: f32,
    /// How far the leaves have turned, 0 to 1.
    pub(crate) turned: f32,
    /// The share of them fallen, 0 to 1.
    pub(crate) fallen: f32,
    /// How thickly fallen leaves lie.
    pub(crate) litter: f32,
}

impl LeafFall {
    /// Lighting's first Season's.
    pub(crate) fn of(world: &World) -> LeafFall {
        let Some(season) = world.get(world.lighting()).and_then(|lighting| {
            lighting
                .children()
                .iter()
                .filter_map(|&id| world.get(id))
                .find(|child| child.class() == ClassName::Season)
        }) else {
            return LeafFall::default();
        };
        let number = |name| match season.property(name) {
            Some(Value::Number(value)) if value.is_finite() => value.clamp(0.0, 1.0) as f32,
            _ => 0.0,
        };
        let strength = match season.property("Strength") {
            Some(Value::Number(value)) if value.is_finite() => value.clamp(0.0, 1.0) as f32,
            _ => 1.0,
        };
        LeafFall {
            falling: number("FallingLeaves") * strength,
            turned: number("LeafColor"),
            fallen: number("LeafFall"),
            litter: number("LeafLitter") * strength,
        }
    }

    /// Whether the leaves need the sky grid: some fall or lie.
    pub(crate) fn wanted(&self) -> bool {
        self.falling > 0.0 || self.litter > 0.0
    }
}

/// The falling and lying leaves round the camera.
#[derive(Debug, Default)]
pub(crate) struct FallingLeaves {
    pub(crate) leaves: Vec<Leaf>,
    /// A share of a leaf carried over to the next update.
    debt: f32,
    /// And of a leaf picked up off the litter.
    picked_debt: f32,
    clock: f32,
}

/// The colours leaves fall in (sRGB): yellow, orange, red, and brown for
/// the old ones, and a green for the few that fall before turning.
const YELLOW: [f32; 3] = [0.82, 0.64, 0.2];
const ORANGE: [f32; 3] = [0.8, 0.43, 0.12];
const RED: [f32; 3] = [0.62, 0.19, 0.1];
const BROWN: [f32; 3] = [0.45, 0.32, 0.19];
const GREEN: [f32; 3] = [0.45, 0.55, 0.18];

impl FallingLeaves {
    pub(crate) fn is_empty(&self) -> bool {
        self.leaves.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.leaves.clear();
        self.debt = 0.0;
        self.picked_debt = 0.0;
    }

    /// Lets leaves go from the crowns in `grid` round `eye` by `fall`,
    /// moves them on the wind for `seconds` (the open wind, less what
    /// `shelter` keeps off), lays them on the ground the grid knows, slides
    /// them along it in the wind, and picks more up off the litter.
    pub(crate) fn update(
        &mut self,
        seconds: f32,
        fall: &LeafFall,
        (wind, shelter): (Vec3, Option<&ShelterGrid>),
        eye: Vec3,
        grid: Option<&SkyGrid>,
        random: &mut Random,
    ) {
        self.clock += seconds;
        let Some(grid) = grid else {
            self.clear();
            return;
        };
        let wind_at = |position: Vec3| {
            let blown = shelter.map_or(wind, |shelter| shelter.wind_at(wind, position));
            Vec3::new(blown.x, 0.0, blown.z)
        };
        self.pick_up(seconds, fall, (wind, shelter), eye, grid, random);
        // New leaves, from crowns near the camera.
        self.debt += fall.falling * LEAVES_A_SECOND * seconds;
        while self.debt >= 1.0 {
            self.debt -= 1.0;
            if self.leaves.len() >= MOST_LEAVES {
                // The longest lying makes way.
                let oldest = self
                    .leaves
                    .iter()
                    .enumerate()
                    .filter_map(|(i, leaf)| leaf.lying.map(|lying| (i, lying)))
                    .max_by(|a, b| a.1.total_cmp(&b.1));
                match oldest {
                    Some((i, _)) => {
                        self.leaves.swap_remove(i);
                    }
                    None => break,
                }
            }
            // A few tries for a cell under a crown.
            for _ in 0..4 {
                let x = eye.x + (random.next() * 2.0 - 1.0) * REACH;
                let z = eye.z + (random.next() * 2.0 - 1.0) * REACH;
                let Some((canopy, top, ground)) = grid.crown_at(x, z) else {
                    continue;
                };
                if random.next() > canopy {
                    continue;
                }
                // From somewhere in the crown's lower half.
                let low = ground + (top - ground) * 0.35;
                let y = low + (top - low) * random.next() * 0.7;
                self.leaves.push(new_leaf(Vec3::new(x, y, z), fall, random));
                break;
            }
        }

        // Fall, swing and spin; settle on the ground; slide and hop along
        // it in the wind.
        let clock = self.clock;
        for leaf in &mut self.leaves {
            if let Some(picked) = &mut leaf.picked {
                *picked += seconds;
            }
            if let Some(lying) = leaf.lying {
                let blown = wind_at(leaf.position);
                let felt = blown.length() * gust(leaf.position, wind, clock);
                let slides_at = SLIDES_AT * leaf.grip;
                if felt <= slides_at {
                    leaf.lying = Some(lying + seconds);
                    continue;
                }
                if felt > slides_at * HOPS_AT && random.next() < seconds * 1.5 {
                    // Caught by a gust: up into the wind.
                    leaf.lying = None;
                    leaf.rise = HOP * (0.5 + random.next());
                    continue;
                }
                // Sliding and tumbling along, a little off the wind's line.
                let heading = blown / blown.length().max(1e-3);
                let across = Vec3::new(-heading.z, 0.0, heading.x)
                    * (clock * leaf.swing + leaf.phase).sin()
                    * 0.3;
                let speed = (felt - slides_at) * SLIDE;
                let to = leaf.position + (heading + across) * speed * seconds;
                match grid.ground_at(to.x, to.z) {
                    // A step too high (a kerb, a wall's foot): it stays
                    // against it, as leaves pile up there.
                    Some(ground) if ground > leaf.position.y - 0.03 + STEP => {}
                    // Ground that falls away: off the edge it goes.
                    Some(ground) if ground < leaf.position.y - 0.03 - STEP => {
                        leaf.position = to;
                        leaf.lying = None;
                    }
                    Some(ground) => {
                        leaf.position = Vec3::new(to.x, ground + 0.03, to.z);
                        leaf.spin += leaf.spin_rate * 0.4 * speed.min(4.0) * seconds;
                        // A moving leaf isn't fading into the litter.
                        leaf.lying = Some(lying.min(LIES * 0.5));
                    }
                    None => leaf.position = to,
                }
                continue;
            }
            let swing = (clock * leaf.swing + leaf.phase).sin();
            let across = Vec3::new(leaf.phase.cos(), 0.0, leaf.phase.sin()) * swing * SWING;
            leaf.rise = (leaf.rise - HOP_FADES * seconds).max(0.0);
            let velocity = wind_at(leaf.position) * CATCHES_WIND + across
                - Vec3::Y * (leaf.sink * (0.8 + 0.4 * swing.abs()) - leaf.rise);
            let to = leaf.position + velocity * seconds;
            // A wall or a roof's edge ahead, higher than the leaf: it
            // doesn't blow through into the house (or snap up onto its
            // roof) but drops down along it, as leaves gather at a wall's
            // foot; only drops it can't reach over keep it out (a slope
            // or a kerb it lands on).
            let blocked = match (
                grid.ground_at(leaf.position.x, leaf.position.z),
                grid.ground_at(to.x, to.z),
            ) {
                // Not where it's already under a roof (that one is let out).
                (Some(here), Some(ahead)) => {
                    here <= leaf.position.y && ahead > to.y.max(here) + STEP
                }
                _ => false,
            };
            leaf.position = if blocked {
                Vec3::new(leaf.position.x, to.y, leaf.position.z)
            } else {
                to
            };
            leaf.spin += leaf.spin_rate * seconds;
            if let Some(ground) = grid.ground_at(leaf.position.x, leaf.position.z)
                && leaf.position.y <= ground + 0.03
            {
                leaf.position.y = ground + 0.03;
                leaf.lying = Some(0.0);
                leaf.rise = 0.0;
            }
        }
        self.leaves.retain(|leaf| {
            let away = Vec3::new(leaf.position.x - eye.x, 0.0, leaf.position.z - eye.z).length();
            away < REACH * 1.5
                && leaf.lying.is_none_or(|lying| lying < LIES + FADES)
                && grid.ground_at(leaf.position.x, leaf.position.z).is_some()
        });
    }

    /// The leaves as sprites seen from `eye` (`up_view` is how far the
    /// camera looks down on level ground, 0 level to 1 straight down).
    pub(crate) fn sprites(&self, eye: Vec3) -> Vec<Sprite> {
        let picture = leaf_picture();
        self.leaves
            .iter()
            .map(|leaf| {
                let (squash, opacity) = match leaf.lying {
                    // Lying flat: as foreshortened as the ground is from
                    // the eye.
                    Some(lying) => {
                        let to = eye - leaf.position;
                        let steep = (to.y / to.length().max(0.01)).clamp(0.0, 1.0);
                        (steep, 1.0 - ((lying - LIES) / FADES).clamp(0.0, 1.0))
                    }
                    // Tumbling: edge on and face on in turn.
                    None => ((leaf.spin * 0.7).to_radians().cos().abs(), 1.0),
                };
                // One picked up off the litter shows as it comes out of it.
                let opacity = opacity * leaf.picked.map_or(1.0, |picked| (picked / SHOWS).min(1.0));
                let row = ((1.0 - squash) * (LEAF_ROWS - 1) as f32).round() as u32;
                Sprite {
                    position: leaf.position,
                    size: leaf.size,
                    rotation_degrees: leaf.spin,
                    color: leaf.color,
                    opacity,
                    brightness: 1.0,
                    light_emission: 0.0,
                    light_influence: 1.0,
                    texture: Some(picture.clone()),
                    frame: Some(FlipbookFrame {
                        grid: LEAF_GRID,
                        frame: row.min(LEAF_ROWS - 1) * LEAF_GRID + leaf.shape,
                    }),
                }
            })
            .collect()
    }
}

fn new_leaf(position: Vec3, fall: &LeafFall, random: &mut Random) -> Leaf {
    let pick = random.next();
    // Bright while they're turning, browner as more have fallen.
    let bright = (fall.turned * (1.0 - 0.6 * fall.fallen)).clamp(0.0, 1.0);
    let color = if random.next() > fall.turned.max(0.15) {
        GREEN
    } else if random.next() < bright {
        if pick < 0.4 {
            YELLOW
        } else if pick < 0.75 {
            ORANGE
        } else {
            RED
        }
    } else {
        BROWN
    };
    // A little of each leaf's own shade.
    let shade = 0.85 + 0.3 * random.next();
    Leaf {
        position,
        sink: SINK.0 + (SINK.1 - SINK.0) * random.next(),
        swing: 1.5 + 2.0 * random.next(),
        phase: random.next() * std::f32::consts::TAU,
        spin: random.next() * 360.0,
        spin_rate: (random.next() * 2.0 - 1.0) * 220.0,
        shape: (random.next() * LEAF_GRID as f32) as u32 % LEAF_GRID,
        size: SIZE.0 + (SIZE.1 - SIZE.0) * random.next(),
        color: color.map(|c| (c * shade).min(1.0)),
        lying: None,
        grip: 0.7 + 0.6 * random.next(),
        rise: 0.0,
        picked: None,
    }
}

/// How hard the wind gusts at `position` now, about 0.4 to 1.6 times its
/// speed: bands across the wind rolling downwind with it, and a slower
/// swell, so patches of leaves go together and then lie still again.
fn gust(position: Vec3, wind: Vec3, clock: f32) -> f32 {
    let level = Vec3::new(wind.x, 0.0, wind.z);
    let speed = level.length();
    if speed < 1e-3 {
        return 1.0;
    }
    let along = position.dot(level / speed);
    let across = position.dot(Vec3::new(-level.z, 0.0, level.x) / speed);
    let band = (along * 0.18 - clock * speed * 0.18 + (across * 0.07).sin() * 2.0).sin();
    let swell = (clock * 0.23 + along * 0.02).sin();
    (1.0 + 0.45 * band + 0.15 * swell).max(0.0)
}

impl FallingLeaves {
    /// Picks leaves up off the litter (`fall.litter`) round `eye` where
    /// the wind, past any shelter, blows hard enough to slide them: they
    /// come up out of the litter lying, and the wind takes them on.
    fn pick_up(
        &mut self,
        seconds: f32,
        fall: &LeafFall,
        (wind, shelter): (Vec3, Option<&ShelterGrid>),
        eye: Vec3,
        grid: &SkyGrid,
        random: &mut Random,
    ) {
        let level = Vec3::new(wind.x, 0.0, wind.z).length();
        let windy = ((level - SLIDES_AT) / SLIDES_AT).clamp(0.0, 1.0);
        let picked = self
            .leaves
            .iter()
            .filter(|leaf| leaf.picked.is_some())
            .count();
        if fall.litter <= 0.0
            || windy <= 0.0
            || picked as f32 >= MOST_LEAVES as f32 * MOST_PICKED
            || self.leaves.len() >= MOST_LEAVES
        {
            self.picked_debt = 0.0;
            return;
        }
        self.picked_debt += fall.litter * windy * PICKED_UP * seconds;
        while self.picked_debt >= 1.0 {
            self.picked_debt -= 1.0;
            // A few tries for open ground the wind reaches, nearer the
            // camera more often.
            for _ in 0..4 {
                let out = random.next() * random.next().sqrt() * REACH;
                let turn = random.next() * std::f32::consts::TAU;
                let (x, z) = (eye.x + out * turn.cos(), eye.z + out * turn.sin());
                let Some(ground) = grid.ground_at(x, z) else {
                    continue;
                };
                let at = Vec3::new(x, ground + 0.03, z);
                if shelter.is_some_and(|shelter| shelter.at(at) > 0.5) {
                    continue;
                }
                // Litter's leaves: turned or brown, not green.
                let litter = LeafFall {
                    turned: 1.0,
                    fallen: 1.0,
                    ..*fall
                };
                let mut leaf = new_leaf(at, &litter, random);
                leaf.lying = Some(0.0);
                leaf.picked = Some(0.0);
                self.leaves.push(leaf);
                break;
            }
        }
    }
}

/// The leaf picture's grid: shapes across, and down the rows each squashed
/// further, as a flat leaf seen nearer its edge.
const LEAF_GRID: u32 = 4;
const LEAF_ROWS: u32 = 4;
/// Texels along a frame's side.
const LEAF_FRAME: u32 = 32;

/// The picture falling leaves show: four leaf shapes (broad, oval, lobed
/// and narrow), each in four rows from face on to nearly edge on, white
/// with darker veins so the sprite's colour tints it.
pub(crate) fn leaf_picture() -> Arc<dyn TextureSource> {
    static PICTURE: OnceLock<Arc<LeafPicture>> = OnceLock::new();
    PICTURE
        .get_or_init(|| {
            let side = LEAF_FRAME * LEAF_GRID;
            let mut rgba = vec![0u8; (side * side * 4) as usize];
            for row in 0..side {
                for column in 0..side {
                    let (shape, squash_row) = (column / LEAF_FRAME, row / LEAF_FRAME);
                    let squash = 1.0 - squash_row as f32 / LEAF_ROWS as f32 * 0.9;
                    // From the frame's middle, x across, y along the leaf
                    // (its tip up), stretched back by the squash.
                    let x = ((column % LEAF_FRAME) as f32 + 0.5) / LEAF_FRAME as f32 - 0.5;
                    let y = (((row % LEAF_FRAME) as f32 + 0.5) / LEAF_FRAME as f32 - 0.5) / squash;
                    let (alpha, vein) = leaf_shape(shape, x, y);
                    let shade = 1.0 - 0.35 * vein;
                    let i = ((row * side + column) * 4) as usize;
                    let value = (shade * 255.0).round() as u8;
                    rgba[i..i + 4].copy_from_slice(&[value, value, value, (alpha * 255.0) as u8]);
                }
            }
            Arc::new(LeafPicture { side, rgba })
        })
        .clone()
}

/// Whether `(x, y)` (from the middle, -0.5 to 0.5, the tip up) is inside
/// leaf `shape` (as a soft 0 to 1), and how much of a vein it is.
fn leaf_shape(shape: u32, x: f32, y: f32) -> (f32, f32) {
    // Half the leaf's width at `y` along it (-0.45 the stalk, 0.45 the tip).
    let t = ((y + 0.45) / 0.9).clamp(0.0, 1.0);
    let round = (std::f32::consts::PI * t).sin();
    let half = match shape {
        // Broad: wide, its widest below the middle.
        0 => 0.36 * round * (1.0 - 0.35 * t),
        // Oval.
        1 => 0.28 * round,
        // Lobed: wide with three bumps (a maple's or oak's outline).
        2 => 0.38 * round * (0.75 + 0.25 * (t * 3.0 * std::f32::consts::TAU).cos().abs()),
        // Narrow (a willow's).
        _ => 0.14 * round,
    };
    let inside = if (-0.45..=0.45).contains(&y) {
        ((half - x.abs()) * 40.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    // The stalk below.
    let stalk = if (-0.5..-0.4).contains(&y) && x.abs() < 0.02 {
        1.0
    } else {
        0.0
    };
    // The midrib and a few side veins.
    let midrib = (1.0 - x.abs() / 0.015).clamp(0.0, 1.0);
    let side =
        (1.0 - ((y - x.abs() * 0.8) * 9.0).fract().abs().min(1.0) / 0.12).clamp(0.0, 1.0) * 0.5;
    (inside.max(stalk), (midrib + side).min(1.0) * inside)
}

struct LeafPicture {
    side: u32,
    rgba: Vec<u8>,
}

impl TextureSource for LeafPicture {
    fn key(&self) -> u64 {
        u64::MAX - 67
    }
    fn size(&self) -> (u32, u32) {
        (self.side, self.side)
    }
    fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

impl std::fmt::Debug for LeafPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LeafPicture({})", self.side)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sky grid round the origin under one wide crown 6 to 10 units up,
    /// over ground at 0, but for its western half, which is open.
    fn grove() -> SkyGrid {
        let mut grid = SkyGrid::new([-32, -32], 2.0);
        let size = super::super::FIELD_SIZE;
        for cell in 0..size * size {
            let x = (cell % size) as f32 - 32.0;
            grid.roof_y[cell] = 0.0;
            if x >= 0.0 {
                grid.canopy[cell] = 0.8;
                grid.canopy_y[cell] = 10.0;
            }
        }
        grid
    }

    #[test]
    fn leaves_fall_from_the_crowns_and_settle_on_the_ground() {
        let grid = grove();
        let mut leaves = FallingLeaves::default();
        let mut random = Random::default();
        let fall = LeafFall {
            falling: 1.0,
            turned: 1.0,
            fallen: 0.3,
            litter: 0.5,
        };
        let eye = Vec3::new(0.0, 2.0, 0.0);
        for _ in 0..60 {
            leaves.update(
                0.1,
                &fall,
                (Vec3::ZERO, None),
                eye,
                Some(&grid),
                &mut random,
            );
        }
        assert!(leaves.leaves.len() > 50, "{}", leaves.leaves.len());
        // They let go over the crown, so they're on its side.
        assert!(leaves.leaves.iter().all(|leaf| leaf.position.x > -2.0));
        let lying: Vec<&Leaf> = leaves.leaves.iter().filter(|l| l.lying.is_some()).collect();
        assert!(!lying.is_empty(), "some have landed");
        assert!(
            lying
                .iter()
                .all(|leaf| (leaf.position.y - 0.03).abs() < 1e-4)
        );
        assert!(
            leaves
                .leaves
                .iter()
                .any(|leaf| leaf.lying.is_none() && leaf.position.y > 1.0),
            "some are still falling"
        );
        assert_eq!(leaves.sprites(eye).len(), leaves.leaves.len());

        // The wind carries them while they fall.
        let mut blown = FallingLeaves::default();
        let mut random = Random::default();
        for _ in 0..30 {
            blown.update(
                0.1,
                &fall,
                (Vec3::new(-6.0, 0.0, 0.0), None),
                eye,
                Some(&grid),
                &mut random,
            );
        }
        assert!(blown.leaves.iter().any(|leaf| leaf.position.x < -1.0));

        // When none fall, those lying fade and are gone.
        let still = LeafFall::default();
        for _ in 0..250 {
            leaves.update(
                0.1,
                &still,
                (Vec3::ZERO, None),
                eye,
                Some(&grid),
                &mut random,
            );
        }
        assert!(leaves.is_empty());
    }

    /// A leaf lying at `x` (z 0.5) on the ground at 0.
    fn lying_at(x: f32, random: &mut Random) -> Leaf {
        let mut leaf = new_leaf(Vec3::new(x, 0.03, 0.5), &LeafFall::default(), random);
        leaf.lying = Some(0.0);
        leaf.grip = 1.0;
        leaf
    }

    #[test]
    fn the_wind_slides_leaves_along_open_ground_but_not_behind_a_wall() {
        // Toward +x: the wall at x = 0 shelters what lies just past it.
        let wind = Vec3::new(30.0, 0.0, 0.0);
        let shelter = super::super::shelter::sheltered_grid(wind);
        let grid = grove();
        let mut random = Random::default();
        let mut leaves = FallingLeaves {
            leaves: vec![lying_at(-20.5, &mut random), lying_at(1.5, &mut random)],
            ..FallingLeaves::default()
        };
        let calm = LeafFall::default();
        for _ in 0..30 {
            leaves.update(
                0.1,
                &calm,
                (wind, Some(&shelter)),
                Vec3::Y,
                Some(&grid),
                &mut random,
            );
        }
        let [open, behind] = [leaves.leaves[0], leaves.leaves[1]];
        assert!(
            open.position.x > -18.0,
            "the open one is blown on: {:?}",
            open.position
        );
        assert!(
            (behind.position.x - 1.5).abs() < 1e-4 && behind.lying.is_some(),
            "the one behind the wall lies still: {:?}",
            behind.position
        );

        // In a light breeze none of them stirs.
        let mut still = FallingLeaves {
            leaves: vec![lying_at(-20.5, &mut random)],
            ..FallingLeaves::default()
        };
        for _ in 0..30 {
            still.update(
                0.1,
                &calm,
                (Vec3::X * 3.0, None),
                Vec3::Y,
                Some(&grid),
                &mut random,
            );
        }
        assert!((still.leaves[0].position.x + 20.5).abs() < 1e-4);
    }

    #[test]
    fn falling_leaves_stop_at_a_wall_and_never_come_in_under_its_roof() {
        // A house from x = 0 on, its roof 4 units up, open ground at 0
        // west of it, the wind blowing toward it (Paul's Overgrown Street
        // room, 2026-12-25: leaves hung in the air inside).
        let mut grid = grove();
        let size = super::super::FIELD_SIZE;
        for cell in 0..size * size {
            if (cell % size) as f32 - 32.0 >= 0.0 {
                grid.roof_y[cell] = 4.0;
            }
        }
        let mut random = Random::default();
        let mut leaves = FallingLeaves {
            leaves: (0..20)
                .map(|i| {
                    let at = Vec3::new(-3.0 + 0.1 * i as f32, 3.0, 0.5 + 0.2 * i as f32);
                    new_leaf(at, &LeafFall::default(), &mut random)
                })
                .collect(),
            ..FallingLeaves::default()
        };
        let calm = LeafFall::default();
        for _ in 0..100 {
            leaves.update(
                0.05,
                &calm,
                (Vec3::new(5.0, 0.0, 0.0), None),
                Vec3::Y,
                Some(&grid),
                &mut random,
            );
            assert!(
                leaves
                    .leaves
                    .iter()
                    .all(|leaf| leaf.position.x < 0.0 || leaf.position.y > 4.0),
                "none blows in through the wall"
            );
        }
        let lying: Vec<&Leaf> = leaves.leaves.iter().filter(|l| l.lying.is_some()).collect();
        assert_eq!(lying.len(), 20, "all are down");
        assert!(
            lying
                .iter()
                .all(|leaf| leaf.position.x > -1.0 && (leaf.position.y - 0.03).abs() < 1e-4),
            "they gather at the wall's foot, on the ground, not up on the roof: {:?}",
            lying.iter().map(|l| l.position).collect::<Vec<_>>()
        );
    }

    #[test]
    fn a_step_stops_a_sliding_leaf_and_the_wind_picks_up_the_litter() {
        let wind = Vec3::new(30.0, 0.0, 0.0);
        let mut grid = grove();
        let size = super::super::FIELD_SIZE;
        // A kerb a unit high from x = -15 on.
        for cell in 0..size * size {
            if (cell % size) as f32 - 32.0 >= -15.0 {
                grid.roof_y[cell] = 1.0;
            }
        }
        let mut random = Random::default();
        let mut leaves = FallingLeaves {
            leaves: vec![lying_at(-17.5, &mut random)],
            ..FallingLeaves::default()
        };
        let calm = LeafFall::default();
        // A wind that slides it in gusts but never lifts it.
        let breeze = Vec3::new(SLIDES_AT * 1.1, 0.0, 0.0);
        for _ in 0..100 {
            leaves.update(
                0.1,
                &calm,
                (breeze, None),
                Vec3::Y,
                Some(&grid),
                &mut random,
            );
        }
        let leaf = leaves.leaves[0];
        assert!(leaf.position.x > -17.0, "it slides: {:?}", leaf.position);
        assert!(
            leaf.position.x < -15.0,
            "it piles against the kerb: {:?}",
            leaf.position
        );

        // Litter on the ground, a wall upwind of half of it: the wind
        // picks leaves up only where it reaches.
        let shelter = super::super::shelter::sheltered_grid(wind);
        let litter = LeafFall {
            litter: 1.0,
            ..LeafFall::default()
        };
        let mut picked = FallingLeaves::default();
        let flat = grove();
        picked.update(
            1.0,
            &litter,
            (wind, Some(&shelter)),
            Vec3::Y,
            Some(&flat),
            &mut random,
        );
        assert!(picked.leaves.len() > 5, "{}", picked.leaves.len());
        assert!(picked.leaves.iter().all(|leaf| leaf.picked.is_some()));
        assert!(
            picked
                .leaves
                .iter()
                .all(|leaf| shelter.at(leaf.position) <= 0.5),
            "none come up out of the wind"
        );
        // And none in calm.
        let mut calm_litter = FallingLeaves::default();
        calm_litter.update(
            1.0,
            &litter,
            (Vec3::ZERO, None),
            Vec3::Y,
            Some(&flat),
            &mut random,
        );
        assert!(calm_litter.is_empty());
    }

    #[test]
    fn no_crowns_no_leaves() {
        let mut grid = grove();
        grid.canopy.iter_mut().for_each(|c| *c = 0.0);
        let mut leaves = FallingLeaves::default();
        let fall = LeafFall {
            falling: 1.0,
            ..LeafFall::default()
        };
        for _ in 0..30 {
            leaves.update(
                0.1,
                &fall,
                (Vec3::ZERO, None),
                Vec3::Y,
                Some(&grid),
                &mut Random::default(),
            );
        }
        assert!(leaves.is_empty());
        leaves.update(
            0.1,
            &fall,
            (Vec3::ZERO, None),
            Vec3::Y,
            None,
            &mut Random::default(),
        );
        assert!(leaves.is_empty());
    }

    #[test]
    fn the_picture_has_four_shapes_squashed_down_its_rows() {
        let picture = leaf_picture();
        let (side, _) = picture.size();
        assert_eq!(side, LEAF_FRAME * LEAF_GRID);
        let rgba = picture.rgba();
        // How many texels of a frame the leaf covers.
        let covered = |shape: u32, row: u32| {
            let mut count = 0;
            for y in 0..LEAF_FRAME {
                for x in 0..LEAF_FRAME {
                    let (column, line) = (shape * LEAF_FRAME + x, row * LEAF_FRAME + y);
                    if rgba[((line * side + column) * 4 + 3) as usize] > 128 {
                        count += 1;
                    }
                }
            }
            count
        };
        for shape in 0..LEAF_GRID {
            let face_on = covered(shape, 0);
            assert!(face_on > 20, "shape {shape} shows: {face_on}");
            assert!(
                covered(shape, LEAF_ROWS - 1) < face_on,
                "shape {shape} squashes"
            );
        }
        assert!(covered(3, 0) < covered(0, 0), "a narrow leaf is narrower");
    }
}
