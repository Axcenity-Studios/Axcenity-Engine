//! What the Explorer's Insert menu offers inside each kind of row, so a
//! right-click on StarterPlayer offers a LocalScript and not a Car.
//!
//! The rules are the [`FITS`] table: one entry for each [`Place`], listing
//! what goes in it. Everything is still one click away under the menu's
//! All Objects submenu, so a rule never makes anything impossible.

use super::{Insertable, is_saved};
use axcenity_core::{ClassName, InstanceId, PartType, World};

/// The kind of row a new object would go in, as far as the Insert menu cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The Workspace itself.
    Workspace,
    /// A Folder, which organizes anything.
    Folder,
    /// A Model: a thing in the world, often a character or a vehicle.
    Model,
    /// A Part, Seat, SpawnLocation or other part class (not a MeshPart).
    Part,
    /// A MeshPart or union: a part with a model, which can be skinned.
    MeshPart,
    /// An Attachment: a point on a part.
    Attachment,
    /// A Spline: a path that roads, buildings and scattered models follow.
    Spline,
    /// A GraphicsVolume (or a fog volume or interior): changes the look
    /// while the camera is in it.
    GraphicsVolume,
    /// Lighting: the sky and the effects on the whole picture.
    Lighting,
    /// ReplicatedStorage: what both the server and players can see.
    ReplicatedStorage,
    /// ServerStorage: templates only the server sees.
    ServerStorage,
    /// ServerScriptService: the server's Scripts.
    ServerScripts,
    /// StarterPlayerScripts: the player's LocalScripts.
    PlayerScripts,
    /// StarterPlayer (PlayerSetup): what each joining Player gets, such
    /// as a Backpack ItemContainer, and LocalScripts.
    PlayerSetup,
    /// SoundService: the audio buses.
    SoundService,
    /// A SoundGroup: an audio bus.
    SoundGroup,
    /// A Sound.
    Sound,
    /// Teams: the sides players are on.
    Teams,
    /// A ScreenGui, BillboardGui or a UI element that holds others.
    Ui,
    /// Anything else that's saved: a light, an effect, a Value, a script.
    Other,
    /// Somewhere nothing is saved, so nothing is inserted: Players, the
    /// chat and data services, and what only exists while the game runs.
    Unsaved,
}

/// What the Insert menu offers inside one [`Place`].
#[derive(Debug)]
pub struct Fits {
    pub place: Place,
    /// The objects that fit, as lists (any order; the menu keeps its own).
    pub objects: &'static [&'static [Insertable]],
    /// The kinds of script that fit.
    pub scripts: &'static [ClassName],
}

/// Lights, which stand on their own or shine from the part they're in.
const LIGHTS: &[Insertable] = &Insertable::LIGHTS;
/// Probes, which work in their part's box (or make one).
const PROBES: &[Insertable] = &Insertable::PROBES;

/// Pieces of play, which stand in the world by themselves: the Workspace
/// and a Folder take them, a Model doesn't ([`Insertable::stands_alone`]).
const PLAY: &[Insertable] = &[
    Insertable::Character,
    Insertable::EnemyFighter,
    Insertable::SpawnLocation,
    Insertable::DamageZone,
    Insertable::Coin,
    Insertable::Checkpoint,
];

/// What fills a world: the Workspace's and a Folder's or Model's content.
const WORLD: &[Insertable] = &[
    Insertable::Part(PartType::Block),
    Insertable::Part(PartType::Ball),
    Insertable::Part(PartType::Cylinder),
    Insertable::Part(PartType::Wedge),
    Insertable::Part(PartType::CornerWedge),
    Insertable::Part(PartType::Capsule),
    Insertable::Model,
    Insertable::Folder,
    Insertable::GraphicsVolume,
    Insertable::WeatherVolume,
    Insertable::WaterVolume,
    Insertable::ProjectedDecal,
    Insertable::Sound,
    Insertable::ReverbZone,
    Insertable::Seat,
    Insertable::Tool,
    Insertable::Vehicle,
    Insertable::VehicleSeat,
    Insertable::Tree,
    Insertable::Camera,
    Insertable::Gear,
    Insertable::ScreenGui,
];

/// What only the Workspace itself takes: whole-scene things the editor
/// always puts there.
const WORKSPACE_ONLY: &[Insertable] = &[
    Insertable::FogVolume,
    Insertable::InteriorVolume,
    Insertable::Sequence,
    Insertable::Spline,
    Insertable::BuildingGenerator,
    Insertable::RoadSign,
    Insertable::TrafficSignal,
    Insertable::PedestrianSignal,
    Insertable::SignalCabinet,
    Insertable::WorkZoneDevice,
    Insertable::Train,
    Insertable::Station,
    Insertable::Ferry,
    Insertable::FerrySlip,
    Insertable::Airliner,
    Insertable::TransitLine,
    Insertable::FloorPlan,
    Insertable::Sketch,
    // How every prompt looks: the game's first one.
    Insertable::PromptStyle,
    // A new character's controller or agent: each makes its own Model.
    Insertable::ThirdPersonController,
    Insertable::FirstPersonController,
    Insertable::NavigationAgent,
    Insertable::HealthBar,
    // A whole Screen of its own.
    Insertable::TitleScreen,
    Insertable::GameResult,
];

/// What a Model takes on top of [`WORLD`]: what makes it a character or
/// a moving thing.
const MODEL: &[Insertable] = &[
    Insertable::Humanoid,
    Insertable::Health,
    Insertable::Fighter,
    Insertable::Ability,
    Insertable::Effect,
    Insertable::Inventory,
    Insertable::ItemContainer,
    Insertable::ThirdPersonController,
    Insertable::FirstPersonController,
    Insertable::NavigationAgent,
    Insertable::Animator,
    Insertable::Animation,
    Insertable::ParticleEmitter,
    Insertable::SplineFollower,
    Insertable::Mechanism,
];

/// What goes on a part: points, lights, effects, sounds, animation and
/// what the player does with it.
const PART: &[Insertable] = &[
    Insertable::Attachment,
    Insertable::ParticleEmitter,
    Insertable::Decal,
    Insertable::SurfacePaint,
    Insertable::Fracture,
    Insertable::Sound,
    Insertable::Animator,
    Insertable::Animation,
    Insertable::ProximityPrompt,
    Insertable::ClickDetector,
    Insertable::Mechanism,
    Insertable::VehicleWheel,
    Insertable::SplineFollower,
    Insertable::BillboardGui,
    Insertable::ThirdPersonController,
    Insertable::FirstPersonController,
    Insertable::NavigationAgent,
];

/// What only a MeshPart's skeleton or face uses.
const MESH_PART: &[Insertable] = &[
    Insertable::Ragdoll,
    Insertable::IKControl,
    Insertable::FaceControls,
];

/// What follows a Spline.
const SPLINE: &[Insertable] = &[
    Insertable::SplineMesh,
    Insertable::SplineScatter,
    Insertable::Hedge,
    Insertable::TerrainPath,
    Insertable::BuildingGenerator,
];

/// What changes the look inside a GraphicsVolume.
const VOLUME: &[Insertable] = &[
    Insertable::Atmosphere,
    Insertable::ColorCorrectionEffect,
    Insertable::ExposureEffect,
    Insertable::FogEffect,
    Insertable::BloomEffect,
];

/// UI that goes inside other UI, and the clips that animate it.
const UI: &[Insertable] = &[
    Insertable::Frame,
    Insertable::TextLabel,
    Insertable::TextButton,
    Insertable::ImageLabel,
    Insertable::TextBox,
    Insertable::PageLayout,
    Insertable::Page,
    Insertable::Table,
    Insertable::ScrollingFrame,
    Insertable::Slider,
    Insertable::Toggle,
    Insertable::Dropdown,
    Insertable::ProgressBar,
    Insertable::ItemGrid,
    Insertable::Counter,
    Insertable::Animation,
];

/// What both sides find in ReplicatedStorage: templates and messengers.
const SHARED: &[Insertable] = &[
    Insertable::Part(PartType::Block),
    Insertable::Part(PartType::Ball),
    Insertable::Part(PartType::Cylinder),
    Insertable::Part(PartType::Wedge),
    Insertable::Part(PartType::CornerWedge),
    Insertable::Part(PartType::Capsule),
    Insertable::Model,
    Insertable::Folder,
    Insertable::RemoteEvent,
    Insertable::PromptStyle,
    Insertable::Messenger(ClassName::RemoteFunction),
    Insertable::Messenger(ClassName::BindableEvent),
    Insertable::Messenger(ClassName::BindableFunction),
];

/// Templates only the server sees.
const SERVER_STORAGE: &[Insertable] = &[
    Insertable::Part(PartType::Block),
    Insertable::Part(PartType::Ball),
    Insertable::Part(PartType::Cylinder),
    Insertable::Part(PartType::Wedge),
    Insertable::Part(PartType::CornerWedge),
    Insertable::Part(PartType::Capsule),
    Insertable::Model,
    Insertable::Folder,
];

/// What ages what it's in (a Weathering): groups and parts take one.
const AGING: &[Insertable] = &[Insertable::Weathering];

const VALUES: &[Insertable] = &Insertable::VALUES;
const SOUND_EFFECTS: &[Insertable] = &Insertable::SOUND_EFFECTS;

/// Scripts run inside an object: a Script on the server, a LocalScript on
/// the player's side.
const OBJECT_SCRIPTS: &[ClassName] = &[ClassName::Script, ClassName::LocalScript];

/// The rules: what the Insert menu offers inside each place.
pub const FITS: &[Fits] = &[
    Fits {
        place: Place::Workspace,
        objects: &[WORLD, PLAY, WORKSPACE_ONLY, LIGHTS, PROBES, VALUES],
        scripts: &[],
    },
    Fits {
        place: Place::Folder,
        objects: &[WORLD, PLAY, LIGHTS, PROBES, AGING, VALUES],
        scripts: OBJECT_SCRIPTS,
    },
    Fits {
        place: Place::Model,
        objects: &[WORLD, MODEL, LIGHTS, PROBES, AGING, VALUES],
        scripts: OBJECT_SCRIPTS,
    },
    Fits {
        place: Place::Part,
        objects: &[PART, LIGHTS, PROBES, AGING, VALUES],
        scripts: OBJECT_SCRIPTS,
    },
    Fits {
        place: Place::MeshPart,
        objects: &[PART, MESH_PART, LIGHTS, PROBES, AGING, VALUES],
        scripts: OBJECT_SCRIPTS,
    },
    Fits {
        place: Place::Attachment,
        objects: &[&[Insertable::ProximityPrompt], VALUES],
        scripts: &[],
    },
    Fits {
        place: Place::Spline,
        objects: &[SPLINE, VALUES],
        scripts: &[],
    },
    Fits {
        place: Place::GraphicsVolume,
        objects: &[VOLUME],
        scripts: &[],
    },
    Fits {
        place: Place::Lighting,
        objects: &[&Insertable::SKY, &Insertable::LENS],
        scripts: &[],
    },
    Fits {
        place: Place::ReplicatedStorage,
        objects: &[SHARED, VALUES],
        scripts: &[ClassName::ModuleScript],
    },
    Fits {
        place: Place::ServerStorage,
        objects: &[SERVER_STORAGE, VALUES],
        scripts: &[],
    },
    Fits {
        place: Place::ServerScripts,
        objects: &[],
        scripts: &[ClassName::Script],
    },
    Fits {
        place: Place::PlayerScripts,
        objects: &[],
        scripts: &[ClassName::LocalScript],
    },
    Fits {
        place: Place::PlayerSetup,
        objects: &[&[Insertable::ItemContainer]],
        scripts: &[ClassName::LocalScript],
    },
    Fits {
        place: Place::SoundService,
        objects: &[&[Insertable::SoundGroup], SOUND_EFFECTS],
        scripts: &[],
    },
    Fits {
        place: Place::SoundGroup,
        objects: &[&[Insertable::SoundGroup], SOUND_EFFECTS],
        scripts: &[],
    },
    Fits {
        place: Place::Sound,
        objects: &[SOUND_EFFECTS],
        scripts: &[],
    },
    Fits {
        place: Place::Teams,
        objects: &[&[Insertable::Team]],
        scripts: &[],
    },
    Fits {
        place: Place::Ui,
        objects: &[UI, VALUES],
        scripts: &[],
    },
    Fits {
        place: Place::Other,
        objects: &[VALUES],
        scripts: &[],
    },
    Fits {
        place: Place::Unsaved,
        objects: &[],
        scripts: &[],
    },
];

impl Place {
    /// What fits in this place, from [`FITS`].
    pub fn fits(self) -> &'static Fits {
        FITS.iter()
            .find(|fits| fits.place == self)
            .expect("every place has a row in FITS")
    }

    /// Whether the Insert menu offers `what` inside this place.
    pub fn takes(self, what: Insertable) -> bool {
        self.fits().objects.iter().any(|list| list.contains(&what))
    }

    /// Whether the Insert menu offers a script of `class` inside this place.
    pub fn takes_script(self, class: ClassName) -> bool {
        self.fits().scripts.contains(&class)
    }
}

/// The kind of place `id` is, for its row's Insert menu.
pub fn place_of(world: &World, id: InstanceId) -> Place {
    let Some(instance) = world.get(id) else {
        return Place::Unsaved;
    };
    // The services, by which one they are.
    let services = [
        (world.workspace(), Place::Workspace),
        (world.lighting(), Place::Lighting),
        (world.replicated_storage(), Place::ReplicatedStorage),
        (world.server_storage(), Place::ServerStorage),
        (world.server_script_service(), Place::ServerScripts),
        (world.starter_player(), Place::PlayerSetup),
        (world.starter_player_scripts(), Place::PlayerScripts),
        (world.sound_service(), Place::SoundService),
        (world.teams(), Place::Teams),
    ];
    if let Some(&(_, place)) = services.iter().find(|(service, _)| *service == id) {
        return place;
    }
    if instance.class().is_service() || !is_saved(world, id) {
        return Place::Unsaved;
    }
    match instance.class() {
        ClassName::Folder => Place::Folder,
        ClassName::Model => Place::Model,
        ClassName::Attachment => Place::Attachment,
        ClassName::Spline => Place::Spline,
        ClassName::GraphicsVolume => Place::GraphicsVolume,
        ClassName::SoundGroup => Place::SoundGroup,
        ClassName::Sound => Place::Sound,
        ClassName::ScreenGui
        | ClassName::BillboardGui
        | ClassName::Frame
        | ClassName::PageLayout
        | ClassName::Table
        | ClassName::ScrollingFrame => Place::Ui,
        class if class.has_model() => Place::MeshPart,
        class if class.is_base_part() => Place::Part,
        _ => Place::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every object a menu offers, so none can be left out of every place.
    fn every_insertable() -> Vec<Insertable> {
        [
            &Insertable::PARTS[..],
            &Insertable::GROUPS,
            &Insertable::CONSTRAINTS,
            &Insertable::LIGHTS,
            &Insertable::PROBES,
            &Insertable::SKY,
            &Insertable::LENS,
            &Insertable::VOLUMES,
            &Insertable::EFFECTS,
            &Insertable::BREAKING,
            &Insertable::ANIMATION,
            &Insertable::AUDIO,
            &Insertable::SOUND_EFFECTS,
            &Insertable::HUMANOIDS,
            &Insertable::CHARACTERS,
            &Insertable::HEALTH,
            &Insertable::INTERACTION,
            &Insertable::SEATS,
            &Insertable::SPAWNING,
            &Insertable::TOOLS,
            &Insertable::VEHICLES,
            &Insertable::NATURE,
            &Insertable::AGENTS,
            &Insertable::SPLINES,
            &Insertable::CHECKPOINTS,
            &Insertable::CAMERAS,
            &Insertable::UI,
            &Insertable::VALUES,
            &Insertable::MESSENGERS,
            &[Insertable::RemoteEvent],
        ]
        .concat()
    }

    #[test]
    fn the_pieces_of_play_are_what_stands_alone() {
        for what in every_insertable().into_iter().chain(PLAY.iter().copied()) {
            assert_eq!(PLAY.contains(&what), what.stands_alone(), "{what:?}");
        }
        assert!(!Place::Model.takes(Insertable::Coin));
        assert!(Place::Folder.takes(Insertable::Coin));
    }

    #[test]
    fn every_place_has_one_row_of_rules() {
        for fits in FITS {
            let rows = FITS.iter().filter(|other| other.place == fits.place);
            assert_eq!(rows.count(), 1, "{:?}", fits.place);
        }
        // `fits` panics for a place with no row.
        for place in [
            Place::Workspace,
            Place::Folder,
            Place::Model,
            Place::Part,
            Place::MeshPart,
            Place::Attachment,
            Place::Spline,
            Place::GraphicsVolume,
            Place::Lighting,
            Place::ReplicatedStorage,
            Place::ServerStorage,
            Place::ServerScripts,
            Place::PlayerScripts,
            Place::PlayerSetup,
            Place::SoundService,
            Place::SoundGroup,
            Place::Sound,
            Place::Teams,
            Place::Ui,
            Place::Other,
            Place::Unsaved,
        ] {
            let _ = place.fits();
        }
    }

    #[test]
    fn everything_the_menus_insert_fits_somewhere() {
        for what in every_insertable() {
            assert!(
                FITS.iter().any(|fits| fits.place.takes(what)),
                "{what:?} fits in no place"
            );
        }
        for class in [
            ClassName::Script,
            ClassName::LocalScript,
            ClassName::ModuleScript,
        ] {
            assert!(FITS.iter().any(|fits| fits.place.takes_script(class)));
        }
    }

    #[test]
    fn services_offer_what_belongs_in_them() {
        let world = World::new();
        let place = |id| place_of(&world, id);
        assert_eq!(place(world.starter_player()), Place::PlayerSetup);
        assert!(place(world.starter_player()).takes(Insertable::ItemContainer));
        assert!(!place(world.starter_player_scripts()).takes(Insertable::ItemContainer));
        assert!(place(world.starter_player()).takes_script(ClassName::LocalScript));
        assert!(!place(world.starter_player()).takes(Insertable::Vehicle));
        assert!(!place(world.starter_player()).takes(Insertable::Part(PartType::Block)));
        assert!(place(world.server_script_service()).takes_script(ClassName::Script));
        assert!(!place(world.server_script_service()).takes_script(ClassName::LocalScript));
        assert!(place(world.lighting()).takes(Insertable::Atmosphere));
        assert!(!place(world.lighting()).takes(Insertable::Part(PartType::Block)));
        assert!(place(world.replicated_storage()).takes(Insertable::RemoteEvent));
        assert!(place(world.teams()).takes(Insertable::Team));
        assert!(!place(world.workspace()).takes(Insertable::Team));
        assert!(!place(world.workspace()).takes(Insertable::Frame));
        assert!(place(world.workspace()).takes(Insertable::ScreenGui));
        assert_eq!(place(world.players()), Place::Unsaved);
        assert!(Place::Unsaved.fits().objects.is_empty());
    }

    #[test]
    fn objects_offer_what_works_inside_them() {
        let mut world = World::new();
        let workspace = world.workspace();
        let add = |world: &mut World, class, parent| {
            let id = world.create(class).unwrap();
            world.set_parent(id, Some(parent)).unwrap();
            id
        };
        let part = add(&mut world, ClassName::Part, workspace);
        let mesh = add(&mut world, ClassName::MeshPart, workspace);
        let gui = add(&mut world, ClassName::ScreenGui, workspace);
        let frame = add(&mut world, ClassName::Frame, gui);
        let model = add(&mut world, ClassName::Model, workspace);
        let light = add(&mut world, ClassName::PointLight, part);
        let place = |id| place_of(&world, id);

        assert_eq!(place(part), Place::Part);
        assert!(place(part).takes(Insertable::Attachment));
        assert!(place(part).takes(Insertable::PointLight));
        assert!(!place(part).takes(Insertable::Part(PartType::Block)));
        assert!(!place(part).takes(Insertable::Frame));
        assert!(!place(part).takes(Insertable::Ragdoll));
        assert_eq!(place(mesh), Place::MeshPart);
        assert!(place(mesh).takes(Insertable::Ragdoll));
        assert_eq!(place(gui), Place::Ui);
        assert_eq!(place(frame), Place::Ui);
        assert!(place(frame).takes(Insertable::TextButton));
        assert!(!place(frame).takes(Insertable::Part(PartType::Block)));
        assert!(place(model).takes(Insertable::Humanoid));
        assert!(place(model).takes(Insertable::Part(PartType::Block)));
        assert!(!place(model).takes(Insertable::Atmosphere));
        assert_eq!(place(light), Place::Other);
        assert!(!place(light).takes(Insertable::Part(PartType::Block)));
    }
}
