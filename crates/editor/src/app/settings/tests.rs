use super::*;
use axcenity_project::branding::Picture;

#[test]
fn every_settings_page_draws_and_changes_apply_to_the_look() {
    let ctx = theme::test_context();
    let mut app = EditorApp::new(None);
    app.settings.open = true;
    let snapshots = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from);
    for &page in SettingsPage::ALL {
        app.settings.page = page;
        let mut draw = |ui: &mut egui::Ui| {
            let ctx = &ui.ctx().clone();
            egui::CentralPanel::default().show(ui, |_| {});
            app.settings_window(ctx);
        };
        match &snapshots {
            Some(folder)
                if matches!(
                    page,
                    SettingsPage::Appearance
                        | SettingsPage::Typography
                        | SettingsPage::Graphics
                        | SettingsPage::Shortcuts
                        | SettingsPage::Updates
                        | SettingsPage::Ai
                ) =>
            {
                crate::snapshot::snapshot(
                    &folder.join(format!("settings-{}.png", page.label().to_lowercase())),
                    egui::vec2(900.0, 640.0),
                    vec![Vec::new(); 3],
                    &mut draw,
                )
            }
            _ => {
                let _ = crate::theme::run(&ctx, Default::default(), |ui| draw(ui));
            }
        }
    }
    assert!(app.settings.open);

    let light = Appearance {
        theme: ThemeChoice::Light,
        accent: Accent::Orange,
        ..Appearance::default()
    };
    let _ = crate::theme::run(&ctx, Default::default(), |ui| {
        let ctx = &ui.ctx().clone();
        app.set_appearance(ctx, light.clone())
    });
    assert_eq!(app.appearance, light);
    assert!(!ctx.global_style().visuals.dark_mode);
    assert_eq!(
        theme::palette(&ctx).accent,
        Palette::new(false, Accent::Orange).accent
    );
}

/// eframe's saved settings, in memory.
#[derive(Default)]
struct MemoryStorage(std::collections::HashMap<String, String>);

impl eframe::Storage for MemoryStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

/// Layouts saved by name (design system V17) are there after a restart.
#[test]
fn saved_layouts_survive_a_restart() {
    let ctx = theme::test_context();
    let mut app = EditorApp::new(None);
    app.layout.use_preset(crate::layout::Preset::Modeling);
    app.save_layout("Props").unwrap();
    let mut storage = MemoryStorage::default();
    eframe::App::save(&mut app, &mut storage);

    let mut restarted = EditorApp::new(None);
    assert!(restarted.saved_layouts.0.is_empty());
    restarted.load_settings(&ctx, Some(&storage));
    assert_eq!(restarted.saved_layouts, app.saved_layouts);
    restarted.use_saved_layout("Props");
    assert!(restarted.layout.is_open(Pane::ModelStudio));
}

/// The movement guide is on until it's turned off, and stays off after
/// a restart; the other viewport guides keep their own choices.
#[test]
fn the_movement_guide_choice_survives_a_restart() {
    let ctx = theme::test_context();
    let mut app = EditorApp::new(None);
    assert!(app.move_guide, "on by default");
    app.move_guide = false;
    let mut storage = MemoryStorage::default();
    eframe::App::save(&mut app, &mut storage);

    let mut restarted = EditorApp::new(None);
    restarted.load_settings(&ctx, Some(&storage));
    assert!(!restarted.move_guide);
    assert!(restarted.grid && restarted.view_cube);

    restarted.move_guide = true;
    eframe::App::save(&mut restarted, &mut storage);
    let mut again = EditorApp::new(None);
    again.load_settings(&ctx, Some(&storage));
    assert!(again.move_guide);
}

#[test]
fn graphics_settings_survive_a_restart() {
    let ctx = theme::test_context();
    let mut app = EditorApp::new(None);
    app.graphics = GraphicsSettings {
        quality: Quality::Medium,
        automatic: false,
        shadow_quality: Some(ShadowQuality::Off),
        shadow_distance: Some(60.0),
        post_processing: None,
        render_scale: Some(0.5),
        dynamic_resolution: Some(axcenity_render::DynamicResolution {
            target_fps: 75.0,
            ..Default::default()
        }),
        upscaler: Some(axcenity_render::Upscaler::Temporal),
        upscale_sharpness: Some(0.5),
        texture_quality: Some(TextureQuality::Half),
        texture_budget: Some(128),
        anti_aliasing: Some(AntiAliasing::Taa),
        ambient_occlusion: Some(AmbientOcclusion::Low),
        reflection_quality: Some(ReflectionQuality::Medium),
        contact_shadows: Some(false),
        shadow_lod: Some(false),
        screen_space_reflections: Some(false),
        camera_reflection_probe: Some(true),
        wet_reflections: Some(false),
        realtime_gi: Some(true),
        screen_space_gi: Some(false),
        volumetric_fog: Some(true),
        cloud_quality: Some(CloudQuality::Ultra),
        grass_detail: Some(axcenity_render::GrassDetail::Ultra),
        depth_of_field: Some(DepthOfFieldQuality::Off),
        vignette: Some(false),
        film_grain: Some(true),
        chromatic_aberration: None,
        sharpen: Some(false),
        sun_rays: Some(true),
        lens_flare: Some(false),
        motion_blur: Some(MotionBlurQuality::Low),
        ray_tracing_distance: Some(300.0),
        ray_traced_shadows: Some(RayTracedShadows::Medium),
        ray_traced_shadow_resolution: Some(axcenity_render::RayShadowResolution::Half),
        ray_traced_ambient_occlusion: Some(axcenity_render::RayTracedAmbientOcclusion::Low),
        ray_traced_global_illumination: Some(axcenity_render::RayTracedGlobalIllumination::High),
        software_gi_full_quality: Some(true),
        ray_traced_reflections: Some(axcenity_render::RayTracedReflections::Medium),
        ray_tracing: Some(true),
        headset: false,
        pixels_per_point: None,
    };
    let mut storage = MemoryStorage::default();
    eframe::App::save(&mut app, &mut storage);

    let mut restarted = EditorApp::new(None);
    assert_eq!(restarted.graphics, GraphicsSettings::default());
    restarted.load_settings(&ctx, Some(&storage));
    assert_eq!(restarted.graphics, app.graphics);
}

#[test]
fn changing_the_graphics_setting_changes_the_viewport_at_once() {
    let mut app = EditorApp::new(Some(&super::super::tests::example("graphics")));
    let mut frame = 0;
    let mut seen = Vec::new();
    crate::snapshot::snapshot_rendered(
        &std::env::temp_dir().join(format!("axcenity-graphics-{}.png", std::process::id())),
        egui::vec2(320.0, 200.0),
        vec![Vec::new(); 3],
        |ui, render_state| {
            match frame {
                1 => app.graphics.shadow_quality = Some(ShadowQuality::Off),
                2 => app.graphics.anti_aliasing = Some(AntiAliasing::Fxaa),
                _ => {}
            }
            frame += 1;
            egui::CentralPanel::default().show(ui, |ui| {
                app.scene_pane(ui, Some(render_state));
            });
            seen.push(
                app.viewport
                    .graphics()
                    .map(|used| (used.shadow_quality, used.anti_aliasing)),
            );
        },
    );
    if seen.is_empty() {
        return; // No GPU.
    }
    let (high, off) = (ShadowQuality::High, ShadowQuality::Off);
    assert_eq!(
        seen,
        [
            Some((high, AntiAliasing::Taa)),
            Some((off, AntiAliasing::Taa)),
            Some((off, AntiAliasing::Fxaa))
        ]
    );
}

/// Lighting's Exposure and ToneMapping, set as the Properties panel sets
/// them, change what the viewport draws.
#[test]
fn exposure_and_tone_mapping_set_in_properties_change_the_viewport() {
    use axcenity_core::{ToneMapping, Value};
    let mut app = EditorApp::new(Some(&super::super::tests::example("graphics")));
    let lighting = app.world.lighting();
    let mut frame = 0;
    let mut drawn = Vec::new();
    crate::snapshot::snapshot_rendered(
        &std::env::temp_dir().join(format!("axcenity-look-{}.png", std::process::id())),
        egui::vec2(320.0, 200.0),
        vec![Vec::new(); 3],
        |ui, render_state| {
            match frame {
                1 => app.apply(lighting, Edit::Property("Exposure", Value::Number(2.0))),
                2 => app.apply(
                    lighting,
                    Edit::Property("ToneMapping", Value::ToneMapping(ToneMapping::Filmic)),
                ),
                _ => {}
            }
            frame += 1;
            egui::CentralPanel::default().show(ui, |ui| {
                app.scene_pane(ui, Some(render_state));
            });
            drawn.extend(app.viewport.pixels());
        },
    );
    if drawn.is_empty() {
        return; // No GPU.
    }
    let [before, brighter, filmic] = &drawn[..] else {
        panic!("drew {} frames, not 3", drawn.len());
    };
    let changed = |a: &[u8], b: &[u8]| {
        a.chunks(4)
            .zip(b.chunks(4))
            .filter(|(a, b)| a[..3] != b[..3])
            .count()
    };
    let pixels = before.len() / 4;
    let exposed = changed(before, brighter);
    assert!(
        exposed > pixels / 4,
        "exposure changed {exposed} of {pixels}"
    );
    let curved = changed(brighter, filmic);
    assert!(
        curved > pixels / 4,
        "tone mapping changed {curved} of {pixels}"
    );
}

/// graphics' LocalScript steps the quality on G. In Play that
/// changes the viewport, starting from the editor's own settings (with the
/// Play menu's "Game's graphics settings" off), and Stop puts them back
/// without saving the script's choice.
#[test]
fn a_local_scripts_graphics_change_lasts_until_stop() {
    use axcenity_script::KeyEvent;
    let mut app = EditorApp::new(Some(&super::super::tests::example("graphics")));
    app.play_game_graphics = false;
    app.play();
    let press = KeyEvent {
        key: axcenity_core::KeyCode::G,
        pressed: true,
    };
    let mut frame = 0;
    let mut seen = Vec::new();
    crate::snapshot::snapshot_rendered(
        &std::env::temp_dir().join(format!("axcenity-play-graphics-{}.png", std::process::id())),
        egui::vec2(320.0, 200.0),
        vec![Vec::new(); 3],
        |ui, render_state| {
            match frame {
                1 => app.play_frame(1.0 / 60.0, &[press.into()], None, None),
                2 => app.stop(),
                _ => app.play_frame(1.0 / 60.0, &[], None, None),
            }
            frame += 1;
            egui::CentralPanel::default().show(ui, |ui| {
                app.scene_pane(ui, Some(render_state));
            });
            seen.push(app.viewport.graphics().map(|used| used.shadow_quality));
        },
    );
    if seen.is_empty() {
        return; // No GPU.
    }
    // The editor's High, then Ultra (the one after it), then High again.
    assert_eq!(
        seen,
        [
            Some(ShadowQuality::High),
            Some(ShadowQuality::Ultra),
            Some(ShadowQuality::High)
        ]
    );
    assert_eq!(app.graphics, GraphicsSettings::default());
    assert!(
        app.output
            .lines()
            .iter()
            .any(|line| line.text == "Graphics quality: Ultra"),
        "{:?}",
        app.output.lines()
    );
}

/// With the Play menu's "Game's graphics settings" on (the default), Play
/// draws with the settings the built game starts with on this computer:
/// its `graphics.json` in the player's data for the game. Stop goes back
/// to the editor's.
#[test]
fn play_draws_with_the_games_own_graphics_settings() {
    let mut app = EditorApp::new(Some(&super::super::tests::example("part")));
    assert!(app.play_game_graphics);
    let name = app.project.as_ref().unwrap().name.clone();
    let folder = crate::app::session::play_save_folder(&name).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    let game = GraphicsSettings {
        shadow_quality: Some(ShadowQuality::Low),
        ..GraphicsSettings::preset(axcenity_render::Quality::Medium)
    };
    std::fs::write(
        folder.join("graphics.json"),
        serde_json::to_string(&game).unwrap(),
    )
    .unwrap();
    app.play();
    let mut frame = 0;
    let mut seen = Vec::new();
    crate::snapshot::snapshot_rendered(
        &std::env::temp_dir().join(format!(
            "axcenity-play-game-graphics-{}.png",
            std::process::id()
        )),
        egui::vec2(320.0, 200.0),
        vec![Vec::new(); 2],
        |ui, render_state| {
            match frame {
                1 => app.stop(),
                _ => app.play_frame(1.0 / 60.0, &[], None, None),
            }
            frame += 1;
            egui::CentralPanel::default().show(ui, |ui| {
                app.scene_pane(ui, Some(render_state));
            });
            seen.push(app.viewport.graphics().map(|used| used.shadow_quality));
        },
    );
    let _ = std::fs::remove_file(folder.join("graphics.json"));
    if seen.is_empty() {
        return; // No GPU.
    }
    assert_eq!(
        seen,
        [Some(ShadowQuality::Low), Some(ShadowQuality::High)],
        "the game's Low shadows in Play, then the editor's High"
    );
}

#[test]
fn branding_is_kept_in_the_manifest_used_by_branding_paths_and_previewed() {
    let folder = crate::app::tests::copy_of_example("part", "branding-settings");
    let mut app = EditorApp::new(Some(&folder));
    std::fs::create_dir_all(folder.join("assets/branding")).unwrap();
    image::RgbaImage::from_pixel(256, 256, image::Rgba([30, 90, 200, 255]))
        .save(folder.join("assets/branding/icon.png"))
        .unwrap();
    // Square, so the banner is the wrong shape and says so.
    image::RgbaImage::from_pixel(400, 400, image::Rgba([200, 90, 30, 255]))
        .save(folder.join("assets/branding/banner.png"))
        .unwrap();
    let branding = axcenity_project::branding::Branding {
        icon: Some("assets/branding/icon.png".into()),
        banner: Some("assets/branding/banner.png".into()),
    };
    app.set_branding(branding.clone());
    assert_eq!(
        axcenity_project::read_manifest(&folder).unwrap().branding,
        branding
    );
    assert_eq!(
        &*app.assets.resolve("branding://icon"),
        "assets/branding/icon.png"
    );
    assert!(app.assets.texture_blocking("branding://icon").is_some());

    app.settings.open = true;
    app.settings.page = SettingsPage::Project;
    let ctx = theme::test_context();
    let mut draw = |ui: &mut egui::Ui| {
        let ctx = &ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |_| {});
        app.settings_window(ctx);
    };
    for _ in 0..2 {
        let _ = crate::theme::run(&ctx, Default::default(), |ui| draw(ui));
    }
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &PathBuf::from(folder).join("settings-branding.png"),
            egui::vec2(900.0, 1100.0),
            // Scrolled down to Branding.
            std::iter::once(Vec::new())
                .chain((0..8).map(|_| {
                    vec![
                        egui::Event::PointerMoved(egui::pos2(500.0, 600.0)),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, -400.0),
                            modifiers: Default::default(),
                            phase: egui::TouchPhase::Move,
                        },
                    ]
                }))
                .chain([Vec::new(), Vec::new()])
                .collect(),
            &mut draw,
        );
    }
    let banner = &app.branding_previews;
    assert!(
        banner
            .problem(Picture::Banner)
            .is_some_and(|p| p.contains("400×400"))
    );
    assert_eq!(banner.problem(Picture::Icon), None);
}

#[test]
fn the_ray_tracing_section_says_what_a_restart_will_do() {
    use super::graphics::{needs_restart, ray_tracing_status};
    assert!(ray_tracing_status(false, false, true).contains("can't ray trace"));
    assert!(ray_tracing_status(false, true, false).contains("Turn on Hardware ray tracing"));
    assert!(ray_tracing_status(false, true, true).contains("turns on when the editor restarts"));
    assert!(ray_tracing_status(true, true, false).contains("turns off"));
    assert!(ray_tracing_status(true, true, true).contains("is on"));
    // Restart now shows only when a restart changes what the GPU was opened with.
    assert!(needs_restart(false, true, true));
    assert!(needs_restart(true, true, false));
    assert!(
        !needs_restart(false, false, true),
        "a GPU that can't, can't"
    );
    assert!(!needs_restart(true, true, true));
    assert!(!needs_restart(false, true, false));
}

/// Unticking Hardware ray tracing switches traced GI to probes as well, so
/// it isn't traced in software every frame (Paul, 2026-12-29), and gives the
/// level back for Keep software GI; ticking it again puts that level back.
#[test]
fn turning_hardware_ray_tracing_off_switches_traced_gi_to_probes() {
    use super::graphics::{gi_traced_in_software, set_hardware_ray_tracing};
    use axcenity_render::RayTracedGlobalIllumination as Gi;
    let mut settings = GraphicsSettings {
        ray_tracing: Some(true),
        ray_traced_global_illumination: Some(Gi::High),
        ..GraphicsSettings::preset(Quality::Ultra)
    };
    let before = set_hardware_ray_tracing(&mut settings, false, None);
    assert!(!settings.ray_tracing());
    assert_eq!(settings.ray_traced_global_illumination(), Gi::Off);
    assert_eq!(before, Some(Gi::High), "offered back");
    let compute = Capabilities {
        compute_shaders: true,
        ..Capabilities::default()
    };
    assert!(!gi_traced_in_software(&settings, &compute));
    // Ticked again: GI comes back as it was.
    assert_eq!(set_hardware_ray_tracing(&mut settings, true, before), None);
    assert!(settings.ray_tracing());
    assert_eq!(settings.ray_traced_global_illumination(), Gi::High);
    // GI already on probes: nothing else changes.
    let mut plain = GraphicsSettings {
        ray_tracing: Some(true),
        ..GraphicsSettings::default()
    };
    assert_eq!(set_hardware_ray_tracing(&mut plain, false, None), None);
    assert_eq!(plain.ray_traced_global_illumination(), Gi::Off);
    // Settings saved with hardware off and GI traced (before this) are
    // kept, and said to run in software.
    let saved = GraphicsSettings {
        ray_traced_global_illumination: Some(Gi::Medium),
        ..GraphicsSettings::default()
    };
    assert!(gi_traced_in_software(&saved, &compute));
    let no_compute = Capabilities {
        compute_shaders: false,
        ..Capabilities::default()
    };
    assert!(
        !gi_traced_in_software(&saved, &no_compute),
        "nothing traces it there"
    );
}

#[test]
fn the_texture_memory_row_says_where_its_budget_comes_from() {
    use super::graphics::automatic_texture_budget;
    let high = GraphicsSettings::preset(Quality::High);
    let card = |video_memory| Capabilities {
        video_memory,
        ..Capabilities::default()
    };
    // An RX 9070 XT's 16 GB, as the system reports it.
    let (text, why) = automatic_texture_budget(&high, &card(Some(17_095_983_104)));
    assert_eq!(text, "Automatic (4096 MB)");
    assert!(why.contains("16 GB") && why.contains("1024 MB"), "{why}");
    // A small card keeps the preset's.
    let (text, why) = automatic_texture_budget(&high, &card(Some(2 << 30)));
    assert_eq!(text, "Preset (1024 MB)");
    assert!(why.contains("2 GB"), "{why}");
    let (text, why) = automatic_texture_budget(&high, &card(None));
    assert_eq!(text, "Preset (1024 MB)");
    assert!(why.contains("doesn't say"), "{why}");
}

/// Every piece of text drawn in `shapes`.
fn drawn_texts(shapes: &[egui::epaint::ClippedShape]) -> String {
    fn walk(shape: &egui::Shape, found: &mut String) {
        match shape {
            egui::Shape::Text(text) => {
                found.push_str(text.galley.text());
                found.push('\n');
            }
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, found)),
            _ => {}
        }
    }
    let mut found = String::new();
    for clipped in shapes {
        walk(&clipped.shape, &mut found);
    }
    found
}

#[test]
fn the_graphics_page_says_when_the_world_needs_more_than_the_memory_budgets() {
    use super::graphics::graphics_page;
    const MIB: u64 = 1024 * 1024;
    let ctx = theme::test_context();
    // Desert Homestead on High: 1,579 MiB of textures shrunk into 1,024.
    let drawn = axcenity_render::RenderStats {
        texture_bytes: 1018 * MIB,
        texture_bytes_wanted: 1579 * MIB,
        mesh_bytes: 174 * MIB,
        ..Default::default()
    };
    let page = |capabilities: &Capabilities, drawn: Option<&axcenity_render::RenderStats>| {
        let mut settings = GraphicsSettings::preset(Quality::High);
        // Texture memory is under Advanced, which search opens.
        find_setting(&ctx, "Texture memory");
        // Tall enough that nothing is scrolled out of sight.
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 4000.0),
            )),
            ..Default::default()
        };
        let mut draw = |ui: &mut egui::Ui| {
            graphics_page(ui, &mut settings, capabilities, drawn);
        };
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from)
            && drawn.is_some()
            && capabilities.video_memory.is_none()
        {
            crate::snapshot::snapshot(
                &folder.join("settings-graphics-memory.png"),
                egui::vec2(900.0, 420.0),
                vec![Vec::new(); 3],
                &mut draw,
            );
        }
        drawn_texts(&crate::theme::run(&ctx, input, draw).shapes)
    };
    // A card that doesn't say its memory: the preset's 1,024 MB.
    let unknown = Capabilities::default();
    let text = page(&unknown, Some(&drawn));
    assert!(text.contains("Preset (1024 MB)"), "{text}");
    assert!(
        text.contains("Textures here take 1579 MB at full size")
            && text.contains("Raise Texture memory"),
        "{text}"
    );
    // Nothing drawn yet, nothing to say.
    assert!(!page(&unknown, None).contains("Textures here take"));
    // A 16 GB card: 4,096 MB without being asked, and it all fits.
    let card = Capabilities {
        video_memory: Some(16 << 30),
        ..Capabilities::default()
    };
    let text = page(&card, Some(&drawn));
    assert!(text.contains("Automatic (4096 MB)"), "{text}");
    assert!(text.contains("Textures 4096 MB · meshes 2048 MB"), "{text}");
    assert!(!text.contains("Textures here take"), "{text}");
}

/// Every control on the Graphics page has a cost tag beside it, every
/// searchable Graphics row is one of them, and the page fits a 260-point
/// column with Advanced open.
#[test]
fn every_graphics_row_has_a_cost_tag_and_fits_a_narrow_column() {
    use super::graphics::{DRAWN_COSTS, DRAWN_ROWS, graphics_page};
    let ctx = theme::test_context();
    let mut settings = GraphicsSettings::preset(Quality::High);
    let capabilities = Capabilities::default();
    // A row under Advanced, so the fold is drawn open.
    find_setting(&ctx, "Sun rays");
    let mut width = 0.0;
    let _ = crate::theme::run(&ctx, Default::default(), |ui| {
        ui.set_max_width(260.0);
        ui.vertical(|ui| {
            ui.set_max_width(260.0);
            graphics_page(ui, &mut settings, &capabilities, None);
            width = ui.min_rect().width();
        });
    });
    let drawn = |key: &str| {
        ctx.data(|data| data.get_temp::<Vec<String>>(egui::Id::new(key)))
            .unwrap_or_default()
    };
    let rows = drawn(DRAWN_ROWS);
    assert_eq!(rows, drawn(DRAWN_COSTS), "each row drawn has its cost tag");
    for row in SEARCHABLE
        .iter()
        .filter(|row| row.page == SettingsPage::Graphics)
    {
        if matches!(row.name, "Quality" | "Ray tracing" | "In use") {
            continue;
        }
        assert!(
            rows.iter().any(|drawn| drawn == row.name),
            "`{}` is a row with a cost tag: {rows:?}",
            row.name
        );
    }
    assert!(rows.iter().any(|row| row == "Vignette"), "Advanced is open");
    assert!(width <= 261.0, "the page is {width} points wide");
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) {
        let mut asked = false;
        crate::snapshot::snapshot(
            &folder.join("settings-graphics-narrow.png"),
            egui::vec2(260.0, 2600.0),
            vec![Vec::new(); 3],
            |ui| {
                if !std::mem::replace(&mut asked, true) {
                    find_setting(ui.ctx(), "Sun rays");
                }
                graphics_page(ui, &mut settings, &capabilities, None);
            },
        );
    }
}

#[test]
fn the_in_use_line_lists_each_ray_traced_effect() {
    use super::graphics::ray_tracing_in_use;
    use axcenity_render::{EffectiveGraphics, RayTracedAmbientOcclusion};
    let mut effective = EffectiveGraphics::default();
    assert!(ray_tracing_in_use(&effective).contains("off"));
    effective.ray_traced_global_illumination = axcenity_render::RayTracedGlobalIllumination::Low;
    effective.ray_traced_gi_in_software = true;
    let line = ray_tracing_in_use(&effective);
    assert!(
        line.contains("off") && line.contains("GI Low traced in software"),
        "{line}"
    );
    effective.ray_traced_global_illumination = axcenity_render::RayTracedGlobalIllumination::Off;
    effective.ray_traced_gi_in_software = false;
    effective.ray_queries = true;
    effective.ray_tracing_distance = 400.0;
    assert!(ray_tracing_in_use(&effective).contains("no ray traced effects"));
    effective.ray_traced_shadows = RayTracedShadows::Low;
    effective.ray_traced_ambient_occlusion = RayTracedAmbientOcclusion::High;
    let line = ray_tracing_in_use(&effective);
    assert!(line.contains("shadows Low"), "{line}");
    assert!(line.contains("ambient occlusion High (4 rays"), "{line}");
    effective.ray_traced_reflections = axcenity_render::RayTracedReflections::Low;
    let line = ray_tracing_in_use(&effective);
    assert!(
        line.contains("reflections Low (smoother than 0.15 roughness, half size)"),
        "{line}"
    );
}

/// Layout & ribbon has no checkbox per panel (those are the ribbon's Panels
/// menu and View › Panels): its one checkbox is the start screen's. It
/// lists the custom ribbon tabs, and Edit opens one in the tab editor.
#[test]
fn the_layout_page_lists_ribbon_tabs_and_has_no_panel_checkboxes() {
    use crate::ribbon_tabs::RibbonGroup;
    use egui::accesskit::Role;
    let ctx = theme::test_context();
    ctx.enable_accesskit();
    let mut app = EditorApp::new(None);
    app.ribbon_tabs.add_custom(
        "Building",
        "HAMMER",
        &[RibbonGroup::Parts, RibbonGroup::Tools],
    );
    app.settings.open = true;
    app.settings.page = SettingsPage::Layout;
    let mut clock = 0.0;
    let mut frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        clock += 0.05;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 640.0),
            )),
            time: Some(clock),
            events,
            ..Default::default()
        };
        crate::theme::run(&ctx, input, |ui| {
            let ctx = &ui.ctx().clone();
            egui::CentralPanel::default().show(ui, |_| {});
            app.settings_window(ctx);
        })
    };
    frame(&mut app, Vec::new());
    let output = frame(&mut app, Vec::new());
    let nodes = &output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("AccessKit is on")
        .nodes;
    let labelled = |role: Role| -> Vec<(String, egui::Pos2)> {
        nodes
            .iter()
            .filter(|(_, node)| node.role() == role)
            .filter_map(|(_, node)| {
                let bounds = node.bounds()?;
                let middle = egui::pos2(
                    ((bounds.x0 + bounds.x1) * 0.5) as f32,
                    ((bounds.y0 + bounds.y1) * 0.5) as f32,
                );
                Some((node.label()?.to_owned(), middle))
            })
            .collect()
    };
    let checkboxes: Vec<String> = labelled(Role::CheckBox)
        .into_iter()
        .map(|(label, _)| label)
        .collect();
    // The status bar's switches (V22 and what to do next) are the page's
    // own, not a panel's.
    assert_eq!(
        checkboxes,
        [
            "Show the status bar",
            "Say what to do next",
            "Fold the sidebar to its icons"
        ]
    );
    let edit = labelled(Role::Button)
        .into_iter()
        .find(|(label, _)| label == "Edit its name, icon and groups")
        .expect("each custom tab has Edit")
        .1;
    for events in [
        vec![egui::Event::PointerMoved(edit)],
        vec![super::super::ui_designer_tests::press(edit, true)],
        vec![super::super::ui_designer_tests::press(edit, false)],
    ] {
        frame(&mut app, events);
    }
    assert!(app.ribbon_tabs.is_editing(), "Edit opens the tab editor");
}

/// With `AXCENITY_SNAPSHOTS` set: Layout & ribbon in both themes.
#[test]
fn the_layout_page_draws_in_both_themes() {
    use crate::ribbon_tabs::RibbonGroup;
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) else {
        return;
    };
    for (name, appearance) in [
        ("settings-layout-dark", Appearance::default()),
        (
            "settings-layout-light",
            Appearance {
                theme: ThemeChoice::Light,
                ..Appearance::default()
            },
        ),
    ] {
        let mut app = EditorApp::new(None);
        app.ribbon_tabs.add_custom(
            "Building",
            "HAMMER",
            &[
                RibbonGroup::Parts,
                RibbonGroup::Tools,
                RibbonGroup::Snapping,
            ],
        );
        app.ribbon_tabs
            .add_custom("Lights", "LIGHTBULB", &[RibbonGroup::Lights]);
        app.settings.open = true;
        app.settings.page = SettingsPage::Layout;
        crate::snapshot::snapshot(
            &folder.join(format!("{name}.png")),
            egui::vec2(900.0, 640.0),
            vec![Vec::new(); 3],
            |ui| {
                let ctx = &ui.ctx().clone();
                theme::apply(ctx, &appearance);
                egui::CentralPanel::default().show(ui, |_| {});
                app.settings_window(ctx);
            },
        );
    }
}

/// No Settings page may stretch the window past its top bar: a hint that
/// doesn't wrap (the Shortcuts grid once, the assistant's Context hint)
/// pushes the body wider than the title and its ×. Every page is drawn in
/// every language, since translations run longer than English, and with
/// the assistant's model form open.
///
/// It switches the interface language on its own thread only
/// (`axcenity_locale::on_this_thread`): the language is one setting for the
/// whole program, and under `cargo test`, which runs tests side by side in
/// one process, other tests saw this one's Chinese or German (the state
/// machine tests missed the words they look for, the texture memory row
/// read "自动（4096 MB）").
#[test]
fn settings_window_fits_its_top_bar_on_every_page_in_every_language() {
    axcenity_locale::on_this_thread(settings_window_fits_in_every_language);
}

fn settings_window_fits_in_every_language() {
    let ctx = theme::test_context();
    let mut app = EditorApp::new(None);
    app.settings.open = true;
    let mut overflows = Vec::new();
    for language in axcenity_locale::LANGUAGES.iter() {
        // Through the setting, so Chinese and Japanese get their own fonts.
        app.appearance = Appearance {
            language: language.code.to_owned(),
            ..Appearance::default()
        };
        theme::apply(&ctx, &app.appearance);
        for &page in SettingsPage::ALL {
            app.settings.page = page;
            if page == SettingsPage::Assistant {
                app.assistant.settings.form = Some(super::super::assistant_settings::Form {
                    connection: axcenity_assistant::Connection::new(
                        axcenity_assistant::Preset::Anthropic,
                        "test",
                    ),
                    editing: None,
                    key: String::new(),
                });
            }
            // Forget the window's size so each page starts from the fixed one.
            ctx.memory_mut(|memory| memory.reset_areas());
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280.0, 800.0),
                    )),
                    ..Default::default()
                };
                crate::theme::run(&ctx, input, |ui| {
                    let ctx = &ui.ctx().clone();
                    egui::CentralPanel::default().show(ui, |_| {});
                    app.settings_window(ctx);
                });
            }
            let area = ctx
                .memory(|memory| memory.area_rect(egui::Id::new("settings window")))
                .expect("the Settings window has an area");
            // The window is exactly WINDOW_SIZE wide unless a page pushes it.
            let most = WINDOW_SIZE.x + 1.0;
            if area.width() > most {
                overflows.push(format!(
                    "{} {page:?}: {:.0} pt wide, more than {most:.0}",
                    language.code,
                    area.width()
                ));
            }
        }
    }
    theme::apply(&ctx, &Appearance::default());
    assert!(
        overflows.is_empty(),
        "pages wider than the window's top bar:\n{}",
        overflows.join("\n")
    );
}

/// Brand kit supports importing external images into `assets/branding/` and
/// handling drag-and-drop onto the branding section.
#[test]
fn branding_imports_external_files_and_handles_drops() {
    let folder = crate::app::tests::copy_of_example("part", "branding-drop");
    let external =
        std::env::temp_dir().join(format!("axcenity-brand-drop-{}.png", std::process::id()));
    image::RgbaImage::from_pixel(256, 256, image::Rgba([40, 140, 220, 255]))
        .save(&external)
        .unwrap();
    let rel = super::super::branding::import_branding_file(&folder, &external).unwrap();
    assert_eq!(
        rel,
        format!(
            "assets/branding/{}",
            external.file_name().unwrap().to_string_lossy()
        )
    );
    assert!(folder.join(&rel).exists());

    // Dropping an image over the Icon drop zone in Settings > This project assigns it.
    let mut app = EditorApp::new(Some(&folder));
    app.settings.open = true;
    app.settings.page = SettingsPage::Project;
    let ctx = theme::test_context();
    for _ in 0..2 {
        let _ = crate::theme::run(&ctx, Default::default(), |ui| {
            let ctx = &ui.ctx().clone();
            egui::CentralPanel::default().show(ui, |_| {});
            app.settings_window(ctx);
        });
    }
    let drop_pos = app
        .branding_previews
        .icon_drop_rect
        .expect("icon drop rect recorded")
        .center();
    let handled = {
        let mut got = false;
        let input = egui::RawInput {
            events: vec![egui::Event::PointerMoved(drop_pos)],
            ..Default::default()
        };
        let _ = crate::theme::run(&ctx, input, |ui| {
            got = app.try_drop_branding(ui.ctx(), std::slice::from_ref(&external));
        });
        got
    };
    assert!(handled, "branding drop zone accepted dropped icon");
    assert_eq!(
        app.project.as_ref().unwrap().branding.icon.as_deref(),
        Some(rel.as_str())
    );
    std::fs::remove_file(&external).ok();
}

/// Every AI client guide generates a valid snippet with the project path.
#[test]
fn ai_connections_guides_cover_all_clients() {
    use super::super::mcp::check::AiClientGuide;
    let folder = PathBuf::from("/tmp/example-game");
    for client in AiClientGuide::ALL {
        let snippet = client.snippet(&folder, axcenity_mcp::Profile::Standard);
        assert!(
            snippet.contains("/tmp/example-game"),
            "{client:?} missing project path: {snippet}"
        );
        assert!(!client.steps().is_empty(), "{client:?} needs steps");
    }
    let antigravity = AiClientGuide::Antigravity.snippet(&folder, axcenity_mcp::Profile::Standard);
    assert!(antigravity.contains("\"mcpServers\""));
    let codex = AiClientGuide::Codex.snippet(&folder, axcenity_mcp::Profile::Standard);
    assert!(codex.contains("codex mcp add") && codex.contains("[mcp_servers.axcenity]"));
    let local = AiClientGuide::LocalModels.snippet(&folder, axcenity_mcp::Profile::Lite);
    assert!(local.contains("\"--profile\", \"lite\""));
}

/// Viewport HUD overlays (FPS bar and ray tracing badge) stay behind Settings
/// and theme cards stay inside Settings even at 125% UI scale.
#[test]
fn viewport_overlays_stay_behind_settings_and_theme_cards_stay_inside() {
    let mut app = EditorApp::new(None);
    app.settings.open = true;
    app.settings.page = SettingsPage::Appearance;
    let ctx = theme::test_context();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1024.0, 720.0),
        )),
        ..Default::default()
    };
    let badge = crate::viewport::ray_badge::Badge {
        text: "Ray traced (software)".to_owned(),
        detail: "Software BVH".to_owned(),
        warning: false,
        restart: false,
        compare: Some(false),
    };
    for _ in 0..2 {
        let _ = crate::theme::run(&ctx, input.clone(), |ui| {
            let ctx = ui.ctx().clone();
            egui::CentralPanel::default().show(ui, |ui| {
                let rect = ui.max_rect();
                app.viewport_bar(
                    &ctx,
                    rect,
                    ui.layer_id().order,
                    None,
                    std::time::Duration::ZERO,
                );
                crate::viewport::ray_badge::paint(ui, rect, &badge, rect.bottom() - 10.0);
            });
            app.settings_window(&ctx);
        });
    }
    let settings_layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new("settings window"));
    let bar_layer = egui::LayerId::new(egui::Order::Background, egui::Id::new("viewport bar"));
    let badge_layer =
        egui::LayerId::new(egui::Order::Background, egui::Id::new("ray tracing badge"));
    let (settings_rect, bar_rect, badge_rect) = ctx.memory(|memory| {
        (
            memory.area_rect(settings_layer.id),
            memory.area_rect(bar_layer.id),
            memory.area_rect(badge_layer.id),
        )
    });
    assert!(settings_rect.is_some(), "settings window was drawn");
    assert!(bar_rect.is_some(), "viewport bar was drawn");
    assert!(badge_rect.is_some(), "ray tracing badge was drawn");
    assert!(
        bar_layer.order < settings_layer.order && badge_layer.order < settings_layer.order,
        "viewport overlays must paint below Settings"
    );

    // At 125% UI scale on a compact screen, every theme preview stays within Settings.
    app.appearance.ui_scale = 1.25;
    theme::apply(&ctx, &app.appearance);
    let output = crate::theme::run(&ctx, input, |ui| {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |_| {});
        app.settings_window(&ctx);
    });
    let win_rect = ctx
        .memory(|m| m.area_rect(settings_layer.id))
        .expect("settings rect at 125%");
    for clipped in &output.shapes {
        if let egui::Shape::Text(text) = &clipped.shape {
            let bounds = egui::Rect::from_min_size(text.pos, text.galley.size());
            assert!(
                bounds.max.x <= win_rect.max.x + 2.0,
                "settings text {:?} at {:?} extended past settings window {:?}",
                text.galley.text(),
                bounds,
                win_rect
            );
        }
    }
}

/// A settings file eframe couldn't read (cut short by a crash) is kept as
/// `app.ron.damaged`, and the Console says the settings were reset; a file
/// that was read, or none at all, says nothing (QA-020).
#[test]
fn a_damaged_settings_file_is_kept_and_reported() {
    let folder = std::env::temp_dir().join(format!("axcenity-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("app.ron");
    let warnings = |app: &EditorApp| {
        app.output
            .lines()
            .iter()
            .filter(|line| line.text.contains("settings file"))
            .count()
    };

    // No file yet (a first launch): nothing to say.
    let mut app = EditorApp::new(None);
    app.check_settings_file(&file, Some(&MemoryStorage::default()));
    assert_eq!(warnings(&app), 0);

    // Read whole: its appearance is there.
    std::fs::write(&file, "{\"appearance\": \"{}\"}").unwrap();
    let mut read = MemoryStorage::default();
    eframe::Storage::set_string(&mut read, "appearance", "{}".to_owned());
    app.check_settings_file(&file, Some(&read));
    assert_eq!(warnings(&app), 0);

    // Cut short: eframe gave nothing back.
    std::fs::write(&file, "{\n    \"appearance\": \"{\\\"theme").unwrap();
    app.check_settings_file(&file, Some(&MemoryStorage::default()));
    assert_eq!(warnings(&app), 1);
    let line = &app.output.lines().last().unwrap().text;
    assert!(line.contains("back to their defaults"), "{line}");
    assert!(line.contains("app.ron.damaged"), "{line}");
    assert_eq!(
        std::fs::read_to_string(folder.join("app.ron.damaged")).unwrap(),
        std::fs::read_to_string(&file).unwrap()
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// Settings > Security (Shield Phase 9) draws a project's `shield.json`,
/// fits a 260-point column, and in Play shows what the server's Shield
/// recorded, with the policy's fields disabled.
#[test]
fn the_security_page_shows_the_policy_and_plays_evidence() {
    use axcenity_net::shield;
    let folder = crate::app::tests::copy_of_example("part", "security-settings");
    std::fs::write(
        folder.join(shield::POLICY_FILE),
        r#"{
  "format_version": 1,
  "profile": "Enhanced",
  "enforcement": {
    "steps": [
      { "flags": 2, "action": "warn" },
      { "score": 15, "action": "ban", "days": 1 }
    ]
  },
  "events": {
    "SharedStorage.Shop.Buy": {
      "args": [{ "type": "string", "max_length": 40 }, { "type": "number", "optional": true }],
      "cooldown_seconds": 0.5
    }
  },
  "ledger": { "currencies": { "Gold": { "max_gain_per_minute": 500, "max": 100000 } } }
}
"#,
    )
    .unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let ctx = theme::test_context();
    let page = |app: &mut EditorApp, width: f32, picture: Option<&str>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 4000.0),
            )),
            ..Default::default()
        };
        let mut draw = |ui: &mut egui::Ui| {
            egui::ScrollArea::vertical().show(ui, |ui| app.security_page(ui));
        };
        if let Some(picture) = picture
            && let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from)
        {
            crate::snapshot::snapshot(
                &folder.join(picture),
                // The bundle pictures show the page's end too.
                egui::vec2(
                    width,
                    if picture.contains("bundle") {
                        3200.0
                    } else {
                        1500.0
                    },
                ),
                vec![Vec::new(); 3],
                &mut draw,
            );
        }
        let output = crate::theme::run(&ctx, input, draw);
        // What reaches past the column, as text where it's text.
        let wide: Vec<String> = output
            .shapes
            .iter()
            .filter(|clipped| clipped.shape.visual_bounding_rect().max.x > width + 2.0)
            .map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => text.galley.text().to_owned(),
                other => format!("{:?}", other.visual_bounding_rect()),
            })
            .collect();
        (drawn_texts(&output.shapes), wide)
    };
    let (text, _) = page(&mut app, 640.0, Some("settings-security.png"));
    for words in [
        "Enhanced",
        "warn at 2 flags",
        "ban for 1 day at a risk score of 15",
        "SharedStorage.Shop.Buy",
        "string, number?",
        "Gold",
        "Sign Release builds",
        "Sign Development builds",
        "Open evidence file",
        "enforcement.steps",
    ] {
        assert!(text.contains(words), "{words:?} not drawn:\n{text}");
    }
    let (_, wide) = page(&mut app, 260.0, Some("settings-security-narrow.png"));
    assert!(wide.is_empty(), "fits a 260-point column: {wide:?}");

    // Phase 10: a signed rule bundle checked with its key, and a server's
    // export opened like an evidence file.
    let keys = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    let bundle = folder.join("castle.shield-rules.json");
    let json = r#"{ "format_version": 1, "name": "Castle community rules", "version": 3,
        "rules": { "game.dash": { "flag_every_seconds": 0.5 } },
        "blocked_content": { "2222222222222222222222222222222222222222222222222222222222222222": "a known speed-hack build" } }"#;
    std::fs::write(&bundle, json).unwrap();
    let signature = minisign::sign(
        Some(&keys.pk),
        &keys.sk,
        std::io::Cursor::new(json.as_bytes()),
        None,
        None,
    )
    .unwrap();
    std::fs::write(
        folder.join("castle.shield-rules.json.minisig"),
        signature.to_string(),
    )
    .unwrap();
    let mut bans = shield::BanList::default();
    bans.add(shield::NewBan {
        target: shield::BanTarget::Player {
            user_id: 76_561_001,
            name: "Mallory".to_owned(),
            identity: shield::Identity::Steam,
        },
        reason: "speed hacking".to_owned(),
        decided_by: "enforcement.steps[1]".to_owned(),
        at: shield::Moment {
            game_seconds: 0.0,
            unix_ms: 1_764_700_000_000,
        },
        days: Some(30.0),
        session: "theirs".to_owned(),
        evidence: Vec::new(),
    })
    .unwrap();
    let export = shield::ShieldExport::new(
        shield::ExportAbout {
            engine: "0.3.0".to_owned(),
            source: "Castle (server 0123-4567-89ab-cdef)".to_owned(),
            game: "Castle".to_owned(),
            profile: shield::Profile::Strict,
            revision: 2,
            content: None,
            signature: None,
            written_unix_ms: 1_764_700_000_000,
        },
        Vec::new(),
        bans.all().to_vec(),
        false,
    );
    let export_file = folder.join("castle.shield-export.json");
    std::fs::write(&export_file, export.to_json()).unwrap();
    app.project
        .as_mut()
        .unwrap()
        .security
        .open_for_test(&keys.pk.to_base64(), bundle, export_file);
    let (text, _) = page(&mut app, 640.0, Some("settings-security-bundle.png"));
    for words in [
        "Castle community rules version 3, signed by this key.",
        "makes game.dash flag at most every 0.5 s",
        "refuses 1 known-bad build",
        "A server would take it.",
        "From Castle (server 0123-4567-89ab-cdef)",
        "speed hacking",
    ] {
        assert!(text.contains(words), "{words:?} not drawn:\n{text}");
    }
    let (_, wide) = page(&mut app, 260.0, Some("settings-security-bundle-narrow.png"));
    assert!(wide.is_empty(), "fits a 260-point column: {wide:?}");

    // In Play: the server's evidence, and the policy can't change.
    app.play();
    let play = app.play.as_mut().expect("playing");
    let mallory = shield::PlayerRef {
        connection: 2,
        user_id: 9,
        name: "Mallory".to_owned(),
        identity: shield::Identity::Key,
    };
    play.shield_mut().report(
        shield::Moment {
            game_seconds: 3.0,
            unix_ms: 1_764_600_000_000,
        },
        &mallory,
        shield::Finding::new(
            shield::rule_id("net.movement.speed"),
            shield::Category::Movement,
            shield::Severity::Medium,
            shield::Confidence::Medium,
            "moved its character faster than it can go",
        ),
    );
    let (text, _) = page(&mut app, 640.0, Some("settings-security-play.png"));
    assert!(text.contains("stop Play to change it"), "{text}");
    assert!(text.contains("This Play session: 1 event"), "{text}");
    assert!(
        text.contains("Mallory") && text.contains("net.movement.speed"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_graphics_page_counts_the_settings_set_by_hand_that_a_preset_leaves() {
    // Paul's MacBook: Medium picked over Reflections on Ultra and three
    // ray traced effects on High (2026-12-25).
    let settings = GraphicsSettings {
        reflection_quality: Some(axcenity_render::ReflectionQuality::Ultra),
        ray_traced_shadows: Some(RayTracedShadows::High),
        ray_traced_ambient_occlusion: Some(axcenity_render::RayTracedAmbientOcclusion::High),
        ray_traced_global_illumination: Some(axcenity_render::RayTracedGlobalIllumination::High),
        ray_tracing: Some(true),
        pixels_per_point: Some(2.0),
        ..GraphicsSettings::preset(Quality::Medium)
    };
    let mut hand_set = graphics::hand_set(&settings);
    hand_set.sort();
    assert_eq!(
        hand_set,
        [
            "ray_traced_ambient_occlusion",
            "ray_traced_global_illumination",
            "ray_traced_shadows",
            "reflection_quality"
        ]
    );
    // A preset on its own, chosen or automatic, has none.
    assert!(graphics::hand_set(&GraphicsSettings::preset(Quality::Low)).is_empty());
    let automatic = GraphicsSettings::automatic(&axcenity_render::Capabilities::default());
    assert!(graphics::hand_set(&automatic).is_empty());
}

/// Paul 2026-12-25 ("for each setting ... a reset option"): a changed
/// section of a Settings page has ↺ after its heading, and a click puts
/// it back to how a new install starts.
#[test]
fn a_changed_settings_section_resets_to_how_it_starts() {
    let mut app = EditorApp::new(None);
    assert_eq!(
        app.guides(),
        GUIDES_START,
        "the Guides start as a new app's"
    );
    let ctx = theme::test_context();
    app.settings.open = true;
    app.settings.page = SettingsPage::Accessibility;
    app.appearance.increase_contrast = true;
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 640.0),
            )),
            events,
            ..Default::default()
        };
        let output = crate::theme::run(&ctx, input, |ui| {
            let ctx = &ui.ctx().clone();
            egui::CentralPanel::default().show(ui, |_| {});
            app.settings_window(ctx);
        });
        fn walk(shape: &egui::Shape, found: &mut Vec<egui::Rect>) {
            match shape {
                egui::Shape::Text(text) if text.galley.text() == icons::ARROW_COUNTER_CLOCKWISE => {
                    found.push(text.galley.rect.translate(text.pos.to_vec2()));
                }
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, found)),
                _ => {}
            }
        }
        let mut found = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut found);
        }
        found
    };
    frame(&mut app, Vec::new());
    let resets = frame(&mut app, Vec::new());
    assert_eq!(resets.len(), 1, "only Contrast changed");
    let at = resets[0].center();
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(&mut app, vec![egui::Event::PointerMoved(at), press(true)]);
    frame(&mut app, vec![press(false)]);
    assert!(!app.appearance.increase_contrast);
    assert!(frame(&mut app, Vec::new()).is_empty());
}
