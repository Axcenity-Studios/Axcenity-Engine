//! The game menu, built in: a game played in a VR headset that has no menu
//! of its own gets the templates' game menu kit (`templates/shared/`) as it
//! starts, so its players can pause it and change their settings and how
//! they move in the headset (the menu's VR page). The kit is added to the
//! running copy of the game only: nothing is written to the project, and a
//! game with the kit, or any `GameMenu` of its own, keeps its own.

use super::*;

/// The game menu's mark, by path in a project, as its prefab shows it.
pub const GAME_MENU_MARK: &str = "assets/ui/axcenity-mark.png";

/// The built-in menu's stylesheet's name, for messages: not a file of the
/// project's, which may have a `menu.css` of its own.
pub const BUILT_IN_MENU_CSS: &str = "(built-in game menu) menu.css";

/// The name of the kit's menu Screen, and of its ClientScript's file.
const MENU: &str = "GameMenu";
const MENU_SCRIPT: &str = "scripts/GameMenu.client.lua";
const SETTINGS_SCRIPT: &str = "scripts/MenuSettings.module.lua";
const SAVES_SCRIPT: &str = "scripts/GameSaves.server.lua";

/// Whether the game has a menu of its own: an Instance named `GameMenu`
/// anywhere in `world` (the kit's Screen, perhaps changed), or the kit's
/// ClientScript among `scripts`.
pub fn has_game_menu(world: &World, scripts: &[ScriptFile]) -> bool {
    let root = world.root();
    world.find_first_descendant(root, MENU).is_some()
        || scripts.iter().any(|script| script.path == MENU_SCRIPT)
}

/// What [`add_built_in_game_menu`] added that the host shows: the menu's
/// stylesheet and its mark's file.
pub struct BuiltInGameMenu {
    pub stylesheet: StylesheetFile,
    /// [`GAME_MENU_MARK`]'s bytes (a PNG), for the host's assets: the
    /// project doesn't have the file.
    pub mark: &'static [u8],
}

/// Adds the game menu kit to a game about to start that has no menu of its
/// own ([`has_game_menu`]): its `GameMenu` Screen in `world`'s Workspace and
/// its scripts in `scripts`, each where its kind starts. The menu's title is
/// `title` (the game's name), and Save and Load are left off: the game
/// wasn't made with save slots in mind. A script path the project has
/// already is the project's and is kept. Returns `None`, changing nothing,
/// for a game with a menu.
pub fn add_built_in_game_menu(
    world: &mut World,
    scripts: &mut Vec<ScriptFile>,
    title: &str,
) -> Option<BuiltInGameMenu> {
    if has_game_menu(world, scripts) {
        return None;
    }
    let files = game_menu_files();
    let file = |wanted: &str| {
        files
            .iter()
            .find(|(path, _)| *path == wanted)
            .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
    };
    let prefab = file(GAME_MENU_PREFAB).expect("the kit has its prefab");
    let workspace = world.workspace();
    parse_prefab(&prefab, world, workspace).expect("the kit's prefab reads");
    for (path, bytes) in &files {
        let is_script = path.starts_with("scripts/") && path.ends_with(".lua");
        if !is_script || *path == SAVES_SCRIPT || scripts.iter().any(|s| s.path == *path) {
            continue;
        }
        let mut source = String::from_utf8_lossy(bytes).into_owned();
        if *path == SETTINGS_SCRIPT {
            source = built_in_settings(&source, title);
        }
        let instance = add_script_instance(world, path);
        let script = ScriptFile {
            instance,
            path: (*path).to_owned(),
            source,
        };
        // After the last script of its kind (modules, then Scripts, then
        // ClientScripts), so it starts where a file of the project's would.
        let rank = script_order(path).0;
        let at = scripts
            .iter()
            .position(|other| script_order(&other.path).0 > rank)
            .unwrap_or(scripts.len());
        scripts.insert(at, script);
    }
    Some(BuiltInGameMenu {
        stylesheet: StylesheetFile {
            path: BUILT_IN_MENU_CSS.to_owned(),
            source: file("menu.css").expect("the kit has its stylesheet"),
        },
        mark: files
            .iter()
            .find(|(path, _)| *path == GAME_MENU_MARK)
            .map(|(_, bytes)| *bytes)
            .expect("the kit has its mark"),
    })
}

/// The kit's `MenuSettings.module.lua`, for a game that didn't ask for it:
/// its title is the game's, and Save and Load are off.
fn built_in_settings(source: &str, title: &str) -> String {
    let quoted = format!("{title:?}");
    source
        .replace("Title = \"My Game\"", &format!("Title = {quoted}"))
        .replace("SaveAndLoad = true", "SaveAndLoad = false")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_without_a_menu_gets_the_kit_and_one_with_its_own_keeps_it() {
        let mut world = World::new();
        let module = add_script_instance(&mut world, "scripts/Tools.module.lua");
        let server = add_script_instance(&mut world, "scripts/Doors.server.lua");
        let client = add_script_instance(&mut world, "scripts/Hud.client.lua");
        let mut scripts = vec![
            ScriptFile {
                instance: module,
                path: "scripts/Tools.module.lua".to_owned(),
                source: "return {}".to_owned(),
            },
            ScriptFile {
                instance: server,
                path: "scripts/Doors.server.lua".to_owned(),
                source: String::new(),
            },
            ScriptFile {
                instance: client,
                path: "scripts/Hud.client.lua".to_owned(),
                source: String::new(),
            },
        ];
        assert!(!has_game_menu(&world, &scripts));

        let menu = add_built_in_game_menu(&mut world, &mut scripts, "Overgrown \"Street\"")
            .expect("a game without a menu gets one");
        assert_eq!(menu.stylesheet.path, BUILT_IN_MENU_CSS);
        assert!(menu.stylesheet.source.contains(".gm-"));
        assert!(menu.mark.starts_with(b"\x89PNG"));
        let workspace = world.workspace();
        let screen = world
            .find_first_child(workspace, "GameMenu")
            .expect("placed");
        assert_eq!(world.get(screen).unwrap().class(), ClassName::ScreenGui);

        // The kit's scripts, each with its kind, the save slot left out.
        let paths: Vec<&str> = scripts.iter().map(|script| script.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "scripts/Tools.module.lua",
                "scripts/LocalGui.module.lua",
                "scripts/MenuSettings.module.lua",
                "scripts/Doors.server.lua",
                "scripts/GameMenu.server.lua",
                "scripts/Hud.client.lua",
                "scripts/GameMenu.client.lua",
            ]
        );
        let settings = &scripts[2].source;
        assert!(
            settings.contains(r#"Title = "Overgrown \"Street\"""#),
            "{settings}"
        );
        assert!(settings.contains("SaveAndLoad = false"));
        assert!(settings.contains("VRPage = true"));

        // Asked again (a game restarted), nothing more is added.
        let count = scripts.len();
        assert!(add_built_in_game_menu(&mut world, &mut scripts, "Again").is_none());
        assert_eq!(scripts.len(), count);
    }

    #[test]
    fn a_project_with_the_kit_or_its_own_game_menu_keeps_it() {
        let mut world = World::new();
        let mut scripts = Vec::new();
        let instance = add_script_instance(&mut world, MENU_SCRIPT);
        scripts.push(ScriptFile {
            instance,
            path: MENU_SCRIPT.to_owned(),
            source: String::new(),
        });
        assert!(add_built_in_game_menu(&mut world, &mut scripts, "Game").is_none());

        let mut world = World::new();
        let own = world.create(ClassName::ScreenGui).unwrap();
        world.set_name(own, "GameMenu").unwrap();
        let workspace = world.workspace();
        world.set_parent(own, Some(workspace)).unwrap();
        let mut scripts = Vec::new();
        assert!(add_built_in_game_menu(&mut world, &mut scripts, "Game").is_none());
        assert!(scripts.is_empty());
    }

    #[test]
    fn every_template_has_a_menu_of_its_own() {
        let parent = std::env::temp_dir().join(format!(
            "axcenity-built-in-menu-test-{}",
            axcenity_platform::process_id()
        ));
        for (n, template) in Template::ALL.into_iter().enumerate() {
            let folder = create_project_from(&parent, &format!("Game {n}"), template).unwrap();
            let project = load(&folder).unwrap();
            assert!(
                has_game_menu(&project.world, &project.scripts),
                "{template:?}"
            );
        }
        let _ = axcenity_platform::fs::remove_dir_all(&parent);
    }
}
