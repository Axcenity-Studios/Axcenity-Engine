//! The mode rail down the editor's left side (layout A, Paul 2026-12-29:
//! the ribbon's eight tabs read as "an infinite switchboard"). Each mode is
//! a task: Build, World, Characters, Interface, Code and Test. A mode holds
//! one or two of the built-in ribbon tabs as its pages, so every group and
//! button the tabs had is still there, a click on the rail away. People's
//! own tabs sit under the modes.

use axcenity_locale::{tr, tr_key};
use eframe::egui;

use super::{ActiveTab, BuiltInTab, RibbonTabs};
use crate::theme::{self, icons, type_scale};
use crate::widgets;

/// How wide the rail is, in points.
pub const RAIL_WIDTH: f32 = 76.0;

/// One task the editor is used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Build,
    World,
    Transport,
    Characters,
    Interface,
    Code,
    Test,
}

impl Mode {
    pub const ALL: [Mode; 7] = [
        Mode::Build,
        Mode::World,
        Mode::Transport,
        Mode::Characters,
        Mode::Interface,
        Mode::Code,
        Mode::Test,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Mode::Build => tr("Build"),
            Mode::World => tr("World"),
            Mode::Transport => tr("Transport"),
            Mode::Characters => tr("Characters"),
            Mode::Interface => tr("Interface"),
            Mode::Code => tr("Code"),
            Mode::Test => tr("Test"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Mode::Build => icons::HAMMER,
            Mode::World => icons::GLOBE_HEMISPHERE_WEST,
            Mode::Transport => icons::TRAIN,
            Mode::Characters => icons::PERSON_SIMPLE,
            Mode::Interface => icons::LAYOUT,
            Mode::Code => icons::CODE,
            Mode::Test => icons::FLASK,
        }
    }

    /// What it's for, and which tabs it was, for its tooltip.
    pub fn about(self) -> &'static str {
        match self {
            Mode::Build => tr(
                "Place parts, move and snap them, floor plans, sketches, solids and models. \
                 Was the Create and Build tabs.",
            ),
            Mode::World => tr("Terrain, nature, lights, sky and effects. Was the World tab."),
            Mode::Transport => tr(
                "Roads, trains, metro, buses, ferries and vehicles, a tab for each. Their tools \
                 were on World.",
            ),
            Mode::Characters => tr(
                "Characters to place, what they use and where they spawn, then Animation, the \
                 Sequencer, Character Studio and Face Studio. Was the Animate tab.",
            ),
            Mode::Interface => tr("Screens, buttons and text for the game. Was the Interface tab."),
            Mode::Code => tr("Scripts and add-ons. Was the Code and Add-ons tabs."),
            Mode::Test => tr(
                "Play with several clients, check assets, and what the Scene View overlays. Was \
                 the Playtest tab.",
            ),
        }
    }

    /// The built-in tabs it shows, in order: the first opens with it.
    pub fn pages(self) -> &'static [BuiltInTab] {
        match self {
            Mode::Build => &[BuiltInTab::Home, BuiltInTab::Model],
            Mode::World => &[BuiltInTab::World],
            Mode::Transport => &[
                BuiltInTab::Roads,
                BuiltInTab::Trains,
                BuiltInTab::Metro,
                BuiltInTab::Buses,
                BuiltInTab::Ferries,
                BuiltInTab::Planes,
                BuiltInTab::Vehicles,
            ],
            Mode::Characters => &[BuiltInTab::Animate],
            Mode::Interface => &[BuiltInTab::Ui],
            Mode::Code => &[BuiltInTab::Script, BuiltInTab::Plugins],
            Mode::Test => &[BuiltInTab::Test],
        }
    }

    /// The mode a built-in tab is a page of.
    pub fn of(tab: BuiltInTab) -> Mode {
        Mode::ALL
            .into_iter()
            .find(|mode| mode.pages().contains(&tab))
            .unwrap_or(Mode::Build)
    }
}

/// A page's name in its mode's row of pages, where the mode's name is
/// already said ("Build" under Build reads "Shape").
pub fn page_label(tab: BuiltInTab) -> &'static str {
    match tab {
        // Its tools are on the Scene View's bar now.
        BuiltInTab::Home => tr("Parts"),
        BuiltInTab::Model => tr("Shape & Models"),
        BuiltInTab::Script => tr("Scripts"),
        BuiltInTab::Plugins => tr("Add-ons"),
        tab => tab.label(),
    }
}

/// Which tab a page was, for its tooltip.
pub fn page_about(tab: BuiltInTab) -> String {
    if Mode::of(tab) == Mode::Transport {
        // New with the mode: no tab of its own before.
        return tab
            .groups()
            .first()
            .map_or("", |g| tr(g.description()))
            .to_owned();
    }
    tr_args_was(tab.label())
}

fn tr_args_was(old: &str) -> String {
    axcenity_locale::tr_args(WAS_TAB, &[("tab", &old)])
}

const WAS_TAB: &str = tr_key("Was the {tab} tab.");

impl RibbonTabs {
    /// The mode showing: the one whose page is active, none for a custom tab.
    pub fn mode(&self) -> Option<Mode> {
        match self.active {
            ActiveTab::BuiltIn(tab) => Some(Mode::of(tab)),
            ActiveTab::Custom(_) => None,
        }
    }

    /// Shows `mode` at the page it showed last, or its first.
    pub fn set_mode(&mut self, mode: Mode) {
        if self.mode() == Some(mode) {
            return;
        }
        let page = self
            .last_page
            .iter()
            .copied()
            .find(|page| Mode::of(*page) == mode)
            .unwrap_or(mode.pages()[0]);
        self.active = ActiveTab::BuiltIn(page);
    }

    /// Notes the page showing, so its mode comes back to it.
    pub(super) fn remember_page(&mut self) {
        if let ActiveTab::BuiltIn(tab) = self.active {
            self.last_page
                .retain(|page| Mode::of(*page) != Mode::of(tab));
            self.last_page.push(tab);
        }
    }

    /// The rail: a button per mode, then people's own tabs and + to make one.
    pub fn rail(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.add_space(theme::space::S);
        ui.vertical_centered(|ui| {
            let showing = self.mode();
            for mode in Mode::ALL {
                let response = rail_button(ui, mode.icon(), mode.label(), showing == Some(mode))
                    .on_hover_text(mode.about());
                if response.clicked() {
                    self.set_mode(mode);
                }
            }
            if !self.custom.is_empty() {
                ui.add_space(theme::space::XS);
                ui.separator();
                ui.add_space(theme::space::XS);
            }
            let mut remove = None;
            for index in 0..self.custom.len() {
                let active = self.active == ActiveTab::Custom(index);
                let (glyph, name) = (self.custom[index].glyph(), self.custom[index].name.clone());
                let response = rail_button(ui, glyph, &name, active)
                    .on_hover_text(tr("Your tab. Right-click to change or delete it."));
                if response.clicked() {
                    self.active = ActiveTab::Custom(index);
                }
                if self.custom_tab_menu(&response, index) {
                    remove = Some(index);
                }
            }
            if let Some(index) = remove {
                self.remove_custom(index);
            }
            ui.add_space(theme::space::XS);
            if widgets::icon_button(
                ui,
                icons::PLUS,
                tr("Make your own tab from any of the ribbon's groups."),
                false,
            )
            .clicked()
            {
                self.edit(None);
            }
        });
        self.remember_page();
    }
}

/// A mode's button: its icon over its name, a filled accent tile when
/// it's showing.
fn rail_button(ui: &mut egui::Ui, icon: &str, label: &str, active: bool) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let size = egui::vec2(RAIL_WIDTH - 8.0, 50.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
    let hover = theme::ease(ui.ctx(), response.id.with("hover"), response.hovered());
    let painter = ui.painter();
    if active {
        painter.rect_filled(
            rect,
            theme::radius::CARD,
            palette.accent.gamma_multiply(0.22),
        );
    } else if hover > 0.0 {
        painter.rect_filled(
            rect,
            theme::radius::CARD,
            palette.surface.gamma_multiply(hover),
        );
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            theme::radius::CARD,
            egui::Stroke::new(1.0_f32, palette.accent),
            egui::StrokeKind::Inside,
        );
    }
    let color = if active {
        palette.accent
    } else {
        theme::mix(palette.text_weak, palette.text_strong, hover)
    };
    painter.text(
        egui::pos2(rect.center().x, rect.top() + 18.0),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(theme::size::ICON_LARGE),
        color,
    );
    let name = widgets::elided(
        ui,
        label,
        egui::FontId::new(type_scale::CAPTION, theme::medium_family()),
        if active { palette.text_strong } else { color },
        rect.width() - 4.0,
        1,
    );
    let at = egui::pos2(rect.center().x - name.size().x / 2.0, rect.bottom() - 17.0);
    ui.painter().galley(at, name, palette.text_strong);
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every built-in tab is a page of one mode, so nothing it had is lost.
    #[test]
    fn every_built_in_tab_is_a_page_of_one_mode() {
        for tab in BuiltInTab::ALL {
            let modes: Vec<Mode> = Mode::ALL
                .into_iter()
                .filter(|mode| mode.pages().contains(&tab))
                .collect();
            assert_eq!(modes, vec![Mode::of(tab)], "{tab:?}");
        }
    }

    /// A mode opens at the page it showed last.
    #[test]
    fn a_mode_comes_back_to_its_last_page() {
        let mut tabs = RibbonTabs::default();
        assert_eq!(tabs.mode(), Some(Mode::Build));
        tabs.set_active(ActiveTab::BuiltIn(BuiltInTab::Model));
        tabs.remember_page();
        tabs.set_mode(Mode::World);
        assert_eq!(tabs.groups(), BuiltInTab::World.groups());
        tabs.remember_page();
        tabs.set_mode(Mode::Build);
        assert_eq!(tabs.groups(), BuiltInTab::Model.groups());
        tabs.set_mode(Mode::Code);
        assert_eq!(tabs.groups(), BuiltInTab::Script.groups());
    }

    /// The rail draws every mode, and a click on one shows its first page.
    #[test]
    fn clicking_a_mode_on_the_rail_shows_its_page() {
        let ctx = theme::test_context();
        let mut tabs = RibbonTabs::default();
        let mut at = None;
        for _ in 0..2 {
            let output = theme::run(&ctx, Default::default(), |ui| {
                egui::Panel::left("rail")
                    .exact_size(RAIL_WIDTH)
                    .show(ui, |ui| tabs.rail(ui));
            });
            let mut names = Vec::new();
            for clipped in &output.shapes {
                if let egui::Shape::Text(text) = &clipped.shape {
                    names.push(text.galley.text().to_owned());
                    if text.galley.text() == "World" {
                        at = Some(text.visual_bounding_rect().center());
                    }
                }
            }
            for mode in Mode::ALL {
                assert!(names.iter().any(|name| name == mode.label()), "{names:?}");
            }
        }
        let at = at.expect("World is on the rail");
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![press(true)],
            vec![press(false)],
        ] {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            theme::run(&ctx, input, |ui| {
                egui::Panel::left("rail")
                    .exact_size(RAIL_WIDTH)
                    .show(ui, |ui| tabs.rail(ui));
            });
        }
        assert_eq!(tabs.mode(), Some(Mode::World));
        assert_eq!(tabs.groups(), BuiltInTab::World.groups());
    }
}
