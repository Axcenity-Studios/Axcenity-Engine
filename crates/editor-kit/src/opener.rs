//! What an editor tab shows while nothing is open in it (the Animation
//! window, the Material, Sequencer, Dialogue and Behavior Tree tabs, Model
//! Studio and the rest): instead of a blank page that waits for something
//! to be selected in the Explorer, a start screen listing what that tab
//! can edit. The items edited there lately come first, under Recent, then
//! everything of that kind found in the open place and project, with a
//! filter when there are many, and the ways to make a new one.
//!
//! It only draws. The tab (or the editor) says what's recent and what was
//! found, and does what [`Picked`] asks: open a file, select an object, or
//! make something new. Selecting in the Explorer still works as before.

use eframe::egui::{self, RichText, Sense, vec2};

use crate::theme::{self, icons};
use crate::widgets::{self, Role};

/// From this many found items a filter box shows above them.
pub const FILTER_FROM: usize = 8;
/// The most found items listed at once; typing in the filter narrows them.
pub const MOST_LISTED: usize = 200;
/// How wide the page's content gets.
const MAX_WIDTH: f32 = 620.0;
/// How tall one row is.
const ROW_HEIGHT: f32 = 26.0;

/// One thing the tab can open: a file or an object.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// What [`Picked::Open`] gives back: a project path, or whatever the
    /// tab uses to find an object again.
    pub key: String,
    /// A Phosphor icon for its kind.
    pub icon: &'static str,
    /// Its name, as shown.
    pub name: String,
    /// Where it is (its folder, or the path to the object), shown quieter
    /// beside the name and in full when hovered.
    pub detail: String,
}

impl Item {
    pub fn new(
        key: impl Into<String>,
        icon: &'static str,
        name: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            icon,
            name: name.into(),
            detail: detail.into(),
        }
    }

    /// A project file, by its path: named by its file name without the
    /// given `suffix` (such as `.material.json`), and placed by its folder.
    pub fn file(path: &str, icon: &'static str, suffix: &str) -> Self {
        let (folder, file) = match path.rsplit_once('/') {
            Some((folder, file)) => (folder, file),
            None => ("", path),
        };
        let name = file.strip_suffix(suffix).unwrap_or(file);
        Self::new(path, icon, name, folder)
    }
}

/// A way to make something new, as a button at the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Create {
    pub icon: &'static str,
    pub label: String,
    /// What it makes, when hovered.
    pub hint: String,
}

impl Create {
    pub fn new(icon: &'static str, label: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            icon,
            label: label.into(),
            hint: hint.into(),
        }
    }
}

/// What the start screen shows.
#[derive(Clone, Copy, Debug)]
pub struct Opener<'a> {
    /// Keeps this screen's filter apart from another tab's.
    pub id: &'a str,
    pub icon: &'a str,
    pub title: &'a str,
    /// What the tab is for and how to get something into it.
    pub sentence: &'a str,
    /// The ways to make something new; the first is the main one.
    pub creates: &'a [Create],
    /// Edited here lately, newest first.
    pub recent: &'a [Item],
    /// Everything of the tab's kind found in the place and project.
    pub found: &'a [Item],
    /// The found list's heading, such as "In this project".
    pub found_title: &'a str,
    /// Said when nothing was found.
    pub nothing_found: &'a str,
    /// Whether the buttons make things (off in Play or without a project).
    pub editable: bool,
}

/// What was clicked on the start screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// Open the item with this key.
    Open(String),
    /// Make something new: the index into [`Opener::creates`].
    Create(usize),
}

/// Draws the start screen in a scroll area of its own, filling what's left
/// of `ui`. Returns what was clicked.
pub fn show(ui: &mut egui::Ui, opener: &Opener) -> Option<Picked> {
    egui::ScrollArea::vertical()
        .id_salt(("opener", opener.id))
        .auto_shrink([false, false])
        .show(ui, |ui| body(ui, opener))
        .inner
}

/// Draws the start screen in `ui` as it is, for a tab that already
/// scrolls. Returns what was clicked.
pub fn body(ui: &mut egui::Ui, opener: &Opener) -> Option<Picked> {
    let palette = theme::palette(ui.ctx());
    let mut picked = None;
    let width = ui.available_width().min(MAX_WIDTH);
    ui.add_space(theme::space::M);
    ui.vertical(|ui| {
        ui.set_max_width(width);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(opener.icon)
                    .size(theme::type_scale::TITLE)
                    .color(palette.text_muted),
            );
            ui.label(
                RichText::new(opener.title)
                    .size(theme::type_scale::HEADING)
                    .family(theme::medium_family())
                    .color(palette.text_strong),
            );
        });
        if !opener.sentence.is_empty() {
            ui.add(
                egui::Label::new(RichText::new(opener.sentence).color(palette.text_weak)).wrap(),
            );
        }
        if !opener.creates.is_empty() {
            ui.add_space(theme::space::S);
            ui.horizontal_wrapped(|ui| {
                for (index, create) in opener.creates.iter().enumerate() {
                    let role = if index == 0 {
                        Role::Primary
                    } else {
                        Role::Secondary
                    };
                    let button = widgets::button(role, Some(create.icon), &create.label, &palette);
                    if ui
                        .add_enabled(opener.editable, button)
                        .on_hover_text(&create.hint)
                        .clicked()
                    {
                        picked = Some(Picked::Create(index));
                    }
                }
            });
        }
        if !opener.recent.is_empty() {
            ui.add_space(theme::space::L);
            widgets::section_label(ui, "Recent");
            ui.add_space(theme::space::XXS);
            for item in opener.recent {
                if row(ui, item).clicked() {
                    picked = Some(Picked::Open(item.key.clone()));
                }
            }
        }
        ui.add_space(theme::space::L);
        let heading = if opener.found.is_empty() {
            opener.found_title.to_owned()
        } else {
            format!("{} · {}", opener.found_title, opener.found.len())
        };
        widgets::section_label(ui, &heading);
        ui.add_space(theme::space::XXS);
        if opener.found.is_empty() {
            ui.add(
                egui::Label::new(RichText::new(opener.nothing_found).color(palette.text_weak))
                    .wrap(),
            );
            return;
        }
        let filter_id = ui.id().with(("opener filter", opener.id));
        let mut filter: String = ui.data(|d| d.get_temp(filter_id)).unwrap_or_default();
        if opener.found.len() >= FILTER_FROM {
            ui.add(
                egui::TextEdit::singleline(&mut filter)
                    .hint_text(format!("{} Filter…", icons::MAGNIFYING_GLASS))
                    .desired_width(ui.available_width().min(280.0)),
            );
            ui.data_mut(|d| d.insert_temp(filter_id, filter.clone()));
            ui.add_space(theme::space::XS);
        }
        let shown = filtered(opener.found, &filter);
        if shown.is_empty() {
            ui.label(RichText::new("Nothing matches the filter.").color(palette.text_weak));
        }
        for item in shown.iter().take(MOST_LISTED) {
            if row(ui, item).clicked() {
                picked = Some(Picked::Open(item.key.clone()));
            }
        }
        if shown.len() > MOST_LISTED {
            ui.label(
                RichText::new(format!(
                    "And {} more: type in the filter to find one.",
                    shown.len() - MOST_LISTED
                ))
                .color(palette.text_weak),
            );
        }
    });
    ui.add_space(theme::space::L);
    picked
}

/// The items whose name or detail has `filter` in it, ignoring case.
pub fn filtered<'a>(items: &'a [Item], filter: &str) -> Vec<&'a Item> {
    let needle = filter.trim().to_lowercase();
    items
        .iter()
        .filter(|item| {
            needle.is_empty()
                || item.name.to_lowercase().contains(&needle)
                || item.detail.to_lowercase().contains(&needle)
        })
        .collect()
}

/// One item as a row as wide as the page: its icon, its name, and where it
/// is, quieter and cut short to fit.
fn row(ui: &mut egui::Ui, item: &Item) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &item.name)
    });
    widgets::paint_hover(ui, rect, &response, false, theme::radius::CONTROL);
    let painter = ui.painter_at(rect);
    let body = egui::FontId::proportional(theme::type_scale::BODY);
    let small = egui::FontId::proportional(theme::type_scale::SMALL);
    let mut x = rect.left() + theme::space::S;
    let icon = painter.layout_no_wrap(item.icon.to_owned(), body.clone(), palette.text_secondary);
    painter.galley(
        egui::pos2(x, rect.center().y - icon.size().y / 2.0),
        icon,
        palette.text_secondary,
    );
    x += 22.0;
    let name_color = if response.hovered() {
        palette.text_strong
    } else {
        palette.text
    };
    let room = (rect.right() - x - theme::space::S).max(0.0);
    let mut name_job =
        egui::text::LayoutJob::simple_singleline(item.name.clone(), body, name_color);
    name_job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let name = painter.layout_job(name_job);
    let name_width = name.size().x;
    painter.galley(
        egui::pos2(x, rect.center().y - name.size().y / 2.0),
        name,
        name_color,
    );
    x += name_width + theme::space::S;
    let left = rect.right() - x - theme::space::S;
    if !item.detail.is_empty() && left > 24.0 {
        let mut job =
            egui::text::LayoutJob::simple_singleline(item.detail.clone(), small, palette.text_weak);
        job.wrap = egui::text::TextWrapping::truncate_at_width(left);
        let detail = painter.layout_job(job);
        painter.galley(
            egui::pos2(x, rect.center().y - detail.size().y / 2.0),
            detail,
            palette.text_weak,
        );
    }
    if item.detail.is_empty() {
        response
    } else {
        response.on_hover_text(&item.detail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<Item> {
        vec![
            Item::file(
                "assets/materials/Brick.material.json",
                icons::PALETTE,
                ".material.json",
            ),
            Item::new("Workspace.Door", icons::CUBE, "Door", "Workspace.Door"),
        ]
    }

    #[test]
    fn a_file_is_named_by_its_file_and_placed_by_its_folder() {
        let item = &items()[0];
        assert_eq!(item.name, "Brick");
        assert_eq!(item.detail, "assets/materials");
        assert_eq!(item.key, "assets/materials/Brick.material.json");
        let bare = Item::file("Root.anim.json", icons::FILM_STRIP, ".anim.json");
        assert_eq!((bare.name.as_str(), bare.detail.as_str()), ("Root", ""));
    }

    #[test]
    fn the_filter_matches_names_and_places_ignoring_case() {
        let items = items();
        assert_eq!(filtered(&items, "").len(), 2);
        assert_eq!(filtered(&items, "  brick ")[0].name, "Brick");
        assert_eq!(filtered(&items, "WORKSPACE")[0].name, "Door");
        assert!(filtered(&items, "window").is_empty());
    }

    /// Draws `opener` over a few frames with `events` in each, and returns
    /// what was picked and where each labelled widget was, from AccessKit.
    fn frames(
        opener: &Opener,
        events: Vec<Vec<egui::Event>>,
    ) -> (
        Vec<Picked>,
        Vec<(String, egui::Pos2, egui::accesskit::Role)>,
    ) {
        let ctx = theme::test_context();
        ctx.enable_accesskit();
        let mut picked = Vec::new();
        let mut placed = Vec::new();
        for events in events {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    vec2(500.0, 700.0),
                )),
                events,
                ..Default::default()
            };
            let output = theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| picked.extend(show(ui, opener)));
            });
            let update = output
                .platform_output
                .accesskit_update
                .expect("accesskit is on");
            placed = update
                .nodes
                .iter()
                .filter_map(|(_, node)| {
                    let bounds = node.bounds()?;
                    let center = egui::pos2(
                        ((bounds.x0 + bounds.x1) / 2.0) as f32,
                        ((bounds.y0 + bounds.y1) / 2.0) as f32,
                    );
                    // Plain labels carry their text as the value.
                    let text = node.label().or_else(|| node.value())?;
                    Some((text.to_owned(), center, node.role()))
                })
                .collect();
        }
        (picked, placed)
    }

    fn click(at: egui::Pos2) -> Vec<Vec<egui::Event>> {
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        vec![
            vec![egui::Event::PointerMoved(at)],
            vec![press(true)],
            vec![press(false)],
        ]
    }

    #[test]
    fn clicking_a_row_or_a_button_says_what_was_picked() {
        let items = items();
        let creates = [Create::new(icons::PLUS, "New material", "Make one")];
        let opener = Opener {
            id: "test",
            icon: icons::PALETTE,
            title: "Material",
            sentence: "Pick a material to edit.",
            creates: &creates,
            recent: &items[1..],
            found: &items[..1],
            found_title: "In this project",
            nothing_found: "No materials yet.",
            editable: true,
        };
        let (_, placed) = frames(&opener, vec![Vec::new(), Vec::new()]);
        let at = |label: &str| {
            placed
                .iter()
                .find(|(text, ..)| text.contains(label))
                .unwrap_or_else(|| panic!("{label} is drawn: {placed:?}"))
                .1
        };
        let mut events = vec![Vec::new()];
        events.extend(click(at("Brick")));
        let (picked, _) = frames(&opener, events);
        assert_eq!(
            picked,
            [Picked::Open("assets/materials/Brick.material.json".into())]
        );
        let mut events = vec![Vec::new()];
        events.extend(click(at("Door")));
        let (picked, _) = frames(&opener, events);
        assert_eq!(picked, [Picked::Open("Workspace.Door".into())]);
        let mut events = vec![Vec::new()];
        events.extend(click(at("New material")));
        let (picked, _) = frames(&opener, events);
        assert_eq!(picked, [Picked::Create(0)]);
        // Without a project or in Play, the buttons make nothing.
        let locked = Opener {
            editable: false,
            ..opener
        };
        let mut events = vec![Vec::new()];
        events.extend(click(at("New material")));
        let (picked, _) = frames(&locked, events);
        assert!(picked.is_empty());
    }

    #[test]
    fn nothing_found_says_so_and_many_found_get_a_filter() {
        let none = Opener {
            id: "none",
            icon: icons::PALETTE,
            title: "Material",
            sentence: "",
            creates: &[],
            recent: &[],
            found: &[],
            found_title: "In this project",
            nothing_found: "No materials yet.",
            editable: true,
        };
        let (_, placed) = frames(&none, vec![Vec::new(), Vec::new()]);
        assert!(placed.iter().any(|(text, ..)| text == "No materials yet."));
        let many: Vec<Item> = (0..FILTER_FROM)
            .map(|n| Item::new(format!("k{n}"), icons::CUBE, format!("Item {n}"), ""))
            .collect();
        let some = Opener {
            found: &many,
            ..none
        };
        let (_, placed) = frames(&some, vec![Vec::new(), Vec::new()]);
        assert!(!placed.iter().any(|(text, ..)| text == "No materials yet."));
        assert!(placed.iter().any(|(text, ..)| text == "Item 7"));
        assert!(
            placed
                .iter()
                .any(|(.., role)| *role == egui::accesskit::Role::TextInput),
            "a filter box: {placed:?}"
        );
    }
}
