# `xr`

- Axcenity XR: headset tracking as plain data (`frame.rs`: `TrackedFrame`, OpenXR's 26 hand joints, controllers; packed into a take file's raw rows), headsets (`headset.rs`: the `Headset` trait, `Replay`), recording (`recorder.rs`), and solving frames onto a humanoid rig as an `assets::Take` (`solve.rs`: `Solver`, `Calibration`). `synth.rs` makes frames from a posed rig for tests. Design and phases: `docs/research/xr/README.md`; file format: `docs/project/animation-files.md` (Take files).
- Depends on `anim` (roles, IK) and `assets` (rigs, `XrTakeFile`). The take file's bytes are `assets`' (`xr_take.rs`); what a raw row means is this crate's (`frame::RAW_LAYOUT`): change both together and raise the layout name.
- XR1 has no OpenXR and no `unsafe`; XR2 adds the OpenXR session in `src/openxr/`, the only place allowed `unsafe`.
