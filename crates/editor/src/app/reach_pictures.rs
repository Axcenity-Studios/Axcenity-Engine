//! The Material tool's reach row (`material_reach.rs`) as picture cards,
//! in the look of the Floor Plan panel's (`option_pictures.rs`): each shows
//! a small scene with what a click covers in the accent colour.

use axcenity_render::glam::Vec3;
use eframe::egui;
use egui::{Color32, Painter, Rect};

use super::material_reach::Reach;
use super::option_pictures::{HOUSE, Scene, WOOD_LIGHT, card};

/// Points across and up a reach's picture.
const PICTURE: egui::Vec2 = egui::vec2(44.0, 32.0);

/// The reach cards, three to a row across the panel; a click picks one.
pub(crate) fn reach_cards(ui: &mut egui::Ui, reach: &mut Reach) {
    let gap = 4.0;
    let width = ((ui.available_width() - 2.0 * gap) / 3.0).floor().max(56.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
        for each in Reach::ALL {
            let response = card(
                ui,
                *reach == each,
                each.label(),
                PICTURE,
                width,
                |p, r, a| draw_reach(p, r, a, each),
            )
            .on_hover_text(each.tip());
            if response.clicked() {
                *reach = each;
            }
        }
    });
}

fn view() -> Scene {
    Scene::new(Vec3::new(0.72, 0.62, 1.0), Vec3::new(-0.35, 1.0, 0.6))
}

/// `reach`'s picture, fitted into `rect`; `accent` marks what it covers.
pub(crate) fn draw_reach(painter: &Painter, rect: Rect, accent: Color32, reach: Reach) {
    let mut scene = view();
    let v = Vec3::new;
    match reach {
        Reach::WholeObject => {
            scene.cuboid(v(0.0, 0.0, 0.0), v(0.7, 0.7, 0.7), HOUSE);
            scene.cuboid(v(1.0, 0.0, 0.0), v(1.7, 0.9, 0.7), accent);
        }
        Reach::OneFace => {
            let (low, high) = (v(0.0, 0.0, 0.0), v(1.2, 0.8, 0.8));
            scene.cuboid(low, high, HOUSE);
            scene.layer = 1.0;
            face_z(&mut scene, low, high, accent);
        }
        Reach::Wall => {
            let (height, thick) = (0.9, 0.16);
            scene.cuboid(v(0.0, 0.0, 0.0), v(thick, height, 1.3), HOUSE);
            scene.cuboid(v(thick, 0.0, 0.0), v(2.0, height, thick), accent);
        }
        Reach::Room => {
            let (w, d, h, t) = (1.6, 1.25, 0.6, 0.1);
            scene.cuboid(v(0.0, -0.06, 0.0), v(w, 0.0, d), WOOD_LIGHT);
            scene.layer = 1.0;
            let back = (v(0.0, 0.0, 0.0), v(w, h, t));
            let left = (v(0.0, 0.0, t), v(t, h, d));
            scene.cuboid(back.0, back.1, HOUSE);
            scene.cuboid(left.0, left.1, HOUSE);
            scene.layer = 2.0;
            // The room's side of each wall.
            face_z(&mut scene, back.0, back.1, accent);
            let (low, high) = left;
            let x = high.x + 0.002;
            scene.mark(
                vec![
                    v(x, low.y, low.z),
                    v(x, low.y, high.z),
                    v(x, high.y, high.z),
                    v(x, high.y, low.z),
                ],
                v(low.x, (low.y + high.y) / 2.0, (low.z + high.z) / 2.0),
                accent,
            );
        }
        Reach::Joined => {
            scene.cuboid(v(0.0, 0.0, 0.0), v(0.6, 0.5, 0.6), accent);
            scene.cuboid(v(0.6, 0.0, 0.0), v(1.2, 0.5, 0.6), accent);
            scene.cuboid(v(0.6, 0.5, 0.0), v(1.2, 1.0, 0.6), accent);
            scene.cuboid(v(1.6, 0.0, 0.0), v(2.1, 0.5, 0.6), HOUSE);
        }
        Reach::Everywhere => {
            for (x, z) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                scene.cuboid(v(x, 0.0, z), v(x + 0.55, 0.5, z + 0.55), accent);
            }
        }
    }
    scene.paint(painter, rect);
}

/// Marks the box `low`..`high`'s face toward +Z in `color`.
fn face_z(scene: &mut Scene, low: Vec3, high: Vec3, color: Color32) {
    let z = high.z + 0.002;
    let v = Vec3::new;
    scene.mark(
        vec![
            v(low.x, low.y, z),
            v(high.x, low.y, z),
            v(high.x, high.y, z),
            v(low.x, high.y, z),
        ],
        v((low.x + high.x) / 2.0, (low.y + high.y) / 2.0, low.z),
        color,
    );
}
