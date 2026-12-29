//! Play in a VR headset (VR play, VR7): the game's frame drawn into the
//! headset instead of the Scene View.
//!
//! The headset has its own graphics device and renderer (the editor's was
//! made before any headset was known, and its runtime picks the device),
//! so nothing here touches the Scene View's texture. What is shared is the
//! viewport's game state: the screen UI's interaction, the particles and
//! the terrain, as [`Viewport::show`] uses them during Play. The screen UI
//! is laid out for the headset's panel, the wearer's hand is its pointer
//! and their trigger its click (`axcenity_vr_play`).

use std::collections::HashSet;
use std::time::Instant;

use axcenity_assets::Assets;
use axcenity_character::Standing;
use axcenity_core::input::{InputEvent, InputKind};
use axcenity_core::{ClassName, InstanceId, UserInputType, World};
use axcenity_render::{GraphicsSettings, Renderer};
use axcenity_ui::Stylesheet;
use axcenity_vr_play::{UiInput, Vr};

use super::{ChatView, PlayCamera, RenderCost, Viewport, ViewportOutput};

/// What a frame in the headset draws: the game's world as the Scene View
/// would draw it during Play.
pub struct HeadsetScene<'a> {
    pub world: &'a World,
    pub assets: &'a Assets,
    pub stylesheets: &'a [Stylesheet],
    pub focused_text: Option<InstanceId>,
    pub loading_screen: Option<InstanceId>,
    pub hotbar: Option<InstanceId>,
    pub ability_bar: Vec<axcenity_core::ability::AbilitySlot>,
    pub quests: Vec<axcenity_core::dialogue::QuestView>,
    pub dialogue: Option<axcenity_core::dialogue::DialogueView>,
    pub leaderboard: bool,
    pub chat: Option<ChatView>,
    pub prompts: Vec<axcenity_ui::PromptView>,
    pub menu_open: bool,
    pub cutscene: bool,
    pub captions: Vec<String>,
    pub console: Vec<axcenity_render::UiDrawItem>,
    pub poses: &'a axcenity_scene::Poses,
    pub blends: axcenity_scene::Blends,
    /// The game's camera: the wearer's head while the game has a
    /// character for them, else where the room is placed from.
    pub camera: PlayCamera,
    pub graphics: &'a GraphicsSettings,
    /// The body the wearer is (unless scripts hold the camera), and its
    /// parts' draw ids: they don't see their own body.
    pub standing: Option<Standing>,
    pub own: &'a HashSet<u64>,
    /// The frame's pointer, clicks and scroll from the wearer's hands.
    pub input: UiInput,
    /// Seconds since the last frame.
    pub seconds: f32,
    /// Whether the headset shows this frame: the game's steps ran either
    /// way.
    pub shown: bool,
}

/// The screen UI's pointer in a headset, between frames.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct HeadsetPointer {
    /// The trigger holds a click.
    down: bool,
    /// The button the click began on, if it's still its.
    pressed: Option<InstanceId>,
    /// Whether the pointer was on something a click is for at the last
    /// layout: a trigger pulled there clicks, anywhere else it's the
    /// game's.
    on_control: bool,
}

impl Viewport {
    /// Whether the headset's pointer was on something to click at the
    /// last frame's layout ([`Vr::ui_input`] asks).
    pub fn headset_on_control(&self) -> bool {
        self.headset_pointer.on_control
    }

    /// Forgets the headset's pointer: the game left the headset.
    pub fn clear_headset(&mut self) {
        self.headset_pointer = HeadsetPointer::default();
    }

    /// One frame of Play in the headset, after the game's steps: lays the
    /// screen UI out for the headset's panel with the wearer's hand as its
    /// pointer, builds the draw list and draws it into both eyes, ending
    /// the frame `vr` began. Returns what happened to the UI, as
    /// [`Viewport::show`] does for the Scene View.
    pub fn headset_frame(
        &mut self,
        vr: &mut Vr,
        renderer: &mut Renderer,
        scene: HeadsetScene<'_>,
    ) -> ViewportOutput {
        let HeadsetScene {
            world,
            assets,
            stylesheets,
            focused_text,
            loading_screen,
            hotbar,
            ability_bar,
            quests,
            dialogue,
            leaderboard,
            chat,
            prompts,
            menu_open,
            cutscene,
            captions,
            console,
            poses,
            blends,
            camera,
            graphics,
            standing,
            own,
            input,
            seconds,
            shown,
        } = scene;
        let size = vr.screen();
        let (width, height) = size;
        self.last_pixels = size;
        let camera = camera.shown.render_camera();
        // UI standing over things in the world is placed as the panel's
        // own camera sees them.
        let seen_from = standing
            .and_then(|_| vr.ui_camera(standing))
            .unwrap_or(camera);
        let pointer = input
            .pointer
            .filter(|&[x, y]| x >= 0.0 && y >= 0.0 && x < width as f32 && y < height as f32);
        let mut scrolled = Vec::new();
        let mut widget_values = Vec::new();
        let mut game_input = Vec::new();
        let mut activated = None;
        let mut text_box = None;
        let mut clicked = false;
        // The stick scrolls what the pointer is over, as a wheel would.
        if input.scroll != 0.0
            && let Some(at) = pointer
        {
            scrolled.extend(self.ui.wheel(world, at, [0.0, input.scroll]).moved);
        }
        let ui_input = axcenity_ui::UiInput {
            pointer,
            pressed: None,
            focused: focused_text,
            on_top: loading_screen,
        };
        let mut state = self.headset_pointer;
        let click = |pressed| InputKind::MouseButton {
            button: UserInputType::MouseButton1,
            pressed,
            position: pointer.unwrap_or_default(),
        };
        for pressed in input.clicks {
            if pressed == state.down {
                continue;
            }
            state.down = pressed;
            let layout = self
                .ui
                .hit_layout(world, size, stylesheets, ui_input, Some(&seen_from));
            let hit = pointer.and_then(|[x, y]| layout.hit_button(x, y));
            let hit_text = pointer.and_then(|[x, y]| layout.hit_text_box(x, y));
            if pressed {
                // A press on a ScrollingFrame's bar drags the bar instead,
                // and one on a widget (or an open Dropdown's list) changes
                // it.
                let press = pointer
                    .map(|at| self.ui.press(world, at))
                    .unwrap_or_default();
                scrolled.extend(press.moved);
                widget_values.extend(press.value);
                state.pressed = hit.filter(|_| !press.taken);
                // Scripts hear every click; one on the UI has
                // `gameProcessedEvent` true.
                let taken = press.taken || hit.is_some() || hit_text.is_some();
                game_input.push(InputEvent {
                    kind: click(true),
                    processed: taken,
                });
                self.ui_mouse_taken = taken;
                if !press.taken {
                    text_box = hit_text;
                    clicked = true;
                }
            } else {
                if let Some(button) = state.pressed.take()
                    && Some(button) == hit
                    && !self.ui.scrolling()
                    && self.ui.activate(world, button)
                {
                    activated = Some(button);
                }
                game_input.push(InputEvent {
                    kind: click(false),
                    processed: std::mem::take(&mut self.ui_mouse_taken),
                });
                // Let go over a Toggle flips it, over a Dropdown opens its
                // list, and over one of its options picks it.
                let released = self.ui.release(world, pointer);
                widget_values.extend(released.value);
            }
        }
        // A held press scrolls a ScrollingFrame by its bar, or by its
        // content once it has moved far enough; then the button it began
        // on won't fire.
        if state.down
            && let Some(at) = pointer
        {
            let drag = self.ui.drag(world, at);
            if drag.taken {
                state.pressed = None;
            }
            scrolled.extend(drag.moved);
            widget_values.extend(drag.value);
        }
        let ui_layout = self.ui.layout(
            world,
            size,
            stylesheets,
            axcenity_ui::UiInput {
                pressed: state.pressed,
                ..ui_input
            },
            Some(&seen_from),
            seconds,
        );
        // A button, a text box, a slider, toggle or dropdown, or anywhere
        // while a dropdown's list is open (a click there picks or closes).
        state.on_control = pointer.is_some_and(|[x, y]| {
            ui_layout.hit_button(x, y).is_some()
                || ui_layout.hit_text_box(x, y).is_some()
                || self.ui.open_dropdown().is_some()
                || ui_layout
                    .hover_target(x, y)
                    .and_then(|id| world.get(id))
                    .is_some_and(|instance| {
                        matches!(
                            instance.class(),
                            ClassName::Slider | ClassName::Toggle | ClassName::Dropdown
                        )
                    })
        });
        self.headset_pointer = state;

        renderer.set_graphics(graphics);
        renderer.set_background_uploads(true);
        renderer.set_keep_undrawn(true);
        self.particles
            .set_gpu(renderer.capabilities().compute_shaders);
        self.terrain.set_blends(blends);
        let render_started = Instant::now();
        // Blueprint textures are for building by: the game never shows them.
        assets.set_blueprint(None);
        let mut draw_list =
            axcenity_scene::build_draw_list_posed(world, assets, camera, poses, &mut self.terrain);
        self.particles.draw(&mut draw_list, world, assets);
        self.particles.add_weather(&mut draw_list);
        draw_list.ui = ui_layout.draw_items.clone();
        axcenity_ui::add_overlays(
            &mut draw_list.ui,
            world,
            &axcenity_ui::OverlayView {
                inventory: hotbar,
                abilities: &ability_bar,
                quests: &quests,
                dialogue: dialogue.as_ref(),
                leaderboard,
                chat: chat
                    .as_ref()
                    .map(|(lines, typing)| (lines.as_slice(), typing.as_deref())),
                prompts: &prompts,
                menu_open,
                cutscene,
                captions: &captions,
                touch_covered: &[],
            },
            stylesheets,
            &seen_from,
            width,
            height,
        );
        draw_list.ui.extend(console);
        axcenity_scene::attach_ui_textures(&mut draw_list.ui, assets);
        // The game's clock, so the drawn waves are the ones what floats
        // rides.
        draw_list.time = world.game_clock() as f32;
        let drawn = if shown {
            vr.draw(renderer, &mut draw_list, standing, own)
        } else {
            Ok(())
        };
        if let Err(error) = drawn {
            log::error!("could not draw the game into the headset: {error:#}");
        }
        let stats = renderer.stats();
        let render = RenderCost {
            cpu: render_started.elapsed().saturating_sub(stats.gpu_wait),
            lights: draw_list.lights.len(),
            stats,
        };
        ViewportOutput {
            activated,
            game_input,
            ui_events: self.ui.take_events(),
            text_box,
            viewport_clicked: clicked,
            ui_warnings: ui_layout.warnings,
            scrolled,
            widget_values,
            render: Some(render),
            shader_errors: renderer.take_shader_errors(),
            ..Default::default()
        }
    }
}
