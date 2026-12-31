//! Settings ▸ Asset libraries: the Git repositories of assets every
//! project can use (`asset_libraries.rs` downloads and updates them; the
//! Assets panel lists their assets, `asset_browser.rs`).
//!
//! Downloads and updates run on a thread of their own, so a big library
//! never holds the editor; the answer is taken in each frame by
//! [`EditorApp::asset_libraries_frame`], whether or not Settings is open.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, SystemTime};

use axcenity_locale::{tr, tr_args, tr_key};

use super::settings::{found, page_title, section};
use super::*;
use crate::asset_libraries::{self, Library};
use crate::theme::{self, icons, space};
use crate::widgets::Tip;

/// What a finished download or update says.
enum Done {
    Added(Result<Library, String>),
    Updated(String, Result<(), String>),
}

/// The page's state.
#[derive(Default)]
pub(crate) struct LibrariesUi {
    /// Where the libraries are (`None` with no data folder).
    root: Option<PathBuf>,
    /// The engine's own starter furniture library, when it has one
    /// (`asset_libraries::starter_furniture`).
    pub(in crate::app) starter: Option<PathBuf>,
    /// The address being typed in.
    address: String,
    /// The download or update running, with what it's doing.
    busy: Option<(String, Receiver<Done>)>,
    /// The last result, and whether it was a problem.
    note: Option<(String, bool)>,
}

impl EditorApp {
    /// Uses the asset libraries in `root` in every project.
    pub fn set_asset_libraries(&mut self, root: Option<PathBuf>) {
        self.libraries.root = root;
        self.list_asset_libraries();
    }

    /// Tells the Assets panel which libraries there are: the engine's
    /// starter furniture first, then the downloaded ones.
    fn list_asset_libraries(&mut self) {
        let mut libraries: Vec<(String, PathBuf)> = self
            .libraries
            .starter
            .iter()
            .map(|folder| (tr("Starter furniture").to_owned(), folder.clone()))
            .collect();
        if let Some(root) = &self.libraries.root {
            libraries.extend(
                asset_libraries::downloaded(root)
                    .into_iter()
                    .map(|(library, folder)| (library.name, folder)),
            );
        }
        self.asset_browser.set_asset_libraries(libraries);
    }

    /// Uses the engine's starter furniture library from `folder` (`None`
    /// for none) in every project, beside the downloaded libraries.
    pub fn set_starter_furniture(&mut self, folder: Option<PathBuf>) {
        self.libraries.starter = folder;
        self.list_asset_libraries();
    }

    /// Runs `job` (a download or an update of `address`) on a thread.
    fn library_task(
        &mut self,
        what: String,
        address: &str,
        job: impl FnOnce(&axcenity_repo::Git) -> Done + Send + 'static,
    ) {
        if self.libraries.busy.is_some() {
            return;
        }
        // The editor's GitHub sign-in opens a private GitHub repository.
        let manager = self.repo.manager();
        let address = address.to_owned();
        let (send, receive) = channel();
        std::thread::Builder::new()
            .name("asset-library".into())
            .spawn(move || {
                let git = asset_libraries::git_for(&address, || manager.token());
                let _ = send.send(job(&git));
            })
            .ok();
        self.libraries.note = None;
        self.libraries.busy = Some((what, receive));
    }

    /// Each frame: takes in a finished download or update.
    pub(super) fn asset_libraries_frame(&mut self, ctx: &egui::Context) {
        let Some((_, receive)) = &self.libraries.busy else {
            return;
        };
        let done = match receive.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(250));
                return;
            }
            Err(TryRecvError::Disconnected) => {
                Done::Updated(String::new(), Err(tr("The download stopped.").to_owned()))
            }
        };
        self.libraries.busy = None;
        let note = match done {
            Done::Added(Ok(library)) => {
                self.libraries.address.clear();
                (
                    tr_args(
                        "Added {library}. Its assets are in the Assets panel under its name.",
                        &[("library", &library.name)],
                    ),
                    false,
                )
            }
            Done::Updated(name, Ok(())) => (
                tr_args("{library} is up to date.", &[("library", &name)]),
                false,
            ),
            Done::Added(Err(problem)) | Done::Updated(_, Err(problem)) => (problem, true),
        };
        if note.1 {
            self.output.error(format!("Asset libraries: {}", note.0));
        } else {
            self.output.info(note.0.clone());
        }
        self.libraries.note = Some(note);
        self.list_asset_libraries();
        self.asset_browser.refresh();
    }

    /// Copies the newer version of each file this project took from
    /// `library`, and says how many changed.
    fn refresh_from_library(&mut self, library: &Library) {
        let (Some(root), Some(project)) = (&self.libraries.root, &self.project) else {
            return;
        };
        let folder = asset_libraries::folder(root, library);
        let note = match asset_libraries::refresh_project(&folder, &project.folder) {
            Ok(0) => (
                tr("This project's copies are already the newest.").to_owned(),
                false,
            ),
            Ok(1) => (tr("Updated 1 file in this project.").to_owned(), false),
            Ok(count) => (
                tr_args(
                    "Updated {count} files in this project.",
                    &[("count", &count)],
                ),
                false,
            ),
            Err(problem) => (problem, true),
        };
        for path in self
            .asset_browser
            .listed()
            .map(|e| e.path.clone())
            .collect::<Vec<_>>()
        {
            self.asset_browser.file_changed(&path);
        }
        self.libraries.note = Some(note);
    }

    /// The Asset libraries page.
    pub(super) fn asset_libraries_page(&mut self, ui: &mut egui::Ui) {
        page_title(
            ui,
            tr("Asset libraries"),
            tr("Git repositories of models and prefabs that every project can use."),
        );
        let palette = theme::palette(ui.ctx());
        let weak = |ui: &mut egui::Ui, text: &str| {
            ui.add(egui::Label::new(egui::RichText::new(text).color(palette.text_weak)).wrap());
        };
        let root = self.libraries.root.clone();
        if root.is_none() {
            weak(
                ui,
                tr(
                    "This computer has no folder for the editor's data, so libraries can't be \
                    downloaded.",
                ),
            );
        }
        weak(
            ui,
            tr(
                "A library's assets show in the Assets panel under its name. Using one copies it, \
                with the files it needs, into the project, so built games and shared projects \
                keep working without the library.",
            ),
        );
        ui.add_space(space::M);

        section(ui, tr_key("Add a library"));
        let busy = self.libraries.busy.is_some() || root.is_none();
        let mut add = false;
        let row = ui
            .horizontal(|ui| {
                // Add first from the right, so the box takes what's left
                // whatever length the button's word has.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let ready = !busy && !self.libraries.address.trim().is_empty();
                    add |= ui
                        .add_enabled(
                            ready,
                            egui::Button::new(theme::with_icon(icons::DOWNLOAD_SIMPLE, tr("Add"))),
                        )
                        .on_hover_text(tr("Download the repository and list its assets"))
                        .clicked();
                    let field = ui.add_enabled(
                        !busy,
                        egui::TextEdit::singleline(&mut self.libraries.address)
                            .desired_width(ui.available_width().max(160.0))
                            .hint_text("https://github.com/owner/name"),
                    );
                    add |= field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
            })
            .response
            .tip(tr(
                "The repository's address, as GitHub shows it under Code, or just owner/name. \
                 A private GitHub repository opens with your GitHub sign-in (Collaborate › \
                 Sign in with GitHub) or the GitHub CLI's.",
            ));
        found(ui, &row, "Add a library");
        weak(
            ui,
            tr(
                "The repository must be laid out like a project: models in assets/models, \
                prefabs in assets/prefabs.",
            ),
        );
        if add
            && !busy
            && let Some(root) = root.clone()
        {
            match asset_libraries::check_address(&self.libraries.address) {
                Ok(address) => {
                    let what = tr_args(
                        "Downloading {address}… A big library takes a few minutes.",
                        &[("address", &address)],
                    );
                    let job_address = address.clone();
                    let job_root = root.clone();
                    self.library_task(what, &address, move |git| {
                        Done::Added(asset_libraries::add(git, &job_root, &job_address))
                    });
                }
                Err(problem) => self.libraries.note = Some((problem, true)),
            }
        }
        if let Some((what, _)) = &self.libraries.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(what.as_str());
            });
        }
        if let Some((note, problem)) = &self.libraries.note {
            let color = if *problem {
                palette.error
            } else {
                palette.text_secondary
            };
            ui.add(egui::Label::new(egui::RichText::new(note.as_str()).color(color)).wrap());
        }
        ui.add_space(space::L);

        section(ui, tr_key("Your libraries"));
        let Some(root) = root else {
            weak(ui, tr("No libraries added yet."));
            return;
        };
        let libraries = asset_libraries::load(&root);
        if libraries.is_empty() {
            weak(
                ui,
                tr("No libraries added yet. Paste a repository's address above to add one."),
            );
        }
        let has_project = self.project.is_some();
        for library in libraries {
            let folder = asset_libraries::folder(&root, &library);
            ui.add_space(space::S);
            ui.horizontal(|ui| {
                ui.label(theme::with_icon(icons::BOOKS, &library.name))
                    .on_hover_text(folder.display().to_string());
                if let Some((commit, time)) = asset_libraries::version(&folder) {
                    let then = SystemTime::UNIX_EPOCH + Duration::from_secs(time);
                    let when = crate::start::ago(then, SystemTime::now());
                    ui.label(
                        egui::RichText::new(tr_args(
                            "version {commit}, {when}",
                            &[("commit", &commit), ("when", &when)],
                        ))
                        .color(palette.text_weak),
                    );
                } else if !folder.join("assets").is_dir() {
                    ui.colored_label(palette.warning, tr("not downloaded"))
                        .on_hover_text(tr("Its folder is missing: remove it and add it again."));
                }
            });
            weak(ui, &library.address);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(theme::with_icon(icons::ARROWS_CLOCKWISE, tr("Update"))),
                    )
                    .on_hover_text(tr(
                        "Get the library's newest assets. Projects keep the copies they have \
                         until you update them too.",
                    ))
                    .clicked()
                {
                    let what = tr_args("Updating {library}…", &[("library", &library.name)]);
                    let job_root = root.clone();
                    let job_library = library.clone();
                    self.library_task(what, &library.address, move |git| {
                        Done::Updated(
                            job_library.name.clone(),
                            asset_libraries::update(git, &job_root, &job_library),
                        )
                    });
                }
                if has_project
                    && ui
                        .button(tr("Update this project's copies"))
                        .on_hover_text(tr(
                            "Replace the files this project took from the library with the \
                             library's version of them. Files it never used aren't copied.",
                        ))
                        .clicked()
                {
                    self.refresh_from_library(&library);
                }
                if ui
                    .button(theme::with_icon(icons::FOLDER_OPEN, tr("Show files")))
                    .on_hover_text(tr("Open the library's folder"))
                    .clicked()
                    && let Err(err) = crate::asset_inventory::open_folder(&folder)
                {
                    self.libraries.note = Some((err.to_string(), true));
                }
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(theme::with_icon(icons::TRASH, tr("Remove"))),
                    )
                    .on_hover_text(tr(
                        "Take the library out of the editor and delete its download. Projects \
                         keep the copies they use, and you can add it again any time.",
                    ))
                    .clicked()
                {
                    let note = match asset_libraries::remove(&root, &library) {
                        Ok(()) => (
                            tr_args("Removed {library}.", &[("library", &library.name)]),
                            false,
                        ),
                        Err(problem) => (problem, true),
                    };
                    self.libraries.note = Some(note);
                    self.list_asset_libraries();
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset_browser::{AssetEntry, AssetKind};
    use crate::properties::Edit;
    use axcenity_core::Value;

    /// A libraries folder holding one downloaded library, "Pieces", with a
    /// sound and two models in a set folder (no Git needed to list it).
    fn libraries(temp: &std::path::Path) -> PathBuf {
        let root = temp.join("Asset Libraries");
        let pieces = root.join("Pieces");
        for (file, bytes) in [
            ("assets/audio/bell.wav", &b"bell"[..]),
            ("assets/models/fixtures/porch/Bench.glb", &b"bench"[..]),
            ("assets/models/fixtures/porch/Swing.glb", &b"swing"[..]),
        ] {
            let path = pieces.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        let list = [Library {
            name: "Pieces".to_owned(),
            address: "https://github.com/owner/Pieces.git".to_owned(),
        }];
        asset_libraries::save(&root, &list).unwrap();
        root
    }

    #[test]
    fn a_library_asset_is_listed_and_copied_into_the_project_when_used() {
        let temp =
            std::env::temp_dir().join(format!("axcenity-app-libraries-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();
        let root = libraries(&temp);
        let folder = axcenity_project::create_project(&temp, "Uses Pieces").unwrap();
        let mut app = EditorApp::new(Some(&folder));
        app.set_asset_libraries(Some(root));

        let bell = AssetEntry {
            kind: AssetKind::Audio,
            path: "assets/audio/bell.wav".to_owned(),
            name: "bell".to_owned(),
        };
        assert!(app.asset_browser.entries().contains(&bell), "listed");
        assert_eq!(app.asset_browser.library_of(&bell.path), Some("Pieces"));
        let (_, _, origins, _) = app.asset_browser.project_assets();
        assert_eq!(
            origins.of(&bell),
            crate::asset_browser::origin::Origin::Library("Pieces".to_owned())
        );

        if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            crate::snapshot::snapshot(
                &PathBuf::from(snapshots).join("assets-panel-library.png"),
                egui::vec2(720.0, 360.0),
                vec![Vec::new(); 4],
                |ui| {
                    egui::CentralPanel::default()
                        .show(ui, |ui| app.asset_browser.show(ui, true, false, None));
                },
            );
        }

        app.drop_asset(&bell, None);
        assert_eq!(std::fs::read(folder.join(&bell.path)).unwrap(), b"bell");
        assert!(
            app.output
                .lines()
                .iter()
                .any(|line| line.text.contains("from the asset library Pieces")),
            "said in Output"
        );
        app.asset_browser.refresh();
        app.asset_browser.entries();
        assert_eq!(
            app.asset_browser.library_of(&bell.path),
            None,
            "the project's now"
        );

        // A model named by a property (dropped on PlanRoof Brackets) comes
        // in alone, without the rest of its set.
        let bench = "assets/models/fixtures/porch/Bench.glb";
        assert!(app.bring_in_named_asset(&Edit::Property(
            "Brackets",
            Value::String(format!("{bench}#Body"))
        )));
        assert!(folder.join(bench).is_file());
        assert!(
            !folder
                .join("assets/models/fixtures/porch/Swing.glb")
                .exists()
        );

        if let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            let snapshots = PathBuf::from(snapshots);
            app.settings.open = true;
            app.settings.page = super::super::settings::SettingsPage::Libraries;
            app.libraries.address = "PaulJanota/Axcenity-Architectural-Assets".to_owned();
            crate::snapshot::snapshot(
                &snapshots.join("settings-asset-libraries.png"),
                egui::vec2(900.0, 640.0),
                vec![Vec::new(); 3],
                |ui| {
                    let ctx = &ui.ctx().clone();
                    egui::CentralPanel::default().show(ui, |_| {});
                    app.settings_window(ctx);
                },
            );
        }
        let _ = std::fs::remove_dir_all(&temp);
    }
}
