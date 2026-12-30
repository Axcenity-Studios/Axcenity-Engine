//! Checks across every game system: what they add matches what the API
//! definitions describe.

use axcenity_core::{ClassName, World};
use axcenity_script::{OutputKind, ScriptRuntime};

use crate::script_runtime;

const FRAME: f64 = 1.0 / 60.0;

/// The output's prints, and errors marked `error: `.
fn lines(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text.replace('\t', " "),
            _ => format!("error: {}", line.text),
        })
        .collect()
}

/// Every Instance method a system adds is described, and exists on both
/// sides.
#[test]
fn described_system_methods_are_the_installed_ones_and_exist() {
    use axcenity_script::GameSystem;
    use axcenity_script::system::DESCRIBED_SYSTEM_METHODS;

    let lua = mlua::Lua::new();
    let abilities = crate::AbilitySystem::default();
    let character = crate::CharacterSystem::default();
    let descriptions = crate::DescriptionSystem::default();
    let tools = crate::ToolSystem::default();
    let story = crate::Story::default();
    let paths = crate::PathService::default();
    let installed: Vec<(ClassName, &str)> = [
        &crate::Debris as &dyn GameSystem,
        &abilities,
        &character,
        &descriptions,
        &tools,
        &story,
        &paths,
        &crate::GameplayService,
        &crate::FactionService,
        &crate::ItemService::default(),
        &crate::FirearmService::default(),
        &crate::title_screen::TitleScreenSystem::default(),
        &crate::game_result::GameResultSystem::default(),
        &crate::MechanismSystem::default(),
        &crate::CombatSystem::default(),
    ]
    .iter()
    .flat_map(|system| system.methods(&lua).unwrap())
    .map(|(class, name, _)| (class, name))
    .collect();
    assert_eq!(installed, DESCRIBED_SYSTEM_METHODS);

    let checks: Vec<String> = DESCRIBED_SYSTEM_METHODS
        .iter()
        .map(|(class, name)| {
            // A service can't be made: scripts get the game's.
            let sample = if class.is_service() {
                format!("game:GetService('{class}')")
            } else {
                format!("Instance.new('{class}')")
            };
            format!("assert(type({sample}.{name}) == 'function', '{class}:{name}')")
        })
        .collect();
    let source = format!("{}\nprint('checked')", checks.join("\n"));
    assert_eq!(run_both_sides(&source), ["checked", "checked"]);
}

/// Runs `source` as a Script and as a LocalScript for one frame, and
/// returns the output.
fn run_both_sides(source: &str) -> Vec<String> {
    let mut world = World::new();
    let mut runtime = script_runtime();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(&mut world, script, "scripts/check.server.lua", source);
    let local = world.create(ClassName::LocalScript).unwrap();
    world
        .set_parent(local, Some(world.starter_player_scripts()))
        .unwrap();
    runtime.start_script(&mut world, local, "scripts/check.client.lua", source);
    runtime.step(&mut world, FRAME);
    lines(&mut runtime)
}

/// What `script`'s definition tests skip, because a bare runtime lacks it,
/// is checked here: every service a system adds is described, and every
/// described member of it exists on both sides.
#[test]
fn described_system_services_are_the_installed_ones_and_their_members_exist() {
    use axcenity_script::system::DESCRIBED_SYSTEM_SERVICES;
    use axcenity_script::{ApiKind, GameSystem, api_reference};

    let abilities = crate::AbilitySystem::default();
    let character = crate::CharacterSystem::default();
    let descriptions = crate::DescriptionSystem::default();
    let tools = crate::ToolSystem::default();
    let story = crate::Story::default();
    let paths = crate::PathService::default();
    let installed: Vec<&str> = [
        &crate::Debris as &dyn GameSystem,
        &abilities,
        &character,
        &descriptions,
        &tools,
        &story,
        &paths,
        &crate::GameplayService,
        &crate::FactionService,
        &crate::ItemService::default(),
        &crate::FirearmService::default(),
    ]
    .iter()
    .flat_map(|system| system.services().iter().copied())
    .collect();
    assert_eq!(installed, DESCRIBED_SYSTEM_SERVICES);

    let reference = api_reference();
    let mut checks = Vec::new();
    for service in DESCRIBED_SYSTEM_SERVICES {
        // Every system service is also `game.<Name>`; the definitions
        // describe that for some (`game.Debris`).
        checks.push(format!("assert(game.{service} ~= nil, 'game.{service}')"));
        let members: Vec<_> = reference
            .iter()
            .filter(|entry| entry.owner == *service)
            .collect();
        assert!(!members.is_empty(), "{service} has described members");
        for entry in members {
            let name = &entry.name;
            checks.push(match entry.kind {
                ApiKind::Function => format!(
                    "assert(type(game:GetService('{service}').{name}) == 'function', '{service}:{name}')"
                ),
                _ => format!("assert(game:GetService('{service}').{name} ~= nil, '{service}.{name}')"),
            });
        }
    }
    // Value types a system makes, with a sample of each.
    use axcenity_script::system::DESCRIBED_SYSTEM_TYPES;
    let samples = [
        ("Path", "game:GetService('PathService'):CreatePath()"),
        (
            "Recoil",
            "game:GetService('FirearmService'):CreateRecoil({ Cartridge = '9x19mm', Mass = 0.9, Barrel = 0.114 })",
        ),
    ];
    for class in DESCRIBED_SYSTEM_TYPES {
        let (_, sample) = samples
            .iter()
            .find(|(name, _)| name == class)
            .expect("add a sample value for the new system type");
        let members: Vec<_> = reference
            .iter()
            .filter(|entry| entry.owner == *class)
            .collect();
        assert!(!members.is_empty(), "{class} has described members");
        for entry in members {
            let name = &entry.name;
            checks.push(match entry.kind {
                ApiKind::Function => {
                    format!("assert(type(({sample}).{name}) == 'function', '{class}:{name}')")
                }
                // `Reason` is nil until a path fails.
                _ if name == "Reason" => format!("local _ = ({sample}).{name}"),
                _ => format!("assert(({sample}).{name} ~= nil, '{class}.{name}')"),
            });
        }
    }
    let source = format!("{}\nprint('checked')", checks.join("\n"));
    assert_eq!(run_both_sides(&source), ["checked", "checked"]);
}

/// Every Instance property a system keeps that the definitions describe is
/// one an installed system routes, and it reads on both sides.
#[test]
fn described_system_fields_are_kept_and_read() {
    use axcenity_script::GameSystem;
    use axcenity_script::system::DESCRIBED_SYSTEM_FIELDS;

    let abilities = crate::AbilitySystem::default();
    let character = crate::CharacterSystem::default();
    let descriptions = crate::DescriptionSystem::default();
    let tools = crate::ToolSystem::default();
    let story = crate::Story::default();
    let paths = crate::PathService::default();
    let systems = [
        &crate::Debris as &dyn GameSystem,
        &abilities,
        &character,
        &descriptions,
        &tools,
        &story,
        &paths,
        &crate::GameplayService,
        &crate::FactionService,
        &crate::ItemService::default(),
        &crate::FirearmService::default(),
    ];
    let mut checks = vec![
        "local humanoid = Instance.new('Avatar')\nhumanoid.Parent = Instance.new('Model')"
            .to_owned(),
    ];
    for &(class, name) in DESCRIBED_SYSTEM_FIELDS {
        assert!(
            systems.iter().any(
                |system| system.field_names().contains(&name) && system.sets_field(class, name)
            ),
            "{class}.{name} is kept by a system"
        );
        assert_eq!(class, ClassName::Humanoid, "add a sample for {class}");
        checks.push(format!("assert(humanoid.{name} ~= nil, '{class}.{name}')"));
    }
    let source = format!("{}\nprint('checked')", checks.join("\n"));
    assert_eq!(run_both_sides(&source), ["checked", "checked"]);
}
