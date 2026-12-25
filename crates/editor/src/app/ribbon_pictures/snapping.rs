//! The Snapping group's small pictures, beside its switches: what each
//! kind of snapping does to a metal part being moved, in the accent (steps on a grid,
//! turning in steps, sitting flush, its snap points, welding on, lining
//! up, stopping at a wall, passing through).

use super::*;

const PINK: Color32 = Color32::from_rgb(244, 114, 182);
const RED: Color32 = Color32::from_rgb(236, 92, 92);

/// Which switch a picture is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SnapPicture {
    Move,
    Rotate,
    Surfaces,
    Points,
    Join,
    Edges,
    Collisions,
    Groups,
}

/// `snap`'s picture, fitted into `rect`.
pub(crate) fn draw_snap(painter: &Painter, rect: Rect, snap: SnapPicture) {
    let look = look(painter);
    let mut scene = metal_scene(&look);
    let thin = |color| Stroke::new(1.2, color);
    let tile = crate::theme::mix(look.body, Color32::BLACK, 0.45);
    let lit = crate::theme::mix(look.body, look.accent, 0.6);
    match snap {
        SnapPicture::Move => {
            // A grid of tiles, the part on one, an arrow a tile over.
            for i in 0..3 {
                for j in 0..3 {
                    let (x, z) = (i as f32 - 1.5, j as f32 - 1.5);
                    scene.mark(
                        vec![
                            Vec3::new(x + 0.06, 0.0, z + 0.06),
                            Vec3::new(x + 0.94, 0.0, z + 0.06),
                            Vec3::new(x + 0.94, 0.0, z + 0.94),
                            Vec3::new(x + 0.06, 0.0, z + 0.94),
                        ],
                        Vec3::new(x, -1.0, z),
                        tile,
                    );
                }
            }
            scene.layer = 1.0;
            metal(
                &mut scene,
                &look,
                Vec3::new(-1.4, 0.0, -1.4),
                Vec3::new(-0.6, 0.7, -0.6),
            );
            scene.layer = 2.0;
            scene.arrow(
                vec![Vec3::new(-0.4, 0.05, -1.0), Vec3::new(1.2, 0.05, -1.0)],
                Stroke::new(1.5, look.accent),
            );
        }
        SnapPicture::Rotate => {
            metal(
                &mut scene,
                &look,
                Vec3::new(-0.8, 0.0, -0.8),
                Vec3::new(0.8, 0.9, 0.8),
            );
            scene.layer = 1.0;
            let centre = Vec3::new(0.0, 0.92, 0.0);
            scene.arrow(
                arc(centre, 1.5, 0.0, 1.57, 8),
                Stroke::new(1.5, look.accent),
            );
            // Ticks at each step along the turn.
            for k in 0..3 {
                let t = 1.57 * k as f32 / 2.0;
                let d = Vec3::new(t.cos(), 0.0, t.sin());
                scene.line(vec![centre + d * 1.15, centre + d * 1.85], thin(look.line));
            }
        }
        SnapPicture::Surfaces => {
            metal(
                &mut scene,
                &look,
                Vec3::new(-1.6, 0.0, -0.8),
                Vec3::new(0.0, 1.2, 0.8),
            );
            scene.layer = 1.0;
            tinted(
                &mut scene,
                &look,
                Vec3::new(0.0, 0.0, -0.6),
                Vec3::new(1.2, 0.9, 0.6),
                lit,
            );
        }
        SnapPicture::Points => {
            let (low, high) = (Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 1.4, 1.0));
            metal(&mut scene, &look, low, high);
            let at = scene.projector(rect);
            scene.paint(painter, rect);
            let c = corners(low, high);
            for p in [c[1], c[2], c[3], c[4], c[5], c[6], c[7]] {
                painter.circle(at(p), 1.8, look.accent, look.edge);
            }
            // The top face's middle.
            painter.circle(at(Vec3::new(0.0, 1.4, 0.0)), 1.8, look.accent, look.edge);
            return;
        }
        SnapPicture::Join => {
            metal(
                &mut scene,
                &look,
                Vec3::new(-1.6, 0.0, -0.8),
                Vec3::new(0.0, 1.2, 0.8),
            );
            scene.layer = 1.0;
            metal(
                &mut scene,
                &look,
                Vec3::new(0.0, 0.0, -0.8),
                Vec3::new(1.4, 1.2, 0.8),
            );
            scene.layer = 2.0;
            // The weld: an accent seam where they meet.
            scene.line(
                vec![Vec3::new(0.0, 1.2, 0.8), Vec3::new(0.0, 0.0, 0.8)],
                Stroke::new(1.5, look.accent),
            );
            scene.line(
                vec![Vec3::new(0.0, 1.2, -0.8), Vec3::new(0.0, 1.2, 0.8)],
                Stroke::new(1.5, look.accent),
            );
        }
        SnapPicture::Edges => {
            metal(
                &mut scene,
                &look,
                Vec3::new(-1.7, 0.0, -0.7),
                Vec3::new(-0.3, 1.2, 0.7),
            );
            scene.layer = 1.0;
            metal(
                &mut scene,
                &look,
                Vec3::new(0.3, 0.0, -0.4),
                Vec3::new(1.5, 1.2, 0.7),
            );
            scene.layer = 2.0;
            // The pink line their tops line up along.
            scene.line(
                vec![Vec3::new(-2.0, 1.2, 0.7), Vec3::new(1.9, 1.2, 0.7)],
                Stroke::new(1.8, PINK),
            );
        }
        SnapPicture::Collisions => {
            // A wall, the part stopped against it, a stop bar.
            tinted(
                &mut scene,
                &look,
                Vec3::new(0.6, 0.0, -1.2),
                Vec3::new(1.0, 1.8, 1.2),
                tile,
            );
            scene.layer = 1.0;
            metal(
                &mut scene,
                &look,
                Vec3::new(-0.6, 0.0, -0.5),
                Vec3::new(0.55, 1.0, 0.5),
            );
            scene.layer = 2.0;
            scene.arrow(
                vec![Vec3::new(-2.0, 0.5, 0.0), Vec3::new(-0.75, 0.5, 0.0)],
                Stroke::new(1.5, look.accent),
            );
            scene.line(
                vec![Vec3::new(0.58, 1.4, 0.6), Vec3::new(0.58, 0.2, 1.3)],
                Stroke::new(1.5, RED),
            );
        }
        SnapPicture::Groups => {
            // Two parts of different groups passing through each other.
            tinted(
                &mut scene,
                &look,
                Vec3::new(-1.4, 0.0, -0.7),
                Vec3::new(0.3, 1.2, 0.7),
                lit,
            );
            scene.layer = 1.0;
            tinted(
                &mut scene,
                &look,
                Vec3::new(-0.3, 0.0, -0.5),
                Vec3::new(1.4, 1.0, 0.5),
                Color32::from_rgba_unmultiplied(235, 111, 111, 190),
            );
        }
    }
    scene.paint(painter, rect);
}
