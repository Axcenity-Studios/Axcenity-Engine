# `camera`

- Webcams for face capture: `cameras()`, `Camera::open`, `next()` gives RGB. Design and state: `docs/research/face-capture.md` (C3).
- Linux is our own V4L2 code (`linux.rs`, kernel structures as byte buffers at the header's offsets, 64-bit only; the request-number test pins them). Don't switch Linux to `nokhwa`: its binding needs libclang at build time.
- Windows and macOS use `nokhwa` with its decoding off; `convert.rs` turns pictures into RGB. Check those with `cargo clippy --target x86_64-pc-windows-gnu` (mingw) and `aarch64-apple-darwin`.
- Pictures are never saved or sent from here.
