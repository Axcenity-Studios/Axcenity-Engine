//! The Transport mode's pictures (Paul 2026-12-29: a tab for each kind of
//! transport): a train on its rails, a metro car, a line with its stops, a
//! city bus, a level crossing's crossbuck, a traffic signal and a wheel,
//! in the same small-model look as the rest of the ribbon.

use super::gameplay::{CORAL, wheel};
use super::*;

fn p(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const STEEL: Color32 = Color32::from_rgb(150, 156, 166);
const SLEEPER: Color32 = Color32::from_rgb(120, 98, 80);
const GLASS: Color32 = Color32::from_rgb(150, 196, 230);
const BODY: Color32 = Color32::from_rgb(210, 214, 222);
const DARK: Color32 = Color32::from_rgb(60, 64, 72);

/// Two rails on their sleepers along x, under a vehicle.
fn rails(scene: &mut Scene) {
    for k in 0..5 {
        let x = -1.8 + k as f32 * 0.9;
        scene.cuboid(p(x - 0.15, 0.0, -1.0), p(x + 0.15, 0.1, 1.0), SLEEPER);
    }
    scene.layer = 0.5;
    for z in [-0.6, 0.6] {
        scene.cuboid(p(-2.2, 0.1, z - 0.06), p(2.2, 0.22, z + 0.06), STEEL);
    }
}

/// Train: a regional train's car on its rails, a row of windows and the
/// accent's stripe.
pub(crate) fn draw_train(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = scene();
    rails(&mut scene);
    scene.layer = 1.0;
    scene.cuboid(p(-2.0, 0.3, -0.8), p(1.6, 1.7, 0.8), BODY);
    // Its sloped nose.
    scene.face(
        vec![
            p(1.6, 0.3, 0.8),
            p(2.1, 0.3, 0.8),
            p(2.1, 1.0, 0.8),
            p(1.6, 1.7, 0.8),
        ],
        p(1.8, 1.0, 0.0),
        BODY,
    );
    scene.face(
        vec![
            p(2.1, 0.3, -0.8),
            p(2.1, 0.3, 0.8),
            p(2.1, 1.0, 0.8),
            p(2.1, 1.0, -0.8),
        ],
        p(1.8, 1.0, 0.0),
        BODY,
    );
    scene.face(
        vec![
            p(2.1, 1.0, -0.8),
            p(2.1, 1.0, 0.8),
            p(1.6, 1.7, 0.8),
            p(1.6, 1.7, -0.8),
        ],
        p(1.8, 1.0, 0.0),
        GLASS,
    );
    scene.layer = 2.0;
    for k in 0..3 {
        let x = -1.7 + k as f32 * 1.05;
        scene.face(
            vec![
                p(x, 1.05, 0.81),
                p(x + 0.75, 1.05, 0.81),
                p(x + 0.75, 1.5, 0.81),
                p(x, 1.5, 0.81),
            ],
            p(x, 1.2, 0.0),
            GLASS,
        );
    }
    scene.face(
        vec![
            p(-2.0, 0.6, 0.81),
            p(2.0, 0.6, 0.81),
            p(2.0, 0.75, 0.81),
            p(-2.0, 0.75, 0.81),
        ],
        p(0.0, 0.7, 0.0),
        look.accent,
    );
    scene.paint(painter, rect);
}

/// Metro: a boxy metro car on its rails, wide doors and the accent's band.
pub(crate) fn draw_metro(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = scene();
    rails(&mut scene);
    scene.layer = 1.0;
    scene.cuboid(p(-2.0, 0.3, -0.8), p(2.0, 1.8, 0.8), BODY);
    scene.layer = 2.0;
    // Two pairs of doors, glass in their tops, on the near side.
    for x in [-1.1, 0.7] {
        scene.face(
            vec![
                p(x, 0.35, 0.81),
                p(x + 0.5, 0.35, 0.81),
                p(x + 0.5, 1.6, 0.81),
                p(x, 1.6, 0.81),
            ],
            p(x, 1.0, 0.0),
            STEEL,
        );
        scene.layer = 3.0;
        scene.face(
            vec![
                p(x + 0.06, 1.0, 0.82),
                p(x + 0.44, 1.0, 0.82),
                p(x + 0.44, 1.5, 0.82),
                p(x + 0.06, 1.5, 0.82),
            ],
            p(x, 1.2, 0.0),
            GLASS,
        );
        scene.layer = 2.0;
    }
    scene.face(
        vec![
            p(-0.45, 1.05, 0.81),
            p(0.55, 1.05, 0.81),
            p(0.55, 1.5, 0.81),
            p(-0.45, 1.5, 0.81),
        ],
        p(0.0, 1.2, 0.0),
        GLASS,
    );
    scene.face(
        vec![
            p(-2.0, 1.62, 0.81),
            p(2.0, 1.62, 0.81),
            p(2.0, 1.75, 0.81),
            p(-2.0, 1.75, 0.81),
        ],
        p(0.0, 1.7, 0.0),
        look.accent,
    );
    scene.paint(painter, rect);
}

/// Line: a route in the accent with three stops on it, the middle one a
/// station disc, in 2D like a map.
pub(crate) fn draw_line(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let side = rect.width().min(rect.height());
    let at = |x: f32, y: f32| {
        egui::pos2(
            rect.center().x + (x - 0.5) * side,
            rect.center().y + (y - 0.5) * side,
        )
    };
    let route = [at(0.08, 0.78), at(0.35, 0.78), at(0.62, 0.3), at(0.92, 0.3)];
    painter.add(Shape::line(
        route.to_vec(),
        Stroke::new(side * 0.09, look.accent),
    ));
    for (k, stop) in [at(0.12, 0.78), at(0.49, 0.54), at(0.88, 0.3)]
        .into_iter()
        .enumerate()
    {
        let r = if k == 1 { side * 0.11 } else { side * 0.08 };
        painter.circle_filled(stop, r, look.body);
        painter.circle_stroke(stop, r, Stroke::new(side * 0.035, look.edge.color));
    }
}

/// Bus: a city bus, long along x, its row of windows and two wheels a side.
pub(crate) fn draw_bus(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = scene();
    scene.cuboid(p(-2.2, 0.35, -0.85), p(2.2, 1.9, 0.85), BODY);
    scene.layer = 1.0;
    scene.face(
        vec![
            p(-1.9, 1.05, 0.86),
            p(2.15, 1.05, 0.86),
            p(2.15, 1.7, 0.86),
            p(-1.9, 1.7, 0.86),
        ],
        p(0.0, 1.3, 0.0),
        GLASS,
    );
    scene.face(
        vec![
            p(2.21, 0.9, -0.8),
            p(2.21, 0.9, 0.8),
            p(2.21, 1.8, 0.8),
            p(2.21, 1.8, -0.8),
        ],
        p(1.8, 1.3, 0.0),
        GLASS,
    );
    scene.face(
        vec![
            p(-2.2, 0.5, 0.86),
            p(2.2, 0.5, 0.86),
            p(2.2, 0.7, 0.86),
            p(-2.2, 0.7, 0.86),
        ],
        p(0.0, 0.6, 0.0),
        look.accent,
    );
    for x in [-1.3, 1.4] {
        for z in [0.9, -0.9] {
            scene.layer = if z < 0.0 { -2.0 } else { 3.0 };
            wheel(&mut scene, p(x, 0.42, z));
        }
    }
    scene.paint(painter, rect);
}

/// Crossing: a level crossing's crossbuck on its post, its lights under it.
pub(crate) fn draw_crossing(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    scene.cuboid(p(-0.14, 0.0, -0.14), p(0.14, 3.0, 0.14), STEEL);
    scene.layer = 1.0;
    for lean in [1.0_f32, -1.0] {
        let (dx, dy) = (0.85, 0.5 * lean);
        let (w, c) = (0.26, p(0.0, 2.6, 0.16));
        let along = Vec3::new(dx, dy, 0.0).normalize();
        let across = Vec3::new(-along.y, along.x, 0.0) * w;
        let a = c - along * 1.0;
        let b = c + along * 1.0;
        scene.face(
            vec![a - across, b - across, b + across, a + across],
            p(0.0, 2.6, -1.0),
            BODY,
        );
        scene.layer = 1.5;
    }
    scene.layer = 2.0;
    scene.cuboid(p(-0.7, 1.55, 0.05), p(0.7, 1.7, 0.2), DARK);
    for x in [-0.55, 0.55] {
        scene.cuboid(p(x - 0.2, 1.4, 0.15), p(x + 0.2, 1.85, 0.3), CORAL);
    }
    scene.paint(painter, rect);
}

/// Signals: a traffic signal head on its pole, the accent's light lit.
pub(crate) fn draw_signal(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = scene();
    scene.cuboid(p(-0.15, 0.0, -0.15), p(0.15, 2.0, 0.15), STEEL);
    scene.layer = 1.0;
    scene.cuboid(p(-0.6, 1.6, -0.35), p(0.6, 3.4, 0.35), DARK);
    scene.layer = 2.0;
    let lights = [
        (3.0, Color32::from_rgb(90, 40, 40)),
        (2.45, Color32::from_rgb(100, 86, 40)),
        (1.9, look.accent),
    ];
    for (y, color) in lights {
        scene.face(
            vec![
                p(-0.2, y - 0.2, 0.26),
                p(0.2, y - 0.2, 0.26),
                p(0.2, y + 0.2, 0.26),
                p(-0.2, y + 0.2, 0.26),
            ],
            p(0.0, y, 0.0),
            color,
        );
    }
    scene.paint(painter, rect);
}

/// Wheel: one wheel, for building a vehicle of your own.
pub(crate) fn draw_wheel(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    wheel(&mut scene, p(0.0, 0.9, 0.0));
    scene.paint(painter, rect);
}

/// Station: a platform beside the track with a canopy on two posts.
pub(crate) fn draw_station(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = scene();
    rails(&mut scene);
    scene.layer = 1.0;
    scene.cuboid(p(-2.2, 0.0, -2.0), p(2.2, 0.5, -1.15), BODY);
    scene.layer = 1.5;
    scene.cuboid(p(-2.2, 0.5, -1.25), p(2.2, 0.56, -1.15), look.accent);
    scene.layer = 2.0;
    for x in [-1.4, 1.4] {
        scene.cuboid(p(x - 0.07, 0.5, -1.8), p(x + 0.07, 2.1, -1.66), STEEL);
    }
    scene.layer = 3.0;
    scene.cuboid(p(-2.0, 2.1, -2.0), p(2.0, 2.25, -1.0), DARK);
    scene.paint(painter, rect);
}

/// Ferry: a double-ended car ferry afloat, its bridge in the middle.
pub(crate) fn draw_ferry(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = scene();
    let water = crate::theme::mix(look.glass, Color32::BLACK, 0.2);
    scene.face(
        vec![
            p(-2.4, 0.0, -1.4),
            p(2.4, 0.0, -1.4),
            p(2.4, 0.0, 1.4),
            p(-2.4, 0.0, 1.4),
        ],
        p(0.0, -1.0, 0.0),
        water,
    );
    scene.layer = 1.0;
    scene.cuboid(p(-2.1, 0.0, -0.8), p(2.1, 0.6, 0.8), BODY);
    scene.layer = 1.5;
    scene.cuboid(p(-2.1, 0.6, -0.8), p(2.1, 0.75, 0.8), DARK);
    scene.layer = 2.0;
    scene.cuboid(p(-0.5, 0.75, -0.6), p(0.5, 1.6, 0.6), BODY);
    scene.layer = 3.0;
    scene.face(
        vec![
            p(-0.45, 1.2, 0.61),
            p(0.45, 1.2, 0.61),
            p(0.45, 1.5, 0.61),
            p(-0.45, 1.5, 0.61),
        ],
        p(0.0, 1.3, 0.0),
        GLASS,
    );
    scene.face(
        vec![
            p(-2.1, 0.3, 0.81),
            p(2.1, 0.3, 0.81),
            p(2.1, 0.42, 0.81),
            p(-2.1, 0.42, 0.81),
        ],
        p(0.0, 0.3, 0.0),
        look.accent,
    );
    scene.paint(painter, rect);
}

/// Ferry slip: a quay with its ramp reaching down over the water.
pub(crate) fn draw_slip(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = scene();
    let water = crate::theme::mix(look.glass, Color32::BLACK, 0.2);
    scene.face(
        vec![
            p(-0.4, 0.0, -1.4),
            p(2.4, 0.0, -1.4),
            p(2.4, 0.0, 1.4),
            p(-0.4, 0.0, 1.4),
        ],
        p(1.0, -1.0, 0.0),
        water,
    );
    scene.layer = 1.0;
    scene.cuboid(p(-2.4, 0.0, -1.4), p(-0.4, 0.9, 1.4), BODY);
    scene.layer = 2.0;
    let (low, high) = (0.35, 0.9);
    scene.face(
        vec![
            p(-0.4, high, -0.7),
            p(1.8, low, -0.7),
            p(1.8, low, 0.7),
            p(-0.4, high, 0.7),
        ],
        p(0.6, 0.0, 0.0),
        STEEL,
    );
    scene.layer = 3.0;
    scene.line(
        vec![p(-0.4, high + 0.02, 0.0), p(1.8, low + 0.02, 0.0)],
        Stroke::new(1.6, look.accent),
    );
    scene.paint(painter, rect);
}

/// Bus stop: a glass shelter on its pad, a bench in it and the stop's sign
/// beside it with the accent's disc.
pub(crate) fn draw_bus_stop(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = scene();
    scene.cuboid(p(-2.2, 0.0, -1.0), p(2.2, 0.15, 1.0), BODY);
    scene.layer = 1.0;
    // The back and the roof, the glass between its posts.
    scene.face(
        vec![
            p(-1.6, 0.15, -0.7),
            p(0.9, 0.15, -0.7),
            p(0.9, 2.2, -0.7),
            p(-1.6, 2.2, -0.7),
        ],
        p(-0.3, 1.0, 1.0),
        GLASS,
    );
    for x in [-1.6, 0.9] {
        scene.cuboid(p(x - 0.06, 0.15, -0.76), p(x + 0.06, 2.2, -0.64), STEEL);
    }
    scene.layer = 2.0;
    scene.cuboid(p(-1.75, 2.2, -0.85), p(1.05, 2.35, 0.25), DARK);
    scene.cuboid(p(-1.3, 0.6, -0.6), p(0.6, 0.72, -0.3), STEEL);
    // The sign on its pole.
    scene.layer = 3.0;
    scene.cuboid(p(1.6, 0.15, 0.3), p(1.7, 2.4, 0.4), STEEL);
    scene.layer = 4.0;
    scene.cuboid(p(1.35, 2.0, 0.42), p(1.95, 2.6, 0.48), look.accent);
    scene.paint(painter, rect);
}

/// Metro station: an underground platform beside the track, under the
/// tunnel's curved roof, with stairs coming down to it.
pub(crate) fn draw_metro_station(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = scene();
    rails(&mut scene);
    scene.layer = 1.0;
    scene.cuboid(p(-2.2, 0.0, -2.0), p(2.2, 0.5, -1.15), BODY);
    scene.layer = 1.5;
    scene.cuboid(p(-2.2, 0.5, -1.25), p(2.2, 0.56, -1.15), look.accent);
    // Stairs down onto the platform at its back.
    scene.layer = 2.0;
    for k in 0..4 {
        let y = 0.5 + k as f32 * 0.35;
        let x = -0.6 - k as f32 * 0.35;
        scene.cuboid(p(x - 0.35, y, -2.0), p(x, y + 0.35, -1.55), STEEL);
    }
    // The tunnel's vault over it all, seen end on.
    scene.layer = 3.0;
    let arc: Vec<Vec3> = (0..=12)
        .map(|k| {
            let t = std::f32::consts::PI * k as f32 / 12.0;
            p(2.2, 0.1 + t.sin() * 2.6, -0.55 - t.cos() * 1.75)
        })
        .collect();
    scene.line(arc, Stroke::new(2.6, DARK));
    scene.paint(painter, rect);
}

/// Parked airliner: a twin jet on the apron, side on, its swept wings,
/// fin and engines, a row of windows and a set of stairs at its door.
pub(crate) fn draw_airliner(painter: &Painter, rect: Rect) {
    let look = look(painter);
    let mut scene = scene();
    let apron = crate::theme::mix(BODY, Color32::BLACK, 0.45);
    scene.face(
        vec![
            p(-2.5, 0.0, -1.5),
            p(2.5, 0.0, -1.5),
            p(2.5, 0.0, 1.5),
            p(-2.5, 0.0, 1.5),
        ],
        p(0.0, -1.0, 0.0),
        apron,
    );
    // The far wing, swept back (towards -x) from the body.
    let wing = |scene: &mut Scene, side: f32| {
        scene.face(
            vec![
                p(0.5, 0.42, side * 0.3),
                p(-0.3, 0.42, side * 0.3),
                p(-1.0, 0.5, side * 1.45),
                p(-0.6, 0.5, side * 1.45),
            ],
            p(0.0, -1.0, side * 0.5),
            BODY,
        );
    };
    scene.layer = 0.5;
    wing(&mut scene, -1.0);
    scene.layer = 1.0;
    // The body, its nose (+x) tapering and its tail rising.
    scene.cuboid(p(-1.7, 0.35, -0.3), p(1.6, 0.95, 0.3), BODY);
    scene.face(
        vec![p(1.6, 0.35, 0.3), p(2.2, 0.5, 0.0), p(1.6, 0.95, 0.3)],
        p(1.6, 0.65, 0.0),
        BODY,
    );
    scene.face(
        vec![p(1.6, 0.95, 0.3), p(2.2, 0.5, 0.0), p(1.6, 0.95, -0.3)],
        p(1.6, 0.65, 0.0),
        BODY,
    );
    scene.face(
        vec![p(-1.7, 0.6, 0.3), p(-2.3, 0.9, 0.0), p(-1.7, 0.95, 0.3)],
        p(-1.7, 0.75, 0.0),
        BODY,
    );
    scene.layer = 1.5;
    // The windscreen and a row of windows along its near side.
    scene.face(
        vec![
            p(1.7, 0.75, 0.24),
            p(1.95, 0.66, 0.14),
            p(1.95, 0.72, 0.12),
            p(1.7, 0.84, 0.22),
        ],
        p(1.6, 0.65, 0.0),
        DARK,
    );
    scene.face(
        vec![
            p(-1.4, 0.72, 0.31),
            p(1.3, 0.72, 0.31),
            p(1.3, 0.8, 0.31),
            p(-1.4, 0.8, 0.31),
        ],
        p(0.0, 0.65, 0.0),
        GLASS,
    );
    // The fin.
    scene.layer = 2.0;
    scene.face(
        vec![
            p(-1.5, 0.95, 0.0),
            p(-2.3, 0.95, 0.0),
            p(-2.5, 1.9, 0.0),
            p(-2.15, 1.9, 0.0),
        ],
        p(-1.9, 1.3, -1.0),
        BODY,
    );
    // The near wing and its engine under it.
    scene.layer = 2.5;
    wing(&mut scene, 1.0);
    scene.layer = 3.0;
    scene.cuboid(p(0.05, 0.2, 0.62), p(0.75, 0.42, 0.86), STEEL);
    // The stairs at the front door, in the accent.
    scene.layer = 3.5;
    scene.face(
        vec![
            p(1.05, 0.0, 0.35),
            p(1.35, 0.0, 0.35),
            p(1.35, 0.42, 0.35),
            p(1.05, 0.42, 0.35),
        ],
        p(1.2, 0.2, 0.0),
        look.accent,
    );
    scene.face(
        vec![
            p(1.05, 0.42, 0.35),
            p(1.35, 0.42, 0.35),
            p(1.35, 0.0, 1.0),
            p(1.05, 0.0, 1.0),
        ],
        p(1.2, -1.0, 0.3),
        look.accent,
    );
    scene.paint(painter, rect);
}
