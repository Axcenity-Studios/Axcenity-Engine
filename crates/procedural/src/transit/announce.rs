//! What a line's trains say on the way round, and when: each train's
//! announcements are worked out once for its round from the line's
//! [`LineTimetable`], so they come at the same moment on every device
//! with nothing sent between them, and always agree with where the train
//! is and what the arrival boards say.
//!
//! On a turn-back line a train says which line it is and where it's
//! going once its doors open at the first stop; shortly after leaving
//! each stop, the next one ("The next stop is Mill Street."); as it
//! slows for a stop, its name, which side the doors open and the lines
//! to change to there; and before its doors close, to stand clear. At
//! the end of the line it says so. Every announcement has its words,
//! which are what's shown on screen as well as what's read aloud, and a
//! made-up chime of the engine's own ([`chime_wav`]).

use super::route::Route;
use super::timetable::LineTimetable;
use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, World};
use std::fmt::Write as _;

/// Seconds after leaving a stop it says the next one.
pub const NEXT_AFTER: f64 = 6.0;
/// Seconds before coming to a stop it says the stop's name.
pub const ARRIVING_BEFORE: f64 = 15.0;
/// Seconds before its doors close it says to stand clear.
pub const CLOSING_BEFORE: f64 = 5.0;
/// Seconds after its doors open at a line's first stop it says where
/// it's going.
pub const WELCOME_AFTER: f64 = 3.0;
/// Seconds left free for an announcement to be heard before the next.
const SPOKEN: f64 = 5.0;

/// What an announcement is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// Which line this is and where it goes, at its first stop.
    Welcome,
    /// The next stop, just after leaving one.
    Next,
    /// The stop it's coming to, which doors open, where to change.
    Arriving,
    /// Stand clear, the doors are closing.
    Closing,
}

/// The two chimes, both made up for the engine: three notes going up
/// before an announcement, and three short beeps as doors close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chime {
    Attention,
    Doors,
}

/// One thing a train says.
#[derive(Clone, Debug, PartialEq)]
pub struct Announcement {
    /// Seconds into the train's round.
    pub at: f64,
    pub said: Said,
    /// The stop it's about: its leg, and its place in the leg's stops.
    pub leg: usize,
    pub stop: usize,
    pub chime: Chime,
    /// The words, shown and read aloud.
    pub text: String,
}

/// What the line's announcements say, with `{line}`, `{stop}` and `{to}`
/// put in.
#[derive(Clone, Debug, PartialEq)]
pub struct Wording {
    pub welcome: String,
    pub welcome_loop: String,
    pub next: String,
    pub next_end: String,
    pub arriving: String,
    pub end: String,
    pub closing: String,
    /// Whether arriving says which side the doors open (a bus's are
    /// always at the kerb).
    pub say_doors: bool,
}

impl Default for Wording {
    fn default() -> Self {
        Wording {
            welcome: "This is a {line} train to {to}.".to_owned(),
            welcome_loop: "This is a {line} train.".to_owned(),
            next: "The next stop is {stop}.".to_owned(),
            next_end: "The next stop is {stop}, where this train ends.".to_owned(),
            arriving: "{stop}.".to_owned(),
            end: "This train ends here. Please take everything with you.".to_owned(),
            closing: "Please stand clear, the doors are closing.".to_owned(),
            say_doors: true,
        }
    }
}

impl Wording {
    /// A bus's: short, as a bus says them.
    pub fn bus() -> Wording {
        Wording {
            welcome: "This is the {line} to {to}.".to_owned(),
            welcome_loop: "This is the {line}.".to_owned(),
            next: "Next stop: {stop}.".to_owned(),
            next_end: "Next stop: {stop}, the last stop.".to_owned(),
            arriving: "{stop}.".to_owned(),
            end: "This bus ends here. Please take everything with you.".to_owned(),
            closing: "Doors closing.".to_owned(),
            say_doors: false,
        }
    }
}

/// The line's stops as its announcements name them, by their place in
/// the line's stops: each one's name, and the other lines calling there.
pub struct Stops<'a> {
    pub names: &'a [String],
    pub changes: &'a [Vec<String>],
}

impl Stops<'_> {
    fn name(&self, stop: usize) -> &str {
        self.names.get(stop).map_or("", String::as_str)
    }
}

/// One call at a stop, in round order.
struct Call {
    leg: usize,
    stop: usize,
    /// Its place in the line's stops.
    line_stop: usize,
    arrive: f64,
    leave: f64,
    left: bool,
    right: bool,
    /// A turn-back leg's first stop (the train turned back there or
    /// starts there) and last.
    start: bool,
    end: bool,
}

fn fill(template: &str, line: &str, stop: &str, to: &str) -> String {
    template
        .replace("{line}", line)
        .replace("{stop}", stop)
        .replace("{to}", to)
}

/// "the Teal Line", "the Teal and Plum Lines" style lists: names as given.
fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => format!("the {one}"),
        [rest @ .., last] => format!("the {} and {last}", rest.join(", ")),
    }
}

fn doors(left: bool, right: bool) -> &'static str {
    match (left, right) {
        (true, true) => " Doors open on both sides.",
        (true, false) => " Doors open on the left.",
        (false, true) => " Doors open on the right.",
        (false, false) => "",
    }
}

/// Everything a train of the line says once round its route, in the
/// order it says them (seconds into its round, each in `0..period`).
pub fn round(
    route: &Route,
    table: &LineTimetable,
    line: &str,
    stops: &Stops,
    wording: &Wording,
) -> Vec<Announcement> {
    let calls: Vec<Call> = table
        .stop_times()
        .filter_map(|(leg, stop, arrive, leave)| {
            let leg_stops = &route.legs.get(leg)?.stops;
            let at = leg_stops.get(stop)?;
            Some(Call {
                leg,
                stop,
                line_stop: at.stop,
                arrive,
                leave,
                left: at.left_doors,
                right: at.right_doors,
                start: !route.looped && stop == 0,
                end: !route.looped && stop + 1 == leg_stops.len(),
            })
        })
        .collect();
    let period = table.period;
    let to_of = |leg: usize| {
        route.legs[leg]
            .stops
            .last()
            .map_or("", |s| stops.name(s.stop))
            .to_owned()
    };
    let mut said = Vec::new();
    let mut say = |at: f64, what: Said, call: &Call, chime: Chime, text: String| {
        said.push(Announcement {
            at: at.rem_euclid(period),
            said: what,
            leg: call.leg,
            stop: call.stop,
            chime,
            text,
        });
    };
    for (k, call) in calls.iter().enumerate() {
        let name = stops.name(call.line_stop);
        // The call before and after this one round the route.
        let before = &calls[(k + calls.len() - 1) % calls.len()];
        let after = &calls[(k + 1) % calls.len()];
        let after_arrive = if k + 1 == calls.len() {
            after.arrive + period
        } else {
            after.arrive
        };
        let before_leave = if k == 0 {
            before.leave - period
        } else {
            before.leave
        };
        if call.start {
            let to = to_of(call.leg);
            let text = fill(&wording.welcome, line, name, &to);
            say(
                call.arrive + WELCOME_AFTER,
                Said::Welcome,
                call,
                Chime::Attention,
                text,
            );
        } else {
            // Its name as it slows; on a short hop, no sooner than half
            // way there (the rider walk, 2026-12-30: a second after the
            // doors closed it said "Station 2. ... This train ends here."
            // with the train still at Station 1's platform).
            let at = (call.arrive - ARRIVING_BEFORE)
                .max((before_leave + call.arrive) / 2.0)
                .max(before_leave + 1.0);
            let mut text = fill(&wording.arriving, line, name, "");
            if wording.say_doors {
                text.push_str(doors(call.left, call.right));
            }
            let changes = stops.changes.get(call.line_stop).map(Vec::as_slice);
            if let Some(changes) = changes.filter(|c| !c.is_empty()) {
                let _ = write!(text, " Change here for {}.", listed(changes));
            }
            if call.end {
                text.push(' ');
                text.push_str(&fill(&wording.end, line, name, ""));
            }
            say(at, Said::Arriving, call, Chime::Attention, text);
            if route.looped && k == 0 {
                let text = fill(&wording.welcome_loop, line, name, "");
                say(
                    call.arrive + WELCOME_AFTER,
                    Said::Welcome,
                    call,
                    Chime::Attention,
                    text,
                );
            }
        }
        if call.end {
            // It waits here as the next leg's first stop.
            continue;
        }
        let closing = (call.leave - CLOSING_BEFORE).max(call.arrive);
        say(
            closing,
            Said::Closing,
            call,
            Chime::Doors,
            wording.closing.clone(),
        );
        // The next stop, if there's time to say it before its name.
        let next = call.leave + NEXT_AFTER;
        let arriving = after_arrive - ARRIVING_BEFORE;
        if next + SPOKEN <= arriving {
            let next_name = stops.name(after.line_stop);
            let template = if after.end {
                &wording.next_end
            } else {
                &wording.next
            };
            let text = fill(template, line, next_name, "");
            say(next, Said::Next, after, Chime::Attention, text);
        }
    }
    said.sort_by(|a, b| a.at.total_cmp(&b.at));
    said
}

/// What train `train` says between two moments of the shared clock:
/// those whose time comes after `from` and by `to`. A step backwards or
/// of half a round or more (a game loading, the clock set) says nothing.
pub fn due<'a>(
    said: &'a [Announcement],
    table: &LineTimetable,
    train: usize,
    from: f64,
    to: f64,
) -> impl Iterator<Item = &'a Announcement> + 'a {
    let jumped = to <= from || to - from >= table.period / 2.0;
    let (a, b) = (table.phase(train, from), table.phase(train, to));
    said.iter().filter(move |s| {
        !jumped
            && if a <= b {
                s.at > a && s.at <= b
            } else {
                s.at > a || s.at <= b
            }
    })
}

/// Seconds before a train comes to a platform its speaker says so (as
/// its board turns to "Arriving").
pub const PLATFORM_BEFORE: f64 = 30.0;

/// What a platform's speaker says as a train comes: the line and where
/// it goes, as the board shows it ("Loop via ..." for a loop).
pub fn platform_words(line: &str, destination: &str) -> String {
    // A board row for the trains across the way reads "Station 2, other
    // platform"; said, that came out as "a train to Station 2, other
    // platform is arriving" (the rider walk, 2026-12-30).
    let (destination, across) = match destination.strip_suffix(", other platform") {
        Some(to) => (to, "On the other platform, a"),
        None => (destination, "A"),
    };
    match destination.strip_prefix("Loop via ") {
        Some(via) => format!("{across} {line} train, going round via {via}, is arriving."),
        None => format!("{across} {line} train to {destination} is arriving."),
    }
}

/// Every announcement the lines in `world` make, each once, sorted: the
/// lines Make voice lines reads aloud.
pub fn all_words(world: &World) -> Vec<String> {
    let mut words = super::signs::all_words(world);
    words.extend(super::buses::all_words(world));
    words.sort();
    words.dedup();
    words
}

/// Where the voice line saying `words` is kept in a project, once made:
/// a few of its words and a hash of them all, so the same words always
/// find the same file.
pub fn voice_file(words: &str) -> String {
    // FNV-1a: the same on every device and every run.
    let mut hash: u32 = 0x811c_9dc5;
    for byte in words.trim().bytes() {
        hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
    }
    let slug: Vec<String> = words
        .split_whitespace()
        .take(4)
        .map(|w| {
            w.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect();
    format!("{VOICE_FOLDER}/{}-{hash:08x}.wav", slug.join("-"))
}

/// The project folder a line's voice lines are made in.
pub const VOICE_FOLDER: &str = "assets/voice/transit";

/// Seconds from an announcement's chime to its voice.
pub const VOICE_AFTER: f64 = 1.6;

/// Where each chime is kept in a game's assets.
pub fn chime_file(chime: Chime) -> &'static str {
    match chime {
        Chime::Attention => ":runtime/transit-chime-attention.wav",
        Chime::Doors => ":runtime/transit-chime-doors.wav",
    }
}

/// Keeps both chimes in `assets`, for Sounds to play.
pub fn keep_chimes(assets: &Assets) {
    for chime in [Chime::Attention, Chime::Doors] {
        assets.insert_file(chime_file(chime), chime_wav(chime));
    }
}

/// Units in `metres`.
const fn u(metres: f64) -> f64 {
    metres / 0.35
}

/// A speaker on `part`: a Sound heard clearly within 8 m and fading out
/// by `heard` metres (45 for a platform, so its announcements carry along
/// it but not to the next station).
pub(crate) fn speaker(
    world: &mut World,
    part: InstanceId,
    name: &str,
    heard: f64,
) -> Option<InstanceId> {
    let sound = world.create(ClassName::Sound).ok()?;
    let _ = world.set_name(sound, name);
    for (key, value) in [
        ("Volume", Value::Number(0.7)),
        ("Spatial", Value::Bool(true)),
        ("RollOffMinDistance", Value::Number(u(8.0))),
        ("RollOffMaxDistance", Value::Number(u(heard.max(9.0)))),
    ] {
        let _ = world.set_property(sound, key, value);
    }
    world.set_parent(sound, Some(part)).ok()?;
    Some(sound)
}

/// Plays `chime` on `speaker` for an announcement saying `words`, which
/// show as its caption while it's heard. One still playing goes on with
/// the new words: the chime isn't started twice over itself.
pub(crate) fn speak(world: &mut World, speaker: InstanceId, chime: Chime, words: &str) {
    let _ = world.set_property(speaker, "Caption", Value::String(words.to_owned()));
    let _ = world.set_property(
        speaker,
        "SoundId",
        Value::String(chime_file(chime).to_owned()),
    );
    let _ = world.set_property(speaker, "Playing", Value::Bool(true));
}

/// A pair of speakers on one part: the chime, its words as the caption,
/// and 1.6 s later the voice line reading them, when the project has one
/// (`voice_file`). Without one an announcement is its chime and caption.
pub(crate) struct Announcer {
    chime: Option<InstanceId>,
    voice: Option<InstanceId>,
    /// A voice line to start when the chime has rung: when, its file and
    /// its words.
    pending: Option<(f64, String, String)>,
    /// The last thing it said.
    pub said: Option<String>,
}

impl Announcer {
    /// Speakers called `names` (the chime's, the voice's) on `part`, heard
    /// to `heard` metres.
    pub(crate) fn new(
        world: &mut World,
        part: InstanceId,
        names: (&str, &str),
        heard: f64,
    ) -> Announcer {
        Announcer {
            chime: speaker(world, part, names.0, heard),
            voice: speaker(world, part, names.1, heard),
            pending: None,
            said: None,
        }
    }

    /// Rings `chime` with `words` as its caption, and reads them after it
    /// when their voice line is made.
    pub(crate) fn say(
        &mut self,
        world: &mut World,
        assets: &Assets,
        chime: Chime,
        words: &str,
        now: f64,
    ) {
        let Some(speaker) = self.chime else {
            return;
        };
        speak(world, speaker, chime, words);
        let file = voice_file(words);
        self.pending = assets
            .read_file(&file)
            .is_ok()
            .then(|| (now + VOICE_AFTER, file, words.to_owned()));
        self.said = Some(words.to_owned());
    }

    /// Starts a voice line whose chime has rung by `now`.
    pub(crate) fn follow(&mut self, world: &mut World, now: f64) {
        if let Some((_, file, words)) = self.pending.take_if(|(at, ..)| *at <= now)
            && let Some(voice) = self.voice
        {
            let _ = world.set_property(voice, "SoundId", Value::String(file));
            let _ = world.set_property(voice, "Caption", Value::String(words));
            let _ = world.set_property(voice, "Playing", Value::Bool(true));
        }
    }
}

/// Samples a second of the chimes.
pub const CHIME_RATE: u32 = 22_050;

/// A chime's sound: 16-bit mono WAV bytes, made here so nothing is
/// borrowed from a real railway.
pub fn chime_wav(chime: Chime) -> Vec<u8> {
    let samples = chime_samples(chime);
    let mut bytes = Vec::with_capacity(44 + samples.len() * 2);
    let data = (samples.len() * 2) as u32;
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
    bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
    bytes.extend_from_slice(&CHIME_RATE.to_le_bytes());
    bytes.extend_from_slice(&(CHIME_RATE * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        bytes.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32_000.0) as i16).to_le_bytes());
    }
    bytes
}

/// The chime as samples from -1 to 1: soft bell notes (a sine with a
/// little of its octave, a quick rise and a long fall).
pub fn chime_samples(chime: Chime) -> Vec<f32> {
    // (start seconds, hertz, seconds it rings)
    let notes: &[(f32, f32, f32)] = match chime {
        // E5, G sharp 5, B5: up a major chord.
        Chime::Attention => &[(0.0, 659.25, 1.0), (0.28, 830.61, 1.0), (0.56, 987.77, 1.3)],
        // A5 three times, short.
        Chime::Doors => &[(0.0, 880.0, 0.18), (0.25, 880.0, 0.18), (0.5, 880.0, 0.18)],
    };
    let length = notes
        .iter()
        .map(|&(start, _, ring)| start + ring)
        .fold(0.0, f32::max);
    let count = (length * CHIME_RATE as f32) as usize;
    let mut out = vec![0.0f32; count];
    let tau = std::f32::consts::TAU;
    for &(start, hz, ring) in notes {
        let first = (start * CHIME_RATE as f32) as usize;
        for (i, sample) in out.iter_mut().enumerate().skip(first) {
            let t = (i - first) as f32 / CHIME_RATE as f32;
            if t > ring {
                break;
            }
            let rise = (t / 0.008).min(1.0);
            let fall = (-t * 4.5 / ring).exp() * (1.0 - t / ring).max(0.0).sqrt();
            let tone = (tau * hz * t).sin() + 0.25 * (tau * 2.0 * hz * t).sin();
            *sample += 0.3 * rise * fall * tone;
        }
    }
    out
}

#[cfg(test)]
#[path = "announce_tests.rs"]
mod tests;
