//! A hand test of the voice's kept lines and of the face following the
//! words, on a computer that has the voice add-on installed: a new
//! character with no expression picked says the sample line with ZONOS3,
//! says it again as a new take, plays the first take again from the list
//! (without making it again), then says it with Qwen3's described voice.
//! Runs only with `AXCENITY_VOICES_TEST_DIR` set to an installed `Voices`
//! folder:
//!
//! `AXCENITY_VOICES_TEST_DIR=<Voices> AXCENITY_SNAPSHOTS=<folder> TOUR_ONLY=kept-lines cargo test -p axcenity-editor --bin axcenity-editor guide_steps -- --ignored`
//!
//! It writes `kept-lines.txt` (each check and what it found) to `<folder>`.

use super::*;
use Mark::*;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

/// How long one line may take before the test gives up on it.
const LIMIT: Duration = Duration::from_secs(600);

pub(super) fn kept_lines(flow: &FlowFn) {
    let Some(layout) = std::env::var_os("AXCENITY_VOICES_TEST_DIR") else {
        return;
    };
    let layout = axcenity_voice::Layout::new(PathBuf::from(layout));
    let scratch = std::env::temp_dir().join(format!("axcenity-kept-lines-{}", std::process::id()));
    std::fs::create_dir_all(scratch.join("Character Studio")).unwrap();
    let cwd = std::env::current_dir().unwrap();
    std::env::set_current_dir(&scratch).unwrap();
    let setup = move |app: &mut EditorApp| {
        app.set_characters_folder(Some(PathBuf::from("Character Studio")));
        app.set_voices(Some(layout.clone()));
    };
    let slow = Box::new(|_: &mut EditorApp| std::thread::sleep(Duration::from_millis(200)));
    let sidebar = Rect::from_min_max(pos2(0.0, 60.0), pos2(260.0, 900.0));
    flow("voices", "kept-lines", None, &setup, slow, &|f| {
        let mut report = String::from("check\tresult\n");
        let check = |report: &mut String, name: &str, passed: bool, found: String| {
            let mark = if passed { "pass" } else { "FAIL" };
            let _ = writeln!(report, "{name}\t{mark}: {found}");
            eprintln!("{name}: {mark}: {found}");
        };

        // A new character on the Expressions page, no expression picked.
        f.click_in("Character Studio", sidebar);
        f.draw(2);
        f.click("New Character");
        let opening = Instant::now();
        while f.rec.find("Body type").is_none() {
            if opening.elapsed() > Duration::from_secs(40 * 60) {
                f.shot("kept-never-opened", &[]);
                return;
            }
            std::thread::sleep(Duration::from_millis(1500));
            f.input(Vec::new());
        }
        f.click("Expressions");
        f.draw(3);
        for _ in 0..10 {
            if f.rec.find("Speak a line").is_some() && f.rec.find("Speak").is_some() {
                break;
            }
            f.scroll_at(pos2(1400.0, 500.0), -300.0);
        }
        f.click("None (mouth only)");
        f.draw(1);
        f.click("ZONOS3 preset voices");
        f.draw(2);
        f.rest();
        f.shot("kept-picked", &[Text("Voice")]);

        let lines = |f: &Flow| {
            f.app
                .character_workspace
                .as_ref()
                .map_or(0, |w| w.speech.lines.len())
        };
        let making = |f: &Flow| {
            f.app
                .character_workspace
                .as_ref()
                .is_some_and(|w| w.speech.making.is_some())
        };
        let speaking = |f: &Flow| {
            f.app
                .character_workspace
                .as_ref()
                .is_some_and(|w| w.speaking())
        };
        // Says a line with `button` and waits for the voice, then for the
        // face to finish it (in real time: the preview moves on by the
        // time between frames).
        let say = |f: &mut Flow, button: &str| -> String {
            let started = Instant::now();
            if !f.click(button) {
                return format!("no {button} button");
            }
            while making(f) {
                if started.elapsed() > LIMIT {
                    return "gave up after 10 minutes".into();
                }
                std::thread::sleep(Duration::from_millis(200));
                f.input(Vec::new());
            }
            let made = format!("made in {:.1} s", started.elapsed().as_secs_f64());
            if f.rec.find("The voice couldn't say the line").is_some() {
                return format!("failed ({made})");
            }
            made
        };
        let finish = |f: &mut Flow| {
            let saying = Instant::now();
            while speaking(f) && saying.elapsed() < Duration::from_secs(30) {
                std::thread::sleep(Duration::from_millis(50));
                f.input(Vec::new());
            }
            f.draw(1);
        };

        // 1. With no expression picked, the face follows the words.
        let said = say(f, "Speak");
        f.draw(2);
        let moods = f
            .app
            .character_workspace
            .as_ref()
            .and_then(|w| w.speech.said.as_ref())
            .map(|said| said.moods.join(" → "))
            .unwrap_or_default();
        let shown = f.rec.find("The face follows the words").is_some();
        check(
            &mut report,
            "face follows the words",
            !said.starts_with("no")
                && !said.starts_with("failed")
                && !said.starts_with("gave")
                && shown
                && !moods.is_empty(),
            format!("{said}; moods \"{moods}\"; note shown: {shown}"),
        );
        f.rest();
        f.shot("kept-follows-words", &[Text("The face follows the words")]);
        finish(f);

        // 2. A new take is kept beside the first.
        let said = say(f, "New take");
        f.draw(2);
        let kept = lines(f);
        check(
            &mut report,
            "two lines kept",
            kept == 2 && f.rec.find("1. “").is_some() && f.rec.find("2. “").is_some(),
            format!("{said}; {kept} kept"),
        );
        f.rest();
        f.shot("kept-two-lines", &[Text("Lines the voice made")]);
        finish(f);

        // 3. The first take plays again from the list, without the voice
        // making it again.
        let clicked = f.click("1. “");
        let mut made_again = false;
        let mut heard = false;
        let watching = Instant::now();
        while watching.elapsed() < Duration::from_secs(2) {
            made_again |= making(f);
            heard |= speaking(f);
            std::thread::sleep(Duration::from_millis(50));
            f.input(Vec::new());
        }
        let current = f
            .app
            .character_workspace
            .as_ref()
            .map_or(usize::MAX, |w| w.speech.current);
        check(
            &mut report,
            "first take plays again",
            clicked && heard && !made_again && current == 1 && lines(f) == 2,
            format!(
                "clicked {clicked}, played {heard}, made again {made_again}, current {current}, {} kept",
                lines(f)
            ),
        );
        f.rest();
        f.shot("kept-replayed", &[Text("1. “")]);
        finish(f);

        // 4. Qwen3's described voice, also following the words.
        f.click("ZONOS3 preset voices");
        f.draw(1);
        f.click("Qwen3, a voice you describe");
        f.draw(2);
        let said = say(f, "Speak");
        f.draw(2);
        let shown = f.rec.find("The face follows the words").is_some();
        let kept = lines(f);
        check(
            &mut report,
            "described voice follows the words",
            said.starts_with("made") && shown && kept == 3,
            format!("{said}; note shown: {shown}; {kept} kept"),
        );
        f.rest();
        f.shot("kept-described", &[Text("The face follows the words")]);
        finish(f);

        std::fs::write(f.out.join("kept-lines.txt"), &report).unwrap();
        let failed: Vec<&str> = report.lines().filter(|l| l.contains("\tFAIL")).collect();
        assert!(failed.is_empty(), "failed:\n{}", failed.join("\n"));
    });
    std::env::set_current_dir(cwd).unwrap();
    let _ = std::fs::remove_dir_all(&scratch);
}
