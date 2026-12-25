//! A hand test of the voice add-on on a computer that has it installed:
//! clicks Settings ▸ Voices, then in Character Studio gives a new
//! character each voice in turn and has it say the line three ways
//! (Speak, Speak again, New take), timing each and saving a picture.
//! Runs only with `AXCENITY_VOICES_TEST_DIR` set to an installed
//! `Voices` folder:
//!
//! `AXCENITY_VOICES_TEST_DIR=<Voices> AXCENITY_SNAPSHOTS=<folder> TOUR_ONLY=voices cargo test -p axcenity-editor --bin axcenity-editor guide_steps -- --ignored`
//!
//! It writes `voices-timings.txt` and each line's sound to `<folder>`.

use super::*;
use Mark::*;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

/// The voices tried, in order: the model's name in the picker, then the
/// preset to pick after it (None keeps the one the model starts on).
const VOICES: &[(&str, &str, Option<&str>)] = &[
    ("described", "Qwen3, a voice you describe", None),
    ("preset-ryan", "Qwen3 preset speakers", None),
    ("preset-aiden", "Qwen3 preset speakers", Some("Aiden")),
    ("zonos-savannah", "ZONOS3 preset voices", None),
    ("zonos-wyatt", "ZONOS3 preset voices", Some("Wyatt")),
];

/// How long one line may take before the test gives up on it.
const LIMIT: Duration = Duration::from_secs(600);

pub(super) fn voices(flow: &FlowFn) {
    let Some(layout) = std::env::var_os("AXCENITY_VOICES_TEST_DIR") else {
        return;
    };
    let layout = axcenity_voice::Layout::new(PathBuf::from(layout));
    let scratch = std::env::temp_dir().join(format!("axcenity-voices-{}", std::process::id()));
    std::fs::create_dir_all(scratch.join("Character Studio")).unwrap();
    let cwd = std::env::current_dir().unwrap();
    std::env::set_current_dir(&scratch).unwrap();
    let setup = move |app: &mut EditorApp| {
        app.set_characters_folder(Some(PathBuf::from("Character Studio")));
        app.set_voices(Some(layout.clone()));
    };
    let slow = Box::new(|_: &mut EditorApp| std::thread::sleep(Duration::from_millis(200)));
    let sidebar = Rect::from_min_max(pos2(0.0, 60.0), pos2(260.0, 900.0));
    flow("voices", "hand", None, &setup, slow, &|f| {
        // Settings ▸ Voices, as a person opens it.
        if !f.click("Settings") {
            f.app.settings.open = true;
        }
        f.draw(2);
        f.click("Voices");
        f.draw(2);
        f.rest();
        f.shot("settings", &[Text("Voices")]);
        f.app.settings.open = false;
        f.draw(2);

        // A new character, on the Expressions page, looking Angry.
        f.click_in("Character Studio", sidebar);
        f.draw(2);
        f.click("New Character");
        // Opening prepares the preview's shaders: seconds on a graphics
        // card, many minutes on a software one.
        let opening = Instant::now();
        while f.rec.find("Body type").is_none() {
            if opening.elapsed() > Duration::from_secs(40 * 60) {
                f.shot("never-opened", &[]);
                return;
            }
            std::thread::sleep(Duration::from_millis(1500));
            f.input(Vec::new());
        }
        eprintln!(
            "Character Studio opened in {:.0} s",
            opening.elapsed().as_secs_f64()
        );
        f.click("Expressions");
        f.draw(3);
        f.scroll_until("Angry", pos2(1400.0, 500.0), 6);
        f.click("Angry");
        f.draw(2);
        // Speak a line is above the tiles: scroll back up to it.
        for _ in 0..10 {
            if f.rec.find("Speak a line").is_some() && f.rec.find("Speak").is_some() {
                break;
            }
            f.scroll_at(pos2(1400.0, 500.0), -300.0);
        }
        f.rest();
        f.shot("no-voice", &[Text("Voice")]);

        let mut report = String::from("voice\taction\twait s\tspeech s\tresult\n");
        let mut shown = "None (mouth only)".to_owned();
        for &(name, model, preset) in VOICES {
            if shown != model {
                f.click(&shown);
                f.draw(1);
                f.click(model);
                f.draw(2);
                shown = model.to_owned();
            }
            if let Some(preset) = preset {
                let current = f
                    .app
                    .character_workspace
                    .as_ref()
                    .and_then(|w| w.description().voice.as_ref())
                    .map(|voice| voice.voice.replace('_', " "))
                    .unwrap_or_default();
                f.click(&current);
                f.draw(1);
                f.click(preset);
                f.draw(2);
            }
            f.rest();
            f.shot(&format!("{name}-picked"), &[Text("Voice")]);
            for action in ["Speak", "Speak", "New take"] {
                let started = Instant::now();
                if !f.click(action) {
                    let _ = writeln!(report, "{name}\t{action}\t-\t-\tno {action} button");
                    continue;
                }
                let mut pictured = false;
                let result = loop {
                    let making = f
                        .app
                        .character_workspace
                        .as_ref()
                        .is_some_and(|w| w.speech.making.is_some());
                    if !making {
                        break if f.rec.find("The voice couldn't say the line").is_some() {
                            "failed (see picture)"
                        } else {
                            "said"
                        };
                    }
                    if !pictured && started.elapsed() > Duration::from_secs(2) {
                        f.shot(&format!("{name}-making"), &[]);
                        pictured = true;
                    }
                    if started.elapsed() > LIMIT {
                        break "gave up after 10 minutes";
                    }
                    std::thread::sleep(Duration::from_millis(200));
                    f.input(Vec::new());
                };
                let waited = started.elapsed().as_secs_f64();
                let wav = f
                    .app
                    .character_workspace
                    .as_ref()
                    .and_then(|w| w.speech.voiced.as_ref())
                    .map(|voiced| voiced.wav.clone());
                let seconds = wav.as_deref().map_or(0.0, wav_seconds);
                let step = if action == "New take" {
                    "take2"
                } else {
                    "take1"
                };
                if let Some(wav) = &wav {
                    let _ = std::fs::write(f.out.join(format!("{name}-{step}.wav")), wav);
                }
                let _ = writeln!(
                    report,
                    "{name}\t{action}\t{waited:.1}\t{seconds:.2}\t{result}"
                );
                eprintln!("{name} {action}: {waited:.1} s for {seconds:.2} s of speech, {result}");
                // Picture it mid-line, then let the face finish saying it
                // before the next action: the preview moves on by the
                // time between frames (at most 0.1 s a frame), so wait in
                // real time, not in frames.
                f.draw(2);
                f.rest();
                f.shot(&format!("{name}-{step}"), &[]);
                let saying = Instant::now();
                while f
                    .app
                    .character_workspace
                    .as_ref()
                    .is_some_and(|w| w.speaking())
                    && saying.elapsed() < Duration::from_secs_f64(seconds + 10.0)
                {
                    std::thread::sleep(Duration::from_millis(50));
                    f.input(Vec::new());
                }
                f.draw(1);
            }
        }
        std::fs::write(f.out.join("voices-timings.txt"), &report).unwrap();
        // A step that couldn't be done fails the test, not only the report.
        let undone: Vec<&str> = report
            .lines()
            .skip(1)
            .filter(|line| !line.ends_with("\tsaid"))
            .collect();
        assert!(undone.is_empty(), "not said:\n{}", undone.join("\n"));
    });
    std::env::set_current_dir(cwd).unwrap();
    let _ = std::fs::remove_dir_all(&scratch);
}

/// How long a 16-bit PCM WAV file's sound lasts.
fn wav_seconds(wav: &[u8]) -> f64 {
    let Some(rate) = wav.get(24..28) else {
        return 0.0;
    };
    let rate = u32::from_le_bytes(rate.try_into().unwrap()) as f64;
    let channels = wav
        .get(22..24)
        .map_or(1, |c| u16::from_le_bytes([c[0], c[1]])) as f64;
    let data = wav
        .windows(4)
        .position(|w| w == b"data")
        .map_or(0, |at| wav.len().saturating_sub(at + 8));
    if rate <= 0.0 {
        return 0.0;
    }
    data as f64 / (rate * channels.max(1.0) * 2.0)
}
