//! A rock's drawn face, broken up: its solid (`super::solid`) split by a
//! few fracture planes at its own fixed angles (near-vertical joints and
//! slanting cracks) into blocks, each block's front set back a little
//! (fracture steps of 10 to 50 cm), now and then a corner broken off or a
//! block gone deeper, leaving a fresh recess over the one under it (a
//! ledge). Every block lies inside the rock, so the rock (its collision)
//! is never short of what's drawn: the drawn face only lies behind it.

use axcenity_terrain::coast_rocks::{CoastRock, RockPlace};
use glam::Vec3;

use super::{area, clip, hash, local_solid, newell};

/// The most blocks a rock is broken into.
const MOST_BLOCKS: usize = 56;
/// Blocks in a crushed band smaller than this (square units of front,
/// about 40 cm square) aren't split again.
const LEAST_FRONT: f32 = 2.2;
/// The narrowest slab between two long joints, in units (1 m).
const LEAST_SLAB: f32 = 2.8;
/// How many rocks are one big plain face, and how many have crushed bands
/// across them (two at most) besides the broken foot.
const PLAIN_SHARE: f32 = 0.22;
const CRUSHED_SHARE: f32 = 0.25;
/// How many cracks across are nearly level: the rest slant 8 to 30
/// degrees, and a tall slab's one break 25 to 60.
const LEVEL_SHARE: f32 = 0.1;
/// How many tall slabs are broken once across.
const SLAB_BREAK_SHARE: f32 = 0.3;
/// Half the width of a crack between two blocks, in units.
const CRACK: f32 = 0.035;
/// The most a block's front is set back near a rock's top or at its foot,
/// where the soil's edge and the cleared ground meet the rock: set further
/// back, the ground between the two would show.
const TOP_SETBACK: f32 = 0.25;
const FOOT_SETBACK: f32 = 0.35;
/// How far under its top a block counts as at the top.
const TOP_BAND: f32 = 1.6;
/// How tall a piece's front must be for its long edges to be knocked off
/// and its face bent ([`EDGE_CHIP_SHARE`], [`FACET_PIECE_SHARE`]): the
/// small pieces of a crushed band are broken enough.
const TALL_PIECE: f32 = 3.0;
/// The share of a tall piece's two long front edges knocked off.
const EDGE_CHIP_SHARE: f32 = 0.8;
/// The share of tall pieces whose face is in two planes.
const FACET_PIECE_SHARE: f32 = 0.5;

/// A face counts as its front when it faces the water this much (local
/// -Z, `coast_rocks::Plane::to_rock`).
fn is_front(face: &[Vec3]) -> bool {
    newell(face).normalize_or(Vec3::Y).z < -0.5
}

/// The area of `faces`' fronts.
fn front_area(faces: &[Vec<Vec3>]) -> f32 {
    faces.iter().filter(|f| is_front(f)).map(|f| area(f)).sum()
}

/// `faces` with the plane `normal · p = offset` taken off, or `None` when
/// little would be left.
fn cut(faces: &[Vec<Vec3>], normal: Vec3, offset: f32) -> Option<Vec<Vec<Vec3>>> {
    let cut = clip(faces, normal.normalize(), offset);
    (cut.len() >= 4).then_some(cut)
}

/// `block` split by the plane `normal · p = offset` into two with a crack
/// between, or left whole when it doesn't cross it.
fn split(block: &[Vec<Vec3>], normal: Vec3, offset: f32) -> Vec<Vec<Vec<Vec3>>> {
    match (
        cut(block, normal, offset - CRACK),
        cut(block, -normal, -offset - CRACK),
    ) {
        (Some(a), Some(b)) => vec![a, b],
        _ => vec![block.to_vec()],
    }
}

/// Every one of `blocks` split by the plane, as [`split`].
fn split_all(blocks: Vec<Vec<Vec<Vec3>>>, normal: Vec3, offset: f32) -> Vec<Vec<Vec<Vec3>>> {
    blocks
        .iter()
        .flat_map(|b| split(b, normal, offset))
        .collect()
}

/// The most of `normal · p` over `faces`' corners.
fn reach(faces: &[Vec<Vec3>], normal: Vec3) -> f32 {
    faces
        .iter()
        .flatten()
        .map(|p| normal.dot(*p))
        .fold(f32::MIN, f32::max)
}

/// `rock` broken up as above: its blocks' faces in its own frame (as
/// [`local_solid`]), less those facing straight back into the land. A
/// loose block (rubble, a scree stone) is left whole.
pub(super) fn local_blocks(rock: &CoastRock) -> Vec<Vec<Vec3>> {
    let base = local_solid(rock);
    if rock.place == RockPlace::Talus {
        // Sunk into the slope: what faces down is never seen.
        let turn = rock.rotation();
        return base
            .into_iter()
            .filter(|f| (turn * newell(f)).normalize_or(Vec3::Y).y > -0.4)
            .collect();
    }
    if rock.place == RockPlace::Rubble || base.is_empty() {
        return base;
    }
    let seed = rock.middle.x * 0.731 + rock.middle.y * 1.37 + rock.middle.z * 0.913;
    let r = |salt: f32| hash(seed * 0.37 + salt * 1.618);
    // Its own few angles: joints a little off square across the face and
    // turned a little in plan, and cracks slanting one way or the other,
    // gently or steeply.
    let joint_lean = [(r(0.1) - 0.5) * 0.12, (r(0.2) - 0.5) * 0.25];
    let joint_turn = [(r(0.3) - 0.5) * 0.2, (r(0.4) - 0.5) * 0.35];
    let top = reach(&base, Vec3::Y);
    let bottom = -reach(&base, -Vec3::Y);
    let (lo, hi) = front_box(&base);
    let span = hi - lo;
    // Its character: one big plain face now and then, mostly a few long
    // joints, here and there crushed in bands. Broken evenly all over, it
    // read as stacked planks (2026-12-29).
    let q = r(0.9);
    let (joints, bands) = if rock.place == RockPlace::Foot {
        (0, 0)
    } else if q < PLAIN_SHARE {
        (usize::from(span.x > 9.0 && r(0.91) < 0.5), 0)
    } else if q < 1.0 - CRUSHED_SHARE {
        (1 + (r(0.92) * 2.99) as usize, usize::from(r(0.93) < 0.45))
    } else {
        (
            2 + (r(0.92) * 2.99) as usize,
            1 + usize::from(r(0.93) < 0.5),
        )
    };
    // Long joints down its whole height, unevenly spaced, none closer than
    // LEAST_SLAB to another or to its sides.
    let joints = joints.min(((span.x / LEAST_SLAB) as usize).saturating_sub(1));
    let mut blocks = vec![base];
    let mut cuts_at: Vec<f32> = Vec::new();
    for n in 0..joints * 4 {
        if cuts_at.len() == joints {
            break;
        }
        let x = lo.x + LEAST_SLAB + (span.x - 2.0 * LEAST_SLAB) * r(1.0 + n as f32 * 0.37);
        if cuts_at.iter().any(|&c| (c - x).abs() < LEAST_SLAB) {
            continue;
        }
        cuts_at.push(x);
        let j = usize::from(r(1.1 + n as f32) < 0.5);
        let normal = Vec3::new(1.0, joint_lean[j], joint_turn[j]).normalize();
        let offset = normal.dot(Vec3::new(x, (lo.y + hi.y) * 0.5, hi.z));
        blocks = split_all(blocks, normal, offset);
    }
    // Crushed bands: a slanting crack over and under each, the rock
    // between broken small. The foot is one too, but where a wet band
    // under it (its own piece) is broken already.
    let mut crushed: Vec<(Vec3, f32, Vec3, f32)> = Vec::new();
    let tilted = |salt: f32| {
        let level = r(salt) < LEVEL_SHARE;
        let slant = if level {
            3.0 + 5.0 * r(salt + 0.1)
        } else {
            8.0 + 22.0 * r(salt + 0.1)
        };
        let side = if r(salt + 0.2) < 0.5 { -1.0 } else { 1.0 };
        let slant = slant.to_radians();
        Vec3::new(
            slant.sin() * side,
            slant.cos(),
            (r(salt + 0.3) - 0.5) * 0.15,
        )
        .normalize()
    };
    for b in 0..bands {
        let b = b as f32;
        let deep = (1.5 + 2.5 * r(2.0 + b)).min(span.y * 0.3);
        let mid_y = lo.y + span.y * (0.25 + 0.6 * r(2.1 + b));
        let middle = Vec3::new((lo.x + hi.x) * 0.5, mid_y, hi.z);
        let (over, under) = (tilted(2.2 + b), tilted(2.6 + b));
        crushed.push((
            over,
            over.dot(middle + Vec3::Y * deep * 0.5),
            under,
            under.dot(middle - Vec3::Y * deep * 0.5),
        ));
    }
    if rock.place == RockPlace::Foot {
        crushed.push((Vec3::Y, f32::MAX, -Vec3::Y, f32::MAX));
    } else if q >= PLAIN_SHARE {
        let deep = 1.2 + 1.6 * r(2.9);
        let under = tilted(3.0);
        let middle = Vec3::new((lo.x + hi.x) * 0.5, lo.y + deep, hi.z);
        crushed.push((under, under.dot(middle), -Vec3::Y, f32::MAX));
    }
    for &(over, over_at, under, under_at) in &crushed {
        if over_at < f32::MAX {
            blocks = split_all(blocks, over, over_at);
        }
        if under_at < f32::MAX {
            blocks = split_all(blocks, under, under_at);
        }
    }
    let in_band = |block: &[Vec<Vec3>]| {
        let (a, b) = front_box(block);
        let c = (a + b) * 0.5;
        crushed.iter().any(|&(over, over_at, under, under_at)| {
            over.dot(c) < over_at && (under_at == f32::MAX || -under.dot(c) < -under_at)
                || under_at == f32::MAX && over_at == f32::MAX
        })
    };
    // Now and then a tall slab broken once across, steeply.
    let tall: Vec<usize> = (0..blocks.len())
        .filter(|&k| {
            let (a, b) = front_box(&blocks[k]);
            let s = b - a;
            !in_band(&blocks[k]) && s.y > s.x * 3.0 && s.y > 6.0
        })
        .collect();
    for (n, k) in tall.into_iter().enumerate().rev() {
        let n = n as f32;
        if r(3.5 + n) > SLAB_BREAK_SHARE {
            continue;
        }
        let (a, b) = front_box(&blocks[k]);
        let slant = (25.0 + 35.0 * r(3.6 + n)).to_radians();
        let side = if r(3.7 + n) < 0.5 { -1.0 } else { 1.0 };
        let normal = Vec3::new(slant.sin() * side, slant.cos(), 0.0).normalize();
        let at = Vec3::new(
            (a.x + b.x) * 0.5,
            a.y + (b.y - a.y) * (0.3 + 0.4 * r(3.8 + n)),
            b.z,
        );
        if let [x, y] = split(&blocks[k], normal, normal.dot(at)).as_slice() {
            blocks[k] = x.clone();
            blocks.push(y.clone());
        }
    }
    // The bands broken small: short joints and slanting cracks, the
    // biggest piece first; one that won't split (a sliver) set aside.
    let mut kept = Vec::new();
    for i in 0..MOST_BLOCKS * 2 {
        if blocks.len() + kept.len() >= MOST_BLOCKS {
            break;
        }
        let i = i as f32;
        let r = |salt: f32| hash(seed + i * 3.7 + salt * 1.31);
        let Some((k, _)) = blocks
            .iter()
            .enumerate()
            .filter(|(_, b)| in_band(b))
            .map(|(k, b)| (k, front_area(b)))
            .filter(|&(_, a)| a > LEAST_FRONT)
            .max_by(|a, b| a.1.total_cmp(&b.1))
        else {
            break;
        };
        let (a, b) = front_box(&blocks[k]);
        let s = b - a;
        // (Mostly upright joints and cracks at 15 to 45 degrees: every
        // which way, a band read as shattered glass.)
        let normal = if s.x > s.y * 1.3 || r(0.8) < 0.55 {
            Vec3::new(1.0, (r(0.1) - 0.5) * 0.35, (r(0.2) - 0.5) * 0.3)
        } else {
            let slant = (15.0 + 30.0 * r(0.3)).to_radians();
            let side = if r(0.4) < 0.5 { -1.0 } else { 1.0 };
            Vec3::new(slant.sin() * side, slant.cos(), (r(0.5) - 0.5) * 0.2)
        }
        .normalize();
        let at = a + s * Vec3::new(0.3 + 0.4 * r(0.6), 0.3 + 0.4 * r(0.7), 0.0);
        let block = blocks.swap_remove(k);
        match split(&block, normal, normal.dot(Vec3::new(at.x, at.y, b.z))).as_slice() {
            [x, y] => blocks.extend([x.clone(), y.clone()]),
            _ => kept.push(block),
        }
    }
    blocks.extend(kept);
    let wide = front_box(&blocks.concat());
    let mut faces = Vec::new();
    for (n, mut block) in blocks.into_iter().enumerate() {
        let n = n as f32;
        let r = |salt: f32| hash(seed * 1.9 + n * 5.3 + salt * 2.17);
        let (lo, hi) = front_box(&block);
        let at_top = hi.y > top - TOP_BAND;
        let at_foot = rock.place == RockPlace::Foot || lo.y < bottom + 0.5;
        // How far its front is set back: mostly a little, now and then not
        // at all or a good deal, and here and there gone deep (a slab
        // fallen out), never where the ground meets it.
        let q = r(0.1);
        let mut back = if q < 0.3 {
            0.0
        } else if q < 0.75 {
            0.25 + 0.45 * r(0.2)
        } else if q < 0.95 {
            0.7 + 0.7 * r(0.2)
        } else {
            1.6 + 1.0 * r(0.2)
        };
        if at_top {
            back = back.min(TOP_SETBACK);
        }
        if at_foot {
            back = back.min(FOOT_SETBACK);
        }
        if back > 0.0 {
            let normal = Vec3::new((r(0.3) - 0.5) * 0.24, (r(0.4) - 0.3) * 0.2, -1.0);
            let offset = reach(&block, normal.normalize()) - back;
            if let Some(cut) = cut(&block, normal, offset) {
                block = cut;
            }
        }
        // A corner broken off where it stands at the rock's side.
        for side in [-1.0f32, 1.0] {
            let edge = if side < 0.0 {
                lo.x - wide.0.x
            } else {
                wide.1.x - hi.x
            };
            if edge < 0.4 && r(0.5 + side) < 0.45 && !at_top {
                let normal = Vec3::new(side, (r(0.6 + side) - 0.5) * 0.4, -1.0 - r(0.7 + side));
                let offset = reach(&block, normal.normalize()) - (0.4 + 0.9 * r(0.8 + side));
                if let Some(cut) = cut(&block, normal, offset) {
                    block = cut;
                }
            }
        }
        // A tall piece's long front edges knocked off here and there,
        // the cut slanting so it runs out along the edge (no two edges
        // stay parallel), and its face in two planes a few degrees apart
        // (2026-12-29: ruler-straight edges and flat faces read as
        // concrete planks nearer than 30 m).
        let (lo, hi) = front_box(&block);
        if hi.y - lo.y > TALL_PIECE {
            for side in [-1.0f32, 1.0] {
                if r(1.1 + side) < EDGE_CHIP_SHARE {
                    // Through a point on the edge a way up, inset, and
                    // tilted a little up or down: it runs out on the edge
                    // there and widens toward one end.
                    let up = if r(1.2 + side) < 0.5 { -1.0 } else { 1.0 };
                    let at = Vec3::new(
                        if side < 0.0 { lo.x } else { hi.x },
                        lo.y + (hi.y - lo.y) * (0.15 + 0.7 * r(1.5 + side)),
                        lo.z,
                    );
                    // 0.7 to 1.7 deep by the end it widens toward, a third
                    // of its width at most.
                    let run = if up > 0.0 { hi.y - at.y } else { at.y - lo.y };
                    let into = 1.0 + 0.6 * r(1.4 + side);
                    let deep = (0.7 + 1.0 * r(1.3 + side)).min((hi.x - lo.x) * 0.35);
                    let tilt = up * deep * (1.0 + into * into).sqrt() / run.max(1.0);
                    let normal = Vec3::new(side, tilt, -into).normalize();
                    let offset = normal.dot(at) - 0.05;
                    if let Some(cut) = cut(&block, normal, offset) {
                        block = cut;
                    }
                }
            }
            if r(1.6) < FACET_PIECE_SHARE && !at_foot {
                // A crease through its face's middle, half of it turned
                // back a few degrees.
                let normal =
                    Vec3::new((r(1.7) - 0.5) * 0.5, (r(1.8) - 0.5) * 0.4, -1.0).normalize();
                let at = Vec3::new((lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5, lo.z);
                if let Some(cut) = cut(&block, normal, normal.dot(at)) {
                    block = cut;
                }
            }
        }
        faces.extend(
            block
                .into_iter()
                .filter(|f| newell(f).normalize_or(Vec3::Y).z < 0.6),
        );
    }
    faces
}

/// The box (local) round `faces`' fronts' corners, or round all of them
/// when none face the water.
fn front_box(faces: &[Vec<Vec3>]) -> (Vec3, Vec3) {
    let fronts: Vec<&Vec<Vec3>> = faces.iter().filter(|f| is_front(f)).collect();
    let pick: Vec<&Vec<Vec3>> = if fronts.is_empty() {
        faces.iter().collect()
    } else {
        fronts
    };
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in pick.into_iter().flatten() {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    (lo, hi)
}
