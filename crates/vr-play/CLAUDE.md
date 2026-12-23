# `vr-play`

- Playing a game in a VR headset, shared by the player (`--vr`) and the editor (Play ▸ VR Headset). Design, phases and how to test without a headset: `docs/research/vr-play/README.md`.
- `lib.rs` is `Vr` (the headset's session, `axcenity_xr`'s `PlaySession`, joined to a `Renderer` opened through OpenXR) and the room's place in the world; `rig.rs` places the room by the character's body; `hands.rs` draws the wearer's hands; `controllers.rs` makes the controllers the game's gamepad (number 200); `bare.rs` is a bare hand's ray and pinch (controller-free play); `moving.rs` is teleport, smooth movement, turning and comfort, with the settings (`script::XrSettings`, kept in `vr.json`); `pointer.rs` draws a teleport's arc and marker; `panel.rs` is the panel the game's screen UI stands on. Scripts' `XRService` is fed from `Vr::tracked`, `vibrate`, `take_teleported` and `set_movement`.
- It must know neither host: no `winit`, `egui`, player or editor types. A host passes what differs (a mirror window or none, its data folder, its input) and calls the hooks its frame has places for.
- Only Windows and Linux have a headset to drive: elsewhere `Vr` is a stub enum at the bottom of `lib.rs`. Keep its method signatures in step with the real one.
- Test movement against a real `World` and character as `moving.rs`'s tests do. One OpenXR session runs at a time in a process.
