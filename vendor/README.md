# Patched dependencies

Copies of crates.io releases with small Axcenity fixes, used through
`[patch.crates-io]` in the workspace `Cargo.toml`. They are left out of the
workspace (`exclude = ["vendor"]`), so they aren't linted or formatted as ours.
Each keeps its own license, in its folder (rapier: Apache-2.0, `LICENSE`,
https://github.com/dimforge/rapier; egui and egui-wgpu: MIT OR Apache-2.0,
`LICENSE-MIT` and `LICENSE-APACHE`, https://github.com/emilk/egui;
wgpu-hal: MIT OR Apache-2.0, `LICENSE.MIT` and `LICENSE.APACHE`,
https://github.com/gfx-rs/wgpu; accesskit_macos: MIT OR Apache-2.0,
`LICENSE-MIT`, `LICENSE-APACHE` and `LICENSE.chromium`,
https://github.com/AccessKit/accesskit). rapier's, egui's, egui-wgpu's and accesskit_macos's
crates.io releases ship no license file, so theirs are their repositories' at the
commit `.cargo_vcs_info.json` names. Every change is marked
`AXCENITY PATCH` in the code (Apache-2.0 asks that changed files say so),
and `NOTICE` names the copies.

## rapier3d 0.36.1

The release as published on crates.io (`.cargo_vcs_info.json` names its
upstream commit), with five changes:

- `src/geometry/narrow_phase/pair_update.rs`: contact recycling (reusing a
  pair's contact points while the pair has barely moved) skipped every pair
  with an active hook. Pairs whose only hook is `MODIFY_SOLVER_CONTACTS` are
  now recycled too, keeping what the hook last set. Axcenity's hook
  (`physics/src/material.rs`) mostly sets friction and restitution, which
  depend on the two colliders and not on where they are; the one part that
  depends on where they are (`physics/src/joints.rs` `Apart`, contacts near
  a ball socket dropped) gives what it gave while the pair barely moved.
  Without this, parts
  with friction or elasticity weights other than 1 (Ice, Rubber, custom
  `PhysicalProperties`) never kept their contacts, and a stack of ten of them
  toppled where Plastic stood (`physics` test
  `a_stack_of_ice_blocks_stands_like_plastic`).
- `src/control/ray_cast_vehicle_controller.rs`: `Wheel::roll_influence` is
  public (upstream has it private with a "make this public?" note), so a
  VehicleSeat's `BodyRoll` can say how far the car leans in a turn
  (`physics/src/vehicles.rs`).
- `src/dynamics/ccd/sweeps.rs`: continuous collision stopped a fast body
  at any pair the contact hook kept, even one whose solver flags have no
  `COMPUTE_RIGID_IMPULSES` (contacts the solver doesn't push apart). Such a
  pair is now a pseudo pair, as one with mismatched solver groups is
  (`pair_hook_pushes`). Axcenity's hook answers that for a truck going
  through a standing breakable part it breaks (`physics/src/ploughs.rs`);
  without this, the truck still stopped at each part of a fence for a step
  (`physics` test `a_truck_goes_through_the_showcase_fence_without_slowing`).
- `src/dynamics/solver/joint_constraint/joint_constraint_helper.rs`:
  angular limits on several axes at once (a ragdoll's hip, limited each way
  on its own). `angle_parts` reads each swing axis (Y, Z) on the relative
  turn's swing, with its twist about X taken out (`r = swing * twist`),
  where upstream read every axis on the whole turn, so a twist mixed into
  both swings; `angle_gradient` makes each limit row's gradient that
  measure's exact one, where upstream used the plain axis, which it is
  only for a turn about that axis alone; `motor_angular` reads its angle
  and pushes along it the same way, so a ball socket's spring toward a
  target off one axis (a powered ragdoll's hip) pulls straight toward it
  (`a_stiff_ball_socket_holds_its_arm_at_its_target_orientation`). Without them an arm held between
  two swing limits slid 20° to 70° past one, and a twist limit didn't hold
  while the joint was swung (`physics` tests
  `a_ball_socket_held_at_two_swing_limits_at_once_stays_within_both`,
  `a_ball_socket_twist_limit_holds_while_it_is_swung_to_a_limit`). With
  only X limited, or no twist, the reading is upstream's. The multibody
  path (`generic_joint_constraint_builder.rs`, `limit_angular_generic`) is
  unchanged; Axcenity's joints don't use it.
- The same file, `limit_angular` and `limit_angular_coupled`: an angle past
  its limit is pushed back at up to `ANGULAR_MAX_CORRECTIVE_VELOCITY` (30)
  radians a second, where upstream capped it at
  `max_corrective_velocity()`, a speed in length units a second (3 at the
  default scale) read as radians. At our gravity (20 times Earth's) a
  fallen ragdoll's weight pushed a limb on faster than 3 radians a second
  pushed it back: in 15 of 36 hard falls a hip, wrist or elbow was left up
  to 74° past its limit, and joints were more than 10° past one in over a
  third of the frames; now none is left past one and it's under 1% of the
  frames (`player` test
  `hard_falls_end_with_the_arms_out_of_the_chest_and_every_joint_within_its_limits`).

### Upgrading rapier

Copy the new release from `~/.cargo/registry/src/*/rapier3d-<version>`,
carry the changes over (search for `hooks_involved` and `AXCENITY PATCH`),
and run the physics tests. Drop the copy once upstream recycles pairs like these.

## egui-wgpu 0.36.2

The release as published on crates.io (`.cargo_vcs_info.json` names its
upstream commit), with one change:

- `src/winit.rs`: `Painter::paint_and_update_textures` always called winit's
  `Window::pre_present_notify` before presenting. It now does so only while
  `egui_wgpu::winit::set_pre_present_notify` says to (on by default, as
  upstream). Under Wayland that call makes winit hold the next
  `RedrawRequested` back until the compositor says the frame was shown, and
  the compositor can't show a frame before the GPU has finished it: with a
  heavy viewport the editor's CPU and GPU took turns, each idle while the
  other worked (Desert Homestead with ray tracing: 27 frames a second, 41
  without the wait, in a debug build). The editor turns the call off while
  its frames miss the display's refresh and back on when they fit in one
  (`EditorApp::pace_display`, `axcenity_render::FramePacer`, ADR-0052).
  On Windows, macOS and X11 the call does nothing either way.

## egui 0.36.2

The release as published on crates.io (`.cargo_vcs_info.json` names its
upstream commit), with one change:

- `src/widgets/button.rs`: a button drawn without its frame while idle (an
  unselected `Button::selectable`, or `frame_when_inactive(false)`) kept
  the inner margin `button_style` gives, which is the button padding less
  the outline's width, but dropped the outline, so it was 2 points narrower
  and shorter than the same button hovered, pressed or selected. A row of
  them that just fit its window wrapped when the pointer came onto one,
  the window changed height, the pointer left the button and the row
  unwrapped again, over and over (Paul's Phases window, 2026-12-25). The
  idle frame now has an invisible outline of the same width. Test:
  `editor-kit` `widgets::button_tests`.

### Upgrading egui

Copy the new release from `~/.cargo/registry/src/*/egui-<version>` and
carry the change over (search for `AXCENITY PATCH`), unless upstream has
fixed it (`button_tests` passes without it). Then the same for egui-wgpu:
copy the new release from `~/.cargo/registry/src/*/egui-wgpu-<version>`
(the same version as `eframe`'s), carry the change over (search for
`pre_present_notify`), and run the editor with `AXCENITY_FRAME_LOG=1` on a
heavy project, with and without `AXCENITY_FRAME_CALLBACKS=on`
(`docs/benchmarks.md`). Drop the copy once upstream lets an app choose.

## wgpu-hal 30.0.1

The release as published on crates.io (`.cargo_vcs_info.json` names its
upstream commit; its `examples` folder, which the build doesn't use, left
out), with three changes:

- `src/dx12/disk_shader_cache.rs` (new) and `src/dx12/device.rs`
  `load_shader`: DXC's compiled shaders are kept on disk between launches.
  wgpu keeps DirectX 12 shaders only in memory, so every launch ran naga and
  DXC again for every shader: about 10 s on all 8 threads at every start on
  a Radeon 610M, 0.9 s on an RX 9070 XT
  (`docs/research/cross-platform-expansion/windows-checks.md`). Each shader
  is a file named by an FNV-1a hash of this wgpu-hal's version, the compile
  switches, the stage, shader model, entry point and the HLSL naga wrote,
  and the file holds that key in full: only an exact match is used (as
  `CompiledShader::Precompiled`, which wgpu-hal already had). Files are
  written whole and renamed into place. FXC's output isn't kept. Nothing is
  kept until a folder is set with `wgpu::hal::dx12::set_shader_cache_folder`,
  which `render::adapters::instance` does on Windows (the pipeline cache's
  folder, `Pipelines\DXIL`; `AXCENITY_PIPELINE_CACHE=off` turns it off).
- `src/vulkan/device.rs` `create_render_pipeline`, `create_compute_pipeline`:
  a debug-level log line before and after each `vkCreate*Pipelines`, with
  the pipeline's label and how long the driver took
  (`RUST_LOG=wgpu_hal::vulkan=debug`). A phone's driver stalled for 16 s in
  one and lost the device, and wgpu names pipelines only by ID; with these
  the stalling one and the slow ones show (2026-12-22).
- `src/vulkan/device.rs` `keep_shader_debug_info`: the WGSL source's lines
  go into SPIR-V only when `AXCENITY_SHADER_DEBUG_INFO=1` asks. wgpu asks
  for them whenever `InstanceFlags::DEBUG` is set, as every debug build
  sets it, and naga's SPIR-V writer finds each statement's line by counting
  line breaks from the source's start (`naga::Span::location`), so a
  shader's build grows with the square of its length. Opening a forest
  project in a debug editor spent about 20 s of the CPU there and took 89 s
  instead of 70 (cloud, lavapipe, cold driver cache, 2026-12-30). The lines
  only help a shader debugger such as RenderDoc step through the WGSL; debug
  labels and validation stay as wgpu sets them.

### Upgrading wgpu

Copy the new release from `~/.cargo/registry/src/*/wgpu-hal-<version>` (the
same version as `wgpu`'s), carry the change over (search for `AXCENITY
PATCH`), `cargo check --target x86_64-pc-windows-gnu -p axcenity-render`,
and time two starts of a project on Windows: the second's `graphics
pipelines ready` should be well under the first's. Drop the copy once
wgpu keeps DirectX 12 shaders between launches itself.

## mlua 0.12.2 (web player)

The release as published on crates.io (`.cargo_vcs_info.json` names its
upstream commit; MIT, `LICENSE`, https://github.com/mlua-rs/mlua), without
its benches, examples, tests and docs, with one change:

- `src/luau/heap_dump.rs`: on `wasm32-unknown-unknown` (the web player,
  `crates/player-web`) a heap dump returns `None`. It writes the dump to a C
  `tmpfile()`, and the `libc` crate describes no C library for that target
  (the web player links wasi-libc's), so the release doesn't build there.
  `heap_dump.rs` and `src/luau/json.rs`, which only heap dumps use, allow
  their unused imports and code on that target.

## accesskit_macos 0.26.3 (macOS)

The release as published on crates.io (`.cargo_vcs_info.json` names its
upstream commit), with one change:

- `src/subclass.rs` is upstream's from accesskit_macos 0.27.2 (0.26.3's was
  0.27.1's, unchanged), which fixes AccessKit issue #823 (PR #835). The
  adapter gives each window's view a subclass of its own for screen
  readers, and set the view's class back when it was dropped, as eframe
  does when a window closes. AppKit's Touch Bar code watches the first
  responder with key-value observing, which subclasses the view again;
  setting the class back threw those watchers away, and AppKit's next
  `removeObserver` raised an `NSRangeException` that aborted the editor
  (`Cannot remove an observer <_NSTouchBarFinderObservation> for the key
  path "nextResponder" from <WinitView>`, Paul's MacBook, 2026-12-25). It now
  leaves the class alone while key-value observing sits on top of it.
  eframe 0.36 builds on accesskit 0.24, so the fixed 0.27.2 (accesskit 0.25)
  can't be used as it is.

### Upgrading egui

Drop this copy once `eframe` builds on accesskit_macos 0.27.2 or later
(egui 0.37 builds on accesskit_winit 0.34, which takes 0.27). Until then,
compare `src/subclass.rs` with the newest 0.27 release's, and check that it
still builds: `cargo check -p accesskit_macos --target aarch64-apple-darwin`.

## tract-tflite 0.23.12 (face capture)

The release as published on crates.io (`.cargo_vcs_info.json` names its
upstream commit; MIT OR Apache-2.0, `LICENSE-MIT` and `LICENSE-APACHE` from
https://github.com/sonos/tract at that commit), with one change:

- `src/ops/array.rs`: a `STRIDED_SLICE` with `shrink_axis_mask` set is
  read instead of refused. tract-core's `StridedSlice` already drops the
  shrunk axes; only the check was too strict. Google's face blendshapes
  model (`face_blendshapes.tflite` in `face_landmarker.task`, which
  `crates/facecap` downloads) slices that way, so the face weights didn't
  load without it.
