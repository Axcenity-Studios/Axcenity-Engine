//! The Tree Studio's gallery: a card for each species with a picture of
//! the tree it starts as, and one for each tree recipe the project has
//! saved, so a person sees what they're picking before they open it. It's
//! the tab's page while no tree is open, and the toolbar's Species menu.
//!
//! The pictures are drawn by the app on a thread of their own
//! (`app/trees.rs`, `tree_pictures`), the species from their built-in
//! recipes and a project's trees from their saved models, and cached as
//! PNGs in the cache folder, keyed by what's drawn. A card shows its icon
//! until its picture is there.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};

use axcenity_procedural::tree::Preset;
use eframe::egui::{self, Sense, vec2};

use super::TreeAction;
use crate::theme::{self, icons};
use crate::widgets::Tip;

/// A picture's size in pixels: portrait, 4 by 5, twice a card's size for
/// a sharp picture on a high-density display.
pub const PICTURE_SIZE: (u32, u32) = (240, 300);
/// How often the project's trees folder is looked at again.
const RESCAN: Duration = Duration::from_secs(3);

/// What a card shows.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Subject {
    /// A species as its built-in recipe grows it.
    Species(Preset),
    /// A recipe the project has, by its project path
    /// (`assets/trees/<Name>.axtree`).
    Recipe(String),
}

impl Subject {
    /// Its name on its card.
    pub fn name(&self) -> String {
        match self {
            Subject::Species(preset) => preset.name().to_owned(),
            Subject::Recipe(path) => path
                .rsplit('/')
                .next()
                .and_then(|file| file.strip_suffix(".axtree"))
                .unwrap_or(path)
                .to_owned(),
        }
    }
}

/// A picture drawn for a card: RGBA rows of [`PICTURE_SIZE`], or why it
/// couldn't be drawn.
pub struct Picture {
    pub subject: Subject,
    pub rgba: Result<Vec<u8>, String>,
}

/// The cards' pictures and the project's trees.
#[derive(Default)]
pub struct Gallery {
    pictures: HashMap<Subject, egui::TextureHandle>,
    /// Asked for and not back yet, or failed (not asked again).
    asked: HashSet<Subject>,
    pictures_coming: Option<mpsc::Receiver<Picture>>,
    /// The project's recipes, by project path, and when they were listed.
    project_trees: Vec<String>,
    /// When each recipe's model was last written, as last seen.
    models_written: HashMap<String, Option<SystemTime>>,
    scanned: Option<(PathBuf, Instant)>,
}

impl Gallery {
    /// Lists the recipes in `project`'s trees folder again if it's been a
    /// while, forgetting the pictures of any that changed.
    pub fn scan(&mut self, project: Option<&Path>) {
        let Some(project) = project else {
            self.project_trees.clear();
            self.scanned = None;
            return;
        };
        if self
            .scanned
            .as_ref()
            .is_some_and(|(folder, at)| folder == project && at.elapsed() < RESCAN)
        {
            return;
        }
        let mut found: Vec<String> = std::fs::read_dir(project.join(super::TREES_FOLDER))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_str()?.to_owned();
                name.ends_with(".axtree")
                    .then(|| format!("{}/{name}", super::TREES_FOLDER))
            })
            .collect();
        found.sort();
        // A recipe whose model was written since is drawn again (its
        // picture's key, made by the app, follows its model's time).
        for path in &found {
            let model = project.join(super::model_of(path));
            let written = std::fs::metadata(model).and_then(|m| m.modified()).ok();
            let before = self.models_written.insert(path.clone(), written);
            if before.is_some_and(|before| before != written) {
                let subject = Subject::Recipe(path.clone());
                self.pictures.remove(&subject);
                self.forget(&subject);
            }
        }
        self.project_trees = found;
        self.scanned = Some((project.to_owned(), Instant::now()));
    }

    /// Asks for `subject`'s picture again with the next pictures drawn.
    fn forget(&mut self, subject: &Subject) {
        self.asked.remove(subject);
    }

    /// The project's recipes, by project path.
    #[cfg(test)]
    pub fn project_trees(&self) -> &[String] {
        &self.project_trees
    }

    /// Every card: each species, then the project's trees.
    pub fn subjects(&self) -> Vec<Subject> {
        Preset::ALL
            .into_iter()
            .map(Subject::Species)
            .chain(self.project_trees.iter().cloned().map(Subject::Recipe))
            .collect()
    }

    /// The cards with no picture that haven't been asked for, while no
    /// pictures are being drawn.
    pub fn wanted(&self) -> Vec<Subject> {
        if self.pictures_coming.is_some() {
            return Vec::new();
        }
        self.subjects()
            .into_iter()
            .filter(|subject| !self.asked.contains(subject))
            .collect()
    }

    /// Notes that `subjects`' pictures are being drawn, coming through
    /// `pictures`.
    pub fn drawing(&mut self, subjects: &[Subject], pictures: mpsc::Receiver<Picture>) {
        self.asked.extend(subjects.iter().cloned());
        self.pictures_coming = Some(pictures);
    }

    /// Takes in the pictures drawn since the last frame.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let Some(coming) = &self.pictures_coming else {
            return;
        };
        loop {
            match coming.try_recv() {
                Ok(picture) => {
                    if let Ok(rgba) = picture.rgba {
                        let (w, h) = PICTURE_SIZE;
                        let image = egui::ColorImage::from_rgba_unmultiplied(
                            [w as usize, h as usize],
                            &rgba,
                        );
                        let name = format!("tree picture {:?}", picture.subject);
                        let texture = ctx.load_texture(name, image, egui::TextureOptions::LINEAR);
                        self.pictures.insert(picture.subject, texture);
                    }
                    ctx.request_repaint();
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.pictures_coming = None;
                    return;
                }
            }
        }
    }

    /// `subject`'s picture, once it's here (the Place panel's Plants
    /// tiles show the species').
    pub fn picture(&self, subject: &Subject) -> Option<&egui::TextureHandle> {
        self.pictures.get(subject)
    }

    /// Whether `subject`'s picture is here.
    #[cfg(test)]
    pub fn has_picture(&self, subject: &Subject) -> bool {
        self.pictures.contains_key(subject)
    }

    /// A grid of cards: each species, under a heading, then the project's
    /// trees, the one open (`open`, a project path or a species) marked.
    pub fn show(
        &self,
        ui: &mut egui::Ui,
        open: Option<&Subject>,
        card_width: f32,
        action: &mut Option<TreeAction>,
    ) {
        heading(
            ui,
            "Species",
            "Start from a species: its trees grow as pictured.",
        );
        self.grid(
            ui,
            Preset::ALL.into_iter().map(Subject::Species),
            open,
            card_width,
            action,
        );
        if !self.project_trees.is_empty() {
            ui.add_space(10.0);
            heading(
                ui,
                "This project's trees",
                "The kinds of tree saved in assets/trees.",
            );
            self.grid(
                ui,
                self.project_trees.iter().cloned().map(Subject::Recipe),
                open,
                card_width,
                action,
            );
        }
    }

    fn grid(
        &self,
        ui: &mut egui::Ui,
        subjects: impl Iterator<Item = Subject>,
        open: Option<&Subject>,
        card_width: f32,
        action: &mut Option<TreeAction>,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for subject in subjects {
                if self.card(ui, &subject, open == Some(&subject), card_width) {
                    *action = Some(match subject {
                        Subject::Species(preset) => TreeAction::OpenSpecies(preset),
                        Subject::Recipe(path) => TreeAction::OpenRecipe(path),
                    });
                }
            }
        });
    }

    /// One card: its picture (or icon), its name, and a hint. True when
    /// clicked.
    fn card(&self, ui: &mut egui::Ui, subject: &Subject, open: bool, width: f32) -> bool {
        let palette = theme::palette(ui.ctx());
        let (pw, ph) = PICTURE_SIZE;
        let picture_height = width * ph as f32 / pw as f32;
        let name_height = 22.0;
        let (rect, response) =
            ui.allocate_exact_size(vec2(width, picture_height + name_height), Sense::click());
        let hovered = response.hovered();
        if ui.is_rect_visible(rect) {
            let painter = ui.painter_at(rect.expand(2.0));
            let picture = egui::Rect::from_min_size(rect.min, vec2(width, picture_height));
            let radius = egui::CornerRadius::same(theme::radius::CARD);
            painter.rect_filled(picture, radius, palette.inset);
            match self.pictures.get(subject) {
                Some(texture) => {
                    egui::Image::new(texture)
                        .corner_radius(radius)
                        .paint_at(ui, picture);
                }
                None => {
                    let icon = match subject {
                        Subject::Species(
                            Preset::Pine
                            | Preset::WhitePine
                            | Preset::Spruce
                            | Preset::BlueSpruce
                            | Preset::Juniper
                            | Preset::PineSapling
                            | Preset::BaldCypress
                            | Preset::MontereyCypress,
                        ) => icons::TREE_EVERGREEN,
                        Subject::Species(
                            Preset::Bush
                            | Preset::Boxwood
                            | Preset::Bramble
                            | Preset::BerryShrub
                            | Preset::SeaGrape
                            | Preset::Banksia,
                        ) => icons::PLANT,
                        Subject::Species(
                            Preset::CoconutPalm | Preset::FanPalm | Preset::TreeFern,
                        ) => icons::TREE_PALM,
                        _ => icons::TREE,
                    };
                    painter.text(
                        picture.center(),
                        egui::Align2::CENTER_CENTER,
                        icon,
                        egui::FontId::proportional(theme::size::ICON_XL),
                        palette.text_weak,
                    );
                }
            }
            let stroke = if open {
                egui::Stroke::new(2.0, palette.accent)
            } else if hovered {
                egui::Stroke::new(1.0, palette.border_strong)
            } else {
                egui::Stroke::new(1.0, palette.border)
            };
            painter.rect_stroke(picture, radius, stroke, egui::StrokeKind::Inside);
            let name_color = if open {
                palette.accent_text
            } else {
                palette.text
            };
            painter.text(
                egui::pos2(rect.center().x, picture.bottom() + name_height / 2.0),
                egui::Align2::CENTER_CENTER,
                subject.name(),
                egui::FontId::proportional(theme::type_scale::BODY),
                name_color,
            );
        }
        if hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let hint = match subject {
            Subject::Species(preset) => preset.description().to_owned(),
            Subject::Recipe(path) => format!("Open {path}."),
        };
        response.tip(hint).clicked()
    }
}

fn heading(ui: &mut egui::Ui, text: &str, hint: &str) {
    let palette = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(text)
            .strong()
            .color(palette.text_strong),
    )
    .tip(hint);
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_tree_is_named_by_its_file() {
        assert_eq!(
            Subject::Recipe("assets/trees/Short Oak.axtree".to_owned()).name(),
            "Short Oak"
        );
        assert_eq!(Subject::Species(Preset::Dead).name(), "Dead Tree");
    }

    #[test]
    fn every_species_is_wanted_once_until_its_picture_comes() {
        let mut gallery = Gallery::default();
        let wanted = gallery.wanted();
        assert_eq!(wanted.len(), Preset::ALL.len());
        let (send, receive) = mpsc::channel();
        gallery.drawing(&wanted, receive);
        assert!(gallery.wanted().is_empty());
        let ctx = theme::test_context();
        send.send(Picture {
            subject: Subject::Species(Preset::Oak),
            rgba: Ok(vec![255; (PICTURE_SIZE.0 * PICTURE_SIZE.1 * 4) as usize]),
        })
        .unwrap();
        drop(send);
        gallery.poll(&ctx);
        assert!(gallery.has_picture(&Subject::Species(Preset::Oak)));
        assert!(gallery.wanted().is_empty(), "asked once, even if it failed");
    }

    #[test]
    fn the_projects_trees_are_listed_from_its_trees_folder() {
        let project = crate::character_studio::test_folder("tree-gallery-scan");
        let folder = project.join(super::super::TREES_FOLDER);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("Oak.axtree"), "{}").unwrap();
        std::fs::write(folder.join("Oak.glb"), "").unwrap();
        let mut gallery = Gallery::default();
        gallery.scan(Some(&project));
        assert_eq!(gallery.project_trees(), ["assets/trees/Oak.axtree"]);
        assert_eq!(gallery.subjects().len(), Preset::ALL.len() + 1);
    }
}
