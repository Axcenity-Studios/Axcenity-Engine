use std::path::PathBuf;

use axcenity_blocks_runtime::{Block, BlockKind, Expression};

use super::*;

fn temp_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-update-scripts-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn old_blocks() -> BlockScript {
    BlockScript {
        blocks: vec![Block::new(BlockKind::WhenStarted {
            body: vec![
                Block::new(BlockKind::WaitForChild {
                    target: "Player".into(),
                    name: "Humanoid".to_owned(),
                    timeout: None,
                }),
                Block::new(BlockKind::SetProperty {
                    target: "Player.Humanoid".into(),
                    property: "CFrame".to_owned(),
                    value: Expression::Code {
                        code: "CFrame.new(0, 5, 0)".to_owned(),
                    },
                }),
                Block::new(BlockKind::Print {
                    value: Expression::IsA {
                        value: Box::new(Expression::Code {
                            code: "workspace.Door".to_owned(),
                        }),
                        class: "SpawnLocation".to_owned(),
                    },
                }),
                Block::new(BlockKind::SetProperty {
                    target: "Sign".into(),
                    property: "Material".to_owned(),
                    value: Expression::Text {
                        value: "Humanoid".to_owned(),
                    },
                }),
            ],
        })],
        ..Default::default()
    }
}

#[test]
fn a_block_scripts_old_names_change_and_its_own_text_stays() {
    let text = serde_json::to_string_pretty(&old_blocks()).unwrap();
    let (after, changes, kept) = update_block_script(&text).unwrap();
    let script: BlockScript = serde_json::from_str(&after).unwrap();
    let BlockKind::WhenStarted { body } = &script.blocks[0].kind else {
        panic!("{script:?}");
    };
    assert!(matches!(&body[0].kind, BlockKind::WaitForChild { name, .. } if name == "Avatar"));
    let BlockKind::SetProperty {
        target,
        property,
        value,
    } = &body[1].kind
    else {
        panic!();
    };
    assert_eq!(target.as_path(), Some("Player.Avatar"));
    assert_eq!(property, "Transform");
    assert_eq!(
        value,
        &Expression::Code {
            code: "Transform.new(0, 5, 0)".to_owned()
        }
    );
    let BlockKind::Print {
        value: Expression::IsA { value, class },
    } = &body[2].kind
    else {
        panic!();
    };
    assert_eq!(class, "SpawnPoint");
    assert_eq!(
        **value,
        Expression::Code {
            code: "world.Door".to_owned()
        }
    );
    // A text value is the script's own: only `leaderstats` changes.
    assert!(
        matches!(&body[3].kind, BlockKind::SetProperty { value: Expression::Text { value }, .. } if value == "Humanoid")
    );
    assert_eq!(changes.len(), 6, "{changes:?}");
    assert!(changes.iter().all(|change| change.line == 0));
    assert!(kept.is_empty());

    // The translated Lua runs with the names now, and a second update
    // changes nothing.
    let lua = axcenity_blocks_runtime::translate(&script).unwrap().source;
    assert!(lua.contains("Transform.new(0, 5, 0)"), "{lua}");
    let (again, changes, _) = update_block_script(&after).unwrap();
    assert_eq!(again, after);
    assert!(changes.is_empty());
}

#[test]
fn a_project_plan_lists_each_script_with_old_names_and_writes_nothing() {
    let folder = temp_folder("plan");
    fs::create_dir_all(folder.join("scripts")).unwrap();
    fs::create_dir_all(folder.join("objects/Door")).unwrap();
    let old = "local p = workspace.Part\np.CFrame = CFrame.new()\n";
    fs::write(folder.join("scripts/move.server.lua"), old).unwrap();
    fs::write(
        folder.join("scripts/fine.client.lua"),
        "print(world.Part.Transform)\n",
    )
    .unwrap();
    let kept = "local world = {}\nprint(workspace.Name)\n";
    fs::write(folder.join("scripts/kept.module.lua"), kept).unwrap();
    fs::write(
        folder.join("objects/Door/Open.server.blocks.json"),
        serde_json::to_string_pretty(&old_blocks()).unwrap(),
    )
    .unwrap();
    fs::write(folder.join("scripts/broken.server.blocks.json"), "{").unwrap();

    let plan = plan_script_update(&folder);

    let paths: Vec<&str> = plan.updates.iter().map(|u| u.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "scripts/move.server.lua",
            "objects/Door/Open.server.blocks.json"
        ]
    );
    assert_eq!(
        plan.updates[0].after,
        "local p = world.Part\np.Transform = Transform.new()\n"
    );
    assert_eq!(plan.updates[0].changes.len(), 3);
    assert_eq!(plan.change_count(), 9);
    assert_eq!(
        plan.kept,
        [("scripts/kept.module.lua".to_owned(), "workspace".to_owned())]
    );
    assert_eq!(plan.problems.len(), 1, "{:?}", plan.problems);
    assert!(plan.problems[0].contains("broken.server.blocks.json"));

    let files = plan.files();
    assert_eq!(files[0].before.as_deref(), Some(old.as_bytes()));
    // Planning wrote nothing.
    assert_eq!(
        fs::read_to_string(folder.join("scripts/move.server.lua")).unwrap(),
        old
    );
    fs::remove_dir_all(&folder).unwrap();
}
