//! What the engine actually plays (Phase 52): each test runs it on a
//! backend that renders Kira's output into memory, so the buses, effects
//! and zones are heard, not just set up.

use axcenity_core::EnumItem;
use kira::Frame;
use kira::backend::Renderer;
use kira::sound::static_sound::StaticSoundSettings;

use super::*;

const RATE: u32 = 48_000;
/// Frames Kira renders at a time.
const BLOCK: usize = 128;

/// A backend with no device: it renders when the test asks.
struct Capture {
    renderer: Option<Renderer>,
}

impl Backend for Capture {
    type Settings = ();
    type Error = ();

    fn setup(_settings: (), _internal_buffer_size: usize) -> Result<(Self, u32), ()> {
        Ok((Self { renderer: None }, RATE))
    }

    fn start(&mut self, renderer: Renderer) -> Result<(), ()> {
        self.renderer = Some(renderer);
        Ok(())
    }
}

/// One game's audio with nothing to play it on, and the world it plays.
struct Rig {
    engine: AudioEngine<Capture>,
    world: World,
    assets: Assets,
}

impl Rig {
    fn new() -> Self {
        // The rain's recordings, which the game decodes on a thread of
        // their own, here before anything plays.
        crate::rain_beds::RainBeds::wait();
        let mut engine = AudioEngine::<Capture>::with_backend(()).unwrap();
        engine.decoded.insert(NOISE.to_owned(), noise());
        engine.decoded.insert(STEPS.to_owned(), steps());
        Self {
            engine,
            world: World::new(),
            assets: Assets::default(),
        }
    }

    /// One frame of the host: the engine catches up with the world.
    fn sync(&mut self) {
        let mut update = AudioUpdate::default();
        self.engine.sync(&self.world, &self.assets, &mut update);
        assert!(update.errors.is_empty(), "{:?}", update.errors);
    }

    /// Syncs, then plays `seconds` (in whole blocks, so none is lost) and
    /// returns the left channel.
    fn play(&mut self, seconds: f64) -> Vec<f32> {
        self.sync();
        let frames = (seconds * f64::from(RATE)) as usize;
        let renderer = self.engine.manager.backend_mut().renderer.as_mut().unwrap();
        let mut out = Vec::with_capacity(frames);
        let mut buffer = vec![0.0; BLOCK * 2];
        while out.len() < frames {
            renderer.on_start_processing();
            renderer.process(&mut buffer, 2);
            out.extend(buffer.chunks(2).map(|frame| frame[0]));
        }
        out
    }

    fn add(&mut self, class: ClassName, name: &str, parent: InstanceId) -> InstanceId {
        let id = self.world.create(class).unwrap();
        self.world.set_name(id, name).unwrap();
        self.world.set_parent(id, Some(parent)).unwrap();
        id
    }

    fn set(&mut self, id: InstanceId, name: &str, value: Value) {
        self.world.set_property(id, name, value).unwrap();
    }

    /// A looping Sound of `sound_id`, playing through `group`.
    fn sound(&mut self, sound_id: &str, group: Option<InstanceId>) -> InstanceId {
        let workspace = self.world.workspace();
        let sound = self.add(ClassName::Sound, sound_id, workspace);
        self.set(sound, "SoundId", Value::String(sound_id.to_owned()));
        self.set(sound, "Looped", Value::Bool(true));
        self.set(sound, "Playing", Value::Bool(true));
        self.set(sound, "SoundGroup", Value::Instance(group));
        sound
    }

    /// Master, with Music and SFX inside it, in SoundService.
    fn master_music_sfx(&mut self) -> [InstanceId; 3] {
        let service = self.world.sound_service();
        let master = self.add(ClassName::SoundGroup, "Master", service);
        let music = self.add(ClassName::SoundGroup, "Music", master);
        let sfx = self.add(ClassName::SoundGroup, "SFX", master);
        [master, music, sfx]
    }
}

const NOISE: &str = "test/noise";
const STEPS: &str = "test/steps";

/// Repeatable white noise, from a small linear congruential generator.
fn noise_samples(frames: usize, seed: u32) -> Vec<f32> {
    let mut state = seed;
    (0..frames)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32 * 1.0 - 0.5
        })
        .collect()
}

fn data(samples: Vec<f32>) -> StaticSoundData {
    StaticSoundData {
        sample_rate: RATE,
        frames: samples.into_iter().map(Frame::from_mono).collect(),
        settings: StaticSoundSettings::default(),
        slice: None,
    }
}

/// A second of noise: bright, with plenty above any low-pass cutoff.
fn noise() -> StaticSoundData {
    data(noise_samples(RATE as usize, 7))
}

/// Footsteps: a 30 ms scuff of noise every half second, silence between.
const STEP_PERIOD: usize = RATE as usize / 2;
const STEP_LENGTH: usize = RATE as usize * 30 / 1000;

fn steps() -> StaticSoundData {
    let scuff = noise_samples(STEP_LENGTH, 11);
    data(
        (0..STEP_PERIOD)
            .map(|i| scuff.get(i).copied().unwrap_or(0.0))
            .collect(),
    )
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len().max(1) as f32).sqrt()
}

/// How bright: the loudness of the change from each sample to the next,
/// which is mostly the highs.
fn brightness(samples: &[f32]) -> f32 {
    let steps: Vec<f32> = samples.windows(2).map(|pair| pair[1] - pair[0]).collect();
    rms(&steps)
}

#[test]
fn group_volumes_multiply_down_the_tree_and_by_the_master_volume() {
    let mut rig = Rig::new();
    let [master, _, sfx] = rig.master_music_sfx();
    rig.sound(NOISE, Some(sfx));
    let full = rms(&rig.play(0.3)[BLOCK * 4..]);
    assert!(full > 0.1, "noise plays through SFX and Master: {full}");

    rig.set(master, "Volume", Value::Number(0.5));
    let half = rms(&rig.play(0.3)[BLOCK * 4..]);
    rig.set(sfx, "Volume", Value::Number(0.5));
    let quarter = rms(&rig.play(0.3)[BLOCK * 4..]);
    assert!((half / full - 0.5).abs() < 0.05, "{half} vs {full}");
    assert!((quarter / full - 0.25).abs() < 0.05, "{quarter} vs {full}");

    rig.world.set_master_volume(0.0);
    let silent = rms(&rig.play(0.3)[BLOCK * 4..]);
    assert!(silent < 1e-4, "master volume 0 is silent: {silent}");
}

#[test]
fn silenced_audio_plays_nothing_until_let_go_of_even_as_the_world_updates() {
    let mut rig = Rig::new();
    let [_, _, sfx] = rig.master_music_sfx();
    rig.sound(NOISE, Some(sfx));
    let full = rms(&rig.play(0.3)[BLOCK * 4..]);
    assert!(full > 0.1, "noise plays: {full}");

    // A phone app sent to the background.
    rig.engine.set_silenced(true);
    let silent = rms(&rig.play(0.3)[BLOCK * 4..]);
    assert!(
        silent < 1e-4,
        "silenced, though the world still says full volume: {silent}"
    );

    rig.engine.set_silenced(false);
    let back = rms(&rig.play(0.3)[BLOCK * 4..]);
    assert!(
        (back / full - 1.0).abs() < 0.1,
        "back at full volume: {back} vs {full}"
    );
}

#[test]
fn a_low_pass_on_the_music_group_dulls_the_music_while_it_is_enabled() {
    let mut rig = Rig::new();
    let [_, music, _] = rig.master_music_sfx();
    rig.sound(NOISE, Some(music));
    let clear = brightness(&rig.play(0.3)[BLOCK * 4..]);

    // The pause menu's low-pass, off until the menu opens.
    let low = rig.add(ClassName::LowPassSoundEffect, "PauseMuffle", music);
    rig.set(low, "Cutoff", Value::Number(600.0));
    rig.set(low, "Enabled", Value::Bool(false));
    let off = brightness(&rig.play(0.3)[BLOCK * 8..]);
    assert!(
        (off / clear - 1.0).abs() < 0.2,
        "an effect that's off changes nothing: {off} vs {clear}"
    );

    rig.set(low, "Enabled", Value::Bool(true));
    let samples = rig.play(0.3);
    let dull = brightness(&samples[BLOCK * 8..]);
    assert!(dull < clear / 4.0, "the highs are cut: {dull} vs {clear}");
    assert!(rms(&samples[BLOCK * 8..]) > 0.02, "the music still plays");

    rig.set(low, "Enabled", Value::Bool(false));
    let again = brightness(&rig.play(0.3)[BLOCK * 8..]);
    assert!(
        again > clear * 0.8,
        "closing the menu brings it back: {again}"
    );
}

#[test]
fn walking_into_a_cave_fades_reverb_in_on_footsteps_and_out_on_leaving() {
    let mut rig = Rig::new();
    let workspace = rig.world.workspace();
    let cave = rig.add(ClassName::ReverbZone, "Cave", workspace);
    rig.set(
        cave,
        "Position",
        Value::Vector3(Vector3::new(100.0, 0.0, 0.0)),
    );
    rig.set(
        cave,
        "ReverbType",
        Value::EnumItem(EnumItem {
            enum_name: "ReverbType".to_owned(),
            item: "Cave".to_owned(),
        }),
    );
    rig.set(cave, "FadeTime", Value::Number(0.5));
    let steps = rig.sound(STEPS, None);
    rig.set(steps, "Spatial", Value::Bool(true));

    // The camera and the footsteps move together.
    let mut played = 0;
    let mut walk_to = |rig: &mut Rig, x: f32, seconds: f64| -> f32 {
        let at = Vector3::new(x, 0.0, 0.0);
        rig.engine
            .set_listener(Listener::from_view(at, Vector3::default()));
        rig.set(
            steps,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, -2.0)),
        );
        let samples = rig.play(seconds);
        // The tail: what's heard between steps, from 100 ms after each.
        let tail: Vec<f32> = samples
            .iter()
            .enumerate()
            .filter(|(i, _)| (played + i) % STEP_PERIOD > RATE as usize / 10)
            .map(|(_, sample)| *sample)
            .collect();
        played += samples.len();
        rms(&tail)
    };

    let outside = walk_to(&mut rig, 0.0, 1.0);
    assert!(outside < 1e-4, "no reverb outside: {outside}");

    let fading_in = walk_to(&mut rig, 100.0, 0.25);
    let inside = walk_to(&mut rig, 100.0, 1.5);
    assert!(inside > 0.002, "the cave rings on between steps: {inside}");
    assert!(
        fading_in < inside,
        "it blends in over FadeTime: {fading_in} then {inside}"
    );

    walk_to(&mut rig, 0.0, 0.5);
    let left = walk_to(&mut rig, 0.0, 5.0);
    assert!(
        left < inside / 20.0,
        "it fades out on leaving: {left} vs {inside}"
    );
}

/// Paul's Overgrown Street audit (2026-12-06): a stone room sounded like
/// the open air unless someone placed a ReverbZone. The room reverb the
/// host hears (`sim::Acoustics`) rings on between steps; a zone the
/// listener is in still wins; and a change too small to hear isn't faded
/// to again.
#[test]
fn the_room_round_the_listener_rings_and_a_zone_still_wins() {
    let mut rig = Rig::new();
    let steps = rig.sound(STEPS, None);
    rig.set(steps, "Spatial", Value::Bool(true));
    rig.set(
        steps,
        "Position",
        Value::Vector3(Vector3::new(0.0, 0.0, -2.0)),
    );
    let mut played = 0;
    let mut tail = |rig: &mut Rig, seconds: f64| -> f32 {
        let samples = rig.play(seconds);
        let between: Vec<f32> = samples
            .iter()
            .enumerate()
            .filter(|(i, _)| (played + i) % STEP_PERIOD > RATE as usize / 10)
            .map(|(_, sample)| *sample)
            .collect();
        played += samples.len();
        rms(&between)
    };
    let open = tail(&mut rig, 1.0);
    assert!(open < 1e-4, "no reverb in the open: {open}");

    let stone = Reverb {
        decay_time: 1.6,
        density: 0.9,
        dry_level: 0.0,
        wet_level: -2.0,
    };
    rig.engine.auto_reverb = Some((stone, 1.0));
    tail(&mut rig, 0.5);
    let room = tail(&mut rig, 1.5);
    assert!(room > 0.002, "the room rings on between steps: {room}");
    assert_eq!(rig.engine.zone.reverb, stone);

    // A hair longer isn't worth a new fade.
    let near = Reverb {
        decay_time: 1.65,
        ..stone
    };
    rig.engine.auto_reverb = Some((near, 1.0));
    rig.sync();
    assert_eq!(rig.engine.zone.reverb, stone);

    // A ReverbZone the listener is in wins.
    let zone = rig.add(ClassName::ReverbZone, "Hall", rig.world.workspace());
    rig.sync();
    assert_eq!(rig.engine.zone.zone, Some(zone));
    assert_eq!(rig.engine.zone.reverb, Reverb::preset("Room"));

    // Out in the open again, it fades out.
    rig.world.destroy(zone).unwrap();
    rig.engine.auto_reverb = None;
    tail(&mut rig, 1.5);
    let gone = tail(&mut rig, 3.0);
    assert!(gone < room / 20.0, "it fades out: {gone} vs {room}");
}

/// Paul's building acoustics ask (2026-12-23): footsteps in the tiled
/// bathroom ring like the bathroom, heard from the dry hall. A Sound the
/// host found in another room (`sim::Acoustics::sound_rooms`) takes that
/// room's reverb in place of the listener's, and the listener's back once
/// it's left out; a ReverbZone the listener is in still wins.
#[test]
fn a_sound_in_another_room_rings_like_that_room() {
    let mut rig = Rig::new();
    let steps = rig.sound(STEPS, None);
    rig.set(steps, "Spatial", Value::Bool(true));
    rig.set(
        steps,
        "Position",
        Value::Vector3(Vector3::new(0.0, 0.0, -2.0)),
    );
    let mut played = 0;
    let mut tail = |rig: &mut Rig, seconds: f64| -> f32 {
        let samples = rig.play(seconds);
        let between: Vec<f32> = samples
            .iter()
            .enumerate()
            .filter(|(i, _)| (played + i) % STEP_PERIOD > RATE as usize / 10)
            .map(|(_, sample)| *sample)
            .collect();
        played += samples.len();
        rms(&between)
    };
    let dry = tail(&mut rig, 1.0);
    assert!(dry < 1e-4, "the hall is dry: {dry}");

    let tiles = Reverb {
        decay_time: 1.6,
        density: 0.9,
        dry_level: 0.0,
        wet_level: -2.0,
    };
    rig.engine.sound_reverbs = HashMap::from([(steps, tiles)]);
    tail(&mut rig, 0.5);
    let bathroom = tail(&mut rig, 1.5);
    assert!(
        bathroom > 0.002,
        "the steps ring like the bathroom: {bathroom}"
    );
    // The listener's own room stays as it was.
    assert_eq!(rig.engine.zone.blend, 0.0);

    // A ReverbZone the listener is in wins.
    let zone = rig.add(ClassName::ReverbZone, "Hall", rig.world.workspace());
    rig.sync();
    assert_eq!(rig.engine.sounds[&steps].room, None);
    rig.world.destroy(zone).unwrap();
    rig.sync();
    assert_eq!(rig.engine.sounds[&steps].room, Some(tiles));

    // In the same room again, it fades back to the hall's.
    rig.engine.sound_reverbs.clear();
    tail(&mut rig, 1.5);
    let gone = tail(&mut rig, 3.0);
    assert!(gone < bathroom / 20.0, "back to dry: {gone} vs {bathroom}");
}

/// Paul's Overgrown Street audit (2026-12-06): the forest's ambience was
/// the same indoors as out. An `Outdoors` bed is whole out of doors, and
/// in a shut room quieter and duller; through a doorway between the two.
#[test]
fn an_outdoor_bed_is_dulled_indoors_and_comes_in_through_the_door() {
    let mut rig = Rig::new();
    let bed = rig.sound(NOISE, None);
    rig.set(bed, "Outdoors", Value::Bool(true));
    let heard = |rig: &mut Rig, share: f32, way: Vector3| -> (f32, f32) {
        rig.engine.outside = Outside::new(share, way);
        rig.play(0.2);
        let samples = rig.play(0.3);
        (rms(&samples), brightness(&samples))
    };
    let up = Vector3::new(0.0, 1.0, 0.0);
    let (open, open_bright) = heard(&mut rig, 1.0, up);
    let (shut, shut_bright) = heard(&mut rig, 0.0, up);
    // The rig hears the left ear: a door on the left comes in on it, one
    // on the right mostly in the other ear.
    let (door, door_bright) = heard(&mut rig, 0.0625, Vector3::new(-1.0, 0.2, 0.0));
    let (right, _) = heard(&mut rig, 0.0625, Vector3::new(1.0, 0.2, 0.0));
    eprintln!(
        "open {open} {open_bright}, door {door} {door_bright}, right {right}, shut {shut} {shut_bright}"
    );
    assert!(open > 0.05, "heard out of doors: {open}");
    assert!(shut < open / 2.0, "quieter shut in: {shut} vs {open}");
    assert!(shut_bright < open_bright / 2.0, "duller shut in");
    assert!(shut < door && door < open, "a door lets some in: {door}");
    assert!(shut_bright < door_bright && door_bright < open_bright);
    assert!(
        right < door * 0.7,
        "from the door's side: {right} vs {door}"
    );
    // It carries no room reverb.
    assert!(rig.engine.sounds[&bed].zone.is_none());
}

/// Paul (2026-12-24): out of doors the ambience sounded "like I am
/// inside". Kira folds a spatialized track's two ears into one, so a
/// stereo bed was one sound from overhead. Out of doors it now keeps both
/// ears; shut in it's one sound from the openings, as before.
#[test]
fn an_outdoor_bed_keeps_its_stereo_out_of_doors() {
    let mut rig = Rig::new();
    let wide = "test/wide";
    let (left, right) = (
        noise_samples(RATE as usize, 3),
        noise_samples(RATE as usize, 5),
    );
    rig.engine.decoded.insert(
        wide.to_owned(),
        StaticSoundData {
            frames: left
                .into_iter()
                .zip(right)
                .map(|(left, right)| Frame { left, right })
                .collect(),
            ..noise()
        },
    );
    let bed = rig.sound(wide, None);
    rig.set(bed, "Outdoors", Value::Bool(true));
    let alike = |rig: &mut Rig, share: f32| {
        rig.engine.outside = Outside::new(share, Vector3::new(0.0, 1.0, 0.0));
        rig.play_stereo(0.2);
        let (left, right) = rig.play_stereo(0.3);
        correlation(&left, &right)
    };
    let open = alike(&mut rig, 1.0);
    let shut = alike(&mut rig, 0.0);
    eprintln!("open {open}, shut {shut}");
    assert!(open.abs() < 0.2, "both ears their own: {open}");
    assert!(shut > 0.95, "one sound shut in: {shut}");
}

#[test]
fn the_mixer_meters_each_group_and_solo_silences_the_rest() {
    let mut rig = Rig::new();
    let [master, music, sfx] = rig.master_music_sfx();
    rig.sound(NOISE, Some(music));
    rig.play(0.2);
    let levels = rig.engine.take_levels();
    assert!(levels.groups[&music] > 0.1, "{levels:?}");
    assert!(levels.groups[&master] > 0.1);
    assert_eq!(levels.groups[&sfx], 0.0);
    assert!(levels.master > 0.1);

    rig.engine.monitor.soloed.insert(sfx);
    let soloed = rms(&rig.play(0.3)[BLOCK * 4..]);
    assert!(soloed < 1e-4, "soloing SFX leaves out Music: {soloed}");
    rig.engine.monitor.soloed.clear();
    rig.engine.monitor.muted.insert(music);
    let muted = rms(&rig.play(0.3)[BLOCK * 4..]);
    assert!(muted < 1e-4, "muted: {muted}");
    rig.engine.monitor.muted.clear();
    assert!(rms(&rig.play(0.3)[BLOCK * 4..]) > 0.1);
}

#[test]
fn adding_an_effect_rebuilds_the_bus_and_the_music_carries_on() {
    let mut rig = Rig::new();
    let [_, music, _] = rig.master_music_sfx();
    let sound = rig.sound(NOISE, Some(music));
    rig.play(0.4);
    let before = rig.engine.sounds[&sound].handle.position();
    rig.add(ClassName::EqualizerSoundEffect, "Eq", music);
    let samples = rig.play(0.1);
    assert!(rms(&samples[BLOCK * 2..]) > 0.05, "still playing");
    let after = rig.engine.sounds[&sound].handle.position();
    assert!(after >= before, "from where it was: {before} then {after}");
}

/// A spatial noise Sound `distance` units in front of the listener, rolling
/// off from 10 units to 110 by `mode`.
fn noise_ahead(rig: &mut Rig, mode: &str) -> InstanceId {
    let sound = rig.sound(NOISE, None);
    rig.set(sound, "Spatial", Value::Bool(true));
    rig.set(sound, "RollOffMinDistance", Value::Number(10.0));
    rig.set(sound, "RollOffMaxDistance", Value::Number(110.0));
    rig.set(
        sound,
        "RollOffMode",
        Value::EnumItem(EnumItem {
            enum_name: "RollOffMode".to_owned(),
            item: mode.to_owned(),
        }),
    );
    sound
}

/// Moves `sound` `distance` units ahead, lets the volume glide there, then
/// returns what's heard.
fn heard_at(rig: &mut Rig, sound: InstanceId, distance: f32) -> Vec<f32> {
    rig.set(
        sound,
        "Position",
        Value::Vector3(Vector3::new(0.0, 0.0, -distance)),
    );
    rig.play(0.2);
    rig.play(0.3)
}

#[test]
fn each_roll_off_mode_is_heard_at_its_curve_s_volume() {
    for mode in mix::ROLL_OFF_MODES {
        let mut rig = Rig::new();
        let sound = noise_ahead(&mut rig, mode);
        let near = rms(&heard_at(&mut rig, sound, 5.0));
        assert!(near > 0.05, "{mode} plays close up: {near}");
        for distance in [20.0, 60.0, 100.0] {
            let far = rms(&heard_at(&mut rig, sound, distance));
            let expected = mix::RollOff::named(mode).gain(distance, 10.0, 110.0);
            assert!(
                (far / near - expected).abs() < 0.02 + expected * 0.05,
                "{mode} at {distance}: {} vs {expected}",
                far / near
            );
        }
        let past = rms(&heard_at(&mut rig, sound, 200.0));
        assert!(past < 1e-4, "{mode} is silent past the max: {past}");
    }
}

/// A Sound heard round a corner through a doorway (`sim::Occlusion`'s
/// `heard_from`) is heard from there: as far off as the way round is.
#[test]
fn a_sound_heard_through_a_doorway_is_heard_from_the_way_round() {
    let mut rig = Rig::new();
    let sound = noise_ahead(&mut rig, "Inverse");
    let near = rms(&heard_at(&mut rig, sound, 10.0));
    // The way round through the door is twice as long (straight ahead,
    // so both ears hear it alike).
    rig.engine
        .heard_from
        .insert(sound, Vector3::new(0.0, 0.0, -20.0));
    let round = rms(&heard_at(&mut rig, sound, 10.0));
    assert!(
        (round / near - 0.5).abs() < 0.1,
        "half as loud at twice the way: {round} vs {near}"
    );
    rig.engine.heard_from.clear();
    let back = rms(&heard_at(&mut rig, sound, 10.0));
    assert!((back / near - 1.0).abs() < 0.1, "{back} vs {near}");
}

#[test]
fn a_wall_between_makes_a_sound_quieter_and_duller() {
    let mut rig = Rig::new();
    let sound = noise_ahead(&mut rig, "Inverse");
    let open = heard_at(&mut rig, sound, 5.0);
    let (open_rms, open_bright) = (rms(&open), brightness(&open));

    rig.engine.walls.insert(sound, 1.0);
    let walled = heard_at(&mut rig, sound, 5.0);
    let (walled_rms, walled_bright) = (rms(&walled), brightness(&walled));
    assert!(
        walled_rms < open_rms * 0.5,
        "half as loud, less the highs: {walled_rms} vs {open_rms}"
    );
    assert!(
        walled_bright / walled_rms < open_bright / open_rms * 0.6,
        "duller: {} vs {}",
        walled_bright / walled_rms,
        open_bright / open_rms
    );

    rig.engine.walls.insert(sound, 3.0);
    let thick = rms(&heard_at(&mut rig, sound, 5.0));
    assert!(thick < walled_rms * 0.5, "more walls, quieter: {thick}");

    rig.engine.walls.clear();
    let clear = rms(&heard_at(&mut rig, sound, 5.0));
    assert!(
        (clear / open_rms - 1.0).abs() < 0.1,
        "it opens up again: {clear} vs {open_rms}"
    );
}

#[test]
fn the_decoded_sounds_memory_is_their_samples() {
    let rig = Rig::new();
    let used = rig.engine.memory();
    assert_eq!(used.count, 2);
    // A second of noise and half a second of steps, two f32s a frame.
    let frames = RATE as usize + STEP_PERIOD;
    assert_eq!(used.bytes, frames * 8);
}

/// A 16-bit mono WAV file of `samples` at [`RATE`].
fn wav(samples: &[f32]) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&((sample * 32767.0) as i16).to_le_bytes());
    }
    out
}

/// G1: a Toolbox preview plays a file's bytes on their own, is heard, and
/// stops when asked or at its end; a file that isn't sound says so.
#[test]
fn a_file_plays_on_its_own_until_it_ends_or_is_stopped() {
    let mut rig = Rig::new();
    let noise = noise_samples(RATE as usize / 4, 3);
    rig.engine.play_file("birds.wav", wav(&noise)).unwrap();
    assert!(rig.engine.file_playing());
    let heard = rig.play(0.1);
    assert!(rms(&heard) > 0.05, "heard: {}", rms(&heard));
    rig.engine.stop_file();
    rig.play(0.05);
    assert!(!rig.engine.file_playing());
    // Played to its end, it stops by itself.
    rig.engine.play_file("birds.wav", wav(&noise)).unwrap();
    rig.play(0.5);
    assert!(!rig.engine.file_playing());
    let err = rig.engine.play_file("page.html", b"<html>".to_vec());
    assert!(matches!(err, Err(AudioError::Decode { .. })), "{err:?}");
    assert!(!rig.engine.file_playing());
}

/// A sound played at a place (a footstep, `SoundAction::PlayAt`).
fn play_at(rig: &mut Rig, x: f32, volume: f64, group: Option<InstanceId>) {
    let action = SoundAction::PlayAt {
        sound_id: NOISE.to_owned(),
        // Ahead, so both ears hear it alike (`play` returns the left).
        position: Vector3::new(0.0, 0.0, -x),
        volume,
        speed: 1.0,
        min_distance: 5.0,
        max_distance: 60.0,
        group,
        walls: 0.0,
        struck: None,
        reverb: None,
    };
    let (world, assets) = (&rig.world, &rig.assets);
    rig.engine.apply(action, world, assets).unwrap();
}

#[test]
fn a_sound_played_at_a_place_fades_with_distance_follows_its_group_and_ends() {
    let mut rig = Rig::new();
    rig.engine
        .set_listener(Listener::from_view(Vector3::default(), Vector3::default()));

    play_at(&mut rig, 2.0, 1.0, None);
    let near = rms(&rig.play(0.25));
    assert!(near > 0.05, "heard close by: {near}");

    // Twice the min distance away is half as loud (Inverse roll-off).
    let _ = rig.play(1.0);
    play_at(&mut rig, 10.0, 1.0, None);
    let farther = rms(&rig.play(0.25));
    let _ = rig.play(1.0);
    assert!(
        (farther / near - 0.5).abs() < 0.1,
        "half as loud at twice the min distance: {farther} vs {near}"
    );

    // Out of earshot, nothing plays at all.
    let _ = rig.play(1.0);
    play_at(&mut rig, 80.0, 1.0, None);
    assert!(rig.engine.one_shots.is_empty());
    assert!(rms(&rig.play(0.25)) < 1e-4);

    // Through a SoundGroup, at the group's volume.
    let service = rig.world.sound_service();
    let quiet = rig.add(ClassName::SoundGroup, "Footsteps", service);
    rig.set(quiet, "Volume", Value::Number(0.25));
    rig.sync();
    play_at(&mut rig, 2.0, 1.0, Some(quiet));
    let grouped = rms(&rig.play(0.25));
    assert!(
        (grouped / near - 0.25).abs() < 0.06,
        "at the group's volume: {grouped} vs {near}"
    );

    // Each plays to its end and is let go.
    let _ = rig.play(1.0);
    rig.sync();
    assert!(rig.engine.one_shots.is_empty());
    assert!(rms(&rig.play(0.25)) < 1e-4);
}

/// A step behind a wall (`SoundAction::PlayAt`'s `walls`, which the host's
/// `sim::hear_one_shots` fills in) is quieter and duller, as a spatial
/// Sound behind one is.
#[test]
fn a_sound_played_behind_walls_is_quieter_and_duller() {
    let mut rig = Rig::new();
    rig.engine
        .set_listener(Listener::from_view(Vector3::default(), Vector3::default()));
    let step = |rig: &mut Rig, walls: f32| {
        let action = SoundAction::PlayAt {
            sound_id: NOISE.to_owned(),
            position: Vector3::new(0.0, 0.0, -2.0),
            volume: 1.0,
            speed: 1.0,
            min_distance: 5.0,
            max_distance: 60.0,
            group: None,
            walls,
            struck: None,
            reverb: None,
        };
        let (world, assets) = (&rig.world, &rig.assets);
        rig.engine.apply(action, world, assets).unwrap();
        let heard = rig.play(0.25);
        let _ = rig.play(1.0);
        heard
    };
    let open = step(&mut rig, 0.0);
    let walled = step(&mut rig, 1.0);
    let (open_rms, walled_rms) = (rms(&open), rms(&walled));
    assert!(
        walled_rms < open_rms * 0.6,
        "a wall halves it: {walled_rms} vs {open_rms}"
    );
    // Brightness for its loudness: the highs it keeps.
    let (open_highs, walled_highs) = (
        brightness(&open) / open_rms,
        brightness(&walled) / walled_rms,
    );
    assert!(
        walled_highs < open_highs * 0.7,
        "and takes off the highs: {walled_highs} vs {open_highs}"
    );
}

/// A gunshot 100 m off (`FirearmService:PlayShot`) is heard about 0.29 s
/// after it's fired, and duller than one close by: the air takes the highs.
#[test]
fn a_far_sound_arrives_late_and_dulled_by_the_air() {
    let mut rig = Rig::new();
    rig.engine
        .set_listener(Listener::from_view(Vector3::default(), Vector3::default()));
    let metres = |m: f32| m * mix::UNITS_PER_METRE;
    let shot = |rig: &mut Rig, at: f32| {
        let action = SoundAction::PlayAt {
            sound_id: NOISE.to_owned(),
            position: Vector3::new(at, 0.0, 0.0),
            volume: 1.0,
            speed: 1.0,
            min_distance: 5.0,
            max_distance: 10_000.0,
            group: None,
            walls: 0.0,
            struck: None,
            reverb: None,
        };
        let (world, assets) = (&rig.world, &rig.assets);
        rig.engine.apply(action, world, assets).unwrap();
    };
    shot(&mut rig, metres(2.0));
    let close = rig.play(0.1);
    let _ = rig.play(1.0);

    shot(&mut rig, metres(100.0));
    let heard = rig.play(0.5);
    let first = heard
        .iter()
        .position(|s| s.abs() > 1e-5)
        .unwrap_or(heard.len());
    let arrived = first as f64 / f64::from(RATE);
    assert!((0.27..0.31).contains(&arrived), "heard after {arrived} s");
    let far = &heard[first..(first + RATE as usize / 10).min(heard.len())];
    // Brightness for its loudness, as it's quieter far off too.
    let tone = |x: &[f32]| brightness(x) / rms(x).max(1e-9);
    assert!(
        tone(far) < 0.8 * tone(&close),
        "duller far off: {} vs {}",
        tone(far),
        tone(&close)
    );
}

#[test]
fn a_crowd_of_footsteps_keeps_only_the_newest_playing() {
    let mut rig = Rig::new();
    for _ in 0..MOST_ONE_SHOTS + 5 {
        play_at(&mut rig, 1.0, 0.1, None);
    }
    assert_eq!(rig.engine.one_shots.len(), MOST_ONE_SHOTS);
}

/// Paul's Overgrown Street feedback (2026-12-07): no rain, snow, wind or
/// thunder to hear. The weather plays on its own track, from nothing but
/// how hard each layer is.
fn weather_heard(rig: &mut Rig, layers: WeatherLayers, seconds: f64) -> Vec<f32> {
    rig.engine.weather = layers;
    // Let the layers glide in first.
    rig.play(2.0);
    rig.play(seconds)
}

#[test]
fn clear_weather_plays_nothing() {
    let mut rig = Rig::new();
    let samples = weather_heard(&mut rig, WeatherLayers::default(), 0.3);
    assert!(rig.engine.weather_bed.is_none());
    assert_eq!(rms(&samples), 0.0);
}

#[test]
fn rain_is_a_bright_hiss_that_grows_and_wind_is_a_low_rush() {
    let mut rig = Rig::new();
    let mut hear = |rain: f32, snow: f32, wind: f32| {
        let samples = weather_heard(
            &mut rig,
            WeatherLayers {
                rain,
                snow,
                wind,
                ..WeatherLayers::default()
            },
            1.0,
        );
        (rms(&samples), brightness(&samples))
    };
    let (drizzle, _) = hear(0.2, 0.0, 0.0);
    let (rain, rain_bright) = hear(1.0, 0.0, 0.0);
    let (snow, _) = hear(0.0, 1.0, 0.0);
    let (breeze, _) = hear(0.0, 0.0, 0.3);
    let (gale, gale_bright) = hear(0.0, 0.0, 1.0);
    let (calm, _) = hear(0.0, 0.0, 0.0);
    eprintln!(
        "drizzle {drizzle}, rain {rain} {rain_bright}, snow {snow}, breeze {breeze}, gale {gale} {gale_bright}, calm {calm}"
    );
    assert!(drizzle > 0.004 && rain > drizzle * 1.5, "rain grows");
    // Paul (2026-12-24): a downpour was "really loud and overwhelming",
    // 0.077 here. Now about 8 dB (A-weighted) less.
    assert!(
        rain < 0.035,
        "a downpour under the game, not over it: {rain}"
    );
    assert!(
        snow > 0.003 && snow < drizzle,
        "falling snow is a faint hush"
    );
    assert!(breeze > 0.005 && gale > breeze * 2.0, "wind grows");
    assert!(
        gale_bright / gale < rain_bright / rain / 3.0,
        "wind is lower than rain"
    );
    assert!(calm < 0.001, "and it all fades away: {calm}");
}

#[test]
fn thunder_rolls_in_after_its_delay_and_a_near_one_cracks_first() {
    let mut rig = Rig::new();
    let mut clap = |near: f32| {
        rig.engine.strikes.push(Strike {
            delay: 0.5,
            strength: 1.0,
            near,
            way: [0.0, 1.0],
        });
        let before = rig.play(0.45);
        let onset = rig.play(0.15);
        let roll = rig.play(1.0);
        // Let it die away before the next.
        let after = rig.play(7.0);
        (
            rms(&before),
            brightness(&onset) / rms(&onset).max(1e-6),
            rms(&roll),
            brightness(&roll) / rms(&roll).max(1e-6),
            rms(&after[after.len() - 4800..]),
        )
    };
    let (far_before, far_onset, far_roll, far_tone, far_end) = clap(0.0);
    let (near_before, near_onset, near_roll, near_tone, near_end) = clap(1.0);
    eprintln!(
        "far {far_before} {far_onset} {far_roll} {far_tone} {far_end}; near {near_before} {near_onset} {near_roll} {near_tone} {near_end}"
    );
    assert!(
        far_before < 1e-4 && near_before < 1e-4,
        "silent till it comes"
    );
    assert!(
        far_roll > 0.02 && near_roll > far_roll,
        "a roll, louder near"
    );
    assert!(
        near_tone < 0.2 && far_tone < near_tone,
        "low, darker far off"
    );
    assert!(near_onset > far_onset * 3.0, "a near one cracks");
    assert!(far_end < 1e-3 && near_end < 1e-3, "and it dies away");
}

#[test]
fn weather_is_dulled_indoors_like_an_outdoor_bed() {
    let mut rig = Rig::new();
    let rain = WeatherLayers {
        rain: 1.0,
        ..WeatherLayers::default()
    };
    let up = Vector3::new(0.0, 1.0, 0.0);
    rig.engine.outside = Outside::new(1.0, up);
    let open = weather_heard(&mut rig, rain, 0.5);
    rig.engine.outside = Outside::new(0.0, up);
    let shut = weather_heard(&mut rig, rain, 0.5);
    let (open_bright, shut_bright) = (brightness(&open), brightness(&shut));
    eprintln!(
        "open {} {open_bright}, shut {} {shut_bright}",
        rms(&open),
        rms(&shut)
    );
    assert!(rms(&shut) < rms(&open) / 1.6, "quieter shut in");
    assert!(shut_bright < open_bright / 4.0, "duller shut in");
    // But clearly heard: indoors a downpour is the roof and walls drumming
    // (2026-12-24: with the hiss alone the walls let almost nothing
    // through, 0.0015; 2026-12-25, Paul: through two walls it was still
    // "not really" heard, a rumble of 0.008 with almost no mids, 0.0003).
    assert!(
        rms(&shut) > rms(&open) / 3.0,
        "the roof drums: {}",
        rms(&shut)
    );
    assert!(
        shut_bright > open_bright / 20.0,
        "not only a rumble: {shut_bright}"
    );
    assert!(lows(&shut) > 0.5, "muffled: {}", lows(&shut));
}

/// How much of `samples` is low rumble, under about 250 Hz: the share of
/// its loudness a low-pass there keeps.
fn lows(samples: &[f32]) -> f32 {
    let a = 1.0 - (-std::f32::consts::TAU * 250.0 / RATE as f32).exp();
    let mut low = [0.0f32; 2];
    let lowpassed: Vec<f32> = samples
        .iter()
        .map(|&sample| {
            low[0] += a * (sample - low[0]);
            low[1] += a * (low[0] - low[1]);
            low[1]
        })
        .collect();
    rms(&lowpassed) / rms(samples).max(1e-9)
}

/// How alike the two ears are, -1 to 1: 1 is one sound in both.
fn correlation(left: &[f32], right: &[f32]) -> f32 {
    let dot: f32 = left.iter().zip(right).map(|(l, r)| l * r).sum();
    dot / (rms(left) * rms(right) * left.len() as f32).max(1e-9)
}

/// Paul (2026-12-24): out of doors the rain "sounds like I am inside". It
/// was a low rumble (most of it under 250 Hz, as rain on a roof sounds from
/// under it) and one sound folded into both ears from overhead. Out of
/// doors it's now mostly bright hiss and wide, each ear hearing its own
/// drops; shut in it narrows to one sound from the openings' side.
#[test]
fn rain_out_of_doors_is_wide_and_bright_and_narrows_shut_in() {
    let mut rig = Rig::new();
    rig.engine
        .set_listener(Listener::from_view(Vector3::default(), Vector3::default()));
    let downpour = WeatherLayers {
        rain: 1.0,
        ..WeatherLayers::default()
    };
    rig.engine.weather = downpour;
    rig.engine.outside = Outside::new(1.0, Vector3::new(0.0, 1.0, 0.0));
    rig.play_stereo(2.0);
    let (left, right) = rig.play_stereo(1.0);
    let (open_lows, open_alike) = (lows(&left), correlation(&left, &right));
    eprintln!("open: lows {open_lows}, alike {open_alike}");
    assert!(open_lows < 0.3, "mostly hiss, little rumble: {open_lows}");
    assert!(open_alike < 0.6, "wide, not one sound: {open_alike}");

    // Shut in, with the door to the listener's right.
    rig.engine.outside = Outside::new(0.0, Vector3::new(1.0, 0.0, 0.0));
    rig.play_stereo(2.0);
    let (left, right) = rig.play_stereo(1.0);
    let shut_alike = correlation(&left, &right);
    let toward = 20.0 * (rms(&right) / rms(&left)).log10();
    eprintln!("shut: alike {shut_alike}, right over left {toward} dB");
    assert!(shut_alike > 0.95, "one sound: {shut_alike}");
    assert!(toward > 3.0, "from the door's side: {toward} dB");
}

#[test]
fn weather_plays_through_a_sound_group_named_weather() {
    let mut rig = Rig::new();
    let service = rig.world.sound_service();
    let group = rig.add(ClassName::SoundGroup, "Weather", service);
    let rain = WeatherLayers {
        rain: 1.0,
        ..WeatherLayers::default()
    };
    let loud = rms(&weather_heard(&mut rig, rain, 0.5));
    rig.set(group, "Volume", Value::Number(0.25));
    let quiet = rms(&weather_heard(&mut rig, rain, 0.5));
    assert_eq!(rig.engine.weather_bed.as_ref().unwrap().group, Some(group));
    assert!(quiet < loud * 0.4, "{quiet} vs {loud}");
}

impl Rig {
    /// Plays `seconds` and returns both channels.
    fn play_stereo(&mut self, seconds: f64) -> (Vec<f32>, Vec<f32>) {
        self.sync();
        let frames = (seconds * f64::from(RATE)) as usize;
        let renderer = self.engine.manager.backend_mut().renderer.as_mut().unwrap();
        let (mut left, mut right) = (Vec::new(), Vec::new());
        let mut buffer = vec![0.0; BLOCK * 2];
        while left.len() < frames {
            renderer.on_start_processing();
            renderer.process(&mut buffer, 2);
            for frame in buffer.chunks(2) {
                left.push(frame[0]);
                right.push(frame[1]);
            }
        }
        (left, right)
    }
}

/// A spatial Sound to one side is clearly in that ear: walking past the
/// spatial sample's bells barely moved them at Kira's default strength
/// (11 dB at the side, a few as they passed). Straight ahead it's even.
#[test]
fn a_sound_to_one_side_is_much_louder_in_that_ear() {
    let right_over_left = |x: f32, z: f32| {
        let mut rig = Rig::new();
        rig.engine
            .set_listener(Listener::from_view(Vector3::default(), Vector3::default()));
        let sound = noise_ahead(&mut rig, "Inverse");
        rig.set(sound, "Position", Value::Vector3(Vector3::new(x, 0.0, z)));
        rig.play_stereo(0.2);
        let (left, right) = rig.play_stereo(0.3);
        20.0 * (rms(&right) / rms(&left)).log10()
    };
    let side = right_over_left(10.0, 0.0);
    assert!(side > 15.0, "to the right: {side} dB");
    let left = right_over_left(-10.0, 0.0);
    assert!(left < -15.0, "to the left: {left} dB");
    let half = right_over_left(7.07, -7.07);
    assert!(half > 7.0 && half < side, "45 degrees right: {half} dB");
    let ahead = right_over_left(0.0, -10.0);
    assert!(ahead.abs() < 0.5, "ahead: {ahead} dB");
}
