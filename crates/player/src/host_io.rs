//! What the frame schedule asks of the player as host ([`HostIo`]): its
//! window, renderer, audio, camera and network, step by step.

use super::*;

impl HostIo for App {
    fn sim(&mut self) -> &mut Sim {
        &mut self.sim
    }

    fn following(&self) -> bool {
        self.following
    }

    /// What scripts asked of NetworkService last frame, then who joined or
    /// left (Phase 63).
    fn net_receive(&mut self, seconds: f64) -> ops::ControlFlow<()> {
        self.network
            .receive(&mut self.sim.world, &mut self.sim.scripts, seconds);
        // Server-moved characters (MP6a): the host takes players' moves,
        // a joined device checks its prediction.
        self.network.step_characters(
            &mut self.sim.world,
            &self.sim.assets,
            &mut self.sim.characters,
        );
        print_network_log(&mut self.network);
        print_output(&mut self.sim.scripts);
        // `Player:Kick` on this device's player ends the game.
        if let Some(reason) = self.network.take_kicked() {
            logs::line(
                LogLevel::Warning,
                None,
                &format!("You were kicked from the game: {reason}"),
            );
            return ops::ControlFlow::Break(());
        }
        if !axcenity_ui::chat_enabled(&self.sim.world) {
            self.chat_typing = None;
        }
        if self.sim.scripts.is_client_only() && self.followed != self.network.follows() {
            self.followed = self.network.follows();
            self.follow_server();
        }
        ops::ControlFlow::Continue(())
    }

    /// A character controller moves first and owns the camera, by the
    /// input map's actions (with the player's rebinds). In a hosted or
    /// joined game, only this device's player's character takes input, and
    /// other devices move their own (Phase 66).
    fn character_motion(&mut self, seconds: f32) -> MoveInput {
        let mut motion = self.controller_input(seconds);
        let others = self
            .network
            .other_characters(&self.sim.world, &self.sim.scripts);
        self.sim
            .characters
            .set_players(self.sim.scripts.local_player(), others);
        if self.vr.is_some() {
            // In a headset the wearer's head is the camera: their own
            // steps walk the character first; the turn stick turns them
            // and the move stick points a teleport or walks the way they
            // look (`vr/moving.rs`); the mouse turns nothing.
            let turn = self.vr_turn();
            if let Some(vr) = &mut self.vr {
                // A game that moves its player itself turns the sticks'
                // own moving off (`XRService.MovementEnabled`).
                vr.set_movement(self.sim.scripts.xr_movement_enabled());
                vr.walk(
                    &mut motion,
                    turn,
                    &mut self.sim.characters,
                    &mut self.sim.world,
                    &self.sim.assets,
                    seconds,
                );
            }
            motion.look_dx = 0.0;
            motion.look_dy = 0.0;
            motion.zoom = 0.0;
        }
        self.network
            .set_running(motion.run || self.sim.characters.active_run_sliding());
        motion
    }

    fn flush_output(&mut self) {
        print_output(&mut self.sim.scripts);
    }

    fn agent_warning(&mut self, warning: String) {
        logs::line(LogLevel::Warning, None, &format!("warning: {warning}"));
    }

    /// Without a controller the fly camera moves, and LocalScripts see that.
    fn frame_input(&mut self, seconds: f64) -> Vec<InputEvent> {
        let size = (self.frame_size.width, self.frame_size.height);
        self.begin_camera(seconds as f32, size);
        let pointer = self.apply_cursor(size);
        self.input.take_events(pointer)
    }

    /// Parts another device moves are held still here, and physics sleeps
    /// far from the camera and every other player.
    fn prepare_physics(&mut self) {
        let held = self.network.held_parts(&self.sim.world, &self.sim.scripts);
        self.sim.physics.set_held(held);
        // Players' characters riding parts physics moves (AP2a).
        let riders = self.network.riders(&self.sim.world);
        self.sim.physics.add_riders(riders);
        self.set_far_physics_sleep();
    }

    fn owns_physics(&self) -> bool {
        self.network.simulates_physics()
    }

    fn audio(&mut self) {
        let view = self.heard_view();
        let heard = listener_of_view(view);
        // Doorways and windows sound comes through, with doors' live swing.
        let scripts = &self.sim.scripts;
        self.sim
            .occlusion
            .refresh_portals(&self.sim.world, &self.sim.assets, |door| {
                scripts.door_openness(door)
            });
        let walls = self
            .sim
            .occlusion
            .step(&self.sim.world, &self.sim.assets, view.position);
        self.audio.set_walls(walls);
        self.audio.set_heard_from(self.sim.occlusion.heard_from());
        // Floor plan rooms ring as they're built, doors as they stand.
        self.sim.acoustics.refresh_rooms(
            &self.sim.world,
            &self.sim.assets,
            self.sim.occlusion.portals(),
        );
        let around = self
            .sim
            .acoustics
            .step(&self.sim.world, &self.sim.assets, view.position);
        self.audio
            .set_auto_reverb(around.room.map(|room| (room.reverb, room.blend)));
        self.audio.set_sound_reverbs(
            &self
                .sim
                .acoustics
                .sound_rooms(&self.sim.world, view.position),
        );
        self.audio
            .set_outside(around.outside.share, around.outside.way);
        // Rain, snow, wind and thunder (`sim::weather_sounds`).
        let weather =
            self.sim
                .weather_sounds
                .step(&self.sim.world, &self.sim.assets, view.position);
        self.audio.set_weather(
            axcenity_audio::WeatherLayers {
                rain: weather.rain,
                snow: weather.snow,
                wind: weather.wind,
                surfaces: weather.surfaces,
            },
            weather
                .thunder
                .iter()
                .map(|thunder| axcenity_audio::Strike {
                    delay: thunder.delay,
                    strength: thunder.strength,
                    near: thunder.near,
                    way: thunder.way,
                }),
        );
        // Footsteps (`sim::footsteps`), then buttons' sounds.
        let mut extra = self.sim.footsteps.take_actions();
        extra.append(&mut self.ui_sounds);
        let listener = heard.position();
        apply_audio(
            &mut self.sim.scripts,
            &mut self.sim.world,
            &self.sim.assets,
            &mut self.audio,
            heard,
            extra,
            (self.sim.occlusion.portals(), self.sim.acoustics.rooms()),
        );
        // The words of what's heard, shown over the game.
        axcenity_sim::hear_captions(
            &mut self.captions,
            &self.sim.world,
            &self.sim.assets,
            listener,
        );
    }

    /// Big emitters move on the GPU, where it runs compute shaders.
    fn particles(&mut self, seconds: f64) {
        self.particles.set_gpu(
            self.renderer
                .as_ref()
                .is_some_and(|renderer| renderer.capabilities().compute_shaders),
        );
        for (emitter, count) in self.sim.scripts.take_particle_emits() {
            self.particles.emit(&self.sim.world, emitter, count);
        }
        let (world, assets) = (&self.sim.world, &self.sim.assets);
        self.particles
            .update_against(world, seconds as f32, &mut |skip, paths| {
                particle_surfaces(world, assets, skip, paths)
            });
    }

    fn animator_error(&mut self, error: String) {
        logs::line(LogLevel::Error, None, &format!("error: {error}"));
    }

    /// A level loaded this frame shows the loading screen again.
    fn level_loads(&mut self) {
        self.follow_level_loads();
    }

    /// The loading screen goes once its time is up and, when the game
    /// waits for one, a LocalScript has said it's ready. The splash or
    /// loading screen also waits for the preload.
    fn loading_screen(&mut self, seconds: f64) {
        let ready = self.sim.scripts.take_loading_screen_removed();
        if ready {
            self.splash.release();
        }
        let loading_assets = self.preload_loading();
        self.frame_loading_assets = loading_assets;
        self.splash.set_loading(loading_assets);
        if let Some(loading) = &mut self.loading_gui {
            loading.set_assets_loading(loading_assets);
            loading.advance(&mut self.sim.world, seconds as f32, ready);
        }
    }

    /// A LocalScript's move of a Custom camera goes to the fly camera; a
    /// character controller owns the view otherwise.
    fn camera_moved(&mut self, moved: Option<CameraState>) {
        self.apply_camera_move(moved);
    }

    fn game_camera(&mut self, camera: GameCamera) {
        self.game_camera = camera;
    }

    /// A LocalScript's graphics change (`UserGameSettings`) is saved and
    /// drawn from this frame, and its display mode applied.
    fn graphics_changed(&mut self) {
        // A LocalScript's display mode is shown at once and kept.
        if let Some(mode) = self.sim.scripts.take_display_change()
            && let Some(window) = &self.window
        {
            crate::display::apply(window, mode);
            crate::display::save(self.data_folder.as_deref(), mode);
        }
        // So are the VR settings of someone playing in a headset (the
        // game menu's VR page).
        if let Some(settings) = self.sim.scripts.take_xr_change()
            && let Some(vr) = &mut self.vr
        {
            vr.set_settings(settings);
        }
        // And the buzzes its scripts asked of the controllers
        // (`XRService:Vibrate`).
        for buzz in self.sim.scripts.take_xr_vibrations() {
            if let Some(vr) = &self.vr {
                vr.vibrate(buzz.hand, buzz.strength, buzz.seconds);
            }
        }
        if let Some(change) = self.sim.scripts.take_graphics_change()
            && let Some(capabilities) = self.renderer.as_ref().map(|r| *r.capabilities())
            && let Some(settings) = self.script_graphics(change, &capabilities)
            && let Some(renderer) = &mut self.renderer
        {
            set_graphics(renderer, &settings, self.window.as_deref());
        }
    }

    fn streaming(&mut self, seconds: f64) {
        let render_camera = self.shown_camera();
        let heard = listener_of_view(self.heard_view());
        self.audio.set_listener(heard);
        self.step_streaming(render_camera.position, seconds);
    }

    /// Builds the draw list at this window's current pixel size, from the
    /// camera scripts left.
    fn draw_scene(&mut self, seconds: f64) {
        // A replay on screen is drawn instead of the game, which goes on
        // underneath (Phase 81).
        let free = self.shown_camera();
        if let Some(view) = &mut self.replay {
            if view.step(seconds) {
                let camera = view.camera(free);
                let draw_list = axcenity_scene::build_draw_list_posed(
                    view.playback.world(),
                    &self.sim.assets,
                    camera,
                    &axcenity_scene::Poses::new(),
                    &mut view.terrain,
                );
                self.frame_draw = Some(draw_list);
                self.frame_ui_layout = Some(axcenity_ui::UiLayout::default());
                return;
            }
            self.replay = None;
        }
        let size = self.frame_size;
        let on_top = self.loading_gui.as_ref().and_then(LoadingGui::on_top);
        let camera = self.shown_camera();
        let seen_from = self.vr_ui_camera();
        self.terrain.set_blends(blends_to_draw(&self.sim));
        let unseen = self.unseen_character();
        self.terrain.set_unseen(&self.sim.world, unseen);
        self.terrain.set_headless(self.headless_character());
        let (mut draw_list, ui_layout) = axcenity_scene::build_draw_list_with_ui_interaction(
            &self.sim.world,
            &self.sim.assets,
            camera,
            (size.width, size.height),
            &self.stylesheets,
            UiFrame {
                interaction: &mut self.ui,
                input: UiInput {
                    pointer: self.pointer,
                    pressed: self.ui_pressed_button,
                    focused: self.text_focus,
                    on_top,
                },
                seconds: seconds as f32,
                seen_from,
            },
            self.sim.animators.poses(),
            &mut self.terrain,
        );
        // A camera scripts rolled tilts the picture round its line of sight.
        draw_list.view.up = self.shown_view().up();
        // Looking through a Camera (a Sequence's cut or the viewpoint)
        // draws with its lens.
        if let Some(through) = self.game_camera.through {
            let clock = self.sim.world.game_clock();
            axcenity_scene::look_through_camera(
                &mut draw_list,
                &self.sim.world,
                through,
                Some(clock),
            );
        }
        // Whether the pointer is on something a click is for: in a
        // headset that decides whose a trigger pull is (`vr.rs`).
        // A button, a text box, a slider, toggle or dropdown, or anywhere
        // while a dropdown's list is open (a click there picks or closes).
        self.pointer_on_control = self.pointer.is_some_and(|[x, y]| {
            ui_layout.hit_button(x, y).is_some()
                || ui_layout.hit_text_box(x, y).is_some()
                || self.ui.open_dropdown().is_some()
                || ui_layout
                    .hover_target(x, y)
                    .and_then(|id| self.sim.world.get(id))
                    .is_some_and(|instance| {
                        matches!(
                            instance.class(),
                            ClassName::Slider | ClassName::Toggle | ClassName::Dropdown
                        )
                    })
        });
        self.frame_draw = Some(draw_list);
        self.frame_ui_layout = Some(ui_layout);
    }

    /// The game's overlays, the particles, the console and the splash or
    /// loading screen, over the draw list.
    fn draw_ui(&mut self, _seconds: f64) {
        let size = self.frame_size;
        let render_camera = self.shown_camera();
        let mut draw_list = self.frame_draw.take().expect("the scene was drawn first");
        let ui_layout = self
            .frame_ui_layout
            .take()
            .expect("the scene was drawn first");
        self.note_ui_warnings(&ui_layout.warnings);
        // The UI's cursor, else a ClickDetector's under the mouse.
        let click_cursor = self.sim.scripts.click_cursor(&self.sim.world);
        let cursor = match (ui_layout.cursor, click_cursor) {
            (UiCursor::Default, Some(name)) => name.parse().unwrap_or(CursorIcon::Pointer),
            (cursor, _) => cursor_icon(cursor),
        };
        if cursor != self.cursor
            && let Some(window) = &self.window
        {
            self.cursor = cursor;
            window.set_cursor(cursor);
        }
        // ProximityPrompts that show, beneath the game's Screens; then the
        // hotbar, the ability bar, the quest tracker and dialogue box, the
        // leaderboard and the chat window over them.
        let inventory = axcenity_gameplay::own_inventory(&self.sim.scripts, &self.sim.world);
        let abilities = axcenity_gameplay::ability_bar(&self.sim.scripts, &self.sim.world);
        let quests = axcenity_gameplay::quest_tracker(&self.sim.scripts, &self.sim.world);
        let dialogue = axcenity_gameplay::dialogue_view(&self.sim.scripts, &self.sim.world);
        let lines: Vec<(Option<String>, String)> = self
            .sim
            .scripts
            .chat_lines()
            .into_iter()
            .map(|line| (line.from, line.text))
            .collect();
        let prompts = prompt_views(self.sim.scripts.shown_prompts());
        axcenity_ui::add_overlays(
            &mut draw_list.ui,
            &self.sim.world,
            &axcenity_ui::OverlayView {
                inventory,
                abilities: &abilities,
                quests: &quests,
                dialogue: dialogue.as_ref(),
                leaderboard: self.sim.scripts.leaderboard_shown(),
                chat: Some((&lines, self.chat_typing.as_deref())),
                prompts: &prompts,
                menu_open: self.sim.scripts.menu_open(),
                cutscene: self.sim.scripts.input_locked(&self.sim.world),
                captions: &self.captions.lines(),
                touch_covered: &self.input.touch.covered(),
            },
            &self.stylesheets,
            &render_camera,
            size.width,
            size.height,
        );
        // The touch controls over the game's UI and overlays (none unless
        // the screen is touched).
        draw_list.ui.extend(self.input.touch.items());
        self.particles
            .draw(&mut draw_list, &self.sim.world, &self.sim.assets);
        self.particles.add_weather(&mut draw_list);
        // The game's clock, which moving surface shaders and the waves
        // read: in a network game the server's, so every player sees the
        // same waves as what floats on them (AP1c).
        draw_list.time = self.sim.world.game_clock() as f32;
        // The console's outlines and readout, then the console, over the
        // game's UI (Phase 71).
        self.take_log();
        draw_list
            .ui
            .extend(self.console_items(render_camera, (size.width, size.height)));
        if let Some(view) = &self.replay {
            draw_list
                .ui
                .extend(view.timeline_items(size.width as f32, size.height as f32));
        }
        let loading_assets = self.frame_loading_assets;
        let splash = self.show_splash && self.splash.covers();
        let plain_loading = !self.show_splash
            && loading_assets
            && self.loading_gui.is_none()
            && self.preload.is_some();
        if let Some(vr) = &mut self.vr {
            // In a headset the loading screen fills the view, and the
            // game's own UI (its Menu button, its HUD) waits until it's
            // gone: the splash and the plain screen show alone, not over
            // the game's Screens on the panel.
            let own_loading = self
                .loading_gui
                .as_ref()
                .is_some_and(|loading| loading.on_top().is_some());
            vr.set_covered(splash || plain_loading || own_loading);
            if splash || plain_loading {
                draw_list.ui.clear();
            }
        }
        if self.show_splash {
            // The first drawn frame starts the splash clock.
            self.splash.tick();
            // Once its bar is full, a splash still waiting for assets says
            // how many are in.
            let caption = match &self.preload {
                Some(preload) if self.splash.waiting_for_assets() => preload.progress().caption(),
                _ => "Made with Axcenity".to_owned(),
            };
            draw_list.ui.extend(
                self.splash
                    .items(size.width as f32, size.height as f32, &caption),
            );
        } else if loading_assets
            && self.loading_gui.is_none()
            && let Some(preload) = &self.preload
        {
            // No splash and no loading screen of the game's own: a plain
            // one, so textures don't pop in.
            draw_list.ui.extend(preload::screen_items(
                size.width as f32,
                size.height as f32,
                preload.progress(),
            ));
        }
        // Models that couldn't be loaded, by physics or for drawing.
        for error in self.sim.assets.take_errors() {
            logs::line(LogLevel::Error, None, &format!("error: {error}"));
        }
        self.frame_draw = Some(draw_list);
    }

    /// After the frame's scripts, physics and UI layout, before rendering.
    fn net_send(&mut self) {
        self.network
            .record_move(&self.sim.world, &self.sim.scripts, &mut self.sim.characters);
        self.network
            .send(&mut self.sim.world, &mut self.sim.scripts);
        // A script's `ReplayService:PlayBuffer()`: the kill cam shows from
        // the next frame (Phase 81).
        if let Some(play) = self.network.take_buffer_play() {
            match replay_view::ReplayView::kill_cam(play, &self.sim.world) {
                Ok(view) => self.replay = Some(view),
                Err(why) => logs::line(LogLevel::Warning, None, &format!("warning: {why}")),
            }
        }
    }
}

/// Where colliding particles' paths meet solid surfaces (roadmap R17.4):
/// physics' `surface_hits` for [`axcenity_scene::Particles::update_against`].
fn particle_surfaces(
    world: &axcenity_core::World,
    assets: &axcenity_assets::Assets,
    skip: Option<axcenity_core::InstanceId>,
    paths: &[(axcenity_core::Vector3, axcenity_core::Vector3)],
) -> Vec<Option<axcenity_scene::SurfaceHit>> {
    axcenity_physics::surface_hits(world, assets, skip, paths)
        .into_iter()
        .map(|hit| {
            hit.map(|hit| axcenity_scene::SurfaceHit {
                position: hit.position,
                normal: hit.normal,
                plant: hit.plant,
                // A crown is the weather's alone (physics marks it as not
                // colliding): particles pass through it.
                crown: !hit.can_collide,
                part: Some(hit.instance),
            })
        })
        .collect()
}
