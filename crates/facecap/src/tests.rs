use std::path::PathBuf;

use glam::{Quat, Vec2, Vec3};

use crate::detect::{self, ANCHORS};
use crate::geometry::fit_similarity;
use crate::picture::{Picture, Region, level_angle};
use crate::{BLENDSHAPE_NAMES, BLENDSHAPE_POINTS, Tracker, TrackerOptions, blendshape, models};

/// The models folder for tests that run the models, from
/// `AXCENITY_FACE_MODELS`; `None` (the test passes without checking) when
/// it isn't set, since the models are never in the repository.
fn models_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("AXCENITY_FACE_MODELS")?);
    models::installed(&dir).then_some(dir)
}

#[test]
fn the_face_finder_has_896_anchors_in_two_grids() {
    let anchors = detect::anchors();
    assert_eq!(anchors.len(), ANCHORS);
    // First grid: 16 × 16 cells, two anchors each.
    assert_eq!(anchors[0], Vec2::splat(0.5 / 16.0));
    assert_eq!(anchors[1], anchors[0]);
    assert_eq!(anchors[2], Vec2::new(1.5 / 16.0, 0.5 / 16.0));
    // Second grid: 8 × 8 cells, six anchors each.
    assert_eq!(anchors[512], Vec2::splat(0.5 / 8.0));
    assert_eq!(anchors[517], anchors[512]);
    assert_eq!(anchors[518], Vec2::new(1.5 / 8.0, 0.5 / 8.0));
    assert_eq!(anchors[895], Vec2::splat(7.5 / 8.0));
}

#[test]
fn a_level_line_needs_no_turn_and_a_tilted_one_turns_clockwise() {
    assert_eq!(level_angle(Vec2::ZERO, Vec2::X), 0.0);
    // The far eye lower on screen (y runs down): a clockwise turn.
    let a = level_angle(Vec2::ZERO, Vec2::new(1.0, 1.0));
    assert!((a - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
    let region = Region {
        center: Vec2::new(100.0, 50.0),
        size: Vec2::splat(20.0),
        rotation: a,
    };
    // The crop's own x axis then runs along that tilted line.
    let along = region.to_picture(Vec2::new(1.0, 0.5)) - region.center;
    assert!((along.normalize() - Vec2::new(1.0, 1.0).normalize()).length() < 1e-5);
}

#[test]
fn a_crop_maps_pixel_corners_as_googles_runner_does() {
    // 4 × 2 picture, each pixel's red = 10 × its column, green = its row.
    let rgb: Vec<u8> = (0..2)
        .flat_map(|row| (0..4).flat_map(move |col| [col * 10, row, 0]))
        .collect();
    let picture = Picture::new(4, 2, &rgb).unwrap();
    let whole = Region::whole(&picture);
    assert_eq!(whole.size, Vec2::splat(4.0));
    let crop = whole.crop(&picture, 4, 0.0, 255.0);
    let at = |row: usize, col: usize| &crop[(row * 4 + col) * 3..(row * 4 + col) * 3 + 3];
    // The square overhangs the picture by a row above and below: the
    // crop's rows 1 and 2 are the picture's rows 0 and 1, pixel for pixel.
    assert_eq!(at(0, 2), &[0.0; 3]);
    assert_eq!(at(1, 2), &[20.0, 0.0, 0.0]);
    assert_eq!(at(2, 3), &[30.0, 1.0, 0.0]);
    assert_eq!(at(3, 0), &[0.0; 3]);
    assert!(Picture::new(4, 3, &rgb).is_none());
}

#[test]
fn the_head_fit_finds_a_known_turn_size_and_place() {
    let points: Vec<Vec3> = (0..40)
        .map(|i| {
            let t = i as f32 * 0.7;
            Vec3::new(t.sin() * 6.0, t.cos() * 8.0, (t * 1.3).sin() * 3.0)
        })
        .collect();
    let rotation = Quat::from_euler(glam::EulerRot::YXZ, 0.4, -0.2, 0.1);
    let (scale, translation) = (13.0, Vec3::new(640.0, -360.0, 20.0));
    let pose = fit_similarity(
        points
            .iter()
            .map(|&p| (p, rotation * (p * scale) + translation, 1.0)),
    )
    .unwrap();
    assert!(pose.rotation.angle_between(rotation) < 1e-4, "{pose:?}");
    assert!((pose.scale - scale).abs() < 1e-3);
    assert!((pose.translation - translation).length() < 1e-2);
    let p = points[7];
    assert!((pose.unplace(pose.place(p)) - p).length() < 1e-4);
}

#[test]
fn only_the_pinned_model_download_is_taken() {
    assert!(models::check(b"not the models").is_err());
    let wrong = vec![0u8; models::BUNDLE_SIZE as usize];
    assert!(models::check(&wrong).is_err());
    let dir = std::env::temp_dir().join(format!("facecap-unpack-{}", std::process::id()));
    assert!(models::unpack(b"not a zip", &dir).is_err());
    assert!(!models::installed(&dir));
}

#[test]
fn the_face_weights_are_apples_shape_names_after_neutral() {
    assert_eq!(BLENDSHAPE_NAMES[0], "_neutral");
    assert_eq!(blendshape("jawOpen"), Some(25));
    assert_eq!(blendshape("eyeBlinkLeft"), Some(9));
    // The weights model reads the irises' ten points last.
    assert_eq!(
        BLENDSHAPE_POINTS[136..],
        [468, 469, 470, 471, 472, 473, 474, 475, 476, 477]
    );
    assert!(BLENDSHAPE_POINTS.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn the_models_load_and_find_no_face_in_a_blank_picture() {
    let Some(dir) = models_dir() else { return };
    let mut tracker = Tracker::open(&dir, TrackerOptions::default()).unwrap();
    assert!(tracker.canonical().points.len() >= 468);
    let grey = vec![128u8; 320 * 240 * 3];
    let picture = Picture::new(320, 240, &grey).unwrap();
    assert!(tracker.track(&picture).unwrap().is_none());
}

mod solving {
    use std::collections::BTreeMap;

    use glam::{Quat, Vec2};

    use crate::calibrate::{Calibration, Prompt, Signals};
    use crate::filter::{OneEuro, Smoothing};
    use crate::measure::Measures;
    use crate::solve::{self, Solver, SolverOptions};

    /// A typical neutral face's measures (from the test video's first
    /// still stretch).
    fn neutral() -> Measures {
        Measures {
            eye_open: [0.3, 0.3],
            brow_height: [1.6, 1.6],
            brow_inner: [1.3, 1.3],
            brow_inner_in: [0.9, 0.9],
            jaw_drop: 10.0,
            lip_gap: 0.02,
            mouth_width: 5.0,
            corner_up: [0.1, 0.1],
            corner_out: [2.5, 2.5],
            ..Measures::default()
        }
    }

    fn signals(m: &Measures) -> Signals {
        Signals::from_measures(m, &[0.0; 52])
    }

    fn still() -> SolverOptions {
        SolverOptions {
            eyes: Smoothing::OFF,
            brows: Smoothing::OFF,
            mouth: Smoothing::OFF,
            gaze: Smoothing::OFF,
            head: Smoothing::OFF,
            dead_zone: 0.0,
            ..SolverOptions::default()
        }
    }

    #[test]
    fn every_solved_control_is_one_of_the_engines_face_controls() {
        // Added on the facial expressions branch, not yet on main.
        const COMING: [&str; 2] = ["Lip_Roll_Lower", "Lip_Roll_Upper"];
        let ours: Vec<&str> = axcenity_core::face::FACE_CONTROLS
            .iter()
            .map(|c| c.name)
            .collect();
        for name in solve::controls() {
            assert!(
                ours.contains(&name) || COMING.contains(&name),
                "{name} isn't a face control"
            );
        }
    }

    #[test]
    fn the_neutral_face_solves_to_all_zero() {
        let m = neutral();
        let cal = Calibration::from_neutral(signals(&m), Quat::IDENTITY);
        let mut solver = Solver::new(cal, still());
        let s = solver.solve_signals(&signals(&m), &m, Quat::IDENTITY, 1.0, 1.0 / 30.0);
        for (name, v) in &s.controls {
            assert!(v.abs() < 1e-5, "{name} is {v}");
        }
        assert!(s.lips_sealed);
        assert!(s.gaze[0].length() < 1e-4);
    }

    #[test]
    fn a_calibrated_full_move_reads_one_and_half_way_reads_a_half() {
        let n = neutral();
        let mut up = n;
        up.brow_height = [2.4, 2.4];
        let mut cal = Calibration::from_neutral(signals(&n), Quat::IDENTITY);
        cal.prompts = BTreeMap::from([(Prompt::BrowsUp, signals(&up))]);
        let mut solver = Solver::new(cal, still());
        let mut half = n;
        half.brow_height = [2.0, 1.6];
        let s = solver.solve_signals(&signals(&half), &half, Quat::IDENTITY, 1.0, 1.0 / 30.0);
        assert!(
            (s.get("Brow_Raise_Right").unwrap() - 0.5).abs() < 0.02,
            "{s:?}"
        );
        assert_eq!(s.get("Brow_Raise_Left"), Some(0.0));
        assert_eq!(s.get("Brow_Lower_Right"), Some(0.0));
    }

    #[test]
    fn a_squint_in_a_smile_does_not_read_as_a_blink() {
        let n = neutral();
        let mut smile = n;
        smile.eye_open = [0.2, 0.2];
        smile.corner_up = [0.7, 0.7];
        let mut weights = [0.0f32; 52];
        for w in ["eyeSquintLeft", "eyeSquintRight"] {
            weights[crate::blendshape(w).unwrap()] = 0.8;
        }
        let smile_signals = Signals::from_measures(&smile, &weights);
        let mut cal = Calibration::from_neutral(signals(&n), Quat::IDENTITY);
        cal.prompts = BTreeMap::from([(Prompt::Smile, smile_signals.clone())]);
        let mut solver = Solver::new(cal, still());
        let s = solver.solve_signals(&smile_signals, &smile, Quat::IDENTITY, 1.0, 1.0 / 30.0);
        // The fit holds small moves back a little (its prior), so a full
        // squint reads a little under 1.
        assert!(s.get("Blink_Left").unwrap() < 0.1, "{s:?}");
        assert!(
            (s.get("Mouth_Smile_Left").unwrap() - 1.0).abs() < 0.06,
            "{s:?}"
        );
        assert!(s.get("Eye_Squint_Left").unwrap() > 0.7, "{s:?}");
        // A real blink still closes the eye.
        let mut shut = n;
        shut.eye_open = [0.03, 0.03];
        let mut blink = [0.0f32; 52];
        for w in ["eyeBlinkLeft", "eyeBlinkRight"] {
            blink[crate::blendshape(w).unwrap()] = 0.7;
        }
        let s = solver.solve_signals(
            &Signals::from_measures(&shut, &blink),
            &shut,
            Quat::IDENTITY,
            1.0,
            1.0 / 30.0,
        );
        assert!(s.get("Blink_Left").unwrap() > 0.95);
    }

    #[test]
    fn eyes_turned_to_the_performers_left_look_left_and_a_mirror_swaps_it() {
        let n = neutral();
        let mut look = n;
        // asin(0.4 × 1.25) = 30°.
        look.iris = [Vec2::new(0.4, 0.0); 2];
        let cal = Calibration::from_neutral(signals(&n), Quat::IDENTITY);
        let mut solver = Solver::new(cal.clone(), still());
        let s = solver.solve_signals(&signals(&look), &look, Quat::IDENTITY, 1.0, 1.0 / 30.0);
        assert!((s.gaze[0].x - 30.0).abs() < 0.01);
        assert!((s.get("Eye_Look_Left").unwrap() - 1.0).abs() < 1e-3);
        assert_eq!(s.get("Eye_Look_Right"), Some(0.0));
        let mut mirror = Solver::new(
            cal,
            SolverOptions {
                mirror: true,
                ..still()
            },
        );
        let s = mirror.solve_signals(&signals(&look), &look, Quat::IDENTITY, 1.0, 1.0 / 30.0);
        assert!((s.get("Eye_Look_Right").unwrap() - 1.0).abs() < 1e-3);
        assert!((s.gaze[1].x + 30.0).abs() < 0.01);
    }

    #[test]
    fn the_head_turn_is_measured_from_the_neutral_head() {
        let n = neutral();
        let rest = Quat::from_rotation_x(0.2);
        let cal = Calibration::from_neutral(signals(&n), rest);
        let mut solver = Solver::new(cal, still());
        let turned = rest * Quat::from_rotation_y(0.3);
        let s = solver.solve_signals(&signals(&n), &n, turned, 1.0, 1.0 / 30.0);
        assert!(s.head.angle_between(Quat::from_rotation_y(0.3)) < 1e-4);
    }

    #[test]
    fn a_lost_face_holds_then_eases_back_to_neutral() {
        let n = neutral();
        let open = jaw_open(&n);
        let cal = Calibration::from_neutral(signals(&n), Quat::IDENTITY);
        let mut solver = Solver::new(cal, still());
        let mut weights = [0.0f32; 52];
        weights[crate::blendshape("jawOpen").unwrap()] = 0.8;
        let open_signals = Signals::from_measures(&open, &weights);
        let s = solver.solve_signals(&open_signals, &open, Quat::IDENTITY, 1.0, 1.0 / 30.0);
        let full = s.get("Jaw_Open").unwrap();
        assert!(full > 0.95, "{s:?}");
        let held = solver.solve(None, 0.3);
        assert!(!held.found);
        assert_eq!(held.get("Jaw_Open"), Some(full));
        let gone = solver.solve(None, 1.0);
        assert_eq!(gone.get("Jaw_Open"), Some(0.0));
        assert_eq!(gone.confidence, 0.0);
    }

    /// A typical open jaw: the chin drops, the lips part, and the mouth's
    /// corners go down with the jaw.
    fn jaw_open(n: &Measures) -> Measures {
        let mut open = *n;
        open.jaw_drop += 3.0;
        open.lip_gap += 2.5;
        open.corner_up = n.corner_up.map(|c| c - 0.8);
        open.mouth_width -= 0.3;
        open
    }

    #[test]
    fn an_open_jaw_is_not_also_read_as_a_smile_or_a_frown() {
        let n = neutral();
        let mut half = jaw_open(&n);
        // Half way, and a calibrated smile that lifts the corners.
        half.jaw_drop -= 1.5;
        half.lip_gap -= 1.25;
        half.corner_up = n.corner_up.map(|c| c - 0.4);
        half.mouth_width += 0.15;
        let mut smile = n;
        smile.corner_up = n.corner_up.map(|c| c + 0.6);
        smile.mouth_width += 1.0;
        let mut cal = Calibration::from_neutral(signals(&n), Quat::IDENTITY);
        cal.prompts.insert(Prompt::Smile, signals(&smile));
        cal.prompts.insert(Prompt::JawOpen, signals(&jaw_open(&n)));
        let mut solver = Solver::new(cal, still());
        let s = solver.solve_signals(&signals(&half), &half, Quat::IDENTITY, 1.0, 1.0 / 30.0);
        assert!((s.get("Jaw_Open").unwrap() - 0.5).abs() < 0.03, "{s:?}");
        for c in ["Mouth_Smile_Left", "Mouth_Frown_Left", "Mouth_Frown_Right"] {
            assert!(s.get(c).unwrap() < 0.03, "{c}: {s:?}");
        }
    }

    #[test]
    fn the_head_turns_drift_is_learned_and_taken_out() {
        use crate::calibrate::TurnDrift;
        let n = neutral();
        let rest = Quat::from_rotation_x(0.05);
        // The brows seem to rise as the head pitches (a tracker artefact).
        let at = |yaw: f32, pitch: f32| {
            let mut m = n;
            m.brow_height = n.brow_height.map(|b| b + 0.8 * pitch + 0.3 * yaw * yaw);
            (
                signals(&m),
                rest * Quat::from_euler(glam::EulerRot::YXZ, yaw, pitch, 0.0),
            )
        };
        let frames: Vec<_> = (0..60)
            .map(|k| {
                let t = k as f32 / 60.0 * std::f32::consts::TAU;
                at(0.4 * t.sin(), 0.25 * (2.0 * t).sin())
            })
            .collect();
        let mut cal = Calibration::from_neutral(signals(&n), rest);
        cal.turn = TurnDrift::fit(&frames, rest);
        assert!(cal.turn.is_some());
        let (turned, head) = at(0.3, 0.2);
        let back = cal.without_turn(&turned, head);
        let i = Signals::index("brow_height_left").unwrap();
        assert!((back.0[i] - n.brow_height[1]).abs() < 0.03, "{}", back.0[i]);
        let mut solver = Solver::new(cal, still());
        let mut m = n;
        m.brow_height = n.brow_height.map(|b| b + 0.8 * 0.2 + 0.3 * 0.09);
        let s = solver.solve_signals(&turned, &m, head, 1.0, 1.0 / 30.0);
        assert!(s.get("Brow_Raise_Left").unwrap() < 0.03, "{s:?}");
        // Too little turning teaches nothing.
        assert!(TurnDrift::fit(&frames[..10], rest).is_none());
    }

    #[test]
    fn the_calibrator_takes_each_prompts_settled_face_and_learns_the_head_turn() {
        use crate::calibrate::{CalibrationStep, Calibrator};
        let n = neutral();
        let mut smile = n;
        smile.corner_up = n.corner_up.map(|c| c + 0.6);
        let dt = 1.0 / 30.0;
        let mut c = Calibrator::with(vec![Prompt::Smile, Prompt::TurnHead]);
        // Neutral, with the first second still settling from a smile.
        for k in 0..90 {
            let m = if k < 30 { smile } else { n };
            c.take_signals(signals(&m), Quat::IDENTITY, dt);
        }
        assert!(matches!(
            c.step(),
            CalibrationStep::Hold {
                prompt: Prompt::Smile,
                ..
            }
        ));
        // The smile, coming in over its first second.
        for k in 0..90 {
            let mut m = smile;
            if k < 20 {
                m = n;
            }
            c.take_signals(signals(&m), Quat::IDENTITY, dt);
        }
        // The head turning round with a still face.
        let mut step = c.step();
        let mut k = 0;
        while matches!(step, CalibrationStep::Hold { .. }) {
            let t = k as f32 / 60.0;
            let head = Quat::from_euler(
                glam::EulerRot::YXZ,
                0.4 * t.sin(),
                0.25 * (1.7 * t).sin(),
                0.0,
            );
            step = c.take_signals(signals(&n), head, dt);
            k += 1;
        }
        assert_eq!(step, CalibrationStep::Finished);
        assert!(!c.turn_missed());
        let cal = c.calibration().unwrap();
        assert_eq!(cal.neutral, signals(&n));
        assert_eq!(cal.prompts[&Prompt::Smile], signals(&smile));
        assert!(cal.turn.is_some());
    }

    #[test]
    fn a_calibration_keeps_through_saving() {
        let n = neutral();
        let mut cal = Calibration::from_neutral(signals(&n), Quat::from_rotation_x(0.1));
        cal.prompts.insert(Prompt::Smile, signals(&n));
        cal.turn = Some(crate::calibrate::TurnDrift(vec![
            [0.5, 0.25, 0.0, 0.0, 0.0];
            71
        ]));
        let text = serde_json::to_string(&cal).unwrap();
        let back: Calibration = serde_json::from_str(&text).unwrap();
        assert_eq!(back.prompts.len(), 1);
        assert_eq!(back.neutral, cal.neutral);
        assert!(back.neutral_head.angle_between(cal.neutral_head) < 1e-6);
        assert_eq!(back.turn, cal.turn);
    }

    #[test]
    fn the_one_euro_filter_steadies_a_still_value_and_follows_a_fast_one() {
        let s = Smoothing {
            min_cutoff: 1.0,
            beta: 1.0,
        };
        let mut f = OneEuro::default();
        f.filter(0.0, 1.0 / 30.0, s);
        let shimmer = f.filter(0.02, 1.0 / 30.0, s);
        assert!(shimmer < 0.005, "{shimmer}");
        let mut f = OneEuro::default();
        f.filter(0.0, 1.0 / 30.0, s);
        let mut v = 0.0;
        for _ in 0..3 {
            v = f.filter(1.0, 1.0 / 30.0, s);
        }
        assert!(v > 0.8, "{v}");
    }
}
