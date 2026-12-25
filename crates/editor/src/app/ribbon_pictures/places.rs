//! World and Animate pictures drawn straight in the metal look, where the
//! older colourful ones read flat beside the rest (Road, Street kit, Light)
//! or shared one bracket frame (Effect, Tree Studio, Character Studio,
//! Face Studio). Each studio shows its own subject on its own base.

use super::interface::{Face, board, line_bar};
use super::parts::smooth_ball;
use super::tools::Frame;
use super::*;
use std::f32::consts::{PI, TAU};

fn p(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// `look` with its metal tinted toward `color` by `t`.
fn tinted_look(look: &Look, color: Color32, t: f32) -> Look {
    Look {
        body: crate::theme::mix(look.body, color, t),
        ..*look
    }
}

/// Road: a stretch of road raised on its ground, curbs both sides and the
/// accent's dashed centre line.
pub(crate) fn draw_road(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = metal_scene(&look);
    let asphalt = crate::theme::mix(look.body, Color32::BLACK, 0.55);
    tinted(
        &mut scene,
        &look,
        p(-2.0, -0.35, -1.5),
        p(2.0, 0.0, 1.5),
        crate::theme::mix(look.body, Color32::BLACK, 0.2),
    );
    scene.layer = 1.0;
    tinted(
        &mut scene,
        &look,
        p(-2.0, 0.0, -0.8),
        p(2.0, 0.1, 0.8),
        asphalt,
    );
    for z in [-1.0, 0.8] {
        metal(&mut scene, &look, p(-2.0, 0.0, z), p(2.0, 0.22, z + 0.2));
    }
    scene.layer = 2.0;
    for k in 0..4 {
        let x = -1.8 + k as f32 * 1.0;
        scene.mark(
            vec![
                p(x, 0.11, -0.07),
                p(x + 0.55, 0.11, -0.07),
                p(x + 0.55, 0.11, 0.07),
                p(x, 0.11, 0.07),
            ],
            p(x, 0.0, 0.0),
            look.accent,
        );
    }
    scene.paint(painter, rect);
}

/// Street kit: a utility pole with its crossarm and wires on a stretch of
/// sidewalk, and the accent's fire hydrant beside it.
pub(crate) fn draw_street_kit(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let frame = Frame::new(rect);
    let mut scene = metal_scene(&look);
    tinted(
        &mut scene,
        &look,
        p(-1.6, -0.3, -1.0),
        p(1.6, 0.0, 1.0),
        crate::theme::mix(look.body, Color32::BLACK, 0.25),
    );
    scene.layer = 1.0;
    metal(&mut scene, &look, p(-0.75, 0.0, -0.15), p(-0.45, 3.6, 0.15));
    scene.layer = 2.0;
    metal(&mut scene, &look, p(-1.45, 3.0, -0.12), p(0.25, 3.22, 0.12));
    scene.layer = 3.0;
    let hydrant = crate::theme::mix(look.accent, Color32::WHITE, 0.1);
    tinted(
        &mut scene,
        &look,
        p(0.55, 0.0, -0.25),
        p(1.05, 0.8, 0.25),
        hydrant,
    );
    tinted(
        &mut scene,
        &look,
        p(0.42, 0.42, -0.1),
        p(1.18, 0.6, 0.1),
        hydrant,
    );
    let at = scene.projector(frame.rect(0.0, 0.0, 0.9, 1.0));
    scene.paint(painter, frame.rect(0.0, 0.0, 0.9, 1.0));
    // Two wires leaving the crossarm's ends, sagging out of the picture.
    for x in [-1.35, 0.15] {
        let from = at(p(x, 3.25, 0.0));
        let to = from + vec2(frame.len(0.7), frame.len(0.05));
        let sag: Vec<Pos2> = (0..=10)
            .map(|k| {
                let t = k as f32 / 10.0;
                from.lerp(to, t) + vec2(0.0, frame.len(0.1) * (PI * t).sin())
            })
            .collect();
        thin(painter, &sag, look.line, 1.0, false);
    }
}

/// Light: a glass bulb on its metal screw base, glowing in the accent.
pub(crate) fn draw_light(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let frame = Frame::new(rect);
    let centre = frame.at(0.5, 0.4);
    let r = frame.len(0.3);
    for k in 0..8 {
        let t = TAU * k as f32 / 8.0 - PI / 8.0;
        if (t - PI / 2.0).abs() < 0.6 {
            continue; // No ray through the base.
        }
        let d = vec2(t.cos(), t.sin());
        painter.line_segment(
            [centre + d * (r + 2.0), centre + d * (r + frame.len(0.16))],
            Stroke::new(1.5, look.accent),
        );
    }
    painter.circle_filled(centre, r * 1.35, look.accent.gamma_multiply(0.18));
    let glass = tinted_look(&look, Color32::WHITE, 0.55);
    let glass = Look {
        body: crate::theme::mix(glass.body, look.accent, 0.25),
        ..glass
    };
    smooth_ball(
        painter,
        Rect::from_center_size(centre, vec2(r, r) * 2.0 / 0.92),
        &glass,
    );
    // The screw base: three bands, darker toward the foot.
    for k in 0..3 {
        let y = 0.66 + k as f32 * 0.09;
        let w = 0.3 - k as f32 * 0.03;
        let band = Rect::from_min_max(
            frame.at(0.5 - w / 2.0, y),
            frame.at(0.5 + w / 2.0, y + 0.085),
        );
        let fill = crate::theme::mix(look.body, Color32::BLACK, 0.1 + 0.15 * k as f32);
        painter.rect(band, 1.0, fill, look.edge, egui::StrokeKind::Middle);
    }
    painter.circle(frame.at(0.5, 0.97), frame.len(0.05), look.accent, look.edge);
}

/// A four-pointed spark `size` across at `at`.
fn sparkle(painter: &Painter, at: Pos2, size: f32, color: Color32, edge: Stroke) {
    let points: Vec<Pos2> = (0..8)
        .map(|k| {
            let t = TAU * k as f32 / 8.0 - PI / 2.0;
            let r = if k % 2 == 0 { size } else { size * 0.3 };
            at + vec2(t.cos(), t.sin()) * r
        })
        .collect();
    // Filled as four triangles from the middle, as egui fills only convex
    // shapes.
    for k in 0..4 {
        let tip = points[k * 2];
        let (a, b) = (points[(k * 2 + 7) % 8], points[k * 2 + 1]);
        painter.add(Shape::convex_polygon(
            vec![at, a, tip, b],
            color,
            Stroke::NONE,
        ));
    }
    let mut outline = points.clone();
    outline.push(points[0]);
    painter.add(Shape::line(outline, edge));
}

/// Effect: the effect editor, a panel with an effect's timeline of
/// emitters and the accent's spark it makes.
pub(crate) fn draw_effect(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let frame = Frame::new(rect);
    board(
        painter,
        frame.rect(0.0, 0.0, 0.78, 1.0),
        |face: &mut Face, look| {
            for (k, (start, width)) in [(0.08, 0.5), (0.3, 0.55), (0.18, 0.35)]
                .into_iter()
                .enumerate()
            {
                let v = 0.3 + k as f32 * 0.2;
                face.rect((start, v), (start + width, v + 0.1), look.line);
            }
            line_bar(face, look, (0.08, 0.86), 0.4);
        },
    );
    sparkle(
        painter,
        frame.at(0.78, 0.3),
        frame.len(0.28),
        look.accent,
        look.edge,
    );
    sparkle(
        painter,
        frame.at(0.92, 0.72),
        frame.len(0.13),
        look.accent,
        look.edge,
    );
}

/// Tree Studio: a tree grown in a pot, its crown tinted toward the accent.
pub(crate) fn draw_tree_studio(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = metal_scene(&look);
    // The pot, a little wider at its top.
    let around = 24;
    let (bottom, top) = (0.55, 0.75);
    let at = |k: usize, y: f32, r: f32| {
        let t = TAU * k as f32 / around as f32;
        p(t.cos() * r, y, t.sin() * r)
    };
    for k in 0..around {
        scene.face(
            vec![
                at(k, 0.0, bottom),
                at(k + 1, 0.0, bottom),
                at(k + 1, 1.0, top),
                at(k, 1.0, top),
            ],
            p(0.0, 0.5, 0.0),
            look.body,
        );
    }
    scene.layer = 1.0;
    scene.face(
        (0..around).map(|k| at(k, 1.0, top)).collect(),
        p(0.0, 0.0, 0.0),
        crate::theme::mix(look.body, Color32::BLACK, 0.55),
    );
    scene.layer = 2.0;
    metal(&mut scene, &look, p(-0.1, 0.9, -0.1), p(0.1, 2.4, 0.1));
    scene.layer = 3.0;
    scene.line(
        vec![p(0.0, 1.9, 0.0), p(0.5, 2.4, 0.0)],
        Stroke::new(1.4, crate::theme::mix(look.body, Color32::BLACK, 0.3)),
    );
    scene.layer = 4.0;
    let leaves = crate::theme::mix(look.body, look.accent, 0.45);
    // Back to front, each over the last one's outline.
    for (k, (centre, r)) in [
        (p(0.05, 3.1, -0.2), 0.68),
        (p(-0.45, 2.6, 0.3), 0.55),
        (p(0.55, 2.5, 0.3), 0.5),
    ]
    .into_iter()
    .enumerate()
    {
        scene.layer = 4.0 + 2.0 * k as f32;
        super::parts::ball(&mut scene, centre, r, leaves);
    }
    scene.paint(painter, rect);
}

/// Character Studio: a whole character standing on a studio turntable.
pub(crate) fn draw_character_studio(painter: &Painter, rect: Rect) {
    // Drawn in the older figure's colours and turned silver as one, so the
    // stand and the figure share a scale: the grey stand turns metal and
    // its orange rim, the smallest bright colour, takes the accent.
    silver(painter, rect, |painter, rect| {
        let mut scene = super::scene();
        let around = 32;
        let radius = 1.7;
        let at = |k: usize, y: f32| {
            let t = TAU * k as f32 / around as f32;
            p(t.cos() * radius, y, t.sin() * radius)
        };
        for k in 0..around {
            scene.face(
                vec![at(k, -0.35), at(k + 1, -0.35), at(k + 1, 0.0), at(k, 0.0)],
                p(0.0, -0.17, 0.0),
                Color32::from_gray(120),
            );
        }
        scene.face(
            (0..around).map(|k| at(k, 0.0)).collect(),
            p(0.0, -1.0, 0.0),
            Color32::from_gray(170),
        );
        scene.layer = 0.5;
        scene.line(
            (0..=around).map(|k| at(k, 0.01)).collect(),
            Stroke::new(1.6, Color32::from_rgb(240, 140, 40)),
        );
        scene.layer = 1.0;
        super::gameplay::figure(
            &mut scene,
            Vec3::ZERO,
            Color32::from_gray(200),
            super::gameplay::STANDING,
        );
        scene.paint(painter, rect);
    });
}

/// Face Studio: a rounded head with a face, and its rig's control dots in
/// the accent.
pub(crate) fn draw_face_studio(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let frame = Frame::new(rect);
    let c = frame.at(0.5, 0.5);
    let r = frame.len(0.44);
    smooth_ball(
        painter,
        Rect::from_center_size(c, vec2(r, r) * 2.0 / 0.92),
        &look,
    );
    let ink = crate::theme::mix(look.body, Color32::BLACK, 0.7);
    for x in [-0.36, 0.36] {
        let eye = c + vec2(x * r, -r * 0.12);
        painter.circle_filled(eye, r * 0.12, ink);
        painter.line_segment(
            [
                eye + vec2(-r * 0.18, -r * 0.3),
                eye + vec2(r * 0.18, -r * 0.36),
            ],
            Stroke::new(1.2, ink),
        );
    }
    let smile: Vec<Pos2> = (0..=10)
        .map(|k| {
            let t = PI * (0.15 + 0.7 * k as f32 / 10.0);
            c + vec2(t.cos() * r * 0.45, r * 0.14 + t.sin() * r * 0.3)
        })
        .collect();
    painter.add(Shape::line(smile, Stroke::new(1.3, ink)));
    for d in [
        vec2(-0.55, -0.5),
        vec2(0.55, -0.5),
        vec2(-0.48, 0.34),
        vec2(0.48, 0.34),
        vec2(0.0, 0.66),
    ] {
        painter.circle(c + d * r, 1.9, look.accent, look.edge);
    }
}
