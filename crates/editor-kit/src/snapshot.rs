//! Draws editor UI offscreen and saves it as a PNG, to look at in tests.

use std::sync::Arc;

use eframe::egui::{self, Pos2, Rect, Vec2};
use eframe::egui_wgpu::{RenderState, Renderer, ScreenDescriptor, wgpu};

/// Runs `frames` (each a list of input events and a UI function) and saves
/// the last frame drawn at `path`. Does nothing without a GPU.
pub fn snapshot(
    path: &std::path::Path,
    size: Vec2,
    frames: Vec<Vec<egui::Event>>,
    mut show: impl FnMut(&mut egui::Ui),
) {
    snapshot_rendered(path, size, frames, |ui, _| show(ui));
}

/// [`snapshot`], also handing `show` a GPU render state, so what draws with
/// the game's renderer (previews, the UI Designer's artboard) draws for real.
pub fn snapshot_rendered(
    path: &std::path::Path,
    size: Vec2,
    frames: Vec<Vec<egui::Event>>,
    show: impl FnMut(&mut egui::Ui, &RenderState),
) {
    // Half a second a frame, so fades and other transitions have finished
    // by the frame that's saved.
    let timed = frames
        .into_iter()
        .enumerate()
        .map(|(index, events)| (index as f64 * 0.5, events))
        .collect();
    snapshot_timed(path, size, timed, show);
}

/// [`snapshot_rendered`] with each frame's time given, to catch an
/// animation part way through.
pub fn snapshot_timed(
    path: &std::path::Path,
    size: Vec2,
    frames: Vec<(f64, Vec<egui::Event>)>,
    mut show: impl FnMut(&mut egui::Ui, &RenderState),
) {
    let Some(mut recorder) = Recorder::new(size) else {
        eprintln!("skipped: no graphics adapter");
        return;
    };
    for (time, events) in frames {
        recorder.time = time;
        recorder.frame(events, &mut show);
    }
    recorder.save(path, &[]);
}

/// Text drawn in the last frame, and where.
#[derive(Clone, Debug)]
pub struct DrawnText {
    pub text: String,
    pub rect: Rect,
}

/// Draws the UI frame by frame offscreen, keeping its state between saves,
/// so a test can click through the UI by the text on its buttons and save a
/// picture at each step with what to click marked.
pub struct Recorder {
    ctx: egui::Context,
    render_state: RenderState,
    size: Vec2,
    /// The time of the next frame, in seconds.
    pub time: f64,
    last: Option<egui::FullOutput>,
    texts: Vec<DrawnText>,
}

impl Recorder {
    /// A recorder drawing at `size` points, or `None` without a GPU.
    pub fn new(size: Vec2) -> Option<Self> {
        Self::with_device(size, |_| Default::default())
    }

    /// A recorder on the whole card, as the editor opens it: the adapter's
    /// limits, BC7 textures and timestamps where it has them, and ray
    /// queries when `AXCENITY_RAY_TRACING=1` asks and it has them. For
    /// pictures of big projects (the README's, `scripts/readme/`), which
    /// the default device's limits can't hold.
    pub fn new_full(size: Vec2) -> Option<Self> {
        Self::with_device(size, |adapter| {
            let wanted = wgpu::Features::TEXTURE_COMPRESSION_BC
                | wgpu::Features::TIMESTAMP_QUERY
                | wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES;
            let mut descriptor = wgpu::DeviceDescriptor {
                required_features: adapter.features() & wanted,
                required_limits: adapter.limits(),
                ..Default::default()
            };
            axcenity_render::adapters::with_ray_queries(adapter, &mut descriptor);
            descriptor
        })
    }

    /// A recorder on a device opened with what `descriptor` asks of the
    /// adapter.
    fn with_device(
        size: Vec2,
        descriptor: impl FnOnce(&wgpu::Adapter) -> wgpu::DeviceDescriptor<'static>,
    ) -> Option<Self> {
        let instance = axcenity_render::adapters::instance();
        let adapter =
            pollster::block_on(axcenity_render::adapters::adapter(&instance, None)).ok()?;
        let descriptor = descriptor(&adapter);
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor)).ok()?;
        let renderer = Renderer::new(
            &device,
            wgpu::TextureFormat::Rgba8Unorm,
            eframe::egui_wgpu::RendererOptions {
                msaa_samples: 1,
                depth_stencil_format: None,
                dithering: false,
                predictable_texture_filtering: false,
            },
        );
        let render_state = RenderState {
            adapter: adapter.clone(),
            available_adapters: Vec::new(),
            instance: instance.clone(),
            device,
            queue,
            target_format: wgpu::TextureFormat::Rgba8Unorm,
            renderer: Arc::new(egui::mutex::RwLock::new(renderer)),
            surface_config: eframe::egui_wgpu::SurfaceConfig::LOW_LATENCY,
        };
        Some(Self {
            ctx: crate::theme::test_context(),
            render_state,
            size,
            time: 0.0,
            last: None,
            texts: Vec::new(),
        })
    }

    /// Draws one frame with `events` as its input, half a second after the
    /// last, so fades have finished.
    pub fn frame(
        &mut self,
        events: Vec<egui::Event>,
        show: &mut impl FnMut(&mut egui::Ui, &RenderState),
    ) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            events,
            time: Some(self.time),
            ..Default::default()
        };
        self.time += 0.5;
        let render_state = &self.render_state;
        let mut output = self.ctx.run_ui(input, |ui| show(ui, render_state));
        let mut renderer = render_state.renderer.write();
        for (id, deltas) in output.textures_delta.set.drain() {
            for delta in deltas {
                renderer.update_texture(&render_state.device, &render_state.queue, id, &delta);
            }
        }
        for id in output.textures_delta.free.drain() {
            renderer.free_texture(&id);
        }
        self.texts.clear();
        for clipped in &output.shapes {
            collect_texts(&clipped.shape, clipped.clip_rect, &mut self.texts);
        }
        self.last = Some(output);
    }

    /// The context the frames are drawn with, to read its input state.
    pub fn ctx(&self) -> &egui::Context {
        &self.ctx
    }

    /// Draws `count` frames with no input.
    pub fn idle(&mut self, count: usize, show: &mut impl FnMut(&mut egui::Ui, &RenderState)) {
        for _ in 0..count {
            self.frame(Vec::new(), show);
        }
    }

    /// Every piece of text the last frame drew, in drawing order.
    pub fn texts(&self) -> &[DrawnText] {
        &self.texts
    }

    /// Where the last frame drew `text`, ignoring icons and spaces around it:
    /// the topmost exact match, else the topmost text holding it. Only
    /// matches inside `within`, when given.
    pub fn find_in(&self, text: &str, within: Option<Rect>) -> Option<Rect> {
        let inside =
            |drawn: &&DrawnText| within.is_none_or(|area| area.contains(drawn.rect.center()));
        let exact = self
            .texts
            .iter()
            .filter(inside)
            .rfind(|drawn| plain(&drawn.text) == text);
        exact
            .or_else(|| {
                self.texts
                    .iter()
                    .filter(inside)
                    .rfind(|drawn| plain(&drawn.text).contains(text))
            })
            .map(|drawn| drawn.rect)
    }

    /// [`Self::find_in`] anywhere on screen.
    pub fn find(&self, text: &str) -> Option<Rect> {
        self.find_in(text, None)
    }

    /// Moves the mouse to `at`, clicks there and lets the UI settle.
    pub fn click_at(
        &mut self,
        at: Pos2,
        button: egui::PointerButton,
        show: &mut impl FnMut(&mut egui::Ui, &RenderState),
    ) {
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Default::default(),
        };
        self.frame(vec![egui::Event::PointerMoved(at)], show);
        self.frame(vec![press(true)], show);
        self.frame(vec![press(false)], show);
        self.idle(2, show);
    }

    /// Types `text` into whatever has the keyboard focus.
    pub fn type_text(&mut self, text: &str, show: &mut impl FnMut(&mut egui::Ui, &RenderState)) {
        self.frame(vec![egui::Event::Text(text.to_owned())], show);
        self.idle(1, show);
    }

    /// Presses and releases `key`.
    pub fn key(
        &mut self,
        key: egui::Key,
        modifiers: egui::Modifiers,
        show: &mut impl FnMut(&mut egui::Ui, &RenderState),
    ) {
        let event = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.frame(vec![event(true)], show);
        self.frame(vec![event(false)], show);
        self.idle(1, show);
    }

    /// Saves the last frame drawn at `path` as a PNG, and beside it a
    /// `.json` file listing `marks` (the rectangles to circle, in pixels).
    pub fn save(&self, path: &std::path::Path, marks: &[Rect]) {
        let Some(output) = &self.last else {
            return;
        };
        let ppp = output.pixels_per_point;
        let jobs = self.ctx.tessellate(output.shapes.clone(), ppp);
        let (width, height) = ((self.size.x * ppp) as u32, (self.size.y * ppp) as u32);
        let pixels = render(&self.render_state, &jobs, (width, height), ppp);
        save_png(path, (width, height), &pixels);
        if !marks.is_empty() {
            let marks: Vec<[f32; 4]> = marks
                .iter()
                .map(|rect| {
                    [
                        rect.min.x * ppp,
                        rect.min.y * ppp,
                        rect.max.x * ppp,
                        rect.max.y * ppp,
                    ]
                })
                .collect();
            let json = serde_json::json!({ "marks": marks });
            std::fs::write(path.with_extension("json"), json.to_string()).unwrap();
        }
    }
}

/// `text` without icon glyphs (the icon font's private-use characters) or
/// the spaces around it.
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn collect_texts(shape: &egui::Shape, clip: Rect, out: &mut Vec<DrawnText>) {
    match shape {
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_texts(shape, clip, out);
            }
        }
        egui::Shape::Text(text) => {
            let rect = text.visual_bounding_rect().intersect(clip);
            if rect.is_positive() && !text.galley.text().trim().is_empty() {
                out.push(DrawnText {
                    text: text.galley.text().to_owned(),
                    rect,
                });
            }
        }
        _ => {}
    }
}

/// Draws `jobs` into a `width` × `height` texture and reads its pixels back.
fn render(
    render_state: &RenderState,
    jobs: &[egui::ClippedPrimitive],
    (width, height): (u32, u32),
    ppp: f32,
) -> Vec<u8> {
    let (device, queue) = (&render_state.device, &render_state.queue);
    let screen = ScreenDescriptor {
        size_in_pixels: [width, height],
        pixels_per_point: ppp,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut renderer = render_state.renderer.write();
    let commands = renderer.update_buffers(device, queue, &mut encoder, jobs, &screen);
    {
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        renderer.render(&mut pass.forget_lifetime(), jobs, &screen);
    }
    let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(commands.into_iter().chain([encoder.finish()]));
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let mapped = buffer
        .slice(..)
        .get_mapped_range()
        .expect("the buffer is mapped");
    let pixels: Vec<u8> = mapped
        .chunks(row as usize)
        .flat_map(|line| &line[..(width * 4) as usize])
        .copied()
        .collect();
    pixels
}

/// Saves rows of RGBA `pixels`, `width` × `height`, as a PNG at `path`,
/// making its folder if there isn't one yet.
pub fn save_png(path: &std::path::Path, (width, height): (u32, u32), pixels: &[u8]) {
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(pixels)
        .unwrap();
}
