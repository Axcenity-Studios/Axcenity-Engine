//! The rules for editing the Instance tree: what the Insert buttons and
//! menus make and where it goes, the default names of new Instances, and
//! which Instances can be deleted, duplicated, renamed or moved, and where to.
//!
//! Pure functions of the world, so the rules are easy to test. The app does
//! the changes, and records them for undo.

use axcenity_core::{
    ClassName, Color3, InstanceId, Material, PartType, ParticleType, UDim2, Value, Vector3, World,
};

mod places;
pub use places::{FITS, Fits, Place, place_of};

/// Something the toolbar or the Explorer's Insert menu can add.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Insertable {
    Part(PartType),
    /// An imported model. Import Model makes these (with its `MeshId`), not
    /// the Insert buttons and menus.
    MeshPart,
    Model,
    Folder,
    RemoteEvent,
    /// A RemoteFunction, BindableEvent or BindableFunction: like a
    /// RemoteEvent, kept where both sides find it.
    Messenger(ClassName),
    ScreenGui,
    Frame,
    TextLabel,
    TextButton,
    ImageLabel,
    TextBox,
    PageLayout,
    /// A Frame parented under a PageLayout, named as a page.
    Page,
    Table,
    ScrollingFrame,
    Slider,
    Toggle,
    Dropdown,
    ProgressBar,
    /// An ItemContainer's slots, drawn from the device's item records.
    ItemGrid,
    BillboardGui,
    /// A ready-made health bar (see [`health_bar`]): a BillboardGui over
    /// the nearest Health's character and a HUD bar, both bound to it.
    HealthBar,
    /// A text label counting a player stat, such as coins collected.
    Counter,
    Sound,
    /// An audio bus (Phase 52): in the selected SoundGroup (a sub-bus), or
    /// in SoundService.
    SoundGroup,
    /// A sound effect, in the selected Sound or SoundGroup, or SoundService.
    SoundEffect(ClassName),
    /// A see-through part whose reverb blends onto spatial Sounds while the
    /// camera is inside it.
    ReverbZone,
    PointLight,
    SpotLight,
    RectLight,
    /// A reflection probe, in the selected part or a new invisible box.
    ReflectionProbe,
    /// A light probe volume, in the selected part or a new invisible box.
    LightProbeVolume,
    /// Air that scatters sunlight into the sky, always in Lighting.
    Atmosphere,
    /// A layer of cloud in the sky, always in Lighting.
    Clouds,
    /// Rain or snow and wet or snowy surfaces, always in Lighting.
    Weather,
    /// The time of year (leaves turning and falling), always in Lighting.
    Season,
    /// The climate (seasons, temperature, storms), always in Lighting.
    Climate,
    /// Moss, damp, rust, peeling paint and grime on what it's in: the
    /// selected Model, Folder, FloorPlan or part, or the whole world from
    /// Lighting.
    Weathering,
    /// Screen-space outlines, always in Lighting.
    OutlineEffect,
    /// Color grading of the finished picture, in Lighting or the selected
    /// GraphicsVolume.
    ColorCorrectionEffect,
    /// A lens effect (depth of field, vignette, film grain, chromatic
    /// aberration or sharpening), always in Lighting.
    LensEffect(ClassName),
    /// An invisible box that changes the look while the camera is in it.
    GraphicsVolume,
    /// An invisible box that sets the weather inside it: a shelter from
    /// rain and snow as made.
    WeatherVolume,
    /// A box full of water to its top, drawn as water: things float in it
    /// and characters swim in it.
    WaterVolume,
    /// A big GraphicsVolume of haze: a FogEffect with a Density in it, lit
    /// by the sun (shafts) and lamps (LE2).
    FogVolume,
    /// A room-sized GraphicsVolume that's an interior: a FogEffect marked
    /// Interior clears the outdoor fog inside it, with a little dust of its
    /// own for light to show in.
    InteriorVolume,
    /// A GraphicsVolume's exposure, fog and bloom, in the selected volume
    /// or a new one.
    ExposureEffect,
    FogEffect,
    BloomEffect,
    ParticleEmitter,
    /// A picture on a face of the selected part (Phase 75).
    Decal,
    /// A box that lays a picture on what's inside it, at the camera's
    /// focus point, lying on the ground (Phase 75).
    ProjectedDecal,
    /// Paint on the selected part: a SurfacePaint and its first PaintLayer,
    /// blended over the part's own look where it's painted.
    SurfacePaint,
    Animator,
    Animation,
    /// Plays a cutscene sequence (Phase 51), in the Workspace.
    Sequence,
    /// A Spline with two points in front of the camera (Phase 73).
    Spline,
    /// A SplineFollower in the selected part, following the first Spline.
    SplineFollower,
    /// A SplineMesh in the selected Spline (or a new one), bending a model
    /// along it (Phase 74).
    SplineMesh,
    /// A SplineScatter in the selected Spline (or a new one), placing
    /// models along it (Phase 74).
    SplineScatter,
    /// A clipped Hedge grown along the selected Spline (or a new one).
    Hedge,
    /// A TerrainPath in the selected Spline (or a new one): a road on the
    /// terrain (procedural worlds PW4).
    TerrainPath,
    /// A BuildingGenerator in front of the camera, or in the selected
    /// Spline, its points the corners (procedural worlds PW6).
    BuildingGenerator,
    /// A RoadSign in front of the camera, standing on what the view looks
    /// at and facing the camera: a stop sign on its post to begin with.
    RoadSign,
    /// A TrafficSignal in front of the camera, standing on what the view
    /// looks at and facing the camera: a mast arm over the road, its
    /// lamps cycling.
    TrafficSignal,
    /// A PedestrianSignal in front of the camera, facing it, with a push
    /// button; following the TrafficSignal selected, if one is.
    PedestrianSignal,
    /// A SignalCabinet in front of the camera, its door toward it: the
    /// controller's box on its pad.
    SignalCabinet,
    /// A WorkZoneDevice in front of the camera, its front toward it: a
    /// traffic cone to start with.
    WorkZoneDevice,
    /// A Train in front of the camera, on the railway selected if one is
    /// (otherwise on the nearest): it runs along it in Play.
    Train,
    /// A Station on the railway selected (otherwise the nearest), its
    /// platforms where the camera looks: a train stops at each station.
    Station,
    /// A car Ferry afloat on the water where the camera looks.
    Ferry,
    /// A Ferry Slip where the camera looks, its ramp reaching away from
    /// the camera out over the water.
    FerrySlip,
    /// An Airliner parked on the ground where the camera looks, its
    /// doors' side toward the camera. It can't be flown yet.
    Airliner,
    /// A metro line, its stops clicked in the Scene view in order (the
    /// Lines panel opens with Add stops on); its trains run it in Play.
    TransitLine,
    /// An empty FloorPlan where the view looks, to draw walls on (world
    /// building).
    FloorPlan,
    /// A Sketch on the face or ground clicked next, to draw shapes on and
    /// extrude into a solid (sketch modeling).
    Sketch,
    /// Inverse kinematics during the game for the selected skinned MeshPart.
    IKControl,
    /// The face of the selected MeshPart: its facial controls.
    FaceControls,
    /// A ragdoll for the selected skinned MeshPart; Build in its Properties
    /// makes its bodies and joints.
    Ragdoll,
    /// Breaks the selected part into pieces; Generate in its Properties
    /// cuts them.
    Fracture,
    /// A kinematic third-person character controller.
    ThirdPersonController,
    /// The same movement, with the camera at the character's eyes.
    FirstPersonController,
    /// Walks a character along the navigation mesh.
    NavigationAgent,
    /// A place a character is put back at.
    Checkpoint,
    /// How much the selected Model can take.
    Health,
    /// A see-through part that damages every Health inside it.
    DamageZone,
    /// A gold coin players collect by walking into it: a part with a
    /// `Pickup` and a sparkle (the game jobs walk, 2026-12-30).
    Coin,
    /// A platform that goes back and forth between where it stands and a
    /// see-through End part: a part with a `MovingPlatform` (the obstacle
    /// course walk, 2026-12-31).
    MovingPlatform,
    /// The game's title screen: a Screen with the game's name and a Start
    /// button, and a `TitleScreen` that shows it until the player presses
    /// Start (the game jobs walk, 2026-12-30).
    TitleScreen,
    /// The game's Win or Lose screen: a Screen saying who won or that you
    /// lost, with a Play again button, and a `GameResult` that decides it
    /// (the game jobs walk, 2026-12-30).
    GameResult,
    /// Something the selected character can do (Phase 76).
    Ability,
    /// A change to the selected Model's attribute or Health (Phase 76).
    Effect,
    /// A part characters sit on.
    Seat,
    /// A prompt on the selected part or Attachment, held to do something.
    ProximityPrompt,
    /// How the game's prompts look: one template for every one.
    PromptStyle,
    /// Makes the selected part clickable.
    ClickDetector,
    /// Makes the selected part or Model open and close: a door, drawer,
    /// lid or hatch.
    Mechanism,
    /// Hand combat for a character (`ClassName::Fighter`).
    Fighter,
    /// Something a character carries: a Tool with a Handle part and its
    /// Grip (see [`tool`]).
    Tool,
    /// The Tools the selected character carries.
    Inventory,
    /// Holds item records: a backpack or a chest (AE-01.2).
    ItemContainer,
    /// One place for the selected character's pieces.
    Humanoid,
    /// A pad players' characters spawn on (Phase 47).
    SpawnLocation,
    /// A side players are on, always in Teams.
    Team,
    /// A ready character: a Model of six parts with a Humanoid, a
    /// third-person controller, Health, Inventory and Animator (see
    /// [`character`]).
    Character,
    /// A ready character that fights the player hand to hand by itself: a
    /// [`Insertable::Character`] with a Fighter `ControlledBy` "Computer".
    EnemyFighter,
    /// A grown tree (foliage plan T5): a MeshPart showing a tree model
    /// generated from a recipe, both written into the project's
    /// `assets/trees/` the first time.
    Tree,
    /// A ready-to-drive car: a Model with a chassis, a VehicleSeat welded
    /// on it, four VehicleWheels and a cylinder for each (see [`vehicle`]).
    Vehicle,
    /// A Seat that drives the car it's welded into.
    VehicleSeat,
    /// A wheel on the selected part.
    VehicleWheel,
    /// A named viewpoint scripts cut the camera to.
    Camera,
    /// A point and direction on the selected part, at its middle.
    Attachment,
    /// A GearConstraint, between the two joints selected if there are two.
    Gear,
    /// An IntValue, StringValue or other Value object.
    Value(ClassName),
}

impl Insertable {
    /// The primitives, in toolbar order.
    pub const PARTS: [Insertable; 6] = [
        Insertable::Part(PartType::Block),
        Insertable::Part(PartType::Ball),
        Insertable::Part(PartType::Cylinder),
        Insertable::Part(PartType::Wedge),
        Insertable::Part(PartType::CornerWedge),
        Insertable::Part(PartType::Capsule),
    ];
    /// The classes that group other Instances.
    pub const GROUPS: [Insertable; 2] = [Insertable::Model, Insertable::Folder];
    /// UI objects, for the toolbar's UI group and the Explorer's Insert menu.
    pub const UI: [Insertable; 20] = [
        Insertable::ScreenGui,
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
        Insertable::BillboardGui,
        Insertable::HealthBar,
        Insertable::Counter,
        Insertable::TitleScreen,
        Insertable::GameResult,
    ];
    /// Things players collect, and the count of them on the screen.
    pub const COLLECTING: [Insertable; 2] = [Insertable::Coin, Insertable::Counter];
    /// Parts that move by themselves during Play.
    pub const MOVING: [Insertable; 1] = [Insertable::MovingPlatform];
    /// Sounds, the groups they play through, and zones that change how
    /// they sound.
    pub const AUDIO: [Insertable; 3] = [
        Insertable::Sound,
        Insertable::SoundGroup,
        Insertable::ReverbZone,
    ];
    /// Effects on a Sound or SoundGroup (Phase 52).
    pub const SOUND_EFFECTS: [Insertable; 8] = [
        Insertable::SoundEffect(ClassName::ReverbSoundEffect),
        Insertable::SoundEffect(ClassName::EqualizerSoundEffect),
        Insertable::SoundEffect(ClassName::CompressorSoundEffect),
        Insertable::SoundEffect(ClassName::EchoSoundEffect),
        Insertable::SoundEffect(ClassName::DistortionSoundEffect),
        Insertable::SoundEffect(ClassName::PitchShiftSoundEffect),
        Insertable::SoundEffect(ClassName::LowPassSoundEffect),
        Insertable::SoundEffect(ClassName::HighPassSoundEffect),
    ];
    /// Lights shine from the part they are inside, or stand free.
    pub const LIGHTS: [Insertable; 3] = [
        Insertable::PointLight,
        Insertable::SpotLight,
        Insertable::RectLight,
    ];
    /// Ribbon ▸ Lighting ▸ Reflections.
    pub const PROBES: [Insertable; 2] = [Insertable::ReflectionProbe, Insertable::LightProbeVolume];
    /// Ribbon ▸ Lighting ▸ Sky.
    pub const SKY: [Insertable; 8] = [
        Insertable::Atmosphere,
        Insertable::Clouds,
        Insertable::Weather,
        Insertable::Season,
        Insertable::Climate,
        Insertable::Weathering,
        Insertable::OutlineEffect,
        Insertable::ColorCorrectionEffect,
    ];
    /// Ribbon ▸ Lighting ▸ Lens.
    pub const LENS: [Insertable; 8] = [
        Insertable::LensEffect(ClassName::DepthOfFieldEffect),
        Insertable::LensEffect(ClassName::VignetteEffect),
        Insertable::LensEffect(ClassName::FilmGrainEffect),
        Insertable::LensEffect(ClassName::ChromaticAberrationEffect),
        Insertable::LensEffect(ClassName::SharpenEffect),
        Insertable::LensEffect(ClassName::MotionBlurEffect),
        Insertable::LensEffect(ClassName::SunRaysEffect),
        Insertable::LensEffect(ClassName::LensFlareEffect),
    ];
    /// Whether a selected GraphicsVolume holds a new one: what changes the
    /// look there.
    pub fn goes_in_volume(self) -> bool {
        matches!(
            self,
            Insertable::Atmosphere
                | Insertable::ColorCorrectionEffect
                | Insertable::ExposureEffect
                | Insertable::FogEffect
                | Insertable::BloomEffect
        )
    }

    /// Ribbon ▸ Lighting ▸ Volumes: a GraphicsVolume, the effects only a
    /// volume holds, and a WeatherVolume.
    pub const VOLUMES: [Insertable; 7] = [
        Insertable::FogVolume,
        Insertable::InteriorVolume,
        Insertable::WeatherVolume,
        Insertable::GraphicsVolume,
        Insertable::ExposureEffect,
        Insertable::FogEffect,
        Insertable::BloomEffect,
    ];
    /// Effects: particles from the part they are inside, a picture on
    /// one of its faces, and one laid on whatever is in a box.
    pub const EFFECTS: [Insertable; 4] = [
        Insertable::ParticleEmitter,
        Insertable::Decal,
        Insertable::ProjectedDecal,
        Insertable::SurfacePaint,
    ];
    /// Animators (skeletal) and Animations (property clips).
    /// Ragdolls go in a skinned MeshPart too.
    /// A Sequence plays a cutscene, from the Workspace.
    pub const ANIMATION: [Insertable; 6] = [
        Insertable::Animator,
        Insertable::Animation,
        Insertable::Ragdoll,
        Insertable::IKControl,
        Insertable::FaceControls,
        Insertable::Sequence,
    ];
    /// Fractures, which shatter the part they're inside.
    pub const BREAKING: [Insertable; 1] = [Insertable::Fracture];
    /// The character controllers: a character has one or the other.
    pub const CHARACTERS: [Insertable; 2] = [
        Insertable::ThirdPersonController,
        Insertable::FirstPersonController,
    ];
    /// Navigation agents, which walk a character to a destination.
    pub const AGENTS: [Insertable; 1] = [Insertable::NavigationAgent];
    /// Checkpoints, which a game returns the player character to.
    pub const CHECKPOINTS: [Insertable; 1] = [Insertable::Checkpoint];
    /// Health, and the zones that take it away.
    pub const HEALTH: [Insertable; 5] = [
        Insertable::Health,
        Insertable::DamageZone,
        Insertable::Ability,
        Insertable::Effect,
        Insertable::Fighter,
    ];
    /// Seats, which a character that touches them sits on.
    pub const SEATS: [Insertable; 1] = [Insertable::Seat];
    /// What the player uses things with: a prompt to hold a key at, how
    /// prompts look, a part to click, and a door or drawer that opens.
    pub const INTERACTION: [Insertable; 4] = [
        Insertable::ProximityPrompt,
        Insertable::PromptStyle,
        Insertable::ClickDetector,
        Insertable::Mechanism,
    ];
    /// A ready character, and the Humanoid that fronts one's pieces.
    pub const HUMANOIDS: [Insertable; 3] = [
        Insertable::Character,
        Insertable::EnemyFighter,
        Insertable::Humanoid,
    ];
    /// Where players' characters spawn, and the teams they're on.
    pub const SPAWNING: [Insertable; 2] = [Insertable::SpawnLocation, Insertable::Team];
    /// Tools, and the Inventory a character carries them in.
    pub const TOOLS: [Insertable; 3] = [
        Insertable::Tool,
        Insertable::Inventory,
        Insertable::ItemContainer,
    ];
    /// Grown plants.
    pub const NATURE: [Insertable; 1] = [Insertable::Tree];
    /// A ready car, and the pieces to build one's own.
    pub const VEHICLES: [Insertable; 3] = [
        Insertable::Vehicle,
        Insertable::VehicleSeat,
        Insertable::VehicleWheel,
    ];
    /// Splines, the mover that carries a part along one (Phase 73), what
    /// bends models along one or scatters them (Phase 74), roads (PW4) and
    /// buildings (PW6, and floor plans).
    pub const SPLINES: [Insertable; 20] = [
        Insertable::Spline,
        Insertable::SplineFollower,
        Insertable::SplineMesh,
        Insertable::SplineScatter,
        Insertable::Hedge,
        Insertable::TerrainPath,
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
    ];
    /// Camera viewpoints, placed where the editor's camera is.
    pub const CAMERAS: [Insertable; 1] = [Insertable::Camera];
    /// Points on parts, for constraints and effects.
    pub const CONSTRAINTS: [Insertable; 2] = [Insertable::Attachment, Insertable::Gear];
    /// What scripts ask and tell each other with, after the RemoteEvent.
    pub const MESSENGERS: [Insertable; 3] = [
        Insertable::Messenger(ClassName::RemoteFunction),
        Insertable::Messenger(ClassName::BindableEvent),
        Insertable::Messenger(ClassName::BindableFunction),
    ];
    /// Value objects, which hold one value for scripts.
    pub const VALUES: [Insertable; 8] = [
        Insertable::Value(ClassName::IntValue),
        Insertable::Value(ClassName::NumberValue),
        Insertable::Value(ClassName::StringValue),
        Insertable::Value(ClassName::BoolValue),
        Insertable::Value(ClassName::Vector3Value),
        Insertable::Value(ClassName::Color3Value),
        Insertable::Value(ClassName::CFrameValue),
        Insertable::Value(ClassName::ObjectValue),
    ];

    /// What the buttons and menus call it, in words with spaces ("Point
    /// Light", not the class name `PointLight`; ease-of-use M4). A Ball is a
    /// "Sphere".
    pub fn label(self) -> &'static str {
        match self {
            Insertable::Part(PartType::Block) => "Block",
            Insertable::Part(PartType::Ball) => "Sphere",
            Insertable::Part(PartType::Cylinder) => "Cylinder",
            Insertable::Part(PartType::Wedge) => "Wedge",
            Insertable::Part(PartType::Capsule) => "Capsule",
            Insertable::Part(PartType::CornerWedge) => "Corner Wedge",
            Insertable::MeshPart => "Mesh Part",
            Insertable::Model => "Model",
            Insertable::Folder => "Folder",
            Insertable::RemoteEvent => "Network Event",
            Insertable::Messenger(ClassName::RemoteFunction) => "Network Function",
            Insertable::Messenger(ClassName::BindableEvent) => "Script Event",
            Insertable::Messenger(ClassName::BindableFunction) => "Script Function",
            Insertable::Messenger(class) => class.as_str(),
            Insertable::ScreenGui => "Screen",
            Insertable::Frame => "Panel",
            Insertable::TextLabel => "Label",
            Insertable::TextButton => "Button",
            Insertable::ImageLabel => "Image",
            Insertable::TextBox => "Text Input",
            Insertable::PageLayout => "Page Layout",
            Insertable::Page => "Page",
            Insertable::Table => "Table",
            Insertable::ScrollingFrame => "Scroll Panel",
            Insertable::Slider => "Slider",
            Insertable::Toggle => "Toggle",
            Insertable::Dropdown => "Dropdown",
            Insertable::ProgressBar => "Progress Bar",
            Insertable::ItemGrid => "Item Grid",
            Insertable::BillboardGui => "Billboard",
            Insertable::HealthBar => "Health Bar",
            Insertable::Counter => "Counter",
            Insertable::Sound => "Sound",
            Insertable::SoundGroup => "Sound Group",
            Insertable::SoundEffect(ClassName::ReverbSoundEffect) => "Reverb",
            Insertable::SoundEffect(ClassName::EqualizerSoundEffect) => "Equalizer",
            Insertable::SoundEffect(ClassName::CompressorSoundEffect) => "Compressor",
            Insertable::SoundEffect(ClassName::EchoSoundEffect) => "Echo",
            Insertable::SoundEffect(ClassName::DistortionSoundEffect) => "Distortion",
            Insertable::SoundEffect(ClassName::PitchShiftSoundEffect) => "Pitch Shift",
            Insertable::SoundEffect(ClassName::LowPassSoundEffect) => "Low Pass",
            Insertable::SoundEffect(ClassName::HighPassSoundEffect) => "High Pass",
            Insertable::SoundEffect(class) => class.as_str(),
            Insertable::ReverbZone => "Reverb Zone",
            Insertable::PointLight => "Point Light",
            Insertable::SpotLight => "Spot Light",
            Insertable::RectLight => "Rect Light",
            Insertable::ReflectionProbe => "Reflection Probe",
            Insertable::Decal => "Decal",
            Insertable::ProjectedDecal => "Projected Decal",
            Insertable::SurfacePaint => "Surface Paint",
            Insertable::LightProbeVolume => "Light Probes",
            Insertable::Atmosphere => "Atmosphere",
            Insertable::Clouds => "Clouds",
            Insertable::Weather => "Weather",
            Insertable::Season => "Season",
            Insertable::Climate => "Climate",
            Insertable::Weathering => "Weathering",
            Insertable::OutlineEffect => "Outlines",
            Insertable::ColorCorrectionEffect => "Color Correction",
            Insertable::LensEffect(ClassName::DepthOfFieldEffect) => "Depth of Field",
            Insertable::LensEffect(ClassName::VignetteEffect) => "Vignette",
            Insertable::LensEffect(ClassName::FilmGrainEffect) => "Film Grain",
            Insertable::LensEffect(ClassName::ChromaticAberrationEffect) => "Aberration",
            Insertable::LensEffect(ClassName::SharpenEffect) => "Sharpen",
            Insertable::LensEffect(ClassName::MotionBlurEffect) => "Motion Blur",
            Insertable::LensEffect(ClassName::SunRaysEffect) => "Sun Rays",
            Insertable::LensEffect(ClassName::LensFlareEffect) => "Lens Flare",
            Insertable::LensEffect(class) => class.as_str(),
            Insertable::GraphicsVolume => "Graphics Volume",
            Insertable::WeatherVolume => "Weather Volume",
            Insertable::WaterVolume => "Water Volume",
            Insertable::FogVolume => "Fog Volume",
            Insertable::InteriorVolume => "Interior",
            Insertable::ExposureEffect => "Exposure",
            Insertable::FogEffect => "Fog",
            Insertable::BloomEffect => "Bloom",
            Insertable::ParticleEmitter => "Particles",
            Insertable::Animator => "Animator",
            Insertable::Ragdoll => "Ragdoll",
            Insertable::IKControl => "IK Control",
            Insertable::FaceControls => "Face Controls",
            Insertable::Fracture => "Fracture",
            Insertable::Animation => "Animation",
            Insertable::Sequence => "Sequence",
            Insertable::Spline => "Spline",
            Insertable::SplineFollower => "Spline Follower",
            Insertable::SplineMesh => "Spline Mesh",
            Insertable::SplineScatter => "Spline Scatter",
            Insertable::Hedge => "Hedge",
            Insertable::TerrainPath => "Terrain Path",
            Insertable::BuildingGenerator => "Building",
            Insertable::RoadSign => "Road Sign",
            Insertable::TrafficSignal => "Traffic Signal",
            Insertable::PedestrianSignal => "Pedestrian Signal",
            Insertable::SignalCabinet => "Signal Cabinet",
            Insertable::WorkZoneDevice => "Work Zone Device",
            Insertable::Train => "Train",
            Insertable::Station => "Station",
            Insertable::Ferry => "Ferry",
            Insertable::FerrySlip => "Ferry Slip",
            Insertable::Airliner => "Airliner",
            Insertable::TransitLine => "Transit Line",
            Insertable::FloorPlan => "Floor Plan",
            Insertable::Sketch => "Sketch",
            Insertable::ThirdPersonController => "Third Person",
            Insertable::FirstPersonController => "First Person",
            Insertable::NavigationAgent => "Agent",
            Insertable::Checkpoint => "Checkpoint",
            Insertable::Health => "Health",
            Insertable::DamageZone => "Damage Zone",
            Insertable::Coin => "Coin",
            Insertable::MovingPlatform => "Moving Platform",
            Insertable::TitleScreen => "Title Screen",
            Insertable::GameResult => "Win or Lose",
            Insertable::Ability => "Ability",
            Insertable::Effect => "Effect",
            Insertable::Seat => "Seat",
            Insertable::ProximityPrompt => "Prompt",
            Insertable::PromptStyle => "Prompt Style",
            Insertable::ClickDetector => "Click Detector",
            Insertable::Mechanism => "Mechanism",
            Insertable::Fighter => "Fighter",
            Insertable::Tool => "Tool",
            Insertable::Inventory => "Inventory",
            Insertable::ItemContainer => "Item Container",
            Insertable::Humanoid => "Avatar",
            Insertable::SpawnLocation => "Spawn",
            Insertable::Team => "Team",
            Insertable::Character => "Character",
            Insertable::EnemyFighter => "Enemy Fighter",
            Insertable::Tree => "Tree",
            Insertable::Vehicle => "Vehicle",
            Insertable::VehicleSeat => "Vehicle Seat",
            Insertable::VehicleWheel => "Wheel",
            Insertable::Camera => "Camera",
            Insertable::Attachment => "Attachment",
            Insertable::Value(ClassName::IntValue) => "Int Value",
            Insertable::Value(ClassName::NumberValue) => "Number Value",
            Insertable::Value(ClassName::StringValue) => "String Value",
            Insertable::Value(ClassName::BoolValue) => "Bool Value",
            Insertable::Value(ClassName::Vector3Value) => "Vector3 Value",
            Insertable::Value(ClassName::Color3Value) => "Color Value",
            Insertable::Value(ClassName::CFrameValue) => "Transform Value",
            Insertable::Value(ClassName::ObjectValue) => "Object Value",
            Insertable::Gear => "Gear",
            Insertable::Value(class) => class.as_str(),
        }
    }

    pub fn class(self) -> ClassName {
        match self {
            Insertable::Part(_) => ClassName::Part,
            Insertable::MeshPart => ClassName::MeshPart,
            Insertable::Model => ClassName::Model,
            Insertable::Folder => ClassName::Folder,
            Insertable::RemoteEvent => ClassName::RemoteEvent,
            Insertable::Messenger(class) => class,
            Insertable::ScreenGui => ClassName::ScreenGui,
            Insertable::Frame => ClassName::Frame,
            Insertable::TextLabel => ClassName::TextLabel,
            Insertable::TextButton => ClassName::TextButton,
            Insertable::ImageLabel => ClassName::ImageLabel,
            Insertable::TextBox => ClassName::TextBox,
            Insertable::PageLayout => ClassName::PageLayout,
            Insertable::Page => ClassName::Frame,
            Insertable::Table => ClassName::Table,
            Insertable::ScrollingFrame => ClassName::ScrollingFrame,
            Insertable::Slider => ClassName::Slider,
            Insertable::Toggle => ClassName::Toggle,
            Insertable::Dropdown => ClassName::Dropdown,
            Insertable::ProgressBar => ClassName::ProgressBar,
            Insertable::ItemGrid => ClassName::ItemGrid,
            Insertable::BillboardGui => ClassName::BillboardGui,
            Insertable::HealthBar => ClassName::ProgressBar,
            Insertable::Counter => ClassName::Counter,
            Insertable::Sound => ClassName::Sound,
            Insertable::SoundGroup => ClassName::SoundGroup,
            Insertable::SoundEffect(class) => class,
            Insertable::ReverbZone => ClassName::ReverbZone,
            Insertable::PointLight => ClassName::PointLight,
            Insertable::SpotLight => ClassName::SpotLight,
            Insertable::RectLight => ClassName::RectLight,
            Insertable::ReflectionProbe => ClassName::ReflectionProbe,
            Insertable::LightProbeVolume => ClassName::LightProbeVolume,
            Insertable::Atmosphere => ClassName::Atmosphere,
            Insertable::Clouds => ClassName::Clouds,
            Insertable::Weather => ClassName::Weather,
            Insertable::Season => ClassName::Season,
            Insertable::Climate => ClassName::Climate,
            Insertable::Weathering => ClassName::Weathering,
            Insertable::OutlineEffect => ClassName::OutlineEffect,
            Insertable::ColorCorrectionEffect => ClassName::ColorCorrectionEffect,
            Insertable::LensEffect(class) => class,
            Insertable::GraphicsVolume | Insertable::FogVolume | Insertable::InteriorVolume => {
                ClassName::GraphicsVolume
            }
            Insertable::WeatherVolume => ClassName::WeatherVolume,
            Insertable::WaterVolume => ClassName::WaterVolume,
            Insertable::ExposureEffect => ClassName::ExposureEffect,
            Insertable::FogEffect => ClassName::FogEffect,
            Insertable::BloomEffect => ClassName::BloomEffect,
            Insertable::ParticleEmitter => ClassName::ParticleEmitter,
            Insertable::Decal => ClassName::Decal,
            Insertable::ProjectedDecal => ClassName::ProjectedDecal,
            Insertable::SurfacePaint => ClassName::SurfacePaint,
            Insertable::Animator => ClassName::Animator,
            Insertable::Ragdoll => ClassName::Ragdoll,
            Insertable::IKControl => ClassName::IKControl,
            Insertable::FaceControls => ClassName::FaceControls,
            Insertable::Fracture => ClassName::Fracture,
            Insertable::Animation => ClassName::Animation,
            Insertable::Sequence => ClassName::Sequence,
            Insertable::Spline => ClassName::Spline,
            Insertable::SplineFollower => ClassName::SplineFollower,
            Insertable::SplineMesh => ClassName::SplineMesh,
            Insertable::SplineScatter => ClassName::SplineScatter,
            Insertable::Hedge => ClassName::Hedge,
            Insertable::TerrainPath => ClassName::TerrainPath,
            Insertable::BuildingGenerator => ClassName::BuildingGenerator,
            Insertable::RoadSign => ClassName::RoadSign,
            Insertable::TrafficSignal => ClassName::TrafficSignal,
            Insertable::PedestrianSignal => ClassName::PedestrianSignal,
            Insertable::SignalCabinet => ClassName::SignalCabinet,
            Insertable::WorkZoneDevice => ClassName::WorkZoneDevice,
            Insertable::Train => ClassName::Train,
            Insertable::Station => ClassName::Station,
            Insertable::Ferry => ClassName::Ferry,
            Insertable::FerrySlip => ClassName::FerrySlip,
            Insertable::Airliner => ClassName::Airliner,
            Insertable::TransitLine => ClassName::TransitLine,
            Insertable::FloorPlan => ClassName::FloorPlan,
            Insertable::Sketch => ClassName::Sketch,
            Insertable::ThirdPersonController => ClassName::ThirdPersonController,
            Insertable::FirstPersonController => ClassName::FirstPersonController,
            Insertable::NavigationAgent => ClassName::NavigationAgent,
            Insertable::Checkpoint => ClassName::Checkpoint,
            Insertable::Health => ClassName::Health,
            Insertable::DamageZone => ClassName::DamageZone,
            Insertable::Coin => ClassName::Part,
            Insertable::MovingPlatform => ClassName::Part,
            Insertable::TitleScreen => ClassName::TitleScreen,
            Insertable::GameResult => ClassName::GameResult,
            Insertable::Ability => ClassName::Ability,
            Insertable::Effect => ClassName::Effect,
            Insertable::Seat => ClassName::Seat,
            Insertable::ProximityPrompt => ClassName::ProximityPrompt,
            Insertable::PromptStyle => ClassName::PromptStyle,
            Insertable::ClickDetector => ClassName::ClickDetector,
            Insertable::Mechanism => ClassName::Mechanism,
            Insertable::Fighter => ClassName::Fighter,
            Insertable::Tool => ClassName::Tool,
            Insertable::Inventory => ClassName::Inventory,
            Insertable::ItemContainer => ClassName::ItemContainer,
            Insertable::Humanoid => ClassName::Humanoid,
            Insertable::SpawnLocation => ClassName::SpawnLocation,
            Insertable::Team => ClassName::Team,
            Insertable::Character | Insertable::EnemyFighter => ClassName::Model,
            Insertable::Tree => ClassName::MeshPart,
            Insertable::Vehicle => ClassName::Model,
            Insertable::VehicleSeat => ClassName::VehicleSeat,
            Insertable::VehicleWheel => ClassName::VehicleWheel,
            Insertable::Camera => ClassName::Camera,
            Insertable::Attachment => ClassName::Attachment,
            Insertable::Gear => ClassName::GearConstraint,
            Insertable::Value(class) => class,
        }
    }

    /// UI that shows only inside a ScreenGui: frames, text, buttons and images.
    pub fn is_ui_element(self) -> bool {
        matches!(
            self,
            Insertable::Frame
                | Insertable::TextLabel
                | Insertable::TextButton
                | Insertable::ImageLabel
                | Insertable::TextBox
                | Insertable::PageLayout
                | Insertable::Page
                | Insertable::Table
                | Insertable::ScrollingFrame
                | Insertable::Slider
                | Insertable::Toggle
                | Insertable::Dropdown
                | Insertable::ProgressBar
                | Insertable::ItemGrid
                | Insertable::Counter
        )
    }
}

/// True for the classes UI elements can go inside.
fn is_ui_container(world: &World, id: InstanceId) -> bool {
    matches!(
        world.get(id).map(|instance| instance.class()),
        Some(
            ClassName::ScreenGui
                | ClassName::Frame
                | ClassName::PageLayout
                | ClassName::Table
                | ClassName::ScrollingFrame
                | ClassName::BillboardGui
        )
    )
}

/// The ScreenGui a new UI element goes in when nothing UI is selected: the
/// one around `near`, or else the Workspace's first.
fn screen_gui_for(world: &World, near: Option<InstanceId>) -> Option<InstanceId> {
    let is_gui = |id: InstanceId| {
        world
            .get(id)
            .is_some_and(|instance| instance.class() == ClassName::ScreenGui)
    };
    let mut current = near;
    while let Some(id) = current {
        if is_gui(id) && is_saved(world, id) {
            return Some(id);
        }
        current = world.get(id).and_then(|instance| instance.parent());
    }
    world
        .descendants(world.workspace())
        .into_iter()
        .find(|&id| is_gui(id))
}

/// The PageLayout a new page Frame should join: `near` itself, the one
/// that contains it, or else the Workspace's first.
pub fn page_layout_for(world: &World, near: Option<InstanceId>) -> Option<InstanceId> {
    let mut current = near;
    while let Some(id) = current {
        if world
            .get(id)
            .is_some_and(|instance| instance.class() == ClassName::PageLayout)
            && is_saved(world, id)
        {
            return Some(id);
        }
        current = world.get(id).and_then(|instance| instance.parent());
    }
    world
        .descendants(world.workspace())
        .into_iter()
        .find(|&id| {
            world
                .get(id)
                .is_some_and(|instance| instance.class() == ClassName::PageLayout)
        })
}

/// True when a new light (or ParticleEmitter, ReflectionProbe, …) would be
/// parented to a part.
pub fn light_has_part_parent(world: &World, near: Option<InstanceId>) -> bool {
    world
        .get(insert_parent(world, near, Insertable::PointLight))
        .is_some_and(|instance| instance.class().is_base_part())
}

/// The size a new part of each shape starts with, in units. Blocks and
/// wedges are the default Part size; spheres are 2 across; cylinders and
/// capsules are 4 long (along X) and 2 across, so they look like what they
/// are straight away; a corner wedge is a 2-unit cube's corner, so its
/// slopes are 45°.
pub fn new_part_size(shape: PartType) -> Vector3 {
    match shape {
        PartType::Block | PartType::Wedge => Vector3::new(4.0, 1.0, 2.0),
        PartType::CornerWedge => Vector3::new(2.0, 2.0, 2.0),
        PartType::Ball => Vector3::new(2.0, 2.0, 2.0),
        PartType::Cylinder | PartType::Capsule => Vector3::new(4.0, 2.0, 2.0),
    }
}

/// Makes a new `what`, with no parent yet. A part gets its shape and size,
/// and is centered on `position`, and so is a MeshPart.
pub fn create(world: &mut World, what: Insertable, position: Vector3) -> InstanceId {
    let id = world
        .create(what.class())
        .expect("only non-services are insertable");
    let properties = match what {
        Insertable::Part(shape) => vec![
            ("Shape", Value::PartType(shape)),
            ("Size", Value::Vector3(new_part_size(shape))),
            ("Position", Value::Vector3(position)),
        ],
        Insertable::MeshPart | Insertable::Tree => vec![("Position", Value::Vector3(position))],
        Insertable::Seat | Insertable::VehicleSeat => vec![
            ("Size", Value::Vector3(Vector3::new(2.0, 1.0, 2.0))),
            ("Position", Value::Vector3(position)),
        ],
        // A room to walk into, with its bottom on the ground.
        // Sizeable haze over a stretch of the world, its bottom a little
        // below the ground so hills and hollows fill too.
        Insertable::FogVolume => vec![
            ("Size", Value::Vector3(Vector3::new(200.0, 60.0, 200.0))),
            (
                "Position",
                Value::Vector3(Vector3::new(position.x, position.y + 26.0, position.z)),
            ),
            ("BlendDistance", Value::Number(20.0)),
        ],
        // A room's air, its faces sharp-ish so it ends at the walls.
        Insertable::InteriorVolume => vec![
            (
                "Position",
                Value::Vector3(Vector3::new(position.x, position.y + 6.0, position.z)),
            ),
            ("BlendDistance", Value::Number(1.0)),
            ("Priority", Value::Number(1.0)),
        ],
        Insertable::ReverbZone | Insertable::GraphicsVolume | Insertable::WeatherVolume => vec![(
            "Position",
            Value::Vector3(Vector3::new(position.x, position.y + 6.0, position.z)),
        )],
        // A pool sunk into the ground at the focus point, its surface a
        // unit below it, so it reads as water at once and can be raised.
        Insertable::WaterVolume => vec![(
            "Position",
            Value::Vector3(Vector3::new(position.x, position.y - 3.0, position.z)),
        )],
        // Big enough to walk into, with its bottom on the ground.
        Insertable::DamageZone => vec![
            ("Size", Value::Vector3(Vector3::new(8.0, 4.0, 8.0))),
            (
                "Position",
                Value::Vector3(Vector3::new(position.x, position.y + 2.0, position.z)),
            ),
        ],
        // Lying on the ground at the focus point, reaching a unit above
        // and below it.
        Insertable::ProjectedDecal => vec![("Position", Value::Vector3(position))],
        // A pad with its bottom on the ground.
        Insertable::SpawnLocation => vec![(
            "Position",
            Value::Vector3(Vector3::new(position.x, position.y + 0.5, position.z)),
        )],
        // Scales with the screen, laid out over all of it, so a UI made at
        // one size looks the same at any other.
        Insertable::ScreenGui => vec![("ScaleMode", Value::String("Scale".to_owned()))],
        // New lights cast shadows (ray traced, with Ray traced shadows on).
        // The classes' default stays off, so saved worlds look the same.
        _ if what.class().is_light() => vec![("Shadows", Value::Bool(true))],
        _ => Vec::new(),
    };
    for (name, value) in properties {
        world
            .set_property(id, name, value)
            .expect("every part has these properties");
    }
    id
}

/// The car Insert > Vehicle makes, with no parent yet: a Model named Car
/// whose 6×1×10 Chassis is two units above `position` (where its wheels
/// stand), facing -Z, with a VehicleSeat welded on its left-hand side (a
/// Drive prompt in it, so a character beside the car on either side gets
/// in with Interact, and one walking into that side sits on it), and four
/// VehicleWheels (the front two steer), each moving an anchored,
/// uncolliding cylinder.
pub fn vehicle(world: &mut World, position: Vector3) -> InstanceId {
    let at = |x: f32, y: f32, z: f32| {
        Value::Vector3(Vector3::new(position.x + x, position.y + y, position.z + z))
    };
    let car = world.create(ClassName::Model).expect("not a service");
    world.set_name(car, "Car").expect("just made");
    let mut make = |class, name: &str, parent: InstanceId, properties: Vec<(&str, Value)>| {
        let id = world.create(class).expect("not a service");
        world.set_name(id, name).expect("just made");
        for (property, value) in properties {
            world
                .set_property(id, property, value)
                .expect("the class has it");
        }
        world.set_parent(id, Some(parent)).expect("a new Model");
        id
    };
    let chassis = make(
        ClassName::Part,
        "Chassis",
        car,
        vec![
            ("Size", Value::Vector3(Vector3::new(6.0, 1.0, 10.0))),
            ("Position", at(0.0, 2.0, 0.0)),
            ("Color", Value::Color3(Color3::new(0.8, 0.2, 0.18))),
        ],
    );
    let seat = make(
        ClassName::VehicleSeat,
        "DriverSeat",
        car,
        vec![
            ("Size", Value::Vector3(Vector3::new(2.0, 1.0, 2.0))),
            ("Position", at(-2.0, 3.0, 1.0)),
            ("Color", Value::Color3(Color3::new(0.2, 0.2, 0.22))),
        ],
    );
    make(
        ClassName::WeldConstraint,
        "SeatWeld",
        chassis,
        vec![
            ("Part0", Value::Instance(Some(chassis))),
            ("Part1", Value::Instance(Some(seat))),
        ],
    );
    // Got into from beside it with Interact (E), as the built-in vehicles
    // are: walking into the seat works too, but from the ground the
    // chassis stops a character before it touches the seat on top.
    make(
        ClassName::ProximityPrompt,
        "DrivePrompt",
        seat,
        vec![
            ("ActionText", Value::String("Drive".to_owned())),
            ("ObjectText", Value::String("Car".to_owned())),
            ("RequiresLineOfSight", Value::Bool(false)),
            ("MaxActivationDistance", Value::Number(9.0)),
        ],
    );
    // Out on the ground beside the driver's side, clear of the wheels.
    make(
        ClassName::Attachment,
        "Exit",
        seat,
        vec![("Position", Value::Vector3(Vector3::new(-4.5, -2.9, 0.0)))],
    );
    for (name, x, z) in [
        ("FrontLeft", -3.5, -3.5),
        ("FrontRight", 3.5, -3.5),
        ("BackLeft", -3.5, 3.5),
        ("BackRight", 3.5, 3.5),
    ] {
        // A cylinder's round faces are along its X, as a wheel's axle is.
        let shown = make(
            ClassName::Part,
            &format!("{name}Wheel"),
            car,
            vec![
                ("Shape", Value::PartType(PartType::Cylinder)),
                ("Size", Value::Vector3(Vector3::new(0.8, 2.0, 2.0))),
                ("Position", at(x, 1.0, z)),
                ("Color", Value::Color3(Color3::new(0.1, 0.1, 0.1))),
                ("Anchored", Value::Bool(true)),
                ("CanCollide", Value::Bool(false)),
            ],
        );
        make(
            ClassName::VehicleWheel,
            name,
            chassis,
            vec![
                ("Position", Value::Vector3(Vector3::new(x, -1.0, z))),
                ("Steers", Value::Bool(z < 0.0)),
                ("WheelPart", Value::Instance(Some(shown))),
            ],
        );
    }
    car
}

pub use axcenity_character::rig::{CHARACTER_STATES, character};

/// Makes `character` (a Model Insert > Character made) an enemy that
/// fights by itself: a Fighter the computer controls, which falls when
/// knocked out, and feet planted as it steps in and out (its controller's
/// `FootPlacement`).
pub fn make_enemy_fighter(world: &mut World, character: InstanceId) {
    let fighter = world.create(ClassName::Fighter).expect("a Fighter");
    world.set_name(fighter, "Fighter").expect("just made");
    for (name, value) in [
        (
            "ControlledBy",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "FighterControl".to_owned(),
                item: "Computer".to_owned(),
            }),
        ),
        ("FallWhenKnockedOut", Value::Bool(true)),
    ] {
        world
            .set_property(fighter, name, value)
            .expect("a Fighter's");
    }
    world
        .set_parent(fighter, Some(character))
        .expect("a new Model");
    let controllers: Vec<InstanceId> = world
        .get(character)
        .map(|model| model.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|child| child.class().is_character_controller())
        })
        .collect();
    for controller in controllers {
        let _ = world.set_property(controller, "FootPlacement", Value::Bool(true));
    }
}

/// The Tool Insert > Tool makes, with no parent yet: a Tool with a Handle
/// part (a 1 × 1 × 4 stick lying along -Z, centred on `position`) and a
/// Grip Attachment at its back end, so it's held pointing forward.
pub fn tool(world: &mut World, position: Vector3) -> InstanceId {
    let tool = world.create(ClassName::Tool).expect("not a service");
    world.set_name(tool, "Tool").expect("just made");
    let handle = world.create(ClassName::Part).expect("not a service");
    world.set_name(handle, "Handle").expect("just made");
    for (property, value) in [
        ("Size", Value::Vector3(Vector3::new(1.0, 1.0, 4.0))),
        ("Position", Value::Vector3(position)),
    ] {
        world
            .set_property(handle, property, value)
            .expect("a Part has it");
    }
    world.set_parent(handle, Some(tool)).expect("a new Tool");
    let grip = world.create(ClassName::Attachment).expect("not a service");
    world.set_name(grip, "Grip").expect("just made");
    world
        .set_property(
            grip,
            "Position",
            Value::Vector3(Vector3::new(0.0, 0.0, 1.5)),
        )
        .expect("an Attachment has it");
    world.set_parent(grip, Some(handle)).expect("a new part");
    tool
}

/// Gold, for a coin.
pub const COIN_COLOR: Color3 = Color3::new(1.0, 0.78, 0.2);

/// A moving platform's color, and its End marker's.
pub const MOVING_PLATFORM_COLOR: Color3 = Color3::new(0.95, 0.65, 0.25);

/// How see-through a moving platform's End marker is in the editor.
pub const END_TRANSPARENCY: f64 = 0.6;

/// A moving platform at `position` and its End at `end`: an anchored
/// 8×1×8 orange Part named "Moving Platform" with a `MovingPlatform`
/// inside, and a see-through copy named "Moving Platform End" that
/// doesn't collide, which the game hides. Not in the world yet.
pub fn moving_platform(
    world: &mut World,
    position: Vector3,
    end: Vector3,
) -> (InstanceId, InstanceId) {
    let mut part = |name: &str, at: Vector3, marker: bool| {
        let id = world.create(ClassName::Part).expect("not a service");
        world.set_name(id, name).expect("just made");
        for (property, value) in [
            ("Size", Value::Vector3(Vector3::new(8.0, 1.0, 8.0))),
            ("Position", Value::Vector3(at)),
            ("Anchored", Value::Bool(true)),
            ("Color", Value::Color3(MOVING_PLATFORM_COLOR)),
            ("Material", Value::Material(Material::SmoothPlastic)),
            ("CanCollide", Value::Bool(!marker)),
            (
                "Transparency",
                Value::Number(if marker { END_TRANSPARENCY } else { 0.0 }),
            ),
            ("CastShadow", Value::Bool(!marker)),
        ] {
            world
                .set_property(id, property, value)
                .expect("a Part has it");
        }
        id
    };
    let platform = part("Moving Platform", position, false);
    let marker = part("Moving Platform End", end, true);
    let mover = world
        .create(ClassName::MovingPlatform)
        .expect("not a service");
    world
        .set_property(mover, "End", Value::Instance(Some(marker)))
        .expect("a MovingPlatform has it");
    world.set_parent(mover, Some(platform)).expect("a new part");
    (platform, marker)
}

/// The coin Insert > Coin makes, with no parent yet: an anchored gold
/// disc named Coin standing on its edge, centred on `position`, that
/// players walk through (CanCollide off), with a `Pickup` adding 1 to
/// their Coins and a `Sparkle` emitter that only sparkles when it's
/// collected (Rate 0).
pub fn coin(world: &mut World, position: Vector3) -> InstanceId {
    let coin = world.create(ClassName::Part).expect("not a service");
    world.set_name(coin, "Coin").expect("just made");
    for (property, value) in [
        ("Shape", Value::PartType(PartType::Cylinder)),
        // A cylinder's round faces look along X: a disc on its edge.
        ("Size", Value::Vector3(Vector3::new(0.4, 2.4, 2.4))),
        ("Position", Value::Vector3(position)),
        ("Anchored", Value::Bool(true)),
        ("CanCollide", Value::Bool(false)),
        ("Color", Value::Color3(COIN_COLOR)),
        ("Material", Value::Material(Material::Metal)),
    ] {
        world
            .set_property(coin, property, value)
            .expect("a Part has it");
    }
    let pickup = world.create(ClassName::Pickup).expect("not a service");
    world.set_parent(pickup, Some(coin)).expect("a new part");
    let sparkle = world
        .create(ClassName::ParticleEmitter)
        .expect("not a service");
    world.set_name(sparkle, "Sparkle").expect("just made");
    for (property, value) in [
        ("ParticleType", Value::ParticleType(ParticleType::Magic)),
        ("Rate", Value::Number(0.0)),
        ("Lifetime", Value::Number(0.6)),
        ("Speed", Value::Number(4.0)),
        ("SpreadAngle", Value::Number(180.0)),
        ("Size", Value::Number(0.6)),
        ("SizeEnd", Value::Number(0.1)),
        ("Color", Value::Color3(Color3::new(1.0, 0.95, 0.6))),
        ("ColorEnd", Value::Color3(COIN_COLOR)),
    ] {
        world
            .set_property(sparkle, property, value)
            .expect("a ParticleEmitter has it");
    }
    world.set_parent(sparkle, Some(coin)).expect("a new part");
    coin
}

/// Makes a `class` element named `name` in `parent` with `properties`, for
/// the game screens below.
fn screen_element(
    world: &mut World,
    class: ClassName,
    name: &str,
    parent: InstanceId,
    properties: Vec<(&str, Value)>,
) -> InstanceId {
    let id = world.create(class).expect("not a service");
    world.set_name(id, name).expect("just made");
    for (property, value) in properties {
        world
            .set_property(id, property, value)
            .expect("the element has it");
    }
    world.set_parent(id, Some(parent)).expect("a new element");
    id
}

fn classed(classes: &str) -> (&'static str, Value) {
    ("Class", Value::String(classes.to_owned()))
}

fn udim2(x: f32, x_offset: f32, y: f32, y_offset: f32) -> Value {
    Value::UDim2(UDim2::new(x, x_offset, y, y_offset))
}

/// A game screen's backdrop over the whole view (`Panel`) and the card in
/// its middle, `width` by `height` (`Card`), in [`GAME_SCREENS_CSS`]'s look.
/// `light` dims the game behind less (a title screen, so the player sees
/// what they're about to play).
fn backdrop_and_card(
    world: &mut World,
    screen: InstanceId,
    light: bool,
    width: f32,
    height: f32,
) -> InstanceId {
    let backdrop = if light {
        "game-backdrop game-backdrop-light"
    } else {
        "game-backdrop"
    };
    let dark = Value::Color3(Color3::new(0.024, 0.024, 0.031));
    let panel = screen_element(
        world,
        ClassName::Frame,
        "Panel",
        screen,
        vec![
            ("Position", udim2(0.0, 0.0, 0.0, 0.0)),
            ("Size", udim2(1.0, 0.0, 1.0, 0.0)),
            ("BackgroundColor", dark.clone()),
            (
                "BackgroundTransparency",
                Value::Number(if light { 0.55 } else { 0.28 }),
            ),
            classed(backdrop),
        ],
    );
    screen_element(
        world,
        ClassName::Frame,
        "Card",
        panel,
        vec![
            ("Position", udim2(0.5, -width / 2.0, 0.5, -height / 2.0)),
            ("Size", udim2(0.0, width, 0.0, height)),
            (
                "BackgroundColor",
                Value::Color3(Color3::new(0.06, 0.06, 0.067)),
            ),
            ("BackgroundTransparency", Value::Number(0.06)),
            classed(GAME_CARD_CLASS),
        ],
    )
}

/// A card's big words, `top` down from its top edge.
fn heading(world: &mut World, card: InstanceId, name: &str, text: &str, top: f32) {
    screen_element(
        world,
        ClassName::TextLabel,
        name,
        card,
        vec![
            ("Position", udim2(0.0, 24.0, 0.0, top)),
            ("Size", udim2(1.0, -48.0, 0.0, 96.0)),
            ("BackgroundTransparency", Value::Number(1.0)),
            classed("game-title"),
            ("Text", Value::String(text.to_owned())),
            ("TextColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
            ("TextSize", Value::Number(64.0)),
        ],
    );
}

/// A card's main button, `top` down from its top edge, and the hint under
/// it that Enter or a controller's A button presses it too.
fn button_and_hint(world: &mut World, card: InstanceId, name: &str, text: &str, top: f32) {
    screen_element(
        world,
        ClassName::TextButton,
        name,
        card,
        vec![
            ("Position", udim2(0.5, -120.0, 0.0, top)),
            ("Size", udim2(0.0, 240.0, 0.0, 60.0)),
            (
                "BackgroundColor",
                Value::Color3(Color3::new(0.27, 0.38, 0.9)),
            ),
            ("BackgroundTransparency", Value::Number(0.0)),
            classed("game-button"),
            ("Text", Value::String(text.to_owned())),
            ("TextColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
            ("TextSize", Value::Number(26.0)),
        ],
    );
    screen_element(
        world,
        ClassName::TextLabel,
        "Hint",
        card,
        vec![
            ("Position", udim2(0.0, 24.0, 0.0, top + 72.0)),
            ("Size", udim2(1.0, -48.0, 0.0, 24.0)),
            ("BackgroundTransparency", Value::Number(1.0)),
            classed("game-hint"),
            (
                "Text",
                Value::String("or press Enter (A on a controller)".to_owned()),
            ),
            ("TextColor", Value::Color3(Color3::new(0.6, 0.6, 0.64))),
            ("TextSize", Value::Number(16.0)),
        ],
    );
}

/// A title screen for a game named `name`, as Insert > Title Screen makes
/// it: a Screen covering the view with a dark `Panel` and a rounded `Card`
/// in its middle holding the `Title` and `Subtitle` Labels, the `Start`
/// Button and a `Hint`, and the `TitleScreen` whose settings each device
/// writes into them during Play (`axcenity_gameplay::title_screen`). Not
/// yet in the tree.
pub fn title_screen(world: &mut World, name: &str) -> InstanceId {
    let screen = world.create(ClassName::ScreenGui).expect("not a service");
    world.set_name(screen, "Title Screen").expect("just made");
    world
        .set_property(screen, "DisplayOrder", Value::Number(10.0))
        .expect("a Screen has it");
    // The game world shows, dimmed, round the card: it's what the player
    // is about to play.
    let card = backdrop_and_card(world, screen, true, 680.0, 340.0);
    heading(world, card, "Title", name, 36.0);
    screen_element(
        world,
        ClassName::TextLabel,
        "Subtitle",
        card,
        vec![
            ("Position", udim2(0.0, 24.0, 0.0, 134.0)),
            ("Size", udim2(1.0, -48.0, 0.0, 36.0)),
            ("BackgroundTransparency", Value::Number(1.0)),
            classed("game-subtitle"),
            ("Text", Value::String(String::new())),
            ("TextColor", Value::Color3(Color3::new(0.8, 0.82, 0.88))),
            ("TextSize", Value::Number(24.0)),
            ("Visible", Value::Bool(false)),
        ],
    );
    button_and_hint(world, card, "Start", "Start", 196.0);
    screen_element(
        world,
        ClassName::TitleScreen,
        "TitleScreen",
        screen,
        vec![("Title", Value::String(name.to_owned()))],
    );
    screen
}

/// Win or Lose for a game, as Insert > Win or Lose makes it: a Screen
/// (hidden until someone wins or loses) dimming the view, with a rounded
/// `Card` in its middle holding the `Result` Label, the `PlayAgain` Button
/// and a `Hint`, and the `GameResult` that decides
/// (`axcenity_gameplay::game_result`), winning as `win_when` says. During
/// Play the card is classed `game-won` or `game-lost`. Not yet in the tree.
pub fn game_result(world: &mut World, win_when: &str) -> InstanceId {
    let screen = world.create(ClassName::ScreenGui).expect("not a service");
    world.set_name(screen, "Win or Lose").expect("just made");
    for (property, value) in [
        ("DisplayOrder", Value::Number(20.0)),
        ("Enabled", Value::Bool(false)),
    ] {
        world
            .set_property(screen, property, value)
            .expect("a Screen has it");
    }
    let card = backdrop_and_card(world, screen, false, 600.0, 300.0);
    heading(world, card, "Result", "You win!", 36.0);
    button_and_hint(world, card, "PlayAgain", "Play again", 156.0);
    let win_when = Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "GameWinWhen".to_owned(),
        item: win_when.to_owned(),
    });
    screen_element(
        world,
        ClassName::GameResult,
        "GameResult",
        screen,
        vec![("WinWhen", win_when)],
    );
    screen
}

/// The CSS class of the card in the middle of a game screen
/// ([`title_screen`], [`game_result`]): [`GAME_SCREENS_CSS`] is made unless
/// a stylesheet already has a rule for it.
pub const GAME_CARD_CLASS: &str = "game-card";

/// The CSS class of a small box at the edge of the screen during Play, such
/// as the coin Counter.
pub const GAME_HUD_CLASS: &str = "game-hud";

/// What the stylesheet of the game screens is called (`game-screens.css`).
pub const GAME_SCREENS_FILE: &str = "game-screens";

/// The stylesheet Insert > Title Screen, Win or Lose and the first Coin
/// add: one look for a game's own screens, the game menu's (its Menu
/// button and cards: `templates/shared/menu.css`).
pub const GAME_SCREENS_CSS: &str =
    "/* The game's own screens: the title screen, Win or Lose and the coin
   counter. One look, the game menu's, so a colour changed here changes
   every screen. */

/* Behind a screen: the game, dimmed (less behind a title, so the player
   sees what they're about to play). */
.game-backdrop {
  background-color: rgba(6, 6, 8, 0.72);
}
.game-backdrop-light {
  background-color: rgba(6, 6, 8, 0.45);
}

/* The card in the middle of a screen. Solid: the UI blends in linear
   light, so even a little see-through shows the horizon through it. */
.game-card {
  background-color: #0f0f11;
  border: 1px solid rgba(255, 255, 255, 0.09);
  border-radius: 16px;
  box-shadow: 0 12px 40px rgba(0, 0, 0, 0.45);
}

/* Its big words, and the line under them. */
.game-title {
  color: #ffffff;
  font-family: Inter;
  font-weight: bold;
  text-align: center;
  vertical-align: middle;
}
.game-subtitle {
  color: #9a9aa3;
  font-family: Inter;
  text-align: center;
  vertical-align: middle;
}

/* Its button (Start, Play again): ringed, as it's the one Enter or a
   controller's A presses. */
.game-button {
  background-color: #4562e6;
  color: #ffffff;
  font-family: Inter;
  font-weight: 600;
  border: 2px solid #8aa2ff;
  border-radius: 10px;
}
.game-button:hover {
  background-color: #5674f0;
}
.game-hint {
  color: #8a8a93;
  font-family: Inter;
  text-align: center;
  vertical-align: middle;
}

/* Winning shows gold, losing red. */
.game-won {
  border: 2px solid #f5c542;
}
.game-won .game-title {
  color: #ffd76a;
}
.game-lost {
  border: 2px solid #f07178;
}
.game-lost .game-title {
  color: #ff9aa0;
}

/* A box at the edge of the screen: the coin counter. Solid too. */
.game-hud {
  background-color: #0f0f11;
  border: 1px solid rgba(255, 255, 255, 0.09);
  border-radius: 10px;
  color: #ffd76a;
  font-family: Inter;
  font-weight: 600;
  text-align: center;
  vertical-align: middle;
  padding: 0 14px;
}
";

/// The CSS class of the bars [`health_bar`] makes.
pub const HEALTH_BAR_CLASS: &str = "health-bar";

/// The stylesheet Insert > UI > Health bar adds, as `health-bar.css`, if
/// no stylesheet has a `.health-bar` rule yet.
pub const HEALTH_BAR_CSS: &str =
    "/* Insert > UI > Health bar, in the game screens' look. A ProgressBar
   with an ObjectValue named Health inside it shows that Health out of its
   MaxHealth; with nothing in the ObjectValue, each player's own. */
.health-bar {
  background-color: #0f0f11;
  border: 1px solid rgba(255, 255, 255, 0.09);
  border-radius: 9px;
}
.health-bar::fill {
  background-color: #46c35a;
  border-radius: 8px;
}
";

/// The Model `near` is, or is in: where a new Health goes.
pub fn model_of(world: &World, near: Option<InstanceId>) -> Option<InstanceId> {
    let mut at = near;
    while let Some(id) = at {
        let instance = world.get(id)?;
        if instance.class() == ClassName::Model && is_saved(world, id) {
            return Some(id);
        }
        at = instance.parent();
    }
    None
}

/// The Health a new health bar follows: the one in (or around) `near`'s
/// Model, or else the Workspace's Health whose Model is nearest
/// `position`. `None` when the Workspace has none.
pub fn nearest_health(
    world: &World,
    near: Option<InstanceId>,
    position: Vector3,
) -> Option<InstanceId> {
    let is_health = |id: InstanceId| {
        world
            .get(id)
            .is_some_and(|instance| instance.class() == ClassName::Health)
    };
    let mut at = near;
    while let Some(id) = at {
        let instance = world.get(id)?;
        if is_health(id) {
            return Some(id);
        }
        if let Some(&health) = instance.children().iter().find(|&&child| is_health(child)) {
            return Some(health);
        }
        at = instance.parent();
    }
    let distance = |health: InstanceId| {
        let at = world
            .get(health)
            .and_then(|h| h.parent())
            .and_then(|holder| body_part(world, holder))
            .and_then(|part| world.get(part)?.property("Position")?.as_vector3())
            .unwrap_or_default();
        let (dx, dy, dz) = (at.x - position.x, at.y - position.y, at.z - position.z);
        dx * dx + dy * dy + dz * dz
    };
    world
        .descendants(world.workspace())
        .into_iter()
        .filter(|&id| is_health(id))
        .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
}

/// The part a billboard over `holder` floats on: `holder` itself if it's a
/// part, else its first part (a character's body).
fn body_part(world: &World, holder: InstanceId) -> Option<InstanceId> {
    let is_part = |id: InstanceId| {
        world
            .get(id)
            .is_some_and(|instance| instance.class().is_base_part())
    };
    if is_part(holder) {
        return Some(holder);
    }
    world
        .descendants(holder)
        .into_iter()
        .find(|&id| is_part(id))
}

/// What [`health_bar`] made, with no parents yet: the billboard goes in
/// `billboard.1` (`None` when there's no Health with a part to float
/// over), the HUD ScreenGui in the Workspace.
pub struct HealthBar {
    pub billboard: Option<(InstanceId, InstanceId)>,
    pub hud: InstanceId,
}

/// Insert > UI > Health bar: a BillboardGui two units over the part of
/// `health`'s Model, holding a bar, and a ScreenGui with a bar at the top
/// left of the screen, under the game menu's Menu button. Each bar has the
/// class `health-bar` and an ObjectValue named `Health` pointing at
/// `health`, so it follows that Health with no script; with no `health`
/// the ObjectValue is empty and the bar shows each player their own
/// (`axcenity_gameplay::health::follow_local_player`).
pub fn health_bar(world: &mut World, health: Option<InstanceId>) -> HealthBar {
    let make = |world: &mut World, class, name: &str, properties: Vec<(&str, Value)>| {
        let id = world.create(class).expect("not a service");
        world.set_name(id, name).expect("just made");
        for (property, value) in properties {
            world
                .set_property(id, property, value)
                .expect("the class has it");
        }
        id
    };
    let (shown, max) = health
        .and_then(|id| world.get(id))
        .map(|instance| {
            let number = |name| instance.property(name).and_then(Value::as_number);
            (
                number("Health").unwrap_or(100.0),
                number("MaxHealth").unwrap_or(100.0),
            )
        })
        .unwrap_or((100.0, 100.0));
    let bar = |world: &mut World, parent: InstanceId, size: UDim2, position: UDim2| {
        let bar = make(
            world,
            ClassName::ProgressBar,
            "HealthBar",
            vec![
                ("Class", Value::String(HEALTH_BAR_CLASS.to_owned())),
                ("Size", Value::UDim2(size)),
                ("Position", Value::UDim2(position)),
                ("Value", Value::Number(shown)),
                ("MaxValue", Value::Number(max)),
            ],
        );
        world
            .set_parent(bar, Some(parent))
            .expect("a new UI element");
        let binding = make(
            world,
            ClassName::ObjectValue,
            "Health",
            vec![("Value", Value::Instance(health))],
        );
        world.set_parent(binding, Some(bar)).expect("a new bar");
    };
    let holder = health
        .and_then(|id| world.get(id)?.parent())
        .and_then(|holder| body_part(world, holder));
    let billboard = holder.map(|part| {
        let billboard = make(
            world,
            ClassName::BillboardGui,
            "HealthBillboard",
            vec![
                ("Size", Value::UDim2(UDim2::new(0.0, 120.0, 0.0, 14.0))),
                ("UnitsOffset", Value::Vector3(Vector3::new(0.0, 4.0, 0.0))),
                ("MaxDistance", Value::Number(100.0)),
            ],
        );
        bar(
            world,
            billboard,
            UDim2::new(1.0, 0.0, 1.0, 0.0),
            UDim2::default(),
        );
        (billboard, part)
    });
    // Laid out as the game menu is (1280 by 720), under its Menu button.
    let hud = make(
        world,
        ClassName::ScreenGui,
        "HealthHud",
        vec![
            ("ScaleMode", Value::String("Scale".to_owned())),
            ("DesignWidth", Value::Number(1280.0)),
            ("DesignHeight", Value::Number(720.0)),
        ],
    );
    bar(
        world,
        hud,
        UDim2::new(0.0, 200.0, 0.0, 18.0),
        UDim2::new(0.0, 16.0, 0.0, 66.0),
    );
    HealthBar { billboard, hud }
}

/// Where a new `what` goes: into `near` if it's ReplicatedStorage or
/// ServerStorage, or a
/// Model or Folder in a place that's saved (see [`is_saved`]), or for an
/// Animation, a part or a ScreenGui or frame it can animate. Otherwise a
/// RemoteEvent (or RemoteFunction, BindableEvent or BindableFunction) goes
/// into ReplicatedStorage (where both sides find it), and
/// anything else into the Workspace. An Atmosphere, Clouds, Weather,
/// OutlineEffect, ColorCorrectionEffect or lens effect goes into Lighting,
/// and a Team
/// into Teams; an Atmosphere, ColorCorrectionEffect, ExposureEffect,
/// FogEffect or BloomEffect goes into the selected GraphicsVolume. A
/// SoundGroup goes into the selected SoundGroup, and a sound effect into
/// the selected Sound or SoundGroup; otherwise both go into SoundService.
pub fn insert_parent(world: &World, near: Option<InstanceId>, what: Insertable) -> InstanceId {
    if what.goes_in_volume()
        && let Some(volume) = near.filter(|&id| is_graphics_volume(world, id))
    {
        return volume;
    }
    // A Weathering ages what it's in: the selected group or part, or else
    // the whole world from Lighting.
    if what == Insertable::Weathering {
        return near
            .filter(|&id| {
                world.get(id).is_some_and(|instance| {
                    matches!(
                        instance.class(),
                        ClassName::Model | ClassName::Folder | ClassName::FloorPlan
                    ) || instance.class().is_base_part()
                }) && is_saved(world, id)
            })
            .unwrap_or(world.lighting());
    }
    if matches!(
        what,
        Insertable::Atmosphere
            | Insertable::Clouds
            | Insertable::Weather
            | Insertable::Season
            | Insertable::Climate
            | Insertable::OutlineEffect
            | Insertable::ColorCorrectionEffect
            | Insertable::LensEffect(_)
    ) {
        return world.lighting();
    }
    if what == Insertable::Team {
        return world.teams();
    }
    if matches!(what, Insertable::SoundGroup | Insertable::SoundEffect(_)) {
        let holds = |id: &InstanceId| {
            world.get(*id).is_some_and(|instance| {
                instance.class() == ClassName::SoundGroup
                    || (matches!(what, Insertable::SoundEffect(_))
                        && instance.class() == ClassName::Sound)
            }) && is_saved(world, *id)
        };
        return near.filter(holds).unwrap_or(world.sound_service());
    }
    let default = match what {
        Insertable::RemoteEvent | Insertable::Messenger(_) => world.replicated_storage(),
        what if what.is_ui_element() => screen_gui_for(world, near).unwrap_or(world.workspace()),
        _ => world.workspace(),
    };
    near.filter(|&id| {
        let is_group = world.get(id).is_some_and(|instance| {
            matches!(instance.class(), ClassName::Model | ClassName::Folder)
        });
        let is_ui_container = is_ui_container(world, id);
        let is_sound_container = world.get(id).is_some_and(|instance| {
            instance.class().is_base_part() || instance.class() == ClassName::Model
        });
        // An Attachment's (or wheel's) Position is on its part, so only a
        // part holds one.
        let is_part = world
            .get(id)
            .is_some_and(|instance| instance.class().is_base_part());
        id == world.replicated_storage()
            || id == world.server_storage()
            || (is_group && is_saved(world, id))
            // PlayerSetup's ItemContainers are copied into each Player.
            || (what == Insertable::ItemContainer && id == world.starter_player())
            // A Value object goes inside whatever is selected.
            || (matches!(what, Insertable::Value(_)) && is_saved(world, id))
            || (matches!(
                what,
                Insertable::Attachment
                    | Insertable::VehicleWheel
                    | Insertable::ClickDetector
                    | Insertable::Decal
                    | Insertable::SurfacePaint
            ) && is_part
                && is_saved(world, id))
            // A SplineFollower or Mechanism moves the part or Model it's
            // in.
            || (matches!(what, Insertable::SplineFollower | Insertable::Mechanism)
                && (is_part || is_group)
                && is_saved(world, id))
            // A SplineMesh, SplineScatter, TerrainPath or building follows
            // the Spline it's in.
            || (matches!(
                what,
                Insertable::SplineMesh
                    | Insertable::SplineScatter
                    | Insertable::Hedge
                    | Insertable::TerrainPath
                    | Insertable::BuildingGenerator
            )
                && world
                    .get(id)
                    .is_some_and(|instance| instance.class() == ClassName::Spline)
                && is_saved(world, id))
            // A prompt shows over its part or Attachment.
            || (what == Insertable::ProximityPrompt
                && (is_part
                    || world
                        .get(id)
                        .is_some_and(|instance| instance.class() == ClassName::Attachment))
                && is_saved(world, id))
            || (is_ui_container
                && (what.is_ui_element() || what == Insertable::Animation)
                && is_saved(world, id))
            || (is_sound_container
                && matches!(
                    what,
                    Insertable::Sound
                        | Insertable::PointLight
                        | Insertable::SpotLight
                        | Insertable::RectLight
                        | Insertable::ReflectionProbe
                        | Insertable::LightProbeVolume
                        | Insertable::ParticleEmitter
                        | Insertable::BillboardGui
                        | Insertable::Animator
                        | Insertable::Ragdoll
                        | Insertable::IKControl
                        | Insertable::FaceControls
                        | Insertable::Fracture
                        | Insertable::Animation
                        | Insertable::ThirdPersonController
                        | Insertable::FirstPersonController
                        | Insertable::NavigationAgent
                )
                && is_saved(world, id))
    })
    .unwrap_or(default)
}

/// Whether `id` is a GraphicsVolume that's saved, so it can hold effects.
pub fn is_graphics_volume(world: &World, id: InstanceId) -> bool {
    world
        .get(id)
        .is_some_and(|instance| instance.class() == ClassName::GraphicsVolume)
        && is_saved(world, id)
}

/// The middle of the top of the Part or MeshPart `id`, where a new
/// Checkpoint goes. `None` for anything else.
pub fn top_of(world: &World, id: Option<InstanceId>) -> Option<Vector3> {
    let instance = world.get(id?)?;
    if !instance.class().is_base_part() {
        return None;
    }
    let position = instance.property("Position")?.as_vector3()?;
    let size = instance.property("Size")?.as_vector3()?;
    Some(Vector3::new(
        position.x,
        position.y + size.y.abs() / 2.0,
        position.z,
    ))
}

/// True when a character controller already moves `id`: one is inside it,
/// or inside a Model or part that holds it.
pub fn has_controller(world: &World, id: InstanceId) -> bool {
    let is_controller = |id: InstanceId| {
        world
            .get(id)
            .is_some_and(|instance| instance.class().is_character_controller())
    };
    if world.descendants(id).into_iter().any(is_controller) {
        return true;
    }
    let mut holder = world.get(id).and_then(|instance| instance.parent());
    while let Some(parent) = holder {
        let Some(instance) = world.get(parent) else {
            break;
        };
        if instance
            .children()
            .iter()
            .any(|&child| is_controller(child))
        {
            return true;
        }
        holder = instance.parent();
    }
    false
}

/// True if a new `what` needs a ScreenGui made first: it's UI, and there's
/// no ScreenGui or Frame for it to go in.
pub fn needs_screen_gui(world: &World, near: Option<InstanceId>, what: Insertable) -> bool {
    what.is_ui_element() && !is_ui_container(world, insert_parent(world, near, what))
}

/// True if `id` is in the Workspace, ReplicatedStorage, ServerStorage, Teams
/// or SoundService: the places the world file saves what's inside.
pub fn is_saved(world: &World, id: InstanceId) -> bool {
    world.is_descendant_of(id, world.workspace())
        || world.is_descendant_of(id, world.replicated_storage())
        || world.is_descendant_of(id, world.server_storage())
        || world.is_descendant_of(id, world.teams())
        || world.is_descendant_of(id, world.sound_service())
}

/// A name that none of `parent`'s children has: `wanted` itself if it's
/// free, otherwise with the first free number from 2 on the end ("Part",
/// "Part2", "Part3"). A number already on the end is replaced, so a copy of
/// "Part2" is "Part3", not "Part22".
pub fn unique_name(world: &World, parent: InstanceId, wanted: &str) -> String {
    numbered_names(wanted)
        .find(|name| world.find_first_child(parent, name).is_none())
        .expect("some number is always free")
}

/// `wanted`, then `wanted` with 2, 3, 4… on the end, without end. A number
/// already on the end is replaced.
pub fn numbered_names(wanted: &str) -> impl Iterator<Item = String> {
    let stem = wanted.trim_end_matches(|c: char| c.is_ascii_digit());
    // A name that is all digits, such as "7", keeps them: "72", "73".
    let stem = if stem.is_empty() { wanted } else { stem }.to_string();
    std::iter::once(wanted.to_string()).chain((2u64..).map(move |number| format!("{stem}{number}")))
}

/// Whether `id` can be deleted, duplicated or moved, or why not, in words
/// for a tooltip.
pub fn check_editable(world: &World, id: InstanceId) -> Result<(), &'static str> {
    let instance = world.get(id).ok_or("It no longer exists.")?;
    if instance.class().is_service() {
        return Err("Services are always there, so they can't be deleted, copied or moved.");
    }
    if is_file_script(instance) {
        // A script is its `.lua` file, and its Instance always sits in its
        // service; copying it would mean copying the file. A script inside
        // an object (G2) is copied and moved like anything else: its copies
        // share the file.
        return Err("Scripts can't be copied or moved yet. Insert a new one instead.");
    }
    if instance.class() == ClassName::Player {
        return Err("Players only exist while the game runs.");
    }
    // What's in Lighting (an Atmosphere, effects) is saved with it.
    if !is_saved(world, id) && !world.is_descendant_of(id, world.lighting()) {
        return Err(
            "Only things in the World and SharedStorage are saved, so only those can be changed.",
        );
    }
    if world.is_locked(id) {
        return Err("It's locked. Right-click it in the Explorer to unlock it.");
    }
    Ok(())
}

/// Whether `instance` is a script from the `scripts` folder: its Instance
/// stands for its file, so renaming or deleting it renames or deletes the
/// file. A script inside an object (one with a `SourceFile`, G2) isn't.
pub fn is_file_script(instance: &axcenity_core::Instance) -> bool {
    instance.class().is_script() && instance.source_file().is_none()
}

/// Whether `id` can be deleted, or why not. Scripts can, unlike in
/// [`check_editable`]: deleting one deletes its file.
pub fn check_delete(world: &World, id: InstanceId) -> Result<(), &'static str> {
    match world.get(id) {
        Some(instance) if instance.class().is_script() => Ok(()),
        _ => check_editable(world, id),
    }
}

/// Whether `id` can be moved into `parent`, or why not.
pub fn check_move(world: &World, id: InstanceId, parent: InstanceId) -> Result<(), &'static str> {
    check_editable(world, id)?;
    if parent == id || world.is_descendant_of(parent, id) {
        return Err("Something can't go inside itself.");
    }
    if world
        .get(parent)
        .is_some_and(|parent| parent.class().is_script())
    {
        // A script is a file; what's inside it couldn't be saved.
        return Err("Scripts can't hold other things. Use a Folder or a Model.");
    }
    let saved_service = parent == world.workspace() || parent == world.replicated_storage();
    if !saved_service && !is_saved(world, parent) {
        // The world file only holds those two, so it would be lost on saving.
        return Err(
            "Only things in the World and SharedStorage are saved, so it has to stay in one of them.",
        );
    }
    Ok(())
}

/// Whether `id` can be dragged onto `object` in the Explorer, or why not:
/// [`check_move`], except for a Script or LocalScript that is a file in
/// its service, which is **attached** to the object instead (its file moves
/// into `objects/`, as a script inside an object, G2).
pub fn check_attach(world: &World, id: InstanceId, object: InstanceId) -> Result<(), &'static str> {
    let instance = world.get(id).ok_or("It no longer exists.")?;
    if !is_file_script(instance) {
        return check_move(world, id, object);
    }
    if !can_attach(instance) {
        return Err(
            "A ModuleScript stays where require finds it. Drag a Script or a ClientScript onto an \
             object to attach it.",
        );
    }
    let target = world.get(object).ok_or("It no longer exists.")?;
    if target.class().is_service() {
        return Err("Drag it onto an object to attach it, such as a part, a Model or a Folder.");
    }
    if target.class().is_script() {
        return Err("Scripts can't hold other things. Use a Folder or a Model.");
    }
    if !is_saved(world, object) {
        return Err(
            "Only things in the World and SharedStorage are saved, so it has to go in one of them.",
        );
    }
    if world.is_locked(object) {
        return Err("It's locked. Right-click it in the Explorer to unlock it.");
    }
    Ok(())
}

/// Whether `instance`, a script that is a file in its service, can be
/// dragged onto an object to attach it ([`check_attach`]).
pub fn can_attach(instance: &axcenity_core::Instance) -> bool {
    is_file_script(instance)
        && matches!(instance.class(), ClassName::Script | ClassName::LocalScript)
}

/// True if `id` can go in a prefab: something in the Workspace that isn't
/// a script or a service. UI can (G5): a ScreenGui, or elements inside one,
/// with the scripts inside them that have a `SourceFile`.
pub fn can_be_prefab(world: &World, id: InstanceId) -> bool {
    let Some(instance) = world.get(id) else {
        return false;
    };
    let class = instance.class();
    !class.is_service() && !class.is_script() && world.is_descendant_of(id, world.workspace())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_character_makes_a_welded_five_stud_rig_with_every_piece() {
        let mut world = World::new();
        let at = Vector3::new(4.0, 0.0, -2.0);
        let path = "assets/animations/Character/Character.statemachine.json";
        let model = character(&mut world, at, path);
        let names: Vec<(ClassName, String)> = world
            .get(model)
            .unwrap()
            .children()
            .iter()
            .map(|&id| {
                let child = world.get(id).unwrap();
                (child.class(), child.name().to_owned())
            })
            .collect();
        for class in [
            ClassName::Humanoid,
            ClassName::ThirdPersonController,
            ClassName::Health,
            ClassName::Inventory,
            ClassName::Animator,
        ] {
            assert_eq!(
                names.iter().filter(|(c, _)| *c == class).count(),
                1,
                "{class}"
            );
        }
        let parts: Vec<InstanceId> = world
            .descendants(model)
            .into_iter()
            .filter(|&id| world.get(id).unwrap().class() == ClassName::Part)
            .collect();
        assert_eq!(parts.len(), 6);
        // A part named Right Arm, where Tools are held.
        assert!(world.find_first_child(model, "Right Arm").is_some());
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        for &part in &parts {
            let instance = world.get(part).unwrap();
            let position = instance.property("Position").unwrap().as_vector3().unwrap();
            let size = instance.property("Size").unwrap().as_vector3().unwrap();
            low = low.min(position.y - size.y / 2.0);
            high = high.max(position.y + size.y / 2.0);
        }
        assert_eq!((low, high), (0.0, 5.0));
        let welds = world
            .descendants(model)
            .into_iter()
            .filter(|&id| world.get(id).unwrap().class() == ClassName::WeldConstraint)
            .count();
        assert_eq!(welds, 5);
        let animator = world.find_first_child(model, "Animator").unwrap();
        assert_eq!(
            world.get(animator).unwrap().property("StateMachine"),
            Some(&Value::String(path.to_owned()))
        );
    }

    fn child(world: &mut World, parent: InstanceId, class: ClassName, name: &str) -> InstanceId {
        let id = world.create(class).unwrap();
        world.set_name(id, name).unwrap();
        world.set_parent(id, Some(parent)).unwrap();
        id
    }

    #[test]
    fn new_names_are_unique_among_siblings() {
        let mut world = World::new();
        let workspace = world.workspace();
        assert_eq!(unique_name(&world, workspace, "Part"), "Part");
        child(&mut world, workspace, ClassName::Part, "Part");
        assert_eq!(unique_name(&world, workspace, "Part"), "Part2");
        child(&mut world, workspace, ClassName::Part, "Part2");
        assert_eq!(unique_name(&world, workspace, "Part"), "Part3");
        // The number on the end is replaced, not added to.
        assert_eq!(unique_name(&world, workspace, "Part2"), "Part3");
        // Only siblings count: an empty Model has room for "Part".
        let model = child(&mut world, workspace, ClassName::Model, "Model");
        assert_eq!(unique_name(&world, model, "Part"), "Part");
        child(&mut world, workspace, ClassName::Part, "7");
        assert_eq!(unique_name(&world, workspace, "7"), "72");
    }

    #[test]
    fn each_primitive_gets_its_shape_size_and_position() {
        let mut world = World::new();
        let at = Vector3::new(1.0, 2.0, 3.0);
        for what in Insertable::PARTS {
            let id = create(&mut world, what, at);
            let part = world.get(id).unwrap();
            let Insertable::Part(shape) = what else {
                unreachable!()
            };
            assert_eq!(part.property("Shape"), Some(&Value::PartType(shape)));
            assert_eq!(part.property("Position"), Some(&Value::Vector3(at)));
            assert_eq!(
                part.property("Size"),
                Some(&Value::Vector3(new_part_size(shape)))
            );
            assert_eq!(part.parent(), None);
        }
        let model = create(&mut world, Insertable::Model, at);
        assert_eq!(world.get(model).unwrap().class(), ClassName::Model);
    }

    #[test]
    fn a_weather_volume_is_made_like_a_graphics_volume_and_goes_into_the_workspace() {
        let mut world = World::new();
        let ground = Vector3::new(3.0, 1.0, -8.0);
        let weather = create(&mut world, Insertable::WeatherVolume, ground);
        let look = create(&mut world, Insertable::GraphicsVolume, ground);
        let made = world.get(weather).unwrap();
        assert_eq!(made.class(), ClassName::WeatherVolume);
        assert_eq!(Insertable::WeatherVolume.class(), ClassName::WeatherVolume);
        assert_eq!(Insertable::WeatherVolume.label(), "Weather Volume");
        // Its bottom on the ground: 12 units high, so its middle 6 up.
        assert_eq!(
            made.property("Position"),
            Some(&Value::Vector3(Vector3::new(3.0, 7.0, -8.0)))
        );
        assert_eq!(
            made.property("Position"),
            world.get(look).unwrap().property("Position")
        );
        assert_eq!(
            made.property("Size"),
            world.get(look).unwrap().property("Size")
        );

        // On the ribbon with the other volumes, and never inside one.
        assert!(Insertable::VOLUMES.contains(&Insertable::WeatherVolume));
        assert!(!Insertable::WeatherVolume.goes_in_volume());
        world.set_parent(look, Some(world.workspace())).unwrap();
        assert_eq!(
            insert_parent(&world, Some(look), Insertable::WeatherVolume),
            world.workspace()
        );
        // What changes the look doesn't go into a WeatherVolume.
        world.set_parent(weather, Some(world.workspace())).unwrap();
        assert!(!is_graphics_volume(&world, weather));
    }

    #[test]
    fn prompts_go_on_a_part_or_attachment_and_click_detectors_on_a_part() {
        let mut world = World::new();
        let workspace = world.workspace();
        let door = child(&mut world, workspace, ClassName::Part, "Door");
        let handle = child(&mut world, door, ClassName::Attachment, "Handle");
        let sound = child(&mut world, door, ClassName::Sound, "Creak");
        let prompt = Insertable::ProximityPrompt;
        let detector = Insertable::ClickDetector;
        assert_eq!(insert_parent(&world, Some(door), prompt), door);
        assert_eq!(insert_parent(&world, Some(handle), prompt), handle);
        assert_eq!(insert_parent(&world, Some(door), detector), door);
        assert_eq!(insert_parent(&world, Some(handle), detector), workspace);
        assert_eq!(insert_parent(&world, Some(sound), prompt), workspace);
        let mechanism = Insertable::Mechanism;
        assert_eq!(insert_parent(&world, Some(door), mechanism), door);
        assert_eq!(insert_parent(&world, Some(handle), mechanism), workspace);
    }

    #[test]
    fn new_things_go_into_a_selected_model_or_folder_otherwise_the_workspace() {
        let mut world = World::new();
        let workspace = world.workspace();
        let folder = child(&mut world, workspace, ClassName::Folder, "Folder");
        let model = child(&mut world, folder, ClassName::Model, "Model");
        let part = child(&mut world, model, ClassName::Part, "Part");
        let block = Insertable::Part(PartType::Block);
        assert_eq!(insert_parent(&world, Some(folder), block), folder);
        assert_eq!(insert_parent(&world, Some(model), block), model);
        assert_eq!(insert_parent(&world, Some(part), block), workspace);
        assert_eq!(insert_parent(&world, None, block), workspace);
        assert_eq!(insert_parent(&world, Some(world.root()), block), workspace);
        // A Folder outside the saved places wouldn't be saved.
        let loose = world.create(ClassName::Folder).unwrap();
        assert_eq!(insert_parent(&world, Some(loose), block), workspace);
    }

    #[test]
    fn remote_events_go_into_replicated_storage_unless_a_group_is_selected() {
        let mut world = World::new();
        let storage = world.replicated_storage();
        let remote = Insertable::RemoteEvent;
        assert_eq!(insert_parent(&world, None, remote), storage);
        assert_eq!(
            insert_parent(&world, Some(world.workspace()), remote),
            storage
        );
        let remotes = child(&mut world, storage, ClassName::Folder, "Remotes");
        assert_eq!(insert_parent(&world, Some(remotes), remote), remotes);
        // Right-clicking ReplicatedStorage inserts anything there.
        let folder = Insertable::Folder;
        assert_eq!(insert_parent(&world, Some(storage), folder), storage);
        let id = create(&mut world, remote, Vector3::new(0.0, 0.0, 0.0));
        assert_eq!(world.get(id).unwrap().class(), ClassName::RemoteEvent);
    }

    #[test]
    fn ui_insertions_nest_under_screen_guis_and_frames() {
        let mut world = World::new();
        let workspace = world.workspace();
        let gui = child(&mut world, workspace, ClassName::ScreenGui, "Hud");
        let frame = child(&mut world, gui, ClassName::Frame, "Panel");

        assert_eq!(insert_parent(&world, Some(gui), Insertable::Frame), gui);
        assert_eq!(
            insert_parent(&world, Some(frame), Insertable::TextLabel),
            frame
        );
        assert_eq!(
            insert_parent(&world, Some(frame), Insertable::ScreenGui),
            workspace
        );
        // With a part selected, or nothing, UI still goes in the ScreenGui.
        let part = child(&mut world, workspace, ClassName::Part, "Part");
        assert_eq!(
            insert_parent(&world, Some(part), Insertable::TextButton),
            gui
        );
        assert_eq!(insert_parent(&world, None, Insertable::ImageLabel), gui);
        assert!(!needs_screen_gui(&world, None, Insertable::Frame));
        assert!(needs_screen_gui(&World::new(), None, Insertable::Frame));
        assert!(!needs_screen_gui(
            &World::new(),
            None,
            Insertable::ScreenGui
        ));
    }

    #[test]
    fn moves_into_your_own_descendant_or_out_of_the_workspace_are_rejected() {
        let mut world = World::new();
        let workspace = world.workspace();
        let model = child(&mut world, workspace, ClassName::Model, "Car");
        let wheel = child(&mut world, model, ClassName::Part, "Wheel");
        let hub = child(&mut world, wheel, ClassName::Part, "Hub");
        let other = child(&mut world, workspace, ClassName::Folder, "Props");

        assert_eq!(check_move(&world, wheel, other), Ok(()));
        assert_eq!(check_move(&world, hub, workspace), Ok(()));
        assert!(check_move(&world, model, model).is_err());
        assert!(check_move(&world, model, wheel).is_err());
        assert!(check_move(&world, model, hub).is_err());
        assert!(check_move(&world, model, world.server_script_service()).is_err());
        assert!(check_move(&world, model, world.root()).is_err());
        assert!(check_move(&world, workspace, other).is_err());
        // ReplicatedStorage is saved too.
        let storage = world.replicated_storage();
        assert_eq!(check_move(&world, model, storage), Ok(()));
        let remotes = child(&mut world, storage, ClassName::Folder, "Remotes");
        assert_eq!(check_move(&world, wheel, remotes), Ok(()));
        assert_eq!(check_editable(&world, remotes), Ok(()));
    }

    #[test]
    fn services_cannot_be_deleted_copied_or_moved_and_scripts_can_only_be_deleted() {
        let mut world = World::new();
        let script_service = world.server_script_service();
        let script = child(&mut world, script_service, ClassName::Script, "door");
        let client = world.starter_player_scripts();
        let local_script = child(&mut world, client, ClassName::LocalScript, "keys");
        let services = [
            world.root(),
            world.workspace(),
            world.players(),
            world.replicated_storage(),
            script_service,
            client,
        ];
        for id in services.into_iter().chain([script, local_script]) {
            assert!(check_editable(&world, id).is_err());
        }
        for id in services {
            assert!(check_delete(&world, id).is_err());
        }
        assert_eq!(check_delete(&world, script), Ok(()));
        assert_eq!(check_delete(&world, local_script), Ok(()));
        let workspace = world.workspace();
        let part = child(&mut world, workspace, ClassName::Part, "Part");
        assert_eq!(check_editable(&world, part), Ok(()));
        // What's in Lighting is saved with it, so it can be deleted, but
        // Lighting itself can't.
        let lighting = world.lighting();
        let outlines = child(&mut world, lighting, ClassName::OutlineEffect, "Outlines");
        assert_eq!(check_delete(&world, outlines), Ok(()));
        assert!(check_delete(&world, lighting).is_err());
        assert!(check_move(&world, part, lighting).is_err());
    }
}
