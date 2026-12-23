use std::time::Duration;

use axcenity_assets::{LevelReport, LodReport, LodWarning, PrimitiveReport};
use axcenity_core::{ClassName, Color3, InstanceId, Material, Value, Vector3, World};
use axcenity_render::RenderStats;

use super::*;

fn no_models(_: &str) -> Option<LodReport> {
    None
}

fn no_looks(_: &str) -> Option<axcenity_assets::LookReport> {
    None
}

fn no_sky(_: &str) -> Option<std::sync::Arc<axcenity_assets::SkyImage>> {
    None
}

fn inputs<'a>(world: &'a World, frame: Option<Frame>) -> Inputs<'a> {
    Inputs {
        world,
        frame,
        models: &no_models,
        scripts: None,
        still: None,
        looks: &no_looks,
        sky_image: &no_sky,
    }
}

fn frame(stats: RenderStats) -> Frame {
    Frame {
        stats,
        texture_budget: 512 << 20,
        mesh_budget: 256 << 20,
        size: (1920, 1080),
        playing: true,
    }
}

/// The speed findings' rules (the look checks have tests of their own).
fn rules_of(findings: &[Finding]) -> Vec<Rule> {
    findings
        .iter()
        .filter(|finding| finding.basis != Basis::Look)
        .map(|finding| finding.rule)
        .collect()
}

fn part(world: &mut World, parent: InstanceId, anchored: bool) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    world
        .set_property(id, "Anchored", Value::Bool(anchored))
        .unwrap();
    id
}

#[test]
fn many_draw_calls_are_measured_and_say_where_they_went() {
    let world = World::new();
    let stats = RenderStats {
        draw_calls: 6_000,
        batches: 1_500,
        prepass_draws: 1_000,
        cascade_draws: [1_200, 900, 700, 500],
        lamp_shadow_draws: 200,
        ..RenderStats::default()
    };
    let (findings, _) = advise(&inputs(&world, Some(frame(stats))));
    let draws = &findings[0];
    assert_eq!(draws.rule, Rule::DrawCalls);
    assert_eq!(draws.basis, Basis::Measured);
    assert_eq!(draws.severity, Severity::High);
    assert!(draws.evidence[0].contains("6,000 draw calls"), "{draws:?}");
    assert!(draws.evidence[1].contains("3,500 for shadows"), "{draws:?}");
    assert!(draws.estimate.is_none(), "nothing measured after a change");
    // Shadows made 3,500 of the 6,000.
    assert!(rules_of(&findings).contains(&Rule::ShadowDraws));

    let few = RenderStats {
        draw_calls: 900,
        ..RenderStats::default()
    };
    let (findings, _) = advise(&inputs(&world, Some(frame(few))));
    assert!(rules_of(&findings).is_empty(), "{findings:?}");
}

#[test]
fn textures_over_their_budget_are_a_measured_finding() {
    let world = World::new();
    let stats = RenderStats {
        texture_bytes_wanted: 900 << 20,
        texture_bytes: 512 << 20,
        freed_for_budget: 3,
        ..RenderStats::default()
    };
    let (findings, _) = advise(&inputs(&world, Some(frame(stats))));
    assert_eq!(rules_of(&findings), [Rule::TextureMemory]);
    assert_eq!(findings[0].severity, Severity::High, "900 MB of 512 MB");
    assert!(findings[0].evidence[0].contains("900 MB"));
    assert!(findings[0].evidence[2].contains("3 meshes and textures"));
}

#[test]
fn without_a_frame_recording_or_play_test_it_says_what_it_couldnt_look_at() {
    let world = World::new();
    let (findings, notes) = advise(&inputs(&world, None));
    assert!(rules_of(&findings).is_empty());
    assert_eq!(notes.len(), 3, "{notes:?}");
    assert!(notes[0].contains("No frame measured"));
    assert!(notes[1].contains("Record"));
    assert!(notes[2].contains("Play"));
}

#[test]
fn a_script_that_holds_up_frames_is_measured_with_where_it_is() {
    let world = World::new();
    let scripts = Scripts {
        rows: vec![
            ScriptCost {
                what: "Spawner.Update".to_owned(),
                path: "ServerScripts/Spawner.lua".to_owned(),
                line: 12,
                calls: 600,
                time: Duration::from_millis(900),
                longest: Duration::from_millis(40),
                client: false,
            },
            ScriptCost {
                what: "Door.Touched".to_owned(),
                path: "World/Door.lua".to_owned(),
                line: 3,
                calls: 4,
                time: Duration::from_millis(2),
                longest: Duration::from_millis(1),
                client: false,
            },
        ],
        total: Duration::from_millis(1000),
    };
    let mut asked = inputs(&world, None);
    asked.scripts = Some(&scripts);
    let (findings, _) = advise(&asked);
    assert_eq!(
        rules_of(&findings),
        [Rule::ScriptHitch, Rule::CostlyScripts]
    );
    let hitch = &findings[0];
    assert_eq!(hitch.severity, Severity::High, "40 ms misses two frames");
    assert_eq!(hitch.evidence.len(), 1, "the 1 ms handler isn't a hitch");
    assert!(hitch.evidence[0].contains("Spawner.lua:12"), "{hitch:?}");
    assert!(findings[1].evidence[0].contains("90%"), "{:?}", findings[1]);
}

#[test]
fn many_shadow_lamps_offer_to_turn_off_only_the_short_reach_ones() {
    let mut world = World::new();
    let workspace = world.workspace();
    let mut short = Vec::new();
    for index in 0..10 {
        let holder = part(&mut world, workspace, true);
        let lamp = world.create(ClassName::PointLight).unwrap();
        world.set_parent(lamp, Some(holder)).unwrap();
        world
            .set_property(lamp, "Shadows", Value::Bool(true))
            .unwrap();
        let range = if index < 3 { 6.0 } else { 30.0 };
        world
            .set_property(lamp, "Range", Value::Number(range))
            .unwrap();
        if index < 3 {
            short.push(lamp);
        }
    }
    // Off lamps and lamps without shadows don't count.
    let off = world.create(ClassName::SpotLight).unwrap();
    world.set_parent(off, Some(workspace)).unwrap();
    world
        .set_property(off, "Shadows", Value::Bool(true))
        .unwrap();
    world
        .set_property(off, "Enabled", Value::Bool(false))
        .unwrap();

    let (findings, _) = advise(&inputs(&world, None));
    assert_eq!(rules_of(&findings), [Rule::ShadowLamps]);
    let lamps = &findings[0];
    assert_eq!(lamps.basis, Basis::Heuristic);
    assert_eq!(lamps.instances.len(), 10);
    let fix = lamps.fix.as_ref().expect("three reach 8 units or less");
    assert_eq!(fix.label, "Turn off shadows on 3 short-reach lamps");
    let changed: Vec<InstanceId> = fix.changes.iter().map(|c| c.id).collect();
    assert_eq!(changed, short);
    assert!(
        fix.changes
            .iter()
            .all(|change| change.still_applies(&world))
    );
    world
        .set_property(short[0], "Shadows", Value::Bool(false))
        .unwrap();
    assert!(!fix.changes[0].still_applies(&world), "changed since");
}

#[test]
fn parts_that_never_moved_in_play_are_measured_and_can_be_anchored() {
    let mut world = World::new();
    let workspace = world.workspace();
    let still = part(&mut world, workspace, false);
    let falls = part(&mut world, workspace, false);
    let ground = part(&mut world, workspace, true);
    // Two parts welded together, neither moving: one assembly.
    let (left, right) = (
        part(&mut world, workspace, false),
        part(&mut world, workspace, false),
    );
    let weld = world.create(ClassName::WeldConstraint).unwrap();
    world.set_parent(weld, Some(left)).unwrap();
    world
        .set_property(weld, "Part0", Value::Instance(Some(left)))
        .unwrap();
    world
        .set_property(weld, "Part1", Value::Instance(Some(right)))
        .unwrap();
    // A door on a hinge nobody opened this time: never watched.
    let door = part(&mut world, workspace, false);
    let hinge_at = world.create(ClassName::Attachment).unwrap();
    world.set_parent(hinge_at, Some(door)).unwrap();
    let hinge = world.create(ClassName::HingeConstraint).unwrap();
    world.set_parent(hinge, Some(door)).unwrap();
    world
        .set_property(hinge, "Attachment0", Value::Instance(Some(hinge_at)))
        .unwrap();
    // A character standing still: never watched.
    let npc = world.create(ClassName::Model).unwrap();
    world.set_parent(npc, Some(workspace)).unwrap();
    let humanoid = world.create(ClassName::Humanoid).unwrap();
    world.set_parent(humanoid, Some(npc)).unwrap();
    let torso = part(&mut world, npc, false);
    // A part welded to an anchored one is held, not watched.
    let bolted = part(&mut world, workspace, false);
    let bolt = world.create(ClassName::WeldConstraint).unwrap();
    world.set_parent(bolt, Some(bolted)).unwrap();
    world
        .set_property(bolt, "Part0", Value::Instance(Some(bolted)))
        .unwrap();
    world
        .set_property(bolt, "Part1", Value::Instance(Some(ground)))
        .unwrap();

    let mut watch = PlayWatch::start(&world);
    for frame in 0..400 {
        // `falls` drops, and a tiny settle of `still` doesn't count.
        let y = -(frame as f32) * 0.1;
        world
            .set_property(falls, "Position", Value::Vector3(Vector3::new(0.0, y, 0.0)))
            .unwrap();
        world
            .set_property(
                still,
                "Position",
                Value::Vector3(Vector3::new(0.0, -0.001 * (frame % 2) as f32, 0.0)),
            )
            .unwrap();
        watch.frame(&world, 1.0 / 60.0);
    }
    let report = watch.finish(&world);
    assert_eq!(report.watched, 4, "still, falls, left and right");
    assert!((report.seconds - 400.0 / 60.0).abs() < 1e-6);
    let mut found: Vec<Vec<InstanceId>> = report.assemblies.clone();
    found.sort();
    let mut expected = vec![vec![still], {
        let mut pair = vec![left, right];
        pair.sort();
        pair
    }];
    expected.sort();
    assert_eq!(found, expected);
    for skipped in [door, torso, bolted, ground] {
        assert!(!report.assemblies.iter().flatten().any(|&id| id == skipped));
    }

    let mut asked = inputs(&world, None);
    asked.still = Some(&report);
    let (findings, _) = advise(&asked);
    assert_eq!(rules_of(&findings), [Rule::StillParts]);
    let parts = &findings[0];
    assert_eq!(parts.basis, Basis::Measured);
    let fix = parts.fix.as_ref().unwrap();
    assert_eq!(fix.label, "Anchor 3 parts");
    assert!(
        fix.changes
            .iter()
            .all(|change| change.after == Value::Bool(true))
    );

    // An assembly anchored since isn't listed again.
    world
        .set_property(left, "Anchored", Value::Bool(true))
        .unwrap();
    let mut asked = inputs(&world, None);
    asked.still = Some(&report);
    let (findings, _) = advise(&asked);
    assert_eq!(findings[0].fix.as_ref().unwrap().label, "Anchor 1 part");
}

#[test]
fn a_short_play_test_says_nothing_about_still_parts() {
    let mut world = World::new();
    let workspace = world.workspace();
    part(&mut world, workspace, false);
    let mut watch = PlayWatch::start(&world);
    watch.frame(&world, 1.0);
    let report = watch.finish(&world);
    let mut asked = inputs(&world, None);
    asked.still = Some(&report);
    let (findings, notes) = advise(&asked);
    assert!(rules_of(&findings).is_empty());
    assert!(
        notes.iter().any(|note| note.contains("ran 1 s")),
        "{notes:?}"
    );
}

#[test]
fn models_without_simpler_copies_are_listed_by_triangles_drawn() {
    let mut world = World::new();
    let workspace = world.workspace();
    for mesh in [
        "models/tree.glb",
        "models/tree.glb",
        "models/rock.glb",
        "models/cup.glb",
    ] {
        let id = world.create(ClassName::MeshPart).unwrap();
        world.set_parent(id, Some(workspace)).unwrap();
        world
            .set_property(id, "MeshId", Value::String(mesh.to_owned()))
            .unwrap();
    }
    let report = |triangles: usize, missing: bool| LodReport {
        primitives: vec![PrimitiveReport {
            material: String::new(),
            cut_out: false,
            double_sided: false,
            levels: vec![LevelReport {
                triangles,
                vertices: triangles,
                share: 1.0,
                bytes: 0,
            }],
        }],
        warnings: if missing {
            vec![LodWarning::Missing {
                primitive: 0,
                triangles,
            }]
        } else {
            Vec::new()
        },
    };
    let models = |mesh: &str| match mesh {
        "models/tree.glb" => Some(report(60_000, true)),
        "models/rock.glb" => Some(report(200_000, true)),
        "models/cup.glb" => Some(report(500, true)),
        _ => None,
    };
    let asked = Inputs {
        models: &models,
        ..inputs(&world, None)
    };
    let (findings, _) = advise(&asked);
    assert_eq!(rules_of(&findings), [Rule::MissingLods, Rule::MissingLods]);
    assert!(
        findings[0].title.starts_with("rock.glb"),
        "{:?}",
        findings[0]
    );
    assert!(findings[1].evidence[0].contains("placed 2 times"));
    assert_eq!(findings[1].instances.len(), 2);
    assert_eq!(findings[0].basis, Basis::Heuristic);
}

#[test]
fn a_flat_model_in_a_streaming_world_is_one_big_unit() {
    let mut world = World::new();
    let workspace = world.workspace();
    world
        .set_property(workspace, "StreamingEnabled", Value::Bool(true))
        .unwrap();
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(workspace)).unwrap();
    world
        .set_property(model, "Name", Value::String("City".into()))
        .ok();
    for _ in 0..axcenity_core::streaming::LARGE_UNIT + 1 {
        part(&mut world, model, true);
    }
    let (findings, _) = advise(&inputs(&world, None));
    assert_eq!(rules_of(&findings), [Rule::LargeUnit]);
    assert_eq!(findings[0].instances, [model]);
}

#[test]
fn a_big_world_without_streaming_is_a_rule_of_thumb() {
    let mut world = World::new();
    let workspace = world.workspace();
    let folder = world.create(ClassName::Folder).unwrap();
    world.set_parent(folder, Some(workspace)).unwrap();
    for _ in 0..STREAMING_PARTS + 1 {
        part(&mut world, folder, true);
    }
    let (findings, _) = advise(&inputs(&world, None));
    assert_eq!(rules_of(&findings), [Rule::StreamingOff]);
    assert!(findings[0].fix.is_none(), "turning it on changes the game");
}

#[test]
fn measured_findings_come_before_rules_of_thumb() {
    let mut world = World::new();
    let workspace = world.workspace();
    for _ in 0..SHADOW_LAMPS + 1 {
        let lamp = world.create(ClassName::PointLight).unwrap();
        world.set_parent(lamp, Some(workspace)).unwrap();
        world
            .set_property(lamp, "Shadows", Value::Bool(true))
            .unwrap();
    }
    let stats = RenderStats {
        draw_calls: 2_500,
        batches: 2_500,
        ..RenderStats::default()
    };
    let (findings, _) = advise(&inputs(&world, Some(frame(stats))));
    assert_eq!(rules_of(&findings), [Rule::DrawCalls, Rule::ShadowLamps]);
}

#[test]
fn every_rule_has_its_heading_in_the_documentation() {
    let page = include_str!("../../../documentation/reference/performance-advisor.md");
    for rule in Rule::ALL {
        let heading = format!("## {}", rule.heading());
        assert!(page.contains(&heading), "missing {heading:?}");
    }
    assert_eq!(
        Rule::StillParts.anchor(),
        "unanchored-parts-that-never-moved"
    );
}

#[test]
fn the_panel_draws_and_names_each_change() {
    let mut world = World::new();
    let workspace = world.workspace();
    let lamp = world.create(ClassName::PointLight).unwrap();
    world.set_parent(lamp, Some(workspace)).unwrap();
    let change = Change {
        id: lamp,
        property: "Shadows",
        before: Value::Bool(true),
        after: Value::Bool(false),
    };
    assert_eq!(
        panel::describe(&world, &change),
        "World.PointLight.Shadows: true → false"
    );
    let stats = RenderStats {
        draw_calls: 6_000,
        ..RenderStats::default()
    };
    let mut advisor = Advisor::default();
    advisor.set(advise(&inputs(&world, Some(frame(stats)))));
    assert!(!advisor.findings().is_empty());
    let ctx = axcenity_editor_kit::theme::test_context();
    let input = || eframe::egui::RawInput {
        screen_rect: Some(eframe::egui::Rect::from_min_size(
            eframe::egui::Pos2::ZERO,
            eframe::egui::vec2(260.0, 800.0),
        )),
        ..Default::default()
    };
    for _ in 0..2 {
        let mut action = AdvisorAction::None;
        let _ = axcenity_editor_kit::theme::run(&ctx, input(), |ui| {
            action = advisor.show(ui, &world, true, false);
        });
        assert_eq!(action, AdvisorAction::None);
    }
}

/// The look findings' rules.
fn looks_of(findings: &[Finding]) -> Vec<Rule> {
    findings
        .iter()
        .filter(|finding| finding.basis == Basis::Look)
        .map(|finding| finding.rule)
        .collect()
}

/// A world graded and auto-exposed, so only what a test adds is found.
fn set_up_world() -> World {
    let mut world = World::new();
    let lighting = world.lighting();
    world
        .set_property(lighting, "AutoExposure", Value::Bool(true))
        .unwrap();
    let grade = world.create(ClassName::ColorCorrectionEffect).unwrap();
    world.set_parent(grade, Some(lighting)).unwrap();
    world
}

#[test]
fn a_new_world_is_offered_auto_exposure_and_told_it_has_no_grading() {
    let world = World::new();
    let (findings, _) = advise(&inputs(&world, None));
    assert_eq!(looks_of(&findings), [Rule::LookExposure, Rule::LookGrading]);
    let exposure = findings
        .iter()
        .find(|finding| finding.rule == Rule::LookExposure)
        .unwrap();
    let fix = exposure.fix.as_ref().unwrap();
    assert_eq!(fix.changes[0].property, "AutoExposure");
    assert!(fix.changes[0].still_applies(&world));
    assert!(looks_of(&advise(&inputs(&set_up_world(), None)).0).is_empty());
}

#[test]
fn part_and_model_colours_outside_natures_range_are_listed() {
    let mut world = set_up_world();
    let workspace = world.workspace();
    let colored = |world: &mut World, color: Color3, material: Material| {
        let id = part(world, workspace, true);
        world
            .set_property(id, "Color", Value::Color3(color))
            .unwrap();
        world
            .set_property(id, "Material", Value::Material(material))
            .unwrap();
        id
    };
    let white = colored(&mut world, Color3::new(1.0, 1.0, 1.0), Material::Plastic);
    let neon_red = colored(
        &mut world,
        Color3::new(1.0, 0.0, 0.0),
        Material::SmoothPlastic,
    );
    colored(&mut world, Color3::new(0.5, 0.45, 0.4), Material::Concrete);
    // Glowing and metal parts follow other rules, and a SurfaceAppearance's
    // maps draw a part whose colour only tints them.
    colored(&mut world, Color3::new(1.0, 1.0, 1.0), Material::Neon);
    let dressed = colored(&mut world, Color3::new(1.0, 1.0, 1.0), Material::Plastic);
    let appearance = world.create(ClassName::SurfaceAppearance).unwrap();
    world.set_parent(appearance, Some(dressed)).unwrap();
    colored(&mut world, Color3::new(0.02, 0.02, 0.02), Material::Metal);
    let mesh = world.create(ClassName::MeshPart).unwrap();
    world.set_parent(mesh, Some(workspace)).unwrap();
    world
        .set_property(mesh, "MeshId", Value::String("models/crate.glb".into()))
        .unwrap();
    let look = |albedo: [f32; 3], name: &str| axcenity_assets::MaterialLook {
        name: name.to_owned(),
        albedo,
        metalness: 0.0,
        roughness: 0.5,
        roughness_map: true,
        textured: true,
        see_through: false,
        special: false,
        glowing: false,
    };
    let looks = |mesh: &str| {
        (mesh == "models/crate.glb").then(|| axcenity_assets::LookReport {
            materials: vec![look([0.003; 3], "Tar"), look([0.2; 3], "Wood")],
        })
    };
    let asked = Inputs {
        looks: &looks,
        ..inputs(&world, None)
    };
    let (findings, _) = advise(&asked);
    assert_eq!(looks_of(&findings), [Rule::LookAlbedo]);
    let albedo = &findings[0];
    assert_eq!(
        albedo.title,
        "1 model and 2 parts with colours too bright, dark or saturated"
    );
    assert!(
        albedo.evidence[0].starts_with("crate.glb: Tar too dark"),
        "{:?}",
        albedo.evidence
    );
    assert!(!albedo.evidence[0].contains("Wood"));
    assert_eq!(albedo.instances, [mesh, white, neon_red]);
}

#[test]
fn textured_materials_without_roughness_maps_are_a_look_finding() {
    let mut world = set_up_world();
    let workspace = world.workspace();
    for mesh in ["models/a.glb", "models/b.glb"] {
        let id = world.create(ClassName::MeshPart).unwrap();
        world.set_parent(id, Some(workspace)).unwrap();
        world
            .set_property(id, "MeshId", Value::String(mesh.into()))
            .unwrap();
    }
    let flat = |name: &str, roughness_map| axcenity_assets::MaterialLook {
        name: name.to_owned(),
        albedo: [0.3; 3],
        metalness: 0.0,
        roughness: 0.5,
        roughness_map,
        textured: true,
        see_through: false,
        special: false,
        glowing: false,
    };
    let looks = |mesh: &str| {
        Some(axcenity_assets::LookReport {
            materials: if mesh == "models/a.glb" {
                vec![flat("Stone", false), flat("Wood", false)]
            } else {
                vec![flat("Bark", false), flat("Moss", true)]
            },
        })
    };
    let asked = Inputs {
        looks: &looks,
        ..inputs(&world, None)
    };
    let (findings, _) = advise(&asked);
    assert_eq!(looks_of(&findings), [Rule::LookRoughness]);
    let found = findings.last().unwrap();
    assert!(found.evidence[0].starts_with("3 of the 4 textured materials"));
    assert_eq!(found.evidence[1], "a.glb: Stone, Wood.");
}

#[test]
fn a_sun_away_from_the_sky_pictures_sun_is_offered_the_pictures_time_of_day() {
    // A sky picture whose sun stands where ClockTime 10.52 at latitude
    // -36.77 puts it: an even sky with a bright 3 × 3 patch there.
    let (width, height) = (512u32, 256u32);
    let mut pixels = vec![image::Rgb([1.0f32; 3]); (width * height) as usize];
    let [x, y, z] = [0.3778f32, 0.7416, -0.5543];
    let u = x.atan2(-z) / std::f32::consts::TAU + 0.5;
    let v = y.acos() / std::f32::consts::PI;
    let (column, row) = ((u * width as f32) as u32, (v * height as f32) as u32);
    for row in row - 1..=row + 1 {
        for column in column - 1..=column + 1 {
            pixels[(row * width + column) as usize] = image::Rgb([5000.0; 3]);
        }
    }
    let mut bytes = Vec::new();
    image::codecs::hdr::HdrEncoder::new(&mut bytes)
        .encode(&pixels, width as usize, height as usize)
        .unwrap();
    let sky = std::sync::Arc::new(axcenity_assets::decode_sky_image(&bytes, "sky.hdr").unwrap());
    let sky_image = |_: &str| Some(sky.clone());
    let mut world = set_up_world();
    let lighting = world.lighting();
    world
        .set_property(
            lighting,
            "SkyImage",
            Value::String("assets/sky/sky.hdr".into()),
        )
        .unwrap();
    let asked = |world: &World| {
        advise(&Inputs {
            sky_image: &sky_image,
            ..inputs(world, None)
        })
        .0
    };
    // The default time of day puts the sun far from the picture's.
    let findings = asked(&world);
    assert_eq!(looks_of(&findings), [Rule::LookSunSky]);
    let fix = findings[0].fix.clone().unwrap();
    for change in &fix.changes {
        world
            .set_property(change.id, change.property, change.after.clone())
            .unwrap();
    }
    let time = world.get(lighting).unwrap().property("ClockTime").cloned();
    let Some(Value::Number(time)) = time else {
        panic!("{time:?}")
    };
    // The picture's own time of day.
    assert!((time - 10.52).abs() < 0.15, "{time}");
    assert!(looks_of(&asked(&world)).is_empty());
}
