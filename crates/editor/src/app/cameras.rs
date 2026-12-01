//! Camera viewpoints in the editor: Look through (the Scene view becomes
//! the Camera, and flying it moves the Camera, as Unreal's piloting does)
//! and Move to view (the Camera jumps to where the Scene view looks from).
//! The viewport draws Cameras as icons with their frustum
//! (`viewport/overlays.rs`), and they move and turn with the usual handles
//! (`viewport::free_pose`). Sequences cut between them and scripts look
//! through them (`docs/project/sequences.md`, `docs/scripting/api-camera.md`).

use super::*;

/// A Camera the Scene view looks through.
#[derive(Clone, Debug)]
pub(crate) struct LookThrough {
    pub id: InstanceId,
    /// The Camera's Position, Orientation and FieldOfView when the view was
    /// last put in step with it.
    shot: Shot,
    /// Where the Scene view was then, as `Viewport::camera_view` says.
    view: (Vector3, Vector3),
    /// The view moved last frame, so the Camera's move is one undo step
    /// until it stops.
    moving: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Shot {
    position: Vector3,
    orientation: Vector3,
    field_of_view: f32,
}

impl Shot {
    fn of(world: &World, id: InstanceId) -> Option<Self> {
        let instance = world.get(id).filter(|i| i.class() == ClassName::Camera)?;
        let vector = |name| instance.property(name).and_then(Value::as_vector3);
        Some(Self {
            position: vector("Position")?,
            orientation: vector("Orientation")?,
            field_of_view: instance
                .property("FieldOfView")
                .and_then(Value::as_number)
                .unwrap_or(f64::from(axcenity_script::DEFAULT_FIELD_OF_VIEW))
                .clamp(1.0, 120.0) as f32,
        })
    }
}

/// What the Properties panel's Camera section asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CameraAction {
    LookThrough,
    StopLookingThrough,
    MoveToView,
}

/// The Properties panel's Camera section, for a selected Camera:
/// `looking` says whether the Scene view looks through it now.
pub(crate) fn camera_section(ui: &mut egui::Ui, looking: bool) -> Option<CameraAction> {
    let mut action = None;
    crate::widgets::section(icons::VIDEO_CAMERA, "Camera view").show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if looking {
                if ui
                    .button(theme::with_icon(icons::X, "Stop looking through"))
                    .on_hover_text("Leave the Scene view where it is, with its own lens")
                    .clicked()
                {
                    action = Some(CameraAction::StopLookingThrough);
                }
            } else if ui
                .button(theme::with_icon(icons::EYE, "Look through"))
                .on_hover_text(
                    "See the Scene view through this Camera, with its field of view. Fly the \
                     view (right mouse and WASD) to move the Camera with it, as one undo step \
                     each move.",
                )
                .clicked()
            {
                action = Some(CameraAction::LookThrough);
            }
            if ui
                .button(theme::with_icon(icons::CROSSHAIR, "Move to view"))
                .on_hover_text("Put the Camera where the Scene view is, looking the same way")
                .clicked()
            {
                action = Some(CameraAction::MoveToView);
            }
        });
    });
    action
}

/// Rounded to 3 decimals so the numbers stay tidy; `+ 0.0` turns -0 into 0.
fn tidy(v: Vector3) -> Vector3 {
    let tidy = |value: f32| (value * 1000.0).round() / 1000.0 + 0.0;
    Vector3::new(tidy(v.x), tidy(v.y), tidy(v.z))
}

impl EditorApp {
    pub(in crate::app) fn camera_action(&mut self, id: InstanceId, action: CameraAction) {
        match action {
            CameraAction::LookThrough => self.look_through(id),
            CameraAction::StopLookingThrough => self.stop_looking_through(),
            CameraAction::MoveToView => self.move_camera_to_view(id),
        }
    }

    /// The Camera the Scene view looks through, if any.
    pub(crate) fn looking_through(&self) -> Option<InstanceId> {
        self.look_through.as_ref().map(|look| look.id)
    }

    /// Makes the Scene view look through the Camera `id`: from where it
    /// is, its way and its field of view. Not during Play.
    pub(crate) fn look_through(&mut self, id: InstanceId) {
        if self.playing() {
            return;
        }
        let Some(shot) = Shot::of(&self.world, id) else {
            return;
        };
        self.viewport
            .set_camera_view(shot.position, shot.orientation);
        self.viewport
            .set_looking_through(Some((id, shot.field_of_view)));
        self.look_through = Some(LookThrough {
            id,
            shot,
            view: self.viewport.camera_view(),
            moving: false,
        });
    }

    /// Stops looking through a Camera. The Scene view stays where it is,
    /// with its own lens again.
    pub(crate) fn stop_looking_through(&mut self) {
        if self.look_through.take().is_some_and(|look| look.moving) {
            self.history.seal();
        }
        self.viewport.set_looking_through(None);
    }

    /// Puts the Camera `id` where the Scene view is, looking the same way,
    /// as one undo step.
    pub(crate) fn move_camera_to_view(&mut self, id: InstanceId) {
        let Some(shot) = Shot::of(shown(&self.world, &self.play), id) else {
            return;
        };
        let (position, orientation) = self.viewport.camera_view();
        // The Scene view never rolls: a rolled Camera keeps its roll.
        let orientation = Vector3::new(orientation.x, orientation.y, shot.orientation.z);
        let name = self.world.get(id).map_or("Camera", |i| i.name()).to_owned();
        self.history.seal();
        self.change(
            id,
            Field::Property("Position"),
            format!("Move {name} to view"),
            vec![
                Edit::Property("Position", Value::Vector3(tidy(position))),
                Edit::Property("Orientation", Value::Vector3(tidy(orientation))),
            ],
        );
        self.history.seal();
    }

    /// Before the Scene view draws: while it looks through a Camera, it
    /// follows the Camera when something else moved it (the Properties
    /// panel, the handles, undo, a plugin), and takes its field of view.
    /// It stops when the Camera is gone or Play starts.
    pub(in crate::app) fn look_through_before_drawing(&mut self) {
        let Some((id, last)) = self.look_through.as_ref().map(|look| (look.id, look.shot)) else {
            return;
        };
        let shot = Shot::of(&self.world, id);
        let Some(shot) = shot.filter(|_| !self.playing()) else {
            self.stop_looking_through();
            return;
        };
        if shot != last {
            self.viewport
                .set_camera_view(shot.position, shot.orientation);
            let view = self.viewport.camera_view();
            if let Some(look) = &mut self.look_through {
                look.shot = shot;
                look.view = view;
            }
        }
        self.viewport
            .set_looking_through(Some((id, shot.field_of_view)));
    }

    /// After the Scene view drew: if it was flown, the Camera goes with it.
    /// A move is one undo step until the view stops.
    pub(in crate::app) fn look_through_after_drawing(&mut self) {
        let Some(look) = self.look_through.clone() else {
            return;
        };
        let view = self.viewport.camera_view();
        if view == look.view {
            if look.moving {
                self.history.seal();
                if let Some(look) = &mut self.look_through {
                    look.moving = false;
                }
            }
            return;
        }
        let (position, orientation) = view;
        let orientation = Vector3::new(orientation.x, orientation.y, look.shot.orientation.z);
        let name = self
            .world
            .get(look.id)
            .map_or("Camera", |i| i.name())
            .to_owned();
        self.change(
            look.id,
            Field::Property("Position"),
            format!("Move {name}"),
            vec![
                Edit::Property("Position", Value::Vector3(tidy(position))),
                Edit::Property("Orientation", Value::Vector3(tidy(orientation))),
            ],
        );
        let shot = Shot::of(&self.world, look.id);
        if let (Some(look), Some(shot)) = (&mut self.look_through, shot) {
            look.shot = shot;
            look.view = view;
            look.moving = true;
        }
    }

    /// The strip over the Scene view while it looks through a Camera: its
    /// name and a Stop button.
    pub(in crate::app) fn look_through_banner(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let Some(id) = self.looking_through() else {
            return;
        };
        let name = self.world.get(id).map_or("Camera", |i| i.name()).to_owned();
        let top =
            rect.top() + super::viewport_bar::top_inset(self.viewport_bar, rect.width()) + 6.0;
        let mut stop = false;
        egui::Area::new(egui::Id::new("look through banner"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(egui::pos2(rect.center().x, top))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(theme::with_icon(
                            icons::VIDEO_CAMERA,
                            &format!("Looking through {name}"),
                        ));
                        stop = ui
                            .small_button(theme::with_icon(icons::X, "Stop"))
                            .on_hover_text("Stop looking through it (the view stays here)")
                            .clicked();
                    });
                });
            });
        if stop {
            self.stop_looking_through();
        }
    }
}
