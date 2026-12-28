//! Captions: the words of what a player hears, shown at the bottom of the
//! screen. A playing Sound with a `Caption` is heard where its sound
//! carries (a spatial one within its `RollOffMaxDistance`, any other
//! anywhere), and a line a face says with `PlayLipSync` and a Sound shows
//! the line's own text, so nobody types it twice. `CaptionKind` says
//! whether the words are speech (shown while `UiSettings::captions` is on,
//! as it starts) or a sound effect (shown only with `caption_sounds` on
//! too).
//!
//! What's heard is found each frame ([`heard`]); [`Captions`] keeps what's
//! shown steady: at most [`MOST_SHOWN`], the nearest first, each up long
//! enough to read even if its sound stops sooner. Hosts draw
//! [`Captions::lines`] (the `ui` crate's `caption_items`).

use crate::{ClassName, InstanceId, UiSettings, Value, Vector3, World};

use super::spatial::emitter_position;

/// The most captions shown at once.
pub const MOST_SHOWN: usize = 2;
/// Characters a second a caption is read at: each stays up at least its
/// length over this, within [`SHORTEST`] and [`LONGEST`] seconds.
pub const READ_RATE: f64 = 15.0;
pub const SHORTEST: f64 = 1.5;
pub const LONGEST: f64 = 8.0;

/// A caption heard this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    /// The Sound it comes from.
    pub sound: InstanceId,
    pub text: String,
    /// Units from the listener (0 for a sound that isn't spatial).
    pub distance: f32,
}

fn is_speech(sound: &crate::Instance) -> bool {
    !matches!(
        sound.property("CaptionKind"),
        Some(Value::EnumItem(item)) if item.item == "SoundEffect"
    )
}

/// How far from `listener` the playing Sound `id` is, if it can be heard
/// there at all.
fn reach(world: &World, id: InstanceId, listener: Vector3) -> Option<f32> {
    let sound = world.get(id).filter(|s| s.class() == ClassName::Sound)?;
    let number = |name, default: f64| {
        sound
            .property(name)
            .and_then(Value::as_number)
            .unwrap_or(default)
    };
    let flag = |name| sound.property(name).and_then(Value::as_bool) == Some(true);
    if !flag("Playing") || number("Volume", 1.0) <= 0.0 {
        return None;
    }
    if !flag("Spatial") {
        return Some(0.0);
    }
    let at = emitter_position(world, id);
    let distance =
        ((at.x - listener.x).powi(2) + (at.y - listener.y).powi(2) + (at.z - listener.z).powi(2))
            .sqrt();
    (distance <= number("RollOffMaxDistance", 150.0) as f32).then_some(distance)
}

/// The captions `listener` (where sounds are heard from, in units) hears
/// in `world`, as `settings` let them show, nearest first. `line_text`
/// gives a `*.lipsync.json` line's text.
pub fn heard(
    world: &World,
    listener: Vector3,
    settings: &UiSettings,
    line_text: impl Fn(&str) -> Option<String>,
) -> Vec<Heard> {
    let mut heard = Vec::new();
    if !settings.captions {
        return heard;
    }
    for id in world.all_of(ClassName::Sound) {
        let Some(sound) = world.get(id) else {
            continue;
        };
        let text = sound
            .property("Caption")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim();
        if text.is_empty() || !(is_speech(sound) || settings.caption_sounds) {
            continue;
        }
        if let Some(distance) = reach(world, id, listener) {
            heard.push(Heard {
                sound: id,
                text: text.to_owned(),
                distance,
            });
        }
    }
    // Lines said with a Sound: the line's own words, unless the Sound has
    // a Caption of its own.
    for face in world.all_of(ClassName::FaceControls) {
        let Some(play) = world.face(face).and_then(|f| f.lip_sync.as_ref()) else {
            continue;
        };
        let Some(sound) = play.sound.filter(|_| play.target_weight > 0.0) else {
            continue;
        };
        if heard.iter().any(|h| h.sound == sound) {
            continue;
        }
        let Some(text) = line_text(&play.path).filter(|t| !t.trim().is_empty()) else {
            continue;
        };
        if let Some(distance) = reach(world, sound, listener) {
            heard.push(Heard {
                sound,
                text: text.trim().to_owned(),
                distance,
            });
        }
    }
    heard.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    // The same words from two Sounds (a chime and the voice after it, two
    // speakers along a platform) show once, the nearest.
    let mut seen = std::collections::HashSet::new();
    heard.retain(|h| seen.insert(h.text.clone()));
    heard
}

/// Seconds `text` stays up at least.
pub fn reading_time(text: &str) -> f64 {
    (text.chars().count() as f64 / READ_RATE).clamp(SHORTEST, LONGEST)
}

/// A caption on screen.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    sound: InstanceId,
    text: String,
    distance: f32,
    /// When it came up, and when it may go.
    since: f64,
    until: f64,
}

/// The captions shown, kept steady from frame to frame.
#[derive(Clone, Debug, Default)]
pub struct Captions {
    shown: Vec<Shown>,
}

impl Captions {
    /// Brings what's shown up to date at `now` (seconds of any steady
    /// clock) from what's `heard` this frame (nearest first, as [`heard`]
    /// gives it). A caption stays while it's heard and for its reading
    /// time; a Sound whose words change shows the new ones from then. A
    /// newly heard one waits for a free place.
    pub fn update(&mut self, heard: &[Heard], now: f64) {
        for shown in &mut self.shown {
            if let Some(h) = heard.iter().find(|h| h.sound == shown.sound) {
                if h.text != shown.text {
                    shown.text = h.text.clone();
                    shown.since = now;
                }
                shown.distance = h.distance;
                shown.until = shown
                    .until
                    .max(now)
                    .max(shown.since + reading_time(&h.text));
            }
        }
        self.shown.retain(|s| now < s.until);
        for h in heard {
            if self.shown.len() >= MOST_SHOWN {
                break;
            }
            if self.shown.iter().any(|s| s.sound == h.sound) {
                continue;
            }
            self.shown.push(Shown {
                sound: h.sound,
                text: h.text.clone(),
                distance: h.distance,
                since: now,
                until: now + reading_time(&h.text),
            });
        }
        self.shown.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    }

    /// The words shown, the nearest first.
    pub fn lines(&self) -> Vec<String> {
        self.shown.iter().map(|s| s.text.clone()).collect()
    }

    /// Shows nothing until something is heard again.
    pub fn clear(&mut self) {
        self.shown.clear();
    }
}

#[cfg(test)]
#[path = "captions_tests.rs"]
mod tests;
