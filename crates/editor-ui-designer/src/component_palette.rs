//! The left panel's Components section: the ScreenGui's theme (with each
//! preset's colours), the tone and size for the next component, and the
//! UI kit's ready-made components (`components.rs`) to drag onto the
//! artboard or click into the selected frame.

use axcenity_core::{InstanceId, Value};
use axcenity_locale::{tr, tr_args};
use axcenity_ui::kit;
use eframe::egui;

use super::components::{self, COMPONENTS, GROUPS, Look, SIZES};
use super::{CLICK_INSERT_AT, DesignerAction, DesignerScene, UiDesigner, container_for};
use crate::edit::Edit;
use crate::theme;
use crate::widgets;

/// A component being dragged out of the section, in the look picked.
#[derive(Clone, Copy, Debug)]
pub struct ComponentItem {
    pub name: &'static str,
    pub look: Look,
}

/// The narrowest a component tile gets, in points.
const TILE: f32 = 96.0;

/// The action that puts `component` in `parent` at `at`, theming the
/// ScreenGui (`gui`) with the first preset when nothing above `parent` has
/// a theme, so the component doesn't show unstyled.
pub(super) fn insert_action(
    scene: &DesignerScene,
    gui: InstanceId,
    parent: InstanceId,
    item: ComponentItem,
    at: [f32; 2],
) -> Option<DesignerAction> {
    let component = components::Component::named(item.name)?;
    let theme = components::theme_above(scene.world, parent)
        .is_none()
        .then(|| (gui, kit::THEMES[0].name.to_owned()));
    Some(DesignerAction::InsertComponent {
        parent,
        name: component.name.to_owned(),
        clipboard: component.clipboard(item.look, at),
        theme,
    })
}

impl UiDesigner {
    /// Shows Components in the left panel, as its switch does.
    #[cfg(any(test, feature = "test-support"))]
    pub fn show_components(&mut self) {
        self.show_components = true;
    }

    /// The top of the left panel: the Elements palette or the kit's
    /// Components, picked with a switch, so the Hierarchy under it stays
    /// near the top.
    pub(super) fn elements_or_components(
        &mut self,
        ui: &mut egui::Ui,
        scene: &DesignerScene,
        gui: InstanceId,
        actions: &mut Vec<DesignerAction>,
    ) {
        widgets::segmented_tips(
            ui,
            &mut self.show_components,
            &[
                (false, None, tr("Elements")),
                (true, None, tr("Components")),
            ],
            &[
                tr("Plain elements to build your own: frames, text, buttons"),
                tr("Ready-made pieces in a theme: buttons, cards, menus, loading bars"),
            ],
        );
        ui.add_space(4.0);
        if self.show_components {
            self.components_section(ui, scene, gui, actions);
        } else {
            self.palette(ui, scene, gui, actions);
        }
    }

    fn components_section(
        &mut self,
        ui: &mut egui::Ui,
        scene: &DesignerScene,
        gui: InstanceId,
        actions: &mut Vec<DesignerAction>,
    ) {
        let palette = theme::palette(ui.ctx());
        // The ScreenGui's theme.
        let current = scene
            .world
            .get(gui)
            .and_then(|instance| instance.property("Theme"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned();
        ui.horizontal(|ui| {
            ui.label(tr("Theme"));
            if let Some(colors) = kit::swatch(&current) {
                paint_swatch(ui, colors);
            }
            let shown = if current.is_empty() {
                tr("None")
            } else {
                current.as_str()
            };
            ui.add_enabled_ui(scene.editing, |ui| {
                ui.menu_button(format!("{shown} {}", theme::icons::CARET_DOWN), |ui| {
                    let mut pick = |ui: &mut egui::Ui, name: &str, about: &str| {
                        let response = ui
                            .horizontal(|ui| {
                                match kit::swatch(name) {
                                    Some(colors) => paint_swatch(ui, colors),
                                    None => {
                                        ui.add_space(SWATCH_WIDTH + ui.spacing().item_spacing.x);
                                    }
                                }
                                ui.selectable_label(
                                    current.eq_ignore_ascii_case(name),
                                    if name.is_empty() { tr("None") } else { name },
                                )
                            })
                            .inner
                            .on_hover_text(about);
                        if response.clicked() {
                            actions.push(DesignerAction::Edit(
                                gui,
                                Edit::Property("Theme", Value::String(name.to_owned())),
                            ));
                            ui.close();
                        }
                    };
                    pick(ui, "", tr("No kit: only the project's own stylesheets"));
                    for preset in kit::THEMES {
                        pick(ui, preset.name, preset.about);
                    }
                });
            });
        })
        .response
        .on_hover_text(tr(
            "The look of the UI kit's components in this Screen. Any Panel can have a \
             Theme of its own too (Properties ▸ Theme).",
        ));
        // The tone and size of what's put in next.
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("component tone")
                .selected_text(self.look.tone)
                .width(84.0)
                .show_ui(ui, |ui| {
                    for &tone in kit::TONES {
                        ui.selectable_value(&mut self.look.tone, tone, tone);
                    }
                })
                .response
                .on_hover_text(tr(
                    "The colour of the next component: a class such as primary",
                ));
            let size_name = SIZES
                .iter()
                .find(|(class, _)| *class == self.look.size)
                .map_or(tr("Medium"), |(_, name)| tr(name));
            egui::ComboBox::from_id_salt("component size")
                .selected_text(size_name)
                .width(70.0)
                .show_ui(ui, |ui| {
                    for &(class, name) in SIZES {
                        ui.selectable_value(&mut self.look.size, class, tr(name));
                    }
                })
                .response
                .on_hover_text(tr(
                    "The size of the next component: a class such as sm or lg",
                ));
        });
        // The components, by group.
        let gap = 4.0;
        let width = ui.available_width();
        let columns = ((width + gap) / (TILE + gap)).floor().max(1.0) as usize;
        let cell = egui::vec2(
            ((width - gap * (columns - 1) as f32) / columns as f32).max(1.0),
            ui.spacing().interact_size.y + 2.0,
        );
        let sense = if scene.editing {
            egui::Sense::click_and_drag()
        } else {
            egui::Sense::hover()
        };
        for group in GROUPS {
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(tr(group))
                    .size(theme::type_scale::CAPTION)
                    .color(palette.text_weak),
            );
            let in_group: Vec<_> = COMPONENTS.iter().filter(|c| c.group == *group).collect();
            for row in in_group.chunks(columns) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for component in row {
                        let (rect, response) = ui.allocate_exact_size(cell, sense);
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                scene.editing,
                                tr_args("{name} component", &[("name", &tr(component.name))]),
                            )
                        });
                        widgets::paint_hover(ui, rect, &response, false, theme::radius::CARD);
                        ui.painter().rect_stroke(
                            rect,
                            6.0,
                            egui::Stroke::new(1.0_f32, palette.border),
                            egui::StrokeKind::Inside,
                        );
                        let color = if scene.editing {
                            palette.text
                        } else {
                            palette.text_weak
                        };
                        let galley = widgets::elided(
                            ui,
                            tr(component.name).to_owned(),
                            egui::FontId::proportional(theme::type_scale::BODY),
                            color,
                            (rect.width() - 12.0).max(1.0),
                            1,
                        );
                        ui.painter().galley(
                            egui::pos2(rect.left() + 6.0, rect.center().y - galley.size().y * 0.5),
                            galley,
                            color,
                        );
                        let item = ComponentItem {
                            name: component.name,
                            look: self.look,
                        };
                        response.dnd_set_drag_payload(item);
                        if response.dragged()
                            && let Some(pointer) = ui.ctx().pointer_latest_pos()
                        {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                            let layer = egui::LayerId::new(egui::Order::Tooltip, response.id);
                            ui.ctx().layer_painter(layer).text(
                                pointer + egui::vec2(12.0, 8.0),
                                egui::Align2::LEFT_TOP,
                                tr(component.name),
                                egui::FontId::proportional(theme::type_scale::BODY),
                                palette.accent_text,
                            );
                        }
                        if response.clicked() {
                            let parent = container_for(scene.world, gui, scene.selected);
                            actions.extend(insert_action(
                                scene,
                                gui,
                                parent,
                                item,
                                CLICK_INSERT_AT,
                            ));
                        }
                        response.on_hover_text(tr_args(
                            "{about}. Drag onto the artboard, or click to add to the selected frame.",
                            &[("about", &tr(component.about))],
                        ));
                    }
                });
            }
        }
    }
}

/// How wide a theme's swatch is, in points.
const SWATCH_WIDTH: f32 = 40.0;

/// A theme's colours as a little strip: its page with its text, primary,
/// secondary and accent as dots on it.
fn paint_swatch(
    ui: &mut egui::Ui,
    [page, text, primary, secondary, accent]: [axcenity_core::Color3; 5],
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(SWATCH_WIDTH, 14.0), egui::Sense::hover());
    let color = |c: axcenity_core::Color3| {
        egui::Color32::from_rgb(
            (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        )
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, color(page));
    painter.rect_stroke(
        rect,
        4.0,
        egui::Stroke::new(1.0_f32, color(text).gamma_multiply(0.35)),
        egui::StrokeKind::Inside,
    );
    for (i, dot) in [primary, secondary, accent].into_iter().enumerate() {
        let middle = egui::pos2(rect.left() + 8.0 + i as f32 * 12.0, rect.center().y);
        painter.circle_filled(middle, 4.0, color(dot));
    }
}
