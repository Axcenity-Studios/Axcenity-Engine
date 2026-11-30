//! Steam for a game whose project names a Steam App ID (player-hosted SH2,
//! ADR-0054). Loaded at run time from the developer's own copy of Valve's
//! library: without it, or without Steam running, the game plays as usual.

use std::rc::Rc;

use axcenity_project::SteamApp;
use axcenity_steam::{Settings, StartError, Steam};
use axcenity_ui::LogLevel;

use crate::logs;

/// How starting Steam went.
pub enum Start {
    /// The project names no App ID, or Steam isn't there (the log says why).
    Off,
    On(Rc<Steam>),
    /// Steam is starting the game itself: this copy quits.
    Quit,
}

/// Starts Steam for `app`. `built` is a game shipped with the player (Steam
/// starts it): one started some other way asks Steam to start it instead.
pub fn start(app: Option<&SteamApp>, built: bool) -> Start {
    let Some(app) = app else {
        return Start::Off;
    };
    let settings = Settings {
        app_id: app.app_id,
        places: axcenity_steam::default_places(),
        through_steam: built,
    };
    match Steam::start(&settings) {
        Ok(steam) => {
            logs::line(LogLevel::Info, None, &steam.describe());
            Start::On(Rc::new(steam))
        }
        Err(StartError::Restarting) => {
            logs::line(
                LogLevel::Info,
                None,
                "Steam is starting the game; this copy quits.",
            );
            Start::Quit
        }
        Err(err) => {
            logs::line(
                LogLevel::Warning,
                None,
                &format!("warning: playing without Steam: {err}"),
            );
            Start::Off
        }
    }
}
