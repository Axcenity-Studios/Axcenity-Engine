//! The Settings window (File > Settings…, the start screen's sidebar, or
//! Ctrl+, / Cmd+,): appearance, typography and density, the layout and the
//! ribbon's tabs,
//! this computer's graphics, the keyboard shortcuts, accessibility, and (in
//! a debug editor run from the source tree) rebuilding the engine.
//! Changes apply at once and are saved between runs with the other settings.

use super::*;
use axcenity_locale::{tr, tr_args, tr_key};

use crate::shortcuts;
use crate::theme::{
    Accent, Appearance, Density, Palette, RibbonAlign, ThemeChoice, space, type_scale,
};
use crate::widgets;
use axcenity_render::{
    AmbientOcclusion, AntiAliasing, Capabilities, CloudQuality, DepthOfFieldQuality,
    DynamicResolution, EffectiveGraphics, GraphicsSettings, GrassDetail, MotionBlurQuality,
    Quality, RAY_TRACING_DISTANCE_RANGE, RENDER_SCALE_RANGE, RayShadowResolution,
    RayTracedAmbientOcclusion, RayTracedGlobalIllumination, RayTracedReflections, RayTracedShadows,
    ReflectionQuality, SOFTWARE_GI_CAP, ShadowQuality, TARGET_FPS_RANGE, TEXTURE_BUDGET_RANGE,
    TextureQuality, UPSCALE_SHARPNESS_RANGE, Upscaler, UpscalingMode,
};

/// The file beside eframe's saved settings that says whether the GPU is
/// opened with hardware ray tracing: the device is made before the app (and
/// its settings) exists, so the choice is kept where `main` can read it.
fn ray_tracing_file() -> Option<std::path::PathBuf> {
    eframe::storage_dir(crate::APP_ID).map(|folder| folder.join("hardware-ray-tracing.txt"))
}

/// Whether Settings > Graphics > Hardware ray tracing was on when the
/// editor last saved. Off without the file.
pub(crate) fn saved_ray_tracing() -> bool {
    ray_tracing_file()
        .and_then(|file| std::fs::read_to_string(file).ok())
        .is_some_and(|text| text.trim() == "on")
}

/// Keeps `on` for the next start ([`saved_ray_tracing`]). Never in tests.
pub(super) fn remember_ray_tracing(on: bool) {
    if cfg!(test) || saved_ray_tracing() == on {
        return;
    }
    if let Some(file) = ray_tracing_file() {
        let _ = std::fs::create_dir_all(file.parent().unwrap_or(&file));
        if let Err(err) = std::fs::write(&file, if on { "on" } else { "off" }) {
            log::warn!("couldn't keep the hardware ray tracing setting: {err}");
        }
    }
}

/// The pages of the Settings window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SettingsPage {
    #[default]
    Appearance,
    Typography,
    Layout,
    /// AutoRecover (`app/autorecover.rs`).
    Saving,
    /// Programs the editor opens files in: Blender (`blender.rs`).
    Tools,
    /// Git repositories of assets for every project
    /// (`app/asset_libraries.rs`).
    Libraries,
    /// The optional voice add-on's models (`app/voice_settings.rs`).
    Voices,
    /// What the Scene view draws while editing (the menu bar's Viewport).
    Viewport,
    Graphics,
    Shortcuts,
    Accessibility,
    /// Update checks (`app/updates.rs`).
    Updates,
    /// The Assistant panel's models (`app/assistant_settings.rs`).
    Assistant,
    /// MCP clients working in this window (`app/mcp/live.rs`).
    Ai,
    /// Name, colour and invite defaults (`app/team_panel.rs`).
    TeamCreate,
    /// Only in a debug editor run from the source tree (`engine.rs`).
    Engine,
    /// The open project's own settings, which live in its folder. Listed
    /// apart from the rest, which are the user's.
    Project,
    /// The project's Axcenity Shield policy, `shield.json`
    /// (`settings/security.rs`).
    Security,
}

impl SettingsPage {
    pub(super) const ALL: &[SettingsPage] = &[
        SettingsPage::Appearance,
        SettingsPage::Typography,
        SettingsPage::Layout,
        SettingsPage::Saving,
        SettingsPage::Tools,
        SettingsPage::Libraries,
        SettingsPage::Voices,
        SettingsPage::Viewport,
        SettingsPage::Graphics,
        SettingsPage::Shortcuts,
        SettingsPage::Accessibility,
        SettingsPage::Updates,
        SettingsPage::Assistant,
        SettingsPage::Ai,
        SettingsPage::TeamCreate,
        SettingsPage::Engine,
        SettingsPage::Project,
        SettingsPage::Security,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            SettingsPage::Appearance => tr("Appearance"),
            SettingsPage::Typography => tr("Text & density"),
            SettingsPage::Layout => tr("Layout & ribbon"),
            SettingsPage::Saving => tr("Saving"),
            SettingsPage::Tools => tr("External tools"),
            SettingsPage::Libraries => tr("Asset libraries"),
            SettingsPage::Voices => tr("Voices"),
            SettingsPage::Viewport => tr("Viewport"),
            SettingsPage::Graphics => tr("Graphics"),
            SettingsPage::Shortcuts => tr("Shortcuts"),
            SettingsPage::Accessibility => tr("Accessibility"),
            SettingsPage::Updates => tr("Updates"),
            SettingsPage::Assistant => tr("AI assistant"),
            SettingsPage::Ai => tr("AI connections"),
            SettingsPage::TeamCreate => tr("Collaborate"),
            SettingsPage::Engine => tr("Engine"),
            SettingsPage::Project => tr("This project"),
            SettingsPage::Security => tr("Security"),
        }
    }

    pub(super) fn icon(self) -> &'static str {
        match self {
            SettingsPage::Appearance => icons::PALETTE,
            SettingsPage::Typography => icons::TEXT_AA,
            SettingsPage::Layout => icons::LAYOUT,
            SettingsPage::Saving => icons::FLOPPY_DISK,
            SettingsPage::Tools => icons::WRENCH,
            SettingsPage::Libraries => icons::BOOKS,
            SettingsPage::Voices => icons::USER_SOUND,
            SettingsPage::Viewport => icons::CUBE_FOCUS,
            SettingsPage::Graphics => icons::MONITOR,
            SettingsPage::Shortcuts => icons::KEYBOARD,
            SettingsPage::Accessibility => icons::EYE,
            SettingsPage::Updates => icons::ARROW_CIRCLE_UP,
            SettingsPage::Assistant => icons::CHAT_CIRCLE_DOTS,
            SettingsPage::Ai => icons::ROBOT,
            SettingsPage::TeamCreate => icons::USERS_THREE,
            SettingsPage::Engine => icons::HAMMER,
            SettingsPage::Project => icons::FOLDER_SIMPLE,
            SettingsPage::Security => icons::SHIELD_CHECK,
        }
    }
}

mod appearance;
mod graphics;
mod memory_budget;
mod multiplayer;
mod search;
mod security;

use crate::widgets::Tip;
use appearance::*;
use graphics::*;
pub(crate) use multiplayer::MultiplayerDraft;
use search::*;
pub(super) use search::{SEARCHABLE, find_setting, found, section};
pub(crate) use security::SecurityState;

/// Whether Settings is open, on which page, and transient Shortcuts UI state.
#[derive(Default)]
pub(super) struct SettingsWindow {
    pub open: bool,
    pub page: SettingsPage,
    pub shortcut_query: String,
    pub recording_shortcut: Option<shortcuts::Action>,
    pub shortcut_conflict: Option<(
        shortcuts::Action,
        egui::KeyboardShortcut,
        Vec<shortcuts::Action>,
    )>,
    /// The Shortcuts page's groups folded to their headers. A search opens
    /// every group that has a match.
    pub folded_shortcuts: std::collections::HashSet<shortcuts::Context>,
}

const WINDOW_SIZE: egui::Vec2 = egui::vec2(780.0, 540.0);
const NAV_WIDTH: f32 = 172.0;

/// The Viewport page's Guides switches and the grid's strength
/// (`EditorApp::guides`).
type Guides = ([bool; 8], f32);

/// How the Guides start in a new install, as `EditorApp::new` sets them:
/// light cones and the game's UI off, the rest on.
const GUIDES_START: Guides = (
    [false, false, true, true, true, true, true, true],
    DEFAULT_GRID_STRENGTH,
);

/// The Settings window's size: [`WINDOW_SIZE`], or as tall as
/// [`tall_settings_window`] asked.
fn window_size(ctx: &egui::Context) -> egui::Vec2 {
    let tall: Option<f32> = ctx.data(|d| d.get_temp(tall_window_id()));
    tall.map_or(WINDOW_SIZE, |height| egui::vec2(WINDOW_SIZE.x, height))
}

/// Draws the Settings window `height` points tall in `ctx`, so a whole
/// page shows without scrolling (the panel gallery, `scripts/panel-gallery/`).
#[cfg(test)]
pub(super) fn tall_settings_window(ctx: &egui::Context, height: f32) {
    ctx.data_mut(|d| d.insert_temp(tall_window_id(), height));
}

fn tall_window_id() -> egui::Id {
    egui::Id::new("settings window tall")
}

impl EditorApp {
    /// Changes the look to `appearance`, fading from the old background if
    /// the theme changed, and remembers it.
    pub(super) fn set_appearance(&mut self, ctx: &egui::Context, appearance: Appearance) {
        if appearance == self.appearance {
            return;
        }
        let old_background = theme::palette(ctx).panel;
        let theme_changed = appearance.theme != self.appearance.theme;
        self.appearance = appearance;
        theme::apply(ctx, &self.appearance);
        if theme_changed {
            theme::start_crossfade(ctx, old_background);
        }
    }

    /// The Settings window, while it's open.
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings.open {
            self.settings.recording_shortcut = None;
            return;
        }
        let mut open = true;
        let mut restart = false;
        let mut appearance = self.appearance.clone();
        let size = window_size(ctx);
        widgets::tool_window(icons::GEAR_SIX, tr("Settings"))
            .id("settings window")
            .fixed(size)
            .show(ctx, &mut open, |ui| {
                // Keep the inner layout strictly within the fixed window width so
                // wide page content can never push the body past the top bar.
                let body_width = ui.available_width();
                let body_height = ui.available_height().max(size.y - 36.0);
                ui.set_max_width(body_width);
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(NAV_WIDTH);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let palette = theme::palette(ui.ctx());
                        ui.label(widgets::micro(tr("Editor"), palette.text_weak))
                            .tip(tr("Yours: saved on this computer, for every project."));
                        for &page in SettingsPage::ALL {
                            if page == SettingsPage::Engine && self.rebuilds.source.is_none() {
                                continue;
                            }
                            if page == SettingsPage::Project {
                                ui.add_space(space::M);
                                ui.label(widgets::micro(tr("Project"), palette.text_weak))
                                    .tip(tr(
                                        "Saved in the project's folder, for everyone who opens it.",
                                    ));
                            }
                            let selected = self.settings.page == page;
                            if widgets::nav_item(ui, page.icon(), page.label(), None, selected)
                                .clicked()
                            {
                                if self.settings.page != page {
                                    self.settings.recording_shortcut = None;
                                }
                                self.settings.page = page;
                            }
                        }
                    });
                    ui.separator();
                    let page_width = (ui.available_width() - 2.0).max(240.0);
                    egui::ScrollArea::vertical()
                        .id_salt("settings page")
                        .max_width(page_width)
                        .max_height(body_height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_min_height(body_height);
                            ui.set_width(page_width - 12.0);
                            ui.set_max_width(page_width - 12.0);
                            ui.add_space(space::XXS);
                            ui.vertical(|ui| match self.settings.page {
                                SettingsPage::Appearance => appearance_page(ui, &mut appearance),
                                SettingsPage::Typography => typography_page(ui, &mut appearance),
                                SettingsPage::Layout => self.layout_page(ui, &mut appearance),
                                SettingsPage::Saving => self.saving_page(ui),
                                SettingsPage::Tools => self.tools_page(ui),
                                SettingsPage::Libraries => self.asset_libraries_page(ui),
                                SettingsPage::Voices => self.voices_page(ui),
                                SettingsPage::Viewport => self.viewport_page(ui),
                                SettingsPage::Graphics => {
                                    let capabilities = self.capabilities.unwrap_or_default();
                                    let drawn = self.last_drawn.map(|drawn| drawn.cost.stats);
                                    restart |= graphics_page(
                                        ui,
                                        &mut self.graphics,
                                        &capabilities,
                                        drawn.as_ref(),
                                    );
                                }
                                SettingsPage::Shortcuts => self.shortcuts_page(ui),
                                SettingsPage::Accessibility => {
                                    accessibility_page(ui, &mut appearance);
                                }
                                SettingsPage::Updates => self.updates_page(ui),
                                SettingsPage::Assistant => self.assistant_settings_page(ui),
                                SettingsPage::Ai => self.ai_page(ui),
                                SettingsPage::TeamCreate => self.team_settings_page(ui),
                                SettingsPage::Engine => self.engine_page(ui),
                                SettingsPage::Project => self.project_page(ui),
                                SettingsPage::Security => self.security_page(ui),
                            });
                        });
                });
            });
        self.set_appearance(ctx, appearance);
        if !open {
            self.settings.open = false;
            self.settings.recording_shortcut = None;
        }
        if restart {
            self.restart_editor();
        }
    }

    /// Layout & ribbon: the layout presets and saved layouts, the custom
    /// ribbon tabs, and the start screen's navigation. Which panels show is
    /// the ribbon's Panels ▾ menu and View › Panels, not a list here.
    fn layout_page(&mut self, ui: &mut egui::Ui, appearance: &mut Appearance) {
        page_title(
            ui,
            SettingsPage::Layout.label(),
            tr("Where the panels go, and the ribbon's tabs."),
        );
        let palette = theme::palette(ui.ctx());
        // The presets and saved layouts of View › Layout (design system V17).
        section(ui, tr_key("Layouts"));
        // The one in use is outlined in the accent, as View › Layout ticks it.
        ui.horizontal_wrapped(|ui| {
            for preset in crate::layout::Preset::ALL {
                let in_use = self.layout.is_preset(preset);
                if ui
                    .add(layout_choice(
                        in_use,
                        theme::with_icon(preset.icon(), preset.label()),
                        &palette,
                    ))
                    .tip(preset.about())
                    .clicked()
                {
                    self.layout.use_preset(preset);
                }
            }
        });
        let mut delete = None;
        let mut switch = None;
        for (name, text) in &self.saved_layouts.0 {
            ui.horizontal(|ui| {
                let in_use = self.layout.is_saved(text);
                if ui
                    .add(layout_choice(
                        in_use,
                        theme::with_icon(icons::BOOKMARK_SIMPLE, name),
                        &palette,
                    ))
                    .tip(tr("Switch to this saved layout."))
                    .clicked()
                {
                    switch = Some(name.clone());
                }
                if widgets::icon_button(ui, icons::TRASH, tr("Delete this saved layout"), false)
                    .clicked()
                {
                    delete = Some(name.clone());
                }
            });
        }
        if let Some(name) = switch {
            self.use_saved_layout(&name);
        }
        if let Some(name) = delete {
            self.saved_layouts.delete(&name);
        }
        ui.add_space(space::XS);
        ui.horizontal(|ui| {
            if ui
                .add(widgets::button(
                    widgets::Role::Secondary,
                    Some(icons::FLOPPY_DISK),
                    tr("Save Current Layout…"),
                    &palette,
                ))
                .tip(tr(
                    "Keep where the panels are now, by name, to switch back to later.",
                ))
                .clicked()
            {
                self.layout_name = Some(Default::default());
            }
            if ui
                .add(widgets::button(
                    widgets::Role::Secondary,
                    Some(icons::ARROW_COUNTER_CLOCKWISE),
                    tr("Reset Layout"),
                    &palette,
                ))
                .tip(tr("Put every panel back where it starts."))
                .clicked()
            {
                self.layout.reset();
            }
        });
        ui.add_space(space::XS);
        ui.label(
            egui::RichText::new(tr(
                "Show or hide a panel from the Create tab's Panels menu, or View › Panels.",
            ))
            .size(type_scale::CAPTION)
            .color(palette.text_weak),
        );
        ui.add_space(space::S);
        let row = ui.checkbox(&mut appearance.status_bar, tr("Show the status bar"));
        found(ui, &row, "Show the status bar");
        ui.label(
            egui::RichText::new(tr(
                "A strip along the bottom with the newest Console message, the error and \
                 warning counts, background work and how many things are selected.",
            ))
            .size(type_scale::CAPTION)
            .color(palette.text_weak),
        );
        ui.add_space(space::S);
        let row = ui.add_enabled(
            appearance.status_bar,
            egui::Checkbox::new(&mut appearance.next_step, tr("Say what to do next")),
        );
        found(ui, &row, "Say what to do next");
        ui.label(
            egui::RichText::new(tr(
                "The status bar starts with one sentence on what to click or drag now with \
                 the tool in use, and which keys change it.",
            ))
            .size(type_scale::CAPTION)
            .color(palette.text_weak),
        );
        ui.add_space(space::L);
        self.ribbon_tabs_section(ui, &palette);
        ui.add_space(space::L);
        // The start screen's navigation (`start/nav.rs`), saved per user.
        section(ui, tr_key("Start screen navigation"));
        let mut nav = self.start.nav();
        widgets::segmented_tips(
            ui,
            &mut nav.layout,
            &[
                (
                    crate::start::NavLayout::Sidebar,
                    Some(crate::start::NavLayout::Sidebar.icon()),
                    crate::start::NavLayout::Sidebar.label(),
                ),
                (
                    crate::start::NavLayout::TopBar,
                    Some(crate::start::NavLayout::TopBar.icon()),
                    crate::start::NavLayout::TopBar.label(),
                ),
            ],
            &[
                "Projects, Learn and the other pages down the left side.",
                "The pages as tabs across the top, leaving the page the full width.",
            ],
        );
        let folded = ui
            .add_enabled(
                nav.layout == crate::start::NavLayout::Sidebar,
                egui::Checkbox::new(&mut nav.folded, tr("Fold the sidebar to its icons")),
            )
            .tip(tr(
                "Only the pages' icons show, each with a tooltip. Gives the page more room.",
            ));
        found(ui, &folded, "Fold the sidebar to its icons");
        if nav != self.start.nav() {
            self.start.set_nav(nav);
        }
    }

    /// The custom ribbon tabs, each with its icon, name and groups, to edit
    /// or delete, and New Ribbon Tab….
    fn ribbon_tabs_section(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        section(ui, tr_key("Ribbon tabs"));
        ui.label(
            egui::RichText::new(tr(
                "Your own tabs, after the built-in ones: any of the ribbon's groups, in any \
                 order, with any icon.",
            ))
            .color(palette.text_secondary),
        );
        ui.add_space(space::XS);
        let mut edit = None;
        let mut delete = None;
        if self.ribbon_tabs.custom.is_empty() {
            ui.label(
                egui::RichText::new(tr("No tabs of your own yet."))
                    .size(type_scale::CAPTION)
                    .color(palette.text_weak),
            );
        }
        for (index, tab) in self.ribbon_tabs.custom.iter().enumerate() {
            egui::Frame::new()
                .fill(palette.surface)
                .stroke(egui::Stroke::new(1.0_f32, palette.border))
                .corner_radius(theme::radius::CONTROL)
                .inner_margin(space::margin(space::S, space::XS))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tab.glyph())
                                .size(theme::size::ICON_LARGE)
                                .color(palette.accent),
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(egui::RichText::new(&tab.name).color(palette.text_strong));
                            let groups: Vec<&str> =
                                tab.groups.iter().map(|group| group.label()).collect();
                            ui.label(
                                egui::RichText::new(groups.join(" · "))
                                    .size(type_scale::CAPTION)
                                    .color(palette.text_weak),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if widgets::icon_button(ui, icons::TRASH, tr("Delete this tab"), false)
                                .clicked()
                            {
                                delete = Some(index);
                            }
                            if widgets::icon_button(
                                ui,
                                icons::PENCIL_SIMPLE,
                                tr("Edit its name, icon and groups"),
                                false,
                            )
                            .clicked()
                            {
                                edit = Some(index);
                            }
                        });
                    });
                });
            ui.add_space(space::XS);
        }
        if let Some(index) = edit {
            self.ribbon_tabs.edit(Some(index));
        }
        if let Some(index) = delete {
            self.ribbon_tabs.remove_custom(index);
        }
        if ui
            .add(widgets::button(
                widgets::Role::Secondary,
                Some(icons::PLUS),
                tr("New Ribbon Tab…"),
                palette,
            ))
            .tip(tr(
                "Make your own ribbon tab from any of the ribbon's groups.",
            ))
            .clicked()
        {
            self.ribbon_tabs.edit(None);
        }
    }

    /// What the Scene view draws over the world: the same toggles as the
    /// menu bar's Viewport menu, and the grid's strength.
    /// The Viewport page's Guides: light cones, the game's UI, the grid,
    /// the view cube, the wind dial, the viewport bar, the ray tracing badge
    /// and the movement guide, then the grid's strength.
    fn guides(&self) -> Guides {
        (
            [
                self.light_cones,
                self.game_ui,
                self.grid,
                self.view_cube,
                self.wind_dial,
                self.viewport_bar,
                self.ray_badge,
                self.move_guide,
            ],
            self.grid_strength,
        )
    }

    fn set_guides(&mut self, (on, strength): Guides) {
        [
            self.light_cones,
            self.game_ui,
            self.grid,
            self.view_cube,
            self.wind_dial,
            self.viewport_bar,
            self.ray_badge,
            self.move_guide,
        ] = on;
        self.grid_strength = strength;
    }

    fn viewport_page(&mut self, ui: &mut egui::Ui) {
        page_title(
            ui,
            tr("Viewport"),
            tr("What the Scene view draws while you edit. Yours, for every project."),
        );
        let mut guides = self.guides();
        section_with_reset(ui, tr_key("Guides"), &mut guides, &GUIDES_START);
        self.set_guides(guides);
        let row = ui
            .checkbox(
                &mut self.light_cones,
                theme::with_icon(icons::FLASHLIGHT, tr("Show every light's cone")),
            )
            .tip(tr(
                "Off, only the selected light (or the part it's in) shows where it shines.",
            ));
        found(ui, &row, "Show every light's cone");
        let row = ui
            .checkbox(
                &mut self.game_ui,
                theme::with_icon(icons::BROWSER, tr("Show the game's UI while editing")),
            )
            .tip(tr(
                "Off, the game's HUD and menus show only in Play, or while one of their elements \
                 is selected, so they aren't over the scene you're building.",
            ));
        found(ui, &row, "Show the game's UI while editing");
        let row = ui
            .checkbox(
                &mut self.grid,
                theme::with_icon(icons::GRID_NINE, tr("Show the measuring grid")),
            )
            .tip(tr(
                "Lines and distances in units on the ground plate, while editing.",
            ));
        found(ui, &row, "Show the measuring grid");
        // Shown in percent, kept as a fraction.
        let mut percent = self.grid_strength * 100.0;
        let row = ui
            .add_enabled_ui(self.grid, |ui| {
                scrub_row(
                    ui,
                    tr("Grid strength"),
                    &mut percent,
                    MIN_GRID_STRENGTH * 100.0..=MAX_GRID_STRENGTH * 100.0,
                    "%",
                    DEFAULT_GRID_STRENGTH * 100.0,
                )
            })
            .inner
            .tip(tr(
                "How solid the grid's lines are. Lower is easier on the eyes.",
            ));
        if row.changed() {
            self.grid_strength = (percent / 100.0).clamp(MIN_GRID_STRENGTH, MAX_GRID_STRENGTH);
        }
        found(ui, &row, "Grid strength");
        let row = ui.checkbox(
            &mut self.view_cube,
            theme::with_icon(icons::CUBE_FOCUS, tr("Show the view cube")),
        )
        .tip(
            tr("The cube in the viewport's corner that turns the camera to a face, edge or corner."),
        );
        found(ui, &row, "Show the view cube");
        let row = ui
            .checkbox(
                &mut self.wind_dial,
                theme::with_icon(icons::WIND, tr("Show the wind dial")),
            )
            .tip(WIND_DIAL_HINT);
        found(ui, &row, "Show the wind dial");
        let row = ui
            .checkbox(
                &mut self.viewport_bar,
                theme::with_icon(icons::SLIDERS_HORIZONTAL, tr("Show the viewport bar")),
            )
            .tip(VIEWPORT_BAR_HINT);
        found(ui, &row, "Show the viewport bar");
        let row = ui
            .checkbox(
                &mut self.ray_badge,
                theme::with_icon(icons::SUN, tr("Show the ray tracing badge")),
            )
            .tip(RAY_BADGE_HINT);
        found(ui, &row, "Show the ray tracing badge");
        let row = ui
            .checkbox(
                &mut self.move_guide,
                theme::with_icon(icons::ARROWS_OUT_CARDINAL, tr("Show the movement guide")),
            )
            .tip(MOVE_GUIDE_HINT);
        found(ui, &row, "Show the movement guide");
        ui.add_space(space::L);
        let mut shown = axcenity_editor_kit::lengths::shown();
        section_with_reset(ui, tr_key("Units"), &mut shown, &Default::default());
        axcenity_editor_kit::lengths::set(shown);
        let row = ui
            .horizontal(|ui| {
                use axcenity_core::units::LengthUnit;
                ui.label(theme::with_icon(icons::RULER, tr("Show lengths in")));
                let mut shown = axcenity_editor_kit::lengths::shown();
                egui::ComboBox::from_id_salt("shown lengths")
                    .selected_text(length_unit_label(shown))
                    .show_ui(ui, |ui| {
                        for unit in LengthUnit::ALL {
                            ui.selectable_value(&mut shown, unit, length_unit_label(unit));
                        }
                    });
                axcenity_editor_kit::lengths::set(shown);
            })
            .response
            .tip(tr(
                "The unit the movement guide, the grid and floor plan and sketch sizes show \
                 lengths in. Lengths are still stored in units (1 unit = 0.35 m), and any \
                 number box takes a unit after a length: 2m, 30 cm, 5' 6 1/2\".",
            ));
        found(ui, &row, "Show lengths in");
        ui.add_space(space::L);
        section_with_reset(
            ui,
            tr_key("Overlays"),
            &mut self.overlays,
            &OverlayToggles::default(),
        );
        // Two columns, so the list fits without scrolling: what parts and
        // physics do, and sound, AI, streaming and rendering.
        let o = &mut self.overlays;
        let physics: [Overlay<'_>; 8] = [
            (
                &mut o.colliders,
                icons::CUBE,
                tr_key("Show colliders"),
                tr_key("The shape each part collides with, including sensors and terrain."),
            ),
            (
                &mut o.bounds,
                icons::SQUARE,
                tr_key("Show bounds"),
                tr_key("Each part's Size box."),
            ),
            (
                &mut o.constraints,
                icons::LINK_SIMPLE,
                tr_key("Show constraints"),
                tr_key("Welds as lines between their parts, and every Attachment."),
            ),
            (
                &mut o.contacts,
                icons::ARROWS_IN_LINE_VERTICAL,
                tr_key("Show contacts"),
                tr_key("Where parts touch and how hard they push, during Play."),
            ),
            (
                &mut o.bodies,
                icons::CROSSHAIR,
                tr_key("Show bodies"),
                tr_key("Each moving body's center of mass, awake or asleep, during Play."),
            ),
            (
                &mut o.water,
                icons::WAVES,
                tr_key("Show water"),
                tr_key("Where water holds up moving parts, and how hard, during Play."),
            ),
            (
                &mut o.raycasts,
                icons::LINE_SEGMENT,
                tr_key("Show raycasts"),
                tr_key("Recent workspace:Raycast calls during Play."),
            ),
            (
                &mut o.clearances,
                icons::RULER,
                tr_key("Show code checks"),
                tr_key(
                    "Floor plans' door swings and opening widths, their stairs' risers, treads and headroom, rooms' ceilings and ways in and out, against common building-code limits (design hints, not a code review).",
                ),
            ),
        ];
        let rest: [Overlay<'_>; 8] = [
            (
                &mut o.emitters,
                icons::SPEAKER_HIGH,
                tr_key("Show audio emitters"),
                tr_key("Where each spatial Sound is heard from."),
            ),
            (
                &mut o.nav_mesh,
                icons::FOOTPRINTS,
                tr_key("Show navigation mesh"),
                tr_key("Where characters can walk, colored by connected ground."),
            ),
            (
                &mut o.agent_paths,
                icons::PATH,
                tr_key("Show agent paths"),
                tr_key("The path each NavigationAgent is walking, during Play."),
            ),
            (
                &mut o.streaming,
                icons::BROADCAST,
                tr_key("Show streaming"),
                tr_key("What streams around the camera, with World streaming on."),
            ),
            (
                &mut o.stream_editing,
                icons::BROADCAST,
                tr_key("Stream while editing"),
                tr_key(
                    "With World streaming on, leave out what's out of range of the camera while editing, as in Play. What's selected always shows.",
                ),
            ),
            (
                &mut o.light_probes,
                icons::LIGHTBULB,
                tr_key("Show light probes"),
                tr_key(
                    "Each light probe volume's probes, filled with their baked light, and which bakes are missing or out of date.",
                ),
            ),
            (
                &mut o.skeletons,
                icons::BONE,
                tr_key("Show skeletons"),
                tr_key("Rigged MeshParts' bones, posed during Play and at rest while editing."),
            ),
            (
                &mut o.culling,
                icons::FRAME_CORNERS,
                tr_key("Show culling"),
                tr_key(
                    "Holds what's drawn to the current view, and outlines what's drawn and culled. Not saved between runs.",
                ),
            ),
        ];
        ui.columns(2, |columns| {
            for (ui, (heading, overlays)) in columns.iter_mut().zip([
                (tr("Parts and physics"), physics),
                (tr("Sound, AI and rendering"), rest),
            ]) {
                let palette = theme::palette(ui.ctx());
                ui.label(widgets::micro(heading, palette.text_weak));
                for (on, icon, name, tip) in overlays {
                    let row = ui
                        .checkbox(on, theme::with_icon(icon, tr(name)))
                        .tip(tr(tip));
                    found(ui, &row, name);
                }
            }
        });
    }

    fn saving_page(&mut self, ui: &mut egui::Ui) {
        page_title(
            ui,
            tr("Saving"),
            tr("How your unsaved work is kept safe. Yours, for every project."),
        );
        section(ui, tr_key("AutoRecover"));
        let row = ui
            .horizontal(|ui| {
                ui.label(theme::with_icon(
                    icons::CLOCK_COUNTER_CLOCKWISE,
                    tr("Keep a copy of unsaved work"),
                ));
                egui::ComboBox::from_id_salt("autorecover minutes")
                    .selected_text(autorecover::minutes_label(self.autorecover.minutes))
                    .show_ui(ui, |ui| {
                        for minutes in autorecover::MINUTE_CHOICES {
                            ui.selectable_value(
                                &mut self.autorecover.minutes,
                                minutes,
                                autorecover::minutes_label(minutes),
                            );
                        }
                    });
            })
            .response
            .tip(tr(
                "While a project has unsaved changes, a copy of them is written to its \
                 .axcenity/autorecover folder this often. If the editor crashes or the \
                 computer loses power, opening the project offers to recover them. Saving \
                 removes the copy.",
            ));
        found(ui, &row, "Keep a copy of unsaved work");
        let row = ui
            .horizontal(|ui| {
                ui.label(theme::with_icon(
                    icons::ARROW_COUNTER_CLOCKWISE,
                    tr("Undo memory"),
                ));
                let label = |mb: u32| match mb {
                    mb if mb >= 1024 => format!("{} GB", mb / 1024),
                    mb => format!("{mb} MB"),
                };
                egui::ComboBox::from_id_salt("undo memory")
                    .selected_text(label(self.undo_memory_mb))
                    .show_ui(ui, |ui| {
                        for mb in super::undo_budget::UNDO_MB_CHOICES {
                            ui.selectable_value(&mut self.undo_memory_mb, mb, label(mb));
                        }
                    });
                let used = self.undo_bytes().div_ceil(1024 * 1024);
                ui.weak(tr_args("{used} MB used now", &[("used", &used)]));
            })
            .response
            .tip(tr(
                "The most memory undo keeps for the world and the Model Studio. Past it, \
                 the oldest steps can no longer be undone, so a long session doesn't run \
                 out of memory.",
            ));
        found(ui, &row, "Undo memory");
        ui.add_space(space::S);
        ui.label(
            egui::RichText::new(tr(
                "Kept: the world, script tabs and block scripts. Not yet kept: UI graphs, \
                 behavior trees, dialogues, data tables, materials and terrain sculpting, so \
                 save those yourself. A Collaborate session keeps its own copy.",
            ))
            .color(theme::palette(ui.ctx()).text_weak),
        );
    }

    /// Programs the editor opens files in (R15.4): Blender's path.
    fn tools_page(&mut self, ui: &mut egui::Ui) {
        page_title(
            ui,
            tr("External tools"),
            tr("Programs the editor opens your files in. Yours, for every project."),
        );
        section(ui, tr_key("Blender"));
        let blender = crate::blender::find_blender(&self.blender_path);
        // The section names the program, so the row only says what goes in
        // the box; empty, the box says whether it was found anyway.
        let row = ui
            .horizontal(|ui| {
                ui.label(theme::with_icon(icons::ARROW_SQUARE_OUT, tr("Program")));
                // Browse… first from the right, so the box takes what's
                // left whatever length the button's word has.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr("Browse…")).clicked()
                        && let Some(file) = rfd::FileDialog::new()
                            .set_title("Where is Blender?")
                            .pick_file()
                    {
                        self.blender_path = file.to_string_lossy().into_owned();
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.blender_path)
                            .desired_width(ui.available_width().max(120.0))
                            .hint_text(if blender.is_some() {
                                tr("Found automatically")
                            } else {
                                tr("Not found")
                            }),
                    );
                });
            })
            .response
            .tip(tr(
                "The Blender program Edit in Blender opens models in. Leave it empty to use the \
                 one on PATH or in the usual install folder.",
            ));
        found(ui, &row, "Blender");
        ui.add_space(space::S);
        let palette = theme::palette(ui.ctx());
        match blender {
            Some(path) => ui.label(
                egui::RichText::new(format!("Uses {}", path.display())).color(palette.text_weak),
            ),
            None => ui.colored_label(
                palette.warning,
                tr("Blender wasn't found. Install it from blender.org, or browse to it."),
            ),
        };
        ui.label(
            egui::RichText::new(tr(
                "Edit in Blender (on a model in Assets, a MeshPart's Properties or the Model \
                 Studio) opens the .glb there. Save in Blender (Ctrl+S) to send it back: \
                 MeshParts using it reload, and the Model Studio offers to load it again. \
                 Nothing is installed into Blender.",
            ))
            .color(palette.text_weak),
        );
        ui.add_space(space::L);
        self.steam_sdk_section(ui);
        ui.add_space(space::L);
        self.language_server_section(ui);
    }

    /// The Luau language server script tabs type-check with
    /// (`luau_lsp.rs`): which one is used, and downloading the pinned one
    /// for a build that doesn't ship it.
    fn language_server_section(&mut self, ui: &mut egui::Ui) {
        section(ui, tr_key("Luau language server"));
        let palette = theme::palette(ui.ctx());
        let pinned = crate::luau_lsp::pinned();
        // Looked for now, so the page says what the tabs will use. The
        // section names it, so the first line is what was found.
        self.luau.look();
        let row = match &self.luau.found {
            Some((program, source)) => ui.label(
                egui::RichText::new(format!(
                    "Uses {} ({}).",
                    program.display(),
                    source.describe()
                ))
                .color(palette.text_weak),
            ),
            None => ui.colored_label(
                palette.warning,
                tr(
                    "Not found, so scripts get only the editor's own checks (syntax errors and \
                     names the API doesn't have).",
                ),
            ),
        };
        found(ui, &row, "Luau language server");
        if let Some(download) = &self.luau.download {
            ui.add(
                egui::ProgressBar::new(download.progress.fraction())
                    .desired_width(240.0)
                    .show_percentage(),
            );
        } else if self.luau.can_download() {
            if ui
                .button(format!("Download luau-lsp {}", pinned.version))
                .tip(tr(
                    "Into the editor's data folder, checked against the version's hash.",
                ))
                .clicked()
            {
                self.luau.start_download();
            }
            if let Some(reason) = &self.luau.download_failed {
                ui.colored_label(palette.error, format!("The download failed: {reason}"));
            }
        }
        ui.label(
            egui::RichText::new(format!(
                "Code tabs underline type errors and lints from luau-lsp, checked against the \
                 engine's API as you type. Packages include luau-lsp {}; an editor built from \
                 source can download the same version here. AXCENITY_LUAU_LSP names another one.",
                pinned.version
            ))
            .color(palette.text_weak),
        );
    }

    /// The open project's settings: what they are and where each is
    /// changed. They're saved in the project, so they aren't kept with the
    /// user's own on the other pages.
    fn project_page(&mut self, ui: &mut egui::Ui) {
        page_title(
            ui,
            tr("This project"),
            tr(
                "Saved in the project's folder and shared with everyone who opens it. Everything \
                on the other pages is yours, saved on this computer for every project.",
            ),
        );
        let Some(project) = &self.project else {
            ui.weak(tr("Open a project to change its settings."));
            return;
        };
        let palette = theme::palette(ui.ctx());
        ui.label(
            egui::RichText::new(&project.name)
                .size(type_scale::HEADING)
                .color(palette.text_strong),
        );
        ui.label(
            egui::RichText::new(project.folder.display().to_string())
                .size(type_scale::SMALL)
                .color(palette.text_weak),
        );
        ui.add_space(space::L);
        section(ui, tr_key("Project settings"));
        let editing = !self.playing();
        let row = |ui: &mut egui::Ui, icon: &str, name: &'static str, about: &str| {
            // The button, then what it's for under it, so a narrow window
            // wraps the words instead of cutting them off.
            let button = ui
                .add_enabled(
                    editing,
                    widgets::button(widgets::Role::Secondary, Some(icon), name, &palette),
                )
                .on_disabled_hover_text(tr("Press Stop to change it."));
            found(ui, &button, name);
            // Its own column, which isn't justified, so the words keep even
            // spaces (a column stretches each line to both edges).
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(about)
                        .size(type_scale::SMALL)
                        .color(palette.text_secondary),
                );
            });
            ui.add_space(space::S);
            button.clicked()
        };
        // Two by two, so the four take half the height.
        let links = [
            (
                icons::GAME_CONTROLLER,
                tr("Input…"),
                tr("The game's actions and the keys and buttons bound to them."),
            ),
            (
                icons::INTERSECT,
                tr("Collision Groups…"),
                tr("Which groups of parts pass through each other."),
            ),
            (
                icons::GLOBE_HEMISPHERE_WEST,
                "Workspace",
                tr("Gravity, physics and streaming: select it to see them in Properties."),
            ),
            (
                icons::SUN,
                tr("Lighting"),
                tr("The game's sky, time of day, fog and post effects, in Properties."),
            ),
        ];
        let mut clicked = [false; 4];
        for (pair, clicks) in links.chunks(2).zip(clicked.chunks_mut(2)) {
            ui.columns(2, |columns| {
                for ((ui, (icon, name, about)), click) in
                    columns.iter_mut().zip(pair).zip(clicks.iter_mut())
                {
                    *click = row(ui, icon, name, about);
                }
            });
        }
        let [input, groups, workspace, lighting] = clicked;
        if input {
            self.input_settings.open = true;
        }
        if groups {
            self.collision_groups.open = true;
        }
        if workspace {
            let workspace = self.world.workspace();
            self.select_from_viewport(Some(workspace));
        }
        if lighting {
            let lighting = self.world.lighting();
            self.select_from_viewport(Some(lighting));
        }
        ui.add_space(space::S);
        section(ui, tr_key("Multiplayer and Steam"));
        self.multiplayer_settings(ui);
        ui.add_space(space::S);
        section(ui, tr_key("Memory budget"));
        self.memory_budget_settings(ui);
        ui.add_space(space::S);
        section(ui, tr_key("Branding"));
        self.branding_settings(ui);
        ui.label(
            egui::RichText::new(tr(
                "The name, description and splash are on the start screen: open the project's \
                 menu there and pick Settings. Build options are in File > Build Game.",
            ))
            .size(type_scale::SMALL)
            .color(palette.text_weak),
        );
    }
}

/// An overlay's switch on the Viewport page: the flag, its icon, its name
/// (also what search finds) and its tip.
type Overlay<'a> = (&'a mut bool, &'static str, &'static str, &'static str);

/// How wide a number's scrub bar is on a Settings page.
const SCRUB_WIDTH: f32 = 220.0;

/// A number on a Settings page as the inspectors draw one (the flat scrub
/// bar of `numeric::scrub`): `name`, then the bar, [`SCRUB_WIDTH`] wide.
/// Returns the bar's response, changed when the value was.
pub(super) fn scrub_row(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    unit: &str,
    default: f32,
) -> egui::Response {
    ui.horizontal(|ui| {
        ui.label(name);
        ui.allocate_ui(
            egui::vec2(SCRUB_WIDTH, ui.spacing().interact_size.y),
            |ui| axcenity_editor_kit::numeric::scrub(ui, name, value, range, unit, Some(default)),
        )
        .inner
    })
    .inner
}

/// A layout's button in Layout & ribbon: outlined in the accent, with the
/// accent's tint behind it, while it's the layout in use.
fn layout_choice(in_use: bool, text: String, palette: &Palette) -> egui::Button<'static> {
    let button = egui::Button::new(text).selected(in_use);
    if in_use {
        button.stroke(egui::Stroke::new(1.0, palette.accent))
    } else {
        button
    }
}

/// A page's title and a line saying what's on it.
pub(super) fn page_title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    let palette = theme::palette(ui.ctx());
    let row = ui.label(
        egui::RichText::new(title)
            .family(theme::display_family())
            .size(type_scale::HEADING + 2.0)
            .extra_letter_spacing(theme::TITLE_TRACKING)
            .color(palette.text_strong),
    );
    found(ui, &row, title);
    ui.label(egui::RichText::new(subtitle).color(palette.text_secondary));
    ui.add_space(14.0);
}

impl EditorApp {
    /// Searchable, rebindable keyboard shortcuts table (V23).
    fn shortcuts_page(&mut self, ui: &mut egui::Ui) {
        page_title(
            ui,
            tr("Shortcuts"),
            tr("Search every key the editor knows, or click any shortcut to rebind it."),
        );
        let palette = theme::palette(ui.ctx());

        // Capture key presses while recording a new shortcut. Consuming Escape
        // here prevents ToolWindow from closing Settings while canceling.
        if let Some(recording) = self.settings.recording_shortcut
            && let Some(event) = ui.ctx().input_mut(shortcuts::capture_shortcut)
        {
            match event {
                shortcuts::CaptureEvent::Cancel => {
                    self.settings.recording_shortcut = None;
                }
                shortcuts::CaptureEvent::Captured(chord) => {
                    let clashes = shortcuts::conflicts(recording, &chord);
                    shortcuts::set_override(recording, vec![chord]);
                    self.settings.recording_shortcut = None;
                    self.settings.shortcut_conflict =
                        (!clashes.is_empty()).then_some((recording, chord, clashes));
                }
            }
        }

        // Top search bar + customized count + Reset all button.
        let customized = shortcuts::customized_count();
        // Reset all first from the right, so the search takes what's left
        // whatever length the button's words have.
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add_enabled(
                        customized > 0,
                        widgets::button(
                            widgets::Role::Secondary,
                            Some(icons::ARROW_COUNTER_CLOCKWISE),
                            tr("Reset all"),
                            &palette,
                        ),
                    )
                    .tip(tr("Restore every shortcut to its built-in default."))
                    .clicked()
                {
                    shortcuts::reset_all();
                    self.settings.recording_shortcut = None;
                    self.settings.shortcut_conflict = None;
                }
                let search_w = ui.available_width().max(160.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(search_w, 26.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        widgets::search_field(
                            ui,
                            &mut self.settings.shortcut_query,
                            tr("Search shortcuts by action, category or key…"),
                            search_w,
                        );
                    },
                );
            });
        });

        if customized > 0 {
            ui.add_space(space::XXS);
            ui.label(
                egui::RichText::new(format!(
                    "{customized} custom {} active (saved automatically).",
                    if customized == 1 {
                        "shortcut"
                    } else {
                        "shortcuts"
                    }
                ))
                .size(type_scale::CAPTION)
                .color(palette.accent),
            );
        }

        // Conflict banner when a newly bound chord overlaps another action.
        if let Some((bound_action, chord, clashes)) = self.settings.shortcut_conflict.clone() {
            ui.add_space(space::XS);
            egui::Frame::new()
                .fill(theme::mix(palette.surface, palette.warning, 0.14))
                .stroke(egui::Stroke::new(1.0_f32, palette.warning))
                .corner_radius(theme::radius::CONTROL)
                .inner_margin(space::margin(space::S, space::XS))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let clash_names: Vec<String> = clashes
                        .iter()
                        .map(|a| format!("{} ({})", a.label(), a.context().label()))
                        .collect();
                    let chord_label = shortcuts::format_chord(ui.ctx(), &chord);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!(
                                "{} {} ({chord_label}) also matches: {}",
                                icons::WARNING,
                                bound_action.label(),
                                clash_names.join(", ")
                            ))
                            .size(type_scale::SMALL)
                            .color(palette.text_strong),
                        )
                        .wrap(),
                    );
                    ui.add_space(space::XXS);
                    ui.horizontal(|ui| {
                        let any_rebindable = clashes.iter().any(|a| a.is_rebindable());
                        if any_rebindable
                            && ui
                                .button(tr("Unbind conflicting"))
                                .tip(tr(
                                    "Removes this chord from the conflicting rebindable action(s).",
                                ))
                                .clicked()
                        {
                            for clash in &clashes {
                                if clash.is_rebindable() {
                                    let kept: Vec<_> = clash
                                        .keys()
                                        .iter()
                                        .copied()
                                        .filter(|k| k != &chord)
                                        .collect();
                                    shortcuts::set_override(*clash, kept);
                                }
                            }
                            self.settings.shortcut_conflict = None;
                        }
                        if ui.button(tr("Dismiss")).clicked() {
                            self.settings.shortcut_conflict = None;
                        }
                    });
                });
        }

        ui.add_space(space::S);

        let query = self.settings.shortcut_query.trim().to_lowercase();
        let actions = shortcuts::Action::all();
        let row_width = ui.available_width();
        let mut total_shown = 0usize;

        for context in shortcuts::Context::ALL {
            let ctx_matches = !query.is_empty()
                && (context.label().to_lowercase().contains(&query)
                    || context.about().to_lowercase().contains(&query));
            let matching: Vec<shortcuts::Action> = actions
                .iter()
                .copied()
                .filter(|action| action.context() == context)
                .filter(|action| {
                    if query.is_empty() || ctx_matches {
                        return true;
                    }
                    action.label().to_lowercase().contains(&query)
                        || action.text(ui.ctx()).to_lowercase().contains(&query)
                })
                .collect();
            if matching.is_empty() {
                continue;
            }
            total_shown += matching.len();

            // The group's header folds it; a search shows every match.
            let folded = query.is_empty() && self.settings.folded_shortcuts.contains(&context);
            let header = shortcut_group_header(ui, context, matching.len(), folded, &palette);
            if header.clicked() && query.is_empty() {
                if folded {
                    self.settings.folded_shortcuts.remove(&context);
                } else {
                    self.settings.folded_shortcuts.insert(context);
                }
            }
            if folded {
                ui.add_space(space::XXS);
                continue;
            }
            ui.label(
                egui::RichText::new(context.about())
                    .size(type_scale::SMALL)
                    .color(palette.text_weak),
            );
            ui.add_space(space::XS);

            for (row_idx, action) in matching.into_iter().enumerate() {
                let is_recording = self.settings.recording_shortcut == Some(action);
                let is_custom = action.is_customized();
                let rebindable = action.is_rebindable();
                let keys_text = action.text(ui.ctx());

                let row_bg = if is_recording {
                    palette.accent_soft
                } else if row_idx % 2 == 1 {
                    theme::mix(palette.panel, palette.surface, 0.55)
                } else {
                    egui::Color32::TRANSPARENT
                };

                egui::Frame::new()
                    .fill(row_bg)
                    .corner_radius(theme::radius::CONTROL)
                    .inner_margin(egui::Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        ui.set_width((row_width - 4.0).max(200.0));
                        ui.horizontal(|ui| {
                            let right_reserve = if rebindable { 195.0 } else { 150.0 };
                            let left_width = (ui.available_width() - right_reserve).max(120.0);
                            ui.allocate_ui(egui::vec2(left_width, 20.0), |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    ui.label(egui::RichText::new(action.label()).color(
                                        if is_recording {
                                            palette.accent_text
                                        } else if is_custom {
                                            palette.text_strong
                                        } else {
                                            palette.text_secondary
                                        },
                                    ));
                                    if is_custom {
                                        ui.label(egui::RichText::new("•").color(palette.accent))
                                            .tip(tr("Customized shortcut"));
                                    }
                                });
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if rebindable {
                                        if is_custom
                                            && widgets::icon_button(
                                                ui,
                                                icons::ARROW_COUNTER_CLOCKWISE,
                                                tr("Reset to default"),
                                                false,
                                            )
                                            .clicked()
                                        {
                                            shortcuts::reset(action);
                                            if self.settings.recording_shortcut == Some(action) {
                                                self.settings.recording_shortcut = None;
                                            }
                                            self.settings.shortcut_conflict = None;
                                        }
                                        if !action.keys().is_empty()
                                            && is_recording
                                            && widgets::icon_button(
                                                ui,
                                                icons::PROHIBIT,
                                                tr("Unbind shortcut"),
                                                false,
                                            )
                                            .clicked()
                                        {
                                            shortcuts::set_override(action, Vec::new());
                                            self.settings.recording_shortcut = None;
                                            self.settings.shortcut_conflict = None;
                                        }
                                        let display = if is_recording {
                                            "Press keys… (Esc)".to_owned()
                                        } else if keys_text.is_empty() {
                                            "Unbound".to_owned()
                                        } else {
                                            keys_text
                                        };
                                        let clicked = keycap_button(
                                            ui,
                                            &display,
                                            is_recording,
                                            is_custom,
                                            display == "Unbound",
                                        )
                                        .tip(if is_recording {
                                            "Press the new key combination, or Esc to cancel."
                                        } else {
                                            "Click to rebind this shortcut."
                                        })
                                        .clicked();
                                        if clicked {
                                            self.settings.recording_shortcut =
                                                if is_recording { None } else { Some(action) };
                                        }
                                    } else {
                                        keycap(ui, &keys_text);
                                    }
                                },
                            );
                        });
                    });
            }
            ui.add_space(space::M);
        }

        if total_shown == 0 {
            ui.add_space(space::L);
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "No shortcuts match \"{}\".",
                        self.settings.shortcut_query.trim()
                    ))
                    .color(palette.text_secondary),
                );
                if ui.button(tr("Clear search")).clicked() {
                    self.settings.shortcut_query.clear();
                }
            });
        } else {
            ui.label(
                egui::RichText::new(tr(
                    "In any field, menu or dialog, Enter confirms and Esc cancels or closes.",
                ))
                .size(type_scale::SMALL)
                .color(palette.text_weak),
            );
        }
    }
}

/// A Shortcuts group's header: a chevron, the group's name in small
/// capitals and how many shortcuts it has. Clicking it folds or opens the
/// group.
fn shortcut_group_header(
    ui: &mut egui::Ui,
    context: shortcuts::Context,
    count: usize,
    folded: bool,
    palette: &Palette,
) -> egui::Response {
    let chevron = if folded {
        icons::CARET_RIGHT
    } else {
        icons::CARET_DOWN
    };
    let chevron = egui::RichText::new(chevron)
        .size(type_scale::CAPTION)
        .color(palette.text_weak);
    let name = widgets::micro(context.label(), palette.text_secondary);
    let count = widgets::micro(&count.to_string(), palette.text_weak);
    ui.add(egui::Button::new((chevron, name, count)).frame(false))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .tip(if folded {
            tr("Show this group's shortcuts.")
        } else {
            tr("Fold this group to its name.")
        })
}

/// Interactive keycap button for rebindable shortcuts.
fn keycap_button(
    ui: &mut egui::Ui,
    keys: &str,
    recording: bool,
    customized: bool,
    unbound: bool,
) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let (fill, stroke_color, text_color) = if recording {
        (palette.accent_solid, palette.accent, palette.on_accent)
    } else if customized {
        (palette.accent_soft, palette.accent, palette.accent_text)
    } else if unbound {
        (palette.inset, palette.border, palette.text_muted)
    } else {
        (palette.control, palette.border, palette.text)
    };
    let button = egui::Button::new(
        egui::RichText::new(keys)
            .monospace()
            .size(type_scale::SMALL)
            .color(text_color),
    )
    .fill(fill)
    .stroke(egui::Stroke::new(1.0_f32, stroke_color))
    .corner_radius(theme::radius::CONTROL);
    ui.add(button)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Keys drawn like a key on a keyboard (for fixed gestures / multi-key sets).
fn keycap(ui: &mut egui::Ui, keys: &str) {
    let palette = theme::palette(ui.ctx());
    egui::Frame::new()
        .fill(palette.control)
        .stroke(egui::Stroke::new(1.0_f32, palette.border))
        .corner_radius(theme::radius::CONTROL)
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(keys)
                    .monospace()
                    .size(type_scale::SMALL)
                    .color(palette.text_secondary),
            );
        });
}

#[cfg(test)]
mod tests;

/// A length unit's name in the interface language (Settings > Units).
fn length_unit_label(unit: axcenity_core::units::LengthUnit) -> &'static str {
    use axcenity_core::units::LengthUnit;
    match unit {
        LengthUnit::Units => tr("Units"),
        LengthUnit::Millimetres => tr("Millimeters"),
        LengthUnit::Centimetres => tr("Centimeters"),
        LengthUnit::Metres => tr("Meters"),
        LengthUnit::Inches => tr("Inches"),
        LengthUnit::Feet => tr("Feet"),
        LengthUnit::FeetAndInches => tr("Feet and inches"),
    }
}
