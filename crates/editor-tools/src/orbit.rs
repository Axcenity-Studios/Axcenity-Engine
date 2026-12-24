//! The Animation tab's preview cameras: they orbit a point, pan, zoom in
//! close enough to pose a finger, frame what's selected, and jump to a few
//! named views.
//!
//! The Object Viewer's camera is one too.
//!
//! Dragging with the left button orbits (unless a joint or the gizmo has
//! the mouse); dragging with the right or middle button, or Shift and the
//! left, pans; the wheel zooms toward the point the camera looks at. The
//! owner calls [`Orbit::frame`] for F (the selected bone, or everything).

use axcenity_render::Camera;
use axcenity_render::glam::Vec3;
use eframe::egui;

/// The preview's field of view, in degrees.
pub const FOV: f32 = 50.0;
/// The closest the camera gets, as a share of what it was fitted to: a
/// finger of a 5-unit character fills the preview.
const NEAREST: f32 = 0.01;
/// The farthest, as a multiple of what it was fitted to.
const FARTHEST: f32 = 12.0;

/// How far beyond the renderer's near plane [`Orbit::fit_box`] keeps the
/// nearest corner of what it frames.
const CLEARANCE: f32 = 0.15;

/// A named direction to look from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Front,
    Back,
    Left,
    Right,
    Top,
}

impl View {
    pub const ALL: [View; 5] = [View::Front, View::Back, View::Left, View::Right, View::Top];

    pub fn label(self) -> &'static str {
        match self {
            View::Front => "Front",
            View::Back => "Back",
            View::Left => "Left",
            View::Right => "Right",
            View::Top => "Top",
        }
    }

    /// Its yaw and pitch, in degrees. A model faces +Z (the default
    /// humanoid does), so Front looks at it from +Z.
    fn angles(self) -> (f32, f32) {
        match self {
            View::Front => (0.0, 8.0),
            View::Back => (180.0, 8.0),
            View::Left => (90.0, 8.0),
            View::Right => (-90.0, 8.0),
            View::Top => (0.0, 89.0),
        }
    }
}

/// Where the camera is: turned around `target` (degrees), looking down
/// (degrees), `distance` away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
    /// How big what it was fitted to is, which bounds the zoom.
    scale: f32,
    /// The field of view, in degrees.
    pub fov: f32,
}

impl Default for Orbit {
    fn default() -> Self {
        Self::new(35.0, 20.0)
    }
}

impl Orbit {
    /// Looking from `yaw` and `pitch` at nothing yet.
    pub fn new(yaw: f32, pitch: f32) -> Self {
        Self {
            yaw,
            pitch,
            distance: 2.0,
            target: Vec3::ZERO,
            scale: 1.0,
            fov: FOV,
        }
    }

    /// The same, with a field of view of `fov` degrees.
    pub fn with_fov(self, fov: f32) -> Self {
        Self { fov, ..self }
    }

    /// Looks at `middle` of something `size` big from `zoom` times its size
    /// away, keeping the angles.
    pub fn fit(&mut self, middle: Vec3, size: f32, zoom: f32) {
        self.scale = size.max(0.01);
        self.target = middle;
        self.distance = self.scale * zoom;
    }

    /// Looks at the middle of the box from `low` to `high` from just far
    /// enough that all of it is in view, with `margin` to spare (1.1
    /// leaves a tenth), keeping the angles. Tighter than fitting the box's
    /// bounding sphere: a flat or thin object (a grass tuft, a plank) fills
    /// the view instead of sitting small in the middle of it.
    pub fn fit_box(&mut self, low: Vec3, high: Vec3, margin: f32) {
        let middle = (low + high) / 2.0;
        self.scale = ((high - low).length() / 2.0).max(0.01);
        self.target = middle;
        // The camera's way back from the target, and its sideways and up.
        let back = self.direction();
        let right = back.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let up = right.cross(back);
        let slope = (self.fov.to_radians() / 2.0).tan() / margin.max(1.0);
        let (mut distance, mut nearest) = (0.0_f32, 0.0_f32);
        for corner in 0..8 {
            let pick = |bit: u32, a: f32, b: f32| if corner & bit == 0 { a } else { b };
            let offset = Vec3::new(
                pick(1, low.x, high.x),
                pick(2, low.y, high.y),
                pick(4, low.z, high.z),
            ) - middle;
            // A corner `toward` the camera is that much closer to it, so
            // it needs less room on screen at the same size.
            let toward = offset.dot(back);
            let across = offset.dot(right).abs().max(offset.dot(up).abs());
            distance = distance.max(toward + across / slope);
            nearest = nearest.max(toward);
        }
        // Never so close that the renderer's near plane (0.1) cuts the
        // object's nearest corner off.
        self.distance = distance.max(nearest + CLEARANCE);
    }

    /// Moves in on what a square picture from this camera showed between
    /// `low` and `high` (shares of its width and height from the top
    /// left), so that it fills `fill` of the picture, centred: for an
    /// object whose box is mostly empty (grass cards, a sparse plant),
    /// framed by [`Orbit::fit_box`] first. Only ever comes closer, keeping
    /// the angles. What was drawn is taken to be about as deep as it is
    /// wide, and the camera stays that far and [`CLEARANCE`] more from its
    /// middle, so the near plane doesn't cut it (the box's own nearest
    /// corner may be an empty one).
    pub fn fit_drawn(&mut self, low: [f32; 2], high: [f32; 2], fill: f32) {
        let extent = (high[0] - low[0]).max(high[1] - low[1]);
        if extent.is_nan() || extent <= 0.0 || extent >= fill {
            return;
        }
        let forward = -self.direction();
        let right = forward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let up = right.cross(forward);
        // The picture's height at the target, in world units.
        let across = 2.0 * self.distance * (self.fov.to_radians() / 2.0).tan();
        let middle = [
            (low[0] + high[0]) / 2.0 - 0.5,
            (low[1] + high[1]) / 2.0 - 0.5,
        ];
        self.target += (right * middle[0] - up * middle[1]) * across;
        let radius = extent * across / 2.0;
        self.distance = (self.distance * extent / fill).max(radius + CLEARANCE);
    }

    /// Looks at `at` close enough that something `radius` across fills
    /// most of the preview, keeping the angles.
    pub fn frame(&mut self, at: Vec3, radius: f32) {
        self.target = at;
        let half = (self.fov.to_radians() / 2.0).tan();
        self.distance = (radius.max(self.scale * NEAREST) / half * 1.4)
            .clamp(self.scale * NEAREST, self.scale * FARTHEST);
    }

    /// Looks from `view`, keeping what it looks at and how far.
    pub fn look_from(&mut self, view: View) {
        (self.yaw, self.pitch) = view.angles();
    }

    fn direction(&self) -> Vec3 {
        let (yaw, pitch) = (self.yaw.to_radians(), self.pitch.to_radians());
        Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            yaw.cos() * pitch.cos(),
        )
    }

    pub fn camera(&self) -> Camera {
        Camera {
            position: self.target + self.direction() * self.distance,
            look_at: self.target,
            fov_y_degrees: self.fov,
        }
    }

    /// Moves what it looks at by a drag of `delta` points across a preview
    /// `height` points tall, so the point under the mouse stays under it.
    pub fn pan(&mut self, delta: egui::Vec2, height: f32) {
        let forward = -self.direction();
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(forward).normalize_or(Vec3::Y);
        let per_point = 2.0 * self.distance * (self.fov.to_radians() / 2.0).tan() / height.max(1.0);
        self.target += (-right * delta.x + up * delta.y) * per_point;
    }

    /// Turns around what it looks at by a drag of `delta` points.
    pub fn turn(&mut self, delta: egui::Vec2) {
        self.yaw -= delta.x * 0.4;
        self.pitch = (self.pitch + delta.y * 0.3).clamp(-89.0, 89.0);
    }

    /// Zooms by a wheel turn of `scroll` points.
    pub fn zoom(&mut self, scroll: f32) {
        self.distance = (self.distance * (1.0 - scroll * 0.002))
            .clamp(self.scale * NEAREST, self.scale * FARTHEST);
    }

    /// Orbits, pans and zooms from the mouse over `response`. `captured`
    /// says a joint or the gizmo has the left button, which then doesn't
    /// orbit. True if the camera moved.
    pub fn handle(&mut self, ui: &egui::Ui, response: &egui::Response, captured: bool) -> bool {
        let before = *self;
        let shift = ui.input(|input| input.modifiers.shift);
        let delta = response.drag_delta();
        if response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
            || (shift && response.dragged_by(egui::PointerButton::Primary) && !captured)
        {
            self.pan(delta, response.rect.height());
        } else if response.dragged_by(egui::PointerButton::Primary) && !captured {
            self.turn(delta);
        }
        if response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.zoom(scroll);
            }
        }
        *self != before
    }
}

/// The View menu above a preview: the named views, and Frame (F). Returns
/// true if Frame was picked.
pub fn view_menu(ui: &mut egui::Ui, orbit: &mut Orbit) -> bool {
    let mut frame = false;
    ui.menu_button(
        crate::theme::with_icon(crate::theme::icons::VIDEO_CAMERA, "View"),
        |ui| {
            for view in View::ALL {
                if ui.button(view.label()).clicked() {
                    orbit.look_from(view);
                    ui.close();
                }
            }
            ui.separator();
            if ui
                .button("Frame selected  F")
                .on_hover_text("Zoom to the selected bone, or to everything when none is")
                .clicked()
            {
                frame = true;
                ui.close();
            }
        },
    )
    .response
    .on_hover_text(
        "Views. In the preview: drag to orbit, right- or middle-drag (or Shift-drag) to pan, scroll to zoom, F to frame the selected bone",
    );
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framing_a_finger_gets_close_and_panning_keeps_the_distance() {
        let mut orbit = Orbit::new(35.0, 15.0);
        orbit.fit(Vec3::new(0.0, 2.5, 0.0), 5.0, 2.0);
        assert_eq!(orbit.distance, 10.0);
        // A finger joint, 0.1 units across.
        orbit.frame(Vec3::new(1.0, 3.5, 0.2), 0.1);
        assert_eq!(orbit.target, Vec3::new(1.0, 3.5, 0.2));
        assert!(orbit.distance < 0.5, "close: {}", orbit.distance);
        let camera = orbit.camera();
        assert!((camera.position.distance(camera.look_at) - orbit.distance).abs() < 1e-4);
        let distance = orbit.distance;
        orbit.pan(egui::vec2(40.0, -10.0), 300.0);
        assert_eq!(orbit.distance, distance);
        assert_ne!(orbit.target, Vec3::new(1.0, 3.5, 0.2));
        // Zooming never passes through what it looks at.
        for _ in 0..100 {
            orbit.zoom(500.0);
        }
        assert!(orbit.distance >= 5.0 * NEAREST - 1e-6);
    }

    #[test]
    fn a_small_flat_box_is_framed_close_with_every_corner_in_view() {
        // A tuft of grass: 12 cm across and 5 cm tall.
        let mut flat = Orbit::new(35.0, 20.0);
        flat.fit_box(
            Vec3::new(-0.06, 0.0, -0.06),
            Vec3::new(0.06, 0.05, 0.06),
            1.1,
        );
        assert_eq!(flat.target, Vec3::new(0.0, 0.025, 0.0));
        // Fitting its bounding sphere stands further back.
        let mut sphere = Orbit::new(35.0, 20.0);
        let reach = Vec3::new(0.12, 0.05, 0.12).length() / 2.0;
        sphere.fit(flat.target, reach, 1.15 / 25f32.to_radians().sin());
        assert!(
            flat.distance < sphere.distance,
            "{} {}",
            flat.distance,
            sphere.distance
        );
        assert!(flat.distance < 0.35, "close: {}", flat.distance);
        // Every corner is on screen, and beyond the near plane.
        let camera = flat.camera();
        let forward = (camera.look_at - camera.position).normalize();
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward);
        let slope = (flat.fov.to_radians() / 2.0).tan();
        for x in [-0.06, 0.06] {
            for y in [0.0, 0.05] {
                for z in [-0.06, 0.06] {
                    let offset = Vec3::new(x, y, z) - camera.position;
                    let depth = offset.dot(forward);
                    assert!(depth > 0.1, "{depth}");
                    assert!(offset.dot(right).abs() <= depth * slope + 1e-4);
                    assert!(offset.dot(up).abs() <= depth * slope + 1e-4);
                }
            }
        }
        // A tiny box still stays beyond the near plane.
        let mut tiny = Orbit::new(35.0, 20.0);
        tiny.fit_box(Vec3::splat(-0.01), Vec3::splat(0.01), 1.1);
        assert!(tiny.distance > 0.1 + 0.01);
    }

    #[test]
    fn what_was_drawn_small_off_centre_is_moved_in_on_and_centred() {
        let mut orbit = Orbit::new(0.0, 0.0);
        orbit.fit_box(Vec3::splat(-1.0), Vec3::splat(1.0), 1.1);
        let (distance, target) = (orbit.distance, orbit.target);
        // Drawn in the right half, a quarter of the picture across.
        orbit.fit_drawn([0.6, 0.4], [0.85, 0.6], 0.9);
        assert!(orbit.distance < distance * 0.5);
        // The camera looks toward -Z from +Z: the picture's right is +X.
        assert!(orbit.target.x > target.x, "{:?}", orbit.target);
        assert!((orbit.target.y - target.y).abs() < 1e-4);
        // Something that already fills the picture stays as framed.
        let mut full = Orbit::new(0.0, 0.0);
        full.fit_box(Vec3::splat(-1.0), Vec3::splat(1.0), 1.1);
        let before = full;
        full.fit_drawn([0.02, 0.03], [0.97, 0.95], 0.9);
        assert_eq!(full, before);
        // Never so close the near plane cuts what was drawn, however
        // small it was.
        let mut tiny = Orbit::new(0.0, 0.0);
        tiny.fit_box(Vec3::splat(-1.0), Vec3::splat(1.0), 1.1);
        tiny.fit_drawn([0.5, 0.5], [0.501, 0.501], 0.9);
        assert!(tiny.distance >= CLEARANCE, "{}", tiny.distance);
    }

    #[test]
    fn panning_right_moves_the_target_to_the_cameras_left() {
        let mut orbit = Orbit::new(0.0, 0.0);
        orbit.fit(Vec3::ZERO, 2.0, 2.0);
        // The camera is on +Z looking toward -Z: its right is +X.
        orbit.pan(egui::vec2(10.0, 0.0), 100.0);
        assert!(orbit.target.x < 0.0, "{:?}", orbit.target);
        assert!(orbit.target.y.abs() < 1e-6 && orbit.target.z.abs() < 1e-6);
    }

    #[test]
    fn views_set_only_the_angles() {
        let mut orbit = Orbit::new(35.0, 15.0);
        orbit.fit(Vec3::ONE, 2.0, 2.0);
        orbit.look_from(View::Left);
        assert_eq!((orbit.yaw, orbit.pitch), (90.0, 8.0));
        assert_eq!(orbit.target, Vec3::ONE);
        assert_eq!(orbit.distance, 4.0);
    }
}
