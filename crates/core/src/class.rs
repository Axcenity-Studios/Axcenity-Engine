//! Instance classes and the properties each one has.

use std::fmt;

use crate::enums::{Material, PartType, ParticleType, TextureChannel, ToneMapping};
use crate::sequence::{ColorSequence, NumberSequence};
use crate::value::{CFrame, Color3, EnumItem, UDim2, Value, Vector2, Vector3};

/// Events every Instance has, whatever its class. `Changed` fires with the
/// name of a property that got a new value, `ChildAdded` and `ChildRemoved`
/// with the child. Scripts reach them like class events: `part.Changed`.
/// `Lighting.ClockTime` and `GeographicLatitude` for worlds saved before
/// they existed: on this day, at this place, the sun is where it always
/// was (toward 0.5, 1, 0.25), so those worlds look as they did.
/// The properties that name texture files, on a SurfaceAppearance or a
/// TerrainLayer (each class has only some of them).
pub const TEXTURE_MAP_PROPERTIES: [&str; 9] = [
    "ColorMap",
    "NormalMap",
    "MetalnessMap",
    "RoughnessMap",
    "AmbientOcclusionMap",
    "EmissiveMap",
    "OpacityMap",
    "SpecularMap",
    "HeightMap",
];

pub const DEFAULT_CLOCK_TIME: f64 = 10.2748873292782;
pub const DEFAULT_LATITUDE: f64 = 14.0362434679265;
/// A floor plan lamp's light's usual color temperature, in kelvin: a warm
/// white household bulb.
pub const LAMP_KELVIN: f64 = 2700.0;

pub const INSTANCE_EVENTS: [&str; 10] = [
    "Changed",
    "ChildAdded",
    "ChildRemoved",
    "DescendantAdded",
    "DescendantRemoving",
    "AncestryChanged",
    "Destroying",
    "StreamedIn",
    "StreamedOut",
    // Fires with an attribute's name when `SetAttribute` changes it.
    "AttributeChanged",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClassName {
    /// The root of the tree, called `game` in scripts.
    DataModel,
    /// The service that holds the 3D world.
    Workspace,
    /// The service that holds a Player for everyone in the game.
    Players,
    /// The service for the world's lighting, such as shadows.
    Lighting,
    /// The service for things both sides use, such as RemoteEvents.
    ReplicatedStorage,
    /// The service that holds server scripts.
    ServerScriptService,
    /// The service for things only the server uses, such as Models a
    /// Script clones into the Workspace. Never sent to players' devices
    /// (Phase 64).
    ServerStorage,
    /// The service with what each player starts with. Holds
    /// StarterPlayerScripts.
    StarterPlayer,
    /// Holds the LocalScripts, which run on the player's side. Inside
    /// StarterPlayer, and can't be moved, like a service.
    StarterPlayerScripts,
    /// The service that holds the Teams (Phase 47).
    Teams,
    /// The service that holds the SoundGroups (Phase 52): the game's
    /// audio buses.
    SoundService,
    /// The default chat (Phase 67): `ChatEnabled`, `MessageReceived`,
    /// `SendMessage`, `DisplaySystemMessage` and `OnIncomingMessage`.
    TextChatService,
    /// A side players are on, in Teams: they spawn on the SpawnLocations
    /// of its `TeamColor`.
    Team,
    /// A solid shape in the world.
    Part,
    /// A solid 3D model imported from a glTF or FBX file (or some objects
    /// in one), which it names in `MeshId`. Drawn with the file's own materials.
    MeshPart,
    /// Parts combined into one solid by Union, Negate or Intersect (Phase
    /// 50): drawn and collided as the model in `MeshId` (the result,
    /// saved by the editor), with the parts it was made of inside it,
    /// hidden, for Separate.
    UnionOperation,
    /// A Part that cuts itself out of the parts it's unioned with (Phase
    /// 50). Shown pink and see-through in the editor.
    NegateOperation,
    /// The parts a MeshPart made by Group as Mesh was made of, kept inside
    /// it for Ungroup Mesh: like a UnionOperation's parts, everything in it
    /// is out of the world (not drawn, simulated or queried). `Origin` and
    /// `OriginSize` are where the MeshPart was when it was grouped, so
    /// Ungroup Mesh puts the parts where the MeshPart is now.
    GroupedParts,
    /// A Part that characters sit on: one that touches it while it's empty
    /// and enabled sits down (`Occupant`).
    Seat,
    /// A Seat that drives the car it's welded into: while someone sits on
    /// it, the Move action sets `Throttle` and `Steer`, and its
    /// VehicleWheels push, turn and hold the car.
    VehicleSeat,
    /// A Part that hurts (Phase 43): every Health whose Model has a part
    /// inside it loses `DamagePerSecond` a second. Anchored, see-through
    /// and walked through by default.
    DamageZone,
    /// A Part the listener walks into (Phase 52): while the camera is
    /// inside it, its `ReverbType` preset blends onto the spatial Sounds
    /// over `FadeTime` seconds. Anchored, see-through and walked through.
    ReverbZone,
    /// A Part characters spawn on (Phase 47): an `Enabled` one of their
    /// team's `TeamColor`, or a `Neutral` one, chosen at random. For
    /// `Duration` seconds after, a ForceField keeps them from harm.
    SpawnLocation,
    /// Lua code that runs on the server. Its source lives in a
    /// `*.server.lua` file, not in a property.
    Script,
    /// Lua code that runs on the player's side (input, camera). Its source
    /// lives in a `*.client.lua` file.
    LocalScript,
    /// Lua code that other scripts load with `require`, from a `*.module.lua`
    /// file. It runs once per side, the first time it's required.
    ModuleScript,
    /// Carries messages between Scripts and LocalScripts.
    RemoteEvent,
    /// Asks the other side and waits for its answer: a LocalScript's
    /// `InvokeServer` returns what the server's `OnServerInvoke` returns.
    RemoteFunction,
    /// An event scripts on one side fire for each other (`Fire`, `Event`).
    BindableEvent,
    /// A function scripts on one side call for each other (`Invoke`, `OnInvoke`).
    BindableFunction,
    /// Someone playing the game. Made by the engine when they join, in Players.
    Player,
    /// Groups the parts of one thing, such as a car or a house.
    Model,
    /// Groups Instances to keep the tree tidy. Has no effect on the game.
    Folder,
    /// Texture maps for a Part, or for one material of a MeshPart (named by
    /// `MaterialName`, in place of the file's own).
    SurfaceAppearance,
    /// Root of a group of in-game UI elements.
    ScreenGui,
    /// A colored rectangular UI element.
    Frame,
    /// A UI element that displays text.
    TextLabel,
    /// A label on the screen that shows the local player's `Stat` (coins,
    /// say) as "Coins 3 / 10" against its goal: every Pickup of that
    /// stat (`Goal` "AllOfThem") or `GoalNumber`. The server decides who
    /// reaches it first (`ReachedBy`) and fires `GoalReached(player)`.
    Counter,
    /// A UI element that can be activated by clicking or tapping.
    TextButton,
    /// A UI element that displays an image from the project.
    ImageLabel,
    /// A box the player can type in.
    TextBox,
    /// Shows one direct child Frame at a time. Those Frames are its pages.
    PageLayout,
    /// Lays its children out in a grid, left to right, then top to bottom.
    Table,
    /// A Frame whose children sit on a canvas bigger than it, scrolled
    /// with the wheel, its bars, or a drag. It always clips its children.
    ScrollingFrame,
    /// A track with a thumb dragged (or the track clicked) to pick a
    /// number between `MinValue` and `MaxValue`.
    Slider,
    /// An on/off switch or checkbox, flipped by a click.
    Toggle,
    /// A box that opens a list of `Options` to pick one from.
    Dropdown,
    /// A bar filled as far as `Value` is from `MinValue` to `MaxValue`.
    /// Display only.
    ProgressBar,
    /// The slots of an ItemContainer (feature expansion AE-01.2): each
    /// record's icon, count and durability, drawn by the UI from this
    /// device's records, or an equipment container's named slots. Items are
    /// dragged between grids.
    ItemGrid,
    /// UI that floats in the world, on the part it is parented to.
    BillboardGui,
    /// Plays an audio file from the project.
    Sound,
    /// An audio bus (Phase 52): the Sounds whose `SoundGroup` is it, and
    /// the SoundGroups inside it, mixed at its `Volume` through its effects.
    SoundGroup,
    /// Inside a Sound or SoundGroup: makes it sound like a room (Phase 52).
    ReverbSoundEffect,
    /// Inside a Sound or SoundGroup: raises or lowers its lows, mids and
    /// highs.
    EqualizerSoundEffect,
    /// Inside a Sound or SoundGroup: turns down what's louder than
    /// `Threshold`.
    CompressorSoundEffect,
    /// Inside a Sound or SoundGroup: repeats it after `Delay` seconds.
    EchoSoundEffect,
    /// Inside a Sound or SoundGroup: overdrives it.
    DistortionSoundEffect,
    /// Inside a Sound or SoundGroup: raises or lowers its pitch without
    /// changing its speed.
    PitchShiftSoundEffect,
    /// Inside a Sound or SoundGroup: lets through only what's below `Cutoff`.
    LowPassSoundEffect,
    /// Inside a Sound or SoundGroup: lets through only what's above `Cutoff`.
    HighPassSoundEffect,
    /// Light that shines in every direction from just above its parent
    /// part, or from its own `Position` when it isn't in a part.
    PointLight,
    /// Light that shines in a cone from just above its parent part, or
    /// from its own `Position` when it isn't in a part.
    SpotLight,
    /// Light that shines from a rectangle `Width` by `Height` units, out of
    /// its front only, like a window or a softbox: from just above its
    /// parent part, or from its own `Position` when it isn't in a part.
    RectLight,
    /// Inside a Part: what's in the part's box reflects the world as the
    /// editor baked it from the part's middle (`Bake`), not the sky.
    ReflectionProbe,
    /// Inside a Part: a grid of light probes filling the part's box, which
    /// light what's in it with the light the editor baked around them
    /// (`Bake`), not the sky's.
    LightProbeVolume,
    /// Inside Lighting: the sky is drawn as light scattered by air (sunsets
    /// redden it, night darkens it) in place of its colors, and colors the
    /// sun's light. It also lights and is reflected by surfaces.
    Atmosphere,
    /// Inside Lighting: a layer of cloud high in the sky, lit by the sun,
    /// whose shadows fall on the world. The Workspace's `GlobalWind`
    /// carries it along.
    Clouds,
    /// Inside Lighting: rain or snow falling around the camera, and how wet
    /// and snow-covered every surface is. Changes ease in over
    /// `TransitionTime`.
    Weather,
    /// Inside Lighting: the time of year. Leaves turn to their autumn
    /// colours and fall, low plants and grass dry, and spring's leaves come
    /// in fresh; with `FollowsWeather`, lying snow takes it toward winter.
    Season,
    /// Inside Lighting: the climate. A calendar of four seasons, a
    /// temperature with days, nights and passing fronts, and seeded storms
    /// whose rain, sleet or snow follows it; during Play it drives the
    /// Weather and Season (and the clock and clouds).
    Climate,
    /// Inside a Climate: one season's own length, temperatures and storms,
    /// in place of its biome's.
    ClimateSeason,
    /// Ages what it's in, as time and the weather do: moss and damp near
    /// the ground and on what faces up, rust on metal, paint peeling, and
    /// grime streaked down walls. Inside a Model, Folder, FloorPlan or
    /// part it ages everything there; inside Lighting, the whole world.
    Weathering,
    /// Inside Lighting: lines drawn along the edges of everything solid
    /// (silhouettes and creases), found on screen, with no setup per part.
    OutlineEffect,
    /// Inside Lighting: changes the finished picture's colors (brightness,
    /// contrast, saturation, a tint, a lookup table, posterizing and a
    /// palette), after tone mapping.
    ColorCorrectionEffect,
    /// Inside Lighting: blurs what's nearer or farther than the distance in
    /// focus, as a camera's lens does.
    DepthOfFieldEffect,
    /// Inside Lighting: darkens (or tints) the picture toward its corners.
    VignetteEffect,
    /// Inside Lighting: moving noise over the picture, as on film.
    FilmGrainEffect,
    /// Inside Lighting: red and blue drift apart toward the picture's
    /// edges, as through a cheap lens.
    ChromaticAberrationEffect,
    /// Inside Lighting: makes the edges between colors crisper.
    SharpenEffect,
    /// Inside Lighting: shafts of light streaming from the sun past what's
    /// in front of it (bright sky between leaves, a window), on screen.
    SunRaysEffect,
    /// Inside Lighting: ghosts and a halo of the brightest lights mirrored
    /// across the picture, and smudges on the lens lit by them.
    LensFlareEffect,
    /// Inside Lighting: streaks what moves across the view, as a camera's
    /// shutter open while it moves does.
    MotionBlurEffect,
    /// An invisible part that changes the look while the camera is inside
    /// it, fading in over `BlendDistance` outside it: the effects inside it
    /// (color correction, exposure, fog, atmosphere and bloom) replace the
    /// world's. Where volumes overlap, the higher `Priority` wins.
    GraphicsVolume,
    /// An invisible part that sets the weather inside its box by hand,
    /// wherever the camera is: whether rain and snow fall there
    /// (`Precipitation`), how much of the world's snow lies (`Snow`) and
    /// how wet surfaces are (`Wetness`), in place of the shelter the engine
    /// finds. By default it's a shelter: an interior, dry and bare. Where
    /// volumes overlap, the higher `Priority` wins.
    WeatherVolume,
    /// A part full of water to its top (advanced physics AP1): drawn as
    /// water, and the water things float in and characters swim in
    /// (`FluidDensity`, `FluidDrag`, `WaterCurrent`, `Buoyancy`,
    /// `Swimmable`). Always a box, whatever its Shape. Where waters
    /// overlap, the higher `Priority` wins (a Terrain's water is 0).
    WaterVolume,
    /// Inside a GraphicsVolume: the exposure there, in place of Lighting's.
    ExposureEffect,
    /// Inside a GraphicsVolume: distance fog there, in place of the world's.
    FogEffect,
    /// Inside a GraphicsVolume: how bright light blooms there, in place of
    /// Lighting's bloom.
    BloomEffect,
    /// Gives off particles (sparks, smoke, fire...) from inside its parent part.
    ParticleEmitter,
    /// Inside a Part, MeshPart, Model, ScreenGui or UI element: plays
    /// animation on its parent, with its state machine (if it has one) and
    /// the AnimationTracks loaded from it.
    Animator,
    /// Points at a clip (`*.anim.json`). An Animator on the same parent
    /// plays it: from `animator:LoadAnimation(animation)`, or by itself
    /// when the game starts if `AutoPlay` is ticked.
    Animation,
    /// One Animation loaded on an Animator (`animator:LoadAnimation`), to
    /// play, stop and blend. Made by the engine, never saved.
    AnimationTrack,
    /// Plays a cutscene sequence (`*.sequence.json`, Phase 51): its camera
    /// cuts, property keys, clips, sounds, events, fades, letterbox,
    /// subtitles and levels, from `Play` until `Completed`.
    Sequence,
    /// A curve through its SplinePoint children (Phase 73), for movers,
    /// patrols and cameras to follow. Drawn in the editor only.
    Spline,
    /// One point a Spline passes through, and how the curve bends there.
    SplinePoint,
    /// Moves the Part or Model it's parented to along a Spline at `Speed`
    /// (Phase 73): moving platforms, trains and gondolas.
    SplineFollower,
    /// Bends a model along the Spline it's in, repeated to fill its length
    /// (Phase 74): roads, pipes, fences and rails. Its pieces are made
    /// from the spline whenever it changes, never saved.
    SplineMesh,
    /// Places models along the Spline it's in, or inside a closed one
    /// (Phase 74), from a seed. Made from the spline, never saved.
    SplineScatter,
    /// A clipped hedge grown along the Spline it's in, its foot on the
    /// ground under it, full at its corners. Made from the spline, never
    /// saved (`docs/editor/hedges.md`).
    Hedge,
    /// Inside a part: a picture on one of its faces (`Face`), tinted by
    /// `Color3`, stretched across the face or repeated every
    /// `StudsPerTileU` by `StudsPerTileV` units (Phase 75).
    Decal,
    /// A box (`Position`, `Orientation`, `Size`) that lays its picture onto
    /// whatever solid surfaces are inside it, facing its front (-Z, a
    /// CFrame's LookVector), for bullet holes, puddles, road markings and
    /// dirt (Phase 75). `Workspace:SpawnDecal` places ones that fade out.
    ProjectedDecal,
    /// A landscape: a heightfield (kept beside the Instance, see
    /// [`TerrainData`](crate::TerrainData)) shaded by its TerrainLayers.
    Terrain,
    /// Inside a Terrain: one material it can be painted with, and the rule
    /// that lays it down by itself (by height and slope).
    TerrainLayer,
    /// Inside a part: paints its PaintLayers over the part's own look, by
    /// brush (the Paint Surfaces tool) or script, as a terrain's layers
    /// are painted over its ground. Where each shows is kept in `Data`,
    /// `Detail` texels a unit over the part's surface.
    SurfacePaint,
    /// Inside a SurfacePaint: one look it paints with (a built-in
    /// material, a material file or texture maps), tiled `TileSize` units
    /// a copy, and how it blends where it meets the others.
    PaintLayer,
    /// Walks and runs a character kinematically during Play, and owns the
    /// camera from behind it. Parented to the character Model, or to a
    /// Part. Not a physics body.
    ThirdPersonController,
    /// The same movement as a ThirdPersonController, with the camera at the
    /// character's eyes. A character has one controller or the other.
    FirstPersonController,
    /// Walks the Model or Part it is parented to along the navigation mesh
    /// to `Destination` during Play, or straight at `Velocity`. Not a
    /// physics body.
    NavigationAgent,
    /// A place in the world a character can be put back at. Scripts make
    /// one active with `SaveService:SetCheckpoint`, which captures the game
    /// there, and `SaveService:RestoreCheckpoint` returns to it.
    Checkpoint,
    /// A named viewpoint in the world: a shot for a Sequence's camera
    /// cuts, and what `workspace.CurrentCamera = viewpoint` looks through
    /// in the game (following it as it moves or tweens). Its Position and
    /// Orientation are in the world, even inside a part. The editor shows
    /// it as an icon with its view's frustum; the game doesn't draw it.
    Camera,
    /// A point and a direction on the part it's parented to, which moves
    /// with the part. `Position` and `Orientation` are relative to the
    /// part; scripts also read `WorldCFrame`. Not drawn in the game.
    Attachment,
    /// A wheel of the car whose chassis part it's parented to: where it is
    /// (`Position` and `Orientation`, relative to the part, as an
    /// Attachment's), how big, how springy, and whether it steers, drives
    /// and brakes. It rolls toward its -Z, turning about its X. Not drawn;
    /// its `WheelPart` is moved to it.
    VehicleWheel,
    /// A ragdoll for the skinned MeshPart it's parented to (Phase 41): a
    /// capsule Part per main bone (named after the bone) and a
    /// BallSocketConstraint per joint, made by Build in the editor. While
    /// `Enabled`, physics moves the capsules and they pose the bones;
    /// otherwise they follow the animation and physics leaves them out.
    Ragdoll,
    /// Inverse kinematics during the game for the skinned MeshPart it's in
    /// (Phase 79): after the Animator and before drawing, it turns the
    /// bones from `ChainRoot` down to `EndEffector` toward its `Target`, as
    /// `Type` says. `Weight` says how much, fading over `SmoothTime`.
    IKControl,
    /// The face of the skinned MeshPart it's in (facial animation F3): one
    /// number property per standard facial control (`FACE_CONTROLS`, 0 to
    /// 1), which a face profile (`Profile`, or the best fit) turns into the
    /// model's blend shape weights and eye and jaw bone turns, after the
    /// body's pose and before drawing.
    FaceControls,
    /// Breaks the Part or MeshPart it's parented to into pieces (Phase 42):
    /// Generate in the editor cuts it into `Pieces` Voronoi pieces, saved
    /// as `<name>.fracture.glb` (`PiecesId`). An impact faster than
    /// `Threshold`, or `Shatter(point, force)`, replaces the part with its
    /// pieces, which fly from the point and fade after `DebrisLifetime`.
    Fracture,
    /// How much a Model can take (Phase 43): `Health` out of `MaxHealth`,
    /// lost to `TakeDamage`, damage zones and falls, won back by `Heal`
    /// and by regenerating `RegenRate` a second once `RegenDelay` seconds
    /// pass without damage. At 0 it fires `Died` once.
    Health,
    /// A prompt to do something, under a part or an Attachment (Phase 44):
    /// when the player character comes within `MaxActivationDistance`, the
    /// nearest one shows `ActionText` and `ObjectText` with the key or
    /// button bound to its input map `Action`, and holding that for
    /// `HoldDuration` seconds fires `Triggered`.
    ProximityPrompt,
    /// How InteractPrompts look on screen: a template a game maker adjusts
    /// in the Properties panel instead of writing CSS. The first one in the
    /// game styles every prompt that doesn't name its own (`PromptStyle`
    /// on the prompt), floor plan doors' and windows' prompts included:
    /// its `Size`, where it shows (`Placement`, `Offset`), whether it has a
    /// background and the object's name, and its colours. A project's CSS
    /// still wins over it.
    PromptStyle,
    /// Makes the part it's parented to clickable (Phase 44): `MouseClick`
    /// and `RightMouseClick` fire when the mouse clicks it from within
    /// `MaxActivationDistance`, and the cursor turns to `CursorIcon` over it.
    ClickDetector,
    /// Makes the part or Model it's in a working mechanism: a door, drawer,
    /// lid, hatch, valve or shutter. It turns around (`Motion` Hinge) or
    /// slides along (Slide) its `Pivot` Attachment's X axis by `OpenAmount`
    /// while `IsOpen`, unless `IsLocked` or it `NeedsPower` and isn't
    /// `IsPowered`. During Play the server moves its parts over `OpenTime`
    /// seconds from where they're placed (`Openness` open, normally 0), and
    /// with `Interactive` players open and close it with an InteractPrompt.
    Mechanism,
    /// Makes the part it's in something players collect by walking into it,
    /// such as a coin: the server adds `Amount` to the player's `Stat` (a
    /// number in their `leaderstats`), hides the part and fires
    /// `Collected(player)`. With `RespawnTime` it comes back after that
    /// many seconds (`docs/scripting/api-gameplay.md`, Pickups).
    Pickup,
    /// Moves the part it's in (and the parts welded to it) to the part
    /// `End` stands at and back during Play, at `Speed`, waiting `Wait`
    /// seconds at each end; characters standing on it ride along. The
    /// server moves it. `End` is a marker: hidden in the game
    /// (`docs/scripting/api-gameplay.md`, Moving platforms).
    MovingPlatform,
    /// Makes the Screen it's in the game's title screen: it shows `Title`,
    /// `Subtitle` and a Start button (`ButtonText`) as the game starts,
    /// and with `HoldPlayer` the player can't move or be hurt until they
    /// press Start (a click, a tap, Enter or a controller's A or Start).
    /// Fires `Started(player)` on the server (`docs/scripting/api-gameplay.md`,
    /// Title screens).
    TitleScreen,
    /// Makes the Screen it's in the game's Win or Lose screen: the server
    /// decides when a player wins (`WinWhen`: they knock out the enemies,
    /// a Counter reaches its goal, they touch `WinPart`) or loses
    /// (`LoseWhen`: their Health runs out), the winner sees `WinText`, the
    /// others who won, a loser `LoseText`, and Play again starts the game
    /// over. Fires `Won(player)` and `Lost(player)` on the server
    /// (`docs/scripting/api-gameplay.md`, Win or lose).
    GameResult,
    /// A character's hand combat (hand combat C2, `docs/scripting/api-combat.md`),
    /// in its Model beside its Avatar and Health: it plays the attacks of
    /// its `Moveset` from the player's Primary (held for a heavy attack) and
    /// the Block action, or from scripts (`Attack`, `HeavyAttack`,
    /// `Block`); the server finds what each blow touches, deals its damage
    /// through Health and plays the reaction. Fires `AttackStarted`, `Hit`,
    /// `Blocked` and `Parried`.
    Fighter,
    /// Something a character can carry (Phase 45), a Model of parts with
    /// one `Handle`: touching a dropped one puts it in the character's
    /// Inventory, and equipping holds it in the right hand by its `Grip`.
    /// Fires `Equipped`, `Unequipped`, `Activated` (the Primary action) and
    /// `Deactivated`.
    Tool,
    /// The Tools a character carries (Phase 45), put in the character's
    /// Model: up to `Capacity` of them, as its children, and the one in
    /// hand (`Equipped`). The default hotbar shows them while
    /// `HotbarEnabled` is on.
    Inventory,
    /// Holds item records (feature expansion AE-01.2, `core::items`): a
    /// player's backpack, a chest. Up to `Slots` records and `MaxWeight`,
    /// of the category `Accepts`; scripts change them through ItemService.
    ItemContainer,
    /// One front for a character (Phase 46), in its Model:
    /// it finds (or makes) the Model's controller, Health, Inventory and
    /// Animator, and its properties read and write theirs. It stores none
    /// of its own but `BreakJointsOnDeath` and `RagdollOnDeath`. Fires
    /// `MoveToFinished`, `StateChanged` and `Died`.
    Humanoid,
    /// A character's look as data (Character Studio overhaul CO3): `Data`
    /// is a character description (the text of a `*.character.json`
    /// file: base model, parameter values, items, material values) and
    /// `Base` its base model's ID. `Humanoid:ApplyDescription` makes a
    /// character look like it; the one inside a Humanoid is what that
    /// character has applied, and is applied again wherever the world is
    /// loaded or replicated, so each device builds the meshes itself.
    HumanoidDescription,
    /// Something a character can do (Phase 76), under its Model or its
    /// Player: `Activate` (or its input map `ActivationKey`) spends `Cost`
    /// of an attribute and starts its `Cooldown`, unless the holder has one
    /// of its `BlockedByTags`. While active it gives the holder its
    /// `GrantsTags`. Fires `Activated`, `Ended` and `CooldownChanged`.
    Ability,
    /// A change to an attribute, or a Health or Humanoid property, of the
    /// Model it's in (Phase 76): at once, for `Duration` seconds, or every
    /// `Period` seconds. It adds or multiplies, stacks to `MaxStacks`, and
    /// gives its `GrantsTags` while active. Removing it undoes a lasting
    /// change.
    Effect,
    /// Keeps the Health of the Model it's in from losing any (Phase 47).
    /// A SpawnLocation puts one on each character it spawns, for its
    /// `Duration`.
    ForceField,
    /// Holds `Part0` and `Part1` together where they were when it was made
    /// or enabled. Welded unanchored parts move as one body: an assembly.
    WeldConstraint,
    /// Lets `Attachment1`'s part turn around `Attachment0`'s X axis (its
    /// `Axis`), within limits, and turns it with a motor or a servo.
    HingeConstraint,
    /// Holds the two attachments together and lets them turn freely, within
    /// a cone and a twist when limited.
    BallSocketConstraint,
    /// Lets the parts slide along `Attachment0`'s X axis only, within limits,
    /// and slides them with a motor or a servo.
    PrismaticConstraint,
    /// Lets the parts slide along, and turn around, `Attachment0`'s X axis,
    /// each with its own limits, motor or servo.
    CylindricalConstraint,
    /// Pulls or pushes the attachments toward `FreeLength` apart, kept between
    /// `MinLength` and `MaxLength`.
    SpringConstraint,
    /// Keeps the attachments at most `Length` apart, and reels the rope in or
    /// out with a winch.
    RopeConstraint,
    /// Keeps the attachments exactly `Length` apart; they turn freely.
    RodConstraint,
    /// A rope or cord that physics simulates along its length: it sags,
    /// swings, wraps over what it touches and blows in the wind, hanging
    /// between `Attachment0` and `Attachment1` (or from `Attachment0` alone)
    /// and pulling on unanchored parts at its ends.
    Rope,
    /// A sheet of cloth that physics simulates: a flag, banner, curtain,
    /// cape or sheet hung by its top edge from `Attachment0` to
    /// `Attachment1`. It drapes over what it touches and flaps in the wind.
    Cloth,
    /// Inside a worn clothing MeshPart: its loose parts (a skirt's hem, a
    /// coat's tails, a cape) swing, sway and settle as the character
    /// moves, while what fits close stays on the body.
    ClothSimulation,
    /// Couples two joints so one moves `Ratio` times as far as the other:
    /// two meshed gears, a belt, or a rack and pinion.
    GearConstraint,
    /// Pushes `Attachment0`'s part to move at `VectorVelocity`, with at most
    /// `MaxForce`.
    LinearVelocity,
    /// Turns `Attachment0`'s part to spin at `AngularVelocity`, with at most
    /// `MaxTorque`.
    AngularVelocity,
    /// Pushes `Attachment0`'s part with a constant `Force`.
    VectorForce,
    /// Turns `Attachment0`'s part with a constant `Torque`.
    Torque,
    /// Moves `Attachment0` toward `Attachment1`, or toward `Position`.
    AlignPosition,
    /// Turns `Attachment0` to face the way `Attachment1` does, or `CFrame`.
    AlignOrientation,
    IntValue,
    NumberValue,
    StringValue,
    BoolValue,
    Vector3Value,
    Color3Value,
    CFrameValue,
    ObjectValue,
    /// The project's data layers (roadmap R16): each `DataLayer` in it
    /// gathers the Instances tagged with its name.
    DataLayerService,
    /// A data layer (R16): the Instances tagged with its `Name`, shown
    /// together, hidden or locked in the editor and turned on and off in a
    /// game.
    DataLayer,
    /// Design options (engineering toolkit M6), inside DataLayerService:
    /// its Variants are the choices, one active at a time
    /// (`variants.rs`).
    VariantSet,
    /// One choice of a VariantSet: its VariantOverrides set properties, and
    /// it switches data layers on and off, while it's active.
    Variant,
    /// Inside a Variant: sets `Target`'s `Property` to its `Value`
    /// attribute while the Variant is active (its `Base` attribute keeps
    /// what it was).
    VariantOverride,
    /// A review pin at `Position` (about `Adornee`, when set), with a
    /// `Label`, `Text`, `Status`, `Color`, `Metadata` and who made it when
    /// (`annotations.rs`). Shown only while editing.
    Annotation,
    /// A measured line from `Start` to `End`, drawn `Offset` away, labelled
    /// with its length or its own `Text` (`annotations.rs`). Shown only
    /// while editing.
    Dimension,
    /// Inside a Terrain (or a Biome): a rule that places plants, props or
    /// models over the ground by itself, by height, slope, material layer
    /// and noise (procedural worlds PW1). What it places is made on every
    /// device from the rule and the terrain, never saved.
    ScatterRule,
    /// Inside a Terrain: an area of the ground (a forest, an alpine
    /// meadow, a beach) with its own ScatterRules and ground layer, where
    /// its height, slope and moisture conditions hold or its ground layer
    /// is painted (procedural worlds PW2).
    Biome,
    /// Inside a Spline: a road or path on the terrain (procedural worlds
    /// PW4). Scatter rules keep off its strip while it's there; Apply in
    /// the editor flattens and paints the ground under it, and Route lays
    /// its points over the terrain within `MaxGrade`.
    TerrainPath,
    /// Inside a Terrain: wild ground cover the GPU grows over the ground
    /// around the camera each frame (foliage plan G1): grass tufts with
    /// broadleaf weeds, flowers, seed heads and dead brush, in natural
    /// patches. Never saved per blade; nothing collides with it.
    GrassLayer,
    /// A building made from a footprint (procedural worlds PW6): its own
    /// `Size` box, or the corners of the Spline it's in. Floors of walls,
    /// windows and a door from built-in parts or your module models,
    /// varied by `Seed`, under a flat or gable roof. Its parts are made
    /// again whenever its settings change and never saved; Bake keeps them.
    BuildingGenerator,
    /// A street kit piece standing on its own (a utility pole, and the
    /// pieces that follow): its real-size model filling its `Size` box,
    /// and, with `LinesTo` another such pole, the lines strung from its
    /// points to that pole's, which follow either pole when it moves.
    /// Made again whenever it or its `LinesTo` changes and never saved;
    /// Bake keeps it.
    StreetFixture,
    /// What a road junction does differently from what its roads ask: a
    /// note kept inside one of the TerrainPaths that meet there, at the
    /// junction's middle (`Position`). Everything Automatic leaves the
    /// junction as its roads make it; each setting changes only that
    /// junction: its crosswalks, stop lines, signs or signals, corner
    /// size and the road that has the way. Made by clicking a junction in
    /// the Scene view and changing something; deleting it puts the
    /// junction back as its roads make it.
    Intersection,
    /// A floor plan (world building): walls drawn as lines between
    /// corners, seen from above, with doors, windows and rooms. It holds
    /// PlanWalls, PlanOpenings and PlanRooms, placed on its own flat
    /// ground at `Position`, turned round Y by `Orientation`.
    FloorPlan,
    /// Inside a FloorPlan: one straight wall from `Start` to `End` (on the
    /// plan, in units). Walls whose ends meet join cleanly, at any angle,
    /// and so do walls that end on or cross another. What it makes is
    /// made again whenever the plan changes and never saved.
    PlanWall,
    /// Inside a FloorPlan: a door, window or plain opening cut into its
    /// `Wall`, `Offset` units along it. Its frame and glass are made
    /// again whenever the plan changes and never saved.
    PlanOpening,
    /// Inside a FloorPlan: a room, the space the walls close round
    /// `Point`. It lays a floor there (and a ceiling, if asked), made
    /// again whenever the plan changes and never saved.
    PlanRoom,
    /// Inside a FloorPlan: stairs from `Start` up to the floor above,
    /// straight, turning (L or U) or spiral. They cut a stairwell in the
    /// floor of a FloorPlan inside this one (the level above). Made again
    /// whenever the plan changes and never saved.
    PlanStair,
    /// Inside a FloorPlan: a roof over the outside of its walls, whatever
    /// their shape: flat, shed, gable or hip, standing on the walls'
    /// tops. Made again whenever the plan changes and never saved.
    PlanRoof,
    /// Inside a FloorPlan: a railing from `Start` to `End` on the plan (a
    /// balcony's, a porch's, round a stairwell): posts, balusters and a
    /// handrail. Made again whenever the plan changes and never saved.
    PlanRailing,
    /// Inside a FloorPlan: a fence from `Start` to `End` on the plan,
    /// round its plot, standing on the ground under it: posts, rails and
    /// pickets, boards or rails in its `Style`, with a gate if it has one.
    /// Made again whenever the plan changes and never saved.
    PlanFence,
    /// Inside a FloorPlan: a ramp from `Start` up to `End`, never steeper
    /// than its `Slope`, with rest landings. Made again whenever the plan
    /// changes and never saved.
    PlanRamp,
    /// Inside a FloorPlan: a column standing at `Point` on the plan, from
    /// `Base` up to `Height` (0: the walls' height), square or round,
    /// with a base and a cap. Made again whenever the plan changes and
    /// never saved.
    PlanColumn,
    /// Inside a FloorPlan: a beam from `Start` to `End` on the plan, its
    /// top at `Top` (0: the walls' tops). Made again whenever the plan
    /// changes and never saved.
    PlanBeam,
    /// Inside a FloorPlan: a skylight in the slope of its gable or hip
    /// roof over `Point` on the plan, `Width` along the eave and `Length`
    /// up the slope. Made again whenever the plan changes and never saved.
    PlanSkylight,
    /// Inside a FloorPlan: a chimney at `Point` on the plan, standing
    /// against the outside of the nearest wall when the point is outside
    /// the building, or up through the roof when it's inside. Made again
    /// whenever the plan changes and never saved.
    PlanChimney,
    /// Inside a FloorPlan: a fixture on the outside of its `Wall`
    /// (an electric meter, a hose tap, a dryer vent, an air conditioner's
    /// outdoor unit, or a wall lantern or sconce with its light),
    /// `Offset` along it. Made again whenever the plan changes and never
    /// saved.
    PlanFixture,
    /// Inside a FloorPlan: a light on the ceiling over `Point` on the
    /// plan (a flush light, or a pendant hung on its cord), shining a
    /// real light. Made again whenever the plan changes and never saved.
    PlanCeilingLight,
    /// Inside a FloorPlan: a gutter placed by hand on the eave nearest
    /// `Point` on the plan, for a roof whose GutterLayout is ByHand. It
    /// makes nothing itself; the roof hangs the gutter.
    PlanGutter,
    /// Inside a FloorPlan: a downspout placed by hand under the gutter
    /// nearest `Point` on the plan, for a roof whose GutterLayout is
    /// ByHand. It makes nothing itself; the roof runs the pipe.
    PlanDownspout,
    /// Inside a FloorPlan: a porch along the outside of a wall from
    /// `Start` to `End`, `Depth` out: a deck at the floor on a skirt or
    /// piers, steps down to the ground, posts and a beam, and a shed roof
    /// under the main roof's eaves with its own gutter. Made again
    /// whenever the plan changes and never saved.
    PlanPorch,
    /// Inside a FloorPlan: a bay or bow window pushing out of its `Wall`
    /// `Offset` along it: short walls with a window in each, a floor or
    /// a seat inside, and a hip or flat roof of its own. Made again
    /// whenever the plan changes and never saved.
    PlanBay,
    /// Inside a FloorPlan: a balcony out from its `Wall` `Offset` along
    /// it, at the plan's floor: a cantilevered slab, a deck on brackets or
    /// a Juliet rail across the wall, railed in the railing kit's styles.
    /// Made again whenever the plan changes and never saved.
    PlanBalcony,
    /// Inside a FloorPlan: a 2D drawing (a DXF floor plan) laid faintly on
    /// the plan's ground to trace walls over, `File` in the project, placed
    /// by `Offset`, `Rotation` and `Scale` (units per drawing unit). Only
    /// the editor draws it; walls snap to its lines when `Snap` is on.
    PlanUnderlay,
    /// A 2D sketch (sketch modeling): closed shapes drawn on its own flat
    /// plane at `Position`, turned by `Orientation` (its plane is its
    /// local X and Z; up is its local Y). It holds SketchProfiles, and
    /// Extrudes that make solids from them.
    Sketch,
    /// Inside a Sketch: one closed shape, a rectangle, circle, polygon,
    /// slot or a path through its SketchPoints. A shape inside another
    /// is a hole in it.
    SketchProfile,
    /// Inside a SketchProfile whose Shape is Path: one corner or point the
    /// path passes, in order, with Bezier handles.
    SketchPoint,
    /// Inside a Sketch: a solid made by pushing the sketch's shapes up
    /// off its plane, `Distance` units, holes and all. Made again whenever
    /// the sketch changes and never saved. With `Operation` Cut it makes
    /// nothing itself and cuts its shape out of the solids it overlaps.
    Extrude,
    /// Inside a Sketch: a hole drilled down into the sketch's face at
    /// `Position` on it, `Diameter` across and `Depth` deep, plain,
    /// counterbored or countersunk. It cuts the Extrudes' solids it
    /// overlaps, and parts with the editor's Cut Parts.
    SketchHole,
    /// Inside a Sketch: a solid made by carrying the sketch's shapes
    /// along the Spline `Path` (a handrail, a moulding, a gutter), its
    /// corners mitred or rounded. Made again whenever the sketch or the
    /// spline changes and never saved.
    Sweep,
    /// Inside a Sketch: a solid made by turning the sketch's shapes
    /// `Angle` degrees round its X or Y axis (a column, a baluster, a
    /// vase). Made again whenever the sketch changes and never saved.
    Revolve,
    /// Inside a Sketch: a solid from the sketch's shape to the shape of
    /// the Sketch `To` (a square base rising into a round top). Made
    /// again whenever either sketch changes and never saved.
    Loft,
    /// A guide for drawing and placing (the editor's Guide tools): an
    /// endless line through `Point` along `Direction`, or a guide point
    /// at `Point` when `Direction` is zero. Shown only while editing, never
    /// in a game; drawing snaps to it.
    Guide,
    /// A road sign on its post (road furniture): a stop sign, a speed
    /// limit, a warning, a street name, a route shield and the rest, at
    /// their real (MUTCD) shapes, colours and wording, its own text where
    /// it has some. Its `Size` box holds it: the sign as wide as the box,
    /// its top at the box's top, its post down to the box's bottom. What
    /// it makes is made again whenever it changes and never saved.
    RoadSign,
    /// A traffic signal standing where it is: heads of red, yellow and
    /// green lamps on a mast arm over the road, on a pedestal or hung from
    /// a span wire, that light in turn on their own (or flash, go dark,
    /// or show what a script sets). Its `Position` is its pole's foot.
    /// What it makes is made again whenever it changes and never saved;
    /// its lamps change without making it again.
    TrafficSignal,
    /// A pedestrian signal standing where it is: a head with the raised
    /// hand, the walking person and a countdown, on its own post or
    /// clamped to a pole, with a push button. It shows WALK with the
    /// TrafficSignal it follows. Its `Position` is its post's foot.
    PedestrianSignal,
    /// A traffic signal controller cabinet standing where it is: an
    /// aluminium box on a concrete pad (or strapped to a pole) with its
    /// door, latch handle, police door and louvres. Its `Position` is the
    /// ground under its middle; its door looks along -Z.
    SignalCabinet,
    /// A road works device standing where it is: a cone, a channelizer, a
    /// tubular marker, a drum, a barricade, a hazard beacon or a rumble
    /// strip, at its real size with retroreflective bands, and warning
    /// lights that flash. Its `Position` is the ground under its middle;
    /// its front, toward traffic, looks along -Z.
    WorkZoneDevice,
    /// A train on a railway (a TerrainPath with a Track surface): a
    /// regional diesel unit of `Cars` cars standing on the track nearest
    /// its `Position`. In a game it sets off along the railway at `Speed`,
    /// stops at each station's platforms for `StopTime` seconds and turns
    /// back at each end of the line; every device shows it in the same
    /// place. Its cars are made again whenever it changes and never saved.
    Train,
    /// A station on a railway (a TerrainPath with a Track surface): its
    /// platforms, `PlatformLength` long on the `Platforms` sides of the
    /// tracks of the railway nearest its `Position` (or its `Railway`),
    /// their middle level with where it was put. A railway takes as many
    /// as fit along it, and a Train stops at each. Its parts are made
    /// again whenever it or its railway changes and never saved.
    Station,
    /// A double-ended car ferry of our own design, afloat: its waterline
    /// on the water under its `Position`, its length along its front
    /// (-Z). Its parts are made again whenever it or the water under it
    /// changes and never saved.
    Ferry,
    /// A ferry slip on a quay: a ramp hinged at its `Position` reaching
    /// out along its front (-Z), its tip level with a ferry's car deck on
    /// the water there, between towers, fenders and dolphins. Its parts
    /// are made again whenever it or the water changes and never saved.
    FerrySlip,
    /// An airliner of our own design (a twin jet with one aisle), parked
    /// on its wheels on the ground at its `Position`, its nose along its
    /// front (-Z), with boarding stairs at its front door while `Stairs`
    /// is on. It can't be flown yet. Its parts are made again whenever it
    /// changes and never saved.
    Airliner,
    /// A metro, train or bus line: its name, colour and badge, how often
    /// it runs, and its TransitStops (its children) in the order it calls
    /// at them. Its route is found along the railways or roads joining
    /// one stop to the next; in a game its trains or buses run it.
    TransitLine,
    /// One stop of a TransitLine (its parent): a station on a railway,
    /// or a curb beside a road (with its other side `Across` the road),
    /// with the name its signs show and its announcements read.
    TransitStop,
}

impl ClassName {
    /// Every class, in the order of `LIST`. It's built from `LIST` so that
    /// no count needs keeping up to date: every pull request that added a
    /// class used to change that one number, so any two of them conflicted.
    pub const ALL: [ClassName; ClassName::LIST.len()] = {
        let mut all = [ClassName::DataModel; ClassName::LIST.len()];
        let mut i = 0;
        while i < all.len() {
            all[i] = ClassName::LIST[i];
            i += 1;
        }
        all
    };

    /// Every class; `ALL` is this list as an array.
    const LIST: &[ClassName] = &[
        ClassName::DataModel,
        ClassName::Workspace,
        ClassName::Players,
        ClassName::Lighting,
        ClassName::ReplicatedStorage,
        ClassName::ServerScriptService,
        ClassName::ServerStorage,
        ClassName::StarterPlayer,
        ClassName::StarterPlayerScripts,
        ClassName::Part,
        ClassName::MeshPart,
        ClassName::UnionOperation,
        ClassName::NegateOperation,
        ClassName::GroupedParts,
        ClassName::Seat,
        ClassName::VehicleSeat,
        ClassName::DamageZone,
        ClassName::ReverbZone,
        ClassName::SpawnLocation,
        ClassName::Script,
        ClassName::LocalScript,
        ClassName::ModuleScript,
        ClassName::RemoteEvent,
        ClassName::RemoteFunction,
        ClassName::BindableEvent,
        ClassName::BindableFunction,
        ClassName::Player,
        ClassName::Model,
        ClassName::Folder,
        ClassName::SurfaceAppearance,
        ClassName::ScreenGui,
        ClassName::Frame,
        ClassName::TextLabel,
        ClassName::Counter,
        ClassName::TextButton,
        ClassName::ImageLabel,
        ClassName::TextBox,
        ClassName::PageLayout,
        ClassName::Table,
        ClassName::ScrollingFrame,
        ClassName::Slider,
        ClassName::Toggle,
        ClassName::Dropdown,
        ClassName::ProgressBar,
        ClassName::ItemGrid,
        ClassName::BillboardGui,
        ClassName::Sound,
        ClassName::SoundGroup,
        ClassName::ReverbSoundEffect,
        ClassName::EqualizerSoundEffect,
        ClassName::CompressorSoundEffect,
        ClassName::EchoSoundEffect,
        ClassName::DistortionSoundEffect,
        ClassName::PitchShiftSoundEffect,
        ClassName::LowPassSoundEffect,
        ClassName::HighPassSoundEffect,
        ClassName::PointLight,
        ClassName::SpotLight,
        ClassName::RectLight,
        ClassName::ReflectionProbe,
        ClassName::LightProbeVolume,
        ClassName::Atmosphere,
        ClassName::Clouds,
        ClassName::Weather,
        ClassName::Season,
        ClassName::Climate,
        ClassName::ClimateSeason,
        ClassName::Weathering,
        ClassName::OutlineEffect,
        ClassName::ColorCorrectionEffect,
        ClassName::DepthOfFieldEffect,
        ClassName::VignetteEffect,
        ClassName::FilmGrainEffect,
        ClassName::ChromaticAberrationEffect,
        ClassName::SharpenEffect,
        ClassName::SunRaysEffect,
        ClassName::LensFlareEffect,
        ClassName::MotionBlurEffect,
        ClassName::GraphicsVolume,
        ClassName::WeatherVolume,
        ClassName::WaterVolume,
        ClassName::ExposureEffect,
        ClassName::FogEffect,
        ClassName::BloomEffect,
        ClassName::ParticleEmitter,
        ClassName::Animator,
        ClassName::Animation,
        ClassName::AnimationTrack,
        ClassName::Sequence,
        ClassName::Spline,
        ClassName::SplinePoint,
        ClassName::SplineFollower,
        ClassName::SplineMesh,
        ClassName::SplineScatter,
        ClassName::Hedge,
        ClassName::Decal,
        ClassName::ProjectedDecal,
        ClassName::Terrain,
        ClassName::TerrainLayer,
        ClassName::SurfacePaint,
        ClassName::PaintLayer,
        ClassName::ThirdPersonController,
        ClassName::FirstPersonController,
        ClassName::NavigationAgent,
        ClassName::Checkpoint,
        ClassName::Camera,
        ClassName::Attachment,
        ClassName::VehicleWheel,
        ClassName::Ragdoll,
        ClassName::IKControl,
        ClassName::FaceControls,
        ClassName::Fracture,
        ClassName::Health,
        ClassName::ProximityPrompt,
        ClassName::PromptStyle,
        ClassName::ClickDetector,
        ClassName::Mechanism,
        ClassName::Pickup,
        ClassName::MovingPlatform,
        ClassName::TitleScreen,
        ClassName::GameResult,
        ClassName::Fighter,
        ClassName::Tool,
        ClassName::Inventory,
        ClassName::ItemContainer,
        ClassName::Humanoid,
        ClassName::HumanoidDescription,
        ClassName::Ability,
        ClassName::Effect,
        ClassName::ForceField,
        ClassName::Teams,
        ClassName::Team,
        ClassName::SoundService,
        ClassName::TextChatService,
        ClassName::WeldConstraint,
        ClassName::HingeConstraint,
        ClassName::BallSocketConstraint,
        ClassName::PrismaticConstraint,
        ClassName::CylindricalConstraint,
        ClassName::SpringConstraint,
        ClassName::RopeConstraint,
        ClassName::RodConstraint,
        ClassName::Rope,
        ClassName::Cloth,
        ClassName::ClothSimulation,
        ClassName::GearConstraint,
        ClassName::LinearVelocity,
        ClassName::AngularVelocity,
        ClassName::VectorForce,
        ClassName::Torque,
        ClassName::AlignPosition,
        ClassName::AlignOrientation,
        ClassName::IntValue,
        ClassName::NumberValue,
        ClassName::StringValue,
        ClassName::BoolValue,
        ClassName::Vector3Value,
        ClassName::Color3Value,
        ClassName::CFrameValue,
        ClassName::ObjectValue,
        ClassName::DataLayerService,
        ClassName::DataLayer,
        ClassName::VariantSet,
        ClassName::Variant,
        ClassName::VariantOverride,
        ClassName::Annotation,
        ClassName::Dimension,
        ClassName::ScatterRule,
        ClassName::Biome,
        ClassName::TerrainPath,
        ClassName::GrassLayer,
        ClassName::BuildingGenerator,
        ClassName::StreetFixture,
        ClassName::Intersection,
        ClassName::FloorPlan,
        ClassName::PlanWall,
        ClassName::PlanOpening,
        ClassName::PlanRoom,
        ClassName::PlanStair,
        ClassName::PlanRoof,
        ClassName::PlanRailing,
        ClassName::PlanFence,
        ClassName::PlanRamp,
        ClassName::PlanColumn,
        ClassName::PlanBeam,
        ClassName::PlanSkylight,
        ClassName::PlanChimney,
        ClassName::PlanFixture,
        ClassName::PlanCeilingLight,
        ClassName::PlanGutter,
        ClassName::PlanDownspout,
        ClassName::PlanPorch,
        ClassName::PlanBay,
        ClassName::PlanBalcony,
        ClassName::PlanUnderlay,
        ClassName::Sketch,
        ClassName::SketchProfile,
        ClassName::SketchPoint,
        ClassName::Extrude,
        ClassName::SketchHole,
        ClassName::Sweep,
        ClassName::Revolve,
        ClassName::Loft,
        ClassName::Guide,
        ClassName::RoadSign,
        ClassName::TrafficSignal,
        ClassName::PedestrianSignal,
        ClassName::SignalCabinet,
        ClassName::WorkZoneDevice,
        ClassName::Train,
        ClassName::Station,
        ClassName::Ferry,
        ClassName::FerrySlip,
        ClassName::Airliner,
        ClassName::TransitLine,
        ClassName::TransitStop,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ClassName::DataModel => "Game",
            ClassName::Workspace => "World",
            ClassName::Players => "Players",
            ClassName::Lighting => "Lighting",
            ClassName::ReplicatedStorage => "SharedStorage",
            ClassName::ServerScriptService => "ServerScripts",
            ClassName::ServerStorage => "ServerStorage",
            ClassName::StarterPlayer => "PlayerSetup",
            ClassName::StarterPlayerScripts => "PlayerScripts",
            ClassName::Teams => "Teams",
            ClassName::SoundService => "SoundService",
            ClassName::TextChatService => "ChatService",
            ClassName::Team => "Team",
            ClassName::Part => "Part",
            ClassName::Seat => "Seat",
            ClassName::VehicleSeat => "VehicleSeat",
            ClassName::DamageZone => "DamageZone",
            ClassName::ReverbZone => "ReverbZone",
            ClassName::SpawnLocation => "SpawnPoint",
            ClassName::MeshPart => "MeshPart",
            ClassName::UnionOperation => "UnionPart",
            ClassName::NegateOperation => "CutterPart",
            ClassName::GroupedParts => "GroupedParts",
            ClassName::Script => "Script",
            ClassName::LocalScript => "ClientScript",
            ClassName::ModuleScript => "ModuleScript",
            ClassName::RemoteEvent => "NetworkEvent",
            ClassName::RemoteFunction => "NetworkFunction",
            ClassName::BindableEvent => "ScriptEvent",
            ClassName::BindableFunction => "ScriptFunction",
            ClassName::Player => "Player",
            ClassName::Model => "Model",
            ClassName::Folder => "Folder",
            ClassName::SurfaceAppearance => "SurfaceAppearance",
            ClassName::ScreenGui => "Screen",
            ClassName::Frame => "Panel",
            ClassName::TextLabel => "Label",
            ClassName::Counter => "Counter",
            ClassName::TextButton => "Button",
            ClassName::ImageLabel => "Image",
            ClassName::TextBox => "TextInput",
            ClassName::PageLayout => "PageLayout",
            ClassName::Table => "Table",
            ClassName::ScrollingFrame => "ScrollPanel",
            ClassName::Slider => "Slider",
            ClassName::Toggle => "Toggle",
            ClassName::Dropdown => "Dropdown",
            ClassName::ProgressBar => "ProgressBar",
            ClassName::ItemGrid => "ItemGrid",
            ClassName::BillboardGui => "Billboard",
            ClassName::Sound => "Sound",
            ClassName::SoundGroup => "SoundGroup",
            ClassName::ReverbSoundEffect => "ReverbSoundEffect",
            ClassName::EqualizerSoundEffect => "EqualizerSoundEffect",
            ClassName::CompressorSoundEffect => "CompressorSoundEffect",
            ClassName::EchoSoundEffect => "EchoSoundEffect",
            ClassName::DistortionSoundEffect => "DistortionSoundEffect",
            ClassName::PitchShiftSoundEffect => "PitchShiftSoundEffect",
            ClassName::LowPassSoundEffect => "LowPassSoundEffect",
            ClassName::HighPassSoundEffect => "HighPassSoundEffect",
            ClassName::PointLight => "PointLight",
            ClassName::SpotLight => "SpotLight",
            ClassName::RectLight => "RectLight",
            ClassName::ReflectionProbe => "ReflectionProbe",
            ClassName::LightProbeVolume => "LightProbeVolume",
            ClassName::Atmosphere => "Atmosphere",
            ClassName::Clouds => "Clouds",
            ClassName::Weather => "Weather",
            ClassName::Season => "Season",
            ClassName::Climate => "Climate",
            ClassName::ClimateSeason => "ClimateSeason",
            ClassName::Weathering => "Weathering",
            ClassName::OutlineEffect => "OutlineEffect",
            ClassName::ColorCorrectionEffect => "ColorCorrectionEffect",
            ClassName::DepthOfFieldEffect => "DepthOfFieldEffect",
            ClassName::VignetteEffect => "VignetteEffect",
            ClassName::FilmGrainEffect => "FilmGrainEffect",
            ClassName::ChromaticAberrationEffect => "ChromaticAberrationEffect",
            ClassName::SharpenEffect => "SharpenEffect",
            ClassName::SunRaysEffect => "SunRaysEffect",
            ClassName::LensFlareEffect => "LensFlareEffect",
            ClassName::MotionBlurEffect => "MotionBlurEffect",
            ClassName::GraphicsVolume => "GraphicsVolume",
            ClassName::WeatherVolume => "WeatherVolume",
            ClassName::WaterVolume => "WaterVolume",
            ClassName::ExposureEffect => "ExposureEffect",
            ClassName::FogEffect => "FogEffect",
            ClassName::BloomEffect => "BloomEffect",
            ClassName::ParticleEmitter => "ParticleEmitter",
            ClassName::Animator => "Animator",
            ClassName::Animation => "Animation",
            ClassName::AnimationTrack => "AnimationTrack",
            ClassName::Sequence => "Sequence",
            ClassName::Spline => "Spline",
            ClassName::SplinePoint => "SplinePoint",
            ClassName::SplineFollower => "SplineFollower",
            ClassName::Decal => "Decal",
            ClassName::ProjectedDecal => "ProjectedDecal",
            ClassName::SplineMesh => "SplineMesh",
            ClassName::SplineScatter => "SplineScatter",
            ClassName::Hedge => "Hedge",
            ClassName::Terrain => "Terrain",
            ClassName::TerrainLayer => "TerrainLayer",
            ClassName::SurfacePaint => "SurfacePaint",
            ClassName::PaintLayer => "PaintLayer",
            ClassName::ThirdPersonController => "ThirdPersonController",
            ClassName::FirstPersonController => "FirstPersonController",
            ClassName::NavigationAgent => "NavigationAgent",
            ClassName::Checkpoint => "Checkpoint",
            ClassName::Camera => "Camera",
            ClassName::Attachment => "Attachment",
            ClassName::VehicleWheel => "VehicleWheel",
            ClassName::Ragdoll => "Ragdoll",
            ClassName::IKControl => "IKControl",
            ClassName::FaceControls => "FaceControls",
            ClassName::Fracture => "Fracture",
            ClassName::Health => "Health",
            ClassName::ProximityPrompt => "InteractPrompt",
            ClassName::PromptStyle => "PromptStyle",
            ClassName::ClickDetector => "Clickable",
            ClassName::Mechanism => "Mechanism",
            ClassName::Pickup => "Pickup",
            ClassName::MovingPlatform => "MovingPlatform",
            ClassName::TitleScreen => "TitleScreen",
            ClassName::GameResult => "GameResult",
            ClassName::Fighter => "Fighter",
            ClassName::Tool => "Tool",
            ClassName::Inventory => "Inventory",
            ClassName::ItemContainer => "ItemContainer",
            ClassName::Humanoid => "Avatar",
            ClassName::HumanoidDescription => "AvatarLook",
            ClassName::Ability => "Ability",
            ClassName::Effect => "Effect",
            ClassName::ForceField => "ForceField",
            ClassName::WeldConstraint => "WeldConstraint",
            ClassName::HingeConstraint => "HingeConstraint",
            ClassName::BallSocketConstraint => "BallSocketConstraint",
            ClassName::PrismaticConstraint => "PrismaticConstraint",
            ClassName::CylindricalConstraint => "CylindricalConstraint",
            ClassName::SpringConstraint => "SpringConstraint",
            ClassName::RopeConstraint => "RopeConstraint",
            ClassName::RodConstraint => "RodConstraint",
            ClassName::Rope => "Rope",
            ClassName::Cloth => "Cloth",
            ClassName::ClothSimulation => "ClothSimulation",
            ClassName::GearConstraint => "GearConstraint",
            ClassName::LinearVelocity => "LinearVelocity",
            ClassName::AngularVelocity => "AngularVelocity",
            ClassName::VectorForce => "VectorForce",
            ClassName::Torque => "Torque",
            ClassName::AlignPosition => "AlignPosition",
            ClassName::AlignOrientation => "AlignOrientation",
            ClassName::IntValue => "IntValue",
            ClassName::NumberValue => "NumberValue",
            ClassName::StringValue => "StringValue",
            ClassName::BoolValue => "BoolValue",
            ClassName::Vector3Value => "Vector3Value",
            ClassName::Color3Value => "ColorValue",
            ClassName::CFrameValue => "TransformValue",
            ClassName::ObjectValue => "ObjectValue",
            ClassName::DataLayerService => "DataLayerService",
            ClassName::DataLayer => "DataLayer",
            ClassName::VariantSet => "VariantSet",
            ClassName::Variant => "Variant",
            ClassName::VariantOverride => "VariantOverride",
            ClassName::Annotation => "Annotation",
            ClassName::Dimension => "Dimension",
            ClassName::ScatterRule => "ScatterRule",
            ClassName::Biome => "Biome",
            ClassName::TerrainPath => "TerrainPath",
            ClassName::GrassLayer => "GrassLayer",
            ClassName::BuildingGenerator => "BuildingGenerator",
            ClassName::StreetFixture => "StreetFixture",
            ClassName::Intersection => "Intersection",
            ClassName::FloorPlan => "FloorPlan",
            ClassName::PlanWall => "PlanWall",
            ClassName::PlanOpening => "PlanOpening",
            ClassName::PlanRoom => "PlanRoom",
            ClassName::PlanStair => "PlanStair",
            ClassName::PlanRoof => "PlanRoof",
            ClassName::PlanRailing => "PlanRailing",
            ClassName::PlanFence => "PlanFence",
            ClassName::PlanRamp => "PlanRamp",
            ClassName::PlanColumn => "PlanColumn",
            ClassName::PlanBeam => "PlanBeam",
            ClassName::PlanSkylight => "PlanSkylight",
            ClassName::PlanChimney => "PlanChimney",
            ClassName::PlanFixture => "PlanFixture",
            ClassName::PlanCeilingLight => "PlanCeilingLight",
            ClassName::PlanGutter => "PlanGutter",
            ClassName::PlanDownspout => "PlanDownspout",
            ClassName::PlanPorch => "PlanPorch",
            ClassName::PlanBay => "PlanBay",
            ClassName::PlanBalcony => "PlanBalcony",
            ClassName::PlanUnderlay => "PlanUnderlay",
            ClassName::Sketch => "Sketch",
            ClassName::SketchProfile => "SketchProfile",
            ClassName::SketchPoint => "SketchPoint",
            ClassName::Extrude => "Extrude",
            ClassName::SketchHole => "SketchHole",
            ClassName::Sweep => "Sweep",
            ClassName::Revolve => "Revolve",
            ClassName::Loft => "Loft",
            ClassName::Guide => "Guide",
            ClassName::RoadSign => "RoadSign",
            ClassName::TrafficSignal => "TrafficSignal",
            ClassName::PedestrianSignal => "PedestrianSignal",
            ClassName::SignalCabinet => "SignalCabinet",
            ClassName::Train => "Train",
            ClassName::Station => "Station",
            ClassName::Ferry => "Ferry",
            ClassName::FerrySlip => "FerrySlip",
            ClassName::Airliner => "Airliner",
            ClassName::TransitLine => "TransitLine",
            ClassName::TransitStop => "TransitStop",
            ClassName::WorkZoneDevice => "WorkZoneDevice",
        }
    }

    /// Looks up a class by the name used in world files and scripts.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|class| class.as_str() == name)
            // A name from before Axcenity's own names (`renames.rs`).
            .or_else(|| crate::renames::class(name))
    }

    /// The abstract classes this one belongs to, nearest first: a
    /// MeshPart is a BasePart, a LocalScript is a Script. Every
    /// class is also an `Instance`.
    pub fn superclasses(self) -> &'static [&'static str] {
        const PART: &[&str] = &["BasePart", "PVInstance"];
        const GUI: &[&str] = &["GuiObject", "GuiBase2d"];
        const LAYER: &[&str] = &["LayerCollector", "GuiBase2d"];
        match self {
            ClassName::Part | ClassName::MeshPart => PART,
            ClassName::UnionOperation | ClassName::NegateOperation => &[
                "PartOperation",
                "TriangleMeshPart",
                "BasePart",
                "PVInstance",
            ],
            ClassName::Seat
            | ClassName::DamageZone
            | ClassName::ReverbZone
            | ClassName::GraphicsVolume
            | ClassName::WeatherVolume
            | ClassName::WaterVolume
            | ClassName::SpawnLocation => &["Part", "BasePart", "PVInstance"],
            ClassName::VehicleSeat => &["Seat", "Part", "BasePart", "PVInstance"],
            ClassName::Model => &["PVInstance"],
            ClassName::Tool => &["Model", "PVInstance"],
            ClassName::Script | ClassName::ModuleScript => &["LuaSourceContainer"],
            ClassName::LocalScript => &["Script", "LuaSourceContainer"],
            ClassName::TextButton => &["GuiButton", "GuiObject", "GuiBase2d"],
            ClassName::ScreenGui | ClassName::BillboardGui => LAYER,
            ClassName::PointLight | ClassName::SpotLight | ClassName::RectLight => &["Light"],
            class if class.is_joint() || class.is_mover() => &["Constraint"],
            ClassName::GearConstraint => &["Constraint"],
            class if class.is_sound_effect() => &["SoundEffect"],
            class if class.is_value_object() => &["ValueBase"],
            class if class.is_screen_element() => GUI,
            _ => &[],
        }
    }

    /// Whether this class is `name` or inherits from it (`IsA` in scripts).
    pub fn is_a(self, name: &str) -> bool {
        // An old class name (`renames::CLASSES`) means the class it names now.
        if let Some(class) = crate::renames::class(name) {
            return self.is_a(class.as_str());
        }
        name == "Instance" || self.as_str() == name || self.superclasses().contains(&name)
    }

    /// Whether `name` is this class's name, now or before it was renamed
    /// (`renames::CLASSES`), as `FindFirstChildOfClass` takes it.
    pub fn is_named(self, name: &str) -> bool {
        self.as_str() == name || crate::renames::class(name) == Some(self)
    }

    /// A Part, MeshPart, UnionOperation, NegateOperation, Seat, VehicleSeat,
    /// DamageZone or SpawnLocation: a solid in the world (`BasePart`).
    pub fn is_base_part(self) -> bool {
        self.has_model() || self.is_part()
    }

    /// A PointLight, SpotLight or RectLight.
    pub fn is_light(self) -> bool {
        matches!(
            self,
            ClassName::PointLight | ClassName::SpotLight | ClassName::RectLight
        )
    }

    /// A light or a ParticleEmitter: inside a part it works from the part,
    /// and elsewhere from its own `Position` and `Orientation`
    /// ([`free_standing_properties`]). A Camera too, but it always works
    /// from its own, even inside a part: it's placed, moved and turned the
    /// same way in the editor.
    pub fn can_stand_free(self) -> bool {
        self.is_light()
            || matches!(
                self,
                ClassName::ParticleEmitter | ClassName::Camera | ClassName::Annotation
            )
    }

    /// A MeshPart or UnionOperation: drawn and collided as the model its
    /// `MeshId` names, stretched to its `Size`, instead of by a `Shape`.
    pub fn has_model(self) -> bool {
        matches!(self, ClassName::MeshPart | ClassName::UnionOperation)
    }

    /// A Part or one of the classes that are Parts: NegateOperation, Seat,
    /// VehicleSeat, DamageZone, ReverbZone, GraphicsVolume, WeatherVolume,
    /// WaterVolume and SpawnLocation. They have a
    /// `Shape`, a `Material` and the rest.
    pub fn is_part(self) -> bool {
        matches!(
            self,
            ClassName::Part
                | ClassName::NegateOperation
                | ClassName::Seat
                | ClassName::VehicleSeat
                | ClassName::DamageZone
                | ClassName::ReverbZone
                | ClassName::GraphicsVolume
                | ClassName::WeatherVolume
                | ClassName::WaterVolume
                | ClassName::SpawnLocation
        )
    }

    /// Whether this is a lens effect (graphics Phase 34), which works
    /// inside Lighting.
    pub fn is_lens_effect(self) -> bool {
        matches!(
            self,
            ClassName::DepthOfFieldEffect
                | ClassName::VignetteEffect
                | ClassName::FilmGrainEffect
                | ClassName::ChromaticAberrationEffect
                | ClassName::SharpenEffect
                | ClassName::SunRaysEffect
                | ClassName::LensFlareEffect
                | ClassName::MotionBlurEffect
        )
    }

    /// A sound effect (Phase 52), applied to the Sound or SoundGroup it's
    /// inside, in `Priority` order.
    pub fn is_sound_effect(self) -> bool {
        matches!(
            self,
            ClassName::ReverbSoundEffect
                | ClassName::EqualizerSoundEffect
                | ClassName::CompressorSoundEffect
                | ClassName::EchoSoundEffect
                | ClassName::DistortionSoundEffect
                | ClassName::PitchShiftSoundEffect
                | ClassName::LowPassSoundEffect
                | ClassName::HighPassSoundEffect
        )
    }

    /// A Seat or a VehicleSeat: a character that touches it sits on it.
    pub fn is_seat(self) -> bool {
        matches!(self, ClassName::Seat | ClassName::VehicleSeat)
    }

    /// A third- or first-person character controller.
    pub fn is_character_controller(self) -> bool {
        matches!(
            self,
            ClassName::ThirdPersonController | ClassName::FirstPersonController
        )
    }

    /// A constraint between two Attachments that physics turns into a joint
    /// (Phase 36): a hinge, ball socket, prismatic, cylindrical, spring,
    /// rope or rod.
    pub fn is_joint(self) -> bool {
        matches!(
            self,
            ClassName::HingeConstraint
                | ClassName::BallSocketConstraint
                | ClassName::PrismaticConstraint
                | ClassName::CylindricalConstraint
                | ClassName::SpringConstraint
                | ClassName::RopeConstraint
                | ClassName::RodConstraint
        )
    }

    /// A constraint that pushes or turns `Attachment0`'s part (Phase 37):
    /// a linear or angular velocity, a force, a torque, or an align.
    pub fn is_mover(self) -> bool {
        matches!(
            self,
            ClassName::LinearVelocity
                | ClassName::AngularVelocity
                | ClassName::VectorForce
                | ClassName::Torque
                | ClassName::AlignPosition
                | ClassName::AlignOrientation
        )
    }

    /// Services exist exactly once and are created with the [`World`](crate::World),
    /// so they can't be created again. StarterPlayerScripts counts as one:
    /// it's always inside StarterPlayer.
    pub fn is_service(self) -> bool {
        matches!(
            self,
            ClassName::DataModel
                | ClassName::Workspace
                | ClassName::Players
                | ClassName::Lighting
                | ClassName::ReplicatedStorage
                | ClassName::ServerScriptService
                | ClassName::ServerStorage
                | ClassName::StarterPlayer
                | ClassName::StarterPlayerScripts
                | ClassName::Teams
                | ClassName::SoundService
                | ClassName::TextChatService
                | ClassName::DataLayerService
        )
    }

    /// Slider, Toggle, Dropdown or ProgressBar: a ready-made widget whose
    /// parts are drawn (not child Instances) and whose `Value` fires
    /// `ValueChanged`.
    pub fn is_value_widget(self) -> bool {
        matches!(
            self,
            ClassName::Slider | ClassName::Toggle | ClassName::Dropdown | ClassName::ProgressBar
        )
    }

    /// IntValue, NumberValue, StringValue, BoolValue, Vector3Value,
    /// Color3Value, CFrameValue or ObjectValue: one `Value`, whose
    /// `Changed` fires with the new value (not the property's name).
    pub fn is_value_object(self) -> bool {
        matches!(
            self,
            ClassName::IntValue
                | ClassName::NumberValue
                | ClassName::StringValue
                | ClassName::BoolValue
                | ClassName::Vector3Value
                | ClassName::Color3Value
                | ClassName::CFrameValue
                | ClassName::ObjectValue
        )
    }

    /// Script, LocalScript or ModuleScript: Lua code kept in a file of its own.
    pub fn is_script(self) -> bool {
        matches!(
            self,
            ClassName::Script | ClassName::LocalScript | ClassName::ModuleScript
        )
    }

    /// A game UI class: ScreenGui, BillboardGui or a screen element. Game
    /// UI settings (reduced motion) apply to these.
    pub fn is_gui(self) -> bool {
        matches!(self, ClassName::ScreenGui | ClassName::BillboardGui) || self.is_screen_element()
    }

    /// A screen element that keyboard and controller navigation can move
    /// through: every GUI element but ScreenGui and BillboardGui.
    pub fn is_screen_element(self) -> bool {
        matches!(
            self,
            ClassName::Frame
                | ClassName::TextLabel
                | ClassName::Counter
                | ClassName::TextButton
                | ClassName::ImageLabel
                | ClassName::TextBox
                | ClassName::PageLayout
                | ClassName::Table
                | ClassName::ScrollingFrame
                | ClassName::ItemGrid
        ) || self.is_value_widget()
    }

    /// Whether navigation focuses this class unless its `Selectable` is
    /// turned off: buttons, text boxes and the widgets that can be changed.
    pub fn selectable_by_default(self) -> bool {
        matches!(
            self,
            ClassName::TextButton
                | ClassName::TextBox
                | ClassName::Slider
                | ClassName::Toggle
                | ClassName::Dropdown
        )
    }

    /// Every property this class has, with its default value. A new Instance
    /// starts with all of these, which also fixes each property's type.
    pub fn default_properties(self) -> Vec<(&'static str, Value)> {
        let mut properties = self.own_properties();
        if self.is_screen_element() {
            properties.extend([
                // Whether keyboard and controller navigation can focus it.
                ("Selectable", Value::Bool(self.selectable_by_default())),
                // The `Id` of the element focus moves to on that arrow, or
                // empty for the nearest selectable element that way.
                ("NextSelectionUp", Value::String(String::new())),
                ("NextSelectionDown", Value::String(String::new())),
                ("NextSelectionLeft", Value::String(String::new())),
                ("NextSelectionRight", Value::String(String::new())),
                // What navigation and scripts call it; empty is its `Name`.
                ("AccessibleName", Value::String(String::new())),
            ]);
        }
        if self.can_lock() {
            // On, the editor's viewport can't select or change it, and it
            // and what's inside it are left alone by the building tools.
            // It's still in the Explorer, which is how it's unlocked.
            properties.push(("Locked", Value::Bool(false)));
        }
        properties
    }

    /// Whether the editor can lock it: anything with a place in the world,
    /// and the Models and Folders that hold such things.
    pub fn can_lock(self) -> bool {
        self.is_base_part()
            || self.can_stand_free()
            || matches!(self, ClassName::Model | ClassName::Folder)
    }

    fn own_properties(self) -> Vec<(&'static str, Value)> {
        match self {
            ClassName::DataModel
            | ClassName::ReplicatedStorage
            | ClassName::ServerScriptService
            | ClassName::ServerStorage
            | ClassName::StarterPlayerScripts
            | ClassName::Teams
            | ClassName::DataLayerService
            | ClassName::ForceField
            | ClassName::BindableEvent
            | ClassName::BindableFunction
            | ClassName::Folder
            | ClassName::AnimationTrack => Vec::new(),
            // Seconds a server's `InvokeClient` waits for the player before
            // it raises an error; 0 waits for ever (EA07-5).
            ClassName::RemoteFunction => vec![("InvokeTimeout", Value::Number(30.0))],
            // On, its firings between devices go as single datagrams that
            // may be lost or come out of order, and never wait behind
            // reliable messages (RP-06, `docs/architecture/networking.md`).
            ClassName::RemoteEvent => vec![("Unreliable", Value::Bool(false))],
            // The project file holding its code, such as
            // "objects/Door/Open.server.lua", for a script inside an object
            // (G2, `docs/project/world.md`). Empty for the scripts made from
            // `scripts/`, which world files never hold.
            // `Enabled` false stops a Script or LocalScript, and true starts
            // it again from the top (EA06-16). A ModuleScript runs when
            // it's required, so it has none.
            ClassName::Script | ClassName::LocalScript => vec![
                ("SourceFile", Value::String(String::new())),
                ("Enabled", Value::Bool(true)),
            ],
            ClassName::ModuleScript => vec![("SourceFile", Value::String(String::new()))],
            // How it streams (Phase 80): Default, Atomic or Persistent.
            ClassName::Model => vec![
                (
                    "ModelStreamingMode",
                    crate::streaming::streaming_mode("Default"),
                ),
                // Offset and angle of the Model's pivot relative to its
                // bounding-box middle (edited with the Pivot tool).
                ("PivotOffset", Value::CFrame(CFrame::IDENTITY)),
            ],
            // An IntValue's number is always whole (`World::set_property`
            // rounds it).
            ClassName::TextChatService => vec![
                // Off, the default chat window isn't drawn and `/` doesn't
                // open it; scripts can still send and hear messages.
                ("ChatEnabled", Value::Bool(true)),
            ],
            ClassName::Players => vec![
                // On, each player gets a character when they join and
                // again `RespawnTime` seconds after it dies.
                ("CharacterAutoLoads", Value::Bool(true)),
                ("RespawnTime", Value::Number(5.0)),
                // A character whose every part is below this world height
                // (or below the lowest Terrain's bottom less 100, if that's
                // lower) has fallen out of the world: it dies, and respawns.
                ("FallOutHeight", Value::Number(-500.0)),
                // Off, the default leaderboard (each Player's `scoreboard`)
                // isn't drawn, for a game's own.
                ("LeaderboardEnabled", Value::Bool(true)),
                // How many players a hosted game takes, the host's own
                // player among them (Phase 63).
                ("MaxPlayers", Value::Number(8.0)),
                // Who moves each player's character (multiplayer readiness
                // MP6a): "Client", their device, which the server checks;
                // or "Server", the server from their device's input, which
                // the device predicts.
                ("CharacterAuthority", Value::String("Client".to_owned())),
            ],
            ClassName::StarterPlayer => vec![
                // The prefab each player's character is a copy of, such as
                // "assets/prefabs/Hero.prefab.json"; empty for the
                // character Insert > Character makes.
                ("StarterCharacter", Value::String(String::new())),
                // On, each player's character plants its feet on what's
                // under them, turning on its controller's FootPlacement.
                ("CharacterFootPlacement", Value::Bool(false)),
                // On, each player's character reacts to its surroundings:
                // feet planted, the body leaning, the head looking around,
                // hands on walls and rails, and a face that answers the
                // body. New projects start with it on.
                ("CharacterReactions", Value::Bool(false)),
                // On, each player's character fights hand to hand: it gets
                // a Fighter (falling when knocked out) if it has none.
                ("CharacterFighting", Value::Bool(false)),
            ],
            ClassName::Player => vec![
                // The character Model it plays as, or none.
                ("Character", Value::Instance(None)),
                // The Team it's on; on none while `Neutral`.
                ("Team", Value::Instance(None)),
                ("Neutral", Value::Bool(true)),
                // Who plays, the same each time on one install of the
                // engine (Phase 64); 0 until they're in a game.
                ("UserId", Value::Number(0.0)),
                // The name they joined with; `Name` is that, made unique.
                ("DisplayName", Value::String(String::new())),
            ],
            ClassName::DataLayer => vec![
                // How the editor marks its members.
                ("Color", Value::Color3(Color3::new(0.35, 0.6, 1.0))),
                // Off, a game starts with the layer set aside (R16.4).
                ("ActiveOnStart", Value::Bool(true)),
                // Read-only for scripts: whether the layer is on in a
                // running game (`DataLayerService:SetLayerActive`).
                ("Active", Value::Bool(true)),
            ],
            ClassName::VariantSet => vec![
                // Read-only for scripts: the Name of the Variant now
                // applied, "" for none (`VariantSet:Activate`).
                ("ActiveVariant", Value::String(String::new())),
            ],
            ClassName::Variant => vec![
                // Data layers it switches on and off while active, their
                // names split by commas.
                ("ShowLayers", Value::String(String::new())),
                ("HideLayers", Value::String(String::new())),
            ],
            ClassName::VariantOverride => vec![
                ("Target", Value::Instance(None)),
                ("Property", Value::String(String::new())),
            ],
            ClassName::Annotation => vec![
                // Where the pin is, in the world (as a Camera's, wherever
                // it sits in the tree), and a turn the Move handles need.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // What it's about, if anything.
                ("Adornee", Value::Instance(None)),
                // A short title drawn by the pin, and the note itself.
                ("Label", Value::String(String::new())),
                ("Text", Value::String(String::new())),
                (
                    "Status",
                    Value::EnumItem(EnumItem {
                        enum_name: "AnnotationStatus".into(),
                        item: "Open".into(),
                    }),
                ),
                ("Color", Value::Color3(Color3::new(1.0, 0.75, 0.2))),
                // Free JSON text for tools and scripts.
                ("Metadata", Value::String(String::new())),
                // Who made it and when (`YYYY-MM-DDTHH:MM:SSZ`).
                ("Author", Value::String(String::new())),
                ("Created", Value::String(String::new())),
            ],
            ClassName::Dimension => vec![
                ("Start", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("End", Value::Vector3(Vector3::new(1.0, 0.0, 0.0))),
                // How far the line is drawn from the points it measures.
                ("Offset", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Drawn in place of the length when set.
                ("Text", Value::String(String::new())),
                ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
            ],
            ClassName::Team => vec![
                ("TeamColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                // On, players joining are put on it (on the one with the
                // fewest players, when several are).
                ("AutoAssignable", Value::Bool(true)),
                // The faction its players' characters are in, when theirs
                // has no `Faction` attribute (feature expansion AE-01.1).
                // Empty: none.
                ("Faction", Value::String(String::new())),
            ],
            ClassName::IntValue | ClassName::NumberValue => vec![("Value", Value::Number(0.0))],
            ClassName::StringValue => vec![("Value", Value::String(String::new()))],
            ClassName::BoolValue => vec![("Value", Value::Bool(false))],
            ClassName::Vector3Value => vec![("Value", Value::Vector3(Vector3::default()))],
            ClassName::Color3Value => vec![("Value", Value::Color3(Color3::default()))],
            ClassName::CFrameValue => vec![("Value", Value::CFrame(CFrame::IDENTITY))],
            ClassName::ObjectValue => vec![("Value", Value::Instance(None))],
            ClassName::SoundService => vec![
                // On, solid anchored parts between a spatial Sound and the
                // listener muffle it: quieter and duller with each wall
                // (roadmap G8).
                ("Occlusion", Value::Bool(true)),
                // On, the room round the listener is heard: rays out from
                // it find how closed in, how big and how hard it is, and
                // spatial Sounds take that reverb wherever no ReverbZone
                // says otherwise (`sim::acoustics`).
                ("AutoReverb", Value::Bool(true)),
                // On, characters' feet make footstep sounds by the ground
                // they land on and the weather there (`sim::footsteps`).
                ("Footsteps", Value::Bool(true)),
                // How loud footsteps are: 1 is the recordings' own level.
                ("FootstepVolume", Value::Number(1.0)),
                // On, the weather is heard with no Sounds placed: rain as hard as
                // it falls, a hush of snow, the wind by Workspace.GlobalWind and
                // thunder after each flash (`sim::weather_sounds`).
                ("WeatherSounds", Value::Bool(true)),
                // How loud all of it is, and each layer, as multipliers like
                // Sound.Volume (1 by default).
                ("WeatherVolume", Value::Number(1.0)),
                ("RainVolume", Value::Number(1.0)),
                ("SnowVolume", Value::Number(1.0)),
                ("WindVolume", Value::Number(1.0)),
                ("ThunderVolume", Value::Number(1.0)),
            ],
            ClassName::Workspace => vec![
                // The wind everywhere, in units a second. It pushes particles
                // from emitters with WindAffectsDrag, and parts with
                // WindAffected.
                ("GlobalWind", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Downward pull on unanchored parts and the characters, in
                // units a second squared (physics' `GRAVITY`).
                ("Gravity", Value::Number(196.2)),
                // The most decals `SpawnDecal` keeps at once: past it, the
                // oldest goes first.
                ("MaxSpawnedDecals", Value::Number(200.0)),
                // On, moving parts are drawn between physics steps
                // (roadmap G3, `physics::blend`); only drawing changes.
                ("PhysicsInterpolation", Value::Bool(true)),
                // World streaming (Phase 80). On, each device only has
                // what's near it: the rest stays off it and off the GPU.
                ("StreamingEnabled", Value::Bool(false)),
                // Everything this near is always loaded.
                (
                    "StreamingMinRadius",
                    Value::Number(crate::streaming::DEFAULT_MIN_RADIUS),
                ),
                // As far as things load, as the network and the machine
                // allow; further than this they're unloaded again.
                (
                    "StreamingTargetRadius",
                    Value::Number(crate::streaming::DEFAULT_TARGET_RADIUS),
                ),
            ],
            ClassName::Lighting => vec![
                ("ShadowsEnabled", Value::Bool(true)),
                ("ShadowDistance", Value::Number(150.0)),
                // 0 is crisp; higher blurs edges more the further they are
                // from what casts them.
                ("ShadowSoftness", Value::Number(0.2)),
                // How strongly screen-space ambient occlusion darkens the
                // ambient and sky light in corners, from 0 to 2.
                ("AmbientOcclusionIntensity", Value::Number(1.0)),
                // The procedural sky, which also lights and is reflected by parts.
                ("SkyTopColor", Value::Color3(Color3::new(0.25, 0.5, 0.9))),
                (
                    "SkyHorizonColor",
                    Value::Color3(Color3::new(0.63, 0.8, 0.95)),
                ),
                ("GroundColor", Value::Color3(Color3::new(0.35, 0.33, 0.3))),
                // The light bounced up off the ground comes from the ground
                // round the camera (what's drawn there), not GroundColor.
                // Off for worlds made before it; new projects turn it on.
                ("GroundFromWorld", Value::Bool(false)),
                // Daylight through a room's openings and its lamps' light
                // bounce round it (where ray traced GI doesn't light it).
                ("RoomBounce", Value::Bool(true)),
                ("EnvironmentIntensity", Value::Number(0.6)),
                // Under a roof, the sky's light (and the flat ambient light)
                // is dimmed, so rooms aren't lit as if they stood in the open.
                ("SkyOcclusion", Value::Bool(true)),
                // A project path to an HDR picture of the whole sky, drawn
                // and reflected in place of the colors above. Empty for none.
                ("SkyImage", Value::String(String::new())),
                // Distance fog: none nearer than FogStart units, all FogColor
                // from FogEnd on. The default end is further than anything is
                // seen, so there's none. An Atmosphere's fog replaces it.
                (
                    "FogColor",
                    Value::Color3(Color3::new(192.0 / 255.0, 192.0 / 255.0, 192.0 / 255.0)),
                ),
                ("FogStart", Value::Number(0.0)),
                ("FogEnd", Value::Number(100_000.0)),
                // Tone mapping and bloom.
                ("PostProcessingEnabled", Value::Bool(true)),
                ("Exposure", Value::Number(1.0)),
                // Automatic exposure: off for worlds saved without it (they
                // keep the picture they had); the editor's templates turn
                // it on. Exposure is unused while it's on.
                ("AutoExposure", Value::Bool(false)),
                // Stops added to what automatic exposure picks.
                ("ExposureCompensation", Value::Number(0.0)),
                // How far, in stops, it may darken a bright scene and
                // brighten a dark one.
                ("MinExposure", Value::Number(-2.0)),
                ("MaxExposure", Value::Number(2.0)),
                // How quickly it follows a change of light (1: mostly in a
                // second).
                ("ExposureAdaptationSpeed", Value::Number(1.5)),
                // How quickly it brightens when the light falls, as the
                // speed above (0: at that speed). Eyes brighten slowly.
                ("ExposureBrightenSpeed", Value::Number(0.0)),
                // The share of a dark scene's darkness it keeps, 0 to 1
                // (0: every scene brought to the same brightness).
                ("ExposureDarkKeep", Value::Number(0.0)),
                // How much of the gap between the picture's bright and dark
                // areas it evens out, 0 to 1 (0: none).
                ("LocalExposure", Value::Number(0.0)),
                // With AutoExposure on: takes out some of the light's
                // colour, metered from the picture's near-grey parts, as
                // eyes and cameras adapt (off for worlds made before it).
                ("AutoWhiteBalance", Value::Bool(false)),
                // How much of it, 0 to 1.
                ("WhiteBalanceStrength", Value::Number(0.5)),
                // Classic for worlds saved without it; the editor's templates
                // set Neutral.
                ("ToneMapping", Value::ToneMapping(ToneMapping::Classic)),
                ("BloomEnabled", Value::Bool(true)),
                ("BloomIntensity", Value::Number(0.35)),
                ("BloomThreshold", Value::Number(1.0)),
                // The time of day in hours, from 0 to 24 (it wraps), and how
                // far north of the equator the world is in degrees. They set
                // where the sun and moon are. The defaults put the sun where
                // it was before the time of day could be set.
                ("ClockTime", Value::Number(DEFAULT_CLOCK_TIME)),
                ("GeographicLatitude", Value::Number(DEFAULT_LATITUDE)),
                // How the sun is placed (`Enum.SunMode`): Simple, an
                // equinox day from the two above, as worlds saved before
                // had; or Geographic, the real sun for the Date, the place
                // (latitude, GeographicLongitude) and the clock's TimeZone,
                // with the world's north NorthOffset degrees from -Z.
                ("SunMode", enum_item("SunMode", "Simple")),
                // How bright the night is (`Enum.Moonlight`): Bright, the
                // strong full moon worlds saved before had (a twentieth of
                // the sun, so a moonlit night is a dim day to automatic
                // exposure); Natural, a full moon about nine stops under
                // the sun, so night reads as night and lamps win, as new
                // projects have; or Moonless, starlight only (near black: a player
                // needs lamps or a flashlight).
                ("Moonlight", enum_item("Moonlight", "Bright")),
                // Degrees east of Greenwich (west is negative).
                ("GeographicLongitude", Value::Number(0.0)),
                // The day, as "YYYY-MM-DD".
                ("Date", Value::String(crate::sun::DEFAULT_DATE.to_owned())),
                // Hours ClockTime is ahead of UTC (New York in winter: -5).
                ("TimeZone", Value::Number(0.0)),
                // Degrees north is turned from -Z, clockwise seen from above.
                ("NorthOffset", Value::Number(0.0)),
                // How far north of the equator the Simple sun stands, in
                // degrees: 0 (the equinox day) by default, about +23.4 in
                // June. A Climate with SeasonalDaylight sets it.
                ("SunDeclination", Value::Number(0.0)),
                // How lights are set (`photometry.rs`): lamps by Brightness
                // (Artistic), or by Lumens with the sun SunIlluminance lux
                // (Physical).
                ("LightUnits", enum_item("LightUnits", "Artistic")),
                // The sun overhead, in lux, when LightUnits is Physical.
                (
                    "SunIlluminance",
                    Value::Number(crate::photometry::DEFAULT_SUN_LUX),
                ),
            ],
            ClassName::PointLight => [
                vec![
                    ("Enabled", Value::Bool(true)),
                    ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                    ("Brightness", Value::Number(1.0)),
                    // Its light in lumens, used when Lighting's LightUnits
                    // is Physical (in place of Brightness).
                    ("Lumens", Value::Number(crate::photometry::DEFAULT_LUMENS)),
                    // Its color temperature in kelvin, tinting Color: 6500
                    // is exactly white (so worlds saved without it look the
                    // same), lower is warmer (a candle is about 1900, a
                    // household bulb 2700), higher cooler (`photometry::
                    // temperature_tint`).
                    (
                        "Temperature",
                        Value::Number(crate::photometry::NEUTRAL_KELVIN),
                    ),
                    // Inside a part: true, it shines from just above the
                    // part (a RectLight from the face it looks out of), as
                    // lights always have; false, from its own Position and
                    // Orientation, an offset on the part (as an
                    // Attachment's), so it keeps its place there and moves
                    // with it. Unused anywhere else.
                    ("SitsOnPart", Value::Bool(true)),
                    // How far the light reaches, in units.
                    ("Range", Value::Number(16.0)),
                    // Whether parts around it cast shadows. Off, so worlds
                    // saved without it look as they did.
                    ("Shadows", Value::Bool(false)),
                    // Units from the light before anything casts its
                    // shadows, every way (and past its own part, if it's in
                    // one): the size of a fixture it sits inside, such as a
                    // lantern's frame, so that doesn't shadow its own light.
                    ("ShadowStart", Value::Number(0.0)),
                    // The bulb's radius in units: 0 shines from one point;
                    // bigger spreads its highlights and softens its shadows.
                    ("SourceRadius", Value::Number(0.0)),
                ],
                free_standing_properties(),
            ]
            .concat(),
            ClassName::SpotLight => [
                vec![
                    ("Enabled", Value::Bool(true)),
                    ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                    ("Brightness", Value::Number(1.0)),
                    // Its light in lumens, used when Lighting's LightUnits
                    // is Physical (in place of Brightness).
                    ("Lumens", Value::Number(crate::photometry::DEFAULT_LUMENS)),
                    // Its color temperature in kelvin, tinting Color: 6500
                    // is exactly white (so worlds saved without it look the
                    // same), lower is warmer (a candle is about 1900, a
                    // household bulb 2700), higher cooler (`photometry::
                    // temperature_tint`).
                    (
                        "Temperature",
                        Value::Number(crate::photometry::NEUTRAL_KELVIN),
                    ),
                    // Inside a part: true, it shines from just above the
                    // part (a RectLight from the face it looks out of), as
                    // lights always have; false, from its own Position and
                    // Orientation, an offset on the part (as an
                    // Attachment's), so it keeps its place there and moves
                    // with it. Unused anywhere else.
                    ("SitsOnPart", Value::Bool(true)),
                    ("Range", Value::Number(32.0)),
                    // The width of the cone in degrees.
                    ("Angle", Value::Number(60.0)),
                    // How much of the cone, from its edge in, fades out: 0
                    // a hard edge, 1 fading from the middle. 0.2 (the outer
                    // fifth) is how every beam faded before it could be set.
                    // The editor's inner cone is where the fade starts.
                    ("ConeSoftness", Value::Number(0.2)),
                    // Where the cone points, relative to the parent part
                    // (or to its own Orientation when it isn't in one).
                    ("Direction", Value::Vector3(Vector3::new(0.0, -1.0, 0.0))),
                    // Whether parts in the beam cast shadows. Off, so worlds
                    // saved without it look as they did.
                    ("Shadows", Value::Bool(false)),
                    // Units from the light before anything casts its
                    // shadows, every way (and past its own part, if it's in
                    // one): the size of a fixture it sits inside, such as a
                    // lantern's frame, so that doesn't shadow its own light.
                    ("ShadowStart", Value::Number(0.0)),
                    // The bulb's radius in units: 0 shines from one point;
                    // bigger spreads its highlights and softens its shadows.
                    ("SourceRadius", Value::Number(0.0)),
                ],
                free_standing_properties(),
            ]
            .concat(),
            ClassName::RectLight => [
                vec![
                    ("Enabled", Value::Bool(true)),
                    ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                    ("Brightness", Value::Number(1.0)),
                    // Its light in lumens, used when Lighting's LightUnits
                    // is Physical (in place of Brightness).
                    ("Lumens", Value::Number(crate::photometry::DEFAULT_LUMENS)),
                    // Its color temperature in kelvin, tinting Color: 6500
                    // is exactly white (so worlds saved without it look the
                    // same), lower is warmer (a candle is about 1900, a
                    // household bulb 2700), higher cooler (`photometry::
                    // temperature_tint`).
                    (
                        "Temperature",
                        Value::Number(crate::photometry::NEUTRAL_KELVIN),
                    ),
                    // Inside a part: true, it shines from just above the
                    // part (a RectLight from the face it looks out of), as
                    // lights always have; false, from its own Position and
                    // Orientation, an offset on the part (as an
                    // Attachment's), so it keeps its place there and moves
                    // with it. Unused anywhere else.
                    ("SitsOnPart", Value::Bool(true)),
                    ("Range", Value::Number(24.0)),
                    // The rectangle it shines from, in units: across (along
                    // its X) and up.
                    ("Width", Value::Number(4.0)),
                    ("Height", Value::Number(4.0)),
                    // The way its front faces, as a SpotLight's Direction.
                    ("Direction", Value::Vector3(Vector3::new(0.0, -1.0, 0.0))),
                    ("Shadows", Value::Bool(false)),
                    // Units from the light before anything casts its
                    // shadows, every way (and past its own part, if it's in
                    // one): the size of a fixture it sits inside, such as a
                    // lantern's frame, so that doesn't shadow its own light.
                    ("ShadowStart", Value::Number(0.0)),
                ],
                free_standing_properties(),
            ]
            .concat(),
            ClassName::ReflectionProbe => vec![
                // The bake the editor saved (Bake Reflection Probes), such as
                // "assets/probes/Hall.probe.hdr". Empty until it's baked,
                // when the sky is reflected.
                ("Bake", Value::String(String::new())),
                // Units inside the box's faces over which its reflection
                // fades in from what's around it.
                ("BlendDistance", Value::Number(2.0)),
            ],
            ClassName::LightProbeVolume => vec![
                // The bake the editor saved (Bake Probes), such as
                // "assets/probes/Hall.lightprobes.json". Empty until it's
                // baked, when the sky lights what's inside.
                ("Bake", Value::String(String::new())),
                // Units between probes along each side of the box.
                ("Spacing", Value::Number(4.0)),
                // Units inside the box's faces over which its light fades in
                // from what's around it.
                ("BlendDistance", Value::Number(2.0)),
            ],
            ClassName::Atmosphere => vec![
                // How thick the air is, from 0 (none: a black sky and a white
                // sun) to 1. 0.395 is Earth's.
                ("Density", Value::Number(0.395)),
                // How high above the ground the sky is seen from, from 0 to 1
                // (one height of the air, where the sky above darkens).
                ("Offset", Value::Number(0.0)),
                // Tints the whole sky; this grey leaves it as it is.
                (
                    "Color",
                    Value::Color3(Color3::new(199.0 / 255.0, 199.0 / 255.0, 199.0 / 255.0)),
                ),
                // Tints the sky away from the sun; this blue-grey leaves it
                // as it is.
                (
                    "Decay",
                    Value::Color3(Color3::new(106.0 / 255.0, 112.0 / 255.0, 125.0 / 255.0)),
                ),
                // Brightens the glow around the sun, from 0 to 10.
                ("Glare", Value::Number(0.0)),
                // Adds dust and haze to the air, from 0 to 10: a paler
                // horizon, a wider glow and a dimmer, redder sun.
                ("Haze", Value::Number(0.0)),
                // How thick the air between the camera and what it sees is,
                // from 0 (none) to 10: far things fade into the sky's own
                // color, bluer and paler with distance.
                ("AerialPerspective", Value::Number(0.5)),
                // Light from a town or a lit shore below, low in the sky
                // round the horizon at night (light pollution); black adds
                // none.
                ("NightGlow", Value::Color3(Color3::new(0.0, 0.0, 0.0))),
                // How deep the sun's color and the sky round it go as the
                // sun nears the horizon: 1 as the air makes them, 0 white,
                // up to 2 deep red.
                ("SunsetWarmth", Value::Number(1.0)),
                // Tints the sun's light as it sets, fading in below about
                // 30 degrees up; white leaves it as it is.
                ("SunsetTint", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                // Its height fog (exponential): how many times thicker than
                // Density and Haze make it, leaving the sky as it is (0 is
                // none, up to 100)...
                ("FogDensity", Value::Number(1.0)),
                // ...the height (world Y, in units) at and below which it's
                // thickest...
                ("FogHeight", Value::Number(0.0)),
                // ...how many units above that it thins by e...
                ("FogFalloff", Value::Number(50.0)),
                // ...and how many units from the camera it starts.
                ("FogStart", Value::Number(0.0)),
            ],
            ClassName::Clouds => vec![
                // How much of the sky is cloud, from 0 (none) to 1 (overcast).
                ("Cover", Value::Number(0.5)),
                // How thick the clouds are, from 0 (none) to 1: thicker ones
                // are whiter on top, darker below, and cast deeper shadows.
                ("Density", Value::Number(0.7)),
                // The clouds' own color, which the sun and sky light.
                ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                // How fast the clouds drift on their own, in units a second,
                // and which way, in degrees turned from +X (east) toward +Z
                // (south). The Workspace's GlobalWind adds to it.
                ("Speed", Value::Number(20.0)),
                ("Direction", Value::Number(0.0)),
            ],
            ClassName::Weather => vec![
                // Turns the weather system on or off (eases over TransitionTime).
                ("Enabled", Value::Bool(true)),
                // What falls around the camera (`Enum.Precipitation`): None,
                // Rain, Snow or Sleet. Rain wets surfaces as it falls, snow
                // covers them, and sleet (rain with wet flakes) wets them.
                (
                    "Precipitation",
                    Value::EnumItem(EnumItem {
                        enum_name: "Precipitation".to_owned(),
                        item: "Rain".to_owned(),
                    }),
                ),
                // How hard it falls, from 0 to 1.
                ("Intensity", Value::Number(0.5)),
                // How wet surfaces are, and how much snow covers the ones
                // facing up, from 0 to 1, whatever is falling (puddles
                // after the rain, old snow).
                ("Wetness", Value::Number(0.0)),
                ("SnowCover", Value::Number(0.0)),
                // Snow layer thickness in units (0 to 2): controls visual
                // depth, terrain lift, and footprint depression depth.
                ("SnowThickness", Value::Number(0.35)),
                // The share of that thickness lying in the open and under
                // a whole canopy of crowns (a Climate sets both from its
                // snow depths).
                ("OpenSnowShare", Value::Number(1.0)),
                ("CanopySnowShare", Value::Number(0.35)),
                // How long the icicles hanging from the eaves of snowy roofs
                // are, from 0 (none) to 1 (a Climate grows them in sunny
                // frost and melts them in a thaw).
                ("Icicles", Value::Number(0.0)),
                // How often lightning flashes, from 0 (never) to 1.
                ("Lightning", Value::Number(0.0)),
                // Seconds a change takes to ease in: rain wetting surfaces,
                // drying, snow settling or melting.
                ("TransitionTime", Value::Number(10.0)),
                // Prevents rain/snow from passing through roofs and keeps
                // sheltered interior surfaces dry and bare via sky-visibility
                // detection.
                ("OcclusionEnabled", Value::Bool(true)),
                // Leaves dynamic footprints and trails where characters or
                // moving objects travel across snow.
                ("FootprintsEnabled", Value::Bool(true)),
                // Seconds a snow footprint or trail takes to fill back in.
                ("FootprintFadeTime", Value::Number(30.0)),
                // 0 to 1: the share of its speed a character loses wading
                // through snow up to its thighs (less in shallower snow,
                // none below its ankle or under a roof). 0 never slows.
                ("SnowSlowdown", Value::Number(0.6)),
                // Manual interior/exterior surface mask overrides painted in
                // the editor (`"x,z:I;x,z:E"` cell entries).
                ("SurfaceMask", Value::String(String::new())),
            ],
            ClassName::Season => vec![
                // The time of year (`Enum.Season`): Spring, Summer, Autumn
                // or Winter.
                (
                    "Season",
                    Value::EnumItem(EnumItem {
                        enum_name: "Season".to_owned(),
                        item: "Summer".to_owned(),
                    }),
                ),
                // How far through it, from 0 (its start) to 1 (its end, the
                // next one's start). Summer's middle changes nothing.
                ("Progress", Value::Number(0.5)),
                // How much it shows, from 0 (high summer whatever it says)
                // to 1.
                ("Strength", Value::Number(1.0)),
                // Lying snow (a Weather's SnowCover, or snow that has
                // settled) takes the trees toward winter: bare, the last
                // leaves brown.
                ("FollowsWeather", Value::Bool(true)),
                // Whether the leaves follow Season and Progress (the
                // calendar's look) or LeafColor, LeafFall, Dryness and
                // Freshness below (a Climate sets it false and drives them).
                ("FollowsCalendar", Value::Bool(true)),
                // How far deciduous leaves have turned, the share fallen,
                // how dry low plants are and how fresh spring's leaves
                // are, each 0 to 1.
                ("LeafColor", Value::Number(0.0)),
                ("LeafFall", Value::Number(0.0)),
                ("Dryness", Value::Number(0.0)),
                ("Freshness", Value::Number(0.0)),
                // Fallen leaves on the ground, from 0 (none) to 1, and the
                // share of them still bright (the rest brown); and how
                // many leaves fall from deciduous trees now, 0 to 1.
                ("LeafLitter", Value::Number(0.0)),
                ("LitterFreshness", Value::Number(0.0)),
                ("FallingLeaves", Value::Number(0.0)),
            ],
            ClassName::Climate => vec![
                // Runs the climate during Play: off, the Weather and Season
                // stay as they're set.
                ("Enabled", Value::Bool(true)),
                // The preset (`Enum.ClimateBiome`) for every season without
                // a ClimateSeason of its own: TemperateForest, Boreal,
                // Alpine or Arid.
                (
                    "Biome",
                    Value::EnumItem(EnumItem {
                        enum_name: "ClimateBiome".to_owned(),
                        item: "TemperateForest".to_owned(),
                    }),
                ),
                // Game days since the first spring began; the fraction is
                // the time of day (0.5 is noon). It moves on by itself
                // during Play while ClockRunning is on, and a script can set
                // it to jump.
                ("Day", Value::Number(0.25)),
                // Real seconds a full 24-hour game day takes at an even
                // pace (the inspector shows minutes).
                ("DayLength", Value::Number(1200.0)),
                ("ClockRunning", Value::Bool(true)),
                // Game days in a year: the biome's seasons stretch to fit
                // (a ClimateSeason's Length counts as it is).
                ("DaysPerYear", Value::Number(28.0)),
                // How many times longer daytime and night last than at an
                // even pace (2: twice as long), and whether the clock holds
                // at noon or midnight.
                ("DaytimeScale", Value::Number(1.0)),
                ("NightScale", Value::Number(1.0)),
                ("EndlessDay", Value::Bool(false)),
                ("EndlessNight", Value::Bool(false)),
                // The sun follows the seasons from Lighting's latitude:
                // short low winter days, long high summer ones.
                ("SeasonalDaylight", Value::Bool(true)),
                // How a ClimateSeason's Length reads
                // (`Enum.ClimateLengthUnit`): GameDays or RealMinutes.
                (
                    "LengthUnit",
                    Value::EnumItem(EnumItem {
                        enum_name: "ClimateLengthUnit".to_owned(),
                        item: "GameDays".to_owned(),
                    }),
                ),
                // Every random draw starts here, so a seed gives the same
                // year every time. 0 picks a new one each Play and writes
                // it here.
                ("Seed", Value::Number(0.0)),
                // The game days over which one season eases into the next.
                ("TransitionDays", Value::Number(3.0)),
                // Cold and warm fronts: how many degrees they move the
                // temperature, and how many days one lasts.
                ("FrontStrength", Value::Number(4.0)),
                ("FrontDays", Value::Number(3.5)),
                // Snow falls below this temperature (degrees Celsius),
                // sleet within SleetBand of it, rain above.
                ("RainSnowTemperature", Value::Number(0.0)),
                ("SleetBand", Value::Number(1.0)),
                // Degrees colder per 100 studs up (GetTemperatureAt).
                ("LapseRate", Value::Number(0.2)),
                // What else it sets: Lighting's ClockTime from the time of
                // day, the Clouds' Cover and Density from the storms, and
                // the Workspace's GlobalWind.
                ("DrivesClock", Value::Bool(true)),
                // Its storms and the Weather (off: day and night, seasons
                // and temperature only).
                ("DrivesWeather", Value::Bool(true)),
                ("DrivesClouds", Value::Bool(true)),
                ("DrivesWind", Value::Bool(false)),
                // Lying snow: the deepest it gets (studs, up to 2), studs an
                // hour of full snowfall lays in the open, and how much
                // storms and winters differ (0 to 1).
                ("MaxSnowDepth", Value::Number(1.5)),
                ("SnowfallRate", Value::Number(0.1)),
                ("StormVariance", Value::Number(0.5)),
                // Melting: studs a degree above freezing melts an hour, how
                // much faster the noon sun melts open snow, and how fast
                // the shade under crowns melts against the open (0 to 1).
                ("MeltRate", Value::Number(0.004)),
                ("SunMelt", Value::Number(1.5)),
                ("CanopyMelt", Value::Number(0.4)),
                // The share of the ground's wetness that dries an hour at
                // 9 degrees under cloud (faster warm and sunny).
                ("DryingRate", Value::Number(0.08)),
                // The leaves' year: whether it sets the Season's leaves,
                // the degrees below which leaves turn after midsummer, the
                // share of their turn they make a day 8 degrees below it,
                // the share that falls a day once turned, the degree-days
                // above 5 after midwinter before they come out, and the
                // share of the leaf litter that rots a day. Days are a
                // 28-day year's: a longer year stretches them.
                ("DrivesLeaves", Value::Bool(true)),
                ("LeafTurnTemperature", Value::Number(10.0)),
                ("LeafTurnRate", Value::Number(0.25)),
                ("LeafFallRate", Value::Number(0.25)),
                ("BudBurstWarmth", Value::Number(15.0)),
                ("LitterDecay", Value::Number(0.05)),
                // Outputs (read-only to scripts): the temperature now in
                // degrees Celsius, the season and how far through it, and
                // whether a storm is on.
                ("Temperature", Value::Number(0.0)),
                (
                    "CurrentSeason",
                    Value::EnumItem(EnumItem {
                        enum_name: "Season".to_owned(),
                        item: "Spring".to_owned(),
                    }),
                ),
                ("SeasonProgress", Value::Number(0.0)),
                ("Storming", Value::Bool(false)),
                // The calendar: the year (from 1), the day of the year and
                // of the season (from 1); and the sun's day: whether it's
                // up, when it rises and sets (clock hours) and how many
                // hours it's up.
                ("Year", Value::Number(1.0)),
                ("DayOfYear", Value::Number(1.0)),
                ("DayOfSeason", Value::Number(1.0)),
                ("IsDaytime", Value::Bool(true)),
                ("SunriseTime", Value::Number(6.0)),
                ("SunsetTime", Value::Number(18.0)),
                ("DaylightHours", Value::Number(12.0)),
                // How deep snow lies now in the open and under a whole
                // canopy, in studs.
                ("SnowDepth", Value::Number(0.0)),
                ("CanopySnowDepth", Value::Number(0.0)),
                // How far deciduous leaves have turned and the share
                // fallen, and how thickly fallen leaves lie, 0 to 1.
                ("LeafColor", Value::Number(0.0)),
                ("LeafFall", Value::Number(0.0)),
                ("LeafLitter", Value::Number(0.0)),
            ],
            ClassName::ClimateSeason => vec![
                // Which season it sets (`Enum.Season`).
                (
                    "Season",
                    Value::EnumItem(EnumItem {
                        enum_name: "Season".to_owned(),
                        item: "Spring".to_owned(),
                    }),
                ),
                // How long it lasts, in the Climate's LengthUnit.
                ("Length", Value::Number(7.0)),
                // Its mean daily low and high, degrees Celsius.
                ("MinTemperature", Value::Number(4.0)),
                ("MaxTemperature", Value::Number(15.0)),
                // The chance a storm starts on a given day, 0 to 1.
                ("PrecipitationChance", Value::Number(0.45)),
                // How long a storm lasts, in hours.
                ("StormMinHours", Value::Number(2.0)),
                ("StormMaxHours", Value::Number(10.0)),
                // The dry spell after a storm, in hours: no storm before the
                // shortest, and one by the longest (0: no limit).
                ("DrySpellMinHours", Value::Number(8.0)),
                ("DrySpellMaxHours", Value::Number(30.0)),
                // How hard a storm gets at its peak, 0 to 1.
                ("IntensityMin", Value::Number(0.3)),
                ("IntensityMax", Value::Number(0.7)),
            ],
            ClassName::Weathering => vec![
                ("Enabled", Value::Bool(true)),
                // How far along it is, from new (0) to long abandoned (1):
                // grime comes first, then damp and rust, then moss and
                // peeling paint. A script can move it on over a game's
                // years.
                ("Age", Value::Number(0.5)),
                // How much of each it can come to at an Age of 1, 0 to 1.
                ("Moss", Value::Number(0.6)),
                ("Damp", Value::Number(0.6)),
                ("Rust", Value::Number(0.6)),
                ("PeelingPaint", Value::Number(0.5)),
                ("Grime", Value::Number(0.6)),
                // How high damp rises up a wall from the ground, in units.
                ("DampHeight", Value::Number(3.0)),
                // Lighting's Climate, if it has one, grows more moss, damp
                // and rust in a wet, mild climate and less in a dry or
                // frozen one.
                ("FollowsClimate", Value::Bool(true)),
                // Moves every patch, so two houses don't age alike.
                ("Seed", Value::Number(0.0)),
            ],
            ClassName::OutlineEffect => vec![
                ("Enabled", Value::Bool(true)),
                // The lines' color.
                ("Color", Value::Color3(Color3::new(0.0, 0.0, 0.0))),
                // How thick they are, in pixels of a view 1080 pixels tall
                // (scaled with the view's height, never under one pixel).
                ("Thickness", Value::Number(1.0)),
            ],
            ClassName::ColorCorrectionEffect => vec![
                ("Enabled", Value::Bool(true)),
                // Added to every channel, from -1 (black) to 1 (white).
                ("Brightness", Value::Number(0.0)),
                // Above 0 spreads colors from mid-grey; -1 is flat grey.
                ("Contrast", Value::Number(0.0)),
                // Above 0 is more colorful; -1 is grey.
                ("Saturation", Value::Number(0.0)),
                // Multiplies every color. White changes nothing.
                ("TintColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                // Split toning: the dark colors' and the light colors' tint,
                // each keeping the brightness (white changes nothing), and
                // where one gives way to the other, from -1 (more shadows)
                // to 1 (more highlights).
                ("ShadowTint", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                ("HighlightTint", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                ("Balance", Value::Number(0.0)),
                // An S-curve from -1 to 1: above 0 deepens shadows and lifts
                // highlights about CurvePivot (a shade from 0 to 1) without
                // clipping; below 0 flattens toward it.
                ("Curve", Value::Number(0.0)),
                ("CurvePivot", Value::Number(0.5)),
                // A `.cube` file or a strip image every color is looked up
                // in, or "" for none.
                ("LookupTable", Value::String(String::new())),
                // How many levels each channel is cut down to (2 or more),
                // or 0 to leave them smooth.
                ("Posterize", Value::Number(0.0)),
                // An image whose colors every pixel is snapped to, or "".
                ("Palette", Value::String(String::new())),
            ],
            ClassName::DepthOfFieldEffect => vec![
                ("Enabled", Value::Bool(true)),
                // Units from the camera to the middle of what's sharp, and
                // how far either side of it stays sharp.
                ("FocusDistance", Value::Number(20.0)),
                ("InFocusRadius", Value::Number(10.0)),
                // How blurred what's nearer and farther gets, 0 to 1: full
                // at the camera, and at twice the sharp range's far edge.
                ("NearIntensity", Value::Number(0.75)),
                ("FarIntensity", Value::Number(0.75)),
                // The shape a blurred point of light takes: 0 round, or the
                // lens's blade count (3 to 12), and their turn in degrees.
                ("ApertureBlades", Value::Number(0.0)),
                ("BladeRotation", Value::Number(0.0)),
                // Focus on what's in the middle of the view by itself, in
                // place of FocusDistance. Off, so worlds look as they did.
                ("AutoFocus", Value::Bool(false)),
            ],
            ClassName::VignetteEffect => vec![
                ("Enabled", Value::Bool(true)),
                // How much of Color the corners take, 0 to 1.
                ("Intensity", Value::Number(0.5)),
                // Where it starts, from the middle (0) to the corners (1).
                ("Size", Value::Number(0.5)),
                ("Color", Value::Color3(Color3::new(0.0, 0.0, 0.0))),
            ],
            ClassName::FilmGrainEffect => vec![
                ("Enabled", Value::Bool(true)),
                // How strong the noise is, 0 to 1.
                ("Intensity", Value::Number(0.3)),
                // Each grain's size in pixels of a view 1080 pixels tall.
                ("Size", Value::Number(1.0)),
            ],
            ClassName::ChromaticAberrationEffect => vec![
                ("Enabled", Value::Bool(true)),
                // 1 parts red and blue by 1% of the picture's width at its
                // left and right edges.
                ("Intensity", Value::Number(0.5)),
            ],
            ClassName::SharpenEffect => vec![
                ("Enabled", Value::Bool(true)),
                // 0 changes nothing, 1 is strong.
                ("Intensity", Value::Number(0.5)),
            ],
            ClassName::SunRaysEffect => vec![
                ("Enabled", Value::Bool(true)),
                // How bright the shafts are, 0 to 1.
                ("Intensity", Value::Number(0.25)),
                // How far they reach from the sun, 0 to 1 (1 is the whole
                // way across the picture).
                ("Spread", Value::Number(0.5)),
            ],
            ClassName::LensFlareEffect => vec![
                ("Enabled", Value::Bool(true)),
                // How bright the ghosts and halo are, 0 to 1.
                ("Intensity", Value::Number(0.3)),
                // How brightly smudges on the lens light up around bright
                // lights, 0 (a clean lens) to 1.
                ("Dirt", Value::Number(0.0)),
            ],
            ClassName::MotionBlurEffect => vec![
                ("Enabled", Value::Bool(true)),
                // How much of the way something moved in a frame it streaks
                // over, 0 to 1 (a shutter open for that share of the frame).
                ("Intensity", Value::Number(0.5)),
                // How much the camera's own turning and moving streaks the
                // view, 0 (only what moves in the world) to 1 (all of it,
                // as worlds saved without it had).
                ("CameraBlur", Value::Number(1.0)),
            ],
            ClassName::ExposureEffect => vec![
                ("Enabled", Value::Bool(true)),
                // Multiplies the scene's brightness before tone mapping,
                // as Lighting's Exposure does.
                ("Exposure", Value::Number(1.0)),
            ],
            ClassName::FogEffect => vec![
                ("Enabled", Value::Bool(true)),
                // None nearer than Start units, all Color from End on.
                (
                    "Color",
                    Value::Color3(Color3::new(192.0 / 255.0, 192.0 / 255.0, 192.0 / 255.0)),
                ),
                ("Start", Value::Number(0.0)),
                ("End", Value::Number(200.0)),
                // Above 0: dust or mist filling the volume's box instead,
                // taking away this much of the light per unit and lit by
                // the sun, its shadows and lamps; Start and End aren't used.
                ("Density", Value::Number(0.0)),
                // How much of the dust's light goes forward, away from the
                // sun, 0 to 10, as an Atmosphere's Glare.
                ("Glare", Value::Number(0.0)),
                // Units above the volume's bottom over which the dust thins
                // by e (haze lying low); 0 keeps it even.
                ("HeightFalloff", Value::Number(0.0)),
                // On: the volume is an interior. Inside it the air outside
                // (the Atmosphere's fog, Lighting's and lower volumes' dust)
                // is cleared, and only this effect's own Density fills it.
                ("Interior", Value::Bool(false)),
            ],
            ClassName::BloomEffect => vec![
                ("Enabled", Value::Bool(true)),
                // As Lighting's BloomIntensity and BloomThreshold. An
                // Intensity of 0 turns bloom off there.
                ("Intensity", Value::Number(0.35)),
                ("Threshold", Value::Number(1.0)),
            ],
            ClassName::ParticleEmitter => [
                vec![
                    ("Enabled", Value::Bool(true)),
                    // The picture each particle shows, unless Texture names an
                    // image file in the project ("assets/particles/spark.png").
                    ("ParticleType", Value::ParticleType(ParticleType::Spark)),
                    ("Texture", Value::String(String::new())),
                    // Particles a second while Enabled.
                    ("Rate", Value::Number(20.0)),
                    // Seconds each particle lives (each a little more or less).
                    ("Lifetime", Value::Number(2.0)),
                    // Units a second, out along Direction (relative to the
                    // part), spread in a cone SpreadAngle degrees wide.
                    ("Speed", Value::Number(5.0)),
                    ("Direction", Value::Vector3(Vector3::new(0.0, 1.0, 0.0))),
                    ("SpreadAngle", Value::Number(30.0)),
                    // Added to the speed each second, in world units (gravity is
                    // (0, -196.2, 0)), and how quickly particles slow down.
                    ("Acceleration", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                    ("Drag", Value::Number(0.0)),
                    // On, Drag slows particles toward the Workspace's
                    // GlobalWind instead of to a stop, so the wind carries them.
                    ("WindAffectsDrag", Value::Bool(false)),
                    // Units across, color and transparency at birth, each
                    // blending to its End value by the end of the particle's life.
                    ("Size", Value::Number(1.0)),
                    ("SizeEnd", Value::Number(1.0)),
                    ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                    ("ColorEnd", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                    ("Transparency", Value::Number(0.0)),
                    ("TransparencyEnd", Value::Number(1.0)),
                    // Over each particle's life, from birth (0) to death (1),
                    // in place of the start and end values above while set
                    // (roadmap R17.1). Empty is unset.
                    (
                        "SizeOverLife",
                        Value::NumberSequence(NumberSequence::default()),
                    ),
                    (
                        "ColorOverLife",
                        Value::ColorSequence(ColorSequence::default()),
                    ),
                    (
                        "TransparencyOverLife",
                        Value::NumberSequence(NumberSequence::default()),
                    ),
                    // Multiplies Speed over each particle's life while set
                    // (roadmap R17.2). Empty is unset.
                    (
                        "SpeedOverLife",
                        Value::NumberSequence(NumberSequence::default()),
                    ),
                    // Where in the part they're born: a Box, Sphere,
                    // Cylinder or Disc filling it, all of it (Volume) or
                    // only its Surface (roadmap R17.2).
                    ("Shape", enum_item("ParticleEmitterShape", "Box")),
                    (
                        "ShapeStyle",
                        enum_item("ParticleEmitterShapeStyle", "Volume"),
                    ),
                    // Which way they head from the Shape: Outward (along
                    // Direction for a Box, away from the middle for the
                    // round shapes), Inward, or InAndOut (roadmap R17.2b).
                    (
                        "ShapeInOut",
                        enum_item("ParticleEmitterShapeInOut", "Outward"),
                    ),
                    // How much of the part's own velocity particles start
                    // with, 0 to 1 (roadmap R17.2b).
                    ("VelocityInheritance", Value::Number(0.0)),
                    // On, particles bounce off parts with CanCollide on and
                    // the ground, keeping Bounce (0 to 1) of their speed
                    // into the surface and losing LifetimeLoss (0 to 1) of
                    // their life each time they land (roadmap R17.4).
                    ("Collides", Value::Bool(false)),
                    ("Bounce", Value::Number(0.5)),
                    ("LifetimeLoss", Value::Number(0.0)),
                    // Inside another ParticleEmitter, Birth, Death or
                    // Collision makes this one a sub-emitter: it gives off
                    // EmitCount particles where each of that emitter's
                    // particles is born, dies or lands, and nothing by its
                    // Rate. Always gives off as any emitter does (R17.4).
                    ("EmitOn", enum_item("ParticleEmitterEmitOn", "Always")),
                    ("EmitCount", Value::Number(10.0)),
                    // Bursts: each keypoint gives off Value (± Envelope)
                    // particles at its Time of each Duration seconds while
                    // Enabled, over and over (roadmap R17.2b). Empty is none.
                    ("Bursts", Value::NumberSequence(NumberSequence::default())),
                    ("Duration", Value::Number(1.0)),
                    // Starting turn, in degrees, and degrees a second.
                    ("Rotation", Value::Number(0.0)),
                    ("RotSpeed", Value::Number(0.0)),
                    // The Texture cut into a grid of frames, shown one at a
                    // time: Loop, OneShot (over each life), PingPong or
                    // Random, at FlipbookFramerate frames a second
                    // (roadmap R17.2c). None shows the whole Texture.
                    (
                        "FlipbookLayout",
                        enum_item("ParticleFlipbookLayout", "None"),
                    ),
                    ("FlipbookMode", enum_item("ParticleFlipbookMode", "Loop")),
                    ("FlipbookFramerate", Value::Number(1.0)),
                    ("FlipbookStartRandom", Value::Bool(false)),
                    // 0 paints over what's behind; 1 adds light (fire, sparks).
                    ("LightEmission", Value::Number(0.0)),
                    // 0 keeps its color whatever the hour; 1 is lit by the
                    // sun, sky and ambient light (dust, smoke).
                    ("LightInfluence", Value::Number(0.0)),
                    // Above 1 glows (and blooms).
                    ("Brightness", Value::Number(1.0)),
                ],
                free_standing_properties(),
            ]
            .concat(),
            ClassName::ScreenGui => vec![
                ("Class", Value::String(String::new())),
                ("Id", Value::String(String::new())),
                // A UI kit theme preset ("Axcenity", "Daylight", "Ember"…, or
                // a project's own `.theme-name` rule): it and everything in
                // it take the kit's component classes in that look. Empty
                // uses no kit unless an ancestor has a Theme.
                ("Theme", Value::String(String::new())),
                ("Enabled", Value::Bool(true)),
                // "Fixed" uses the viewport as it is. "Fit" lays the GUI out
                // at DesignWidth by DesignHeight, then scales it uniformly
                // so it stays proportional and inside any screen.
                ("ScaleMode", Value::String("Fixed".to_owned())),
                ("DesignWidth", Value::Number(1920.0)),
                ("DesignHeight", Value::Number(1080.0)),
                // Enabled ScreenGuis are drawn lowest first; ties keep tree order.
                ("DisplayOrder", Value::Number(0.0)),
                // "None", or "DeviceSafeInsets" to keep inside a phone's notch
                // and home bar (a desktop screen has none).
                ("ScreenInsets", Value::String("None".to_owned())),
            ],
            ClassName::Frame => vec![
                ("Class", Value::String(String::new())),
                ("Id", Value::String(String::new())),
                // A UI kit theme preset ("Axcenity", "Daylight", "Ember"…, or
                // a project's own `.theme-name` rule): it and everything in
                // it take the kit's component classes in that look. Empty
                // uses no kit unless an ancestor has a Theme.
                ("Theme", Value::String(String::new())),
                ("Position", Value::UDim2(UDim2::default())),
                ("Size", Value::UDim2(UDim2::new(0.0, 200.0, 0.0, 100.0))),
                ("BackgroundColor", Value::Color3(Color3::new(0.2, 0.2, 0.2))),
                ("BackgroundTransparency", Value::Number(0.0)),
                ("Visible", Value::Bool(true)),
                ("Interactable", Value::Bool(true)),
                ("Tooltip", Value::String(String::new())),
                // Siblings are drawn lowest first (ties keep tree order), and
                // the one on top takes the pointer. CSS `z-index` wins.
                ("ZIndex", Value::Number(1.0)),
                // Degrees clockwise: it and its children are drawn and hit
                // turned around its middle. Layout doesn't change.
                ("Rotation", Value::Number(0.0)),
            ],
            ClassName::TextLabel => vec![
                ("Class", Value::String(String::new())),
                ("Id", Value::String(String::new())),
                ("Position", Value::UDim2(UDim2::default())),
                ("Size", Value::UDim2(UDim2::new(1.0, 0.0, 1.0, 0.0))),
                ("BackgroundColor", Value::Color3(Color3::new(0.2, 0.2, 0.2))),
                ("BackgroundTransparency", Value::Number(1.0)),
                ("Text", Value::String("Label".to_owned())),
                // A key in the string table: shows its value in the active
                // language instead of Text. Empty, or a missing entry, shows Text.
                ("TextKey", Value::String(String::new())),
                ("TextColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                ("TextSize", Value::Number(16.0)),
                // 0 is solid text, 1 invisible. Only the text fades.
                ("TextTransparency", Value::Number(0.0)),
                // On: drawn at the largest size up to TextSize that fits.
                ("TextScaled", Value::Bool(false)),
                // On: tags in Text such as <b> and <font color="#f00"> style it.
                ("RichText", Value::Bool(false)),
                ("Visible", Value::Bool(true)),
                ("Interactable", Value::Bool(true)),
                ("Tooltip", Value::String(String::new())),
                // Siblings are drawn lowest first (ties keep tree order), and
                // the one on top takes the pointer. CSS `z-index` wins.
                ("ZIndex", Value::Number(1.0)),
                // Degrees clockwise: it and its children are drawn and hit
                // turned around its middle. Layout doesn't change.
                ("Rotation", Value::Number(0.0)),
            ],
            ClassName::Counter => vec![
                ("Class", Value::String(String::new())),
                ("Id", Value::String(String::new())),
                // Top middle of the screen.
                ("Position", Value::UDim2(UDim2::new(0.5, -110.0, 0.0, 16.0))),
                ("Size", Value::UDim2(UDim2::new(0.0, 220.0, 0.0, 44.0))),
                (
                    "BackgroundColor",
                    Value::Color3(Color3::new(0.08, 0.08, 0.1)),
                ),
                ("BackgroundTransparency", Value::Number(0.35)),
                // What it shows now: written during Play from the stat.
                ("Text", Value::String("Coins 0".to_owned())),
                ("TextKey", Value::String(String::new())),
                ("TextColor", Value::Color3(Color3::new(1.0, 0.86, 0.35))),
                ("TextSize", Value::Number(24.0)),
                ("TextTransparency", Value::Number(0.0)),
                ("TextScaled", Value::Bool(false)),
                ("RichText", Value::Bool(false)),
                ("Visible", Value::Bool(true)),
                ("Interactable", Value::Bool(true)),
                ("Tooltip", Value::String(String::new())),
                ("ZIndex", Value::Number(1.0)),
                ("Rotation", Value::Number(0.0)),
                // The player stat it counts (a Pickup's Stat).
                ("Stat", Value::String("Coins".to_owned())),
                // The word before the count.
                ("Label", Value::String("Coins".to_owned())),
                // The goal: "AllOfThem", every Pickup of its Stat in the
                // world when the game starts; or "Number", GoalNumber.
                ("Goal", enum_item("CounterGoal", "AllOfThem")),
                ("GoalNumber", Value::Number(10.0)),
                // What happens when a player reaches it: "Nothing", or
                // "ShowMessage" (Message for them, who did it for others).
                ("AtGoal", enum_item("CounterAtGoal", "ShowMessage")),
                ("Message", Value::String("You got them all!".to_owned())),
                // Read-only in scripts: the goal now (0: none), and the
                // Player who reached it first (nil until someone has).
                ("Total", Value::Number(0.0)),
                ("ReachedBy", Value::Instance(None)),
            ],
            ClassName::TextButton => vec![
                ("Class", Value::String(String::new())),
                ("Id", Value::String(String::new())),
                ("Position", Value::UDim2(UDim2::default())),
                ("Size", Value::UDim2(UDim2::new(0.0, 160.0, 0.0, 48.0))),
                ("BackgroundColor", Value::Color3(Color3::new(0.2, 0.2, 0.2))),
                ("BackgroundTransparency", Value::Number(0.0)),
                ("Text", Value::String("Button".to_owned())),
                // A key in the string table: shows its value in the active
                // language instead of Text. Empty, or a missing entry, shows Text.
                ("TextKey", Value::String(String::new())),
                ("TextColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                ("TextSize", Value::Number(16.0)),
                // 0 is solid text, 1 invisible. Only the text fades.
                ("TextTransparency", Value::Number(0.0)),
                // On: drawn at the largest size up to TextSize that fits.
                ("TextScaled", Value::Bool(false)),
                // On: tags in Text such as <b> and <font color="#f00"> style it.
                ("RichText", Value::Bool(false)),
                // Empty shows no picture. A path is relative to the project.
                ("Image", Value::String(String::new())),
                ("ImageTransparency", Value::Number(0.0)),
                ("Visible", Value::Bool(true)),
                // Off: greyed out by `:disabled`, takes no hover and doesn't
                // fire `Activated`.
                ("Interactable", Value::Bool(true)),
                // Shown in a small box near the pointer after a short hover.
                ("Tooltip", Value::String(String::new())),
                // Siblings are drawn lowest first (ties keep tree order), and
                // the one on top takes the pointer. CSS `z-index` wins.
                ("ZIndex", Value::Number(1.0)),
                // Degrees clockwise: it and its children are drawn and hit
                // turned around its middle. Layout doesn't change.
                ("Rotation", Value::Number(0.0)),
                // Sound files (paths in the project) played when the pointer
                // comes onto it and when it's clicked. Empty plays nothing.
                ("HoverSound", Value::String(String::new())),
                ("ClickSound", Value::String(String::new())),
            ],
            ClassName::TextBox => vec![
                ("Class", Value::String(String::new())),
                ("Id", Value::String(String::new())),
                ("Position", Value::UDim2(UDim2::default())),
                ("Size", Value::UDim2(UDim2::new(0.0, 200.0, 0.0, 36.0))),
                (
                    "BackgroundColor",
                    Value::Color3(Color3::new(0.96, 0.96, 0.97)),
                ),
                ("BackgroundTransparency", Value::Number(0.0)),
                ("Text", Value::String(String::new())),
                ("Placeholder", Value::String("Type here".to_owned())),
                ("TextColor", Value::Color3(Color3::new(0.1, 0.1, 0.12))),
                ("TextSize", Value::Number(16.0)),
                // 0 is solid text, 1 invisible. Only the text fades.
                ("TextTransparency", Value::Number(0.0)),
                // On: drawn at the largest size up to TextSize that fits.
                ("TextScaled", Value::Bool(false)),
                // On: tags in Text such as <b> and <font color="#f00"> style it.
                ("RichText", Value::Bool(false)),
                // Off: one line, and Enter finishes typing. On: Enter starts
                // a new line, and clicking away finishes typing.
                ("MultiLine", Value::Bool(false)),
                ("Visible", Value::Bool(true)),
                ("Interactable", Value::Bool(true)),
                ("Tooltip", Value::String(String::new())),
                // Siblings are drawn lowest first (ties keep tree order), and
                // the one on top takes the pointer. CSS `z-index` wins.
                ("ZIndex", Value::Number(1.0)),
                // Degrees clockwise: it and its children are drawn and hit
                // turned around its middle. Layout doesn't change.
                ("Rotation", Value::Number(0.0)),
            ],
            ClassName::PageLayout => vec![
                ("Class", Value::String(String::new())),
                ("Id", Value::String(String::new())),
                ("Position", Value::UDim2(UDim2::default())),
                ("Size", Value::UDim2(UDim2::new(1.0, 0.0, 1.0, 0.0))),
                ("BackgroundColor", Value::Color3(Color3::new(0.2, 0.2, 0.2))),
                ("BackgroundTransparency", Value::Number(1.0)),
                ("Visible", Value::Bool(true)),
                ("Interactable", Value::Bool(true)),
                ("Tooltip", Value::String(String::new())),
                // Siblings are drawn lowest first (ties keep tree order), and
                // the one on top takes the pointer. CSS `z-index` wins.
                ("ZIndex", Value::Number(1.0)),
                // Degrees clockwise: it and its children are drawn and hit
                // turned around its middle. Layout doesn't change.
                ("Rotation", Value::Number(0.0)),
                // Empty shows the first child Frame. Any other value is that
                // Frame's name.
                ("CurrentPage", Value::String(String::new())),
            ],
            ClassName::Table => vec![
                ("Class", Value::String(String::new())),
                ("Id", Value::String(String::new())),
                ("Position", Value::UDim2(UDim2::default())),
                ("Size", Value::UDim2(UDim2::new(0.0, 400.0, 0.0, 160.0))),
                ("BackgroundColor", Value::Color3(Color3::new(0.2, 0.2, 0.2))),
                ("BackgroundTransparency", Value::Number(0.0)),
                ("Visible", Value::Bool(true)),
                ("Interactable", Value::Bool(true)),
                ("Tooltip", Value::String(String::new())),
                // Siblings are drawn lowest first (ties keep tree order), and
                // the one on top takes the pointer. CSS `z-index` wins.
                ("ZIndex", Value::Number(1.0)),
                // Degrees clockwise: it and its children are drawn and hit
                // turned around its middle. Layout doesn't change.
                ("Rotation", Value::Number(0.0)),
                // How many cells sit in one row.
                ("Columns", Value::Number(2.0)),
            ],
            ClassName::ScrollingFrame => vec![
                ("Class", Value::String(String::new())),
                ("Id", Value::String(String::new())),
                // A UI kit theme preset ("Axcenity", "Daylight", "Ember"…, or
                // a project's own `.theme-name` rule): it and everything in
                // it take the kit's component classes in that look. Empty
                // uses no kit unless an ancestor has a Theme.
                ("Theme", Value::String(String::new())),
                ("Position", Value::UDim2(UDim2::default())),
                ("Size", Value::UDim2(UDim2::new(0.0, 300.0, 0.0, 200.0))),
                ("BackgroundColor", Value::Color3(Color3::new(0.2, 0.2, 0.2))),
                ("BackgroundTransparency", Value::Number(0.0)),
                ("Visible", Value::Bool(true)),
                ("Interactable", Value::Bool(true)),
                ("Tooltip", Value::String(String::new())),
                ("ZIndex", Value::Number(1.0)),
                // Degrees clockwise: it and its children are drawn and hit
                // turned around its middle. Layout doesn't change.
                ("Rotation", Value::Number(0.0)),
                // The area its children are laid out on: scale of the frame's
                // own size plus pixels. Never smaller than the frame.
                ("CanvasSize", Value::UDim2(UDim2::new(0.0, 0.0, 2.0, 0.0))),
                // How far the canvas is scrolled, in pixels from its top left.
                ("CanvasPosition", Value::Vector2(Vector2::new(0.0, 0.0))),
                // "X", "Y" or "XY": which ways it scrolls.
                ("ScrollingDirection", Value::String("XY".to_owned())),
                // How thick its scroll bars are, in pixels. 0 hides them.
                ("ScrollBarThickness", Value::Number(12.0)),
                // "None", "X", "Y" or "XY": the canvas grows that way to fit
                // the children.
                ("AutomaticCanvasSize", Value::String("None".to_owned())),
            ],
            ClassName::Slider => {
                let clear = Color3::new(0.2, 0.2, 0.2);
                let mut properties =
                    widget_properties(UDim2::new(0.0, 240.0, 0.0, 24.0), clear, 1.0);
                properties.extend([
                    // The number picked, kept between MinValue and MaxValue.
                    ("Value", Value::Number(50.0)),
                    ("MinValue", Value::Number(0.0)),
                    ("MaxValue", Value::Number(100.0)),
                    // Dragging moves it in steps this big from MinValue. 0
                    // picks any number.
                    ("Step", Value::Number(1.0)),
                    // "Horizontal" (MinValue at the left) or "Vertical"
                    // (MinValue at the bottom).
                    ("Orientation", Value::String("Horizontal".to_owned())),
                ]);
                properties
            }
            ClassName::Toggle => {
                let clear = Color3::new(0.2, 0.2, 0.2);
                let mut properties =
                    widget_properties(UDim2::new(0.0, 52.0, 0.0, 28.0), clear, 1.0);
                properties.extend([
                    // On or off. A click flips it.
                    ("Value", Value::Bool(false)),
                    // "Switch" (a sliding knob) or "Checkbox" (a box ticked when on).
                    ("Style", Value::String("Switch".to_owned())),
                ]);
                properties
            }
            ClassName::Dropdown => {
                let light = Color3::new(0.96, 0.96, 0.97);
                let mut properties =
                    widget_properties(UDim2::new(0.0, 200.0, 0.0, 36.0), light, 0.0);
                properties.extend([
                    // The choices, one per line.
                    ("Options", Value::String("Low\nMedium\nHigh".to_owned())),
                    // The chosen option's text. Empty shows the Placeholder.
                    ("Value", Value::String(String::new())),
                    ("Placeholder", Value::String("Choose…".to_owned())),
                    ("TextColor", Value::Color3(Color3::new(0.1, 0.1, 0.12))),
                    ("TextSize", Value::Number(16.0)),
                ]);
                properties
            }
            ClassName::ProgressBar => {
                let dark = Color3::new(0.2, 0.2, 0.2);
                let mut properties =
                    widget_properties(UDim2::new(0.0, 240.0, 0.0, 16.0), dark, 0.0);
                properties.extend([
                    // How far along it is, from MinValue (empty) to MaxValue (full).
                    ("Value", Value::Number(50.0)),
                    ("MinValue", Value::Number(0.0)),
                    ("MaxValue", Value::Number(100.0)),
                    // "Horizontal" (fills from the left) or "Vertical"
                    // (fills from the bottom).
                    ("Orientation", Value::String("Horizontal".to_owned())),
                    // "Bar" (a filled track) or "Ring" (a circle filled
                    // clockwise from the top, in the middle of its box).
                    ("Shape", Value::String("Bar".to_owned())),
                    // On, it shows work going on without saying how far:
                    // a piece of fill slides along the bar, or spins round
                    // the ring, whatever Value is.
                    ("Indeterminate", Value::Bool(false)),
                ]);
                properties
            }
            ClassName::ItemGrid => {
                let dark = Color3::new(0.12, 0.12, 0.14);
                let mut properties =
                    widget_properties(UDim2::new(0.0, 304.0, 0.0, 128.0), dark, 1.0);
                properties.extend([
                    // The ItemContainer it shows. Empty: the local
                    // player's container named ContainerName.
                    ("Container", Value::Instance(None)),
                    // With no Container: the child of the local Player
                    // with this name (their Backpack), on each device.
                    ("ContainerName", Value::String("Backpack".to_owned())),
                    // An item dropped on it asks to move there (RequestMove,
                    // RequestSwap, RequestEquip or RequestUnequip); off,
                    // only ItemDropped fires, for the game to handle.
                    ("MovesItems", Value::Bool(true)),
                ]);
                properties
            }
            ClassName::BillboardGui => vec![
                ("Class", Value::String(String::new())),
                ("Id", Value::String(String::new())),
                // A UI kit theme preset ("Axcenity", "Daylight", "Ember"…, or
                // a project's own `.theme-name` rule): it and everything in
                // it take the kit's component classes in that look. Empty
                // uses no kit unless an ancestor has a Theme.
                ("Theme", Value::String(String::new())),
                ("Enabled", Value::Bool(true)),
                ("Size", Value::UDim2(UDim2::new(0.0, 200.0, 0.0, 80.0))),
                // Added to the parent part's position, in world units.
                ("UnitsOffset", Value::Vector3(Vector3::new(0.0, 2.0, 0.0))),
                // 0 shows it at any distance. Otherwise it hides past this
                // many units from the camera.
                ("MaxDistance", Value::Number(0.0)),
            ],
            ClassName::ImageLabel => vec![
                ("Class", Value::String(String::new())),
                ("Id", Value::String(String::new())),
                ("Position", Value::UDim2(UDim2::default())),
                ("Size", Value::UDim2(UDim2::new(0.0, 100.0, 0.0, 100.0))),
                ("BackgroundColor", Value::Color3(Color3::new(0.2, 0.2, 0.2))),
                ("BackgroundTransparency", Value::Number(1.0)),
                ("Image", Value::String(String::new())),
                ("ImageTransparency", Value::Number(0.0)),
                ("Visible", Value::Bool(true)),
                ("Interactable", Value::Bool(true)),
                ("Tooltip", Value::String(String::new())),
                // Siblings are drawn lowest first (ties keep tree order), and
                // the one on top takes the pointer. CSS `z-index` wins.
                ("ZIndex", Value::Number(1.0)),
                // Degrees clockwise: it and its children are drawn and hit
                // turned around its middle. Layout doesn't change.
                ("Rotation", Value::Number(0.0)),
            ],
            ClassName::Animator => vec![
                // The state machine it plays, relative to the project folder,
                // such as "assets/animations/hero/hero.statemachine.json".
                // Empty plays only its AnimationTracks.
                ("StateMachine", Value::String(String::new())),
                // Off, everything it animates stays where it last was.
                ("Enabled", Value::Bool(true)),
                // Plays everything this many times as fast.
                ("Speed", Value::Number(1.0)),
            ],
            ClassName::Animation => vec![
                // The clip file, such as "assets/animations/Door/Open.anim.json".
                ("Clip", Value::String(String::new())),
                // On, the Animator on the same parent plays it when the game
                // starts.
                ("AutoPlay", Value::Bool(false)),
                ("Enabled", Value::Bool(true)),
                ("Speed", Value::Number(1.0)),
                // Whether `animation:Play()` loops it (the editor copies the
                // clip's loop when the clip is set). A track loaded with
                // LoadAnimation uses the clip's own.
                ("Looped", Value::Bool(false)),
            ],
            ClassName::Sequence => vec![
                // The sequence file, such as
                // "assets/sequences/Intro.sequence.json".
                ("SequenceId", Value::String(String::new())),
                // On, it plays when the game starts.
                ("AutoPlay", Value::Bool(false)),
                // On, the Menu action jumps it to its end.
                ("Skippable", Value::Bool(true)),
                // On, the player can't move the character or use the game's
                // input while it plays.
                ("LockPlayerInput", Value::Bool(true)),
            ],
            ClassName::Spline => vec![
                // On, the curve goes from the last point back to the first.
                ("Closed", Value::Bool(false)),
            ],
            ClassName::SplinePoint => vec![
                // Where the curve passes, in the world.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Auto bends smoothly through it, Linear heads straight for
                // its neighbours, Free uses InTangent and OutTangent.
                (
                    "TangentMode",
                    Value::EnumItem(EnumItem {
                        enum_name: "SplineTangentMode".to_owned(),
                        item: "Auto".to_owned(),
                    }),
                ),
                // From the point to its handles, in units (Free only).
                ("InTangent", Value::Vector3(Vector3::new(-2.0, 0.0, 0.0))),
                ("OutTangent", Value::Vector3(Vector3::new(2.0, 0.0, 0.0))),
                // For a road on the Spline, what holds it up from here to
                // the next point: the ground, raised earth, a bridge or a
                // tunnel. Off the ground it's at the points' own heights.
                (
                    "Elevation",
                    Value::EnumItem(EnumItem {
                        enum_name: "RoadElevation".to_owned(),
                        item: "Ground".to_owned(),
                    }),
                ),
                // On, the curve runs straight from here to the next point,
                // and bends away along that line at both ends.
                ("Straight", Value::Bool(false)),
                // How far the curve rounds out either side of an Auto
                // point: its handles, times this (0.25 to 3).
                ("Smoothing", Value::Number(1.0)),
            ],
            ClassName::Decal => vec![
                // The picture, such as "assets/textures/logo.png". Its
                // alpha is its shape.
                ("Texture", Value::String(String::new())),
                // The face of its part it's on.
                (
                    "Face",
                    Value::EnumItem(EnumItem {
                        enum_name: "NormalId".to_owned(),
                        item: "Front".to_owned(),
                    }),
                ),
                // Tints the picture.
                ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                // 0 shows the picture as it is, 1 hides it.
                ("Transparency", Value::Number(0.0)),
                // Units one copy of the picture covers across and down the
                // face; 0 stretches one copy across it.
                ("UnitsPerTileU", Value::Number(0.0)),
                ("UnitsPerTileV", Value::Number(0.0)),
            ],
            ClassName::ProjectedDecal => vec![
                ("Texture", Value::String(String::new())),
                ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                ("Transparency", Value::Number(0.0)),
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Facing up: the picture lies on the ground below it.
                ("Orientation", Value::Vector3(Vector3::new(90.0, 0.0, 0.0))),
                // Width and height of the picture, then how deep it reaches
                // (half in front of the middle, half behind).
                ("Size", Value::Vector3(Vector3::new(4.0, 4.0, 2.0))),
                // Degrees a surface may turn away from the picture before
                // it's gone from it; it fades over the second half.
                ("FadeAngle", Value::Number(75.0)),
                // On, characters walking through it stay bare.
                ("IgnoreCharacters", Value::Bool(true)),
                // On, it shows only where snow lies, pressed into it as
                // slush: tyre ruts, trodden paths, the wet band along a curb.
                ("OnlyOnSnow", Value::Bool(false)),
                // Its surface, from maps laid like the picture (files
                // relative to the project, empty for none): an OpenGL
                // normal map of its bumps and grooves, its roughness in red
                // (in place of Roughness) and its height in red, light high.
                ("NormalMap", Value::String(String::new())),
                ("RoughnessMap", Value::String(String::new())),
                ("HeightMap", Value::String(String::new())),
                // 0 mirror-smooth to 1 matte, where there's no RoughnessMap.
                ("Roughness", Value::Number(0.8)),
                // How far the NormalMap tips the surface: 1 as made, 0 flat.
                ("NormalStrength", Value::Number(1.0)),
                // Units the HeightMap's darkest point lies below the surface
                // (a crack's floor, a pothole), drawn by parallax up close.
                // 0 lays it flat.
                ("Depth", Value::Number(0.0)),
            ],
            ClassName::Ability => vec![
                // Seconds after activating before it can activate again.
                ("Cooldown", Value::Number(1.0)),
                // What activating spends: `CostAmount` of the holder's
                // number attribute `CostAttribute` (such as Mana 20). An
                // empty name costs nothing.
                ("CostAttribute", Value::String(String::new())),
                ("CostAmount", Value::Number(0.0)),
                // The input map action that activates it for the player
                // whose character (or Player) holds it. Empty: scripts only.
                ("ActivationKey", Value::String(String::new())),
                // Tags, separated by commas, that stop it activating while
                // its holder has any of them (such as "Stunned").
                ("BlockedByTags", Value::String(String::new())),
                // A condition (JSON, `gameplay::condition`) its holder must
                // meet to activate it. Empty: none (AE-01.1).
                ("Requires", Value::String(String::new())),
                // Tags, separated by commas, its holder has while it's
                // active.
                ("GrantsTags", Value::String(String::new())),
                // Seconds it stays active after activating, before `Ended`.
                // 0 ends at once.
                ("Duration", Value::Number(0.0)),
                // The picture the ability bar shows for it. Empty shows
                // its Name.
                ("Icon", Value::String(String::new())),
                // Read-only: seconds of cooldown left, and whether it's
                // active.
                ("CooldownLeft", Value::Number(0.0)),
                ("Active", Value::Bool(false)),
            ],
            ClassName::Effect => vec![
                // What it changes on the Model it's in: a Health property
                // (Health, MaxHealth), a Humanoid property (WalkSpeed,
                // JumpHeight) or the Model's number attribute of this name.
                ("Attribute", Value::String("Health".to_owned())),
                // Add adds Amount (a negative Amount takes away; on Health
                // it's damage), Multiply multiplies by it, Override sets it
                // (AE-01.1). Each stack of Add or Multiply does it again.
                (
                    "Operation",
                    Value::EnumItem(EnumItem {
                        enum_name: "EffectOperation".to_owned(),
                        item: "Add".to_owned(),
                    }),
                ),
                ("Amount", Value::Number(0.0)),
                // Seconds it lasts. 0 is instant: it changes once and is
                // gone. Below 0 lasts until it's removed.
                ("Duration", Value::Number(0.0)),
                // Above 0 (with a Duration), it changes again every Period
                // seconds, for good (poison, a heal over time). 0 changes
                // once for as long as it lasts, undone when it's removed.
                ("Period", Value::Number(0.0)),
                // How many times applying it again adds to it. Applying it
                // again also starts its Duration over.
                ("MaxStacks", Value::Number(1.0)),
                // What applying it again does (AE-01.1): Refresh (a stack,
                // and the Duration starts over), Extend (adds Duration),
                // Independent (another copy with its own time, up to
                // MaxStacks) or Strongest (copies wait; the largest Amount
                // applies).
                (
                    "StackPolicy",
                    Value::EnumItem(EnumItem {
                        enum_name: "EffectStackPolicy".to_owned(),
                        item: "Refresh".to_owned(),
                    }),
                ),
                // Who or what applied it (`ApplyEffect`'s second argument),
                // so `RemoveEffectsFrom` can take back theirs.
                ("Source", Value::Instance(None)),
                // Tags, separated by commas, the Model has while it's
                // active.
                ("GrantsTags", Value::String(String::new())),
                // Read-only: how many times it's applied, and the seconds
                // it has left.
                ("Stacks", Value::Number(1.0)),
                ("TimeLeft", Value::Number(0.0)),
            ],
            ClassName::SplineFollower => vec![
                // The Spline it follows.
                ("Spline", Value::Instance(None)),
                // Units a second along the curve.
                ("Speed", Value::Number(8.0)),
                // Loop starts again (round a Closed spline), PingPong turns
                // back at each end, Once stops at the end.
                (
                    "Mode",
                    Value::EnumItem(EnumItem {
                        enum_name: "SplineFollowMode".to_owned(),
                        item: "PingPong".to_owned(),
                    }),
                ),
                // On, the part turns to face along the curve.
                ("FaceAlong", Value::Bool(false)),
                // Off, it stops where it is.
                ("Enabled", Value::Bool(true)),
                // Units to the right of the curve it rides, facing the way
                // it goes, so a car keeps to its lane (and to the other
                // lane on a PingPong's way back). Negative is to the left.
                ("LaneOffset", Value::Number(0.0)),
            ],
            ClassName::SplineMesh => vec![
                // The model bent along the spline, such as
                // "assets/models/road.glb". Its length runs along Z.
                ("MeshId", Value::String(String::new())),
                // A material file drawn in place of the model's materials.
                ("MaterialVariant", Value::String(String::new())),
                // One piece, in units: width (X), height (Y) and length (Z).
                // Pieces stretch a little so a whole number fill the curve.
                ("Size", Value::Vector3(Vector3::new(8.0, 1.0, 8.0))),
                ("CanCollide", Value::Bool(true)),
                ("CastShadow", Value::Bool(true)),
            ],
            ClassName::SplineScatter => vec![
                // The model files it places, separated by `;`. Click models
                // in the Assets panel while it's selected to add them.
                ("Models", Value::String(String::new())),
                // The same seed gives the same layout.
                ("Seed", Value::Number(1.0)),
                // Units between models along the curve.
                ("Spacing", Value::Number(8.0)),
                // On, it fills the inside of a Closed spline at Density.
                ("FillInside", Value::Bool(false)),
                // Models per 100 square units, inside.
                ("Density", Value::Number(1.0)),
                // Each is turned round its up a random number of degrees
                // between these, scaled between these, and moved up to
                // Offset units to either side of the curve.
                ("RotationRange", Value::Vector2(Vector2::new(0.0, 360.0))),
                ("ScaleRange", Value::Vector2(Vector2::new(1.0, 1.0))),
                ("Offset", Value::Number(0.0)),
                // On, each stands up from the surface below it; off, upright.
                ("AlignToSurface", Value::Bool(true)),
                // Surfaces steeper than this, in degrees, get none.
                ("MaxSlope", Value::Number(35.0)),
                ("CanCollide", Value::Bool(true)),
                // Where the trees taken away by hand in the Scene View grew
                // ("12,3 7.5,-1"), and the trees moved by hand ("5,1>7,3 45
                // 1 model.glb"): they stay so when it's made again
                // (`procedural::scatter`).
                ("RemovedSpots", Value::String(String::new())),
                ("MovedSpots", Value::String(String::new())),
            ],
            ClassName::Hedge => vec![
                // Privet (glossy oval leaves), Boxwood (tiny round ones) or
                // Yew (dark needles).
                ("Look", enum_item("HedgeLook", "Privet")),
                // How tall and how wide it's clipped, in units.
                ("Height", Value::Number(5.0)),
                ("Width", Value::Number(2.5)),
                // The same seed grows the same leaves.
                ("Seed", Value::Number(1.0)),
                // How long since it was clipped: 0 just now (flat, tight)
                // to 1 a season's growth (lumpy, with shoots standing out).
                ("Growth", Value::Number(0.3)),
                // How round the top's long edges are: 0 sharp to 1 a half
                // round top.
                ("Round", Value::Number(0.12)),
                ("CanCollide", Value::Bool(true)),
                ("CastShadow", Value::Bool(true)),
            ],
            ClassName::Sound => vec![
                ("SoundId", Value::String(String::new())),
                ("Volume", Value::Number(1.0)),
                ("Looped", Value::Bool(false)),
                // 1 is the file's own speed; 2 plays twice as fast and higher.
                ("PlaybackSpeed", Value::Number(1.0)),
                // True while it plays. Saved true, it plays when the game
                // starts; set false to pause and true to carry on.
                ("Playing", Value::Bool(false)),
                // Playback cursor in seconds; setting it seeks the sound.
                ("TimePosition", Value::Number(0.0)),
                // Total duration of the loaded audio clip in seconds (read-only in scripts).
                ("TimeLength", Value::Number(0.0)),
                // Off, the sound is the same in both ears, wherever it sits.
                ("Spatial", Value::Bool(false)),
                // On a sound that isn't Spatial, an outdoor ambience bed (wind,
                // birds, rain): heard whole out of doors; indoors it comes in
                // through the doors and windows, quieter, duller and from
                // their side (`sim::acoustics`).
                ("Outdoors", Value::Bool(false)),
                // Used when no ancestor Part, MeshPart or Terrain has a Position.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Full volume this close to the listener, in units. Silent at
                // RollOffMaxDistance. Ignored while Spatial is off.
                ("RollOffMinDistance", Value::Number(10.0)),
                ("RollOffMaxDistance", Value::Number(150.0)),
                // How it gets quieter between the two (`Enum.RollOffMode`,
                // roadmap G8): Inverse, Linear, LinearSquare or
                // InverseTapered.
                (
                    "RollOffMode",
                    Value::EnumItem(EnumItem {
                        enum_name: "RollOffMode".to_owned(),
                        item: "Inverse".to_owned(),
                    }),
                ),
                // The SoundGroup it plays through, or none for straight
                // out.
                ("SoundGroup", Value::Instance(None)),
                // Its words, shown at the bottom of the screen while a
                // player hears it (with captions on), and whether they're
                // speech or a sound effect (`Enum.CaptionKind`).
                ("Caption", Value::String(String::new())),
                (
                    "CaptionKind",
                    Value::EnumItem(EnumItem {
                        enum_name: "CaptionKind".to_owned(),
                        item: "Speech".to_owned(),
                    }),
                ),
            ],
            ClassName::SoundGroup => vec![
                // A multiplier, as Sound.Volume: 1 leaves what goes
                // through it as it is, 0 silences it.
                ("Volume", Value::Number(1.0)),
                // On, the default audio settings UI has a slider for it.
                ("UserAdjustable", Value::Bool(false)),
            ],
            ClassName::ReverbSoundEffect => sound_effect_properties([
                // Seconds the tail takes to die away.
                ("DecayTime", Value::Number(1.5)),
                // 0 is a few echoes, 1 a smooth wash; also how bright it stays.
                ("Density", Value::Number(1.0)),
                // Decibels of the sound as it is, and of the reverb.
                ("DryLevel", Value::Number(-6.0)),
                ("WetLevel", Value::Number(0.0)),
            ]),
            ClassName::EqualizerSoundEffect => sound_effect_properties([
                // Decibels for below MidRange's X, between, and above its Y.
                ("LowGain", Value::Number(0.0)),
                ("MidGain", Value::Number(0.0)),
                ("HighGain", Value::Number(0.0)),
                // The mids, in hertz: from X to Y.
                ("MidRange", Value::Vector2(Vector2::new(400.0, 4000.0))),
            ]),
            ClassName::CompressorSoundEffect => sound_effect_properties([
                // Decibels above which it turns the sound down,
                ("Threshold", Value::Number(-40.0)),
                // by this much: 4 lets through a quarter of what's above.
                ("Ratio", Value::Number(40.0)),
                // Seconds it takes to turn down, and back up.
                ("Attack", Value::Number(0.1)),
                ("Release", Value::Number(0.1)),
                // Decibels it turns everything back up by after.
                ("GainMakeup", Value::Number(0.0)),
            ]),
            ClassName::EchoSoundEffect => sound_effect_properties([
                // Seconds between repeats.
                ("Delay", Value::Number(1.0)),
                // Decibels each repeat is quieter by (as a negative number).
                ("Feedback", Value::Number(-3.0)),
                ("DryLevel", Value::Number(0.0)),
                ("WetLevel", Value::Number(0.0)),
            ]),
            // From 0 (clean) to 1 (fuzz).
            ClassName::DistortionSoundEffect => {
                sound_effect_properties([("Level", Value::Number(0.75))])
            }
            // How much higher: 2 is an octave up, 0.5 one down.
            ClassName::PitchShiftSoundEffect => {
                sound_effect_properties([("Octave", Value::Number(1.25))])
            }
            ClassName::LowPassSoundEffect => sound_effect_properties([
                // Hertz: what's above it fades away.
                ("Cutoff", Value::Number(1000.0)),
                // From 0 to 1: how much it rings at Cutoff.
                ("Resonance", Value::Number(0.0)),
            ]),
            ClassName::HighPassSoundEffect => sound_effect_properties([
                // Hertz: what's below it fades away.
                ("Cutoff", Value::Number(500.0)),
                ("Resonance", Value::Number(0.0)),
            ]),
            ClassName::Part
            | ClassName::NegateOperation
            | ClassName::Seat
            | ClassName::VehicleSeat
            | ClassName::DamageZone
            | ClassName::ReverbZone
            | ClassName::GraphicsVolume
            | ClassName::WeatherVolume
            | ClassName::WaterVolume
            | ClassName::SpawnLocation => {
                let material = Material::Plastic;
                let preset = material.preset();
                let mut properties = vec![
                    // Anchored parts stay put; unanchored ones fall and collide.
                    ("Anchored", Value::Bool(false)),
                    ("Shape", Value::PartType(PartType::Block)),
                    ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                    // Rotation in degrees around X, Y and Z, applied Z first, then X, then Y.
                    ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                    ("Size", Value::Vector3(Vector3::new(4.0, 1.0, 2.0))),
                    // Offset and angle of the part's pivot relative to its center
                    // (edited with the Pivot tool, as in Studio).
                    ("PivotOffset", Value::CFrame(CFrame::IDENTITY)),
                    ("Color", Value::Color3(Color3::new(0.64, 0.64, 0.64))),
                    ("Material", Value::Material(material)),
                    // A material file in the project, such as
                    // "assets/materials/brick.material.json", drawn in place
                    // of Material (Color still tints it). Empty for none.
                    ("MaterialVariant", Value::String(String::new())),
                    // On, a plain Plastic part is drawn in the prototype grid
                    // texture while editing, as a reference to build by. It
                    // never shows in Play or in a built game.
                    ("BlueprintTexture", Value::Bool(false)),
                    ("Metalness", Value::Number(preset.metalness)),
                    ("Roughness", Value::Number(preset.roughness)),
                    // Off, the part casts no sun shadow (it's still shaded).
                    ("CastShadow", Value::Bool(true)),
                    // Whether rain and snow reach its surface: Auto as the
                    // sky over it says, Interior never, Exterior always.
                    ("WeatherSurface", weather_surface()),
                    // Units up from the ground over which a Terrain it
                    // stands in blends its own look over it, so a rock or
                    // a wall seems to grow out of the ground. 0 blends
                    // nothing.
                    ("TerrainBlend", Value::Number(0.0)),
                    // 0 is as solid as the material, 1 invisible.
                    ("Transparency", Value::Number(0.0)),
                    // Off, other parts pass through it (it still fires Touched).
                    ("CanCollide", Value::Bool(true)),
                    // On, the Workspace's GlobalWind pushes the part (if
                    // it isn't anchored).
                    ("WindAffected", Value::Bool(false)),
                    // The part glows in EmissiveColor, Emission times as
                    // brightly as a plain white surface. 0 is no glow.
                    ("EmissiveColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                    ("Emission", Value::Number(0.0)),
                    // Units one copy of a SurfaceAppearance's textures covers.
                    // 0 leaves the shape's own texture coordinates unscaled.
                    ("TileSize", Value::Number(8.0)),
                    // Degrees its textures are turned (whichever it shows:
                    // its material's, a MaterialVariant's or a
                    // SurfaceAppearance's), on top of their own turn.
                    ("TextureRotation", Value::Number(0.0)),
                    // Units its textures are slid along their own U and V,
                    // after the turn, so pieces laid side by side can line
                    // theirs up (a floor plan's floor does).
                    ("TextureOffset", Value::Vector2(Vector2::new(0.0, 0.0))),
                ];
                properties.extend(collision_properties());
                properties.extend(body_properties());
                if matches!(
                    self,
                    ClassName::DamageZone
                        | ClassName::ReverbZone
                        | ClassName::GraphicsVolume
                        | ClassName::WeatherVolume
                        | ClassName::WaterVolume
                ) {
                    // A box to be in, not a surface the weather lands on.
                    properties
                        .retain(|(name, _)| !matches!(*name, "WeatherSurface" | "TerrainBlend"));
                }
                if self == ClassName::NegateOperation {
                    // Negated from a MeshPart or a union: the model it's
                    // drawn and cut as (`csg::negated_model`), in place of
                    // its Shape. Empty for a negated Part.
                    properties.push(("MeshId", Value::String(String::new())));
                }
                if self.is_seat() {
                    properties.extend([
                        // The character controller sitting on it, or none.
                        // Read-only for scripts: `seat:Sit(controller)` sits one.
                        ("Occupant", Value::Instance(None)),
                        // On, touching it doesn't sit anyone; `Sit` still does.
                        ("Disabled", Value::Bool(false)),
                        // An Attachment where the character's feet go, or
                        // none for the middle of the top face.
                        ("SeatOffset", Value::Instance(None)),
                    ]);
                }
                if self == ClassName::DamageZone {
                    // Something to walk into, not onto, and see into.
                    for (name, value) in [
                        ("Anchored", Value::Bool(true)),
                        ("CanCollide", Value::Bool(false)),
                        ("Transparency", Value::Number(0.5)),
                        ("Color", Value::Color3(Color3::new(0.85, 0.2, 0.15))),
                        ("CastShadow", Value::Bool(false)),
                    ] {
                        if let Some(slot) = properties.iter_mut().find(|(n, _)| *n == name) {
                            slot.1 = value;
                        }
                    }
                    // Health a second taken from each Health inside it.
                    properties.push(("DamagePerSecond", Value::Number(10.0)));
                }
                if self == ClassName::ReverbZone {
                    // Something to walk into, not onto, and see into.
                    for (name, value) in [
                        ("Anchored", Value::Bool(true)),
                        ("CanCollide", Value::Bool(false)),
                        ("Transparency", Value::Number(0.8)),
                        ("Color", Value::Color3(Color3::new(0.35, 0.55, 0.95))),
                        ("CastShadow", Value::Bool(false)),
                        ("Size", Value::Vector3(Vector3::new(20.0, 12.0, 20.0))),
                    ] {
                        if let Some(slot) = properties.iter_mut().find(|(n, _)| *n == name) {
                            slot.1 = value;
                        }
                    }
                    properties.extend([
                        // The room it sounds like (`Enum.ReverbType`).
                        (
                            "ReverbType",
                            Value::EnumItem(EnumItem {
                                enum_name: "ReverbType".to_owned(),
                                item: "Room".to_owned(),
                            }),
                        ),
                        // Seconds the reverb takes to blend in on entering,
                        // and out on leaving.
                        ("FadeTime", Value::Number(1.0)),
                    ]);
                }
                if self == ClassName::GraphicsVolume {
                    // Something to walk into and not see: the look it
                    // gives is what shows.
                    for (name, value) in [
                        ("Anchored", Value::Bool(true)),
                        ("CanCollide", Value::Bool(false)),
                        ("CanQuery", Value::Bool(false)),
                        ("Transparency", Value::Number(1.0)),
                        ("Color", Value::Color3(Color3::new(0.6, 0.45, 0.95))),
                        ("CastShadow", Value::Bool(false)),
                        ("Size", Value::Vector3(Vector3::new(20.0, 12.0, 20.0))),
                    ] {
                        if let Some(slot) = properties.iter_mut().find(|(n, _)| *n == name) {
                            slot.1 = value;
                        }
                    }
                    properties.extend([
                        // Off, it changes nothing.
                        ("Enabled", Value::Bool(true)),
                        // Units outside its faces over which its look fades
                        // in as the camera comes closer. Inside, it's whole.
                        ("BlendDistance", Value::Number(5.0)),
                        // Where volumes overlap, the higher one wins; equal
                        // ones follow Explorer order, the later winning.
                        ("Priority", Value::Number(0.0)),
                    ]);
                }
                if self == ClassName::WeatherVolume {
                    // Something to walk into and not see: the weather it
                    // keeps out (or lets in) is what shows.
                    for (name, value) in [
                        ("Anchored", Value::Bool(true)),
                        ("CanCollide", Value::Bool(false)),
                        ("CanQuery", Value::Bool(false)),
                        ("Transparency", Value::Number(1.0)),
                        ("Color", Value::Color3(Color3::new(0.35, 0.75, 0.9))),
                        ("CastShadow", Value::Bool(false)),
                        ("Size", Value::Vector3(Vector3::new(20.0, 12.0, 20.0))),
                    ] {
                        if let Some(slot) = properties.iter_mut().find(|(n, _)| *n == name) {
                            slot.1 = value;
                        }
                    }
                    // The defaults make a shelter: no drops, dry, no snow.
                    properties.extend([
                        // Off, it changes nothing.
                        ("Enabled", Value::Bool(true)),
                        // Whether rain and snow fall inside it: false keeps
                        // them out even under open sky, true lets them in
                        // even under a roof.
                        ("Precipitation", Value::Bool(false)),
                        // How much of the world's snow lies inside, from 0
                        // (none) through 1 (as outside) to 2 (twice as deep).
                        ("Snow", Value::Number(0.0)),
                        // How much of the world's wetness is inside, from 0
                        // (dry) through 1 (as outside) to 2.
                        ("Wetness", Value::Number(0.0)),
                        // Units over which its effect fades across its
                        // faces, half outside and half inside them.
                        ("BlendDistance", Value::Number(1.0)),
                        // Where volumes overlap, the higher one wins; equal
                        // ones follow Explorer order, the later winning.
                        ("Priority", Value::Number(0.0)),
                    ]);
                }
                if self == ClassName::WaterVolume {
                    // A pool to wade into: drawn as water on its top face,
                    // nothing to bump into or click.
                    for (name, value) in [
                        ("Anchored", Value::Bool(true)),
                        ("CanCollide", Value::Bool(false)),
                        ("CanQuery", Value::Bool(false)),
                        ("CastShadow", Value::Bool(false)),
                        // Tints what's seen through the water.
                        ("Color", Value::Color3(Color3::new(0.85, 0.97, 1.0))),
                        ("Size", Value::Vector3(Vector3::new(32.0, 8.0, 32.0))),
                    ] {
                        if let Some(slot) = properties.iter_mut().find(|(n, _)| *n == name) {
                            slot.1 = value;
                        }
                    }
                    properties.push(("Enabled", Value::Bool(true)));
                    properties.extend(water_look_properties());
                    properties.extend(water_physics_properties());
                    properties.push((
                        // Where waters overlap, the higher one wins, then the
                        // higher surface. A Terrain's water is 0.
                        "Priority",
                        Value::Number(0.0),
                    ));
                }
                if self == ClassName::SpawnLocation {
                    // A pad to stand on.
                    for (name, value) in [
                        ("Anchored", Value::Bool(true)),
                        ("Size", Value::Vector3(Vector3::new(12.0, 1.0, 12.0))),
                    ] {
                        if let Some(slot) = properties.iter_mut().find(|(n, _)| *n == name) {
                            slot.1 = value;
                        }
                    }
                    properties.extend([
                        // Off, nobody spawns here.
                        ("Enabled", Value::Bool(true)),
                        // On, players on any team (or none) spawn here, when
                        // their team has no SpawnLocation of its own.
                        ("Neutral", Value::Bool(true)),
                        // The Team whose players spawn here, by its
                        // TeamColor, while `Neutral` is off.
                        ("TeamColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                        // Seconds a ForceField keeps a character spawned
                        // here from harm; 0 for none.
                        ("Duration", Value::Number(10.0)),
                    ]);
                }
                if self == ClassName::VehicleSeat {
                    properties.extend([
                        // Units a second the wheels stop pushing at.
                        ("MaxSpeed", Value::Number(60.0)),
                        // How hard the driven wheels push at full throttle:
                        // units a second squared on flat ground, whatever
                        // the car weighs.
                        ("Torque", Value::Number(80.0)),
                        // Degrees a second the steering wheels turn.
                        ("TurnSpeed", Value::Number(120.0)),
                        // Degrees the steering wheels turn at full lock.
                        ("SteerAngle", Value::Number(30.0)),
                        // -1 (reverse) to 1 (forward). The Move action
                        // sets it while someone sits here; scripts may too.
                        ("Throttle", Value::Number(0.0)),
                        // -1 (left) to 1 (right), set like `Throttle`.
                        ("Steer", Value::Number(0.0)),
                        // On, the braking wheels hold the car still.
                        ("HandBrake", Value::Bool(false)),
                        // A name from `vehicle_preset::VEHICLE_PRESETS`;
                        // a new one writes the properties below and the
                        // four above. Classic is these defaults.
                        ("VehiclePreset", Value::String("Classic".to_owned())),
                        // Forward gears of the automatic gearbox; 0 for
                        // none (one steady push, as cars always had).
                        ("Gears", Value::Number(0.0)),
                        // The engine's speed at rest and its most, for the
                        // gearbox and for `Rpm`.
                        ("IdleRpm", Value::Number(800.0)),
                        ("RedlineRpm", Value::Number(6000.0)),
                        // 0 (both steering wheels turn alike) to 1 (the
                        // inside one turns tighter, round one point).
                        ("Ackermann", Value::Number(0.0)),
                        // How much of SteerAngle is left at MaxSpeed.
                        ("SteerAtSpeed", Value::Number(1.0)),
                        // How hard each axle's anti-roll bar keeps the car
                        // level in a turn, like SuspensionStiffness.
                        ("AntiRoll", Value::Number(0.0)),
                        // How much the tyres' sideways grip leans the car
                        // in a turn: 1 as much as it would, 0.1 barely.
                        ("BodyRoll", Value::Number(0.1)),
                        // Units a second squared the brakes slow the car
                        // when Throttle is against the way it rolls; 0 and
                        // Throttle pushes back instead.
                        ("BrakeStrength", Value::Number(0.0)),
                        // A part alone in its body (unwelded, as a
                        // WheelPart is) that physics turns round its own Z
                        // as the car steers, SteeringRatio times as far
                        // as the steering wheels turn: the steering wheel
                        // in the cabin. None for none.
                        ("SteeringWheel", Value::Instance(None)),
                        ("SteeringRatio", Value::Number(14.0)),
                        // Written by physics every frame (read-only to
                        // scripts): units a second forward (negative
                        // backward), the gear (-1 reverse, 0 none) and the
                        // engine's speed.
                        ("Speed", Value::Number(0.0)),
                        ("Gear", Value::Number(0.0)),
                        ("Rpm", Value::Number(0.0)),
                    ]);
                }
                properties
            }
            ClassName::MeshPart => {
                let mut properties = vec![
                    ("Anchored", Value::Bool(false)),
                    // The model's file, relative to the project folder, such as
                    // "assets/models/chair.glb". Empty means no model yet.
                    ("MeshId", Value::String(String::new())),
                    // A material file drawn in place of the model's materials.
                    // Empty for none.
                    ("MaterialVariant", Value::String(String::new())),
                    // Degrees its textures are turned, on top of their own
                    // turn: for tiling ones (a MaterialVariant's, a
                    // SurfaceAppearance's), as a model's own unwrapped
                    // texture only fits it unturned.
                    ("TextureRotation", Value::Number(0.0)),
                    ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                    ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                    // The model is stretched so its bounding box is this size.
                    ("Size", Value::Vector3(Vector3::new(2.0, 2.0, 2.0))),
                    ("PivotOffset", Value::CFrame(CFrame::IDENTITY)),
                    ("CastShadow", Value::Bool(true)),
                    ("WeatherSurface", weather_surface()),
                    ("TerrainBlend", Value::Number(0.0)),
                    ("Transparency", Value::Number(0.0)),
                    // How much farther it keeps its model's finer levels of
                    // detail: 2 keeps each twice as far (weapons POC E6).
                    ("DetailScale", Value::Number(1.0)),
                    // How far from the camera it's still drawn, in units,
                    // fading out over the last tenth: 0 at any distance.
                    ("DrawDistance", Value::Number(0.0)),
                    ("CanCollide", Value::Bool(true)),
                    ("WindAffected", Value::Bool(false)),
                    // What it collides as: Default is the model's own
                    // collision pieces (`_COL` objects) when it has any,
                    // else its hull (R15.2).
                    ("CollisionFidelity", collision_fidelity("Default")),
                ];
                properties.extend(collision_properties());
                properties.extend(body_properties());
                properties
            }
            ClassName::UnionOperation => {
                let mut properties = vec![
                    ("Anchored", Value::Bool(false)),
                    // The combined solid's model, saved by the editor in
                    // assets/models (a `.union.glb`).
                    ("MeshId", Value::String(String::new())),
                    ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                    ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                    // The model is stretched so its bounding box is this size.
                    ("Size", Value::Vector3(Vector3::new(2.0, 2.0, 2.0))),
                    ("PivotOffset", Value::CFrame(CFrame::IDENTITY)),
                    // On, the whole solid is drawn in Color; off, each face
                    // keeps the color and material of the part it came from.
                    ("UsePartColor", Value::Bool(false)),
                    ("Color", Value::Color3(Color3::new(0.64, 0.64, 0.64))),
                    // What it collides as: its box, the convex hull of its
                    // corners, or convex pieces that follow its hollows
                    // (doorways, craters).
                    ("CollisionFidelity", collision_fidelity("Hull")),
                    ("CastShadow", Value::Bool(true)),
                    ("WeatherSurface", weather_surface()),
                    ("TerrainBlend", Value::Number(0.0)),
                    ("Transparency", Value::Number(0.0)),
                    ("CanCollide", Value::Bool(true)),
                    ("WindAffected", Value::Bool(false)),
                ];
                properties.extend(collision_properties());
                properties.extend(body_properties());
                properties
            }
            ClassName::GroupedParts => vec![
                // Where the MeshPart these parts were grouped into was, and
                // its size, when it was grouped. Ungroup Mesh moves, turns
                // and stretches the parts as the MeshPart has been since.
                ("Origin", Value::CFrame(CFrame::IDENTITY)),
                ("OriginSize", Value::Vector3(Vector3::new(1.0, 1.0, 1.0))),
            ],
            ClassName::Terrain => vec![
                // The middle of the terrain's footprint, at the bottom of its
                // height range.
                ("Position", Value::Vector3(Vector3::new(0.0, -32.0, 0.0))),
                // Units along X, the full height range, and units along Z.
                ("Size", Value::Vector3(Vector3::new(512.0, 128.0, 512.0))),
                ("CastShadow", Value::Bool(true)),
                ("CanCollide", Value::Bool(true)),
                // The folder its heights and paint are saved in, relative to
                // the project, such as "assets/terrain/Terrain". The editor
                // picks one.
                ("DataFolder", Value::String(String::new())),
                // Water (LE4): with `Water` on, the hollows below
                // `WaterLevel` (world Y) are flooded, with waves, foam and
                // reflections (`docs/terrain.md`).
                ("Water", Value::Bool(false)),
                ("WaterLevel", Value::Number(0.0)),
            ]
            .into_iter()
            .chain(water_look_properties())
            // What its flood and painted water do to what's in them
            // (advanced physics AP1, `docs/architecture/water.md`).
            .chain(water_physics_properties())
            .collect(),
            ClassName::SurfacePaint => vec![
                ("Enabled", Value::Bool(true)),
                // Texels a unit the paint is kept at (2 to 64): 16 is a
                // texel about 6 cm across. Changing it keeps what's painted
                // where it is, finer or coarser.
                (
                    "Detail",
                    Value::Number(crate::surface_paint::DEFAULT_DETAIL.into()),
                ),
                // Where each PaintLayer shows (`surface_paint::PaintMask`'s
                // text). The brush and scripts write it; empty is none.
                ("Data", Value::String(String::new())),
            ],
            ClassName::PaintLayer => paint_layer_properties(),
            ClassName::TerrainLayer => vec![
                // The material: a tint, the texture maps (files relative to
                // the project, empty for none) and how they're read, as on a
                // SurfaceAppearance.
                ("Color", Value::Color3(Color3::new(0.45, 0.6, 0.3))),
                ("ColorMap", Value::String(String::new())),
                ("NormalMap", Value::String(String::new())),
                ("RoughnessMap", Value::String(String::new())),
                ("MetalnessMap", Value::String(String::new())),
                ("AmbientOcclusionMap", Value::String(String::new())),
                // Light means high: where layers meet, the higher one's
                // bumps show through (stones poking out of sand).
                ("HeightMap", Value::String(String::new())),
                ("Metalness", Value::Number(0.0)),
                ("Roughness", Value::Number(0.9)),
                ("NormalStrength", Value::Number(1.0)),
                ("NormalMapDirectX", Value::Bool(false)),
                // Which channel of each map holds its value, so one
                // channel-packed texture (such as an ORM map) can fill several.
                (
                    "RoughnessChannel",
                    Value::TextureChannel(TextureChannel::Red),
                ),
                ("InvertRoughness", Value::Bool(false)),
                (
                    "MetalnessChannel",
                    Value::TextureChannel(TextureChannel::Red),
                ),
                (
                    "AmbientOcclusionChannel",
                    Value::TextureChannel(TextureChannel::Red),
                ),
                // Units one copy of the textures covers, and its turn in degrees.
                ("TileSize", Value::Number(8.0)),
                ("TextureRotation", Value::Number(0.0)),
                // Projects the textures from the side too, so cliffs don't stretch them.
                ("Triplanar", Value::Bool(false)),
                // 0 to 1: mixes in a larger, turned copy so repeats show less.
                ("AntiTiling", Value::Number(0.65)),
                // 0 to 1: its colour and roughness drift in large patches,
                // so a field isn't one flat tone.
                ("MacroVariation", Value::Number(0.3)),
                // Units above the nearest water the ground stays damp: darker,
                // then glossy wet mud at the waterline. 0 keeps it dry.
                ("ShoreWetness", Value::Number(0.0)),
                // Tints it under water (algae, silt); white leaves it as it is.
                ("SubmergedColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                // 0 to 1: how sharply layers meet where it has a HeightMap.
                ("HeightBlend", Value::Number(0.5)),
                // Units its HeightMap's darkest sits below its lightest, seen
                // as depth (parallax occlusion mapping); 0 keeps it flat.
                ("ParallaxDepth", Value::Number(0.0)),
                // Wind ripples drawn over its maps (sand, snow, a beach): 0
                // to 1 how deep (0 none); RippleScale units from crest to
                // crest; RippleDirection the degrees the wind blew toward
                // (0 +X, 90 +Z), which the Workspace's GlobalWind takes over
                // while it blows unless RippleFollowWind is off; 0 to 1 how
                // broken up, bent and forking; none steeper than
                // RippleMaxSlope degrees.
                ("RippleStrength", Value::Number(0.0)),
                ("RippleScale", Value::Number(0.4)),
                ("RippleDirection", Value::Number(0.0)),
                ("RippleFollowWind", Value::Bool(true)),
                ("RippleBreakup", Value::Number(0.5)),
                ("RippleMaxSlope", Value::Number(28.0)),
                // The automatic rule: where this layer covers the layers
                // before it. Heights are units above the terrain's bottom,
                // slopes degrees from flat. The fades soften each edge.
                ("AutoEnabled", Value::Bool(false)),
                ("MinHeight", Value::Number(0.0)),
                ("MaxHeight", Value::Number(10000.0)),
                ("HeightFade", Value::Number(4.0)),
                ("MinSlope", Value::Number(0.0)),
                ("MaxSlope", Value::Number(90.0)),
                ("SlopeFade", Value::Number(5.0)),
                // Units from the terrain's water across the ground (its
                // flood and painted water; 0 in it), fading over
                // WaterDistanceFade: a Max keeps it to the water (mud along
                // a lake's bank), a Min keeps it back (rock off the shore).
                // 0 and 10000 cover anywhere.
                ("MinWaterDistance", Value::Number(0.0)),
                ("MaxWaterDistance", Value::Number(10000.0)),
                ("WaterDistanceFade", Value::Number(2.0)),
                // 0 to 1: how fully it covers where the rule holds.
                ("RuleStrength", Value::Number(1.0)),
                // 0 to 1: breaks the rule's edges up with noise NoiseScale units across.
                ("RuleNoise", Value::Number(0.3)),
                ("NoiseScale", Value::Number(24.0)),
            ],
            ClassName::ScatterRule => vec![
                ("Enabled", Value::Bool(true)),
                // What it places, separated by `;`: model files such as
                // "assets/models/tree.glb", or built-in plants and props as
                // "plant:Tree" and "prop:Crate". Each spot picks one.
                ("Models", Value::String(String::new())),
                // The same seed, terrain and settings give the same layout.
                ("Seed", Value::Number(1.0)),
                // About how far apart two of its spots are, in units, and
                // how many it places per 100 square units (at most one per
                // Spacing by Spacing square).
                ("Spacing", Value::Number(8.0)),
                ("Density", Value::Number(1.0)),
                // Where it places: heights are units above the terrain's
                // bottom and slopes degrees from flat, as on a
                // TerrainLayer. The fades soften each edge.
                ("MinHeight", Value::Number(0.0)),
                ("MaxHeight", Value::Number(10000.0)),
                ("HeightFade", Value::Number(4.0)),
                ("MinSlope", Value::Number(0.0)),
                ("MaxSlope", Value::Number(35.0)),
                ("SlopeFade", Value::Number(5.0)),
                // Only on ground this TerrainLayer (by name) covers at least
                // LayerThreshold of. Empty for any ground.
                ("Layer", Value::String(String::new())),
                ("LayerThreshold", Value::Number(0.5)),
                // 0 to 1: gathers it into clumps ClumpSize units across.
                ("Clumping", Value::Number(0.0)),
                ("ClumpSize", Value::Number(48.0)),
                // 0 to 1: how far each spot strays from an even grid, as a
                // share of Spacing. 1 leaves no rows to see.
                ("Randomness", Value::Number(0.8)),
                // Units it keeps from what the rules before it placed.
                ("AvoidRadius", Value::Number(0.0)),
                // Units round what the rules before it placed that it
                // keeps within (pebbles round a tuft); 0 for anywhere.
                ("GatherRadius", Value::Number(0.0)),
                // The rule above it (by name) AvoidRadius keeps clear of and
                // GatherRadius gathers round; empty for every rule above it.
                ("AvoidRule", Value::String(String::new())),
                ("GatherRule", Value::String(String::new())),
                // Whether it may stand under the terrain's water.
                ("Underwater", Value::Bool(false)),
                // Whether it floats: it places only on water (the
                // terrain's or painted), on the surface, such as duckweed.
                ("Floats", Value::Bool(false)),
                // Units from a water's edge, either side, that it keeps
                // within (reeds round a pond); 0 for anywhere.
                ("ShoreWidth", Value::Number(0.0)),
                // Each is turned round its up a random number of degrees
                // between these and scaled between these.
                ("RotationRange", Value::Vector2(Vector2::new(0.0, 360.0))),
                ("ScaleRange", Value::Vector2(Vector2::new(0.85, 1.15))),
                // Whether parts and characters bump into what it places.
                ("CanCollide", Value::Bool(false)),
                // Whether what it places casts a shadow (in the shadow maps
                // and ray traced). Off for ground cover too small for its
                // shadow to show: contact shadows still ground it.
                ("CastShadow", Value::Bool(true)),
                // 0 to 1: how far what it places leans with the slope (0
                // stands straight up, 1 square to the ground), and units
                // it sinks into the ground at scale 1.
                ("AlignToSlope", Value::Number(0.0)),
                ("SinkDepth", Value::Number(0.0)),
                // Whether it keeps off anchored, colliding parts standing
                // on or near the ground, and how many units past them.
                ("AvoidParts", Value::Bool(true)),
                ("PartMargin", Value::Number(1.0)),
            ],
            ClassName::Biome => vec![
                ("Enabled", Value::Bool(true)),
                // The TerrainLayer (by name) that covers its ground. Painting
                // that layer paints the biome too. Empty for none.
                ("GroundLayer", Value::String(String::new())),
                // Whether it also covers, by itself, wherever the conditions
                // below hold; off, it's only where its ground is painted.
                ("AutoEnabled", Value::Bool(true)),
                // Heights are units above the terrain's bottom and slopes
                // degrees from flat, as on a TerrainLayer.
                ("MinHeight", Value::Number(0.0)),
                ("MaxHeight", Value::Number(10000.0)),
                ("HeightFade", Value::Number(8.0)),
                ("MinSlope", Value::Number(0.0)),
                ("MaxSlope", Value::Number(90.0)),
                ("SlopeFade", Value::Number(5.0)),
                // Moisture is noise from 0 (dry) to 1 (wet), one patch
                // about MoistureScale units across, the same for every
                // biome with the same scale.
                ("MinMoisture", Value::Number(0.0)),
                ("MaxMoisture", Value::Number(1.0)),
                ("MoistureFade", Value::Number(0.1)),
                ("MoistureScale", Value::Number(400.0)),
                // 0 to 1: breaks its edges up with noise NoiseScale units across.
                ("EdgeNoise", Value::Number(0.3)),
                ("NoiseScale", Value::Number(48.0)),
                // A second TerrainLayer (by name) laid in patches over
                // PatchAmount (0 to 1) of its automatic ground, each about
                // PatchScale units across. Empty or 0: none.
                ("PatchLayer", Value::String(String::new())),
                ("PatchAmount", Value::Number(0.0)),
                ("PatchScale", Value::Number(10.0)),
            ],
            ClassName::GrassLayer => vec![
                ("Enabled", Value::Bool(true)),
                // A tuft's height and a blade's width at its foot, in
                // units, and tufts a square unit where it grows fully.
                ("BladeHeight", Value::Number(1.4)),
                ("BladeWidth", Value::Number(0.045)),
                ("Density", Value::Number(12.0)),
                // 0 to 1: gathers it into thick patches with bare ground
                // between, ClumpSize units across.
                ("Clumping", Value::Number(0.45)),
                ("ClumpSize", Value::Number(6.0)),
                // 0 to 1: how far blades lean out, and how much they bend over.
                ("Lean", Value::Number(0.45)),
                ("Curvature", Value::Number(0.5)),
                // How far it gives in the wind: 1 is grass, 0 still.
                ("WindResponse", Value::Number(1.0)),
                ("RootColor", Value::Color3(Color3::new(0.16, 0.22, 0.08))),
                ("TipColor", Value::Color3(Color3::new(0.42, 0.52, 0.2))),
                // Dead and dry blades' colour.
                ("DryColor", Value::Color3(Color3::new(0.66, 0.58, 0.4))),
                // How strong its colours are (1 as picked, 0 grey; the dry
                // and flower colours change less), a little under by
                // default so grass sits with the rest of a scene, and how
                // bright (1 as picked).
                ("Saturation", Value::Number(0.85)),
                ("Brightness", Value::Number(1.0)),
                // 0 to 1: how much each patch's tone and hue drift.
                ("ColorVariation", Value::Number(0.5)),
                // 0 to 1: how much of it has dried (dead blades, browned
                // tips), more in some patches than others.
                ("Dryness", Value::Number(0.15)),
                // 0 to 1: how much light comes through a blade.
                ("Translucency", Value::Number(0.35)),
                // 0 to 1 each: shares of the tufts that are broadleaf weeds
                // (rosettes, docks, clover), flowers, seed heads and dead
                // brush, each gathered in patches of its own.
                ("Weeds", Value::Number(0.08)),
                ("Flowers", Value::Number(0.04)),
                ("SeedHeads", Value::Number(0.04)),
                ("DeadBrush", Value::Number(0.04)),
                // The flowers that aren't white or yellow.
                ("FlowerColor", Value::Color3(Color3::new(0.55, 0.38, 0.72))),
                // Where it's mown to a lawn: whether the mower's passes
                // show as stripes, and which way they run (degrees from X).
                ("MowingStripes", Value::Bool(false)),
                ("StripeAngle", Value::Number(0.0)),
                // Only on ground this TerrainLayer (by name) covers at least
                // LayerThreshold of, thinning out below it. Empty for any ground.
                ("Layer", Value::String(String::new())),
                ("LayerThreshold", Value::Number(0.3)),
                // Steeper than MaxSlope degrees, it thins out over SlopeFade.
                ("MaxSlope", Value::Number(40.0)),
                ("SlopeFade", Value::Number(8.0)),
                // Whether it grows under the terrain's water.
                ("Underwater", Value::Bool(false)),
                // 0: it grows over the whole terrain (by the rules above).
                // 1 to 8: only where the Grass brush painted it, in the
                // terrain's painted grass slot of that number.
                ("PaintSlot", Value::Number(0.0)),
                // The farthest it's drawn, in units.
                ("MaxDistance", Value::Number(200.0)),
                // The same seed gives the same layout.
                ("Seed", Value::Number(1.0)),
            ],
            ClassName::TerrainPath => vec![
                ("Enabled", Value::Bool(true)),
                // Units across its strip, and units past each edge over
                // which Apply's flattening and paint blend into the ground.
                ("Width", Value::Number(8.0)),
                ("Falloff", Value::Number(4.0)),
                // Whether Apply levels the strip to the curve's height.
                ("Flatten", Value::Bool(true)),
                // The TerrainLayer (by name) Apply paints the strip with.
                // Empty paints nothing.
                ("Layer", Value::String(String::new())),
                // The TerrainLayer (by name) Apply paints its shoulders
                // with, from each edge out over Falloff. Empty paints none.
                ("ShoulderLayer", Value::String(String::new())),
                // 0 to 1: breaks the paint's outer edge up with noise
                // NoiseScale units across, so it isn't a clean line.
                ("EdgeNoise", Value::Number(0.5)),
                ("NoiseScale", Value::Number(10.0)),
                // Whether scatter rules keep off the strip (and Apply
                // takes painted foliage off it), how many units past its
                // edges they keep, and over how many more they thin out.
                ("ClearScatter", Value::Bool(true)),
                ("ClearMargin", Value::Number(1.0)),
                ("ClearFalloff", Value::Number(4.0)),
                // Route's steepest climb, in degrees.
                ("MaxGrade", Value::Number(8.0)),
                // What it lays on the ground (roads and paths): None (the
                // ground's own paint only), Asphalt or Concrete, `Width`
                // wide. A material file drawn on it instead, "" for none.
                ("Surface", enum_item("TerrainPathSurface", "None")),
                ("SurfaceMaterialVariant", Value::String(String::new())),
                // On, it's a roundabout's ring: traffic coming in gives
                // way to it at a dashed line, whatever their sizes.
                ("Roundabout", Value::Bool(false)),
                // On, a paved road with curbs has cast-iron manhole covers
                // down its lanes, about every 100 m.
                ("Manholes", Value::Bool(true)),
                // On, a paved road with curbs has storm drains in its
                // curbs: an iron curb box with an opening and a grate in
                // the gutter, at each low end and about every 90 m.
                ("StormDrains", Value::Bool(true)),
                // Paint down the middle (None, Dashed, Solid or
                // DoubleSolid) in CenterLineColor, white lines between
                // lanes going the same way (LanesEachWay), and solid white
                // lines along its edges.
                ("CenterLine", enum_item("TerrainPathLine", "None")),
                (
                    "CenterLineColor",
                    Value::Color3(Color3::new(0.93, 0.74, 0.12)),
                ),
                ("LanesEachWay", Value::Number(1.0)),
                ("EdgeLines", Value::Bool(false)),
                // Changes to those lines one by one and stretch by stretch
                // (procedural `lane_lines`): `;` between changes, each
                // `Line [from-to]: [Style] [Colour] [Wear N]`, such as
                // "Center 1.5-3: DoubleSolid". Empty: as the settings say.
                ("LineMarkings", Value::String(String::new())),
                // A concrete curb and gutter along each edge, CurbHeight
                // units tall, and a sidewalk SidewalkWidth wide behind it
                // (0 for none).
                ("Curbs", Value::Bool(false)),
                ("CurbHeight", Value::Number(0.45)),
                ("SidewalkWidth", Value::Number(0.0)),
                // On, zebra crossings are painted across it where it meets
                // a bigger road.
                ("Crosswalks", Value::Bool(false)),
                // On, a stop line is painted across its lanes where it
                // stops at a junction (with a centre line).
                ("StopLines", Value::Bool(true)),
                // What it puts up where it meets a bigger road (None, Yield,
                // Stop, AllWayStop or Signals): a junction gets the more of
                // what its two roads ask for.
                (
                    "JunctionControl",
                    enum_item("TerrainPathJunctionControl", "None"),
                ),
                // Its name on the street name signs over the signals where
                // it's crossed (when empty, its Spline's name, once renamed).
                ("StreetName", Value::String(String::new())),
                // A planting strip Verge units wide between the curb and
                // the sidewalk (only with a sidewalk): Grass (the ground),
                // Mulch or Pavers; street trees (StreetTree: Maple, Oak,
                // Birch or Poplar) every TreeGrateSpacing units in it (0
                // for none), in a paver strip each in a cast iron grate,
                // Square or Round (TreeGrateShape), and with StripBenches
                // benches between them; and, on, curb ramps with yellow
                // tactile pads at its curbed corners.
                ("Verge", Value::Number(0.0)),
                ("VergeSurface", enum_item("TerrainPathVerge", "Grass")),
                ("TreeGrateSpacing", Value::Number(0.0)),
                (
                    "TreeGrateShape",
                    enum_item("TerrainPathTreeGrate", "Square"),
                ),
                ("StreetTree", enum_item("TerrainPathStreetTree", "Maple")),
                ("StripBenches", Value::Bool(true)),
                ("CurbRamps", Value::Bool(true)),
                // A boardwalk's (Surface Planks) edges: None, Posts (low
                // posts over an edge board) or Railing (a 1.07 m guard),
                // RailingPostSpacing units between their posts; and
                // PlankGap units between its boards.
                (
                    "BoardwalkRailing",
                    enum_item("TerrainPathBoardwalkRailing", "None"),
                ),
                ("RailingPostSpacing", Value::Number(5.0)),
                ("PlankGap", Value::Number(0.05)),
                // A path people walk (a footpath, trail or concrete path)
                // lays steps where it climbs steeper than 1 in 7. Off here,
                // so a path saved before steps came keeps its plain slope;
                // the Footpath, Trail and Concrete Path presets turn it on.
                ("HillSteps", Value::Bool(false)),
                // What holds a painted path's edges: None (its paint's own
                // edge), Steel, Timber or Concrete edging.
                ("PathEdging", enum_item("TerrainPathEdging", "None")),
                // Bike lanes along each edge (bikeways): None, Painted (a
                // 1.5 m lane behind a solid line) or Buffered (and a
                // hatched 600 mm buffer); BikeLaneGreen paints them green;
                // BikeLaneJunctions carries them on through junctions,
                // dotted (dashed green too when green).
                ("BikeLanes", enum_item("TerrainPathBikeLane", "None")),
                ("BikeLaneGreen", Value::Bool(false)),
                ("BikeLaneJunctions", Value::Bool(true)),
                // What stands in a Buffered lane's buffer: None,
                // FlexPosts, Armadillos or CurbBlocks.
                (
                    "BikeLaneSeparator",
                    enum_item("TerrainPathBikeSeparator", "None"),
                ),
                // 0 to 1: how worn it is. Above 0 it lays wear decals:
                // cracks, patches, tyre marks and stains on asphalt,
                // gravel and leaves against curbs, a worn dirt trail down
                // an unpaved path.
                ("Wear", Value::Number(0.0)),
                // 0 to 1: how much of that wear tyres leave on asphalt:
                // worn wheel paths down its lanes and skid marks (1 is
                // a busy road's, 0 none).
                ("TireWear", Value::Number(0.5)),
                // Units the middle of the strip sinks below its edges when
                // Apply flattens it: a worn trail.
                ("Dip", Value::Number(0.0)),
                // On, a dirt or gravel road is worn into two ruts where the
                // wheels run, sunk by Dip and a little more, with the
                // ground's own grass left between them.
                ("WheelTracks", Value::Bool(false)),
                // Percent its surface falls from the crown to each edge.
                ("Camber", Value::Number(2.0)),
                // On, its height follows the ground beside it, smoothed,
                // instead of the Spline's points' heights.
                ("FollowGround", Value::Bool(false)),
                // UtilityPoles (None, Wood or Concrete) strung with their
                // lines on UtilityPoleSides (Right, Left or Both),
                // UtilityPoleSpacing units apart (street_kit).
                ("UtilityPoles", enum_item("TerrainPathUtilityPoles", "None")),
                ("UtilityPoleSides", enum_item("TerrainPathSides", "Right")),
                ("UtilityPoleSpacing", Value::Number(115.0)),
                // On, its utility poles stand as StreetFixtures inside it,
                // each one to select, move or delete, instead of being
                // drawn as part of it (`procedural::road_poles`). Off in a
                // road saved before there were separate poles, so it looks
                // as it did; the Roads panel turns it on.
                ("UtilityPolesSeparate", Value::Bool(false)),
                // Separate poles on one side stand on the side picked the
                // same way whichever way it was drawn; on, on the other.
                ("UtilityPolesOtherSide", Value::Bool(false)),
                // The spots it has stood a separate pole on, so a pole
                // deleted from it stays gone (kept for the road, not set
                // by hand).
                ("PlacedPoles", Value::String(String::new())),
                // What stands along its edges (road_props): a Barrier
                // (None, Guardrail, ConcreteBarrier or ThrieBeam) on BarrierSides
                // (Both, Right or Left, going from the Spline's first
                // point), and a concrete barrier down the middle, with a
                // glare screen along its top.
                ("Barrier", enum_item("TerrainPathBarrier", "None")),
                ("BarrierSides", enum_item("TerrainPathSides", "Both")),
                ("MedianBarrier", Value::Bool(false)),
                ("MedianGlareScreen", Value::Bool(false)),
                // StreetLights (None, Arm, Lantern or HighMast) on StreetLightSides
                // (Both, Right, Left or Staggered), StreetLightSpacing units
                // apart, shining StreetLightColor.
                ("StreetLights", enum_item("TerrainPathLights", "None")),
                ("StreetLightSides", enum_item("TerrainPathSides", "Both")),
                ("StreetLightSpacing", Value::Number(90.0)),
                // A cobra head's pole on a tapered base cover, or on its
                // bare bolted base plate.
                (
                    "StreetLightBase",
                    enum_item("TerrainPathLightBases", "Cover"),
                ),
                (
                    "StreetLightColor",
                    Value::Color3(Color3::new(1.0, 0.87, 0.7)),
                ),
                // On, its streetlights stand as StreetFixtures inside it,
                // each one to select, move or delete, instead of being
                // drawn as part of it (`procedural::road_lights`). Off in a
                // road saved before there were separate streetlights; the
                // Roads panel turns it on.
                ("StreetLightsSeparate", Value::Bool(false)),
                // The spots it has stood a separate streetlight on, so one
                // deleted from it stays gone (kept for the road, not set by
                // hand).
                ("PlacedLights", Value::String(String::new())),
                // Delineators (None, WhitePosts, YellowPosts or
                // SnowPoles) marking its edges where no barrier stands, on
                // DelineatorSides, DelineatorSpacing units apart on the
                // straight and closer on curves.
                ("Delineators", enum_item("TerrainPathDelineators", "None")),
                ("DelineatorSides", enum_item("TerrainPathSides", "Both")),
                ("DelineatorSpacing", Value::Number(140.0)),
                // Sign gantries (None, SignBridge across the road or
                // Cantilever over its right side) GantrySpacing units
                // apart, each with a catwalk along its front when
                // GantryCatwalk is on.
                ("Gantries", enum_item("TerrainPathGantries", "None")),
                ("GantrySpacing", Value::Number(400.0)),
                ("GantryCatwalk", Value::Bool(false)),
                // With GantryLaneSignals, a lane control signal hangs over
                // each lane from each gantry; with GantryMessageBoard, a
                // message board over each way's lanes shows GantryMessage
                // ("/" starts a new line).
                ("GantryLaneSignals", Value::Bool(false)),
                ("GantryMessageBoard", Value::Bool(false)),
                (
                    "GantryMessage",
                    Value::String("ROAD WORK AHEAD/EXPECT DELAYS".into()),
                ),
                // The lanes whose signals show a red X (closed), such as
                // "R2, L1": R1 is the lane next to the middle on the
                // line's right, L1 on its left. The rest show green arrows.
                ("GantryClosedLanes", Value::String(String::new())),
                // What the boards over the traffic coming back show
                // (left of the line); empty shows GantryMessage there too.
                ("GantryMessageBack", Value::String(String::new())),
                // Mileposts (None, Miles or Tenths) along its right edge,
                // counting from MilepostStart miles at its line's start.
                ("Mileposts", enum_item("TerrainPathMileposts", "None")),
                ("MilepostStart", Value::Number(0.0)),
                // A fence or wall out at its right of way (None,
                // WovenWire, ChainLink, Ranch, SplitRail or NoiseWall) on
                // RoadsideFenceSides, RoadsideFenceOffset units out past
                // its outermost piece, open at side roads.
                (
                    "RoadsideFence",
                    enum_item("TerrainPathRoadsideFence", "None"),
                ),
                ("RoadsideFenceSides", enum_item("TerrainPathSides", "Both")),
                ("RoadsideFenceOffset", Value::Number(12.0)),
                // On, a concrete wall holds the ground back wherever it
                // stands higher than the road beside it.
                ("RetainingWalls", Value::Bool(false)),
                // What holds it up where its points leave the ground
                // (structures): its bridges (Girder, Arch, Truss,
                // Suspension or Viaduct), its tunnels (Mountain or Box),
                // whether its tunnels have lamps and lights, and its
                // embankments' sides (Earth, Riprap stone or stepped
                // Gabions).
                ("Bridge", enum_item("TerrainPathBridge", "Girder")),
                ("Tunnel", enum_item("TerrainPathTunnel", "Mountain")),
                ("TunnelLights", Value::Bool(true)),
                // Culverts (None or Box): a concrete box through its fill
                // at each low point the fill crosses, for water to pass.
                ("Culverts", enum_item("TerrainPathCulvert", "None")),
                (
                    "EmbankmentSides",
                    enum_item("TerrainPathEmbankment", "Earth"),
                ),
                // How much of a riprap side its loose stones cover, 0.2 to
                // 1 (packed).
                ("RiprapDensity", Value::Number(1.0)),
                // How a guardrail's (or thrie-beam's) runs end: TurnedDown
                // into the ground, or in an ExtruderHead crash terminal.
                (
                    "BarrierEnds",
                    enum_item("TerrainPathBarrierEnds", "TurnedDown"),
                ),
                // What shields a concrete barrier's ends facing traffic.
                ("BarrierCushions", enum_item("TerrainPathCushions", "None")),
                // A railway's (Surface Track, procedural rail): Tracks side
                // by side (1 to 4), TrackSpacing units between their
                // middles, its Ties (Concrete or Wood), and RailRust, 0 (in
                // daily use) to 1 (long unused: rusty rails, browner
                // ballast).
                ("Tracks", Value::Number(1.0)),
                ("TrackSpacing", Value::Number(4.1 / 0.35)),
                ("Ties", enum_item("TerrainPathTies", "Concrete")),
                ("RailRust", Value::Number(0.0)),
                // The speed (km/h) it's laid for: how much its curves are
                // canted, and the tightest it may bend. A buffer stop at
                // each end of its track unless BufferStops is false.
                ("LineSpeed", Value::Number(100.0)),
                ("BufferStops", Value::Bool(true)),
                // A station on it: Platforms on its Right, Left or Both
                // sides of its tracks, PlatformLength units long, their
                // middle PlatformAt of the way along it (0 to 1), and the
                // StationName its name boards show (none when empty),
                // under a PlatformCanopy of steel (Modern), of cast iron
                // and slate (Traditional) or none.
                ("Platforms", enum_item("TerrainPathPlatforms", "None")),
                (
                    "PlatformCanopy",
                    enum_item("TerrainPathPlatformCanopy", "Modern"),
                ),
                ("PlatformLength", Value::Number(100.0 / 0.35)),
                ("PlatformAt", Value::Number(0.5)),
                ("StationName", Value::String(String::new())),
                // Surface, or a metro's Underground (under a vault) or
                // Elevated station, its platforms level with a metro
                // car's floor.
                (
                    "StationStyle",
                    enum_item("TerrainPathStationStyle", "Surface"),
                ),
            ],
            ClassName::BuildingGenerator => vec![
                // The same seed gives the same building.
                ("Seed", Value::Number(1.0)),
                // Its foundation: a box the building stands on, `Size`
                // units (width, thickness, depth), its front facing -Z.
                // Only its turn round Y counts. Inside a Spline, the
                // points are the corners instead, and the foundation
                // (Size's thickness) lies under the lowest one.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.5, 0.0))),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Size", Value::Vector3(Vector3::new(24.0, 1.0, 16.0))),
                // Storeys, and units from one floor to the next.
                ("Floors", Value::Number(2.0)),
                ("FloorHeight", Value::Number(10.0)),
                // Flat or Gable (a rectangular footprint; any other is flat).
                ("RoofStyle", enum_item("BuildingRoofStyle", "Gable")),
                ("RoofHeight", Value::Number(6.0)),
                // Units of wall each window or door takes, about (a whole
                // number fill each side), and the share that get windows.
                ("BayWidth", Value::Number(8.0)),
                ("WindowChance", Value::Number(0.7)),
                ("WallThickness", Value::Number(1.0)),
                // Model files for a bay of plain wall, a window, the door
                // and a corner, stretched to fit. Empty uses built-in parts.
                ("WallModel", Value::String(String::new())),
                ("WindowModel", Value::String(String::new())),
                ("DoorModel", Value::String(String::new())),
                ("CornerModel", Value::String(String::new())),
                ("WallMaterial", Value::Material(Material::Brick)),
                // Red brick, grey concrete and a dark roof: the colours the
                // patterns gave before they turned grey (format 7).
                ("WallColor", Value::Color3(Color3::new(0.65, 0.36, 0.25))),
                ("TrimColor", Value::Color3(Color3::new(0.43, 0.41, 0.36))),
                ("RoofColor", Value::Color3(Color3::new(0.17, 0.09, 0.08))),
                ("CanCollide", Value::Bool(true)),
            ],
            ClassName::StreetFixture => vec![
                // The street kit piece it is, by its name in the kit
                // (`WoodUtilityPole`, `ConcreteUtilityPoleTransformer`…).
                ("Piece", Value::String("WoodUtilityPole".to_owned())),
                // Its box, which its model fills: a wooden pole's, its foot
                // at the origin (1.5 units of it in the ground below Y 0).
                (
                    "Position",
                    Value::Vector3(Vector3::new(0.0, 14.133, -0.095)),
                ),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Size", Value::Vector3(Vector3::new(6.971, 31.266, 1.179))),
                // Another StreetFixture its lines run to, each from one of
                // its points to the point of the same name there. None
                // strings nothing.
                ("LinesTo", Value::Instance(None)),
                ("CanCollide", Value::Bool(true)),
                // Off, the road it stands in strings no lines to or from
                // it: left out of the road's run of poles.
                ("JoinsRun", Value::Bool(true)),
                // Where the road it stands in stood it, when it did (kept
                // for the road, not set by hand): moved or changed since,
                // it stays where it is when the road changes.
                ("RoadSpot", Value::String(String::new())),
                // The colour its lights shine (a streetlight's lamp glows in
                // it too); black keeps the piece's own.
                ("LightColor", Value::Color3(Color3::new(0.0, 0.0, 0.0))),
            ],
            ClassName::Intersection => vec![
                // The junction's middle: it changes the junction there of
                // the road it's in (the nearest within a few road widths).
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Zebra crossings on every way in: Automatic (as each road
                // asks with its Crosswalks), On or Off.
                ("Crosswalks", enum_item("IntersectionChoice", "Automatic")),
                // Stop lines where traffic stops: Automatic (as each road
                // asks with its StopLines), On (also on roads without a
                // centre line) or Off.
                ("StopLines", enum_item("IntersectionChoice", "Automatic")),
                // Turn arrows in the lanes coming in: Automatic (where two
                // or more lanes come in), On or Off.
                ("TurnArrows", enum_item("IntersectionChoice", "Automatic")),
                // What stands at it: Automatic (the more of what its roads
                // ask with their JunctionControl), None, Yield, Stop (the
                // smaller roads stop), AllWayStop or Signals.
                ("Control", enum_item("IntersectionControl", "Automatic")),
                // The radius of its corners in units, 0 for each pair of
                // roads' own.
                ("CornerRadius", Value::Number(0.0)),
                // The road that has the way (the others stop for it), none
                // for the biggest.
                ("MainRoad", Value::Instance(None)),
            ],
            ClassName::FloorPlan => vec![
                // Where the plan's ground is (the top of its floors) and
                // its turn round Y (only Y counts). Its walls, openings and
                // rooms are placed on the plan, in units from here.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Every wall's height and thickness, unless it sets its own.
                ("WallHeight", Value::Number(10.0)),
                ("WallThickness", Value::Number(1.0)),
                ("WallMaterial", Value::Material(Material::Plastic)),
                // A material file (as a part's MaterialVariant) the walls
                // are drawn with instead of WallMaterial. "" for none.
                ("WallMaterialVariant", Value::String(String::new())),
                ("WallColor", Value::Color3(Color3::new(0.88, 0.86, 0.82))),
                // Door and window frames.
                ("TrimColor", Value::Color3(Color3::new(0.36, 0.3, 0.25))),
                // A `.trim.json` (the Hub's Trim Sheet Maker): trims drawn
                // with its strips instead of TrimColor. "" for none.
                ("TrimSheet", Value::String(String::new())),
                // Units thick: room floors (under the plan's ground) and
                // ceilings (on top of the walls).
                ("FloorThickness", Value::Number(1.0)),
                ("CanCollide", Value::Bool(true)),
                // A layer of its own material (brick, siding, stone) on the
                // outside faces of the outside walls, CladdingThickness of
                // their thickness.
                ("Cladding", Value::Bool(false)),
                ("CladdingMaterial", Value::Material(Material::Brick)),
                // A material file drawn instead of CladdingMaterial. "" for
                // none.
                ("CladdingMaterialVariant", Value::String(String::new())),
                ("CladdingColor", Value::Color3(Color3::new(0.56, 0.3, 0.24))),
                ("CladdingThickness", Value::Number(0.3)),
                // Units up the outside walls a plinth (a base course) stands,
                // under the cladding. 0 for none.
                ("PlinthHeight", Value::Number(0.0)),
                ("PlinthMaterial", Value::Material(Material::Granite)),
                ("PlinthColor", Value::Color3(Color3::new(0.45, 0.44, 0.42))),
                // A stem wall and footing under the outside walls, down
                // into the ground (only on the ground floor).
                ("Foundation", Value::Bool(false)),
                ("FoundationDepth", Value::Number(4.0)),
                // Units its footing goes below the lowest terrain under
                // the house, reaching further down on a slope.
                ("FoundationBelowGround", Value::Number(2.0)),
                ("FoundationMaterial", Value::Material(Material::Concrete)),
                (
                    "FoundationColor",
                    Value::Color3(Color3::new(0.6, 0.6, 0.58)),
                ),
                // In Play, glass shatters, door leaves come off their
                // hinges and railings break when hit hard enough (its
                // pieces get Fractures; an aged Weathering weakens wood).
                ("Breakable", Value::Bool(false)),
                // Wall sides: the finish on the outside of its outside
                // walls (brick, siding, stone...) and on the inside of
                // every wall (drywall, wallpaper, tile...), each tinted by
                // its colour (white shows it as pictured). A room's
                // WallFinish and a wall's own win over these.
                ("OutsideFinish", enum_item("PlanWallFinish", "Default")),
                (
                    "OutsideFinishColor",
                    Value::Color3(Color3::new(1.0, 1.0, 1.0)),
                ),
                ("InsideFinish", enum_item("PlanWallFinish", "Default")),
                (
                    "InsideFinishColor",
                    Value::Color3(Color3::new(1.0, 1.0, 1.0)),
                ),
                // Architectural materials: a material file the trims round
                // its openings and rooms (frames, casings, sills,
                // baseboards and crown) are drawn with, as pictured, its
                // grain along each piece. "" for TrimColor's paint.
                ("TrimMaterialVariant", Value::String(String::new())),
                // Vents and service details: vents in its roofs' boxed
                // soffits (None, a slotted Strip along each eave, or a
                // louvred grille every 8 units).
                ("SoffitVents", enum_item("PlanSoffitVents", "None")),
            ],
            ClassName::PlanWall => vec![
                // Its ends on the plan, in units: X across, Y deep.
                ("Start", Value::Vector2(Vector2::new(0.0, 0.0))),
                ("End", Value::Vector2(Vector2::new(16.0, 0.0))),
                // 0 takes the FloorPlan's WallHeight and WallThickness.
                ("Height", Value::Number(0.0)),
                ("Thickness", Value::Number(0.0)),
                // How much higher its top is at End than at Start: a
                // sloping top (negative slopes down).
                ("Rise", Value::Number(0.0)),
                // Wall sides: its own finish outside and inside (Default
                // takes its room's or plan's), each tinted by its colour.
                ("OutsideFinish", enum_item("PlanWallFinish", "Default")),
                (
                    "OutsideFinishColor",
                    Value::Color3(Color3::new(1.0, 1.0, 1.0)),
                ),
                ("InsideFinish", enum_item("PlanWallFinish", "Default")),
                (
                    "InsideFinishColor",
                    Value::Color3(Color3::new(1.0, 1.0, 1.0)),
                ),
            ],
            ClassName::PlanOpening => vec![
                // The PlanWall it's cut into.
                ("Wall", Value::Instance(None)),
                ("Kind", enum_item("PlanOpeningKind", "Window")),
                // Units along its wall from the wall's Start to its middle.
                ("Offset", Value::Number(8.0)),
                ("Width", Value::Number(4.0)),
                ("Height", Value::Number(4.0)),
                // How far above the floor it starts (a door's is 0).
                ("Sill", Value::Number(3.0)),
                // A door's leaves: 0 (an open doorway), 1 or 2 (a pair).
                ("Leaves", Value::Number(1.0)),
                // A door's leaves have glass in them.
                ("Glazed", Value::Bool(false)),
                // The glass is split into panes this many across and up.
                ("PanesAcross", Value::Number(1.0)),
                ("PanesUp", Value::Number(1.0)),
                // How a door's leaves are made when they aren't glazed:
                // Shaker (flat panels in a plain frame), a flush Slab,
                // TwoPanel, FourPanel or SixPanel (raised panels with
                // bevelled edges), Craftsman (glass over a dentil shelf
                // and tall flat panels), Plank (boards, ledged and braced
                // inside) or Dutch (split across, glass in its top half,
                // a shelf on its bottom half).
                ("DoorStyle", enum_item("PlanDoorStyle", "Shaker")),
                // How its glass is divided: a Grid of PanesAcross by
                // PanesUp (as before grilles), Prairie (a narrow margin
                // round a large pane), Diamond (wooden diamonds), Leaded
                // (small clear diamonds in lead) or Stained (coloured
                // glass in lead, in its StainedPattern).
                ("Grille", enum_item("PlanGrille", "Grid")),
                // A Stained grille's pattern: Border, Lozenge or Sunrise.
                ("StainedPattern", enum_item("PlanStainedPattern", "Border")),
                // Which side a single leaf hangs on, seen from the side it
                // opens away from.
                ("Hinge", enum_item("PlanOpeningHinge", "Left")),
                // Degrees a door's leaves stand open, into the room, while
                // it's shut (ajar).
                ("Open", Value::Number(0.0)),
                // How a door opens: swinging on hinges, sliding along its
                // wall, rolling up into its head, or Sectional (a garage
                // door's hinged sections riding up tracks and back under
                // the ceiling).
                ("Operation", enum_item("PlanDoorOperation", "Hinged")),
                // A Sectional door's panels: ShortPanel or LongPanel
                // (raised), or Flush; and whether its top section is a
                // row of windows.
                ("GarageStyle", enum_item("PlanGarageStyle", "ShortPanel")),
                ("GarageWindows", Value::Bool(false)),
                // Whether a door (or a window that opens) is open: in Play
                // it swings, slides or rolls there, on every device.
                ("IsOpen", Value::Bool(false)),
                // Degrees a hinged door's leaves swing to when IsOpen; a
                // casement window's sashes up to 90, an awning's up to 45.
                ("SwingAngle", Value::Number(90.0)),
                // A locked door's prompt says so and won't open it; scripts
                // can still set IsOpen. (`Locked` is the editor's lock.)
                ("IsLocked", Value::Bool(false)),
                // A player holding an item or Tool of this name unlocks a
                // locked door with its prompt. "" for none.
                ("KeyItem", Value::String(String::new())),
                // Players open and close a door, or a window that opens,
                // with a prompt in Play.
                ("Interactive", Value::Bool(true)),
                // When an Interactive one opens: "WhenUsed", with its
                // prompt (E); or "WhenNear", by itself as a player walks
                // up, closing again a second after the last one leaves.
                ("Opens", enum_item("DoorOpens", "WhenUsed")),
                // Swaps its inside and outside: which way a door opens and
                // which side a window's ledge is on.
                ("Flip", Value::Bool(false)),
                ("LeafColor", Value::Color3(Color3::new(0.45, 0.33, 0.22))),
                // Model files for a door's lever or knob (on both faces), its
                // deadbolt (`Outside` and `Inside` objects) and a kickplate
                // along its foot outside. "" for the built-in handle, or none.
                ("HandleModel", Value::String(String::new())),
                ("DeadboltModel", Value::String(String::new())),
                ("KickplateModel", Value::String(String::new())),
                // What's by a door outside, on its wall: a PorchLight that
                // shines (None, a Lantern on the lock side or Lanterns either
                // side, a Cylinder or Cylinders lighting up and down the
                // wall), a Doorbell (None, Button or Video), the
                // HouseNumber's figures ("" for none) over a wall Mailbox,
                // the lights, number and mailbox painted FixtureColor.
                ("PorchLight", enum_item("PlanPorchLight", "None")),
                ("Doorbell", enum_item("PlanDoorbell", "None")),
                ("HouseNumber", Value::String(String::new())),
                ("Mailbox", Value::Bool(false)),
                ("FixtureColor", Value::Color3(Color3::new(0.05, 0.05, 0.05))),
                // A landing and steps down to the ground outside a door in
                // an outside wall whose floor stands over the ground.
                ("Stoop", Value::Bool(false)),
                // How a window opens: Fixed glass, Casement (side-hinged
                // sashes, Leaves of them), Awning (top-hinged), DoubleHung or
                // Sliding. Open stands a casement or awning open.
                ("WindowType", enum_item("PlanWindowType", "Fixed")),
                // The glass in a window or glazed door: Clear, Tinted or
                // Frosted.
                ("Glass", enum_item("PlanGlass", "Clear")),
                // A window's stool (inside sill) and the apron under it.
                ("Stool", Value::Bool(true)),
                // What hangs inside a window: None, Curtains on a rod over
                // it, a roller Blind in its frame, or Mixed (each window
                // one, the other or neither), in DressingColor cloth.
                ("Dressing", enum_item("PlanWindowDressing", "None")),
                (
                    "DressingColor",
                    Value::Color3(Color3::new(0.94, 0.92, 0.87)),
                ),
                // A model file of a window's shutters, hung on the outside
                // beside it (its `Left` and `Right` objects), painted
                // ShutterColor. "" for none.
                ("Shutters", Value::String(String::new())),
                ("ShutterColor", Value::Color3(Color3::new(0.18, 0.3, 0.24))),
                // A model file stretched over the opening instead of the
                // built-in frame, leaves and glass.
                ("Model", Value::String(String::new())),
                // Shaped tops: Flat, Segmental (a shallow arch), Round (a
                // half round), Pointed, or Circle (the whole opening; a
                // door takes it as Round). TopRise is how far an arch
                // rises over its straight sides, 0 for its shape's own.
                ("Top", enum_item("PlanOpeningTop", "Flat")),
                ("TopRise", Value::Number(0.0)),
                ("ShapePoints", Value::String(String::new())),
                // Heads and sills outside: what crowns it (a brick soldier
                // course, a flat arch, a stone lintel, a keystone, a crown
                // or a pediment) and what a window stands on (its wooden
                // ledge, a stone sill or a brick one). Auto picks by its
                // wall's outside: brick, stone, or neither.
                ("HeadStyle", enum_item("PlanOpeningHead", "Auto")),
                ("SillStyle", enum_item("PlanOpeningSill", "Auto")),
                // A door's row of fixed lights over its leaves, how many
                // across (0 for none), in the top 0.75 of its Height; and
                // its casing: Moulded, or Flat boards.
                ("Transom", Value::Number(0.0)),
                ("Casing", enum_item("PlanCasing", "Moulded")),
                // Architectural materials: a material file a door's leaves
                // are drawn with, as pictured, its grain up the leaf. ""
                // for LeafColor's paint.
                ("LeafMaterialVariant", Value::String(String::new())),
                // What hangs over it outside: None, a Fabric or Striped
                // awning, a Metal canopy on tie rods, a bracketed door Hood
                // or a flat canopy on Chains. CanopyDepth is how far it
                // reaches out (0 for the style's own), CanopySides closes
                // an awning's ends, CanopyColor colours its cloth or metal
                // and CanopyStripeColor a striped awning's other stripes;
                // CanopyValance cuts an awning's valance in scallops or
                // straight.
                ("Canopy", enum_item("PlanCanopy", "None")),
                ("CanopyDepth", Value::Number(0.0)),
                ("CanopySides", Value::Bool(false)),
                ("CanopyValance", enum_item("PlanValance", "Scalloped")),
                ("CanopyColor", Value::Color3(Color3::new(0.12, 0.3, 0.22))),
                (
                    "CanopyStripeColor",
                    Value::Color3(Color3::new(0.93, 0.9, 0.82)),
                ),
            ],
            ClassName::PlanRoom => vec![
                // A point inside it, on the plan: the room is the space
                // the walls close round it.
                ("Point", Value::Vector2(Vector2::new(0.0, 0.0))),
                ("Floor", Value::Bool(true)),
                ("FloorMaterial", Value::Material(Material::WoodPlanks)),
                // A material file the floor is drawn with instead. "" for none.
                ("FloorMaterialVariant", Value::String(String::new())),
                ("FloorColor", Value::Color3(Color3::new(0.6, 0.45, 0.32))),
                ("Ceiling", Value::Bool(false)),
                ("CeilingColor", Value::Color3(Color3::new(0.95, 0.95, 0.93))),
                // Paint on the walls' faces round it (WallPaint), so each
                // side of a wall can be its own colour.
                ("PaintWalls", Value::Bool(false)),
                ("WallPaint", Value::Color3(Color3::new(0.86, 0.82, 0.72))),
                // Trims in the plan's TrimColor: along the walls' feet and
                // under the ceiling.
                ("Baseboard", Value::Bool(false)),
                ("Crown", Value::Bool(false)),
                // The PlanRoof of its own over it (a wing's), or none for
                // the plan's main roof, which covers every room no other
                // roof does.
                ("Roof", Value::Instance(None)),
                // Wall sides: the finish on its side of the walls round it
                // (Default takes the plan's InsideFinish), tinted by
                // WallFinishColor.
                ("WallFinish", enum_item("PlanWallFinish", "Default")),
                ("WallFinishColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                // False leaves it open to the sky: no roof covers it (a
                // courtyard, a walled garden, a yard).
                ("HasRoof", Value::Bool(true)),
                // Room labels: where its name and area sit in the plan
                // drawing, from the room's middle (0, 0 is the middle).
                ("LabelOffset", Value::Vector2(Vector2::new(0.0, 0.0))),
            ],
            ClassName::PlanStair => vec![
                // The middle of its bottom step, on the plan.
                ("Start", Value::Vector2(Vector2::new(0.0, 0.0))),
                // Where its first flight ends: for straight stairs the
                // top; for a spiral, a point on its edge.
                ("End", Value::Vector2(Vector2::new(0.0, 12.0))),
                ("Shape", enum_item("PlanStairShape", "Straight")),
                // Which way L and U stairs turn, and a spiral winds.
                ("Turn", enum_item("PlanStairTurn", "Left")),
                ("Width", Value::Number(4.0)),
                // How high on the plan its foot stands: 0 is the floor.
                ("Base", Value::Number(0.0)),
                // How high they climb; 0 is up to the floor above (the
                // plan's WallHeight and FloorThickness). Straight stairs
                // starting where others end carry on from them, a landing
                // between; those at 0 share what's left of the climb.
                ("Rise", Value::Number(0.0)),
                // The tallest a step may be; they're all the same.
                ("StepHeight", Value::Number(0.75)),
                // Which sides have a railing, seen going up, and how high
                // its handrail is above the steps' front edges.
                ("Railing", enum_item("PlanStairRailing", "None")),
                ("RailingHeight", Value::Number(3.0)),
                // How its railings are built: Porch, Turned, Modern,
                // Metal, Cable, Glass or Pipe.
                ("RailingStyle", enum_item("PlanRailingStyle", "Porch")),
                // Filled in down to the floor; off, open treads on a
                // stringer each side, and landings on posts.
                ("Solid", Value::Bool(true)),
                // Units each tread reaches out over the riser below it.
                ("Nosing", Value::Number(0.1)),
                // Open stairs (Solid off) have nothing between their
                // treads; off, a riser board closes each step.
                ("OpenRisers", Value::Bool(true)),
                // How deep the landing at its top is, along the way up,
                // where another flight carries on; 0 is as deep as the
                // wider flight is wide.
                ("LandingDepth", Value::Number(0.0)),
                // A railing round its stairwell on the level above, but
                // where it comes up.
                ("WellRailing", Value::Bool(true)),
                // A handrail on the wall beside each side with no railing,
                // its ends returning into the wall.
                ("WallHandrail", Value::Bool(true)),
                // Walked on as one smooth slope (an unseen ramp over each
                // flight), not a bump at each step.
                ("SmoothCollision", Value::Bool(true)),
                ("Material", Value::Material(Material::Wood)),
                // A material file drawn instead of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                ("Color", Value::Color3(Color3::new(0.55, 0.4, 0.28))),
                // Stair styles and undersides: how its treads, risers and
                // sides are built (Basic is the plain look of stairs from
                // before styles), and what's under it. Material, Color and
                // MaterialVariant are its treads'; its risers and sides
                // have their own (a file "" for paint in their color).
                ("Style", enum_item("PlanStairStyle", "Basic")),
                ("Underside", enum_item("PlanUnderside", "Solid")),
                ("RiserColor", Value::Color3(Color3::new(0.95, 0.94, 0.91))),
                ("RiserMaterialVariant", Value::String(String::new())),
                ("SideColor", Value::Color3(Color3::new(0.95, 0.94, 0.91))),
                ("SideMaterialVariant", Value::String(String::new())),
            ],
            ClassName::PlanRailing => vec![
                // Its ends, on the plan.
                ("Start", Value::Vector2(Vector2::new(0.0, 0.0))),
                ("End", Value::Vector2(Vector2::new(10.0, 0.0))),
                // How high on the plan it stands: 0 is the floor.
                ("Base", Value::Number(0.0)),
                // How much higher its End stands than its Start: a
                // sloping railing.
                ("Rise", Value::Number(0.0)),
                // Its handrail's height above what it stands on.
                ("Height", Value::Number(3.0)),
                // The most units between balusters' middles: 0.39 leaves
                // gaps under 100 mm, as building codes ask of a guard.
                ("Spacing", Value::Number(0.39)),
                // How it's built: Porch, Turned, Modern, Metal, Cable,
                // Glass or Pipe.
                ("Style", enum_item("PlanRailingStyle", "Porch")),
                ("Material", Value::Material(Material::Wood)),
                // A material file drawn instead of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                ("Color", Value::Color3(Color3::new(0.55, 0.4, 0.28))),
            ],
            ClassName::PlanFence => vec![
                // Its ends, on the plan.
                ("Start", Value::Vector2(Vector2::new(0.0, 0.0))),
                ("End", Value::Vector2(Vector2::new(20.0, 0.0))),
                // How it's built: Picket, Privacy, Ranch, SplitRail,
                // Metal, ChainLink or WovenWire, a garden wall
                // (BrickWall, StoneWall or StuccoWall) or a NoiseWall.
                ("Style", enum_item("PlanFenceStyle", "Picket")),
                // From the ground to the top of its pickets or boards:
                // 3.05 is 3 1/2 ft.
                ("Height", Value::Number(3.05)),
                // On a slope: Follow the ground, or Step down it.
                ("Slope", enum_item("PlanFenceSlope", "Follow")),
                // A gate in it: None, Walk (one leaf) or Drive (two).
                ("Gate", enum_item("PlanFenceGate", "None")),
                // Where the gate's middle is: 0 its Start, 1 its End.
                ("GateAt", Value::Number(0.5)),
                ("Material", Value::Material(Material::Wood)),
                // A material file drawn instead of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                ("Color", Value::Color3(Color3::new(0.93, 0.92, 0.88))),
            ],
            ClassName::PlanRamp => vec![
                // The middle of its foot and of its top, on the plan.
                ("Start", Value::Vector2(Vector2::new(0.0, 0.0))),
                ("End", Value::Vector2(Vector2::new(0.0, 30.0))),
                ("Width", Value::Number(4.0)),
                // How high on the plan its foot stands: 0 is the floor.
                ("Base", Value::Number(0.0)),
                // How high it climbs; less if its line is too short for
                // that at its Slope.
                ("Rise", Value::Number(2.0)),
                // The steepest it may be: 1 up for this many along.
                ("Slope", Value::Number(12.0)),
                // The most it climbs before a flat rest landing, and how
                // long those are.
                ("MostRise", Value::Number(2.2)),
                ("LandingLength", Value::Number(4.4)),
                // Which sides have a railing, seen going up, and how high.
                ("Railing", enum_item("PlanStairRailing", "Both")),
                ("RailingHeight", Value::Number(2.6)),
                ("RailingStyle", enum_item("PlanRailingStyle", "Porch")),
                ("Material", Value::Material(Material::Concrete)),
                // A material file drawn instead of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                ("Color", Value::Color3(Color3::new(0.62, 0.62, 0.6))),
                // Stair styles and undersides: what's under it.
                ("Underside", enum_item("PlanUnderside", "Solid")),
            ],
            ClassName::PlanColumn => vec![
                // The middle of its foot, on the plan.
                ("Point", Value::Vector2(Vector2::new(0.0, 0.0))),
                // How high on the plan its foot stands: 0 is the floor.
                ("Base", Value::Number(0.0)),
                // How tall it is; 0 for as high as the plan's walls.
                ("Height", Value::Number(0.0)),
                ("Width", Value::Number(1.0)),
                ("Shape", enum_item("PlanColumnShape", "Round")),
                // A base at its foot and a cap at its top.
                ("Trim", Value::Bool(true)),
                ("Material", Value::Material(Material::Plastic)),
                // A material file drawn instead of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                ("Color", Value::Color3(Color3::new(0.93, 0.92, 0.89))),
            ],
            ClassName::PlanBeam => vec![
                // Its ends, on the plan.
                ("Start", Value::Vector2(Vector2::new(0.0, 0.0))),
                ("End", Value::Vector2(Vector2::new(10.0, 0.0))),
                // How high its top is; 0 for the walls' tops.
                ("Top", Value::Number(0.0)),
                // How tall and how wide it is across.
                ("Depth", Value::Number(1.0)),
                ("Width", Value::Number(0.6)),
                ("Material", Value::Material(Material::Wood)),
                // A material file drawn instead of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                ("Color", Value::Color3(Color3::new(0.5, 0.36, 0.24))),
            ],
            // On the plan, by the eave (or gutter) it's on.
            ClassName::PlanGutter => vec![("Point", Value::Vector2(Vector2::new(0.0, 0.0)))],
            ClassName::PlanDownspout => vec![
                ("Point", Value::Vector2(Vector2::new(0.0, 0.0))),
                // Downspout heads: its own head at the top of its run down
                // the wall, where AsRoof takes its roof's DownspoutHead.
                ("Head", enum_item("PlanDownspoutHead", "AsRoof")),
                // A head model of its own, over Head; "" for none.
                ("HeadModel", Value::String(String::new())),
            ],
            ClassName::PlanSkylight => vec![
                // Its middle, seen from above, on the plan.
                ("Point", Value::Vector2(Vector2::new(0.0, 0.0))),
                // Along the slope's eave, and up the slope.
                ("Width", Value::Number(3.0)),
                ("Length", Value::Number(4.0)),
                ("Glass", enum_item("PlanGlass", "Clear")),
                // Its curb's colour (a dark metal frame).
                ("Color", Value::Color3(Color3::new(0.25, 0.26, 0.28))),
            ],
            ClassName::PlanChimney => vec![
                // Its middle, seen from above, on the plan: outside the
                // building it stands against the nearest wall; inside, it
                // comes up through the roof.
                ("Point", Value::Vector2(Vector2::new(0.0, 0.0))),
                // Units across its face (along the wall) and out from the
                // wall (front to back): about 0.9 m by 0.6 m.
                ("Width", Value::Number(2.6)),
                ("Depth", Value::Number(1.8)),
                // Units its top stands above the least it may (3 ft over
                // where it comes through the roof, 2 ft over any roof within
                // 10 ft).
                ("ExtraHeight", Value::Number(0.0)),
                ("Material", Value::Material(Material::Brick)),
                // A material file drawn instead of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                ("Color", Value::Color3(Color3::new(0.55, 0.3, 0.22))),
                // Courses stepping out under its crown.
                ("Corbel", Value::Bool(true)),
                // Clay chimney pots standing on its crown (0 to 4); with
                // none its flue tile shows.
                ("Pots", Value::Number(2.0)),
                // A metal rain cap over each flue.
                ("Cap", Value::Bool(false)),
                // A model drawn as the part above the roof instead (its
                // flashing still made). "" for none.
                ("Model", Value::String(String::new())),
            ],
            ClassName::PlanFixture => vec![
                // The PlanWall it's on, on the outside (Flip: the other
                // side).
                ("Wall", Value::Instance(None)),
                // An ElectricMeter, a HoseTap, a DryerVent, an
                // AirConditioner's outdoor unit, a WallLantern or a
                // WallSconce.
                ("Kind", enum_item("PlanFixtureKind", "ElectricMeter")),
                // Units along its wall from the wall's Start to its middle.
                ("Offset", Value::Number(8.0)),
                // Units its middle stands over the ground (an air
                // conditioner's: where its pipes go into the wall); 0 for
                // its kind's own.
                ("Height", Value::Number(0.0)),
                // Its painted body: a meter's box, a vent's hood, an air
                // conditioner's casing.
                ("Color", Value::Color3(Color3::new(0.74, 0.75, 0.74))),
                ("Flip", Value::Bool(false)),
                // A lamp's (a WallLantern's or WallSconce's): when its
                // light is on.
                ("Switch", enum_item("PlanLightSwitch", "DuskToDawn")),
                // A lamp's light, times its kind's usual bulb.
                ("Brightness", Value::Number(1.0)),
                // A lamp's light's color temperature in kelvin: 2700 is a
                // warm white household bulb.
                ("Temperature", Value::Number(LAMP_KELVIN)),
            ],
            ClassName::PlanCeilingLight => vec![
                // Where it is on the plan; it hangs from the ceiling of
                // the room there.
                ("Point", Value::Vector2(Vector2::new(0.0, 0.0))),
                // A Flush light against the ceiling or a Pendant on a
                // rod.
                ("Kind", enum_item("PlanCeilingLightKind", "Flush")),
                // Units a Pendant's rod hangs from the ceiling to the
                // top of its shade.
                ("Drop", Value::Number(2.5)),
                // Units the ceiling stands over the floor; 0 for the
                // plan's own (its room's ceiling, or its walls' top).
                ("Height", Value::Number(0.0)),
                // Its metal: a flush light's bands, a pendant's shade.
                ("Color", Value::Color3(Color3::new(0.07, 0.07, 0.075))),
                ("Switch", enum_item("PlanLightSwitch", "DuskToDawn")),
                ("Brightness", Value::Number(1.0)),
                ("Temperature", Value::Number(LAMP_KELVIN)),
            ],
            ClassName::PlanBalcony => vec![
                // The PlanWall it stands out from, on the outside (Flip:
                // the other side).
                ("Wall", Value::Instance(None)),
                // Slab (a concrete slab out from the floor), Brackets (a
                // deck hung on steel brackets) or Juliet (no floor: a rail
                // across the wall a little out from it).
                ("Kind", enum_item("PlanBalconyKind", "Slab")),
                // A bracketed deck's brackets: Welded (triangles of square
                // tube) or Scroll (wrought iron scrolls).
                ("Brackets", enum_item("PlanBalconyBrackets", "Welded")),
                // Units along its wall from the wall's Start to its middle.
                ("Offset", Value::Number(8.0)),
                // Units along the wall, and out from its face.
                ("Width", Value::Number(8.0)),
                ("Depth", Value::Number(4.0)),
                // Its railing: a style of the railing kit, and its top
                // over the floor (3 units, 1.05 m).
                ("RailingStyle", enum_item("PlanRailingStyle", "Metal")),
                ("RailingHeight", Value::Number(3.0)),
                // Its slab's or deck's look (and a wood railing's).
                ("Material", Value::Material(Material::Concrete)),
                // A material file drawn instead of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                ("Color", Value::Color3(Color3::new(0.78, 0.77, 0.74))),
                // Its metal railing's and brackets' paint.
                ("MetalColor", Value::Color3(Color3::new(0.1, 0.1, 0.11))),
                ("Flip", Value::Bool(false)),
            ],
            ClassName::PlanBay => vec![
                // The PlanWall it pushes out of, on the outside (Flip: the
                // other side).
                ("Wall", Value::Instance(None)),
                // Angled (a front and two sides turned SideAngle from the
                // wall), Box (square sides) or Bow (Lights faces round a
                // curve).
                ("Shape", enum_item("PlanBayShape", "Angled")),
                // Units along its wall from the wall's Start to its middle.
                ("Offset", Value::Number(8.0)),
                // Units across where it leaves the wall, outside its faces.
                ("Width", Value::Number(8.0)),
                // Units out from the wall's face to its front.
                ("Depth", Value::Number(2.0)),
                // An angled bay's sides' turn from the wall, degrees.
                ("SideAngle", Value::Number(45.0)),
                // A bow's windows round its curve (3 to 9).
                ("Lights", Value::Number(5.0)),
                // Ground (its walls down to the ground, the room's floor
                // carried into it), Brackets (hung off the wall at its
                // sill, a seat inside) or None (hung, nothing under it).
                ("Base", enum_item("PlanBayBase", "Ground")),
                // Its face under the sill: Auto (plain on brick or stone,
                // a moulding frame on each face elsewhere), None (plain),
                // Moulding, or Painted (painted wood panels in frames).
                ("Panels", enum_item("PlanBayPanels", "Auto")),
                // Hip (sloping up to the wall), Bell (a hip flaring out at
                // its foot), Flat, or None (its walls up to the eaves).
                ("Roof", enum_item("PlanBayRoof", "Hip")),
                ("RoofPitch", Value::Number(30.0)),
                // Roofed like the house's first PlanRoof; off, in its own
                // RoofCovering.
                ("MatchHouseRoof", Value::Bool(true)),
                ("RoofCovering", enum_item("PlanRoofCovering", "Plain")),
                // A bracketed bay's face under its windows' sill, units.
                ("Knee", Value::Number(1.2)),
                // Its windows' sill over the floor and their height, units.
                ("Sill", Value::Number(2.5)),
                ("WindowHeight", Value::Number(5.0)),
                // Its windows made as the house's nearest window is (its
                // kind, panes, glass and sash colour); off, WindowType.
                ("MatchHouseWindows", Value::Bool(true)),
                ("WindowType", enum_item("PlanWindowType", "DoubleHung")),
                ("Flip", Value::Bool(false)),
            ],
            ClassName::PlanPorch => vec![
                // Its ends along the outside of a wall, on the plan: it
                // reaches out from that wall's face on the side away from
                // the house.
                ("Start", Value::Vector2(Vector2::new(0.0, 0.0))),
                ("End", Value::Vector2(Vector2::new(16.0, 0.0))),
                // Units out from the wall's face to its posts' outside.
                ("Depth", Value::Number(6.0)),
                // A deck at the floor, its boards running out from the
                // wall.
                ("Deck", Value::Bool(true)),
                ("DeckMaterial", Value::Material(Material::WoodPlanks)),
                // A material file drawn instead of DeckMaterial. "" for none.
                ("DeckMaterialVariant", Value::String(String::new())),
                ("DeckColor", Value::Color3(Color3::new(0.55, 0.42, 0.3))),
                // Closed in under the deck's edges down into the ground, in
                // the plinth's or foundation's material; off, the deck
                // stands on piers under its posts.
                ("Skirt", Value::Bool(true)),
                // Steps down from the middle of its front to the ground,
                // where the deck stands higher than one step.
                ("Steps", Value::Bool(true)),
                // The most units between its posts.
                ("PostSpacing", Value::Number(8.0)),
                ("PostWidth", Value::Number(0.8)),
                ("PostShape", enum_item("PlanColumnShape", "Square")),
                // Its posts' and beam's material.
                ("PostMaterial", Value::Material(Material::Wood)),
                // A material file drawn instead of PostMaterial. "" for none.
                ("PostMaterialVariant", Value::String(String::new())),
                ("PostColor", Value::Color3(Color3::new(0.93, 0.92, 0.89))),
                // A shed roof from under the main roof's eaves out over its
                // beam, with the main roof's material, fascia and gutter.
                ("Roof", Value::Bool(true)),
                // Degrees its roof falls; flatter where that would bring
                // its beam lower than 6.5 over the deck.
                ("RoofPitch", Value::Number(14.0)),
                // Simple porches:
                // Its floor at the rooms' floor (a deck or porch, on a
                // skirt or piers, with steps down); off, on the ground (a
                // patio of pavers or concrete).
                ("Raised", Value::Bool(true)),
                // Posts along its front carrying a beam; off, none (an open
                // patio or deck, or a roof held out from the wall).
                ("Posts", Value::Bool(true)),
                // A railing round a raised floor's open sides.
                ("Railings", Value::Bool(false)),
                // Its roof's shape when Roof is on.
                ("RoofShape", enum_item("PlanPorchRoof", "Shed")),
                // Its roof covered like the house's main roof; off, in
                // RoofCovering.
                ("MatchHouseRoof", Value::Bool(true)),
                ("RoofCovering", enum_item("PlanRoofCovering", "Plain")),
                // Stair handles and railings at creation: how its railing
                // is built, as a PlanRailing's Style.
                ("RailingStyle", enum_item("PlanRailingStyle", "Porch")),
            ],
            ClassName::PlanUnderlay => vec![
                // The drawing, a project file such as
                // "assets/drawings/ground-floor.dxf". "" for none.
                ("File", Value::String(String::new())),
                // Where the drawing's origin is on the plan, in units, and
                // its turn in degrees about it (counter-clockwise seen from
                // above).
                ("Offset", Value::Vector2(Vector2::new(0.0, 0.0))),
                ("Rotation", Value::Number(0.0)),
                // Units per drawing unit: 1000 mm is 2.857 units.
                ("Scale", Value::Number(1.0)),
                // How strongly its lines show, 0 (hidden) to 1.
                ("Opacity", Value::Number(0.6)),
                // The drawing's layers left out, their names split at ";".
                ("HiddenLayers", Value::String(String::new())),
                // Wall corners snap to its lines' ends and along them.
                ("Snap", Value::Bool(true)),
            ],
            ClassName::PlanRoof => vec![
                ("Shape", enum_item("PlanRoofShape", "Gable")),
                // Degrees its slopes rise (a gambrel's or mansard's upper
                // slopes).
                ("Pitch", Value::Number(30.0)),
                // How high its peak stands over the walls' tops, in units;
                // 0 lets Pitch set it.
                ("Height", Value::Number(0.0)),
                // Degrees a gambrel's or mansard's lower slopes rise; 0 for
                // the shape's own (58 and 70).
                ("LowerPitch", Value::Number(0.0)),
                // Units over the walls' tops where a gambrel's or mansard's
                // slopes bend, a Dutch gable's small gables start or a
                // clipped gable's hips start; 0 for the shape's own share.
                ("BreakHeight", Value::Number(0.0)),
                // Units a flat roof's parapet wall stands over its deck,
                // round its edge; 0 for a slab out over the walls with a
                // fascia instead.
                ("Parapet", Value::Number(1.5)),
                // How far its eaves reach past the walls, in units.
                ("Overhang", Value::Number(1.0)),
                ("Thickness", Value::Number(0.5)),
                // The height it stands on above the plan's ground; 0 is the
                // top of the lowest wall round what it covers (a lower
                // wing's roof sits on its lower walls).
                ("Base", Value::Number(0.0)),
                // A fascia board along its eaves (round a flat roof's edge),
                // in the plan's TrimColor.
                ("Fascia", Value::Bool(true)),
                // Gutters along its eaves with downspouts down the walls.
                ("Gutters", Value::Bool(true)),
                // A concrete splash block on the ground under each
                // downspout's outlet.
                ("SplashBlocks", Value::Bool(true)),
                // Under its eaves: a soffit (Boxed), rafter tails (Open) or
                // nothing (Plain).
                ("Eaves", enum_item("PlanRoofEaves", "Boxed")),
                // Caps along its ridges and hips, in its own material.
                ("RidgeCaps", Value::Bool(true)),
                // Metal flashing down its valleys.
                ("ValleyFlashing", Value::Bool(true)),
                ("Material", Value::Material(Material::Slate)),
                // A material file drawn instead of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                ("Color", Value::Color3(Color3::new(0.32, 0.3, 0.32))),
                // A model set along its eaves as brackets (corbels), its
                // back on the wall's face; "" for none.
                ("Brackets", Value::String(String::new())),
                // The most units between two brackets along an eave.
                ("BracketSpacing", Value::Number(4.0)),
                // Each bracket's height in units; 0 keeps the model's
                // proportions as it reaches out under the eaves.
                ("BracketHeight", Value::Number(0.0)),
                // A model hung at each gable's peak under the rake boards,
                // its arms following the pitch; "" for none.
                ("GableAccent", Value::String(String::new())),
                // Its width in units; 0 is a share of the gable's width.
                ("GableAccentWidth", Value::Number(0.0)),
                // Roofing materials: what covers it. Plain is its Material
                // and MaterialVariant; a covering stands in for both, tinted
                // by Color, with its own ridge caps and eave pieces.
                ("Covering", enum_item("PlanRoofCovering", "Plain")),
                // Belly band: a trim band in the plan's TrimColor across
                // each gable's foot, where the gable's siding meets the
                // wall's (only over a wall with an outside finish).
                ("BellyBand", Value::Bool(true)),
                // Trim and flashing: the materials and colours chosen for
                // its parts, as `Part: Material r g b` with a material
                // file's path after it where one is drawn, split by
                // semicolons (`Trim: Plastic 1 1 1; Gutters: Metal 0.2 0.2
                // 0.2`). Trim is the whole roof's (all but the ridge caps);
                // Fascia, Rakes, Soffit, Gutters, Flashing and RidgeCaps
                // set a part apart. "" for the plan's TrimColor paint.
                ("Trim", Value::String(String::new())),
                // Gutter layout: Automatic puts a gutter only on eaves long
                // enough to need one and a downspout for every 34 units of
                // it; AtEveryEnd (houses saved before this) one on every
                // eave with a downspout at each end.
                (
                    "GutterLayout",
                    enum_item("PlanRoofGutterLayout", "Automatic"),
                ),
                // Drawn roofs: the outline it covers, drawn by hand (plan
                // points `x z`, split by commas, along the walls' middles
                // where it stands on walls; its eaves reach past it by the
                // Overhang). "" covers the walls' outline, or its rooms'.
                ("Outline", Value::String(String::new())),
                // Downspout heads and straps: a hopper head where each
                // downspout's run down the wall starts (None, or the
                // built-in Plain one; a parapet's scupper always spills
                // into one).
                ("DownspoutHead", enum_item("PlanRoofDownspoutHead", "None")),
                // A head model in place of DownspoutHead, its back on the
                // wall's face; "" for none.
                ("DownspoutHeadModel", Value::String(String::new())),
                // A model for the straps holding the downspouts to the
                // wall, in place of plain bands; "" for none.
                ("DownspoutStrapModel", Value::String(String::new())),
                // Roof handles: which of a gable roof's edges are gable
                // ends, by a plan point `x z` on each (split by commas);
                // "none" for none (a hip all round), "" for the short
                // ends, worked out.
                ("GableEnds", Value::String(String::new())),
                // Vents and service details: a louvred vent in each gable
                // end, sized to the gable (None, Triangle under the peak,
                // Round, HalfRound or Rectangle), in the plan's TrimColor.
                ("GableVent", enum_item("PlanGableVent", "None")),
                // How many plumbing vent pipes come up through its back
                // slope (0 to 4), each in a flashing boot.
                ("VentPipes", Value::Number(0.0)),
            ],
            ClassName::Sketch => vec![
                // Where its plane is, and its turn (degrees, as a part's).
                // Its shapes are on its local X and Z, in units from here;
                // an Extrude rises along its local Y.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // One line a setting, worked out from parameters (number
                // attributes of this or any ancestor): `Distance = Height * 2`,
                // `Size.X = Width`. "" for none.
                ("Formulas", Value::String(String::new())),
            ],
            ClassName::SketchProfile => vec![
                ("Shape", enum_item("SketchShape", "Rectangle")),
                // On the sketch, in units: X across, Y deep (its local Z).
                ("Center", Value::Vector2(Vector2::new(0.0, 0.0))),
                // A Rectangle's width and depth; a Slot's length and width.
                ("Size", Value::Vector2(Vector2::new(8.0, 4.0))),
                // A Circle's or Polygon's radius (to its corners).
                ("Radius", Value::Number(2.0)),
                // A Polygon's corners.
                ("Sides", Value::Number(6.0)),
                // Rounds a Rectangle's corners.
                ("CornerRadius", Value::Number(0.0)),
                // Degrees it's turned round its Center.
                ("Rotation", Value::Number(0.0)),
                // One line a setting, worked out from parameters (number
                // attributes of this or any ancestor): `Distance = Height * 2`,
                // `Size.X = Width`. "" for none.
                ("Formulas", Value::String(String::new())),
            ],
            ClassName::SketchPoint => vec![
                // On the sketch, in units, as a SketchProfile's Center.
                ("Position", Value::Vector2(Vector2::new(0.0, 0.0))),
                // Linear is a sharp corner (the default: straight lines),
                // Auto bends smoothly through it, Free uses InTangent and
                // OutTangent (Bezier handles).
                ("TangentMode", enum_item("SplineTangentMode", "Linear")),
                // From the point to its handles, in units (Free only).
                ("InTangent", Value::Vector2(Vector2::new(-2.0, 0.0))),
                ("OutTangent", Value::Vector2(Vector2::new(2.0, 0.0))),
                // Rounds the corner at a Linear point by an arc of this
                // radius, in units (a sketch fillet). 0 keeps it sharp.
                ("CornerRadius", Value::Number(0.0)),
                // Constraints on the stretch from this point to the next:
                // kept Horizontal (along the sketch's X) or Vertical (along
                // its Y), and Length units long (0 for any). Fixed points
                // never move to keep them; the others share the moves.
                ("Lock", enum_item("SketchLock", "None")),
                ("Length", Value::Number(0.0)),
                ("Fixed", Value::Bool(false)),
                // One line a setting, worked out from parameters (number
                // attributes of this or any ancestor): `Distance = Height * 2`,
                // `Size.X = Width`. "" for none.
                ("Formulas", Value::String(String::new())),
            ],
            ClassName::Extrude => vec![
                // How far it rises off the sketch, in units (below it when
                // negative).
                ("Distance", Value::Number(4.0)),
                // OneSide rises from the sketch; Symmetric goes Distance/2
                // to each side of it.
                ("Direction", enum_item("ExtrudeDirection", "OneSide")),
                // Units off the sketch it starts (OneSide only).
                ("StartOffset", Value::Number(0.0)),
                // Degrees its sides lean in as it rises (out when negative).
                ("Taper", Value::Number(0.0)),
                ("Material", Value::Material(Material::SmoothPlastic)),
                ("Color", Value::Color3(Color3::new(0.64, 0.66, 0.7))),
                // A material file drawn in place of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                // Units one copy of a textured material covers.
                ("TileSize", Value::Number(8.0)),
                ("CanCollide", Value::Bool(true)),
                ("CastShadow", Value::Bool(true)),
                // NewBody makes a solid; Cut makes none and cuts its shape
                // out of the solids it overlaps (and parts, by Cut Parts).
                ("Operation", enum_item("ExtrudeOperation", "NewBody")),
                // Sharp edges round its caps, or Fillet (rounded) or
                // Chamfer (cut off flat) by EdgeSize units, on the caps
                // EdgesOn says.
                ("Edges", enum_item("ExtrudeEdges", "Sharp")),
                ("EdgeSize", Value::Number(0.25)),
                ("EdgesOn", enum_item("ExtrudeEdgeEnds", "Both")),
                // Hollows it out to walls this thick, in units (a shell),
                // with the ends ShellOpen says left open. 0 is solid.
                ("ShellThickness", Value::Number(0.0)),
                ("ShellOpen", enum_item("ShellOpen", "Top")),
            ]
            .into_iter()
            .chain(shapes_property())
            .chain(pattern_properties())
            .collect(),
            ClassName::SketchHole => vec![
                // Where its middle is on the sketch, in units.
                ("Position", Value::Vector2(Vector2::new(0.0, 0.0))),
                ("Diameter", Value::Number(1.0)),
                // How far down into the face it goes, in units.
                ("Depth", Value::Number(2.0)),
                // Simple, Counterbore (a wider, shallow step at the top)
                // or Countersink (a cone at the top).
                ("HoleType", enum_item("SketchHoleType", "Simple")),
                // The counterbore's or countersink's width at the face.
                ("HeadDiameter", Value::Number(2.0)),
                // How deep a counterbore is.
                ("HeadDepth", Value::Number(0.5)),
                // The countersink cone's angle, in degrees.
                ("CountersinkAngle", Value::Number(90.0)),
            ]
            .into_iter()
            .chain(pattern_properties())
            .collect(),
            ClassName::Sweep => vec![
                // The Spline it follows (its Closed setting makes a ring).
                ("Path", Value::Instance(None)),
                // Mitre corners sharp; Round bends them round JoinRadius.
                ("Joins", enum_item("SweepJoins", "Mitre")),
                ("JoinRadius", Value::Number(1.0)),
                // The shapes go to the path's left instead of its right.
                ("Flip", Value::Bool(false)),
                ("Material", Value::Material(Material::SmoothPlastic)),
                ("Color", Value::Color3(Color3::new(0.64, 0.66, 0.7))),
                // A material file drawn in place of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                // Units one copy of a textured material covers.
                ("TileSize", Value::Number(8.0)),
                ("CanCollide", Value::Bool(true)),
                ("CastShadow", Value::Bool(true)),
            ]
            .into_iter()
            .chain(shapes_property())
            .chain(pattern_properties())
            .collect(),
            ClassName::Revolve => vec![
                // The sketch's axis it turns round: X or Y, through the
                // sketch's origin.
                ("Axis", enum_item("RevolveAxis", "Y")),
                // Degrees it turns: 360 all the way round; less leaves
                // flat ends (negative turns the other way).
                ("Angle", Value::Number(360.0)),
                ("Material", Value::Material(Material::SmoothPlastic)),
                ("Color", Value::Color3(Color3::new(0.64, 0.66, 0.7))),
                // A material file drawn in place of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                // Units one copy of a textured material covers.
                ("TileSize", Value::Number(8.0)),
                ("CanCollide", Value::Bool(true)),
                ("CastShadow", Value::Bool(true)),
            ]
            .into_iter()
            .chain(shapes_property())
            .chain(pattern_properties())
            .collect(),
            ClassName::RoadSign => vec![
                // The middle of the box it stands in: its post's foot is at
                // the box's bottom, the sign's top at the box's top.
                ("Position", Value::Vector3(Vector3::new(0.0, 4.15, 0.0))),
                // Its face looks along -Z when this is zero.
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // The sign's width, from the ground to its top, and its
                // depth (a stop sign 30 inches wide, its foot 7 feet up).
                ("Size", Value::Vector3(Vector3::new(2.18, 8.3, 0.4))),
                ("Sign", enum_item("RoadSignKind", "Stop")),
                // Its words or number, for the signs that have their own:
                // a speed, a street name, a route, a message. Empty gives
                // the sign's usual one.
                ("Text", Value::String(String::new())),
                // A street name sign's second blade, across the first.
                ("CrossStreet", Value::String(String::new())),
                // The way its arrow or curve points, where it has one.
                ("Direction", enum_item("RoadSignDirection", "Right")),
                // A small sign under it on the same post.
                ("Plaque", enum_item("RoadSignPlaque", "None")),
                ("PlaqueText", Value::String(String::new())),
                ("Post", enum_item("RoadSignPost", "UChannel")),
                // How brightly its face shines back at headlights (new
                // sheeting 1, old and faded less).
                ("Fluorescent", Value::Bool(true)),
                ("Reflectivity", Value::Number(1.0)),
                ("CanCollide", Value::Bool(true)),
            ],
            ClassName::TrafficSignal => vec![
                // Its pole's foot, on the ground (a span wire's first pole).
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Its heads look along -Z when this is zero, and a mast arm
                // reaches along +X (over the road, from the right curb).
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Mount", enum_item("TrafficSignalMount", "MastArm")),
                // How far the arm reaches over the road, or the span wire
                // runs to its second pole (30 feet).
                ("Reach", Value::Number(26.0)),
                // Heads over the road, one a lane.
                ("Heads", Value::Number(2.0)),
                // A head for the left turn lane, at the arm's end.
                ("TurnHead", enum_item("TrafficSignalTurnHead", "None")),
                // A head on the pole too, for whoever stops beside it.
                ("PoleHead", Value::Bool(true)),
                // From the road to the bottom of the heads over it (16.5
                // feet).
                ("Clearance", Value::Number(14.4)),
                ("Backplates", Value::Bool(true)),
                ("HousingColor", Value::Color3(Color3::new(0.06, 0.06, 0.06))),
                ("PreemptionDetector", Value::Bool(false)),
                // A street name sign under the mast arm, by the pole, saying
                // this (none when empty); the heads hang past it.
                ("StreetName", Value::String(String::new())),
                // Cycle lights them in turn; the rest flash, go dark or show
                // Light.
                ("Mode", enum_item("TrafficSignalMode", "Cycle")),
                // What it shows: set it in Manual, read it in Cycle.
                ("Light", enum_item("TrafficSignalLight", "Green")),
                // Seconds of each in the cycle. Red is green and yellow
                // and two seconds, so the cross street goes in between
                // with a second of all red each way.
                ("GreenTime", Value::Number(25.0)),
                ("YellowTime", Value::Number(4.0)),
                ("RedTime", Value::Number(31.0)),
                // Seconds into the shared clock its green begins: a cross
                // street's is its GreenTime + YellowTime + 1.
                ("Offset", Value::Number(0.0)),
                // How brightly its backplates' borders shine back at
                // headlights.
                ("Reflectivity", Value::Number(1.0)),
                ("CanCollide", Value::Bool(true)),
            ],
            ClassName::PedestrianSignal => vec![
                // Its post's foot, on the ground (or the middle of the
                // pole it's clamped to).
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Its head looks along -Z (across the street) when this
                // is zero; its push button faces +X.
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Mount", enum_item("PedestrianSignalMount", "Post")),
                // The TrafficSignal for traffic going the same way: it
                // shows WALK with its green.
                ("Signal", Value::Instance(None)),
                ("Countdown", Value::Bool(true)),
                ("Button", Value::Bool(true)),
                // The way the push button's arrow points, along the
                // crosswalk.
                ("ButtonArrow", enum_item("RoadSignDirection", "Right")),
                // Seconds of WALK at the start of the green; the hand
                // flashes for the rest of it.
                ("WalkTime", Value::Number(7.0)),
                ("Mode", enum_item("PedestrianSignalMode", "Follow")),
                // What it shows: set it in Manual, read it in Follow.
                ("Light", enum_item("PedestrianSignalLight", "DontWalk")),
                ("HousingColor", Value::Color3(Color3::new(0.06, 0.06, 0.06))),
                ("CanCollide", Value::Bool(true)),
            ],
            ClassName::SignalCabinet => vec![
                // The ground under its middle (or under the middle of the
                // pole it's strapped to).
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Its door looks along -Z when this is zero.
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Kind", enum_item("SignalCabinetKind", "BaseMounted")),
                // The battery cabinet beside it, keeping the signals
                // running in a power cut.
                ("BatteryBackup", Value::Bool(false)),
                // The power company's meter pedestal on its other side.
                ("ServiceMeter", Value::Bool(false)),
                // Painted in PaintColor, or bare aluminium.
                ("Painted", Value::Bool(false)),
                ("PaintColor", Value::Color3(Color3::new(0.29, 0.37, 0.27))),
                ("CanCollide", Value::Bool(true)),
            ],
            ClassName::WorkZoneDevice => vec![
                // The ground under its middle.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Its front looks along -Z, toward traffic, when this is
                // zero.
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Device", enum_item("WorkZoneDeviceKind", "Cone")),
                // Lamps on a drum or barricade (a hazard beacon always has
                // its own).
                ("WarningLight", enum_item("WorkZoneLight", "None")),
                // The side traffic passes: a barricade's stripes slope
                // down toward it.
                ("PassSide", enum_item("RoadSignDirection", "Right")),
                // A Type III barricade's ROAD CLOSED sign.
                ("RoadClosed", Value::Bool(true)),
                // What an arrow board shows, toward PassSide.
                ("ArrowMode", enum_item("WorkZoneArrowMode", "FlashingArrow")),
                // A roll-up sign's face.
                ("Sign", enum_item("RoadSignKind", "RoadWorkAhead")),
                // A message board's lines (split at |), and a second
                // message shown in turn with it.
                ("Message", Value::String("ROAD|WORK|AHEAD".to_owned())),
                ("SecondMessage", Value::String(String::new())),
                // A speed trailer's limit and the speed it shows (0:
                // none), miles an hour.
                ("SpeedLimit", Value::Number(25.0)),
                ("ShownSpeed", Value::Number(0.0)),
                // A SPEED LIMIT sign over a speed trailer's panel.
                ("LimitSign", Value::Bool(false)),
                // How brightly its bands and rails shine back at
                // headlights.
                ("Reflectivity", Value::Number(1.0)),
                ("CanCollide", Value::Bool(true)),
            ],
            ClassName::Train => vec![
                // Where it was put: it stands on the railway's track
                // nearest here, and sets off from here in a game.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Its top speed, km/h, kept to the railway's LineSpeed
                // where that's lower.
                ("Speed", Value::Number(100.0)),
                // Seconds it waits at each station, and at each end of the
                // line before it turns back.
                ("StopTime", Value::Number(30.0)),
                // Forward sets off toward the railway's last point,
                // Backward toward its first.
                ("Direction", enum_item("TrainDirection", "Forward")),
                // What its cars are: Regional (a diesel unit, two doors
                // a side) or Metro (three wide doors a side).
                ("Stock", enum_item("TrainStock", "Regional")),
                // The TerrainPath it runs on; None takes the railway
                // nearest its Position.
                ("Railway", Value::Instance(None)),
                // How many cars: a cab at each end, the rest between.
                ("Cars", Value::Number(2.0)),
                // Seconds it lets go by before it sets off.
                ("StartDelay", Value::Number(0.0)),
                ("CanCollide", Value::Bool(true)),
                // When it set off, seconds of the clock every device
                // shares (set by the game as it starts; 0 while editing).
                ("Departed", Value::Number(0.0)),
            ],
            ClassName::Station => vec![
                // Where it was put: its platforms' middle is level with
                // here, beside the railway's track nearest it.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // The name its name boards show, and a line's stops and
                // announcements read.
                ("StationName", Value::String(String::new())),
                // Which sides of the tracks its platforms stand on, and how
                // long they are (units; 140 m fits six metro cars).
                ("Platforms", enum_item("StationPlatforms", "Both")),
                ("PlatformLength", Value::Number(140.0 / 0.35)),
                // A canopy over its platforms' middle: none, steel
                // (Modern), or cast iron and slate (Traditional).
                (
                    "PlatformCanopy",
                    enum_item("TerrainPathPlatformCanopy", "None"),
                ),
                // The TerrainPath it stands beside; None takes the railway
                // nearest its Position.
                ("Railway", Value::Instance(None)),
                ("CanCollide", Value::Bool(true)),
            ],
            ClassName::Ferry => vec![
                // Where it stands (its middle on the water) and its turn;
                // its front (-Z) faces along its length. Near a slip it
                // lies in that slip's berth.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // The FerrySlip it sails to and back from, for good, in a
                // game; None stands where it is.
                ("Destination", Value::Instance(None)),
                // Its top speed, km/h.
                ("Speed", Value::Number(22.0)),
                // Seconds it stands at each slip, its ramp down for all
                // but the first and last 8 of them.
                ("StopTime", Value::Number(60.0)),
                // Seconds it stands at its first slip before it first
                // sets off.
                ("StartDelay", Value::Number(0.0)),
                // When it set off, seconds of the clock every device
                // shares (set by the game as it starts; 0 while editing).
                ("Departed", Value::Number(0.0)),
            ],
            ClassName::FerrySlip => vec![
                // Where it stands (its ramp's hinge on the quay's top) and
                // its turn; its front (-Z) faces along its ramp, out over
                // the water.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
            ],
            ClassName::Airliner => vec![
                // Where it stands (the ground under its middle, where its
                // wheels stand) and its turn; its nose faces its front
                // (-Z).
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Whether boarding stairs stand at its front door.
                ("Stairs", Value::Bool(true)),
            ],
            ClassName::TransitLine => vec![
                // What it's called on its signs and in its announcements.
                ("LineName", Value::String("Copper Line".to_owned())),
                // Its colour on badges, maps and its route.
                ("LineColor", Value::Color3(Color3::new(0.78, 0.45, 0.2))),
                // Metro, Train or Bus: what runs it and where its stops go.
                ("Mode", enum_item("TransitMode", "Metro")),
                // The letter or number on its round badge.
                ("Badge", Value::String("C".to_owned())),
                // Minutes between one train or bus and the next.
                ("Every", Value::Number(6.0)),
                // TurnBack at each end, or Loop on round from the last
                // stop to the first.
                ("Ends", enum_item("TransitLineEnds", "TurnBack")),
                // Cars in each train.
                ("Cars", Value::Number(6.0)),
                // Its top speed, km/h, and seconds it waits at each stop.
                ("Speed", Value::Number(90.0)),
                ("StopTime", Value::Number(20.0)),
            ],
            ClassName::TransitStop => vec![
                // The name on its signs, read in announcements; empty takes
                // the station's.
                ("StopName", Value::String(String::new())),
                // Where it was put: the station nearest here, or the curb.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // The station (a railway, or a Station on one) it's at;
                // None takes the one nearest Position.
                ("Station", Value::Instance(None)),
                // On a bus line, its other side: the stop across the road
                // where buses going the other way call. None: buses both
                // ways call here.
                ("Across", Value::Instance(None)),
                // On a bus line, a glass shelter with a bench behind the
                // pavement; the stop's sign stands either way.
                ("Shelter", Value::Bool(true)),
            ],
            ClassName::Guide => vec![
                // A point it goes through, in the world, in units.
                ("Point", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Which way the line runs; zero makes it a guide point.
                ("Direction", Value::Vector3(Vector3::new(1.0, 0.0, 0.0))),
            ],
            ClassName::Loft => vec![
                // The Sketch whose shape it goes to.
                ("To", Value::Instance(None)),
                ("Material", Value::Material(Material::SmoothPlastic)),
                ("Color", Value::Color3(Color3::new(0.64, 0.66, 0.7))),
                // A material file drawn in place of Material. "" for none.
                ("MaterialVariant", Value::String(String::new())),
                // Units one copy of a textured material covers.
                ("TileSize", Value::Number(8.0)),
                ("CanCollide", Value::Bool(true)),
                ("CastShadow", Value::Bool(true)),
            ]
            .into_iter()
            .chain(pattern_properties())
            .collect(),
            ClassName::ThirdPersonController => {
                let mut properties = movement_properties();
                properties.extend([
                    // How far behind the character the camera sits, in
                    // units. The mouse wheel zooms it during Play.
                    ("CameraDistance", Value::Number(12.0)),
                    // How close and how far the wheel zooms, in units. The
                    // same number in both locks the distance.
                    ("CameraMinZoomDistance", Value::Number(0.5)),
                    ("CameraMaxZoomDistance", Value::Number(128.0)),
                    // How far above the character's feet the camera looks, in units.
                    ("CameraHeight", Value::Number(4.0)),
                    // 0 to 1: how much the camera at the eyes moves as one
                    // worn on the body does (a bodycam). 0, off, holds still.
                    ("BodyCamera", Value::Number(0.0)),
                ]);
                properties
            }
            ClassName::FirstPersonController => {
                let mut properties = movement_properties();
                // How far above the character's feet its eyes are, in units.
                properties.push(("EyeHeight", Value::Number(4.5)));
                // 0 to 1: how much the camera moves as one worn on the body
                // does (a bodycam). 0, off, holds still.
                properties.push(("BodyCamera", Value::Number(0.0)));
                properties
            }
            ClassName::NavigationAgent => vec![
                // Where it walks to along the navigation mesh. A new value
                // finds a new path. The editor starts it where the agent stands.
                ("Destination", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // Units a second along its path.
                ("WalkSpeed", Value::Number(16.0)),
                // Units a second. Not zero, it moves straight that way along
                // the ground, with no path, and Destination follows it, so
                // it stays where it stops.
                ("Velocity", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // "Idle", "Moving", "Reached", "Unreachable" or "Blocked". Set by the
                // game during Play, for scripts to read.
                ("Status", Value::String("Idle".to_owned())),
                // How far it sees, in units, and how wide, in degrees across
                // (centred on the way it faces). Colliders block sight. Zero
                // sees nothing.
                ("SightRange", Value::Number(60.0)),
                ("SightAngle", Value::Number(120.0)),
                // How far it hears a Sound playing in the player character,
                // in units, through walls. Zero hears nothing.
                ("HearingRange", Value::Number(30.0)),
                // True while it sees, or hears, the player character. Set by
                // the game during Play, for scripts to read.
                ("SeesPlayer", Value::Bool(false)),
                ("HearsPlayer", Value::Bool(false)),
                // A behavior tree file (`.behaviortree.json`) the agent runs
                // during Play, deciding where it walks. Empty runs none, and
                // scripts set Destination themselves.
                ("BehaviorTree", Value::String(String::new())),
                // A Spline whose points it walks in order during Play (Phase
                // 73): round again on a Closed one, back and forth on an
                // open one. `agent:Patrol(spline)` sets it.
                ("PatrolSpline", Value::Instance(None)),
            ],
            ClassName::Checkpoint => vec![
                // Where a restored character stands: the middle of its feet.
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
            ],
            ClassName::Attachment => vec![
                // Where it sits and how it's turned, relative to the part
                // it's parented to (degrees, like a Part's Orientation).
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
            ],
            ClassName::VehicleWheel => vec![
                // The wheel's middle with its spring at rest length, and
                // how it's turned, relative to its part (as an Attachment).
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Radius", Value::Number(1.0)),
                // Units of spring above the wheel's middle.
                ("SuspensionRestLength", Value::Number(1.5)),
                // How hard the spring pushes back per unit it's squashed,
                // and how much it holds back bouncing, whatever the car
                // weighs. The defaults squash it half a unit at rest.
                ("SuspensionStiffness", Value::Number(100.0)),
                ("SuspensionDamping", Value::Number(8.0)),
                // How much grip the tyre has before it slides.
                ("Friction", Value::Number(2.0)),
                // Turns with the seat's Steer.
                ("Steers", Value::Bool(false)),
                // Pushes with the seat's Throttle.
                ("Driven", Value::Bool(true)),
                // Holds with the HandBrake, and when nobody drives.
                ("Brakes", Value::Bool(true)),
                // A part moved to the wheel every frame, spinning as it
                // rolls and turning as it steers, or none.
                ("WheelPart", Value::Instance(None)),
                // How that part is turned on the wheel (degrees, as an
                // Orientation): a model's wheel keeps the turn it was
                // made with.
                (
                    "WheelPartOrientation",
                    Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
                ),
                // Multiplier for how much dust, powder, spray or mud this
                // wheel kicks up (0 disables it, 1 is natural, up to 3 for
                // heavy rally plumes).
                ("DustIntensity", Value::Number(1.0)),
            ],
            ClassName::Ragdoll => vec![
                // On, physics moves the capsules and they pose the bones;
                // off, the Animator does.
                ("Enabled", Value::Bool(false)),
                // Seconds to blend from the ragdoll back to the Animator's
                // pose once it's turned off.
                ("BlendTime", Value::Number(0.5)),
                // The Animator state to play when it's turned off, or "".
                ("GetUpState", Value::String(String::new())),
                // The one to play instead when it lies face down, or "" for
                // `GetUpState` either way.
                ("GetUpFaceDownState", Value::String(String::new())),
                // How hard the character flinches from a `Hit` while it's
                // off: 1 as a body would, 0 not at all.
                ("HitReaction", Value::Number(1.0)),
                // While it's on, how hard its joints pull toward the
                // animation under it: 0 limp, 1 holding the pose (a powered
                // ragdoll).
                ("Strength", Value::Number(0.0)),
            ],
            ClassName::IKControl => vec![
                // "Transform", "Position", "Rotation" or "LookAt".
                ("Type", Value::String("Position".to_owned())),
                // Off, the pose goes back to the plain animation over
                // `SmoothTime`.
                ("Enabled", Value::Bool(true)),
                // The bone that turns or reaches, by name or path, such as
                // "Head" or "rig:RightHand".
                ("EndEffector", Value::String(String::new())),
                // The highest bone that turns; empty for the two above the
                // EndEffector (Position, Transform) or only it (LookAt).
                ("ChainRoot", Value::String(String::new())),
                // The Part or Attachment to reach or face.
                ("Target", Value::Instance(None)),
                // A Part or Attachment that elbows or knees bend toward.
                ("Pole", Value::Instance(None)),
                // A humanoid's hand or foot with no ChainRoot: when its arm
                // or leg can't reach alone, the spine bends and the hips
                // move to help, keeping the other feet where they stand.
                ("ReachWithBody", Value::Bool(false)),
                // How much of the solved pose is used, 0 to 1.
                ("Weight", Value::Number(1.0)),
                // Seconds a change in Weight or Enabled takes, and about how
                // long it trails its Target by.
                ("SmoothTime", Value::Number(0.1)),
                // LookAt: the most degrees it turns from the way the
                // character faces.
                ("MaxAngle", Value::Number(75.0)),
                // LookAt: the way the EndEffector faces, in the MeshPart's
                // own axes. Zero works it out from the skeleton's toes.
                ("Forward", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
            ],
            ClassName::FaceControls => {
                let mut properties = vec![
                    // Off, the face rests: the model's own blend shape
                    // values, and the eyes and jaw as the body's pose has them.
                    ("Enabled", Value::Bool(true)),
                    // The face profile mapping the controls to the model:
                    // a built-in one's name ("axcenity", "arkit", "vroid"),
                    // a `*.face.json` file's path, or empty for the one that
                    // names the most of the model's blend shapes.
                    ("Profile", Value::String(String::new())),
                    // The layers' order, lowest first; layers left out keep
                    // their place after the named ones.
                    (
                        "LayerOrder",
                        Value::String("Base, Expression, Dialogue, Procedural, Override".into()),
                    ),
                    // Procedural blinking: on, which eyes ("Both", "Left",
                    // "Right"), seconds between blinks (a random time from
                    // min to max), seconds a blink takes, and how often a
                    // blink is a double one (0 to 1).
                    ("BlinkEnabled", Value::Bool(true)),
                    ("BlinkEyes", Value::String("Both".into())),
                    ("BlinkIntervalMin", Value::Number(2.0)),
                    ("BlinkIntervalMax", Value::Number(6.0)),
                    ("BlinkDuration", Value::Number(0.15)),
                    ("DoubleBlinkChance", Value::Number(0.15)),
                    // What the eyes look at: "Animation" (what the controls
                    // say), "Camera", "Target" (GazeTarget: a part,
                    // Attachment or character) or "Position" (GazePosition).
                    ("GazeMode", Value::String("Animation".into())),
                    ("GazeTarget", Value::Instance(None)),
                    (
                        "GazePosition",
                        Value::Vector3(crate::Vector3::new(0.0, 0.0, 0.0)),
                    ),
                    // Seconds the eyes take to catch up with a moving target.
                    ("GazeSmoothing", Value::Number(0.12)),
                    // How much the gaze counts, 0 to 1.
                    ("GazeWeight", Value::Number(1.0)),
                    // Small idle movements (eye darts, brow drift), 0 (none)
                    // to 1.
                    ("IdleMotion", Value::Number(0.5)),
                    // How alive the face and body look by themselves (0:
                    // none; 1: fully; 0.5 by default since 2026-12-30, a
                    // face held still read as a mannequin): varied blinks,
                    // the mouth and lids never quite still, and its three
                    // shares (0 to 1): glances away from what the eyes look
                    // at, the head following the eyes and drifting, and
                    // breathing with the upper body's sway. Saved worlds
                    // write every FaceControls' value, so one saved with
                    // the old default keeps 0.
                    ("Liveliness", Value::Number(0.5)),
                    ("GlanceAway", Value::Number(1.0)),
                    ("HeadMotion", Value::Number(1.0)),
                    ("Breathing", Value::Number(1.0)),
                    // How much the face answers the body in play, 0 (not
                    // at all, the default) to 1: effort sprinting and
                    // climbing, out of breath after, winces on hard
                    // landings and hits.
                    ("Reactions", Value::Number(0.0)),
                    // The share of an expression's transition the mouth
                    // trails the brows and eyes by (0 to 0.5; 0: all
                    // together).
                    ("ExpressionStagger", Value::Number(0.25)),
                    // Lip sync (F5): the viseme map (a name or
                    // `*.visemes.json` path; empty: the built-in one), the
                    // seconds each viseme takes to blend in and out, and
                    // how much earlier than its time it starts.
                    ("VisemeMap", Value::String(String::new())),
                    ("LipSyncSmoothing", Value::Number(0.06)),
                    ("LipSyncAnticipation", Value::Number(0.04)),
                    // Speech: how mouth shapes run together (Natural or
                    // Simple, the cross-fade lip syncs had before), and how
                    // much the brows and head mark a line's stressed words
                    // (0 none, 1 normal, 2 strong).
                    ("LipSyncStyle", Value::String("Natural".to_owned())),
                    ("SpeechExpressiveness", Value::Number(1.0)),
                    // Blinking, gaze and idle motion together (F7): off,
                    // the face shows only what's set and played on it.
                    ("ProceduralEnabled", Value::Bool(true)),
                    // Facial LOD (F7): units from the camera where the face
                    // starts updating less often (twice that: only its
                    // expressions, four times: not at all); 0 keeps it
                    // whole at any distance.
                    ("LodDistance", Value::Number(30.0)),
                    // Multiplayer (F7b): which of what scripts set on the
                    // face goes to players' devices (expressions; overrides
                    // and layer settings; the lip sync playing), and at most
                    // how many times a second (0: every frame).
                    ("ReplicateExpressions", Value::Bool(true)),
                    ("ReplicateOverrides", Value::Bool(true)),
                    ("ReplicateLipSync", Value::Bool(true)),
                    ("ReplicationRate", Value::Number(10.0)),
                ];
                properties.extend(
                    crate::face::FACE_CONTROLS
                        .iter()
                        .map(|control| (control.name, Value::Number(0.0))),
                );
                properties
            }
            ClassName::Fracture => vec![
                // How many pieces Generate cuts the part into.
                ("Pieces", Value::Number(12.0)),
                // The same Seed always makes the same pieces.
                ("Seed", Value::Number(0.0)),
                // Uniform: pieces of a size; Impact: smaller toward the middle.
                ("Pattern", fracture_pattern("Uniform")),
                // What the faces inside the part, which the cuts make, look like.
                ("InteriorMaterial", Value::Material(Material::Plastic)),
                // Units a second something must hit the part at to shatter it.
                ("Threshold", Value::Number(60.0)),
                // Seconds the pieces last before they fade out and are
                // destroyed. 0 keeps them.
                ("DebrisLifetime", Value::Number(5.0)),
                // The pieces' file, set by Generate, such as
                // "assets/models/Pane.fracture.glb". Empty: not generated yet.
                ("PiecesId", Value::String(String::new())),
                // Shatter: one hit past Threshold breaks the whole part.
                // Progressive (AP3b): hits damage the pieces near them; a
                // piece breaks off past Strength, and pieces part where
                // their damage passes ConnectionStrength times the face
                // they share. What no longer reaches a support falls.
                ("DamageMode", fracture_damage_mode("Shatter")),
                // Damage a piece takes before it breaks off on its own.
                ("Strength", Value::Number(200.0)),
                // Damage two pieces take between them, per unit of the face
                // they share, before they part.
                ("ConnectionStrength", Value::Number(100.0)),
                // Pieces let go in one physics step at most; the rest wait.
                ("MaxReleasesPerStep", Value::Number(16.0)),
                // Pieces broken off that may be about at once; past it the
                // oldest go early. 0: no limit.
                ("MaxActivePieces", Value::Number(128.0)),
                // Load each unit of the faces between its pieces carries
                // before they part (destruction D1): what rests on it, cars
                // and characters on it, and its own weight across a span.
                // Pressed faces hold ten times as much. 0: weight never
                // breaks it.
                ("LoadStrength", Value::Number(0.0)),
                // 0 to 1: how much the strength of each connection varies
                // at random (from Seed), so it never breaks the same tidy
                // way. Attachments in the Fracture are weak spots.
                ("Variation", Value::Number(0.0)),
            ],
            ClassName::Health => vec![
                ("MaxHealth", Value::Number(100.0)),
                // 0 to MaxHealth. At 0 the Model is dead: it fires Died once,
                // and only setting Health brings it back.
                ("Health", Value::Number(100.0)),
                // Health a second won back once RegenDelay seconds pass
                // without damage. 0 never regenerates.
                ("RegenRate", Value::Number(1.0)),
                ("RegenDelay", Value::Number(5.0)),
                // On, nothing damages it; Heal still heals.
                ("Invulnerable", Value::Bool(false)),
                // On, a character landing faster than FallDamageThreshold
                // units a second loses FallDamageScale health for each unit
                // a second over it.
                ("FallDamage", Value::Bool(false)),
                ("FallDamageThreshold", Value::Number(60.0)),
                ("FallDamageScale", Value::Number(1.0)),
                // The name a game shows over the character (Phase 46).
                // Empty is the Model's Name.
                ("DisplayName", Value::String(String::new())),
                // How far away, in units, a game shows the character's
                // health over it. 0 never.
                ("HealthDisplayDistance", Value::Number(100.0)),
            ],
            ClassName::ProximityPrompt => vec![
                // What it does, such as "Open", and to what, such as "Door".
                ("ActionText", Value::String("Interact".to_owned())),
                ("ObjectText", Value::String(String::new())),
                // The input map action that uses it.
                ("Action", Value::String("Interact".to_owned())),
                // Seconds the action is held before it triggers. 0 triggers
                // on the press.
                ("HoldDuration", Value::Number(0.0)),
                // Units from the player character it shows within.
                ("MaxActivationDistance", Value::Number(10.0)),
                // On, it doesn't show while something solid is between it
                // and the character.
                ("RequiresLineOfSight", Value::Bool(true)),
                ("Enabled", Value::Bool(true)),
                // Which prompts in reach show: the nearest for each action
                // (OnePerButton), the nearest of all (OneGlobally), or this
                // one whenever it's in reach (AlwaysShow).
                (
                    "Exclusivity",
                    Value::EnumItem(EnumItem {
                        enum_name: "ProximityPromptExclusivity".to_owned(),
                        item: "OnePerButton".to_owned(),
                    }),
                ),
                // A `.dialogue.json` file it starts when triggered, with no
                // script (Phase 77). Empty: none.
                ("Dialogue", Value::String(String::new())),
                // The PromptStyle it's drawn with. None: the game's first.
                ("PromptStyle", Value::Instance(None)),
            ],
            ClassName::PromptStyle => vec![
                // How big the whole prompt is: 1 is the standard size.
                ("Size", Value::Number(1.0)),
                // Where it shows: over its part (OnObject), just under the
                // middle of the screen (BelowCenter), or near the bottom
                // (Bottom).
                ("Placement", enum_item("PromptPlacement", "OnObject")),
                // Pixels it's moved from there, right and down.
                ("Offset", Value::Vector2(Vector2::new(0.0, 0.0))),
                // A rounded box behind its key and text.
                ("ShowBackground", Value::Bool(true)),
                (
                    "BackgroundColor",
                    Value::Color3(Color3::new(0.06, 0.06, 0.07)),
                ),
                ("BackgroundTransparency", Value::Number(0.1)),
                // Pixels round its box's corners, at Size 1.
                ("CornerRadius", Value::Number(8.0)),
                // Its ObjectText after its ActionText ("Open · Door"), or
                // the ActionText alone.
                ("ShowObjectText", Value::Bool(true)),
                ("TextColor", Value::Color3(Color3::new(0.925, 0.925, 0.937))),
                // The round key cap, its letter, and the ring that fills
                // as the key is held.
                ("KeyColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                (
                    "KeyTextColor",
                    Value::Color3(Color3::new(0.067, 0.067, 0.078)),
                ),
                ("RingColor", Value::Color3(Color3::new(0.54, 0.635, 1.0))),
            ],
            ClassName::ClickDetector => vec![
                // Units from the player character (or the camera, with no
                // character) a click reaches.
                ("MaxActivationDistance", Value::Number(32.0)),
                // The cursor over its part, as a CSS cursor name such as
                // "pointer" or "crosshair". Empty is the pointing hand.
                ("CursorIcon", Value::String(String::new())),
            ],
            ClassName::Mechanism => vec![
                // Turns around the Pivot's X axis (Hinge) or slides along
                // it (Slide).
                ("Motion", enum_item("MechanismMotion", "Hinge")),
                // The Attachment it turns around or slides along, on the
                // frame or on a moving part. Empty: a Hinge turns like a
                // door around its part's left edge, upright; a Slide moves
                // its part (or Model) toward the front.
                ("Pivot", Value::Instance(None)),
                // How far it goes open: degrees for a Hinge (negative turns
                // the other way), units for a Slide.
                ("OpenAmount", Value::Number(90.0)),
                // Seconds to go all the way open or closed.
                ("OpenTime", Value::Number(0.8)),
                // Whether it's open, or opening. Setting it opens or closes
                // it.
                ("IsOpen", Value::Bool(false)),
                // On, it stays as it is: players see Locked, and Open and
                // Toggle do nothing.
                ("IsLocked", Value::Bool(false)),
                // On, it only moves while IsPowered is on too, such as a
                // shutter on a switch.
                ("NeedsPower", Value::Bool(false)),
                ("IsPowered", Value::Bool(false)),
                // Seconds after it opens before it closes itself. 0 stays
                // open.
                ("AutoCloseDelay", Value::Number(0.0)),
                // On, players open and close it with its Prompt (one is
                // made in its part when it starts, if Prompt is empty).
                ("Interactive", Value::Bool(true)),
                // When an Interactive one opens: "WhenUsed", with its
                // Prompt (E); or "WhenNear", by itself as a player walks
                // up (no prompt), closing again a second after the last
                // one leaves.
                ("Opens", enum_item("DoorOpens", "WhenUsed")),
                // The InteractPrompt players use it with. Empty: its own.
                ("Prompt", Value::Instance(None)),
                // An item, such as "Cellar Key": a player holding one (an
                // item in their containers, or a Tool of that name) unlocks
                // it by using it while it's locked. Empty: no key does.
                ("KeyItem", Value::String(String::new())),
                // Read-only in scripts: how far open it is now, from 0
                // (closed) to 1. The parts are placed at this much open
                // (0 unless the editor left it open).
                ("Openness", Value::Number(0.0)),
            ],
            ClassName::Pickup => vec![
                // Off, walking into it does nothing.
                ("Enabled", Value::Bool(true)),
                // The player stat it adds to: a number of that name in the
                // player's `leaderstats`, made when it's missing, so it
                // shows on the leaderboard too.
                ("Stat", Value::String("Coins".to_owned())),
                ("Amount", Value::Number(1.0)),
                // Seconds after it's collected before it comes back. 0: it
                // stays gone until the game starts over.
                ("RespawnTime", Value::Number(0.0)),
                // Read-only in scripts: whether it's been collected (and
                // hasn't come back yet).
                ("IsCollected", Value::Bool(false)),
            ],
            ClassName::MovingPlatform => vec![
                // Off, it stays where it is.
                ("Enabled", Value::Bool(true)),
                // The part marking the other end: where the platform's
                // middle goes. Hidden during Play.
                ("End", Value::Instance(None)),
                // Units a second.
                ("Speed", Value::Number(6.0)),
                // Seconds it waits at each end before going back.
                ("Wait", Value::Number(1.0)),
            ],
            ClassName::TitleScreen => vec![
                // The game's name, big in the middle.
                ("Title", Value::String("My Game".to_owned())),
                // A line under it; empty shows none.
                ("Subtitle", Value::String(String::new())),
                ("ButtonText", Value::String("Start".to_owned())),
                // On, the player can't move or be hurt until they press
                // Start.
                ("HoldPlayer", Value::Bool(true)),
                // Read-only in scripts: whether this device's player still
                // sees it.
                ("IsShowing", Value::Bool(true)),
            ],
            ClassName::GameResult => vec![
                // How a player wins: "KnockOutEnemies" (KnockOuts of the
                // computer's Fighters, 0 all of them),
                // "CounterGoal" (a Counter's goal reached), "TouchPart"
                // (WinPart touched) or "Never" (a script calls Win).
                ("WinWhen", enum_item("GameWinWhen", "Never")),
                ("KnockOuts", Value::Number(0.0)),
                ("WinPart", Value::Instance(None)),
                // How a player loses: "HealthRunsOut" or "Never".
                ("LoseWhen", enum_item("GameLoseWhen", "HealthRunsOut")),
                ("WinText", Value::String("You win!".to_owned())),
                ("LoseText", Value::String("You lose".to_owned())),
                // On, it has a Play again button (ButtonText) that starts
                // the game over.
                ("PlayAgain", Value::Bool(true)),
                ("ButtonText", Value::String("Play again".to_owned())),
                // Read-only in scripts: the Player who won this round (nil
                // until someone has), the round (1, then one more each Play
                // again), and whether this device's player sees it.
                ("Winner", Value::Instance(None)),
                ("Round", Value::Number(1.0)),
                ("IsShowing", Value::Bool(false)),
            ],
            ClassName::Fighter => vec![
                // Off, it doesn't attack, block or react.
                ("Enabled", Value::Bool(true)),
                // The attacks it plays: "Unarmed" (jab, cross, hook and a
                // charge) or "Sword" (three slashes and a heavy combo, with
                // a Tool in the right hand).
                ("Moveset", enum_item("FighterMoveset", "Unarmed")),
                // Who fights with it: "Player", the player whose
                // character it's in (Primary, held for a heavy attack, and
                // Block); "Computer", the game itself, as an enemy that
                // circles, steps in to punch and guards (on the server
                // only); or "Nothing", only scripts.
                ("ControlledBy", enum_item("FighterControl", "Player")),
                // How well the computer fights, from 0 (easy: slow, rarely
                // guards or combos) to 1 (hard). Only with "Computer".
                ("Skill", Value::Number(0.5)),
                // The older switch: off, a "Player" Fighter is left to
                // scripts as "Nothing" is (games made before ControlledBy).
                ("PlayerControlled", Value::Bool(true)),
                // Times every blow's damage.
                ("DamageScale", Value::Number(1.0)),
                // On, an attack turns to the nearest opponent ahead within
                // TargetRange and steps in to reach it.
                ("AutoTarget", Value::Bool(true)),
                // Units it looks for an opponent within (12 is about 4 m).
                ("TargetRange", Value::Number(12.0)),
                // On, its character falls as a ragdoll when its Health runs
                // out, as an Avatar's RagdollOnDeath makes it (with or
                // without an Avatar). Off for a Fighter a script makes, so a game
                // that handles its own knockouts plays as before; on for
                // one Insert > Fighter or PlayerSetup makes.
                ("FallWhenKnockedOut", Value::Bool(false)),
                // Read-only in scripts: "Ready", "Attacking", "Blocking" or
                // "Stunned".
                ("State", Value::String("Ready".to_owned())),
                // Read-only: the attack playing, or empty.
                ("CurrentAttack", Value::String(String::new())),
                // Read-only: the opponent it last turned to.
                ("Target", Value::Instance(None)),
            ],
            ClassName::Tool => vec![
                // The part that's held and touched to pick it up. Empty is
                // its child part named "Handle".
                ("Handle", Value::Instance(None)),
                // The Attachment in the Handle that goes in the hand. Empty
                // is the Handle's Attachment named "Grip", else its middle.
                ("Grip", Value::Instance(None)),
                // Off, a Tool with no Handle can still be carried and
                // equipped; it's never picked up by touch.
                ("RequiresHandle", Value::Bool(true)),
                ("CanBeDropped", Value::Bool(true)),
                // What the hotbar shows for it: ToolTip on hover, the
                // TextureId image in its slot (its Name with none).
                ("ToolTip", Value::String(String::new())),
                ("TextureId", Value::String(String::new())),
                // The data-table row it is, as "table:key" (such as
                // "weapons:sword"). Empty for none.
                ("Item", Value::String(String::new())),
                // Phase 81: the server's raycasts in the handlers of a
                // RemoteEvent inside it are the sender's shots, tested
                // against moving parts where that player saw them.
                ("LagCompensated", Value::Bool(false)),
                // E1: how it's held. A clip played over the holder's
                // animation on the bones HoldBones names ("Arms",
                // "UpperBody" or "All"); empty plays none.
                ("HoldAnimation", Value::String(String::new())),
                ("HoldBones", Value::String("Arms".into())),
                // The Attachment the left hand reaches for. Empty is an
                // Attachment in it named "SupportGrip"; none, no reach.
                ("SupportGrip", Value::Instance(None)),
                // How far the left hand reaches for it, 0 to 1 (0 frees
                // the hand, for a reload).
                ("SupportHand", Value::Number(1.0)),
                // On, the left hand also turns as the SupportGrip is
                // turned from the holder's MeshPart (as a Transform
                // IKControl's end), so the palm lies where the Tool says;
                // off, only the wrist is put there.
                ("SupportGripTurns", Value::Bool(false)),
                // Seconds the hold and the support hand ease in and out.
                ("HoldBlendTime", Value::Number(0.2)),
            ],
            ClassName::Inventory => vec![
                // How many Tools it holds; touching more leaves them.
                ("Capacity", Value::Number(10.0)),
                // The Tool in hand, set by Equip and UnequipAll.
                ("Equipped", Value::Instance(None)),
                // Off, the default hotbar doesn't show and its keys do
                // nothing, for a game's own.
                ("HotbarEnabled", Value::Bool(true)),
            ],
            ClassName::ItemContainer => vec![
                // How many records (slots) it holds; 0: no limit.
                ("Slots", Value::Number(20.0)),
                // The most its items may weigh together; 0: no limit.
                ("MaxWeight", Value::Number(0.0)),
                // The item category it takes (and those under it); empty:
                // any.
                ("Accepts", Value::String(String::new())),
                // Every player's device gets its records (a chest); off:
                // only the player it's under (their Backpack).
                ("Public", Value::Bool(false)),
                // Directly in a Player: its records are kept with the
                // player's data by UserId and come back when they join
                // again.
                ("SaveWithPlayer", Value::Bool(false)),
                // Comma-separated slot names ("Head,Chest,MainHand"): it's
                // equipment, one item per slot; empty: not equipment.
                ("EquipmentSlots", Value::String(String::new())),
                // Its contents when the game starts, "weapons:sword,
                // potions:heal*3": given on the server if it's empty then.
                ("StartingItems", Value::String(String::new())),
            ],
            ClassName::Humanoid => vec![
                // On, dying breaks the Model's welds and joints (not its
                // Ragdolls') and lets its parts fall.
                ("BreakJointsOnDeath", Value::Bool(true)),
                // On, dying turns on the Model's Ragdolls.
                ("RagdollOnDeath", Value::Bool(false)),
            ],
            ClassName::HumanoidDescription => vec![
                // The base model's ID in the character library, such as
                // `axcenity/human`. Kept in step with `Data`.
                ("Base", Value::String(String::new())),
                // The description: the text of a `*.character.json` file.
                // Empty is the base model's default character.
                ("Data", Value::String(String::new())),
            ],
            ClassName::WeldConstraint => {
                let mut properties = vec![
                    ("Part0", Value::Instance(None)),
                    ("Part1", Value::Instance(None)),
                    // Off, the two parts move apart; on again, they're welded
                    // where they are then.
                    ("Enabled", Value::Bool(true)),
                ];
                properties.extend(break_properties());
                properties
            }
            ClassName::HingeConstraint => {
                let mut properties = joint_properties();
                properties.extend([
                    // Degrees `Attachment1` may turn from `Attachment0`
                    // around the axis, while LimitsEnabled is on.
                    ("LimitsEnabled", Value::Bool(false)),
                    ("LowerAngle", Value::Number(-45.0)),
                    ("UpperAngle", Value::Number(45.0)),
                ]);
                properties.extend(turn_actuator("ActuatorType"));
                properties
            }
            ClassName::BallSocketConstraint => {
                let mut properties = joint_properties();
                properties.extend([
                    // How far, in degrees, Attachment1's axis may lean from
                    // Attachment0's, while LimitsEnabled is on.
                    ("LimitsEnabled", Value::Bool(false)),
                    ("UpperAngle", Value::Number(45.0)),
                    // How far, in degrees, it may twist around its axis,
                    // while TwistLimitsEnabled is on.
                    ("TwistLimitsEnabled", Value::Bool(false)),
                    ("TwistLowerAngle", Value::Number(-45.0)),
                    ("TwistUpperAngle", Value::Number(45.0)),
                    // On instead of the cone, how far it may lean each way
                    // on its own, in degrees: toward Attachment0's Y axis
                    // (up) and away (down), and toward its Z axis (right)
                    // and away (left). A hip swings far forward, little back.
                    ("SwingLimitsEnabled", Value::Bool(false)),
                    ("SwingUpAngle", Value::Number(45.0)),
                    ("SwingDownAngle", Value::Number(45.0)),
                    ("SwingLeftAngle", Value::Number(45.0)),
                    ("SwingRightAngle", Value::Number(45.0)),
                    // Above 0, the two parts collide with each other
                    // everywhere farther than this (units) from the joint:
                    // an upper arm and the chest it hangs from. At 0 they
                    // never collide.
                    ("CollideBeyond", Value::Number(0.0)),
                    // Torque per radian a second slowing how fast the parts
                    // turn against each other: a joint that doesn't flop.
                    // With the cone on, only the twist is slowed.
                    ("AngularDamping", Value::Number(0.0)),
                    // Torque per radian pulling Attachment1's frame toward
                    // `TargetOrientation` from Attachment0's (a neck's muscle
                    // tone, a powered ragdoll's pose); likewise only the
                    // twist with the cone on.
                    ("AngularStiffness", Value::Number(0.0)),
                    // The turn (degrees, as Orientation) of Attachment1's
                    // frame from Attachment0's that AngularStiffness pulls
                    // toward; zero is lined up.
                    (
                        "TargetOrientation",
                        Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
                    ),
                ]);
                properties
            }
            ClassName::PrismaticConstraint => {
                let mut properties = joint_properties();
                properties.extend(slide_actuator());
                properties
            }
            ClassName::CylindricalConstraint => {
                let mut properties = joint_properties();
                properties.extend(slide_actuator());
                properties.extend([
                    ("AngularLimitsEnabled", Value::Bool(false)),
                    ("LowerAngle", Value::Number(-45.0)),
                    ("UpperAngle", Value::Number(45.0)),
                ]);
                properties.extend(turn_actuator("AngularActuatorType"));
                properties
            }
            ClassName::SpringConstraint => {
                let mut properties = joint_properties();
                properties.extend([
                    // Force per unit it's stretched or squashed from
                    // FreeLength, and force per unit a second of stretching.
                    ("Stiffness", Value::Number(1000.0)),
                    ("Damping", Value::Number(20.0)),
                    // The length it pulls or pushes toward, in units.
                    ("FreeLength", Value::Number(5.0)),
                    // It never gets shorter or longer than these.
                    ("MinLength", Value::Number(0.0)),
                    ("MaxLength", Value::Number(1000.0)),
                    // How the coil is drawn while Visible.
                    ("Coils", Value::Number(8.0)),
                    ("Radius", Value::Number(0.4)),
                    ("Thickness", Value::Number(0.1)),
                ]);
                properties
            }
            ClassName::RopeConstraint => {
                let mut properties = joint_properties();
                properties.extend([
                    // The farthest the attachments can be apart, in units.
                    ("Length", Value::Number(5.0)),
                    // On, a winch reels the rope toward WinchTarget at
                    // WinchSpeed units a second, while lifting needs no
                    // more than WinchForce.
                    ("WinchEnabled", Value::Bool(false)),
                    ("WinchTarget", Value::Number(5.0)),
                    ("WinchSpeed", Value::Number(2.0)),
                    ("WinchForce", Value::Number(100_000.0)),
                    ("Thickness", Value::Number(0.1)),
                ]);
                properties
            }
            ClassName::RodConstraint => {
                let mut properties = joint_properties();
                properties.extend([
                    // How far apart the attachments are held, in units.
                    ("Length", Value::Number(5.0)),
                    ("Thickness", Value::Number(0.1)),
                ]);
                properties
            }
            ClassName::ClothSimulation => vec![
                ("Enabled", Value::Bool(true)),
                // From 0 (it all stays on the body, as without this) to 1:
                // how far the parts that hang away from the body may swing.
                ("Looseness", Value::Number(0.5)),
                // From 0 (stretches like jersey) to 1 (keeps its size).
                ("Stiffness", Value::Number(0.8)),
                // From 0 to 1: how quickly its swinging dies down.
                ("Damping", Value::Number(0.15)),
                ("WindAffected", Value::Bool(true)),
                // From 0 (none) to 1: how deep it folds where the body
                // squeezes it.
                ("Folds", Value::Number(1.0)),
            ],
            ClassName::Cloth => vec![
                // Its top edge runs from one to the other.
                ("Attachment0", Value::Instance(None)),
                ("Attachment1", Value::Instance(None)),
                ("Enabled", Value::Bool(true)),
                // How far it hangs from its top edge, in units.
                ("Height", Value::Number(4.0)),
                // "Edge": held all along its top edge. "Corners": held at
                // its two top corners only, so it sags between them.
                ("Pinned", Value::String("Edge".to_owned())),
                ("Color", Value::Color3(Color3::new(0.62, 0.12, 0.12))),
                ("Material", Value::Material(Material::Fabric)),
                ("Transparency", Value::Number(0.0)),
                // How much it weighs in all, in the same mass as parts.
                ("Mass", Value::Number(1.0)),
                // From 0 (stretches like rubber) to 1 (hardly stretches).
                ("Stiffness", Value::Number(1.0)),
                // From 0 (silk) to 1 (stiff canvas that keeps its shape).
                ("BendStiffness", Value::Number(0.02)),
                // From 0 to 1: how quickly its swinging dies down.
                ("Damping", Value::Number(0.1)),
                // Points across its top edge, 2 to 48, or 0 to choose from
                // its width (about two a unit, at most 16).
                ("Resolution", Value::Number(0.0)),
                // How thick it is where it touches things, in units.
                ("Thickness", Value::Number(0.05)),
                ("WindAffected", Value::Bool(true)),
                // On, it drapes over and pushes parts and terrain.
                ("CanCollide", Value::Bool(true)),
            ],
            ClassName::Rope => vec![
                // Its ends. With only Attachment0 it hangs from there; with
                // neither it isn't simulated or drawn.
                ("Attachment0", Value::Instance(None)),
                ("Attachment1", Value::Instance(None)),
                // Off, it's left out of the simulation and not drawn.
                ("Enabled", Value::Bool(true)),
                // How long it is, in units. Shorter than the gap between its
                // ends, it's pulled taut and stretches.
                ("Length", Value::Number(10.0)),
                // How thick it's drawn and collides, in units.
                ("Thickness", Value::Number(0.2)),
                ("Color", Value::Color3(Color3::new(0.6, 0.48, 0.32))),
                ("Material", Value::Material(Material::Fabric)),
                // How much it weighs in all, in the same mass as parts.
                ("Mass", Value::Number(1.0)),
                // From 0 (stretches like a bungee) to 1 (hardly stretches).
                ("Stiffness", Value::Number(1.0)),
                // From 0 (a floppy rope) to 1 (a stiff cable that keeps its
                // curve).
                ("BendStiffness", Value::Number(0.05)),
                // From 0 to 1: how quickly its swinging dies down.
                ("Damping", Value::Number(0.1)),
                // How many points it's simulated with, 2 to 200, or 0 to
                // choose from its Length (about two a unit).
                ("Segments", Value::Number(0.0)),
                // On, the Workspace's GlobalWind blows it about.
                ("WindAffected", Value::Bool(true)),
                // On, it rests on, wraps over and pushes parts and terrain.
                ("CanCollide", Value::Bool(true)),
                // A model drawn along the rope instead of a round tube (a
                // chain link, a cable, beads), its MeshId; empty for the tube.
                ("LinkMesh", Value::String(String::new())),
                // "Links": stiff copies of LinkMesh one after another, like a
                // chain's. "Bend": copies that bend with the rope, like a
                // cable's or a braid's.
                ("LinkStyle", Value::String("Links".to_owned())),
                // Units from one copy to the next, or 0 for the model's own
                // length at the rope's Thickness.
                ("LinkLength", Value::Number(0.0)),
                // Degrees each link turns about the rope from the one
                // before: 90 hooks a chain's links into each other.
                ("LinkTwist", Value::Number(90.0)),
            ],
            ClassName::GearConstraint => vec![
                // The joints it couples: hinges, cylindrical or prismatic
                // constraints (a turning joint and a sliding one make a
                // rack and pinion).
                ("Joint0", Value::Instance(None)),
                ("Joint1", Value::Instance(None)),
                // How far Joint1 moves for each of Joint0's: turns for each
                // turn, or units for each turn (or unit) with a slide.
                ("Ratio", Value::Number(1.0)),
                // Opposite: like two gears that mesh. Same: like a belt.
                ("Direction", enum_item("GearDirection", "Opposite")),
                ("Enabled", Value::Bool(true)),
            ],
            ClassName::LinearVelocity => {
                let mut properties = mover_properties();
                properties.extend([
                    // Units a second, in the RelativeTo frame's axes.
                    (
                        "VectorVelocity",
                        Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
                    ),
                    // The most force it pushes with to keep that speed.
                    ("MaxForce", Value::Number(100_000.0)),
                    ("RelativeTo", relative_to("World")),
                ]);
                properties
            }
            ClassName::AngularVelocity => {
                let mut properties = mover_properties();
                properties.extend([
                    // Radians a second around each axis of the RelativeTo
                    // frame.
                    (
                        "AngularVelocity",
                        Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
                    ),
                    ("MaxTorque", Value::Number(100_000.0)),
                    ("RelativeTo", relative_to("World")),
                ]);
                properties
            }
            ClassName::VectorForce => {
                let mut properties = mover_properties();
                properties.extend([
                    ("Force", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                    ("RelativeTo", relative_to("Attachment0")),
                    // Off, it pushes at Attachment0, so a force off the
                    // center of mass turns the part too.
                    ("ApplyAtCenterOfMass", Value::Bool(false)),
                ]);
                properties
            }
            ClassName::Torque => {
                let mut properties = mover_properties();
                properties.extend([
                    ("Torque", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                    ("RelativeTo", relative_to("Attachment0")),
                ]);
                properties
            }
            ClassName::AlignPosition => {
                let mut properties = mover_properties();
                properties.extend([
                    // TwoAttachment follows Attachment1; OneAttachment goes
                    // to `Position`, in the world.
                    ("Mode", alignment_mode("PositionAlignmentMode")),
                    ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                    ("MaxForce", Value::Number(100_000.0)),
                    // Units a second.
                    ("MaxVelocity", Value::Number(100_000.0)),
                    // How quickly it gets there: about 1/Responsiveness
                    // seconds to close most of the gap.
                    ("Responsiveness", Value::Number(10.0)),
                    // On, it gets there as fast as MaxForce and MaxVelocity
                    // allow, whatever Responsiveness says.
                    ("RigidityEnabled", Value::Bool(false)),
                ]);
                properties
            }
            ClassName::AlignOrientation => {
                let mut properties = mover_properties();
                properties.extend([
                    // TwoAttachment turns to Attachment1; OneAttachment to
                    // `CFrame`'s rotation, in the world.
                    ("Mode", alignment_mode("OrientationAlignmentMode")),
                    ("Transform", Value::CFrame(CFrame::IDENTITY)),
                    ("MaxTorque", Value::Number(100_000.0)),
                    // Radians a second.
                    ("MaxAngularVelocity", Value::Number(100_000.0)),
                    ("Responsiveness", Value::Number(10.0)),
                    ("RigidityEnabled", Value::Bool(false)),
                ]);
                properties
            }
            ClassName::Camera => vec![
                // Where the viewpoint is and which way it looks, in degrees
                // like a Part's (Z, rolling, isn't drawn).
                ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
                // The vertical field of view, in degrees, from 1 to 120.
                ("FieldOfView", Value::Number(50.0)),
                // A real camera's lens (engineering toolkit M5, `optics.rs`):
                // Physical works the field of view out from the focal
                // length and sensor and blurs by f-stop and focus.
                ("LensMode", enum_item("CameraLensMode", "Simple")),
                // Millimetres.
                ("FocalLength", Value::Number(35.0)),
                ("SensorSize", enum_item("CameraSensorSize", "FullFrame")),
                // Millimetres, for SensorSize Custom.
                ("SensorWidth", Value::Number(36.0)),
                ("SensorHeight", Value::Number(24.0)),
                ("FStop", Value::Number(2.8)),
                // Units to what's sharp.
                ("FocusDistance", Value::Number(20.0)),
                ("ExposureMode", enum_item("CameraExposureMode", "Auto")),
                // Seconds the shutter is open, for ExposureMode Manual.
                ("ShutterSpeed", Value::Number(1.0 / 50.0)),
                ("ISO", Value::Number(100.0)),
                // Degrees of a frame the shutter is open: motion blur's length.
                ("ShutterAngle", Value::Number(180.0)),
                // A rig (`camera_rig.rs`): follow an Instance at an offset
                // (world axes, units), catching up over FollowDamping
                // seconds (0 is rigid), and look at another.
                ("FollowTarget", Value::Instance(None)),
                ("FollowOffset", Value::Vector3(Vector3::new(0.0, 6.0, 16.0))),
                ("FollowDamping", Value::Number(0.3)),
                ("LookAtTarget", Value::Instance(None)),
                // Shaking the picture, never the Camera: a handheld camera,
                // a dolly or a drone, by ShakeAmount, varied by ShakeSeed.
                // Not `Shake`: that is the method that shakes the view.
                ("ShakeStyle", enum_item("CameraShake", "None")),
                ("ShakeAmount", Value::Number(1.0)),
                ("ShakeSeed", Value::Number(0.0)),
            ],
            ClassName::SurfaceAppearance => {
                let map = |name| (name, Value::String(String::new()));
                let channel = |name, channel| (name, Value::TextureChannel(channel));
                vec![
                    // On a MeshPart, the model's material this replaces.
                    // Unused on a Part.
                    ("MaterialName", Value::String(String::new())),
                    // Multiplies the material's color.
                    ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                    // Texture files, relative to the project folder, such as
                    // "assets/textures/wood.png". Empty means none.
                    map("ColorMap"),
                    map("NormalMap"),
                    map("MetalnessMap"),
                    map("RoughnessMap"),
                    map("EmissiveMap"),
                    map("AmbientOcclusionMap"),
                    map("OpacityMap"),
                    map("SpecularMap"),
                    // Light is high: drawn as depth, `ParallaxDepth` units
                    // from its lightest to its darkest. Read in the opacity
                    // map's place, so a surface with an OpacityMap is flat.
                    map("HeightMap"),
                    // Fine grain tiled over the others up close (HDRP's
                    // packing: brightness, normal Y, smoothness, normal X).
                    // Read in the specular map's place.
                    map("DetailMap"),
                    // How the maps are read.
                    ("NormalStrength", Value::Number(1.0)),
                    ("NormalMapDirectX", Value::Bool(false)),
                    channel("MetalnessChannel", TextureChannel::Red),
                    channel("RoughnessChannel", TextureChannel::Red),
                    ("InvertRoughness", Value::Bool(false)),
                    channel("AmbientOcclusionChannel", TextureChannel::Red),
                    ("AmbientOcclusionStrength", Value::Number(1.0)),
                    channel("OpacityChannel", TextureChannel::Alpha),
                    ("InvertOpacity", Value::Bool(false)),
                    ("EmissiveStrength", Value::Number(1.0)),
                    ("ParallaxDepth", Value::Number(0.05)),
                    // A clear varnish over it (0 none to 1), and how
                    // blurred its reflection is.
                    ("ClearCoat", Value::Number(0.0)),
                    ("ClearCoatRoughness", Value::Number(0.05)),
                    // How many times the detail map repeats over the other
                    // maps, and how strongly it shows.
                    ("DetailTiling", Value::Number(8.0)),
                    ("DetailStrength", Value::Number(1.0)),
                    // Where the maps sit: `Tiling` repeats them that many
                    // times as often, then `Offset` shifts them, in copies
                    // of the texture, then `TextureRotation` turns them
                    // that many degrees about a copy's middle.
                    ("Tiling", Value::Vector2(Vector2::new(1.0, 1.0))),
                    ("Offset", Value::Vector2(Vector2::new(0.0, 0.0))),
                    ("TextureRotation", Value::Number(0.0)),
                ]
            }
        }
    }

    /// The names of this class's own events, such as `Touched` on a Part.
    /// Scripts reach them as `part.Touched` and connect handlers with
    /// `:Connect`. Every class also has the [`INSTANCE_EVENTS`].
    pub fn events(self) -> &'static [&'static str] {
        match self {
            ClassName::DataModel
            | ClassName::Workspace
            | ClassName::Lighting
            | ClassName::ReplicatedStorage
            | ClassName::ServerScriptService
            | ClassName::ServerStorage
            | ClassName::StarterPlayer
            | ClassName::StarterPlayerScripts
            | ClassName::Teams
            | ClassName::Team
            | ClassName::DataLayer
            | ClassName::VariantSet
            | ClassName::Variant
            | ClassName::VariantOverride
            | ClassName::Annotation
            | ClassName::Dimension
            | ClassName::SoundService
            | ClassName::SoundGroup
            | ClassName::ReverbSoundEffect
            | ClassName::EqualizerSoundEffect
            | ClassName::CompressorSoundEffect
            | ClassName::EchoSoundEffect
            | ClassName::DistortionSoundEffect
            | ClassName::PitchShiftSoundEffect
            | ClassName::LowPassSoundEffect
            | ClassName::HighPassSoundEffect
            | ClassName::ForceField
            | ClassName::PromptStyle
            | ClassName::GearConstraint
            | ClassName::Rope
            | ClassName::Cloth
            | ClassName::ClothSimulation
            | ClassName::Script
            | ClassName::LocalScript
            | ClassName::ModuleScript
            | ClassName::RemoteFunction
            | ClassName::BindableFunction
            | ClassName::Model
            | ClassName::Inventory
            | ClassName::ItemContainer
            | ClassName::HumanoidDescription
            | ClassName::GroupedParts
            | ClassName::Effect
            | ClassName::Folder
            | ClassName::SurfaceAppearance
            | ClassName::ScreenGui
            | ClassName::BillboardGui
            | ClassName::PointLight
            | ClassName::SpotLight
            | ClassName::RectLight
            | ClassName::ReflectionProbe
            | ClassName::LightProbeVolume
            | ClassName::Atmosphere
            | ClassName::Clouds
            | ClassName::Weather
            | ClassName::Season
            | ClassName::ClimateSeason
            | ClassName::Weathering
            | ClassName::OutlineEffect
            | ClassName::ColorCorrectionEffect
            | ClassName::DepthOfFieldEffect
            | ClassName::VignetteEffect
            | ClassName::FilmGrainEffect
            | ClassName::ChromaticAberrationEffect
            | ClassName::SharpenEffect
            | ClassName::SunRaysEffect
            | ClassName::LensFlareEffect
            | ClassName::MotionBlurEffect
            | ClassName::ExposureEffect
            | ClassName::FogEffect
            | ClassName::BloomEffect
            | ClassName::ParticleEmitter
            | ClassName::Terrain
            | ClassName::TerrainLayer
            | ClassName::SurfacePaint
            | ClassName::PaintLayer
            | ClassName::ScatterRule
            | ClassName::Biome
            | ClassName::TerrainPath
            | ClassName::GrassLayer
            | ClassName::BuildingGenerator
            | ClassName::StreetFixture
            | ClassName::Intersection
            | ClassName::FloorPlan
            | ClassName::PlanWall
            | ClassName::PlanRoom
            | ClassName::PlanStair
            | ClassName::PlanRoof
            | ClassName::PlanRailing
            | ClassName::PlanFence
            | ClassName::PlanRamp
            | ClassName::PlanColumn
            | ClassName::PlanBeam
            | ClassName::PlanSkylight
            | ClassName::PlanChimney
            | ClassName::PlanFixture
            | ClassName::PlanCeilingLight
            | ClassName::PlanGutter
            | ClassName::PlanDownspout
            | ClassName::PlanPorch
            | ClassName::PlanBay
            | ClassName::PlanBalcony
            | ClassName::PlanUnderlay
            | ClassName::Sketch
            | ClassName::SketchProfile
            | ClassName::SketchPoint
            | ClassName::Extrude
            | ClassName::SketchHole
            | ClassName::Sweep
            | ClassName::Revolve
            | ClassName::Loft
            | ClassName::Guide
            | ClassName::RoadSign
            | ClassName::TrafficSignal
            | ClassName::PedestrianSignal
            | ClassName::SignalCabinet
            | ClassName::WorkZoneDevice
            | ClassName::Train
            | ClassName::Station
            | ClassName::Ferry
            | ClassName::FerrySlip
            | ClassName::Airliner
            | ClassName::TransitLine
            | ClassName::TransitStop
            | ClassName::Checkpoint
            | ClassName::Spline
            | ClassName::SplinePoint
            | ClassName::SplineMesh
            | ClassName::SplineScatter
            | ClassName::Hedge
            | ClassName::Decal
            | ClassName::ProjectedDecal
            | ClassName::Camera
            | ClassName::Attachment
            | ClassName::VehicleWheel
            | ClassName::Ragdoll
            | ClassName::IKControl
            | ClassName::FaceControls
            | ClassName::LinearVelocity
            | ClassName::AngularVelocity
            | ClassName::VectorForce
            | ClassName::Torque
            | ClassName::AlignPosition
            | ClassName::AlignOrientation
            | ClassName::IntValue
            | ClassName::NumberValue
            | ClassName::StringValue
            | ClassName::BoolValue
            | ClassName::Vector3Value
            | ClassName::Color3Value
            | ClassName::CFrameValue
            | ClassName::ObjectValue => &[],
            // Fires with true and the Seat when the character sits, and
            // with false and the Seat it left when it stands.
            // `Landed` fires with how fast it was falling, in units a
            // second, as it lands.
            ClassName::ThirdPersonController | ClassName::FirstPersonController => {
                &["Seated", "Landed"]
            }
            // `HealthChanged` with the new health and the old, `Damaged`
            // with how much and what did it (or nil), `Died` once at 0.
            ClassName::Health => &["HealthChanged", "Damaged", "Died"],
            // `MoveToFinished(reached)` when a `MoveTo` ends, `StateChanged`
            // with the old and new `Enum.HumanoidStateType`, and `Died`
            // once when its Health reaches 0.
            ClassName::Humanoid => &["MoveToFinished", "StateChanged", "Died"],
            // Each with the Player, as they join (Phase 47) and as they
            // leave a hosted game (Phase 63); `PlayerFlagged` with the
            // Player and why, when the server catches what they sent
            // breaking a rule (multiplayer readiness MP3).
            ClassName::Players => &["PlayerAdded", "PlayerRemoving", "PlayerFlagged"],
            // With the message: `Text`, and `Player` (nil for a system
            // message), on each device once it arrives (Phase 67).
            ClassName::TextChatService => &["MessageReceived"],
            // A data layer was switched on or off (R16.4), on every device.
            ClassName::DataLayerService => &["LayerChanged"],
            // Each with the character Model: `CharacterAdded` once it's in
            // the Workspace, `CharacterRemoving` as it goes.
            ClassName::Player => &["CharacterAdded", "CharacterRemoving"],
            // Each with the Player, but `PromptShown` and `PromptHidden`.
            ClassName::ProximityPrompt => &[
                "Triggered",
                "TriggerEnded",
                "PromptShown",
                "PromptHidden",
                "PromptButtonHoldBegan",
                "PromptButtonHoldEnded",
            ],
            // Each with the Player who clicked or pointed.
            ClassName::ClickDetector => &[
                "MouseClick",
                "RightMouseClick",
                "MouseHoverEnter",
                "MouseHoverLeave",
            ],
            // `Opened` and `Closed` as IsOpen changes, `StateChanged` with
            // "Open", "Closed", "Locked" or "Unlocked", and `Denied` with the
            // Player and why ("Locked" or "NoPower").
            ClassName::Mechanism | ClassName::PlanOpening => {
                &["Opened", "Closed", "StateChanged", "Denied"]
            }
            // With the Player who walked into it.
            ClassName::Pickup => &["Collected"],
            ClassName::MovingPlatform => &[],
            // With the Player who pressed Start.
            ClassName::TitleScreen => &["Started"],
            // With the Player who won, or lost.
            ClassName::GameResult => &["Won", "Lost"],
            // With the Player who reached the goal first; and the pointer
            // coming onto or going off it, as a Label's.
            ClassName::Counter => &["GoalReached", "MouseEnter", "MouseLeave"],
            // In and out of the hand, and the Primary action pressed and
            // let go while it's in the hand.
            ClassName::Tool => &["Equipped", "Unequipped", "Activated", "Deactivated"],
            // `AttackStarted` with the attack's name; `Hit` with the Model
            // struck, the damage and the blow's weight ("Light", "Medium",
            // "Heavy", "Knockdown"); `Blocked` with the Model that blocked
            // and whether its guard broke; `Parried` with the Model that
            // parried it; `KnockedOut` with the Model its blow took to 0
            // Health.
            ClassName::Fighter => &["AttackStarted", "Hit", "Blocked", "Parried", "KnockedOut"],
            // `Activated` with the Player who activated it (nil for a
            // Script), `Ended` with whether it was cancelled, and
            // `CooldownChanged` with the seconds left, as a cooldown starts
            // and ends.
            ClassName::Ability => &["Activated", "Ended", "CooldownChanged"],
            // `PlayerSensed` / `PlayerLost` fire with "Sight" or "Hearing"
            // and the Player when it starts or stops seeing/hearing a
            // player's character;
            // `DestinationReached` fires when it arrives at its Destination.
            ClassName::NavigationAgent => &["PlayerSensed", "PlayerLost", "DestinationReached"],
            // The clock: `DayStarted` (year, day of the year) at midnight,
            // `Sunrise` and `Sunset`, `SeasonChanged` (the new season) and
            // `YearStarted` (the new year), as Day passes them.
            ClassName::Climate => &[
                "DayStarted",
                "Sunrise",
                "Sunset",
                "SeasonChanged",
                "YearStarted",
            ],
            // Fires once when it breaks past its BreakForce or BreakTorque.
            ClassName::WeldConstraint
            | ClassName::HingeConstraint
            | ClassName::BallSocketConstraint
            | ClassName::PrismaticConstraint
            | ClassName::CylindricalConstraint
            | ClassName::SpringConstraint
            | ClassName::RopeConstraint
            | ClassName::RodConstraint => &["Broken"],
            // Fires when its part is replaced by its pieces.
            ClassName::Fracture => &["Shattered"],
            // Fires when a sound that isn't looped plays to its end.
            ClassName::Sound => &["Ended"],
            // `StateChanged` fires with the new state's name and the old
            // one's; `AnimationEvent` with an event's name, as a clip passes it.
            ClassName::Animator => &["StateChanged", "AnimationEvent"],
            // `Completed` when `animation:Play()` finishes a clip that
            // doesn't loop; `AnimationEvent` with an event's name as it passes.
            ClassName::Animation => &["Completed", "AnimationEvent"],
            // `Stopped` when it stops (after its fade); `KeyframeReached`
            // with an event's name as it passes, which
            // `GetMarkerReachedSignal(name)` hears one name of.
            ClassName::AnimationTrack => &["Stopped", "KeyframeReached"],
            // `Completed` once when it reaches its end (or is skipped there);
            // `EventReached` with an event track's name as it passes.
            ClassName::Sequence => &["Completed", "EventReached"],
            // Fires with "End" or "Start" when it reaches an end of its
            // spline (and comes round to the start of a Closed one).
            ClassName::SplineFollower => &["Reached"],
            // Fire on both parts when two parts start and stop touching.
            ClassName::Part
            | ClassName::MeshPart
            | ClassName::UnionOperation
            | ClassName::NegateOperation
            | ClassName::Seat
            | ClassName::VehicleSeat
            | ClassName::DamageZone
            | ClassName::ReverbZone
            | ClassName::GraphicsVolume
            | ClassName::WeatherVolume
            | ClassName::WaterVolume
            | ClassName::SpawnLocation => &["Touched", "TouchEnded"],
            // `OnServerEvent` fires in Scripts for each `FireServer`, and
            // `OnClientEvent` in LocalScripts for each `FireClient`.
            ClassName::RemoteEvent => &["OnServerEvent", "OnClientEvent"],
            // Fires on the same side, with what `Fire` was given.
            ClassName::BindableEvent => &["Event"],
            // `MouseEnter` and `MouseLeave` fire in LocalScripts when the
            // pointer comes onto or goes off the element, as `:hover` does.
            ClassName::Frame
            | ClassName::TextLabel
            | ClassName::ImageLabel
            | ClassName::PageLayout
            | ClassName::Table
            | ClassName::ScrollingFrame => &["MouseEnter", "MouseLeave"],
            // `ValueChanged` fires on both sides, with the new value, whenever
            // `Value` changes: dragged, clicked, picked or set by a script.
            ClassName::Slider
            | ClassName::Toggle
            | ClassName::Dropdown
            | ClassName::ProgressBar => &["ValueChanged", "MouseEnter", "MouseLeave"],
            // `ItemDropped(itemId, fromGrid, slot)` fires in ClientScripts
            // when an item is dragged onto it from a grid (itself too).
            ClassName::ItemGrid => &["ItemDropped", "MouseEnter", "MouseLeave"],
            ClassName::TextButton => &["Activated", "MouseEnter", "MouseLeave"],
            // `FocusLost` fires in LocalScripts when the player finishes
            // typing: Enter on one line, or a click away (and Enter, on one
            // line only).
            ClassName::TextBox => &["FocusLost", "MouseEnter", "MouseLeave"],
        }
    }
}

/// What every widget (Slider, Toggle, Dropdown, ProgressBar) has, as other
/// GUI elements do, starting at `size` with `background` at `transparency`.
fn widget_properties(
    size: UDim2,
    background: Color3,
    transparency: f64,
) -> Vec<(&'static str, Value)> {
    vec![
        ("Class", Value::String(String::new())),
        ("Id", Value::String(String::new())),
        ("Position", Value::UDim2(UDim2::default())),
        ("Size", Value::UDim2(size)),
        ("BackgroundColor", Value::Color3(background)),
        ("BackgroundTransparency", Value::Number(transparency)),
        ("Visible", Value::Bool(true)),
        // Off: greyed out by `:disabled`, and it can't be changed by the pointer.
        ("Interactable", Value::Bool(true)),
        ("Tooltip", Value::String(String::new())),
        // Siblings are drawn lowest first (ties keep tree order), and
        // the one on top takes the pointer. CSS `z-index` wins.
        ("ZIndex", Value::Number(1.0)),
        // Degrees clockwise: it's drawn and hit turned around its middle.
        // Layout doesn't change.
        ("Rotation", Value::Number(0.0)),
    ]
}

/// What every sound effect has (Phase 52), then its own `settings`.
/// Effects with a higher `Priority` come first; equal ones keep their
/// order among the children.
fn sound_effect_properties<const N: usize>(
    settings: [(&'static str, Value); N],
) -> Vec<(&'static str, Value)> {
    let mut properties = vec![
        // Off, it's passed by as if it weren't there.
        ("Enabled", Value::Bool(true)),
        ("Priority", Value::Number(0.0)),
    ];
    properties.extend(settings);
    properties
}

/// What every joint constraint has (Phase 36): the Attachments it joins,
/// whether it acts, and whether the game draws it.
fn joint_properties() -> Vec<(&'static str, Value)> {
    let mut properties = vec![
        ("Attachment0", Value::Instance(None)),
        ("Attachment1", Value::Instance(None)),
        // Off, it doesn't hold the parts at all.
        ("Enabled", Value::Bool(true)),
        // On, the game draws it (a coil, rope, rod or axle) in `Color`.
        ("Visible", Value::Bool(false)),
        ("Color", Value::Color3(Color3::new(0.62, 0.64, 0.68))),
    ];
    properties.extend(break_properties());
    properties
}

/// What makes a joint or weld break (Phase 42): past `BreakForce` (mass
/// times units a second squared) or `BreakTorque` it turns itself off and
/// fires `Broken`. 0 never breaks.
fn break_properties() -> [(&'static str, Value); 2] {
    [
        ("BreakForce", Value::Number(0.0)),
        ("BreakTorque", Value::Number(0.0)),
    ]
}

/// A Fracture's `Pattern` item: Uniform or Impact.
fn fracture_pattern(item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "FracturePattern".to_owned(),
        item: item.to_owned(),
    })
}

/// A Fracture's `DamageMode` item: Shatter or Progressive.
fn fracture_damage_mode(item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "FractureDamageMode".to_owned(),
        item: item.to_owned(),
    })
}

/// What turns a hinge, or a cylindrical constraint around its axis:
/// `actuator` is None, Motor (spins at `AngularVelocity` radians a second,
/// with at most `MotorMaxTorque`), Servo (turns to `TargetAngle` degrees
/// at up to `AngularSpeed` radians a second, with at most `ServoMaxTorque`)
/// or Spring (pulls back toward `TargetAngle` with `AngularStiffness`,
/// slowed by `AngularDamping`). With None, `AngularFriction` is the torque
/// it takes to turn it at all.
fn turn_actuator(actuator: &'static str) -> [(&'static str, Value); 9] {
    [
        (actuator, actuator_type("None")),
        ("AngularVelocity", Value::Number(0.0)),
        ("MotorMaxTorque", Value::Number(100_000.0)),
        ("TargetAngle", Value::Number(0.0)),
        ("AngularSpeed", Value::Number(2.0)),
        ("ServoMaxTorque", Value::Number(100_000.0)),
        ("AngularStiffness", Value::Number(200.0)),
        ("AngularDamping", Value::Number(100.0)),
        ("AngularFriction", Value::Number(0.0)),
    ]
}

/// What slides a prismatic or cylindrical constraint along its axis: limits
/// in units along `Attachment0`'s X axis, and a motor (`Velocity` units a
/// second, with at most `MotorMaxForce`) or a servo (to `TargetPosition` at
/// up to `Speed`, with at most `ServoMaxForce`), or a spring (pulled back
/// toward `TargetPosition` with `Stiffness`, slowed by `Damping`). With
/// None, `Friction` is the force it takes to slide it at all.
fn slide_actuator() -> [(&'static str, Value); 12] {
    [
        ("LimitsEnabled", Value::Bool(false)),
        ("LowerLimit", Value::Number(-5.0)),
        ("UpperLimit", Value::Number(5.0)),
        ("ActuatorType", actuator_type("None")),
        ("Velocity", Value::Number(0.0)),
        ("MotorMaxForce", Value::Number(100_000.0)),
        ("TargetPosition", Value::Number(0.0)),
        ("Speed", Value::Number(5.0)),
        ("ServoMaxForce", Value::Number(100_000.0)),
        ("Stiffness", Value::Number(200.0)),
        ("Damping", Value::Number(20.0)),
        ("Friction", Value::Number(0.0)),
    ]
}

/// An item of `enum_name`, as a property's default.
fn enum_item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// An `ActuatorType` item: None, Motor, Servo or Spring.
fn actuator_type(item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "ActuatorType".to_owned(),
        item: item.to_owned(),
    })
}

/// What every mover has (Phase 37): the Attachment it acts on, the one it
/// may follow or measure from, and whether it acts.
fn mover_properties() -> Vec<(&'static str, Value)> {
    vec![
        ("Attachment0", Value::Instance(None)),
        ("Attachment1", Value::Instance(None)),
        ("Enabled", Value::Bool(true)),
    ]
}

/// An `ActuatorRelativeTo` item: the frame a mover's vector is in
/// (World, Attachment0 or Attachment1).
fn relative_to(item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "ActuatorRelativeTo".to_owned(),
        item: item.to_owned(),
    })
}

/// An align's `Mode` (`enum_name` is PositionAlignmentMode or
/// OrientationAlignmentMode), TwoAttachment to start with.
fn alignment_mode(enum_name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: "TwoAttachment".to_owned(),
    })
}

/// A MeshPart's or UnionOperation's `CollisionFidelity` item: Default,
/// Box, Hull or PreciseConvexDecomposition.
/// A part's `WeatherSurface` (`Enum.WeatherSurface`): Auto, as the sky
/// over it says.
fn weather_surface() -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "WeatherSurface".to_owned(),
        item: "Auto".to_owned(),
    })
}

fn collision_fidelity(item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "CollisionFidelity".to_owned(),
        item: item.to_owned(),
    })
}

/// What Parts and MeshParts share about what they collide with, touch and
/// are found by (Phase 38).
/// How water looks: a Terrain's flood and painted water, and a WaterVolume
/// (`docs/rendering/water.md`).
fn water_look_properties() -> [(&'static str, Value); 14] {
    [
        ("WaterColor", Value::Color3(Color3::new(0.02, 0.16, 0.22))),
        ("WaterClarity", Value::Number(4.0)),
        ("WaveHeight", Value::Number(0.25)),
        ("WaveLength", Value::Number(12.0)),
        ("WaveSpeed", Value::Number(1.0)),
        ("WaveDirection", Value::Number(0.0)),
        ("WaveVariation", Value::Number(0.6)),
        // The long swell under the waves (`core::water::waves`): none by
        // default, so water made before it is as it was.
        ("SwellHeight", Value::Number(0.0)),
        ("SwellLength", Value::Number(160.0)),
        ("SwellDirection", Value::Number(0.0)),
        // Silt, clay or algae held in the water (0 to 1): it clouds sooner
        // and takes that colour. None by default, as before.
        ("WaterTurbidity", Value::Number(0.0)),
        (
            "TurbidityColor",
            Value::Color3(Color3::new(0.42, 0.36, 0.26)),
        ),
        // 0 to 1: how much what's seen through it takes the water's colour
        // as it gets deeper (amber through tannin, cyan through the sea).
        ("DepthTint", Value::Number(0.0)),
        // 0 to 1: small rings now and then on calm water (insects,
        // bubbles, drips).
        ("Disturbance", Value::Number(0.0)),
    ]
}

/// What water does to what's in it (`core::water::WaterPhysics`; advanced
/// physics AP1).
fn water_physics_properties() -> [(&'static str, Value); 7] {
    [
        // Like parts' Density: 1 is fresh water's, so Wood floats, Metal
        // sinks and Plastic (1.0) hovers.
        (
            "FluidDensity",
            Value::Number(crate::water::DEFAULT_FLUID_DENSITY as f64),
        ),
        // How fast what's under water loses its speed and spin against it,
        // per second.
        ("FluidDrag", Value::Number(1.0)),
        ("FluidAngularDrag", Value::Number(1.0)),
        // How the water flows, in units a second.
        ("WaterCurrent", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
        // Whether it holds things up, and whether characters swim in it.
        ("Buoyancy", Value::Bool(true)),
        ("Swimmable", Value::Bool(true)),
        // On, what floats rides the waves; off, the surface at rest.
        ("WavePhysics", Value::Bool(false)),
    ]
}

fn collision_properties() -> [(&'static str, Value); 3] {
    [
        // The collision group it's in (`CollisionGroups`). A name that
        // isn't registered counts as Default.
        (
            "CollisionGroup",
            Value::String(crate::DEFAULT_GROUP.to_owned()),
        ),
        // Off, scripts' raycasts, shape casts and overlap queries pass it by.
        ("CanQuery", Value::Bool(true)),
        // Off, it fires no Touched or TouchEnded, and nothing touching it
        // does for it.
        ("CanTouch", Value::Bool(true)),
    ]
}

/// What Parts and MeshParts share about how they move (Phase 34). Parts
/// welded together move as one assembly (Phase 35).
fn body_properties() -> [(&'static str, Value); 7] {
    [
        // On, the part adds no mass to an assembly it shares with other
        // parts. A part alone keeps its own mass.
        ("Massless", Value::Bool(false)),
        // Density, friction, bounce and their weights; nil uses the
        // material's (`Material::physical`). MeshParts have no Material and
        // use Plastic's.
        ("CustomPhysicalProperties", Value::PhysicalProperties(None)),
        // How fast the part moves, in units a second, and spins, in radians
        // a second around each axis. Physics writes them as it moves the
        // part; a script or the editor can set them to throw it.
        (
            "AssemblyLinearVelocity",
            Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
        ),
        (
            "AssemblyAngularVelocity",
            Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
        ),
        // Air resistance (cohesion pass CW6.2): how quickly the assembly's
        // speed and spin die away by themselves, each second, as a share of
        // what they are. Read from the assembly's root part.
        ("LinearDrag", Value::Number(0.0)),
        ("AngularDrag", Value::Number(DEFAULT_ANGULAR_DRAG)),
        // Extra spin slowing while the assembly touches anything, so a ball
        // rolls to a stop on the ground but not in the air.
        ("RollingFriction", Value::Number(0.0)),
    ]
}

/// `AngularDrag`'s default: every spinning body always slowed this much,
/// since rapier has no rolling resistance of its own.
pub const DEFAULT_ANGULAR_DRAG: f64 = 0.5;

/// Where a light or ParticleEmitter is when it isn't inside a part, as in
/// Unreal, where a light needs no mesh: its place and turn in the world, in
/// a Part's terms (units; degrees, Z then X then Y). Inside a part it
/// shines from the part and these aren't used.
/// A PaintLayer's properties: its look (a built-in `Material`, or a
/// material file in `MaterialVariant`, or texture maps, which win over the
/// `Material` when `ColorMap` is set), read as a TerrainLayer's maps are,
/// and how it tiles and blends.
fn paint_layer_properties() -> Vec<(&'static str, Value)> {
    vec![
        ("Material", Value::Material(Material::Brick)),
        // A material file (`assets/materials/…`) drawn instead, as on a part.
        ("MaterialVariant", Value::String(String::new())),
        // Tints the look (white keeps its own colours).
        ("Color", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
        ("ColorMap", Value::String(String::new())),
        ("NormalMap", Value::String(String::new())),
        ("RoughnessMap", Value::String(String::new())),
        ("MetalnessMap", Value::String(String::new())),
        ("AmbientOcclusionMap", Value::String(String::new())),
        // Light means high: where layers meet, the higher one shows
        // through (moss in the joints of brick, not over its faces).
        ("HeightMap", Value::String(String::new())),
        ("Metalness", Value::Number(0.0)),
        ("Roughness", Value::Number(0.8)),
        ("NormalStrength", Value::Number(1.0)),
        ("NormalMapDirectX", Value::Bool(false)),
        (
            "RoughnessChannel",
            Value::TextureChannel(TextureChannel::Red),
        ),
        ("InvertRoughness", Value::Bool(false)),
        (
            "MetalnessChannel",
            Value::TextureChannel(TextureChannel::Red),
        ),
        (
            "AmbientOcclusionChannel",
            Value::TextureChannel(TextureChannel::Red),
        ),
        // Units one copy of the textures covers (as a part's TileSize, so a
        // Brick layer's bricks are a Brick part's size), and its turn in
        // degrees.
        ("TileSize", Value::Number(8.0)),
        ("TextureRotation", Value::Number(0.0)),
        // 0 to 1: mixes in a larger, turned copy so repeats show less.
        ("AntiTiling", Value::Number(0.5)),
        // 0 to 1: how sharply it meets the layers under it where they have
        // height maps (0 fades evenly).
        ("HeightBlend", Value::Number(0.5)),
    ]
}

pub fn free_standing_properties() -> Vec<(&'static str, Value)> {
    vec![
        ("Position", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
        ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
    ]
}

/// Which of its sketch's closed shapes a sketch feature (Extrude, Sweep,
/// Revolve) is made from.
fn shapes_property() -> Vec<(&'static str, Value)> {
    vec![
        // The names of the sketch's shapes it uses, one per line; shapes
        // inside one of them go with it (holes). "" uses every shape.
        ("Shapes", Value::String(String::new())),
    ]
}

/// The settings every sketch feature and hole shares: the copies it sets
/// out of itself (sketch modeling, stage 4), its formulas, and whether
/// it's on (tool comparison stage 9).
fn pattern_properties() -> Vec<(&'static str, Value)> {
    vec![
        // None, or copies in a Row (each PatternSpacing on from the last),
        // a Grid (PatternCount across the sketch's X by PatternRows along
        // its Y, PatternSpacing apart) or a Circle (PatternCount round
        // PatternCenter through PatternAngle degrees).
        ("Pattern", enum_item("SketchPattern", "None")),
        ("PatternCount", Value::Number(3.0)),
        ("PatternRows", Value::Number(2.0)),
        ("PatternSpacing", Value::Vector2(Vector2::new(4.0, 4.0))),
        ("PatternCenter", Value::Vector2(Vector2::new(0.0, 0.0))),
        ("PatternAngle", Value::Number(360.0)),
        // One line a setting, worked out from parameters (number
        // attributes of this or any ancestor): `Distance = Height * 2`,
        // `Size.X = Width`. "" for none.
        ("Formulas", Value::String(String::new())),
        // Off, it makes nothing and cuts nothing, as if it weren't there,
        // and keeps its settings for when it's turned on again.
        ("Enabled", Value::Bool(true)),
    ]
}

fn movement_properties() -> Vec<(&'static str, Value)> {
    vec![
        // On, a skinned character plants its feet on slopes and stairs and
        // lowers its hips to match, on each device.
        ("FootPlacement", Value::Bool(false)),
        // 0 to 1: how much a skinned character's body leans the way it
        // moves (into turns, forward setting off, back pulling up, into a
        // climb); 0 doesn't lean.
        ("BodyLean", Value::Number(0.0)),
        // "Walk", "Run" or "Crouch". Any other name is a custom mode that
        // scripts move; "" clears it back to the built-in mode it replaced.
        ("Movement", Value::String("Walk".to_owned())),
        // Advanced physics AP2e. Setting a new preset's name writes its
        // values into the movement properties below (`movement_preset`):
        // Classic (these defaults), Realistic, Arcade, Platformer or
        // Shooter. Custom, or the name it has, writes nothing.
        ("MovementPreset", Value::String("Classic".to_owned())),
        // On, a skinned character looks around while it plays: into its
        // turns, at people near it, and, for the player's own character,
        // where the camera looks. Its head, neck and eyes turn.
        ("LookAround", Value::Bool(false)),
        // What the character looks at above all else (a Part, an
        // Attachment, or a Model's head), even with LookAround off; none
        // for none.
        ("LookTarget", Value::Instance(None)),
        // On, a skinned character puts a hand on a wall it's close beside
        // and rests one on a rail or table top at waist height, on each
        // device.
        ("HandPlacement", Value::Bool(false)),
        // Units a second across flat ground.
        ("WalkSpeed", Value::Number(16.0)),
        ("RunSpeed", Value::Number(32.0)),
        // Units a second a run builds up to while Run stays held on the
        // ground, over SprintBuildTime seconds (2026-12-25). 0, or no more
        // than RunSpeed, never sprints: Run stays at RunSpeed.
        ("SprintSpeed", Value::Number(0.0)),
        ("SprintBuildTime", Value::Number(1.0)),
        // How high a jump rises, in units.
        ("JumpHeight", Value::Number(7.2)),
        // Set true to jump once from the ground. The controller sets
        // it back to false on its next step, in the air or not.
        ("Jump", Value::Bool(false)),
        // The steepest ground it walks up, in degrees from flat.
        ("MaxSlopeAngle", Value::Number(45.0)),
        // The tallest ledge it steps onto without jumping, in units.
        ("MaxStepHeight", Value::Number(1.0)),
        // Set true to crouch, false to stand. Standing waits until
        // nothing overhead is in the way.
        ("Crouch", Value::Bool(false)),
        // How tall the character is while crouched, in units.
        ("CrouchHeight", Value::Number(3.0)),
        // 0 to 1: how much of its walk or run speed it keeps crouched.
        ("CrouchSpeedScale", Value::Number(0.5)),
        // 0 to 1: how much of the Weather's SnowSlowdown it feels wading
        // through deep snow (0 isn't slowed).
        ("SnowSpeedScale", Value::Number(1.0)),
        // Advanced physics AP1d. In swimmable water this deep (a share of
        // its height, from its feet: 0.7 is the chest) the character swims.
        ("SwimDepth", Value::Number(0.7)),
        // Units a second it swims across, and up or down (Jump rises to
        // the surface, Crouch dives).
        ("SwimSpeed", Value::Number(12.0)),
        ("SwimVerticalSpeed", Value::Number(8.0)),
        // Advanced physics AP2a. How hard it pushes the loose parts it
        // walks into, in force units (mass times units a second squared);
        // 0 doesn't push, and loose parts are walls, as before.
        ("PushForce", Value::Number(0.0)),
        // Advanced physics AP2b, how movement feels; each default is how
        // characters always moved. Units a second squared it speeds up at
        // toward the way it's asked to go, and slows at when let go (0:
        // at once).
        ("Acceleration", Value::Number(0.0)),
        ("Deceleration", Value::Number(0.0)),
        // 0 to 1: how much of that steering it has in the air.
        ("AirControl", Value::Number(1.0)),
        // Seconds after walking off an edge that a jump still works, and
        // that a Jump pressed in the air is kept for landing.
        ("CoyoteTime", Value::Number(0.0)),
        ("JumpBuffer", Value::Number(0.0)),
        // Jumps before landing, the first one included.
        ("MaxJumps", Value::Number(1.0)),
        // 0 to 1: how much of its rising speed a jump loses when Jump is
        // let go early (a short hop).
        ("JumpCutoff", Value::Number(0.0)),
        // The fastest it falls, units a second (0: no limit).
        ("TerminalVelocity", Value::Number(0.0)),
        // How strongly the Workspace's Gravity pulls this character, as a
        // share (1: fully). JumpHeight is still how high a jump reaches, so
        // a lower scale is a longer, slower arc of the same height.
        ("GravityScale", Value::Number(1.0)),
        // Above 0: speeding up and slowing down scale with how much the
        // ground grips (Ice slides), times this.
        ("GroundFriction", Value::Number(0.0)),
        // Advanced physics AP2c. How the character finds walls: "Rays"
        // (the default, as always) or "Sweep", which also sweeps its
        // body's shape, so thin rails and pillars between the rays stop
        // it too.
        ("CollisionMode", Value::String("Rays".to_owned())),
        // Advanced physics AP2d. Units a second it climbs ladders (parts
        // tagged "Ladder") at; 0 never climbs. With WallClimb on, it climbs
        // any wall too steep to walk on as well.
        ("ClimbSpeed", Value::Number(8.0)),
        ("WallClimb", Value::Bool(false)),
        // Above MaxStepHeight: ledges whose top is no higher than this over
        // the feet are climbed onto (a mantle; a vault over a thin wall).
        // 0 never mantles. LedgeGrab: falling into a ledge within the
        // hands' reach hangs from it.
        ("MantleHeight", Value::Number(0.0)),
        ("LedgeGrab", Value::Bool(false)),
        // 2026-12-29. Units a second a hang goes along its ledge; 0 goes
        // at ClimbSpeed, as it always did.
        ("ShimmySpeed", Value::Number(0.0)),
        // 2026-12-29. Units a second a pull-up from a hang rises; 0 rises
        // at ClimbSpeed and ends as a mantle does, as it always did.
        ("PullUpSpeed", Value::Number(0.0)),
        // Jump in the air beside a wall jumps off it, kicked away; and on
        // ground steeper than MaxSlopeAngle the character slides down.
        ("WallJump", Value::Bool(false)),
        ("SlopeSlide", Value::Bool(false)),
        // 2026-12-29. Crouch pressed while it runs on the ground slides it
        // along the ground, low, at the speed it ran; the slide slows by
        // SlideFriction units a second, each second, and ends at a
        // crouched walk's speed.
        ("RunSlide", Value::Bool(false)),
        ("SlideFriction", Value::Number(14.0)),
        // 2026-12-29. A fall from higher than HardLandingHeight units lands
        // hard: slowed for about half a second, no jump for the first
        // fifth. With LandingRoll on, a hard landing at a run rolls on at
        // its speed instead. 0 never lands hard.
        ("HardLandingHeight", Value::Number(0.0)),
        ("LandingRoll", Value::Bool(false)),
        // True while it sits on a Seat. Set false to stand it up.
        ("Sit", Value::Bool(false)),
        // Phase 46. Where a controller that doesn't receive input walks:
        // a direction across the ground (its length up to 1 is how much of
        // its speed). The player's controller walks it while no move key
        // is held. Humanoid:Move and MoveTo set it.
        ("MoveDirection", Value::Vector3(Vector3::new(0.0, 0.0, 0.0))),
        // On, the controller neither moves nor jumps the character.
        ("PlatformStand", Value::Bool(false)),
        // On, the character turns to face the way it walks (a first-person
        // one, the way the camera looks).
        ("AutoRotate", Value::Bool(true)),
        // The fastest it turns to face the way it walks, in degrees a
        // second; it eases into the turn under that. 0 turns at once.
        ("TurnSpeed", Value::Number(720.0)),
    ]
}

impl fmt::Display for ClassName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::{ClassName, INSTANCE_EVENTS};

    #[test]
    fn names_round_trip() {
        for class in ClassName::ALL {
            assert_eq!(ClassName::from_name(class.as_str()), Some(class));
        }
        assert_eq!(ClassName::from_name("part"), None);
        assert_eq!(ClassName::from_name("Button"), Some(ClassName::TextButton));
    }

    #[test]
    fn is_a_follows_the_class_hierarchy() {
        assert!(ClassName::Part.is_a("BasePart"));
        assert!(ClassName::MeshPart.is_a("BasePart"));
        assert!(!ClassName::Frame.is_a("BasePart"));
        assert!(ClassName::Frame.is_a("GuiObject"));
        assert!(ClassName::LocalScript.is_a("Script"));
        assert!(!ClassName::Script.is_a("ClientScript"));
        for class in ClassName::ALL {
            assert!(class.is_a("Instance") && class.is_a(class.as_str()));
        }
    }

    #[test]
    fn a_weather_volume_is_an_invisible_part_that_shelters_by_default() {
        use crate::{Color3, Value, Vector3};
        let class = ClassName::WeatherVolume;
        assert!(class.is_part() && class.is_base_part() && class.is_a("BasePart"));
        assert!(class.is_a("Part") && !class.is_a("GraphicsVolume"));
        let properties = class.default_properties();
        let value = |name: &str| {
            properties
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, value)| value.clone())
        };
        // A box to walk into and not see, nothing to bump into or click.
        for (name, expected) in [
            ("Anchored", Value::Bool(true)),
            ("CanCollide", Value::Bool(false)),
            ("CanQuery", Value::Bool(false)),
            ("Transparency", Value::Number(1.0)),
            ("CastShadow", Value::Bool(false)),
            ("Size", Value::Vector3(Vector3::new(20.0, 12.0, 20.0))),
            // A shelter until told otherwise: no drops, bare and dry.
            ("Enabled", Value::Bool(true)),
            ("Precipitation", Value::Bool(false)),
            ("Snow", Value::Number(0.0)),
            ("Wetness", Value::Number(0.0)),
            ("BlendDistance", Value::Number(1.0)),
            ("Priority", Value::Number(0.0)),
        ] {
            assert_eq!(value(name), Some(expected), "{name}");
        }
        // Its own color, to tell it from a GraphicsVolume when it's shown.
        let color = |class: ClassName| {
            class
                .default_properties()
                .into_iter()
                .find(|(n, _)| *n == "Color")
                .map(|(_, value)| value)
        };
        assert_eq!(
            color(class),
            Some(Value::Color3(Color3::new(0.35, 0.75, 0.9)))
        );
        assert_ne!(color(class), color(ClassName::GraphicsVolume));
        // Everything else a Part has but `WeatherSurface` and
        // `TerrainBlend` (it's a box to be in, not a surface the weather
        // lands on or that grows out of the ground), with no property
        // named twice.
        for (name, _) in ClassName::Part.default_properties() {
            let surface_only = matches!(name, "WeatherSurface" | "TerrainBlend");
            assert_eq!(value(name).is_some(), !surface_only, "{name}");
        }
        let mut names: Vec<_> = properties.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        let count = names.len();
        names.dedup();
        assert_eq!(names.len(), count);
        assert_eq!(class.events(), ClassName::Part.events());
    }

    #[test]
    fn event_names_never_clash_with_property_names() {
        for class in ClassName::ALL {
            for event in class.events().iter().chain(&INSTANCE_EVENTS) {
                let clashes = class
                    .default_properties()
                    .iter()
                    .any(|(name, _)| name == event);
                assert!(!clashes, "{class}.{event} is both an event and a property");
                assert!(
                    !INSTANCE_EVENTS.contains(event) || !class.events().contains(event),
                    "{class} lists {event}, which every Instance already has"
                );
            }
        }
    }
}
