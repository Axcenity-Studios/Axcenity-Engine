//! The game as the server loaded it once ([`WorldTemplate`]): every room
//! of a multi-room server starts its own world, scripts and physics from
//! it, shared through an `Arc` and never loaded again. A room's world is a
//! copy of the template's, and a copy shares the big read-only parts
//! (Terrain data, the string table) with it until one is changed; the
//! asset caches (models, textures, data tables) are one for every room.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_sim::Sim;

use crate::output::{self, Level};

/// One of the game's Scripts (never a LocalScript: the server has no
/// player of its own), in the order they start.
#[derive(Clone)]
pub struct ScriptSource {
    pub instance: InstanceId,
    pub path: String,
    pub source: String,
}

/// The loaded game, immutable once made.
pub struct WorldTemplate {
    /// The start level's world, data layers set aside and the
    /// StarterCharacter loaded.
    pub world: World,
    /// Every level by name (the start level among them), for LevelService.
    pub levels: BTreeMap<String, World>,
    pub start_level: String,
    /// Scripts inside objects in levels and the StarterCharacter, by path.
    pub code: BTreeMap<String, String>,
    pub scripts: Vec<ScriptSource>,
    pub input_map: axcenity_core::input::InputMap,
    pub assets: Assets,
    /// `--script-memory`, in MiB (0: no limit).
    pub script_memory: Option<usize>,
    pub save_folder: Option<PathBuf>,
    /// `--store`: the DatabaseService file, if not the save folder's.
    pub store: Option<PathBuf>,
    /// The game's hub for HubService (RP-03): this process's own (`--hub`,
    /// or only its rooms'), or another server's (`--hub-join`).
    pub hub: HubLink,
    /// This server's name to the others on the hub (`--hub-name`); a
    /// room's is this and its ID.
    pub hub_name: String,
    /// The hosts server Scripts may send HTTP requests to (the game's
    /// `multiplayer.http_allow`, RP-05).
    pub http_allow: axcenity_fetch::Rules,
    /// `--character-authority`'s `Players.CharacterAuthority`.
    pub character_authority: Option<String>,
    /// `--max-players` (a multi-room server's `--players-per-room`).
    pub max_players: Option<u32>,
}

/// Where a server's HubService goes.
#[derive(Clone)]
pub enum HubLink {
    /// A hub in this process: its rooms share it, and with `--hub` other
    /// servers connect to it.
    Own(axcenity_hub::Hub),
    /// Another server's hub, by address, with its secret.
    Join { address: String, secret: String },
}

impl Default for HubLink {
    fn default() -> Self {
        HubLink::Own(axcenity_hub::Hub::new())
    }
}

impl HubLink {
    /// A client for the server or room called `name`.
    pub fn connect(&self, name: &str) -> axcenity_hub::HubClient {
        match self {
            HubLink::Own(hub) => hub.connect(name),
            HubLink::Join { address, secret } => {
                axcenity_hub::HubClient::connect(address, secret, name)
            }
        }
    }
}

/// What a room is started with besides the template.
#[derive(Clone, Debug, Default)]
pub struct RoomStart {
    /// The room's ID, set as the Workspace's `RoomId` attribute.
    pub id: Option<String>,
    /// `rooms create <template>`'s override, set as the Workspace's
    /// `RoomTemplate` attribute for the game's Scripts to read (to load
    /// that level, say).
    pub template: Option<String>,
}

impl WorldTemplate {
    /// Starts loading the models a player's character is made of on a
    /// thread of its own and returns at once, so the first player to join
    /// doesn't wait for them in the frame they join (production readiness
    /// P5: a second on a debug build, half a second in release). A join
    /// while they load waits only for what is still being read. The thread
    /// gives their `MeshId`s; `None` if it couldn't start.
    pub fn load_character_models(&self) -> Option<std::thread::JoinHandle<Vec<String>>> {
        let world = self.world.clone();
        let assets = self.assets.clone();
        std::thread::Builder::new()
            .name("character models".to_owned())
            .spawn(move || {
                let started = std::time::Instant::now();
                let models =
                    axcenity_gameplay::description::load_starter_character_models(world, &assets);
                if !models.is_empty() {
                    output::server(
                        Level::Info,
                        &format!(
                            "Loaded the {} models of a player's character in {:.1} s",
                            models.len(),
                            started.elapsed().as_secs_f32()
                        ),
                    );
                }
                models
            })
            .ok()
    }

    /// A room's simulation: a copy of the template's world and levels,
    /// with its Scripts started.
    pub fn sim(&self, start: &RoomStart) -> Sim {
        self.make_sim(self.world.clone(), self.levels.clone(), start)
    }

    /// The single-world server's simulation: the template's own world, so
    /// nothing is copied.
    pub fn into_sim(mut self) -> Sim {
        let world = std::mem::replace(&mut self.world, World::new());
        let levels = std::mem::take(&mut self.levels);
        self.make_sim(world, levels, &RoomStart::default())
    }

    fn make_sim(
        &self,
        mut world: World,
        levels: BTreeMap<String, World>,
        start: &RoomStart,
    ) -> Sim {
        let workspace = world.workspace();
        for (name, value) in [("RoomId", &start.id), ("RoomTemplate", &start.template)] {
            if let Some(value) = value {
                let _ = world.set_attribute(workspace, name, Some(Value::String(value.clone())));
            }
        }
        let mut scripts = axcenity_sim::script_runtime();
        scripts.set_dedicated();
        if let Some(mebibytes) = self.script_memory {
            scripts.set_memory_limit(mebibytes << 20);
        }
        scripts.set_assets(self.assets.clone());
        scripts.set_save_folder(self.save_folder.clone());
        scripts.set_store_path(self.store.clone());
        let hub_name = match &start.id {
            Some(room) => format!("{}/{room}", self.hub_name),
            None => self.hub_name.clone(),
        };
        scripts.set_hub(Some(self.hub.connect(&hub_name)), &hub_name);
        scripts.set_http(Some(Box::new(crate::http_out::FetchBackend::new(
            self.http_allow.clone(),
        ))));
        scripts.set_input_map(self.input_map.clone());
        for (path, source) in &self.code {
            scripts.know_code(path, source);
        }
        scripts.set_levels(&self.start_level, &self.start_level, levels);
        for script in &self.scripts {
            scripts.start_script(&mut world, script.instance, &script.path, &script.source);
            crate::print_output(&mut scripts, start.id.as_deref());
        }
        let players = world.players();
        if let Some(authority) = &self.character_authority {
            let _ = world.set_property(
                players,
                "CharacterAuthority",
                Value::String(authority.clone()),
            );
        }
        if let Some(max) = self.max_players {
            let _ = world.set_property(players, "MaxPlayers", Value::Number(f64::from(max)));
        }
        Sim::new(world, scripts, self.assets.clone())
    }
}

/// Makes the template from a loaded project: its world with data layers
/// set aside and the StarterCharacter in, the code of the scripts inside
/// levels' objects, and the Scripts to start.
pub fn from_project(
    folder: &Path,
    project_scripts: &[axcenity_project::ScriptFile],
    input_map: axcenity_core::input::InputMap,
    mut world: World,
    levels: BTreeMap<String, World>,
    start_level: String,
    assets: Assets,
) -> WorldTemplate {
    if let Err(err) = axcenity_project::load_starter_character(folder, &mut world) {
        output::server(Level::Warning, &err.to_string());
    }
    let worlds = levels.values().chain([&world]);
    let code = axcenity_project::level_code(folder, worlds);
    let scripts = project_scripts
        .iter()
        .filter(|script| {
            world.get(script.instance).map(|instance| instance.class())
                != Some(ClassName::LocalScript)
        })
        .map(|script| ScriptSource {
            instance: script.instance,
            path: script.path.clone(),
            source: script.source.clone(),
        })
        .collect();
    WorldTemplate {
        world,
        levels,
        start_level,
        code,
        scripts,
        input_map,
        assets,
        script_memory: None,
        save_folder: None,
        store: None,
        hub: HubLink::default(),
        hub_name: "server".to_owned(),
        http_allow: axcenity_fetch::Rules::default(),
        character_authority: None,
        max_players: None,
    }
}
