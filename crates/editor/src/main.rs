//! Axcenity Editor: open a project folder, look around it in a 3D viewport,
//! and see its Instance tree in the Explorer.
//!
//! Phase 12: insert, select, move, edit, rename, delete, duplicate and
//! regroup parts, with undo, and save. Play runs the game in the viewport,
//! and Stop puts the world back as it was.
//! Built on eframe (egui's app framework), which owns the window and the GPU
//! device; the viewport draws with the same renderer as the player.

// Release builds on Windows are GUI programs, so no terminal window opens
// beside them; `attach_parent_console` still prints to a terminal that
// started one (`axcenity_release::console`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// The shared UI base lives in the editor kit crate; these keep its modules
// at `crate::theme`, `crate::widgets` and so on (roadmap G11).
#[cfg(test)]
use axcenity_editor_kit::snapshot;
use axcenity_editor_kit::{
    color_palette, css_syntax, lua_syntax, opener, panels, responsive, screen, wheel, widgets,
};
// Panel families in crates of their own, under their old module names.
use axcenity_editor_advisor as advisor;
use axcenity_editor_benchmark as graphics_benchmark;
use axcenity_editor_model_studio as model_studio;
use axcenity_editor_node_graph as node_graph;
use axcenity_editor_toolbox as toolbox_panel;
use axcenity_editor_ui_designer::{self as ui_designer, style_panel, ui_handles};
// The viewport tools, shared with the studios, under their old module names.
use axcenity_editor_tools::{gizmo, props, shortcuts, snapping, tree};

mod angular;
mod anim_import;
mod animation;
mod app;
mod asset_browser;
mod asset_check;
mod asset_inventory;
mod asset_libraries;
mod autocomplete;
mod behavior_tree;
mod blender;
mod block_editor;
mod bookmarks;
mod build_game;
mod build_tools;
mod character_studio;
mod character_workspace;
mod climate_inspector;
mod command_palette;
mod console;
mod constraints;
mod cooking;
mod data_table;
mod debris_studio;
mod dialog;
mod dialogue_editor;
mod effect_editor;
mod environment_presets;
mod explorer;
mod find_in_scripts;
mod fracture_view;
mod game_tests;
mod global_assets;
#[cfg(test)]
mod graph_keys_tests;
mod history;
mod import_dialog;
mod layers;
mod layout;
mod levels;
mod loading;
mod lod_inspector;
mod luau_check;
mod luau_lsp;
mod material_editor;
mod material_graph;
mod mixer;
mod movie;
mod new_project;
mod output;
mod panorama;
mod people_history;
mod photo_match;
mod phases;
mod physics_drop;
mod placing;
mod play;
mod plugins;
mod prefab_menu;
mod profiler;
mod properties;
mod prototype;
mod rebuild;
mod relaunch;
mod ribbon;
mod ribbon_tabs;
mod scatter_pane;
mod scene_folds;
mod script_completion;
mod scripts;
mod sequencer;
mod sheets;
mod side_warnings;
mod spawning;
mod splines;
mod start;
mod surface;
mod surface_brush;
mod tags;
mod team_board;
mod terrain_studio;
mod texture_turn;
mod theme;
mod thumbnail;
mod toast;
mod tree_studio;
#[cfg(test)]
mod ui_cost_tests;
mod version_explorer;
mod viewport;
mod voices;
mod watcher;
mod watches;
mod water_inspector;
mod weather_inspector;
mod window_frame;

use std::path::PathBuf;

use eframe::egui;

use crate::app::EditorApp;

/// The editor's name to eframe, which keeps its settings in a folder of
/// this name (`eframe::storage_dir`); the global assets are there too.
pub const APP_ID: &str = "Axcenity Editor";

/// The window's app ID on Linux: the name of `packaging/linux/axcenity-editor.desktop`
/// without `.desktop`.
const DESKTOP_ID: &str = "axcenity-editor";

/// The logo at 256×256, from `assets/branding` (see its README), built into
/// the program. Windows and X11 show it; macOS and Wayland ignore window icons.
const ICON_PNG: &[u8] = include_bytes!("../../../assets/branding/icon-256.png");

/// The logo as a window icon. If it can't be decoded, eframe's default icon
/// is used and the reason goes to the log.
fn window_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(ICON_PNG).unwrap_or_else(|err| {
        log::warn!("no window icon: {err}");
        egui::IconData::default()
    })
}

/// The window's size at launch: 1280 × 800, or `AXCENITY_WINDOW_SIZE=WxH`
/// for a timed run at someone's own window and panel layout
/// (`docs/benchmarks.md`).
fn window_size() -> [f32; 2] {
    std::env::var("AXCENITY_WINDOW_SIZE")
        .ok()
        .and_then(|text| {
            let (width, height) = text.split_once('x')?;
            Some([width.trim().parse().ok()?, height.trim().parse().ok()?])
        })
        .filter(|[width, height]: &[f32; 2]| *width >= 800.0 && *height >= 500.0)
        .unwrap_or([1280.0, 800.0])
}

/// eframe's GPU setup, plus timestamps where the GPU can take them, so the
/// Profiler can show the viewport's GPU time (the player never asks for
/// those), and BC7 for cooked textures.
fn wgpu_options() -> eframe::egui_wgpu::WgpuConfiguration {
    use axcenity_render::wgpu;
    use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};

    let mut setup = WgpuSetupCreateNew::without_display_handle();
    // The same card and API as the player: DirectX 12 on Windows
    // (`axcenity_render::adapters`).
    setup.native_adapter_selector = Some(std::sync::Arc::new(|adapters, surface| {
        axcenity_render::adapters::pick(adapters, surface)
            .ok_or_else(|| "no graphics card can draw to this window".to_owned())
    }));
    let base = setup.device_descriptor.clone();
    setup.device_descriptor = std::sync::Arc::new(move |adapter| {
        let mut descriptor = base(adapter);
        // Cooked textures go up as BC7 where the GPU reads it.
        descriptor.required_features |= adapter.features()
            & (wgpu::Features::TIMESTAMP_QUERY
                | wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES
                | wgpu::Features::TEXTURE_COMPRESSION_BC);
        // Hardware ray tracing, if Settings > Graphics turned it on and the
        // GPU has it (`axcenity_render::adapters::with_ray_queries`).
        axcenity_render::adapters::want_ray_tracing(app::settings::saved_ray_tracing());
        axcenity_render::adapters::with_ray_queries(adapter, &mut descriptor);
        // The driver's compiled pipelines kept on disk, where the card
        // offers it (Vulkan; `axcenity_render::pipeline_cache`).
        axcenity_render::pipeline_cache::with_pipeline_cache(adapter, &mut descriptor);
        descriptor
    });
    eframe::egui_wgpu::WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}

/// What `axcenity-editor --help` prints.
fn usage() -> String {
    format!(
        "usage: axcenity-editor [<project folder>] [{host} | {join} <invite link>]\n\
         \x20      axcenity-editor {studio}\n\
         \x20      axcenity-editor {new} <where> [--template <name>] [--name <project name>]\n\
         \x20      axcenity-editor {build} <project folder> <output folder> [--target windows|macos|linux[,...]|all] [--profile <name>]\n\
         \x20      axcenity-editor {cook} <project folder>\n\
         \x20      axcenity-editor {grow} <project folder> [<species> | <recipe> | <name>=<species>[,seed=..][,height=..][,detail=..][,bark=..][,girth=..][,spread=..]...]\n\
         \x20      axcenity-editor {put_back} <project folder> [--apply]   (texture maps an earlier Organize moved)\n\
         \x20      {movie}\n\
         \x20      {synthetic}\n\
         \x20      axcenity-editor {mcp} <project folder>   (an MCP server for AI clients)\n\
         \x20      axcenity-editor --version [--json]\n\
         example: cargo run -p axcenity-editor -- crates/samples/projects/touched\n\
         With no folder the editor opens on the start screen.",
        host = app::team::HOST_FLAG,
        join = app::team::JOIN_FLAG,
        studio = character_workspace::FLAG,
        build = build_game::BUILD_FLAG,
        new = new_project::FLAG,
        cook = cooking::COOK_FLAG,
        grow = app::GROW_TREES_FLAG,
        put_back = app::PUT_BACK_FLAG,
        movie = movie::cli::USAGE.trim_start_matches("usage: "),
        synthetic = movie::synthetic::USAGE.trim_start_matches("usage: "),
        mcp = app::mcp::FLAG,
    )
}

fn main() -> eframe::Result {
    // Before any thread is started (it sets an environment variable): on
    // Linux, a VR runtime that is installed but not set as the active one
    // (WiVRn as a Flatpak) is used for this run, by Play in the VR Headset
    // and the Mocap view (`docs/research/vr-play/README.md`, VR8).
    let vr_runtime = axcenity_vr_play::adopt_installed_runtime();
    axcenity_release::console::attach_parent_console();
    // `--version` (and `--version --json`): this build's version, channel,
    // commit and toolchain, then exit.
    let all: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    if let Some(text) = axcenity_release::version_flag("axcenity-editor", &all) {
        println!("{text}");
        return Ok(());
    }
    // `--help` or `-h`: the ways to start the editor, then exit (QA-003).
    if axcenity_release::help_flag(&all) {
        println!("{}", usage());
        return Ok(());
    }
    // Same logging defaults as the player: warnings and errors, minus
    // harmless graphics driver chatter and the Linux window library's
    // (calloop's "Received an event for non-existence source", from
    // Wayland key repeat and frame timers). Set RUST_LOG to override.
    env_logger::Builder::from_env(
        env_logger::Env::default()
            .default_filter_or("warn,wgpu_hal=error,calloop::loop_logic=error"),
    )
    .init();
    if let Some(runtime) = &vr_runtime {
        log::info!(
            "no VR runtime is set as the active one: using {} for this run",
            runtime.display()
        );
    }
    // A panic writes a crash report with a backtrace (EA08-7): a release
    // editor on Windows has no terminal to print it to.
    axcenity_release::crash::install(
        "axcenity-editor",
        axcenity_platform::data_folder()
            .map(|data| data.join(axcenity_platform::folder_name("Crashes"))),
    );

    // An optional project folder to open, such as `crates/samples/projects/touched`.
    // `args_os` instead of `args` so folder names that aren't valid Unicode still work.
    // An editor relaunched into, after a rebuild or by Restart now (a
    // setting that needs a restart, such as Hardware ray tracing), gets
    // `--resume <handoff>` instead (see `relaunch.rs`).
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some(cooking::COOK_FLAG.as_ref()) {
        let Some(folder) = args.next() else {
            eprintln!(
                "usage: axcenity-editor {} <project folder>",
                cooking::COOK_FLAG
            );
            std::process::exit(2);
        };
        let cooked = cooking::cook_from_command_line(&PathBuf::from(folder));
        std::process::exit(if cooked { 0 } else { 1 });
    }
    if first.as_deref() == Some(app::mcp::FLAG.as_ref()) {
        // An MCP server for AI clients, without a window (`app/mcp.rs`).
        // It builds the whole editor state, which a debug build keeps on
        // the stack for a while: more than the 1 MB Windows gives the main
        // thread. So it runs on a thread of its own with room to spare.
        let args: Vec<std::ffi::OsString> = args.collect();
        let served = std::thread::Builder::new()
            .name("mcp main".into())
            .stack_size(app::mcp::STACK_SIZE)
            .spawn(move || app::mcp::run_from_command_line(args.into_iter()))
            .map(|thread| thread.join().unwrap_or(false))
            .unwrap_or_else(|error| {
                eprintln!("axcenity-editor --mcp: could not start: {error}");
                false
            });
        std::process::exit(if served { 0 } else { 1 });
    }
    if first.as_deref() == Some(movie::synthetic::FLAG.as_ref()) {
        // A seeded batch of rendered samples with ground truth, without a
        // window (`movie/synthetic.rs`).
        let made = movie::synthetic::run_from_command_line(args);
        std::process::exit(if made { 0 } else { 1 });
    }
    if first.as_deref() == Some(movie::cli::FLAG.as_ref()) {
        // A sequence rendered as a movie, without a window (`movie/cli.rs`).
        let rendered = movie::cli::run_from_command_line(args);
        std::process::exit(if rendered { 0 } else { 1 });
    }
    if first.as_deref() == Some(app::GROW_TREES_FLAG.as_ref()) {
        // Trees grown from their recipes, without a window (`app/trees.rs`).
        let grown = app::grow_trees_from_command_line(args);
        std::process::exit(if grown { 0 } else { 1 });
    }
    if first.as_deref() == Some(app::PUT_BACK_FLAG.as_ref()) {
        // Texture maps an earlier Organize moved, put back without a window
        // (`app/organize.rs`).
        let done = app::put_back_from_command_line(args);
        std::process::exit(if done { 0 } else { 1 });
    }
    if first.as_deref() == Some(new_project::FLAG.as_ref()) {
        // A project made as New Project makes one, without a window.
        let made = new_project::run_from_command_line(args);
        std::process::exit(if made { 0 } else { 1 });
    }
    if first.as_deref() == Some(build_game::BUILD_FLAG.as_ref()) {
        let built = build_game::build_from_command_line(args);
        std::process::exit(if built { 0 } else { 1 });
    }
    // `--collab-host` or `--collab-join <link>` after the project folder
    // (the old `--team-*` flags too): a Collaborate session to start once it
    // opens (`app/team.rs`). Without a folder, `--collab-join <link>` joins
    // from the start screen, and a bare invite link (as the OS passes one)
    // is offered there, to join with a click.
    let mut rest: Vec<String> = Vec::new();
    let mut offered: Option<String> = None;
    // `--character-studio`: open straight into Character Studio.
    let character_studio = first.as_deref() == Some(character_workspace::FLAG.as_ref());
    let (folder, handoff) = match first {
        Some(flag) if flag == character_workspace::FLAG => (None, None),
        Some(flag) if flag == relaunch::RESUME_FLAG => (None, args.next().map(PathBuf::from)),
        Some(flag) if flag == app::team::JOIN_FLAG || flag == app::team::OLD_JOIN_FLAG => {
            rest.push(app::team::JOIN_FLAG.to_owned());
            (None, None)
        }
        // A bare link is how the system hands over one that was clicked:
        // the start screen offers to join, and waits for the user (C4).
        Some(link) if axcenity_collab::access::is_link(&link.to_string_lossy()) => {
            offered = Some(link.to_string_lossy().into_owned());
            (None, None)
        }
        other => (other.map(PathBuf::from), None),
    };
    rest.extend(args.map(|a| a.to_string_lossy().into_owned()));
    let team_start = match app::team::TeamStart::from_args(&rest) {
        Ok(start) => start,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    if team_start == Some(app::team::TeamStart::Host) && folder.is_none() {
        eprintln!(
            "usage: axcenity-editor <project folder> {} | [<project folder>] {} <invite link>",
            app::team::HOST_FLAG,
            app::team::JOIN_FLAG
        );
        std::process::exit(2);
    }

    // eframe names its settings folder after the app ID when there is
    // one; keep the settings where they have always been, under APP_ID.
    let settings_file = eframe::storage_dir(APP_ID).map(|folder| folder.join("app.ron"));
    let options = eframe::NativeOptions {
        // The viewport draws with wgpu, so egui must too (they share the GPU device).
        renderer: eframe::Renderer::Wgpu,
        // The editor draws its own title bar (`window_frame.rs`). The title
        // still names the window in the taskbar and window switcher.
        viewport: window_frame::viewport(
            egui::ViewportBuilder::default()
                .with_title("Axcenity Editor")
                // On Linux this is the Wayland app ID and the X11 WM_CLASS. It
                // must match `axcenity-editor.desktop` (and its StartupWMClass)
                // so the desktop pairs the window with its launcher: the dock
                // shows the right icon and the "loading" cursor it shows after
                // a launch ends as soon as the window appears, instead of
                // spinning until the desktop gives up.
                .with_app_id(DESKTOP_ID)
                .with_inner_size(window_size())
                .with_min_inner_size([800.0, 500.0])
                .with_icon(window_icon()),
        ),
        // Always open at the size above, in the middle of the screen. A
        // remembered size can outgrow a monitor (or span two) and stick.
        persist_window: false,
        persistence_path: settings_file.clone(),
        centered: true,
        wgpu_options: wgpu_options(),
        ..Default::default()
    };
    eframe::run_native(
        APP_ID,
        options,
        // `move` hands `folder` over to the closure, which eframe calls once
        // the window exists to create the app.
        Box::new(move |creation_context| {
            let ctx = &creation_context.egui_ctx;
            if let Some(state) = &creation_context.wgpu_render_state {
                axcenity_render::adapters::watch_device(&state.device, "editor");
            }
            theme::install(ctx);
            let mut app = EditorApp::new(None);
            app.set_window_icon(window_icon());
            if let Some(file) = &settings_file {
                app.check_settings_file(file, creation_context.storage);
            }
            app.load_settings(ctx, creation_context.storage);
            app.set_global_assets(global_assets::default_folder());
            app.set_asset_libraries(asset_libraries::default_root());
            app.set_starter_furniture(asset_libraries::starter_furniture());
            app.set_voices(voices::default_layout());
            app.set_characters_folder(character_workspace::default_folder());
            app.set_templates_folder(EditorApp::default_templates_folder());
            app.set_road_kinds_folder(EditorApp::default_road_kinds_folder());
            app.set_plugin_data(plugins::default_folder());
            app.cook_textures_in_background();
            // Read in the background, so the window shows at once.
            if let Some(handoff) = &handoff {
                app.resume(ctx, handoff);
            } else if let Some(folder) = &folder {
                if let Some(start) = team_start.clone() {
                    app.start_team_after_open(start);
                }
                app.begin_open(ctx, folder);
            } else if let Some(app::team::TeamStart::Join(invite)) = &team_start {
                app.join_from_start(invite, None);
            } else if let Some(link) = offered {
                app.offer_join(link);
            } else if character_studio {
                app.open_character_studio();
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_logo_decodes_into_a_window_icon() {
        let icon = super::window_icon();
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        // The tile's rounded corners are see-through; its middle is solid.
        assert_eq!(icon.rgba[3], 0);
        let middle = (128 * 256 + 128) * 4;
        assert_eq!(icon.rgba[middle + 3], 255);
    }
}
