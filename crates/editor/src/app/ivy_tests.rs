use super::*;
use crate::app::tests::{copy_of_example, with_big_stack};

fn wall(app: &mut EditorApp) -> InstanceId {
    let part = app.world.create(ClassName::Part).unwrap();
    let v = |x: f32, y: f32, z: f32| Value::Vector3(Vector3::new(x, y, z));
    app.world
        .set_property(part, "Position", v(0.0, 4.0, 0.0))
        .unwrap();
    app.world
        .set_property(part, "Size", v(12.0, 8.0, 0.6))
        .unwrap();
    let workspace = app.world.workspace();
    app.world.set_parent(part, Some(workspace)).unwrap();
    part
}

fn ivy_parts(app: &EditorApp) -> Vec<InstanceId> {
    let root = app.world.root();
    app.world
        .descendants(root)
        .into_iter()
        .filter(|id| {
            app.world
                .get(*id)
                .and_then(|i| i.property("MeshId"))
                .and_then(Value::as_str)
                .is_some_and(|mesh| mesh.starts_with("assets/ivy/"))
        })
        .collect()
}

#[test]
fn the_leaf_pictures_decode() {
    for (name, bytes) in TEXTURES {
        let picture = image::load_from_memory(bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!((picture.width(), picture.height()), (1024, 1024), "{name}");
    }
}

#[test]
fn ivy_grows_over_the_selected_wall_in_one_undo_step() {
    with_big_stack(|| {
        let folder = copy_of_example("touched", "grow-ivy");
        let mut app = EditorApp::new(Some(&folder));
        app.history.seal();
        let wall = wall(&mut app);
        app.history.seal();
        // Nothing selected: nothing grows.
        app.grow_ivy(IvyStyle::Grown);
        assert!(ivy_parts(&app).is_empty());

        app.selected = Some(wall);
        app.grow_ivy(IvyStyle::Grown);
        let grown = ivy_parts(&app);
        assert_eq!(grown.len(), 1);
        let part = app.world.get(grown[0]).unwrap();
        assert_eq!(part.class(), ClassName::MeshPart);
        assert_eq!(part.name(), "Ivy");
        assert_eq!(part.property("Anchored"), Some(&Value::Bool(true)));
        assert_eq!(part.property("CanCollide"), Some(&Value::Bool(false)));
        let Some(Value::Vector3(size)) = part.property("Size") else {
            panic!("the ivy has a size");
        };
        // About as wide as the wall, no taller than it with a little hanging.
        assert!(size.x > 6.0 && size.x < 13.5, "{size:?}");
        assert!(size.y > 3.0 && size.y < 9.0, "{size:?}");
        for file in [
            "assets/ivy/Ivy1.glb",
            "assets/ivy/Ivy1.axivy",
            "assets/ivy/textures/ivy_leaves.png",
            "assets/ivy/textures/ivy_leaves_normal.jpg",
        ] {
            assert!(folder.join(file).is_file(), "{file}");
        }
        let recipe = IvyRecipe::from_json(
            &std::fs::read_to_string(folder.join("assets/ivy/Ivy1.axivy")).unwrap(),
        )
        .unwrap();
        assert_eq!(recipe.look, IvyLook::EnglishIvy);

        // A second plant takes the next name; undo takes the part away.
        app.grow_ivy(IvyStyle::Dead);
        assert!(folder.join("assets/ivy/Ivy2.glb").is_file());
        assert_eq!(ivy_parts(&app).len(), 2);
        app.undo();
        assert_eq!(ivy_parts(&app).len(), 1);
    });
}
