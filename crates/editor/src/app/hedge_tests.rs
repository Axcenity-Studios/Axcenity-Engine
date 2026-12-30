use super::*;
use crate::app::tests::{copy_of_example, with_big_stack};

/// A block 4 m long, 1.4 m high and 0.9 m deep, turned 90° about up.
fn block(app: &mut EditorApp) -> InstanceId {
    let part = app.world.create(ClassName::Part).unwrap();
    let v = |x: f32, y: f32, z: f32| Value::Vector3(Vector3::new(x, y, z));
    for (name, value) in [
        ("Position", v(3.0, 2.0, -5.0)),
        ("Size", v(12.0, 4.0, 2.5)),
        ("Orientation", v(0.0, 90.0, 0.0)),
    ] {
        app.world.set_property(part, name, value).unwrap();
    }
    let workspace = app.world.workspace();
    app.world.set_parent(part, Some(workspace)).unwrap();
    part
}

fn hedge_parts(app: &EditorApp) -> Vec<InstanceId> {
    let root = app.world.root();
    app.world
        .descendants(root)
        .into_iter()
        .filter(|id| {
            app.world
                .get(*id)
                .and_then(|i| i.property("MeshId"))
                .and_then(Value::as_str)
                .is_some_and(|mesh| mesh.starts_with("assets/hedges/"))
        })
        .collect()
}

#[test]
fn the_leaf_pictures_decode() {
    for (name, bytes) in TEXTURES {
        let picture = image::load_from_memory(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        // Privet's inside is twice as wide (room for its dark pockets).
        let size = if name.contains("_inside") && !name.contains("privet") {
            512
        } else {
            1024
        };
        assert_eq!((picture.width(), picture.height()), (size, size), "{name}");
    }
}

#[test]
fn a_selected_block_becomes_a_hedge_in_one_undo_step() {
    with_big_stack(|| {
        let folder = copy_of_example("touched", "make-hedge");
        let mut app = EditorApp::new(Some(&folder));
        app.history.seal();
        let block = block(&mut app);
        app.history.seal();
        // Nothing selected: nothing is made.
        app.make_hedges(HedgeLook::Privet);
        assert!(hedge_parts(&app).is_empty());

        app.selected = Some(block);
        app.make_hedges(HedgeLook::Privet);
        assert!(app.world.get(block).is_none(), "the block is replaced");
        let pieces = hedge_parts(&app);
        // 12 units long: two pieces, each simplified on its own.
        assert_eq!(pieces.len(), 2);
        let group = app.world.get(pieces[0]).and_then(|p| p.parent()).unwrap();
        assert_eq!(app.world.get(group).unwrap().class(), ClassName::Model);
        // Turned with the block, so the hedge runs along Z where the block
        // did, and stands on the block's foot (y 0).
        for &piece in &pieces {
            let part = app.world.get(piece).unwrap();
            let vector = |name: &str| part.property(name).and_then(Value::as_vector3).unwrap();
            let (p, o, s) = (vector("Position"), vector("Orientation"), vector("Size"));
            assert_eq!(o.y, 90.0);
            assert!((p.x - 3.0).abs() < 0.5, "x {}", p.x);
            assert!((p.z + 5.0).abs() < 4.0, "z {}", p.z);
            assert!((p.y - s.y / 2.0).abs() < 0.3, "foot at {}", p.y - s.y / 2.0);
            assert_eq!(part.property("CanCollide"), Some(&Value::Bool(false)));
        }
        let files = folder.join(HEDGE_FOLDER);
        assert!(files.join("Hedge1.axhedge").exists());
        assert!(files.join("Hedge1_2.glb").exists());
        assert!(files.join("textures/hedge_privet_inside.jpg").exists());

        // One step brings the block back.
        app.undo();
        assert!(hedge_parts(&app).is_empty());
        assert!(app.world.get(block).is_some());
    });
}

#[test]
fn a_hedge_drawn_along_the_ground_is_a_spline_and_a_hedge_in_one_undo_step() {
    with_big_stack(|| {
        let folder = copy_of_example("touched", "draw-hedge");
        let mut app = EditorApp::new(Some(&folder));
        app.history.seal();
        // Nothing selected: Insert ▸ Nature ▸ Hedge picks up the tool.
        app.start_hedge(HedgeLook::Boxwood);
        assert_eq!(app.hedge_tool, Some(HedgeLook::Boxwood));
        let workspace = app.world.workspace();
        let splines = |app: &EditorApp| app.world.all_below(workspace, |c| c == ClassName::Spline);
        let before = splines(&app).len();
        // An L, finished with Enter.
        let points = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(10.0, 0.0, 6.0),
        ];
        app.road_action(RoadAction::Finish(points));
        assert_eq!(splines(&app).len(), before + 1, "one new spline");
        let hedge = app.selected.expect("the hedge is selected");
        let instance = app.world.get(hedge).unwrap();
        assert_eq!(instance.class(), ClassName::Hedge);
        let spline = instance.parent().unwrap();
        let points = app.world.get(spline).unwrap().children().len();
        assert_eq!(points, 4, "three points and the hedge");
        // Its pieces are made, along the whole of it.
        let pieces = app.world.get(hedge).unwrap().children().to_vec();
        assert!(pieces.len() >= 2, "{}", pieces.len());
        // Still on, for the next hedge; one undo takes it all away.
        assert_eq!(app.hedge_tool, Some(HedgeLook::Boxwood));
        app.undo();
        assert_eq!(splines(&app).len(), before);
        // Esc with nothing drawn puts the tool away.
        app.road_action(RoadAction::Stop);
        assert_eq!(app.hedge_tool, None);
    });
}

#[test]
fn the_road_tool_and_the_hedge_tool_put_each_other_away() {
    with_big_stack(|| {
        let folder = copy_of_example("touched", "hedge-road");
        let mut app = EditorApp::new(Some(&folder));
        app.toggle_hedge_tool(HedgeLook::Yew);
        app.toggle_road_tool(axcenity_procedural::PathPreset::Street);
        assert_eq!(app.hedge_tool, None);
        app.toggle_hedge_tool(HedgeLook::Yew);
        assert_eq!(app.road_tool, None);
        assert_eq!(app.hedge_tool, Some(HedgeLook::Yew));
    });
}
