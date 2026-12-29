//! `AXCENITY_FRAME_SHOTS=<folder>`: the window's renderer saves a few of
//! its frames as they were shown, for checking on a real GPU what only a
//! shown view draws (renderer/lit_pipelines.rs): `stand-in-first`, the
//! first frame that lit a new kind of lighting as standard while its own
//! was built in the background (often under the player's splash),
//! `stand-in-shown`, the first such frame from [`SHOWN_AFTER`] in, and
//! `built`, the first frame from then after the background builds finish.
//! Each is a binary PPM (`P6`), which most image viewers open.

use std::path::PathBuf;
use std::time::Duration;

/// Names the folder the frames are saved in.
pub const FRAME_SHOTS_ENV: &str = "AXCENITY_FRAME_SHOTS";

/// How long after the first frame a shot is taken to be past the player's
/// splash (3.3 s, longer while a project's assets load).
const SHOWN_AFTER: Duration = Duration::from_secs(5);

pub(super) struct FrameShots {
    folder: PathBuf,
    started: Option<web_time::Instant>,
    taken: Vec<&'static str>,
    /// The background builds have finished at least once.
    finished: bool,
}

impl FrameShots {
    /// From [`FRAME_SHOTS_ENV`], if it's set and the window's frames can
    /// be copied (`usage` gains `COPY_SRC` then).
    pub(super) fn asked(
        supported: wgpu::TextureUsages,
        usage: &mut wgpu::TextureUsages,
    ) -> Option<Self> {
        let folder = PathBuf::from(std::env::var_os(FRAME_SHOTS_ENV)?);
        if !supported.contains(wgpu::TextureUsages::COPY_SRC) {
            log::warn!("{FRAME_SHOTS_ENV}: this window's frames can't be copied; none saved");
            return None;
        }
        if let Err(error) = std::fs::create_dir_all(&folder) {
            log::warn!(
                "{FRAME_SHOTS_ENV}: can't make {}: {error}",
                folder.display()
            );
            return None;
        }
        *usage |= wgpu::TextureUsages::COPY_SRC;
        Some(Self {
            folder,
            started: None,
            taken: Vec::new(),
            finished: false,
        })
    }

    /// The name of the shot this frame is, if it's one: `stood_in`, it lit
    /// a kind as standard; `finished`, the background builds just ran out
    /// of work.
    pub(super) fn due(&mut self, stood_in: bool, finished: bool) -> Option<&'static str> {
        let started = *self.started.get_or_insert_with(web_time::Instant::now);
        self.finished |= finished;
        let shown = started.elapsed() >= SHOWN_AFTER;
        let name = [
            ("stand-in-first", stood_in),
            ("stand-in-shown", stood_in && shown),
            ("built", self.finished && shown && !stood_in),
        ]
        .into_iter()
        .find(|&(name, due)| due && !self.taken.contains(&name))?
        .0;
        self.taken.push(name);
        Some(name)
    }

    /// Copies `texture` (the frame about to be shown) and saves it as
    /// `<name>-frame<drawn>.ppm`. Waits for the GPU: only for these few shots.
    pub(super) fn save(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        name: &str,
        drawn: u32,
    ) {
        let swap = match texture.format().remove_srgb_suffix() {
            wgpu::TextureFormat::Bgra8Unorm => true,
            wgpu::TextureFormat::Rgba8Unorm => false,
            other => {
                log::warn!("{FRAME_SHOTS_ENV}: can't save a {other:?} frame");
                return;
            }
        };
        let (width, height) = (texture.width(), texture.height());
        let row_bytes = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame shot"),
            size: u64::from(row_bytes * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_bytes),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        crate::gpu_lock::submit(queue, [encoder.finish()]);
        crate::gpu_lock::map_async(buffer.slice(..), wgpu::MapMode::Read, |_| {});
        if device.poll(wgpu::PollType::wait_indefinitely()).is_err() {
            log::warn!("{FRAME_SHOTS_ENV}: the GPU didn't finish the copy");
            return;
        }
        let Ok(mapped) = buffer.slice(..).get_mapped_range() else {
            log::warn!("{FRAME_SHOTS_ENV}: couldn't read the copy back");
            return;
        };
        let mut ppm = format!("P6\n{width} {height}\n255\n").into_bytes();
        for row in mapped.chunks(row_bytes as usize) {
            for pixel in row[..(width * 4) as usize].chunks(4) {
                let rgb = if swap {
                    [pixel[2], pixel[1], pixel[0]]
                } else {
                    [pixel[0], pixel[1], pixel[2]]
                };
                ppm.extend_from_slice(&rgb);
            }
        }
        let path = self.folder.join(format!("{name}-frame{drawn}.ppm"));
        match std::fs::write(&path, ppm) {
            Ok(()) => log::info!("{FRAME_SHOTS_ENV}: saved {}", path.display()),
            Err(error) => log::warn!("{FRAME_SHOTS_ENV}: can't save {}: {error}", path.display()),
        }
    }
}
