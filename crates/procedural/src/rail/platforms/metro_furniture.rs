//! What stands on a metro platform besides its pylons: concrete benches
//! along its back, between the pylons, and an arrival board hung from a
//! dark frame standing across the platform. None stands where the
//! escalators do.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::metro::{DEPTH, PYLON_DARK, is_clear, pylon_alongs};
use super::{Piece, Side, put, u};
use crate::street_kit::shapes;

/// A bench: how long, deep and high its seat is, how thick the slab, and
/// how far its back stands from the platform's back (metres).
const BENCH_LONG: f64 = 2.4;
const BENCH_DEEP: f64 = 0.5;
const BENCH_HIGH: f64 = 0.46;
const BENCH_SLAB: f64 = 0.1;
const BENCH_OFF_WALL: f64 = 0.35;
/// The arrival board's frame: its two posts' places back from the edge,
/// their side, how tall the frame stands (metres).
const FRAME_POSTS: [f64; 2] = [1.0, 2.8];
const FRAME_POST: f64 = 0.11;
const FRAME_HIGH: f64 = 3.35;
/// The board hung under the frame's beam: across, tall and deep, and its
/// middle's height (metres); how far along the platform it stands.
const BOARD_WIDE: f64 = 2.1;
const BOARD_TALL: f64 = 0.5;
const BOARD_DEEP: f64 = 0.14;
const BOARD_MIDDLE: f64 = 2.85;
pub(super) const BOARD_ALONG: f64 = 0.44;

const BENCH_STONE: Color3 = Color3::new(0.62, 0.58, 0.52);
const SCREEN: Color3 = Color3::new(0.02, 0.02, 0.02);
/// The amber of the placeholder lines on the board until the lines'
/// own text is drawn there.
const AMBER: Color3 = Color3::new(1.0, 0.55, 0.12);
/// The placeholder lines: their height on the board (metres from its
/// middle) and the words' lengths across it (shares of its width).
const LINES: [(f64, &[f64]); 3] = [
    (0.13, &[0.12, 0.3, 0.1]),
    (0.0, &[0.12, 0.22, 0.1]),
    (-0.13, &[0.12, 0.26, 0.1]),
];

/// Lays `p`'s benches and arrival board, none within `clear` (stretches
/// along the line, units).
pub(super) fn lay(p: &Side, clear: &[(f64, f64)], pieces: &mut Vec<Piece>) {
    let (mut benches, mut frame, mut screens, mut text) = (
        Body::default(),
        Body::default(),
        Body::default(),
        Body::default(),
    );
    // Benches midway between the pylons.
    let pylons = pylon_alongs(p);
    for pair in pylons.windows(2) {
        let along = (pair[0] + pair[1]) / 2.0;
        if !is_clear(along - u(BENCH_LONG), clear) || !is_clear(along + u(BENCH_LONG), clear) {
            continue;
        }
        bench(&mut benches, p, along);
    }
    let along = p.from + (p.to - p.from) * BOARD_ALONG;
    if is_clear(along, clear) {
        board(&mut frame, (&mut screens, &mut text), p, along);
    }
    put(
        pieces,
        "PlatformBenches",
        benches,
        (Material::Concrete, BENCH_STONE),
    );
    put(
        pieces,
        "ArrivalBoardFrames",
        frame,
        (Material::Metal, PYLON_DARK),
    );
    put(
        pieces,
        "ArrivalBoardScreens",
        screens,
        (Material::SmoothPlastic, SCREEN),
    );
    put(pieces, "ArrivalBoardText", text, (Material::Neon, AMBER));
}

/// A backless concrete bench `along` the line: a slab on two plinths.
fn bench(body: &mut Body, p: &Side, along: f64) {
    let at = DEPTH - BENCH_OFF_WALL - BENCH_DEEP / 2.0;
    let (Some(foot), Some((way, out))) = (p.point(along, at, 0.0), p.axes(along)) else {
        return;
    };
    let axes = [way, DVec3::Y, out];
    shapes::add(
        body,
        shapes::bevel_box(
            foot + DVec3::Y * u(BENCH_HIGH - BENCH_SLAB / 2.0),
            axes,
            [
                u(BENCH_LONG / 2.0),
                u(BENCH_SLAB / 2.0),
                u(BENCH_DEEP / 2.0),
            ],
            u(0.02),
            false,
        ),
    );
    for end in [-1.0, 1.0] {
        let high = BENCH_HIGH - BENCH_SLAB;
        shapes::add(
            body,
            shapes::bevel_box(
                foot + way * u(end * (BENCH_LONG / 2.0 - 0.35)) + DVec3::Y * u(high / 2.0),
                axes,
                [u(0.12), u(high / 2.0), u(BENCH_DEEP / 2.0 - 0.06)],
                u(0.01),
                false,
            ),
        );
    }
}

/// The arrival board's frame `along` the line, two posts across the
/// platform and a beam over them, and its two-faced board hung under the
/// beam, read along the platform.
fn board(frame: &mut Body, (screens, text): (&mut Body, &mut Body), p: &Side, along: f64) {
    let Some((way, out)) = p.axes(along) else {
        return;
    };
    let axes = [way, DVec3::Y, out];
    let middle_x = (FRAME_POSTS[0] + FRAME_POSTS[1]) / 2.0;
    for x in FRAME_POSTS {
        if let Some(foot) = p.point(along, x, 0.0) {
            shapes::add(
                frame,
                shapes::bevel_box(
                    foot + DVec3::Y * u(FRAME_HIGH / 2.0),
                    axes,
                    [
                        u(FRAME_POST / 2.0),
                        u(FRAME_HIGH / 2.0),
                        u(FRAME_POST / 2.0),
                    ],
                    u(0.01),
                    false,
                ),
            );
        }
    }
    let Some(top) = p.point(along, middle_x, FRAME_HIGH - 0.08) else {
        return;
    };
    let span = FRAME_POSTS[1] - FRAME_POSTS[0] + FRAME_POST;
    shapes::add(
        frame,
        shapes::bevel_box(
            top,
            axes,
            [u(FRAME_POST / 2.0), u(0.08), u(span / 2.0)],
            u(0.01),
            false,
        ),
    );
    let Some(middle) = p.point(along, middle_x, BOARD_MIDDLE) else {
        return;
    };
    // Its case, and the dark glass a hair proud of it each way.
    shapes::add(
        frame,
        shapes::bevel_box(
            middle,
            axes,
            [
                u(BOARD_DEEP / 2.0),
                u(BOARD_TALL / 2.0 + 0.03),
                u(BOARD_WIDE / 2.0 + 0.03),
            ],
            u(0.01),
            false,
        ),
    );
    shapes::add(
        screens,
        shapes::bevel_box(
            middle,
            axes,
            [
                u(BOARD_DEEP / 2.0 + 0.004),
                u(BOARD_TALL / 2.0),
                u(BOARD_WIDE / 2.0),
            ],
            0.0,
            false,
        ),
    );
    // Placeholder lines on each face: a line number, a name, minutes.
    for facing in [-1.0, 1.0] {
        for (up, words) in LINES {
            let mut left = -BOARD_WIDE / 2.0 + 0.1;
            for (k, share) in words.iter().enumerate() {
                let long = share * BOARD_WIDE;
                // The minutes stand at the board's right.
                if k == words.len() - 1 {
                    left = BOARD_WIDE / 2.0 - 0.1 - long;
                }
                let across = (left + long / 2.0) * facing;
                shapes::add(
                    text,
                    shapes::bevel_box(
                        middle
                            + way * u(facing * (BOARD_DEEP / 2.0 + 0.006))
                            + out * u(across)
                            + DVec3::Y * u(up),
                        axes,
                        [u(0.003), u(0.035), u(long / 2.0)],
                        0.0,
                        false,
                    ),
                );
                left += long + 0.08;
            }
        }
    }
    // Hangers from the beam down to the case.
    let (low, high) = (BOARD_MIDDLE + BOARD_TALL / 2.0 + 0.03, FRAME_HIGH - 0.16);
    for x in [-1.0, 1.0] {
        if high - low < 0.02 {
            break;
        }
        if let Some(at) = p.point(along, middle_x + x * BOARD_WIDE * 0.35, (low + high) / 2.0) {
            shapes::add(
                frame,
                shapes::bevel_box(
                    at,
                    axes,
                    [u(0.015), u((high - low) / 2.0), u(0.015)],
                    0.0,
                    false,
                ),
            );
        }
    }
}

/// Where `p`'s arrival board's faces are (units, in the world): each
/// face's middle, which way it looks, and its size in metres (across, up).
pub(super) fn board_faces(p: &Side) -> Vec<(DVec3, DVec3, DVec2)> {
    let along = p.from + (p.to - p.from) * BOARD_ALONG;
    let middle_x = (FRAME_POSTS[0] + FRAME_POSTS[1]) / 2.0;
    let (Some(middle), Some((way, _))) = (p.point(along, middle_x, BOARD_MIDDLE), p.axes(along))
    else {
        return Vec::new();
    };
    [way, -way]
        .into_iter()
        .map(|facing| {
            (
                middle + facing * u(BOARD_DEEP / 2.0 + 0.004),
                facing,
                DVec2::new(BOARD_WIDE, BOARD_TALL),
            )
        })
        .collect()
}
