# Portability

Which platforms the engine targets, and how file access stays portable.

Desktop comes first, with Windows and Linux as the primary platforms. macOS still builds and ships in releases, but it's secondary: a change doesn't have to be verified there. Mobile and web aren't immediate priorities ([development policy](../development-policy.md#platforms)); the cross-platform expansion (below) prepares the player for them without changing a desktop frame, so don't give up a desktop capability for them, but avoid platform-specific dependencies where practical. All runtime file access goes through the asset system (the `assets` crate, since Phase 17), never direct `std::fs` calls in gameplay code, so web and mobile stay possible later. The one exception is save slots, which the `save` crate reads and writes in the player's data folder (`save::game_folder`, per OS; see `docs/architecture/saves.md`).

## Other targets

The cross-platform expansion (`docs/research/cross-platform-expansion/`) takes the player to Android, iOS and iPadOS and headsets. Until each target's phase starts it is a compile gate, not a supported platform: `scripts/check-targets.sh` (Windows: `scripts\check-targets.ps1`) runs `cargo check` of the player, and of the dedicated server except on iOS, for `aarch64-linux-android`, `x86_64-linux-android`, `aarch64-apple-ios`, `aarch64-apple-ios-sim` and `aarch64-unknown-linux-gnu`. A target whose Rust target or C toolchain (the Android NDK, Xcode, an ARM64 Linux compiler) is missing is skipped with what to install; `--strict` fails on a skip. Two feature checks need no toolchain and always run. The summary is saved to `target/target-check.txt`.

What the workspace sets per target:

- **Android** starts through **NativeActivity**: winit's `android-native-activity` feature (no Java or Gradle). `android-activity`, which winit uses there, refuses to build without an activity type.
- **iOS** has **no Luau code generator**: `crates/script` turns on mlua's `luau-jit` for every target but iOS, where the App Store forbids generating machine code at run time. `--!native` scripts run in the interpreter there, with the same results (`script::chunks::set_native`).
- `.config/hakari.toml` lists the five triples, so the workspace-hack's feature sets match what those builds resolve.

Passing the gate proves the code compiles for the target, not that it runs there; nothing runs on a phone or headset yet.

## Folders

Files the engine keeps outside a game or project go in three folders that the `platform` crate answers for (`axcenity_platform::data_folder`, `cache_folder`, `temp_folder`): data (save slots, the game's logs and settings, the player identity), cache (pipeline caches) and temp (a packed game unpacked to run). On desktop they come from the OS's environment, the same paths as always: data is `%APPDATA%\Axcenity`, `~/Library/Application Support/Axcenity` or `$XDG_DATA_HOME/axcenity` (`~/.local/share/axcenity`); cache is `%LOCALAPPDATA%\Axcenity\Cache`, `~/Library/Caches/Axcenity` or `$XDG_CACHE_HOME/axcenity` (`~/.cache/axcenity`); temp is the system's. Subfolders are named per OS (`axcenity_platform::folder_name`: `Saves` on Windows and macOS, `saves` elsewhere).

Android and iOS apps have no `HOME`, `APPDATA` or `XDG_*` to go by, so their host calls `axcenity_platform::set_host_folders` once at start, before anything asks, with the folders the OS gives the app (the activity's files and cache folders; the iOS container's `Library` and `tmp`). A folder the host leaves out keeps the OS's answer. The environment overrides `AXCENITY_SAVE_DIR` and `AXCENITY_PIPELINE_CACHE` still win over both. A crate that needs one of these folders asks `platform` rather than reading the environment itself; `platform` uses only the standard library, so `render` can read it without depending on `core`.

## The player as a library

`crates/player` is a library with one entry point, `axcenity_player::run(Launch)`, and a thin desktop program (`main.rs`) that calls it with the process's command line (AXP1-C). `Launch` holds the command line, the game when the host knows it (`Game::Folder`, `Game::File`, or `Game::Bytes`, a packed game's bytes, for Android and iOS hosts reading it from the app's package) and the event loop to run on (Android's host builds it from its activity). Flags, logs and exit codes are the same as the program's always were. A packed game, from a file or from bytes, is unpacked into the temp folder and removed when the player exits.

## Suspend and resume

Android and iOS take a window's surface away when the app goes to the background, and give one back when it returns. `Renderer::release_surface` waits for the GPU and drops the surface, keeping the device, pipelines and everything uploaded; `Renderer::attach_surface` makes a surface for the window (the same or a new one) from the same GPU, and fails if the new surface can't show the picture format the pipelines were built for. In between, `Renderer::render` draws nothing and returns, as while minimized. The player does this in winit's `suspended` and `resumed` (`crates/player/src/window.rs`); the game's simulation goes on as for a hidden window.

Desktop windows never get `suspended`, so the path is tested there by `surface_tests.rs` (100 times around drawn frames, no memory change; needs an X display, `xvfb-run` in a container) and by a soak switch: `AXCENITY_TEST_SUSPEND_EVERY=<frames>` suspends and resumes the player every so many frames shown.

## Starting the renderer

Making the window's renderer opens the device and compiles every pipeline, which took 13 s at every start and 48 s at the first on a Radeon 610M under DirectX 12 (DXC on every launch, then AMD's own compiler; AXP1 Windows checks, 2026-12-02). A window whose thread is busy that long is "Not Responding" on Windows and ignores its close button, and Android reports an app that doesn't answer. So the player makes its window's surface on the window's thread (`render::WindowSurface`, which macOS and iOS need there) and the rest on a thread of its own (`Renderer::on_surface`, `player::window::Starting`); the event loop looks for it every 30 ms and closes at once if asked. The settings the game starts with are worked out on that thread as soon as the card is known (`on_surface`'s `settings`), so the pipelines are made once, for their sample count, not once for the defaults and again for the game's. A suspend while it is made drops the new renderer's surface when it arrives, and a resume after that takes the window's surface again.

## Headset views

A headset eye's camera can tilt with the head and its picture is off-centre. `DrawList::view` (`render_types::View`, AXP1-E) holds both: `up` rolls the picture around the line of sight (`None` keeps the world's +Y), and `projection` is `Projection::Symmetric` (the desktop camera: `Camera::fov_y_degrees` tall, as wide as the target) or `Projection::Angles { left, right, up, down }`, each edge's angle in radians as OpenXR reports an eye's field of view (`XrFovf`: left and down negative). The default view is the desktop's, and `scene::build_draw_list` always sets it; a headset host sets it per eye: `Renderer::render_eyes` does, from each `EyeView` (the eye's place, the way it is turned and its edges' angles), for a game played with `--vr` ([VR play](../research/vr-play/README.md)).

The renderer builds the camera's matrices from it in one place (`renderer/lighting.rs`, `view_matrices`), and every pass reads them there. What was sized from the field of view (shadow cascades, the sun's reach for ray traced shadows, the level of detail, ray traced shadows' pixel size) uses `View::half_extent`, which for an off-centre picture is the smallest centred one holding it. Reflection and light probe bakes always use the default view.

## Smaller GPUs

`axcenity_render::adapters::small_gpu()` is the smallest GPU the engine is checked against (AXP1-F): WebGPU's default `wgpu::Limits`, compute shaders, and none of a desktop GPU's optional features, so no BC-compressed textures (cooked textures are decoded), no timestamps (no GPU timing) and no ray queries. Android's floor (Vulkan 1.1, API 29) and iOS's (Metal) have at least this. The render tests and the player's `every_example_renders` open their devices with it, so the fallbacks a phone takes run in every test, and wgpu checks every bind group layout against these limits.

`renderer/tests/gpu_limits.rs` parses every shader module the player builds and counts what each entry point binds (storage and uniform buffers, sampled and storage textures, samplers, acceleration structures, bind groups, vertex attributes); each must fit `small_gpu`'s limits, and a new `.wgsl` file must be in a checked module. Run it with `AXCENITY_GPU_REPORT=<file>` to write the table, which marks counts over wgpu's downlevel limits (4 storage buffers a stage, which some older Android drivers report). The table at AXP1-F is `docs/research/cross-platform-expansion/gpu-resources.md`: the scene's vertex shader uses all 16 vertex attributes, its fragment shader 15 of 16 sampled textures, and the lit fragment shaders 6 to 7 storage buffers (ray traced GI's probe trace 8, the limit).
