//! Favorite and hidden folders in the Assets panel.
//!
//! A person can star the folders they go to most (custom folders under
//! `assets/`, and the folder tiles of imported models and character
//! families). Starred folders sit in a Favorites row at the top of the
//! panel, in every category, and open with one click.
//!
//! They can also hide folders they don't want to browse. A hidden folder's
//! button or tile and every asset inside it leave the panel (its search
//! too), until "Show hidden" brings them back, dimmed, to unhide. Opening a
//! hidden folder from Favorites still shows what's in it.
//!
//! Both are only this person's view of the panel ([`FolderView`], kept in
//! the project's `.axcenity/asset-folders.json`): nothing is moved, renamed
//! or deleted on disk, and the game is unchanged.

use axcenity_locale::{tr, tr_args};
use std::collections::BTreeSet;
use std::path::Path;

use eframe::egui;
use serde::{Deserialize, Serialize};

use super::packages::Package;
use super::{AssetBrowser, Category};
use crate::theme::{self, filled_icons, icons};
use crate::widgets;

/// Where a project keeps this computer's favorite and hidden folders.
pub const FILE: &str = ".axcenity/asset-folders.json";

/// The folders starred and hidden, by project-relative path
/// (`assets/textures/rock`, `assets/models/Walking`), compared without
/// case.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderView {
    /// In the order they were starred.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub favorites: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub hidden: BTreeSet<String>,
}

impl FolderView {
    /// The view kept in `project`, or nothing starred or hidden when
    /// there's no file or it can't be read.
    pub fn load(project: &Path) -> FolderView {
        std::fs::read(project.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Keeps the view in `project`, removing the file once nothing is
    /// starred or hidden.
    pub fn save(&self, project: &Path) -> std::io::Result<()> {
        let path = project.join(FILE);
        if self.favorites.is_empty() && self.hidden.is_empty() {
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

    pub fn is_favorite(&self, dir: &str) -> bool {
        self.favorites.iter().any(|known| same(known, dir))
    }

    pub fn is_hidden(&self, dir: &str) -> bool {
        self.hidden.iter().any(|known| same(known, dir))
    }

    /// Stars `dir`, or takes its star away.
    pub fn toggle_favorite(&mut self, dir: &str) {
        if self.is_favorite(dir) {
            self.favorites.retain(|known| !same(known, dir));
        } else {
            self.favorites.push(dir.to_owned());
        }
    }

    /// Hides `dir`, or shows it again.
    pub fn toggle_hidden(&mut self, dir: &str) {
        if self.is_hidden(dir) {
            self.hidden.retain(|known| !same(known, dir));
        } else {
            self.hidden.insert(dir.to_owned());
        }
    }

    /// Whether `path` (a file or folder) is in a hidden folder. The `open`
    /// folder, and the folders it's in, don't hide what's inside them:
    /// opening a hidden folder shows it.
    pub fn hides(&self, path: &str, open: Option<&str>) -> bool {
        self.hidden.iter().any(|dir| {
            !open.is_some_and(|open| same(open, dir) || inside(open, dir)) && inside(path, dir)
        })
    }
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Whether `path` is somewhere inside the folder `dir`.
fn inside(path: &str, dir: &str) -> bool {
    path.len() > dir.len() + 1
        && path.as_bytes()[dir.len()] == b'/'
        && path.is_char_boundary(dir.len())
        && same(&path[..dir.len()], dir)
}

/// A folder the Favorites row can open.
enum Target {
    Custom(String),
    /// A model's or character family's folder tile, by its name.
    Package(String),
}

impl AssetBrowser {
    /// Reads the project's favorite and hidden folders.
    pub(super) fn load_folder_view(&mut self) {
        self.folder_view = self
            .folder
            .as_deref()
            .map(FolderView::load)
            .unwrap_or_default();
    }

    fn save_folder_view(&self) {
        if let Some(folder) = &self.folder
            && let Err(err) = self.folder_view.save(folder)
        {
            log::warn!("Could not save the Assets panel's folders in {FILE}: {err}");
        }
    }

    pub(super) fn toggle_favorite(&mut self, dir: &str) {
        self.folder_view.toggle_favorite(dir);
        self.save_folder_view();
    }

    pub(super) fn toggle_hidden(&mut self, dir: &str) {
        self.folder_view.toggle_hidden(dir);
        self.save_folder_view();
    }

    /// The folder open now, custom or a folder tile's.
    pub(super) fn open_folder_path(&self, packages: &[Package]) -> Option<String> {
        if let Some(dir) = &self.open_custom_folder {
            return Some(dir.clone());
        }
        let name = self.open_package.as_ref()?;
        packages
            .iter()
            .find(|package| package.name.eq_ignore_ascii_case(name))
            .map(Package::folder)
    }

    /// Whether the asset at `path` stays out of the panel: it's in a hidden
    /// folder (or a hidden folder tile) that isn't open, and Show hidden is
    /// off.
    pub(super) fn hides_asset(&self, path: &str, packages: &[Package], open: Option<&str>) -> bool {
        if self.show_hidden || self.folder_view.hidden.is_empty() {
            return false;
        }
        self.folder_view.hides(path, open)
            || packages.iter().any(|package| {
                let dir = package.folder();
                self.folder_view.is_hidden(&dir)
                    && !open.is_some_and(|open| same(open, &dir))
                    && package.members.iter().any(|member| member.path == path)
            })
    }

    /// How many hidden folders there are to show again: the hidden ones
    /// that still exist.
    pub(super) fn hidden_count(&self, packages: &[Package]) -> usize {
        self.folder_view
            .hidden
            .iter()
            .filter(|dir| {
                self.custom_folders.iter().any(|known| same(known, dir))
                    || packages.iter().any(|package| same(&package.folder(), dir))
            })
            .count()
    }

    /// The items for a folder's right-click menu: star it, hide it.
    pub(super) fn folder_menu(&mut self, ui: &mut egui::Ui, dir: &str) {
        let favorite = self.folder_view.is_favorite(dir);
        let (icon, label) = if favorite {
            (icons::STAR, tr("Remove from Favorites"))
        } else {
            (filled_icons::STAR, tr("Add to Favorites"))
        };
        if ui
            .button(theme::with_icon(icon, label))
            .on_hover_text(tr(
                "Favorites sit at the top of the Assets panel, in every category.",
            ))
            .clicked()
        {
            self.toggle_favorite(dir);
            ui.close();
        }
        let hidden = self.folder_view.is_hidden(dir);
        let (icon, label) = if hidden {
            (icons::EYE, tr("Show folder"))
        } else {
            (icons::EYE_SLASH, tr("Hide folder"))
        };
        if ui
            .button(theme::with_icon(icon, label))
            .on_hover_text(tr(
                "Hidden folders and what's in them leave this panel until Show hidden. \
                 Nothing changes on disk.",
            ))
            .clicked()
        {
            self.toggle_hidden(dir);
            ui.close();
        }
    }

    /// A star beside an open folder's name: click to add it to Favorites
    /// or take it off.
    pub(super) fn favorite_star(&mut self, ui: &mut egui::Ui, dir: &str) {
        let favorite = self.folder_view.is_favorite(dir);
        let (icon, tip) = if favorite {
            (filled_icons::STAR, tr("Remove from Favorites"))
        } else {
            (icons::STAR, tr("Add to Favorites"))
        };
        if widgets::icon_button(ui, icon, tip, favorite)
            .on_hover_text(tip)
            .clicked()
        {
            self.toggle_favorite(dir);
        }
    }

    /// The Favorites row: one button per starred folder that's there, the
    /// open one picked. Clicking opens it (and shows All when the category
    /// wouldn't list it).
    pub(super) fn favorites_row(&mut self, ui: &mut egui::Ui, packages: &[Package]) {
        let open = self.open_folder_path(packages);
        let targets: Vec<(String, String, Target)> = self
            .folder_view
            .favorites
            .iter()
            .filter_map(|dir| {
                if let Some(known) = self.custom_folders.iter().find(|known| same(known, dir)) {
                    let label = known.rsplit('/').next().unwrap_or(known).to_owned();
                    return Some((known.clone(), label, Target::Custom(known.clone())));
                }
                let package = packages
                    .iter()
                    .find(|package| same(&package.folder(), dir))?;
                Some((
                    package.folder(),
                    package.name.clone(),
                    Target::Package(package.name.clone()),
                ))
            })
            .collect();
        if targets.is_empty() {
            return;
        }
        let palette = theme::palette(ui.ctx());
        let mut chosen = None;
        let mut unstar = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
            ui.label(egui::RichText::new(filled_icons::STAR).color(palette.accent))
                .on_hover_text(tr(
                    "Favorite folders: right-click a folder to add or remove one.",
                ));
            for (dir, label, target) in targets {
                let is_open = open.as_deref().is_some_and(|open| same(open, &dir));
                let role = if is_open {
                    widgets::Role::Primary
                } else {
                    widgets::Role::Secondary
                };
                let response = ui
                    .add(widgets::button(role, Some(icons::FOLDER), &label, &palette))
                    .on_hover_text(tr_args(
                        "Open the favorite folder `{dir}`",
                        &[("dir", &dir)],
                    ));
                if response.clicked() {
                    chosen = Some(target);
                }
                response.context_menu(|ui| {
                    if ui
                        .button(theme::with_icon(icons::STAR, tr("Remove from Favorites")))
                        .clicked()
                    {
                        unstar = Some(dir.clone());
                        ui.close();
                    }
                });
            }
        });
        ui.add_space(4.0);
        if let Some(dir) = unstar {
            self.toggle_favorite(&dir);
        }
        match chosen {
            Some(Target::Custom(dir)) => {
                if !self.category.lists_folder(&dir) {
                    self.category = Category::All;
                }
                self.open_package = None;
                self.open_custom_folder = Some(dir);
            }
            Some(Target::Package(name)) => {
                if !matches!(self.category, Category::All | Category::Models) {
                    self.category = Category::All;
                }
                self.open_custom_folder = None;
                self.open_package = Some(name);
            }
            None => {}
        }
    }

    /// The button at the end of the folder row that shows hidden folders
    /// again, or hides them back.
    pub(super) fn show_hidden_button(&mut self, ui: &mut egui::Ui, hidden: usize) {
        if hidden == 0 && !self.show_hidden {
            return;
        }
        let palette = theme::palette(ui.ctx());
        let (icon, label, tip) = if self.show_hidden {
            (
                icons::EYE_SLASH,
                tr("Hide hidden").to_owned(),
                tr("Put the hidden folders away again."),
            )
        } else {
            (
                icons::EYE,
                tr_args("Show hidden ({hidden})", &[("hidden", &hidden)]),
                tr(
                    "Show the hidden folders and what's in them, dimmed. Right-click one to \
                 unhide it.",
                ),
            )
        };
        if ui
            .add(widgets::button(
                widgets::Role::Ghost,
                Some(icon),
                &label,
                &palette,
            ))
            .on_hover_text(tip)
            .clicked()
        {
            self.show_hidden = !self.show_hidden;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_folder_hides_whats_inside_unless_its_open() {
        let mut view = FolderView::default();
        view.toggle_hidden("assets/textures/Old");
        assert!(view.hides("assets/textures/old/brick.png", None));
        assert!(view.hides("assets/textures/Old/deep/brick.png", None));
        assert!(!view.hides("assets/textures/Older/brick.png", None));
        assert!(!view.hides("assets/textures/brick.png", None));
        assert!(!view.hides("assets/textures/Old/brick.png", Some("assets/textures/Old")));
        assert!(!view.hides(
            "assets/textures/Old/deep/brick.png",
            Some("assets/textures/old/deep")
        ));
        view.toggle_hidden("assets/textures/old");
        assert!(view.hidden.is_empty());
    }

    #[test]
    fn favorites_keep_their_order_and_the_file_goes_when_empty() {
        let project =
            std::env::temp_dir().join(format!("axcenity-asset-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&project);
        std::fs::create_dir_all(&project).unwrap();
        let mut view = FolderView::default();
        view.toggle_favorite("assets/textures/rock");
        view.toggle_favorite("assets/models/Walking");
        view.toggle_hidden("assets/audio/old");
        view.save(&project).unwrap();
        let read = FolderView::load(&project);
        assert_eq!(read, view);
        assert_eq!(
            read.favorites,
            ["assets/textures/rock", "assets/models/Walking"]
        );
        view.toggle_favorite("assets/textures/ROCK");
        view.toggle_favorite("assets/models/Walking");
        view.toggle_hidden("assets/audio/old");
        view.save(&project).unwrap();
        assert!(!project.join(FILE).exists());
        assert_eq!(FolderView::load(&project), FolderView::default());
        let _ = std::fs::remove_dir_all(&project);
    }
}
