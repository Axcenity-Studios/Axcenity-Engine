//! Paul's plant complaints walked in the drawn editor (coordinator
//! 2026-12-29, after PRs 1888, 1891, 1963 and 1968): click a tree, a bush
//! and a grass patch in a planted forest; delete each and undo; move a tree
//! and change its size; box a few trees beside a road and delete them
//! without the road or the ground; delete and move a tree in a tree line,
//! then change the line's spacing. Each click is timed (on the machine it
//! runs on: lavapipe in the cloud is far slower than a GPU).
//!
//! `AXCENITY_WALK=<folder> cargo test -p axcenity-editor --bin axcenity-editor plant_walk -- --ignored --test-threads 1`
//! (`AXCENITY_WALK_ONLY=1-click-plants` for some).

use std::time::Instant;

use axcenity_core::{FoliageInstance, FoliagePlant, FoliageSource};
use axcenity_render::glam::Vec3;

use super::*;
use crate::terrain_studio::TerrainAction;

/// A painted plant at world `x, z` on the walk's terrain (128 units, 65
/// samples 2 apart, centred on the origin).
fn painted(plant: FoliagePlant, x: f32, z: f32, scale: f32, yaw: f32) -> FoliageInstance {
    FoliageInstance {
        source: FoliageSource::Plant(plant),
        x: (x + 64.0) / 2.0,
        z: (z + 64.0) / 2.0,
        yaw,
        scale,
        collide: true,
        shadow: true,
        lean: 0.0,
        sink: 0.0,
    }
}

/// A new project (named after `job`) with a small forest planted on a
/// flat terrain made as the Terrain Studio makes one: rows of trees with
/// bushes and grass clumps between them.
fn forest(job: &str) -> (EditorApp, InstanceId) {
    let parent = std::env::temp_dir().join(format!("axcenity-plant-walk-{job}"));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Forest").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 128.0,
        length: 128.0,
        height: 32.0,
        samples: 65,
    });
    let terrain = app.terrain.target.unwrap();
    let data = app.world.terrain_mut(terrain).unwrap();
    let mut turn = 0.0f32;
    for row in 0..5 {
        for column in 0..6 {
            let (x, z) = (-25.0 + column as f32 * 10.0, -30.0 + row as f32 * 10.0);
            turn += 1.3;
            data.foliage_mut()
                .push(painted(FoliagePlant::Tree, x, z, 1.0, turn));
            data.foliage_mut()
                .push(painted(FoliagePlant::Bush, x + 4.0, z + 3.0, 1.0, turn));
            for k in 0..3 {
                let k = k as f32;
                data.foliage_mut().push(painted(
                    FoliagePlant::Grass,
                    x - 3.5 + k * 1.2,
                    z + 2.0 + k * 0.7,
                    1.0,
                    turn + k,
                ));
            }
        }
    }
    // Planted earlier: the Terrain Studio put away and nothing selected,
    // as after opening the project.
    app.hide_terrain_studio();
    app.select_many(Vec::new());
    app.history.seal();
    (app, terrain)
}

/// Where the painted plant `instance` stands, `up` above the ground.
fn plant_at(app: &EditorApp, terrain: InstanceId, instance: &FoliageInstance, up: f32) -> Vec3 {
    let placement = axcenity_terrain::Placement::of(app.world.get(terrain).unwrap()).unwrap();
    let data = app.world.terrain(terrain).unwrap();
    let xz = placement.to_world_xz(
        data,
        axcenity_render::glam::Vec2::new(instance.x, instance.z),
    );
    let ground = placement.ground_y(data, xz.x, xz.y).unwrap_or(0.0);
    Vec3::new(xz.x, ground + up, xz.y)
}

/// What's selected now: Instances by class, terrain plants by name, and
/// single trees of lines.
fn selected(app: &EditorApp) -> serde_json::Value {
    let instances: Vec<String> = app
        .selection
        .iter()
        .filter_map(|id| app.world.get(*id))
        .map(|i| format!("{} {}", i.class().as_str(), i.name()))
        .collect();
    let plants: Vec<String> = app
        .plants
        .picked
        .iter()
        .map(|plant| super::super::plant_selection::plant_name(&plant.instance))
        .collect();
    serde_json::json!({
        "instances": instances,
        "plants": plants,
        "line trees": app.plants.pieces.len(),
        "grass areas": app.plants.grass.len(),
    })
}

impl Walk<'_> {
    /// Runs `frames` frames with nothing new in them, and how long one took.
    fn frame_ms(&mut self, frames: usize) -> u128 {
        let start = Instant::now();
        self.idle(frames);
        start.elapsed().as_millis() / frames as u128
    }

    /// [`Self::click`], timed: what was selected on the frame the button
    /// was let go, and how long a frame takes here.
    fn timed_click(&mut self, at: egui::Pos2, what: &str) {
        let place = self.place(at);
        let app = &mut *self.app;
        self.recorder.click_at(
            at,
            egui::PointerButton::Primary,
            &mut |ui: &mut egui::Ui, rs: &_| {
                ui.ctx().set_pixels_per_point(1.0);
                app.frame(ui, Some(rs));
            },
        );
        let on_let_go = selected(self.app);
        let frame = self.frame_ms(4);
        self.steps
            .push(serde_json::json!({"click": what, "place": place}));
        self.shoot(what);
        let now = selected(self.app);
        self.steps.push(serde_json::json!({
            "after": what,
            "shown on the let-go frame": on_let_go == now,
            "frame ms": frame,
            "selected": now,
        }));
    }

    /// [`Self::key_with`], timed as [`Self::timed_click`] and pictured.
    fn timed_key(&mut self, key: egui::Key, modifiers: egui::Modifiers, what: &str) {
        self.hold(modifiers);
        let app = &mut *self.app;
        self.recorder
            .key(key, modifiers, &mut |ui: &mut egui::Ui, rs: &_| {
                ui.ctx().set_pixels_per_point(1.0);
                app.frame(ui, Some(rs));
            });
        let state = |app: &EditorApp| {
            let plants: usize = app
                .world
                .descendants(app.world.workspace())
                .into_iter()
                .filter_map(|id| app.world.terrain(id))
                .map(|data| data.foliage().len())
                .sum();
            (
                selected(app),
                app.history.undo_label().map(str::to_owned),
                plants,
                app.world.len(),
            )
        };
        let on_let_go = state(self.app);
        self.hold(egui::Modifiers::NONE);
        let frame = self.frame_ms(4);
        self.steps.push(serde_json::json!({"key": what}));
        self.shoot(what);
        let now = state(self.app);
        self.steps.push(serde_json::json!({
            "after": what,
            "shown on the let-go frame": on_let_go == now,
            "frame ms": frame,
            "selected": now.0,
            "undo": now.1,
        }));
    }

    /// [`Self::drag`], timed.
    fn timed_drag(
        &mut self,
        from: egui::Pos2,
        to: egui::Pos2,
        modifiers: egui::Modifiers,
        what: &str,
    ) {
        self.drag(from, to, modifiers, what);
        let frame = self.frame_ms(2);
        let now = selected(self.app);
        self.steps.push(serde_json::json!({
            "after": what,
            "frame ms": frame,
            "selected": now,
            "undo": self.app.history.undo_label(),
        }));
    }

    /// The rectangle of the text `label` in the Properties panel.
    fn properties_text(&self, label: &str) -> Option<egui::Rect> {
        let panel = rect_of(self.app, Pane::Properties)?;
        self.recorder
            .texts()
            .iter()
            .filter(|t| panel.contains(t.rect.center()) && t.text.trim() == label)
            // The lowest: the row, not the same word typed in the filter.
            .max_by(|a, b| a.rect.top().total_cmp(&b.rect.top()))
            .map(|t| t.rect)
    }

    /// Drags the number box on the Properties row named `label` by `by`
    /// points to the right. False when the row isn't shown.
    fn drag_property(&mut self, label: &str, by: f32, what: &str) -> bool {
        let (Some(row), Some(panel)) = (
            self.properties_text(label),
            rect_of(self.app, Pane::Properties),
        ) else {
            self.steps.push(serde_json::json!({"missing": label}));
            return false;
        };
        // The value column starts about halfway across the panel.
        let at = egui::pos2(panel.left() + panel.width() * 0.62, row.center().y);
        self.timed_drag(at, at + egui::vec2(by, 0.0), egui::Modifiers::NONE, what);
        true
    }
}

/// Where jobs 1 to 3 look from: outside the wood's front row (Z 10).
const EYE: Vec3 = Vec3::new(2.0, 7.0, 28.0);

/// The five plant jobs (see the module's notes).
#[test]
#[ignore]
fn plant_walk() {
    let Some(dir) = std::env::var_os("AXCENITY_WALK").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("AXCENITY_WALK_ONLY").ok();
    let wanted = |job: &str| {
        only.as_deref()
            .is_none_or(|o| o.split(',').any(|j| j == job))
    };
    let low = || axcenity_render::GraphicsSettings::preset(axcenity_render::Quality::Low);
    let ctrl = egui::Modifiers::CTRL | egui::Modifiers::COMMAND;
    let undo = |walk: &mut Walk, what: &str| walk.timed_key(egui::Key::Z, ctrl, what);

    // 1 and 2: click a tree, a bush and a grass clump; delete each, undo.
    for (job, deletes) in [("1-click-plants", false), ("2-delete-plants", true)] {
        if !wanted(job) {
            continue;
        }
        let (mut app, terrain) = forest(job);
        app.graphics = low();
        app.viewport.look_at(EYE, Vec3::new(3.0, 1.0, 9.0));
        let mut walk = Walk::new(&mut app, &dir, job);
        let foliage = walk.app.world.terrain(terrain).unwrap().foliage().to_vec();
        let count = foliage.len();
        // In the front row, seen from outside the wood: the tree at
        // (5, 10), its bush and one of its grass clumps.
        let find = |plant: FoliagePlant, x: f32, z: f32| {
            foliage
                .iter()
                .find(|f| {
                    f.source == FoliageSource::Plant(plant)
                        && (f.x - (x + 64.0) / 2.0).abs() < 0.01
                        && (f.z - (z + 64.0) / 2.0).abs() < 0.01
                })
                .cloned()
                .unwrap()
        };
        let targets = [
            ("tree", find(FoliagePlant::Tree, 5.0, 10.0), 3.0),
            ("bush", find(FoliagePlant::Bush, 9.0, 13.0), 0.5),
            ("grass", find(FoliagePlant::Grass, 2.7, 12.7), 0.15),
        ];
        for (name, plant, up) in targets {
            let at = walk.screen_of(plant_at(walk.app, terrain, &plant, up));
            walk.timed_click(at, &format!("a {name}"));
            if deletes {
                walk.timed_key(
                    egui::Key::Delete,
                    egui::Modifiers::NONE,
                    &format!("delete the {name}"),
                );
                let left = walk.app.world.terrain(terrain).unwrap().foliage().len();
                walk.steps
                    .push(serde_json::json!({"plants left": left, "of": count}));
                undo(&mut walk, &format!("undo the {name}"));
                let back = walk.app.world.terrain(terrain).unwrap().foliage().len();
                walk.steps.push(serde_json::json!({"plants back": back}));
            }
        }
        let left = walk.app.world.terrain(terrain).unwrap().foliage().len();
        walk.finish(serde_json::json!({"plants": count, "at the end": left}));
    }

    // 3: move a tree along the ground, then change its size.
    if wanted("3-move-resize-tree") {
        let (mut app, terrain) = forest("3-move-resize-tree");
        app.graphics = low();
        app.viewport.look_at(EYE, Vec3::new(3.0, 1.0, 9.0));
        let mut walk = Walk::new(&mut app, &dir, "3-move-resize-tree");
        let tree = walk
            .app
            .world
            .terrain(terrain)
            .unwrap()
            .foliage()
            .iter()
            .find(|f| {
                f.source == FoliageSource::Plant(FoliagePlant::Tree)
                    && (f.x - (5.0 + 64.0) / 2.0).abs() < 0.01
                    && (f.z - (10.0 + 64.0) / 2.0).abs() < 0.01
            })
            .cloned()
            .unwrap();
        let at = walk.screen_of(plant_at(walk.app, terrain, &tree, 3.0));
        walk.timed_click(at, "a tree");
        // Grabbed by its crown and dragged toward the camera: the tree
        // should go as far as the ground under the mouse goes, without
        // first jumping so its foot is under the mouse.
        let grab = plant_at(walk.app, terrain, &tree, 3.0);
        let from = walk.screen_of(grab);
        let to = walk.screen_of(grab + Vec3::new(0.0, 0.0, 3.0));
        // Where the mouse's ray meets the flat ground (Y 0).
        let ground = |p: Vec3| EYE + (p - EYE) * (EYE.y / (EYE.y - p.y));
        let pointer_moved = ground(grab + Vec3::new(0.0, 0.0, 3.0)) - ground(grab);
        walk.timed_drag(from, to, egui::Modifiers::NONE, "drag the tree");
        let moved = walk
            .app
            .plants
            .picked
            .first()
            .map(|p| (p.instance.x, p.instance.z));
        walk.drag_property("Size", 15.0, "make it bigger");
        let size = walk.app.plants.picked.first().map(|p| p.instance.scale);
        walk.idle(4);
        walk.shoot("end");
        let undo = walk.app.history.undo_label().map(str::to_owned);
        walk.finish(serde_json::json!({
            "from (samples)": [tree.x, tree.z],
            "moved to (samples)": moved,
            "ground under the mouse moved (units)": [pointer_moved.x, pointer_moved.z],
            "tree moved (units)": moved.map(|(x, z)| [(x - tree.x) * 2.0, (z - tree.z) * 2.0]),
            "size": size,
            "undo": undo,
        }));
    }

    // 4: box a few trees beside the road and delete them.
    if wanted("4-box-trees-by-road") {
        let mut app = EditorApp::new(Some(&copy_of_example("roads", "4-box-trees")));
        app.graphics = low();
        app.viewport
            .look_at(Vec3::new(-40.0, 45.0, 55.0), Vec3::new(-12.0, 0.0, 25.0));
        let mut walk = Walk::new(&mut app, &dir, "4-box-trees-by-road");
        let before = walk.app.world.len();
        let trees = |app: &EditorApp| {
            let line = app
                .world
                .find_first_child(app.world.workspace(), "Treeline");
            line.and_then(|line| app.world.find_first_child(line, "Trees"))
                .and_then(|trees| app.world.get(trees))
                .map_or(0, |trees| trees.children().len())
        };
        let had = trees(walk.app);
        let a = walk.scene_point(0.3, 0.3);
        let b = walk.scene_point(0.6, 0.65);
        walk.timed_drag(a, b, ctrl | egui::Modifiers::ALT, "box round some trees");
        walk.timed_key(egui::Key::Delete, egui::Modifiers::NONE, "delete");
        walk.idle(6);
        walk.shoot("end");
        let has = |app: &EditorApp, name: &str| {
            app.world
                .find_first_child(app.world.workspace(), name)
                .is_some()
        };
        let still = serde_json::json!({
            "Grass": has(walk.app, "Grass"),
            "Road": has(walk.app, "Road"),
            "Treeline": has(walk.app, "Treeline"),
        });
        let left = trees(walk.app);
        let after = walk.app.world.len();
        walk.finish(serde_json::json!({
            "trees before": had,
            "trees after": left,
            "still there": still,
            "instances before": before,
            "instances after": after,
        }));
    }

    // 5: delete one tree of the line and move another, then change the
    // line's spacing.
    if wanted("5-tree-line-spacing") {
        let mut app = EditorApp::new(Some(&copy_of_example("roads", "5-tree-line")));
        app.graphics = low();
        app.viewport
            .look_at(Vec3::new(-40.0, 30.0, 45.0), Vec3::new(-14.0, 0.0, 25.0));
        let mut walk = Walk::new(&mut app, &dir, "5-tree-line-spacing");
        let line_trees = |app: &EditorApp| -> Vec<Vec3> {
            let line = app
                .world
                .find_first_child(app.world.workspace(), "Treeline");
            let Some(trees) = line.and_then(|line| app.world.find_first_child(line, "Trees"))
            else {
                return Vec::new();
            };
            app.world
                .get(trees)
                .map(|t| t.children().to_vec())
                .unwrap_or_default()
                .into_iter()
                .filter_map(|id| position_of(app, id))
                .collect()
        };
        let first = line_trees(walk.app);
        // The trees nearest Z 30 and Z 14 along X = -14.
        let nearest = |z: f32| {
            *first
                .iter()
                .min_by(|a, b| (a.z - z).abs().total_cmp(&(b.z - z).abs()))
                .unwrap()
        };
        let (gone, moving) = (nearest(30.0), nearest(14.0));
        walk.timed_click(walk.screen_of(gone), "a tree of the line");
        walk.timed_key(egui::Key::Delete, egui::Modifiers::NONE, "delete it");
        walk.timed_click(walk.screen_of(moving), "another tree");
        let from = walk.screen_of(moving);
        let to = walk.screen_of(moving + Vec3::new(-6.0, 0.0, 0.0));
        walk.timed_drag(
            from,
            to,
            egui::Modifiers::NONE,
            "drag it away from the line",
        );
        let found = walk.click_text("Select its line, Trees", None);
        walk.steps
            .push(serde_json::json!({"line link shown": found, "selected": selected(walk.app)}));
        // Spacing is below the fold of a 1080p Properties panel: find it
        // with the filter, as someone would.
        let filter = walk.click_text("Filter properties", None);
        walk.type_text("Spacing");
        walk.idle(2);
        walk.steps.push(serde_json::json!({"filter found": filter}));
        walk.drag_property("Spacing", -40.0, "tighter spacing");
        walk.idle(6);
        walk.shoot("end");
        let end = line_trees(walk.app);
        let gap = end
            .iter()
            .map(|t| ((t.x - gone.x).powi(2) + (t.z - gone.z).powi(2)).sqrt())
            .fold(f32::INFINITY, f32::min);
        let put = moving + Vec3::new(-6.0, 0.0, 0.0);
        let moved = end
            .iter()
            .map(|t| ((t.x - put.x).powi(2) + (t.z - put.z).powi(2)).sqrt())
            .fold(f32::INFINITY, f32::min);
        let spacing = walk
            .app
            .world
            .find_first_child(walk.app.world.workspace(), "Treeline")
            .and_then(|line| walk.app.world.find_first_child(line, "Trees"))
            .and_then(|trees| walk.app.world.get(trees))
            .and_then(|trees| trees.property("Spacing").and_then(Value::as_number));
        walk.finish(serde_json::json!({
            "trees before": first.len(),
            "trees after": end.len(),
            "spacing now": spacing,
            "nearest tree to the deleted one's place": gap,
            "nearest tree to where the moved one was put": moved,
        }));
    }
}
