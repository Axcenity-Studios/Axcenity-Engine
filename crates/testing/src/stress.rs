//! Stress scenes (performance initiative PI-8): one workload of the
//! brief's table at a time, at three sizes, so each host's `--bench` and
//! `axcenity-bench-check` can step it up and see where it stops scaling.
//! `axcenity-test --make-stress <folder> --workload <workload> --level
//! <level>` writes one.
//!
//! | Workload | Low | Mainstream | High |
//! |---|---|---|---|
//! | `parts`: anchored parts in Models of 10 on a grid | 10,000 | 50,000 | 100,000 |
//! | `lights`: PointLights without shadows over a floor | 100 | 400 | 1,000 |
//! | `bodies`: unanchored blocks stacked in columns, 1% lifted again every second | 1,000 | 4,000 | 10,000 |
//! | `particles`: eight emitters' particles out at once | 100,000 | 400,000 | 1,000,000 |
//! | `characters`: animation's Noodle with an Animator | 100 | 400 | 1,000 |
//! | `grass`: a Wild Meadow GrassLayer over 1,024 units of rolling terrain, drawn this far (units) | 80 | 150 | 300 |
//! | `terrain`: the same terrain bare, the grass scenes' baseline (units across) | 1,024 | 1,024 | 1,024 |
//! | `rocks`: copies of one 250,000-triangle rock on a grid, for virtualized geometry | 100 | 400 | 1,600 |
//! | `textured`: 8K texture sets (color, normal, roughness), each on four of those rocks, for textures by need | 4 | 8 | 16 |
//!
//! High is the brief's number. Particles reach their count only where
//! they move on the GPU (each emitter keeps at most
//! `scene::MAX_PER_EMITTER` on the CPU). Built the same way every time
//! (no randomness), so runs compare.

use std::fs;
use std::io;
use std::path::Path;

use axcenity_core::{ClassName, Color3, InstanceId, PartType, Value, Vector3, World};

/// What a stress scene loads the engine with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Workload {
    Parts,
    Lights,
    Bodies,
    Particles,
    Characters,
    Grass,
    Terrain,
    Rocks,
    Textured,
    Houses,
    Causeways,
}

impl Workload {
    pub const ALL: [Workload; 11] = [
        Workload::Parts,
        Workload::Lights,
        Workload::Bodies,
        Workload::Particles,
        Workload::Characters,
        Workload::Grass,
        Workload::Terrain,
        Workload::Rocks,
        Workload::Textured,
        Workload::Houses,
        Workload::Causeways,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Workload::Parts => "parts",
            Workload::Lights => "lights",
            Workload::Bodies => "bodies",
            Workload::Particles => "particles",
            Workload::Characters => "characters",
            Workload::Grass => "grass",
            Workload::Terrain => "terrain",
            Workload::Rocks => "rocks",
            Workload::Textured => "textured",
            Workload::Houses => "houses",
            Workload::Causeways => "causeways",
        }
    }

    pub fn from_name(name: &str) -> Option<Workload> {
        Workload::ALL
            .into_iter()
            .find(|workload| workload.name() == name)
    }

    /// How many of what it loads, at `level`.
    pub fn count(self, level: Level) -> usize {
        let [low, mainstream, high] = match self {
            Workload::Parts => [10_000, 50_000, 100_000],
            Workload::Lights => [100, 400, 1_000],
            Workload::Bodies => [1_000, 4_000, 10_000],
            Workload::Particles => [100_000, 400_000, 1_000_000],
            Workload::Characters => [100, 400, 1_000],
            Workload::Grass => [80, 150, 300],
            Workload::Terrain => [GROUND_SIDE as usize; 3],
            Workload::Rocks => [100, 400, 1_600],
            Workload::Textured => [4, 8, 16],
            Workload::Houses => [10, 40, 100],
            Workload::Causeways => [1, 4, 8],
        };
        match level {
            Level::Low => low,
            Level::Mainstream => mainstream,
            Level::High => high,
        }
    }

    fn noun(self) -> &'static str {
        match self {
            Workload::Parts => "anchored parts in Models of 10",
            Workload::Lights => "PointLights",
            Workload::Bodies => "unanchored blocks",
            Workload::Particles => "particles out (on the GPU)",
            Workload::Characters => "animated characters",
            Workload::Grass => "units of Wild Meadow grass reach over rolling terrain",
            Workload::Terrain => "units square of bare rolling terrain",
            Workload::Rocks => "copies of a 250,000-triangle rock",
            Workload::Textured => "8K texture sets on rocks",
            Workload::Houses => "floor plan houses along a street",
            Workload::Causeways => "causeways 240 units long with riprap sides",
        }
    }
}

/// How hard a stress scene pushes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Low,
    Mainstream,
    High,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Low, Level::Mainstream, Level::High];

    pub fn name(self) -> &'static str {
        match self {
            Level::Low => "low",
            Level::Mainstream => "mainstream",
            Level::High => "high",
        }
    }

    pub fn from_name(name: &str) -> Option<Level> {
        Level::ALL.into_iter().find(|level| level.name() == name)
    }
}

/// Parts in each Model of the `parts` workload.
const PARTS_PER_MODEL: usize = 10;
/// Units between grid places.
const SPACING: f32 = 4.0;
/// The `particles` workload's emitters, and how long each particle lives.
const EMITTERS: usize = 8;
const PARTICLE_SECONDS: f64 = 2.5;

/// Units across the `grass` and `terrain` workloads' terrain, its samples
/// along each side, and where its heights are saved.
const GROUND_SIDE: f32 = 1024.0;
const GROUND_SAMPLES: usize = 257;
const GROUND_FOLDER: &str = "assets/terrain/Meadow";
/// Units from its lowest to its highest possible ground.
const GROUND_RANGE: f32 = 16.0;

/// The `houses` workload's house (the floor-plans sample's), and units
/// between houses along the street.
const HOUSE_SAMPLE: &str = include_str!("../../samples/projects/floor-plans/world.json");
const HOUSE_SPACING: f32 = 40.0;
/// The `causeways` workload's flat ground: its height, and the terrain's
/// height range.
const CAUSEWAY_GROUND: f32 = 10.0;
const CAUSEWAY_RANGE: f32 = 100.0;

/// Units between the `rocks` workload's rocks, and where its rock is
/// saved.
const ROCK_SPACING: f32 = 8.0;
const ROCK_FILE: &str = "assets/models/rock.glb";
/// The `textured` workload's rocks for each texture set, the pixels
/// across each map, and where the maps are saved.
const ROCKS_PER_SET: usize = 4;
const TEXTURE_SIZE: u32 = 8192;
const TEXTURE_FOLDER: &str = "assets/textures/rocks";

/// Where the `textured` workload saves texture set `set`'s `map`.
fn texture_file(set: usize, map: crate::rock::Map) -> String {
    format!("{TEXTURE_FOLDER}/Rock{set}_{}.jpg", map.name())
}

/// The scene's project name.
pub fn name(workload: Workload, level: Level) -> String {
    format!("Stress {} {}", workload.name(), level.name())
}

/// A one-line description of the scene, for reports.
pub fn summary(workload: Workload, level: Level) -> String {
    format!(
        "{}: {} {}",
        name(workload, level),
        thousands(workload.count(level)),
        workload.noun()
    )
}

/// Writes the scene into `folder`, replacing the scene files of any scene
/// written there before.
pub fn write(folder: &Path, workload: Workload, level: Level) -> io::Result<()> {
    let scripts = folder.join("scripts");
    let _ = fs::remove_dir_all(&scripts);
    fs::create_dir_all(&scripts)?;
    fs::write(
        folder.join(axcenity_project::MANIFEST_FILE),
        format!(
            "{{\n  \"name\": \"{}\",\n  \"format_version\": {}\n}}\n",
            name(workload, level),
            axcenity_project::FORMAT_VERSION
        ),
    )?;
    if matches!(workload, Workload::Rocks | Workload::Textured) {
        let path = folder.join(ROCK_FILE);
        fs::create_dir_all(path.parent().expect("in a folder"))?;
        fs::write(path, crate::rock::glb())?;
    }
    if workload == Workload::Textured {
        write_textures(folder, workload.count(level), TEXTURE_SIZE)?;
    }
    if workload == Workload::Characters {
        for (path, bytes) in crate::s10k::NOODLE_ASSETS {
            let path = folder.join(path);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(path, bytes)?;
        }
    }
    let world = world(workload, level);
    axcenity_project::save_world(folder, &world).map_err(io::Error::other)?;
    for id in world.all_below(world.workspace(), |class| class == ClassName::Terrain) {
        if let (Some(data_folder), Some(data)) =
            (axcenity_project::data_folder(&world, id), world.terrain(id))
        {
            axcenity_project::save_terrain(folder, &data_folder, data).map_err(io::Error::other)?;
        }
    }
    if workload == Workload::Bodies {
        fs::write(scripts.join("lift.server.lua"), LIFT_SCRIPT)?;
    }
    Ok(())
}

/// Writes the `textured` workload's `sets` texture sets, `size` pixels
/// across, skipping maps already there at that size (making 8K maps takes
/// a few seconds each).
fn write_textures(folder: &Path, sets: usize, size: u32) -> io::Result<()> {
    fs::create_dir_all(folder.join(TEXTURE_FOLDER))?;
    for set in 0..sets {
        for map in crate::rock::Map::ALL {
            let path = folder.join(texture_file(set, map));
            let made = image::image_dimensions(&path).is_ok_and(|found| found == (size, size));
            if !made {
                fs::write(path, crate::rock::texture(set, map, size))?;
            }
        }
    }
    Ok(())
}

/// Lifts a hundredth of the blocks back up every second, so about the
/// same number are always moving.
const LIFT_SCRIPT: &str = "-- Stress bodies: lifts 1% of the blocks back up every second.\n\
local blocks = workspace.Bodies:GetChildren()\n\
local each = math.max(1, math.floor(#blocks / 100))\n\
local next = 1\n\
while true do\n\
\x20   task.wait(1)\n\
\x20   for _ = 1, each do\n\
\x20       local block = blocks[next]\n\
\x20       local at = block.Position\n\
\x20       block.Position = Vector3.new(at.X, 60, at.Z)\n\
\x20       next = next % #blocks + 1\n\
\x20   end\n\
end\n";

/// The scene's world.
pub fn world(workload: Workload, level: Level) -> World {
    let count = workload.count(level);
    let mut world = World::new();
    let workspace = world.workspace();
    // Square grids: the side that holds `places` places.
    let side = |places: usize| (places as f64).sqrt().ceil() as usize;
    let place = |index: usize, side: usize, spacing: f32| {
        let offset = (side as f32 - 1.0) * spacing / 2.0;
        (
            (index % side) as f32 * spacing - offset,
            (index / side) as f32 * spacing - offset,
        )
    };
    let floor_side = match workload {
        Workload::Parts => side(count) as f32 * SPACING + 8.0,
        Workload::Lights => side(count) as f32 * 12.0 + 8.0,
        Workload::Bodies => side(count / 10) as f32 * 3.0 + 16.0,
        Workload::Particles => 200.0,
        Workload::Characters => side(count) as f32 * 8.0 + 8.0,
        Workload::Rocks => side(count) as f32 * ROCK_SPACING + 8.0,
        Workload::Textured => side(count * ROCKS_PER_SET) as f32 * ROCK_SPACING + 8.0,
        Workload::Houses => (count / 2 + 1) as f32 * HOUSE_SPACING + 40.0,
        Workload::Grass | Workload::Terrain | Workload::Causeways => GROUND_SIDE,
    };
    let on_ground = matches!(
        workload,
        Workload::Grass | Workload::Terrain | Workload::Causeways
    );
    if !on_ground {
        add(
            &mut world,
            ClassName::Part,
            workspace,
            "Floor",
            &[
                ("Anchored", Value::Bool(true)),
                ("Position", vector(0.0, -0.5, 0.0)),
                ("Size", vector(floor_side, 1.0, floor_side)),
                ("Color", Value::Color3(Color3::new(0.35, 0.37, 0.4))),
            ],
        );
    }
    add(
        &mut world,
        ClassName::SpawnLocation,
        workspace,
        "SpawnPoint",
        &[
            ("Anchored", Value::Bool(true)),
            (
                "Position",
                if workload == Workload::Causeways {
                    // Beside the first causeway's foot, on the flat ground.
                    vector(-200.0, CAUSEWAY_GROUND + 0.5, 0.0)
                } else if on_ground {
                    // In the middle, where the ground is at Y 0.
                    vector(0.0, 0.5, 0.0)
                } else {
                    vector(floor_side / 2.0 - 4.0, 0.5, floor_side / 2.0 - 4.0)
                },
            ),
            ("Size", vector(6.0, 1.0, 6.0)),
        ],
    );

    match workload {
        Workload::Parts => {
            let folder = add(&mut world, ClassName::Folder, workspace, "Town", &[]);
            let shapes = [
                PartType::Block,
                PartType::Cylinder,
                PartType::Wedge,
                PartType::Ball,
            ];
            let side = side(count);
            let mut model = folder;
            for index in 0..count {
                if index % PARTS_PER_MODEL == 0 {
                    model = add(
                        &mut world,
                        ClassName::Model,
                        folder,
                        &format!("M{}", index / PARTS_PER_MODEL),
                        &[],
                    );
                }
                let (x, z) = place(index, side, SPACING);
                let height = 1.0 + (index * 7 % 5) as f32;
                let hue = (index % 8) as f32 / 8.0;
                add(
                    &mut world,
                    ClassName::Part,
                    model,
                    &format!("P{index}"),
                    &[
                        ("Anchored", Value::Bool(true)),
                        ("Position", vector(x, height / 2.0, z)),
                        ("Size", vector(2.0, height, 2.0)),
                        ("Shape", Value::PartType(shapes[index % shapes.len()])),
                        (
                            "Color",
                            Value::Color3(Color3::new(hue, 1.0 - hue, 0.5 + hue / 2.0)),
                        ),
                    ],
                );
            }
        }
        Workload::Lights => {
            let folder = add(&mut world, ClassName::Folder, workspace, "Lamps", &[]);
            let side = side(count);
            for index in 0..count {
                let (x, z) = place(index, side, 12.0);
                let holder = add(
                    &mut world,
                    ClassName::Part,
                    folder,
                    &format!("Lamp{index}"),
                    &[
                        ("Anchored", Value::Bool(true)),
                        ("CanCollide", Value::Bool(false)),
                        ("Position", vector(x, 3.0, z)),
                        ("Size", vector(0.5, 0.5, 0.5)),
                    ],
                );
                let hue = (index % 6) as f32 / 6.0;
                add(
                    &mut world,
                    ClassName::PointLight,
                    holder,
                    "Light",
                    &[
                        ("Range", Value::Number(16.0)),
                        ("Brightness", Value::Number(1.0)),
                        ("Shadows", Value::Bool(false)),
                        (
                            "Color",
                            Value::Color3(Color3::new(1.0, 0.6 + hue * 0.4, 1.0 - hue * 0.5)),
                        ),
                    ],
                );
            }
        }
        Workload::Bodies => {
            let folder = add(&mut world, ClassName::Folder, workspace, "Bodies", &[]);
            // Columns of ten, 3 units apart.
            let columns = count.div_ceil(10);
            let side = side(columns);
            for index in 0..count {
                let (column, level) = (index / 10, index % 10);
                let (x, z) = place(column, side, 3.0);
                add(
                    &mut world,
                    ClassName::Part,
                    folder,
                    &format!("B{index}"),
                    &[
                        ("Anchored", Value::Bool(false)),
                        ("Position", vector(x, 1.0 + level as f32 * 2.2, z)),
                        ("Size", vector(2.0, 2.0, 2.0)),
                        ("Color", Value::Color3(Color3::new(0.95, 0.6, 0.2))),
                    ],
                );
            }
        }
        Workload::Particles => {
            let folder = add(&mut world, ClassName::Folder, workspace, "Emitters", &[]);
            let rate = count as f64 / EMITTERS as f64 / PARTICLE_SECONDS;
            for index in 0..EMITTERS {
                let (x, z) = place(index, 4, 24.0);
                let holder = add(
                    &mut world,
                    ClassName::Part,
                    folder,
                    &format!("Fountain{index}"),
                    &[
                        ("Anchored", Value::Bool(true)),
                        ("Position", vector(x, 1.0, z)),
                        ("Size", vector(2.0, 2.0, 2.0)),
                    ],
                );
                add(
                    &mut world,
                    ClassName::ParticleEmitter,
                    holder,
                    "Emitter",
                    &[
                        ("Rate", Value::Number(rate)),
                        ("Lifetime", Value::Number(PARTICLE_SECONDS)),
                        ("Speed", Value::Number(6.0)),
                        ("SpreadAngle", Value::Number(60.0)),
                        ("Size", Value::Number(0.2)),
                    ],
                );
            }
        }
        Workload::Characters => {
            let folder = add(&mut world, ClassName::Folder, workspace, "Characters", &[]);
            let side = side(count);
            for index in 0..count {
                let (x, z) = place(index, side, 8.0);
                let noodle = add(
                    &mut world,
                    ClassName::MeshPart,
                    folder,
                    &format!("Noodle{index}"),
                    &[
                        ("Anchored", Value::Bool(true)),
                        ("MeshId", Value::String("assets/models/noodle.fbx".into())),
                        ("Position", vector(x, 3.8, z)),
                        ("Size", vector(2.0, 7.6, 2.0)),
                    ],
                );
                add(
                    &mut world,
                    ClassName::Animator,
                    noodle,
                    "Animator",
                    &[(
                        "StateMachine",
                        Value::String("assets/animations/noodle/noodle.statemachine.json".into()),
                    )],
                );
            }
        }
        Workload::Rocks => {
            let folder = add(&mut world, ClassName::Folder, workspace, "Rocks", &[]);
            let side = side(count);
            for index in 0..count {
                let (x, z) = place(index, side, ROCK_SPACING);
                // Turned and sized a little differently each, the same
                // every time.
                let turn = (index * 137 % 360) as f32;
                let size = 4.0 + (index * 7 % 5) as f32 * 0.25;
                add(
                    &mut world,
                    ClassName::MeshPart,
                    folder,
                    &format!("Rock{index}"),
                    &[
                        ("Anchored", Value::Bool(true)),
                        ("MeshId", Value::String(ROCK_FILE.into())),
                        ("Position", vector(x, size * 0.4, z)),
                        ("Orientation", vector(0.0, turn, 0.0)),
                        ("Size", vector(size, size * 0.8, size)),
                    ],
                );
            }
        }
        Workload::Textured => {
            let folder = add(&mut world, ClassName::Folder, workspace, "Rocks", &[]);
            let rocks = count * ROCKS_PER_SET;
            let side = side(rocks);
            for index in 0..rocks {
                let (x, z) = place(index, side, ROCK_SPACING);
                // Neighbours wear different sets, so every set is seen
                // both near and far.
                let set = index % count;
                let turn = (index * 137 % 360) as f32;
                let rock = add(
                    &mut world,
                    ClassName::MeshPart,
                    folder,
                    &format!("Rock{index}"),
                    &[
                        ("Anchored", Value::Bool(true)),
                        ("MeshId", Value::String(ROCK_FILE.into())),
                        ("Position", vector(x, 1.6, z)),
                        ("Orientation", vector(0.0, turn, 0.0)),
                        ("Size", vector(4.0, 3.2, 4.0)),
                    ],
                );
                let [color, normal, roughness] =
                    crate::rock::Map::ALL.map(|map| Value::String(texture_file(set, map)));
                add(
                    &mut world,
                    ClassName::SurfaceAppearance,
                    rock,
                    "Stone",
                    &[
                        ("ColorMap", color),
                        ("NormalMap", normal),
                        ("RoughnessMap", roughness),
                    ],
                );
            }
        }
        Workload::Houses => {
            // The floor-plans sample's house, again and again down both
            // sides of a street along X.
            let sample = axcenity_project::parse_world(HOUSE_SAMPLE).expect("the sample's world");
            let house = sample
                .all_below(sample.workspace(), |class| class == ClassName::FloorPlan)
                .into_iter()
                .find(|&id| sample.get(id).is_some_and(|i| i.name() == "House"))
                .expect("the sample's house");
            let street = add(&mut world, ClassName::Folder, workspace, "Street", &[]);
            for index in 0..count {
                let copy = world.copy_from(&sample, house).expect("a house");
                world.set_parent(copy, Some(street)).expect("a fresh copy");
                world
                    .set_name(copy, format!("House{index}"))
                    .expect("a fresh copy");
                let along = (index / 2) as f32 * HOUSE_SPACING - floor_side / 2.0 + 20.0;
                let side = if index % 2 == 0 { -24.0 } else { 6.0 };
                world
                    .set_property(copy, "Position", vector(along, 0.0, side))
                    .expect("a FloorPlan's Position");
            }
        }
        Workload::Causeways => {
            let terrain = add(
                &mut world,
                ClassName::Terrain,
                workspace,
                "Flats",
                &[
                    ("Position", vector(0.0, 0.0, 0.0)),
                    ("Size", vector(GROUND_SIDE, CAUSEWAY_RANGE, GROUND_SIDE)),
                    ("DataFolder", Value::String(GROUND_FOLDER.into())),
                ],
            );
            let flat = axcenity_core::TerrainData::flat(
                GROUND_SAMPLES,
                GROUND_SAMPLES,
                CAUSEWAY_GROUND / CAUSEWAY_RANGE,
            )
            .expect("a valid size");
            world.set_terrain(terrain, std::sync::Arc::new(flat));
            // Each an embankment 10 over the ground for 240 along X, its
            // sides in riprap, as `riprap_lines_an_embankments_sides_only_when_asked`
            // (procedural) lays, 100 apart along Z.
            let item = |enum_name: &str, item: &str| {
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: enum_name.to_owned(),
                    item: item.to_owned(),
                })
            };
            for index in 0..count {
                let z = index as f32 * 100.0 - (count - 1) as f32 * 50.0;
                let spline = add(
                    &mut world,
                    ClassName::Spline,
                    workspace,
                    &format!("Causeway{index}"),
                    &[],
                );
                let (low, high) = (CAUSEWAY_GROUND, CAUSEWAY_GROUND + 10.0);
                for (at, (x, y, elevation)) in [
                    (-180.0, low, "Ground"),
                    (-120.0, high, "Embankment"),
                    (120.0, high, "Embankment"),
                    (180.0, low, "Ground"),
                ]
                .into_iter()
                .enumerate()
                {
                    add(
                        &mut world,
                        ClassName::SplinePoint,
                        spline,
                        &format!("Point{at}"),
                        &[
                            ("Position", vector(x, y, z)),
                            ("Elevation", item("RoadElevation", elevation)),
                        ],
                    );
                }
                add(
                    &mut world,
                    ClassName::TerrainPath,
                    spline,
                    "Road",
                    &[
                        ("Width", Value::Number(20.0)),
                        ("Surface", item("TerrainPathSurface", "Asphalt")),
                        ("FollowGround", Value::Bool(true)),
                        ("EmbankmentSides", item("TerrainPathEmbankment", "Riprap")),
                    ],
                );
            }
        }
        Workload::Grass | Workload::Terrain => {
            let terrain = add(
                &mut world,
                ClassName::Terrain,
                workspace,
                "Meadow",
                &[
                    ("Position", vector(0.0, -GROUND_RANGE / 2.0, 0.0)),
                    ("Size", vector(GROUND_SIDE, GROUND_RANGE, GROUND_SIDE)),
                    ("DataFolder", Value::String(GROUND_FOLDER.into())),
                ],
            );
            world.set_terrain(terrain, std::sync::Arc::new(rolling_ground()));
            if workload == Workload::Grass {
                // The editor's Wild Meadow preset.
                add(
                    &mut world,
                    ClassName::GrassLayer,
                    terrain,
                    "Wild Meadow",
                    &[
                        ("Weeds", Value::Number(0.1)),
                        ("Flowers", Value::Number(0.06)),
                        ("SeedHeads", Value::Number(0.06)),
                        ("MaxDistance", Value::Number(count as f64)),
                    ],
                );
            }
        }
    }
    world
}

/// Gentle hills a unit or two high, with the ground at Y 0 (height 0.5)
/// in the middle. The same every time.
fn rolling_ground() -> axcenity_core::TerrainData {
    let mut data = axcenity_core::TerrainData::flat(GROUND_SAMPLES, GROUND_SAMPLES, 0.5)
        .expect("a valid size");
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    let cell = GROUND_SIDE / (GROUND_SAMPLES - 1) as f32;
    for z in 0..GROUND_SAMPLES {
        for x in 0..GROUND_SAMPLES {
            let (wx, wz) = (
                x as f32 * cell - GROUND_SIDE / 2.0,
                z as f32 * cell - GROUND_SIDE / 2.0,
            );
            let lift =
                1.5 * (wx / 37.0).sin() * (wz / 53.0).cos() + 0.8 * (wx / 19.0 + wz / 23.0).sin();
            heights[z * GROUND_SAMPLES + x] = 0.5 + lift / GROUND_RANGE;
        }
    }
    data
}

fn thousands(count: usize) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn vector(x: f32, y: f32, z: f32) -> Value {
    Value::Vector3(Vector3::new(x, y, z))
}

fn add(
    world: &mut World,
    class: ClassName,
    parent: InstanceId,
    name: &str,
    properties: &[(&str, Value)],
) -> InstanceId {
    let id = world.create(class).expect("not a service");
    world.set_name(id, name).expect("a fresh Instance");
    world
        .set_parent(id, Some(parent))
        .expect("a fresh Instance");
    for (property, value) in properties {
        world
            .set_property(id, property, value.clone())
            .unwrap_or_else(|err| panic!("{class:?}.{property}: {err}"));
    }
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(world: &World, class: ClassName) -> usize {
        world
            .descendants_iter(world.workspace())
            .filter(|&id| world.get(id).is_some_and(|i| i.class() == class))
            .count()
    }

    #[test]
    fn each_scene_holds_its_count() {
        for level in Level::ALL {
            let parts = world(Workload::Parts, level);
            // And the floor.
            assert_eq!(
                count(&parts, ClassName::Part),
                Workload::Parts.count(level) + 1
            );
            assert_eq!(
                count(&parts, ClassName::Model),
                Workload::Parts.count(level) / PARTS_PER_MODEL
            );
            let lights = world(Workload::Lights, level);
            assert_eq!(
                count(&lights, ClassName::PointLight),
                Workload::Lights.count(level)
            );
            let bodies = world(Workload::Bodies, level);
            let loose = bodies
                .descendants_iter(bodies.workspace())
                .filter(|&id| {
                    bodies
                        .get(id)
                        .is_some_and(|i| i.property("Anchored") == Some(&Value::Bool(false)))
                })
                .count();
            assert_eq!(loose, Workload::Bodies.count(level));
            let characters = world(Workload::Characters, level);
            assert_eq!(
                count(&characters, ClassName::Animator),
                Workload::Characters.count(level)
            );
        }
    }

    #[test]
    fn particles_keep_their_count_out_within_each_emitters_limits() {
        for level in Level::ALL {
            let world = world(Workload::Particles, level);
            let emitters: Vec<_> = world
                .descendants_iter(world.workspace())
                .filter(|&id| {
                    world
                        .get(id)
                        .is_some_and(|i| i.class() == ClassName::ParticleEmitter)
                })
                .collect();
            assert_eq!(emitters.len(), EMITTERS);
            let number = |id, name: &str| {
                world
                    .get(id)
                    .and_then(|i| i.property(name))
                    .and_then(Value::as_number)
                    .unwrap()
            };
            let out: f64 = emitters
                .iter()
                .map(|&id| number(id, "Rate") * number(id, "Lifetime"))
                .sum();
            assert!((out - Workload::Particles.count(level) as f64).abs() < 1.0);
            for &id in &emitters {
                let each = number(id, "Rate") * number(id, "Lifetime");
                assert!(
                    each <= f64::from(axcenity_render_limit()),
                    "{each} is past the GPU's limit"
                );
                // Births are capped at 1,000 a frame (60,000 a second).
                assert!(number(id, "Rate") <= 60_000.0);
            }
        }
    }

    /// `render::MAX_GPU_PARTICLES`, which this crate doesn't depend on.
    fn axcenity_render_limit() -> u32 {
        1 << 18
    }

    #[test]
    fn names_go_both_ways_and_the_summary_says_how_many() {
        for workload in Workload::ALL {
            assert_eq!(Workload::from_name(workload.name()), Some(workload));
        }
        for level in Level::ALL {
            assert_eq!(Level::from_name(level.name()), Some(level));
        }
        assert_eq!(
            summary(Workload::Parts, Level::High),
            "Stress parts high: 100,000 anchored parts in Models of 10"
        );
    }

    #[test]
    fn a_written_scene_opens() {
        let folder = std::env::temp_dir().join(format!("axcenity-stress-{}", std::process::id()));
        for workload in [Workload::Bodies, Workload::Characters] {
            write(&folder, workload, Level::Low).unwrap();
            let project = axcenity_project::load(&folder).unwrap();
            let world = &project.world;
            assert!(world.find_first_child(world.workspace(), "Floor").is_some());
        }
        write(&folder, Workload::Rocks, Level::Low).unwrap();
        let project = axcenity_project::load(&folder).unwrap();
        let world = &project.world;
        let rocks = world.find_first_child(world.workspace(), "Rocks").unwrap();
        assert_eq!(
            world.get(rocks).unwrap().children().len(),
            Workload::Rocks.count(Level::Low)
        );
        assert!(folder.join(ROCK_FILE).exists());
        // The textured scene's sets, made small here (8K maps take seconds).
        write_textures(&folder, 2, 64).unwrap();
        let textured = super::world(Workload::Textured, Level::Low);
        let rocks = textured
            .find_first_child(textured.workspace(), "Rocks")
            .unwrap();
        let rocks = textured.get(rocks).unwrap().children();
        assert_eq!(rocks.len(), 4 * ROCKS_PER_SET);
        let stone = textured.find_first_child(rocks[1], "Stone").unwrap();
        let color = textured.get(stone).unwrap().property("ColorMap").cloned();
        assert_eq!(
            color,
            Some(Value::String(texture_file(1, crate::rock::Map::Color)))
        );
        assert!(
            folder
                .join(texture_file(1, crate::rock::Map::Roughness))
                .exists()
        );
        // Each write replaces the scripts: the bodies' lifter went.
        assert!(!folder.join("scripts/lift.server.lua").exists());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_street_and_causeway_scenes_open_with_their_counts() {
        let folder =
            std::env::temp_dir().join(format!("axcenity-stress-built-{}", std::process::id()));
        write(&folder, Workload::Houses, Level::Low).unwrap();
        let project = axcenity_project::load(&folder).unwrap();
        let world = &project.world;
        let street = world.find_first_child(world.workspace(), "Street").unwrap();
        assert_eq!(
            world.get(street).unwrap().children().len(),
            Workload::Houses.count(Level::Low)
        );
        // Each house keeps its upper floor and roof.
        assert_eq!(
            count(world, ClassName::PlanRoof),
            Workload::Houses.count(Level::Low)
        );
        write(&folder, Workload::Causeways, Level::Mainstream).unwrap();
        let project = axcenity_project::load(&folder).unwrap();
        let world = &project.world;
        let paths = world.all_below(world.workspace(), |class| class == ClassName::TerrainPath);
        assert_eq!(paths.len(), Workload::Causeways.count(Level::Mainstream));
        assert_eq!(
            world.get(paths[0]).unwrap().property("EmbankmentSides"),
            Some(&Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "TerrainPathEmbankment".into(),
                item: "Riprap".into(),
            }))
        );
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_grass_scene_opens_with_its_hills_and_layer() {
        let folder =
            std::env::temp_dir().join(format!("axcenity-stress-grass-{}", std::process::id()));
        write(&folder, Workload::Grass, Level::Mainstream).unwrap();
        let project = axcenity_project::load(&folder).unwrap();
        let world = &project.world;
        let terrain = world.find_first_child(world.workspace(), "Meadow").unwrap();
        let data = world.terrain(terrain).unwrap();
        assert_eq!(data.size(), (GROUND_SAMPLES, GROUND_SAMPLES));
        // Hills, not flat ground, and the middle at Y 0 for the spawn.
        let middle = GROUND_SAMPLES as isize / 2;
        assert!((data.height(middle, middle) - 0.5).abs() < 1e-3);
        assert!((data.height(10, 20) - 0.5).abs() > 1e-3);
        let layer = world.find_first_child(terrain, "Wild Meadow").unwrap();
        assert_eq!(
            world.get(layer).unwrap().property("MaxDistance"),
            Some(&Value::Number(150.0))
        );
        // The bare baseline has the same ground and no grass.
        write(&folder, Workload::Terrain, Level::Mainstream).unwrap();
        let project = axcenity_project::load(&folder).unwrap();
        let world = &project.world;
        let terrain = world.find_first_child(world.workspace(), "Meadow").unwrap();
        assert!(world.get(terrain).unwrap().children().is_empty());
        let _ = fs::remove_dir_all(&folder);
    }
}
