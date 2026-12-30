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
        walk.drag_property("Size", 60.0, "make it bigger");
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

/// Paul's own case (coordinator, 2026-12-29): a Deciduous Forest made with
/// the Terrain Studio's biome, its Oak, Maple and Birch from the Tree
/// Studio and its bushes placed by scatter rules (never saved, made again
/// each time), its grass a grass layer; with a street through it for the
/// box job. Settled: the rules have made every chunk.
fn biome_forest(job: &str) -> (EditorApp, InstanceId, InstanceId) {
    let parent = std::env::temp_dir().join(format!("axcenity-forest-walk-{job}"));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Deciduous Forest").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.terrain_action(TerrainAction::Create {
        width: 128.0,
        length: 128.0,
        height: 16.0,
        samples: 65,
    });
    let terrain = app.terrain.target.unwrap();
    app.terrain_action(TerrainAction::AddBiome(
        crate::terrain_studio::biomes::DECIDUOUS_FOREST,
    ));
    let ground = |app: &EditorApp, x: f32, z: f32| {
        let placement = axcenity_terrain::Placement::of(app.world.get(terrain).unwrap()).unwrap();
        let data = app.world.terrain(terrain).unwrap();
        placement.ground_y(data, x, z).unwrap_or(0.0)
    };
    let points: Vec<Vec3> = [(-60.0, 20.0), (0.0, 22.0), (60.0, 26.0)]
        .into_iter()
        .map(|(x, z)| Vec3::new(x, ground(&app, x, z), z))
        .collect();
    let road = app
        .draw_road(axcenity_procedural::PathPreset::Street, &points)
        .unwrap();
    app.hide_terrain_studio();
    app.select_many(Vec::new());
    let mut last = u64::MAX;
    for _ in 0..60 {
        app.generate_frame();
        let now = app.world.terrain(terrain).unwrap().generated_version();
        if now == last {
            break;
        }
        last = now;
    }
    app.history.seal();
    (app, terrain, road)
}

/// The rule-placed plants of `terrain` whose model's file name holds one
/// of `names`, nearest `near` first.
fn grown(app: &EditorApp, terrain: InstanceId, names: &[&str], near: Vec3) -> Vec<FoliageInstance> {
    let data = app.world.terrain(terrain).unwrap();
    let mut found: Vec<FoliageInstance> = data
        .generated_foliage()
        .filter(|f| matches!(&f.source, FoliageSource::Model(path) if names.iter().any(|n| path.contains(n))))
        .cloned()
        .collect();
    let at = |f: &FoliageInstance| plant_at(app, terrain, f, 0.0).distance(near);
    found.sort_by(|a, b| at(a).total_cmp(&at(b)));
    found
}

/// The middle of `plant`'s box, when a click there from `eye` reaches it
/// before anything else (what someone would click), on the Scene view.
fn clear_view_of(
    walk: &Walk,
    terrain: InstanceId,
    eye: Vec3,
    plant: &FoliageInstance,
) -> Option<Vec3> {
    let plant = axcenity_scene::PlantRef {
        terrain,
        painted: false,
        instance: plant.clone(),
    };
    let middle = axcenity_scene::plant_box(&walk.app.world, &walk.app.assets, &plant)?
        .w_axis
        .truncate();
    let foot = plant_at(walk.app, terrain, &plant.instance, 0.0);
    // Its trunk low down, higher up, or the middle of its box.
    [foot + Vec3::Y * 1.0, foot + Vec3::Y * 2.5, middle]
        .into_iter()
        .find(|&at| {
            let ray = axcenity_scene::Ray {
                origin: eye,
                direction: (at - eye).normalize(),
            };
            seen(walk, at).is_some()
                && axcenity_scene::pick_plant(&walk.app.world, &walk.app.assets, ray, |_| false)
                    .is_some_and(|hit| hit.plant.instance == plant.instance)
        })
}

/// Where `at` shows well inside the Scene view, if it does.
fn seen(walk: &Walk, at: Vec3) -> Option<egui::Pos2> {
    let scene = walk
        .app
        .viewport_rect
        .or_else(|| rect_of(walk.app, Pane::Scene))?;
    let view = axcenity_scene::CameraView::new(
        walk.app.viewport.render_camera(),
        scene.width() / scene.height(),
    );
    let s = view.project_point(at)?;
    let point = scene.center() + egui::vec2(s.x * scene.width() * 0.5, -s.y * scene.height() * 0.5);
    scene
        .shrink2(scene.size() * 0.08)
        .contains(point)
        .then_some(point)
}

/// Whether `plant` still grows on `terrain`, made by a rule or painted.
fn grows(app: &EditorApp, terrain: InstanceId, plant: &FoliageInstance) -> bool {
    let data = app.world.terrain(terrain).unwrap();
    data.generated_foliage().chain(data.foliage()).any(|f| {
        f.source == plant.source && (f.x - plant.x).abs() < 0.01 && (f.z - plant.z).abs() < 0.01
    })
}

/// Jobs 1 to 4 of [`plant_walk`] in [`biome_forest`], and a click on its
/// grass layer.
#[test]
#[ignore]
fn forest_walk() {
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
    // Inside the wood, north of the street (which with its sidewalks
    // reaches from Z 4 to 40), looking north.
    let eye = Vec3::new(0.0, 6.0, -2.0);
    let look = Vec3::new(0.0, 2.0, -28.0);
    let trees = ["Oak", "Maple", "Birch"];
    let shown = |walk: &Walk, terrain: InstanceId, names: &[&str], skip: usize| {
        grown(walk.app, terrain, names, look)
            .into_iter()
            .filter_map(|f| Some((clear_view_of(walk, terrain, eye, &f)?, f)))
            .nth(skip)
    };

    // 1 and 2: click a tree, a bush and the grass; delete the tree and the
    // bush and undo each; thin the grass where it was clicked.
    for (job, deletes) in [("f1-click-forest", false), ("f2-delete-forest", true)] {
        if !wanted(job) {
            continue;
        }
        let (mut app, terrain, _) = biome_forest(job);
        app.graphics = low();
        app.viewport.look_at(eye, look);
        let mut walk = Walk::new(&mut app, &dir, job);
        let data = walk.app.world.terrain(terrain).unwrap();
        let counts = serde_json::json!({
            "rule plants": data.generated_count(),
            "trees": grown(walk.app, terrain, &trees, look).len(),
            "bushes": grown(walk.app, terrain, &["Bush"], look).len(),
            "nearest trees (world x, z)": grown(walk.app, terrain, &trees, look)
                .iter()
                .take(6)
                .map(|f| {
                    let at = plant_at(walk.app, terrain, f, 0.0);
                    [at.x.round(), at.z.round()]
                })
                .collect::<Vec<_>>(),
        });
        walk.steps.push(counts);
        for (name, names) in [("tree", &trees[..]), ("bush", &["Bush"][..])] {
            let Some((middle, plant)) = shown(&walk, terrain, names, 0) else {
                walk.steps.push(serde_json::json!({"none in view": name}));
                continue;
            };
            walk.timed_click(walk.screen_of(middle), &format!("a {name}"));
            if deletes {
                walk.timed_key(
                    egui::Key::Delete,
                    egui::Modifiers::NONE,
                    &format!("delete the {name}"),
                );
                walk.idle(4);
                let gone = !grows(walk.app, terrain, &plant);
                walk.timed_key(egui::Key::Z, ctrl, &format!("undo the {name}"));
                walk.idle(4);
                let back = grows(walk.app, terrain, &plant);
                walk.steps
                    .push(serde_json::json!({"gone after delete": gone, "back after undo": back}));
            }
        }
        // The grass layer: a click on the ground, bare or under the floor's
        // low leaf litter and moss.
        // Why each spot tried wasn't clicked: out of view, a part in
        // front, or a plant taller than the floor in front.
        let mut missed = [0; 3];
        let mut in_front: Vec<String> = Vec::new();
        let mut ground = None;
        for k in 0..120 {
            // Rows across the view, nearest first.
            let (row, across) = (k / 20, k % 20);
            let spot = painted(
                FoliagePlant::Grass,
                -9.5 + across as f32,
                -6.0 - 2.0 * row as f32,
                1.0,
                0.0,
            );
            let point = plant_at(walk.app, terrain, &spot, 0.0);
            let ray = axcenity_scene::Ray {
                origin: eye,
                direction: (point - eye).normalize(),
            };
            let Some(at) = seen(&walk, point) else {
                missed[0] += 1;
                continue;
            };
            if !axcenity_scene::pick_hit(&walk.app.world, ray, None)
                .is_some_and(|hit| hit.part == terrain)
            {
                missed[1] += 1;
                continue;
            }
            let world = &walk.app.world;
            let floor = axcenity_scene::pick_plant(world, &walk.app.assets, ray, |_| false)
                .is_none_or(|hit| {
                    axcenity_scene::plant_box(world, &walk.app.assets, &hit.plant)
                        .is_some_and(|b| b.y_axis.truncate().length() < 1.0)
                });
            if !floor {
                if let Some(hit) =
                    axcenity_scene::pick_plant(world, &walk.app.assets, ray, |_| false)
                {
                    let tall = axcenity_scene::plant_box(world, &walk.app.assets, &hit.plant)
                        .map_or(0.0, |b| b.y_axis.truncate().length());
                    let foot = plant_at(walk.app, terrain, &hit.plant.instance, 0.0);
                    in_front.push(format!(
                        "{:?} {tall:.1} at {:.1},{:.1} hit {:.1} spot {:.1},{:.1} away {:.1}",
                        hit.plant.instance.source,
                        foot.x,
                        foot.z,
                        hit.distance,
                        point.x,
                        point.z,
                        (point - eye).length()
                    ));
                }
                missed[2] += 1;
                continue;
            }
            ground = Some(at);
            break;
        }
        walk.steps.push(serde_json::json!({
            "grass spots passed over (out of view, part in front, taller plant in front)": missed,
            "taller plants in front (kind, height)": in_front.iter().take(12).collect::<Vec<_>>(),
        }));
        if let Some(at) = ground {
            walk.timed_click(at, "the grass");
            // A plain click opens no menu under the pointer; the bottom
            // bar says how to thin the grass.
            let shown = |walk: &Walk, part: &str| {
                walk.recorder.texts().iter().any(|t| t.text.contains(part))
            };
            walk.steps.push(serde_json::json!({
                "menu after a plain click": walk.has_text("Thin grass here"),
                "bottom bar says right-click": shown(&walk, "Right-click it to thin it"),
                "selected with it": selected(walk.app),
            }));
            let app = &mut *walk.app;
            walk.recorder.click_at(
                at,
                egui::PointerButton::Secondary,
                &mut |ui: &mut egui::Ui, rs: &_| {
                    ui.ctx().set_pixels_per_point(1.0);
                    app.frame(ui, Some(rs));
                },
            );
            walk.idle(4);
            walk.shoot("right-click the grass");
            let menu = walk.has_text("Thin grass here");
            walk.steps
                .push(serde_json::json!({"grass menu after a right click": menu}));
            if deletes && menu {
                walk.click_text("Thin grass here", None);
                walk.idle(4);
                walk.shoot("thinned");
                walk.steps.push(serde_json::json!({
                    "undo": walk.app.history.undo_label(),
                    "tool": format!("{:?}", walk.app.terrain.tool),
                }));
            } else if menu {
                // Moving the camera closes it.
                walk.app
                    .viewport
                    .look_at(eye + Vec3::new(0.0, 1.0, 0.0), look);
                walk.idle(4);
                walk.steps.push(serde_json::json!({
                    "menu after the camera moved": walk.has_text("Thin grass here"),
                }));
            }
        }
        walk.finish(serde_json::json!({}));
    }

    // 3: move a tree by its crown, then make it 1.5 times as big.
    if wanted("f3-move-resize-forest") {
        let (mut app, terrain, _) = biome_forest("f3");
        app.graphics = low();
        app.viewport.look_at(eye, look);
        let mut walk = Walk::new(&mut app, &dir, "f3-move-resize-forest");
        if let Some((middle, tree)) = shown(&walk, terrain, &trees, 0) {
            walk.timed_click(walk.screen_of(middle), "a tree");
            let from = walk.screen_of(middle);
            let to = walk.screen_of(middle + Vec3::new(3.0, 0.0, 0.0));
            walk.timed_drag(from, to, egui::Modifiers::NONE, "drag the tree");
            let moved = walk.app.plants.picked.first().cloned();
            let size_before = moved.as_ref().map(|p| p.instance.scale);
            walk.drag_property("Size", 60.0, "make it bigger");
            walk.idle(4);
            walk.shoot("end");
            let picked = walk.app.plants.picked.first().cloned();
            let gone = !grows(walk.app, terrain, &tree);
            let undo = walk.app.history.undo_label().map(str::to_owned);
            walk.finish(serde_json::json!({
                "from (samples)": [tree.x, tree.z],
                "moved to (samples)": moved.map(|p| [p.instance.x, p.instance.z]),
                "now painted": picked.as_ref().map(|p| p.painted),
                "size before": size_before,
                "size after": picked.map(|p| p.instance.scale),
                "the rule's tree is gone from where it grew": gone,
                "undo": undo,
            }));
        } else {
            walk.finish(serde_json::json!({"none in view": "tree"}));
        }
    }

    // 4: box a few trees beside the street and delete them.
    if wanted("f4-box-forest") {
        let (mut app, terrain, road) = biome_forest("f4");
        app.graphics = low();
        // From high over the street, above the crowns.
        let eye = Vec3::new(0.0, 70.0, 45.0);
        app.viewport.look_at(eye, Vec3::new(0.0, 0.0, 4.0));
        let mut walk = Walk::new(&mut app, &dir, "f4-box-forest");
        // Trees growing just north of the street, near the middle.
        let near: Vec<FoliageInstance> =
            grown(walk.app, terrain, &trees, Vec3::new(0.0, 0.0, -4.0))
                .into_iter()
                .filter(|f| {
                    let at = plant_at(walk.app, terrain, f, 0.0);
                    // Trees from the Tree Studio, not the seedlings.
                    let tree = matches!(&f.source,
                        FoliageSource::Model(path) if path.contains("assets/trees/"));
                    tree && at.z < 2.0 && at.z > -12.0 && at.x.abs() < 20.0
                })
                .take(4)
                .collect();
        let points: Vec<egui::Pos2> = near
            .iter()
            .flat_map(|f| [0.0, 6.0].map(|up| walk.screen_of(plant_at(walk.app, terrain, f, up))))
            .collect();
        let before = walk.app.world.len();
        let had = near.len();
        if let Some(first) = points.first() {
            let rect = points
                .iter()
                .fold(egui::Rect::from_min_max(*first, *first), |r, p| {
                    r.union(egui::Rect::from_min_max(*p, *p))
                })
                .expand(12.0);
            walk.timed_drag(
                rect.left_top(),
                rect.right_bottom(),
                ctrl | egui::Modifiers::ALT,
                "box round some trees",
            );
            let aimed = walk
                .app
                .plants
                .picked
                .iter()
                .filter(|p| {
                    near.iter()
                        .any(|f| f.x == p.instance.x && f.z == p.instance.z)
                })
                .count();
            let world = &walk.app.world;
            let aimed_at: Vec<serde_json::Value> = near
                .iter()
                .map(|f| {
                    let foot = plant_at(walk.app, terrain, f, 0.0);
                    let plant = axcenity_scene::PlantRef {
                        terrain,
                        painted: false,
                        instance: f.clone(),
                    };
                    serde_json::json!({
                        "kind": format!("{:?}", f.source),
                        "size": f.scale,
                        "foot (screen)": seen(&walk, foot).map(|p| [p.x, p.y]),
                        "has a box": axcenity_scene::plant_box(world, &walk.app.assets, &plant).is_some(),
                    })
                })
                .collect();
            walk.steps.push(serde_json::json!({
                "aimed at": aimed_at,
                "box (screen)": [rect.min.x, rect.min.y, rect.max.x, rect.max.y],
                "aimed trees boxed": aimed,
                "boxed plants": walk.app.plants.picked.len(),
                "boxed instances": selected(walk.app)["instances"],
            }));
            walk.timed_key(egui::Key::Delete, egui::Modifiers::NONE, "delete");
            walk.idle(6);
        }
        walk.shoot("end");
        let left = near.iter().filter(|f| grows(walk.app, terrain, f)).count();
        let result = serde_json::json!({
            "aimed at trees": had,
            "of them left": left,
            "street still there": walk.app.world.get(road).is_some(),
            "terrain still there": walk.app.world.get(terrain).is_some(),
            "instances before": before,
            "instances after": walk.app.world.len(),
        });
        walk.finish(result);
    }
}
