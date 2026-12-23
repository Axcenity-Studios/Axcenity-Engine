use super::*;
use axcenity_platform::fs::PathExt as _;

/// What a new project starts with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Template {
    /// A grey ground plate to build on.
    #[default]
    Ground,
    /// Nothing at all.
    Empty,
    /// The genre templates (Phase 69): whole small games, each a folder in
    /// the repository's `templates/` with the shared pause and settings
    /// menu (`templates/shared/`) copied in.
    FirstPerson,
    ThirdPerson,
    Vehicle,
    TopDown,
    Arena,
    /// A game for a VR headset that also plays on a monitor (VR play,
    /// VR9): made with `XRService` only, and its built game looks for a
    /// headset ([`Template::vr`]).
    VrStarter,
}

/// What every template has (the game menu kit): the pause menu, the
/// settings menu with rebinding, and the save slot. A genre template's own
/// file of the same path is used instead.
const SHARED_FOLDER: &str = "shared";

// The `templates/` files, embedded by `build.rs`.
include!(concat!(env!("OUT_DIR"), "/template_files.rs"));

impl Template {
    pub const ALL: [Template; 8] = [
        Template::Ground,
        Template::Empty,
        Template::FirstPerson,
        Template::ThirdPerson,
        Template::Vehicle,
        Template::TopDown,
        Template::Arena,
        Template::VrStarter,
    ];

    /// The templates that start from (almost) nothing. (The Starter scene
    /// went in unified Phase 92: the genre templates replace it.)
    pub const BLANK: [Template; 2] = [Template::Ground, Template::Empty];

    /// The playable genre templates.
    pub const GAMES: [Template; 6] = [
        Template::FirstPerson,
        Template::ThirdPerson,
        Template::Vehicle,
        Template::TopDown,
        Template::Arena,
        Template::VrStarter,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Template::Ground => "Ground",
            Template::Empty => "Empty",
            Template::FirstPerson => "First Person",
            Template::ThirdPerson => "Third Person",
            Template::Vehicle => "Vehicle",
            Template::TopDown => "Top Down",
            Template::Arena => "Multiplayer Arena",
            Template::VrStarter => "VR Starter",
        }
    }

    /// A short line about the template, short enough for two lines of a
    /// template card. [`Self::details`] has the whole thought.
    pub fn description(self) -> &'static str {
        match self {
            Template::Ground => "A grey ground plate to build on.",
            Template::Empty => "An empty world, for starting from nothing.",
            Template::FirstPerson => "Shoot targets with a blaster and an ammo HUD.",
            Template::ThirdPerson => "Explore, open doors and collect coins.",
            Template::Vehicle => "Race a car round a track against the clock.",
            Template::TopDown => "Click to move, past enemies that hunt you.",
            Template::Arena => "Red against blue, for up to 8 players.",
            Template::VrStarter => "Teleport about and pop orbs with your hands.",
        }
    }

    /// Everything the template starts with, for its tooltip and the New
    /// Project dialog.
    pub fn details(self) -> &'static str {
        match self {
            Template::Ground => {
                "A grey 40 × 40 ground plate to build on, under a sky, with a character to play as and a pad it spawns on."
            }
            Template::Empty => {
                "An empty world under a sky, with a character to play as, for starting from nothing."
            }
            Template::FirstPerson => {
                "Shoot targets in first person with a blaster, with ammo on the HUD."
            }
            Template::ThirdPerson => {
                "Explore as a character: open a door, reach a checkpoint, save your coins."
            }
            Template::Vehicle => "Drive a car round a track against lap times from a data table.",
            Template::TopDown => "Click to move from above, past enemies run by a behavior tree.",
            Template::Arena => {
                "Red against blue for up to 8 players, with a leaderboard, chat and respawns."
            }
            Template::VrStarter => {
                "A game for a VR headset that also plays on a monitor: teleport or walk on the stick, and pop orbs with your hands."
            }
        }
    }

    /// The template's name on the command line (`axcenity-editor
    /// --new-project ... --template <name>`): its folder in `templates/`,
    /// or `ground` and `empty`.
    pub fn command_name(self) -> &'static str {
        match self {
            Template::Ground => "ground",
            Template::Empty => "empty",
            _ => self.folder().unwrap_or("ground"),
        }
    }

    /// The template whose [`command_name`](Self::command_name) is `name`.
    pub fn from_command_name(name: &str) -> Option<Template> {
        Template::ALL
            .into_iter()
            .find(|template| template.command_name() == name)
    }

    /// The template's folder in `templates/`, for the genre templates.
    pub fn folder(self) -> Option<&'static str> {
        match self {
            Template::Ground | Template::Empty => None,
            Template::FirstPerson => Some("first-person"),
            Template::ThirdPerson => Some("third-person"),
            Template::Vehicle => Some("vehicle"),
            Template::TopDown => Some("top-down"),
            Template::Arena => Some("arena"),
            Template::VrStarter => Some("vr-starter"),
        }
    }

    /// The template's picture for New Project (a PNG, 320 × 180), which
    /// also starts as the new project's `thumbnail.png`.
    pub fn picture(self) -> Option<&'static [u8]> {
        let folder = self.folder()?;
        TEMPLATE_FILES
            .iter()
            .find(|(template, path, _)| *template == folder && *path == THUMBNAIL_FILE)
            .map(|(_, _, bytes)| *bytes)
    }

    /// Every file a project made from this template starts with, by its
    /// path in the project: the shared files (the game menu kit), then a
    /// genre template's own (which win).
    pub fn files(self) -> Vec<(&'static str, &'static [u8])> {
        let mut files: Vec<(&str, &[u8])> = Vec::new();
        for wanted in std::iter::once(SHARED_FOLDER).chain(self.folder()) {
            for (template, path, bytes) in TEMPLATE_FILES {
                if *template != wanted {
                    continue;
                }
                match files.iter_mut().find(|(have, _)| have == path) {
                    Some(file) => file.1 = bytes,
                    None => files.push((path, bytes)),
                }
            }
        }
        files
    }

    /// Whether its players are the default character: a project made from
    /// it gets [`crate::add_default_game_character`]'s files (the human
    /// base and the described character when the engine's library is
    /// found), and its world's
    /// `StarterPlayer.StarterCharacter` names the `Character` prefab. The
    /// first-person and top-down templates place characters of their own.
    pub fn has_default_character(self) -> bool {
        !matches!(self, Template::FirstPerson | Template::TopDown)
    }

    /// Whether a game built from it plays in a VR headset
    /// ([`VrSupport`]): the VR Starter's does when one is there, and on a
    /// monitor otherwise.
    pub fn vr(self) -> VrSupport {
        match self {
            Template::VrStarter => VrSupport::Optional,
            _ => VrSupport::Off,
        }
    }

    pub(super) fn world(self) -> &'static str {
        match self {
            Template::Ground => GROUND_WORLD,
            Template::Empty => EMPTY_WORLD,
            // The genre templates have their own `world.json`.
            _ => EMPTY_WORLD,
        }
    }

    /// The world a new project from it starts with: a blank template's
    /// world with the game menu placed in its Workspace (a genre
    /// template's own `world.json` places it already).
    fn world_with_game_menu(self) -> String {
        let text = self.world();
        if !Template::BLANK.contains(&self) {
            return text.to_owned();
        }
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

// New worlds use Neutral tone mapping and automatic exposure; a world saved
// without them is Classic, with a fixed exposure.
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
      "StarterCharacter": "assets/prefabs/Character.prefab.json"
    }
  },
  "lighting": {
    "properties": {
      "ToneMapping": "Neutral",
      "AutoExposure": true,
      "ExposureDarkKeep": 0.5,
      "ExposureBrightenSpeed": 0.5,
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
      "StarterCharacter": "assets/prefabs/Character.prefab.json"
    }
  },
  "lighting": {
    "properties": {
      "ToneMapping": "Neutral",
      "AutoExposure": true,
      "ExposureDarkKeep": 0.5,
      "ExposureBrightenSpeed": 0.5,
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
    let mut manifest = serde_json::json!({
        "name": name,
        "format_version": FORMAT_VERSION,
        "engine": { "created_with": engine, "saved_with": engine },
    });
    if template.vr() != VrSupport::Off
        && let Ok(vr) = serde_json::to_value(template.vr())
    {
        manifest["vr"] = vr;
    }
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
    let files = if game_menu || template.folder().is_some() {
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
