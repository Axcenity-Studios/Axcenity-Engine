---
date: 2026-12-23
---
- **A bare VR hand opens the menu, teleports and snap turns** (controller-free play H2 and H3; new `vr-play` `palm_menu.rs`, `bare_moves.rs`; `panel::PinchDrag`, `controllers::bare_as_pad`, `Mover::drop_teleport`): a bare hand's ray points at the screen UI and a pinch clicks it, a pinch dragged on the open menu scrolls it, and a button on the turning hand's palm, touched by the other index fingertip, is the menu button. A move-hand pinch off the panel throws the teleport arc and letting go goes there (opened flat, it doesn't), and a turn-hand pinch swiped 8 cm sideways snaps a turn; the gestures are fed to the mover as its sticks. `docs/research/vr-play/README.md`.
