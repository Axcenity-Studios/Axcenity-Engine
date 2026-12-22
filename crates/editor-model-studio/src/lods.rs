//! The Model Studio's Levels of detail fold (roadmap R15.3): the active
//! object's `_LOD1` and `_LOD2` copies, each level's triangle count and
//! share, the ratios Generate LODs uses, Regenerate and Remove LODs, and
//! Preview LOD 0–2, which draws every object as its copy at that level.
//! The renderer still picks the level a game draws by size on screen
//! (decision D3 in `docs/research/model-studio-r15.md`).

use axcenity_locale::{tr, tr_args, tr_key};
use axcenity_mesh_edit::{LOD_RATIOS, MIN_LOD_RATIO};
use axcenity_render::LOD_SCREEN_SIZES;
use eframe::egui;

use super::{Mode, StudioDoc};
use crate::theme::{self, icons};
use crate::widgets::{self, Role};

/// The fold's header.
pub const LODS_HEADER: &str = tr_key("Levels of detail");

/// One level of the active object: 0 is the object itself.
#[derive(Clone, Debug, PartialEq)]
pub struct LodRow {
    pub level: usize,
    /// The object that holds it.
    pub object: usize,
    pub triangles: usize,
    /// The share of the triangles it was generated with (a copy's
    /// Decimate), if it says.
    pub ratio: Option<f32>,
}

/// The ratios Generate LODs starts with.
pub fn default_ratios() -> [f32; 2] {
    LOD_RATIOS
}

impl StudioDoc {
    /// Generate LODs for the active object with [`StudioDoc::lod_ratios`],
    /// in place of copies it has (Regenerate), as one undo step.
    pub fn generate_lods(&mut self) -> Result<(), String> {
        let before = self.snapshot();
        let ratios = self.lod_ratios;
        let had = !self.model.lod_copies(self.active).is_empty();
        let index = self
            .model
            .generate_lods_with(self.active, &ratios)
            .ok_or(tr(
                "Generate LODs needs a full object with a mesh, not a group or a copy",
            ))?;
        self.active = index;
        self.objects = [index].into();
        self.mode = Mode::Object;
        self.selection.clear();
        self.record(
            if had {
                tr("Regenerate LODs")
            } else {
                tr("Generate LODs")
            },
            before,
        );
        Ok(())
    }

    /// Remove LODs: the active object's copies taken out, as one undo
    /// step. Nothing happens, and nothing is recorded, without copies.
    pub fn remove_lods(&mut self) -> Result<(), String> {
        if self.model.lod_copies(self.active).is_empty() {
            return Err(tr("It has no LODs to remove").to_owned());
        }
        let before = self.snapshot();
        let index = self
            .model
            .remove_lods(self.active)
            .ok_or(tr("Remove LODs needs a full object with a mesh"))?;
        self.active = index;
        self.objects = [index].into();
        self.selection.clear();
        self.record(tr("Remove LODs"), before);
        Ok(())
    }

    /// The active object's levels: itself, then each copy, with their
    /// triangle counts. Worked out again only after a change.
    pub fn lod_rows(&mut self) -> Vec<LodRow> {
        let key = (self.revision, self.active);
        if let Some((kept, rows)) = &self.lod_rows
            && *kept == key
        {
            return rows.clone();
        }
        let active = self.active;
        let rows: Vec<LodRow> = std::iter::once(active)
            .chain(self.model.lod_copies(active))
            .enumerate()
            .map(|(level, object)| LodRow {
                level,
                object,
                triangles: self.model.triangles(object),
                ratio: (level > 0).then(|| self.model.lod_ratio(object)).flatten(),
            })
            .collect();
        self.lod_rows = Some((key, rows.clone()));
        rows
    }

    /// The LOD level that `screen_size` selects automatically, using the
    /// renderer's `LOD_SCREEN_SIZES` thresholds and the active object's
    /// available LOD copies.
    pub fn auto_lod_level(&self, screen_size: f32) -> usize {
        let levels = self.model.lod_copies(self.active).len() + 1;
        if levels <= 1 {
            return 0;
        }
        LOD_SCREEN_SIZES[..(levels - 1).min(LOD_SCREEN_SIZES.len())]
            .iter()
            .filter(|&&threshold| screen_size < threshold)
            .count()
    }

    /// The LOD level currently drawn in the viewport (either locked via
    /// `lod_preview` or dynamically chosen from `screen_size` in Auto mode).
    pub fn active_lod_level(&self, screen_size: f32) -> usize {
        match self.lod_preview {
            Some(level) => level,
            None => self.auto_lod_level(screen_size),
        }
    }
}

/// Compact floating LOD Ribbon at the top edge of the 3D viewport:
/// `[Auto] | LOD 0 (100%) | LOD 1 (50%) | LOD 2 (25%)`, plus a subtle HUD
/// readout in the top-right corner.
pub(super) fn viewport_ribbon(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    doc: &mut StudioDoc,
    screen_size: f32,
) {
    let palette = theme::palette(ui.ctx());
    let rows = doc.lod_rows();
    let full = rows.first().map_or(0, |r| r.triangles).max(1);
    let current = doc.active_lod_level(screen_size);
    let current_tris = rows
        .get(current)
        .or_else(|| rows.last())
        .map_or(0, |r| r.triangles);

    // Top-left compact LOD Ribbon pill bar
    let ribbon_pos = rect.left_top() + egui::vec2(8.0, 8.0);
    egui::Area::new(ui.id().with("studio lod ribbon"))
        .fixed_pos(ribbon_pos)
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            egui::Frame::NONE
                .fill(palette.surface.gamma_multiply(0.88))
                .stroke(egui::Stroke::new(1.0, palette.border))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(6, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let auto_selected = doc.lod_preview.is_none();
                        if ui
                            .selectable_label(auto_selected, tr("Auto"))
                            .on_hover_text(
                                tr("Dynamically swap LODs by camera distance (uses renderer screen-size thresholds)"),
                            )
                            .clicked()
                        {
                            doc.lod_preview = None;
                        }
                        for row in &rows {
                            let pct = if row.level == 0 {
                                100.0
                            } else {
                                (row.triangles as f32 / full as f32 * 100.0).round()
                            };
                            let label = format!("LOD {} ({pct:.0}%)", row.level);
                            let locked = doc.lod_preview == Some(row.level);
                            let active_auto = auto_selected && current == row.level;
                            let text = if active_auto {
                                egui::RichText::new(label).color(palette.accent)
                            } else {
                                egui::RichText::new(label)
                            };
                            if ui
                                .selectable_label(locked, text)
                                .on_hover_text(tr_args(
                                    "Lock viewport to LOD {level} ({triangles} triangles)",
                                    &[
                                        ("level", &row.level),
                                        ("triangles", &thousands(row.triangles)),
                                    ],
                                ))
                                .clicked()
                            {
                                doc.lod_preview = Some(row.level);
                            }
                        }
                    });
                });
        });

    // Subtle HUD readout in the top-right corner of the viewport
    let screen_pct = if screen_size.is_finite() {
        format!("{:.0}%", (screen_size * 100.0).min(999.0))
    } else {
        "100%+".to_owned()
    };
    let mode_tag = if doc.lod_preview.is_some() {
        tr(" (Locked)")
    } else {
        ""
    };
    let hud = tr_args(
        "Current: LOD {current}{mode_tag}  |  Triangles: {triangles}  |  Screen Size: {screen_pct}",
        &[
            ("current", &current),
            ("mode_tag", &mode_tag),
            ("triangles", &thousands(current_tris)),
            ("screen_pct", &screen_pct),
        ],
    );
    let painter = ui.painter_at(rect);
    let font = egui::FontId::proportional(theme::type_scale::SMALL);
    let galley = painter.layout_no_wrap(hud, font, palette.text_secondary);
    let pad = egui::vec2(8.0, 4.0);
    let box_size = galley.size() + pad * 2.0;
    let box_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - box_size.x - 8.0, rect.top() + 8.0),
        box_size,
    );
    painter.rect_filled(box_rect, 5.0, palette.surface.gamma_multiply(0.82));
    painter.rect_stroke(
        box_rect,
        5.0,
        egui::Stroke::new(1.0, palette.border),
        egui::StrokeKind::Inside,
    );
    painter.galley(box_rect.min + pad, galley, palette.text_secondary);
}

/// The fold, under the Modifiers panel.
pub(super) fn panel(
    ui: &mut egui::Ui,
    doc: &mut StudioDoc,
    editable: bool,
    notices: &mut Vec<String>,
) {
    let Some(object) = doc.model.objects.get(doc.active) else {
        return;
    };
    if object.mesh.is_none() || doc.model.is_lod_copy(doc.active) {
        return;
    }
    ui.add_space(8.0);
    let mut header = egui::CollapsingHeader::new(tr(LODS_HEADER))
        .id_salt(LODS_HEADER)
        .id_salt("studio lods")
        .default_open(false);
    // Previewing a locked level keeps the fold open, so it can be turned off.
    if doc.lod_preview.is_some_and(|level| level > 0) {
        header = header.open(Some(true));
    }
    header
        .show(ui, |ui| sections(ui, doc, editable, notices))
        .header_response
        .on_hover_text(tr(
            "Simpler copies the game draws when the model is small on screen: \
             their sizes, how much each keeps, and a preview",
        ));
}

fn sections(ui: &mut egui::Ui, doc: &mut StudioDoc, editable: bool, notices: &mut Vec<String>) {
    let palette = theme::palette(ui.ctx());
    let rows = doc.lod_rows();
    let full = rows.first().map_or(0, |row| row.triangles).max(1);
    egui::Grid::new("studio lod rows")
        .num_columns(3)
        .spacing([12.0, 2.0])
        .show(ui, |ui| {
            for row in &rows {
                ui.label(tr_args("LOD {level}", &[("level", &row.level)]));
                ui.label(tr_args(
                    "{count} triangles",
                    &[("count", &thousands(row.triangles))],
                ));
                if row.level == 0 {
                    ui.weak(tr("full"));
                } else {
                    let share = row.triangles as f32 / full as f32 * 100.0;
                    let text = match row.ratio {
                        Some(ratio) => format!("{share:.0}% (asked {:.0}%)", ratio * 100.0),
                        None => format!("{share:.0}%"),
                    };
                    ui.weak(text);
                }
                ui.end_row();
            }
        });
    if rows.len() == 1 {
        ui.weak(tr(
            "No copies yet: the game simplifies it to a half and a quarter itself.",
        ));
    }

    ui.add_space(4.0);
    ui.add_enabled_ui(editable, |ui| {
        for (k, ratio) in doc.lod_ratios.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(tr_args("LOD {level} keeps", &[("level", &(k + 1))]));
                let mut percent = *ratio * 100.0;
                if ui
                    .add(
                        egui::DragValue::new(&mut percent)
                            .range(MIN_LOD_RATIO * 100.0..=100.0)
                            .speed(0.5)
                            .suffix("%"),
                    )
                    .on_hover_text(tr(
                        "The share of the triangles this copy keeps when generated",
                    ))
                    .changed()
                {
                    *ratio = percent / 100.0;
                }
            });
        }
        let has_copies = rows.len() > 1;
        ui.horizontal_wrapped(|ui| {
            let label = if has_copies {
                tr("Regenerate")
            } else {
                tr("Generate LODs")
            };
            if ui
                .add(widgets::button(
                    Role::Secondary,
                    Some(icons::STACK),
                    label,
                    &palette,
                ))
                .on_hover_text(tr(
                    "Add _LOD1 and _LOD2 copies with a Decimate to these shares, \
                     in place of copies already there",
                ))
                .clicked()
                && let Err(why) = doc.generate_lods()
            {
                notices.push(why);
            }
            if ui
                .add_enabled(
                    has_copies,
                    widgets::button(
                        Role::Secondary,
                        Some(icons::TRASH),
                        tr("Remove LODs"),
                        &palette,
                    ),
                )
                .on_hover_text(tr(
                    "Take the copies out; the game simplifies it itself again",
                ))
                .clicked()
                && let Err(why) = doc.remove_lods()
            {
                notices.push(why);
            }
        });
    });

    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Preview"));
        ui.selectable_value(&mut doc.lod_preview, None, tr("Auto"))
            .on_hover_text(tr("Swap LODs dynamically as you zoom the camera"));
        for level in 0..=LOD_RATIOS.len() {
            ui.selectable_value(&mut doc.lod_preview, Some(level), format!("LOD {level}"))
                .on_hover_text(if level == 0 {
                    tr("Lock to the full objects")
                } else {
                    tr("Lock every object to its copy at this level")
                });
        }
    });
}

/// `n` with a comma between thousands.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (k, digit) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
