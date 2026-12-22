//! Teleport bookmarks in the open project (`crate::bookmarks`): jumping the
//! Scene view to one, saving the view as one, and the viewport bar's menu.
//! Only while editing: during Play the view is the game's camera.

use std::path::PathBuf;

use super::*;
use crate::bookmarks::{self, Bookmarks, MenuAction, MenuState};

/// The open project's bookmarks, read from its folder when it's first
/// asked for them, and the menu's typing.
#[derive(Default)]
pub(crate) struct BookmarkState {
    /// The project folder they were read from: another one reads again.
    folder: Option<PathBuf>,
    list: Bookmarks,
    menu: MenuState,
}

impl EditorApp {
    /// The open level's name (the start level's when no other is open), and
    /// the project's bookmarks, read now if this project's weren't yet.
    fn bookmarks(&mut self) -> Option<(String, &mut Bookmarks)> {
        let project = self.project.as_ref()?;
        let level = project
            .level
            .clone()
            .unwrap_or_else(|| project.start_level.clone());
        if self.bookmark_state.folder.as_ref() != Some(&project.folder) {
            self.bookmark_state.list = Bookmarks::load(&project.folder);
            self.bookmark_state.folder = Some(project.folder.clone());
            self.bookmark_state.menu = MenuState::default();
        }
        Some((level, &mut self.bookmark_state.list))
    }

    /// Keeps the bookmarks in the project folder.
    fn keep_bookmarks(&mut self) {
        let Some(folder) = self.bookmark_state.folder.clone() else {
            return;
        };
        if let Err(err) = self.bookmark_state.list.save(&folder) {
            self.output.warning(format!(
                "Couldn't keep the bookmarks ({}): {err}",
                bookmarks::FILE
            ));
        }
    }

    /// Jumps the Scene view to the open level's bookmark `index` (from 0),
    /// at once. A Camera being looked through keeps where it was put and
    /// stays there. Not during Play.
    pub(crate) fn jump_to_bookmark(&mut self, index: usize) {
        if self.playing() {
            return;
        }
        let Some((_, view)) = self.bookmarks().and_then(|(level, list)| {
            let bookmark = list.of(&level).get(index)?;
            Some((bookmark.name.clone(), bookmark.view()))
        }) else {
            let ctrl = if cfg!(target_os = "macos") {
                "Cmd"
            } else {
                "Ctrl"
            };
            self.toasts.success(format!(
                "No bookmark {n} yet: {ctrl}+Shift+{n} saves this view as one",
                n = index + 1
            ));
            return;
        };
        if self.looking_through().is_some() {
            self.confirm_look_through();
        }
        self.viewport.set_camera_view(view.0, view.1);
    }

    /// Saves where the Scene view is as the open level's bookmark `index`
    /// (moving the one there, or adding the next), or as a new one at the
    /// end with `None`. Not during Play.
    pub(crate) fn save_bookmark(&mut self, index: Option<usize>) {
        if self.playing() {
            return;
        }
        let view = self.viewport.camera_view();
        let Some((level, list)) = self.bookmarks() else {
            return;
        };
        let saved = match index {
            Some(index) => list.save_view(&level, index, view),
            None => list.add(&level, view),
        };
        let name = list.of(&level)[saved].name.clone();
        let key = bookmarks::key_text(saved)
            .map(|key| format!(" ({key} jumps here)"))
            .unwrap_or_default();
        self.keep_bookmarks();
        self.toasts.success(format!("Saved {name}{key}"));
    }

    /// Ctrl+1 to 9 jumps to that bookmark and Ctrl+Shift+1 to 9 saves the
    /// view there, while editing the scene and not typing. Saving is read
    /// from the key's place on the keyboard, since Shift turns the digit
    /// into another character (Shift+1 is `!` on many layouts).
    pub(in crate::app) fn bookmark_keys(&mut self, ctx: &egui::Context, typing: bool) {
        if typing || self.playing() || self.project.is_none() || !self.scene_shown(ctx) {
            return;
        }
        let (save, jump) = ctx.input_mut(|input| {
            let save = take_save_key(input);
            let jump = save
                .is_none()
                .then(|| {
                    let keys = shortcuts::consume_each(input, shortcuts::Action::JumpToBookmark);
                    keys.iter().position(|&pressed| pressed)
                })
                .flatten();
            (save, jump)
        });
        if let Some(index) = save {
            self.save_bookmark(Some(index));
        } else if let Some(index) = jump {
            self.jump_to_bookmark(index);
        }
    }

    /// The viewport bar's Bookmarks button and its menu.
    pub(in crate::app) fn bookmarks_button(&mut self, ui: &mut egui::Ui) {
        let playing = self.playing();
        let count = self
            .bookmarks()
            .map_or(0, |(level, list)| list.of(&level).len());
        let tip = if playing {
            "Bookmarks: jump to saved places while editing (not during Play)".to_owned()
        } else {
            format!(
                "Bookmarks ({count}): jump the view to a saved place in one click, or with \
                 Ctrl+1 to 9. Ctrl+Shift+1 to 9 saves the view there."
            )
        };
        let button = ui
            .add_enabled_ui(!playing && self.project.is_some(), |ui| {
                crate::widgets::icon_button(ui, icons::BOOKMARKS_SIMPLE, &tip, false)
            })
            .inner;
        let mut action = None;
        egui::Popup::menu(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let Some((level, list)) = self.bookmarks() else {
                    return;
                };
                let list = list.of(&level).to_vec();
                action = bookmarks::menu(ui, &list, &mut self.bookmark_state.menu);
                if matches!(action, Some(MenuAction::Jump(_))) {
                    ui.close();
                }
            });
        if let Some(action) = action {
            self.bookmark_menu_action(action);
        }
    }

    pub(in crate::app) fn bookmark_menu_action(&mut self, action: MenuAction) {
        if let MenuAction::Jump(index) = action {
            self.jump_to_bookmark(index);
            return;
        }
        if matches!(action, MenuAction::Add) {
            self.save_bookmark(None);
            return;
        }
        let view = self.viewport.camera_view();
        let Some((level, list)) = self.bookmarks() else {
            return;
        };
        match action {
            MenuAction::Update(index) => {
                list.save_view(&level, index, view);
            }
            MenuAction::Rename(index, name) => list.rename(&level, index, &name),
            MenuAction::MoveUp(index) => list.move_up(&level, index),
            MenuAction::Remove(index) => list.remove(&level, index),
            MenuAction::Jump(_) | MenuAction::Add => {}
        }
        self.keep_bookmarks();
    }
}

/// Takes a Ctrl+Shift press of a digit key 1 to 9, by where the key is,
/// and returns its bookmark's index.
fn take_save_key(input: &mut egui::InputState) -> Option<usize> {
    const DIGITS: [egui::Key; bookmarks::NUMBERED] = [
        egui::Key::Num1,
        egui::Key::Num2,
        egui::Key::Num3,
        egui::Key::Num4,
        egui::Key::Num5,
        egui::Key::Num6,
        egui::Key::Num7,
        egui::Key::Num8,
        egui::Key::Num9,
    ];
    let mut found = None;
    input.events.retain(|event| {
        let egui::Event::Key {
            key,
            physical_key,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            return true;
        };
        if !(modifiers.command && modifiers.shift) || modifiers.alt {
            return true;
        }
        let digit = physical_key
            .or(Some(*key))
            .and_then(|key| DIGITS.iter().position(|&digit| digit == key));
        match digit {
            Some(index) if found.is_none() => {
                found = Some(index);
                false
            }
            _ => true,
        }
    });
    found
}
