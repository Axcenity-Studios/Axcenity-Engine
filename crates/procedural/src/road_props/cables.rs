//! A high-tension cable barrier: four 19 mm galvanized wire ropes strung
//! along steel posts 3.2 m apart, two on each side of the posts, at 530,
//! 650, 770 and 890 mm up. Each post stands in a round concrete socket,
//! with a band of white reflective sheeting near its top. At a run's ends
//! the ropes come down over 10.5 m to a concrete anchor block on the
//! ground. Sizes in millimetres; a unit is 0.35 m.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3};

use super::delineators::lathe;
use super::steel::{self, GALVANIZED_MATERIAL, MM, WEATHERED_MATERIAL};
use super::{BURY, add, piece, point_at, put, reflective, right_of};
use crate::roads::Piece;

/// The ropes: (height, which side of the posts: -1 the road's, +1 the
/// far one).
const ROPES: [(f64, f64); 4] = [(530.0, -1.0), (650.0, 1.0), (770.0, -1.0), (890.0, 1.0)];
const ROPE: f64 = 9.5;
const ROPE_SIDES: usize = 6;
/// The posts: their spacing, height, and size across (along the line, out).
const SPACING: f64 = 3200.0;
const POST_HIGH: f64 = 1000.0;
const POST: [f64; 2] = [64.0, 42.0];
/// The reflective band on each post: from and to, up from the ground.
const BAND: (f64, f64) = (860.0, 960.0);
/// The round socket each post stands in.
const SOCKET: &[(f64, f64)] = &[(150.0, -80.0), (150.0, 25.0), (0.0, 25.0)];
/// How far the ropes come down at each end, and the anchor block they
/// meet the ground in (along, across, up).
const END: f64 = 10_500.0;
const ANCHOR: [f64; 3] = [1200.0, 600.0, 100.0];
/// Units between the points a rope's sweep bends at.
const ROPE_STEP: f64 = 2.0;

const BAND_WHITE: Color3 = Color3::new(0.92, 0.92, 0.9);
const STEEL_TINT: Color3 = Color3::new(0.8, 0.81, 0.82);
const SOCKET_GREY: Color3 = Color3::new(0.62, 0.61, 0.58);

/// Units the barrier takes across.
pub(super) fn depth() -> f64 {
    (POST[1] + 4.0 * ROPE) * MM
}

/// One run of cable barrier, `from` to `to` along `open` (the whole ring
/// if `closed`), its posts' road side `face` units out on `sign`'s right,
/// the ground `foot` units over the line at an offset.
pub(super) struct Run<'a> {
    pub open: &'a [DVec3],
    pub from: f64,
    pub to: f64,
    pub closed: bool,
    pub face: f64,
    pub foot: &'a dyn Fn(f64) -> f64,
    pub sign: f64,
}

/// Lays `run` into `out`: CableBarrierRopes, CableBarrierPosts,
/// CableBarrierBands, CableBarrierSockets and CableBarrierAnchors.
pub(super) fn lay(run: &Run, out: &mut Vec<Piece>) -> Result<(), String> {
    let length = run.to - run.from;
    if length < 2.0 * END * MM {
        return Ok(());
    }
    let middle = run.face + POST[1] / 2.0 * MM;
    let ground = |along: f64, out_x: f64| {
        let (p, way) = point_at(run.open, along.clamp(run.from, run.to));
        let right = right_of(way) * run.sign;
        (p + right * out_x + DVec3::Y * (run.foot)(out_x), way, right)
    };
    // How far up its full height a rope is at `along`: 0 at an anchor.
    let rise = |along: f64| {
        if run.closed {
            return 1.0;
        }
        let t = ((along - run.from).min(run.to - along) / (END * MM)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let mut ropes = Body::default();
    let circle: Vec<DVec2> = (0..ROPE_SIDES)
        .map(|k| {
            let a = std::f64::consts::TAU * k as f64 / ROPE_SIDES as f64;
            DVec2::new(a.cos(), a.sin()) * (ROPE * MM)
        })
        .collect();
    let steps = (length / ROPE_STEP).ceil().max(2.0) as usize;
    for (high, side) in ROPES {
        let off = (POST[1] / 2.0 + ROPE) * side;
        let mut line: Vec<DVec3> = (0..=steps)
            .map(|k| {
                let along = run.from + length * k as f64 / steps as f64;
                let up = rise(along);
                let (p, _, right) = ground(along, middle);
                // Down to the anchor's top in the middle at the ends.
                let lift = ANCHOR[2] + (high - ANCHOR[2]) * up;
                p + right * (off * up * MM) + DVec3::Y * (lift * MM)
            })
            .collect();
        if run.closed {
            line.pop();
        }
        let how = Sweep {
            closed: run.closed,
            tile: 8.0,
            ..Sweep::default()
        };
        add(&mut ropes, profile::sweep(&circle, &line, &how)?);
    }
    // The posts, evened out between the anchors (where the ropes are up).
    let mut posts = Body::default();
    let mut bands = Body::default();
    let mut sockets = Body::default();
    let reach = if run.closed { 0.0 } else { END * MM * 0.45 };
    let span = length - 2.0 * reach;
    let count = (span / (SPACING * MM)).round().max(1.0) as usize;
    // A ring's last post would stand on its first.
    let posts_in = if run.closed { count } else { count + 1 };
    for k in 0..posts_in {
        let along = run.from + reach + span * k as f64 / count as f64;
        let (foot, way, _) = ground(along, middle);
        let high = POST_HIGH * (0.55 + 0.45 * rise(along));
        add(
            &mut posts,
            steel::bar(
                foot - DVec3::Y * BURY,
                foot + DVec3::Y * (high * MM),
                way,
                [POST[0] / 2.0 * MM, POST[1] / 2.0 * MM],
                [POST[0] / 2.0 * MM, POST[1] / 2.0 * MM],
                4.0 * MM,
                BURY,
            ),
        );
        if high >= BAND.1 {
            let wrap = 1.5 * MM;
            add(
                &mut bands,
                steel::bar(
                    foot + DVec3::Y * (BAND.0 * MM),
                    foot + DVec3::Y * (BAND.1 * MM),
                    way,
                    [POST[0] / 2.0 * MM + wrap, POST[1] / 2.0 * MM + wrap],
                    [POST[0] / 2.0 * MM + wrap, POST[1] / 2.0 * MM + wrap],
                    4.0 * MM,
                    0.0,
                ),
            );
        }
        add(&mut sockets, lathe(foot, SOCKET, 16));
    }
    // An anchor block at each end, the ropes coming down into its top.
    let mut anchors = Body::default();
    if !run.closed {
        for (end, inward) in [(run.from, 1.0), (run.to, -1.0)] {
            let (foot, way, right) = ground(end, middle);
            // Its top ANCHOR[2] over the ground, its foot under it.
            let half_up = (ANCHOR[2] * MM + BURY * 0.5) / 2.0;
            let start = foot + DVec3::Y * (ANCHOR[2] * MM - half_up);
            let half = [ANCHOR[1] / 2.0 * MM, half_up];
            add(
                &mut anchors,
                steel::bar(
                    start,
                    start + way * (ANCHOR[0] * MM * inward),
                    right,
                    half,
                    half,
                    20.0 * MM,
                    0.0,
                ),
            );
        }
    }
    let mut ropes = piece(
        "CableBarrierRopes",
        ropes,
        Material::Metal,
        STEEL_TINT,
        true,
    );
    ropes.variant = GALVANIZED_MATERIAL.to_owned();
    put(out, ropes);
    let mut posts = piece(
        "CableBarrierPosts",
        posts,
        Material::Metal,
        STEEL_TINT,
        true,
    );
    posts.variant = WEATHERED_MATERIAL.to_owned();
    put(out, posts);
    put(
        out,
        reflective(piece(
            "CableBarrierBands",
            bands,
            Material::Plastic,
            BAND_WHITE,
            false,
        )),
    );
    put(
        out,
        piece(
            "CableBarrierSockets",
            sockets,
            Material::Concrete,
            SOCKET_GREY,
            false,
        ),
    );
    let mut anchors = piece(
        "CableBarrierAnchors",
        anchors,
        Material::Concrete,
        SOCKET_GREY,
        true,
    );
    anchors.variant = super::PRECAST_CONCRETE_MATERIAL.to_owned();
    put(out, anchors);
    Ok(())
}
