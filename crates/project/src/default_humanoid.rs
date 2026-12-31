//! The default humanoid (`docs/research/default-humanoid.md`, stage HD3):
//! the human base's default body (`assets/characters/human/Humanoid.glb`,
//! MakeHuman's, made by `default_model.py`) and the starter animations,
//! built into the engine, so a project can have it without importing
//! anything. [`add_default_humanoid`] writes its model,
//! its starter animations (clips linked to the glTF animation file's takes
//! and a state machine) and a `Character` prefab into a project; New
//! Project's character templates set that prefab as
//! `StarterPlayer.StarterCharacter`, and Insert > Character places one.
//! [`default_character`] builds the prefab's Instances.
//!
//! The character is a Model holding an invisible `HumanoidRootPart` (the
//! body the controller measures, walks and collides with: 0.60 m across and
//! 5 units tall, 1 unit = 0.35 m) and the visible MeshPart `Body`, welded
//! to it and not colliding, whose Animator plays the state machine. The
//! Humanoid plays the Idle, Walk, Run, Jump and Fall states as it moves,
//! and Land when it comes down standing still.

use super::*;
use axcenity_core::{Value, Vector3};
use axcenity_platform::fs::PathExt as _;

/// The model, in a project.
pub const DEFAULT_HUMANOID_MODEL_PATH: &str = "assets/models/Humanoid/Humanoid.glb";
/// The starter animations (a glTF file of takes), in a project.
pub const DEFAULT_HUMANOID_ANIMATIONS_PATH: &str = "assets/models/Humanoid/HumanoidAnimations.glb";
/// The folder of its clips and state machine, in a project.
pub const DEFAULT_HUMANOID_CLIPS_FOLDER: &str = "assets/animations/Humanoid";
/// Its state machine, in a project.
pub const DEFAULT_HUMANOID_STATE_MACHINE_PATH: &str =
    "assets/animations/Humanoid/Humanoid.statemachine.json";
/// The prefab of the whole character, in a project: what
/// `StarterPlayer.StarterCharacter` names in a new character template.
pub const DEFAULT_CHARACTER_PREFAB_PATH: &str = "assets/prefabs/Character.prefab.json";

/// The default humanoid's model (`Humanoid.glb`): the human base's
/// default body in its underwear, with its face's control shapes and no
/// others. What a character is drawn as before its description is
/// applied, and where a project has no character library.
pub static DEFAULT_HUMANOID_MODEL: &[u8] =
    include_bytes!("../../../assets/characters/human/Humanoid.glb");

/// The default character's sockets (Attachments in its `Body` that follow
/// a bone, `anim`'s sockets) and their bones: an accessory with an
/// Attachment of the same name inside the `Body` hangs from it.
pub const HUMANOID_SOCKETS: [(&str, &str); 7] = [
    ("HeadSocket", "Head"),
    ("BackSocket", "UpperChest"),
    ("HipsSocket", "Hips"),
    ("LeftHandSocket", "LeftHand"),
    ("RightHandSocket", "RightHand"),
    ("LeftFootSocket", "LeftFoot"),
    ("RightFootSocket", "RightFoot"),
];

/// Its 114 starter animations (`HumanoidAnimations.glb`): the 84 takes of
/// Quaternius's Universal Animation Library (CC0), baked onto this
/// skeleton (`assets/characters/human/mocap.py`), its walk and jog again
/// with root motion, a natural jump, fall and landing made from its own
/// (`assets/characters/human/jump_natural.py`, 2026-12-25), its walk,
/// jog and crouched walk played backward (`walk_back.py`, 2026-12-26),
/// the stops from a jog (`jog_stop.py`), a vault at a run (`vault.py`,
/// 2026-12-29), a roll out of a high landing (`land_roll.py`), hanging
/// from a ledge, going along it (`hang.py`) and pulling up from it
/// (`pull_up.py`), a brisk walk (`brisk_walk.py`, 2026-12-30), stepping
/// over a box at a walk (`step_vault.py`, 2026-12-31), a boxer's stance and guard (`fight_stance.py`), punches
/// (`punches.py`), and a shoulder charge and a fall onto the back
/// (`body_blows.py`) and getting up from it with the hands in, a boxer struck (`hit_reactions.py`,
/// `contact_reactions.py`), and the stance eased between exchanges (`stance_breath.py`).
/// `assets/characters/human/README.md` lists every step.
pub static DEFAULT_HUMANOID_ANIMATIONS: &[u8] =
    include_bytes!("../../../assets/characters/human/HumanoidAnimations.glb");

/// Units per metre: the 1.75 m humanoid is 5 units tall, as Axcenity's
/// characters are.
pub const STUDS_PER_METRE: f32 = axcenity_core::units::UNITS_PER_METRE as f32;

/// The model's box in its file (metres, glTF axes: Y up, facing +Z), its
/// A-posed hands out to the sides. A test checks it against the file.
pub(crate) const MODEL_MIN: [f32; 3] = [-0.6672, 0.0, -0.1042];
pub(crate) const MODEL_MAX: [f32; 3] = [0.6672, 1.75, 0.2133];

/// The root part's size in units: 0.30 m round (the spec's capsule radius)
/// and 5 units tall.
pub const ROOT_PART_SIZE: [f32; 3] = [0.6 * STUDS_PER_METRE, 5.0, 0.6 * STUDS_PER_METRE];

/// A state of the default state machine: its name, the take it plays,
/// its speed and what it does at its end.
struct State {
    name: &'static str,
    take: &'static str,
    speed: f64,
    end: End,
}

#[derive(Clone, Copy, PartialEq)]
enum End {
    /// Goes round.
    Loops,
    /// Holds its last frame (a pose to stay in: an aim, lying dead).
    Holds,
    /// Goes back to Idle.
    ReturnsToIdle,
    /// Goes on to the state named, the one the library made the take to
    /// lead into or to be played from: the last frame of `Jump` is the
    /// first of `Fall`, `SitDown` ends seated as `Sit` starts, and a
    /// pistol shot starts and ends in the pistol stance, not in Idle.
    /// Measured on 2026-11-25: every such pair is within 13 degrees a bone
    /// and 3 mm at the hips, but the spell's cast (23 degrees from its
    /// stance) and the sword's attack (23 mm).
    GoesTo(&'static str),
}

impl End {
    /// The state it goes to when its take has played, if it goes to one.
    fn next(self) -> Option<&'static str> {
        match self {
            End::Loops | End::Holds => None,
            End::ReturnsToIdle => Some("Idle"),
            End::GoesTo(state) => Some(state),
        }
    }
}

/// What the library's forward takes cover on the ground, metres a second
/// (`mocap.SPEEDS`, its own root motion): the jog that the `Run` take is,
/// its sprint and its crouched walk.
const JOG_SPEED: f64 = 5.36;
const SPRINT_SPEED: f64 = 8.25;
const CROUCH_WALK_SPEED: f64 = 0.75;
/// The library's own walk, metres a second (`Stroll`, below).
const STROLL_SPEED: f64 = 0.97;
/// The brisk walk's, the Natural preset's `WalkSpeed` (5 units a second;
/// `brisk_walk.py`), and the speed the walk turns into a jog from, units
/// a second (about 2.1 m a second, as a person's does).
const BRISK_WALK_SPEED: f64 = 1.75;
const JOG_FROM: f64 = 6.0;
/// Units per metre, as a `f64` for the speeds below.
const STUDS: f64 = axcenity_core::units::UNITS_PER_METRE;

/// The default state machine's states. Walk and Run play the Run and
/// Sprint takes, a little faster, so the feet keep up with the
/// controller's default `WalkSpeed` (16 units a second) and `RunSpeed`
/// (32): the Run take covers 5.36 m a second (15.3 units), Sprint 8.25 m
/// (23.6 units). The library's own walk (0.97 m a second) is `Stroll`.
/// After the states the Humanoid and Insert > Character play come one for
/// every other take of the file, so each can be played by name. A state
/// whose take doesn't loop says where it goes when the take has played
/// ([`End`]).
const STATES: [State; 115] = {
    use End::*;
    const fn s(name: &'static str, take: &'static str, speed: f64, end: End) -> State {
        State {
            name,
            take,
            speed,
            end,
        }
    }
    /// A state that plays the take of its own name as it is.
    const fn t(name: &'static str, end: End) -> State {
        s(name, name, 1.0, end)
    }
    [
        s("Idle", "Idle", 1.0, Loops),
        s("Walk", "Run", 16.0 / (JOG_SPEED * STUDS), Loops),
        s("Run", "Sprint", 32.0 / (SPRINT_SPEED * STUDS), Loops),
        // Walking backward (2026-12-26): the library's walk and jog played
        // backward (`walk_back.py`), a blend tree by Speed like Walk.
        s("WalkBack", "JogBack", 16.0 / (JOG_SPEED * STUDS), Loops),
        // A person's hop, fall and landing (2026-12-25): the library's,
        // smaller, from the push off the ground (`jump_natural.py`).
        s("Jump", "JumpNatural", 1.0, GoesTo("Fall")),
        s("Fall", "FallNatural", 1.0, Loops),
        s("Land", "LandNatural", 1.0, ReturnsToIdle),
        // Stopping from a jog (2026-12-26): a braking step on the foot
        // that comes down next, then standing (`jog_stop.py`).
        s("JogStop", "JogStopLeft", 1.0, ReturnsToIdle),
        s("JogStopRight", "JogStopRight", 1.0, ReturnsToIdle),
        // Over a wall at a run (2026-12-29): a speed vault, one hand on
        // the top, for the controller's course over it (`vault.py`).
        s("Vault", "Vault", 1.0, ReturnsToIdle),
        // Over a box at a walk (2026-12-31): a foot onto the top, a hand
        // beside it and the other leg through, played along the
        // controller's course (`step_vault.py`).
        s("StepVault", "StepVault", 1.0, ReturnsToIdle),
        // Down from high up at a run (`HardLandingHeight`, `LandingRoll`):
        // the legs take the fall and it rolls on and up into the jog
        // (`land_roll.py`, 2026-12-29).
        s("LandRoll", "LandRoll", 1.0, ReturnsToIdle),
        // Hanging from a ledge (`LedgeGrab`) and going along it hand over
        // hand (`hang.py`, 2026-12-29).
        s("Hang", "Hang", 1.0, Loops),
        s("ShimmyLeft", "ShimmyLeft", 1.0, Loops),
        s("ShimmyRight", "ShimmyRight", 1.0, Loops),
        // Pulling up from a hang onto the top (`PullUpSpeed`): scrubbed by
        // how far the controller has risen (`pull_up.py`, 2026-12-29).
        s("PullUp", "PullUp", 1.0, ReturnsToIdle),
        s("Sit", "Sit", 1.0, Loops),
        s("Crouch", "Crouch", 1.0, Loops),
        s("CrouchWalk", "CrouchWalk", 1.0, Loops),
        s("CrouchWalkBack", "CrouchWalkBack", 1.0, Loops),
        s("Swim", "Swim", 1.0, Loops),
        s("Push", "Push", 1.0, Loops),
        s("PickUp", "PickUp", 1.0, ReturnsToIdle),
        s("Interact", "Interact", 1.0, ReturnsToIdle),
        s("Dance", "Dance", 1.0, Loops),
        s("HitReact", "HitReact", 1.0, ReturnsToIdle),
        // The library's other takes (`mocap.TAKES`), each under its name.
        s("Stroll", "Walk", 1.0, Loops),
        // A walker's pace (2026-12-30): the library's walk taken up to
        // 1.75 m a second, 120 steps a minute (`brisk_walk.py`).
        t("BriskWalk", Loops),
        t("StrollBack", Loops),
        t("WalkFormal", Loops),
        t("WalkCarry", Loops),
        t("IdleTalking", Loops),
        t("IdleFoldArms", Loops),
        t("IdlePhone", Loops),
        t("IdleTorch", Loops),
        t("IdleLantern", Loops),
        t("IdleRail", Loops),
        t("IdleRailCall", GoesTo("IdleRail")),
        t("Yes", ReturnsToIdle),
        t("No", Loops),
        t("SwimIdle", Loops),
        t("SitDown", GoesTo("Sit")),
        t("StandUp", ReturnsToIdle),
        t("SitTalking", Loops),
        t("GetUp", ReturnsToIdle),
        t("Drive", Loops),
        t("Roll", ReturnsToIdle),
        t("SlideStart", GoesTo("Slide")),
        t("Slide", Loops),
        t("SlideEnd", ReturnsToIdle),
        t("ClimbUp", ReturnsToIdle),
        // The library's own: a cartoon's jump and a deep landing.
        s("JumpPlayful", "Jump", 1.0, GoesTo("FallPlayful")),
        s("FallPlayful", "Fall", 1.0, Loops),
        s("LandHard", "Land", 1.0, ReturnsToIdle),
        t("HighJump", GoesTo("HighJumpFall")),
        t("HighJumpFall", Loops),
        t("HighJumpLand", ReturnsToIdle),
        t("Death", Holds),
        t("HitHead", ReturnsToIdle),
        t("Knockback", Holds),
        t("Fix", ReturnsToIdle),
        t("OpenChest", ReturnsToIdle),
        t("Consume", ReturnsToIdle),
        t("Harvest", ReturnsToIdle),
        t("PlantSeed", ReturnsToIdle),
        t("Water", ReturnsToIdle),
        t("ChopTree", Loops),
        t("Throw", ReturnsToIdle),
        // A boxer's stance between blows and the guard held up
        // (`fight_stance.py`, 2026-12-29), played by a Fighter.
        t("FightStance", Loops),
        t("Guard", Loops),
        // A boxer's jab, cross and hook from that stance (`punches.py`).
        t("BoxingJab", ReturnsToIdle),
        t("BoxingCross", ReturnsToIdle),
        t("BoxingHook", ReturnsToIdle),
        // A shoulder charge, and the fall it knocks a body into, which
        // ends as GetUp starts (`body_blows.py`).
        t("ShoulderCharge", ReturnsToIdle),
        t("KnockedDown", Holds),
        // Getting up with the hands brought in to the chest, for the
        // stance's guard to take over from (`body_blows.py`).
        t("BoxingGetUp", ReturnsToIdle),
        // A boxer struck: the head and shoulders give way the way the blow
        // goes, the guard up (`hit_reactions.py`).
        t("BoxingHitHead", ReturnsToIdle),
        t("BoxingHitLeft", ReturnsToIdle),
        t("BoxingHitRight", ReturnsToIdle),
        t("BoxingHitBack", ReturnsToIdle),
        // A blow on the raised guard and one to the body
        // (`contact_reactions.py`).
        t("BoxingBlocked", ReturnsToIdle),
        t("BoxingHitBody", ReturnsToIdle),
        // The stance eased between exchanges: taller, the hands a little
        // lower, breathing and rocking (`stance_breath.py`).
        t("FightStanceEasy", Loops),
        t("PunchJab", ReturnsToIdle),
        t("PunchCross", ReturnsToIdle),
        t("Hook", GoesTo("HookRecover")),
        t("HookRecover", ReturnsToIdle),
        t("SwordIdle", Loops),
        t("SwordAttack", GoesTo("SwordIdle")),
        t("SwordBlock", ReturnsToIdle),
        t("SwordDash", ReturnsToIdle),
        t("SwordSlashA", GoesTo("SwordSlashARecover")),
        t("SwordSlashARecover", ReturnsToIdle),
        t("SwordSlashB", GoesTo("SwordSlashBRecover")),
        t("SwordSlashBRecover", ReturnsToIdle),
        t("SwordSlashC", ReturnsToIdle),
        t("SwordCombo", ReturnsToIdle),
        t("SwordHeavyCombo", ReturnsToIdle),
        t("ShieldIdle", Loops),
        t("ShieldBreak", GoesTo("ShieldIdle")),
        t("ShieldDash", ReturnsToIdle),
        t("ShieldBash", ReturnsToIdle),
        t("PistolIdle", Loops),
        t("PistolAim", Holds),
        t("PistolAimUp", Holds),
        t("PistolAimDown", Holds),
        t("PistolShoot", GoesTo("PistolIdle")),
        t("PistolReload", GoesTo("PistolIdle")),
        t("SpellStart", GoesTo("SpellIdle")),
        t("SpellIdle", Loops),
        t("SpellCast", GoesTo("SpellIdle")),
        t("SpellEnd", ReturnsToIdle),
        t("ZombieIdle", Loops),
        t("ZombieWalk", Loops),
        t("ZombieScratch", GoesTo("ZombieIdle")),
    ]
};

/// Writes the default humanoid into `project` (its model, animation file,
/// a clip per state, the state machine and the `Character` prefab) and
/// returns the prefab's path. Files already there are kept, so this never
/// writes over a creator's own (a changed clip or prefab stays changed).
/// A character library isn't part of it: [`add_default_game_character`]
/// brings the human base, so the character can be given a description
/// (`Humanoid:ApplyDescription`).
pub fn add_default_humanoid(project: &Path) -> Result<&'static str, SaveError> {
    write_default_humanoid(project, write_missing)
}

/// [`add_default_humanoid`] for a folder the engine keeps for itself
/// (Character Studio's own, which no creator edits): every file of the
/// default humanoid there that isn't this engine's is written again, so
/// the folder never plays an earlier build's animations. Without it a
/// folder made by an earlier build kept that build's animation file and
/// state machine beside this build's clips: takes the file didn't have
/// played nothing, and the others played the old motion at the new
/// lengths (seen in Character Studio on 2026-11-25, with a folder made on
/// the 21st). Returns the prefab's path.
pub fn refresh_default_humanoid(folder: &Path) -> Result<&'static str, SaveError> {
    write_default_humanoid(folder, write_changed)
}

/// Writes the default humanoid's files into `project` through `write`,
/// which decides what happens to a file already there.
fn write_default_humanoid(
    project: &Path,
    write: fn(&Path, &str, &[u8]) -> Result<(), SaveError>,
) -> Result<&'static str, SaveError> {
    let write = |path: &str, bytes: &[u8]| write(project, path, bytes);
    write(DEFAULT_HUMANOID_MODEL_PATH, DEFAULT_HUMANOID_MODEL)?;
    write(
        DEFAULT_HUMANOID_ANIMATIONS_PATH,
        DEFAULT_HUMANOID_ANIMATIONS,
    )?;
    for (path, text) in default_humanoid_animation_files() {
        write(&path, text.as_bytes())?;
    }
    let mut world = World::new();
    let character = default_character(&mut world, Vector3::default());
    write(
        DEFAULT_CHARACTER_PREFAB_PATH,
        world_file::write_prefab(&world, &[character]).as_bytes(),
    )?;
    Ok(DEFAULT_CHARACTER_PREFAB_PATH)
}

/// Writes `bytes` to `path` in `project` unless a file is there already.
pub(crate) fn write_missing(project: &Path, path: &str, bytes: &[u8]) -> Result<(), SaveError> {
    let file = project.join(path);
    if file.fs_is_file() {
        return Ok(());
    }
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(SaveError::new(folder))?;
    }
    fs::write(&file, bytes).map_err(SaveError::new(&file))
}

/// Writes `bytes` to `path` in `project` unless the file there holds them
/// already.
fn write_changed(project: &Path, path: &str, bytes: &[u8]) -> Result<(), SaveError> {
    let file = project.join(path);
    if fs::read(&file).is_ok_and(|there| there == bytes) {
        return Ok(());
    }
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(SaveError::new(folder))?;
    }
    fs::write(&file, bytes).map_err(SaveError::new(&file))
}

/// A MeshPart's `Size` and its middle's offset from the feet, in units, for
/// a model whose box in its file is `min` to `max` (metres): turned 180°
/// so its front (+Z in the file) faces -Z, which puts its middle at -x, -z.
fn body_box(min: [f32; 3], max: [f32; 3]) -> (Vector3, Vector3) {
    let size = |axis: usize| (max[axis] - min[axis]) * STUDS_PER_METRE;
    let middle = |axis: usize| (max[axis] + min[axis]) * 0.5 * STUDS_PER_METRE;
    (
        Vector3::new(size(0), size(1), size(2)),
        Vector3::new(-middle(0), middle(1), -middle(2)),
    )
}

/// When the boxing punches (`punches.py`) and the shoulder charge
/// (`body_blows.py`) can hit, seconds into each take: the clips name them
/// with `HitStart` and `HitEnd` events, since a hook's fist swings across
/// the front rather than out and the charge's arm folds in before the
/// body drives, so the window found from the motion alone missed the blow.
const HIT_WINDOWS: [(&str, f64, f64); 4] = [
    ("BoxingJab", 0.1, 0.16),
    ("BoxingCross", 0.14, 0.22),
    ("BoxingHook", 0.18, 0.30),
    ("ShoulderCharge", 0.16, 0.42),
];

/// The default humanoid's clip files and state machine, as `(path, text)`:
/// one clip per state, linked to its take in the animation file over the
/// take's whole length.
pub fn default_humanoid_animation_files() -> Vec<(String, String)> {
    let takes = axcenity_assets::load_takes(
        DEFAULT_HUMANOID_ANIMATIONS,
        axcenity_assets::ModelFormat::Gltf,
    )
    .unwrap_or_default();
    let mut files = Vec::new();
    let mut states = Vec::new();
    for (index, state) in STATES.iter().enumerate() {
        let duration = takes
            .iter()
            .find(|take| take.name == state.take)
            .map_or(1.0, |take| f64::from(take.duration));
        let clip = format!("{DEFAULT_HUMANOID_CLIPS_FOLDER}/{}.anim.json", state.name);
        let text = serde_json::json!({
            "format_version": 2,
            "duration": duration,
            "loop": state.end == End::Loops,
            "link": {
                "source": DEFAULT_HUMANOID_ANIMATIONS_PATH,
                "take": state.take,
                "start": 0.0,
                "end": duration,
            },
            "tracks": [],
            "events": HIT_WINDOWS
                .iter()
                .filter(|(take, _, _)| *take == state.take)
                .flat_map(|&(_, start, end)| {
                    [
                        serde_json::json!({ "time": start, "name": "HitStart" }),
                        serde_json::json!({ "time": end, "name": "HitEnd" }),
                    ]
                })
                .collect::<Vec<_>>(),
        });
        files.push((clip.clone(), pretty(&text)));
        // Laid out in rows of eight in the editor's graph.
        let (column, row) = (index % 8, index / 8);
        let mut entry = serde_json::json!({
            "name": state.name,
            "motion": { "clip": clip },
            "speed": state.speed,
            "position": [column as f64 * 180.0, row as f64 * 110.0],
        });
        if let Some(next) = state.end.next() {
            entry["returns"] = serde_json::json!({ "to": next, "when": "finished", "blend": 0.2 });
        }
        match state.name {
            "Walk" => {
                entry["motion"] = locomotion("Stroll", "Walk", Some("Run"));
                entry["speed"] = serde_json::json!(1.0);
            }
            "WalkBack" => {
                entry["motion"] = locomotion("StrollBack", "WalkBack", None);
                entry["speed"] = serde_json::json!(1.0);
            }
            "CrouchWalk" | "CrouchWalkBack" => entry["motion"] = crouch_locomotion(state.name),
            _ => {}
        }
        // A walk turns its hips toward the way the character goes, so a
        // strafe or a backward walk doesn't slide its feet (2026-12-26,
        // `anim::heading_turn`).
        match state.name {
            "Walk" | "Run" | "CrouchWalk" => entry["heading"] = serde_json::json!("ahead"),
            "WalkBack" | "CrouchWalkBack" => entry["heading"] = serde_json::json!("back"),
            _ => {}
        }
        // Standing still after a walk blends in as the feet come together,
        // so a stop lands on a step (2026-12-26, `anim::steps`).
        if matches!(state.name, "Idle" | "Crouch") {
            entry["ends_walk"] = serde_json::json!(true);
        }
        // The stop from a jog plays on the foot the jog swings forward.
        match state.name {
            "JogStop" => entry["other_foot"] = serde_json::json!("JogStopRight"),
            "JogStopRight" => entry["other_foot"] = serde_json::json!("JogStop"),
            _ => {}
        }
        states.push(entry);
    }
    let machine = serde_json::json!({
        "format_version": 2,
        "parameters": [{ "type": "Number", "name": "Speed", "default": 0.0 }],
        "default_state": "Idle",
        "states": states,
        "transitions": [],
    });
    files.push((
        DEFAULT_HUMANOID_STATE_MACHINE_PATH.to_owned(),
        pretty(&machine),
    ));
    files
}

/// The default Walk's motion: a blend tree by `Speed` (the Humanoid keeps
/// it at how fast the feet go) from the library's walk (the Stroll state's
/// take, at its own 2.8 units a second) through Walk's take at `WalkSpeed`
/// (16) to Run's at `RunSpeed` (32), each played as fast as its state is,
/// so the strides keep up with the ground at every speed between and the
/// character eases from a walk into a run (2026-11-26). Going forward,
/// the brisk walk comes between: at `WalkSpeed` 5 (the Natural preset's)
/// it walks at a walker's pace, and the jog comes in only from `JOG_FROM`
/// (2026-12-30). All of them put the left foot forward at the start of
/// their cycle, so they mix in step.
/// `WalkBack` is the same tree of the backward takes (`stroll`, `walk`
/// and `run`: the states whose clips it mixes; there is no backward run).
fn locomotion(stroll: &str, walk: &str, run: Option<&str>) -> serde_json::Value {
    let clip = |name: &str| format!("{DEFAULT_HUMANOID_CLIPS_FOLDER}/{name}.anim.json");
    let speed = |name: &str| {
        STATES
            .iter()
            .find(|state| state.name == name)
            .map_or(1.0, |state| state.speed)
    };
    let mut children = vec![
        // Slower than the library's walk, the same walk slowed, so the
        // feet don't slide at a creep (2026-12-25).
        serde_json::json!({ "clip": clip(stroll), "threshold": 0.5 * STROLL_SPEED * STUDS, "speed": 0.5 }),
        serde_json::json!({ "clip": clip(stroll), "threshold": STROLL_SPEED * STUDS }),
    ];
    // Going forward, a walker's pace and then a jog only from `JOG_FROM`:
    // with only the stroll to mix with the jog, a walk at 5 units a
    // second was a slow jog, both feet off the ground in every step
    // (2026-12-30).
    if run.is_some() {
        let brisk = BRISK_WALK_SPEED * STUDS;
        children.push(serde_json::json!({ "clip": clip("BriskWalk"), "threshold": brisk }));
        children.push(serde_json::json!({ "clip": clip("BriskWalk"), "threshold": JOG_FROM, "speed": JOG_FROM / brisk }));
    }
    children
        .push(serde_json::json!({ "clip": clip(walk), "threshold": 16.0, "speed": speed(walk) }));
    if let Some(run) = run {
        children
            .push(serde_json::json!({ "clip": clip(run), "threshold": 32.0, "speed": speed(run) }));
    }
    serde_json::json!({ "blend_tree": { "parameter": "Speed", "children": children } })
}

/// The default CrouchWalk's motion (2026-12-25): its one take at half,
/// whole and twice its speed at half, once and twice the ground it covers
/// (0.75 m a second), so its steps keep up at any crouched pace a
/// creator's `WalkSpeed`, `RunSpeed` and `CrouchSpeedScale` give.
/// `CrouchWalkBack`'s is the same of its own take (`state`).
fn crouch_locomotion(state: &str) -> serde_json::Value {
    let clip = format!("{DEFAULT_HUMANOID_CLIPS_FOLDER}/{state}.anim.json");
    let covers = CROUCH_WALK_SPEED * STUDS;
    serde_json::json!({ "blend_tree": {
        "parameter": "Speed",
        "children": [
            { "clip": clip, "threshold": 0.5 * covers, "speed": 0.5 },
            { "clip": clip, "threshold": covers },
            { "clip": clip, "threshold": 2.0 * covers, "speed": 2.0 },
        ],
    }})
}

fn pretty(value: &serde_json::Value) -> String {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text
}

/// The default character's `CrouchSpeedScale`: under its Natural
/// `WalkSpeed` (5 units/s) a crouched walk goes 2.25 units/s (0.8 m/s),
/// about the pace of the library's crouched walk (0.75 m/s).
const CROUCH_SPEED_SCALE: f64 = 0.45;
/// The movement preset a new default character starts on (2026-12-25):
/// a person's pace, eased starts and stops, a sprint that builds, ledges
/// and slides. Saved characters keep what they have.
pub const DEFAULT_MOVEMENT_PRESET: &str = "Natural";
/// How much a new default character's camera moves with its body when
/// zoomed in to the eyes (2026-12-25, a bodycam look): half, so it reads
/// as worn on the body without rocking much. Players turn it down with
/// the game menu's Camera motion.
pub const DEFAULT_BODY_CAMERA: f64 = 0.5;

/// The `HandSize` body slider a new default character's `Body` starts
/// with. The body as modelled has large hands for its 1.75 m: 201 mm from
/// the wrist to the middle fingertip and about 95 mm across the palm,
/// where an adult's are about 190 mm and 87 mm on average. 0.94 brings
/// them to 189 mm and 89 mm, so a held Tool sized like the real thing
/// (a pistol's grip) sits in the hand as it would in a person's. The
/// human base starts a described character at the same size (its
/// manifest's `defaults.parameters.hand_size`; a test holds the two
/// together). A character made before this has no attribute and keeps
/// the hands as modelled.
pub const DEFAULT_HAND_SIZE: f64 = 0.94;

/// Builds the default character with no parent: a Model named Character,
/// its feet at `position`, facing -Z (as characters do), holding the
/// invisible `HumanoidRootPart`, the MeshPart `Body` welded to it (with an
/// Animator playing [`DEFAULT_HUMANOID_STATE_MACHINE_PATH`]), a Humanoid,
/// a ThirdPersonController, a Health and an Inventory. Its files are the
/// project's (see [`add_default_humanoid`]).
pub fn default_character(world: &mut World, position: Vector3) -> InstanceId {
    let mut make =
        |class, name: &str, parent: Option<InstanceId>, properties: Vec<(&str, Value)>| {
            let id = world.create(class).expect("not a service");
            world.set_name(id, name).expect("just made");
            for (property, value) in properties {
                world
                    .set_property(id, property, value)
                    .expect("the class has it");
            }
            if let Some(parent) = parent {
                world.set_parent(id, Some(parent)).expect("a new Model");
            }
            id
        };
    let at = |x: f32, y: f32, z: f32| {
        Value::Vector3(Vector3::new(position.x + x, position.y + y, position.z + z))
    };
    let model = make(ClassName::Model, "Character", None, Vec::new());
    let [rx, ry, rz] = ROOT_PART_SIZE;
    let root = make(
        ClassName::Part,
        "HumanoidRootPart",
        Some(model),
        vec![
            ("Size", Value::Vector3(Vector3::new(rx, ry, rz))),
            ("Position", at(0.0, ry * 0.5, 0.0)),
            ("Transparency", Value::Number(1.0)),
            ("CastShadow", Value::Bool(false)),
        ],
    );
    let (size, middle) = body_box(MODEL_MIN, MODEL_MAX);
    let body = make(
        ClassName::MeshPart,
        "Body",
        Some(model),
        vec![
            (
                "MeshId",
                Value::String(DEFAULT_HUMANOID_MODEL_PATH.to_owned()),
            ),
            ("Size", Value::Vector3(size)),
            ("Position", at(middle.x, middle.y, middle.z)),
            ("Orientation", Value::Vector3(Vector3::new(0.0, 180.0, 0.0))),
            ("CanCollide", Value::Bool(false)),
            ("CanQuery", Value::Bool(false)),
            ("CanTouch", Value::Bool(false)),
            ("Massless", Value::Bool(true)),
        ],
    );
    make(
        ClassName::Animator,
        "Animator",
        Some(body),
        vec![(
            "StateMachine",
            Value::String(DEFAULT_HUMANOID_STATE_MACHINE_PATH.to_owned()),
        )],
    );
    let sockets: Vec<(InstanceId, &str)> = HUMANOID_SOCKETS
        .iter()
        .map(|(socket, bone)| {
            (
                make(ClassName::Attachment, socket, Some(body), Vec::new()),
                *bone,
            )
        })
        .collect();
    make(
        ClassName::WeldConstraint,
        "BodyWeld",
        Some(root),
        vec![
            ("Part0", Value::Instance(Some(root))),
            ("Part1", Value::Instance(Some(body))),
        ],
    );
    // Natural movement first (it writes the speeds), then the crouched
    // pace that keeps CrouchWalk's steps on the ground.
    let controller_properties = vec![
        (
            "MovementPreset",
            Value::String(DEFAULT_MOVEMENT_PRESET.to_owned()),
        ),
        ("CrouchSpeedScale", Value::Number(CROUCH_SPEED_SCALE)),
        ("BodyCamera", Value::Number(DEFAULT_BODY_CAMERA)),
    ];
    for (class, name, properties) in [
        (ClassName::Humanoid, "Avatar", Vec::new()),
        (
            ClassName::ThirdPersonController,
            "ThirdPersonController",
            controller_properties,
        ),
        (ClassName::Health, "Health", Vec::new()),
        (ClassName::Inventory, "Inventory", Vec::new()),
    ] {
        make(class, name, Some(model), properties);
    }
    for (socket, bone) in sockets {
        world
            .set_attribute(
                socket,
                axcenity_anim::SOCKET_BONE,
                Some(Value::String(bone.to_owned())),
            )
            .expect("an Attachment takes attributes");
    }
    world
        .set_attribute(body, "HandSize", Some(Value::Number(DEFAULT_HAND_SIZE)))
        .expect("a MeshPart takes attributes");
    model
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_anim::files::Motion;
    use axcenity_anim::{ClipFile, StateMachineFile};

    /// The JSON chunk of a GLB file.
    fn glb_json(bytes: &[u8]) -> serde_json::Value {
        let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        serde_json::from_slice(&bytes[20..20 + length]).unwrap()
    }

    #[test]
    fn the_model_box_matches_the_file() {
        let json = glb_json(DEFAULT_HUMANOID_MODEL);
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for mesh in json["meshes"].as_array().unwrap() {
            for primitive in mesh["primitives"].as_array().unwrap() {
                let index = primitive["attributes"]["POSITION"].as_u64().unwrap() as usize;
                let accessor = &json["accessors"][index];
                for axis in 0..3 {
                    min[axis] = min[axis].min(accessor["min"][axis].as_f64().unwrap() as f32);
                    max[axis] = max[axis].max(accessor["max"][axis].as_f64().unwrap() as f32);
                }
            }
        }
        for axis in 0..3 {
            assert!((min[axis] - MODEL_MIN[axis]).abs() < 0.002, "{min:?}");
            assert!((max[axis] - MODEL_MAX[axis]).abs() < 0.002, "{max:?}");
        }
    }

    #[test]
    fn every_state_plays_a_take_the_animation_file_has_and_the_files_read() {
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let files = default_humanoid_animation_files();
        assert_eq!(files.len(), STATES.len() + 1);
        for (path, text) in &files[..STATES.len()] {
            let clip = ClipFile::from_json(text).unwrap_or_else(|err| panic!("{path}: {err}"));
            let link = clip.link.unwrap();
            assert!(takes.iter().any(|take| take.name == link.take), "{path}");
            assert!(clip.duration > 0.1, "{path}");
        }
        let machine = StateMachineFile::from_json(&files.last().unwrap().1).unwrap();
        // The states the Humanoid plays, and those Insert > Character has.
        for state in ["Idle", "Walk", "Run", "Jump", "Fall", "Sit"] {
            assert!(machine.state(state).is_some(), "{state}");
        }
        // Walk blends walking into running by the Humanoid's Speed.
        let Motion::BlendTree(tree) = &machine.state("Walk").unwrap().motion else {
            panic!("Walk is a blend tree");
        };
        assert_eq!(tree.parameter, "Speed");
        let thresholds: Vec<f64> = tree.children.iter().map(|c| c.threshold).collect();
        assert!((thresholds[0] - 1.385).abs() < 0.01, "{thresholds:?}");
        assert!((thresholds[1] - 2.77).abs() < 0.01, "{thresholds:?}");
        // A walker's pace at 5 units a second, the jog mixed in only from 6.
        assert!((thresholds[2] - 5.0).abs() < 0.01, "{thresholds:?}");
        assert_eq!(thresholds[3..], [6.0, 16.0, 32.0]);
        assert!(tree.children[2].clip.ends_with("/BriskWalk.anim.json"));
        assert!((tree.children[3].speed - 1.2).abs() < 0.01);
        assert_eq!(tree.children[0].speed, 0.5);
        assert!(tree.children[5].speed > tree.children[4].speed);
        // CrouchWalk keeps its steps on the ground at any crouched pace.
        let Motion::BlendTree(crouched) = &machine.state("CrouchWalk").unwrap().motion else {
            panic!("CrouchWalk is a blend tree");
        };
        let rates: Vec<f64> = crouched
            .children
            .iter()
            .map(|c| c.speed / c.threshold)
            .collect();
        assert!(
            rates
                .windows(2)
                .all(|pair| (pair[0] - pair[1]).abs() < 1e-9),
            "{rates:?}"
        );
        // Every take of the file can be played by a state, but the
        // versions with root motion (clips of a creator's own).
        assert_eq!(takes.len(), 117);
        let played: std::collections::BTreeSet<&str> =
            STATES.iter().map(|state| state.take).collect();
        let unplayed: Vec<&str> = takes
            .iter()
            .map(|take| take.name.as_str())
            .filter(|name| !played.contains(name))
            .collect();
        assert_eq!(unplayed, ["Run_RootMotion", "Walk_RootMotion"]);
        let names: std::collections::BTreeSet<&str> =
            STATES.iter().map(|state| state.name).collect();
        assert_eq!(names.len(), STATES.len(), "no state twice");
        // A state that goes on to another names one the machine has, and
        // only a state whose take doesn't loop goes anywhere.
        for state in &STATES {
            let made = machine.state(state.name).unwrap();
            match state.end.next() {
                Some(next) => {
                    assert!(machine.state(next).is_some(), "{} to {next}", state.name);
                    assert_eq!(made.returns.as_ref().unwrap().to, next, "{}", state.name);
                }
                None => assert!(made.returns.is_none(), "{}", state.name),
            }
        }
    }

    /// A take the library made to lead into another ends in the pose the
    /// other starts in, and one made to be played from a stance starts and
    /// ends in it: where a state goes when its take has played is where
    /// the body already is, within what the blend covers. (Each of these
    /// held its last frame or went to Idle before 2026-11-25: a pistol
    /// shot dropped the arms, a call from the rail stood away from it.)
    #[test]
    fn a_state_goes_on_to_the_state_its_take_ends_in() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |state: &str| {
            let state = STATES.iter().find(|s| s.name == state).unwrap();
            takes.iter().find(|take| take.name == state.take).unwrap()
        };
        let pose = |take: &axcenity_assets::Take, time: f32| {
            let mut pose = rig.rest_pose();
            take.sample(time, &take.bind(rig), rig, &mut pose);
            pose
        };
        let mut checked = 0;
        for state in &STATES {
            let End::GoesTo(next) = state.end else {
                continue;
            };
            let from = take(state.name);
            let (last, first) = (pose(from, from.duration), pose(take(next), 0.0));
            let mut worst = (0.0_f32, "");
            for (index, bone) in rig.bones.iter().enumerate() {
                let turn = last[index]
                    .rotation
                    .angle_between(first[index].rotation)
                    .to_degrees();
                if turn > worst.0 {
                    worst = (turn, bone.name.as_str());
                }
            }
            assert!(
                worst.0 < 25.0,
                "{} ends {:.1} degrees from where {next} starts ({})",
                state.name,
                worst.0,
                worst.1
            );
            checked += 1;
        }
        assert_eq!(checked, 16);
    }

    /// Standing at ease, the head looks ahead: the Idle holds it within a
    /// few degrees of level and the Walk not far below, neither leaning to
    /// a side nor turned. Every take had it
    /// 9 to 21 degrees down until 2026-12-24 (the library's head rests
    /// tipped back against ours; `mocap.py`'s `HEAD_RAISE`), and the
    /// character looked tired, its eyes under its lids.
    #[test]
    fn the_idle_and_walk_hold_the_head_about_level() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let head = rig.bone("Head").unwrap();
        let rest = rig.world(&rig.rest_pose())[head];
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        for (name, lowest, highest) in [("Idle", -6.0, 3.0), ("Walk", -9.0, 3.0)] {
            let take = takes.iter().find(|take| take.name == name).unwrap();
            let bound = take.bind(rig);
            let (mut roll, mut yaw) = (0.0, 0.0);
            for step in 0..=20 {
                let mut pose = rig.rest_pose();
                take.sample(take.duration * step as f32 / 20.0, &bound, rig, &mut pose);
                // How the head has turned from its rest, in the world: where
                // the face, ahead (+Z) at rest, now looks.
                let turn = rig.world(&pose)[head] * rest.inverse();
                let ahead = turn.z_axis.truncate().normalize();
                let pitch = ahead.y.asin().to_degrees();
                assert!(
                    (lowest..=highest).contains(&pitch),
                    "{name} at {step}/20 looks {pitch:.1} degrees up"
                );
                roll += turn.x_axis.truncate().normalize().y.asin().to_degrees() / 21.0;
                yaw += ahead.x.atan2(ahead.z).to_degrees() / 21.0;
            }
            // Its eyes level and its face ahead, on average (the Idle's head
            // leaned 2.9 degrees and turned 2.6 until 2026-12-24).
            assert!(
                roll.abs() < 1.0 && yaw.abs() < 1.0,
                "{name}: tilted {roll:.1} and turned {yaw:.1} degrees on average"
            );
        }
    }

    /// The Idle stands at ease (`relaxed_stand.py`, 2026-12-26): facing
    /// ahead with the feet under the hips, one a little ahead, the head
    /// over the shoulders, and the weight going from one leg to the other
    /// and back while the feet stay put. The library's stood turned 13
    /// degrees, the feet 0.41 m apart across and 0.42 m one behind the
    /// other, the head 6.6 cm ahead of the shoulders.
    #[test]
    fn the_idle_stands_at_ease_with_the_feet_under_the_hips() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = takes.iter().find(|take| take.name == "Idle").unwrap();
        let bound = take.bind(rig);
        // Where each bone is at `at` seconds.
        let posed = |at: f32| {
            let mut pose = rig.rest_pose();
            take.sample(at, &bound, rig, &mut pose);
            let world = rig.world(&pose);
            move |name: &str| world[rig.bone(name).unwrap()].w_axis.truncate()
        };
        let first = posed(0.0);
        let feet = ["LeftFoot", "RightFoot"].map(&first);
        let shoulders = first("LeftUpperArm") - first("RightUpperArm");
        let apart = feet[0] - feet[1];
        assert!(
            (0.15..=shoulders.length()).contains(&apart.x.abs()) && apart.z.abs() < 0.15,
            "the feet stand {:.2} m apart across and {:.2} m one ahead, the shoulders {:.2}",
            apart.x.abs(),
            apart.z.abs(),
            shoulders.length()
        );
        let (mut least, mut most) = (f32::MAX, f32::MIN);
        let steps = 100;
        for step in 0..=steps {
            let world = posed(take.duration * step as f32 / steps as f32);
            for (foot, was) in ["LeftFoot", "RightFoot"].iter().zip(feet) {
                let moved = world(foot).distance(was);
                assert!(moved < 0.003, "{foot} moves {moved:.3} m at {step}/{steps}");
            }
            let hips = world("Hips");
            let hip_line = world("LeftUpperLeg") - world("RightUpperLeg");
            let turned = hip_line.z.atan2(hip_line.x).to_degrees().abs();
            assert!(
                turned < 5.0,
                "the hips turn {turned:.1} degrees at {step}/{steps}"
            );
            let middle = (world("LeftUpperArm") + world("RightUpperArm")) / 2.0;
            let ahead = world("Head").z - middle.z;
            assert!(
                (-0.01..0.045).contains(&ahead),
                "the head is {ahead:.3} m ahead of the shoulders at {step}/{steps}"
            );
            // Where the hips are across, from over one foot (0) to over
            // the other (1).
            let over = (hips.x - feet[1].x) / (feet[0].x - feet[1].x);
            least = least.min(over);
            most = most.max(over);
        }
        assert!(
            least < 0.4 && most > 0.6,
            "the hips go across from {least:.2} to {most:.2} of the way between the feet"
        );
        let last = posed(take.duration);
        for bone in ["Hips", "Head", "LeftHand", "RightFoot"] {
            let gap = first(bone).distance(last(bone));
            assert!(gap < 0.002, "{bone} ends {gap:.3} m from where it starts");
        }
    }

    /// The backward walks (`walk_back.py`, 2026-12-26): each backward take
    /// is its source played from the end, and the backward walks turn
    /// toward where they go, as the forward ones.
    #[test]
    fn the_backward_walks_are_the_librarys_played_backward() {
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |name: &str| takes.iter().find(|take| take.name == name).unwrap();
        for (back, ahead) in [
            ("StrollBack", "Walk"),
            ("JogBack", "Run"),
            ("CrouchWalkBack", "CrouchWalk"),
        ] {
            let (back, ahead) = (take(back), take(ahead));
            assert!(
                (back.duration - ahead.duration).abs() < 1e-4,
                "{}",
                back.name
            );
            for step in 0..=10 {
                let time = back.duration * step as f32 / 10.0;
                for track in &back.tracks {
                    let other = ahead.tracks.iter().find(|t| t.bone == track.bone).unwrap();
                    let rest = axcenity_assets::BoneTransform::IDENTITY;
                    let (now, then) = (
                        track.sample(time, rest),
                        other.sample(ahead.duration - time, rest),
                    );
                    assert!(
                        now.rotation.dot(then.rotation).abs() > 0.9999,
                        "{} {}",
                        back.name,
                        track.bone
                    );
                    assert!(
                        now.translation.distance(then.translation) < 1e-4,
                        "{} {}",
                        back.name,
                        track.bone
                    );
                }
            }
        }
        let files = default_humanoid_animation_files();
        let machine = StateMachineFile::from_json(&files.last().unwrap().1).unwrap();
        let heading = |name: &str| machine.state(name).unwrap().heading;
        use axcenity_anim::files::HeadingTurn;
        for name in ["Walk", "Run", "CrouchWalk"] {
            assert_eq!(heading(name), Some(HeadingTurn::Ahead), "{name}");
        }
        for name in ["WalkBack", "CrouchWalkBack"] {
            assert_eq!(heading(name), Some(HeadingTurn::Back), "{name}");
            assert!(
                matches!(machine.state(name).unwrap().motion, Motion::BlendTree(_)),
                "{name}"
            );
        }
        assert_eq!(heading("Idle"), None);
    }

    /// The walks' arms (`relaxed_arms.py`, 2026-12-26): the walk holds its
    /// upper arms about 11 degrees out from the body and the jog 30 (the
    /// library's 17 and 49), the wrists clear of the thighs, and the
    /// standing takes hold the hands half open instead of in fists.
    #[test]
    fn the_walks_hang_the_arms_close_with_the_hands_open() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let bone = |name: &str| rig.bone(name).unwrap();
        for (name, widest) in [
            ("Walk", 13.0),
            ("Run", 33.0),
            ("StrollBack", 13.0),
            ("JogBack", 33.0),
        ] {
            let take = takes.iter().find(|take| take.name == name).unwrap();
            let bound = take.bind(rig);
            let (mut out, mut closest) = (0.0, f32::MAX);
            for step in 0..20 {
                let mut pose = rig.rest_pose();
                take.sample(take.duration * step as f32 / 20.0, &bound, rig, &mut pose);
                let world = rig.world(&pose);
                let at = |name: &str| world[bone(name)].w_axis.truncate();
                let middle = (at("LeftUpperLeg") + at("RightUpperLeg")) / 2.0;
                for (side, other) in [("Left", "Right"), ("Right", "Left")] {
                    let shoulder = at(&format!("{side}UpperArm"));
                    let mut across = shoulder - at(&format!("{other}UpperArm"));
                    across.y = 0.0;
                    let across = across.normalize();
                    let arm = (at(&format!("{side}LowerArm")) - shoulder).normalize();
                    out += arm.dot(across).atan2(-arm.y).to_degrees() / 40.0;
                    closest = closest.min((at(&format!("{side}Hand")) - middle).dot(across));
                }
            }
            assert!(out < widest, "{name} holds its arms {out:.1} degrees out");
            assert!(
                closest > 0.2,
                "{name}'s wrist comes {closest:.2} m from the hips' middle"
            );
        }
        // The middle finger's middle joint: 77 degrees in the library's
        // fist, under 40 in a relaxed hand. The sprint keeps its fist.
        let bent = |name: &str| {
            let take = takes.iter().find(|take| take.name == name).unwrap();
            let bound = take.bind(rig);
            let mut pose = rig.rest_pose();
            take.sample(0.0, &bound, rig, &mut pose);
            let turn = pose[bone("LeftMiddleIntermediate")].rotation;
            2.0 * turn.w.abs().min(1.0).acos().to_degrees()
        };
        for name in [
            "Idle",
            "Walk",
            "Run",
            "StrollBack",
            "JogBack",
            "JumpNatural",
            "LandNatural",
        ] {
            assert!(
                bent(name) < 40.0,
                "{name} bends its fingers {:.0} degrees",
                bent(name)
            );
        }
        assert!(bent("Sprint") > 60.0);
    }

    /// Elbows and knees bend on their hinges (`hinges.py`, 2026-12-29): in
    /// the takes the character moves in and Character Studio's gestures,
    /// no elbow or knee goes past `anim`'s joint table, and no forearm
    /// turns about itself at the elbow (the thumbs up turned the left one
    /// 104 degrees there, a pinch in the skin), nor a shin at a straight
    /// knee (the library's stance turned the right one 42 degrees). The
    /// run's slide too (its tucked knee bent 14 degrees off its hinge until
    /// the thigh could turn further in deep bends, `DEEP`); `SlideEnd`
    /// folds the knee 7 degrees past its fullest bend as it gets up, which
    /// is the take's own fold, not its hinge.
    #[test]
    fn the_starter_takes_bend_elbows_and_knees_on_their_hinges() {
        use axcenity_anim::Side;
        use axcenity_anim::anatomy::{Anatomy, Joint};
        use axcenity_anim::twist::twist_angle;
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let anatomy = Anatomy::of(rig).unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let hinges = [Side::Left, Side::Right]
            .into_iter()
            .flat_map(|side| [Joint::Elbow(side), Joint::Knee(side)]);
        let hinges: Vec<Joint> = hinges.collect();
        for name in [
            "Idle",
            "Walk",
            "Run",
            "Sprint",
            "StrollBack",
            "JogBack",
            "JumpNatural",
            "FallNatural",
            "LandNatural",
            "JogStopLeft",
            "JogStopRight",
            "Crouch",
            "CrouchWalk",
            "IdleTalking",
            "Yes",
            "No",
            "Dance",
            "Interact",
            "SlideStart",
            "Slide",
            "Vault",
            "StepVault",
            "LandRoll",
            "BriskWalk",
            "Hang",
            "ShimmyLeft",
            "ShimmyRight",
            "PullUp",
        ] {
            let take = takes.iter().find(|take| take.name == name).unwrap();
            let bound = take.bind(rig);
            let keys = (take.duration * 30.0).round() as usize;
            for key in 0..=keys {
                let mut pose = rig.rest_pose();
                take.sample(key as f32 / 30.0, &bound, rig, &mut pose);
                for (joint, past) in anatomy.violations(rig, &pose) {
                    assert!(
                        // A landing's knee straightens a few degrees past the
                        // rest's slight bend, which `hinges.py` leaves.
                        !hinges.contains(&joint) || past < 5.0,
                        "{name} at {key}: {joint:?} {past:.1} degrees past its limits"
                    );
                }
                for &joint in &hinges {
                    let found = anatomy.get(joint).unwrap();
                    let rest = rig.bones[found.bone].rest.rotation;
                    let (_, kept) = found.hinge_parts(pose[found.bone].rotation, rest);
                    let roll = twist_angle(kept, found.rest_dir).to_degrees().abs();
                    // A bent knee turns the shin a little (KNEE_TURN).
                    let most = if matches!(joint, Joint::Elbow(_)) {
                        3.0
                    } else {
                        20.0
                    };
                    assert!(
                        roll < most,
                        "{name} at {key}: {joint:?} turns {roll:.1} degrees about itself"
                    );
                }
            }
        }
    }

    /// The stops from a jog (`jog_stop.py`, 2026-12-26) brake on two
    /// steps: the foot ahead stays on the ground and glides back under the
    /// body, the other comes down ahead and glides the rest of the way, the
    /// glides slowing as the body does. The chest comes up past the Idle's
    /// and the hips sink as the legs take the weight, and each ends on the
    /// Idle's first pose, so it runs on into standing.
    /// The vault at a run (`vault.py`, 2026-12-29) lasts the controller's
    /// course (`axcenity_character::vault::SECONDS` is 0.64 s), starts on
    /// the jog where its right foot pushes off and ends on it where its
    /// left comes down ahead, so it runs on; going over, both legs are
    /// drawn up and the right hand is down ahead on the top, the left out.
    #[test]
    fn the_vault_reaches_the_top_and_clears_it() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |name: &str| takes.iter().find(|take| take.name == name).unwrap();
        let posed = |name: &str, at: f32| {
            let take = take(name);
            let mut pose = rig.rest_pose();
            take.sample(at, &take.bind(rig), rig, &mut pose);
            pose
        };
        let place = |pose: &axcenity_assets::Pose, name: &str| {
            rig.world(pose)[rig.bone(name).unwrap()].w_axis.truncate()
        };
        let vault = take("Vault");
        assert!((vault.duration - 0.64).abs() < 0.01, "{}", vault.duration);
        let jog = take("Run").duration;
        for (at, on) in [(0.0, 0.62 * jog), (vault.duration, 0.0)] {
            let (ours, theirs) = (posed("Vault", at), posed("Run", on));
            for name in ["LeftFoot", "RightFoot", "LeftHand", "RightHand", "Head"] {
                let off = place(&ours, name).distance(place(&theirs, name));
                assert!(off < 0.03, "{name} at {at} s is {off:.3} m off the jog's");
            }
        }
        let ground = place(&posed("Idle", 0.0), "LeftFoot").y;
        let over = posed("Vault", 0.3);
        for name in ["LeftFoot", "RightFoot"] {
            let up = place(&over, name).y - ground;
            assert!(up > 0.5, "{name} only {up:.2} m up going over");
        }
        let hips = place(&over, "Hips");
        let (right, left) = (place(&over, "RightHand"), place(&over, "LeftHand"));
        assert!(
            left.y - right.y > 0.3,
            "the right hand down: {right} {left}"
        );
        assert!(
            right.y < hips.y,
            "the right hand under the hips: {right} {hips}"
        );
    }

    /// Stepping over at a walk (`step_vault.py`, 2026-12-31) lasts the
    /// controller's course over its 0.9 m by 0.5 m box at 1.75 m a second
    /// (1.23 s; the controller plays it by how far along it is), starts on
    /// the brisk walk where its right foot comes down and ends on it where
    /// its left does, so it walks on; on the top, the left foot is there
    /// (0.35 m over the course's box, its bottom), the right swings over
    /// higher and the right hand is down by the hips.
    #[test]
    fn stepping_over_puts_a_foot_on_the_top_and_swings_the_other_over() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |name: &str| takes.iter().find(|take| take.name == name).unwrap();
        let posed = |name: &str, at: f32| {
            let take = take(name);
            let mut pose = rig.rest_pose();
            take.sample(at, &take.bind(rig), rig, &mut pose);
            pose
        };
        let place = |pose: &axcenity_assets::Pose, name: &str| {
            rig.world(pose)[rig.bone(name).unwrap()].w_axis.truncate()
        };
        let step = take("StepVault");
        assert!((step.duration - 1.23).abs() < 0.01, "{}", step.duration);
        let walk = take("BriskWalk").duration;
        for (at, on) in [(0.0, 0.5 * walk), (step.duration, 0.0)] {
            let (ours, theirs) = (posed("StepVault", at), posed("BriskWalk", on));
            for name in ["LeftFoot", "RightFoot", "LeftHand", "RightHand", "Head"] {
                let off = place(&ours, name).distance(place(&theirs, name));
                assert!(off < 0.03, "{name} at {at} s is {off:.3} m off the walk's");
            }
        }
        let ground = place(&posed("Idle", 0.0), "LeftFoot").y;
        let over = posed("StepVault", 0.68);
        let (left, right) = (place(&over, "LeftFoot"), place(&over, "RightFoot"));
        assert!(
            (0.3..0.45).contains(&(left.y - ground)),
            "the left foot {:.2} m up",
            left.y - ground
        );
        assert!(right.y > left.y + 0.08, "the right over it: {right} {left}");
        let (hand, hips) = (place(&over, "RightHand"), place(&over, "Hips"));
        assert!(hips.y - hand.y > 0.3, "the right hand down: {hand} {hips}");
    }

    /// The roll out of a high landing (`land_roll.py`, 2026-12-29) starts
    /// on the landing just after its first pose, squats, puts the hands
    /// down, goes over curled up (the hips above the head, the feet off the
    /// floor) and ends on the jog where its left foot comes down ahead, so
    /// it runs on; the head's top stays off the floor.
    #[test]
    fn the_landing_roll_goes_down_and_comes_up_running() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |name: &str| takes.iter().find(|take| take.name == name).unwrap();
        let posed = |name: &str, at: f32| {
            let take = take(name);
            let mut pose = rig.rest_pose();
            take.sample(at, &take.bind(rig), rig, &mut pose);
            pose
        };
        let world =
            |pose: &axcenity_assets::Pose, name: &str| rig.world(pose)[rig.bone(name).unwrap()];
        let place = |pose: &axcenity_assets::Pose, name: &str| world(pose, name).w_axis.truncate();
        let roll = take("LandRoll").duration;
        assert!((0.7..0.9).contains(&roll), "{roll}");
        for (ours, theirs) in [
            (posed("LandRoll", 0.0), posed("Land", 0.03)),
            (posed("LandRoll", roll), posed("Run", 0.0)),
        ] {
            for name in ["LeftFoot", "RightFoot", "LeftHand", "RightHand", "Head"] {
                let off = place(&ours, name).distance(place(&theirs, name));
                assert!(off < 0.03, "{name} is {off:.3} m off");
            }
        }
        let ground = place(&posed("Idle", 0.0), "LeftFoot").y;
        let (mut hands_down, mut over) = (false, false);
        for step in 0..=80 {
            let pose = posed("LandRoll", roll * step as f32 / 80.0);
            let hand = place(&pose, "LeftHand").y.min(place(&pose, "RightHand").y);
            hands_down |= hand < ground + 0.1;
            let head = world(&pose, "Head");
            over |= place(&pose, "Hips").y > head.w_axis.y + 0.3
                && place(&pose, "LeftFoot").y.min(place(&pose, "RightFoot").y) > ground + 0.2;
            let crown = head.w_axis.y + 0.2 * head.y_axis.y;
            assert!(
                crown > 0.0,
                "the head's top {crown:.3} m into the floor at {step}"
            );
        }
        assert!(hands_down, "the hands go down");
        assert!(over, "it goes over");
    }

    /// Hanging from a ledge (`hang.py`, 2026-12-29): the hands reach up to
    /// where the controller holds the ledge's top (`TOP` over the feet's
    /// ground, the wrists just in front of its face), the arms nearly
    /// straight, and the legs hang under the hips. The takes loop, and going
    /// along the ledge each hand reaches on in turn while the other holds.
    #[test]
    fn the_hang_reaches_up_to_the_ledge_and_shimmies_hand_over_hand() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |name: &str| takes.iter().find(|take| take.name == name).unwrap();
        let posed = |name: &str, at: f32| {
            let take = take(name);
            let mut pose = rig.rest_pose();
            take.sample(at, &take.bind(rig), rig, &mut pose);
            pose
        };
        let place = |pose: &axcenity_assets::Pose, name: &str| {
            rig.world(pose)[rig.bone(name).unwrap()].w_axis.truncate()
        };
        let ground = place(&posed("Idle", 0.0), "LeftFoot").y - 0.09;
        let (top, face) = (1.755, 0.21);
        for name in ["Hang", "ShimmyLeft", "ShimmyRight"] {
            let length = take(name).duration;
            for name_bone in ["LeftHand", "RightHand", "Hips", "LeftFoot"] {
                let seam = place(&posed(name, 0.0), name_bone)
                    .distance(place(&posed(name, length), name_bone));
                assert!(seam < 0.005, "{name} doesn't loop: {name_bone} {seam:.3} m");
            }
            for step in 0..=20 {
                let pose = posed(name, length * step as f32 / 20.0);
                for side in ["Left", "Right"] {
                    let hand = place(&pose, &format!("{side}Hand"));
                    assert!(
                        (hand.y - ground - top).abs() < 0.08 && (hand.z - face).abs() < 0.08,
                        "{name} at {step}: the {side} hand at {hand:?}"
                    );
                    let [shoulder, elbow] = [
                        place(&pose, &format!("{side}UpperArm")),
                        place(&pose, &format!("{side}LowerArm")),
                    ];
                    let bend = (elbow - shoulder).angle_between(hand - elbow).to_degrees();
                    assert!(
                        bend < 45.0,
                        "{name} at {step}: the {side} elbow bent {bend:.0} degrees"
                    );
                    let foot = place(&pose, &format!("{side}Foot"));
                    let hips = place(&pose, "Hips");
                    assert!(
                        foot.y < hips.y - 0.7,
                        "{name} at {step}: the {side} foot is up at {foot:?}"
                    );
                }
            }
        }
        // Shimmying to its left (+X), each hand holds still for a while and
        // reaches on to its left once in the loop.
        let length = take("ShimmyLeft").duration;
        for side in ["Left", "Right"] {
            let at: Vec<f32> = (0..=30)
                .map(|step| {
                    place(
                        &posed("ShimmyLeft", length * step as f32 / 30.0),
                        &format!("{side}Hand"),
                    )
                    .x
                })
                .collect();
            let reached = at.windows(2).map(|w| w[1] - w[0]).fold(0.0f32, f32::max);
            let back = at.windows(2).filter(|w| w[1] < w[0]).count();
            assert!(reached > 0.02, "the {side} hand never reaches on");
            assert!(back >= 15, "the {side} hand holds for {back} of 30 steps");
        }
    }

    /// A boxer's stance and guard (`fight_stance.py`, 2026-12-29): the lead
    /// (left) foot ahead and the feet planted through the bob, the fists up
    /// (the stance's lead one at about eye height out in front, the rear one
    /// by the chin), and with the guard up both in front of the face. They
    /// loop.
    #[test]
    fn the_fight_stance_and_guard_hold_the_hands_up() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |name: &str| takes.iter().find(|take| take.name == name).unwrap();
        let posed = |name: &str, at: f32| {
            let take = take(name);
            let mut pose = rig.rest_pose();
            take.sample(at, &take.bind(rig), rig, &mut pose);
            pose
        };
        let place = |pose: &axcenity_assets::Pose, name: &str| {
            rig.world(pose)[rig.bone(name).unwrap()].w_axis.truncate()
        };
        for name in ["FightStance", "Guard"] {
            let length = take(name).duration;
            let first = posed(name, 0.0);
            for bone in ["LeftHand", "RightHand", "Hips", "LeftFoot"] {
                let seam = place(&first, bone).distance(place(&posed(name, length), bone));
                assert!(seam < 0.005, "{name} doesn't loop: {bone} {seam:.3} m");
            }
            assert!(
                place(&first, "LeftFoot").z - place(&first, "RightFoot").z > 0.3,
                "{name}: the lead foot isn't ahead"
            );
            for step in 0..=10 {
                let pose = posed(name, length * step as f32 / 10.0);
                let head = place(&pose, "Head");
                for side in ["Left", "Right"] {
                    let foot = place(&pose, &format!("{side}Foot"));
                    let still = foot.distance(place(&first, &format!("{side}Foot")));
                    assert!(
                        still < 0.005,
                        "{name} at {step}: the {side} foot slides {still:.3} m"
                    );
                    let hand = place(&pose, &format!("{side}Hand"));
                    assert!(
                        hand.y > head.y - 0.25 && hand.z > head.z + 0.05,
                        "{name} at {step}: the {side} fist is down at {hand:?} (head {head:?})"
                    );
                    if name == "Guard" {
                        assert!(
                            hand.distance(head) < 0.25,
                            "{name} at {step}: the {side} fist isn't at the face: {hand:?}"
                        );
                    }
                }
            }
        }
    }

    /// The boxing punches (`punches.py`, 2026-12-29) start and end in the
    /// fight stance, and land as a boxer's do: the jab and cross with the
    /// arm nearly straight at chin height, the hook with the elbow bent
    /// and up at the shoulder, swinging the fist across the front; the rear
    /// heel comes up as the hips turn, the lead foot stays put, and each
    /// hits inside its named window.
    #[test]
    fn the_boxing_punches_land_straight_and_come_back() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |name: &str| takes.iter().find(|take| take.name == name).unwrap();
        let posed = |name: &str, at: f32| {
            let take = take(name);
            let mut pose = rig.rest_pose();
            take.sample(at, &take.bind(rig), rig, &mut pose);
            pose
        };
        let place = |pose: &axcenity_assets::Pose, name: &str| {
            rig.world(pose)[rig.bone(name).unwrap()].w_axis.truncate()
        };
        let stance = posed("FightStance", 0.0);
        for (name, side, impact) in [
            ("BoxingJab", "Left", 0.12),
            ("BoxingCross", "Right", 0.18),
            ("BoxingHook", "Right", 0.24),
        ] {
            let length = take(name).duration;
            for at in [0.0, length] {
                let pose = posed(name, at);
                for bone in ["LeftHand", "RightHand", "Hips", "Head"] {
                    let off = place(&pose, bone).distance(place(&stance, bone));
                    assert!(
                        off < 0.01,
                        "{name} at {at}: {bone} {off:.3} m from the stance"
                    );
                }
            }
            let (_, start, end) = HIT_WINDOWS.iter().find(|(take, ..)| *take == name).unwrap();
            assert!(
                (*start..*end).contains(&f64::from(impact)),
                "{name}: window"
            );
            let hit = posed(name, impact);
            let (shoulder, elbow, fist) = (
                place(&hit, &format!("{side}UpperArm")),
                place(&hit, &format!("{side}LowerArm")),
                place(&hit, &format!("{side}Hand")),
            );
            let bend = (shoulder - elbow).angle_between(fist - elbow).to_degrees();
            let head = place(&stance, "Head");
            assert!(
                (fist.y - head.y).abs() < 0.15,
                "{name}: the fist lands at {fist:?}, the head at {head:?}"
            );
            if name == "BoxingHook" {
                assert!((90.0..135.0).contains(&bend), "{name}: elbow {bend:.0} deg");
                assert!(elbow.y > shoulder.y - 0.05, "{name}: the elbow is down");
                assert!(fist.z > 0.5, "{name}: the fist at {fist:?}");
                let cocked = place(&posed(name, 0.12), &format!("{side}Hand"));
                assert!(
                    cocked.x < -0.3 && fist.x > -0.05,
                    "{name}: across {cocked:?} -> {fist:?}"
                );
            } else {
                assert!(bend > 160.0, "{name}: the arm is bent {bend:.0} deg");
                assert!(fist.z > 0.6, "{name}: the fist at {fist:?}");
            }
            let heel = place(&hit, "RightFoot").y - place(&stance, "RightFoot").y;
            assert!(
                heel > 0.015,
                "{name}: the rear heel stays down ({heel:.3} m)"
            );
            let lead = place(&hit, "LeftFoot").distance(place(&stance, "LeftFoot"));
            assert!(lead < 0.01, "{name}: the lead foot slides {lead:.3} m");
        }
    }

    /// The shoulder charge (`body_blows.py`, 2026-12-29) leads with the
    /// lead shoulder, the head out of the way to the rear side, and comes
    /// back to the stance; the knockdown goes from the stance onto the back
    /// with the feet on the floor (not thrown), the head landing after the
    /// shoulders, lies a while, and ends as GetUp starts.
    #[test]
    fn the_charge_and_knockdown_stay_on_the_floor() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |name: &str| takes.iter().find(|take| take.name == name).unwrap();
        let posed = |name: &str, at: f32| {
            let take = take(name);
            let mut pose = rig.rest_pose();
            take.sample(at, &take.bind(rig), rig, &mut pose);
            pose
        };
        let place = |pose: &axcenity_assets::Pose, name: &str| {
            rig.world(pose)[rig.bone(name).unwrap()].w_axis.truncate()
        };
        let stance = posed("FightStance", 0.0);
        let charge = take("ShoulderCharge").duration;
        for at in [0.0, charge] {
            let off = place(&posed("ShoulderCharge", at), "LeftHand")
                .distance(place(&stance, "LeftHand"));
            assert!(
                off < 0.01,
                "the charge at {at} isn't in the stance: {off:.3} m"
            );
        }
        let hit = posed("ShoulderCharge", 0.32);
        let (shoulder, head) = (place(&hit, "LeftUpperArm"), place(&hit, "Head"));
        assert!(
            shoulder.z > head.z + 0.05,
            "the shoulder leads: {shoulder:?}, head {head:?}"
        );
        assert!(
            head.x < shoulder.x - 0.08,
            "the head is to the side: {head:?}"
        );
        assert!(
            shoulder.z > place(&stance, "LeftUpperArm").z + 0.25,
            "the shoulder drives in: {shoulder:?}"
        );
        let down = take("KnockedDown").duration;
        for step in 0..=20 {
            let pose = posed("KnockedDown", down * step as f32 / 20.0);
            for foot in ["LeftFoot", "RightFoot"] {
                let y = place(&pose, foot).y;
                assert!(y < 0.18, "knocked down at {step}: {foot} is up at {y:.2} m");
            }
        }
        // It ends near where GetUp starts (the Fighter fades GetUp in over
        // it, the raised knee and the arm out as they lie).
        let (end, up) = (posed("KnockedDown", down), posed("GetUp", 0.0));
        for bone in ["Hips", "Head", "LeftFoot"] {
            let off = place(&end, bone).distance(place(&up, bone));
            assert!(
                off < 0.05,
                "knocked down doesn't end near where GetUp starts: {bone} {off:.3} m"
            );
        }
        assert!(place(&end, "Head").y < 0.3, "it ends lying down");
        // The head lands after the shoulders (the chin tucked as it goes
        // down), at least 0.1 s after.
        let frames: Vec<_> = (0..=(down * 60.0) as usize)
            .map(|frame| posed("KnockedDown", frame as f32 / 60.0))
            .collect();
        let lowest = |bone: &str| {
            frames
                .iter()
                .map(|pose| place(pose, bone).y)
                .fold(f32::MAX, f32::min)
        };
        let landed = |bone: &str| {
            let floor = lowest(bone);
            frames
                .iter()
                .position(|pose| place(pose, bone).y < floor + 0.02)
                .unwrap() as f32
                / 60.0
        };
        let (shoulders, head) = (landed("UpperChest"), landed("Head"));
        assert!(
            head > shoulders + 0.1,
            "the head lands at {head:.2} s, the shoulders at {shoulders:.2} s"
        );
        // It lies a while, not dead straight: the right knee up and the
        // left arm out on the floor, to the end.
        assert!(down > 1.6, "it lies {down:.2} s");
        let lying = posed("KnockedDown", 1.2);
        let settled = place(&end, "RightLowerLeg").y - place(&up, "RightLowerLeg").y;
        assert!(settled > 0.1, "the knee goes flat again: {settled:.2} m");
        let knee = place(&lying, "RightLowerLeg").y - place(&up, "RightLowerLeg").y;
        assert!(knee > 0.1, "the right knee is up {knee:.2} m");
        let arm = place(&lying, "LeftHand").x - place(&up, "LeftHand").x;
        assert!(arm > 0.15, "the left arm is out {arm:.2} m");
    }

    /// Getting up into the guard (`body_blows.py`, 2026-12-29): the body
    /// rises as in `GetUp`, and the hands come in to the chest, the elbows
    /// bent, as it comes up (over `GetUp`, the stance's guard came in with
    /// both forearms pointing ahead a moment).
    #[test]
    fn getting_up_into_the_guard_brings_the_hands_in() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |name: &str| takes.iter().find(|take| take.name == name).unwrap();
        let posed = |name: &str, at: f32| {
            let take = take(name);
            let mut pose = rig.rest_pose();
            take.sample(at, &take.bind(rig), rig, &mut pose);
            pose
        };
        let place = |pose: &axcenity_assets::Pose, name: &str| {
            rig.world(pose)[rig.bone(name).unwrap()].w_axis.truncate()
        };
        let length = take("GetUp").duration;
        assert!((take("BoxingGetUp").duration - length).abs() < 0.02);
        for step in 0..=15 {
            let at = length * step as f32 / 15.0;
            let (boxer, plain) = (posed("BoxingGetUp", at), posed("GetUp", at));
            for bone in ["Hips", "Head", "LeftFoot", "RightFoot"] {
                let off = place(&boxer, bone).distance(place(&plain, bone));
                assert!(
                    off < 0.01,
                    "at {at:.2} s the {bone} is {off:.3} m off GetUp"
                );
            }
        }
        for at in [1.2, 1.28, 1.36] {
            let pose = posed("BoxingGetUp", at);
            let chest = place(&pose, "UpperChest");
            for side in ["Left", "Right"] {
                let [shoulder, elbow, hand] = ["UpperArm", "LowerArm", "Hand"]
                    .map(|bone| place(&pose, &format!("{side}{bone}")));
                let bend = (shoulder - elbow).angle_between(hand - elbow).to_degrees();
                assert!(
                    bend < 75.0,
                    "at {at} s the {side} elbow is open {bend:.0} degrees"
                );
                let away = hand.distance(chest);
                assert!(
                    away < 0.4,
                    "at {at} s the {side} hand is {away:.2} m from the chest"
                );
            }
        }
    }

    /// A boxer struck (`hit_reactions.py`, 2026-12-29): the head gives way
    /// the way the blow goes (back for a straight one, away for one on the
    /// side), the fists stay at the face, the feet stay put, and it comes
    /// back to the stance.
    #[test]
    fn the_boxing_hit_reactions_keep_the_guard_up() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |name: &str| takes.iter().find(|take| take.name == name).unwrap();
        let posed = |name: &str, at: f32| {
            let take = take(name);
            let mut pose = rig.rest_pose();
            take.sample(at, &take.bind(rig), rig, &mut pose);
            pose
        };
        let world =
            |pose: &axcenity_assets::Pose, name: &str| rig.world(pose)[rig.bone(name).unwrap()];
        let place = |pose: &axcenity_assets::Pose, name: &str| world(pose, name).w_axis.truncate();
        // Where the face looks: the head bone's own ahead (+Z).
        let face = |pose: &axcenity_assets::Pose| world(pose, "Head").z_axis.truncate().normalize();
        let stance = posed("FightStance", 0.0);
        // How far the face turns the blow's way, at least: a hook turns
        // the head well round to the side.
        for (name, way, least) in [
            ("BoxingHitHead", [0.0, 1.0, 0.0], 0.35),
            // Struck on its left, it turns to its right (-X), and the
            // other way.
            ("BoxingHitLeft", [-1.0, 0.0, 0.0], 0.6),
            ("BoxingHitRight", [1.0, 0.0, 0.0], 0.6),
            // From behind, the head is knocked forward and down.
            ("BoxingHitBack", [0.0, -1.0, 0.0], 0.35),
        ] {
            let length = take(name).duration;
            for at in [0.0, length] {
                let off = place(&posed(name, at), "Head").distance(place(&stance, "Head"));
                assert!(
                    off < 0.01,
                    "{name} at {at}: the head {off:.3} m from the stance"
                );
            }
            let hit = posed(name, 0.06);
            let gave = face(&hit) - face(&stance);
            let along = gave.x * way[0] + gave.y * way[1] + gave.z * way[2];
            assert!(along > least, "{name}: the face went {gave:?}");
            let head = place(&hit, "Head");
            for side in ["LeftHand", "RightHand"] {
                let hand = place(&hit, side);
                assert!(
                    hand.distance(head) < 0.4 && hand.y > head.y - 0.3,
                    "{name}: the {side} drops to {hand:?}, the head at {head:?}"
                );
            }
            for foot in ["LeftFoot", "RightFoot"] {
                let off = place(&hit, foot).distance(place(&stance, foot));
                assert!(off < 0.005, "{name}: the {foot} moves {off:.3} m");
            }
        }
    }

    /// A blow on the guard drives the fists back toward the face and rocks
    /// the head back; one to the body folds the chest forward; both keep
    /// the guard up and the feet still, and start and end in the pose they
    /// play over (the guard, the stance: `contact_reactions.py`).
    #[test]
    fn a_blocked_blow_and_a_body_shot_move_the_boxer_their_own_ways() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |name: &str| takes.iter().find(|take| take.name == name).unwrap();
        let posed = |name: &str, at: f32| {
            let take = take(name);
            let mut pose = rig.rest_pose();
            take.sample(at, &take.bind(rig), rig, &mut pose);
            pose
        };
        let place = |pose: &axcenity_assets::Pose, name: &str| {
            rig.world(pose)[rig.bone(name).unwrap()].w_axis.truncate()
        };
        let stance = posed("FightStance", 0.0);
        let guard = posed("Guard", 0.0);
        // Each from the pose it plays over.
        let base = |name: &str| {
            if name == "BoxingBlocked" {
                &guard
            } else {
                &stance
            }
        };
        for name in ["BoxingBlocked", "BoxingHitBody"] {
            let length = take(name).duration;
            let stance = base(name);
            for at in [0.0, length] {
                let off = place(&posed(name, at), "Head").distance(place(stance, "Head"));
                assert!(
                    off < 0.01,
                    "{name} at {at}: the head {off:.3} m from the stance"
                );
            }
            let hit = posed(name, if name == "BoxingBlocked" { 0.04 } else { 0.07 });
            let head = place(&hit, "Head");
            for side in ["LeftHand", "RightHand"] {
                let hand = place(&hit, side);
                assert!(
                    hand.distance(head) < 0.45 && hand.y > head.y - 0.35,
                    "{name}: the {side} drops to {hand:?}, the head at {head:?}"
                );
            }
            for foot in ["LeftFoot", "RightFoot"] {
                let off = place(&hit, foot).distance(place(stance, foot));
                assert!(off < 0.005, "{name}: the {foot} moves {off:.3} m");
            }
        }
        // Blocked: the head goes back (-Z), and the fists come back with it.
        let hit = posed("BoxingBlocked", 0.04);
        let back = place(&guard, "Head").z - place(&hit, "Head").z;
        assert!(back > 0.03, "the head rocks back {back:.3} m");
        for side in ["LeftHand", "RightHand"] {
            let back = place(&guard, side).z - place(&hit, side).z;
            assert!(back > 0.04, "the {side} is driven back {back:.3} m");
        }
        // A body shot: the upper chest goes forward (+Z), not up.
        let hit = posed("BoxingHitBody", 0.07);
        let moved = place(&hit, "UpperChest") - place(&stance, "UpperChest");
        assert!(
            moved.z > 0.04 && moved.y < 0.02,
            "the chest folds: {moved:?}"
        );
    }

    /// Between exchanges the eased stance stands a little taller than the
    /// stance, breathes (the shoulders rise and fall) and rocks its weight
    /// over the feet, which stay where the stance's stand; it loops as
    /// the stance does (`stance_breath.py`).
    #[test]
    fn the_easy_stance_breathes_and_shifts_its_weight_with_the_feet_still() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = |name: &str| takes.iter().find(|take| take.name == name).unwrap();
        let posed = |name: &str, at: f32| {
            let take = take(name);
            let mut pose = rig.rest_pose();
            take.sample(at, &take.bind(rig), rig, &mut pose);
            pose
        };
        let place = |pose: &axcenity_assets::Pose, name: &str| {
            rig.world(pose)[rig.bone(name).unwrap()].w_axis.truncate()
        };
        let length = take("FightStance").duration;
        assert!((take("FightStanceEasy").duration - length).abs() < 0.02);
        let (mut shoulders, mut hips, mut taller) = (Vec::new(), Vec::new(), f32::MAX);
        for step in 0..=40 {
            let at = length * step as f32 / 40.0;
            let (stance, easy) = (posed("FightStance", at), posed("FightStanceEasy", at));
            for foot in ["LeftFoot", "RightFoot"] {
                let off = place(&easy, foot).distance(place(&stance, foot));
                assert!(off < 0.01, "at {at:.2}: the {foot} moves {off:.3} m");
            }
            let rise = place(&easy, "LeftUpperArm").y - place(&stance, "LeftUpperArm").y;
            shoulders.push(rise);
            for hand in ["LeftHand", "RightHand"] {
                let up = place(&easy, hand).y - place(&stance, hand).y;
                assert!(up < 0.01, "at {at:.2}: the {hand} rises {up:.3} m");
            }
            hips.push(place(&easy, "Hips") - place(&stance, "Hips"));
            taller = taller.min(place(&easy, "Head").y - place(&stance, "Head").y);
        }
        let range = |values: &[f32]| {
            values.iter().copied().fold(f32::MIN, f32::max)
                - values.iter().copied().fold(f32::MAX, f32::min)
        };
        assert!(
            taller > 0.005,
            "it stands taller: {taller:.3} m at the least"
        );
        assert!(range(&shoulders) > 0.01, "it breathes: {shoulders:.3?}");
        let across: Vec<f32> = hips.iter().map(|h| h.x.hypot(h.z)).collect();
        assert!(
            across.iter().copied().fold(0.0, f32::max) > 0.035,
            "the weight rocks: {hips:.3?}"
        );
        // It loops.
        let (start, end) = (
            posed("FightStanceEasy", 0.0),
            posed("FightStanceEasy", length),
        );
        let off = place(&start, "Head").distance(place(&end, "Head"));
        assert!(off < 0.01, "start and end {off:.3} m apart");
    }

    #[test]
    fn the_brisk_walk_strides_and_never_leaves_the_ground() {
        // A walker's pace at 1.75 m a second (`brisk_walk.py`): two steps
        // a second, one foot always down, the hips rising and falling 4
        // to 5 cm, each foot on the ground going back as fast as the body
        // goes on.
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let take = takes.iter().find(|take| take.name == "BriskWalk").unwrap();
        assert!((take.duration - 1.0).abs() < 0.02, "{}", take.duration);
        let binding = take.bind(rig);
        let steps = 60;
        let frames: Vec<_> = (0..steps)
            .map(|step| {
                let mut pose = rig.rest_pose();
                take.sample(
                    take.duration * step as f32 / steps as f32,
                    &binding,
                    rig,
                    &mut pose,
                );
                let world = rig.world(&pose);
                let at = |name: &str| world[rig.bone(name).unwrap()].w_axis.truncate().to_array();
                [
                    at("Hips"),
                    at("LeftFoot"),
                    at("LeftToes"),
                    at("RightFoot"),
                    at("RightToes"),
                ]
            })
            .collect();
        let lowest = |k: usize| frames.iter().map(|f| f[k][1]).fold(f32::MAX, f32::min);
        let (ankle, ball) = (lowest(1).min(lowest(3)), lowest(2).min(lowest(4)));
        // How high a foot is off the ground: its heel or its ball, the lower.
        let up = |f: &[[f32; 3]; 5], side: usize| {
            (f[1 + 2 * side][1] - ankle).min(f[2 + 2 * side][1] - ball)
        };
        let both_up = frames
            .iter()
            .map(|f| up(f, 0).min(up(f, 1)))
            .fold(0.0f32, f32::max);
        assert!(both_up < 0.02, "both feet {both_up:.3} m off the ground");
        let hips: Vec<f32> = frames.iter().map(|f| f[0][1]).collect();
        let bob = hips.iter().copied().fold(f32::MIN, f32::max)
            - hips.iter().copied().fold(f32::MAX, f32::min);
        assert!((0.035..0.055).contains(&bob), "hips bob {bob:.3} m");
        // The foot that is down slides back under the body at its speed.
        let dt = take.duration / steps as f32;
        let mut speeds: Vec<f32> = (1..steps)
            .filter_map(|k| {
                let side = usize::from(up(&frames[k], 1) < up(&frames[k], 0));
                let was = usize::from(up(&frames[k - 1], 1) < up(&frames[k - 1], 0));
                (side == was && up(&frames[k], side) < 0.01)
                    .then(|| (frames[k - 1][2 + 2 * side][2] - frames[k][2 + 2 * side][2]) / dt)
            })
            .collect();
        speeds.sort_by(f32::total_cmp);
        let speed = speeds[speeds.len() / 2];
        assert!(
            (1.55..1.95).contains(&speed),
            "a planted foot goes back {speed:.2} m/s"
        );
    }

    #[test]
    fn the_jog_stops_brake_on_planted_feet_and_end_standing() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let bone = |name: &str| rig.bone(name).unwrap();
        let posed = |name: &str, at: f32| {
            let take = takes.iter().find(|take| take.name == name).unwrap();
            let mut pose = rig.rest_pose();
            take.sample(at, &take.bind(rig), rig, &mut pose);
            pose
        };
        let place = |pose: &axcenity_assets::Pose, name: &str| {
            rig.world(pose)[bone(name)].w_axis.truncate()
        };
        // Degrees the body leans forward, head over hips.
        let lean = |pose: &axcenity_assets::Pose| {
            let up = place(pose, "Head") - place(pose, "Hips");
            up.z.atan2(up.y).to_degrees()
        };
        let idle = posed("Idle", 0.0);
        let ground = place(&idle, "LeftFoot").y;
        for (name, side, other) in [
            ("JogStopLeft", "Left", "Right"),
            ("JogStopRight", "Right", "Left"),
        ] {
            let take = takes.iter().find(|take| take.name == name).unwrap();
            let (first, second) = (format!("{side}Foot"), format!("{other}Foot"));
            let start = posed(name, 0.0);
            let stride = place(&start, &first).z - place(&start, &second).z;
            assert!(stride > 0.9, "{name} starts {stride:.2} m in stride");
            // How far each foot glides back while down, and the most it
            // does in a step of the take after the body has stopped.
            let (mut glides, mut after) = ([0.0f32; 2], 0.0f32);
            let (mut back, mut low) = (f32::MAX, f32::MAX);
            let mut landed = None;
            let steps = 100;
            let mut was = start;
            for step in 1..=steps {
                let at = take.duration * step as f32 / steps as f32;
                let pose = posed(name, at);
                // The foot on the ground is the lower one.
                let standing = |pose: &axcenity_assets::Pose| {
                    let heights = [place(pose, &first).y, place(pose, &second).y];
                    let lower = usize::from(heights[1] < heights[0]);
                    (heights[lower] < ground + 0.1).then_some(lower)
                };
                for (k, foot) in [&first, &second].into_iter().enumerate() {
                    let (a, b) = (place(&was, foot), place(&pose, foot));
                    let down = standing(&was) == Some(k) && standing(&pose) == Some(k);
                    if k == 1 && down && landed.is_none() {
                        landed = Some((at, b.z - place(&pose, "Hips").z));
                    }
                    if down && b.z < a.z {
                        glides[k] += a.z - b.z;
                        if at > 0.45 {
                            after = after.max(a.z - b.z);
                        }
                    }
                }
                if at < 0.4 {
                    back = back.min(lean(&pose));
                }
                low = low.min(place(&pose, "Hips").y);
                was = pose;
            }
            let (landed, ahead) = landed.unwrap();
            assert!(
                (0.12..0.26).contains(&landed),
                "{name}'s second foot lands at {landed:.2} s"
            );
            // 0.050 m as `jog_stop.py` made it; `hinges.py` writes the
            // legs' keys again, a few micrometres off.
            assert!(
                ahead > 0.049,
                "{name}'s second foot lands {ahead:.2} m ahead of the hips"
            );
            assert!(
                (0.7..0.85).contains(&glides[0]) && (0.28..0.42).contains(&glides[1]),
                "{name}'s feet glide {glides:?} m"
            );
            assert!(
                after < 0.01,
                "{name}'s feet still glide {after:.3} m a step at the end"
            );
            assert!(
                back < lean(&idle) - 3.0,
                "{name} leans {back:.1} degrees at most back, the Idle {:.1}",
                lean(&idle)
            );
            assert!(
                low < place(&idle, "Hips").y - 0.1,
                "{name}'s hips sink to {low:.3} m"
            );
            let end = posed(name, take.duration);
            for (i, (a, b)) in end.iter().zip(&idle).enumerate() {
                let off = 2.0
                    * a.rotation
                        .dot(b.rotation)
                        .abs()
                        .min(1.0)
                        .acos()
                        .to_degrees();
                assert!(
                    off < 1.0,
                    "{name} ends {off:.1} degrees off the Idle at bone {i}"
                );
                assert!((a.translation - b.translation).length() < 1e-3);
            }
        }
        // The machine plays each on the foot that comes down next.
        let files = default_humanoid_animation_files();
        let machine = StateMachineFile::from_json(&files.last().unwrap().1).unwrap();
        for (state, other) in [("JogStop", "JogStopRight"), ("JogStopRight", "JogStop")] {
            let made = machine.state(state).unwrap();
            assert_eq!(made.other_foot.as_deref(), Some(other));
            assert_eq!(made.returns.as_ref().unwrap().to, "Idle");
        }
    }

    /// The natural jump (`jump_natural.py`, 2026-12-25) is the library's,
    /// smaller: the feet tuck up less in the air, the arms stay lower,
    /// the landing squats a quarter of the way rather than half, and from
    /// the touch down both feet stay on the ground.
    #[test]
    fn the_natural_jump_is_smaller_than_the_librarys_and_lands_on_its_feet() {
        let model = axcenity_assets::load_model(
            DEFAULT_HUMANOID_MODEL,
            Path::new(""),
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let rig = model.rig.as_deref().unwrap();
        let takes = axcenity_assets::load_takes(
            DEFAULT_HUMANOID_ANIMATIONS,
            axcenity_assets::ModelFormat::Gltf,
        )
        .unwrap();
        let bone = |name: &str| rig.bone(name).unwrap();
        let (hips, feet, hand) = (
            bone("Hips"),
            [bone("LeftFoot"), bone("RightFoot")],
            [bone("LeftHand"), bone("RightHand")],
        );
        // Over a take: the highest the lower foot gets, the highest a hand
        // gets, the lowest the hips get and, from `from` seconds, how far
        // either foot strays from `ground`.
        let measure = |name: &str, from: f32, ground: f32| {
            let take = takes.iter().find(|take| take.name == name).unwrap();
            let bound = take.bind(rig);
            let (mut foot, mut reach, mut low, mut stray) = (f32::MIN, f32::MIN, f32::MAX, 0.0_f32);
            for step in 0..=80 {
                let time = take.duration * step as f32 / 40.0;
                let mut pose = rig.rest_pose();
                take.sample(time, &bound, rig, &mut pose);
                let world = rig.world(&pose);
                let height = |index: usize| world[index].w_axis.y;
                let lower = height(feet[0]).min(height(feet[1]));
                foot = foot.max(lower);
                reach = reach.max(height(hand[0]).max(height(hand[1])));
                low = low.min(height(hips));
                if time >= from {
                    for foot in feet {
                        stray = stray.max((height(foot) - ground).abs());
                    }
                }
            }
            (foot, reach, low, stray)
        };
        let (idle_foot, idle_reach, idle_hips, _) = measure("Idle", 0.0, 0.0);
        let (jump_foot, jump_reach, ..) = measure("Jump", 0.0, 0.0);
        let (natural_foot, natural_reach, ..) = measure("JumpNatural", 0.0, 0.0);
        assert!(
            natural_foot - idle_foot < 0.45 * (jump_foot - idle_foot),
            "the feet tuck {natural_foot} (library {jump_foot}, standing {idle_foot})"
        );
        assert!(
            natural_reach - idle_reach < 0.5 * (jump_reach - idle_reach),
            "the hands rise to {natural_reach} (library {jump_reach}, standing {idle_reach})"
        );
        let (_, _, hard_hips, _) = measure("Land", 0.0, 0.0);
        let (_, _, natural_hips, stray) = measure("LandNatural", 0.1, idle_foot);
        assert!(
            idle_hips - natural_hips < 0.5 * (idle_hips - hard_hips),
            "the landing takes the hips to {natural_hips} (library {hard_hips}, standing {idle_hips})"
        );
        assert!(stray < 0.01, "a foot strays {stray} m from the ground");
        // Jump runs on into Fall where Fall starts.
        let end = |name: &str, last: bool| {
            let take = takes.iter().find(|take| take.name == name).unwrap();
            let mut pose = rig.rest_pose();
            let time = if last { take.duration } else { 0.0 };
            take.sample(time, &take.bind(rig), rig, &mut pose);
            pose
        };
        let (last, first) = (end("JumpNatural", true), end("FallNatural", false));
        for index in 0..rig.bones.len() {
            let turn = last[index].rotation.angle_between(first[index].rotation);
            assert!(turn.to_degrees() < 2.0, "{}", rig.bones[index].name);
        }
    }

    #[test]
    fn adding_it_writes_the_prefab_and_its_files_and_keeps_changed_ones() {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-default-humanoid-test-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        assert_eq!(
            add_default_humanoid(&folder).unwrap(),
            DEFAULT_CHARACTER_PREFAB_PATH
        );
        for path in [
            DEFAULT_HUMANOID_MODEL_PATH,
            DEFAULT_HUMANOID_ANIMATIONS_PATH,
            DEFAULT_HUMANOID_STATE_MACHINE_PATH,
            "assets/animations/Humanoid/Walk.anim.json",
        ] {
            assert!(folder.join(path).is_file(), "{path}");
        }
        // The prefab is one Model: the root part, the welded mesh with its
        // Animator, and the character's pieces.
        let mut world = World::new();
        let workspace = world.workspace();
        let roots = crate::Prefabs::in_folder(&folder)
            .instantiate(DEFAULT_CHARACTER_PREFAB_PATH, &mut world, workspace)
            .unwrap();
        let [model] = roots.as_slice() else {
            panic!("{roots:?}");
        };
        for name in [
            "HumanoidRootPart",
            "Body",
            "Avatar",
            "ThirdPersonController",
            "Health",
            "Inventory",
        ] {
            assert!(world.find_first_child(*model, name).is_some(), "{name}");
        }
        let body = world.find_first_child(*model, "Body").unwrap();
        assert!(world.find_first_child(body, "Animator").is_some());
        // A creator's change is kept.
        let walk = folder.join("assets/animations/Humanoid/Walk.anim.json");
        fs::write(&walk, "changed").unwrap();
        add_default_humanoid(&folder).unwrap();
        assert_eq!(fs::read_to_string(&walk).unwrap(), "changed");
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn refreshing_it_replaces_an_earlier_builds_files_and_adding_it_keeps_them() {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-default-humanoid-refresh-test-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        // A folder as an earlier build left it: another animation file,
        // another state machine and a clip of another length.
        let stale = [
            DEFAULT_HUMANOID_ANIMATIONS_PATH,
            DEFAULT_HUMANOID_MODEL_PATH,
            DEFAULT_HUMANOID_STATE_MACHINE_PATH,
            "assets/animations/Humanoid/Idle.anim.json",
            DEFAULT_CHARACTER_PREFAB_PATH,
        ];
        for path in stale {
            write_missing(&folder, path, b"an earlier build's").unwrap();
        }
        add_default_humanoid(&folder).unwrap();
        for path in stale {
            assert_eq!(
                fs::read(folder.join(path)).unwrap(),
                b"an earlier build's",
                "{path}: a project's file is kept"
            );
        }
        assert_eq!(
            refresh_default_humanoid(&folder).unwrap(),
            DEFAULT_CHARACTER_PREFAB_PATH
        );
        assert_eq!(
            fs::read(folder.join(DEFAULT_HUMANOID_ANIMATIONS_PATH)).unwrap(),
            DEFAULT_HUMANOID_ANIMATIONS
        );
        assert_eq!(
            fs::read(folder.join(DEFAULT_HUMANOID_MODEL_PATH)).unwrap(),
            DEFAULT_HUMANOID_MODEL
        );
        for (path, text) in default_humanoid_animation_files() {
            assert_eq!(
                fs::read_to_string(folder.join(&path)).unwrap(),
                text,
                "{path}"
            );
        }
        let prefab = fs::read_to_string(folder.join(DEFAULT_CHARACTER_PREFAB_PATH)).unwrap();
        assert!(prefab.contains("HumanoidRootPart"), "the engine's prefab");
        // Nothing is written when nothing differs.
        let file = folder.join(DEFAULT_HUMANOID_ANIMATIONS_PATH);
        let written = fs::metadata(&file).unwrap().modified().unwrap();
        refresh_default_humanoid(&folder).unwrap();
        assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), written);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn its_feet_are_at_the_position_and_it_faces_minus_z() {
        let mut world = World::new();
        let model = default_character(&mut world, Vector3::new(4.0, 10.0, -2.0));
        let property = |name: &str, what: &str| {
            let id = world.find_first_child(model, name).unwrap();
            world
                .get(id)
                .unwrap()
                .property(what)
                .unwrap()
                .as_vector3()
                .unwrap()
        };
        let (root, root_size) = (
            property("HumanoidRootPart", "Position"),
            property("HumanoidRootPart", "Size"),
        );
        assert!((root.y - root_size.y * 0.5 - 10.0).abs() < 1e-4);
        assert!((root_size.x - 0.6 * STUDS_PER_METRE).abs() < 1e-4);
        let (body, body_size) = (property("Body", "Position"), property("Body", "Size"));
        assert!(
            (body.y - body_size.y * 0.5 - 10.0).abs() < 1e-4,
            "feet on the ground"
        );
        assert!((body_size.y - 1.75 * STUDS_PER_METRE).abs() < 1e-3);
        assert_eq!(
            property("Body", "Orientation"),
            Vector3::new(0.0, 180.0, 0.0)
        );
    }
}
