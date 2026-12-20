use super::*;

fn doc() -> SequenceDoc {
    SequenceDoc::open(sequence_path("Test"), SequenceFile::new(10.0))
}

#[test]
fn sections_are_added_at_the_playhead_moved_inside_the_duration_and_deleted() {
    let mut doc = doc();
    doc.keys.playhead = 9.0;
    let line = doc.add(Row::Subtitle, String::new(), "intro.line1");
    assert_eq!(
        doc.sections(Row::Subtitle),
        vec![(9.0, 10.0, "intro.line1".to_owned())]
    );
    // A move can't take it past either end.
    doc.set_span(line, -3.0, 4.0);
    assert_eq!(doc.sections(Row::Subtitle)[0].0, 0.0);
    doc.set_span(line, 8.0, 14.0);
    assert_eq!(doc.sections(Row::Subtitle)[0].1, 10.0);

    // Cuts stay in time order, and the selection follows the moved one.
    doc.keys.playhead = 2.0;
    doc.add(Row::Camera, "Workspace/A".into(), "");
    doc.keys.playhead = 6.0;
    let late = doc.add(Row::Camera, "Workspace/B".into(), "");
    doc.set_span(late, 1.0, 1.0);
    let cuts: Vec<&str> = doc
        .file
        .camera_cuts
        .iter()
        .map(|c| c.camera.as_str())
        .collect();
    assert_eq!(cuts, ["Workspace/B", "Workspace/A"]);
    assert_eq!(
        doc.selected,
        Some(Section {
            row: Row::Camera,
            index: 0
        })
    );
    // A cut lasts until the next one.
    assert_eq!(doc.sections(Row::Camera)[0].1, 2.0);

    doc.delete(line);
    assert!(doc.file.subtitles.is_empty());
    assert_eq!(doc.selected, None);
}

#[test]
fn a_shorter_duration_pulls_keys_events_and_sections_in() {
    let mut doc = doc();
    doc.keys.playhead = 8.0;
    doc.add(Row::Audio, "Workspace/Music".into(), "");
    doc.keys.file.events.push(ClipEvent {
        time: 9.0,
        name: "Late".into(),
    });
    doc.set_duration(5.0);
    assert_eq!(doc.sections(Row::Audio)[0].0, 5.0);
    assert_eq!(doc.keys.file.events[0].time, 5.0);
    assert_eq!(doc.keys.playhead, 5.0);
    let file = doc.current();
    assert_eq!(file.duration, 5.0);
    // What's written reads back as a valid sequence.
    assert_eq!(SequenceFile::from_json(&file.to_json()).unwrap(), file);
}

#[test]
fn keying_the_camera_makes_the_sequences_own_camera_keys() {
    let mut doc = doc();
    doc.keys.playhead = 3.0;
    let focus = camera_focus(Vector3::new(1.0, 2.0, 3.0), Vector3::new(-10.0, 45.0, 0.0));
    doc.keys.key_focus(&focus);
    let file = doc.current();
    let position = file
        .tracks
        .iter()
        .find(|t| t.target == CAMERA_TARGET && t.property == PropertyName::Position)
        .unwrap();
    assert_eq!(position.keys[0].time, 3.0);
    assert_eq!(position.keys[0].value, vec![1.0, 2.0, 3.0]);
    // With a cut to its own keys, the sequence looks from there.
    doc.keys.playhead = 0.0;
    doc.add(Row::Camera, String::new(), "");
    let mut run = SequenceRun::new(doc.current()).unwrap();
    let shot = run.apply(&mut World::new(), 3.0).camera.unwrap();
    assert_eq!(shot.position, Vector3::new(1.0, 2.0, 3.0));
    assert_eq!(shot.orientation, Vector3::new(-10.0, 45.0, 0.0));
}

#[test]
fn names_and_paths() {
    assert_eq!(
        sequence_path("Intro"),
        "assets/sequences/Intro.sequence.json"
    );
    assert_eq!(
        sequence_name("assets/sequences/Intro.sequence.json"),
        "Intro"
    );
}

#[test]
fn edit_points_are_section_ends_cuts_and_events() {
    let mut doc = doc();
    doc.keys.playhead = 2.0;
    let fade = doc.add(Row::Fade, String::new(), "");
    doc.set_span(fade, 2.0, 3.5);
    doc.keys.playhead = 4.0;
    doc.add(Row::Camera, "Workspace/A".into(), "");
    doc.keys.file.events.push(ClipEvent {
        time: 3.5,
        name: "Boom".into(),
    });
    doc.keys.file.events.push(ClipEvent {
        time: 7.25,
        name: "Done".into(),
    });
    assert_eq!(doc.edit_points(), [0.0, 2.0, 3.5, 4.0, 7.25, 10.0]);
}

#[test]
fn the_sequencer_plays_its_range_round_and_round() {
    let mut doc = doc();
    let mut mode = transport::PlayMode {
        looping: true,
        backwards: false,
        range: Some((2.0, 4.0)),
    };
    transport::apply_with(&mut doc.keys, &mut mode, &[], transport::Command::PlayPause);
    assert_eq!(doc.keys.playhead, 2.0);
    for _ in 0..30 {
        doc.tick(0.1, &mode);
    }
    assert!(doc.keys.playing);
    assert!(
        (doc.keys.playhead - 3.0).abs() < 1e-6,
        "{}",
        doc.keys.playhead
    );
}

#[test]
fn cutting_a_clip_in_two_carries_the_second_half_on_where_the_first_stopped() {
    let mut doc = doc();
    doc.keys.playhead = 1.0;
    let walk = doc.add(
        Row::Animation,
        "Workspace/Hero".into(),
        "assets/animations/Walk.anim.json",
    );
    doc.set_span(walk, 1.0, 7.0);
    let second = doc.split(walk, 4.0).expect("4 s is inside the clip");
    let first = &doc.file.animations[0];
    let rest = &doc.file.animations[1];
    assert_eq!((first.start, first.end, first.blend_out), (1.0, 4.0, 0.0));
    assert_eq!(
        (rest.start, rest.end, rest.offset, rest.blend_in),
        (4.0, 7.0, 3.0, 0.0)
    );
    assert_eq!(rest.blend_out, 0.25, "the far end still blends out");
    assert_eq!(doc.selected, Some(second));
    // Cut again: the offsets add up.
    doc.split(second, 5.5).unwrap();
    assert_eq!(doc.file.animations[2].offset, 4.5);

    // A Sound, a fade from the value it had reached, a shot keeping its
    // camera, a subtitle and a level.
    doc.keys.playhead = 0.0;
    let music = doc.add(Row::Audio, "Workspace/Music".into(), "");
    doc.split(music, 1.5).unwrap();
    assert_eq!(doc.file.audio[1].offset, 1.5);
    let fade = doc.add(Row::Fade, String::new(), "");
    doc.split(fade, 0.25).unwrap();
    assert_eq!((doc.file.fades[0].to, doc.file.fades[1].from), (0.75, 0.75));
    let shot = doc.add(Row::Camera, "Workspace/Shot".into(), "");
    doc.split(shot, 6.0).unwrap();
    let cameras: Vec<&str> = doc
        .file
        .camera_cuts
        .iter()
        .map(|c| c.camera.as_str())
        .collect();
    assert_eq!(cameras, ["Workspace/Shot", "Workspace/Shot"]);
    assert_eq!(doc.file.camera_cuts[1].time, 6.0);

    // Not at an end, not outside, and not the sky or a letterbox.
    assert_eq!(
        doc.split(
            Section {
                row: Row::Audio,
                index: 0
            },
            0.0
        ),
        None
    );
    assert_eq!(
        doc.split(
            Section {
                row: Row::Audio,
                index: 0
            },
            9.0
        ),
        None
    );
    let bars = doc.add(Row::Letterbox, String::new(), "");
    assert_eq!(doc.split(bars, 1.0), None);
    let file = doc.current();
    assert_eq!(SequenceFile::from_json(&file.to_json()).unwrap(), file);
}

#[test]
fn an_offset_of_zero_is_left_out_of_the_file() {
    let mut doc = doc();
    let clip = doc.add(
        Row::Animation,
        "Workspace/Hero".into(),
        "assets/animations/Walk.anim.json",
    );
    assert!(!doc.current().to_json().contains("offset"));
    doc.split(clip, 1.0).unwrap();
    let text = doc.current().to_json();
    assert_eq!(text.matches("\"offset\"").count(), 1, "{text}");
}

#[test]
fn the_timeline_shows_a_lane_per_kind_of_clip_and_object_and_stacks_overlaps() {
    let mut doc = doc();
    let names = |doc: &SequenceDoc, folds: &std::collections::BTreeSet<String>| {
        lanes::lanes(doc, folds)
            .into_iter()
            .map(|lane| lane.label)
            .collect::<Vec<_>>()
    };
    let none = std::collections::BTreeSet::new();
    // Only the Camera's lane while it's empty.
    assert_eq!(names(&doc, &none), ["Camera"]);
    doc.keys.playhead = 1.0;
    doc.add(Row::Audio, "Workspace/Music".into(), "");
    doc.keys.playhead = 2.0;
    doc.add(Row::Audio, "Workspace/Rain".into(), "");
    doc.add(
        Row::Animation,
        "Workspace/Hero".into(),
        "assets/animations/Walk.anim.json",
    );
    doc.keys.key_values(&[EvaluatedProperty {
        target: "Workspace/Door".into(),
        property: PropertyName::Position,
        value: vec![1.0, 2.0, 3.0],
    }]);
    assert_eq!(
        names(&doc, &none),
        ["Camera", "Hero animation", "Door", "Sound", "Sound 2"]
    );
    // Unfolded, the door shows a lane per property.
    let open = ["Workspace/Door".to_owned()].into_iter().collect();
    assert_eq!(
        names(&doc, &open),
        [
            "Camera",
            "Hero animation",
            "Door",
            "Position",
            "Sound",
            "Sound 2"
        ]
    );
}

#[test]
fn zooming_keeps_the_time_under_the_pointer_and_fit_shows_it_all() {
    let mut doc = doc();
    assert_eq!(lanes::shown_span(&doc), (0.0, 10.0));
    lanes::zoom(&mut doc, 2.0, 2.0);
    let (from, to) = lanes::shown_span(&doc);
    assert!((to - from - 5.0).abs() < 1e-9);
    // 2 s was a fifth of the way along, and still is.
    assert!(((2.0 - from) / (to - from) - 0.2).abs() < 1e-9);
    lanes::pan(&mut doc, 100.0);
    assert_eq!(lanes::shown_span(&doc), (5.0, 10.0), "it stops at the end");
    lanes::zoom(&mut doc, 0.1, 5.0);
    assert_eq!(
        doc.view, None,
        "zoomed all the way out is the whole sequence"
    );
}

#[test]
fn drags_snap_to_the_playhead_clip_ends_keys_and_events() {
    let mut doc = doc();
    doc.keys.playhead = 3.0;
    let line = doc.add(Row::Subtitle, String::new(), "a");
    doc.keys.playhead = 6.5;
    let points = lanes::snap_points(&doc, Some(line));
    assert!(points.contains(&6.5), "the playhead");
    assert!(!points.contains(&3.0), "not its own start");
    doc.keys.file.events.push(ClipEvent {
        time: 8.25,
        name: "Bang".into(),
    });
    assert!(lanes::snap_points(&doc, None).contains(&8.25));
}

#[test]
fn text_and_ui_clips_have_lanes_cut_in_two_and_are_written_only_when_used() {
    let mut doc = doc();
    assert!(!doc.current().to_json().contains("texts"));
    doc.keys.playhead = 1.0;
    let title = doc.add(Row::Text, String::new(), "");
    let menu = doc.add(Row::Ui, "World/Menu".into(), "");
    assert_eq!(doc.sections(Row::Text), [(1.0, 4.0, "Title".to_owned())]);
    assert_eq!(doc.sections(Row::Ui), [(1.0, 3.0, "Menu".to_owned())]);
    let none = std::collections::BTreeSet::new();
    let names: Vec<String> = lanes::lanes(&doc, &none)
        .into_iter()
        .map(|lane| lane.label)
        .collect();
    assert!(
        names.contains(&"Text".to_owned()) && names.contains(&"UI".to_owned()),
        "{names:?}"
    );
    // A new title fades in and out; cut in two, the halves meet without
    // fading out and back in.
    let second = doc.split(title, 2.0).unwrap();
    let texts = &doc.file.texts;
    assert_eq!(
        (texts[0].end, texts[0].fade_in, texts[0].fade_out),
        (2.0, 0.5, 0.0)
    );
    assert_eq!(
        (texts[1].start, texts[1].fade_in, texts[1].fade_out),
        (2.0, 0.0, 0.5)
    );
    assert_eq!(second.index, 1);
    assert!(doc.split(menu, 2.0).is_some());
    assert_eq!(doc.file.ui.len(), 2);
    let text = doc.current().to_json();
    assert!(
        text.contains("\"texts\"") && text.contains("\"ui\""),
        "{text}"
    );
    let read = SequenceFile::from_json(&text).unwrap();
    assert_eq!(read.texts, doc.file.texts);
    doc.delete(Section {
        row: Row::Ui,
        index: 0,
    });
    doc.delete(Section {
        row: Row::Ui,
        index: 0,
    });
    assert!(!doc.current().to_json().contains("\"ui\""));
}

/// Found in the showcase's session D shoot: a new Environment key's lane
/// was below the others, out of sight. A section just added is the one
/// the timeline scrolls to, and exactly one lane shows it.
#[test]
fn a_section_just_added_is_revealed_in_its_lane() {
    let mut doc = doc();
    for n in 0..8 {
        doc.keys.playhead = f64::from(n);
        doc.add(Row::Subtitle, String::new(), "line");
    }
    doc.reveal = None;
    let sky = doc.add(Row::Environment, String::new(), "Dusk");
    assert_eq!(doc.reveal, Some(sky));
    let lanes = lanes::lanes(&doc, &doc.folds.clone());
    let holding: Vec<&lanes::Lane> = lanes
        .iter()
        .filter(|lane| lanes::holds(lane, sky))
        .collect();
    assert_eq!(holding.len(), 1, "{lanes:?}");
}
