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
        let pieces = ivy_parts(&app);
        // A 4 m wall is cut into a few pieces, each simplified on its own.
        assert!(pieces.len() >= 2, "{} pieces", pieces.len());
        let group = app.world.get(pieces[0]).and_then(|p| p.parent()).unwrap();
        let model = app.world.get(group).unwrap();
        assert_eq!(model.class(), ClassName::Model);
        assert_eq!(model.name(), "Ivy");
        assert_eq!(app.selected, Some(group));
        let mut low = Vector3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut high = Vector3::new(f32::MIN, f32::MIN, f32::MIN);
        for &id in &pieces {
            let part = app.world.get(id).unwrap();
            assert_eq!(part.class(), ClassName::MeshPart);
            assert_eq!(part.parent(), Some(group));
            assert_eq!(part.property("Anchored"), Some(&Value::Bool(true)));
            assert_eq!(part.property("CanCollide"), Some(&Value::Bool(false)));
            let (Some(Value::Vector3(at)), Some(Value::Vector3(size))) =
                (part.property("Position"), part.property("Size"))
            else {
                panic!("a piece has a place and a size");
            };
            low = Vector3::new(
                low.x.min(at.x - size.x / 2.0),
                low.y.min(at.y - size.y / 2.0),
                low.z.min(at.z - size.z / 2.0),
            );
            high = Vector3::new(
                high.x.max(at.x + size.x / 2.0),
                high.y.max(at.y + size.y / 2.0),
                high.z.max(at.z + size.z / 2.0),
            );
        }
        // Together about as wide as the wall, no taller than it with a
        // little hanging.
        let (width, height) = (high.x - low.x, high.y - low.y);
        assert!(width > 6.0 && width < 13.5, "{width}");
        assert!(height > 3.0 && height < 9.0, "{height}");
        for file in [
            "assets/ivy/Ivy1_1.glb",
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

        // A second plant takes the next name; undo takes it away whole.
        let first = pieces.len();
        // Ivy doesn't grow on the ivy the last go left selected.
        app.grow_ivy(IvyStyle::Dead);
        assert_eq!(ivy_parts(&app).len(), first);
        app.selected = Some(wall);
        app.selection = vec![wall];
        app.grow_ivy(IvyStyle::Dead);
        assert!(folder.join("assets/ivy/Ivy2_1.glb").is_file());
        assert!(ivy_parts(&app).len() > first);
        app.undo();
        assert_eq!(ivy_parts(&app).len(), first);
    });
}

/// Writes projects for timing ivy on a GPU and looking at it: a 5 m brick
/// wall and a small brick house (7 by 4 m, 3 m high, with a roof), each bare
/// and with ivy grown over it, in the folder `AXCENITY_IVY_PROJECT` names
/// (`cargo test -p axcenity-editor --bin axcenity-editor ivy_projects --
/// --ignored`). Draw them with the player's `shoot_project`; the frame time
/// of the bare project taken from the grown one is the ivy's cost.
#[test]
#[ignore = "writes projects to time and look at"]
fn ivy_projects() {
    with_big_stack(write_ivy_projects);
}

fn write_ivy_projects() {
    use axcenity_core::Material;
    let Some(parent) = std::env::var_os("AXCENITY_IVY_PROJECT").map(std::path::PathBuf::from)
    else {
        eprintln!("skipped: set AXCENITY_IVY_PROJECT");
        return;
    };
    std::fs::create_dir_all(&parent).unwrap();
    let wall = &[([14.3, 8.6, 0.7], [0.0, 4.3, 0.0])][..];
    let house = &[
        ([20.7, 9.0, 0.7], [0.0, 4.5, -6.0]),
        ([20.7, 9.0, 0.7], [0.0, 4.5, 6.0]),
        ([0.7, 9.0, 11.3], [-10.0, 4.5, 0.0]),
        ([0.7, 9.0, 11.3], [10.0, 4.5, 0.0]),
        ([20.7, 0.5, 12.7], [0.0, 9.25, 0.0]),
    ][..];
    for (name, parts, style) in [
        ("Ivy Wall Bare", wall, None),
        ("Ivy Wall Grown", wall, Some(IvyStyle::Grown)),
        ("Ivy Wall Overgrown", wall, Some(IvyStyle::Overgrown)),
        ("Ivy House Bare", house, None),
        ("Ivy House Grown", house, Some(IvyStyle::Grown)),
        ("Ivy House Overgrown", house, Some(IvyStyle::Overgrown)),
    ] {
        let folder = axcenity_project::create_project(&parent, name).unwrap();
        let mut app = EditorApp::new(Some(&folder));
        let workspace = app.world.workspace();
        // The template's spawn pad would sit in the wall's foot.
        if let Some(pad) = app.world.find_first_child(workspace, "SpawnPoint") {
            app.world.destroy(pad).unwrap();
        }
        let model = app.world.create(ClassName::Model).unwrap();
        app.world.set_parent(model, Some(workspace)).unwrap();
        for (size, at) in parts {
            let part = app.world.create(ClassName::Part).unwrap();
            let v = |p: &[f32; 3]| Value::Vector3(Vector3::new(p[0], p[1], p[2]));
            for (property, value) in [
                ("Anchored", Value::Bool(true)),
                ("Size", v(size)),
                ("Position", v(at)),
                ("Material", Value::Material(Material::Brick)),
            ] {
                app.world.set_property(part, property, value).unwrap();
            }
            app.world.set_parent(part, Some(model)).unwrap();
        }
        app.selected = Some(model);
        if let Some(style) = style {
            app.grow_ivy(style);
            assert!(!ivy_parts(&app).is_empty(), "{name}: no ivy grew");
        }
        assert!(app.save(), "{name}");
        println!("{}", folder.display());
    }
}
