//! Buffer stops (trains stage R2): where a railway's track ends (`BufferStops`,
//! on by default), a stop a train can't run past. Each is the common kind
//! built from old rail: an upright bolted to each running rail, a strut
//! raking back from its top to the rail behind, a cross bar between
//! them, and across their fronts a painted steel buffer beam carrying two
//! sprung buffers at a wagon's buffer height and spacing, and a red lamp.
//!
//! Real sizes, in metres: the buffers' middles 1.06 m over the rails'
//! tops and 1.75 m apart, as a train's are; each buffer a 0.34 m casing,
//! a plunger and a 0.45 m head, 0.5 m long in all; the beam 2.6 m
//! across, 0.36 m tall, 0.26 m deep, its front 3.6 m in from the track's
//! end; the uprights and the struts raking 3 m back from them are old
//! rail, head up, the struts' feet 0.25 m from the end. One box round it all collides.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::{Cant, Piece, RAIL_SIDE, RUSTY_SIDE, brick, mix, put, u};
use crate::paths::PathSettings;
use crate::street_kit::shapes;

/// The beam's front, metres in from the track's end.
const BEAM_FRONT: f64 = 3.6;
const BEAM_DEEP: f64 = 0.26;
const BEAM_TALL: f64 = 0.36;
const BEAM_ACROSS: f64 = 2.6;
/// The buffers' middles over the rails' tops, and apart.
const BUFFER_HEIGHT: f64 = 1.06;
const BUFFER_SPACING: f64 = 1.75;
/// The struts' feet, metres in from the track's end.
const STRUT_FOOT: f64 = 0.25;

const BEAM_PAINT: Color3 = Color3::new(0.62, 0.1, 0.07);
const FADED_BEAM: Color3 = Color3::new(0.45, 0.2, 0.14);
const BUFFER_STEEL: Color3 = Color3::new(0.32, 0.32, 0.31);
const LAMP_RED: Color3 = Color3::new(0.9, 0.08, 0.05);

/// A buffer stop at each end of `line` (open, its points `cant.alongs`
/// along it, `length` units) the track reaches, on every track of `path`.
/// Not where the track stops short of the line's end (a stretch cut
/// away, as under a bridge), on a ring, or at an end `joined` to another
/// railway's (its first, its last), which trains run on into.
pub(super) fn lay(
    path: &PathSettings,
    line: &[DVec3],
    length: f64,
    stretches: &[(f64, f64)],
    joined: [bool; 2],
    cant: &Cant,
    pieces: &mut Vec<Piece>,
) -> Result<(), String> {
    let ends: Vec<(f64, f64)> = [
        stretches
            .first()
            .filter(|s| s.0 <= 1e-6 && !joined[0])
            .map(|_| (0.0, 1.0)),
        stretches
            .last()
            .filter(|s| s.1 >= length - 1e-6 && !joined[1])
            .map(|_| (length, -1.0)),
    ]
    .into_iter()
    .flatten()
    .collect();
    let rail_top = super::rail_top(path);
    let rust = path.rail_rust;
    let mut beams = Body::default();
    let mut frames = Body::default();
    let mut buffers = Body::default();
    let mut lamps = Body::default();
    for middle in super::track_middles(path) {
        for &(end, inward) in &ends {
            // Its frame where the beam is: facing up the track, away
            // from the end.
            let at = |metres: f64| {
                let (base, way, right, up) =
                    super::tilted_frame(line, cant, end + inward * u(metres), middle)?;
                Some((base + up * rail_top, way * inward, right * inward, up))
            };
            let Some((beam_at, way, right, up)) = at(BEAM_FRONT - BEAM_DEEP / 2.0) else {
                continue;
            };
            let Some((foot_at, _, _, _)) = at(STRUT_FOOT) else {
                continue;
            };
            let axes = [way, up, right];
            let beam_middle = beam_at + up * u(BUFFER_HEIGHT);
            brick(
                &mut beams,
                beam_middle,
                axes,
                [u(BEAM_DEEP / 2.0), u(BEAM_TALL / 2.0), u(BEAM_ACROSS / 2.0)],
            );
            // An upright on each rail behind the beam, and a strut from
            // its top back down to the rail.
            let behind = beam_at - way * u(BEAM_DEEP / 2.0 + 0.08);
            let mut struts = Vec::new();
            for side in [-1.0, 1.0] {
                let across = right * (side * u(super::cant::CENTRES / 2.0));
                let foot = behind + across;
                let top = foot + up * u(BUFFER_HEIGHT + BEAM_TALL / 2.0);
                // Its head towards the track.
                shapes::add(&mut frames, rail_bar(foot, top, way)?);
                let strut_foot = foot_at + across;
                let strut_top = top - up * u(0.08);
                shapes::add(&mut frames, rail_bar(strut_foot, strut_top, up)?);
                struts.push((foot, strut_foot, strut_top));
            }
            // Cross bars between the uprights and between the struts.
            let (l, r) = (struts[0], struts[1]);
            shapes::add(
                &mut frames,
                shapes::bar(
                    l.0 + up * u(0.45),
                    r.0 + up * u(0.45),
                    u(0.06),
                    u(0.12),
                    up,
                    u(0.004),
                ),
            );
            let mid = |s: (DVec3, DVec3, DVec3)| s.1.lerp(s.2, 0.45);
            shapes::add(
                &mut frames,
                shapes::bar(mid(l), mid(r), u(0.06), u(0.12), up, u(0.004)),
            );
            // The two buffers, out of the beam's front.
            let front = beam_middle + way * u(BEAM_DEEP / 2.0);
            for side in [-1.0, 1.0] {
                let base = front + right * (side * u(BUFFER_SPACING / 2.0));
                let rings: Vec<(f64, f64)> = [
                    // A square-ish flange bolted to the beam.
                    (0.0, 0.21),
                    (0.025, 0.21),
                    (0.025, 0.17),
                    // The casing, then the narrower plunger.
                    (0.3, 0.17),
                    (0.3, 0.12),
                    (0.43, 0.12),
                    // The head, its face a little domed.
                    (0.43, 0.225),
                    (0.48, 0.225),
                    (0.5, 0.17),
                    (0.502, 0.0),
                ]
                .iter()
                .map(|&(along, radius)| (u(along), u(radius)))
                .collect();
                shapes::add(&mut buffers, shapes::lathe(base, way, &rings, 32, false));
            }
            // A lamp on the beam's top, its red lens facing up the track.
            let lamp = beam_middle + up * u(BEAM_TALL / 2.0 + 0.11);
            brick(&mut frames, lamp, axes, [u(0.08), u(0.11), u(0.11)]);
            shapes::add(
                &mut lamps,
                shapes::lathe(
                    lamp + way * u(0.08),
                    way,
                    &[(0.0, u(0.065)), (u(0.02), u(0.06))],
                    12,
                    false,
                ),
            );
            // What a train or a player runs into: one box round it all.
            let (from, to) = (u(STRUT_FOOT), u(BEAM_FRONT + 0.5));
            let half = [(to - from) / 2.0, u(0.75), u(BEAM_ACROSS / 2.0)];
            let middle_at = beam_at - way * (u(BEAM_FRONT - BEAM_DEEP / 2.0) - (from + to) / 2.0)
                + up * u(0.75);
            let corner = |s: [f64; 3]| {
                let p = middle_at
                    + way * (half[0] * s[0])
                    + up * (half[1] * s[1])
                    + right * (half[2] * s[2]);
                [p.x as f32, p.y as f32, p.z as f32]
            };
            let mut hull = Vec::new();
            for a in [-1.0, 1.0] {
                for b in [-1.0, 1.0] {
                    for c in [-1.0, 1.0] {
                        hull.push(corner([a, b, c]));
                    }
                }
            }
            beams.pieces.push(hull);
        }
    }
    put(
        pieces,
        "BufferBeams",
        beams,
        (Material::Plastic, mix(BEAM_PAINT, FADED_BEAM, rust)),
    );
    if let Some(piece) = pieces.iter_mut().find(|p| p.name == "BufferBeams") {
        piece.collides = true;
    }
    put(
        pieces,
        "BufferFrames",
        frames,
        (Material::Metal, mix(RAIL_SIDE, RUSTY_SIDE, rust)),
    );
    put(pieces, "Buffers", buffers, (Material::Metal, BUFFER_STEEL));
    put(pieces, "BufferLamps", lamps, (Material::Neon, LAMP_RED));
    Ok(())
}

/// A length of old rail from `a` to `b`, its head towards `head` as near
/// as the line lets it: what a buffer stop's uprights and struts are.
fn rail_bar(a: DVec3, b: DVec3, head: DVec3) -> Result<Body, String> {
    let outline: Vec<glam::DVec2> = super::rail_outline()
        .into_iter()
        .map(|p| glam::DVec2::new(u(p.x), u(p.y - super::RAIL_TALL / 2.0)))
        .collect();
    let how = axcenity_mesh_edit::profile::Sweep {
        up: head,
        tile: super::TILE,
        ..Default::default()
    };
    let mut bar = axcenity_mesh_edit::profile::sweep(&outline, &[a, b], &how)?;
    bar.pieces.clear();
    Ok(bar)
}
