//! The Expressions page's speech test (`speech.rs`): a typed line moves
//! the preview's mouth with its stressed words and pauses, Stop and
//! leaving the page end it, a recording sets the line's length, and none
//! of it is saved with the character but its voice; a line the voice
//! made plays, and Save line writes it with its lip sync.

use super::intent::Intent;
use super::speech::Pace;
use super::*;
use crate::character_studio::test_folder;

const FRAME: f64 = 1.0 / 30.0;

fn run_for(workspace: &mut CharacterWorkspace, seconds: f64) {
    for _ in 0..(seconds / FRAME).round() as usize {
        workspace.advance(FRAME);
    }
}

fn weights(workspace: &CharacterWorkspace) -> Vec<f32> {
    let body = applier::body_of(&workspace.world, workspace.character.unwrap()).unwrap();
    workspace.poses()[&body].morph_weights().to_vec()
}

fn largest_difference(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_typed_line_moves_the_mouth_and_stops_by_itself() {
    let folder = test_folder("speech-typed");
    let mut workspace = CharacterWorkspace::open_new(&folder, &Start::default()).unwrap();
    workspace.save().unwrap();
    workspace.apply(Intent::PickCategory(Category::Expressions));
    run_for(&mut workspace, 0.3);
    let rest = weights(&workspace);

    workspace.apply(Intent::Speak("I *told* you so. Go home.".into()));
    assert!(workspace.speaking());
    let said = workspace
        .speech
        .said
        .clone()
        .expect("the line is described");
    assert_eq!(said.phrases, 2);
    assert_eq!(said.stressed.first().map(String::as_str), Some("told"));
    let mut moved = 0.0f32;
    for _ in 0..30 {
        run_for(&mut workspace, FRAME);
        moved = moved.max(largest_difference(&weights(&workspace), &rest));
    }
    assert!(moved > 0.1, "the mouth moves while it speaks: {moved}");

    run_for(&mut workspace, said.seconds + 0.5);
    assert!(!workspace.speaking(), "the line ends by itself");
    assert!(!workspace.dirty(), "speaking changes nothing to save");
    assert!(!workspace.can_undo());
}

#[test]
fn stop_and_leaving_the_page_end_the_line() {
    let folder = test_folder("speech-stop");
    let mut workspace = CharacterWorkspace::open_new(&folder, &Start::default()).unwrap();
    workspace.apply(Intent::PickCategory(Category::Expressions));
    workspace.apply(Intent::SpeechPace(Pace::Slow));
    workspace.apply(Intent::Speak(
        "This is a long line that keeps on going for a while.".into(),
    ));
    run_for(&mut workspace, 0.2);
    workspace.apply(Intent::StopSpeaking);
    assert!(!workspace.speaking());

    workspace.apply(Intent::Speak("Again, once more.".into()));
    assert!(workspace.speaking());
    workspace.apply(Intent::PickCategory(Category::Body));
    assert!(!workspace.speaking(), "leaving the page stops the line");
}

#[test]
fn a_recording_sets_the_lines_length() {
    let folder = test_folder("speech-recording");
    let mut workspace = CharacterWorkspace::open_new(&folder, &Start::default()).unwrap();
    workspace.apply(Intent::PickCategory(Category::Expressions));
    // 1.5 s: a hum with two loud stretches, written as a WAV file.
    let rate = 16_000u32;
    let samples: Vec<i16> = (0..rate * 3 / 2)
        .map(|i| {
            let t = f64::from(i) / f64::from(rate);
            let loud = if (0.2..0.6).contains(&t) || (0.8..1.2).contains(&t) {
                0.5
            } else {
                0.0
            };
            (loud * (2.0 * std::f64::consts::PI * 180.0 * t).sin() * 32_000.0) as i16
        })
        .collect();
    let path = folder.join("line.wav");
    std::fs::write(&path, wav(&samples, rate)).unwrap();

    workspace.apply(Intent::SetRecording(Some(path)));
    assert_eq!(
        workspace.speech.recording.as_ref().map(|r| r.name.as_str()),
        Some("line.wav")
    );
    workspace.apply(Intent::Speak("Hello there, friend.".into()));
    let said = workspace.speech.said.clone().unwrap();
    assert!(
        (said.seconds - 1.5).abs() < 0.05,
        "as long as the recording: {}",
        said.seconds
    );
    workspace.apply(Intent::SetRecording(None));
    assert!(workspace.speech.recording.is_none());
}

/// 1.2 s of hum, as a voice's line.
fn hum() -> Vec<u8> {
    let rate = 16_000u32;
    let samples: Vec<i16> = (0..rate * 6 / 5)
        .map(|i| {
            let t = f64::from(i) / f64::from(rate);
            (0.4 * (2.0 * std::f64::consts::PI * 150.0 * t).sin() * 32_000.0) as i16
        })
        .collect();
    wav(&samples, rate)
}

#[test]
fn a_characters_voice_is_kept_in_its_file_and_its_line_plays_and_saves() {
    use axcenity_voice::{Line, Made, Model, VoiceChoice};
    let folder = test_folder("speech-voice");
    let mut workspace = CharacterWorkspace::open_new(&folder, &Start::default()).unwrap();
    workspace.save().unwrap();
    workspace.apply(Intent::PickCategory(Category::Expressions));
    workspace.apply(Intent::PreviewExpression(Some("Angry".into())));
    let voice = axcenity_avatar::Voice {
        model: "qwen3-preset".into(),
        voice: "Ryan".into(),
    };
    workspace.apply(Intent::SetVoice(Some(voice.clone())));
    assert_eq!(workspace.description().voice.as_ref(), Some(&voice));
    assert!(
        workspace.dirty() && workspace.can_undo(),
        "the voice is part of the file"
    );
    assert!(
        workspace.voice_choice().is_none(),
        "not installed here: the line is mouthed without it"
    );

    workspace.speech.installed = vec![Model::Preset];
    let marked = "Don't you *dare* lie to me.";
    let line = Line::from_marked(
        marked,
        "Angry",
        VoiceChoice {
            model: Model::Preset,
            voice: "Ryan".into(),
        },
    );
    assert_eq!(line.stressed_words(), ["dare"]);
    let mut line = line;
    line.seed = 0;
    workspace.take_voiced(
        line,
        marked,
        Ok(Made {
            wav: hum(),
            seconds: 1.2,
            took: 3.0,
        }),
    );
    assert!(workspace.speaking());
    let said = workspace.speech.said.clone().unwrap();
    assert!(
        (said.seconds - 1.2).abs() < 0.05,
        "timed to the voice: {}",
        said.seconds
    );

    // The same take again plays what was made; nothing is asked of the voice.
    workspace.apply(Intent::StopSpeaking);
    workspace.apply(Intent::Speak(marked.into()));
    assert!(workspace.speech.making.is_none());
    assert!(workspace.speaking());

    let (place, name) = workspace.voice_line_place();
    assert!(
        place.ends_with(std::path::Path::new("Voice Lines").join(&workspace.description().name))
    );
    assert_eq!(name, "Dont you dare lie to.wav");
    let file = folder.join("lines").join("dare.wav");
    workspace.save_voice_line(&file).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), hum());
    let lip_sync = axcenity_assets::LipSync::from_json(
        &std::fs::read_to_string(folder.join("lines").join("dare.lipsync.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(lip_sync.sound, "dare.wav");
    assert_eq!(lip_sync.text, marked);
    assert_eq!(lip_sync.mood, "Angry");
    assert!((lip_sync.duration - 1.2).abs() < 0.05);
    assert!(!lip_sync.visemes.is_empty());

    workspace.apply(Intent::SetVoice(None));
    assert!(workspace.description().voice.is_none());
}

/// `seconds` of hum at `pitch` Hz, as a voice's line.
fn hum_of(seconds: f64, pitch: f64) -> Vec<u8> {
    let rate = 16_000u32;
    let samples: Vec<i16> = (0..(seconds * f64::from(rate)) as u32)
        .map(|i| {
            let t = f64::from(i) / f64::from(rate);
            (0.4 * (2.0 * std::f64::consts::PI * pitch * t).sin() * 32_000.0) as i16
        })
        .collect();
    wav(&samples, rate)
}

#[test]
fn the_voices_lines_are_kept_and_an_earlier_one_plays_again() {
    use axcenity_voice::{Line, Made, Model, VoiceChoice};
    let folder = test_folder("speech-kept");
    let mut workspace = CharacterWorkspace::open_new(&folder, &Start::default()).unwrap();
    workspace.apply(Intent::PickCategory(Category::Expressions));
    workspace.apply(Intent::SetVoice(Some(axcenity_avatar::Voice {
        model: "qwen3-preset".into(),
        voice: "Ryan".into(),
    })));
    workspace.speech.installed = vec![Model::Preset];
    let ryan = VoiceChoice {
        model: Model::Preset,
        voice: "Ryan".into(),
    };
    let made = |seconds| {
        Ok(Made {
            wav: hum_of(seconds, 150.0),
            seconds,
            took: 3.0,
        })
    };
    let marked = "You *knew* about this.";

    // The first take, said angry; then a second, calm, another way.
    workspace.apply(Intent::PreviewExpression(Some("Angry".into())));
    let mut angry = Line::from_marked(marked, "Angry", ryan.clone());
    angry.seed = 0;
    workspace.take_voiced(angry.clone(), marked, made(1.0));
    workspace.apply(Intent::StopSpeaking);
    workspace.apply(Intent::PreviewExpression(None));
    let mut calm = Line::from_marked(marked, "", ryan.clone());
    calm.seed = 1;
    workspace.take_voiced(calm.clone(), marked, made(1.6));
    workspace.apply(Intent::StopSpeaking);
    assert_eq!(workspace.speech.lines.len(), 2, "both lines are kept");
    assert_eq!(
        workspace.speech.voiced().unwrap().line,
        calm,
        "the newest plays"
    );

    // Picking the first plays it again, in its own expression, without the voice.
    workspace.apply(Intent::PlayLine(1));
    assert!(workspace.speech.making.is_none());
    assert!(workspace.speaking());
    assert_eq!(workspace.speech.voiced().unwrap().line, angry);
    assert_eq!(workspace.expression.as_deref(), Some("Angry"));
    let said = workspace.speech.said.clone().unwrap();
    assert!(
        (said.seconds - 1.0).abs() < 0.05,
        "its own sound: {}",
        said.seconds
    );

    // Save line writes the line picked, with its own mood.
    let file = folder.join("lines").join("knew.wav");
    workspace.save_voice_line(&file).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), hum_of(1.0, 150.0));
    let lip_sync = axcenity_assets::LipSync::from_json(
        &std::fs::read_to_string(folder.join("lines").join("knew.lipsync.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(lip_sync.mood, "Angry");

    // Speak with the calm take's settings plays that one, without the voice.
    workspace.apply(Intent::StopSpeaking);
    workspace.apply(Intent::PreviewExpression(None));
    workspace.speech_seed_for_tests(1);
    workspace.apply(Intent::Speak(marked.into()));
    assert!(workspace.speech.making.is_none());
    assert_eq!(workspace.speech.voiced().unwrap().line, calm);

    // Only the last few are kept.
    for seed in 2..20 {
        let mut line = Line::from_marked(marked, "", ryan.clone());
        line.seed = seed;
        workspace.take_voiced(line, marked, made(0.5));
    }
    assert_eq!(workspace.speech.lines.len(), super::speech::KEPT);
    assert_eq!(workspace.speech.lines[0].number, 20);
}

#[test]
fn with_no_expression_picked_the_face_follows_what_the_line_says() {
    let folder = test_folder("speech-follows");
    let mut workspace = CharacterWorkspace::open_new(&folder, &Start::default()).unwrap();
    workspace.apply(Intent::PickCategory(Category::Expressions));
    workspace.apply(Intent::Speak("Thank you. But I can't stay.".into()));
    let said = workspace.speech.said.clone().unwrap();
    assert_eq!(said.moods, ["Happy", "Sad"], "read phrase by phrase");

    // A picked expression is the mood: the face wears it, nothing is read.
    workspace.apply(Intent::StopSpeaking);
    workspace.apply(Intent::PreviewExpression(Some("Angry".into())));
    workspace.apply(Intent::Speak("Thank you. But I can't stay.".into()));
    let said = workspace.speech.said.clone().unwrap();
    assert!(said.moods.is_empty(), "{:?}", said.moods);

    // The voice is asked for the line in the mood its words read in.
    use axcenity_voice::Model;
    workspace.apply(Intent::StopSpeaking);
    workspace.apply(Intent::PreviewExpression(None));
    workspace.apply(Intent::SetVoice(Some(axcenity_avatar::Voice {
        model: "qwen3-preset".into(),
        voice: "Ryan".into(),
    })));
    workspace.speech.installed = vec![Model::Preset];
    workspace.speech.voices = Some(axcenity_voice::Layout::new(folder.join("no-voices")));
    workspace.apply(Intent::Speak("How *dare* you!".into()));
    let making = workspace
        .speech
        .making
        .as_ref()
        .expect("the voice is asked");
    assert_eq!(making.line.mood, "Angry");
    workspace.apply(Intent::StopSpeaking);
}

/// A mono 16-bit WAV file.
fn wav(samples: &[i16], rate: u32) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut out = Vec::new();
    out.extend(b"RIFF");
    out.extend((36 + data).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(rate.to_le_bytes());
    out.extend((rate * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(data.to_le_bytes());
    for sample in samples {
        out.extend(sample.to_le_bytes());
    }
    out
}

/// With `AXCENITY_SNAPSHOTS`: the page with a line being said, its mouth
/// mid-word in the face preview, as `character-studio-speech.png`.
#[test]
fn the_speech_test_is_drawn() {
    use super::shell_tests::snap;
    let Some(snapshots) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from)
    else {
        return;
    };
    let folder = test_folder("speech-snapshots");
    let mut workspace = CharacterWorkspace::open_new(&folder, &Start::default()).unwrap();
    workspace.apply(Intent::PickCategory(Category::Expressions));
    workspace.apply(Intent::PreviewExpression(Some("Angry".into())));
    workspace.apply(Intent::FacePreview(true));
    run_for(&mut workspace, 0.6);
    workspace.apply(Intent::Speak("I *told* you this would happen.".into()));
    run_for(&mut workspace, 0.45);
    snap(&mut workspace, &snapshots, "speech", 1);
}
