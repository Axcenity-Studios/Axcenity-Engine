//! The review kit in a project: its files and panel go in as one step,
//! and in Play each pin gets its label, the design options are listed
//! from the server and switching one reaches every VariantSet.

use axcenity_core::{ClassName, Value, Vector3};

use super::super::tests::{copy_of_example, play_for};
use super::*;
use crate::output::OutputKind;

#[test]
fn the_review_panel_lists_and_switches_the_options_and_labels_each_pin() {
    let folder = copy_of_example("character", "review-kit");
    let mut app = EditorApp::new(Some(&folder));
    // A pin, and a Facade set with options A and B.
    app.history.seal();
    let pin = app.add_pin().unwrap();
    app.world
        .set_property(pin, "Label", Value::String("Check the porch".into()))
        .unwrap();
    app.world
        .set_property(
            pin,
            "Position",
            Value::Vector3(Vector3::new(0.0, 6.0, -20.0)),
        )
        .unwrap();
    let service = app.world.data_layer_service();
    let add = |app: &mut EditorApp, class, name: &str, parent| {
        let id = app.world.create(class).unwrap();
        app.world.set_name(id, name).unwrap();
        app.world.set_parent(id, Some(parent)).unwrap();
        id
    };
    let set = add(&mut app, ClassName::VariantSet, "Facade", service);
    add(&mut app, ClassName::Variant, "A", set);
    add(&mut app, ClassName::Variant, "B", set);

    app.insert_review_kit();
    let workspace = app.world.workspace();
    let panel = app.world.find_first_child(workspace, "Review").unwrap();
    assert!(app.world.find_first_child(panel, "Panel").is_some());
    for file in [
        "scripts/Review.client.lua",
        "scripts/Review.server.lua",
        "scripts/LocalGui.module.lua",
        "review.css",
        axcenity_project::REVIEW_PREFAB,
    ] {
        assert!(folder.join(file).is_file(), "{file}");
    }
    assert_eq!(app.history.undo_label(), Some("Insert Review Panel"));
    app.insert_review_kit();
    let panels = app
        .world
        .get(workspace)
        .unwrap()
        .children()
        .iter()
        .filter(|&&id| app.world.get(id).is_some_and(|i| i.name() == "Review"))
        .count();
    assert_eq!(panels, 1, "a second click selects the panel");

    // A client script of the test's own asks for the options and picks B,
    // as the panel's buttons do.
    let check = r#"
local SharedStorage = game:GetService("SharedStorage")
local options = SharedStorage:WaitForChild("ReviewOptions"):InvokeServer()
for _, set in options do
    print("option set " .. set.name .. ": " .. table.concat(set.variants, ", "))
end
SharedStorage:WaitForChild("ReviewChoose"):FireServer("Facade", "B")
-- Going to the pin stands the character in front of it, facing it.
local me = game:GetService("Players").LocalPlayer
while not me.Character do
    task.wait()
end
SharedStorage:WaitForChild("ReviewGoTo"):FireServer(world.Annotations.Pin)
task.wait(0.2)
local at = me.Character:GetPivot().Position
print(string.format("stood at %.0f %.0f", at.X, at.Z))
"#;
    std::fs::write(folder.join("scripts/ReviewCheck.client.lua"), check).unwrap();
    app.add_script("scripts/ReviewCheck.client.lua", check.to_owned());
    app.play();
    play_for(&mut app, 1.2);
    let world = app.play.as_ref().unwrap().world();
    let pin_now = world
        .find_first_child(world.workspace(), "Annotations")
        .and_then(|folder| world.find_first_child(folder, "Pin"))
        .unwrap();
    let label = world.find_first_child(pin_now, "ReviewLabel").unwrap();
    assert_eq!(world.get(label).unwrap().class(), ClassName::BillboardGui);
    let set_now = world
        .find_first_child(world.data_layer_service(), "Facade")
        .unwrap();
    let lines: Vec<_> = app.output.lines().iter().map(|l| l.text.clone()).collect();
    assert_eq!(
        world.get(set_now).unwrap().property("ActiveVariant"),
        Some(&Value::String("B".into())),
        "{lines:#?}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.contains("option set Facade: A, B")),
        "{lines:#?}"
    );
    // The pin is at (0, 6, -20): the character stands 10 in front of it.
    assert!(
        lines.iter().any(|line| line.contains("stood at 0 -10")),
        "{lines:#?}"
    );
    let errors: Vec<_> = app
        .output
        .lines()
        .iter()
        .filter(|line| line.kind == OutputKind::Error)
        .map(|line| line.text.clone())
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
    app.stop();
    let _ = std::fs::remove_dir_all(folder);
}
