//! Placing what goes inside a building opens it (coordinator
//! 2026-12-29): while a tool that places something inside is in hand (the
//! Lighting tool's lights, and the Floor Plan tools listed in
//! [`EditorApp::places_inside`]), the building under the pointer is cut
//! away above the storey the pointer is on, as a floor plan drawing cuts
//! one ([`PLAN_CUT_METRES`] over its floor), so its rooms show and the
//! light lands on their floor, walls or ceiling rather than on the roof.
//! The cut is the view's section ([`EditorApp::set_section_height`]); a
//! section someone set themselves is left alone, and the view is put back
//! as it was when the tool is put down or the pointer leaves the
//! building. Clicks go through what's cut away (`viewport/section.rs`
//! `pick_kept`).
//!
//! The storey is the one the pointer is on: pointing at a house from
//! outside, the level whose walls it meets; over a cut-open house, the
//! level whose floor it meets, so the cut holds while the pointer moves
//! round the rooms. Over a roof it's the top storey.

use axcenity_core::{InstanceId, World};
use axcenity_locale::{tr, tr_args};
use axcenity_procedural::floor_plan::{Plan, plan_of};
use axcenity_scene::Ray;
use eframe::egui;

use super::sections::PLAN_CUT_METRES;
use super::*;
use crate::viewport::section::SectionCut;

/// The cut Placing inside made, and the view's section before it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct InsideCut {
    pub(crate) building: InstanceId,
    /// The building's floors' heights, lowest first.
    pub(crate) floors: Vec<f32>,
    /// Which of them it's cut over.
    pub(crate) storey: usize,
    /// Picked with Page Up or Down or the Floor menu: kept while the
    /// pointer stays on the building, wherever it points.
    pinned: bool,
    before: Option<SectionCut>,
}

impl InsideCut {
    /// The height it cuts at: [`PLAN_CUT_METRES`] over its floor.
    pub(crate) fn height(&self) -> f32 {
        over_floor(self.floors[self.storey])
    }
}

/// The height a storey whose floor is `floor` up is cut at.
fn over_floor(floor: f32) -> f32 {
    floor + PLAN_CUT_METRES * axcenity_core::units::UNITS_PER_METRE as f32
}

/// A storey's name: "Ground floor", "Upstairs" in a house of two, else
/// "Floor 2" and up.
pub(crate) fn floor_name(storey: usize, floors: usize) -> String {
    match storey {
        0 => tr("Ground floor").to_owned(),
        1 if floors == 2 => tr("Upstairs").to_owned(),
        _ => tr_args("Floor {number}", &[("number", &(storey + 1))]),
    }
}

impl EditorApp {
    /// Whether the tool in hand places something that goes inside a
    /// building: the Lighting tool, or a Floor Plan tool for lights and
    /// fixtures inside.
    pub(crate) fn places_inside(&self) -> bool {
        if self.playing() {
            return false;
        }
        self.tool == Tool::Lighting
    }

    /// Opens the building under the pointer while [`places_inside`], or
    /// puts the view back as it was. Once a frame, before the viewport.
    /// With the pointer off the Scene view (on a menu) the cut holds.
    pub(super) fn update_inside_cutaway(&mut self) {
        if !self.places_inside() {
            self.close_inside_cut();
            return;
        }
        let Some(ray) = self.viewport.pointer_ray else {
            self.show_inside_floor();
            return;
        };
        match inside_storey(&self.world, ray, self.section_cut()) {
            None => self.close_inside_cut(),
            Some((building, floors, storey)) => {
                // A floor picked by hand holds while on its building.
                let kept = self
                    .inside_cut
                    .as_ref()
                    .filter(|cut| cut.pinned && cut.building == building && cut.floors == floors)
                    .map(|cut| cut.storey);
                self.open_inside(building, floors, kept.unwrap_or(storey), kept.is_some());
            }
        }
        self.show_inside_floor();
    }

    /// Cuts `building` open over its floor `storey`, unless someone's own
    /// section is on.
    fn open_inside(&mut self, building: InstanceId, floors: Vec<f32>, storey: usize, pinned: bool) {
        let before = match &self.inside_cut {
            Some(cut) if self.section_cut() == Some(SectionCut::Below(cut.height())) => cut.before,
            // Someone's own section: theirs, not ours to change.
            _ if self.section_cut().is_some() => return,
            _ => None,
        };
        let cut = InsideCut {
            building,
            floors,
            storey,
            pinned,
            before,
        };
        self.set_section_height(Some(cut.height()));
        self.inside_cut = Some(cut);
    }

    /// Puts the view back as it was before the building was opened, unless
    /// someone changed the section meanwhile.
    pub(crate) fn close_inside_cut(&mut self) {
        if let Some(cut) = self.inside_cut.take()
            && self.section_cut() == Some(SectionCut::Below(cut.height()))
        {
            self.section = cut.before;
        }
        self.viewport.inside_floor = None;
    }

    /// The floor the house is opened to, by the pointer in the Scene view.
    fn show_inside_floor(&mut self) {
        self.viewport.inside_floor = self.inside_cut.as_ref().map(|cut| {
            tr_args(
                "{floor}: Page Up or Page Down for another floor",
                &[("floor", &floor_name(cut.storey, cut.floors.len()))],
            )
        });
    }

    /// Opens the house to the floor `step` up from the one it's open to
    /// (down when negative), and keeps it there while the pointer is on
    /// it.
    pub(crate) fn change_inside_floor(&mut self, step: i32) {
        let Some(cut) = &self.inside_cut else {
            return;
        };
        let storey = (cut.storey as i32 + step).clamp(0, cut.floors.len() as i32 - 1) as usize;
        self.pick_inside_floor(storey);
    }

    /// Opens the house to its floor `storey`, kept while the pointer is on
    /// it.
    fn pick_inside_floor(&mut self, storey: usize) {
        let Some(cut) = self.inside_cut.clone() else {
            return;
        };
        if storey >= cut.floors.len() {
            return;
        }
        self.open_inside(cut.building, cut.floors, storey, true);
        self.show_inside_floor();
    }

    /// Page Up and Page Down while a house is open: the floor above or
    /// below. Once a frame, before [`update_inside_cutaway`].
    pub(super) fn inside_cutaway_keys(&mut self, ctx: &egui::Context) {
        if self.inside_cut.is_none() || !self.places_inside() || ctx.egui_wants_keyboard_input() {
            return;
        }
        let step = ctx.input_mut(|input| {
            if input.consume_key(egui::Modifiers::NONE, egui::Key::PageUp) {
                Some(1)
            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::PageDown) {
                Some(-1)
            } else {
                None
            }
        });
        if let Some(step) = step {
            self.change_inside_floor(step);
        }
    }

    /// The Floor menu, where the Section menu goes, while a house is open:
    /// a button for each floor, the top first.
    pub(super) fn inside_floor_rows(&mut self, ui: &mut egui::Ui) {
        let Some(cut) = &self.inside_cut else {
            return;
        };
        let (count, open) = (cut.floors.len(), cut.storey);
        let mut picked = None;
        for storey in (0..count).rev() {
            if ui
                .selectable_label(storey == open, floor_name(storey, count))
                .clicked()
            {
                picked = Some(storey);
            }
        }
        ui.weak(tr("Page Up or Page Down: another floor."));
        if let Some(storey) = picked {
            self.pick_inside_floor(storey);
        }
    }
}

/// The building `ray` points at, its floors' heights (lowest first) and
/// which of them the ray is on: the highest at or under where it meets
/// the building. `cut` is how the view is cut now, which the ray goes
/// through first.
pub(crate) fn inside_storey(
    world: &World,
    ray: Ray,
    cut: Option<SectionCut>,
) -> Option<(InstanceId, Vec<f32>, usize)> {
    let hit = crate::viewport::section::pick_kept(world, ray, cut, |_| false)?;
    let point = ray.at(hit.distance);
    let root = building_of(world, plan_of_part(world, hit.part)?);
    let mut floors: Vec<f32> = std::iter::once(root)
        .chain(world.descendants(root))
        .filter_map(|id| Plan::of(world, id))
        .map(|plan| plan.settings.origin.y)
        .collect();
    floors.sort_by(f32::total_cmp);
    floors.dedup();
    // A hand's width of slack, for a point on a floor's top.
    let storey = floors
        .iter()
        .rposition(|&y| y <= point.y + 0.3)
        .unwrap_or(0);
    (!floors.is_empty()).then_some((root, floors, storey))
}

/// The FloorPlan a generated part (or a plan item's part) belongs to.
fn plan_of_part(world: &World, part: InstanceId) -> Option<InstanceId> {
    let mut id = part;
    for _ in 0..4 {
        if let Some(plan) = plan_of(world, id) {
            return Some(plan);
        }
        id = world.get(id)?.parent()?;
    }
    None
}

/// The ground floor's plan of the building `plan` is a level of.
fn building_of(world: &World, plan: InstanceId) -> InstanceId {
    super::style_pictures::root_of(world, plan)
}

#[cfg(test)]
mod tests {
    use axcenity_core::Vector3;
    use axcenity_render::glam::Vec3;

    use super::*;
    use crate::app::quick_houses::HOUSES;

    /// Where the view is cut over a floor `y` up.
    fn over(y: f32) -> f32 {
        y + PLAN_CUT_METRES * axcenity_core::units::UNITS_PER_METRE as f32
    }

    /// A Farmhouse (two storeys, its floors 2 and 13 up, its front along
    /// Z = 24) in the Workspace of a new editor, its parts made.
    fn farmhouse() -> EditorApp {
        let mut app = EditorApp::new(None);
        let index = HOUSES.iter().position(|h| h.name == "Farmhouse").unwrap();
        let root = HOUSES[index].make(&mut app.world, Vector3::new(0.0, 0.0, 0.0));
        let workspace = app.world.workspace();
        app.world.set_parent(root, Some(workspace)).unwrap();
        app.generate_frame();
        app
    }

    /// [`farmhouse`] in a copy of the floor plans sample (its own house
    /// deleted), for what needs a project: saving, opening, Play.
    fn farmhouse_in_a_project(test: &str) -> (EditorApp, std::path::PathBuf) {
        let folder = crate::app::tests::copy_of_example("floor-plans", test);
        let mut app = EditorApp::new(Some(&folder));
        let workspace = app.world.workspace();
        let old: Vec<InstanceId> = app.world.get(workspace).unwrap().children().to_vec();
        for id in old {
            if app.world.get(id).is_some_and(|i| i.name() == "House") {
                app.delete(id);
            }
        }
        let index = HOUSES.iter().position(|h| h.name == "Farmhouse").unwrap();
        let root = HOUSES[index].make(&mut app.world, Vector3::new(0.0, 0.0, 0.0));
        app.world.set_parent(root, Some(workspace)).unwrap();
        app.generate_frame();
        (app, folder)
    }

    /// Runs one egui frame in which `key` is pressed, and lets the house's
    /// floor keys read it.
    fn press_floor_key(app: &mut EditorApp, key: egui::Key) {
        let input = egui::RawInput {
            events: vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let _ = crate::theme::run(&egui::Context::default(), input, |ui| {
            let ctx = ui.ctx().clone();
            app.inside_cutaway_keys(&ctx);
        });
    }

    /// A ray from the street straight at the front wall, `y` up, between
    /// the windows.
    fn at_the_front(y: f32) -> Ray {
        Ray {
            origin: Vec3::new(13.0, y, 60.0),
            direction: Vec3::NEG_Z,
        }
    }

    #[test]
    fn the_lighting_tool_opens_the_storey_the_pointer_is_on_and_puts_the_view_back() {
        let mut app = farmhouse();
        app.tool = Tool::Lighting;
        // The upstairs wall: cut over the upstairs floor.
        app.viewport.pointer_ray = Some(at_the_front(18.0));
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(13.0))));
        // The ground floor's wall: down to it.
        app.viewport.pointer_ray = Some(at_the_front(6.0));
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(2.0))));
        // Down into the open rooms from above: on the ground floor's
        // floor, so it stays, and that's where a light would go.
        let down = Ray {
            origin: Vec3::new(10.0, 60.0, 12.0),
            direction: Vec3::NEG_Y,
        };
        app.viewport.pointer_ray = Some(down);
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(2.0))));
        let hit =
            crate::viewport::section::pick_kept(&app.world, down, app.section_cut(), |_| false)
                .expect("the floor inside");
        let y = down.at(hit.distance).y;
        // The floor's top: its level is 2 up and the boards on it.
        assert!((2.0..3.5).contains(&y), "landed at {y}, not on the floor");
        // Off the house: the view as it was.
        app.viewport.pointer_ray = Some(Ray {
            origin: Vec3::new(200.0, 10.0, 200.0),
            direction: Vec3::Y,
        });
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), None);
        // And with the tool put down.
        app.viewport.pointer_ray = Some(at_the_front(6.0));
        app.update_inside_cutaway();
        assert!(app.section_cut().is_some());
        app.tool = Tool::Select;
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), None);
    }

    #[test]
    fn page_up_and_down_open_the_floor_above_or_below_and_it_holds_on_the_house() {
        let mut app = farmhouse();
        app.tool = Tool::Lighting;
        app.viewport.pointer_ray = Some(at_the_front(6.0));
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(2.0))));
        assert_eq!(
            app.viewport.inside_floor.as_deref(),
            Some("Ground floor: Page Up or Page Down for another floor")
        );
        press_floor_key(&mut app, egui::Key::PageUp);
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(13.0))));
        // The pointer on the ground floor's wall: still upstairs.
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(13.0))));
        assert!(
            app.viewport
                .inside_floor
                .as_deref()
                .unwrap()
                .starts_with("Upstairs"),
            "{:?}",
            app.viewport.inside_floor
        );
        // No floor over the top one.
        press_floor_key(&mut app, egui::Key::PageUp);
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(13.0))));
        press_floor_key(&mut app, egui::Key::PageDown);
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(2.0))));
        // Off the house and back: the floor the pointer is on again.
        press_floor_key(&mut app, egui::Key::PageUp);
        app.viewport.pointer_ray = Some(Ray {
            origin: Vec3::new(200.0, 10.0, 200.0),
            direction: Vec3::Y,
        });
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), None);
        app.viewport.pointer_ray = Some(at_the_front(6.0));
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(2.0))));
        // On a menu (no pointer over the Scene view) it holds.
        app.viewport.pointer_ray = None;
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(over(2.0))));
    }

    #[test]
    fn floors_are_named_ground_floor_upstairs_or_by_number() {
        assert_eq!(floor_name(0, 1), "Ground floor");
        assert_eq!(floor_name(0, 2), "Ground floor");
        assert_eq!(floor_name(1, 2), "Upstairs");
        assert_eq!(floor_name(1, 3), "Floor 2");
        assert_eq!(floor_name(2, 3), "Floor 3");
    }

    #[test]
    fn the_house_closes_on_escape_on_opening_another_project_and_in_play() {
        let (mut app, folder) = farmhouse_in_a_project("inside-cutaway-closes");
        let open = |app: &mut EditorApp| {
            app.tool = Tool::Lighting;
            app.viewport.pointer_ray = Some(at_the_front(6.0));
            app.update_inside_cutaway();
            assert_eq!(app.section_cut(), Some(SectionCut::Below(over(2.0))));
        };
        // Escape puts the tool down, and the view is whole again.
        open(&mut app);
        crate::app::tests::press(&mut app, egui::Modifiers::NONE, egui::Key::Escape);
        assert_eq!(app.tool, Tool::Select);
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), None);
        // Saved while open: the cut is the view's, not the project's.
        open(&mut app);
        assert!(app.save(), "saved");
        let reopened = EditorApp::new(Some(&folder));
        assert_eq!(reopened.section_cut(), None, "a project opens whole");
        // Play: it closes as the game starts.
        app.play();
        assert!(app.playing());
        assert_eq!(app.section_cut(), None, "played whole");
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), None);
        app.stop();
        // Another project opened: closed, and the cut is not carried over.
        open(&mut app);
        app.open(&crate::app::tests::copy_of_example(
            "touched",
            "inside-cutaway-other",
        ));
        assert_eq!(app.section_cut(), None, "the next project opens whole");
        assert!(app.inside_cut.is_none());
    }

    #[test]
    fn a_section_someone_set_is_left_alone() {
        let mut app = farmhouse();
        app.set_section_height(Some(30.0));
        app.tool = Tool::Lighting;
        app.viewport.pointer_ray = Some(at_the_front(6.0));
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(30.0)));
        app.tool = Tool::Select;
        app.update_inside_cutaway();
        assert_eq!(app.section_cut(), Some(SectionCut::Below(30.0)));
    }
}

/// Pictures of a lamp being placed in a room of a Farmhouse, downstairs
/// and upstairs, the house cut open as the Lighting tool cuts it: run
/// with `AXCENITY_SNAPSHOTS` set to a folder (and a GPU, or lavapipe).
#[test]
#[ignore = "draws pictures"]
fn inside_cutaway_pictures() {
    use axcenity_render::glam::Vec3;

    use super::quick_houses::HOUSES;
    use super::style_pictures::{PreviewAssets, draw};
    use super::tests::copy_of_example;

    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let project = copy_of_example("floor-plans", "inside-cutaway-pictures");
    let size = (960, 600);
    let mut drawn = false;
    crate::snapshot::snapshot_rendered(
        &folder.join("inside-cutaway-sheet.png"),
        eframe::egui::vec2(200.0, 100.0),
        vec![Vec::new()],
        |_ui, render_state| {
            if drawn {
                return;
            }
            drawn = true;
            let mut renderer = axcenity_render::TextureRenderer::with_graphics(
                &render_state.device,
                &render_state.queue,
                size,
                axcenity_render::GraphicsSettings::default().without_ray_traced_effects(),
            );
            for (name, storey) in [("ground-floor", 0usize), ("upstairs", 1)] {
                let mut app = EditorApp::new(Some(&project));
                let workspace = app.world.workspace();
                let old: Vec<InstanceId> = app
                    .world
                    .get(workspace)
                    .unwrap()
                    .children()
                    .iter()
                    .copied()
                    .filter(|&c| app.world.get(c).unwrap().name() == "House")
                    .collect();
                for id in old {
                    app.delete(id);
                }
                let index = HOUSES.iter().position(|h| h.name == "Farmhouse").unwrap();
                app.insert_quick_house(index);
                app.generate_frame();
                let house = app
                    .world
                    .get(workspace)
                    .unwrap()
                    .children()
                    .iter()
                    .copied()
                    .find(|&c| app.world.get(c).unwrap().name().starts_with("Farmhouse"))
                    .expect("the Farmhouse");
                // Its floors, lowest first, and its parts' box.
                let mut floors: Vec<f32> = std::iter::once(house)
                    .chain(app.world.descendants(house))
                    .filter_map(|id| Plan::of(&app.world, id))
                    .map(|plan| plan.settings.origin.y)
                    .collect();
                floors.sort_by(f32::total_cmp);
                floors.dedup();
                let (low, high) = app
                    .world
                    .descendants(house)
                    .into_iter()
                    .filter_map(|id| match app.world.get(id)?.property("Position") {
                        Some(axcenity_core::Value::Vector3(p)) => Some(Vec3::new(p.x, p.y, p.z)),
                        _ => None,
                    })
                    .fold(
                        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                        |(lo, hi), p| (lo.min(p), hi.max(p)),
                    );
                let camera = app.viewport.render_camera();
                let eye = camera.position;
                let ray_to = |target: Vec3| Ray {
                    origin: eye,
                    direction: (target - eye).normalize(),
                };
                let floor = floors[storey.min(floors.len() - 1)];
                let middle = (low + high) / 2.0;
                app.tool = Tool::Lighting;
                // The pointer comes onto the house's front wall at this
                // storey, then moves into a room through the cut.
                let wall = Vec3::new(middle.x, floor + 5.0, middle.z);
                let toward = (eye - wall) * Vec3::new(1.0, 0.0, 1.0);
                let wall = wall + toward.normalize() * 12.0;
                app.viewport.pointer_ray = Some(ray_to(wall));
                app.update_inside_cutaway();
                let room = Vec3::new(middle.x, floor + 0.5, middle.z);
                let pointer = ray_to(room);
                app.viewport.pointer_ray = Some(pointer);
                app.update_inside_cutaway();
                let cut = app.section_cut().expect("the house cut open");
                let hit =
                    crate::viewport::section::pick_kept(&app.world, pointer, Some(cut), |_| false)
                        .expect("a room under the pointer");
                let drop = crate::viewport::LightDrop {
                    point: pointer.at(hit.distance),
                    normal: Some(hit.normal),
                };
                println!(
                    "{name}: floors {floors:?}, cut {cut:?}, lamp on {:?}",
                    drop.point
                );
                app.build.light = axcenity_core::ClassName::PointLight;
                app.place_light(drop);
                let (at, _) = crate::viewport::light_placement_under(
                    axcenity_core::ClassName::PointLight,
                    &drop,
                    Some(cut),
                );
                let mut assets = PreviewAssets::new(Some(project.clone()));
                let (mut list, _) = assets.picture_list(&mut app.world, camera);
                crate::viewport::section::cut_open(
                    &mut list,
                    cut,
                    &mut Default::default(),
                    &crate::viewport::section::whole_items(&app.world),
                );
                let pixels = draw(&mut renderer, &list).unwrap();
                let mut picture = image::RgbaImage::from_raw(size.0, size.1, pixels).unwrap();
                // The Scene view's overlay for the light under the
                // pointer (`viewport/light_place.rs`): a ring where it
                // lands, its reach laid on the floor, a line up to the
                // light's dot.
                let normal = drop.normal.unwrap_or(Vec3::Y);
                let radius = crate::viewport::reach_on_surface(
                    axcenity_core::ClassName::PointLight,
                    (at - drop.point).dot(normal).abs(),
                );
                let u = normal.any_orthonormal_vector();
                let v = normal.cross(u);
                let ring: Vec<Vec3> = (0..=96)
                    .map(|i| {
                        let turn = i as f32 / 96.0 * std::f32::consts::TAU;
                        drop.point + normal * 0.02 + (u * turn.cos() + v * turn.sin()) * radius
                    })
                    .collect();
                overlay(&mut picture, camera, &ring, drop.point, at);
                picture
                    .save(folder.join(format!("inside-cutaway-{name}.png")))
                    .expect("couldn't write the picture");
            }
        },
    );
}

/// Draws a light's placing overlay on `picture` as the Scene view does:
/// `ring` (its reach on the surface), a circle at `spot` (under the
/// pointer), a line up to `light` and a dot there, in the selection blue.
#[cfg(test)]
fn overlay(
    picture: &mut image::RgbaImage,
    camera: axcenity_render::Camera,
    ring: &[axcenity_render::glam::Vec3],
    spot: axcenity_render::glam::Vec3,
    light: axcenity_render::glam::Vec3,
) {
    use axcenity_render::glam::{Vec2, Vec3};
    let (w, h) = (picture.width() as f32, picture.height() as f32);
    let view = crate::screen::Screen::new(
        camera,
        eframe::egui::Rect::from_min_size(eframe::egui::Pos2::ZERO, eframe::egui::vec2(w, h)),
    );
    let screen = |p: Vec3| {
        let at = view.point(p).unwrap_or(eframe::egui::pos2(-100.0, -100.0));
        Vec2::new(at.x, at.y)
    };
    fn dot(picture: &mut image::RgbaImage, at: Vec2, r: f32, color: image::Rgba<u8>) {
        let (w, h) = (picture.width() as i32, picture.height() as i32);
        for y in (at.y - r).floor() as i32..=(at.y + r).ceil() as i32 {
            for x in (at.x - r).floor() as i32..=(at.x + r).ceil() as i32 {
                let d = Vec2::new(x as f32, y as f32) - at;
                if d.length_squared() <= r * r && x >= 0 && y >= 0 && x < w && y < h {
                    let p = picture.get_pixel_mut(x as u32, y as u32);
                    let a = color.0[3] as f32 / 255.0;
                    for k in 0..3 {
                        p.0[k] = (p.0[k] as f32 * (1.0 - a) + color.0[k] as f32 * a) as u8;
                    }
                }
            }
        }
    }
    fn line(picture: &mut image::RgbaImage, a: Vec2, b: Vec2, r: f32) {
        let steps = (a.distance(b) * 2.0).ceil().max(1.0) as i32;
        for i in 0..=steps {
            dot(
                picture,
                a.lerp(b, i as f32 / steps as f32),
                r,
                image::Rgba([90, 170, 255, 255]),
            );
        }
    }
    for pair in ring.windows(2) {
        line(picture, screen(pair[0]), screen(pair[1]), 1.0);
    }
    let (spot, light) = (screen(spot), screen(light));
    line(picture, spot, light, 0.6);
    for i in 0..64 {
        let t = i as f32 / 64.0 * std::f32::consts::TAU;
        let s = i as f32 / 64.0 * std::f32::consts::TAU + 0.1;
        line(
            picture,
            spot + Vec2::new(t.cos(), t.sin()) * 6.0,
            spot + Vec2::new(s.cos(), s.sin()) * 6.0,
            0.9,
        );
    }
    dot(picture, light, 8.0, image::Rgba([0, 0, 0, 150]));
    for i in 0..64 {
        let t = i as f32 / 64.0 * std::f32::consts::TAU;
        let s = i as f32 / 64.0 * std::f32::consts::TAU + 0.1;
        line(
            picture,
            light + Vec2::new(t.cos(), t.sin()) * 7.0,
            light + Vec2::new(s.cos(), s.sin()) * 7.0,
            1.1,
        );
    }
}
