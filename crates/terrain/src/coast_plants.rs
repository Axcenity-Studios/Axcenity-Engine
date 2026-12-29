//! Plants on a cliff built from rock blocks (`coast_rocks`): grass, sedge
//! and low shrubs along the edge of the soil laid over its top blocks,
//! leaning out over the lip where the soil runs to the front, and a few on
//! the ledges, where a lower block's top shows in front of the one above.
//! Ground grass keeps off a model's box, so the soil over the top blocks
//! has none of its own. The models are the caller's.

use glam::Vec3;

use crate::coast_rocks::{BARE, CoastRock, RockPlace, SOIL_OVER, hash, soil_edge};

/// A cliff plant's kind; the caller picks its model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LipKind {
    /// A small tuft of grass.
    Grass,
    /// A tall clump of sedge.
    Sedge,
    /// A low shrub.
    Shrub,
}

/// A plant on the cliff.
#[derive(Clone, Debug, PartialEq)]
pub struct LipPlant {
    pub kind: LipKind,
    /// Where it stands (world): the middle of its foot.
    pub foot: Vec3,
    /// Its turn about its up, in degrees.
    pub yaw: f32,
    /// How far it leans out toward the water, in degrees.
    pub lean: f32,
    /// Its size, as a share of its model's.
    pub scale: f32,
}

/// Units between plants along the soil's edge, before some are left out.
const LIP_STEP: f32 = 0.7;
/// The share of the spots along the soil's edge left bare.
const LIP_GAP: f32 = 0.12;
/// The share of the spots along the soil's edge with a second plant
/// behind the first: a thick fringe, not a row.
const LIP_BACK_SHARE: f32 = 0.6;
/// The share of the ledges with a plant.
const LEDGE_SHARE: f32 = 0.4;

/// A plant's kind and size from `r` (0 to 1): mostly grass, then sedge,
/// a shrub now and then.
fn kind_of(r: f32, s: f32, ledge: bool) -> (LipKind, f32) {
    if r < 0.45 {
        (LipKind::Grass, 1.8 + 1.4 * s)
    } else if r < 0.7 || ledge {
        (LipKind::Sedge, 1.0 + 0.6 * s)
    } else {
        (LipKind::Shrub, 1.8 + 1.4 * s)
    }
}

/// The plants on a cliff of `rocks` (`coast_rocks::cliff_rocks`): along
/// the soil's ragged edge over each top block (leaning further out the
/// nearer the edge runs to the front), and on some of the ledges.
/// `ground(x, z)` is the ground's height there (with the soil laid), if
/// there is ground.
pub fn lip_plants(rocks: &[CoastRock], ground: impl Fn(f32, f32) -> Option<f32>) -> Vec<LipPlant> {
    let mut plants = Vec::new();
    for rock in rocks {
        let facing = Vec3::new(rock.facing.x, 0.0, rock.facing.y);
        let across = Vec3::new(-rock.facing.y, 0.0, rock.facing.x);
        let yaw = rock.orientation().y;
        let seed = rock.middle.x * 0.731 + rock.middle.z * 1.379 + rock.middle.y * 0.113;
        let r = |salt: f32| hash(seed + salt, 9.4);
        match rock.place {
            RockPlace::Top if rock.soil != BARE => {
                let spots = (rock.size.x / LIP_STEP).floor().max(1.0) as usize;
                for i in 0..spots {
                    let ri = |salt: f32| r(salt + i as f32 * 2.3);
                    if ri(0.1) < LIP_GAP {
                        continue;
                    }
                    let t = (i as f32 + 0.2 + 0.6 * ri(0.2)) / spots as f32 - 0.5;
                    let side = rock.middle + across * (t * rock.size.x);
                    // Its front at its top, straight back from its box's
                    // (a corner cut off or a chip sets it back).
                    let Some(front) = (0..(rock.size.z * 4.0) as usize)
                        .map(|i| side + facing * (rock.size.z * 0.5 - i as f32 * 0.25))
                        .find(|p| rock.holds(Vec3::new(p.x, rock.top() - 0.3, p.z)))
                    else {
                        continue;
                    };
                    let edge = soil_edge(front.x, front.z);
                    // At the soil's edge, a little in from it: the
                    // first spot back from there that the soil covers
                    // (its edge is only as fine as the ground's grid).
                    let Some((foot, y)) = [0.15, 0.6, 1.1].into_iter().find_map(|back| {
                        let foot = front - facing * (edge + back);
                        ground(foot.x, foot.z)
                            .filter(|y| *y > rock.top() + SOIL_OVER * 0.5)
                            .map(|y| (foot, y))
                    }) else {
                        continue;
                    };
                    // Not inside a taller neighbour.
                    if rocks
                        .iter()
                        .any(|other| other.holds(foot + Vec3::Y * (y - foot.y + 0.4)))
                    {
                        continue;
                    }
                    // Out over the lip where the edge runs to the front.
                    let lip = (1.0 - edge / 1.2).clamp(0.0, 1.0);
                    let (kind, scale) = kind_of(ri(0.3), ri(0.4), false);
                    plants.push(LipPlant {
                        kind,
                        foot: Vec3::new(foot.x, y - 0.05, foot.z),
                        yaw: yaw + (ri(0.5) - 0.5) * 50.0,
                        lean: 6.0 + 14.0 * ri(0.6) + 30.0 * lip,
                        scale,
                    });
                    // And another behind it, now and then.
                    if ri(0.7) < LIP_BACK_SHARE {
                        let behind = foot - facing * (0.5 + 0.8 * ri(0.8))
                            + across * ((ri(0.9) - 0.5) * LIP_STEP);
                        if let Some(y) =
                            ground(behind.x, behind.z).filter(|y| *y > rock.top() + SOIL_OVER * 0.5)
                        {
                            let (kind, scale) = kind_of(ri(1.0), ri(1.1), false);
                            plants.push(LipPlant {
                                kind,
                                foot: Vec3::new(behind.x, y - 0.05, behind.z),
                                yaw: yaw + (ri(1.2) - 0.5) * 50.0,
                                lean: 4.0 + 12.0 * ri(1.3),
                                scale,
                            });
                        }
                    }
                }
            }
            RockPlace::Lower if r(0.7) < LEDGE_SHARE => {
                let t = r(0.8) - 0.5;
                // Its front, straight back from its box's, then a little
                // in, on its top (which may slant).
                // (Toward its middle till on it: its box runs past its
                // joints, by more than half a narrow fin's width.)
                let low = rock.top() - rock.size.y.min(3.0);
                let Some(front) = [1.0, 0.6, 0.3, 0.0].into_iter().find_map(|shrink| {
                    let side = rock.middle + across * (t * shrink * rock.size.x * 0.7);
                    (0..(rock.size.z * 4.0) as usize)
                        .map(|i| side + facing * (rock.size.z * 0.5 - i as f32 * 0.25))
                        .find(|p| rock.holds(Vec3::new(p.x, low + 0.1, p.z)))
                }) else {
                    continue;
                };
                let at = front - facing * (0.4 + 0.4 * r(0.9));
                let Some(y) = (0..60)
                    .map(|i| rock.top() - i as f32 * 0.05)
                    .find(|&y| rock.holds(Vec3::new(at.x, y, at.z)))
                else {
                    continue;
                };
                let foot = Vec3::new(at.x, y, at.z);
                // A ledge only where nothing stands over it.
                let lifted = foot + Vec3::Y * 0.4;
                if rocks.iter().any(|other| other.holds(lifted)) {
                    continue;
                }
                let (kind, scale) = kind_of(r(1.0) * 0.85, r(1.1), true);
                plants.push(LipPlant {
                    kind,
                    foot: foot - Vec3::Y * 0.05,
                    yaw: yaw + (r(1.2) - 0.5) * 50.0,
                    lean: 10.0 + 25.0 * r(1.3),
                    scale: scale * 0.8,
                });
            }
            _ => {}
        }
    }
    plants
}

#[cfg(test)]
#[path = "coast_plants_tests.rs"]
mod tests;
