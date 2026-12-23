//! Camera viewpoints in the editor: Look through (the Scene view becomes
//! the Camera, and flying it moves the Camera, as Unreal's piloting does,
//! then Confirm keeps the new placement and Cancel puts the Camera back)
//! and Move to view (the Camera jumps to where the Scene view looks from).
//! The viewport draws Cameras as icons with their frustum
//! (`viewport/overlays.rs`), and they move and turn with the usual handles
//! (`viewport::free_pose`). Sequences cut between them and scripts look
//! through them (`docs/project/sequences.md`, `docs/scripting/api-camera.md`).

use super::*;
use axcenity_locale::{tr, tr_args};

/// A Camera the Scene view looks through.
#[derive(Clone, Debug)]
pub(crate) struct LookThrough {
    pub id: InstanceId,
    /// The Camera's Position, Orientation and FieldOfView when the view was
    /// last put in step with it.
    shot: Shot,
    /// Where the Scene view was then, as `Viewport::camera_view` says.
    view: (Vector3, Vector3),
    /// The Camera's shot when looking through it began, which Cancel puts
    /// back.
    start: Shot,
    /// Where the Scene view was before it looked through the Camera, where
    /// Cancel takes it back to.
    before: (Vector3, Vector3),
    /// The view moved last frame, so the Camera's move is one undo step
    /// until it stops.
    moving: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Shot {
    position: Vector3,
    orientation: Vector3,
    field_of_view: f32,
    /// Millimetres: what a Physical lens's field of view comes from.
    focal_length: f64,
}

impl Shot {
    fn of(world: &World, id: InstanceId) -> Option<Self> {
        let instance = world.get(id).filter(|i| i.class() == ClassName::Camera)?;
        let vector = |name| instance.property(name).and_then(Value::as_vector3);
        Some(Self {
            position: vector("Position")?,
            orientation: vector("Orientation")?,
            // A physical lens's comes from its focal length and sensor.
            field_of_view: axcenity_core::optics::field_of_view_of(instance),
            focal_length: axcenity_core::optics::CameraLens::of(instance).focal_length,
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
    crate::widgets::section(icons::VIDEO_CAMERA, tr("Camera view")).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if looking {
                if ui
                    .button(theme::with_icon(icons::X, tr("Stop looking through")))
                    .on_hover_text(tr("Leave the Scene view where it is, with its own lens"))
                    .clicked()
                {
                    action = Some(CameraAction::StopLookingThrough);
                }
            } else if ui
                .button(theme::with_icon(icons::EYE, tr("Look through")))
                .on_hover_text(tr(
                    "See the Scene view through this Camera, with its field of view. Fly the \
                     view (right mouse and WASD) to move the Camera with it, as one undo step \
                     each move.",
                ))
                .clicked()
            {
                action = Some(CameraAction::LookThrough);
            }
            if ui
                .button(theme::with_icon(icons::CROSSHAIR, tr("Move to view")))
                .on_hover_text(tr(
                    "Put the Camera where the Scene view is, looking the same way",
                ))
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
        // From another Camera: that one keeps where it was put, and Cancel
        // still takes the view back to where it was before either.
        let before = match &self.look_through {
            Some(look) if look.id == id => return,
            Some(look) => look.before,
            None => self.viewport.camera_view(),
        };
        if self.look_through.is_some() {
            self.stop_looking_through();
        }
        self.viewport
            .set_camera_view(shot.position, shot.orientation);
        self.viewport
            .set_looking_through(Some((id, shot.field_of_view)));
        self.look_through = Some(LookThrough {
            id,
            shot,
            view: self.viewport.camera_view(),
            start: shot,
            before,
            moving: false,
        });
    }

    /// Confirm: the Camera keeps where it was put while looking through
    /// it, and the Scene view stays there with its own lens.
    pub(crate) fn confirm_look_through(&mut self) {
        self.stop_looking_through();
    }

    /// Cancel: the Camera goes back to where it was (and its field of
    /// view) when looking through it began, as one undo step if it moved,
    /// and the Scene view back to where it was before.
    pub(crate) fn cancel_look_through(&mut self) {
        let Some(look) = self.look_through.clone() else {
            return;
        };
        self.stop_looking_through();
        if let Some(now) = Shot::of(&self.world, look.id).filter(|now| *now != look.start) {
            let name = self
                .world
                .get(look.id)
                .map_or("Camera", |i| i.name())
                .to_owned();
            let start = look.start;
            let mut edits = vec![
                Edit::Property("Position", Value::Vector3(start.position)),
                Edit::Property("Orientation", Value::Vector3(start.orientation)),
            ];
            // Only a lens that changed is put back, so an untouched
            // FieldOfView keeps its exact number.
            if now.field_of_view != start.field_of_view {
                edits.push(match lens_edit(&self.world, look.id, start.field_of_view) {
                    Edit::Property("FocalLength", _) => {
                        Edit::Property("FocalLength", Value::Number(start.focal_length))
                    }
                    edit => edit,
                });
            }
            self.history.seal();
            self.change(
                look.id,
                Field::Property("Position"),
                format!("Put {name} back"),
                edits,
            );
            self.history.seal();
        }
        let (position, orientation) = look.before;
        self.viewport.set_camera_view(position, orientation);
    }

    /// Sets the field of view of the Camera looked through, from the bar
    /// over the Scene view; a drag is one undo step.
    pub(in crate::app) fn set_looked_through_field_of_view(
        &mut self,
        id: InstanceId,
        degrees: f32,
    ) {
        let name = self.world.get(id).map_or("Camera", |i| i.name()).to_owned();
        let edit = lens_edit(&self.world, id, degrees.clamp(1.0, 120.0));
        let field = match &edit {
            Edit::Property(name, _) => Field::Property(name),
            _ => Field::Property("FieldOfView"),
        };
        self.change(
            id,
            field,
            format!("Change {name}'s field of view"),
            vec![edit],
        );
    }

    /// Enter confirms and Escape cancels while the Scene view looks
    /// through a Camera, as in a dialog, unless text is being typed or a
    /// menu is open (Escape closes it first). Run before the scene's
    /// shortcuts, so the Anchor tool and the Explorer don't take Enter.
    pub(in crate::app) fn look_through_keys(&mut self, ctx: &egui::Context, typing: bool) {
        if self.look_through.is_none() || typing || self.playing() || egui::Popup::is_any_open(ctx)
        {
            return;
        }
        let (confirm, cancel) = ctx.input_mut(|input| {
            (
                input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                input.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if confirm {
            self.confirm_look_through();
        } else if cancel {
            self.cancel_look_through();
        }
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

    /// The bar over the Scene view while it looks through a Camera: its
    /// name, how to adjust it, its field of view, Confirm and Cancel. With
    /// one Camera selected and none looked through, a smaller bar offers
    /// Look through and Move to view, so they're found where the Camera is.
    pub(in crate::app) fn look_through_banner(&mut self, ctx: &egui::Context, rect: egui::Rect) {
        let top =
            rect.top() + super::viewport_bar::top_inset(self.viewport_bar, rect.width()) + 6.0;
        let area = |ctx: &egui::Context, add: &mut dyn FnMut(&mut egui::Ui)| {
            egui::Area::new(egui::Id::new("look through banner"))
                .order(egui::Order::Foreground)
                .pivot(egui::Align2::CENTER_TOP)
                .fixed_pos(egui::pos2(rect.center().x, top))
                .constrain_to(rect)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| add(ui));
                    });
                });
        };
        let Some(id) = self.looking_through() else {
            let Some(id) = self.selected_camera() else {
                return;
            };
            let name = self.world.get(id).map_or("Camera", |i| i.name()).to_owned();
            let mut action = None;
            area(ctx, &mut |ui| {
                ui.label(theme::with_icon(icons::VIDEO_CAMERA, &name));
                if ui
                    .small_button(theme::with_icon(icons::EYE, tr("Look through")))
                    .on_hover_text(tr(
                        "See the Scene view through this Camera and adjust it from there; \
                         Confirm keeps the new placement, Cancel puts it back",
                    ))
                    .clicked()
                {
                    action = Some(CameraAction::LookThrough);
                }
                if ui
                    .small_button(theme::with_icon(icons::CROSSHAIR, tr("Move to view")))
                    .on_hover_text(tr(
                        "Put the Camera where the Scene view is, looking the same way",
                    ))
                    .clicked()
                {
                    action = Some(CameraAction::MoveToView);
                }
            });
            if let Some(action) = action {
                self.camera_action(id, action);
            }
            return;
        };
        let name = self.world.get(id).map_or("Camera", |i| i.name()).to_owned();
        let palette = theme::palette(ctx);
        let mut field_of_view = Shot::of(&self.world, id)
            .map_or(axcenity_script::DEFAULT_FIELD_OF_VIEW, |shot| {
                shot.field_of_view
            });
        let (mut confirm, mut cancel, mut lens, mut seal) = (false, false, None, false);
        area(ctx, &mut |ui| {
            ui.label(theme::with_icon(
                icons::VIDEO_CAMERA,
                &tr_args("Looking through {name}", &[("name", &name)]),
            ));
            ui.label(
                egui::RichText::new(tr("Right-drag to look, WASD to move"))
                    .size(theme::type_scale::SMALL)
                    .color(palette.text_secondary),
            );
            let drag = ui
                .add(
                    egui::DragValue::new(&mut field_of_view)
                        .range(1.0..=120.0)
                        .speed(0.25)
                        .max_decimals(1)
                        .prefix("FOV ")
                        .suffix("°"),
                )
                .on_hover_text(tr(
                    "The Camera's field of view, in degrees from top to bottom",
                ));
            if drag.changed() {
                lens = Some(field_of_view);
            }
            seal = drag.drag_stopped() || drag.lost_focus();
            confirm = ui
                .small_button(theme::with_icon(icons::CHECK, tr("Confirm")))
                .on_hover_text(tr("Keep the Camera where it is now (Enter)"))
                .clicked();
            cancel = ui
                .small_button(theme::with_icon(
                    icons::ARROW_COUNTER_CLOCKWISE,
                    tr("Cancel"),
                ))
                .on_hover_text(tr(
                    "Put the Camera back where it was before you looked through it, and the \
                     view back where you were (Escape)",
                ))
                .clicked();
        });
        if let Some(degrees) = lens
            && Shot::of(&self.world, id).is_some_and(|shot| shot.field_of_view != degrees)
        {
            self.set_looked_through_field_of_view(id, degrees);
        }
        if seal {
            self.history.seal();
        }
        if confirm {
            self.confirm_look_through();
        } else if cancel {
            self.cancel_look_through();
        }
    }

    /// The selected Camera, when it's the only thing selected, outside Play.
    fn selected_camera(&self) -> Option<InstanceId> {
        if self.playing() || self.selection.len() > 1 {
            return None;
        }
        self.selected.filter(|&id| {
            self.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::Camera)
        })
    }
}

/// The edit that gives the Camera `id` a field of view of `degrees`: its
/// FieldOfView, or for a Physical lens the FocalLength that makes it on
/// its sensor (`core::optics`), since that lens works FieldOfView out.
fn lens_edit(world: &axcenity_core::World, id: InstanceId, degrees: f32) -> Edit {
    let lens = world.get(id).map(axcenity_core::optics::CameraLens::of);
    match lens.filter(|lens| lens.physical) {
        Some(lens) => {
            let focal = axcenity_core::optics::focal_for_fov(f64::from(degrees), lens.sensor.1);
            Edit::Property(
                "FocalLength",
                Value::Number((focal * 100.0).round() / 100.0),
            )
        }
        None => Edit::Property("FieldOfView", Value::Number(f64::from(degrees))),
    }
}
