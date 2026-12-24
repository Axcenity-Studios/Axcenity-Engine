//! The World tab's Lights & Sky and Effects pictures: a glowing bulb, sun
//! and cloud over the ground, a speaker sending out sound, sparks off an
//! emitter, a decal's box printing a mark on the ground, a picture with
//! its look changed, and the effect editor's sparks in a studio frame.

use super::super::road_pictures::ground;
use super::parts::{ball, upright};
use super::world::corner_marks;
use super::*;

pub(super) const GOLD: Color32 = Color32::from_rgb(242, 201, 76);
pub(super) const VIOLET: Color32 = Color32::from_rgb(180, 124, 255);
const GLOW: Color32 = Color32::from_rgb(255, 236, 160);
const METAL: Color32 = Color32::from_rgb(150, 156, 164);
const CLOUD: Color32 = Color32::from_rgb(236, 240, 246);
const CABINET: Color32 = Color32::from_rgb(70, 74, 82);
const CONCRETE: Color32 = Color32::from_rgb(178, 180, 182);
const STAIN: Color32 = Color32::from_rgb(70, 66, 62);
const SKY_BLUE: Color32 = Color32::from_rgb(120, 170, 222);
const HILL: Color32 = Color32::from_rgb(92, 150, 80);

/// Light: a bulb glowing, with rays out from it.
pub(crate) fn draw_light(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    upright(&mut scene, Vec3::new(0.0, 0.0, 0.0), 0.42, 0.7, METAL);
    scene.layer = 2.0;
    let centre = Vec3::new(0.0, 1.55, 0.0);
    ball(&mut scene, centre, 0.95, GOLD);
    // Room round the bulb for its rays.
    let room = rect.shrink2(vec2(rect.width() * 0.2, rect.height() * 0.1));
    let middle = scene.projector(room)(centre);
    let r = rect.height() * 0.22;
    painter.circle_filled(middle, r * 1.9, GLOW.gamma_multiply(0.18));
    scene.paint(painter, room);
    let stroke = Stroke::new(2.0, GOLD);
    for k in 0..7 {
        let t = std::f32::consts::PI * (1.0 + k as f32 / 6.0);
        let d = vec2(t.cos(), t.sin());
        painter.line_segment([middle + d * r * 1.35, middle + d * r * 1.85], stroke);
    }
    // A shine on the glass.
    painter.circle_filled(middle + vec2(-r * 0.35, -r * 0.35), r * 0.18, WHITE);
}

/// Sky: the sun behind a cloud, over the ground.
pub(crate) fn draw_sky(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    ground(&mut scene, (-2.6, 2.6), (-2.6, 2.6), 0.9);
    scene.layer = 1.0;
    ball(&mut scene, Vec3::new(-0.8, 3.6, -1.4), 1.0, GOLD);
    scene.layer = 3.0;
    for (at, r) in [
        (Vec3::new(0.0, 2.6, 0.4), 0.9),
        (Vec3::new(0.9, 2.45, 0.6), 0.7),
        (Vec3::new(-0.9, 2.4, 0.5), 0.65),
        (Vec3::new(0.3, 3.2, 0.3), 0.7),
    ] {
        ball(&mut scene, at, r, CLOUD);
        scene.layer += 2.0;
    }
    scene.paint(painter, rect);
}

/// Sound: a speaker sending out waves of sound.
pub(crate) fn draw_sound(painter: &Painter, rect: Rect) {
    let room = rect.with_max_x(rect.max.x - rect.width() * 0.3);
    let mut scene = scene();
    let (low, high) = (Vec3::new(-0.7, 0.0, -0.9), Vec3::new(0.7, 2.6, 0.9));
    scene.cuboid(low, high, CABINET);
    // Two round cones on the front (+x) face.
    scene.layer = 1.0;
    for (y, r) in [(1.75, 0.5), (0.7, 0.34)] {
        let disc: Vec<Vec3> = (0..20)
            .map(|k| {
                let t = std::f32::consts::TAU * k as f32 / 20.0;
                Vec3::new(0.71, y + t.sin() * r, t.cos() * r)
            })
            .collect();
        scene.face(disc, Vec3::new(0.0, y, 0.0), VIOLET);
    }
    let at = scene.projector(room);
    scene.paint(painter, room);
    let mouth = at(Vec3::new(0.7, 1.75, 0.0));
    for k in 1..=3 {
        let r = rect.height() * (0.16 + 0.13 * k as f32);
        let points: Vec<Pos2> = (0..=12)
            .map(|i| {
                let t = -0.75 + 1.5 * i as f32 / 12.0;
                mouth + vec2(t.cos(), t.sin()) * r
            })
            .collect();
        bold_2d(painter, points, VIOLET, false);
    }
}

/// Particles: sparks fountaining up from an emitter.
pub(crate) fn draw_particles(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    upright(&mut scene, Vec3::ZERO, 1.1, 0.35, CABINET);
    let top = Vec3::new(0.0, 0.35, 0.0);
    // An unseen line out to where the sparks reach, so the emitter is
    // drawn small enough to leave them room.
    scene.layer = -5.0;
    scene.line(
        vec![Vec3::new(-2.0, 0.0, -2.0), Vec3::new(2.0, 4.2, 2.0)],
        Stroke::NONE,
    );
    let at = scene.projector(rect);
    scene.paint(painter, rect);
    let from = at(top);
    for k in 0..11u32 {
        let spread = (k as f32 / 10.0 - 0.5) * 2.2;
        let rise = 0.55 + 0.45 * super::super::road_pictures::noise(k + 3);
        let to = from + vec2(spread * rect.width() * 0.22, -rise * rect.height() * 0.78);
        let mid = from.lerp(to, 0.55);
        let size = 1.3 + 1.1 * super::super::road_pictures::noise(k + 30);
        painter.line_segment(
            [mid, to.lerp(mid, 0.35)],
            Stroke::new(1.4, VIOLET.gamma_multiply(0.6)),
        );
        painter.circle_filled(to, size, if k % 3 == 0 { WHITE } else { VIOLET });
    }
    painter.circle_filled(from, 2.2, WHITE);
}

/// Decals: a decal's box above the ground, printing a stain and a crack
/// on it.
pub(crate) fn draw_decals(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    scene.cuboid(
        Vec3::new(-2.6, -0.8, -2.6),
        Vec3::new(2.6, 0.0, 2.6),
        CONCRETE,
    );
    scene.layer = 1.0;
    let blot: Vec<Vec3> = (0..18)
        .map(|k| {
            let t = std::f32::consts::TAU * k as f32 / 18.0;
            let r = 1.15 + 0.25 * (t * 3.0).sin();
            Vec3::new(t.cos() * r * 1.1, 0.01, t.sin() * r)
        })
        .collect();
    scene.mark(blot, Vec3::new(0.0, -1.0, 0.0), STAIN);
    scene.layer = 2.0;
    scene.line(
        vec![
            Vec3::new(-1.4, 0.02, 1.2),
            Vec3::new(-0.6, 0.02, 0.5),
            Vec3::new(-0.1, 0.02, 0.7),
            Vec3::new(0.7, 0.02, -0.2),
            Vec3::new(1.3, 0.02, -0.3),
        ],
        Stroke::new(1.0, Color32::from_rgb(40, 38, 36)),
    );
    scene.layer = 3.0;
    let low = Vec3::new(-1.6, 0.0, -1.6);
    let high = Vec3::new(1.6, 1.6, 1.6);
    box_edges(&mut scene, low, high, Stroke::new(1.8, VIOLET), true);
    bold(
        &mut scene,
        vec![Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.0, 1.0, 0.0)],
        VIOLET,
        true,
    );
    scene.paint(painter, rect);
}

/// Post FX: a picture of a hill under the sky, its right half with the
/// look changed: warmer, brighter and glowing.
pub(crate) fn draw_post_fx(painter: &Painter, rect: Rect) {
    let frame = rect.shrink2(vec2(rect.width() * 0.06, rect.height() * 0.1));
    let half = frame.center().x;
    for (side, warm) in [
        (frame.with_max_x(half), false),
        (frame.with_min_x(half), true),
    ] {
        let grade = |c: Color32| {
            if warm {
                Color32::from_rgb(
                    (c.r() as f32 * 1.25 + 30.0).min(255.0) as u8,
                    (c.g() as f32 * 1.05 + 10.0).min(255.0) as u8,
                    (c.b() as f32 * 0.7) as u8,
                )
            } else {
                c
            }
        };
        let painter = painter.with_clip_rect(side);
        painter.rect_filled(frame, 2.0, grade(SKY_BLUE));
        let sun = frame.left_top() + vec2(frame.width() * 0.72, frame.height() * 0.34);
        if warm {
            painter.circle_filled(sun, frame.height() * 0.3, grade(GOLD).gamma_multiply(0.35));
        }
        painter.circle_filled(sun, frame.height() * 0.16, grade(GOLD));
        // The hill.
        let hill: Vec<Pos2> = (0..=16)
            .map(|k| {
                let t = k as f32 / 16.0;
                pos2(
                    frame.min.x + frame.width() * t,
                    frame.max.y - frame.height() * (0.28 + 0.22 * (t * 3.1).sin().max(0.0)),
                )
            })
            .chain([frame.right_bottom(), frame.left_bottom()])
            .collect();
        let mut mesh = egui::Mesh::default();
        let base = hill.len() as u32 - 1;
        for &p in &hill {
            mesh.colored_vertex(p, grade(HILL));
        }
        for k in 0..base - 2 {
            mesh.add_triangle(base, k, k + 1);
        }
        mesh.add_triangle(base, base - 2, base - 1);
        painter.add(Shape::mesh(mesh));
    }
    painter.line_segment(
        [pos2(half, frame.min.y - 2.0), pos2(half, frame.max.y + 2.0)],
        Stroke::new(1.4, WHITE),
    );
    painter.rect_stroke(frame, 2.0, Stroke::new(1.0, INK), egui::StrokeKind::Outside);
}

/// Effect: the effect editor, sparks in a studio's frame.
pub(crate) fn draw_effect(painter: &Painter, rect: Rect) {
    let inner = rect.shrink2(vec2(rect.width() * 0.16, rect.height() * 0.12));
    draw_particles(painter, inner);
    corner_marks(painter, rect.shrink(1.5), VIOLET);
}
