//! The World tab's Gameplay pictures, in coral: a character, a button to
//! press with its key prompt over it, a spawn pad with its flag, a car.

use super::parts::{ball, upright};
use super::*;

pub(super) const CORAL: Color32 = Color32::from_rgb(235, 111, 111);
const SKIN: Color32 = Color32::from_rgb(232, 186, 150);
const TROUSERS: Color32 = Color32::from_rgb(70, 86, 120);
const PAD: Color32 = Color32::from_rgb(150, 156, 164);
const TYRE: Color32 = Color32::from_rgb(40, 42, 46);
const HUB: Color32 = Color32::from_rgb(190, 194, 200);
const GLASS: Color32 = Color32::from_rgb(150, 196, 230);
const POLE: Color32 = Color32::from_rgb(200, 204, 210);

/// How a figure stands: its stride (legs and arms swing this far, -1 to
/// 1) and how far its arms lift out.
#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub(super) stride: f32,
    pub(super) arms_out: f32,
}

pub(super) const STANDING: Pose = Pose {
    stride: 0.25,
    arms_out: 0.15,
};

/// A blocky figure 4 tall, feet on (0, 0, 0), facing +z: legs, a shirt of
/// `shirt`, arms and a round head.
pub(super) fn figure(scene: &mut Scene, at: Vec3, shirt: Color32, pose: Pose) {
    let layer = scene.layer;
    let swing = pose.stride * 0.6;
    // Legs, the back one first: a toy's proportions, so it reads small.
    for (x, step) in [(-0.3_f32, -swing), (0.3, swing)] {
        scene.cuboid(
            at + Vec3::new(x - 0.24, 0.0, step - 0.24),
            at + Vec3::new(x + 0.24, 1.5, step + 0.24),
            TROUSERS,
        );
    }
    scene.layer = layer + 1.0;
    scene.cuboid(
        at + Vec3::new(-0.62, 1.45, -0.34),
        at + Vec3::new(0.62, 2.85, 0.34),
        shirt,
    );
    scene.layer = layer + 2.0;
    for (x, step) in [(-0.84_f32, swing), (0.84, -swing)] {
        let out = x.signum() * pose.arms_out;
        scene.cuboid(
            at + Vec3::new(x - 0.2 + out, 1.5, step - 0.2),
            at + Vec3::new(x + 0.2 + out, 2.8, step + 0.2),
            shirt,
        );
    }
    scene.layer = layer + 3.0;
    ball(scene, at + Vec3::new(0.0, 3.45, 0.0), 0.62, SKIN);
    scene.layer = layer;
}

/// Character: a figure walking.
pub(super) fn draw_character(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    // Its shadow on the ground.
    let shadow: Vec<Vec3> = (0..16)
        .map(|k| {
            let t = std::f32::consts::TAU * k as f32 / 16.0;
            Vec3::new(t.cos() * 1.0, 0.0, t.sin() * 0.8)
        })
        .collect();
    scene.mark(
        shadow,
        Vec3::new(0.0, -1.0, 0.0),
        Color32::from_rgb(60, 62, 66),
    );
    scene.layer = 1.0;
    figure(&mut scene, Vec3::ZERO, CORAL, STANDING);
    scene.paint(painter, rect);
}

/// Interact: a big button on a post, and the key to press over it.
pub(super) fn draw_interact(painter: &Painter, rect: Rect) {
    let room = rect.with_min_y(rect.min.y + rect.height() * 0.3);
    let mut scene = scene();
    scene.cuboid(Vec3::new(-0.6, 0.0, -0.6), Vec3::new(0.6, 1.6, 0.6), PAD);
    scene.layer = 1.0;
    upright(&mut scene, Vec3::new(0.0, 1.6, 0.0), 0.48, 0.3, CORAL);
    let at = scene.projector(room);
    scene.paint(painter, room);
    // The prompt: a key cap with E on it, pointing down at the button.
    let tip = at(Vec3::new(0.0, 2.1, 0.0)) - vec2(0.0, 2.0);
    let size = rect.height() * 0.34;
    let key = Rect::from_center_size(tip - vec2(0.0, size * 0.75), vec2(size, size));
    painter.add(Shape::convex_polygon(
        vec![
            tip,
            tip + vec2(-size * 0.22, -size * 0.3),
            tip + vec2(size * 0.22, -size * 0.3),
        ],
        WHITE,
        Stroke::NONE,
    ));
    painter.rect_filled(key, 2.5, WHITE);
    painter.rect_stroke(key, 2.5, Stroke::new(1.0, INK), egui::StrokeKind::Inside);
    painter.text(
        key.center(),
        egui::Align2::CENTER_CENTER,
        "E",
        egui::FontId::proportional(size * 0.72),
        INK,
    );
}

/// Spawn: a round pad with a flag standing on it.
pub(super) fn draw_spawn(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    upright(&mut scene, Vec3::ZERO, 1.6, 0.22, PAD);
    scene.layer = 2.0;
    let ring: Vec<Vec3> = (0..=32)
        .map(|k| {
            let t = std::f32::consts::TAU * k as f32 / 32.0;
            Vec3::new(t.cos() * 1.15, 0.23, t.sin() * 1.15)
        })
        .collect();
    bold(&mut scene, ring, CORAL, false);
    scene.layer = 3.0;
    upright(&mut scene, Vec3::new(0.0, 0.22, 0.0), 0.07, 3.0, POLE);
    scene.layer = 5.0;
    // The flag, flying toward +x.
    let top = 3.2;
    scene.face(
        vec![
            Vec3::new(0.05, top, 0.0),
            Vec3::new(1.4, top - 0.45, 0.0),
            Vec3::new(0.05, top - 0.95, 0.0),
        ],
        Vec3::new(0.5, top - 0.5, -1.0),
        CORAL,
    );
    scene.paint(painter, rect);
}

/// Vehicle: a car.
pub(super) fn draw_vehicle(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    // Long along x, so its side shows.
    scene.cuboid(
        Vec3::new(-2.0, 0.45, -0.9),
        Vec3::new(2.0, 1.25, 0.9),
        CORAL,
    );
    scene.layer = 1.0;
    let cabin = [
        Vec3::new(-1.1, 1.25, -0.8),
        Vec3::new(0.9, 1.25, -0.8),
        Vec3::new(0.55, 2.0, -0.75),
        Vec3::new(-0.8, 2.0, -0.75),
    ];
    let near = cabin.map(|p| Vec3::new(p.x, p.y, -p.z));
    let inside = Vec3::new(0.0, 1.6, 0.0);
    scene.face(near.to_vec(), inside, GLASS);
    scene.face(cabin.to_vec(), inside, GLASS);
    scene.face(vec![cabin[2], cabin[3], near[3], near[2]], inside, CORAL);
    scene.face(vec![cabin[1], cabin[2], near[2], near[1]], inside, GLASS);
    scene.face(vec![cabin[0], cabin[3], near[3], near[0]], inside, GLASS);
    // Pillars between the windows on the near side.
    scene.layer = 2.0;
    scene.line(
        vec![Vec3::new(-0.1, 1.25, 0.81), Vec3::new(-0.1, 2.0, 0.76)],
        Stroke::new(1.6, CORAL),
    );
    for x in [-1.3, 1.3] {
        for z in [0.92, -0.92] {
            // The far wheels under the body, the near ones over it.
            scene.layer = if z < 0.0 { -2.0 } else { 3.0 };
            wheel(&mut scene, Vec3::new(x, 0.45, z));
        }
    }
    scene.paint(painter, rect);
}

/// A wheel on its side, its axle along z.
pub(super) fn wheel(scene: &mut Scene, centre: Vec3) {
    let around = 16;
    let (r, w) = (0.45, 0.22);
    let side = centre.z.signum();
    let at = |k: usize, z: f32, radius: f32| {
        let t = std::f32::consts::TAU * k as f32 / around as f32;
        centre + Vec3::new(t.cos() * radius, t.sin() * radius, z)
    };
    for k in 0..around {
        scene.mark(
            vec![at(k, -w, r), at(k + 1, -w, r), at(k + 1, w, r), at(k, w, r)],
            centre,
            TYRE,
        );
    }
    let outer = side * w;
    scene.face((0..around).map(|k| at(k, outer, r)).collect(), centre, TYRE);
    let layer = scene.layer;
    scene.layer = layer + 1.0;
    scene.mark(
        (0..around)
            .map(|k| at(k, outer + side * 0.01, r * 0.5))
            .collect(),
        centre,
        HUB,
    );
    scene.layer = layer;
}
