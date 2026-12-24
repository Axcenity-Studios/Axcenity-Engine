//! Settings > Project > Security (Axcenity Shield Phase 9): the game's
//! `shield.json` (ADR-0057), edited in place: the profile, join
//! requirements, the enforcement ladder, NetworkEvent schemas, currencies,
//! signed builds, and a read-only view of evidence and bans.
//!
//! Every change goes through `shield::PolicyDraft`, which reads the whole
//! file back as a host would before anything is written; a change the
//! policy refuses shows why and changes nothing. A change that weakens
//! protection (`shield::weakened`) is never saved silently: it waits,
//! listing what it turns off, for Save anyway.
//!
//! Phase 10: a signed rule bundle can be checked here with its key, to see
//! what a server would change under it or why it would refuse it, and a
//! server's export opens like an evidence file, with its bans.

use axcenity_locale::{tr, tr_key};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::*;

use axcenity_net::shield::{
    self, Category, Change, ContentCheck, CurrencyLimits, EventSchema, EvidenceRead, POLICY_FILE,
    Penalty, Policy, PolicyDraft, Profile, RuleBundle, SecurityEvent, Step,
};

/// The most events the view lists.
const EVENTS_SHOWN: usize = 50;

/// The section's state: the file as read, and what's being typed.
pub(crate) struct SecurityState {
    folder: PathBuf,
    /// `shield.json` as read, or why it can't be used.
    draft: Result<PolicyDraft, String>,
    /// When the file was last written, as read: changed on disk, it's
    /// read again.
    modified: Option<SystemTime>,
    /// A change that weakens protection, waiting for Save anyway.
    pending: Option<Pending>,
    /// Why the last change wasn't made.
    problem: Option<String>,
    /// The step being added.
    new_step: Step,
    new_event: String,
    new_event_args: String,
    /// Each event's arguments as typed, until they're saved.
    args_typed: std::collections::BTreeMap<String, String>,
    new_currency: String,
    new_currency_limits: CurrencyLimits,
    item_id: String,
    /// Numbers being dragged or typed, by field, until they're let go.
    held: std::collections::BTreeMap<String, f64>,
    /// An evidence file or export opened for viewing.
    evidence_file: Option<(PathBuf, Result<Opened, String>)>,
    /// The minisign public key rule bundles are checked with, as typed.
    bundle_key: String,
    /// A rule bundle opened to check, or why it isn't believed.
    bundle: Option<(PathBuf, Result<RuleBundle, String>)>,
}

/// A file opened in the evidence view.
#[derive(Debug)]
enum Opened {
    /// A session's evidence file.
    Evidence(EvidenceRead),
    /// A server's export (Phase 10): what it says it is, its newest
    /// events, and its bans in words.
    Export {
        about: Vec<String>,
        events: Vec<SecurityEvent>,
        bans: Vec<String>,
    },
}

/// A change that weakens protection, and what it turns off.
struct Pending {
    draft: PolicyDraft,
    lost: Vec<String>,
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
}

impl SecurityState {
    /// The section for the project at `folder`.
    pub(crate) fn load(folder: &Path) -> SecurityState {
        let mut state = SecurityState {
            folder: folder.to_owned(),
            draft: Ok(PolicyDraft::new()),
            modified: None,
            pending: None,
            problem: None,
            new_step: Step {
                flags: Some(3),
                score: None,
                category: None,
                action: Penalty::Warn,
                seconds: None,
                days: None,
                message: None,
            },
            new_event: String::new(),
            new_event_args: String::new(),
            args_typed: Default::default(),
            new_currency: String::new(),
            new_currency_limits: CurrencyLimits {
                max_gain_per_minute: Some(1000.0),
                max: None,
            },
            item_id: String::new(),
            held: Default::default(),
            evidence_file: None,
            bundle_key: String::new(),
            bundle: None,
        };
        state.read();
        state
    }

    fn path(&self) -> PathBuf {
        self.folder.join(POLICY_FILE)
    }

    /// Reads `shield.json` (none is Standard).
    fn read(&mut self) {
        let path = self.path();
        self.modified = modified(&path);
        self.draft = match std::fs::read_to_string(&path) {
            Ok(text) => PolicyDraft::read(&text).map_err(|error| error.to_string()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(PolicyDraft::new()),
            Err(error) => Err(format!("couldn't read `{POLICY_FILE}`: {error}")),
        };
        self.pending = None;
        self.args_typed.clear();
        if let Ok(draft) = &self.draft {
            self.item_id = draft
                .policy()
                .ledger
                .item_id_attribute
                .clone()
                .unwrap_or_default();
        }
    }

    /// Reads the file again if something else changed it.
    fn refresh(&mut self) {
        if modified(&self.path()) != self.modified {
            self.read();
        }
    }

    /// Makes `change`: saved at once, unless it weakens protection; then
    /// it waits for [`Self::confirm`].
    fn propose(&mut self, change: Change) {
        self.problem = None;
        let Ok(draft) = &self.draft else {
            self.problem = Some(format!(
                "`{POLICY_FILE}` can't be read, so it isn't changed here: fix it first."
            ));
            return;
        };
        match draft.change(change) {
            Ok(next) => {
                let lost = shield::weakened(draft.policy(), next.policy());
                if lost.is_empty() {
                    self.save(next);
                } else {
                    self.pending = Some(Pending { draft: next, lost });
                }
            }
            Err(error) => self.problem = Some(error.to_string()),
        }
    }

    /// Saves the change that waits, weaker as it is.
    fn confirm(&mut self) {
        if let Some(pending) = self.pending.take() {
            self.save(pending.draft);
        }
    }

    fn save(&mut self, draft: PolicyDraft) {
        let path = self.path();
        match std::fs::write(&path, draft.text()) {
            Ok(()) => {
                self.modified = modified(&path);
                self.draft = Ok(draft);
                self.pending = None;
            }
            Err(error) => {
                self.problem = Some(format!("couldn't save `{POLICY_FILE}`: {error}"));
            }
        }
    }

    fn open_evidence_file(&mut self, path: PathBuf) {
        let export = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(shield::EXPORT_EXTENSION));
        let read = if export {
            shield::read_export_file(&path).map(|export| {
                let start = export.events.len().saturating_sub(EVENTS_SHOWN);
                Opened::Export {
                    about: export.describe(),
                    events: export.events[start..].to_vec(),
                    bans: export.bans.iter().map(|ban| ban.describe()).collect(),
                }
            })
        } else {
            shield::read_evidence_file(&path, EVENTS_SHOWN)
                .map(Opened::Evidence)
                .map_err(|error| format!("couldn't read it: {error}"))
        };
        self.evidence_file = Some((path, read));
    }

    /// Tests: checks `bundle` with `key` and opens `file` as the page's
    /// buttons do.
    #[cfg(test)]
    pub(crate) fn open_for_test(&mut self, key: &str, bundle: PathBuf, file: PathBuf) {
        self.bundle_key = key.to_owned();
        self.check_bundle(bundle);
        self.open_evidence_file(file);
    }

    /// Reads the rule bundle at `path` and checks its signature with the
    /// key typed. Nothing of the game's changes.
    fn check_bundle(&mut self, path: PathBuf) {
        let key = self.bundle_key.trim();
        let read = if key.is_empty() {
            Err(
                "type the minisign public key the bundle is signed with first: a bundle \
                 is believed only when that key signed it"
                    .to_owned(),
            )
        } else {
            RuleBundle::load(&path, key).map_err(|error| error.to_string())
        };
        self.bundle = Some((path, read));
    }
}

/// What Play's server Shield has, copied for drawing.
struct SessionEvidence {
    events: Vec<SecurityEvent>,
    recorded: u64,
    bans: Vec<String>,
}

fn small(ui: &mut egui::Ui, text: impl Into<String>) {
    let palette = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(text.into())
            .size(type_scale::SMALL)
            .color(palette.text_secondary),
    );
}

/// A number field showing `saved`, or what's being dragged or typed into
/// it; the new value once it's let go (a drag stopped, typing done).
fn held_number(
    ui: &mut egui::Ui,
    held: &mut std::collections::BTreeMap<String, f64>,
    key: &str,
    saved: f64,
    range: std::ops::RangeInclusive<f64>,
    suffix: &str,
) -> (egui::Response, Option<f64>) {
    let mut value = held.get(key).copied().unwrap_or(saved);
    let response = ui.add(egui::DragValue::new(&mut value).range(range).suffix(suffix));
    if response.changed() {
        held.insert(key.to_owned(), value);
    }
    let done = response.drag_stopped()
        || response.lost_focus()
        || (response.changed() && !response.dragged() && !response.has_focus());
    if done && held.remove(key).is_some() && value != saved {
        return (response, Some(value));
    }
    (response, None)
}

fn content_words(check: ContentCheck) -> &'static str {
    match check {
        ContentCheck::Off => "Not checked",
        ContentCheck::Record => "Noted as evidence",
        ContentCheck::Require => "Refused",
    }
}

impl EditorApp {
    /// Settings > Project > Security.
    pub(super) fn security_page(&mut self, ui: &mut egui::Ui) {
        page_title(
            ui,
            SettingsPage::Security.label(),
            tr(
                "Axcenity Shield: how the game's server checks players and what it does about \
             cheating. Saved in shield.json; a host reads it when the game starts.",
            ),
        );
        let editing = !self.playing();
        let session = self.play.as_ref().map(|play| {
            let shield = play.shield();
            let evidence = shield.evidence();
            let mut events: Vec<SecurityEvent> =
                evidence.recent().take(EVENTS_SHOWN).cloned().collect();
            events.reverse();
            SessionEvidence {
                events,
                recorded: evidence.len() as u64 + evidence.evicted(),
                bans: shield
                    .bans()
                    .all()
                    .iter()
                    .map(|ban| ban.describe())
                    .collect(),
            }
        });
        let Some(project) = &mut self.project else {
            ui.weak(tr("Open a project to change its security."));
            return;
        };
        let palette = theme::palette(ui.ctx());
        let state = &mut project.security;
        state.refresh();
        if !editing {
            ui.colored_label(
                palette.warning,
                tr("Play is running with the policy it started with: stop Play to change it."),
            );
            ui.add_space(space::S);
        }
        let mut change = None;
        let mut use_profile = false;
        if let Some(pending) = &state.pending {
            let mut decided = None;
            egui::Frame::group(ui.style())
                .stroke(egui::Stroke::new(1.0, palette.warning))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tr("This change weakens the game's protection:"))
                            .color(palette.warning),
                    );
                    for line in &pending.lost {
                        ui.label(format!("• {line}"));
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr("Save anyway")).clicked() {
                            decided = Some(true);
                        }
                        if ui.button(tr("Cancel")).clicked() {
                            decided = Some(false);
                        }
                    });
                });
            ui.add_space(space::S);
            match decided {
                Some(true) => state.confirm(),
                Some(false) => state.pending = None,
                None => {}
            }
        }
        if let Some(problem) = &state.problem {
            ui.colored_label(palette.error, problem);
            ui.add_space(space::S);
        }
        match &state.draft {
            Err(error) => {
                ui.colored_label(palette.error, error);
                small(
                    ui,
                    tr(
                        "Hosts refuse to start with a policy that doesn't read. Fix the file, and \
                     this page reads it again.",
                    ),
                );
                if ui.button(tr("Show shield.json")).clicked()
                    && let Err(error) = crate::asset_inventory::open_folder(&state.folder)
                {
                    state.problem = Some(format!("couldn't open the folder: {error}"));
                }
            }
            Ok(draft) => {
                let draft = draft.clone();
                ui.add_enabled_ui(editing, |ui| {
                    change = policy_sections(ui, state, &draft, &mut use_profile);
                });
            }
        }
        if use_profile {
            change = Some(Change::UseProfileSettings);
        }
        if let Some(change) = change {
            state.propose(change);
        }
        ui.add_space(space::S);
        section(ui, tr_key("Signed builds"));
        let folder = state.folder.clone();
        ui.add_enabled_ui(editing, |ui| self.signed_builds(ui, &folder));
        ui.add_space(space::S);
        section(ui, tr_key("Rule bundles"));
        if let Some(project) = &mut self.project {
            bundle_view(ui, &mut project.security);
        }
        ui.add_space(space::S);
        section(ui, tr_key("Evidence and bans"));
        let Some(project) = &mut self.project else {
            return;
        };
        evidence_view(ui, &mut project.security, session.as_ref());
    }

    /// Each build profile's Sign switch (`sign` in `build-profiles.json`).
    fn signed_builds(&mut self, ui: &mut egui::Ui, folder: &Path) {
        small(
            ui,
            tr(
                "A signed build carries this computer's developer key's signature of its scripts \
             and data. A server started with --require-signed-by serves only games your key \
             signed, and players are told when a signed game's files were changed. The key \
             stays in your saves folder, never in the project.",
            ),
        );
        let profiles = match axcenity_project::BuildProfiles::read(folder) {
            Ok(profiles) => profiles,
            Err(error) => {
                let palette = theme::palette(ui.ctx());
                ui.colored_label(
                    palette.error,
                    format!(
                        "`{}` can't be read: {error}",
                        axcenity_project::BUILD_PROFILES_FILE
                    ),
                );
                return;
            }
        };
        for name in profiles.names() {
            let Some(profile) = profiles.get(&name) else {
                continue;
            };
            let mut sign = profile.sign;
            let row = ui
                .checkbox(&mut sign, format!("Sign {name} builds"))
                .tip(profile.describe());
            if row.changed()
                && let Err(error) = axcenity_project::BuildProfiles::set_sign(folder, &name, sign)
            {
                self.output
                    .error(format!("Couldn't save the build profile {name}: {error}"));
            }
        }
    }
}

/// The policy's sections; the one change asked for, if any.
fn policy_sections(
    ui: &mut egui::Ui,
    state: &mut SecurityState,
    draft: &PolicyDraft,
    use_profile: &mut bool,
) -> Option<Change> {
    let policy = draft.policy();
    let mut change = None;
    section(ui, tr_key("Profile"));
    let mut profile = policy.profile;
    let combo = egui::ComboBox::from_id_salt("shield profile")
        .selected_text(profile.name())
        .show_ui(ui, |ui| {
            for each in Profile::ALL {
                ui.selectable_value(&mut profile, each, each.name())
                    .tip(each.about());
            }
        })
        .response
        .tip(tr(
            "Where the policy starts. Your own settings below win over the profile's.",
        ));
    found(ui, &combo, "Profile");
    if profile != policy.profile {
        change = Some(Change::Profile(profile));
    }
    small(ui, policy.profile.about());
    let own = draft.own_settings();
    if !own.is_empty() {
        small(
            ui,
            format!(
                "Your own settings apply over the profile's: {}.",
                own.join(", ")
            ),
        );
        if ui
            .button(tr("Use the profile's settings"))
            .tip(tr(
                "Forget your own settings, so the profile's apply. Asks first if that's weaker.",
            ))
            .clicked()
        {
            *use_profile = true;
        }
    }

    ui.add_space(space::S);
    section(ui, tr_key("Joining"));
    let requirements = policy.requirements;
    let toggle = |ui: &mut egui::Ui, on: bool, label: &str, tip: &str| {
        let mut on = on;
        let changed = ui.checkbox(&mut on, label).tip(tip).changed();
        changed.then_some(on)
    };
    if let Some(on) = toggle(
        ui,
        requirements.secure_connections,
        tr("Refuse unsecured joins from outside the local network"),
        tr("Players from the internet must join through Steam or the secured token port."),
    ) {
        change = Some(Change::SecureConnections(on));
    }
    if let Some(on) = toggle(
        ui,
        requirements.verified_identity,
        tr("Refuse players whose identity nothing proved"),
        tr("Only players Steam or a join key proved get in: bans then hold."),
    ) {
        change = Some(Change::VerifiedIdentity(on));
    }
    if let Some(on) = toggle(
        ui,
        requirements.server_moved_characters,
        tr("Move characters on the server"),
        tr(
            "The game must set Players.CharacterAuthority to \"Server\"; a host refuses to start \
         otherwise.",
        ),
    ) {
        change = Some(Change::ServerMovedCharacters(on));
    }
    // The combo on a line of its own: a label and a combo side by side
    // don't fit a narrow column.
    let label = ui.label(tr("Players whose game content differs:"));
    found(ui, &label, "Game content");
    {
        let mut check = requirements.matching_content;
        egui::ComboBox::from_id_salt("shield content")
            .selected_text(content_words(check))
            .show_ui(ui, |ui| {
                for each in [
                    ContentCheck::Off,
                    ContentCheck::Record,
                    ContentCheck::Require,
                ] {
                    ui.selectable_value(&mut check, each, content_words(each));
                }
            })
            .response
            .tip(tr(
                "Each player's device sends a hash of the game's scripts and data. Noted, it's \
                 kept as evidence; refused, the player is told why.",
            ));
        if check != requirements.matching_content {
            change = Some(Change::MatchingContent(check));
        }
    }

    ui.add_space(space::S);
    section(ui, tr_key("Enforcement"));
    let enforcement = &policy.enforcement;
    let mut dry_run = enforcement.dry_run;
    if ui
        .checkbox(
            &mut dry_run,
            tr("Dry run: record what Shield would do, and do nothing"),
        )
        .tip(tr(
            "For trying a new ladder on real players: every action is kept as evidence only.",
        ))
        .changed()
    {
        change = Some(Change::DryRun(dry_run));
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Kick after"));
        let (_, flags) = held_number(
            ui,
            &mut state.held,
            "kick_after_flags",
            f64::from(enforcement.kick_after_flags),
            0.0..=10_000.0,
            "",
        );
        if let Some(flags) = flags {
            change = Some(Change::KickAfterFlags(flags as u32));
        }
        ui.label(tr("flags in"));
        let (_, window) = held_number(
            ui,
            &mut state.held,
            "flag_window_seconds",
            enforcement.flag_window_seconds,
            1.0..=3600.0,
            " s",
        );
        if let Some(window) = window {
            change = Some(Change::FlagWindowSeconds(window));
        }
    })
    .response
    .tip(tr("0 flags never kicks; Scripts still hear every flag."));
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Most actions a minute"));
        let (response, most) = held_number(
            ui,
            &mut state.held,
            "most_actions_per_minute",
            f64::from(enforcement.most_actions_per_minute),
            0.0..=10_000.0,
            "",
        );
        response.tip(tr(
            "For every player together: past it, Shield stops acting and says so, so a \
             broken rule can't empty a server. 0 has no cap.",
        ));
        if let Some(most) = most {
            change = Some(Change::MostActionsPerMinute(most as u32));
        }
    });
    let ladder = ui.label(tr("Steps, each taken once a window when reached:"));
    found(ui, &ladder, "Enforcement steps");
    if enforcement.steps.is_empty() {
        small(ui, tr("None: only the kick above."));
    }
    let mut remove = None;
    for (i, step) in enforcement.steps.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button(icons::X)
                .tip(tr("Remove this step"))
                .clicked()
            {
                remove = Some(i);
            }
            ui.label(shield::step_in_words(step));
        });
    }
    if let Some(i) = remove {
        let mut steps = enforcement.steps.clone();
        steps.remove(i);
        change = Some(Change::Steps(steps));
    }
    if let Some(step) = step_form(ui, &mut state.new_step) {
        let mut steps = enforcement.steps.clone();
        steps.push(step);
        change = Some(Change::Steps(steps));
    }

    ui.add_space(space::S);
    section(ui, tr_key("Network events"));
    small(
        ui,
        tr(
            "What the game's own client sends with each NetworkEvent and NetworkFunction, by its \
         full name, and how often. Kinds: any, boolean, number, string, vector3, instance, \
         table, enumitem; ? lets one be nil. Limits such as a number's range stay in \
         shield.json. An event not listed is accepted as before Shield.",
        ),
    );
    for (name, schema) in &policy.events {
        if let Some(next) = event_row(ui, state, name, schema) {
            change = Some(next);
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.new_event)
                .desired_width(ui.available_width().min(170.0))
                .hint_text("SharedStorage.Shop.Buy"),
        );
        ui.add(
            egui::TextEdit::singleline(&mut state.new_event_args)
                .desired_width(120.0)
                .hint_text("number, string?"),
        );
        let name = state.new_event.trim().to_owned();
        if ui
            .add_enabled(!name.is_empty(), add_button(ui, tr("Add event")))
            .clicked()
        {
            match shield::args_from_words(&state.new_event_args, &[]) {
                Ok(args) => {
                    change = Some(Change::Event {
                        name,
                        schema: Some(EventSchema {
                            args,
                            cooldown_seconds: None,
                        }),
                    });
                    state.new_event.clear();
                    state.new_event_args.clear();
                }
                Err(error) => state.problem = Some(error),
            }
        }
    });

    ui.add_space(space::S);
    section(ui, tr_key("Currencies"));
    small(
        ui,
        tr(
            "A Player attribute, or a Value in the Player's scoreboard folder, by name: how fast \
         it may grow a minute and the most it may be. Scripts give more with \
         ShieldService:AllowGain.",
        ),
    );
    for (name, limits) in &policy.ledger.currencies {
        if let Some(next) = currency_row(ui, &mut state.held, name, limits) {
            change = Some(next);
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.new_currency)
                .desired_width(110.0)
                .hint_text("Gold"),
        );
        ui.label(tr("a minute"));
        let mut rate = state.new_currency_limits.max_gain_per_minute.unwrap_or(0.0);
        ui.add(egui::DragValue::new(&mut rate).range(0.0..=1e12));
        state.new_currency_limits.max_gain_per_minute = (rate > 0.0).then_some(rate);
        let name = state.new_currency.trim().to_owned();
        if ui
            .add_enabled(!name.is_empty(), add_button(ui, tr("Add currency")))
            .clicked()
        {
            change = Some(Change::Currency {
                name,
                limits: Some(state.new_currency_limits),
            });
            state.new_currency.clear();
        }
    });
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(tr("Item ID attribute"));
        found(ui, &label, "Item ID attribute");
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut state.item_id)
                    .desired_width(110.0)
                    .hint_text(tr("None")),
            )
            .tip(tr(
                "The attribute that gives each item its own serial number: two items players \
                 hold with the same one are a copy.",
            ));
        let typed = state.item_id.trim();
        let typed = (!typed.is_empty()).then(|| typed.to_owned());
        if field.lost_focus() && typed != policy.ledger.item_id_attribute {
            change = Some(Change::ItemIdAttribute(typed));
        }
    });
    change
}

/// The form that adds a step to the ladder; the step, when Add is clicked.
fn step_form(ui: &mut egui::Ui, step: &mut Step) -> Option<Step> {
    let mut added = None;
    // A row each, starting with its combo, so a narrow column wraps them.
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("shield new step")
            .selected_text(step.action.name())
            .show_ui(ui, |ui| {
                for action in [
                    Penalty::Warn,
                    Penalty::Restrict,
                    Penalty::Kick,
                    Penalty::Ban,
                ] {
                    ui.selectable_value(&mut step.action, action, action.name());
                }
            });
        if step.action == Penalty::Ban {
            let mut for_good = step.days.is_none();
            ui.checkbox(&mut for_good, tr("for good"));
            if for_good {
                step.days = None;
            } else {
                let days = step.days.get_or_insert(1.0);
                ui.add(
                    egui::DragValue::new(days)
                        .range(0.1..=3650.0)
                        .suffix(" days"),
                );
            }
        } else {
            step.days = None;
        }
    });
    if step.action == Penalty::Restrict {
        ui.horizontal_wrapped(|ui| {
            let category = step.category.get_or_insert(Category::Movement);
            egui::ComboBox::from_id_salt("shield new step category")
                .selected_text(format!("{category:?}").to_lowercase())
                .show_ui(ui, |ui| {
                    ui.selectable_value(category, Category::Movement, tr("movement"));
                    ui.selectable_value(category, Category::Network, tr("network"));
                });
            ui.label(tr("for"));
            let seconds = step.seconds.get_or_insert(30.0);
            ui.add(
                egui::DragValue::new(seconds)
                    .range(1.0..=86_400.0)
                    .suffix(" s"),
            );
        });
    } else {
        step.seconds = None;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("at"));
        let mut flags = step.flags.unwrap_or(0);
        ui.add(egui::DragValue::new(&mut flags).range(0..=10_000))
            .tip(tr("Flags in the window; 0 doesn't count flags."));
        step.flags = (flags > 0).then_some(flags);
        ui.label(tr("flags, score"));
        let mut score = step.score.unwrap_or(0.0);
        ui.add(egui::DragValue::new(&mut score).range(0.0..=1_000_000.0))
            .tip(tr(
                "The risk score; 0 doesn't count it. With flags, both must be reached.",
            ));
        step.score = (score > 0.0).then_some(score);
        if ui.add(add_button(ui, tr("Add step"))).clicked() {
            added = Some(step.clone());
        }
    });
    added
}

fn event_row(
    ui: &mut egui::Ui,
    state: &mut SecurityState,
    name: &str,
    schema: &EventSchema,
) -> Option<Change> {
    let mut change = None;
    ui.horizontal_wrapped(|ui| {
        if ui
            .small_button(icons::X)
            .tip(tr("Stop checking this event"))
            .clicked()
        {
            change = Some(Change::Event {
                name: name.to_owned(),
                schema: None,
            });
        }
        ui.label(name);
        let typed = state
            .args_typed
            .entry(name.to_owned())
            .or_insert_with(|| shield::args_in_words(&schema.args));
        let field = ui
            .add(
                egui::TextEdit::singleline(typed)
                    .desired_width(120.0)
                    .hint_text(tr("no arguments")),
            )
            .tip(tr("Its arguments in order; more than these are refused."));
        if field.lost_focus() {
            match shield::args_from_words(typed, &schema.args) {
                Ok(args) if args != schema.args => {
                    change = Some(Change::Event {
                        name: name.to_owned(),
                        schema: Some(EventSchema {
                            args,
                            ..schema.clone()
                        }),
                    });
                    state.args_typed.remove(name);
                }
                Ok(_) => {}
                Err(error) => state.problem = Some(format!("{name}: {error}")),
            }
        }
        let mut limited = schema.cooldown_seconds.is_some();
        let toggled = ui
            .checkbox(&mut limited, tr("every"))
            .tip(tr("At most once this often, on average."))
            .changed();
        let saved = schema.cooldown_seconds.unwrap_or(1.0);
        let seconds = ui
            .add_enabled_ui(limited, |ui| {
                held_number(
                    ui,
                    &mut state.held,
                    &format!("events.{name}"),
                    saved,
                    0.01..=3600.0,
                    " s",
                )
                .1
            })
            .inner;
        let cooldown = if toggled {
            Some(limited.then_some(saved))
        } else {
            seconds.map(Some)
        };
        if let Some(cooldown_seconds) = cooldown {
            change = Some(Change::Event {
                name: name.to_owned(),
                schema: Some(EventSchema {
                    cooldown_seconds,
                    ..schema.clone()
                }),
            });
        }
    });
    change
}

fn currency_row(
    ui: &mut egui::Ui,
    held: &mut std::collections::BTreeMap<String, f64>,
    name: &str,
    limits: &CurrencyLimits,
) -> Option<Change> {
    let mut change = None;
    ui.horizontal_wrapped(|ui| {
        if ui
            .small_button(icons::X)
            .tip(tr("Stop checking this currency"))
            .clicked()
        {
            change = Some(Change::Currency {
                name: name.to_owned(),
                limits: None,
            });
        }
        ui.label(name);
        let mut edited = *limits;
        let mut done = false;
        for (label, value, key) in [
            ("a minute", &mut edited.max_gain_per_minute, "rate"),
            ("at most", &mut edited.max, "max"),
        ] {
            let mut on = value.is_some();
            let toggled = ui.checkbox(&mut on, label).changed();
            let saved = value.unwrap_or(1000.0);
            let typed = ui
                .add_enabled_ui(on, |ui| {
                    held_number(
                        ui,
                        held,
                        &format!("ledger.{name}.{key}"),
                        saved,
                        0.0..=1e12,
                        "",
                    )
                    .1
                })
                .inner;
            let number = typed.unwrap_or(saved);
            *value = on.then_some(number);
            done |= toggled || typed.is_some();
        }
        if done && edited != *limits {
            change = Some(Change::Currency {
                name: name.to_owned(),
                limits: Some(edited),
            });
        }
    });
    change
}

/// What `bundle` would change over `policy`, and whether a server would
/// take it or why not.
fn bundle_words(bundle: &RuleBundle, policy: &Policy) -> (Vec<String>, Result<(), String>) {
    (
        bundle.changes(policy),
        bundle
            .apply(policy)
            .map(|_| ())
            .map_err(|error| error.to_string()),
    )
}

/// Checking a signed rule bundle against this game's policy (Phase 10).
fn bundle_view(ui: &mut egui::Ui, state: &mut SecurityState) {
    let palette = theme::palette(ui.ctx());
    small(
        ui,
        tr(
            "A server can run under a signed rule bundle over this policy \
         (--shield-rules with --shield-rules-key). It may only tighten it: turn rules on, \
         flag sooner, refuse known-bad builds, revoke developer keys and bring bans.",
        ),
    );
    ui.label(tr("Public key (minisign)"));
    ui.add(
        // Wrapped, so a key fits a narrow column.
        egui::TextEdit::multiline(&mut state.bundle_key)
            .desired_rows(2)
            .hint_text("RW…")
            .desired_width(ui.available_width()),
    );
    let check = ui
        .add(file_button(ui, icons::SEAL_CHECK, tr("Check rule bundle…")))
        .tip(tr(
            "Reads a .shield-rules.json and its .minisig beside it. Nothing here is changed.",
        ));
    if check.clicked()
        && let Some(path) = rfd::FileDialog::new()
            .set_title("Check a Shield rule bundle")
            .add_filter("Shield rule bundle", &["json"])
            .pick_file()
    {
        state.check_bundle(path);
    }
    let policy = state.draft.as_ref().ok().map(PolicyDraft::policy);
    let Some((path, read)) = &state.bundle else {
        return;
    };
    small(ui, path.display().to_string());
    match (read, policy) {
        (Err(error), _) => {
            ui.colored_label(palette.error, error);
        }
        (Ok(_), None) => small(
            ui,
            tr("Fix shield.json first, to see what it would change."),
        ),
        (Ok(bundle), Some(policy)) => {
            ui.label(format!(
                "{} version {}, signed by this key.",
                bundle.name, bundle.version
            ));
            let (changes, verdict) = bundle_words(bundle, policy);
            if changes.is_empty() {
                small(ui, tr("It changes nothing here."));
            }
            for change in changes {
                ui.label(format!("• It {change}"));
            }
            match verdict {
                Ok(()) => {
                    ui.colored_label(palette.success, tr("A server would take it."));
                }
                Err(why) => {
                    ui.colored_label(
                        palette.error,
                        format!("A server would refuse to start: {why}"),
                    );
                }
            }
        }
    }
}

/// The session's evidence and bans during Play, and an evidence file.
fn evidence_view(ui: &mut egui::Ui, state: &mut SecurityState, session: Option<&SessionEvidence>) {
    let palette = theme::palette(ui.ctx());
    match session {
        Some(session) => {
            small(
                ui,
                format!(
                    "This Play session: {} event(s) recorded, the newest {} below.",
                    session.recorded,
                    session.events.len()
                ),
            );
            event_list(ui, "play evidence", &session.events);
            if session.bans.is_empty() {
                small(ui, tr("No bans in this session."));
            }
            for ban in &session.bans {
                ui.label(egui::RichText::new(ban).color(palette.warning));
            }
        }
        None => small(
            ui,
            tr(
                "During Play, this lists what Shield recorded about the clients. A server keeps \
             each session's evidence as a shield-*.jsonl file in its saves folder's \
             shield-evidence.",
            ),
        ),
    }
    let open = ui
        .add(file_button(
            ui,
            icons::FOLDER_OPEN,
            tr("Open evidence file…"),
        ))
        .tip(tr(
            "Read a session's shield-*.jsonl, or a server's .shield-export.json, newest events \
         last. Nothing in it is changed.",
        ));
    if open.clicked()
        && let Some(path) = rfd::FileDialog::new()
            .set_title("Open a Shield evidence file or export")
            .add_filter("Shield evidence or export", &["jsonl", "json"])
            .pick_file()
    {
        state.open_evidence_file(path);
    }
    if let Some((path, read)) = &state.evidence_file {
        small(ui, path.display().to_string());
        match read {
            Ok(Opened::Export {
                about,
                events,
                bans,
            }) => {
                for line in about {
                    small(ui, line.clone());
                }
                event_list(ui, "export evidence", events);
                if bans.is_empty() {
                    small(ui, tr("No bans in it."));
                }
                for ban in bans {
                    ui.label(egui::RichText::new(ban).color(palette.warning));
                }
            }
            Ok(Opened::Evidence(read)) => {
                small(
                    ui,
                    format!(
                        "{} event(s) in the file{}, the newest {} below.{}",
                        read.events_in_file,
                        if read.other_lines > 0 {
                            format!(" and {} other line(s)", read.other_lines)
                        } else {
                            String::new()
                        },
                        read.events.len(),
                        if read.cut_short {
                            " Only the start of a very large file was read."
                        } else {
                            ""
                        }
                    ),
                );
                event_list(ui, "file evidence", &read.events);
            }
            Err(error) => {
                ui.colored_label(palette.error, error);
            }
        }
    }
}

fn event_list(ui: &mut egui::Ui, id: &str, events: &[SecurityEvent]) {
    if events.is_empty() {
        small(ui, tr("Nothing recorded."));
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(220.0)
        .show(ui, |ui| {
            for event in events.iter().rev() {
                let player = if event.player.name.is_empty() {
                    "the server".to_owned()
                } else {
                    event.player.name.clone()
                };
                ui.label(format!(
                    "{:>7.1} s  {player}  {}  {:?}",
                    event.at.game_seconds, event.rule.name, event.outcome
                ))
                .tip(format!(
                    "{} ({:?} severity, {:?} confidence)",
                    event.reason, event.severity, event.confidence
                ));
            }
        });
}

/// The outlined button that adds a row (a step, an event, a currency), as
/// the page's other actions are drawn, so it reads as one.
fn add_button(ui: &egui::Ui, label: &str) -> egui::Button<'static> {
    let palette = theme::palette(ui.ctx());
    widgets::button(widgets::Role::Secondary, Some(icons::PLUS), label, &palette)
}

/// The outlined button that opens a file to read (a rule bundle, evidence).
fn file_button(ui: &egui::Ui, icon: &str, label: &str) -> egui::Button<'static> {
    let palette = theme::palette(ui.ctx());
    widgets::button(widgets::Role::Secondary, Some(icon), label, &palette)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("axcenity-security-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn saved(folder: &Path) -> shield::Policy {
        shield::Policy::load(folder).unwrap()
    }

    #[test]
    fn a_stronger_change_is_saved_at_once() {
        let folder = project("stronger");
        let mut state = SecurityState::load(&folder);
        state.propose(Change::Profile(Profile::Strict));
        assert!(state.pending.is_none());
        assert_eq!(saved(&folder).profile, Profile::Strict);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_weaker_change_waits_for_save_anyway_and_says_what_it_turns_off() {
        let folder = project("weaker");
        let mut state = SecurityState::load(&folder);
        state.propose(Change::Profile(Profile::Strict));
        state.propose(Change::Profile(Profile::Basic));
        let pending = state.pending.as_ref().expect("held");
        assert!(
            pending
                .lost
                .iter()
                .any(|line| line.contains("refusing players whose identity")),
            "{:?}",
            pending.lost
        );
        assert_eq!(
            saved(&folder).profile,
            Profile::Strict,
            "nothing written yet"
        );
        // Cancel keeps Strict; Save anyway writes Basic.
        state.pending = None;
        assert_eq!(saved(&folder).profile, Profile::Strict);
        state.propose(Change::Profile(Profile::Basic));
        state.confirm();
        assert_eq!(saved(&folder).profile, Profile::Basic);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_refused_change_says_why_and_writes_nothing() {
        let folder = project("refused");
        let mut state = SecurityState::load(&folder);
        state.propose(Change::Currency {
            name: "Gold".to_owned(),
            limits: Some(CurrencyLimits::default()),
        });
        assert!(
            state.problem.as_deref().is_some_and(|p| p.contains("Gold")),
            "{:?}",
            state.problem
        );
        assert!(!folder.join(POLICY_FILE).exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_damaged_file_is_shown_and_never_overwritten() {
        let folder = project("damaged");
        std::fs::write(folder.join(POLICY_FILE), "{ \"format_version\": 1, ").unwrap();
        let mut state = SecurityState::load(&folder);
        assert!(
            state
                .draft
                .as_ref()
                .is_err_and(|error| error.contains("line"))
        );
        state.propose(Change::Profile(Profile::Strict));
        assert!(state.problem.is_some());
        assert_eq!(
            std::fs::read_to_string(folder.join(POLICY_FILE)).unwrap(),
            "{ \"format_version\": 1, "
        );
        // Fixed on disk, it's read again.
        std::fs::write(
            folder.join(POLICY_FILE),
            r#"{ "format_version": 1, "profile": "Enhanced" }"#,
        )
        .unwrap();
        state.modified = None;
        state.refresh();
        assert_eq!(
            state.draft.as_ref().unwrap().policy().profile,
            Profile::Enhanced
        );
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A rule bundle in `folder` signed by `keys`: its path.
    fn signed_bundle(folder: &Path, json: &str, keys: &minisign::KeyPair) -> PathBuf {
        let path = folder.join("castle.shield-rules.json");
        std::fs::write(&path, json).unwrap();
        let signature = minisign::sign(
            Some(&keys.pk),
            &keys.sk,
            std::io::Cursor::new(json.as_bytes()),
            None,
            None,
        )
        .unwrap();
        std::fs::write(
            folder.join("castle.shield-rules.json.minisig"),
            signature.to_string(),
        )
        .unwrap();
        path
    }

    #[test]
    fn a_rule_bundle_is_checked_with_its_key_and_says_what_a_server_would_do() {
        let folder = project("bundle");
        std::fs::write(
            folder.join(POLICY_FILE),
            r#"{ "format_version": 1, "rules": { "game.dash": { "enabled": false, "flag_every_seconds": 5 } } }"#,
        )
        .unwrap();
        let mut state = SecurityState::load(&folder);
        let keys = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        let tighter = signed_bundle(
            &folder,
            r#"{ "format_version": 1, "name": "Castle rules", "version": 2,
                "rules": { "game.dash": { "enabled": true, "flag_every_seconds": 2 } } }"#,
            &keys,
        );
        // Without the key, it says so and checks nothing.
        state.check_bundle(tighter.clone());
        let (_, read) = state.bundle.as_ref().unwrap();
        assert!(read.as_ref().is_err_and(|e| e.contains("key")), "{read:?}");

        state.bundle_key = keys.pk.to_base64();
        state.check_bundle(tighter);
        let policy = state.draft.as_ref().unwrap().policy().clone();
        let (_, read) = state.bundle.as_ref().unwrap();
        let (changes, verdict) = bundle_words(read.as_ref().unwrap(), &policy);
        assert!(
            changes.iter().any(|c| c.contains("turns game.dash on")),
            "{changes:?}"
        );
        assert!(verdict.is_ok(), "{verdict:?}");

        // One that loosens: a server would refuse it, and says why.
        let looser = signed_bundle(
            &folder,
            r#"{ "format_version": 1, "name": "Castle rules", "version": 3,
                "rules": { "game.dash": { "flag_every_seconds": 60 } } }"#,
            &keys,
        );
        state.check_bundle(looser.clone());
        let (_, read) = state.bundle.as_ref().unwrap();
        let (_, verdict) = bundle_words(read.as_ref().unwrap(), &policy);
        assert!(
            verdict
                .as_ref()
                .is_err_and(|e| e.contains("may only tighten")),
            "{verdict:?}"
        );
        // Another key's signature doesn't hold.
        state.bundle_key = minisign::KeyPair::generate_unencrypted_keypair()
            .unwrap()
            .pk
            .to_base64();
        state.check_bundle(looser);
        let (_, read) = state.bundle.as_ref().unwrap();
        assert!(
            read.as_ref().is_err_and(|e| e.contains("signature")),
            "{read:?}"
        );
        // Nothing of the game's own changed.
        assert!(!saved(&folder).rules["game.dash"].enabled);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_export_opens_like_an_evidence_file_with_its_bans() {
        let folder = project("export");
        let mut bans = shield::BanList::default();
        bans.add(shield::NewBan {
            target: shield::BanTarget::Player {
                user_id: 76_561_001,
                name: "Mallory".to_owned(),
                identity: shield::Identity::Steam,
            },
            reason: "speed hacking".to_owned(),
            decided_by: "console".to_owned(),
            at: shield::Moment::default(),
            days: None,
            session: "theirs".to_owned(),
            evidence: Vec::new(),
        })
        .unwrap();
        let export = shield::ShieldExport::new(
            shield::ExportAbout {
                engine: "0.3.0".to_owned(),
                source: "Castle (server 0123-4567)".to_owned(),
                game: "Castle".to_owned(),
                profile: Profile::Strict,
                revision: 2,
                content: None,
                signature: None,
                written_unix_ms: 0,
            },
            Vec::new(),
            bans.all().to_vec(),
            false,
        );
        let path = folder.join("castle.shield-export.json");
        std::fs::write(&path, export.to_json()).unwrap();
        let mut state = SecurityState::load(&folder);
        state.open_evidence_file(path.clone());
        let (_, opened) = state.evidence_file.as_ref().unwrap();
        let Ok(Opened::Export { about, bans, .. }) = opened else {
            panic!("{opened:?}");
        };
        assert!(
            about
                .iter()
                .any(|line| line.contains("Castle (server 0123-4567)"))
        );
        assert!(bans[0].contains("speed hacking"), "{bans:?}");
        // Edited: refused, with why.
        std::fs::write(&path, export.to_json().replace("speed hacking", "nothing")).unwrap();
        state.open_evidence_file(path);
        let (_, opened) = state.evidence_file.as_ref().unwrap();
        assert!(
            opened.as_ref().is_err_and(|e| e.contains("edited")),
            "{opened:?}"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }
}
