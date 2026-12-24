//! Curled 3D leaves on a curb's bank of silt: each a small card folded
//! along its midrib, its tip curled up, some tipped against their
//! neighbours, so the pile's silhouette breaks up at a low angle where a
//! flat picture can't. They're cut out of one shared picture of sixteen
//! leaves ([`leaf_card_maps`], painted as the decal's own leaves are) and
//! go in the bank's mesh ([`super::bank`]), so they share its box.

use glam::{Quat, Vec2, Vec3};

use super::canvas::{Canvas, smooth};
use super::shapes::{leaf_palette, turned_leaf};
use super::{UNITS_A_METRE, WearMaps};
use crate::rng::Rng;

/// The leaves' shared picture (colour with its cut-out in alpha) and its
/// normal map, in a project: the same for every look.
pub const LEAF_CARD_COLOR: &str = "assets/decals/CurbLeafCards_color.png";
pub const LEAF_CARD_NORMAL: &str = "assets/decals/CurbLeafCards_normal.jpg";

/// Leaves a side of the picture (sixteen in all).
const ACROSS: usize = 4;

/// Metres a leaf's square of the picture covers.
const CELL: f32 = 0.14;

/// The leaves' shared picture: sixteen leaves, each in its own square,
/// stalk to the left and tip to the right.
pub fn leaf_card_maps() -> WearMaps {
    let side = CELL * ACROSS as f32;
    let mut canvas = Canvas::new(side, side, side / 512.0, 0x1eaf_ca5d);
    let mut rng = Rng::new(0x1eaf_ca5d, 1);
    let colors = leaf_palette();
    for row in 0..ACROSS {
        for column in 0..ACROSS {
            let centre = Vec2::new(column as f32 + 0.52, row as f32 + 0.5) * CELL;
            let color = colors[rng.below(colors.len())] * rng.range(0.75, 1.15);
            turned_leaf(&mut canvas, &mut rng, centre, 0.0, CELL * 0.78, color);
        }
    }
    canvas.finish()
}

/// One curled leaf on the bank, in the decal's picture (metres).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Card {
    /// Where it lies (x right, y down from the curb).
    pub at: Vec2,
    /// Metres across its square (a leaf about 0.78 of it long).
    pub size: f32,
    /// Its turn about the up axis.
    pub turn: f32,
    /// Which of the sixteen leaves.
    pub cell: usize,
    /// How far its sides rise from its midrib (below 0: it's tented).
    pub fold: f32,
    /// How far its tip curls up.
    pub tip: f32,
    /// Leaning on its neighbours: the axis (in the ground) and the angle.
    pub lean: (Vec2, f32),
    /// How much it stirs in the wind (0 to 1): 0 for most, which lie
    /// still; a loose one's tip and sides lift and shiver, its stalk
    /// stays put.
    pub loose: f32,
}

/// Where the curled leaves lie: thickest where the dirt and the bank are,
/// out to `reach` from the curb, the odd one blown out further.
pub(super) fn place(canvas: &Canvas, reach: f32, seed: u64) -> Vec<Card> {
    let mut rng = Rng::new(seed, 2);
    let w = canvas.width_m();
    let grid = canvas.grid();
    let count = 90 + rng.below(60);
    let mut cards = Vec::with_capacity(count);
    let mut tries = 0;
    while cards.len() < count && tries < count * 20 {
        tries += 1;
        let at = Vec2::new(
            rng.range(0.12, w - 0.12),
            reach * 0.95 * rng.unit().powf(1.3) + 0.01,
        );
        let dirt = grid.read(&canvas.alpha, at, 0.0);
        let bank = (grid.read(&canvas.heap, at, 0.0) / 0.03).min(1.0);
        if rng.unit() > 0.08 + 0.9 * dirt.max(bank) {
            continue;
        }
        let size = if rng.unit() < 0.15 {
            rng.range(1.0, 1.35)
        } else {
            rng.range(0.5, 1.0)
        } * CELL;
        let lean_angle = rng.range(0.0, std::f32::consts::TAU);
        cards.push(Card {
            at,
            size,
            turn: rng.range(0.0, std::f32::consts::TAU),
            cell: rng.below(ACROSS * ACROSS),
            fold: if rng.unit() < 0.2 {
                -rng.range(0.05, 0.2)
            } else {
                rng.range(0.1, 0.45)
            },
            tip: rng.range(0.0, 0.7) * rng.unit(),
            lean: (
                Vec2::new(lean_angle.cos(), lean_angle.sin()),
                rng.range(0.0, 0.4) * rng.unit(),
            ),
            loose: 0.0,
        });
    }
    // Which stir, drawn on their own so the pile looks the same as before:
    // about one in four, more of those out in the road than of those
    // tucked in against the curb, where the wind hardly reaches.
    let mut stir = Rng::new(seed, 3);
    for card in &mut cards {
        let out = (card.at.y / reach.max(1e-3)).min(1.0);
        if stir.unit() < 0.12 + 0.3 * out {
            card.loose = stir.range(0.45, 1.0);
        }
    }
    cards
}

/// Shades the ground under each leaf a little, a soft contact shadow the
/// decal paints round its foot.
pub(super) fn shade_under(canvas: &mut Canvas, cards: &[Card]) {
    for card in cards {
        let reach = card.size * 0.5;
        let (x0, y0, x1, y1) = canvas.window(card.at, Vec2::splat(reach));
        for y in y0..y1 {
            for x in x0..x1 {
                let i = y * canvas.w + x;
                let d = (canvas.at(i) - card.at).length() / reach;
                canvas.stain(i, 0.3 * smooth(1.0, 0.3, d), Vec3::splat(0.015));
            }
        }
    }
}

/// The cards as one mesh, in units, in the bank's frame (X along, Y up, Z
/// toward the curb), each lying on `ground` (metres above the ground at a
/// place in the picture), within `reach` of the curb and no higher than
/// `top` metres. `fine` folds and curls each in sixteen triangles;
/// otherwise two. Each corner carries its share of the wind's flutter
/// ([`Card::loose`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn mesh(
    cards: &[Card],
    width: f32,
    height: f32,
    reach: f32,
    top: f32,
    fine: bool,
    ground: impl Fn(Vec2) -> f32,
) -> super::bank::WearMesh {
    let mut mesh = super::bank::WearMesh::default();
    let (na, nc) = if fine { (5, 3) } else { (2, 2) };
    for card in cards {
        let s = card.size;
        // The card's own shape, before it's turned and laid down.
        let mut points = Vec::with_capacity(na * nc);
        let mut uvs = Vec::with_capacity(na * nc);
        for j in 0..nc {
            for i in 0..na {
                let a = i as f32 / (na - 1) as f32 - 0.5;
                let c = j as f32 / (nc - 1) as f32 - 0.5;
                let mut lift = card.fold * (2.0 * c).abs() * 0.35 * s
                    + card.tip * smooth(0.05, 0.5, a).powi(2) * 0.4 * s;
                if a < -0.45 {
                    lift += 0.03 * s;
                }
                if !fine {
                    // Two triangles: their corners where the fine one's are.
                    lift = card.fold.max(0.0) * 0.35 * s
                        + if a > 0.0 { card.tip * 0.4 * s } else { 0.0 };
                }
                points.push(Vec3::new(a * s, lift, c * s));
                let (row, column) = (card.cell / ACROSS, card.cell % ACROSS);
                uvs.push([
                    (column as f32 + a + 0.5) / ACROSS as f32,
                    (row as f32 + c + 0.5) / ACROSS as f32,
                ]);
            }
        }
        // Turned, leaning, then set down with its lowest point on the
        // ground (a millimetre up, so it doesn't flicker into it).
        let (axis, angle) = card.lean;
        let rotation = Quat::from_rotation_y(card.turn)
            * Quat::from_axis_angle(Vec3::new(axis.x, 0.0, axis.y), angle);
        let points: Vec<Vec3> = points.iter().map(|p| rotation * *p).collect();
        let lowest = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        let base = ground(card.at) + 0.001 - lowest;
        let first = mesh.positions.len() as u32;
        for (k, p) in points.iter().enumerate() {
            let x = (width / 2.0 - card.at.x + p.x).clamp(-width / 2.0, width / 2.0);
            let z = (height / 2.0 - card.at.y + p.z).clamp(height / 2.0 - reach, height / 2.0);
            let y = (base + p.y).min(top);
            mesh.positions.push([x, y, z].map(|m| m * UNITS_A_METRE));
            mesh.uvs.push(uvs[k]);
            // Its share of the wind's flutter: none at the stalk, most at
            // the tip, a little more out at the sides.
            let (a, c) = (
                (k % na) as f32 / (na - 1) as f32 - 0.5,
                (k / na) as f32 / (nc - 1) as f32 - 0.5,
            );
            let free = smooth(-0.4, 0.5, a) * (0.75 + 0.25 * (2.0 * c).abs());
            mesh.flutter.push(card.loose * free);
        }
        // Each corner's normal from its neighbours across the card.
        let at = |i: usize, j: usize| points[j.min(nc - 1) * na + i.min(na - 1)];
        for j in 0..nc {
            for i in 0..na {
                let along = at(i + 1, j) - at(i.saturating_sub(1), j);
                let across = at(i, j + 1) - at(i, j.saturating_sub(1));
                let mut normal = across.cross(along).normalize_or(Vec3::Y);
                if normal.y < 0.0 {
                    normal = -normal;
                }
                mesh.normals.push(normal.to_array());
            }
        }
        for j in 0..nc - 1 {
            for i in 0..na - 1 {
                let a = first + (j * na + i) as u32;
                let b = a + 1;
                let c = a + na as u32;
                let d = c + 1;
                mesh.indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }
    mesh
}
