//! Tests for Terrain's queries from scripts (scripting coverage SC2).

use std::sync::Arc;

use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};

use super::*;

/// Runs `source` as a new server script and returns what it printed, with
/// errors marked.
fn run(runtime: &mut ScriptRuntime, world: &mut World, source: &str) -> Vec<String> {
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(world, script, "scripts/test.server.lua", source);
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Error => format!("error: {}", line.text),
            _ => line.text.replace('\t', " "),
        })
        .collect()
}

/// A 64 × 64 stud Terrain named Ground in the Workspace, 9 × 9 samples (8
/// studs apart), its bottom at Y 0 and its height range 100 studs: a slope
/// rising along +X from height 0.1 (Y 10) at its west edge to 0.5 (Y 50)
/// at its east edge.
fn ground(world: &mut World) -> InstanceId {
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_name(terrain, "Ground".to_owned()).unwrap();
    world
        .set_property(
            terrain,
            "Position",
            Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
        )
        .unwrap();
    world
        .set_property(
            terrain,
            "Size",
            Value::Vector3(Vector3::new(64.0, 100.0, 64.0)),
        )
        .unwrap();
    let mut data = TerrainData::flat(9, 9, 0.0).unwrap();
    let rect = data.bounds();
    for (index, height) in data.heights_mut_in(rect).iter_mut().enumerate() {
        let x = index % 9;
        *height = 0.1 + 0.05 * x as f32;
    }
    world.set_terrain(terrain, Arc::new(data));
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    terrain
}

#[test]
fn a_script_reads_the_grounds_height_normal_and_slope() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    ground(&mut world);
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local ground = workspace.Ground
        local function f(n) return n and string.format("%.2f", n) or "nil" end
        -- The middle is half way up the slope; a quarter in from the west
        -- edge, at X -16, a quarter of the way.
        print(f(ground:GetHeightAt(Vector3.new(0, 500, 0))), f(ground:GetHeightAt(Vector3.new(-16, 0, 5))))
        local n = ground:GetNormalAt(Vector3.new(0, 0, 0))
        print(f(n.X), f(n.Y), f(n.Z + 0))
        -- 40 studs up over 64 across: about 32 degrees.
        print(f(ground:GetSlopeAt(Vector3.new(0, 0, 0))))
        -- Off the terrain there's no ground.
        print(ground:GetHeightAt(Vector3.new(100, 0, 0)), ground:GetNormalAt(Vector3.new(0, 0, -40)))
        print(ground:IsHoleAt(Vector3.new(0, 0, 0)), ground:IsHoleAt(Vector3.new(500, 0, 0)))
        print(pcall(function() return ground:GetHeightAt(5) end))
        "#,
    );
    assert_eq!(printed[0], "30.00 20.00");
    // The slope's normal leans back toward -X: (-40, 64)/|…|.
    assert_eq!(printed[1], "-0.53 0.85 0.00");
    assert_eq!(printed[2], "32.01");
    assert_eq!(printed[3], "nil nil");
    assert_eq!(printed[4], "false false");
    assert!(
        printed[5].starts_with("false ") && printed[5].contains("GetHeightAt needs a Vector3"),
        "{printed:?}"
    );
}

#[test]
fn a_hole_has_no_ground() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let terrain = ground(&mut world);
    // Cut out the cell west of the middle and north of it: samples 3..4
    // along X and 4..5 along Z (X -8 to 0, Z 0 to 8).
    let data = world.terrain_mut(terrain).unwrap();
    let rect = axcenity_core::SampleRect::new(3, 4, 4, 5);
    let index = data.index(3, 4);
    data.holes_mut_in(rect)[index] = true;
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local ground = workspace.Ground
        local inside = Vector3.new(-4, 0, 4)
        print(ground:IsHoleAt(inside), ground:GetHeightAt(inside), ground:GetSlopeAt(inside))
        print(ground:GetHeightAt(Vector3.new(-4, 0, -4)) ~= nil)
        "#,
    );
    assert_eq!(printed, ["true nil nil", "true"]);
}

#[test]
fn a_script_finds_the_material_layer_and_its_weights() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let terrain = ground(&mut world);
    // Grass everywhere, Rock painted fully at the samples round the middle.
    for name in ["Grass", "Rock"] {
        let layer = world.create(ClassName::TerrainLayer).unwrap();
        world.set_name(layer, name.to_owned()).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
    }
    let data = world.terrain_mut(terrain).unwrap();
    let rect = axcenity_core::SampleRect::new(3, 3, 6, 6);
    let painted: Vec<usize> = (3..6)
        .flat_map(|z| (3..6).map(move |x| (x, z)))
        .map(|(x, z)| data.index(x, z))
        .collect();
    let paint = data.paint_mut_in(rect);
    for index in painted {
        paint[index] = [0, 255, 0, 0, 0, 0, 0, 0];
    }
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local ground = workspace.Ground
        print(ground:GetMaterialAt(Vector3.new(0, 0, 0)), ground:GetMaterialAt(Vector3.new(-30, 0, -30)))
        local weights = ground:GetMaterialWeightsAt(Vector3.new(0, 0, 0))
        print(string.format("%.2f", weights[ground.Rock]), weights[ground.Grass])
        print(ground:GetMaterialAt(Vector3.new(900, 0, 0)), next(ground:GetMaterialWeightsAt(Vector3.new(900, 0, 0))))
        print(ground:GetBiomeAt(Vector3.new(0, 0, 0)))
        "#,
    );
    assert_eq!(printed[0], "Rock Grass");
    assert_eq!(printed[1], "1.00 nil");
    assert_eq!(printed[2], "nil nil");
    assert_eq!(printed[3], "nil");
}

#[test]
fn water_is_the_terrains_own_and_what_was_painted() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let terrain = ground(&mut world);
    // The Terrain's water floods what's below Y 25: the west part.
    world
        .set_property(terrain, "Water", Value::Bool(true))
        .unwrap();
    world
        .set_property(terrain, "WaterLevel", Value::Number(25.0))
        .unwrap();
    // A painted pond on the east side, its surface at height 0.6 (Y 60).
    let data = world.terrain_mut(terrain).unwrap();
    let rect = axcenity_core::SampleRect::new(7, 0, 8, 1);
    let index = data.index(7, 0);
    data.water_mut_in(rect)[index] = 0.6;
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local ground = workspace.Ground
        local west, east, middle = Vector3.new(-28, 0, 0), Vector3.new(28, 0, -28), Vector3.new(0, 0, 0)
        print(ground:GetWaterLevelAt(west), ground:GetWaterLevelAt(middle))
        print(string.format("%.1f", ground:GetWaterLevelAt(east)))
        print(ground:IsUnderwater(Vector3.new(-28, 20, 0)), ground:IsUnderwater(Vector3.new(-28, 30, 0)))
        print(ground:IsUnderwater(Vector3.new(28, 55, -28)), ground:IsUnderwater(Vector3.new(0, 1, 0)))
        "#,
    );
    assert_eq!(printed[0], "25 nil");
    assert_eq!(printed[1], "60.0");
    assert_eq!(printed[2], "true false");
    assert_eq!(printed[3], "true false");
}

#[test]
fn a_script_raises_lowers_flattens_and_smooths_the_ground() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    ground(&mut world);
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local ground = workspace.Ground
        local middle = Vector3.new(0, 0, 0)
        local function h() return string.format("%.2f", ground:GetHeightAt(middle)) end
        -- The middle of the brush moves by as many studs as asked.
        ground:Raise(middle, 16, 5)
        print(h())
        ground:Lower(middle, 16, 2)
        print(h())
        -- A negative amount goes the other way.
        ground:Raise(middle, 16, -3)
        print(h())
        ground:Flatten(middle, 16, 40)
        print(h())
        -- Flatten to the position's own height when no height is given.
        ground:Flatten(Vector3.new(0, 12, 0), 16)
        print(h())
        -- A spike, smoothed back toward its neighbours.
        ground:Raise(middle, 2, 20)
        local spike = ground:GetHeightAt(middle)
        ground:Smooth(middle, 4, 1)
        print(ground:GetHeightAt(middle) < spike)
        print(pcall(function() ground:Raise(middle, 0, 1) end))
        print(pcall(function() ground:Raise(middle, 8) end))
        "#,
    );
    assert_eq!(printed[..5], ["35.00", "33.00", "30.00", "40.00", "12.00"]);
    assert_eq!(printed[5], "true");
    assert!(
        printed[6].contains("radius in studs greater than 0"),
        "{printed:?}"
    );
    assert!(printed[7].contains("how many studs"), "{printed:?}");
    // Every chunk the edits touched is noted once for the host to send,
    // and kept for players who join later.
    assert_eq!(runtime.take_terrain_edits().len(), 1);
    assert!(runtime.take_terrain_edits().is_empty());
    assert_eq!(runtime.all_terrain_edits().len(), 1);
}

#[test]
fn a_script_paints_cuts_holes_and_floods_the_ground() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let terrain = ground(&mut world);
    for name in ["Grass", "Rock"] {
        let layer = world.create(ClassName::TerrainLayer).unwrap();
        world.set_name(layer, name.to_owned()).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
    }
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local ground = workspace.Ground
        local middle = Vector3.new(0, 0, 0)
        ground:PaintMaterial(middle, 4, "Rock")
        print(ground:GetMaterialAt(middle))
        ground:ErasePaint(middle, 4)
        ground:PaintMaterial(middle, 4, ground.Rock, 1)
        print(ground:GetMaterialAt(middle))
        ground:ErasePaint(middle, 4)
        print(ground:GetMaterialAt(middle))
        print(pcall(function() ground:PaintMaterial(middle, 4, "Sand") end))
        ground:CutHole(middle, 4)
        print(ground:IsHoleAt(middle), ground:GetHeightAt(middle))
        ground:FillHole(middle, 4)
        print(ground:IsHoleAt(middle))
        local east = Vector3.new(28, 0, 28)
        ground:SetWater(east, 6, 70)
        print(string.format("%.1f", ground:GetWaterLevelAt(east)))
        ground:RemoveWater(east, 6)
        print(ground:GetWaterLevelAt(east))
        "#,
    );
    assert_eq!(printed[0], "Rock");
    assert_eq!(printed[1], "Rock");
    assert_eq!(printed[2], "Grass");
    assert!(
        printed[3].starts_with("false ") && printed[3].contains("TerrainLayers"),
        "{printed:?}"
    );
    assert_eq!(printed[4], "true nil");
    assert_eq!(printed[5], "false");
    assert_eq!(printed[6], "70.0");
    assert_eq!(printed[7], "nil");
}

#[test]
fn a_script_places_and_clears_foliage() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let terrain = ground(&mut world);
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local ground = workspace.Ground
        ground:AddFoliage("plant:Bush", Vector3.new(2, 0, 2), { Scale = 2, Yaw = 90, CanCollide = true })
        ground:AddFoliage("prop:Lamp", Vector3.new(-20, 0, -20))
        print(ground:RemoveFoliage(Vector3.new(0, 0, 0), 6))
        print(ground:RemoveFoliage(Vector3.new(0, 0, 0), 6))
        print(pcall(function() ground:AddFoliage("plant:Nope", Vector3.new(0, 0, 0)) end))
        print(pcall(function() ground:AddFoliage("plant:Bush", Vector3.new(900, 0, 0)) end))
        "#,
    );
    assert_eq!(printed[0], "1");
    assert_eq!(printed[1], "0");
    assert!(
        printed[2].contains("AddFoliage needs what to place"),
        "{printed:?}"
    );
    assert!(printed[3].contains("off the terrain"), "{printed:?}");
    let foliage = world.terrain(terrain).unwrap().foliage();
    assert_eq!(foliage.len(), 1);
    assert_eq!(foliage[0].source.entry(), "prop:Lamp");
    // At X -20, Z -20: a quarter of the way along the 8 cells, 1.5 cells in.
    assert!((foliage[0].x - 1.5).abs() < 1e-4 && (foliage[0].z - 1.5).abs() < 1e-4);
}

#[test]
fn plugins_cant_edit_terrain_in_the_editor() {
    let mut world = World::new();
    let terrain = ground(&mut world);
    let edit = crate::EditRuntime::new();
    let env = edit.environment(&world).unwrap();
    let function = edit
        .load(
            &env,
            "plugin.lua",
            "print(pcall(function() workspace.Ground:Raise(Vector3.new(0, 0, 0), 8, 1) end))",
        )
        .unwrap();
    let before = world.terrain(terrain).unwrap().heights().to_vec();
    edit.run(&mut world, &function, ());
    let printed: Vec<String> = edit.take_output().into_iter().map(|l| l.text).collect();
    assert!(
        printed[0].contains("only works while the game runs"),
        "{printed:?}"
    );
    assert_eq!(world.terrain(terrain).unwrap().heights(), before);
}
