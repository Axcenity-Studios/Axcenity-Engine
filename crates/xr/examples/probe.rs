//! Axcenity XR probe (phase XR2): connects to the headset through OpenXR,
//! says what it offers, records a few seconds and writes a solved take.
//!
//! ```text
//! cargo run --release -p axcenity-xr --features openxr --example xr-probe -- [seconds] [out.xrtake] [--mirror]
//! ```
//!
//! Defaults: 10 seconds, `local/xr/probe.xrtake`. The take is solved onto
//! the engine's human (`assets/characters/human/Humanoid.glb`), calibrated
//! from the first frame: stand straight and look ahead when it starts.
//! `--wait-hands` waits until both hands are tracked before the countdown.
//! `--eye-height 1.65` sizes the take by that standing eye height (metres)
//! instead of the recording's own. `--resolve <file.xrtake>` solves a take
//! file's recorded frames again (with `--mirror`, also mirrored) next to it.
//! `--mirror` also writes `<out>-mirrored.xrtake`: the same recording
//! mirrored, so a left-handed take becomes right-handed. `--headless`
//! connects without showing anything in the headset; otherwise a status
//! panel floats ahead of the wearer (the in-headset display's check).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use axcenity_anim::HumanoidMap;
use axcenity_assets::{ModelFormat, Pick, XrRecorded, XrTakeFile, load_models};
use std::sync::Arc;

use axcenity_xr::hud::{self, PanelView, Tone};
use axcenity_xr::openxr::{Offer, OpenXrHeadset, Options, Shown};
use axcenity_xr::{
    ALL_JOINTS, Gap, HandJoint, HandSide, Headset, Recorder, Replay, SolveOptions, Solver,
    TAKE_FRAME_RATE, TrackedFrame, prepare, solve, standing_eye_height, take_file,
};

const HUMAN: &str = "AxcenityHuman/Body";

fn main() {
    let mut mirror = false;
    let mut wait_hands = false;
    let mut eye_height = None;
    let mut resolve = None;
    let mut display = true;
    let mut args = Vec::new();
    let mut all = std::env::args().skip(1);
    while let Some(arg) = all.next() {
        match arg.as_str() {
            "--mirror" => mirror = true,
            "--wait-hands" => wait_hands = true,
            "--headless" => display = false,
            "--eye-height" => eye_height = all.next().and_then(|h| h.parse::<f32>().ok()),
            "--resolve" => resolve = all.next().map(PathBuf::from),
            flag if flag.starts_with("--") => {
                eprintln!("xr-probe: unknown option {flag}");
                std::process::exit(2);
            }
            _ => args.push(arg),
        }
    }
    let result = match resolve {
        // Solve a take file's recorded frames again, with today's solver
        // and these settings, next to it.
        Some(file) => resolve_file(&file, mirror, eye_height),
        None => {
            let mut args = args.into_iter();
            let seconds: f64 = args.next().and_then(|arg| arg.parse().ok()).unwrap_or(10.0);
            let out = args
                .next()
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("local/xr/probe.xrtake"));
            probe(seconds, &out, mirror, wait_hands, eye_height, display)
        }
    };
    if let Err(err) = result {
        eprintln!("xr-probe: {err}");
        std::process::exit(1);
    }
}

/// Solves `file`'s recorded frames again into `<file>-resolved.xrtake`
/// (and `<file>-resolved-mirrored.xrtake` with `mirror`).
fn resolve_file(file: &Path, mirror: bool, eye_height: Option<f32>) -> Result<(), String> {
    let bytes = std::fs::read(file).map_err(|err| format!("{}: {err}", file.display()))?;
    let take = XrTakeFile::from_bytes(&bytes).map_err(|err| err.to_string())?;
    let frames = Replay::from_file(&take)
        .map_err(|err| err.to_string())?
        .frames()
        .to_vec();
    let solver = human()?;
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    if let Some(height) = eye_height.or_else(|| standing_eye_height(&frames)) {
        println!("Standing eye height: {height:.2} m");
    }
    write(
        &solver,
        &frames,
        &take.recorded,
        false,
        eye_height,
        &file.with_file_name(format!("{stem}-resolved.xrtake")),
    )?;
    if mirror {
        write(
            &solver,
            &frames,
            &take.recorded,
            true,
            eye_height,
            &file.with_file_name(format!("{stem}-resolved-mirrored.xrtake")),
        )?;
    }
    Ok(())
}

fn yes(on: bool) -> &'static str {
    if on { "yes" } else { "no" }
}

fn probe(
    seconds: f64,
    out: &Path,
    mirror: bool,
    wait_hands: bool,
    eye_height: Option<f32>,
    display: bool,
) -> Result<(), String> {
    println!("Connecting to the OpenXR runtime...");
    let mut headset = OpenXrHeadset::connect_with(Options { display });
    let offer = wait_for_offer(&headset)?;
    println!(
        "Runtime:              {} {}",
        offer.runtime, offer.runtime_version
    );
    println!("Headset:              {}", offer.system);
    println!("Position tracking:    {}", yes(offer.position_tracking));
    println!("Hand tracking:        {}", yes(offer.hand_tracking));
    println!(
        "Body tracking:        {} (full body: {})",
        yes(offer.body_tracking),
        yes(offer.full_body_tracking)
    );
    println!("Passthrough:          {}", yes(offer.passthrough));
    println!("Hands + controllers:  {}", yes(offer.hands_and_controllers));
    println!("Extensions ({}):", offer.extensions.len());
    for extension in &offer.extensions {
        println!("  {extension}");
    }
    println!("Blend modes:          {}", offer.blend_modes.join(", "));
    for note in &offer.notes {
        println!("Note: {note}");
    }
    let status = headset.status();
    println!(
        "Shows in the headset: {:?}{}",
        status.display,
        status
            .display_note
            .map(|note| format!(" ({note})"))
            .unwrap_or_default()
    );
    let panel = |title: &str, tone: Tone, detail: String| {
        let picture = hud::draw_panel(&PanelView {
            title: title.to_owned(),
            tone,
            detail,
            hints: vec!["Axcenity XR probe".to_owned()],
            ..PanelView::default()
        });
        Shown {
            panel: Some(Arc::new(picture)),
            ..Shown::default()
        }
    };
    headset.show(panel("Connected", Tone::Normal, offer.system.clone()));

    println!("\nWaiting for the session (put the headset on)...");
    let waited = Instant::now();
    let mut last_state = String::new();
    loop {
        let status = headset.status();
        if status.state != last_state {
            println!("  session: {}", status.state);
            last_state = status.state.clone();
        }
        if let Some(err) = status.failed {
            return Err(err.to_string());
        }
        if status.running {
            break;
        }
        if waited.elapsed() > Duration::from_secs(120) {
            return Err("the session didn't start in 2 minutes".to_owned());
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    if wait_hands {
        wait_for_hands(&mut headset)?;
    }
    println!("\nStand straight and look ahead. Recording starts in 3 seconds...");
    for left in (1..=3).rev() {
        headset.show(panel(
            &format!("Recording in {left}"),
            Tone::Warning,
            "Stand straight and look ahead".to_owned(),
        ));
        std::thread::sleep(Duration::from_secs(1));
    }
    let _ = headset.poll();
    println!("Recording {seconds} s: move your head, arms, hands and fingers.");
    let mut recorder = Recorder::new();
    recorder.start();
    let started = Instant::now();
    let mut next_note = 1.0;
    while started.elapsed().as_secs_f64() < seconds {
        if let Some(frame) = recorder.poll(&mut headset) {
            let elapsed = started.elapsed().as_secs_f64();
            if elapsed >= next_note {
                println!("  {elapsed:4.1} s  {}", describe(&frame));
                headset.show(panel(
                    &format!("Recording {elapsed:.0} s of {seconds:.0}"),
                    Tone::Recording,
                    describe(&frame),
                ));
                next_note += 1.0;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    recorder.poll(&mut headset);
    let frames = recorder.stop();
    let status = headset.status();
    if let Some(note) = &status.display_note {
        println!("Display note: {note}");
    }
    drop(headset);

    report(&frames, seconds);
    println!(
        "Session state at the end: {} (focused: {})",
        status.state,
        yes(status.focused)
    );
    for (side, profile) in ["left", "right"].iter().zip(&status.profiles) {
        let profile = if profile.is_empty() { "none" } else { profile };
        println!("Controller layout {side}: {profile}");
    }
    if frames.is_empty() {
        return Err("no frames came through".to_owned());
    }

    let solver = human()?;
    let recorded = XrRecorded {
        runtime: offer.runtime.clone(),
        system: offer.system.clone(),
        target: "assets/characters/human/Humanoid.glb".to_owned(),
    };
    write(&solver, &frames, &recorded, false, eye_height, out)?;
    if mirror {
        let stem = out.file_stem().unwrap_or_default().to_string_lossy();
        write(
            &solver,
            &frames,
            &recorded,
            true,
            eye_height,
            &out.with_file_name(format!("{stem}-mirrored.xrtake")),
        )?;
    }
    Ok(())
}

/// Solves `frames` (mirrored first when `mirrored`) and writes the take
/// file to `out`.
fn write(
    solver: &Solver,
    frames: &[TrackedFrame],
    recorded: &XrRecorded,
    mirrored: bool,
    eye_height: Option<f32>,
    out: &Path,
) -> Result<(), String> {
    let name = if mirrored { "Probe mirrored" } else { "Probe" };
    let (take, settings) = solve(
        solver,
        name,
        frames,
        &SolveOptions {
            mirrored,
            eye_height,
            ..SolveOptions::default()
        },
        TAKE_FRAME_RATE,
    )
    .ok_or("no frame had the head tracked, so nothing to solve")?;
    let file = take_file(take, frames, recorded.clone(), &settings);
    if let Some(folder) = out.parent() {
        std::fs::create_dir_all(folder).map_err(|err| err.to_string())?;
    }
    std::fs::write(out, file.to_bytes()).map_err(|err| err.to_string())?;
    println!(
        "Wrote {} ({:.1} s at {} fps, calibrated scale {:.2}{}).",
        out.display(),
        file.take.duration,
        file.take.frame_rate,
        settings.calibration.scale,
        if mirrored { ", mirrored" } else { "" }
    );
    Ok(())
}

/// Waits (up to 5 minutes) for the runtime to answer: WiVRn answers once
/// the headset has joined it.
fn wait_for_offer(headset: &OpenXrHeadset) -> Result<Offer, String> {
    let waited = Instant::now();
    let mut told = false;
    loop {
        if let Some(offer) = headset.offer() {
            return Ok(offer);
        }
        if let Some(err) = headset.status().failed {
            return Err(err.to_string());
        }
        if !told && waited.elapsed() > Duration::from_secs(3) {
            println!(
                "  waiting for the runtime: connect the headset to it (in WiVRn, open the app on the headset)"
            );
            told = true;
        }
        if waited.elapsed() > Duration::from_secs(300) {
            return Err("the runtime didn't answer in 5 minutes".to_owned());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Waits (up to 5 minutes) until both hands have been tracked for a
/// second, so the wearer starts the recording by raising their hands.
fn wait_for_hands(headset: &mut OpenXrHeadset) -> Result<(), String> {
    println!("\nWaiting for both hands (up to 5 minutes): raise them in front of the headset.");
    let waited = Instant::now();
    let mut since: Option<Instant> = None;
    let mut note = Instant::now();
    while waited.elapsed() < Duration::from_secs(300) {
        for frame in headset.poll() {
            let both = frame.hands.iter().all(Option::is_some);
            since = match (both, since) {
                (true, None) => Some(Instant::now()),
                (true, kept) => kept,
                (false, _) => None,
            };
            if note.elapsed() > Duration::from_secs(10) {
                println!("  still waiting: {}", describe(&frame));
                note = Instant::now();
            }
        }
        if since.is_some_and(|start| start.elapsed() > Duration::from_secs(1)) {
            println!("Both hands tracked.");
            return Ok(());
        }
        if let Some(err) = headset.status().failed {
            return Err(err.to_string());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("both hands weren't tracked within 5 minutes".to_owned())
}

/// One line about a frame: head height and what each hand is.
fn describe(frame: &TrackedFrame) -> String {
    let head = frame.head.map_or("head lost".to_owned(), |head| {
        format!("head {:.2} m", head.position.y)
    });
    let hands: Vec<String> = HandSide::BOTH
        .iter()
        .map(|&side| {
            let name = match side {
                HandSide::Left => "left",
                HandSide::Right => "right",
            };
            if let Some(hand) = &frame.hands[side.index()] {
                let reach = hand
                    .position(HandJoint::IndexTip)
                    .distance(hand.position(HandJoint::Wrist));
                format!("{name} hand (index tip {:.0} cm from wrist)", reach * 100.0)
            } else if let Some(controller) = &frame.controllers[side.index()] {
                format!(
                    "{name} controller (trigger {:.2}, buttons {:#x})",
                    controller.trigger, controller.buttons
                )
            } else {
                format!("{name} lost")
            }
        })
        .collect();
    format!("{head}, {}", hands.join(", "))
}

fn report(frames: &[TrackedFrame], seconds: f64) {
    let count = frames.len();
    let share = |has: &dyn Fn(&TrackedFrame) -> bool| {
        if count == 0 {
            0.0
        } else {
            100.0 * frames.iter().filter(|frame| has(frame)).count() as f64 / count as f64
        }
    };
    println!(
        "\nFrames: {count} ({:.0} a second)",
        count as f64 / seconds.max(0.001)
    );
    println!(
        "  head tracked:        {:5.1} %",
        share(&|f| f.head.is_some())
    );
    for side in HandSide::BOTH {
        let s = side.index();
        let seen = share(&|f| f.hands[s].is_some_and(|hand| hand.trusted(ALL_JOINTS)));
        let there = share(&|f| f.hands[s].is_some());
        println!(
            "  {:<5} hand:          {there:5.1} % reported, {seen:5.1} % seen (the rest guessed)",
            side.name().to_lowercase()
        );
    }
    let (_, gaps) = prepare(frames, &[], &[]);
    if !gaps.is_empty() {
        let longest = gaps.iter().map(Gap::seconds).fold(0.0, f64::max);
        println!(
            "  hands lost {} times (longest {longest:.1} s); the take blends over them",
            gaps.len()
        );
    }
    println!(
        "  body:                {:5.1} % (legs {:5.1} %, estimated on a Quest)",
        share(&|f| f.body.is_some()),
        share(&|f| f.body.is_some_and(|body| body.has_legs()))
    );
    println!(
        "  left controller:     {:5.1} %",
        share(&|f| f.controllers[0].is_some())
    );
    println!(
        "  right controller:    {:5.1} %",
        share(&|f| f.controllers[1].is_some())
    );
}

/// The engine's own human (CC0), as the solver's target.
fn human() -> Result<Solver, String> {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/characters/human/Humanoid.glb");
    let bytes = std::fs::read(&file).map_err(|err| format!("{}: {err}", file.display()))?;
    let picks = [Pick::Objects(vec![HUMAN.to_owned()])];
    let models = load_models(&bytes, Path::new("."), ModelFormat::Gltf, &picks)
        .map_err(|err| err.to_string())?;
    let rig = models
        .first()
        .and_then(|model| model.rig.clone())
        .ok_or("the human has no rig")?;
    let rig = rig.as_ref().clone();
    let map = HumanoidMap::detect(&rig.bones);
    Solver::new(rig, map).map_err(|err| format!("{err:?}"))
}
