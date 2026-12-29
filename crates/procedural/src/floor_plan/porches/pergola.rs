//! A porch's open pergola roof (`RoofShape` Pergola; building gap list
//! item 9), built as attached pergolas are: a **beam** on the posts
//! reaching [`BEAM_PAST`] past the end ones, its ends rounded off
//! underneath; a **ledger** board on the wall, **rafters** on edge from it
//! out over the beam every
//! [`RAFTER_APART`], their tails reaching [`TAILS`] past it and rounded
//! off underneath, **slats** on edge across their tops reaching past the
//! end rafters, and a curved **knee brace** under the beam on each side
//! of each post (toward its neighbours). With no posts a beam under the
//! rafters is held out from the wall by a few sturdy curved brackets on
//! solid wall: at its ends and between, never over a window or door.
//!
//! Its wood is the posts' (`PostMaterial`, `PostMaterialVariant`,
//! `PostColor`), each piece a slightly different tone. Its grain runs
//! along every piece.

use std::sync::Arc;

use axcenity_mesh_edit::profile::Body;

use super::super::openings::across_grain;
use super::*;
use crate::building::Swept;

/// A rafter: a 2x8 on edge (units; 1 unit = 0.35 m).
const RAFTER_DEEP: f32 = 0.53;
const RAFTER_THICK: f32 = 0.11;
/// The rafters' spacing at most, middle to middle (about 22 inches).
const RAFTER_APART: f32 = 1.6;
/// A slat: a 2x3 on edge, about 8 inches apart.
const SLAT_DEEP: f32 = 0.18;
const SLAT_THICK: f32 = 0.11;
const SLAT_APART: f32 = 0.6;
/// How thick the roof is, from the rafters' bottoms to the slats' tops.
pub(super) const DEPTH: f32 = RAFTER_DEEP + SLAT_DEEP;
/// How far the rafters' tails reach past the beam's front face, and the
/// slats past the end rafters.
pub(super) const TAILS: f32 = 1.1;
pub(super) const SLATS_PAST: f32 = 0.6;
/// How far the beam reaches past the end posts' outsides.
pub(super) const BEAM_PAST: f32 = 1.0;
/// The ledger on the wall: a 2x8 as deep as the rafters, which hang off
/// its face.
const LEDGER_THICK: f32 = 0.11;
/// A tail's rounding: how far back along the rafter it starts and how
/// much of its depth it takes off at the end.
const TAIL_CUT: f32 = 1.2;
const TAIL_RISE: f32 = 0.6;
/// A knee brace: how far it reaches along the beam and down the post,
/// how wide its curved band is, how far its ends run on along the beam
/// and post, and how thick it is (a 4x).
const BRACE: f32 = 2.2;
const BRACE_BAND: f32 = 0.4;
const BRACE_FOOT: f32 = 0.3;
const BRACE_THICK: f32 = 0.3;
/// The brackets on the wall holding a pergola with no posts: how wide
/// their band is, how thick (a 6x), how far down the wall they reach at
/// most, how far apart they are at most and how far in from the beam's
/// ends; how far they keep from what an opening is built of (its frame,
/// trim, sill, head and shutters: about a hand's width of clear wall);
/// and the beam they carry (a 4x8).
const BRACKET_BAND: f32 = 0.5;
const BRACKET_THICK: f32 = 0.4;
const BRACKET_DROP: f32 = 3.0;
const BRACKET_APART: f32 = 9.0;
const BRACKET_IN: f32 = 0.8;
const BRACKET_CLEAR: f32 = 0.3;
const WALL_BEAM: (f32, f32) = (0.53, 0.3);
/// The repeat of a material's texture, in units.
const TILE: f32 = 8.0;
/// How many tones the pieces take turns in.
const TONES: u32 = 5;

/// Adds `porch`'s pergola at `at` on `plan` to `out`, its posts (`w`
/// wide) at `posts` along it (none: brackets on the wall hold it).
pub(super) fn blocks(
    out: &mut Vec<Block>,
    (plan, layout): (&Plan, &Layout),
    at: &Placed,
    porch: &Porch,
    (w, posts): (f32, &[f32]),
) {
    let (l, d) = (at.length, at.depth);
    let lift = |u: f32, v: f32, y: f32| {
        let p = at.at(u, v);
        Vec3::new(p.x, y, p.y)
    };
    let along = Vec3::new(at.along.x, 0.0, at.along.y);
    let out_from = Vec3::new(at.out.x, 0.0, at.out.y);
    let grain = porch.post_material == Material::Wood || porch.post_variant.is_some();
    let tone = |k: u32| super::super::fences::shade(porch.post_color, k, grain);
    let board = |k: u32| {
        across_grain(
            &part(porch.post_material, tone(k), 0.0).with_variant(porch.post_variant.as_deref()),
        )
    };
    let solid = |body: Body, k: u32| {
        Arc::new(Swept {
            body,
            path: vec![Vec3::ZERO, Vec3::X],
            closed: false,
            material: porch.post_material,
            color: tone(k),
            variant: porch.post_variant.clone(),
            transparency: 0.0,
            wire: None,
            dull: false,
        })
    };
    // From the beam's end to its other end (the porch's ends without
    // posts).
    let (u0, u1) = (SLATS_PAST - at.side, l + at.side - SLATS_PAST);
    let slat_top = at.roof_top(0.0);
    let rafter_top = slat_top - SLAT_DEEP;
    let rafter_bottom = rafter_top - RAFTER_DEEP;

    // The ledger on the wall's face, the rafters' tops flush with its top.
    out.extend(railings::beam(
        "Ledger",
        lift(u0, LEDGER_THICK / 2.0, rafter_top - RAFTER_DEEP / 2.0),
        lift(u1, LEDGER_THICK / 2.0, rafter_top - RAFTER_DEEP / 2.0),
        (LEDGER_THICK, RAFTER_DEEP),
        &board(0),
    ));

    // The rafters, from the ledger's face out past the beam, the end
    // ones flush with the beam's ends.
    let run = d + TAILS - LEDGER_THICK;
    let rafter = |k| solid(tailed(run, (RAFTER_DEEP, RAFTER_THICK), TAIL_CUT, false), k);
    let rafters: Vec<Arc<Swept>> = (0..TONES).map(rafter).collect();
    let span = (u1 - u0 - RAFTER_THICK).max(0.0);
    let count = (span / RAFTER_APART).ceil().max(1.0) as usize;
    let spots: Vec<f32> = (0..=count)
        .map(|k| u0 + RAFTER_THICK / 2.0 + span * k as f32 / count as f32)
        .collect();
    let lying = Quat::from_mat3(&glam::Mat3::from_cols(
        out_from,
        Vec3::Y,
        out_from.cross(Vec3::Y),
    ));
    for (k, &u) in spots.iter().enumerate() {
        let swept = &rafters[k % rafters.len()];
        out.push(Block {
            name: "Rafter",
            center: lift(
                u,
                LEDGER_THICK + run / 2.0,
                rafter_bottom + RAFTER_DEEP / 2.0,
            ),
            rotation: lying,
            size: size_of(&swept.body),
            look: Look::Swept(swept.clone()),
        });
    }

    // The slats across the rafters' tops, from near the wall out over
    // the tails.
    let (first, last) = (0.4, d + TAILS - 0.3);
    let slats = (((last - first) / SLAT_APART).round() as usize).max(1);
    for k in 0..=slats {
        let v = first + (last - first) * k as f32 / slats as f32;
        let y = slat_top - SLAT_DEEP / 2.0;
        out.extend(railings::beam(
            "Slat",
            lift(u0 - SLATS_PAST, v, y),
            lift(u1 + SLATS_PAST, v, y),
            (SLAT_THICK, SLAT_DEEP),
            &board(k as u32 + 1),
        ));
    }

    if posts.is_empty() {
        // A beam under the rafters a little over halfway out, on curved
        // brackets from the wall (on solid wall only).
        let (deep, wide) = WALL_BEAM;
        let reach_out = (d * 0.6).clamp(2.0, 5.0).min(d);
        let beam_bottom = rafter_bottom - deep;
        let beam = solid(tailed(u1 - u0, (deep, wide), 0.6, true), 4);
        let along_beam =
            Quat::from_mat3(&glam::Mat3::from_cols(along, Vec3::Y, along.cross(Vec3::Y)));
        out.push(Block {
            name: "Beam",
            center: lift(
                (u0 + u1) / 2.0,
                reach_out - wide / 2.0,
                beam_bottom + deep / 2.0,
            ),
            rotation: along_beam,
            size: size_of(&beam.body),
            look: Look::Swept(beam),
        });
        let reach = (reach_out - BRACE_FOOT).max(BRACKET_BAND + 0.2);
        let drop = reach.min(BRACKET_DROP);
        let swept = solid(brace(reach, drop, (BRACKET_BAND, BRACKET_THICK)), 2);
        let keep_out = openings_along(plan, layout, at);
        for u in bracket_spots((u0 + BRACKET_IN, u1 - BRACKET_IN), &keep_out) {
            out.push(braced(
                &swept,
                lift(u, 0.0, beam_bottom),
                out_from,
                (reach, drop),
            ));
        }
        return;
    }
    // The beam on the posts, past the end ones, both its ends rounded.
    let beam_top = at.beam_top(w);
    let beam_bottom = beam_top - BEAM;
    let v = d - w / 2.0;
    let beam = solid(tailed(u1 - u0, (BEAM, w), BEAM_PAST * 0.8, true), 4);
    let along_beam = Quat::from_mat3(&glam::Mat3::from_cols(along, Vec3::Y, along.cross(Vec3::Y)));
    out.push(Block {
        name: "Beam",
        center: lift((u0 + u1) / 2.0, v, beam_top - BEAM / 2.0),
        rotation: along_beam,
        size: size_of(&beam.body),
        look: Look::Swept(beam),
    });
    // A knee brace each side of each post (only inward at the ends),
    // under the beam's middle line.
    let tallest = (beam_bottom - posts_foot(porch)) / 3.0;
    let gap = posts
        .windows(2)
        .map(|p| p[1] - p[0] - w)
        .fold(f32::MAX, f32::min);
    let reach = BRACE.min(tallest).min(gap / 3.0);
    if reach < BRACE_BAND + 0.2 {
        return;
    }
    let swept = solid(brace(reach, reach, (BRACE_BAND, BRACE_THICK)), 3);
    for (i, &u) in posts.iter().enumerate() {
        for (toward, face) in [(along, u + w / 2.0), (-along, u - w / 2.0)] {
            let inward = if toward == along {
                i + 1 < posts.len()
            } else {
                i > 0
            };
            if inward {
                out.push(braced(
                    &swept,
                    lift(face, v, beam_bottom),
                    toward,
                    (reach, reach),
                ));
            }
        }
    }
}

/// Where a porch's posts stand, about: a raised deck's top (the floor) or
/// the ground under a patio.
fn posts_foot(porch: &Porch) -> f32 {
    if porch.deck && porch.raised {
        0.0
    } else {
        -0.3
    }
}

/// The stretches along `at` (from and to) that a bracket's middle keeps
/// out of: where the wall it runs along has a window or door, from the
/// outside of everything it's built of (frame, trim, sill, head,
/// shutters), [`BRACKET_CLEAR`] and half a bracket past it.
fn openings_along(plan: &Plan, layout: &Layout, at: &Placed) -> Vec<(f32, f32)> {
    let Some(index) = at.wall else {
        return Vec::new();
    };
    let id = plan.walls[index].id;
    let along = Vec3::new(at.along.x, 0.0, at.along.y);
    let reach = BRACKET_CLEAR + BRACKET_THICK / 2.0;
    plan.openings
        .iter()
        .filter(|opening| opening.wall == Some(id))
        .filter_map(|opening| {
            let blocks = super::super::openings::opening_blocks(plan, layout, opening);
            blocks
                .iter()
                .map(|block| {
                    let middle = at.local(Vec2::new(block.center.x, block.center.z)).0;
                    let half: f32 = [Vec3::X, Vec3::Y, Vec3::Z]
                        .into_iter()
                        .zip(block.size.to_array())
                        .map(|(axis, size)| (block.rotation * axis).dot(along).abs() * size / 2.0)
                        .sum();
                    (middle - half, middle + half)
                })
                .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))
                .map(|(a, b)| (a - reach, b + reach))
        })
        .collect()
}

/// Where along `(from, to)` brackets go: at both ends, and between them
/// at most [`BRACKET_APART`] apart, each moved to the nearest spot clear
/// of `keep_out`; none where no spot is clear.
fn bracket_spots((from, to): (f32, f32), keep_out: &[(f32, f32)]) -> Vec<f32> {
    if to <= from {
        return Vec::new();
    }
    let clear = |u: f32| {
        (from - 1e-4..=to + 1e-4).contains(&u) && !keep_out.iter().any(|&(a, b)| u > a && u < b)
    };
    // The nearest clear spot to `u`: itself, else just past an end of the
    // stretch it's in.
    let nearest = |u: f32| -> Option<f32> {
        if clear(u) {
            return Some(u);
        }
        let mut found: Option<f32> = None;
        for &(a, b) in keep_out {
            for spot in [a, b] {
                if clear(spot) && found.is_none_or(|f| (spot - u).abs() < (f - u).abs()) {
                    found = Some(spot);
                }
            }
        }
        found
    };
    let bays = ((to - from) / BRACKET_APART).ceil().max(1.0) as usize;
    let mut spots: Vec<f32> = (0..=bays)
        .filter_map(|k| nearest(from + (to - from) * k as f32 / bays as f32))
        .collect();
    spots.sort_by(f32::total_cmp);
    spots.dedup_by(|a, b| (*a - *b).abs() < 2.0);
    spots
}

/// A brace block from `swept` ([`brace`], reaching `reach` along and
/// `drop` down), its corner at `corner` (the post's face under the beam,
/// or the wall under a beam), reaching out `toward`.
fn braced(swept: &Arc<Swept>, corner: Vec3, toward: Vec3, (reach, drop): (f32, f32)) -> Block {
    let rotation = Quat::from_mat3(&glam::Mat3::from_cols(
        toward,
        Vec3::Y,
        toward.cross(Vec3::Y),
    ));
    // The middle of the brace's box, from its corner.
    let down = (reach + BRACE_FOOT) * drop / reach;
    let middle = Vec3::new((reach + BRACE_FOOT) / 2.0, -down / 2.0, 0.0);
    Block {
        name: "KneeBrace",
        center: corner + rotation * middle,
        rotation,
        size: size_of(&swept.body),
        look: Look::Swept(swept.clone()),
    }
}

/// A board `run` long along X, `deep` on edge up Y and `thick`, its far
/// end's underside rounded off over `cut` up to the end (its near end's
/// too when `both`; else square, as a rafter's at the ledger).
fn tailed(run: f32, (deep, thick): (f32, f32), cut: f32, both: bool) -> Body {
    let cut = cut.min(run / if both { 3.0 } else { 2.0 });
    const STEPS: usize = 10;
    // A quarter ellipse: level where it starts, upright at the end.
    let bottom = |s: f32| deep * TAIL_RISE * (1.0 - (1.0 - s * s).max(0.0).sqrt());
    let mut columns = Vec::new();
    if both {
        for k in (1..=STEPS).rev() {
            let s = k as f32 / STEPS as f32;
            columns.push((cut * (1.0 - s), bottom(s), deep));
        }
    }
    columns.push((if both { cut } else { 0.0 }, 0.0, deep));
    for k in 0..=STEPS {
        let s = k as f32 / STEPS as f32;
        columns.push((run - cut + cut * s, bottom(s), deep));
    }
    columns_body(&columns, thick)
}

/// A curved knee brace reaching `reach` along X and `drop` down -Y from
/// its corner (the origin): a band `band` wide on a quarter circle (an
/// ellipse where `drop` is less) from down the post to along the beam,
/// its ends running on along each for [`BRACE_FOOT`]; `thick` through.
fn brace(reach: f32, drop: f32, (band, thick): (f32, f32)) -> Body {
    let (r, foot) = (reach, BRACE_FOOT);
    // Round the circles' middle at (r, -r): the outer one meets the post
    // at (0, -r) and the beam at (r, 0).
    let over = |x: f32| -r + (r * r - (x - r).powi(2)).max(0.0).sqrt();
    let inner = r - band;
    let under = |x: f32| {
        if x < band {
            -r - foot
        } else {
            -r + (inner * inner - (x - r).powi(2)).max(0.0).sqrt()
        }
    };
    // Spots along it: dense where the circles turn fast.
    const STEPS: usize = 12;
    let mut xs: Vec<f32> = Vec::new();
    for k in 0..=STEPS {
        let angle = std::f32::consts::FRAC_PI_2 * k as f32 / STEPS as f32;
        xs.push(r - r * angle.cos());
        xs.push(r - inner * angle.cos());
    }
    xs.extend([0.0, band, r + foot]);
    xs.retain(|&x| (0.0..=r + foot).contains(&x));
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    let mut columns = Vec::new();
    for &x in &xs {
        if x > r {
            columns.push((x, -band, 0.0));
        } else if (x - band).abs() < 1e-4 {
            // The foot's top end, then the band's underside on from it.
            columns.push((x, -r - foot, over(x)));
            columns.push((x, under(x + 1e-3), over(x)));
        } else {
            columns.push((x, under(x), over(x)));
        }
    }
    let squash = drop / reach;
    for (_, low, high) in &mut columns {
        *low *= squash;
        *high *= squash;
    }
    columns_body(&columns, thick)
}

/// A solid made of `columns` (each along X: how far, its bottom and its
/// top, upright), `thick` through along Z round its middle, its box's
/// middle at the origin. Two columns at one spot make an upright step.
/// Its grain runs along X.
fn columns_body(columns: &[(f32, f32, f32)], thick: f32) -> Body {
    let mut body = Body::default();
    let h = thick / 2.0;
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let side = |v: Vec3| Vec2::new(v.y, v.x);
    let flat = |v: Vec3| Vec2::new(v.z, v.x);
    let end = |v: Vec3| Vec2::new(v.z, v.y);
    for pair in columns.windows(2) {
        let ((ax, al, ah), (bx, bl, bh)) = (pair[0], pair[1]);
        let wide = bx - ax > 1e-6;
        if wide {
            quad(
                &mut body,
                [p(ax, al, h), p(bx, bl, h), p(bx, bh, h), p(ax, ah, h)],
                side,
            );
            quad(
                &mut body,
                [p(ax, al, -h), p(ax, ah, -h), p(bx, bh, -h), p(bx, bl, -h)],
                side,
            );
        }
        if wide || (bh - ah).abs() > 1e-6 {
            quad(
                &mut body,
                [p(ax, ah, h), p(bx, bh, h), p(bx, bh, -h), p(ax, ah, -h)],
                flat,
            );
        }
        if wide || (bl - al).abs() > 1e-6 {
            quad(
                &mut body,
                [p(ax, al, h), p(ax, al, -h), p(bx, bl, -h), p(bx, bl, h)],
                flat,
            );
        }
        if wide {
            body.pieces.push(
                [(ax, al), (ax, ah), (bx, bl), (bx, bh)]
                    .into_iter()
                    .flat_map(|(x, y)| [[x, y, h], [x, y, -h]])
                    .collect(),
            );
        }
    }
    if let (Some(&(ax, al, ah)), Some(&(bx, bl, bh))) = (columns.first(), columns.last()) {
        if ah - al > 1e-6 {
            quad(
                &mut body,
                [p(ax, al, -h), p(ax, al, h), p(ax, ah, h), p(ax, ah, -h)],
                end,
            );
        }
        if bh - bl > 1e-6 {
            quad(
                &mut body,
                [p(bx, bl, h), p(bx, bl, -h), p(bx, bh, -h), p(bx, bh, h)],
                end,
            );
        }
    }
    centred(body)
}

/// Adds the flat quad `corners` (anticlockwise seen from outside) to
/// `body`, its texture laid by `uv`.
fn quad(body: &mut Body, [a, b, c, d]: [Vec3; 4], uv: impl Fn(Vec3) -> Vec2) {
    let normal = (b - a)
        .cross(c - a)
        .try_normalize()
        .or_else(|| (c - a).cross(d - a).try_normalize());
    let Some(normal) = normal else {
        return;
    };
    for [p, q, r] in [[a, b, c], [a, c, d]] {
        if (q - p).cross(r - p).length_squared() < 1e-12 {
            continue;
        }
        for v in [p, q, r] {
            body.indices.push(body.positions.len() as u32);
            body.positions.push(v.into());
            body.normals.push(normal.into());
            body.uvs.push((uv(v) / TILE).into());
        }
    }
}

/// The size of `body`'s box.
fn size_of(body: &Body) -> Vec3 {
    let (low, high) = bounds(body);
    (high - low).max(Vec3::splat(0.01))
}

fn bounds(body: &Body) -> (Vec3, Vec3) {
    body.positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(p.into()), high.max(p.into())),
    )
}

/// `body` moved so the middle of its box is at the origin, as a model's
/// is.
fn centred(mut body: Body) -> Body {
    let (low, high) = bounds(&body);
    let middle = (low + high) / 2.0;
    let around = |p: &mut [f32; 3]| *p = (Vec3::from(*p) - middle).into();
    body.positions.iter_mut().for_each(around);
    body.pieces.iter_mut().flatten().for_each(around);
    body
}
