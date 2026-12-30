use super::*;
use crate::climate::{BIOMES, ClimateConfig};

fn config_of(biome: &str) -> ClimateConfig {
    ClimateConfig {
        seasons: crate::climate::biome(biome).unwrap().seasons,
        ..ClimateConfig::default()
    }
}

#[test]
fn a_weathering_reads_its_settings_and_keeps_shares_in_range() {
    let mut world = World::new();
    let weathering = world.create(ClassName::Weathering).unwrap();
    world
        .set_property(weathering, "Age", Value::Number(3.0))
        .unwrap();
    world
        .set_property(weathering, "Moss", Value::Number(0.25))
        .unwrap();
    let read = Weathering::read(world.get(weathering).unwrap());
    assert_eq!(read.age, 1.0);
    assert_eq!(read.moss, 0.25);
    assert_eq!(read.damp, Weathering::default().damp);
    // What comes indoors: a fifth by default, kept to 0 to 1.
    assert_eq!(read.indoors, 0.2);
    world
        .set_property(weathering, "Indoors", Value::Number(-1.0))
        .unwrap();
    assert_eq!(
        Weathering::read(world.get(weathering).unwrap()).indoors,
        0.0
    );
}

#[test]
fn the_nearest_weathering_ages_a_part_and_lightings_ages_the_rest() {
    let mut world = World::new();
    let house = world.create(ClassName::Model).unwrap();
    world.set_parent(house, Some(world.workspace())).unwrap();
    let wall = world.create(ClassName::Part).unwrap();
    world.set_parent(wall, Some(house)).unwrap();
    let shed = world.create(ClassName::Part).unwrap();
    world.set_parent(shed, Some(world.workspace())).unwrap();
    assert_eq!(governing(&world, wall), None);

    let everywhere = world.create(ClassName::Weathering).unwrap();
    world
        .set_parent(everywhere, Some(world.lighting()))
        .unwrap();
    assert_eq!(governing(&world, wall), Some(everywhere));
    assert_eq!(governing(&world, shed), Some(everywhere));

    let houses = world.create(ClassName::Weathering).unwrap();
    world.set_parent(houses, Some(house)).unwrap();
    assert_eq!(governing(&world, wall), Some(houses));
    assert_eq!(governing(&world, shed), Some(everywhere));

    // One inside the part itself wins over its model's.
    let own = world.create(ClassName::Weathering).unwrap();
    world.set_parent(own, Some(wall)).unwrap();
    assert_eq!(governing(&world, wall), Some(own));
}

#[test]
fn a_wet_mild_climate_grows_more_moss_than_a_desert() {
    let temperate = climate_growth(&config_of("TemperateForest"));
    let arid = climate_growth(&config_of("Arid"));
    let boreal = climate_growth(&config_of("Boreal"));
    assert!((temperate.moss - 0.84).abs() < 0.01, "{temperate:?}");
    assert!((arid.moss - 0.39).abs() < 0.01, "{arid:?}");
    assert!(temperate.damp > 1.0 && arid.damp < 0.65);
    assert!(boreal.moss < temperate.moss && boreal.moss > arid.moss);
    for biome in BIOMES {
        let growth = climate_growth(&ClimateConfig {
            seasons: biome.seasons,
            ..ClimateConfig::default()
        });
        for factor in [growth.moss, growth.damp, growth.rust] {
            assert!((0.1..=1.3).contains(&factor), "{}: {growth:?}", biome.name);
        }
    }
}

#[test]
fn grime_comes_first_and_moss_and_peeling_last() {
    let early = onset(0.2);
    let [moss, damp, rust, peel, grime] = early;
    assert!(grime > damp && damp > rust && rust > moss && moss == 0.0 && peel == 0.0);
    assert_eq!(onset(0.0), [0.0; 5]);
    assert_eq!(onset(1.0), [1.0; 5]);
    // Peeling climbs evenly to the end of the slider: as much more from
    // 0.7 to 1 as from 0.4 to 0.7.
    let peel = |age: f64| onset(age)[3];
    let (low, mid) = (peel(0.7) - peel(0.4), peel(1.0) - peel(0.7));
    assert!((low - mid).abs() < 1.0e-9 && mid > 0.3, "{low} then {mid}");
}

#[test]
fn each_material_takes_what_suits_it() {
    let full = Weathering {
        age: 1.0,
        moss: 1.0,
        damp: 1.0,
        rust: 1.0,
        peeling_paint: 1.0,
        grime: 1.0,
        ..Weathering::default()
    };
    let of = |material| aging(&full, &takes(material), ClimateGrowth::NONE).unwrap();
    let metal = of(Material::Metal);
    assert_eq!((metal.rust, metal.peel), (1.0, 0.0));
    let brick = of(Material::Brick);
    assert_eq!(
        (brick.rust, brick.peel, brick.moss, brick.damp),
        (0.0, 0.0, 1.0, 1.0)
    );
    let boards = of(Material::WoodPlanks);
    assert_eq!(boards.under, Underlayer::Wood);
    assert!(boards.peel > 0.0);
    // Painted steel (a fixture's casing): no peeling, a little rust.
    let steel = aging(
        &full,
        &takes(Material::SmoothPlastic).under_paint(Underlayer::Steel),
        ClimateGrowth::NONE,
    )
    .unwrap();
    assert_eq!(
        (steel.under, steel.peel, steel.damp),
        (Underlayer::Steel, 0.0, 0.0)
    );
    assert!(steel.rust > 0.0 && steel.rust < metal.rust);
    let glass = of(Material::Glass);
    assert_eq!(
        (glass.moss, glass.damp, glass.rust, glass.peel),
        (0.0, 0.0, 0.0, 0.0)
    );
    assert!(glass.grime > 0.0);
    assert_eq!(
        aging(&full, &takes(Material::Neon), ClimateGrowth::NONE),
        None
    );
    let off = Weathering {
        enabled: false,
        ..full
    };
    assert_eq!(
        aging(&off, &takes(Material::Brick), ClimateGrowth::NONE),
        None
    );
}

#[test]
fn following_the_climate_is_a_choice() {
    let weathering = Weathering {
        age: 1.0,
        ..Weathering::default()
    };
    let dry = climate_growth(&config_of("Arid"));
    let followed = aging(&weathering, &takes(Material::Brick), dry).unwrap();
    let own = aging(
        &Weathering {
            follows_climate: false,
            ..weathering
        },
        &takes(Material::Brick),
        dry,
    )
    .unwrap();
    assert!(followed.moss < own.moss);
    assert_eq!(own.moss, weathering.moss);
}
