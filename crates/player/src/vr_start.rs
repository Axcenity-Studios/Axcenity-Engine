//! How a game goes about a VR headset as it starts (VR play, VR8): the
//! project's VR setting (`Manifest::vr`) unless `--vr` or `--no-vr` says
//! otherwise for this run. The headset itself is `vr-play`'s; the waiting
//! is `window.rs`'s (`Starting`).

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use axcenity_project::VrSupport;

/// What the start does about a headset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VrStart {
    /// Plays in the window; no headset is looked for.
    Window,
    /// A game whose VR is Optional: plays in the headset if one answers
    /// within [`OPTIONAL_WAIT`], else in the window.
    IfThere,
    /// A game whose VR is Required: waits for a headset, asking again
    /// every [`ASK_AGAIN`] while there is none, its window saying so.
    Waits,
    /// `--vr`: plays in the headset, or stops with why it couldn't.
    Must,
}

/// How long a game whose VR is Optional waits for a headset to answer
/// before it plays in the window. A runtime with a headset on answers in
/// well under a second; one still starting up, or waiting for its headset
/// to connect, mustn't hold up somebody who plays on a monitor.
pub(crate) const OPTIONAL_WAIT: Duration = Duration::from_secs(4);

/// How long a game whose VR is Required rests between asks for a headset.
pub(crate) const ASK_AGAIN: Duration = Duration::from_secs(3);

/// What this run does about a headset. `vr` and `no_vr` are the command
/// line's; `game` is the project's setting; `measured` is a run that
/// measures or shows something else than the game being played
/// (`--bench`, `--replay`), which stays in the window unless `--vr` asks;
/// `headsets_here` is whether this system has headsets to play in.
pub(crate) fn vr_start(
    vr: bool,
    no_vr: bool,
    game: VrSupport,
    measured: bool,
    headsets_here: bool,
) -> VrStart {
    if no_vr {
        return VrStart::Window;
    }
    if vr {
        return VrStart::Must;
    }
    if measured || !headsets_here {
        return VrStart::Window;
    }
    match game {
        VrSupport::Off => VrStart::Window,
        VrSupport::Optional => VrStart::IfThere,
        VrSupport::Required => VrStart::Waits,
    }
}

/// The window's title while a headset is waited for. `why` is why the
/// last ask found none.
pub(crate) fn waiting_title(game: &str, why: Option<&str>) -> String {
    match why {
        None => format!("{game} - looking for the VR headset"),
        Some(_) => format!(
            "{game} - waiting for a VR headset: start its link (SteamVR, WiVRn, Link) and put it on"
        ),
    }
}

/// Who gets the window once a headset has been asked for: the headset,
/// when it answers before the game stops waiting, or the window's own
/// renderer after. Both ask at their moment, on their own threads, and
/// only the first is told yes, so the window never gets two renderers.
#[derive(Clone, Default)]
pub(crate) struct Claim(Arc<AtomicU8>);

const ASKING: u8 = 0;
const HEADSET: u8 = 1;
const WINDOW: u8 = 2;

impl Claim {
    /// The headset has answered: true if the game still waits for it.
    pub(crate) fn headset_takes(&self) -> bool {
        self.take(HEADSET)
    }

    /// The game has waited long enough: true if the headset hasn't
    /// answered, so the game plays in the window.
    pub(crate) fn window_takes(&self) -> bool {
        self.take(WINDOW)
    }

    fn take(&self, by: u8) -> bool {
        self.0
            .compare_exchange(ASKING, by, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_projects_setting_decides_unless_the_command_line_says() {
        let by = |game| vr_start(false, false, game, false, true);
        assert_eq!(by(VrSupport::Off), VrStart::Window);
        assert_eq!(by(VrSupport::Optional), VrStart::IfThere);
        assert_eq!(by(VrSupport::Required), VrStart::Waits);
        for game in VrSupport::ALL {
            // --vr plays any game in the headset, and says why it can't.
            assert_eq!(vr_start(true, false, game, false, true), VrStart::Must);
            // --no-vr keeps any game on the monitor, a Required one too.
            assert_eq!(vr_start(false, true, game, false, true), VrStart::Window);
        }
    }

    #[test]
    fn benchmarks_replays_and_systems_without_headsets_stay_in_the_window() {
        for game in VrSupport::ALL {
            assert_eq!(vr_start(false, false, game, true, true), VrStart::Window);
            assert_eq!(vr_start(false, false, game, false, false), VrStart::Window);
        }
        // Asked for by name, a headset is still tried (and the system
        // says it has none).
        assert_eq!(
            vr_start(true, false, VrSupport::Off, true, false),
            VrStart::Must
        );
    }

    #[test]
    fn whoever_claims_the_window_first_has_it() {
        let claim = Claim::default();
        let other = claim.clone();
        assert!(claim.headset_takes());
        assert!(!other.window_takes());
        assert!(!claim.headset_takes(), "asked once");

        let claim = Claim::default();
        assert!(claim.window_takes());
        assert!(!claim.clone().headset_takes());
    }

    #[test]
    fn the_title_says_what_is_waited_for() {
        assert_eq!(
            waiting_title("Cave", None),
            "Cave - looking for the VR headset"
        );
        let waiting = waiting_title("Cave", Some("no OpenXR runtime"));
        assert!(waiting.starts_with("Cave - waiting for a VR headset"));
        assert!(waiting.contains("SteamVR"));
    }
}
