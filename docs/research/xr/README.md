# Axcenity XR

Engine-native VR and motion capture through OpenXR. Paul approved the plan and its recommended decisions on 2026-12-07 (project thread "Build own VR hand and body tracking framework"; plan doc on claude.ai). It builds on the cross-platform program: phases XR5 and XR6 are [AXP4 and AXP5](../cross-platform-expansion/phases.md), done on this crate instead of a second one.

## What it is

One crate, `crates/xr`, that talks OpenXR, so any OpenXR headset works without per-headset code: Quest 3 (WiVRn on Linux, Meta Horizon Link on Windows), SteamVR headsets, Pico. Its first job is recording the wearer's motion (head, hands, all ten fingers, a controller used as a prop) straight onto the default humanoid as a clip in the Animation editor. VR play in games comes later (XR5).

```
headset ─ runtime on the PC (WiVRn, Link, SteamVR) ─ OpenXR
   └─ xr::Headset (OpenXrHeadset, Replay) ─ xr::Recorder ─ xr::Solver
        └─ assets/mocap/<name>.xrtake (raw frames + solved take) ─ a linked clip on any humanoid
```

## How it's built (in the repo)

- `xr::TrackedFrame` (`frame.rs`): time, head pose, two hands of OpenXR's 26 joints, two controllers (grip, aim, trigger, squeeze, buttons), in tracking space (metres, +Y up, floor at 0).
- `xr::Headset` (`headset.rs`): `info()` (runtime, headset, what it tracks) and `poll()` (frames since the last call). `Replay` plays a take file's raw frames or frames made by code, on a clock the caller moves, so every test runs without a headset.
- `xr::Recorder` (`recorder.rs`): keeps frames between `start` and `stop`, times from 0; `poll` also returns the newest frame for a live preview.
- `xr::Solver` (`solve.rs`): frames onto a humanoid rig (roles from `anim::HumanoidMap`). Fingers and hands from joint positions only (each segment swung onto its tracked direction; the hand frame from wrist and three knuckles), arms by two-bone IK with an elbow pole (down, out, back), head turned as the headset, hips under the head facing where it faces, the spine leaning before the hips drop. Untracked parts keep their pose. `Solver::take` samples frames into an `assets::Take` keyed on the rig's own bone names. `Calibration::standing` lines the wearer up (facing, floor point, eye-height scale).
- `xr::synth`: frames a headset would report if the wearer were the character in a given pose. Tests pose the human base, make frames, solve them back and compare (head, wrists within 1 cm, hands and all 30 finger segments within 2°).
- `xr::openxr::OpenXrHeadset` (XR2, feature `openxr`, the only module allowed `unsafe`): loads the system's OpenXR loader at run time (`openxr` crate, `loaded`), opens a headless session (`XR_MND_headless`: draws nothing, needs no graphics device or frame loop; WiVRn and Monado offer it and give it focus as soon as it begins) and reads the head (view space), both hands' joints (`XR_EXT_hand_tracking`) and both controllers (Touch, Index and simple layouts) in the stage space about 90 times a second on its own thread. `offer()` says what the runtime has (hand, body and full-body tracking, passthrough, every extension). Runtimes without headless sessions (Link, SteamVR) answer `NoHeadless` until XR4 adds a session that draws. `connect()` returns at once and connects on its thread (WiVRn holds the runtime until the headset joins); `status()` says how far it got. With no active runtime on Linux, the error names an installed one (`installed_runtimes`: WiVRn Flatpak or package, Monado, SteamVR) and how to make it active. With hand tracking on, the plain `khr/simple_controller` layout is the runtime's stand-in for a tracked hand (WiVRn), so it isn't recorded as a controller; Touch, Touch Plus and Index controllers are.
- Size: `xr::solve` sizes the wearer by their standing eye height, given or the recording's own (`standing_eye_height`: the head height only 5 % of frames are above), not the first frame's, which is wrong when a take starts sitting or crouching (the first Quest run did: 1.40 instead of about 1.0).
- `xr-probe` (`crates/xr/examples/probe.rs`): `cargo run --release -p axcenity-xr --features openxr --example xr-probe -- [seconds] [out.xrtake] [--mirror] [--wait-hands] [--eye-height m]` (or `--resolve file.xrtake [--mirror]` to solve a take file again) connects, prints the offer, records, reports how much of the time each part was tracked and writes the solved take (default `local/xr/probe.xrtake`).
- Mirroring (`mirror.rs`): a left-handed recording solved as right-handed (Paul is left-handed). Frames are mirrored before solving, across the upright plane through the wearer's head and facing: places reflected, hands (all joints) and controllers swapped, poses kept as OpenXR frames. `xr::solve(.., mirrored, ..)` solves either way; the take file keeps the frames as recorded and `SolveSettings { calibration, mirrored }`, so the other-handed take can be solved again from the same file. A prop that follows a controller (XR3) follows the swapped hand.
- The take file: `assets::XrTakeFile` (`crates/assets/src/xr_take.rs`), format in [animation files](../../project/animation-files.md). `Assets::takes` reads `.xrtake` like an FBX or glTF file, so linked clips, retarget profiles, root motion and Convert to keys need no new code.

## Phases

| Phase | Builds | Done when | Needs |
| --- | --- | --- | --- |
| XR1 | `xr` crate, `.xrtake`, replay, solver | A synthetic take plays on the human base with fingers; tests pass in the cloud | Cloud |
| XR2 | OpenXR connection (session thread, headless session first, passthrough or black, `XR_EXT_hand_tracking`, controller actions, body when offered); Mocap panel in the Animation tab (connect, ticks, calibrate, record, live preview) | Paul records a 10 s take on Fedora with WiVRn and it plays as a clip | Fedora PC, Quest 3 |
| XR3 | Props: a controller as a prop with grip-offset calibration, the prop drives the held Tool, hands and controllers together where offered, trimming | A recorded draw, aim and reload with the 1911 following the hand | Pistol-grip adapter |
| XR4 | Windows: Meta Horizon Link, SteamVR; the runtime table filled from real runs | The XR2 recording works on Windows | Windows with a supported GPU (the VM has only the 610M) |
| XR5 = AXP4 | The scene in the headset (stereo, AXP1-E cameras, interop per D5), VR play, input-map actions, `XRService`, comfort | AXP4's criteria | PC and Quest |
| XR6 = AXP5 | Standalone Quest | AXP5's criteria | Quest 3 |

## Decisions (approved 2026-12-07)

| # | Decision |
| --- | --- |
| XD1 | The mocap recorder first, VR play after |
| XD2 | First route: Fedora with WiVRn (Link is Windows-only); Windows in XR4 |
| XD3 | While recording the headset shows passthrough where the runtime has it, else black; the editor view in the headset waits for XR5 |
| XD4 | `unsafe` allowed in one module, `crates/xr/src/openxr/`, for OpenXR and Vulkan handles (XR2) |
| XD5 | AXP4 and AXP5 build on the `xr` crate |
| XD6 | A pistol-grip adapter for the Touch Plus controller before XR3 |

## Known limits

- OpenXR only through runtimes with headless sessions (WiVRn, Monado) until XR4. First Quest 3 run (2026-12-07, Fedora, WiVRn 26.11 Flatpak): focused session, 90 Hz, head 100 %, hands 89 % and 81 % of 40 s; WiVRn offers `XR_FB_body_tracking` and `XR_META_body_tracking_full_body`, no `XR_FB_passthrough`. A headless session shows nothing in the headset (WiVRn stays on its own screen). No Mocap panel yet: the probe records.
- Testing without a headset: Ubuntu's `libopenxr-loader1 libopenxr1-monado monado-service mesa-vulkan-drivers xvfb`, then `sleep 600 | XDG_RUNTIME_DIR=/tmp/xdg SIMULATED_ENABLE=1 xvfb-run -a monado-service` (it needs an open stdin) and the probe with the same `XDG_RUNTIME_DIR`. Its Monado 21 leaves a headless session at READY (newer Monado focuses it), so controllers can't be checked there.
- No body tracking or legs: legs keep their pose. The hips face where the head faces, so turning the head alone turns the body (XR2 smooths this or uses body tracking).
- Controllers are recorded but not solved: a hand is placed only from hand tracking (XR3 adds controller grips and props).
- A take samples the newest frame at or before each key, without blending between frames.
- Scripts have no API yet; `XRService` (own name) comes with XR5.
