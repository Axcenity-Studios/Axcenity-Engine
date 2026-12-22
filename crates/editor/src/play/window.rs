//! Where Play shows the game: in the editor's Scene View, as it always has,
//! in an OS window of its own, windowed, fullscreen or windowed
//! fullscreen (`docs/architecture/play-mode.md`, Play in a window), or in
//! a VR headset (the same doc, Play in a VR headset).
//!
//! The game in its own window is still the editor's Play: the same session
//! on a copy of the world, drawn by the same viewport, so Stop, Properties,
//! the Explorer, breakpoints and the Console keep working. Only where the
//! picture goes, and which window's keys and mouse the game hears, change.

use axcenity_locale::tr;
use std::time::Instant;

use eframe::egui;

use crate::theme::icons;

/// Where Play shows the game. The ribbon's Play menu picks it, and the
/// editor remembers the last pick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlayWindow {
    /// In the Scene View, beside the editor's panels.
    #[default]
    Viewport,
    /// An OS window with a title bar, which can be moved, resized and put
    /// on another monitor.
    Windowed,
    /// The OS's fullscreen: the whole monitor the editor is on, over the
    /// taskbar or menu bar (on macOS, in a Space of its own).
    Fullscreen,
    /// A window with no title bar, as big as the screen's work area: the
    /// taskbar or Dock stays, and switching to the editor is instant.
    WindowedFullscreen,
    /// A VR headset, through the system's OpenXR runtime: the game is
    /// around its wearer, and the Scene View shows what they see.
    Headset,
}

impl PlayWindow {
    pub const ALL: [PlayWindow; 5] = [
        PlayWindow::Viewport,
        PlayWindow::Windowed,
        PlayWindow::Fullscreen,
        PlayWindow::WindowedFullscreen,
        PlayWindow::Headset,
    ];

    /// What the Play menu calls it.
    pub fn label(self) -> &'static str {
        match self {
            PlayWindow::Viewport => tr("Scene View"),
            PlayWindow::Windowed => tr("Window"),
            PlayWindow::Fullscreen => tr("Fullscreen"),
            PlayWindow::WindowedFullscreen => tr("Windowed fullscreen"),
            PlayWindow::Headset => tr("VR Headset"),
        }
    }

    /// Short enough for a ribbon button's caption.
    pub fn short_label(self) -> &'static str {
        match self {
            PlayWindow::WindowedFullscreen => "Windowed FS",
            other => other.label(),
        }
    }

    /// What picking it does, for its tooltip.
    pub fn hint(self) -> &'static str {
        match self {
            PlayWindow::Viewport => "Play in the Scene View, beside the editor's panels.",
            PlayWindow::Windowed => {
                "Play in a window of its own, with a title bar, which you can move, resize \
                 and put on another monitor. Closing it stops the game."
            }
            PlayWindow::Fullscreen => {
                "Play fullscreen on the monitor the editor is on, over the taskbar (on macOS, \
                 in a Space of its own). Shift+F5 stops the game."
            }
            PlayWindow::WindowedFullscreen => {
                "Play in a borderless window that fills the screen, with the taskbar or Dock \
                 still there, so switching to the editor is instant. Shift+F5 stops the game."
            }
            PlayWindow::Headset => {
                "Play in the VR headset connected to this computer (SteamVR, WiVRn, the \
                 Quest's Link or another OpenXR runtime). You are the game's character: \
                 the Scene View shows what you see, and Stop, Properties, the Explorer and \
                 breakpoints work as in any Play."
            }
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            PlayWindow::Viewport => icons::CUBE,
            PlayWindow::Windowed => icons::APP_WINDOW,
            PlayWindow::Fullscreen => icons::CORNERS_OUT,
            PlayWindow::WindowedFullscreen => icons::FRAME_CORNERS,
            PlayWindow::Headset => icons::VIRTUAL_REALITY,
        }
    }

    /// How the editor's settings save it.
    pub fn to_text(self) -> &'static str {
        match self {
            PlayWindow::Viewport => "viewport",
            PlayWindow::Windowed => "window",
            PlayWindow::Fullscreen => "fullscreen",
            PlayWindow::WindowedFullscreen => "windowed fullscreen",
            PlayWindow::Headset => "vr headset",
        }
    }

    /// Reads [`to_text`](Self::to_text); anything else is the Viewport.
    pub fn from_text(text: &str) -> PlayWindow {
        PlayWindow::ALL
            .into_iter()
            .find(|mode| mode.to_text() == text)
            .unwrap_or_default()
    }

    /// Whether the game gets an OS window of its own.
    pub fn own_window(self) -> bool {
        !matches!(self, PlayWindow::Viewport | PlayWindow::Headset)
    }

    /// Whether this computer's system can show the game there: headsets
    /// are played on Windows and Linux for now.
    pub fn offered(self) -> bool {
        self != PlayWindow::Headset || cfg!(any(target_os = "linux", target_os = "windows"))
    }
}

/// How big a game window opens, in points, when nothing says otherwise:
/// 1280 × 720 on a monitor at 100 %.
pub const WINDOW_SIZE: egui::Vec2 = egui::vec2(1280.0, 720.0);

/// How long the game window says how to stop the game, in seconds.
pub const HINT_SECONDS: f32 = 4.0;

/// The game's own window while Play shows it there.
#[derive(Clone, Debug)]
pub struct GameWindow {
    pub mode: PlayWindow,
    /// When it first showed, for the hint at its top.
    pub shown_at: Option<Instant>,
    /// Bring it to the front on the next frame (it just opened, or the
    /// Scene View's Show Game Window was pressed).
    pub focus: bool,
}

impl GameWindow {
    pub fn new(mode: PlayWindow) -> Self {
        Self {
            mode,
            shown_at: None,
            focus: true,
        }
    }

    /// Its egui viewport. Each mode has its own, so changing the mode
    /// during Play opens a fresh window rather than restyling the old one
    /// (a title bar can't come back on every platform).
    pub fn viewport_id(&self) -> egui::ViewportId {
        egui::ViewportId::from_hash_of(("game window", self.mode.to_text()))
    }

    /// How much of the hint shows: 1 at first, fading to 0 over its last
    /// second.
    pub fn hint_strength(&self, now: Instant) -> f32 {
        let Some(shown) = self.shown_at else {
            return 1.0;
        };
        let seconds = (now - shown).as_secs_f32();
        (HINT_SECONDS - seconds).clamp(0.0, 1.0)
    }
}

/// The window the game opens as, for `mode`. `editor` is the editor's
/// window on the screen, in points, if the OS said where it is: the game
/// opens on the same monitor, centred over it when windowed.
pub fn builder(mode: PlayWindow, title: &str, editor: Option<egui::Rect>) -> egui::ViewportBuilder {
    let builder = egui::ViewportBuilder::default()
        .with_title(title)
        .with_app_id("axcenity-game")
        .with_min_inner_size([320.0, 180.0])
        .with_active(true);
    match mode {
        // Play doesn't open a window in the viewport or for a headset;
        // this is only so the function is total.
        PlayWindow::Viewport | PlayWindow::Windowed | PlayWindow::Headset => {
            let builder = builder.with_inner_size(WINDOW_SIZE);
            match editor {
                Some(editor) => {
                    let size = WINDOW_SIZE.min(editor.size());
                    builder
                        .with_inner_size(size)
                        .with_position(editor.center() - size / 2.0)
                }
                None => builder,
            }
        }
        // Opened on the editor's monitor first: fullscreen and maximized
        // windows fill the monitor they start on.
        PlayWindow::Fullscreen => on_monitor_of(builder, editor).with_fullscreen(true),
        PlayWindow::WindowedFullscreen => on_monitor_of(builder, editor)
            .with_decorations(false)
            .with_maximized(true),
    }
}

fn on_monitor_of(
    builder: egui::ViewportBuilder,
    editor: Option<egui::Rect>,
) -> egui::ViewportBuilder {
    match editor {
        Some(editor) => builder
            .with_position(editor.min + egui::vec2(40.0, 40.0))
            .with_inner_size(WINDOW_SIZE.min(editor.size())),
        None => builder.with_inner_size(WINDOW_SIZE),
    }
}

/// The game window's keyboard from its last frame. The game hears the
/// window it shows in, so the next game frame reads these instead of the
/// editor window's (egui gives each OS window its own input).
#[derive(Clone, Debug, Default)]
pub struct WindowKeys {
    pub events: Vec<egui::Event>,
    pub modifiers: egui::Modifiers,
    /// The game window has the keyboard focus.
    pub focused: bool,
    /// An egui widget in it has the keyboard (none does today, but a text
    /// box drawn over the game would).
    pub widget_has_keyboard: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_play_window_is_saved_and_read_back_and_unknown_text_is_the_viewport() {
        for mode in PlayWindow::ALL {
            assert_eq!(PlayWindow::from_text(mode.to_text()), mode);
        }
        assert_eq!(PlayWindow::from_text(""), PlayWindow::Viewport);
        assert_eq!(PlayWindow::from_text("exclusive"), PlayWindow::Viewport);
        // The Scene View and a VR headset are no window of the game's own.
        assert!(!PlayWindow::Viewport.own_window());
        assert!(!PlayWindow::Headset.own_window());
        let windows = [
            PlayWindow::Windowed,
            PlayWindow::Fullscreen,
            PlayWindow::WindowedFullscreen,
        ];
        assert!(windows.iter().all(|mode| mode.own_window()));
        assert_eq!(PlayWindow::ALL.len(), windows.len() + 2);
        // Headsets are played on Windows and Linux; the rest everywhere.
        assert_eq!(
            PlayWindow::Headset.offered(),
            cfg!(any(target_os = "linux", target_os = "windows"))
        );
        assert!(windows.iter().all(|mode| mode.offered()));
        assert!(PlayWindow::Viewport.offered());
    }

    #[test]
    fn each_mode_opens_the_window_it_says() {
        let editor = Some(egui::Rect::from_min_size(
            egui::pos2(1920.0, 0.0),
            egui::vec2(1600.0, 900.0),
        ));
        let windowed = builder(PlayWindow::Windowed, "Game", editor);
        assert_eq!(windowed.inner_size, Some(WINDOW_SIZE));
        // Centred over the editor, so on its monitor.
        assert_eq!(windowed.position, Some(egui::pos2(2080.0, 90.0)));
        assert_eq!(windowed.fullscreen, None);
        assert_eq!(windowed.decorations, None);
        assert_eq!(windowed.title.as_deref(), Some("Game"));

        let fullscreen = builder(PlayWindow::Fullscreen, "Game", editor);
        assert_eq!(fullscreen.fullscreen, Some(true));
        assert_eq!(fullscreen.position, Some(egui::pos2(1960.0, 40.0)));

        let borderless = builder(PlayWindow::WindowedFullscreen, "Game", editor);
        assert_eq!(borderless.fullscreen, None);
        assert_eq!(borderless.decorations, Some(false));
        assert_eq!(borderless.maximized, Some(true));

        // A small editor window makes a game window no bigger than it.
        let small = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 600.0),
        ));
        let windowed = builder(PlayWindow::Windowed, "Game", small);
        assert_eq!(windowed.inner_size, Some(egui::vec2(800.0, 600.0)));
        assert_eq!(windowed.position, Some(egui::Pos2::ZERO));
        // The OS places it when it didn't say where the editor is.
        assert_eq!(builder(PlayWindow::Windowed, "Game", None).position, None);
    }

    #[test]
    fn each_mode_has_its_own_window_and_the_hint_fades() {
        let ids: std::collections::BTreeSet<_> = PlayWindow::ALL
            .into_iter()
            .map(|mode| format!("{:?}", GameWindow::new(mode).viewport_id()))
            .collect();
        assert_eq!(ids.len(), PlayWindow::ALL.len());

        let mut window = GameWindow::new(PlayWindow::Windowed);
        let now = Instant::now();
        assert_eq!(window.hint_strength(now), 1.0);
        window.shown_at = Some(now);
        assert_eq!(window.hint_strength(now), 1.0);
        let later = now + std::time::Duration::from_secs_f32(HINT_SECONDS - 0.5);
        assert!((window.hint_strength(later) - 0.5).abs() < 0.01);
        let gone = now + std::time::Duration::from_secs_f32(HINT_SECONDS + 1.0);
        assert_eq!(window.hint_strength(gone), 0.0);
    }
}
