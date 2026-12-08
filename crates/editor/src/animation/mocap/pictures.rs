//! Pictures of the character for the headset's panel, drawn the way the
//! editor draws it: its hands as its own eyes see them, and its whole body
//! from the front, as in a mirror. They're drawn by a renderer of their
//! own (made on another thread, so the editor doesn't wait for its
//! shaders) and read back to the CPU a few times a second.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};

use axcenity_assets::Assets;
use axcenity_render::glam::{Mat4, Vec3};
use axcenity_render::{Camera, TextureRenderer, wgpu};
use axcenity_xr::Viewpoints;
use axcenity_xr::hud::{BODY_PICTURE, HANDS_PICTURE, Image, Picture};

use crate::animation::object_preview::ObjectPreview;

/// Seconds between pictures.
const EVERY: f64 = 0.1;
/// How far the hands' camera moves toward where it should be each
/// picture: enough to keep up, little enough not to shake with the hands.
const EASE: f32 = 0.6;
/// The body picture's height, as a share of the eyes' height at rest
/// (room over the head and under the feet).
const BODY_FRAME: f32 = 1.2;
/// Its field of view, degrees.
const BODY_FOV: f32 = 28.0;

/// The headset panel's pictures of the character, and what draws them.
#[derive(Default)]
pub(super) struct Pictures {
    making: Option<Receiver<TextureRenderer>>,
    renderer: Option<TextureRenderer>,
    drawn_at: Option<f64>,
    /// The hands' camera last picture, in the world.
    hands_camera: Option<Camera>,
    pub(super) hands: Option<Picture>,
    pub(super) body: Option<Picture>,
}

impl Pictures {
    /// Forgets the pictures (the character changed, or nothing shows
    /// them), keeping the renderer.
    pub(super) fn clear(&mut self) {
        self.hands = None;
        self.body = None;
        self.hands_camera = None;
        self.drawn_at = None;
    }

    /// Draws new pictures of the preview's character when they're due:
    /// `views` (rig space) placed in the world by `to_world`. Returns
    /// whether they changed.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn update(
        &mut self,
        preview: &ObjectPreview,
        assets: &Assets,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        views: &Viewpoints,
        to_world: Mat4,
        now: f64,
    ) -> bool {
        if self.drawn_at.is_some_and(|at| now - at < EVERY) {
            return false;
        }
        if !self.ready(device, queue) {
            return false;
        }
        self.drawn_at = Some(now);
        let wanted = hands_camera(views, to_world);
        let camera = match self.hands_camera {
            Some(last) => Camera {
                position: last.position.lerp(wanted.position, EASE),
                look_at: last.look_at.lerp(wanted.look_at, EASE),
                fov_y_degrees: last.fov_y_degrees
                    + (wanted.fov_y_degrees - last.fov_y_degrees) * EASE,
            },
            None => wanted,
        };
        self.hands_camera = Some(camera);
        let Some(renderer) = self.renderer.as_mut() else {
            return false;
        };
        let drawn = preview
            .draw_into(assets, camera, renderer)
            .map(|()| renderer.read_pixels())
            .and_then(|hands| {
                preview.draw_into(assets, body_camera(views, to_world), renderer)?;
                Ok((hands, renderer.read_pixels()))
            });
        match drawn {
            Ok((hands, body)) => {
                let [width, height] = HANDS_PICTURE;
                self.hands = Some(Picture(Arc::new(Image {
                    width,
                    height,
                    pixels: hands,
                })));
                self.body = Some(Picture(Arc::new(mirror_middle(&body, width, height))));
                true
            }
            Err(error) => {
                log::warn!("could not draw the character for the headset: {error}");
                false
            }
        }
    }

    /// Whether the renderer is made, starting it the first time.
    fn ready(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        if self.renderer.is_none() {
            match &self.making {
                None => {
                    let (sender, receiver) = std::sync::mpsc::channel();
                    let (device, queue) = (device.clone(), queue.clone());
                    let [width, height] = HANDS_PICTURE;
                    let spawned = std::thread::Builder::new()
                        .name("headset pictures renderer".to_owned())
                        .spawn(move || {
                            let _ =
                                sender.send(TextureRenderer::new(&device, &queue, width, height));
                        });
                    if spawned.is_ok() {
                        self.making = Some(receiver);
                    }
                }
                Some(receiver) => match receiver.try_recv() {
                    Ok(renderer) => {
                        self.renderer = Some(renderer);
                        self.making = None;
                    }
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => self.making = None,
                },
            }
        }
        self.renderer.is_some()
    }
}

/// The camera for the hands: just in front of the character's eyes,
/// aimed between its palms and wide enough for both.
pub(super) fn hands_camera(views: &Viewpoints, to_world: Mat4) -> Camera {
    let size = (views.eye_height / 1.6).max(0.1);
    // In front of the face, so the head doesn't hide the view.
    let position = views.eye + views.looking * 0.14 * size;
    let middle = (views.palms[0] + views.palms[1]) / 2.0;
    // Hands down by the sides (or behind) aren't in view of the eyes:
    // look ahead and down instead, as the eyes would.
    let ahead_of_eyes = (middle - position).dot(views.looking);
    let middle = if ahead_of_eyes > 0.1 * size {
        middle
    } else {
        let down = (views.looking - Vec3::Y)
            .try_normalize()
            .unwrap_or(Vec3::NEG_Y);
        position + down * 0.5 * size
    };
    let ahead = (middle - position).try_normalize().unwrap_or(views.looking);
    let distance = (middle - position).length().max(0.05 * size);
    // The widest angle off the middle a palm is, with room for its fingers.
    let off = views
        .palms
        .iter()
        .map(|palm| {
            let to = (*palm - position).try_normalize().unwrap_or(ahead);
            to.dot(ahead).clamp(-1.0, 1.0).acos()
        })
        .fold(0.0_f32, f32::max)
        + (0.13 * size / distance).atan();
    let aspect = HANDS_PICTURE[0] as f32 / HANDS_PICTURE[1] as f32;
    // Both ways fit: the picture is narrower than it is tall.
    let fov = 2.0 * (off.min(1.4).tan() / aspect).atan();
    Camera {
        position: to_world.transform_point3(position),
        look_at: to_world.transform_point3(middle),
        fov_y_degrees: fov.to_degrees().clamp(30.0, 95.0),
    }
}

/// The camera for the whole body: in front of it, far enough to see it
/// head to toe.
pub(super) fn body_camera(views: &Viewpoints, to_world: Mat4) -> Camera {
    let tall = views.eye_height * BODY_FRAME;
    let middle = Vec3::new(views.hips.x, views.floor + tall * 0.45, views.hips.z);
    let distance = (tall / 2.0) / (BODY_FOV.to_radians() / 2.0).tan();
    Camera {
        position: to_world.transform_point3(middle + views.facing * distance),
        look_at: to_world.transform_point3(middle),
        fov_y_degrees: BODY_FOV,
    }
}

/// The body picture from a `width` × `height` render: its middle
/// [`BODY_PICTURE`] wide, flipped left to right as a mirror shows it.
fn mirror_middle(pixels: &[u8], width: u32, height: u32) -> Image {
    let [out_width, out_height] = BODY_PICTURE;
    let out_height = out_height.min(height);
    let left = width.saturating_sub(out_width) / 2;
    let mut out = Vec::with_capacity((out_width * out_height * 4) as usize);
    for y in 0..out_height {
        for x in (0..out_width).rev() {
            let i = ((y * width + left + x) * 4) as usize;
            out.extend_from_slice(&pixels[i..i + 4]);
        }
    }
    Image {
        width: out_width,
        height: out_height,
        pixels: out,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn views() -> Viewpoints {
        Viewpoints {
            eye: Vec3::new(0.0, 1.6, 0.1),
            looking: Vec3::Z,
            palms: [Vec3::new(0.2, 1.1, 0.4), Vec3::new(-0.2, 1.1, 0.4)],
            facing: Vec3::Z,
            hips: Vec3::new(0.0, 1.0, 0.0),
            floor: 0.0,
            eye_height: 1.6,
        }
    }

    #[test]
    fn the_hands_camera_looks_between_the_palms_from_the_eyes() {
        let camera = hands_camera(&views(), Mat4::IDENTITY);
        assert!(camera.position.distance(Vec3::new(0.0, 1.6, 0.24)) < 1e-4);
        assert!(camera.look_at.distance(Vec3::new(0.0, 1.1, 0.4)) < 1e-4);
        // Wide enough for both palms across a picture narrower than tall.
        let ahead = (camera.look_at - camera.position).normalize();
        let to_palm = (Vec3::new(0.2, 1.1, 0.4) - camera.position).normalize();
        let half_across = (camera.fov_y_degrees.to_radians() / 2.0).tan() * HANDS_PICTURE[0] as f32
            / HANDS_PICTURE[1] as f32;
        assert!(to_palm.dot(ahead).acos().tan() < half_across);
        // Placed in the world as the character is.
        let moved = hands_camera(&views(), Mat4::from_translation(Vec3::X * 5.0));
        assert!(moved.position.distance(camera.position + Vec3::X * 5.0) < 1e-4);
        // Hands down by the sides: it looks ahead and down.
        let down = hands_camera(
            &Viewpoints {
                palms: [Vec3::new(0.25, 0.9, 0.0), Vec3::new(-0.25, 0.9, 0.0)],
                ..views()
            },
            Mat4::IDENTITY,
        );
        let toward = (down.look_at - down.position).normalize();
        assert!(toward.z > 0.5 && toward.y < -0.5, "{toward}");
    }

    #[test]
    fn the_body_camera_sees_head_to_toe_from_the_front() {
        let camera = body_camera(&views(), Mat4::IDENTITY);
        assert!(camera.position.z > 2.0, "in front: {:?}", camera.position);
        let half = (camera.fov_y_degrees.to_radians() / 2.0).tan() * camera.position.z;
        assert!(camera.look_at.y + half >= 1.6 * 1.1);
        assert!(camera.look_at.y - half <= 0.0);
    }

    #[test]
    fn the_body_picture_is_the_renders_middle_mirrored() {
        let [width, height] = HANDS_PICTURE;
        // Each pixel's red is its column (mod 256).
        let pixels: Vec<u8> = (0..width * height)
            .flat_map(|i| [(i % width) as u8, 0, 0, 255])
            .collect();
        let image = mirror_middle(&pixels, width, height);
        assert_eq!([image.width, image.height], BODY_PICTURE);
        let left = (width - BODY_PICTURE[0]) / 2;
        // The first column out is the middle's last column in.
        assert_eq!(image.pixels[0], (left + BODY_PICTURE[0] - 1) as u8);
        assert_eq!(
            image.pixels[((BODY_PICTURE[0] - 1) * 4) as usize],
            left as u8
        );
    }
}
