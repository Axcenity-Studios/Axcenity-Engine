use super::*;
use axcenity_core::Value;
use axcenity_platform::fs::PathExt as _;

/// What a new project starts with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Template {
    /// A grey ground plate to build on.
    #[default]
    Ground,
    /// Nothing at all.
    Empty,
}

/// What every template has (the game menu kit): the pause menu, the
/// settings menu with rebinding, and the save slot. It's the repository's
/// `templates/shared/`. (The genre templates that had folders beside it,
/// Phase 69, were removed on 2026-12-23: the Arena is the sample project
/// `arena` now, [`crate::create_project_from_sample`].)
const SHARED_FOLDER: &str = "shared";
/// The review kit's folder in `templates/`.
const REVIEW_FOLDER: &str = "review";

// The `templates/` files, embedded by `build.rs`.
include!(concat!(env!("OUT_DIR"), "/template_files.rs"));

impl Template {
    pub const ALL: [Template; 2] = [Template::Ground, Template::Empty];

    /// The templates that start from (almost) nothing: all of them.
    pub const BLANK: [Template; 2] = Template::ALL;

    pub fn name(self) -> &'static str {
        match self {
            Template::Ground => "Ground",
            Template::Empty => "Empty",
        }
    }

    /// A short line about the template, short enough for two lines of a
    /// template card. [`Self::details`] has the whole thought.
    pub fn description(self) -> &'static str {
        match self {
            Template::Ground => "A gray ground plate to build on.",
            Template::Empty => "An empty world, for starting from nothing.",
        }
    }

    /// Everything the template starts with, for its tooltip and the New
    /// Project dialog.
    pub fn details(self) -> &'static str {
        match self {
            Template::Ground => {
                "A gray 40 × 40 ground plate to build on, under a sky, with a character to play as and a pad it spawns on."
            }
            Template::Empty => {
                "An empty world under a sky, with a character to play as, for starting from nothing."
            }
        }
    }

    /// The template's name on the command line (`axcenity-editor
    /// --new-project ... --template <name>`): `ground` or `empty`.
    pub fn command_name(self) -> &'static str {
        match self {
            Template::Ground => "ground",
            Template::Empty => "empty",
        }
    }

    /// The template whose [`command_name`](Self::command_name) is `name`.
    pub fn from_command_name(name: &str) -> Option<Template> {
        Template::ALL
            .into_iter()
            .find(|template| template.command_name() == name)
    }

    /// Every file a project made from this template starts with, by its
    /// path in the project: the game menu kit's.
    pub fn files(self) -> Vec<(&'static str, &'static [u8])> {
        game_menu_files()
    }

    /// Whether its players are the default character: a project made from
    /// it gets [`crate::add_default_game_character`]'s files (the human
    /// base and the described character when the engine's library is
    /// found), and its world's `StarterPlayer.StarterCharacter` names the
    /// `Character` prefab. Every template's are.
    pub fn has_default_character(self) -> bool {
        true
    }

    pub(super) fn world(self) -> &'static str {
        match self {
            Template::Ground => GROUND_WORLD,
            Template::Empty => EMPTY_WORLD,
        }
    }

    /// The world a new project from it starts with: the template's world
    /// with the game menu placed in its Workspace.
    fn world_with_game_menu(self) -> String {
        let text = self.world();
        let mut world: serde_json::Value =
            serde_json::from_str(text).expect("the blank worlds are JSON");
        let workspace = world["workspace"]
            .as_object_mut()
            .expect("the blank worlds have a World");
        let children = workspace
            .entry("children")
            .or_insert_with(|| serde_json::Value::Array(Vec::new()));
        if let Some(children) = children.as_array_mut() {
            children.push(game_menu_placement());
        }
        serde_json::to_string_pretty(&world).unwrap_or_else(|_| text.to_owned()) + "\n"
    }
}

/// The game menu prefab, as the kit places it in a world's Workspace.
pub const GAME_MENU_PREFAB: &str = "assets/prefabs/GameMenu.prefab.json";

/// A linked copy of the game menu prefab, as `world.json` writes it.
fn game_menu_placement() -> serde_json::Value {
    serde_json::json!({
        "class": "Screen",
        "name": "GameMenu",
        "prefab": GAME_MENU_PREFAB,
    })
}

/// The game menu kit (`templates/shared/`): its prefab and mark, `menu.css`,
/// its scripts and save slot, and its game test, by path in a project.
pub fn game_menu_files() -> Vec<(&'static str, &'static [u8])> {
    TEMPLATE_FILES
        .iter()
        .filter(|(template, _, _)| *template == SHARED_FOLDER)
        .map(|(_, path, bytes)| (*path, *bytes))
        .collect()
}

/// Adds the game menu kit's files to the project in `folder`, leaving its
/// game test out (it expects a character to hold still) and keeping every
/// file the project has already (an earlier kit, perhaps changed). Returns
/// the paths written, in the kit's order. The caller places the prefab
/// ([`GAME_MENU_PREFAB`]).
pub fn add_game_menu(folder: &Path) -> Result<Vec<&'static str>, SaveError> {
    let mut written = Vec::new();
    for (path, bytes) in game_menu_files() {
        let target = folder.join(path);
        if path.starts_with("tests/") || target.fs_exists() {
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(SaveError::new(parent))?;
        }
        fs::write(&target, bytes).map_err(SaveError::new(&target))?;
        written.push(path);
    }
    Ok(written)
}

/// The review kit's prefab (engineering toolkit M9), placed in the
/// Workspace like the game menu's.
pub const REVIEW_PREFAB: &str = "assets/prefabs/Review.prefab.json";

/// The review kit (`templates/review/`): its prefab, `review.css` and its
/// two scripts, by path in a project, and the game menu kit's LocalGui
/// module it claims its Screen with.
pub fn review_kit_files() -> Vec<(&'static str, &'static [u8])> {
    TEMPLATE_FILES
        .iter()
        .filter(|(template, path, _)| {
            *template == REVIEW_FOLDER
                || (*template == SHARED_FOLDER && *path == "scripts/LocalGui.module.lua")
        })
        .map(|(_, path, bytes)| (*path, *bytes))
        .collect()
}

/// Adds the review kit's files to the project in `folder`, keeping every
/// file the project has already. Returns the paths written. The caller
/// places the prefab ([`REVIEW_PREFAB`]).
pub fn add_review_kit(folder: &Path) -> Result<Vec<&'static str>, SaveError> {
    let mut written = Vec::new();
    for (path, bytes) in review_kit_files() {
        let target = folder.join(path);
        if target.fs_exists() {
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(SaveError::new(parent))?;
        }
        fs::write(&target, bytes).map_err(SaveError::new(&target))?;
        written.push(path);
    }
    Ok(written)
}

// New worlds use Neutral tone mapping and automatic exposure; a world saved
// without them is Classic, with a fixed exposure. Their exposure keeps half
// of a dark scene's darkness and may brighten up to 4 stops: a room by day
// is 5 to 6 stops under the street, so with the class's 2-stop limit every
// daylit room stopped at the limit and read grey-blue (2026-12-29); a room
// lit by its lamps at night needs under 2.
// The blank ones start under the engine's own sky: an Atmosphere (the sky
// is sunlight scattered by air, so it follows ClockTime to sunset and night)
// and fair-weather Clouds, at the built-in Clear preset's hour and cover
// (`anim::environment::built_in`). At latitude 40 that sun stands 45.7° up,
// about where the HDRI sky they had until 2026-12-23 put it (47.9°), so
// shadows are as long as before. Their players' character is the default
// humanoid (`default_humanoid.rs`); `create_project_from` writes its files.

pub(super) const EMPTY_WORLD: &str = r#"{
  "format_version": 1,
  "workspace": {},
  "starter_player": {
    "properties": {
      "StarterCharacter": "assets/prefabs/Character.prefab.json",
      "CharacterReactions": true
    }
  },
  "lighting": {
    "properties": {
      "ToneMapping": "Neutral",
      "AutoExposure": true,
      "ExposureDarkKeep": 0.33,
      "AutoWhiteBalance": true,
      "ExposureBrightenSpeed": 0.5,
      "MaxExposure": 6,
      "LocalExposure": 0.3,
      "Moonlight": "Moonlight.Natural",
      "GroundFromWorld": true,
      "ClockTime": 13.4,
      "GeographicLatitude": 40
    },
    "children": [
      {
        "class": "Atmosphere",
        "name": "Atmosphere"
      },
      {
        "class": "Clouds",
        "name": "Clouds",
        "properties": {
          "Cover": 0.3
        }
      }
    ]
  }
}
"#;

pub(super) const GROUND_WORLD: &str = r#"{
  "format_version": 1,
  "workspace": {
    "children": [
      {
        "class": "Part",
        "name": "Ground",
        "properties": {
          "Anchored": true,
          "Locked": true,
          "Position": [0, -0.5, 0],
          "Size": [40, 1, 40],
          "Color": [0.35, 0.37, 0.4]
        }
      },
      {
        "class": "SpawnPoint",
        "name": "SpawnPoint",
        "properties": {
          "Position": [0, 0.5, 0],
          "Size": [6, 1, 6],
          "Duration": 0
        }
      }
    ]
  },
  "starter_player": {
    "properties": {
      "StarterCharacter": "assets/prefabs/Character.prefab.json",
      "CharacterReactions": true
    }
  },
  "lighting": {
    "properties": {
      "ToneMapping": "Neutral",
      "AutoExposure": true,
      "ExposureDarkKeep": 0.33,
      "AutoWhiteBalance": true,
      "ExposureBrightenSpeed": 0.5,
      "MaxExposure": 6,
      "LocalExposure": 0.3,
      "Moonlight": "Moonlight.Natural",
      "GroundFromWorld": true,
      "ClockTime": 13.4,
      "GeographicLatitude": 40
    },
    "children": [
      {
        "class": "Atmosphere",
        "name": "Atmosphere"
      },
      {
        "class": "Clouds",
        "name": "Clouds",
        "properties": {
          "Cover": 0.3
        }
      }
    ]
  }
}
"#;

/// What a new project's world sets on an object of `class` where that
/// differs from the class's own default: on its services (Lighting's tone
/// mapping, auto exposure and time of day, StarterPlayer's character) and,
/// with `in_lighting`, on the sky's objects directly in Lighting (its
/// Clouds' cover). This is "normal" for those settings, what ↺ in
/// Properties sets them back to; anything else starts at its class's
/// default. Every built-in template's Lighting is the same, so the Ground
/// template's is read.
pub fn new_project_values(class: ClassName, in_lighting: bool) -> &'static [(&'static str, Value)] {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    type Starts = HashMap<(ClassName, bool), Vec<(&'static str, Value)>>;
    static STARTS: OnceLock<Starts> = OnceLock::new();
    let starts = STARTS.get_or_init(|| {
        let mut starts = Starts::new();
        let Ok(world) = parse_world(GROUND_WORLD) else {
            return starts;
        };
        let mut note = |id: InstanceId, in_lighting: bool| {
            let Some(instance) = world.get(id) else {
                return;
            };
            let defaults = instance.class().default_properties();
            let changed: Vec<(&'static str, Value)> = instance
                .properties()
                .filter(|(name, value)| {
                    !defaults
                        .iter()
                        .any(|(default, start)| default == name && start == *value)
                })
                .map(|(name, value)| (name, value.clone()))
                .collect();
            if !changed.is_empty() {
                starts
                    .entry((instance.class(), in_lighting))
                    .or_insert(changed);
            }
        };
        let root = world.root();
        for &service in world
            .get(root)
            .map(|root| root.children())
            .unwrap_or_default()
        {
            note(service, false);
        }
        let lighting = world.lighting();
        for &child in world
            .get(lighting)
            .map(|lighting| lighting.children())
            .unwrap_or_default()
        {
            note(child, true);
        }
        starts
    });
    starts
        .get(&(class, in_lighting))
        .map_or(&[], |values| values.as_slice())
}

/// Makes a new project called `name` in a new folder inside `parent`, with a
/// ground plate in its world, and returns the folder: the Ground template
/// without the game menu kit, for tools and tests that want a plain world.
/// New Project uses [`create_project_from`].
pub fn create_project(parent: &Path, name: &str) -> Result<PathBuf, SaveError> {
    create_project_with(parent, name, Template::Ground, false)
}

/// Makes a new project called `name` from `template` in a new folder inside
/// `parent`, and returns the folder. The folder is named after the project
/// (characters filesystems don't allow become `-`). Fails (see
/// [`SaveError::already_exists`]) rather than touching a folder that exists.
pub fn create_project_from(
    parent: &Path,
    name: &str,
    template: Template,
) -> Result<PathBuf, SaveError> {
    create_project_with(parent, name, template, true)
}

/// [`create_project_from`], with the game menu kit (`game_menu`) or
/// without it (a blank template's world and files alone).
fn create_project_with(
    parent: &Path,
    name: &str,
    template: Template,
    game_menu: bool,
) -> Result<PathBuf, SaveError> {
    let folder = make_project_folder(parent, name)?;
    let name = name.trim();
    let engine = axcenity_release::Version::current().to_string();
    let manifest = serde_json::json!({
        "name": name,
        "format_version": FORMAT_VERSION,
        "engine": { "created_with": engine, "saved_with": engine },
    });
    let manifest_text = serde_json::to_string_pretty(&manifest).unwrap_or_default();
    let mut written = fs::create_dir(folder.join(SCRIPTS_FOLDER))
        .map_err(SaveError::new(&folder))
        .and_then(|()| write_through_temporary(&folder.join(MANIFEST_FILE), &manifest_text))
        .and_then(|()| {
            let world = if game_menu {
                template.world_with_game_menu()
            } else {
                template.world().to_owned()
            };
            write_through_temporary(&folder.join(WORLD_FILE), &world)
        });
    if template.has_default_character() {
        // The human base and its default character (`game_character.rs`).
        let shipped = crate::shipped_character_library();
        written = written.and_then(|()| {
            crate::add_default_game_character(&folder, shipped.as_deref()).map(|_| ())
        });
    }
    let files = if game_menu {
        template.files()
    } else {
        Vec::new()
    };
    for (path, bytes) in files {
        if written.is_err() {
            break;
        }
        let path = folder.join(path);
        written = match path.parent() {
            Some(parent) => fs::create_dir_all(parent).map_err(SaveError::new(parent)),
            None => Ok(()),
        }
        .and_then(|()| fs::write(&path, bytes).map_err(SaveError::new(&path)));
    }
    if let Err(err) = written {
        // Don't leave a half-made project behind.
        let _ = fs::remove_dir_all(&folder);
        return Err(err);
    }
    Ok(folder)
}

/// Makes the empty folder for a new project called `name` inside `parent`,
/// named after it (characters file systems don't allow become `-`), and
/// returns it. Fails (see [`SaveError::already_exists`]) rather than touch
/// a folder that exists.
pub(crate) fn make_project_folder(parent: &Path, name: &str) -> Result<PathBuf, SaveError> {
    let name = name.trim();
    let folder_name: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let folder_name = folder_name.trim().trim_end_matches('.');
    let folder = parent.join(folder_name);
    if name.is_empty() || folder_name.is_empty() {
        return Err(SaveError::new(&folder)(std::io::Error::new(
            ErrorKind::InvalidInput,
            "the project needs a name",
        )));
    }
    // The folder it goes in is made if it isn't there yet (the default
    // "Axcenity Projects", or a typed one).
    fs::create_dir_all(parent).map_err(SaveError::new(parent))?;
    // `create_dir` (not `_all`) fails if the folder is already there.
    fs::create_dir(&folder).map_err(SaveError::new(&folder))?;
    Ok(folder)
}

#[cfg(test)]
mod new_project_values_tests {
    use super::*;

    /// A new project's Lighting and sky start as the templates set them,
    /// which is what ↺ in Properties sets back to; a Part has nothing of
    /// its own.
    #[test]
    fn new_project_values_are_the_templates_lighting_and_sky() {
        let lighting = new_project_values(ClassName::Lighting, false);
        let get = |values: &[(&str, Value)], name: &str| {
            values
                .iter()
                .find(|(had, _)| *had == name)
                .map(|(_, value)| value.clone())
        };
        assert_eq!(get(lighting, "AutoExposure"), Some(Value::Bool(true)));
        assert_eq!(get(lighting, "MaxExposure"), Some(Value::Number(6.0)));
        assert_eq!(get(lighting, "LocalExposure"), Some(Value::Number(0.3)));
        // New projects' night is a natural moon's; older ones (the class's
        // default) keep the bright moon until it's changed.
        assert!(matches!(
            get(lighting, "Moonlight"),
            Some(Value::EnumItem(item)) if item.item == "Natural"
        ));
        assert_eq!(get(lighting, "ClockTime"), Some(Value::Number(13.4)));
        // New projects' ground bounces the light of what's drawn round the
        // camera; older ones (the class's default) keep GroundColor's.
        assert_eq!(get(lighting, "GroundFromWorld"), Some(Value::Bool(true)));
        let clouds = new_project_values(ClassName::Clouds, true);
        assert_eq!(get(clouds, "Cover"), Some(Value::Number(0.3)));
        // A Clouds somewhere else starts at its class's default.
        assert!(new_project_values(ClassName::Clouds, false).is_empty());
        assert!(new_project_values(ClassName::Part, false).is_empty());
        // New projects' characters react to their surroundings; older
        // projects' (the class's default) don't until it's turned on.
        let starter = new_project_values(ClassName::StarterPlayer, false);
        assert_eq!(get(starter, "CharacterReactions"), Some(Value::Bool(true)));
        for world in [GROUND_WORLD, EMPTY_WORLD] {
            let world = parse_world(world).unwrap();
            let starter = world.get(world.starter_player()).unwrap();
            assert_eq!(
                starter.property("CharacterReactions"),
                Some(&Value::Bool(true))
            );
        }
        // Only what differs from the class's defaults.
        let defaults = ClassName::Lighting.default_properties();
        for (name, value) in lighting {
            assert!(
                !defaults
                    .iter()
                    .any(|(had, start)| had == name && start == value),
                "{name} is the class's default"
            );
        }
        // Every template starts Lighting the same.
        let ground = parse_world(GROUND_WORLD).unwrap();
        let empty = parse_world(EMPTY_WORLD).unwrap();
        let props = |world: &World| {
            let lighting = world.get(world.lighting()).unwrap();
            lighting
                .properties()
                .map(|(name, value)| (name, value.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(props(&ground), props(&empty));
    }
}
