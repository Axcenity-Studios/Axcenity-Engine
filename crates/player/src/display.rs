//! The game window's display mode (`UserGameSettings.DisplayMode`):
//! windowed, fullscreen or a borderless window filling the screen. It's the
//! player's choice for this computer, kept in `display.json` in the game's
//! player data folder beside `graphics.json`.

use axcenity_platform::fs;
use std::path::Path;

use axcenity_script::DisplayMode;
use winit::window::{Fullscreen, Window};

/// The settings file's name in the game's player data folder.
pub const FILE_NAME: &str = "display.json";

/// The mode saved in `folder`, or Windowed when there's none.
pub fn load(folder: Option<&Path>) -> DisplayMode {
    folder
        .and_then(|folder| fs::read_to_string(folder.join(FILE_NAME)).ok())
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|json| {
            json.get("mode")
                .and_then(serde_json::Value::as_str)
                .and_then(DisplayMode::from_name)
        })
        .unwrap_or_default()
}

/// Keeps `mode` in `folder` for the next start (a failure is only logged).
pub fn save(folder: Option<&Path>, mode: DisplayMode) {
    let Some(folder) = folder else {
        return;
    };
    let text = serde_json::json!({ "mode": mode.name() }).to_string();
    if let Err(err) =
        fs::create_dir_all(folder).and_then(|()| fs::write(folder.join(FILE_NAME), text))
    {
        log::warn!("couldn't save the display mode: {err}");
    }
}

/// Shows `window` in `mode`. Fullscreen takes the display's own mode (its
/// size, at its fastest refresh), and where the system won't (Wayland, or a
/// monitor that lists no modes) a borderless window over the whole screen.
pub fn apply(window: &Window, mode: DisplayMode) {
    match mode {
        // Only leave fullscreen when in it: a browser throws if a page that
        // isn't fullscreen asks to leave it.
        DisplayMode::Windowed => {
            if window.fullscreen().is_some() {
                window.set_fullscreen(None);
            }
        }
        DisplayMode::Borderless => window.set_fullscreen(Some(Fullscreen::Borderless(None))),
        DisplayMode::Fullscreen => {
            let video_mode = window.current_monitor().and_then(|monitor| {
                let size = monitor.size();
                monitor
                    .video_modes()
                    .filter(|video| video.size() == size)
                    .max_by_key(|video| (video.bit_depth(), video.refresh_rate_millihertz()))
            });
            match video_mode {
                Some(video) => window.set_fullscreen(Some(Fullscreen::Exclusive(video))),
                None => window.set_fullscreen(Some(Fullscreen::Borderless(None))),
            }
            // Wayland ignores exclusive fullscreen.
            if window.fullscreen().is_none() {
                window.set_fullscreen(Some(Fullscreen::Borderless(None)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_display_mode_is_kept_for_the_next_start() {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-display-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(load(Some(&folder)), DisplayMode::Windowed, "none saved");
        save(Some(&folder), DisplayMode::Borderless);
        assert_eq!(load(Some(&folder)), DisplayMode::Borderless);
        fs::write(folder.join(FILE_NAME), "{\"mode\": \"Huge\"}").unwrap();
        assert_eq!(
            load(Some(&folder)),
            DisplayMode::Windowed,
            "an unknown mode"
        );
        assert_eq!(load(None), DisplayMode::Windowed);
        fs::remove_dir_all(&folder).unwrap();
    }
}
