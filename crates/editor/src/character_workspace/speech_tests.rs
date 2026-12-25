//! The Expressions page's speech test (`speech.rs`): a typed line moves
//! the preview's mouth with its stressed words and pauses, Stop and
//! leaving the page end it, a recording sets the line's length, and none
//! of it is saved with the character.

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
