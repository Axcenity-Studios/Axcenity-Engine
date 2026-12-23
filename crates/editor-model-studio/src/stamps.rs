//! The Stamp and Stroke panel section, shared by Sculpt and Paint mode.
//!
//! A brush's stamp is a grey shape each dab takes (`mesh_edit::stamp`):
//! a built-in one, picked from a row of pictures, or a project image.
//! The stroke ([`StrokeStyle`]) is how dabs follow the mouse: Freehand,
//! Spray, Drag a stamp or Line, and Steady to smooth shaky lines.

use axcenity_locale::{tr, tr_key};
use std::sync::Arc;

use axcenity_assets::Image;
use axcenity_editor_tools::brush_stroke::{StrokeKind, StrokeStyle};
use axcenity_mesh_edit::stamp::{Stamp, StampKind, StampSettings, StampTurn};
use eframe::egui;

use super::{Mode, ModelStudio, StudioAction};
use crate::{responsive, widgets};

/// How many points across a stamp's button picture is.
const THUMB: f32 = 34.0;

/// The stamps' button pictures, made once.
#[derive(Default)]
pub(super) struct StampThumbs {
    built_in: Vec<egui::TextureHandle>,
    /// The image stamp's picture, and its name.
    custom: Option<(String, egui::TextureHandle)>,
}

impl StampThumbs {
    fn built_in(&mut self, ctx: &egui::Context) -> &[egui::TextureHandle] {
        if self.built_in.is_empty() {
            self.built_in = StampKind::ALL
                .iter()
                .map(|&kind| picture(ctx, &Stamp::built_in(kind)))
                .collect();
        }
        &self.built_in
    }

    fn custom(&mut self, ctx: &egui::Context, stamp: &Stamp) -> egui::TextureId {
        if self
            .custom
            .as_ref()
            .is_none_or(|(name, _)| *name != stamp.name)
        {
            self.custom = Some((stamp.name.clone(), picture(ctx, stamp)));
        }
        self.custom
            .as_ref()
            .map_or(egui::TextureId::default(), |(_, handle)| handle.id())
    }
}

/// A stamp's grey picture as a texture.
fn picture(ctx: &egui::Context, stamp: &Stamp) -> egui::TextureHandle {
    let size = 48;
    let grey = stamp.thumbnail(size);
    let image = egui::ColorImage::from_gray([size, size], &grey);
    ctx.load_texture(
        format!("studio stamp {}", stamp.name),
        image,
        egui::TextureOptions::LINEAR,
    )
}

/// A built-in stamp's name, to translate.
fn stamp_name(kind: StampKind) -> &'static str {
    match kind {
        StampKind::Dots => tr_key("Dots"),
        StampKind::Pores => tr_key("Pores"),
        StampKind::Noise => tr_key("Noise"),
        StampKind::Cracks => tr_key("Cracks"),
        StampKind::Stones => tr_key("Stones"),
        StampKind::Scales => tr_key("Scales"),
        StampKind::Weave => tr_key("Weave"),
        StampKind::Lines => tr_key("Lines"),
        StampKind::Rings => tr_key("Rings"),
        StampKind::Square => tr_key("Square"),
    }
}

/// What a built-in stamp is good for, for its button's hover.
fn stamp_tip(kind: StampKind) -> &'static str {
    match kind {
        StampKind::Dots => tr_key("Rows of round dots: rivets, studs, bumpy plastic"),
        StampKind::Pores => {
            tr_key("Small pits scattered about: skin, orange peel (Ctrl presses them in)")
        }
        StampKind::Noise => tr_key("Rough, uneven bumps: stone, bark, worn metal"),
        StampKind::Cracks => tr_key("Thin joined lines: cracked earth, dry paint, old leather"),
        StampKind::Stones => tr_key("Rounded cells with gaps between: cobbles, pebbles, cells"),
        StampKind::Scales => tr_key("Overlapping rows of scales: reptiles, fish, roof tiles"),
        StampKind::Weave => tr_key("Threads over and under: cloth, baskets, woven straps"),
        StampKind::Lines => tr_key("Parallel ridges: wood grain, folds, grooves"),
        StampKind::Rings => tr_key("Rings round the middle: ripples, knots, targets"),
        StampKind::Square => {
            tr_key("A flat square with sharp edges: panels and plates (drag a stamp)")
        }
    }
}

fn turn_label(turn: StampTurn) -> &'static str {
    match turn {
        StampTurn::Fixed => tr_key("Upright"),
        StampTurn::Follow => tr_key("Follow stroke"),
        StampTurn::Random => tr_key("Random"),
    }
}

fn turn_tip(turn: StampTurn) -> &'static str {
    match turn {
        StampTurn::Fixed => tr_key("The stamp stays upright on the screen, turned by the angle"),
        StampTurn::Follow => tr_key("The stamp turns to face the way the stroke goes"),
        StampTurn::Random => {
            tr_key("Each dab turns the stamp a different way, so repeats don't show")
        }
    }
}

/// The Stamp and Stroke section. `sculpting` shows the zero level;
/// `takes_stamp` is false for brushes a stamp doesn't shape (Smooth and
/// the ones that drag), which keep the plain stroke.
#[allow(clippy::too_many_arguments)]
pub(super) fn stroke_ui(
    ui: &mut egui::Ui,
    id: &str,
    settings: &mut StampSettings,
    style: &mut StrokeStyle,
    thumbs: &mut StampThumbs,
    sculpting: bool,
    takes_stamp: bool,
    images: &[String],
    actions: &mut Vec<StudioAction>,
) {
    widgets::section_label(ui, tr("Stroke"));
    if !takes_stamp && sculpting {
        ui.weak(tr(
            "This brush follows the mouse as it is: strokes and stamps don't change it.",
        ));
        return;
    }
    responsive::form(ui, format!("{id} stroke"), |ui| {
        ui.label(tr("Stroke"));
        egui::ComboBox::from_id_salt(format!("{id} stroke kind"))
            .selected_text(tr(style.kind.label()))
            .show_ui(ui, |ui| {
                for kind in StrokeKind::ALL {
                    ui.selectable_value(&mut style.kind, kind, tr(kind.label()))
                        .on_hover_text(tr(kind.tip()));
                }
            })
            .response
            .on_hover_text(tr(style.kind.tip()));
        ui.end_row();
        if style.kind == StrokeKind::Spray {
            ui.label(tr("Scatter"));
            ui.add(egui::Slider::new(&mut style.scatter, 0.0..=2.0))
                .on_hover_text(tr(
                    "How far from the mouse dabs land, in brush widths (0 keeps them on the line)",
                ));
            ui.end_row();
        }
        if !style.kind.on_release() {
            ui.label(tr("Steady"));
            ui.horizontal(|ui| {
                ui.checkbox(&mut style.steady, "").on_hover_text(tr(
                    "The brush trails behind the mouse on a string, so lines come out smooth",
                ));
                ui.add_enabled(
                    style.steady,
                    egui::Slider::new(&mut style.steady_length, 5.0..=200.0).suffix(" pt"),
                )
                .on_hover_text(tr(
                    "How long the string is: longer is smoother but lags more",
                ));
            });
            ui.end_row();
        }
    });

    widgets::section_label(ui, tr("Stamp"));
    let ctx = ui.ctx().clone();
    ui.horizontal_wrapped(|ui| {
        let round = ui
            .add(egui::Button::new(tr("Round")).selected(settings.stamp.is_none()))
            .on_hover_text(tr("No stamp: the plain round brush"));
        if round.clicked() {
            settings.stamp = None;
        }
        let pictures: Vec<egui::TextureId> = thumbs
            .built_in(&ctx)
            .iter()
            .map(|handle| handle.id())
            .collect();
        for (kind, texture) in StampKind::ALL.into_iter().zip(pictures) {
            let picked = settings
                .stamp
                .as_ref()
                .is_some_and(|stamp| stamp.name == kind.label());
            let button = egui::Button::image(egui::Image::new((texture, egui::vec2(THUMB, THUMB))))
                .selected(picked);
            if ui
                .add(button)
                .on_hover_text(format!("{}: {}", tr(stamp_name(kind)), tr(stamp_tip(kind))))
                .clicked()
            {
                settings.stamp = Some(Stamp::built_in(kind));
            }
        }
        let custom = settings
            .stamp
            .as_ref()
            .filter(|stamp| !StampKind::ALL.iter().any(|kind| kind.label() == stamp.name));
        if let Some(stamp) = custom {
            let texture = thumbs.custom(&ctx, stamp);
            ui.add(
                egui::Button::image(egui::Image::new((texture, egui::vec2(THUMB, THUMB))))
                    .selected(true),
            )
            .on_hover_text(stamp.name.clone());
        }
    });
    responsive::form(ui, format!("{id} stamp"), |ui| {
        ui.label(tr("From image"));
        egui::ComboBox::from_id_salt(format!("{id} stamp image"))
            .selected_text(tr("Pick a project image"))
            .show_ui(ui, |ui| {
                if images.is_empty() {
                    ui.weak(tr("The project has no images yet."));
                }
                for path in images {
                    let name = path.rsplit('/').next().unwrap_or(path);
                    if ui.selectable_label(false, name).clicked() {
                        actions.push(StudioAction::StampImage(path.clone()));
                    }
                }
            })
            .response
            .on_hover_text(tr(
                "Any picture works: white is the brush's full amount, black none, and clear parts none",
            ));
        ui.end_row();
        if settings.stamp.is_some() {
            ui.label(tr("Turn"));
            egui::ComboBox::from_id_salt(format!("{id} stamp turn"))
                .selected_text(tr(turn_label(settings.turn)))
                .show_ui(ui, |ui| {
                    for turn in StampTurn::ALL {
                        ui.selectable_value(&mut settings.turn, turn, tr(turn_label(turn)))
                            .on_hover_text(tr(turn_tip(turn)));
                    }
                });
            ui.end_row();
            ui.label(tr("Angle"));
            ui.add(egui::Slider::new(&mut settings.angle, -180.0..=180.0).suffix("°"))
                .on_hover_text(tr("Turns the stamp, anticlockwise"));
            ui.end_row();
            if sculpting {
                ui.label(tr("Zero level"));
                ui.add(egui::Slider::new(&mut settings.zero, 0.0..=0.9))
                    .on_hover_text(tr(
                        "The grey that leaves the surface as it is: lighter moves it the brush's way, darker the other way",
                    ));
                ui.end_row();
            }
        }
    });
}

impl ModelStudio {
    /// Uses the image at `path` (its file's `bytes`) as the brush's stamp:
    /// the sculpt brush's in Sculpt mode, else the paint brush's.
    pub fn use_stamp_image(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let image = image::load_from_memory(bytes).map_err(|err| err.to_string())?;
        let image = image.into_rgba8();
        let (width, height) = image.dimensions();
        let image = Arc::new(Image::new(width, height, image.into_raw()));
        let stamp = Stamp::from_image(path, &image);
        if self
            .doc
            .as_ref()
            .is_some_and(|doc| doc.mode == Mode::Sculpt)
        {
            self.sculpt.brush.stamp.stamp = Some(stamp);
        } else {
            self.paint.brush.stamp.stamp = Some(stamp);
        }
        Ok(())
    }
}
