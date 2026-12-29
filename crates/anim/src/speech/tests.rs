use super::*;

fn names(timed: &[TimedPhone]) -> Vec<String> {
    timed.iter().map(|t| t.phone.name.clone()).collect()
}

#[test]
fn a_line_is_read_into_phrases_with_marked_words() {
    let phrases = read_line("Wait. Did you *hear* that? Something's moving... behind the WALL");
    let ends: Vec<PhraseEnd> = phrases.iter().map(|p| p.end).collect();
    assert_eq!(
        ends,
        [
            PhraseEnd::Stop,
            PhraseEnd::Question,
            PhraseEnd::Trail,
            PhraseEnd::None
        ]
    );
    let words: Vec<&str> = phrases[1].words.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(words, ["Did", "you", "hear", "that"]);
    assert!(phrases[1].words[2].marked, "*hear*");
    assert!(phrases[3].words[2].marked, "capitals");
    assert!(phrases[3].words[1].function, "the");
    // An all-capitals line is shouted, not marked word by word.
    assert!(
        read_line("GET OUT")
            .iter()
            .all(|p| p.words.iter().all(|w| !w.marked))
    );
    assert_eq!(read_line("Really?!")[0].end, PhraseEnd::Question);
    assert_eq!(read_line("  ...  ").len(), 0);
}

#[test]
fn typed_timing_lengthens_stress_and_pauses_at_punctuation() {
    let phrases = read_line("I checked the yard, twice.");
    let timed = time_line(&phrases, 1.0);
    assert!(timed.windows(2).all(|w| w[0].end <= w[1].start + 1e-9));
    assert!(timed.iter().all(|t| t.end > t.start));
    // The comma's pause.
    let yard_end = timed.iter().rfind(|t| t.phrase == 0).unwrap().end;
    let twice = timed.iter().find(|t| t.phrase == 1).unwrap().start;
    assert!(twice - yard_end > 0.2, "{yard_end} {twice}");
    // "checked" stressed EH is longer than "the"'s unstressed AH.
    let vowel = |word: usize| {
        timed
            .iter()
            .find(|t| t.phrase == 0 && t.word == word && t.phone.is_vowel())
            .map(|t| t.end - t.start)
            .unwrap()
    };
    assert!(vowel(1) > vowel(2) * 1.5, "{} {}", vowel(1), vowel(2));
    // Twice as fast is shorter.
    let fast = time_line(&phrases, 2.0);
    assert!(fast.last().unwrap().end < timed.last().unwrap().end * 0.6);
}

#[test]
fn only_the_strongest_words_become_emphasis() {
    let phrases = read_line("I checked the train yard twice. So you were home all night?");
    let timed = time_line(&phrases, 1.0);
    let cues = speech_cues(&phrases, &timed, None);
    let emphasis: Vec<&SpeechCue> = cues
        .iter()
        .filter(|c| c.kind == CueKind::Emphasis)
        .collect();
    assert!(
        (1..=4).contains(&emphasis.len()),
        "a few accents, not every word: {cues:?}"
    );
    assert_eq!(
        cues.iter()
            .filter(|c| c.kind == CueKind::PhraseStart)
            .count(),
        2
    );
    assert_eq!(cues.last().unwrap().kind, CueKind::Question);
    // The first phrase's accent falls on its last content word, "twice".
    let twice = timed
        .iter()
        .find(|t| t.phrase == 0 && t.word == 5 && t.phone.is_vowel())
        .unwrap();
    assert!(emphasis.iter().any(|c| (c.time - twice.start).abs() < 1e-9));
    // A marked word is always marked.
    let phrases = read_line("I *never* said that.");
    let timed = time_line(&phrases, 1.0);
    let never = timed
        .iter()
        .find(|t| t.word == 1 && t.phone.stress == Some(1))
        .unwrap();
    let cues = speech_cues(&phrases, &timed, None);
    assert!(
        cues.iter()
            .any(|c| c.kind == CueKind::Emphasis && (c.time - never.start).abs() < 1e-9)
    );
}

/// A stand-in recording of `timed`: vowels and voiced sounds hum at
/// `pitch` Hz, hiss is noise, stops and silence are quiet, starting
/// `lead` seconds in and `stretch` times as long.
fn recording(timed: &[TimedPhone], lead: f64, stretch: f64, pitch: f32) -> (Vec<f32>, u32) {
    let rate = 16_000u32;
    let end = lead + timed.last().unwrap().end * stretch + 0.3;
    let mut samples = vec![0.0f32; (end * rate as f64) as usize];
    let mut noise = 12345u32;
    for t in timed {
        let (a, b) = (
            ((lead + t.start * stretch) * rate as f64) as usize,
            ((lead + t.end * stretch) * rate as f64) as usize,
        );
        for (i, sample) in samples.iter_mut().enumerate().take(b).skip(a) {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let hiss = (noise >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
            let hum = (i as f32 / rate as f32 * pitch * std::f32::consts::TAU).sin();
            *sample = match SoundKind::of(&t.phone.name) {
                SoundKind::Vowel => 0.6 * hum,
                SoundKind::Nasal => 0.25 * hum,
                SoundKind::VoicedHiss => 0.2 * hum + 0.1 * hiss,
                SoundKind::Hiss => 0.15 * hiss,
                SoundKind::Stop | SoundKind::Silence => 0.002 * hiss,
            };
        }
    }
    (samples, rate)
}

#[test]
fn a_recordings_pitch_and_loudness_are_read() {
    let rate = 16_000;
    let samples: Vec<f32> = (0..rate)
        .map(|i| {
            let t = i as f32 / rate as f32;
            if t < 0.5 {
                0.5 * (t * 200.0 * std::f32::consts::TAU).sin()
            } else {
                0.0
            }
        })
        .collect();
    let prosody = Prosody::of(&samples, rate as u32);
    let pitch = prosody.pitch[25];
    assert!((pitch - 200.0).abs() < 8.0, "{pitch}");
    assert!(prosody.loudness[25] > -3.0);
    assert!(prosody.loudness[80] <= -59.0);
    assert_eq!(prosody.pitch[80], 0.0);
}

#[test]
fn phonemes_line_up_with_a_recording_said_late_and_slow() {
    let phrases = read_line("Maybe the farm is safe, honestly.");
    let typed = time_line(&phrases, 1.0);
    let (lead, stretch) = (0.4, 1.25);
    let (samples, rate) = recording(&typed, lead, stretch, 140.0);
    let aligned = align(&typed, &Prosody::of(&samples, rate));
    assert_eq!(names(&aligned), names(&typed));
    // Vowels start near where the recording has them.
    let mut errors: Vec<f64> = typed
        .iter()
        .zip(&aligned)
        .filter(|(t, _)| t.phone.is_vowel())
        .map(|(t, a)| (a.start - (lead + t.start * stretch)).abs())
        .collect();
    errors.sort_by(f64::total_cmp);
    let median = errors[errors.len() / 2];
    assert!(median < 0.04, "median error {median}: {errors:?}");
    assert!(aligned[0].start > 0.3, "the lead silence is skipped");
}

#[test]
fn a_spoken_line_becomes_a_lip_sync_with_its_cues_and_mood() {
    let options = SpeakOptions {
        mood: "Happy".into(),
        ..SpeakOptions::default()
    };
    let lip = speak("Maybe we found it!", None, &options);
    assert_eq!(lip.text, "Maybe we found it!");
    assert_eq!(lip.mood, "Happy");
    let visemes: Vec<&str> = lip.visemes.iter().map(|k| k.viseme.as_str()).collect();
    assert_eq!(visemes[0], "MBP", "maybe opens on its lips: {visemes:?}");
    assert!(visemes.contains(&"FV"), "found: {visemes:?}");
    assert_eq!(*visemes.last().unwrap(), "Silence");
    assert!(lip.visemes.windows(2).all(|w| w[0].time <= w[1].time));
    assert!(lip.cues.iter().any(|c| c.kind == CueKind::Emphasis));
    assert!(lip.duration >= lip.visemes.last().unwrap().time);
    // Saved and read back the same.
    assert_eq!(LipSync::from_json(&lip.to_json()).unwrap(), lip);
    // With a recording, the line takes the recording's length.
    let typed = time_line(&read_line("Maybe we found it!"), 1.0);
    let (samples, rate) = recording(&typed, 0.2, 1.0, 180.0);
    let heard = speak("Maybe we found it!", Some((&samples, rate)), &options);
    assert!((heard.duration - samples.len() as f64 / rate as f64).abs() < 1e-6);
    assert!(heard.visemes[0].viseme == "Silence" && heard.visemes[1].time > 0.15);
}

#[test]
fn a_recording_without_words_still_gets_phrases_and_emphasis() {
    let typed = time_line(&read_line("Hello there. How are you doing today?"), 1.0);
    let (samples, rate) = recording(&typed, 0.2, 1.0, 160.0);
    let lip = speak("", Some((&samples, rate)), &SpeakOptions::default());
    assert!(!lip.visemes.is_empty());
    assert!(
        lip.cues
            .iter()
            .filter(|c| c.kind == CueKind::PhraseStart)
            .count()
            >= 1
    );
}

#[test]
fn accents_mark_stress_by_mood_and_rest_between() {
    let cues = vec![
        SpeechCue {
            time: 1.0,
            kind: CueKind::Emphasis,
            strength: 1.0,
        },
        SpeechCue {
            time: 3.0,
            kind: CueKind::Question,
            strength: 1.0,
        },
    ];
    let calm = SpeechAccent::at(&cues, "", 1.0, 1.0);
    assert!(calm.brow_raise > 0.2 && calm.head_pitch > 1.0, "{calm:?}");
    let angry = SpeechAccent::at(&cues, "Angry", 1.0, 1.0);
    assert!(angry.brow_raise < -0.2, "angry lowers the brows: {angry:?}");
    let sad = SpeechAccent::at(&cues, "Sad", 1.0, 1.0);
    assert!(sad.brow_inner > 0.3, "{sad:?}");
    let asking = SpeechAccent::at(&cues, "", 3.0, 1.0);
    assert!(
        asking.head_roll > 1.5 && asking.brow_raise > 0.1,
        "{asking:?}"
    );
    assert_eq!(
        SpeechAccent::at(&cues, "", 2.0, 1.0),
        SpeechAccent::default()
    );
    assert_eq!(
        SpeechAccent::at(&cues, "", 1.0, 0.0),
        SpeechAccent::default()
    );
    // Half as expressive is half as much.
    let half = SpeechAccent::at(&cues, "", 1.0, 0.5);
    assert!((half.brow_raise - calm.brow_raise * 0.5).abs() < 1e-6);
}

#[test]
fn a_line_said_in_the_auto_mood_follows_its_words_phrase_by_phrase() {
    let auto = SpeakOptions {
        mood: AUTO_MOOD.into(),
        ..SpeakOptions::default()
    };
    let line = speak("Thank you. But I can't stay.", None, &auto);
    let moods: Vec<&str> = line.moods.iter().map(|key| key.mood.as_str()).collect();
    assert_eq!(moods, ["Happy", "Sad"]);
    assert!(line.moods[0].time < 0.1, "{:?}", line.moods);
    assert!(
        line.moods[1].time > 0.5,
        "the second phrase: {:?}",
        line.moods
    );
    assert!(
        !line.mood.is_empty(),
        "the line's mood overall: {}",
        line.mood
    );
    assert_eq!(mood_at(&line, 0.1), "Happy");
    assert_eq!(mood_at(&line, line.duration), "Sad");

    // One mood all through is the line's mood alone; nothing read is calm.
    let one = speak("How dare you!", None, &auto);
    assert_eq!(one.mood, "Angry");
    assert!(one.moods.is_empty(), "{:?}", one.moods);
    let calm = speak("The train leaves at nine.", None, &auto);
    assert_eq!(calm.mood, "");
    assert!(calm.moods.is_empty());

    // A file with moods reads back the same.
    let read = LipSync::from_json(&line.to_json()).unwrap();
    assert_eq!(read.moods, line.moods);
}
