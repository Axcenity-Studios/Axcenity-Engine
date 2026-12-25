//! The Grade tool's settings (`terrain::grade`): a ramp between two
//! clicks, or a level pad across two corners, with sides sloping back to
//! the land. The clicks themselves are `app/terrain/grading.rs`.

use super::*;
use axcenity_render::glam::Vec3;
use axcenity_terrain::grade::{Earthwork, GENTLEST_SIDE, SIDE_SLOPE, STEEPEST_SIDE};

/// What two clicks make.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GradeShape {
    /// A ramp `width` across from the first click to the second, rising
    /// steadily from the ground's height at one to its height at the other.
    #[default]
    Ramp,
    /// A level pad with the two clicks at opposite corners.
    Pad,
}

/// The Grade tool's settings and the click it's waiting to finish.
#[derive(Clone, Debug, PartialEq)]
pub struct GradeTool {
    pub shape: GradeShape,
    /// A ramp's width, in units.
    pub width: f32,
    /// Units across for each unit of height the sides slope.
    pub side_slope: f32,
    pub earthwork: Earthwork,
    /// A pad's height is halfway between the ground's at its two corners
    /// (on a slope, about as much dug as built up), or `pad_height`.
    pub pad_from_click: bool,
    /// A pad's height (world Y), when not taken from the first click.
    pub pad_height: f32,
    /// The first click (world), while the second is awaited.
    pub start: Option<Vec3>,
    /// What the grade shown would dig and build up (cubic units).
    pub earth: Option<(f32, f32)>,
}

impl Default for GradeTool {
    fn default() -> Self {
        GradeTool {
            shape: GradeShape::Ramp,
            width: 12.0,
            side_slope: SIDE_SLOPE,
            earthwork: Earthwork::CutAndFill,
            pad_from_click: true,
            pad_height: 0.0,
            start: None,
            earth: None,
        }
    }
}

/// A side slope as people say it: "1 in 2".
pub fn side_text(side_slope: f32) -> String {
    let run = (side_slope * 10.0).round() / 10.0;
    format!("1 in {run}")
}

fn earthwork_label(earthwork: Earthwork) -> &'static str {
    match earthwork {
        Earthwork::CutAndFill => tr("Cut and fill"),
        Earthwork::CutOnly => tr("Cut only"),
        Earthwork::FillOnly => tr("Fill only"),
    }
}

impl TerrainStudio {
    /// The Grade tool's panel: Ramp or Pad, then the next one's settings.
    pub(super) fn grade_settings(&mut self, ui: &mut egui::Ui) {
        let start = GradeTool::default();
        let grade = &mut self.grade;
        section(ui, tr("Grade"), |ui| {
            responsive::form(ui, "grade", |ui| {
                field_reset(ui, tr("Make"), &mut grade.shape, start.shape);
                let before = grade.shape;
                widgets::segmented(
                    ui,
                    &mut grade.shape,
                    &[
                        (GradeShape::Ramp, Some(icons::TREND_UP), tr("Ramp")),
                        (GradeShape::Pad, Some(icons::RECTANGLE), tr("Level pad")),
                    ],
                );
                if grade.shape != before {
                    // A half-made ramp isn't a pad's first corner.
                    grade.start = None;
                }
                ui.end_row();
                if grade.shape == GradeShape::Ramp {
                    field_number(ui, tr("Width"), &mut grade.width, start.width)
                        .on_hover_text(tr("How wide the ramp's level top is."));
                    numeric::scrub_with(
                        ui,
                        "grade.width",
                        &mut grade.width,
                        &numeric::Scrub {
                            range: [1.0, 200.0],
                            unit: "units",
                            default: None,
                            scale: numeric::Scale::Log,
                        },
                    );
                    ui.end_row();
                } else {
                    let mut level = (grade.pad_from_click, grade.pad_height);
                    if field_reset(
                        ui,
                        tr("Height"),
                        &mut level,
                        (start.pad_from_click, start.pad_height),
                    )
                    .changed()
                    {
                        (grade.pad_from_click, grade.pad_height) = level;
                    }
                    ui.vertical(|ui| {
                        ui.checkbox(&mut grade.pad_from_click, tr("Halfway between the corners"));
                        ui.add_enabled(
                            !grade.pad_from_click,
                            egui::DragValue::new(&mut grade.pad_height)
                                .speed(0.25)
                                .suffix(" Y"),
                        )
                        .on_hover_text(tr(
                            "The world height of the pad. Ctrl+click the ground to pick it.",
                        ));
                    });
                    ui.end_row();
                }
                field_number(ui, tr("Sides"), &mut grade.side_slope, start.side_slope)
                    .on_hover_text(tr(
                        "How steep the banks are: across for each unit up. 1 in 2 is a road embankment, 1 in 3 a lawn you can mow, 1 in 1 a steep rocky cut.",
                    ));
                numeric::scrub_with(
                    ui,
                    "grade.side_slope",
                    &mut grade.side_slope,
                    &numeric::Scrub {
                        range: [STEEPEST_SIDE, GENTLEST_SIDE],
                        unit: "across per unit up",
                        default: None,
                        scale: numeric::Scale::Linear,
                    },
                );
                ui.end_row();
                field_reset(ui, tr("Earth"), &mut grade.earthwork, start.earthwork).on_hover_text(
                    tr("Cut only digs a bench into a hill; fill only builds a bank up and digs nothing."),
                );
                egui::ComboBox::from_id_salt("grade earthwork")
                    .selected_text(earthwork_label(grade.earthwork))
                    .show_ui(ui, |ui| {
                        for option in Earthwork::ALL {
                            ui.selectable_value(
                                &mut grade.earthwork,
                                option,
                                earthwork_label(option),
                            );
                        }
                    });
                ui.end_row();
            });
            let next = match (grade.shape, grade.start.is_some()) {
                (GradeShape::Ramp, false) => tr("Click where the ramp starts."),
                (GradeShape::Ramp, true) => {
                    tr("Click where it ends. The blue outline is what will be made. Esc lets go.")
                }
                (GradeShape::Pad, false) => tr("Click one corner of the pad."),
                (GradeShape::Pad, true) => tr(
                    "Click the opposite corner. The blue outline is what will be made. Esc lets go.",
                ),
            };
            ui.add_space(4.0);
            ui.label(egui::RichText::new(next).weak());
            if let (Some(_), Some((dug, built))) = (grade.start, grade.earth) {
                ui.label(
                    egui::RichText::new(tr_args(
                        "This one digs {dug} and builds up {built}.",
                        &[
                            (
                                "dug",
                                &axcenity_editor_kit::lengths::volume_text(f64::from(dug).round()),
                            ),
                            (
                                "built",
                                &axcenity_editor_kit::lengths::volume_text(
                                    f64::from(built).round(),
                                ),
                            ),
                        ],
                    ))
                    .weak(),
                );
            }
        });
    }
}
