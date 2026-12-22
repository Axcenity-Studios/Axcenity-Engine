//! File > Axcenity Account…: signing the editor in to an axcenity.com
//! account and syncing projects with its private cloud projects (the
//! `cloud` crate; `docs/editor/cloud-sync.md`).
//!
//! Every network step runs on a thread of its own and comes back as a
//! [`Done`] that [`EditorApp::cloud_frame`] takes in, so a slow connection
//! never holds a frame.

use axcenity_locale::{tr, tr_args};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axcenity_cloud::account::Accounts;
use axcenity_cloud::http::UreqHttp;
use axcenity_cloud::signin::{self, Pending, Poll};
use axcenity_cloud::{Account, Client, CloudError, CloudProject, Me, Outcome, Progress, Summary};
use axcenity_cloud::{client::size, state, sync};
use axcenity_repo::credentials::{CredentialStore, GitCredentials};

use super::*;
use crate::theme::icons;

/// What a background cloud task found.
pub(crate) enum Done {
    Started(Result<Pending, CloudError>),
    Polled(Pending, Result<Poll, CloudError>),
    Account(Result<(Me, Summary, Vec<CloudProject>), CloudError>),
    Synced(PathBuf, Result<Outcome, CloudError>),
    Downloaded(PathBuf, Result<Outcome, CloudError>),
    SignedOut,
}

/// The Axcenity Account window and what it's waiting for.
#[derive(Default)]
pub(crate) struct CloudUi {
    pub(crate) open: bool,
    /// Where tokens are kept (Git's credential store), made on first use.
    store: Option<Arc<dyn CredentialStore>>,
    /// The account signed in on this computer; read once.
    pub(crate) account: Option<Option<Account>>,
    pub(crate) me: Option<Me>,
    pub(crate) summary: Option<Summary>,
    pub(crate) projects: Vec<CloudProject>,
    /// A sign-in waiting for the member, and when to ask again.
    pending: Option<(Pending, Instant)>,
    /// The task running, in words, and where its answer comes.
    busy: Option<(String, Receiver<Done>)>,
    /// The running sync's progress, written by its thread.
    progress: Arc<Mutex<Option<Progress>>>,
    pub(crate) problem: Option<String>,
    pub(crate) note: Option<String>,
}

impl CloudUi {
    fn store(&mut self) -> Arc<dyn CredentialStore> {
        self.store
            .get_or_insert_with(|| Arc::new(GitCredentials::new(axcenity_repo::Git::system())))
            .clone()
    }

    fn accounts(&mut self) -> Accounts {
        Accounts::new(&axcenity_cloud::hub_url(), self.store())
    }

    /// The account on this computer (read from the credential store once).
    fn account(&mut self) -> Option<Account> {
        if self.account.is_none() {
            let loaded = self.accounts().load();
            self.account = Some(loaded);
        }
        self.account.clone().flatten()
    }
}

/// The Hub for this run, signed in as `account` when given.
fn client(account: Option<&Account>) -> Client {
    let client = Client::new(axcenity_cloud::hub_url(), Arc::new(UreqHttp::default()));
    match account {
        Some(account) => client.with_token(account.token.clone()),
        None => client,
    }
}

/// The Hub's web page at `path` (`accounts/cloud/`).
fn page(path: &str) -> String {
    format!("{}/{path}", axcenity_cloud::hub_url())
}

impl EditorApp {
    /// File > Axcenity Account…
    pub(crate) fn open_cloud_account(&mut self) {
        self.cloud.open = true;
        if self.cloud.account().is_some() && self.cloud.me.is_none() {
            self.cloud_refresh();
        }
    }

    /// Runs `job` on a thread of its own; its answer is taken in by
    /// [`Self::cloud_frame`].
    fn cloud_task(&mut self, what: &str, job: impl FnOnce() -> Done + Send + 'static) {
        if self.cloud.busy.is_some() {
            return;
        }
        let (send, receive) = channel();
        std::thread::Builder::new()
            .name("axcenity-cloud".into())
            .spawn(move || {
                let _ = send.send(job());
            })
            .ok();
        self.cloud.problem = None;
        self.cloud.busy = Some((what.to_owned(), receive));
    }

    /// Who's signed in, their space and their cloud projects, again.
    pub(crate) fn cloud_refresh(&mut self) {
        let Some(account) = self.cloud.account() else {
            return;
        };
        self.cloud_task(tr("Reading your account"), move || {
            let client = client(Some(&account));
            Done::Account((|| {
                Ok((client.me()?, client.summary()?, client.projects()?))
            })())
        });
    }

    /// Each frame: takes in a finished task, keeps a sign-in going, and
    /// draws the window when it's open.
    pub(super) fn cloud_frame(&mut self, ctx: &egui::Context) {
        let done = match &self.cloud.busy {
            Some((_, receive)) => match receive.try_recv() {
                Ok(done) => Some(done),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Done::Account(Err(
                    CloudError::Local("the task stopped".into()),
                ))),
            },
            None => None,
        };
        if let Some(done) = done {
            self.cloud.busy = None;
            self.cloud_done(ctx, done);
        }
        if let Some((pending, at)) = &self.cloud.pending
            && Instant::now() >= *at
            && self.cloud.busy.is_none()
        {
            let mut pending = pending.clone();
            self.cloud_task(tr("Waiting for axcenity.com"), move || {
                let result = signin::poll(&client(None), &mut pending);
                Done::Polled(pending, result)
            });
        }
        if self.cloud.busy.is_some() || self.cloud.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        if self.cloud.open {
            self.cloud_window(ctx);
        }
    }

    fn cloud_done(&mut self, ctx: &egui::Context, done: Done) {
        match done {
            Done::Started(Ok(pending)) => {
                ctx.open_url(egui::OpenUrl::new_tab(&pending.page));
                let at = Instant::now() + pending.interval;
                self.cloud.pending = Some((pending, at));
            }
            Done::Polled(pending, Ok(Poll::Waiting)) => {
                if Instant::now() >= pending.expires {
                    self.cloud.pending = None;
                    self.cloud.problem =
                        Some(tr("The code ran out before it was approved. Sign in again.").into());
                } else {
                    let at = Instant::now() + pending.interval;
                    self.cloud.pending = Some((pending, at));
                }
            }
            Done::Polled(_, Ok(Poll::SignedIn(done))) => {
                self.cloud.pending = None;
                let account = Account {
                    username: done.username,
                    token: done.token,
                };
                let kept = self.cloud.accounts().save(&account);
                if kept == axcenity_repo::credentials::Stored::MemoryOnly {
                    self.cloud.note = Some(
                        tr(
                            "Signed in for this run only: Git has no credential helper to keep \
                         the sign-in on this computer.",
                        )
                        .into(),
                    );
                }
                self.output.info(format!(
                    "Signed in to axcenity.com as {}.",
                    account.username
                ));
                self.toasts.success(tr_args(
                    "Signed in as {name}",
                    &[("name", &account.username)],
                ));
                self.cloud.account = Some(Some(account));
                self.cloud_refresh();
            }
            Done::Started(Err(why)) | Done::Polled(_, Err(why)) => {
                self.cloud.pending = None;
                self.cloud.problem = Some(why.to_string());
            }
            Done::Account(Ok((me, summary, projects))) => {
                self.cloud.me = Some(me);
                self.cloud.summary = Some(summary);
                self.cloud.projects = projects;
            }
            Done::Account(Err(why)) => self.cloud_failed(why),
            Done::SignedOut => {
                self.cloud.accounts().forget();
                self.cloud.account = Some(None);
                self.cloud.me = None;
                self.cloud.summary = None;
                self.cloud.projects.clear();
                self.cloud.note = Some(tr("Signed out. This editor's token was revoked.").into());
            }
            Done::Synced(folder, result) => {
                *self.cloud.progress.lock().unwrap() = None;
                match result {
                    Ok(outcome) => {
                        self.report_sync(&outcome);
                        let open_here = self.project.as_ref().is_some_and(|p| p.folder == folder);
                        if open_here
                            && !(outcome.downloaded.is_empty() && outcome.deleted.is_empty())
                        {
                            // Files came from another computer: read the project again.
                            self.open(&folder);
                        }
                        self.cloud_refresh();
                    }
                    Err(why) => self.cloud_failed(why),
                }
            }
            Done::Downloaded(folder, result) => {
                *self.cloud.progress.lock().unwrap() = None;
                match result {
                    Ok(outcome) => {
                        self.report_sync(&outcome);
                        self.output
                            .info(format!("Downloaded the project to {}.", folder.display()));
                        self.begin_open(ctx, &folder);
                    }
                    Err(why) => self.cloud_failed(why),
                }
            }
        }
    }

    fn cloud_failed(&mut self, why: CloudError) {
        if why == CloudError::SignedOut {
            // The token was revoked on the site: forget it here too.
            self.cloud.accounts().forget();
            self.cloud.account = Some(None);
            self.cloud.me = None;
        }
        self.output.warning(format!("Axcenity Account: {why}"));
        self.cloud.problem = Some(why.to_string());
    }

    fn report_sync(&mut self, outcome: &Outcome) {
        let summary = outcome.summary();
        self.cloud.note = Some(summary.clone());
        self.output.info(format!("Cloud sync: {summary}."));
        for (path, copy) in &outcome.conflicts {
            self.output.warning(format!(
                "Cloud sync: {path} changed on another computer too. Yours was kept; theirs is \
                 {copy}. Keep the one you want and delete the other."
            ));
        }
        for path in &outcome.too_large {
            self.output.warning(format!(
                "Cloud sync: {path} is too large for the cloud and stays here."
            ));
        }
        self.toasts.success(format!("Cloud: {summary}"));
    }

    fn start_sign_in(&mut self) {
        self.cloud.note = None;
        let computer = axcenity_cloud::computer_name();
        self.cloud_task(tr("Asking axcenity.com for a code"), move || {
            Done::Started(signin::start(&client(None), &computer))
        });
    }

    fn sign_out(&mut self) {
        let Some(account) = self.cloud.account() else {
            return;
        };
        self.cloud_task(tr("Signing out"), move || {
            // Revoked on the site when it answers; forgotten here either way.
            let _ = client(Some(&account)).sign_out();
            Done::SignedOut
        });
    }

    /// Syncs the open project, linking it to a new cloud project first when
    /// it has none. Saves first, so the cloud gets what's on screen.
    pub(crate) fn sync_open_project(&mut self) {
        let Some(account) = self.cloud.account() else {
            self.cloud.open = true;
            return;
        };
        let Some((folder, name)) = self
            .project
            .as_ref()
            .map(|p| (p.folder.clone(), p.name.clone()))
        else {
            return;
        };
        if self.unsaved() && !self.save() {
            self.cloud.problem =
                Some(tr("The project couldn't be saved, so it wasn't synced.").into());
            return;
        }
        let progress = self.cloud.progress.clone();
        let computer = axcenity_cloud::computer_name();
        let linked = state::read(&folder).is_some();
        self.cloud_task(tr("Syncing"), move || {
            let client = client(Some(&account));
            let mut report = |p: Progress| *progress.lock().unwrap() = Some(p);
            let result = if linked {
                sync::sync(&client, &folder, &computer, &mut report)
            } else {
                sync::link(&client, &folder, &name, &computer, &mut report)
            };
            Done::Synced(folder, result)
        });
    }

    /// Downloads cloud project `project` into a new folder inside `parent`.
    fn download_cloud_project(&mut self, project: &CloudProject, parent: &Path) {
        let Some(account) = self.cloud.account() else {
            return;
        };
        let folder = parent.join(folder_name(&project.name));
        let uid = project.uid.clone();
        let progress = self.cloud.progress.clone();
        let computer = axcenity_cloud::computer_name();
        self.cloud_task(tr("Downloading"), move || {
            let client = client(Some(&account));
            let mut report = |p: Progress| *progress.lock().unwrap() = Some(p);
            let result = sync::download_project(&client, &uid, &folder, &computer, &mut report);
            Done::Downloaded(folder, result)
        });
    }

    fn cloud_window(&mut self, ctx: &egui::Context) {
        let mut open = self.cloud.open;
        let mut pick = None;
        widgets::tool_window(icons::CLOUD, tr("Axcenity Account"))
            .fit(460.0)
            .show(ctx, &mut open, |ui| pick = self.cloud_ui(ui));
        self.cloud.open = open;
        match pick {
            Some(Pick::SignIn) => self.start_sign_in(),
            Some(Pick::CancelSignIn) => self.cloud.pending = None,
            Some(Pick::SignOut) => self.sign_out(),
            Some(Pick::Refresh) => self.cloud_refresh(),
            Some(Pick::Sync) => self.sync_open_project(),
            Some(Pick::Unlink(folder)) => {
                if let Err(why) = state::remove(&folder) {
                    self.cloud.problem = Some(tr_args(
                        "Couldn't unlink the project: {why}",
                        &[("why", &why)],
                    ));
                } else {
                    self.cloud.note = Some(
                        tr("This project no longer syncs. The cloud copy stays in your account.")
                            .into(),
                    );
                }
            }
            Some(Pick::Download(project)) => {
                let start = crate::start::default_projects_folder();
                let mut dialog = rfd::FileDialog::new().set_title(tr("Download the project into…"));
                if let Some(start) = start {
                    dialog = dialog.set_directory(start);
                }
                if let Some(parent) = dialog.pick_folder() {
                    self.download_cloud_project(&project, &parent);
                }
            }
            None => {}
        }
    }

    fn cloud_ui(&mut self, ui: &mut egui::Ui) -> Option<Pick> {
        let palette = theme::palette(ui.ctx());
        let mut pick = None;
        let busy = self.cloud.busy.as_ref().map(|(what, _)| what.clone());
        let account = self.cloud.account();

        widgets::section_label(ui, tr("Account"));
        match (&account, &self.cloud.pending) {
            (None, Some((pending, _))) => {
                weak(
                    ui,
                    &palette,
                    tr("On axcenity.com, check the page shows this code and approve it:"),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&pending.user_code)
                            .size(theme::type_scale::TITLE)
                            .family(theme::medium_family()),
                    )
                    .selectable(true),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to(tr("Open the page again"), &pending.page);
                    if ui.small_button(tr("Cancel")).clicked() {
                        pick = Some(Pick::CancelSignIn);
                    }
                });
                weak(
                    ui,
                    &palette,
                    tr("The editor is waiting for you to approve it…"),
                );
            }
            (None, None) => {
                weak(
                    ui,
                    &palette,
                    tr(
                        "Sign in with your axcenity.com account to sync projects between your \
                     computers. Your browser opens to approve this computer; the editor's key \
                     goes to Git's credential store (your system's keychain), never into a \
                     project.",
                    ),
                );
                ui.horizontal_wrapped(|ui| {
                    let button = widgets::button(
                        widgets::Role::Primary,
                        Some(icons::SIGN_IN),
                        tr("Sign in with Axcenity…"),
                        &palette,
                    );
                    if ui.add_enabled(busy.is_none(), button).clicked() {
                        pick = Some(Pick::SignIn);
                    }
                    ui.hyperlink_to(tr("Make an account"), page("accounts/signup/"));
                });
            }
            (Some(account), _) => {
                ui.horizontal_wrapped(|ui| {
                    let name = self
                        .cloud
                        .me
                        .as_ref()
                        .map_or(account.username.clone(), |me| me.name.clone());
                    ui.label(format!(
                        "{} {}",
                        icons::USER_CIRCLE,
                        tr_args(
                            "Signed in as {name} (@{username})",
                            &[("name", &name), ("username", &account.username)],
                        )
                    ));
                    if ui
                        .add_enabled(busy.is_none(), egui::Button::new(tr("Sign out")).small())
                        .clicked()
                    {
                        pick = Some(Pick::SignOut);
                    }
                });
                if let Some(summary) = &self.cloud.summary {
                    let share = if summary.quota == 0 {
                        1.0
                    } else {
                        summary.used as f32 / summary.quota as f32
                    };
                    ui.add(egui::ProgressBar::new(share.clamp(0.0, 1.0)).text(tr_args(
                        "{used} of {quota} used",
                        &[
                            ("used", &size(summary.used)),
                            ("quota", &size(summary.quota)),
                        ],
                    )));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to(tr("Manage on axcenity.com"), page("accounts/cloud/"));
                    if ui
                        .add_enabled(busy.is_none(), egui::Button::new(tr("Refresh")).small())
                        .clicked()
                    {
                        pick = Some(Pick::Refresh);
                    }
                });
            }
        }

        if account.is_some() {
            ui.add_space(8.0);
            widgets::section_label(ui, tr("This project"));
            match self.project.as_ref().map(|p| p.folder.clone()) {
                None => weak(ui, &palette, tr("Open a project to sync it.")),
                Some(folder) => {
                    let linked = state::read(&folder);
                    match &linked {
                        Some(link) => weak(
                            ui,
                            &palette,
                            &tr_args(
                                "Syncs with the cloud project {name}. Last synced {when}.",
                                &[("name", &link.name), ("when", &ago(link.synced_at))],
                            ),
                        ),
                        None => weak(
                            ui,
                            &palette,
                            tr(
                                "Not in the cloud yet. Sync to Axcenity saves the project, then \
                             uploads its files (only ones your account doesn't have already).",
                            ),
                        ),
                    }
                    ui.horizontal_wrapped(|ui| {
                        let words = if linked.is_some() {
                            tr("Sync Now")
                        } else {
                            tr("Sync to Axcenity")
                        };
                        let button = widgets::button(
                            widgets::Role::Primary,
                            Some(icons::CLOUD_ARROW_UP),
                            words,
                            &palette,
                        );
                        if ui.add_enabled(busy.is_none(), button).clicked() {
                            pick = Some(Pick::Sync);
                        }
                        if linked.is_some()
                            && ui
                                .add_enabled(
                                    busy.is_none(),
                                    egui::Button::new(tr("Stop syncing")).small(),
                                )
                                .on_hover_text(tr(
                                    "Unlink this folder. The cloud copy stays in your account.",
                                ))
                                .clicked()
                        {
                            pick = Some(Pick::Unlink(folder.clone()));
                        }
                    });
                }
            }

            ui.add_space(8.0);
            widgets::section_label(ui, tr("Your cloud projects"));
            if self.cloud.projects.is_empty() {
                weak(ui, &palette, tr("None yet."));
            }
            let open_uid = self
                .project
                .as_ref()
                .and_then(|p| state::read(&p.folder))
                .map(|link| link.project);
            egui::ScrollArea::vertical()
                .max_height(220.0)
                .show(ui, |ui| {
                    for project in &self.cloud.projects {
                        ui.horizontal(|ui| {
                            ui.label(&project.name);
                            weak(
                                ui,
                                &palette,
                                &tr_args(
                                    "{count} files, {size}",
                                    &[
                                        ("count", &project.file_count),
                                        ("size", &size(project.size)),
                                    ],
                                ),
                            );
                            if open_uid.as_deref() == Some(project.uid.as_str()) {
                                weak(ui, &palette, tr("(open)"));
                            } else if ui
                                .add_enabled(
                                    busy.is_none(),
                                    egui::Button::new(tr("Download…")).small(),
                                )
                                .on_hover_text(tr(
                                    "Download into a new folder on this computer and open it.",
                                ))
                                .clicked()
                            {
                                pick = Some(Pick::Download(project.clone()));
                            }
                        });
                    }
                });
        }

        if let Some(what) = &busy {
            ui.add_space(6.0);
            let progress = self.cloud.progress.lock().unwrap().clone();
            match progress {
                Some(p) if p.total > 0 => {
                    ui.add(
                        egui::ProgressBar::new(p.done as f32 / p.total as f32).text(format!(
                            "{}: {} {}",
                            stage_words(p.stage),
                            tr_args(
                                "{done} of {total}",
                                &[("done", &size(p.done)), ("total", &size(p.total))],
                            ),
                            p.file
                        )),
                    );
                }
                Some(p) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(stage_words(p.stage));
                    });
                }
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(format!("{what}…"));
                    });
                }
            }
        }
        if let Some(note) = &self.cloud.note {
            weak(ui, &palette, note);
        }
        if let Some(problem) = &self.cloud.problem {
            ui.colored_label(palette.error, problem);
        }
        pick
    }
}

/// What the window asked for.
enum Pick {
    SignIn,
    CancelSignIn,
    SignOut,
    Refresh,
    Sync,
    Unlink(PathBuf),
    Download(CloudProject),
}

/// A folder name for a downloaded project: its name without characters
/// Windows or macOS refuse.
fn folder_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                '-'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').to_owned();
    if cleaned.is_empty() {
        "Cloud project".into()
    } else {
        cleaned
    }
}

/// What a sync stage is doing, in the editor's language.
fn stage_words(stage: sync::Stage) -> &'static str {
    match stage {
        sync::Stage::Scanning => tr("Looking for changes"),
        sync::Stage::Hashing => tr("Checking files"),
        sync::Stage::Downloading => tr("Downloading"),
        sync::Stage::Uploading => tr("Uploading"),
        sync::Stage::Saving => tr("Saving to the cloud"),
    }
}

fn weak(ui: &mut egui::Ui, palette: &theme::Palette, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).color(palette.text_weak)).wrap());
}

/// "just now", "5 minutes ago", … for seconds since 1970 (0: never).
fn ago(secs_since_1970: u64) -> String {
    if secs_since_1970 == 0 {
        return tr("never").to_owned();
    }
    let at = UNIX_EPOCH + Duration::from_secs(secs_since_1970);
    let secs = SystemTime::now()
        .duration_since(at)
        .unwrap_or_default()
        .as_secs();
    match secs {
        0..60 => tr("just now").to_owned(),
        60..120 => tr("a minute ago").to_owned(),
        120..3600 => tr_args("{count} minutes ago", &[("count", &(secs / 60))]),
        3600..7200 => tr("an hour ago").to_owned(),
        7200..86400 => tr_args("{count} hours ago", &[("count", &(secs / 3600))]),
        86400..172800 => tr("yesterday").to_owned(),
        _ => tr_args("{count} days ago", &[("count", &(secs / 86400))]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloaded_projects_get_a_folder_name_every_system_takes() {
        assert_eq!(folder_name("Lumen Pier"), "Lumen Pier");
        assert_eq!(folder_name("a/b:c?"), "a-b-c-");
        assert_eq!(folder_name(" .. "), "Cloud project");
    }

    #[test]
    fn last_synced_reads_as_words() {
        assert_eq!(ago(0), "never");
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert_eq!(ago(now), "just now");
        assert_eq!(ago(now - 3 * 3600), "3 hours ago");
    }
}
