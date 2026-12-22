//! Teleport bookmarks (`docs/editor/shell.md`): named places the Scene
//! view jumps to in one click or with Ctrl+1 to Ctrl+9, for getting around
//! a big map without flying across it. Ctrl+Shift+1 to 9 (or Add bookmark
//! here) saves where the view is and which way it looks.
//!
//! Bookmarks belong to the project's levels, each its own list, and are
//! kept on this computer in [`FILE`], like the layer view: jumping and
//! saving never change the world or the undo history, and games never see
//! them. The viewport bar's Bookmarks menu ([`menu`]) lists them; the app
//! applies what it returns (`app/bookmarks.rs`).

use std::collections::BTreeMap;
use std::path::Path;

use axcenity_core::Vector3;
use eframe::egui::{self, RichText};
use serde::{Deserialize, Serialize};

use crate::theme::{self, icons};

/// Where a project keeps this computer's bookmarks.
pub const FILE: &str = ".axcenity/bookmarks.json";

/// The first this many bookmarks of a level have a number key.
pub const NUMBERED: usize = 9;

/// A saved place: where the view was and which way it looked (degrees,
/// like a Part's Orientation, as `Viewport::camera_view` gives them).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bookmark {
    pub name: String,
    pub position: [f32; 3],
    pub orientation: [f32; 3],
}

impl Bookmark {
    pub fn view(&self) -> (Vector3, Vector3) {
        let [x, y, z] = self.position;
        let [pitch, yaw, roll] = self.orientation;
        (Vector3::new(x, y, z), Vector3::new(pitch, yaw, roll))
    }

    fn set_view(&mut self, (position, orientation): (Vector3, Vector3)) {
        // Rounded, so the file stays readable.
        let tidy = |value: f32| (value * 1000.0).round() / 1000.0 + 0.0;
        self.position = [tidy(position.x), tidy(position.y), tidy(position.z)];
        self.orientation = [
            tidy(orientation.x),
            tidy(orientation.y),
            tidy(orientation.z),
        ];
    }
}

/// Every level's bookmarks, by the level's name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Bookmarks {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<String, Vec<Bookmark>>,
}

impl Bookmarks {
    /// The bookmarks kept in `project`, or none when there's no file or it
    /// can't be read.
    pub fn load(project: &Path) -> Bookmarks {
        std::fs::read(project.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Keeps them in `project`, removing the file once there are none.
    pub fn save(&self, project: &Path) -> std::io::Result<()> {
        let path = project.join(FILE);
        if self.levels.values().all(Vec::is_empty) {
            return match std::fs::remove_file(&path) {
                Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err),
                _ => Ok(()),
            };
        }
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let json = serde_json::to_vec_pretty(self).expect("plain data serializes");
        std::fs::write(path, json)
    }

    /// `level`'s bookmarks, in order: the first is Ctrl+1.
    pub fn of(&self, level: &str) -> &[Bookmark] {
        self.levels.get(level).map_or(&[], Vec::as_slice)
    }

    fn list(&mut self, level: &str) -> &mut Vec<Bookmark> {
        self.levels.entry(level.to_owned()).or_default()
    }

    /// Adds a bookmark at `view` at the end of `level`'s list, named
    /// "Bookmark N" with the first number no other has, and returns its
    /// index.
    pub fn add(&mut self, level: &str, view: (Vector3, Vector3)) -> usize {
        let list = self.list(level);
        let name = (list.len() + 1..)
            .map(|n| format!("Bookmark {n}"))
            .find(|name| list.iter().all(|b| &b.name != name))
            .expect("some number is free");
        let mut bookmark = Bookmark {
            name,
            position: [0.0; 3],
            orientation: [0.0; 3],
        };
        bookmark.set_view(view);
        list.push(bookmark);
        list.len() - 1
    }

    /// Saves `view` as `level`'s bookmark `index` (counted from 0): the one
    /// there moves to it, keeping its name, or, past the end, a new one is
    /// added (so Ctrl+Shift+3 with one bookmark adds the second). Returns
    /// the index it ended at.
    pub fn save_view(&mut self, level: &str, index: usize, view: (Vector3, Vector3)) -> usize {
        match self.list(level).get_mut(index) {
            Some(bookmark) => {
                bookmark.set_view(view);
                index
            }
            None => self.add(level, view),
        }
    }

    pub fn rename(&mut self, level: &str, index: usize, name: &str) {
        let name = name.trim();
        if let Some(bookmark) = self.list(level).get_mut(index)
            && !name.is_empty()
        {
            bookmark.name = name.to_owned();
        }
    }

    pub fn remove(&mut self, level: &str, index: usize) {
        let list = self.list(level);
        if index < list.len() {
            list.remove(index);
        }
        if list.is_empty() {
            self.levels.remove(level);
        }
    }

    /// Swaps bookmark `index` with the one above it, so it takes the
    /// smaller number key.
    pub fn move_up(&mut self, level: &str, index: usize) {
        let list = self.list(level);
        if index > 0 && index < list.len() {
            list.swap(index, index - 1);
        }
    }
}

/// What the Bookmarks menu asked for, by index in the level's list.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuAction {
    Jump(usize),
    Add,
    /// Move it to where the view is now.
    Update(usize),
    Rename(usize, String),
    MoveUp(usize),
    Remove(usize),
}

/// The name being typed in the menu, kept between frames.
#[derive(Clone, Debug, Default)]
pub struct MenuState {
    renaming: Option<(usize, String)>,
}

/// The number key of bookmark `index`, if it has one.
pub fn key_text(index: usize) -> Option<String> {
    (index < NUMBERED).then(|| {
        let ctrl = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Ctrl"
        };
        format!("{ctrl}+{}", index + 1)
    })
}

/// The Bookmarks menu's contents: one row a bookmark (click its name to
/// jump there), then Add bookmark here.
pub fn menu(ui: &mut egui::Ui, list: &[Bookmark], state: &mut MenuState) -> Option<MenuAction> {
    let palette = theme::palette(ui.ctx());
    let mut action = None;
    ui.set_min_width(260.0);
    ui.label(RichText::new("Bookmarks").strong());
    if list.is_empty() {
        ui.label(
            RichText::new("Save places you go back to on a big map, then jump there in one click.")
                .size(theme::type_scale::SMALL)
                .color(palette.text_secondary),
        );
    }
    for (index, bookmark) in list.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let key = key_text(index).unwrap_or_default();
            ui.add_sized(
                [40.0, ui.spacing().interact_size.y],
                egui::Label::new(
                    RichText::new(key)
                        .size(theme::type_scale::SMALL)
                        .color(palette.text_secondary),
                ),
            );
            match &mut state.renaming {
                Some((renamed, name)) if *renamed == index => {
                    let field = ui.add(egui::TextEdit::singleline(name).desired_width(136.0));
                    if !field.has_focus() && !field.lost_focus() {
                        field.request_focus();
                    }
                    let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
                    if field.lost_focus() {
                        if enter {
                            action = Some(MenuAction::Rename(index, name.clone()));
                        }
                        state.renaming = None;
                    }
                }
                _ => {
                    // In a column of its own width, so the names line up
                    // on the left and the buttons after them line up too.
                    let size = egui::vec2(136.0, ui.spacing().interact_size.y);
                    let layout = egui::Layout::left_to_right(egui::Align::Center);
                    let jump = ui
                        .allocate_ui_with_layout(size, layout, |ui| {
                            ui.set_min_width(size.x);
                            ui.add(
                                egui::Button::new(theme::with_icon(
                                    icons::BOOKMARK_SIMPLE,
                                    &bookmark.name,
                                ))
                                .frame(false)
                                .truncate(),
                            )
                        })
                        .inner
                        .on_hover_text("Jump the Scene view here");
                    if jump.clicked() {
                        action = Some(MenuAction::Jump(index));
                    }
                    if jump.double_clicked() {
                        state.renaming = Some((index, bookmark.name.clone()));
                    }
                }
            }
            let small = |ui: &mut egui::Ui, icon: &str, tip: &str| {
                ui.add(egui::Button::new(icon).frame(false).small())
                    .on_hover_text(tip)
                    .clicked()
            };
            if small(ui, icons::PENCIL_SIMPLE, "Rename") {
                state.renaming = Some((index, bookmark.name.clone()));
            }
            if small(ui, icons::CROSSHAIR, "Move it to where the view is now") {
                action = Some(MenuAction::Update(index));
            }
            // Greyed out on the first row, so the rows' buttons line up.
            let up = ui
                .add_enabled(
                    index > 0,
                    egui::Button::new(icons::ARROW_UP).frame(false).small(),
                )
                .on_hover_text("Up one, to the smaller number");
            if up.clicked() {
                action = Some(MenuAction::MoveUp(index));
            }
            if small(ui, icons::TRASH, "Delete") {
                action = Some(MenuAction::Remove(index));
            }
        });
    }
    ui.separator();
    let add = ui
        .button(theme::with_icon(icons::PLUS, "Add bookmark here"))
        .on_hover_text(
            "Save where the Scene view is and which way it looks. Ctrl+Shift+1 to 9 saves into \
             that number too.",
        );
    if add.clicked() {
        action = Some(MenuAction::Add);
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(x: f32) -> (Vector3, Vector3) {
        (Vector3::new(x, 2.0, 3.0), Vector3::new(-10.0, 45.0, 0.0))
    }

    #[test]
    fn bookmarks_are_kept_per_level_and_come_back_from_the_file() {
        let folder =
            std::env::temp_dir().join(format!("axcenity-bookmarks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let mut bookmarks = Bookmarks::default();
        assert_eq!(bookmarks.add("Main", view(1.0)), 0);
        assert_eq!(bookmarks.add("Main", view(2.0)), 1);
        bookmarks.add("Caves", view(9.0));
        bookmarks.rename("Main", 1, "  Pier ");
        assert_eq!(bookmarks.of("Main")[0].name, "Bookmark 1");
        assert_eq!(bookmarks.of("Main")[1].name, "Pier");
        assert_eq!(bookmarks.of("Caves").len(), 1);
        assert!(bookmarks.of("Nowhere").is_empty());

        bookmarks.save(&folder).unwrap();
        let loaded = Bookmarks::load(&folder);
        assert_eq!(loaded, bookmarks);
        assert_eq!(loaded.of("Main")[1].view(), view(2.0));

        // Once none are left, the file goes.
        let mut empty = loaded;
        empty.remove("Caves", 0);
        empty.remove("Main", 0);
        empty.remove("Main", 0);
        assert!(empty.levels.is_empty());
        empty.save(&folder).unwrap();
        assert!(!folder.join(FILE).exists());
        assert_eq!(Bookmarks::load(&folder), Bookmarks::default());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn saving_into_a_number_moves_that_bookmark_or_adds_the_next() {
        let mut bookmarks = Bookmarks::default();
        assert_eq!(bookmarks.save_view("Main", 4, view(1.0)), 0);
        assert_eq!(bookmarks.save_view("Main", 0, view(5.0)), 0);
        assert_eq!(bookmarks.of("Main").len(), 1);
        assert_eq!(bookmarks.of("Main")[0].view(), view(5.0));
        assert_eq!(bookmarks.of("Main")[0].name, "Bookmark 1");
        // A new one is named with the first free number.
        bookmarks.rename("Main", 0, "Bookmark 2");
        bookmarks.add("Main", view(6.0));
        assert_eq!(bookmarks.of("Main")[1].name, "Bookmark 3");
        bookmarks.move_up("Main", 1);
        assert_eq!(bookmarks.of("Main")[0].name, "Bookmark 3");
        // A blank name is ignored.
        bookmarks.rename("Main", 0, "   ");
        assert_eq!(bookmarks.of("Main")[0].name, "Bookmark 3");
    }

    #[test]
    fn only_the_first_nine_have_number_keys() {
        assert!(key_text(0).unwrap().ends_with("+1"));
        assert!(key_text(8).unwrap().ends_with("+9"));
        assert_eq!(key_text(9), None);
    }
}
