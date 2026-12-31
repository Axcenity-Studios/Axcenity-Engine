//! What stands on a platform, along its back so its front stays clear for
//! people getting on and off: lamps every 15 m (not under a canopy, which
//! has its own lights) and benches between them, a litter bin beside
//! every other bench, a glazed waiting shelter where there's no canopy,
//! a help point at its middle, a ticket machine near the way out on the
//! first platform, a hanging "Way out" sign pointing to the line's start,
//! a two-faced clock (hung from the canopy, or on its own post) and, with
//! a `StationName`, name boards at a quarter and three quarters along.
//! Each is placed where nothing else already stands, in that order.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::super::{Piece, brick, put, u};
use super::canopies::Covered;
use super::{DEPTH, Side, picture};
use crate::paths::PathSettings;
use crate::street_kit::{self, Fixture, shapes};

const STEEL: Color3 = Color3::new(0.2, 0.22, 0.23);
const LAMP_GLASS: Color3 = Color3::new(0.93, 0.92, 0.86);
const SEAT_WOOD: Color3 = Color3::new(0.36, 0.24, 0.15);
const CASE: Color3 = Color3::new(0.08, 0.08, 0.09);
const PANEL: Color3 = Color3::new(0.62, 0.64, 0.66);
const HELP_BLUE: Color3 = Color3::new(0.08, 0.3, 0.62);
const GO_GREEN: Color3 = Color3::new(0.1, 0.55, 0.25);
const ALARM_RED: Color3 = Color3::new(0.75, 0.08, 0.06);
const SCREEN: Color3 = Color3::new(0.03, 0.06, 0.1);
const BAND: Color3 = Color3::new(0.1, 0.42, 0.46);

/// Stretches along the platform's back already taken.
#[derive(Default)]
struct Taken(Vec<(f64, f64)>);

impl Taken {
    /// Takes the stretch `half` units either side of `along` if it's free.
    fn take(&mut self, along: f64, half: f64) -> bool {
        let (a, b) = (along - half, along + half);
        if self.0.iter().any(|&(x, y)| a < y && x < b) {
            return false;
        }
        self.0.push((a, b));
        true
    }

    /// Takes the first free stretch `half` either side of a place from
    /// `from` on, a metre at a time, short of `to`.
    fn first_free(&mut self, from: f64, to: f64, half: f64) -> Option<f64> {
        let mut along = from;
        while along + half < to {
            if self.take(along, half) {
                return Some(along);
            }
            along += u(1.0);
        }
        None
    }
}

pub(super) fn lay(
    p: &Side,
    path: &PathSettings,
    canopy: Option<Covered>,
    gap: Option<(f64, f64)>,
    pieces: &mut Vec<Piece>,
) {
    let (flat_from, flat_to) = p.flat();
    if flat_to <= flat_from {
        return;
    }
    let long = flat_to - flat_from;
    let mut taken = Taken::default();
    // The gap in the fence where the steps come up, and a metre either
    // side, kept clear.
    if let Some((a, b)) = gap {
        taken.take((a + b) / 2.0, (b - a) / 2.0 + u(1.0));
    }
    let mut steel = Body::default();
    let covered = |along: f64| {
        canopy
            .as_ref()
            .is_some_and(|c| along > c.from && along < c.to)
    };
    // The canopy's columns, and benches between them.
    if let Some(canopy) = &canopy {
        for &along in &canopy.columns {
            taken.take(along, u(0.5));
        }
        for pair in canopy.columns.windows(2).step_by(2) {
            let along = (pair[0] + pair[1]) / 2.0;
            if taken.take(along, u(1.1)) {
                bench(p, along, &mut steel, pieces);
            }
        }
    }
    // Name boards, the help point, the ticket machine and the way out.
    let name = path.station_name.trim();
    if !name.is_empty() {
        for t in [0.25, 0.75] {
            let along = p.from + (p.to - p.from) * t;
            if taken.take(along, u(1.6)) {
                name_board(p, along, name, &mut steel, pieces);
            }
        }
    }
    if canopy.is_none() {
        let along = flat_from + long * 0.62;
        if taken.take(along, u(2.6)) {
            kit(
                p,
                along,
                DEPTH - 1.05,
                street_kit::transit::platform_shelter(),
                pieces,
            );
        }
    }
    if let Some(along) = taken.first_free(flat_from + long * 0.5, flat_to, u(0.4)) {
        help_point(p, along, &mut steel, pieces);
    }
    if p.first
        && let Some(along) = taken.first_free(flat_from + u(3.0), flat_to, u(0.6))
    {
        ticket_machine(p, along, pieces);
    }
    // The way out beside the steps, else 6 m in.
    let way_out_from = gap.map_or(flat_from + u(6.0), |(_, b)| b + u(1.0));
    if let Some(along) = taken.first_free(way_out_from, flat_to, u(0.4)) {
        way_out(p, along, &mut steel, pieces);
    }
    // The clock: under the canopy's middle bay, else on its own post.
    match &canopy {
        Some(canopy) => {
            let middle = canopy.columns.len() / 2;
            let along = match canopy.columns.get(middle.saturating_sub(1)..=middle) {
                Some([a, b]) => (a + b) / 2.0 + u(1.2),
                _ => (canopy.from + canopy.to) / 2.0,
            };
            clock(p, along, 1.3, canopy.hang, false, &mut steel, pieces);
        }
        None => {
            if let Some(along) = taken.first_free(flat_from + long * 0.38, flat_to, u(0.4)) {
                clock(p, along, DEPTH - 0.5, 0.0, true, &mut steel, pieces);
            }
        }
    }
    // Lamps every 15 m where there's no canopy; benches halfway between,
    // and a bin beside every other bench.
    let mut lamps = Vec::new();
    let mut along = flat_from + u(7.5);
    while along < flat_to {
        if !covered(along) && taken.take(along, u(0.3)) {
            lamp(p, along, &mut steel, pieces);
            lamps.push(along);
        }
        along += u(15.0);
    }
    let mut benches = 0;
    for pair in lamps.windows(2) {
        let along = (pair[0] + pair[1]) / 2.0;
        if covered(along) || !taken.take(along, u(1.1)) {
            continue;
        }
        bench(p, along, &mut steel, pieces);
        benches += 1;
        if benches % 2 == 1 && taken.take(along + u(1.6), u(0.35)) {
            kit(
                p,
                along + u(1.6),
                DEPTH - 0.6,
                street_kit::transit::litter_bin(),
                pieces,
            );
        }
    }
    put(pieces, "PlatformSteel", steel, (Material::Plastic, STEEL));
}

/// A street kit piece `fixture` standing `x` metres back from the edge,
/// `along` the line, facing the track.
fn kit(p: &Side, along: f64, x: f64, fixture: Fixture, pieces: &mut Vec<Piece>) {
    let Some(place) = p.place(along, x) else {
        return;
    };
    for part in fixture.parts {
        let collides = part.collides;
        let name = part.name;
        put(
            pieces,
            name,
            place.body(&part.body),
            (part.material, part.color),
        );
        if collides && let Some(piece) = pieces.iter_mut().find(|q| q.name == name) {
            piece.collides = true;
        }
    }
}

/// A lamp post at the back, its head reaching out towards the edge.
fn lamp(p: &Side, along: f64, steel: &mut Body, pieces: &mut Vec<Piece>) {
    let (Some(foot), Some((way, out))) = (p.point(along, DEPTH - 0.5, 0.0), p.axes(along)) else {
        return;
    };
    shapes::add(
        steel,
        shapes::lathe(
            foot,
            DVec3::Y,
            &[
                (0.0, u(0.11)),
                (u(0.3), u(0.09)),
                (u(0.32), u(0.06)),
                (u(4.2), u(0.05)),
            ],
            12,
            false,
        ),
    );
    let head = foot + DVec3::Y * u(4.15) - out * u(0.45);
    brick(
        steel,
        head,
        [way, DVec3::Y, out],
        [u(0.14), u(0.06), u(0.45)],
    );
    let mut glass = Body::default();
    brick(
        &mut glass,
        head - DVec3::Y * u(0.065) - out * u(0.15),
        [way, DVec3::Y, out],
        [u(0.11), u(0.01), u(0.25)],
    );
    put(
        pieces,
        "PlatformLampGlass",
        glass,
        (Material::SmoothPlastic, LAMP_GLASS),
    );
}

/// A wooden bench facing the track.
fn bench(p: &Side, along: f64, steel: &mut Body, pieces: &mut Vec<Piece>) {
    let (Some(seat), Some((way, out))) = (p.point(along, DEPTH - 1.1, 0.45), p.axes(along)) else {
        return;
    };
    let axes = [way, DVec3::Y, out];
    let mut wood = Body::default();
    brick(&mut wood, seat, axes, [u(0.9), u(0.025), u(0.22)]);
    brick(
        &mut wood,
        seat + DVec3::Y * u(0.3) + out * u(0.24),
        axes,
        [u(0.9), u(0.17), u(0.02)],
    );
    for end in [-0.8, 0.8] {
        let leg = seat + way * u(end);
        shapes::add(
            steel,
            shapes::bar(leg - DVec3::Y * u(0.45), leg, u(0.05), u(0.4), way, 0.0),
        );
    }
    put(
        pieces,
        "PlatformBenchSeats",
        wood,
        (Material::Wood, SEAT_WOOD),
    );
}

/// A name board 2 m up on two posts, facing the track.
fn name_board(p: &Side, along: f64, name: &str, steel: &mut Body, pieces: &mut Vec<Piece>) {
    let face = crate::signs::faces::station_name(name);
    let size = DVec2::new(f64::from(face.size.x), f64::from(face.size.y)) * 0.0254;
    let (Some(foot), Some((way, out))) = (p.point(along, DEPTH - 1.6, 0.0), p.axes(along)) else {
        return;
    };
    let facing = -out;
    // Its words read left to right seen from the track.
    let across = facing.cross(DVec3::Y).normalize_or_zero() * -1.0;
    let middle = foot + DVec3::Y * u(2.0 + size.y / 2.0);
    for post in [-0.5, 0.5] {
        let q = foot + across * u(post * (size.x - 0.2));
        shapes::add(
            steel,
            shapes::bar(
                q,
                q + DVec3::Y * u(2.0 + size.y),
                u(0.07),
                u(0.07),
                way,
                0.0,
            ),
        );
    }
    brick(
        steel,
        middle + out * u(0.03),
        [across, DVec3::Y, facing],
        [u(size.x / 2.0), u(size.y / 2.0), u(0.025)],
    );
    let mut board = Body::default();
    picture(
        &mut board,
        middle - out * u(0.0),
        (across, DVec3::Y, facing),
        &face,
        &face.outline,
    );
    put(
        pieces,
        "StationNameBoards",
        board,
        (Material::Plastic, Color3::new(1.0, 1.0, 1.0)),
    );
}

/// A help point on its post: a blue information panel with a green call
/// button, a red emergency one and a speaker, facing the track.
fn help_point(p: &Side, along: f64, steel: &mut Body, pieces: &mut Vec<Piece>) {
    let (Some(foot), Some((way, out))) = (p.point(along, DEPTH - 0.4, 0.0), p.axes(along)) else {
        return;
    };
    let axes = [way, DVec3::Y, out];
    let (mut case, mut blue, mut green, mut red) = Default::default();
    brick(
        steel,
        foot + DVec3::Y * u(0.8),
        axes,
        [u(0.05), u(0.8), u(0.05)],
    );
    let head = foot + DVec3::Y * u(1.35) - out * u(0.08);
    brick(&mut case, head, axes, [u(0.17), u(0.27), u(0.06)]);
    let face = head - out * u(0.061);
    brick(
        &mut blue,
        face + DVec3::Y * u(0.12),
        axes,
        [u(0.15), u(0.12), u(0.002)],
    );
    for (y, body) in [(-0.06, &mut green), (-0.17, &mut red)] {
        shapes::add(
            body,
            shapes::lathe(
                face + DVec3::Y * u(y),
                -out,
                &[(0.0, u(0.035)), (u(0.012), u(0.035)), (u(0.018), u(0.025))],
                12,
                false,
            ),
        );
    }
    put(
        pieces,
        "StationHelpPoints",
        case,
        (Material::Plastic, PANEL),
    );
    put(
        pieces,
        "StationHelpPanels",
        blue,
        (Material::SmoothPlastic, HELP_BLUE),
    );
    put(
        pieces,
        "StationHelpCall",
        green,
        (Material::SmoothPlastic, GO_GREEN),
    );
    put(
        pieces,
        "StationHelpAlarm",
        red,
        (Material::SmoothPlastic, ALARM_RED),
    );
}

/// A ticket machine on a plinth, its screen and card reader under a hood,
/// facing the track.
fn ticket_machine(p: &Side, along: f64, pieces: &mut Vec<Piece>) {
    let (Some(foot), Some((way, out))) = (p.point(along, DEPTH - 0.5, 0.0), p.axes(along)) else {
        return;
    };
    let axes = [way, DVec3::Y, out];
    let (mut body, mut screen, mut band) = Default::default();
    brick(
        &mut body,
        foot + DVec3::Y * u(0.04),
        axes,
        [u(0.34), u(0.04), u(0.24)],
    );
    let mut cabinet = shapes::bevel_box(
        foot + DVec3::Y * u(0.9),
        axes,
        [u(0.31), u(0.82), u(0.21)],
        u(0.015),
        true,
    );
    shapes::add(&mut body, std::mem::take(&mut cabinet));
    // The hood over its face, and the coloured band round its top.
    brick(
        &mut body,
        foot + DVec3::Y * u(1.69) - out * u(0.06),
        axes,
        [u(0.33), u(0.025), u(0.2)],
    );
    brick(
        &mut band,
        foot + DVec3::Y * u(1.6),
        axes,
        [u(0.315), u(0.07), u(0.215)],
    );
    // The screen, leaning back, and the card reader, ticket slot and
    // tray under it.
    let tilt = 15f64.to_radians();
    let lean = (DVec3::Y * tilt.cos() + out * tilt.sin()).normalize();
    let facing = lean.cross(way).normalize_or_zero() * -1.0;
    let face = |y: f64| foot + DVec3::Y * u(y) - out * u(0.215);
    brick(
        &mut screen,
        face(1.33),
        [way, lean, facing],
        [u(0.17), u(0.13), u(0.008)],
    );
    brick(&mut screen, face(1.08), axes, [u(0.05), u(0.04), u(0.012)]);
    brick(&mut screen, face(0.95), axes, [u(0.09), u(0.008), u(0.01)]);
    brick(&mut screen, face(0.62), axes, [u(0.14), u(0.06), u(0.01)]);
    put(pieces, "TicketMachines", body, (Material::Plastic, PANEL));
    put(
        pieces,
        "TicketMachineScreens",
        screen,
        (Material::SmoothPlastic, SCREEN),
    );
    put(
        pieces,
        "TicketMachineBands",
        band,
        (Material::SmoothPlastic, BAND),
    );
}

/// A "Way out" sign on an arm from a post, hung across the platform so
/// it reads from along it, its arrows pointing to the line's start.
fn way_out(p: &Side, along: f64, steel: &mut Body, pieces: &mut Vec<Piece>) {
    let (Some(foot), Some((way, out))) = (p.point(along, DEPTH - 0.3, 0.0), p.axes(along)) else {
        return;
    };
    let size = DVec2::new(40.0, 12.0) * 0.0254;
    brick(
        steel,
        foot + DVec3::Y * u(1.45),
        [way, DVec3::Y, out],
        [u(0.04), u(1.45), u(0.04)],
    );
    let arm = foot + DVec3::Y * u(2.86) - out * u(0.75);
    brick(
        steel,
        arm,
        [way, DVec3::Y, out],
        [u(0.03), u(0.03), u(0.78)],
    );
    let middle = arm - DVec3::Y * u(0.12 + size.y / 2.0) - out * u(0.15);
    for x in [-0.4, 0.4] {
        let hook = middle - out * u(x) + DVec3::Y * u(size.y / 2.0);
        shapes::add(
            steel,
            shapes::tube(&[hook, hook + DVec3::Y * u(0.12)], u(0.008), 4),
        );
    }
    brick(
        steel,
        middle,
        [out, DVec3::Y, way],
        [u(size.x / 2.0 + 0.01), u(size.y / 2.0 + 0.01), u(0.012)],
    );
    let face_of = |ahead: bool| crate::signs::faces::way_out(ahead);
    // Seen by someone walking back to the line's start, the arrow points
    // on; from the other side, back.
    for (facing, ahead, name) in [
        (way, true, "WayOutSignsAhead"),
        (-way, false, "WayOutSignsBehind"),
    ] {
        let face = face_of(ahead);
        let across = (-facing).cross(DVec3::Y).normalize_or_zero();
        let mut body = Body::default();
        picture(
            &mut body,
            middle + facing * u(0.013),
            (across, DVec3::Y, facing),
            &face,
            &face.outline,
        );
        put(
            pieces,
            name,
            body,
            (Material::Plastic, Color3::new(1.0, 1.0, 1.0)),
        );
    }
}

/// A two-faced clock reading along the platform, `x` metres back from its
/// edge: hung on a rod from `hang` metres up (under a canopy), or with
/// `post` on an arm from a post of its own.
fn clock(
    p: &Side,
    along: f64,
    x: f64,
    hang: f64,
    post: bool,
    steel: &mut Body,
    pieces: &mut Vec<Piece>,
) {
    let Some((way, out)) = p.axes(along) else {
        return;
    };
    const RADIUS: f64 = 9.0 * 0.0254;
    let middle = if post {
        let Some(foot) = p.point(along, x, 0.0) else {
            return;
        };
        shapes::add(
            steel,
            shapes::lathe(
                foot,
                DVec3::Y,
                &[(0.0, u(0.09)), (u(0.25), u(0.07)), (u(3.0), u(0.05))],
                12,
                false,
            ),
        );
        let arm = foot + DVec3::Y * u(2.9) - out * u(0.4);
        brick(
            steel,
            arm,
            [way, DVec3::Y, out],
            [u(0.025), u(0.025), u(0.42)],
        );
        arm - out * u(0.2) - DVec3::Y * u(0.08 + RADIUS)
    } else {
        let Some(top) = p.point(along, x, hang) else {
            return;
        };
        let middle = top - DVec3::Y * u(hang - 2.7);
        shapes::add(
            steel,
            shapes::tube(&[top, middle + DVec3::Y * u(RADIUS)], u(0.015), 6),
        );
        middle
    };
    if post {
        let hook = middle + DVec3::Y * u(RADIUS);
        shapes::add(
            steel,
            shapes::tube(&[hook, hook + DVec3::Y * u(0.08)], u(0.012), 5),
        );
    }
    let mut case = Body::default();
    shapes::add(
        &mut case,
        shapes::lathe(
            middle - way * u(0.06),
            way,
            &[(0.0, u(RADIUS + 0.02)), (u(0.12), u(RADIUS + 0.02))],
            32,
            false,
        ),
    );
    put(pieces, "StationClockCases", case, (Material::Plastic, CASE));
    let face = crate::signs::faces::station_clock();
    let mut dials = Body::default();
    for facing in [way, -way] {
        let across = (-facing).cross(DVec3::Y).normalize_or_zero();
        picture(
            &mut dials,
            middle + facing * u(0.061),
            (across, DVec3::Y, facing),
            &face,
            &face.outline,
        );
    }
    put(
        pieces,
        "StationClockFaces",
        dials,
        (Material::Plastic, Color3::new(1.0, 1.0, 1.0)),
    );
}
