use axcenity_core::{ClassName, InstanceId, UDim2, Value, World};
use axcenity_script::{OutputKind, ScriptRuntime};

use super::*;

fn block(id: u64, kind: BlockKind) -> Block {
    Block {
        id,
        kind,
        ..Block::new(BlockKind::StopScript)
    }
}

fn started(body: Vec<Block>) -> BlockScript {
    BlockScript {
        blocks: vec![block(1, BlockKind::WhenStarted { body })],
        ..Default::default()
    }
}

fn seconds(value: f64) -> Expression {
    Expression::Number { value }
}

/// A Part named `Pad` and a Frame `Hud.Menu` at (0, 60, 0, 40), and a
/// runtime running `source` as a Script.
fn run(source: &str) -> (World, ScriptRuntime, InstanceId, InstanceId) {
    let mut world = World::new();
    let pad = world.create(ClassName::Part).unwrap();
    world.set_name(pad, "Pad").unwrap();
    world.set_parent(pad, Some(world.workspace())).unwrap();
    let hud = world.create(ClassName::ScreenGui).unwrap();
    world.set_name(hud, "Hud").unwrap();
    world.set_parent(hud, Some(world.workspace())).unwrap();
    let menu = world.create(ClassName::Frame).unwrap();
    world.set_name(menu, "Menu").unwrap();
    world.set_parent(menu, Some(hud)).unwrap();
    world
        .set_property(
            menu,
            "Position",
            Value::UDim2(UDim2::new(0.0, 60.0, 0.0, 40.0)),
        )
        .unwrap();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    let mut runtime = axcenity_gameplay::script_runtime();
    runtime.start_script(&mut world, script, "scripts/Tweens.server.lua", source);
    (world, runtime, pad, menu)
}

/// The Pad's position and the Menu's position and background
/// transparency, each frame for two seconds.
fn motion(source: &str) -> Vec<(Value, Value, Value)> {
    let (mut world, mut runtime, pad, menu) = run(source);
    let mut frames = Vec::new();
    for _ in 0..120 {
        runtime.step(&mut world, 1.0 / 60.0);
        let get = |id: InstanceId, name| world.get(id).unwrap().property(name).unwrap().clone();
        frames.push((
            get(pad, "Position"),
            get(menu, "Position"),
            get(menu, "BackgroundTransparency"),
        ));
    }
    let errors: Vec<String> = runtime
        .take_output()
        .into_iter()
        .filter(|line| line.kind == OutputKind::Error)
        .map(|line| line.text)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    frames
}

fn tween_blocks() -> BlockScript {
    started(vec![
        block(
            2,
            BlockKind::Tween {
                target: "Pad".to_owned().into(),
                property: "Position".to_owned(),
                value: Expression::Vector3 {
                    x: 10.0,
                    y: 0.0,
                    z: 0.0,
                },
                seconds: seconds(1.0),
                style: "Back".to_owned(),
                direction: "InOut".to_owned(),
                repeat_count: None,
                reverses: false,
                wait_until_done: false,
                completed: Vec::new(),
            },
        ),
        block(
            3,
            BlockKind::SlideIn {
                target: "Hud.Menu".to_owned().into(),
                from: "Left".to_owned(),
                seconds: seconds(0.5),
                wait_until_done: false,
                completed: Vec::new(),
            },
        ),
        block(
            4,
            BlockKind::Wait {
                seconds: seconds(1.0),
            },
        ),
        block(
            5,
            BlockKind::FadeOut {
                target: "Hud.Menu".to_owned().into(),
                seconds: seconds(0.5),
                wait_until_done: false,
                completed: Vec::new(),
            },
        ),
    ])
}

/// The same tweens, as someone would type them.
const TYPED: &str = r#"
local TweenService = game:GetService("TweenService")
local menu = world.Hud.Menu

task.spawn(function()
    local info = TweenInfo.new(1, Enum.EasingStyle.Back, Enum.EasingDirection.InOut)
    TweenService:Create(world.Pad, info, {Position = Vector3.new(10, 0, 0)}):Play()
    local onScreen = menu.Position
    menu.Position = Span2.new(onScreen.X.Scale - 1, onScreen.X.Offset, onScreen.Y.Scale, onScreen.Y.Offset)
    TweenService:Create(menu, TweenInfo.new(0.5), {Position = onScreen}):Play()
    task.wait(1)
    TweenService:Create(menu, TweenInfo.new(0.5), {BackgroundTransparency = 1}):Play()
end)
"#;

#[test]
fn tween_blocks_make_the_same_motion_as_typed_tween_service_lua() {
    let lua = translate(&tween_blocks()).unwrap().source;
    assert!(
        lua.starts_with("local TweenService = game:GetService(\"TweenService\")\n"),
        "{lua}"
    );
    let from_blocks = motion(&lua);
    assert_eq!(from_blocks, motion(TYPED));

    // The menu starts a screen to the left, and is back by 0.5 s.
    let x = |frame: usize| match &from_blocks[frame].1 {
        Value::UDim2(position) => position.x,
        other => panic!("{other:?}"),
    };
    assert!(x(0).scale < -0.5, "{:?}", x(0));
    assert_eq!(x(40), axcenity_core::UDim::new(0.0, 60.0));
    // Faded out by 2 s, and the pad went all the way.
    assert_eq!(from_blocks[119].2, Value::Number(1.0));
    assert_eq!(
        from_blocks[119].0,
        Value::Vector3(axcenity_core::Vector3::new(10.0, 0.0, 0.0))
    );
}

#[test]
fn every_slide_edge_and_fade_switches_to_code_and_back() {
    let mut body = Vec::new();
    for (index, edge) in SLIDE_EDGES.iter().enumerate() {
        body.push(block(
            10 + index as u64,
            BlockKind::SlideIn {
                target: "Hud.Menu".to_owned().into(),
                from: (*edge).to_owned(),
                seconds: Expression::Variable {
                    name: "goal".to_owned(),
                },
                wait_until_done: false,
                completed: Vec::new(),
            },
        ));
    }
    body.push(block(
        20,
        BlockKind::FadeIn {
            target: "Hud.Menu".to_owned().into(),
            seconds: seconds(0.25),
            wait_until_done: false,
            completed: Vec::new(),
        },
    ));
    for (index, style) in EASING_STYLES.iter().enumerate() {
        body.push(block(
            30 + index as u64,
            BlockKind::Tween {
                target: "Pad".to_owned().into(),
                property: "Transparency".to_owned(),
                value: seconds(0.5),
                seconds: seconds(2.0),
                style: (*style).to_owned(),
                direction: EASING_DIRECTIONS[index % 3].to_owned(),
                repeat_count: None,
                reverses: false,
                wait_until_done: false,
                completed: Vec::new(),
            },
        ));
    }
    let original = started(body);
    let lua = translate(&original).unwrap().source;
    let back = from_lua(&lua).unwrap();
    assert_eq!(translate(&back).unwrap().source, lua);
    let statements = |script: &BlockScript| {
        let mut kinds = Vec::new();
        script.for_each_block(&mut |block| {
            if !block.kind.is_event() {
                kinds.push(block.kind.clone());
            }
        });
        kinds
    };
    assert_eq!(statements(&back), statements(&original));

    // A block variable named `goal` still sets the time, not the local.
    let (mut world, mut runtime, _, menu) = run(&lua.replace("local goal = 0", "local goal = 2"));
    runtime.step(&mut world, 1.0);
    assert_ne!(
        world.get(menu).unwrap().property("Position"),
        Some(&Value::UDim2(UDim2::new(0.0, 60.0, 0.0, 40.0))),
        "two seconds long, so not there yet"
    );
}

#[test]
fn typed_tweens_become_tween_blocks_and_other_tweens_stay_lua() {
    let typed = r#"local TweenService = game:GetService("TweenService")

task.spawn(function()
    TweenService:Create(world.Pad, TweenInfo.new(2, Enum.EasingStyle.Quad, Enum.EasingDirection.Out), {Transparency = 1}):Play()
    TweenService:Create(world.Pad, TweenInfo.new(2), {Transparency = 1, Color = Color.new(1, 0, 0)}):Play()
    TweenService:Create(world.Pad, TweenInfo.new(1, Enum.EasingStyle.Quad), {Transparency = 1}):Play()
end)
"#;
    let blocks = from_lua(typed).unwrap();
    // The service's declaration is the blocks' own, so it isn't kept.
    let [stack] = blocks.blocks.as_slice() else {
        panic!("{blocks:#?}");
    };
    let BlockKind::WhenStarted { body } = &stack.kind else {
        panic!("{blocks:#?}");
    };
    // Written out in full, as the block writes it, it's a tween block.
    assert_eq!(
        body[0].kind,
        BlockKind::Tween {
            target: "Pad".to_owned().into(),
            property: "Transparency".to_owned(),
            value: seconds(1.0),
            seconds: seconds(2.0),
            style: "Quad".to_owned(),
            direction: "Out".to_owned(),
            repeat_count: None,
            reverses: false,
            wait_until_done: false,
            completed: Vec::new(),
        }
    );
    // Two goals, or a style without a direction, are plain method calls.
    assert!(matches!(&body[1].kind, BlockKind::CallMethod { method, .. } if method == "Play"));
    assert!(matches!(&body[2].kind, BlockKind::CallMethod { method, .. } if method == "Play"));
    assert_eq!(translate(&blocks).unwrap().source.lines().count(), 7);
}

#[test]
fn a_misspelled_easing_or_edge_is_reported() {
    let script = |kind| started(vec![block(2, kind)]);
    let tween = BlockKind::Tween {
        target: "Pad".to_owned().into(),
        property: "Transparency".to_owned(),
        value: seconds(1.0),
        seconds: seconds(1.0),
        style: "Quadratic".to_owned(),
        direction: "Out".to_owned(),
        repeat_count: None,
        reverses: false,
        wait_until_done: false,
        completed: Vec::new(),
    };
    assert_eq!(
        translate(&script(tween)).unwrap_err().to_string(),
        "`Quadratic` isn't an easing style; choose from Linear, Sine, Quad, Cubic, Back, Bounce, Elastic"
    );
    let slide = BlockKind::SlideIn {
        target: "Hud.Menu".to_owned().into(),
        from: "Up".to_owned(),
        seconds: seconds(1.0),
        wait_until_done: false,
        completed: Vec::new(),
    };
    assert_eq!(
        translate(&script(slide)).unwrap_err().to_string(),
        "`Up` isn't an edge; choose from Left, Right, Top, Bottom"
    );
}

#[test]
fn the_easing_menus_offer_engine_enum_items() {
    let lines: Vec<String> = EASING_STYLES
        .iter()
        .map(|name| format!("assert(Enum.EasingStyle.{name})"))
        .chain(
            EASING_DIRECTIONS
                .iter()
                .map(|name| format!("assert(Enum.EasingDirection.{name})")),
        )
        .collect();
    let (_, mut runtime, _, _) = run(&lines.join(
        "
",
    ));
    assert!(runtime.take_output().is_empty());
}

/// `typeof` names a Transform `"Transform"` (ADR-0055), so a clone placed
/// at one takes it whole, turned as it says.
#[test]
fn a_clone_placed_at_a_transform_takes_its_turn() {
    let script = started(vec![block(
        2,
        BlockKind::CloneInto {
            target: "Pad".into(),
            parent: "".into(),
            count: None,
            position: Some(Expression::Code {
                code: "Transform.new(6, 3, 0) * Transform.Angles(0, math.rad(90), 0)".to_owned(),
            }),
            offset_per_clone: None,
            per_clone_positions: None,
        },
    )]);
    let lua = translate(&script).unwrap().source;
    assert!(lua.contains("typeof(_pos) == \"Transform\""), "{lua}");
    let (mut world, mut runtime, pad, _) = run(&lua);
    runtime.step(&mut world, 1.0 / 60.0);
    let errors: Vec<String> = runtime
        .take_output()
        .into_iter()
        .filter(|line| line.kind == OutputKind::Error)
        .map(|line| line.text)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let workspace = world.workspace();
    let clone = world
        .get(workspace)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| id != pad && world.get(id).unwrap().name() == "Pad")
        .expect("a clone");
    let get = |name| world.get(clone).unwrap().property(name).unwrap().clone();
    let Value::Vector3(position) = get("Position") else {
        panic!();
    };
    let Value::Vector3(orientation) = get("Orientation") else {
        panic!();
    };
    let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
    assert!(
        near(position.x, 6.0) && near(position.y, 3.0) && near(position.z, 0.0),
        "{position:?}"
    );
    assert!((orientation.y - 90.0).abs() < 1e-3, "{orientation:?}");
}

/// Tween Pivot moves a TransformValue and follows it, so the part glides
/// to the place and arrives turned as the goal says.
#[test]
fn tween_pivot_glides_the_part_to_its_goal() {
    let script = started(vec![block(
        2,
        BlockKind::TweenPivot {
            target: "Pad".into(),
            position: Expression::Code {
                code: "Transform.new(8, 2, 0) * Transform.Angles(0, math.rad(90), 0)".to_owned(),
            },
            duration: seconds(1.0),
            easing: "Linear".to_owned(),
            direction: "In".to_owned(),
            wait_until_done: false,
            completed: Vec::new(),
        },
    )]);
    let lua = translate(&script).unwrap().source;
    let frames = motion(&lua);
    let x = |frame: &(Value, Value, Value)| match frame.0 {
        Value::Vector3(position) => position.x,
        _ => panic!("not a position"),
    };
    // Half way after half a second, there after a second.
    assert!((x(&frames[29]) - 4.0).abs() < 0.2, "{:?}", frames[29].0);
    assert!((x(&frames[119]) - 8.0).abs() < 1e-3, "{:?}", frames[119].0);
}
