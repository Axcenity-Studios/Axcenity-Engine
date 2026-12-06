//! Falling leaves (climate stage 3): while a Season's `FallingLeaves` is
//! above 0, leaves drop from the crowns round the camera (the sky grid's
//! canopy cells), flutter and tumble down on the wind, and settle on the
//! ground under them, where they lie a while and fade into the litter the
//! terrain shows (lighting.wgsl's `leaf_litter`). Their colours follow how
//! far the leaves have turned (`LeafColor`).

use std::sync::{Arc, OnceLock};

use axcenity_core::{ClassName, Value, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{FlipbookFrame, Sprite, TextureSource};

use super::SkyGrid;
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
    }

    /// Lets leaves go from the crowns in `grid` round `eye` by `fall`,
    /// moves them on `wind` for `seconds`, and lays them on the ground the
    /// grid knows.
    pub(crate) fn update(
        &mut self,
        seconds: f32,
        fall: &LeafFall,
        wind: Vec3,
        eye: Vec3,
        grid: Option<&SkyGrid>,
        random: &mut Random,
    ) {
        self.clock += seconds;
        let Some(grid) = grid else {
            self.clear();
            return;
        };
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

        // Fall, swing and spin; settle on the ground.
        let clock = self.clock;
        for leaf in &mut self.leaves {
            if let Some(lying) = &mut leaf.lying {
                *lying += seconds;
                continue;
            }
            let swing = (clock * leaf.swing + leaf.phase).sin();
            let across = Vec3::new(leaf.phase.cos(), 0.0, leaf.phase.sin()) * swing * SWING;
            let velocity = Vec3::new(wind.x, 0.0, wind.z) * CATCHES_WIND + across
                - Vec3::Y * leaf.sink * (0.8 + 0.4 * swing.abs());
            leaf.position += velocity * seconds;
            leaf.spin += leaf.spin_rate * seconds;
            if let Some(ground) = grid.ground_at(leaf.position.x, leaf.position.z)
                && leaf.position.y <= ground + 0.03
            {
                leaf.position.y = ground + 0.03;
                leaf.lying = Some(0.0);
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
            leaves.update(0.1, &fall, Vec3::ZERO, eye, Some(&grid), &mut random);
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
                Vec3::new(-6.0, 0.0, 0.0),
                eye,
                Some(&grid),
                &mut random,
            );
        }
        assert!(blown.leaves.iter().any(|leaf| leaf.position.x < -1.0));

        // When none fall, those lying fade and are gone.
        let still = LeafFall::default();
        for _ in 0..250 {
            leaves.update(0.1, &still, Vec3::ZERO, eye, Some(&grid), &mut random);
        }
        assert!(leaves.is_empty());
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
                Vec3::ZERO,
                Vec3::Y,
                Some(&grid),
                &mut Random::default(),
            );
        }
        assert!(leaves.is_empty());
        leaves.update(
            0.1,
            &fall,
            Vec3::ZERO,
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
