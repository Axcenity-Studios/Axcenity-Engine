//! Settings > This project > Multiplayer and Steam (player-hosted SH5): the
//! relay a built game's hosts get join codes from, and the game's Steam App
//! ID and how it hosts there, and the hosts its server Scripts may send HTTP
//! requests to (RP-05), kept in the manifest (`multiplayer`, `steam`).
//! Settings > External tools > Steamworks SDK: the developer's own SDK
//! folder, which Build Game copies Valve's library from.

use super::*;
use axcenity_locale::{tr, tr_key};

use axcenity_project::{Multiplayer, SteamApp};

/// The section's fields as typed, before they're saved.
pub(crate) struct MultiplayerDraft {
    relay: String,
    /// `multiplayer.http_allow`, one host a line.
    http_allow: String,
    /// Why the allowlist typed can't be saved.
    http_problem: Option<String>,
    app_id: String,
    also_direct: bool,
    /// Why the App ID typed can't be saved.
    app_id_problem: Option<String>,
}

impl MultiplayerDraft {
    pub(crate) fn new(multiplayer: &Multiplayer, steam: Option<&SteamApp>) -> MultiplayerDraft {
        MultiplayerDraft {
            relay: multiplayer.relay.clone().unwrap_or_default(),
            http_allow: multiplayer.http_allow.join("\n"),
            http_problem: None,
            app_id: steam
                .map(|steam| steam.app_id.to_string())
                .unwrap_or_default(),
            also_direct: steam.is_some_and(|steam| steam.also_direct),
            app_id_problem: None,
        }
    }

    /// The multiplayer settings the fields say, or why the allowlist can't
    /// be saved.
    fn multiplayer(&self) -> Result<Multiplayer, String> {
        let relay = self.relay.trim();
        let http_allow: Vec<String> = self
            .http_allow
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect();
        axcenity_fetch::Rules::parse(&http_allow)?;
        Ok(Multiplayer {
            relay: (!relay.is_empty()).then(|| relay.to_owned()),
            http_allow,
        })
    }

    /// The Steam settings the fields say: `Ok(None)` without an App ID.
    fn steam(&self) -> Result<Option<SteamApp>, String> {
        let text = self.app_id.trim();
        if text.is_empty() {
            return Ok(None);
        }
        match text.parse::<u32>() {
            Ok(app_id) if app_id > 0 => Ok(Some(SteamApp {
                app_id,
                also_direct: self.also_direct,
            })),
            _ => Err(format!(
                "\"{text}\" isn't a Steam App ID: a whole number from Steamworks, such as 480."
            )),
        }
    }
}

impl EditorApp {
    pub(super) fn multiplayer_settings(&mut self, ui: &mut egui::Ui) {
        let editing = !self.playing();
        let Some(project) = &mut self.project else {
            return;
        };
        let folder = project.folder.clone();
        let draft = &mut project.multiplayer;
        let palette = theme::palette(ui.ctx());
        let about = ui.label(
            egui::RichText::new(tr(
                "Games are hosted on a player's computer. Players join by address, link or \
                 relay code; on Steam, through Steam, with lobbies and invites.",
            ))
            .size(type_scale::SMALL)
            .color(palette.text_secondary),
        );
        found(ui, &about, "Multiplayer and Steam");
        ui.add_space(space::S);
        let mut save_relay = false;
        let mut save_steam = false;
        ui.add_enabled_ui(editing, |ui| {
            egui::Grid::new("multiplayer settings")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label(tr("Relay"));
                    let relay = ui
                        .add(
                            egui::TextEdit::singleline(&mut draft.relay)
                                .desired_width(180.0)
                                .hint_text(tr("None")),
                        )
                        .tip(tr(
                            "An axcenity-relay (\"address:port\") the game's hosts get a join \
                             code from, so players behind routers can join. Axcenity runs no \
                             public one; --relay still overrides it.",
                        ));
                    save_relay = relay.lost_focus();
                    ui.end_row();
                    ui.label(tr("HTTP allowlist"));
                    let allow = ui
                        .add(
                            egui::TextEdit::multiline(&mut draft.http_allow)
                                .desired_width(220.0)
                                .desired_rows(2)
                                .hint_text(tr("None: no HTTP requests")),
                        )
                        .tip(tr(
                            "The hosts the game's server Scripts may send HTTP requests to \
                             (HttpService:Request), one a line: api.example.com, \
                             *.example.com for its subdomains, :8443 for another port, \
                             http:// in front to allow plain HTTP. A name never reaches a \
                             private address; for a server on your own network, list its IP \
                             address.",
                        ));
                    save_relay |= allow.lost_focus();
                    ui.end_row();
                    ui.label(tr("Steam App ID"));
                    let app_id = ui
                        .add(
                            egui::TextEdit::singleline(&mut draft.app_id)
                                .desired_width(100.0)
                                .hint_text(tr("Not on Steam")),
                        )
                        .tip(tr(
                            "The game's App ID from Steamworks (480 is Valve's test game, \
                             Spacewar). With it the game hosts and joins through Steam when \
                             Steam runs. An App ID isn't a secret; nothing else from Steam \
                             goes in the project.",
                        ));
                    save_steam = app_id.lost_focus();
                    ui.end_row();
                    ui.label("");
                    let on_steam = !draft.app_id.trim().is_empty();
                    save_steam |= ui
                        .add_enabled(
                            on_steam,
                            egui::Checkbox::new(&mut draft.also_direct, tr("Also host by address")),
                        )
                        .tip(tr(
                            "A game hosted under Steam also opens its UDP port, for a LAN party \
                             or players without Steam. Off, it listens on Steam only: no port \
                             to forward and no firewall prompt.",
                        ))
                        .changed();
                    ui.end_row();
                });
        });
        if let Some(problem) = &draft.app_id_problem {
            ui.colored_label(palette.error, problem);
        }
        if let Some(problem) = &draft.http_problem {
            ui.colored_label(palette.error, problem);
        }
        let mut saved = Vec::new();
        if save_relay {
            match draft.multiplayer() {
                Ok(multiplayer) => {
                    draft.http_problem = None;
                    saved.push(axcenity_project::set_multiplayer(&folder, &multiplayer));
                }
                Err(problem) => draft.http_problem = Some(problem),
            }
        }
        if save_steam {
            match draft.steam() {
                Ok(steam) => {
                    draft.app_id_problem = None;
                    saved.push(axcenity_project::set_steam(&folder, steam.as_ref()));
                }
                Err(problem) => draft.app_id_problem = Some(problem),
            }
        }
        for result in saved {
            if let Err(error) = result {
                self.output.error(format!(
                    "Couldn't save the project's multiplayer settings: {error}"
                ));
            }
        }
    }

    /// Settings > External tools > Steamworks SDK.
    pub(super) fn steam_sdk_section(&mut self, ui: &mut egui::Ui) {
        section(ui, tr_key("Steamworks SDK"));
        let row = ui
            .horizontal(|ui| {
                ui.label(theme::with_icon(icons::GAME_CONTROLLER, tr("Folder")));
                // Browse… first from the right, so the box takes what's
                // left whatever length the button's word has.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr("Browse…")).clicked()
                        && let Some(folder) = rfd::FileDialog::new()
                            .set_title("Where is your Steamworks SDK?")
                            .pick_folder()
                    {
                        self.steam_sdk = folder.to_string_lossy().into_owned();
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.steam_sdk)
                            .desired_width(ui.available_width().max(120.0))
                            .hint_text(tr("Not set")),
                    );
                });
            })
            .response
            .tip(tr(
                "The Steamworks SDK you downloaded from partner.steamgames.com (its folder, or \
                 its sdk folder). Build Game copies Valve's Steam library from it into games \
                 that have a Steam App ID.",
            ));
        found(ui, &row, "Steamworks SDK");
        ui.add_space(space::S);
        let palette = theme::palette(ui.ctx());
        let sdk = self.steam_sdk.trim();
        if !sdk.is_empty() {
            let places = [std::path::PathBuf::from(sdk)];
            let platforms = [
                ("Windows", axcenity_steam::Platform::Windows),
                ("macOS", axcenity_steam::Platform::MacOS),
                ("Linux", axcenity_steam::Platform::Linux),
            ];
            let has: Vec<&str> = platforms
                .iter()
                .filter(|(_, platform)| {
                    axcenity_steam::find_library_for(&places, *platform).is_some()
                })
                .map(|(name, _)| *name)
                .collect();
            if has.is_empty() {
                ui.colored_label(
                    palette.warning,
                    tr("No Steam library there: pick the SDK's folder (it has sdk/redistributable_bin)."),
                );
            } else {
                ui.label(
                    egui::RichText::new(format!("Has the Steam library for {}.", has.join(", ")))
                        .color(palette.text_weak),
                );
            }
        }
        ui.label(
            egui::RichText::new(tr(
                "Yours, for every project, and never copied into one: Valve's files stay with \
                 you. Playing a project on Steam in the editor's player uses \
                 AXCENITY_STEAM_SDK instead.",
            ))
            .color(palette.text_weak),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_id_typed_is_a_whole_number_or_nothing() {
        let mut draft = MultiplayerDraft::new(&Multiplayer::default(), None);
        assert_eq!(draft.steam(), Ok(None));
        draft.app_id = " 480 ".to_owned();
        draft.also_direct = true;
        assert_eq!(
            draft.steam(),
            Ok(Some(SteamApp {
                app_id: 480,
                also_direct: true
            }))
        );
        for wrong in ["Spacewar", "-1", "0", "4.8"] {
            draft.app_id = wrong.to_owned();
            assert!(draft.steam().unwrap_err().contains("isn't a Steam App ID"));
        }
        let kept = MultiplayerDraft::new(
            &Multiplayer {
                relay: Some("relay.example:47810".to_owned()),
                http_allow: vec!["api.example.com".to_owned()],
            },
            Some(&SteamApp {
                app_id: 480,
                also_direct: false,
            }),
        );
        assert_eq!(kept.relay, "relay.example:47810");
        assert_eq!(kept.app_id, "480");
        // The allowlist is kept when the relay is saved, one host a line.
        let mut kept = kept;
        kept.http_allow = "api.example.com\n\n  *.hooks.example.org  \n".to_owned();
        assert_eq!(
            kept.multiplayer().unwrap().http_allow,
            ["api.example.com", "*.hooks.example.org"]
        );
        kept.http_allow = "example.com/path".to_owned();
        assert!(kept.multiplayer().unwrap_err().contains("not a path"));
    }
}
