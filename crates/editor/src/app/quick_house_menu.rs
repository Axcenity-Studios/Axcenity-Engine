//! Quick Building's menu (the Architecture group's Quick Building, beside
//! Floor Plan): a card for each of its houses ([`HOUSES`]) with a picture
//! of it from the street, and the Building Generator it inserted before
//! 2026-12-29 at the foot. A house picked is armed like a Place panel
//! piece (`place_houses.rs`): its ghost follows the mouse, a click puts it
//! there, front turned to the camera, selected, in one undo step, and from
//! then on it's a floor plan like any other.
//!
//! The pictures are drawn in the engine the first time the menu opens,
//! one a frame on the Style menu's kind of thread ([`Painter`]), and kept
//! while the project stays open. They show the house on a lawn in plain
//! daylight from the front left, every one from the same angle
//! ([`street_camera`]). Without a GPU (tests, a headless run) the cards
//! show names.

use std::sync::{Arc, Mutex, mpsc};

use axcenity_core::InstanceId;
use axcenity_locale::tr;
use axcenity_render::glam::Vec3;

use super::quick_houses::{HOUSES, on_a_lawn, street_camera};
use super::style_pictures::{Gpu, HEIGHT, Painter, Picture, PreviewAssets, WIDTH, gpu_id};
use super::*;
use crate::widgets::Tip;

/// The houses' pictures, and the thread drawing the next.
struct HousePictures {
    pictures: Vec<Picture>,
    drawing: Option<usize>,
    painter: Option<Painter>,
    assets: Option<PreviewAssets>,
}

fn pictures_id() -> egui::Id {
    egui::Id::new("quick house pictures")
}

/// What the menu asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum QuickPick {
    /// One of [`HOUSES`].
    House(usize),
    /// A Building Generator (along the selected Spline, if one is).
    Generator,
}

impl EditorApp {
    /// The houses' pictures, started or carried on this frame.
    fn quick_house_pictures(&mut self, ctx: &egui::Context) -> Vec<Picture> {
        let shared: Arc<Mutex<HousePictures>> = ctx.data_mut(|d| {
            d.get_temp_mut_or_insert_with(pictures_id(), || {
                Arc::new(Mutex::new(HousePictures {
                    pictures: vec![Picture::Waiting; HOUSES.len()],
                    drawing: None,
                    painter: None,
                    assets: None,
                }))
            })
            .clone()
        });
        let Ok(mut state) = shared.lock() else {
            return vec![Picture::Failed; HOUSES.len()];
        };
        let gpu: Option<Gpu> = ctx.data(|d| d.get_temp(gpu_id()));
        let Some(gpu) = gpu else {
            return vec![Picture::Failed; HOUSES.len()];
        };
        if state.painter.is_none() {
            state.painter = Painter::start(gpu, self.graphics.without_ray_traced_effects());
        }
        // Drawn with another project's materials: drawn again.
        let folder = self.project.as_ref().map(|p| p.folder.clone());
        if state.assets.as_ref().is_some_and(|a| a.folder != folder) {
            state.assets = None;
            state.pictures = vec![Picture::Waiting; HOUSES.len()];
        }
        let state = &mut *state;
        let Some(painter) = &state.painter else {
            return vec![Picture::Failed; HOUSES.len()];
        };
        if let Some(index) = state.drawing {
            match painter.pixels.try_recv() {
                Ok(Ok(pixels)) => {
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [WIDTH as usize, HEIGHT as usize],
                        &pixels,
                    );
                    let texture = ctx.load_texture(
                        format!("quick house picture {}", HOUSES[index].name),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    state.pictures[index] = Picture::Ready(texture);
                    state.drawing = None;
                }
                Ok(Err(error)) => {
                    log::warn!("couldn't draw {}'s picture: {error}", HOUSES[index].name);
                    state.pictures[index] = Picture::Failed;
                    state.drawing = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    state.pictures[index] = Picture::Failed;
                    state.drawing = None;
                }
            }
        }
        if state.drawing.is_none()
            && let Some(index) = state
                .pictures
                .iter()
                .position(|p| matches!(p, Picture::Waiting))
        {
            let assets = state
                .assets
                .get_or_insert_with(|| PreviewAssets::new(folder));
            let (mut world, _) = on_a_lawn(index);
            let camera = street_camera(&world, (WIDTH, HEIGHT));
            let (list, errors) = assets.picture_list(&mut world, camera);
            for error in errors {
                log::warn!("{}'s picture: {error}", HOUSES[index].name);
            }
            if painter.lists.send(list).is_ok() {
                state.drawing = Some(index);
            } else {
                state.pictures[index] = Picture::Failed;
            }
        }
        if state.drawing.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        state.pictures.clone()
    }

    /// The Architecture group's Quick Building: a dropdown of the houses.
    pub(super) fn quick_building_button(&mut self, ui: &mut egui::Ui, can: bool, why: &str) {
        let quick = crate::ribbon::RibbonButton::new(icons::BUILDINGS, tr("Quick Building"))
            .picture(super::ribbon_pictures::draw_quick_building)
            .dropdown();
        let response = ui
            .add_enabled(can, quick)
            .tip(tr(
                "Put down a whole house, made for you in one of five styles: its rooms, doors, windows, porch, stairs and roof. Pick one, then click where it goes. It's a floor plan like one you draw, so the Floor Plan tools edit it.",
            ))
            .on_disabled_hover_text(why);
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
        let pictures = if open {
            self.quick_house_pictures(ui.ctx())
        } else {
            Vec::new()
        };
        let along_spline = self.selected_spline().is_some();
        let mut picked = None;
        egui::Popup::menu(&response).show(|ui| {
            picked = quick_menu(ui, &pictures, along_spline);
        });
        match picked {
            Some(QuickPick::House(index)) => self.arm_house(index),
            Some(QuickPick::Generator) => self.insert_building(self.selected),
            None => {}
        }
    }

    /// The Spline the selection is or is a point of.
    fn selected_spline(&self) -> Option<InstanceId> {
        let instance = self.world.get(self.selected?)?;
        match instance.class() {
            ClassName::Spline => self.selected,
            ClassName::SplinePoint => instance.parent(),
            _ => None,
        }
    }
}

/// The plan `Orientation` (degrees round Y, a whole quarter turn) that
/// turns a house's front (+Z) most nearly along `towards`.
pub(crate) fn front_towards(towards: Vec3) -> f32 {
    let degrees = towards.x.atan2(towards.z).to_degrees();
    let quarter = (degrees / 90.0).round() * 90.0;
    // -180 and 180 are the same turn; one name for it, and no -0.
    if quarter <= -180.0 {
        180.0
    } else {
        quarter + 0.0
    }
}

/// The menu: a picture card for each house, and the Building Generator.
pub(crate) fn quick_menu(
    ui: &mut egui::Ui,
    pictures: &[Picture],
    along_spline: bool,
) -> Option<QuickPick> {
    let colors = theme::palette(ui.ctx());
    let mut picked = None;
    ui.set_max_width(WIDTH as f32 + 8.0);
    ui.label(
        egui::RichText::new(tr(
            "Pick a house, then click in the Scene view where it goes. Then edit it with the Floor Plan tools, or change its look with Style.",
        ))
        .small()
        .color(colors.text_weak),
    );
    ui.add_space(4.0);
    egui::Grid::new("quick house cards")
        .num_columns(2)
        .spacing(egui::vec2(8.0, 8.0))
        .show(ui, |ui| {
            for (index, house) in HOUSES.iter().enumerate() {
                let picture = pictures.get(index).unwrap_or(&Picture::Failed);
                if house_card(ui, tr(house.name), tr(house.about), picture) {
                    picked = Some(QuickPick::House(index));
                }
                if index % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    ui.separator();
    let (label, tip) = if along_spline {
        (
            tr("Building along the selected Spline"),
            tr(
                "A Building Generator whose corners are the Spline's points: its floors, walls, windows and roof come from a few settings in Properties.",
            ),
        )
    } else {
        (
            tr("Building Generator"),
            tr(
                "A building made from a few settings in Properties: floors, walls, windows and roof. Drag its handles to size its footprint, or select a Spline first to build along it.",
            ),
        )
    };
    if ui.button(label).tip(tip).clicked() {
        picked = Some(QuickPick::Generator);
    }
    if picked.is_some() {
        ui.close();
    }
    picked
}

/// One house's card: its picture and name. True when clicked.
fn house_card(ui: &mut egui::Ui, name: &str, about: &str, picture: &Picture) -> bool {
    let colors = theme::palette(ui.ctx());
    let size = egui::vec2(WIDTH as f32 / 2.0, HEIGHT as f32 / 2.0);
    let (rect, response) =
        ui.allocate_exact_size(size + egui::vec2(0.0, 22.0), egui::Sense::click());
    let image_rect = egui::Rect::from_min_size(rect.min, size);
    let painter = ui.painter_at(rect);
    painter.rect_filled(image_rect, 4.0, colors.inset);
    match picture {
        Picture::Ready(texture) => {
            painter.image(
                texture.id(),
                image_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        Picture::Waiting => {
            painter.text(
                image_rect.center(),
                egui::Align2::CENTER_CENTER,
                tr("Drawing…"),
                egui::FontId::proportional(theme::type_scale::SMALL),
                colors.text_weak,
            );
        }
        Picture::Failed => {
            painter.text(
                image_rect.center(),
                egui::Align2::CENTER_CENTER,
                name,
                egui::FontId::proportional(theme::type_scale::BODY),
                colors.text_secondary,
            );
        }
    }
    let ring = if response.hovered() {
        egui::Stroke::new(1.5, colors.accent.gamma_multiply(0.6))
    } else {
        egui::Stroke::new(1.0, colors.border)
    };
    painter.rect_stroke(image_rect, 4.0, ring, egui::StrokeKind::Inside);
    painter.text(
        egui::pos2(rect.min.x + 2.0, image_rect.max.y + 11.0),
        egui::Align2::LEFT_CENTER,
        name,
        egui::FontId::proportional(theme::type_scale::SMALL),
        colors.text,
    );
    response
        .tip(about)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}
