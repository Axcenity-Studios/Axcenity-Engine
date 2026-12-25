//! The Parts group's pictures: each part shape as a blue solid, lit from
//! the back left. Round ones are many unoutlined facets with their outline
//! drawn round the edge, so they shade smoothly.

use axcenity_core::PartType;

use super::*;

/// The darker metal of a wedge's upright sides, so its slope reads as the
/// top.
fn side(look: &Look) -> Color32 {
    crate::theme::mix(look.body, Color32::BLACK, 0.2)
}

/// The shape's picture, fitted into `rect`.
pub(crate) fn draw_part(painter: &Painter, rect: Rect, shape: PartType) {
    // Round shapes are shaded smoothly in 2D (light from the top left, as
    // the 3D faces are lit); the flat ones are 3D blocks.
    let look = look(painter);
    let room = rect.shrink2(vec2(0.0, rect.height() * 0.04));
    match shape {
        PartType::Ball => smooth_ball(painter, room, &look),
        PartType::Cylinder => smooth_cylinder(painter, room, &look),
        PartType::Capsule => smooth_capsule(painter, room, &look),
        PartType::CornerWedge => corner_wedge(painter, room.shrink(rect.height() * 0.04), &look),
        PartType::Block | PartType::Wedge => {
            let mut scene = metal_scene(&look);
            if shape == PartType::Wedge {
                wedge(&mut scene, &look);
            } else {
                metal(&mut scene, &look, Vec3::splat(-1.0), Vec3::splat(1.0));
            }
            scene.paint(painter, room.shrink(rect.height() * 0.04));
        }
    }
}

fn edge() -> Stroke {
    Stroke::new(0.7, INK.gamma_multiply(0.85))
}

/// The eye's right and up, for outlines drawn round round things.
fn eye_axes() -> (Vec3, Vec3) {
    let eye = Vec3::new(0.78, 0.8, 1.0).normalize();
    let right = Vec3::Y.cross(eye).normalize();
    (right, eye.cross(right))
}

/// A ball of facets in `color`, with its rim outlined.
pub(super) fn ball(scene: &mut Scene, centre: Vec3, radius: f32, color: Color32) {
    let rings = 10;
    let around = 18;
    let at = |ring: usize, k: usize| {
        let lat = std::f32::consts::PI * (ring as f32 / rings as f32 - 0.5);
        let lon = std::f32::consts::TAU * k as f32 / around as f32;
        centre + radius * Vec3::new(lat.cos() * lon.cos(), lat.sin(), lat.cos() * lon.sin())
    };
    for ring in 0..rings {
        for k in 0..around {
            let points = vec![
                at(ring, k),
                at(ring, k + 1),
                at(ring + 1, k + 1),
                at(ring + 1, k),
            ];
            scene.mark(points, centre, color);
        }
    }
    rim(scene, centre, radius, 0.0, std::f32::consts::TAU);
}

/// The outline of a ball's edge as the eye sees it, from `start` to `end`
/// radians round (0 = right, turning up).
fn rim(scene: &mut Scene, centre: Vec3, radius: f32, start: f32, end: f32) {
    let (right, up) = eye_axes();
    let points = (0..=32)
        .map(|k| {
            let t = start + (end - start) * k as f32 / 32.0;
            centre + radius * (right * t.cos() + up * t.sin())
        })
        .collect();
    let layer = scene.layer;
    scene.layer = layer + 1.0;
    scene.line(points, edge());
    scene.layer = layer;
}

/// A standing cylinder in `color` on `base` (the middle of its bottom),
/// `radius` round and `height` high, with an outlined top and its sides'
/// edge drawn.
pub(super) fn upright(scene: &mut Scene, base: Vec3, radius: f32, height: f32, color: Color32) {
    let around = 28;
    let middle = base + Vec3::Y * height / 2.0;
    let at = |k: usize, y: f32| {
        let t = std::f32::consts::TAU * k as f32 / around as f32;
        base + Vec3::new(t.cos() * radius, y, t.sin() * radius)
    };
    for k in 0..around {
        scene.mark(
            vec![at(k, 0.0), at(k + 1, 0.0), at(k + 1, height), at(k, height)],
            middle,
            color,
        );
    }
    scene.face((0..around).map(|k| at(k, height)).collect(), middle, color);
    sides(scene, base, radius, height);
}

/// The edge of a standing round side on `base`, `height` high: its two
/// upright silhouette lines and the front of its bottom.
fn sides(scene: &mut Scene, base: Vec3, radius: f32, height: f32) {
    let (low, high) = (0.0, height);
    let (right, _) = eye_axes();
    let side = Vec3::new(right.x, 0.0, right.z).normalize() * radius;
    let layer = scene.layer;
    scene.layer = layer + 1.0;
    for s in [side, -side] {
        scene.line(
            vec![base + s + Vec3::Y * low, base + s + Vec3::Y * high],
            edge(),
        );
    }
    // The bottom's front half: from one silhouette round the front to the
    // other.
    let start = side.z.atan2(side.x);
    let bottom = (0..=20)
        .map(|k| {
            let t = start + std::f32::consts::PI * k as f32 / 20.0;
            base + Vec3::new(t.cos() * radius, low, t.sin() * radius)
        })
        .collect();
    scene.line(bottom, edge());
    scene.layer = layer;
}

/// A wedge: a ramp climbing away from us, its triangular side on the
/// right in a darker shade so the slope reads as the top.
fn wedge(scene: &mut Scene, look: &Look) {
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let (x0, x1, y0, y1, z0, z1) = (-0.8, 0.8, -0.85, 0.85, -1.25, 1.25);
    let inside = Vec3::new(0.0, -0.3, -0.4);
    let side = side(look);
    for x in [x0, x1] {
        scene.face(vec![p(x, y0, z0), p(x, y1, z0), p(x, y0, z1)], inside, side);
    }
    // The slope, from the high back edge down to the low front one.
    scene.face(
        vec![p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z1), p(x0, y0, z1)],
        inside,
        look.body,
    );
    scene.face(
        vec![p(x0, y0, z0), p(x1, y0, z0), p(x1, y1, z0), p(x0, y1, z0)],
        inside,
        side,
    );
    scene.face(
        vec![p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)],
        inside,
        side,
    );
    shine(
        scene,
        look,
        vec![p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z1)],
    );
}

/// A corner wedge: its peak over the back right corner, seen from a
/// little higher than the other parts so its upright side and both its
/// slopes show, the upright side darker.
fn corner_wedge(painter: &Painter, rect: Rect, look: &Look) {
    let mut scene = Scene::new(Vec3::new(0.8, 1.45, 1.0), Vec3::new(-0.35, 1.0, 0.6))
        .seamless()
        .finish(super::super::option_pictures::Finish {
            edge: look.edge,
            sheen: 0.28,
        });
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let peak = p(1.0, 1.0, -1.0);
    let base = [
        p(-1.0, -1.0, -1.0),
        p(1.0, -1.0, -1.0),
        p(1.0, -1.0, 1.0),
        p(-1.0, -1.0, 1.0),
    ];
    let inside = Vec3::new(0.5, -0.5, -0.5);
    scene.face(base.to_vec(), inside, side(look));
    for k in 0..4 {
        // The two faces through the peak's corner stand upright.
        let upright = k == 0 || k == 1;
        let color = if upright { side(look) } else { look.body };
        scene.face(vec![base[k], base[(k + 1) % 4], peak], inside, color);
    }
    shine(
        &mut scene,
        look,
        vec![p(-1.0, -1.0, 1.0), peak, p(1.0, -1.0, 1.0)],
    );
    shine(&mut scene, look, vec![peak, p(1.0, -1.0, -1.0)]);
    scene.paint(painter, rect);
}

/// A light edge line, as the sheet's bevels.
fn shine(scene: &mut Scene, look: &Look, points: Vec<Vec3>) {
    let layer = scene.layer;
    scene.layer = layer + 0.5;
    scene.line(points, look.shine);
    scene.layer = layer;
}

// ------------------------------------------------------ smooth round parts

/// Toward the light in 2D view space (x right, y down, z toward the eye).
fn light() -> Vec3 {
    Vec3::new(-0.5, -0.6, 0.65).normalize()
}

/// `color` lit on a surface facing `normal` (view space): diffuse plus a
/// small highlight.
fn lit(color: Color32, normal: Vec3) -> Color32 {
    let l = light();
    let diffuse = normal.dot(l).max(0.0);
    let half = (l + Vec3::Z).normalize();
    let spec = normal.dot(half).max(0.0).powf(24.0) * 0.45;
    let k = 0.5 + 0.55 * diffuse;
    let channel = |c: u8| ((c as f32 * k) + 255.0 * spec).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(channel(color.r()), channel(color.g()), channel(color.b()))
}

/// A smoothly shaded shape between `top(x)` and `bottom(x)` for x from
/// `-half` to `half` round `centre_x`, each point coloured by `normal`.
fn shaded(
    painter: &Painter,
    centre_x: f32,
    half: f32,
    top: impl Fn(f32) -> f32,
    bottom: impl Fn(f32) -> f32,
    normal: impl Fn(f32, f32) -> Vec3,
    color: Color32,
) {
    let (columns, rows) = (28u32, 14u32);
    let mut mesh = egui::Mesh::default();
    for i in 0..=columns {
        let x = -half + 2.0 * half * i as f32 / columns as f32;
        let (y0, y1) = (top(x), bottom(x));
        for j in 0..=rows {
            let y = y0 + (y1 - y0) * j as f32 / rows as f32;
            mesh.colored_vertex(pos2(centre_x + x, y), lit(color, normal(x, y)));
        }
    }
    let row = rows + 1;
    for i in 0..columns {
        for j in 0..rows {
            let a = i * row + j;
            mesh.add_triangle(a, a + row, a + 1);
            mesh.add_triangle(a + 1, a + row, a + row + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// The outline round a shape between `top(x)` and `bottom(x)`.
fn silhouette(
    painter: &Painter,
    centre_x: f32,
    half: f32,
    top: impl Fn(f32) -> f32,
    bottom: impl Fn(f32) -> f32,
    edge: Stroke,
) {
    let n = 32;
    let xs = (0..=n).map(|k| -half + 2.0 * half * k as f32 / n as f32);
    let mut ring: Vec<Pos2> = xs.clone().map(|x| pos2(centre_x + x, top(x))).collect();
    ring.extend(xs.rev().map(|x| pos2(centre_x + x, bottom(x))));
    ring.push(ring[0]);
    painter.add(Shape::line(ring, edge));
}

fn round(x: f32, r: f32) -> f32 {
    (r * r - x * x).max(0.0).sqrt()
}

/// Sphere: a ball shaded smoothly with a highlight.
pub(super) fn smooth_ball(painter: &Painter, rect: Rect, look: &Look) {
    let r = rect.height().min(rect.width()) * 0.46;
    let c = rect.center();
    let top = |x: f32| c.y - round(x, r);
    let bottom = |x: f32| c.y + round(x, r);
    let normal = |x: f32, y: f32| {
        let (u, v) = (x / r, (y - c.y) / r);
        Vec3::new(u, v, (1.0 - u * u - v * v).max(0.0).sqrt())
    };
    shaded(painter, c.x, r, top, bottom, normal, look.body);
    painter.circle_stroke(c, r, look.edge);
}

/// How flat a level circle looks from the pictures' eye: the eye is about
/// 33 degrees up.
const ELLIPSE: f32 = 0.54;

/// Cylinder: standing, its side shaded round, its top a light ellipse.
pub(super) fn smooth_cylinder(painter: &Painter, rect: Rect, look: &Look) {
    let a = rect.width().min(rect.height() * 1.05) * 0.4;
    let b = a * ELLIPSE;
    let c = rect.center();
    let height = rect.height() - 2.0 * b - 2.0;
    let (top_y, bottom_y) = (c.y - height / 2.0, c.y + height / 2.0);
    let side_top = |x: f32| top_y + b * round(x / a, 1.0);
    let side_bottom = |x: f32| bottom_y + b * round(x / a, 1.0);
    let normal = |x: f32, _y: f32| {
        let u = x / a;
        Vec3::new(u, 0.0, round(u, 1.0))
    };
    shaded(painter, c.x, a, side_top, side_bottom, normal, look.body);
    // The top: an ellipse facing up, lit by the light's up share.
    let lid: Vec<Pos2> = (0..36)
        .map(|k| {
            let t = std::f32::consts::TAU * k as f32 / 36.0;
            pos2(c.x + t.cos() * a, top_y + t.sin() * b)
        })
        .collect();
    let top_color = lit(look.body, Vec3::new(0.0, -0.85, 0.5).normalize());
    painter.add(Shape::convex_polygon(lid, top_color, look.edge));
    // The sides' edges and the front of the bottom.
    painter.line_segment([pos2(c.x - a, top_y), pos2(c.x - a, bottom_y)], look.edge);
    painter.line_segment([pos2(c.x + a, top_y), pos2(c.x + a, bottom_y)], look.edge);
    let front: Vec<Pos2> = (0..=24)
        .map(|k| {
            let x = -a + 2.0 * a * k as f32 / 24.0;
            pos2(c.x + x, side_bottom(x))
        })
        .collect();
    painter.add(Shape::line(front, look.edge));
}

/// Capsule: a standing cylinder with round ends, shaded smoothly.
fn smooth_capsule(painter: &Painter, rect: Rect, look: &Look) {
    let r = rect.width().min(rect.height()) * 0.3;
    let c = rect.center();
    let reach = rect.height() * 0.48 - r;
    let (cap_top, cap_bottom) = (c.y - reach, c.y + reach);
    let top = |x: f32| cap_top - round(x, r);
    let bottom = |x: f32| cap_bottom + round(x, r);
    let normal = |x: f32, y: f32| {
        let u = x / r;
        let v = if y < cap_top {
            (y - cap_top) / r
        } else if y > cap_bottom {
            (y - cap_bottom) / r
        } else {
            0.0
        };
        Vec3::new(u, v, (1.0 - u * u - v * v).max(0.0).sqrt())
    };
    shaded(painter, c.x, r, top, bottom, normal, look.body);
    silhouette(painter, c.x, r, top, bottom, look.edge);
}
