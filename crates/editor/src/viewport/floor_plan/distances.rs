//! Distances on a selected wall, door or window that you click and type
//! into, so it moves to an exact spot (building tools plan, step 6).
//!
//! - **A door, window or opening** selected shows how far each side of
//!   its hole is from the nearest stop along its wall: the wall's end (a
//!   corner), a wall joined partway along it (a T), or another opening's
//!   side. Typing a new distance slides it along its wall ("Move
//!   Window"), kept inside the room its wall has for it.
//! - **A wall** selected shows how far it is from the nearest wall
//!   parallel to it on each side, where the two run side by side.
//!   Typing a new distance moves the wall square to itself, toward or
//!   away from the other; the walls joined to its ends follow ("Move
//!   Wall").
//!
//! Distances run between wall centre lines, as wall lengths do. Click a
//! distance's box and type; Enter uses it, Escape or a click elsewhere
//! forgets it. [`layout`] works out where every box goes on screen, for
//! both the clicks ([`super::PlanInput`]'s Select input) and [`paint`].

use axcenity_core::InstanceId;
use axcenity_procedural::floor_plan::{JOIN, Plan, Wall};
use axcenity_render::glam::Vec2;
use eframe::egui;

use super::typed_line;
use super::{PlanAction, length_text};
use crate::screen::Screen;

/// How high over the ground the distances are drawn.
const LIFT: f32 = 0.05;
/// The distances' colour: the corner angles' and lengths' yellow, so
/// everything you can click and type into looks alike.
const COLOR: egui::Color32 = egui::Color32::from_rgb(255, 210, 90);
/// How far out from a wall's centre line, past its face, an opening's
/// distances are drawn, so they don't sit on the wall.
const OUT: f32 = 0.6;
/// The farthest a parallel wall can be and still show its distance.
const FARTHEST: f32 = 60.0;
/// How nearly two walls must point the same way to count as parallel
/// (the sine of the angle between them).
const PARALLEL: f32 = 0.01;
/// The least two parallel walls must run side by side to show a
/// distance between them.
const SIDE_BY_SIDE: f32 = 0.1;

/// Which distance a box shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    /// From the stop before an opening (toward its wall's Start) to it.
    Before(InstanceId),
    /// From an opening to the stop after it.
    After(InstanceId),
    /// From the wall `wall` to the parallel wall `other`.
    Apart { wall: InstanceId, other: InstanceId },
}

/// One distance: where it runs on the plan and how long it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Distance {
    pub gap: Gap,
    pub from: Vec2,
    pub to: Vec2,
    pub length: f32,
}

/// The distances of the one wall or opening `selected`.
pub fn distances(plan: &Plan, selected: InstanceId) -> Vec<Distance> {
    if let Some(opening) = plan.openings.iter().find(|o| o.id == selected) {
        return opening_distances(plan, opening.id).unwrap_or_default();
    }
    match plan.walls.iter().find(|w| w.id == selected) {
        Some(wall) => wall_distances(plan, wall),
        None => Vec::new(),
    }
}

/// Where along `wall` an opening's sides can be measured from: its ends,
/// walls joined partway along it, and the sides of its other openings.
fn stops(plan: &Plan, wall: &Wall, leave_out: InstanceId) -> Vec<f32> {
    let length = wall.length();
    let way = wall.direction();
    let mut stops = vec![0.0, length];
    for other in plan.walls.iter().filter(|o| o.id != wall.id) {
        for end in [other.start, other.end] {
            let along = (end - wall.start).dot(way);
            let off = (end - wall.start).perp_dot(way).abs();
            if off <= JOIN && along > JOIN && along < length - JOIN {
                stops.push(along);
            }
        }
    }
    for opening in plan
        .openings
        .iter()
        .filter(|o| o.wall == Some(wall.id) && o.id != leave_out)
    {
        if let Some(hole) = plan.hole(opening) {
            stops.extend([hole.from, hole.to]);
        }
    }
    stops
}

fn opening_distances(plan: &Plan, id: InstanceId) -> Option<Vec<Distance>> {
    let opening = plan.openings.iter().find(|o| o.id == id)?;
    let wall = plan.walls.iter().find(|w| Some(w.id) == opening.wall)?;
    let hole = plan.hole(opening)?;
    let stops = stops(plan, wall, id);
    let before = stops
        .iter()
        .copied()
        .filter(|&s| s <= hole.from + 1e-3)
        .fold(0.0, f32::max);
    let after = stops
        .iter()
        .copied()
        .filter(|&s| s >= hole.to - 1e-3)
        .fold(wall.length(), f32::min);
    let at = |along: f32| wall.start + wall.direction() * along;
    Some(vec![
        Distance {
            gap: Gap::Before(id),
            from: at(before),
            to: at(hole.from),
            length: (hole.from - before).max(0.0),
        },
        Distance {
            gap: Gap::After(id),
            from: at(hole.to),
            to: at(after),
            length: (after - hole.to).max(0.0),
        },
    ])
}

fn wall_distances(plan: &Plan, wall: &Wall) -> Vec<Distance> {
    let length = wall.length();
    if length < JOIN {
        return Vec::new();
    }
    let way = wall.direction();
    let across = way.perp();
    // The nearest on each side: (how far, which way, where along).
    let mut nearest: [Option<(f32, InstanceId, f32)>; 2] = [None, None];
    for other in plan.walls.iter().filter(|o| o.id != wall.id) {
        let other_way = other.direction();
        if other.length() < JOIN || other_way.perp_dot(way).abs() > PARALLEL {
            continue;
        }
        let (a, b) = (
            (other.start - wall.start).dot(way),
            (other.end - wall.start).dot(way),
        );
        let (first, last) = (a.min(b).max(0.0), a.max(b).min(length));
        if last - first < SIDE_BY_SIDE {
            continue;
        }
        let apart = (other.start - wall.start).dot(across);
        if apart.abs() <= JOIN || apart.abs() > FARTHEST {
            continue;
        }
        let side = usize::from(apart < 0.0);
        if nearest[side].is_none_or(|(d, _, _)| apart.abs() < d.abs()) {
            // A third of the way along where they run side by side, clear
            // of the wall's own length at its middle.
            nearest[side] = Some((apart, other.id, first + (last - first) / 3.0));
        }
    }
    nearest
        .into_iter()
        .flatten()
        .map(|(apart, other, along)| {
            let from = wall.start + way * along;
            Distance {
                gap: Gap::Apart {
                    wall: wall.id,
                    other,
                },
                from,
                to: from + across * apart,
                length: apart.abs(),
            }
        })
        .collect()
}

/// What typing `length` into `distance`'s box changes.
pub fn change(plan: &Plan, distance: &Distance, length: f32) -> Option<PlanAction> {
    let by = length - distance.length;
    match distance.gap {
        Gap::Before(id) | Gap::After(id) => {
            let opening = plan.openings.iter().find(|o| o.id == id)?;
            let hole = plan.hole(opening)?;
            let (first, last) = plan.opening_room(opening)?;
            let half = (hole.to - hole.from) / 2.0;
            let middle = (hole.from + hole.to) / 2.0;
            let moved = if matches!(distance.gap, Gap::Before(_)) {
                middle + by
            } else {
                middle - by
            };
            Some(PlanAction::MoveOpening {
                opening: id,
                offset: moved.clamp(first + half, last - half),
            })
        }
        Gap::Apart { wall, .. } => {
            let wall = plan.walls.iter().find(|w| w.id == wall)?;
            // Away from the other wall by what the distance grows.
            let away = (distance.from - distance.to).try_normalize()?;
            let by = away * by;
            let ends = |at: Vec2| {
                (
                    super::ends_at(plan, at)
                        .into_iter()
                        .map(move |end| (end, at + by)),
                    super::stair_ends_at(plan, at)
                        .into_iter()
                        .map(move |end| (end, at + by)),
                )
            };
            let (start_walls, start_others) = ends(wall.start);
            let (end_walls, end_others) = ends(wall.end);
            Some(PlanAction::SetPoints {
                walls: start_walls.chain(end_walls).collect(),
                others: start_others.chain(end_others).collect(),
                label: "Move Wall",
            })
        }
    }
}

/// The distances' typing and what a click would pick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DistanceEdit {
    /// A distance being typed, and into which box.
    pub typing: Option<(Gap, String)>,
    /// The box under the mouse.
    pub hot: Option<Gap>,
}

/// A distance, where it goes on screen.
pub struct DistanceBox {
    pub distance: Distance,
    /// Its line's ends on screen.
    pub line: [egui::Pos2; 2],
    pub rect: egui::Rect,
    pub galley: std::sync::Arc<egui::Galley>,
}

/// Where the distances of the one wall or opening in `selection` go on
/// screen (none for anything else, or more than one thing).
pub fn layout(
    painter: &egui::Painter,
    screen: &Screen,
    plan: &Plan,
    selection: &[InstanceId],
    edit: &DistanceEdit,
) -> Vec<DistanceBox> {
    let [selected] = selection else {
        return Vec::new();
    };
    let shift = outward(plan, *selected);
    let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
    distances(plan, *selected)
        .into_iter()
        .filter_map(|distance| {
            let line = screen.line(
                plan.to_world(distance.from + shift, LIFT),
                plan.to_world(distance.to + shift, LIFT),
            )?;
            let text = match &edit.typing {
                // A plain bar for the caret: "▏" isn't in the editor's font.
                Some((gap, typed)) if *gap == distance.gap => format!("{typed}| ⏎"),
                _ => length_text(distance.length),
            };
            let galley = painter.layout_no_wrap(text, font.clone(), egui::Color32::WHITE);
            let rect = egui::Rect::from_center_size(
                line[0].lerp(line[1], 0.5),
                galley.size() + egui::vec2(8.0, 4.0),
            );
            Some(DistanceBox {
                distance,
                line,
                rect,
                galley,
            })
        })
        .collect()
}

/// How far an opening's distances are drawn off its wall's centre line:
/// out past the face away from the middle of the plan, as plans draw
/// dimensions outside the walls. Nothing for a wall's own distances,
/// which run across from it.
fn outward(plan: &Plan, selected: InstanceId) -> Vec2 {
    let Some(wall) = plan
        .openings
        .iter()
        .find(|o| o.id == selected)
        .and_then(|o| plan.walls.iter().find(|w| Some(w.id) == o.wall))
    else {
        return Vec2::ZERO;
    };
    let middle = plan
        .walls
        .iter()
        .map(|w| (w.start + w.end) / 2.0)
        .sum::<Vec2>()
        / plan.walls.len().max(1) as f32;
    let across = wall.direction().perp();
    let side = if (wall.start - middle).dot(across) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    across * side * (wall.thickness / 2.0 + OUT)
}

/// The box under `pointer`.
pub fn under(boxes: &[DistanceBox], pointer: egui::Pos2) -> Option<Gap> {
    boxes
        .iter()
        .find(|b| b.rect.expand(2.0).contains(pointer))
        .map(|b| b.distance.gap)
}

/// Draws each distance as a dimension line with a tick at each end and
/// its length in a box on it, the one typed into or under the mouse
/// outlined more strongly.
pub fn paint(painter: &egui::Painter, boxes: &[DistanceBox], edit: &DistanceEdit) {
    for b in boxes {
        let [a, z] = b.line;
        let stroke = egui::Stroke::new(1.5, COLOR);
        painter.line_segment([a, z], stroke);
        let tick = (z - a).normalized().rot90() * 6.0;
        for end in [a, z] {
            painter.line_segment([end - tick, end + tick], stroke);
        }
        let strong = edit.typing.as_ref().is_some_and(|t| t.0 == b.distance.gap)
            || edit.hot == Some(b.distance.gap);
        painter.rect_filled(b.rect, 3.0, egui::Color32::from_black_alpha(190));
        painter.rect_stroke(
            b.rect,
            3.0,
            egui::Stroke::new(if strong { 2.0 } else { 1.0 }, COLOR),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            b.rect.min + egui::vec2(4.0, 2.0),
            b.galley.clone(),
            egui::Color32::WHITE,
        );
    }
}

impl super::PlanInput {
    /// The Select tool's clicks and typing on a selected wall's or
    /// opening's distances, or `None` to leave them to the rest of Select.
    pub(super) fn distance_input(
        &mut self,
        ui: &egui::Ui,
        screen: &Screen,
        plan: &Plan,
        selection: &[InstanceId],
        over: Option<egui::Pos2>,
        pressed: bool,
    ) -> Option<(Option<PlanAction>, bool)> {
        self.distances.hot = None;
        let boxes = if self.point.is_none() {
            layout(ui.painter(), screen, plan, selection, &self.distances)
        } else {
            Vec::new()
        };
        let find = |gap: Gap| boxes.iter().find(|b| b.distance.gap == gap);
        if let Some((gap, mut typed)) = self.distances.typing.take() {
            let shown = find(gap)?;
            typed_line::take_typing(ui, &mut typed);
            let key = |key| ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
            if key(egui::Key::Escape) {
                return Some((None, true));
            }
            if key(egui::Key::Enter) {
                let action = typed_line::length_of(&typed)
                    .and_then(|length| change(plan, &shown.distance, length));
                return Some((action, true));
            }
            // A press anywhere but its box lets it go.
            if !(pressed && over.is_some_and(|pointer| under(&boxes, pointer) != Some(gap))) {
                self.distances.typing = Some((gap, typed));
                return Some((None, true));
            }
        }
        let pointer = over?;
        let gap = under(&boxes, pointer)?;
        if pressed {
            self.distances.typing = Some((gap, String::new()));
            return Some((None, true));
        }
        self.distances.hot = Some(gap);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{add_wall, add_window, button, frame_on, screen, setup};
    use super::super::{PlanInput, PlanTool};
    use super::*;
    use axcenity_core::{Value, World};

    fn plan_of(world: &World, plan: InstanceId) -> Plan {
        Plan::of(world, plan).unwrap()
    }

    /// A window 2 wide on `wall`, its middle `offset` along it.
    fn window_on(world: &mut World, plan: InstanceId, wall: InstanceId, offset: f32) -> InstanceId {
        let window = add_window(world, plan, wall, offset);
        world
            .set_property(window, "Width", Value::Number(2.0))
            .unwrap();
        window
    }

    /// A 10 × 6 room with a wall across it at x = 4.
    fn room(world: &mut World, plan: InstanceId) -> [InstanceId; 5] {
        [
            add_wall(world, plan, Vec2::ZERO, Vec2::new(10.0, 0.0)),
            add_wall(world, plan, Vec2::new(10.0, 0.0), Vec2::new(10.0, 6.0)),
            add_wall(world, plan, Vec2::new(10.0, 6.0), Vec2::new(0.0, 6.0)),
            add_wall(world, plan, Vec2::new(0.0, 6.0), Vec2::ZERO),
            add_wall(world, plan, Vec2::new(4.0, 0.0), Vec2::new(4.0, 6.0)),
        ]
    }

    #[test]
    fn a_window_measures_to_the_nearest_corner_or_wall_on_each_side() {
        let (_, mut world, plan) = setup();
        let [front, ..] = room(&mut world, plan);
        // 2 wide at 7: from 6 to 8, between the T at 4 and
        // the corner at 10.
        let window = window_on(&mut world, plan, front, 7.0);
        let shown = distances(&plan_of(&world, plan), window);
        let lengths: Vec<f32> = shown.iter().map(|d| d.length).collect();
        assert_eq!(shown[0].gap, Gap::Before(window));
        assert!((lengths[0] - 2.0).abs() < 1e-3, "{lengths:?}");
        assert!((lengths[1] - 2.0).abs() < 1e-3, "{lengths:?}");

        // Another window between them is the nearer stop.
        let near = add_window(&mut world, plan, front, 8.7);
        world
            .set_property(near, "Width", Value::Number(1.0))
            .unwrap();
        let world_plan = plan_of(&world, plan);
        let hole = world_plan
            .hole(world_plan.openings.iter().find(|o| o.id == near).unwrap())
            .unwrap();
        let after = &distances(&world_plan, window)[1];
        assert!(hole.from > 8.0 && hole.from < 9.0, "{hole:?}");
        assert!((after.length - (hole.from - 8.0)).abs() < 1e-3, "{after:?}");
    }

    #[test]
    fn a_typed_distance_slides_the_window_along_its_wall() {
        let (_, mut world, plan) = setup();
        let [front, ..] = room(&mut world, plan);
        let window = window_on(&mut world, plan, front, 7.0);
        let p = plan_of(&world, plan);
        let shown = distances(&p, window);
        assert_eq!(
            change(&p, &shown[0], 0.5),
            Some(PlanAction::MoveOpening {
                opening: window,
                offset: 5.5
            })
        );
        assert_eq!(
            change(&p, &shown[1], 1.0),
            Some(PlanAction::MoveOpening {
                opening: window,
                offset: 8.0
            })
        );
    }

    #[test]
    fn a_wall_measures_to_the_nearest_parallel_wall_each_side_and_moves_to_a_typed_one() {
        let (_, mut world, plan) = setup();
        let [_, right, _, left, middle] = room(&mut world, plan);
        let p = plan_of(&world, plan);
        let shown = distances(&p, middle);
        let mut apart: Vec<(InstanceId, f32)> = shown
            .iter()
            .map(|d| match d.gap {
                Gap::Apart { other, .. } => (other, d.length),
                gap => panic!("{gap:?}"),
            })
            .collect();
        apart.sort_by(|a, b| a.1.total_cmp(&b.1));
        assert_eq!(apart, vec![(left, 4.0), (right, 6.0)]);

        // 3 from the left wall: the middle wall moves 1 toward it, and the
        // front and back walls' ends there with it.
        let to_left = shown
            .iter()
            .find(|d| {
                d.gap
                    == Gap::Apart {
                        wall: middle,
                        other: left,
                    }
            })
            .unwrap();
        let Some(PlanAction::SetPoints { walls, label, .. }) = change(&p, to_left, 3.0) else {
            panic!();
        };
        assert_eq!(label, "Move Wall");
        assert_eq!(walls.len(), 2, "the T's ends are on the walls' middles");
        for (_, to) in &walls {
            assert!((to.x - 3.0).abs() < 1e-4, "{walls:?}");
        }
    }

    #[test]
    fn clicking_a_distance_and_typing_moves_the_window() {
        let (ctx, mut world, plan) = setup();
        let [front, ..] = room(&mut world, plan);
        let window = window_on(&mut world, plan, front, 7.0);
        let mut input = PlanInput {
            tool: PlanTool::Select,
            ..PlanInput::default()
        };
        let selection = [window];
        let on = (&screen(), &selection[..]);
        let mut boxes = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            boxes = layout(
                ui.painter(),
                &screen(),
                &plan_of(&world, plan),
                &selection,
                &input.distances,
            )
            .into_iter()
            .map(|b| (b.distance.gap, b.rect.center()))
            .collect();
        });
        out.textures_delta.clear();
        let (_, at) = boxes[0];
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![button(at, true)],
            vec![button(at, false)],
        ] {
            frame_on(&ctx, on, &mut input, &world, plan, events);
        }
        assert_eq!(
            input.distances.typing,
            Some((Gap::Before(window), String::new()))
        );
        assert!(
            input.takes_keys(),
            "the editor's shortcuts leave it the keys"
        );
        frame_on(
            &ctx,
            on,
            &mut input,
            &world,
            plan,
            vec![egui::Event::Text("1".into())],
        );
        let (action, _) = frame_on(
            &ctx,
            on,
            &mut input,
            &world,
            plan,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
        assert_eq!(
            action,
            Some(PlanAction::MoveOpening {
                opening: window,
                offset: 6.0
            })
        );
        assert_eq!(input.distances.typing, None);
    }

    /// Pictures of a selected window's and wall's distances, one being
    /// typed into, saved when AXCENITY_SNAPSHOTS names a folder.
    #[test]
    fn pictures_of_distances() {
        use axcenity_render::glam::Vec3;
        let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
            return;
        };
        let folder = std::path::PathBuf::from(folder);
        let size = egui::vec2(900.0, 560.0);
        let camera = axcenity_render::Camera {
            position: Vec3::new(5.0, 16.0, 15.0),
            look_at: Vec3::new(5.0, 0.0, 3.0),
            fov_y_degrees: 50.0,
        };
        let view = Screen::new(camera, egui::Rect::from_min_size(egui::Pos2::ZERO, size));
        // Name, which piece is selected (the window, else the middle
        // wall), and what's typed into its first distance.
        let shots = [
            ("plan-distances-window", true, None),
            ("plan-distances-window-typing", true, Some("1.5")),
            ("plan-distances-wall", false, None),
        ];
        for (name, on_window, typed) in shots {
            let (_, mut world, plan) = setup();
            let [front, _, _, _, middle] = room(&mut world, plan);
            let window = window_on(&mut world, plan, front, 7.0);
            let selection = [if on_window { window } else { middle }];
            let mut input = PlanInput {
                tool: PlanTool::Select,
                ..PlanInput::default()
            };
            if let Some(typed) = typed {
                let gap = distances(&plan_of(&world, plan), selection[0])[0].gap;
                input.distances.typing = Some((gap, typed.to_owned()));
            }
            let frames = vec![vec![egui::Event::PointerMoved(egui::pos2(40.0, 40.0))]; 3];
            crate::snapshot::snapshot(&folder.join(format!("{name}.png")), size, frames, |ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        let response =
                            ui.allocate_rect(ui.max_rect(), egui::Sense::click_and_drag());
                        ui.painter().rect_filled(
                            response.rect,
                            0.0,
                            egui::Color32::from_rgb(38, 42, 48),
                        );
                        input.input(ui, &response, &view, &world, Some(plan), &selection);
                        super::super::paint(
                            ui.painter(),
                            &view,
                            &world,
                            Some(plan),
                            &selection,
                            &input,
                        );
                    });
            });
        }
    }
}
