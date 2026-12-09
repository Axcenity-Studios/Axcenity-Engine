# VR play

Games played in a VR headset: playtested from the editor and built to run in VR, with two built-in ways to move (teleport, and smooth movement on the stick). Paul asked for it on 2026-12-08 and approved the plan and its recommended decisions the same day (project thread "Make games playable in VR"; plan doc on claude.ai). The feel is meant to be familiar from PC VR games; names, assets and layouts are the engine's own.

This is phase XR5 of [Axcenity XR](../xr/README.md) and AXP4 of the [cross-platform program](../cross-platform-expansion/phases.md), split into nine PRs.

## How it's built

```
headset ─ runtime on the PC (WiVRn, SteamVR, Link) ─ OpenXR
   ├─ render::headset   opens the graphics device the runtime asks for, starts the session on it,
   │                    wraps each eye's swapchain pictures (the one new place allowed `unsafe`)
   ├─ xr::openxr::play  the play session: frame timing, eye poses, swapchains (no renderer);
   │                    play_input.rs: the controllers (sticks, triggers, buttons, poses, haptics)
   └─ player::vr        joins them: places the room in the world, draws both eyes each frame
                        (rig.rs: the room by the character's body; hands.rs: the wearer's hands;
                        controllers.rs: the controllers as the game's gamepad; moving.rs:
                        teleport, smooth movement, turning and comfort; pointer.rs: the
                        teleport's arc and marker; panel.rs: the panel the game's screen
                        UI stands on, and the hand that points at it)
```

- A headset's runtime only shows pictures drawn on a graphics device it helped make (`XR_KHR_vulkan_enable2`), so the renderer's device is opened through OpenXR: `render::headset::open` hands the runtime the Vulkan extensions and features wgpu wants, takes the instance and device the runtime makes back, and wraps them as an ordinary `wgpu::Device` through wgpu-hal. Everything after that is the same renderer. Vulkan on Windows too for now (decision D5 of the cross-platform program).
- `render` doesn't depend on `xr`, and `xr` on no renderer crate: `Renderer::on_headset` takes the host's `openxr::Instance` and gives back the session's parts (`HeadsetLink`), which `xr::openxr::PlayHeadset::start` turns into a `PlaySession`. `player::vr` passes the values between them.
- `PlaySession::begin_frame` waits until the runtime wants the next frame (this paces the game at the headset's rate, so a headset's frames don't wait for the window's display), then says where each eye will be when it is shown. `Renderer::render_eyes` draws the frame's draw list once an eye, from that eye's place with its own off-centre projection (`EyeView`, on AXP1-E's `View`), and copies the left eye into the window (`mirror.wgsl`, cut to fill it).
- World scale: one metre in the room is `STUDS_PER_METRE` (about 2.86) units, the scale at which the default humanoid is 1.75 m tall. Its eyes are 1.63 m up.
- The character's body is the wearer's (`player::vr::rig`, VR3). Each frame, before the character controllers step, the body is walked to under the wearer's head (`character`'s `Controllers::walk_by`: the same walls stop it as stop any walk) and the controller's camera is turned to their gaze (`Controllers::look`), so the keys or a stick walk the way they look. The room is placed by the body: the spot of the room's floor the body stands under goes where its feet are, so whatever moves the body (input, a fall, a platform, a script's teleport, a respawn) carries the wearer along, and nothing but the body's own movement and the wearer's real steps ever moves the view. The room's floor eases onto ground a step away and follows anything further at once.
- One OpenXR session runs at a time in a process: the Mocap view's headset must be let go before a game plays in VR (VR7).

## Phases

Each is its own PR, opened in this order.

| Phase | Builds | Done when |
| --- | --- | --- |
| VR1 | The scene in the headset: `axcenity-player --vr`, the device through OpenXR, both eyes drawn, the window mirroring the left eye | `part` shows in the Quest 3 on Fedora (WiVRn) with head tracking at the world's scale |
| VR2 | Stereo proper: what doesn't depend on the eye done once a frame, not once an eye (the shadow maps, exposure, probes, the frame's count); a stereo test; the headset's settings as its preset. Then, sized by what the Quest measures: culling and posing shared too, and history for each eye, so temporal anti-aliasing and screen-space effects can come back | Both eyes match a mono render from each eye's camera; `part` and the Third Person template miss fewer than 1% of frames over 5 minutes |
| VR3 | The player rig: the room follows the character's body, the wearer's head is the game's camera, and their tracked hands are drawn (controllers' hands come with VR4's poses) | Walking in the room moves the character; hands show where the wearer's are |
| VR4 | Input: the controllers are the game's gamepad, so the input map's gamepad bindings are theirs; controller poses (the hands holding them), haptics | A template's actions work from controllers with no script changes |
| VR5 | Movement: Teleport (an arc, with the way to face chosen on the stick; blink or dash) and Smooth (head or hand directed); snap or smooth turning; a comfort vignette; left-handed swap | Both move types work in the template and can be switched while playing |
| VR6 | Game UI in VR: screen UI on a floating panel, a pointer, the game menu's VR page | The game menu can be opened and used in the headset |
| VR7 | The editor: Play ▸ VR Headset | A project is playtested in the headset from the editor and stops cleanly |
| VR8 | Build Game: a project's VR setting (Off, Optional, Required), `--vr` and `--no-vr` | A built game starts in the headset |
| VR9 | Scripts: `XRService`, and a VR Starter template | The template is made with the documented API only |

## Decisions (approved 2026-12-08)

| # | Decision |
| --- | --- |
| VD1 | The editor's Play in VR runs in the editor's process, on a second graphics device made for the headset (the editor's own device exists before any headset is known) |
| VD2 | New games start on Teleport with 45° snap turning; Smooth is one setting away |
| VD3 | Hands only at first (no arms or body drawn for the wearer) |
| VD4 | `unsafe` allowed in one more module, `crates/render/src/headset.rs`, for the OpenXR and Vulkan handles the device is made from |

## Where it stands

**VR1** (2026-12-08): `axcenity-player --vr <game>` plays in the headset on Windows and Linux.

- The room is placed under the game's own camera: the wearer starts where the game's camera is, standing on the ground 1.63 m below it and facing the way it faces, and whatever moves that camera (the fly camera's keys, a character) carries the room along. Walking and looking in the room moves the eyes from there. The rig that follows the character's body is VR3.
- Drawn as `GraphicsSettings::for_headset` makes the settings: until each eye has its own history (VR2), temporal anti-aliasing (MSAA 4× in its place), motion blur, screen-space reflections and bounce light, and ray tracing are off; a headset has no lens, so depth of field, vignette, film grain, chromatic aberration and lens flares stay off. Dynamic resolution doesn't steer.
- Each eye is a whole draw of the frame (shadows and posing included), so a frame costs about twice a flat one. VR2 shares what doesn't depend on the eye.

**VR2, first part** (2026-12-08): a headset's frame is two draws that know of each other (`EyeTurn` in `renderer/types.rs`, set by `ScenePipeline::draw_eyes`).

- The second eye draws no shadow maps. It reads the sun's cascades as the first eye fitted and drew them a moment ago (the same kept-cascade path far cascades take turns through), and keeps every lamp's layer when it plans the same lamp views in the same order (two eyes can rank lamps at equal distances differently; then it draws its own).
- Both eyes are shown at one exposure: the first eye's is eased and metered, the second takes it as it is. Two eyes at two exposures is hard to look at.
- The frame's count goes up once, so far cascades' turns, level-of-detail fades and what's forgotten after so many frames keep their pace; the camera's reflection probe and real-time GI's probes are traced once.
- Still done once an eye: culling, planning and uploading the draws, posing animated meshes (the same result twice), GPU particles' sort (each eye's own order; their step moves only once), the prepass, the scene and post-processing.
- `renderer/tests/stereo.rs`: each eye of a frame equals a frame drawn alone by a camera standing at that eye (the first to the last bit; the second too here, and within a texel at a shadow's edge in general), the eyes differ from each other, and the second eye's draw counts no shadow casters or lamp faces.
- The headset's preset is `GraphicsSettings::for_headset` over the player's own settings: MSAA 4× and no effect that needs last frame's picture. Whether each eye gets its own history (for temporal anti-aliasing, screen-space reflections and bounce light) and whether culling and posing are shared waits for the Quest's frame times: both are large changes to `ScenePipeline::draw`, worth making once measured.
- Screen UI (ScreenGuis, the game menu, the splash) isn't drawn in the headset or the mirror yet (VR6). Keys and the mouse still play the game through the window.
- Checked on Monado's simulated headset in the cloud (lavapipe): the device opens through the runtime, the session gets focus, both eyes show `part` and the window mirrors the left. Not yet checked on the Quest.
- `RUST_LOG=axcenity_player::vr=debug` logs the frames a second reaching the headset every five seconds.

**VR3** (2026-12-08): the wearer is the game's character, and sees their hands.

- In a game with a character, the room is placed by its body (above). The wearer starts standing where the character stands, facing the way the game's camera starts. Their head is the game's camera: scripts' `Camera`, the sound listener, streaming and level of detail follow it (`App::script_camera`; a head tilted sideways reads level there). The keyboard, mouse buttons and a gamepad still play the game through the window, and walk the way the wearer looks; the mouse doesn't turn the view. Camera shake isn't applied to the eyes.
- Without a character, or while scripts hold the camera (a cutscene: any `CameraType` but Custom), the room is under the game's camera as in VR1, lined up afresh on the wearer's head each time that begins.
- The wearer's own character isn't drawn in the eyes (decision VD3), nor its shadow; a Tool it holds still is, where the body holds it.
- Hands: with `XR_EXT_hand_tracking` (the Quest's bare hands through WiVRn), `PlayFrame::hands` has each hand's 26 joints where the runtime expects them when the frame is shown, and `player::vr::hands` draws each as a plain glove from the engine's own shapes: a rounded bone from joint to joint, the palm filled in between (58 pieces a hand, lit and shadowed like anything else). Hands holding controllers get theirs with VR4's controller poses. A headset without hand tracking plays without hands.
- Known limits when VR3 landed (VR5 since fades the view of a head through a wall, crouches the body when the wearer crouches, and has a seated setting): a head that walks on through a wall leaves its body waiting at the wall; in a hosted or joined game the wearer's own steps aren't part of the input the server replays (`character::Drive`), so the server would pull the body back: stick and key movement is unaffected.
- Checked on Monado's remote-controlled headset in the cloud (below). Not yet checked on the Quest.
- Tests: `character` `tests/wearer.rs` (the body walks, a wall stops it, an edge drops it, the keys go the way the wearer looks); `player` `vr/rig.rs` (the maths, and frames of a head moving about a room against a real character and wall) and `vr/hands.rs` (pieces at the joints at the world's scale, and a rendered picture: `AXCENITY_SNAPSHOTS=<folder>` keeps `vr-hands.png`).

**VR4** (2026-12-08): the controllers play the game.

- The two controllers together are one gamepad to the game (`player::vr::controllers`, gamepad number 200), so everything the input map binds to a gamepad works from them with nothing changed: the default actions, a game's own, a player's rebinds, focus in screen UI, and scripts' `InputBegan` with gamepad key codes.

  | Controller | Gamepad | Default action |
  | --- | --- | --- |
  | Left stick | `Thumbstick1` | Move |
  | Right stick | `Thumbstick2` | Look: in a headset, turns the wearer (VR5) |
  | Right A, B | `ButtonA`, `ButtonB` | Jump (A) |
  | Left X, Y | `ButtonX`, `ButtonY` | |
  | Right, left trigger | `ButtonR2`, `ButtonL2` | Primary (right) |
  | Right, left grip | `ButtonR1`, `ButtonL1` | |
  | A stick's click | `ButtonL3`, `ButtonR3` | |
  | Menu button (the left hand's; the right's where a controller has one there) | `ButtonStart` (`ButtonSelect`) | Menu |

  A trigger or grip is pressed from 0.6 and let go at 0.4. The left stick walks the way the wearer looks, as any gamepad's does since VR3.
- **Changed from the plan**, which said "OpenXR actions made from the input map". An OpenXR session's actions can't change once they are attached to it, and the input map can (a game adds actions while it runs, a player rebinds them). So the session has one fixed set of actions that reads the controllers themselves (`xr::openxr::play_input`: a stick, a trigger, a grip, four buttons, two poses and a buzz for each hand), and the input map stays the one place bindings live. What the plan wanted from it holds: a template's actions work from controllers with no script changes.
- Layouts suggested to the runtime: Meta Touch Plus (the Quest 3's, where the runtime has it), Oculus Touch, Valve Index, HTC Vive (its trackpad is the stick), Windows Mixed Reality, and the plain two-button controller every runtime has. A runtime maps anything else onto one of these. A layout the runtime refuses is logged and the rest still work.
- Controllers are read while the game has the headset's input. When it loses it (the headset's own menu, the headset taken off, the controllers put down for bare hands) everything held is let go and the gamepad disconnects, as an unplugged one does.
- A hand holding a controller is drawn holding it (`hands::held_hand`): the glove wrapped round the handle at the controller's grip pose, its first finger following the trigger and the other three the grip. A hand the headset sees is still drawn as it is, so putting the controllers down goes back to tracked hands.
- Haptics: `PlaySession::pulse` buzzes a hand's controller. Nothing calls it yet: VR5's teleport and VR6's buttons are the first, and scripts get it with VR9.
- Known limits: the menu button opens the game menu, which only the window shows until VR6 (press it again to close it); a game told nothing about VR sees a gamepad, so its hints show gamepad buttons.
- VR5 lets a left-handed wearer swap the sticks: the right hand's is then `Thumbstick1` (and its click `ButtonL3`), the left's `Thumbstick2`. Buttons, triggers and grips stay in their hands.
- Checked on Monado's remote-controlled headset in the cloud (below): the controllers connect as the gamepad, the left stick walks the character and takes the view along, A, a stick's click, a trigger and a grip arrive as `ButtonA`, `ButtonL3`, `ButtonR2` and `ButtonL1`, the hands are drawn holding and close with the trigger and grip, and switching the controllers off disconnects the gamepad. Not yet checked on the Quest.
- Tests: `xr` `openxr/play_input.rs` (the layouts' paths), `player` `vr/controllers.rs` (the events a gamepad would send, the triggers' two thresholds, letting go on disconnect) and `vr/hands.rs` (a fist closes; a held hand wraps the handle on the palm's side for each hand).

**VR5** (2026-12-08): the two built-in ways to move, turning, and comfort (`player::vr::moving`).

- **Teleport** (what a new game starts on, decision VD2). Push the move stick forward: an arc leaves that hand (a thrown point's path: 9.5 m/s, falling at 9.8 m/s², so level from the shoulder it lands about 5 m out and aimed up it reaches further) and a ring lies where the feet would land, with an arrow the way the wearer would face. Round the stick's rim the arrow turns: left with the stick left, about-face with it pulled back. Let the stick go to move there. The arc and marker are blue where the wearer can go and red where they can't: on anything steeper than the character's `MaxSlopeAngle` (walls included), further than the reach (8 m across the ground), where the body wouldn't fit (beside a wall, under a low ceiling), or pointing at nothing. Letting go on red moves nobody. The arc passes through what the character passes through.
  - Arriving is a **Blink** (the view fades out in 0.08 s, the body is stood there, and it fades in over 0.14 s) or a **Dash** (the body is there at once and the view glides to it in a straight line at 28 m/s, in 0.08 to 0.3 s, with the vignette).
  - The body is moved by `character`'s `Controllers::stand_at`, as a script's teleport moves it, and the room goes with it because the room is placed by the body. `Controllers::arc_landing` says where an arc lands and whether the character could stand there.
- **Smooth**. The move stick walks the character as on a gamepad (the further it's pushed the faster; the character's own speeds, collisions, jumps and stairs), forward being the way the wearer looks, or with `steer` set to Hand the way the hand on the stick points.
- **Turning** on the other stick: a **snap** (45° at a flick past 0.6 of the way over; the stick has to come back inside 0.3 before the next) or **smooth** (120° a second hard over). The room turns about the body, so the wearer turns on the spot wherever in their room they stand.
- **Comfort**. While the world moves past (walking on the stick, turning smoothly, a dash) a black vignette closes in round where each eye looks straight ahead, and opens when it stops: Off, Light or Strong. When the wearer's head goes into something solid their body couldn't follow it through (a wall, a ceiling), the view fades to black, starting 12 cm before the wall and black 8 cm in; leaning over a table or a railing fades nothing (`Controllers::head_past`: a line from the body to the head that meets something solid). Both are drawn by the renderer over each eye's finished picture (`render::EyeShade`, `lens::add_shade`, in `post.wgsl`'s composite; no cost on a flat screen).
- Crouching for real crouches the character (a head under 72% of the tallest it has been; standing again above 78%). **Seated** play lifts the wearer's eyes to a standing character's, from how high they sat when they took the body, and turns real crouching off.
- **Left-handed** wearers swap hands: `move_hand` Right moves on the right stick and turns on the left, and the arc leaves the right hand.
- The move stick is whatever the input map's `Move` action is bound to and the turn stick its `Look` action's sticks, so rebinds hold, a plain gamepad works too, and in the window W points a teleport (from under the chin, the way the head looks, as it does for a wearer with no controller).
- The controller of the moving hand buzzes when a teleport arrives and ticks at each snap turn (VR4's `PlaySession::pulse`).
- **Settings** are the player's, for this computer: `vr.json` in the game's player data folder, beside `graphics.json`.

  | Key | Values | New game |
  | --- | --- | --- |
  | `move` | `Teleport`, `Smooth` | `Teleport` |
  | `arrive` | `Blink`, `Dash` | `Blink` |
  | `reach` | 2 to 20 (metres) | 8 |
  | `steer` | `Head`, `Hand` | `Head` |
  | `turn` | `Snap`, `Smooth` | `Snap` |
  | `snap_degrees` | 15 to 90 | 45 |
  | `turn_speed` | 30 to 360 (degrees a second) | 120 |
  | `vignette` | `Off`, `Light`, `Strong` | `Light` |
  | `move_hand` | `Left`, `Right` | `Left` |
  | `seated` | `true`, `false` | `false` |

  The game menu's VR page changes them from inside the game (VR6, below), and so can a game's own scripts (`UserGameSettings`' `XR` properties). VR5 on its own had a stopgap, both sticks held clicked in for 0.6 s changing between Teleport and Smooth; VR6 took it out, since a game may bind the stick clicks.
- Known limits: in a hosted or joined game the wearer's own steps and teleports aren't part of the input the server replays yet (`character::Drive`), so the server would pull the body back; stick and key walking is unaffected. A dash doesn't check the straight line between the two places (the view passes through what's between; the body doesn't travel it). Teleport points while scripts hold the camera too. No sound yet for the arc or arriving.
- Checked on Monado's remote-controlled headset in the cloud (below), with `crates/samples/projects/character`: pushing the left stick draws the blue arc from the left hand to the ring and its arrow in both eyes; turning the stick turns the arrow; letting go fades the view and the wearer stands at the ring facing the arrow's way; a flick of the right stick turns the view 45°; holding both sticks clicked logs `VR movement: Smooth` and writes `vr.json`; walking on the stick then closes the vignette round the middle of each eye, and stopping opens it. Not yet checked on the Quest, where the feel is judged.
- Tests: `character` `tests/wearer.rs` (an arc lands on the floor in reach; not on a wall, beside one, under a low ceiling or on a steep slope; a teleport stands the body at rest; a head through a wall is known and one over a table isn't); `player` `vr/moving.rs` (the settings file; snap and smooth turns; the stick pointing, turning the arrow and letting go; and against a real character and world: a blink, a dash, red landings, smooth walking by head and by hand, turning on the spot, real crouch and seated height, the wall fade), `vr/pointer.rs` (the arc's and marker's pieces) and `vr/controllers.rs` (the swap); `render` `tests/stereo.rs` (the vignette closes in round straight ahead in each eye, the fade reaches black, and no shade changes nothing).

**VR6** (2026-12-08): the game's screen UI in the headset, and the game menu's VR page.

- **The panel.** A headset has no screen for a game's screen UI (its HUD, its menus, the chat) to lie on, so it stands on a flat panel in the world: 1.6 by 0.9 m, 1.5 m in front of the wearer and a little below their eyes, upright and facing them (`player::vr::panel`). The game sees a screen of 1280 by 720 pixels (`panel::PIXELS`): that is what `Camera.ViewportSize` reads, what a `Screen` is laid out and scaled for, and what pointer positions are in. The mirror window shows the left eye, panel and all.
  - It is kept in the room, so turning on the stick or teleporting carries it along, and it **follows lazily**: it stays put while the wearer looks around it, and comes round in front of them (easing, about a third of a second) once they have turned more than 0.6 rad from it, walked 0.45 m or risen or sunk 0.3 m. With the game menu open it waits for a wider turn (1.15 rad), so glancing along a long menu doesn't drag it; opening the menu brings it straight in front.
  - It is drawn only while the game has screen UI to show, and nothing else of the frame changes when it isn't.
- **How it's drawn** (`render` `renderer/eye_panel.rs`, `eye_panel.wgsl`, `renderer/ui_frame.rs`). Once a frame the UI's draw items are drawn by themselves into a picture of the panel's pixels (`draw_panel_picture`: the same layers, text, images and turned text as on a window, now `prepare_ui` and `encode_ui`, which a flat frame calls too). Each eye then draws that picture on the panel's rectangle over its finished picture, after post-processing, so the UI isn't tone-mapped, bloomed or anti-aliased away, as on a window. The pass reads the scene's depth (kept past the scene pass for it; multisampled depth is read a sample at a time) and leaves the panel out of a pixel only where something is nearer than the panel **and** within arm's reach of the eye (1.1 m, `EyePanel::within_reach`): the wearer's hands and what they hold pass in front of it, and a wall or a door behind it never cuts through a menu. `Renderer::render_eyes` takes the panel (`EyePanel`: where it is, its size, its pixels, the pointer's dot, how solid).
- **Pointing.** A controller's aim pose that meets the panel is the game's pointer (`App.pointer`, as the mouse is on a window): a thin beam runs from the hand toward the panel and a white dot shows where it lands. The trigger of that hand is the pointer's button while the game menu is open or the pointer is on something to click (a button, text box, slider, toggle or dropdown of the last frame's layout, or anywhere while a dropdown's list is open); a pull there is a click and isn't also the game's trigger (so pressing a HUD button doesn't fire), and anywhere else the trigger is the game's as before. Both hands can point: the one that last pulled its trigger at the panel leads (the turning hand to begin with), the other takes over when the first aims away. A click ticks the hand's controller. With the menu open the pointing hand's stick scrolls the list under the pointer (as a mouse wheel does). Dragging a slider works as with a mouse: hold the trigger and move the hand.
  - The mouse still works in the mirror window (its position is scaled to the panel's pixels), for whoever sits at the PC.
  - A `BillboardGui`, which is laid out for a camera, is laid out for one at the wearer's head looking at the panel's middle with the panel's field of view (`UiFrame.seen_from`), so it lands on the panel roughly over what it labels.
- **The game menu** (the templates' menu kit, `templates/shared`). The controller's menu button is the input map's Menu action already (VR4), so it opens in the headset as Escape opens it on a desktop, on the panel. Its Settings card has a **VR** page, shown only to someone playing in a headset: Movement (Teleport or Smooth), Teleport arrival (Blink or Dash), Teleport reach, Smooth direction (Head or Hand), Turning (Snap or Smooth), Snap angle, Smooth turn speed, Comfort vignette (Off, Light, Strong), Move hand (Left or Right) and Seated. A change holds from that frame and is kept in `vr.json`. `MenuSettings.VRPage = false` leaves the page out.
- **For scripts.** The page is ordinary menu kit rows bound by name to new `UserGameSettings` properties (LocalScripts), which a game's own settings menu can use the same way: `XRActive` (read only: the game is being played in a headset), `XRMoveMode` (`Enum.XRMoveMode`), `XRTeleportStyle`, `XRTeleportReach`, `XRMoveDirection`, `XRTurnMode`, `XRSnapAngle`, `XRTurnSpeed`, `XRVignette`, `XRMoveHand` (`Enum.XRHand`) and `XRSeated` (`script/src/xr_settings.rs`). They are the player's own, like the display mode: the host hands them in (`ScriptRuntime::set_xr(settings, active)`) and takes a script's change (`take_xr_change`); the player applies it to the mover and saves `vr.json` (`Vr::set_settings`). `player::vr::moving::Settings` is now that same type (`script::XrSettings`), with the file's reading and writing added to it in the player. VR9's `XRService` will sit on top of these.
- Known limits: bare tracked hands can't point yet (a hand has no aim pose until hand interaction is read: the menu needs controllers, or the mouse at the PC); the panel is one flat sheet (a HUD pinned to the screen's corners is at the panel's corners, not round the wearer); a `BillboardGui` sits on the panel, not at its part's depth; typing into a text box needs the PC's keyboard (no keyboard in the headset); the panel doesn't dodge walls (close to one it is drawn over it, since only what is within reach hides it); in the editor's Play the properties read `XRActive` false until VR7.
- Checked on Monado's remote-controlled headset in the cloud (below), with a project made from the Third Person template: its HUD (the Menu button, the coin count, the leaderboard) stands on the panel in both eyes; a controller held so that its aim meets the Menu button shows the beam and dot, and its trigger opens the game menu with the menu closed (and didn't reach the game); with further clicks Settings opens, then the VR tab, then the Movement dropdown, and choosing Smooth writes `"move": "Smooth"` to `vr.json`; holding the trigger on the Snap angle slider and moving the hand drags it to 90°; the stick scrolls the page to its last rows; the hand and the beam pass in front of the panel; after Resume the left stick walks the character with the vignette, with no teleport arc. Not yet checked on the Quest (how readable the panel is at its size and distance, and how steady a real hand's pointer is, are for that run).
- Tests: `render` `tests/stereo.rs` (the UI's picture stands where a thing in the world would in each eye, further apart than the wall behind; a block within reach hides it and a far one doesn't; a shorter reach; the pointer's dot; half solid; UI with no panel, and a panel with no UI, change nothing; a ray lands on a panel in its pixels) and the flat UI tests unchanged; `player` `vr/panel.rs` (the panel stays while the wearer looks about and comes round when they turn or walk; a hand's aim lands in pixels; the stick's scroll) ; `script` `user_settings_tests.rs` (the properties, their limits, the host's hand-in and take); the templates' `tests/menu.spec.lua` (the VR tab hides outside a headset, its rows are bound).

## Testing without a headset

As for [Axcenity XR](../xr/README.md): Ubuntu's `libopenxr-loader1 libopenxr1-monado monado-service mesa-vulkan-drivers xvfb`, then on a virtual display `sleep 900 | XDG_RUNTIME_DIR=/tmp/xdg SIMULATED_ENABLE=1 monado-service` and, with the same `XDG_RUNTIME_DIR` and display, `axcenity-player --vr crates/samples/projects/part`. Monado's own window shows both eyes. A debug build on lavapipe takes minutes to its first frame.

Monado's simulated headset has no hands or controllers. Its remote-controlled devices do (a headset, two controllers, and both hands tracked, held still in front of the wearer): put `{"active": "remote", "remote": {"version": 0, "port": 4242}}` in `~/.config/monado/config_v0.json` and start `monado-service` without `SIMULATED_ENABLE`. VR3's hands were checked this way, with `crates/samples/projects/character`: both eyes show the game from the character's head, its own body left out, the hands where Monado holds them, and holding W in the window walks the character and takes the view along.

The remote-controlled devices are driven over TCP port 4242: Monado sends its `struct r_remote_data` twice on connecting (its starting state, then the latest), and takes the whole struct back each time something changes (sticks, triggers, clicks, whether a controller is on and whether its hand is tracked). The layout is in Monado's `src/xrt/drivers/remote/r_interface.h` and changes between versions, so write the driver against the installed version's source (`apt-get source monado`). VR4's controllers and VR5's movement were checked this way. The struct also holds each controller's pose (orientation, then position, at its start): a controller left at Monado's upright pose aims straight ahead, so moving its position across and up moves where its aim meets the UI panel, 800 of the panel's pixels to a metre; VR6's pointing was checked that way (the head is at 0, 1.6, 0, so the panel's middle is at 0, 1.5, -1.5). lavapipe builds a shader the first time a view needs it, so the first frame after a teleport or a turn can take minutes there: a driver script should wait for frames (the `frames in` lines `RUST_LOG=axcenity_player::vr=debug` logs), not for seconds. With hand tracking off for a controller, the hand is drawn holding it; Monado holds the controllers level, so the hands hang from the wrist there, which a real controller's tilt doesn't do.

On Fedora with WiVRn as a Flatpak there is no active runtime file, so name it: `XR_RUNTIME_JSON=/var/lib/flatpak/app/io.github.wivrn.wivrn/current/active/files/share/openxr/1/openxr_wivrn.json`. WiVRn answers only once the headset has connected; the window stays up meanwhile and closes normally.

## Not in the plan

- Standalone Quest (the game running on the headset itself): needs the Android port (AXP2), then AXP5.
- Windows runs (Meta Horizon Link, SteamVR): the code is the same, but they wait for a Windows PC with a real graphics card.
- Grabbing and throwing, a drawn body, moving with bare hands, a held Tool following the tracked hand.
