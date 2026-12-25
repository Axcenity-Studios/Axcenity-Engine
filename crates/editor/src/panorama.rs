//! 360° panoramas (tool comparison stage 5; `docs/editor/panorama.md`):
//! the world seen all round from where the Scene View's camera stands,
//! as one equirectangular picture (twice as wide as it's tall, the
//! horizon across its middle and the camera's heading at its centre) that
//! panorama viewers, Google Photos and VR headsets turn round in.
//!
//! The world is drawn six times by a renderer of its own on a thread, once
//! for each face of a cube round the camera (each a square 90° view), with
//! the lens's picture effects (depth of field, vignette, grain, flares,
//! sun rays, motion blur) left out, since they'd differ at each face's
//! edge, and at one exposure for all six: the Scene View's own when it
//! exposes automatically. The faces are then sampled into the picture.
//! A JPEG gets the `GPano` XMP tags that mark it as a 360° photo.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use axcenity_render::glam::{Quat, Vec3};
use axcenity_render::{AntiAliasing, DrawList, GraphicsSettings, TextureRenderer, wgpu};

/// One face of the cube: which way it looks and which way is up in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub forward: Vec3,
    pub up: Vec3,
}

/// The cube's six faces in the camera's own frame (forward -Z, right +X,
/// up +Y): ahead, right, behind, left, up and down.
pub const FACES: [Face; 6] = [
    Face {
        forward: Vec3::NEG_Z,
        up: Vec3::Y,
    },
    Face {
        forward: Vec3::X,
        up: Vec3::Y,
    },
    Face {
        forward: Vec3::Z,
        up: Vec3::Y,
    },
    Face {
        forward: Vec3::NEG_X,
        up: Vec3::Y,
    },
    Face {
        forward: Vec3::Y,
        up: Vec3::Z,
    },
    Face {
        forward: Vec3::NEG_Y,
        up: Vec3::NEG_Z,
    },
];

/// The width a panorama is made at (its height is half): 4K, as photo
/// sphere viewers and headsets show well.
pub const DEFAULT_WIDTH: u32 = 4096;

/// The size of each face for a picture `width` wide: a quarter of it, so
/// the picture's pixels round the horizon match the faces' own.
pub fn face_size(width: u32) -> u32 {
    (width / 4).max(16)
}

/// The turn round +Y that points the camera's frame along `heading` (the
/// way it looks, flattened onto the ground; straight up or down keeps -Z).
pub fn heading_turn(heading: Vec3) -> Quat {
    let flat = Vec3::new(heading.x, 0.0, heading.z);
    if flat.length_squared() < 1e-8 {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_arc(Vec3::NEG_Z, flat.normalize())
}

/// `base` (the world's draw list from the Scene View's camera) made into
/// `face`'s view from `position`, the cube turned by `turn`, drawn at
/// `exposure` when one is given (in place of automatic exposure).
pub fn face_list(
    base: &DrawList,
    position: Vec3,
    turn: Quat,
    face: Face,
    exposure: Option<f32>,
) -> DrawList {
    let mut list = base.clone();
    let forward = turn * face.forward;
    list.camera.position = position;
    list.camera.look_at = position + forward;
    list.camera.fov_y_degrees = 90.0;
    list.view.up = Some(turn * face.up);
    list.view.projection = Default::default();
    // The lens's picture effects work on each picture as a whole: they'd
    // show the cube's edges.
    let lens = &mut list.lens;
    lens.depth_of_field = None;
    lens.vignette = None;
    lens.film_grain = None;
    lens.chromatic_aberration = None;
    lens.motion_blur = None;
    lens.motion_blur_camera = None;
    lens.sun_rays = None;
    lens.lens_flare = None;
    if let Some(exposure) = exposure {
        list.post.auto_exposure = None;
        list.post.exposure = exposure;
    }
    list
}

/// The direction of the equirectangular picture's pixel `(x, y)` (its
/// middle) in the camera's frame: longitude from -180° at the left edge,
/// through straight ahead (-Z) in the middle, to the right (+X) a quarter
/// across from there; latitude from straight up at the top.
pub fn direction(x: u32, y: u32, width: u32, height: u32) -> Vec3 {
    let longitude = ((x as f32 + 0.5) / width as f32 - 0.5) * std::f32::consts::TAU;
    let latitude = (0.5 - (y as f32 + 0.5) / height as f32) * std::f32::consts::PI;
    let (sin_lat, cos_lat) = latitude.sin_cos();
    let (sin_lon, cos_lon) = longitude.sin_cos();
    Vec3::new(cos_lat * sin_lon, sin_lat, -cos_lat * cos_lon)
}

/// Where `direction` falls on the faces: which one, and the point on it in
/// pixels across and down from its top left (`size` square), as the
/// renderer draws a 90° view with `look_at_rh`: right is forward × up.
pub fn on_face(direction: Vec3, size: u32) -> (usize, f32, f32) {
    let (index, face) = FACES
        .iter()
        .enumerate()
        .max_by(|a, b| {
            direction
                .dot(a.1.forward)
                .total_cmp(&direction.dot(b.1.forward))
        })
        .expect("six faces");
    let ahead = direction.dot(face.forward).max(1e-6);
    let right = face.forward.cross(face.up);
    let across = direction.dot(right) / ahead;
    let up = direction.dot(face.up) / ahead;
    let size = size as f32;
    (
        index,
        (across + 1.0) * 0.5 * size - 0.5,
        (1.0 - up) * 0.5 * size - 0.5,
    )
}

/// The six faces (RGBA rows, `size` square, in [`FACES`]'s order) as an
/// equirectangular picture `width` wide and half as tall, RGB.
pub fn equirectangular(faces: &[Vec<u8>], size: u32, width: u32) -> Vec<u8> {
    let height = (width / 2).max(1);
    let mut out = vec![0u8; (width * height * 3) as usize];
    let last = size.saturating_sub(1) as f32;
    let at = |face: &[u8], x: u32, y: u32, channel: usize| -> f32 {
        f32::from(face[((y * size + x) * 4) as usize + channel])
    };
    for y in 0..height {
        for x in 0..width {
            let (index, fx, fy) = on_face(direction(x, y, width, height), size);
            let Some(face) = faces.get(index) else {
                continue;
            };
            // Bilinear, held to the face's own pixels at its edges.
            let (fx, fy) = (fx.clamp(0.0, last), fy.clamp(0.0, last));
            let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
            let (x1, y1) = ((x0 + 1).min(size - 1), (y0 + 1).min(size - 1));
            let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
            let pixel = ((y * width + x) * 3) as usize;
            for channel in 0..3 {
                let top = at(face, x0, y0, channel) * (1.0 - tx) + at(face, x1, y0, channel) * tx;
                let bottom =
                    at(face, x0, y1, channel) * (1.0 - tx) + at(face, x1, y1, channel) * tx;
                out[pixel + channel] = (top * (1.0 - ty) + bottom * ty).round() as u8;
            }
        }
    }
    out
}

/// The picture's file type, from its name: JPEG (with the 360° photo
/// tags) for `.jpg` and `.jpeg`, else PNG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
}

impl Format {
    pub fn of(path: &std::path::Path) -> Format {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("jpg" | "jpeg") => Format::Jpeg,
            _ => Format::Png,
        }
    }
}

/// `rgb` (`width` by `height`) as the file's bytes.
pub fn encode(rgb: &[u8], width: u32, height: u32, format: Format) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    match format {
        Format::Png => {
            let mut encoder = png::Encoder::new(&mut bytes, width, height);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder
                .write_header()
                .map_err(|error| format!("couldn't write the PNG: {error}"))?;
            writer
                .write_image_data(rgb)
                .map_err(|error| format!("couldn't write the PNG: {error}"))?;
        }
        Format::Jpeg => {
            let mut cursor = std::io::Cursor::new(&mut bytes);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 92)
                .encode(rgb, width, height, image::ExtendedColorType::Rgb8)
                .map_err(|error| format!("couldn't write the JPEG: {error}"))?;
            bytes = with_pano_tags(&bytes, width, height);
        }
    }
    Ok(bytes)
}

/// `jpeg` with an XMP block of Google's photo sphere tags (`GPano`) after
/// its start marker: what Google Photos, Facebook and most viewers read to
/// show it as a 360° photo rather than a wide flat one.
pub fn with_pano_tags(jpeg: &[u8], width: u32, height: u32) -> Vec<u8> {
    if jpeg.len() < 2 || jpeg[..2] != [0xFF, 0xD8] {
        return jpeg.to_vec();
    }
    let xmp = format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
<rdf:Description rdf:about=\"\" xmlns:GPano=\"http://ns.google.com/photos/1.0/panorama/\">\
<GPano:ProjectionType>equirectangular</GPano:ProjectionType>\
<GPano:UsePanoramaViewer>True</GPano:UsePanoramaViewer>\
<GPano:FullPanoWidthPixels>{width}</GPano:FullPanoWidthPixels>\
<GPano:FullPanoHeightPixels>{height}</GPano:FullPanoHeightPixels>\
<GPano:CroppedAreaImageWidthPixels>{width}</GPano:CroppedAreaImageWidthPixels>\
<GPano:CroppedAreaImageHeightPixels>{height}</GPano:CroppedAreaImageHeightPixels>\
<GPano:CroppedAreaLeftPixels>0</GPano:CroppedAreaLeftPixels>\
<GPano:CroppedAreaTopPixels>0</GPano:CroppedAreaTopPixels>\
</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>"
    );
    let mut payload = b"http://ns.adobe.com/xap/1.0/\0".to_vec();
    payload.extend_from_slice(xmp.as_bytes());
    let length = (payload.len() + 2) as u16;
    let mut out = Vec::with_capacity(jpeg.len() + payload.len() + 4);
    out.extend_from_slice(&jpeg[..2]);
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(&payload);
    out.extend_from_slice(&jpeg[2..]);
    out
}

/// What a panorama is made from: the world's draw list from the Scene
/// View, where it's seen from and the way it faces, the exposure to hold
/// and where the picture goes.
pub struct Request {
    pub list: DrawList,
    pub position: Vec3,
    pub heading: Vec3,
    pub exposure: Option<f32>,
    pub width: u32,
    pub path: PathBuf,
}

/// A panorama being drawn on its own thread.
pub struct PanoramaJob {
    pub path: PathBuf,
    done: Receiver<Result<(), String>>,
}

impl PanoramaJob {
    /// Draws `request` with `graphics` on a thread and writes the
    /// picture. `None` if the thread couldn't start.
    pub fn start(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        request: Request,
        graphics: GraphicsSettings,
    ) -> Option<PanoramaJob> {
        let (send, done) = mpsc::channel();
        let (device, queue) = (device.clone(), queue.clone());
        let path = request.path.clone();
        std::thread::Builder::new()
            .name("panorama".to_owned())
            .spawn(move || {
                let result = draw(&device, &queue, &request, &graphics).and_then(|bytes| {
                    std::fs::write(&request.path, bytes)
                        .map_err(|error| format!("couldn't save the picture: {error}"))
                });
                let _ = send.send(result);
            })
            .ok()?;
        Some(PanoramaJob { path, done })
    }

    /// The job's outcome once it's finished.
    pub fn poll(&self) -> Option<Result<(), String>> {
        match self.done.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("the panorama's thread stopped".into())),
        }
    }
}

/// The six faces drawn and sampled into the picture, as the file's bytes.
/// Each face is drawn until its meshes and textures have reached the GPU,
/// then a few times more so temporal anti-aliasing settles, starting
/// afresh for each (a new view isn't blended with the last).
pub fn draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    request: &Request,
    graphics: &GraphicsSettings,
) -> Result<Vec<u8>, String> {
    let size = face_size(request.width);
    let mut renderer = TextureRenderer::new(device, queue, size, size);
    renderer.set_graphics(graphics);
    let turn = heading_turn(request.heading);
    // Temporal anti-aliasing blends a few frames into each picture; any
    // other kind is done in one.
    let settle = match graphics.anti_aliasing {
        Some(AntiAliasing::Taa) | None => 6,
        Some(_) => 1,
    };
    let mut faces = Vec::with_capacity(6);
    for face in FACES {
        let list = face_list(
            &request.list,
            request.position,
            turn,
            face,
            request.exposure,
        );
        renderer.forget_history();
        let mut settled = 0;
        for _ in 0..60 {
            renderer
                .render(&list)
                .map_err(|error| format!("couldn't draw the scene: {error:#}"))?;
            // Each frame is finished before the next, so frames queued on
            // a slow GPU don't pile up their memory.
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            if renderer.pending_uploads() == 0 {
                settled += 1;
                if settled == settle {
                    break;
                }
            }
        }
        faces.push(renderer.read_pixels());
    }
    let width = size * 4;
    let rgb = equirectangular(&faces, size, width);
    encode(&rgb, width, width / 2, Format::of(&request.path))
}

#[cfg(test)]
#[path = "panorama_tests.rs"]
mod tests;
