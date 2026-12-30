use super::*;

/// If `id` is inside a character rig (`Model` with a `Humanoid` child),
/// returns that enclosing `Model` so the character selects and transforms as
/// one unified instance.
pub(super) fn character_model_of(world: &World, mut id: InstanceId) -> Option<InstanceId> {
    while let Some(parent) = world.get(id).and_then(|i| i.parent()) {
        let Some(inst) = world.get(parent) else {
            break;
        };
        if inst.class() == axcenity_core::ClassName::Model
            && inst.children().iter().any(|&child| {
                world
                    .get(child)
                    .is_some_and(|c| c.class() == axcenity_core::ClassName::Humanoid)
            })
        {
            return Some(parent);
        }
        id = parent;
    }
    None
}

impl Viewport {
    /// The data layers' sets (R16.2): `hidden` isn't drawn, and a click
    /// goes through `unpickable` (hidden or locked).
    pub fn set_layer_sets(
        &mut self,
        hidden: std::collections::HashSet<InstanceId>,
        unpickable: std::collections::HashSet<InstanceId>,
    ) {
        self.terrain.streaming.set_also_hidden(hidden);
        self.layer_unpickable = unpickable;
    }

    /// Whether a click can't pick `id`: it's locked, in a hidden or locked
    /// data layer or an unloaded region, or streamed out while editing.
    pub(super) fn unpickable(&self, world: &World, id: InstanceId) -> bool {
        self.layer_unpickable.contains(&id)
            || world.is_locked(id)
            || self.terrain.streaming.is_hidden(id)
    }

    /// The nearest part along `ray` that a click can pick: a click or a
    /// drag goes straight through locked parts and hidden or locked data
    /// layers.
    pub(super) fn pick_unlocked(
        &self,
        world: &World,
        ray: axcenity_scene::Ray,
    ) -> Option<axcenity_scene::Hit> {
        super::section::pick_kept(world, ray, self.section, |id| self.unpickable(world, id))
    }

    /// The mouse and left button over the terrain `brush` works on.
    pub(super) fn terrain_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        brush: TerrainBrush,
    ) -> TerrainPointer {
        let (pressed, down, pointer, modifiers, seconds) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.modifiers,
                input.stable_dt.min(MAX_FRAME_SECONDS),
            )
        });
        let over = pointer.filter(|_| response.contains_pointer());
        let point =
            over.and_then(|pointer| ground_point(world, brush.terrain, screen.ray(pointer)));
        // Alt+left-drag orbits the camera instead.
        let pressed = pressed && over.is_some() && !modifiers.alt;
        if pressed {
            self.terrain_stroke = true;
        }
        let released = self.terrain_stroke && !down;
        if released {
            self.terrain_stroke = false;
        }
        if over.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        // Held still, a stroke keeps working (raising, smoothing), so keep
        // drawing frames.
        if self.terrain_stroke {
            ui.ctx().request_repaint();
        }
        // Alt+click, let go without dragging, picks up what's there.
        let picked = modifiers.alt && response.clicked_by(egui::PointerButton::Primary);
        TerrainPointer {
            point,
            pressed,
            down: self.terrain_stroke,
            released,
            picked,
            modifiers,
            seconds,
        }
    }

    /// The mouse over the viewport for the editor's plugins: what it points
    /// at, and whether it moved or its left button went down or up.
    /// `None` while it's elsewhere and nothing happened.
    pub(super) fn plugin_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
    ) -> Option<axcenity_plugins::MouseInput> {
        let (pointer, pressed, released, delta, alt) = ui.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.primary_pressed(),
                input.pointer.primary_released(),
                input.pointer.delta(),
                input.modifiers.alt,
            )
        });
        let over = pointer.filter(|_| response.contains_pointer())?;
        // Alt+left-drag orbits the camera instead.
        let pressed = pressed && !alt;
        if pressed {
            self.plugin_press = true;
        }
        let released = released && std::mem::take(&mut self.plugin_press);
        let moved = delta != egui::Vec2::ZERO;
        if !(pressed || released || moved) {
            return None;
        }
        let ray = screen.ray(over);
        let hit = axcenity_scene::pick_hit(world, ray, None);
        // Nothing under the mouse: a point far along the ray.
        let distance = hit.map_or(1000.0, |hit| hit.distance);
        let point = ray.origin + ray.direction * distance;
        Some(axcenity_plugins::MouseInput {
            state: axcenity_plugins::MouseState {
                hit: axcenity_core::Vector3::new(point.x, point.y, point.z),
                target: hit.map(|hit| hit.part),
            },
            moved,
            pressed,
            released,
        })
    }

    /// The Constraint tool: marks the part surface under the mouse (and
    /// `first`, the surface already picked), and gives the one clicked.
    /// Alt+left-drag still orbits the camera.
    pub(super) fn surface_input(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: egui::Rect,
        screen: &Screen,
        world: &World,
        (first, points_on): (Option<Vec3>, bool),
    ) -> Option<SurfacePick> {
        let (pointer, alt) = ui.input(|input| (input.pointer.latest_pos(), input.modifiers.alt));
        let hover = pointer
            .filter(|_| response.contains_pointer())
            .and_then(|pointer| {
                let ray = screen.ray(pointer);
                let hit = axcenity_scene::pick_hit(world, ray, None)?;
                let class = world.get(hit.part)?.class();
                class.is_base_part().then(|| SurfacePick {
                    part: hit.part,
                    point: ray.at(hit.distance),
                    normal: hit.normal,
                })
            });
        let painter = ui.painter_at(rect);
        // With snap points on, a click near one lands exactly on it.
        let box_under = hover
            .filter(|_| points_on)
            .and_then(|pick| Some(snapping::Obb::of(Pose::of(world.get(pick.part)?)?)));
        let hover = hover.map(|mut pick| {
            if let Some(obb) = box_under {
                let reach = screen.studs_per_point(pick.point) * snapping::SNAP_POINTS;
                pick.point = snapping::points::pull_to_point(&obb, pick.point, reach);
            }
            pick
        });
        if let Some(obb) = box_under {
            super::move_overlay::paint_part_points(&painter, screen, rect, &obb.snap_points());
        }
        let stroke = egui::Stroke::new(SELECTION_WIDTH, SELECTION_COLOR);
        for point in first.into_iter().chain(hover.map(|pick| pick.point)) {
            if let Some(at) = screen.point(point) {
                painter.circle_stroke(at, 7.0, stroke);
                painter.circle_filled(at, 2.5, SELECTION_COLOR);
            }
        }
        if let (Some(first), Some(hover)) = (first, hover)
            && let Some(line) = screen.line(first, hover.point)
        {
            painter.line_segment(line, egui::Stroke::new(1.5_f32, SELECTION_COLOR));
        }
        if hover.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        (response.clicked_by(egui::PointerButton::Primary) && !alt)
            .then_some(hover)
            .flatten()
    }

    /// A press on a Spline's curve or on a point of `editing`, and the
    /// drag of a point after it. Returns what to do, whether the left
    /// button belongs to the Spline this frame (so nothing else takes it),
    /// and whether a point's drag was let go.
    pub(super) fn spline_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        editing: Option<InstanceId>,
    ) -> (Option<SplineAction>, bool, bool) {
        let (pressed, down, pointer, origin, alt) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.pointer.press_origin(),
                input.modifiers.alt,
            )
        });
        if let Some(drag) = self.spline_drag.as_mut() {
            if down && let Some((from, grab)) = drag.lift {
                let point = drag.point;
                let y = pointer
                    .and_then(|pointer| super::road::height_on_upright(screen, from, pointer));
                if let Some(y) = y {
                    drag.at = Some(from);
                    return (Some(SplineAction::Lift { point, y: y + grab }), true, false);
                }
                return (None, true, false);
            }
            if down {
                let moved = match (pointer, origin) {
                    (Some(pointer), Some(origin)) => pointer.distance(origin) > 3.0,
                    _ => false,
                };
                // Over the ground and parts under the mouse, but not the
                // pieces the Spline's own road is built of, so a road's
                // point slides over the ground rather than climbing onto
                // its own road.
                let own = editing;
                let hit = pointer.filter(|_| moved).and_then(|pointer| {
                    let ray = screen.ray(pointer);
                    axcenity_scene::pick_hit_where(world, ray, |id| {
                        own.is_some_and(|spline| {
                            crate::splines::built_by_road_of(world, id, spline)
                        })
                    })
                    .map(|hit| ray.at(hit.distance))
                });
                // Near another road's end it can join, it snaps onto it.
                let hit = match pointer.filter(|_| moved) {
                    Some(pointer) if !drag.add => {
                        super::road::join_end_near(screen, &self.road_join_ends, pointer)
                            .or(hit)
                    }
                    _ => hit,
                };
                if let Some(at) = hit {
                    drag.at = Some(at);
                    if !drag.add {
                        let point = drag.point;
                        return (Some(SplineAction::Move { point, to: at }), true, false);
                    }
                }
                return (None, true, false);
            }
            let drag = *drag;
            self.spline_drag = None;
            let added = match (drag.add, drag.at) {
                (true, Some(at)) => Some(SplineAction::Add {
                    after: drag.point,
                    at,
                }),
                (false, Some(_)) => Some(SplineAction::Moved(drag.point)),
                _ => None,
            };
            return (added, true, true);
        }
        if self.spline_press {
            // Pressed on a curve: held until it's let go.
            if !down {
                self.spline_press = false;
            }
            return (None, true, false);
        }
        if !pressed || !response.contains_pointer() {
            return (None, false, false);
        }
        let Some(pointer) = pointer else {
            return (None, false, false);
        };
        // The selected road point's height handle, over its point.
        if let Some(handle) = &self.lift_handle
            && super::road::on_lift_knob(screen, handle.at, pointer)
            && let Some(y) = super::road::height_on_upright(screen, handle.at, pointer)
        {
            let point = handle.point;
            self.spline_drag = Some(SplineDrag {
                point,
                add: false,
                at: None,
                lift: Some((handle.at, handle.at.y - y)),
            });
            return (Some(SplineAction::Pick(point)), true, false);
        }
        if let Some(editing) = editing
            && let Some(point) = crate::splines::hit_point(screen, world, editing, pointer)
        {
            self.spline_drag = Some(SplineDrag {
                point,
                add: alt,
                at: None,
                lift: None,
            });
            return (Some(SplineAction::Pick(point)), true, false);
        }
        // Alt+left-drag anywhere else orbits the camera, and the selection's
        // Move, Resize or Turn handles come before any curve under them.
        if alt || gizmo::hovered(&self.handle_shapes, pointer).is_some() {
            return (None, false, false);
        }
        match crate::splines::hit_curve(screen, world, pointer) {
            // The curve of the Spline being edited only shows its shape
            // (Paul, 2026-12-29: it lay on the road's own lines): its
            // stretches are picked by their buttons (`segment_bar`), and a
            // click on it goes on to what's under it.
            Some(spline) if Some(spline) == editing => (None, false, false),
            Some(spline) => {
                self.spline_press = true;
                (Some(SplineAction::Edit(spline)), true, false)
            }
            None => (None, false, false),
        }
    }

    /// Where an asset dragged from another panel would land, if one is
    /// being dragged and the mouse is over the viewport.
    pub(super) fn drop_target(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        screen: &Screen,
        world: &World,
        assets: &Assets,
        ui_scene: &UiScene,
    ) -> Option<DropTarget> {
        if !egui::DragAndDrop::has_any_payload(ui.ctx()) {
            return None;
        }
        let (pointer, released) =
            ui.input(|input| (input.pointer.latest_pos(), input.pointer.any_released()));
        let pointer = pointer.filter(|pointer| rect.contains(*pointer))?;
        let ray = screen.ray(pointer);
        // What it rests on as it's drawn: a MeshPart by its model, so a
        // room's baseboard doesn't hold it up across the floor its box covers.
        let hit = axcenity_scene::pick_drawn(world, assets, ray, |_, _| true);
        let (point, normal) = match &hit {
            Some(hit) => (ray.at(hit.distance), hit.normal),
            // The ground, if the mouse points down at it, near enough.
            None if ray.direction.y < -0.01 => {
                let distance = (-ray.origin.y / ray.direction.y).min(1000.0);
                (ray.at(distance), Vec3::Y)
            }
            None => (self.camera.focus(), Vec3::Y),
        };
        Some(DropTarget {
            point,
            normal,
            part: hit.map(|hit| hit.part),
            ui: ui_scene.hit(pointer),
            released,
        })
    }

    /// Starts, continues or ends dragging a handle of the selected part or
    /// UI element, or any part or UI element by its body.
    #[allow(clippy::too_many_arguments)] // Each is a different thing dragging needs.
    pub(super) fn drag_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        assets: &Assets,
        chosen: DragSelection,
        tool: Option<Tool>,
        snap: Snap,
        ui_scene: &UiScene,
        stylesheets: &[Stylesheet],
        lights: &[(LightMarker, egui::Pos2)],
    ) -> DragInput {
        let press = self.track_left_press(ui);
        let Some(tool) = tool else {
            // Nothing to drag. A drag can't be under way either: Play
            // doesn't start during one.
            self.drag = None;
            return DragInput::default();
        };
        let DragSelection {
            selected,
            selection,
            modes,
            edit_pivot,
        } = chosen;
        // The handles act on every selected part (and the parts inside
        // selected Models), with the last selected one last, and on lights
        // and emitters standing free.
        let parts = movable_parts(world, selection, selected);
        let poses: Vec<Pose> = parts.iter().map(|(_, pose)| *pose).collect();
        let target_pivot = pivot_target(world, selection, selected);
        let custom_pivot = target_pivot.and_then(|(id, _, pivot, _)| {
            world
                .get(id)
                .and_then(gizmo::pivot_offset_of)
                .map(|_| pivot)
        });
        let (shapes, pivot_indicator) = if edit_pivot {
            match target_pivot {
                Some((_, _, world_pivot, _)) => (
                    gizmo::pivot_shapes(world_pivot, screen),
                    Some((world_pivot, true)),
                ),
                None => (Vec::new(), None),
            }
        } else if tool.has_handles() && !(tool == Tool::Scale && lone_point(world, &parts)) {
            // A Spline's point has only a place: one alone has nothing to
            // resize (several spread from their middle).
            (
                gizmo::shapes_for_pivot(tool, modes, &poses, custom_pivot, screen),
                custom_pivot.map(|pivot| (pivot, false)),
            )
        } else if tool == Tool::Select
            && lone_point(world, &parts)
            && let [(point, _)] = parts.as_slice()
        {
            // A Spline's point picked with the Select tool shows the Move
            // arrows at once (2026-12-29: one click, no tool to choose);
            // a press on the point itself still drags it. A road's point
            // keeps its height knob for up and down, so only its flat
            // arrows show.
            let road = crate::splines::spline_of(world, *point)
                .is_some_and(|spline| crate::splines::is_road(world, spline));
            let mut shapes = gizmo::shapes_for_pivot(Tool::Move, modes, &poses, None, screen);
            if road {
                shapes.retain(|shape| shape.handle != Handle::Move(gizmo::Axis::Y));
            }
            (shapes, None)
        } else {
            (Vec::new(), None)
        };
        let (pressed, down, pointer, press_origin, alt, shift, copy) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.pointer.press_origin(),
                input.modifiers.alt,
                input.modifiers.shift,
                // Ctrl (Cmd on a Mac) held while a part is moved: let go
                // and a copy goes there, the original stays (shared rule 7,
                // as SketchUp's Move does).
                input.modifiers.command && !input.modifiers.alt,
            )
        });
        // Shift held while a part is moved: no snapping (shared rule 7,
        // the same free key as every drawing tool).
        let free = shift && !alt;
        let snap = if free && self.drag.is_some() {
            snap.free()
        } else {
            snap
        };
        let over = response.contains_pointer() && self.drag.is_none();
        let hovered = match pointer {
            Some(pointer) if over => gizmo::hovered(&shapes, pointer),
            _ => None,
        };
        // The UI element's handle under the mouse (not its body: that's
        // only grabbed by dragging, so a click can select what's inside it).
        let ui_hovered = match (pointer, ui_scene.handles) {
            (Some(pointer), Some(handles)) if over => handles.grip_at(pointer),
            _ => None,
        };
        let ui_handle = ui_hovered.filter(|&grip| grip != Grip::BODY);
        let mut input = DragInput::default();

        // Alt+left-drag orbits the camera, so it never grabs anything.
        // A handle is grabbed as soon as the button goes down on it.
        if pressed
            && !alt
            && let (Some(grip), Some(pointer), Some(handles)) =
                (ui_handle, pointer, ui_scene.handles)
        {
            self.drag = UiDrag::start(handles, grip, pointer, world)
                .map(|drag| Dragging::Ui(Box::new(drag)));
        } else if pressed
            && !alt
            && edit_pivot
            && let (Some(handle), Some(pointer), Some((target_id, base, world_pivot, is_model))) =
                (hovered, pointer, target_pivot)
        {
            self.drag = gizmo::PivotDrag::start(
                target_id,
                handle,
                world_pivot,
                base,
                is_model,
                screen,
                pointer,
            )
            .map(Dragging::Pivot);
        } else if pressed
            && !alt
            && let (Some(handle), Some(pointer)) = (hovered, pointer)
            && let Some(frame) = gizmo::frame_of(&shapes, handle)
        {
            // The other parts, for Surfaces and Collisions.
            let moving: Vec<InstanceId> = parts.iter().map(|(id, _)| *id).collect();
            let reach = screen.studs_per_point(frame.position) * snapping::SNAP_POINTS;
            // A Spline's points aren't solid: nothing stops them growing
            // apart or turning (a road's own pieces would, at once).
            let points = parts_are_points(world, &parts);
            let obstacles = if points {
                Default::default()
            } else {
                snapping::obstacles(world, &moving)
            };
            let sites = snapping::points::sites(world, &moving);
            let part_pivots: Vec<(Vec3, Quat)> = parts
                .iter()
                .map(|&(id, pose)| {
                    world
                        .get(id)
                        .and_then(gizmo::part_world_pivot)
                        .map_or((pose.position, pose.rotation), |p| (p.position, p.rotation))
                })
                .collect();
            self.drag = Drag::start_many(handle, frame, parts.clone(), modes, screen, pointer).map(
                |drag| {
                    let mut drag = drag
                        .among(obstacles, reach)
                        .with_sites(sites)
                        .with_part_pivots(part_pivots);
                    if let Some((model_id, _, world_pivot, true)) = target_pivot
                        && custom_pivot.is_some()
                    {
                        drag = drag.with_model_pivot(model_id, world_pivot);
                    }
                    // Resize spreads a Spline's points from their far side.
                    if points {
                        drag = drag.spreading();
                    }
                    Dragging::Handle(drag)
                },
            );
        }
        // A UI element or part's body only once the mouse has moved far
        // enough to be a drag, so a plain click still just selects. It's
        // grabbed where the button went down. UI is on top, so it goes first.
        // Only a left press this view saw and nothing else: egui's
        // `drag_started_by(Primary)` is also true when a right-drag starts
        // while it wrongly thinks the left button is still down (its let-go
        // was lost), which used to grab the part under the mouse.
        let body_drag = !edit_pivot
            && self.drag.is_none()
            && !alt
            && press.only_left
            && response.drag_started_by(egui::PointerButton::Primary);
        if body_drag
            && let Some(origin) = press_origin
            && let Some(id) = ui_scene.hit(origin)
        {
            // Selected even when it can't move (in a flex container).
            input.grabbed = Some(id);
            if let Some(&element) = ui_scene.layout.element(id) {
                let handles = Handles::new(
                    element,
                    world,
                    stylesheets,
                    ui_scene.origin,
                    ui_scene.pixels_per_point,
                );
                self.drag = UiDrag::start(&handles, Grip::BODY, origin, world)
                    .map(|drag| Dragging::Ui(Box::new(drag)));
            }
        } else if body_drag
            && let Some(origin) = press_origin
            && let Some(id) = light_at(lights, origin).filter(|id| !self.unpickable(world, *id))
            && let Some(pose) = free_pose(world, id)
        {
            // A light's icon is in front of the parts behind it.
            // Grabbed in the plane through the light that faces the ray.
            let ray = screen.ray(origin);
            let normal = ray.direction;
            let grabbed = ray.at((pose.position - ray.origin).dot(normal).max(0.1));
            let others: Vec<(InstanceId, Vec3)> = if selection.contains(&id) {
                parts
                    .iter()
                    .filter(|(other, _)| *other != id)
                    .map(|(other, pose)| (*other, pose.position))
                    .collect()
            } else {
                Vec::new()
            };
            let drag = IconDrag {
                id,
                start: pose.position,
                grab_offset: pose.position - grabbed,
                normal,
                report: None,
            };
            self.drag = Some(Dragging::Icon(drag, others));
            input.grabbed = Some(id);
        } else if body_drag
            && let Some(origin) = press_origin
            && let Some(hit) = self.pick_unlocked(world, screen.ray(origin))
            && let Some(station) = axcenity_core::spline::generator_of(world, hit.part)
                .filter(|&maker| {
                    world
                        .get(maker)
                        .is_some_and(|m| m.class() == ClassName::Station)
                })
        {
            // A station's platforms: it slides along a track, as its
            // card's Move does, rather than its piece being carried off
            // (it'd be made again where it was).
            input.station = Some(station);
        } else if body_drag
            && let Some(origin) = press_origin
            && let Some(hit) = self.pick_unlocked(world, screen.ray(origin))
            // Terrain is ground, not something to carry around.
            && world.get(hit.part).map(|i| i.class()) != Some(axcenity_core::ClassName::Terrain)
            // Nor a road's piece: a click on it picks the road.
            && !crate::splines::made_by_a_line(world, hit.part)
            // A tree line's tree is made again as the line changes: it's
            // moved by its spot instead (`scatter_pieces.rs`).
            && super::scatter_of(world, hit.part).is_none()
            && let Some(mut place) =
                PlaceDrag::start(world, hit.part, screen.ray(origin).at(hit.distance))
        {
            // Grabbing a selected part (or any part of a selected/unselected
            // character rig) drags the whole selection / character with it.
            let target = character_model_of(world, hit.part).unwrap_or(hit.part);
            let others: Vec<(InstanceId, Vec3)> =
                if selection.contains(&hit.part) || selection.contains(&target) {
                    parts
                        .iter()
                        .filter(|(id, _)| *id != hit.part)
                        .map(|(id, pose)| (*id, pose.position))
                        .collect()
                } else if target != hit.part {
                    let mut group = Vec::new();
                    let mut stack = vec![target];
                    while let Some(id) = stack.pop() {
                        if let Some(inst) = world.get(id) {
                            if id != hit.part
                                && let Some(pose) = Pose::of(inst)
                            {
                                group.push((id, pose.position));
                            }
                            stack.extend(inst.children().iter().copied());
                        }
                    }
                    group
                } else {
                    Vec::new()
                };
            place.skip = others.iter().map(|(id, _)| *id).collect();
            let mut moving = place.skip.clone();
            moving.push(hit.part);
            place.obstacles = snapping::obstacles(world, &moving);
            place.sites = Box::new(snapping::points::sites(world, &moving));
            if !others.is_empty() {
                place.group = moving_boxes(world, &moving);
            }
            place.reach =
                screen.studs_per_point(screen.ray(origin).at(hit.distance)) * snapping::SNAP_POINTS;
            self.drag = Some(Dragging::Body(place, others));
            input.grabbed = Some(target);
        }

        input.highlighted = match &self.drag {
            Some(Dragging::Handle(drag)) => Some(drag.handle),
            Some(Dragging::Pivot(drag)) => Some(drag.handle),
            _ => hovered,
        };
        input.ui_highlighted = match &self.drag {
            Some(Dragging::Ui(drag)) => Some(drag.grip),
            _ => ui_handle,
        };
        input.in_use = self.drag.is_some();
        match (&self.drag, ui_scene.handles) {
            (Some(Dragging::Ui(drag)), Some(handles)) => {
                ui.ctx().set_cursor_icon(handles.cursor(drag.grip));
            }
            (Some(_), _) => ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing),
            (None, Some(handles)) if ui_hovered.is_some() => {
                ui.ctx()
                    .set_cursor_icon(handles.cursor(ui_hovered.expect("checked")));
            }
            (None, _) if hovered.is_some() => ui.ctx().set_cursor_icon(egui::CursorIcon::Grab),
            (None, _) => {}
        }
        if let Some(dragging) = &mut self.drag {
            // Only moves copy: a body, an icon or a Move arrow.
            let copies = copy
                && match dragging {
                    Dragging::Body(..) | Dragging::Icon(..) => true,
                    Dragging::Handle(drag) => matches!(drag.handle, Handle::Move(_)),
                    Dragging::Pivot(_) | Dragging::Ui(_) => false,
                };
            if copies {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Copy);
            }
            // A number typed over a move, a resize or a turn makes it exact
            // (`exact.rs`); Enter keeps it and ends the drag.
            let measure = match dragging {
                Dragging::Handle(drag) => Some(drag.handle.measure()),
                Dragging::Body(..) | Dragging::Icon(..) => Some(gizmo::Measure::Distance),
                Dragging::Pivot(_) | Dragging::Ui(_) => None,
            };
            let mut enter = false;
            if let Some(measure) = measure
                && press.focused
            {
                exact::take_typing(ui, measure, &mut self.exact.typed);
                if !self.exact.typed.is_empty() {
                    enter = ui.input_mut(|input| {
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    });
                }
            }
            let typed = measure.and_then(|measure| exact::amount_of(measure, &self.exact.typed));
            // Escape forgets the typing first; a second one stops the drag.
            let forget = press.cancel && !self.exact.typed.is_empty();
            if forget {
                self.exact.typed.clear();
            }
            if press.cancel && !forget {
                // Escape puts everything back where the drag found it.
                self.drag = None;
                self.exact.typed.clear();
                input.cancelled = true;
            } else if (!down || !press.focused) && !enter {
                // Leaving the window mid-drag can lose the button's let-go,
                // so the drag ends there rather than following the mouse
                // back in.
                self.exact.last = exact::finished(dragging);
                self.exact.typed.clear();
                self.drag = None;
                input.released = true;
                input.copy = copies;
            } else if let Some(pointer) = pointer {
                let ray = screen.ray(pointer);
                input.edit = match dragging {
                    Dragging::Pivot(drag) => {
                        let at = gizmo::Pointer::on(screen, pointer, shift);
                        drag.update(at, &snap).map(|(_, offset)| DragEdit {
                            kind: DragKind::Pivot,
                            parts: vec![(
                                drag.target,
                                vec![("PivotOffset", Value::CFrame(offset))],
                            )],
                        })
                    }
                    Dragging::Handle(drag) => {
                        // Shift turns a ring finely.
                        let at = gizmo::Pointer::on(screen, pointer, shift);
                        // The mouse still says which way a typed amount goes.
                        let values = drag.update_all(at, &snap);
                        match typed {
                            Some(amount) => drag.exact(amount),
                            None => values,
                        }
                        .map(|mut parts| {
                            // An Attachment is placed by its offset on its part.
                            crate::constraints::localize(world, &mut parts);
                            drop_free_sizes(world, &mut parts);
                            DragEdit {
                                kind: DragKind::of(drag.handle),
                                parts,
                            }
                        })
                    }
                    Dragging::Body(place, others) => {
                        place.update(world, assets, ray, &snap).map(|position| {
                            let start = place.start;
                            let mut moved = position
                                .as_vector3()
                                .map_or(Vec3::ZERO, |p| Vec3::new(p.x, p.y, p.z) - start);
                            if let Some(amount) = typed {
                                moved = exact::along(moved, amount);
                                if let Some(report) = place.report.as_deref_mut() {
                                    report.moved = moved;
                                    report.link = None;
                                    report.guides.clear();
                                }
                            }
                            let vector = |at: Vec3| {
                                Value::Vector3(axcenity_core::Vector3::new(at.x, at.y, at.z))
                            };
                            let mut parts: PartValues = others
                                .iter()
                                .map(|&(id, at)| (id, vec![("Position", vector(at + moved))]))
                                .collect();
                            parts.push((place.part, vec![("Position", vector(start + moved))]));
                            crate::constraints::localize(world, &mut parts);
                            DragEdit {
                                kind: DragKind::Move,
                                parts,
                            }
                        })
                    }
                    Dragging::Icon(drag, others) => drag.update(ray, &snap).map(|at| {
                        let mut moved = at - drag.start;
                        if let Some(amount) = typed {
                            moved = exact::along(moved, amount);
                        }
                        let at = drag.start + moved;
                        drag.report = Some(Box::new(snapping::points::DragReport::new(
                            drag.start,
                            moved,
                            None,
                            Vec::new(),
                            None,
                        )));
                        let value = |at: Vec3| {
                            Value::Vector3(axcenity_core::Vector3::new(at.x, at.y, at.z))
                        };
                        let mut parts: PartValues = others
                            .iter()
                            .map(|&(id, from)| (id, vec![("Position", value(from + moved))]))
                            .collect();
                        parts.push((drag.id, vec![("Position", value(at))]));
                        crate::constraints::localize(world, &mut parts);
                        DragEdit {
                            kind: DragKind::Move,
                            parts,
                        }
                    }),
                    Dragging::Ui(drag) => {
                        input.ui_edit = Some(drag.update(
                            pointer,
                            ui_scene.pixels_per_point,
                            world,
                            &ui_scene.layout.elements,
                            ui_scene.viewport,
                        ));
                        None
                    }
                };
                if enter {
                    // Kept as typed: this frame's change is the last.
                    if let Some(dragging) = &self.drag {
                        self.exact.last = exact::finished(dragging);
                    }
                    self.exact.typed.clear();
                    self.drag = None;
                    input.released = true;
                    input.copy = copies;
                }
            }
        }
        input.shapes = shapes;
        input.pivot_indicator = pivot_indicator;
        input
    }

    /// Follows the left button for grabbing a part by its body: held from a
    /// left press egui reported until it's let go, the window loses focus,
    /// or the right or middle button goes down (to look or pan).
    pub(super) fn track_left_press(&mut self, ui: &egui::Ui) -> LeftPress {
        let (pressed, down, other_pressed, other_down, focused, escape) = ui.input(|input| {
            let pointer = &input.pointer;
            (
                pointer.primary_pressed(),
                pointer.primary_down(),
                pointer.button_pressed(egui::PointerButton::Secondary)
                    || pointer.button_pressed(egui::PointerButton::Middle),
                pointer.secondary_down() || pointer.middle_down(),
                input.focused,
                input.key_pressed(egui::Key::Escape),
            )
        });
        if pressed && !other_down {
            self.left_press = true;
        }
        if !down || !focused || other_pressed {
            self.left_press = false;
        }
        LeftPress {
            only_left: self.left_press && !other_down && !self.looking,
            cancel: escape,
            focused,
        }
    }

    /// A station's parts are picked by their boxes, and its platforms'
    /// box spans the track and stands taller than a train in it: a click
    /// on a train at a station picked the station (2026-12-30 walk). A
    /// click on a station's part that meets a line's train under it picks
    /// the train.
    pub(crate) fn train_in_station(
        &self,
        world: &World,
        ray: axcenity_scene::Ray,
        hit: axcenity_scene::Hit,
        skip: impl Fn(InstanceId) -> bool,
    ) -> axcenity_scene::Hit {
        let made_by = |id: InstanceId, class: ClassName| {
            axcenity_core::spline::generator_of(world, id)
                .and_then(|maker| world.get(maker))
                .is_some_and(|maker| maker.class() == class)
        };
        if !made_by(hit.part, ClassName::Station) {
            return hit;
        }
        super::section::pick_kept(world, ray, self.section, |id| {
            skip(id) || made_by(id, ClassName::Station)
        })
        // A train, not a line's sign on the platform.
        .filter(|under| {
            made_by(under.part, ClassName::TransitLine)
                && line_train_model(world, under.part).is_some()
        })
        .unwrap_or(hit)
    }

    /// If this frame has a plain left click (not the end of a drag, and not
    /// Alt for orbiting), the UI element or part under the mouse.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn clicked_part(
        &self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        assets: &Assets,
        ui_scene: &UiScene,
        lights: &[(LightMarker, egui::Pos2)],
    ) -> Option<Clicked> {
        if !response.clicked() || ui.input(|input| input.modifiers.alt) {
            return None;
        }
        let pointer = response.interact_pointer_pos()?;
        let modifiers = ui.input(|input| input.modifiers);
        let mut at = None;
        let mut plant = None;
        let mut scattered = None;
        // With the box filter's "Clicks skip the kinds that are off", a
        // click goes through those to what's behind (`box_filter.rs`).
        let skipped = |id: InstanceId| {
            let shown = axcenity_core::spline::generator_of(world, id).unwrap_or(id);
            let shown = character_model_of(world, shown).unwrap_or(shown);
            self.box_filter.skips_click(world, shown)
        };
        Some(Clicked {
            part: ui_scene
                .hit(pointer)
                .or_else(|| {
                    light_at(lights, pointer)
                        .filter(|id| !self.unpickable(world, *id) && !skipped(*id))
                })
                .or_else(|| {
                    let ray = screen.ray(pointer);
                    let hit = super::section::pick_kept(world, ray, self.section, |id| {
                        self.unpickable(world, id) || skipped(id)
                    })
                    .map(|hit| {
                        self.train_in_station(world, ray, hit, |id| {
                            self.unpickable(world, id) || skipped(id)
                        })
                    });
                    // A flat sketch's shape, on or in front of what's hit.
                    let sketch = super::pull::flat_sketch_under(world, ray)
                        .filter(|(d, _)| hit.is_none_or(|hit| *d <= hit.distance + 0.01))
                        .map(|(_, sketch)| sketch)
                        .filter(|sketch| !skipped(*sketch));
                    if sketch.is_none() {
                        at = hit.map(|hit| ray.origin + ray.direction * hit.distance);
                    }
                    // A tree, bush, rock or prop on a terrain in front of
                    // what's hit selects that plant.
                    if sketch.is_none()
                        && let Some(found) = self.plant_at(world, assets, screen, pointer)
                    {
                        plant = Some(found.plant);
                        at = Some(ray.at(found.distance));
                        return None;
                    }
                    // One tree of a tree line or scatter selects that tree.
                    if sketch.is_none()
                        && let Some(hit) = hit
                        && super::scatter_of(world, hit.part).is_some()
                    {
                        scattered = Some(hit.part);
                        return None;
                    }
                    sketch.or(hit.map(|hit| hit.part))
                })
                // A road's piece or a scattered tree selects what made it,
                // an older road's (a SplineMesh's) the Spline it follows;
                // a line's train, that train, not the line making it, so
                // its card says what it is (`app/transit_train_card.rs`).
                .map(|id| {
                    line_train_model(world, id)
                        .unwrap_or_else(|| crate::splines::drawn_of(world, id))
                })
                // Clicking a character rig's sub-part selects the unified
                // Character Model unless Ctrl/Cmd is held to drill in.
                .map(|id| {
                    if modifiers.command {
                        id
                    } else {
                        character_model_of(world, id).unwrap_or(id)
                    }
                }),
            plant,
            scattered,
            modifiers,
            keep_group: false,
            at,
        })
    }

    pub(super) fn handle_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        view_height: f32,
        character: bool,
        wheel_taken: bool,
    ) {
        let ctx = ui.ctx();
        // Read this *before* `ui.input`: egui locks its context while the
        // `ui.input` closure runs, and `drag_delta` takes the same lock, so
        // calling it inside the closure waits for itself forever (a deadlock).
        let drag = response.drag_delta();
        let (motion, mut scroll, mut wheel, alt, shift, seconds, focused, time) =
            ui.input(|input| {
                // Key presses and releases, by key position rather than by
                // letter, so WASD sits in the same place on AZERTY keyboards.
                for event in &input.events {
                    if let egui::Event::Key {
                        key,
                        physical_key,
                        pressed,
                        ..
                    } = event
                    {
                        set_move_key(&mut self.keys, physical_key.unwrap_or(*key), *pressed);
                    }
                }
                (
                    // Raw mouse movement keeps coming while the cursor is held
                    // still; it's missing on some platforms, so fall back to the drag.
                    input.pointer.motion().unwrap_or(drag),
                    input.smooth_scroll_delta.y,
                    // The wheel without egui's smoothing, so each notch is
                    // exactly one speed step. egui turns Shift+wheel into
                    // sideways scrolling (and macOS already does), so add both.
                    {
                        let raw = crate::wheel::raw(input);
                        raw.x + raw.y
                    },
                    // Ctrl+Alt+left-drag draws a selection box instead.
                    input.modifiers.alt
                        && !box_select::starts_box(input.modifiers)
                        && self.box_drag.is_none(),
                    input.modifiers.shift,
                    input.stable_dt.min(MAX_FRAME_SECONDS),
                    input.focused,
                    input.time,
                )
            });
        // The wheel scrolled a ScrollingFrame instead.
        if wheel_taken {
            scroll = 0.0;
            wheel = 0.0;
        }
        // Key releases aren't reported while another window has focus, so
        // let go of everything to avoid the camera drifting on its own.
        if !focused {
            self.keys = MoveKeys::default();
        }
        self.keys.slow = shift;

        let looking = response.dragged_by(egui::PointerButton::Secondary);
        if looking != self.looking {
            self.looking = looking;
            capture_mouse(ctx, looking);
        }
        // A character controller owns the view. Look and the wheel's zoom
        // are applied on the next character step; the fly camera stays
        // where Stop will find it.
        if character {
            if looking {
                self.character_look.0 += motion.x;
                self.character_look.1 += motion.y;
            }
            if response.hovered() || looking {
                self.character_zoom += wheel / POINTS_PER_NOTCH;
            }
            return;
        }
        if looking {
            self.camera.look(motion.x, motion.y);
        } else if alt
            && self.spline_drag.is_none()
            && response.dragged_by(egui::PointerButton::Primary)
        {
            self.camera.orbit(motion.x, motion.y);
        } else if response.dragged_by(egui::PointerButton::Middle) {
            self.camera.pan(drag.x, drag.y, view_height);
        }
        // While flying (right button held) or holding Shift, the wheel sets
        // the flying speed, like Unity and Godot. Otherwise it zooms.
        let over_viewport = response.contains_pointer() || looking;
        if over_viewport && (looking || shift) {
            if wheel != 0.0 {
                self.camera.change_speed(wheel / POINTS_PER_NOTCH);
                self.speed_changed_at = Some(time);
            }
        } else if response.hovered() && scroll != 0.0 {
            self.camera.zoom(scroll * ZOOM_PER_POINT);
        }

        // Keys fly the camera while the mouse is over the viewport, unless
        // some text box is taking the typing.
        let flying = (response.contains_pointer() || looking) && !ctx.egui_wants_keyboard_input();
        let keys = &self.keys;
        let moving = keys.forward || keys.back || keys.left || keys.right || keys.up || keys.down;
        if flying && moving {
            self.camera.update(keys, seconds);
            // egui only redraws when something happens, and holding a key
            // down isn't an event, so ask for the next frame.
            ctx.request_repaint();
        }
    }
}

/// The boxes of `moving` that have a size (not lights or emitters standing
/// free), so a body drag can treat them as one.
fn moving_boxes(world: &World, moving: &[InstanceId]) -> Vec<snapping::Obb> {
    moving
        .iter()
        .filter_map(|&id| Pose::of(world.get(id)?))
        .filter(|pose| pose.size.length_squared() > 0.0)
        .map(snapping::Obb::of)
        .collect()
}

/// Whether the handles act on one Spline point alone.
fn lone_point(world: &World, parts: &[(InstanceId, Pose)]) -> bool {
    parts.len() == 1 && parts_are_points(world, parts)
}

/// Whether the handles act only on Spline points.
fn parts_are_points(world: &World, parts: &[(InstanceId, Pose)]) -> bool {
    !parts.is_empty()
        && parts
            .iter()
            .all(|(id, _)| world.get(*id).map(|i| i.class()) == Some(ClassName::SplinePoint))
}

/// The train or bus (the "Train N" or "Bus N" Model a TransitLine makes)
/// that `id` is part of, if it's part of one.
pub(crate) fn line_train_model(world: &World, id: InstanceId) -> Option<InstanceId> {
    let mut at = Some(id);
    while let Some(current) = at {
        let instance = world.get(current)?;
        let parent = instance.parent();
        if instance.class() == ClassName::Model
            && (instance.name().starts_with("Train ") || instance.name().starts_with("Bus "))
            && parent
                .and_then(|p| world.get(p))
                .is_some_and(|p| p.class() == ClassName::TransitLine)
        {
            return Some(current);
        }
        at = parent;
    }
    None
}
