//! Modular Surface Properties, Physics & Decals component for Model Studio
//! Object Mode (Source 2 ModelDoc approach).
//!
//! Picking a [`SurfacePreset`] (e.g. `Wood_Plank`, `Metal_Hollow`, `Concrete`,
//! `Flesh`) auto-computes mass from `bounding_box_volume × density` and links
//! default impact decal and sound sets, while exposing per-property manual
//! overrides when specific tuning is needed.

use axcenity_locale::{tr, tr_args, tr_key};
use axcenity_mesh_edit::{SurfacePreset, SurfaceProperties};
use eframe::egui;

use super::StudioDoc;
use crate::theme::{self, icons};

/// The collapsible header name.
pub const SURFACE_HEADER: &str = tr_key("Surface & Physics");

impl StudioDoc {
    /// Replaces the active object's surface properties as one undo step.
    pub fn set_surface_properties(&mut self, surface: SurfaceProperties) -> bool {
        let Some(object) = self.model.objects.get(self.active) else {
            return false;
        };
        if object.surface == surface {
            return false;
        }
        let before = self.snapshot();
        if let Some(object) = self.model.objects.get_mut(self.active) {
            object.surface = surface;
        }
        self.record(tr("Surface Properties"), before);
        true
    }
}

/// Renders the collapsible Surface Properties & Decals component card for the
/// active visual mesh object.
pub(super) fn panel(ui: &mut egui::Ui, doc: &mut StudioDoc, editable: bool) {
    let Some(object) = doc.model.objects.get(doc.active) else {
        return;
    };
    if object.mesh.is_none()
        || doc.model.is_lod_copy(doc.active)
        || doc.model.is_collision_piece(doc.active)
    {
        return;
    }
    let volume = object.bounding_box_volume();
    let mut surface = object.surface.clone();
    let original = surface.clone();
    let palette = theme::palette(ui.ctx());

    ui.add_space(6.0);
    egui::CollapsingHeader::new(theme::with_icon(icons::ATOM, tr(SURFACE_HEADER)))
        .id_salt(SURFACE_HEADER)
        .id_salt("studio surface properties")
        .default_open(true)
        .show(ui, |ui| {
            ui.add_enabled_ui(editable, |ui| {
                // Surface Property Preset selector
                ui.horizontal(|ui| {
                    ui.label(tr("Surface Preset"));
                    egui::ComboBox::from_id_salt("studio surface preset")
                        .selected_text(surface.preset.label())
                        .show_ui(ui, |ui| {
                            for preset in SurfacePreset::ALL {
                                ui.selectable_value(&mut surface.preset, preset, preset.label());
                            }
                        });
                });

                // Compact summary pill showing density & computed volume
                let auto_mass = surface.computed_mass(volume);
                ui.horizontal_wrapped(|ui| {
                    ui.weak(format!(
                        "Density {:.0} kg/m³ · Vol {:.2} m³",
                        surface.preset.density(),
                        volume,
                    ));
                });

                ui.add_space(4.0);
                // One row each: its name, the value in use and Override,
                // which wraps under the value in a narrow panel rather than
                // running past its edge.
                let name_width = 76.0;
                let value_width = 112.0;
                let row = |ui: &mut egui::Ui, name: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
                    ui.horizontal_wrapped(|ui| {
                        fixed(ui, name_width, egui::Label::new(name).truncate());
                        add(ui);
                    });
                };

                // Mass (auto-computed or manual override)
                row(ui, tr("Mass"), &mut |ui| {
                    if let Some(mass) = &mut surface.mass_override {
                        ui.add_sized(
                            [value_width, ui.spacing().interact_size.y],
                            egui::DragValue::new(mass)
                                .speed(0.1)
                                .range(0.01..=100_000.0)
                                .suffix(" kg"),
                        );
                    } else {
                        fixed(
                            ui,
                            value_width,
                            egui::Label::new(tr_args(
                                "{auto_mass} kg (auto)",
                                &[("auto_mass", &format!("{:.1}", auto_mass))],
                            ))
                            .truncate(),
                        );
                    }
                    let mut override_mass = surface.mass_override.is_some();
                    if ui
                        .checkbox(&mut override_mass, tr("Override"))
                        .on_hover_text(tr("Override auto-calculated mass (volume × density)"))
                        .changed()
                    {
                        surface.mass_override = override_mass.then_some(auto_mass);
                    }
                });

                // Friction
                row(ui, tr("Friction"), &mut |ui| {
                    if let Some(friction) = &mut surface.friction_override {
                        ui.add_sized(
                            [value_width, ui.spacing().interact_size.y],
                            egui::DragValue::new(friction).speed(0.01).range(0.0..=2.0),
                        );
                    } else {
                        fixed(
                            ui,
                            value_width,
                            egui::Label::new(tr_args(
                                "{value} (preset)",
                                &[("value", &format!("{:.2}", surface.preset.friction()))],
                            ))
                            .truncate(),
                        );
                    }
                    let mut override_friction = surface.friction_override.is_some();
                    if ui
                        .checkbox(&mut override_friction, tr("Override"))
                        .on_hover_text(tr("Override the preset's friction coefficient"))
                        .changed()
                    {
                        surface.friction_override =
                            override_friction.then_some(surface.preset.friction());
                    }
                });

                // Bounciness / Restitution
                row(ui, tr("Bounciness"), &mut |ui| {
                    if let Some(bounce) = &mut surface.bounciness_override {
                        ui.add_sized(
                            [value_width, ui.spacing().interact_size.y],
                            egui::DragValue::new(bounce).speed(0.01).range(0.0..=1.0),
                        );
                    } else {
                        fixed(
                            ui,
                            value_width,
                            egui::Label::new(tr_args(
                                "{value} (preset)",
                                &[("value", &format!("{:.2}", surface.preset.bounciness()))],
                            ))
                            .truncate(),
                        );
                    }
                    let mut override_bounce = surface.bounciness_override.is_some();
                    if ui
                        .checkbox(&mut override_bounce, tr("Override"))
                        .on_hover_text(tr("Override the preset's restitution / bounciness"))
                        .changed()
                    {
                        surface.bounciness_override =
                            override_bounce.then_some(surface.preset.bounciness());
                    }
                });

                ui.add_space(4.0);
                // Impact Decals & Sound Sets (collapsible sub-section)
                egui::CollapsingHeader::new(tr("Impact Decals & Sounds"))
                    .id_salt("studio surface reactions")
                    .default_open(false)
                    .show(ui, |ui| {
                        egui::Grid::new("studio surface reactions grid")
                            .num_columns(2)
                            .spacing([8.0, 4.0])
                            .show(ui, |ui| {
                                ui.label(tr("Decal Set"));
                                let mut decal = surface.effective_decal_set().to_owned();
                                if ui.text_edit_singleline(&mut decal).changed() {
                                    surface.decal_set_override = if decal
                                        == surface.preset.decal_set()
                                        || decal.is_empty()
                                    {
                                        None
                                    } else {
                                        Some(decal)
                                    };
                                }
                                ui.end_row();

                                ui.label(tr("Sound Set"));
                                let mut sound = surface.effective_sound_set().to_owned();
                                if ui.text_edit_singleline(&mut sound).changed() {
                                    surface.sound_set_override = if sound
                                        == surface.preset.sound_set()
                                        || sound.is_empty()
                                    {
                                        None
                                    } else {
                                        Some(sound)
                                    };
                                }
                                ui.end_row();
                            });
                    });

                if !surface.is_default()
                    && ui
                        .small_button(tr("Reset to Default"))
                        .on_hover_text(tr("Clear preset and manual overrides"))
                        .clicked()
                {
                    surface = SurfaceProperties::default();
                }
            });
            let _ = palette;
        })
        .header_response
        .on_hover_text(tr(
            "Surface property preset (auto-fills mass from volume × density, friction, \
             bounciness, impact decals and sound sets)",
        ));

    if surface != original {
        doc.set_surface_properties(surface);
    }
}

/// `widget` left-aligned in a box `width` points wide, so the rows' names
/// and values line up whatever their length.
fn fixed(ui: &mut egui::Ui, width: f32, widget: impl egui::Widget) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, ui.spacing().interact_size.y),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.add(widget)
        },
    );
}
