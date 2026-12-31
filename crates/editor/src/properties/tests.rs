use super::*;
use axcenity_core::ClassName;

fn titles(sections: &[Section]) -> Vec<&'static str> {
    sections.iter().map(|section| section.title).collect()
}

#[test]
fn part_properties_are_grouped_like_studio_and_none_are_left_out() {
    let mut world = World::new();
    let part = world.create(ClassName::Part).unwrap();
    let instance = world.get(part).unwrap();

    let sections = sections(instance);
    assert_eq!(
        titles(&sections),
        [
            "Appearance",
            "Behavior",
            "Physics",
            "Part",
            "Pivot",
            "Tiling"
        ]
    );
    let names: Vec<&str> = sections
        .iter()
        .flat_map(|section| section.properties.iter().map(|(name, _)| *name))
        .collect();
    assert_eq!(
        names,
        [
            "Color",
            "Material",
            "MaterialVariant",
            "BlueprintTexture",
            "Metalness",
            "Roughness",
            "Transparency",
            "EmissiveColor",
            "Emission",
            "CastShadow",
            "WeatherSurface",
            "TerrainBlend",
            "Locked",
            "Anchored",
            "CanCollide",
            "CanTouch",
            "CanQuery",
            "CollisionGroup",
            "WindAffected",
            "CustomPhysicalProperties",
            "Massless",
            "LinearDrag",
            "AngularDrag",
            "RollingFriction",
            "AssemblyLinearVelocity",
            "AssemblyAngularVelocity",
            "Shape",
            "Position",
            "Orientation",
            "Size",
            "PivotOffset",
            "TileSize",
            "TextureRotation",
            "TextureOffset"
        ]
    );
    // Every property shows exactly once, with its current value.
    assert_eq!(names.len(), instance.properties().count());
    for section in &sections {
        for (name, value) in &section.properties {
            assert_eq!(instance.property(name), Some(value));
        }
    }
}

#[test]
fn ui_properties_only_appear_in_the_ui_section_for_ui_instances() {
    let mut world = World::new();
    let frame = world.create(ClassName::Frame).unwrap();
    let sections = sections(world.get(frame).unwrap());

    assert_eq!(titles(&sections), ["Layout", "Look", "Interaction"]);
    assert!(
        sections[0]
            .properties
            .iter()
            .any(|(name, _)| *name == "Position")
    );
}

#[test]
fn surface_appearances_show_their_maps_then_how_they_are_read() {
    let mut world = World::new();
    let look = world.create(ClassName::SurfaceAppearance).unwrap();
    let sections = sections(world.get(look).unwrap());
    assert_eq!(
        titles(&sections),
        ["Appearance", "Surface", "Map Settings", "Tiling"]
    );
    let placement: Vec<&str> = sections[3]
        .properties
        .iter()
        .map(|(name, _)| *name)
        .collect();
    // Its height map's depth sits with them, as a terrain layer's does.
    assert_eq!(
        placement,
        ["Tiling", "Offset", "TextureRotation", "ParallaxDepth"]
    );
    let maps: Vec<&str> = sections[1]
        .properties
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| is_map(name))
        .collect();
    assert_eq!(maps.len(), 10);
    assert!(!is_map("NormalMapDirectX") && !is_map("MaterialName"));
}

#[test]
fn the_workspace_shows_only_its_gravity_wind_and_decal_cap_and_other_services_nothing() {
    let world = World::new();
    let workspace = world.get(world.workspace()).unwrap();
    let sections = sections(workspace);
    assert_eq!(
        titles(&sections),
        ["Physics", "Wind", "Decals", "Streaming"]
    );
    assert_eq!(sections[0].properties[0].0, "Gravity");
    assert_eq!(sections[1].properties[0].0, "GlobalWind");
    assert_eq!(sections[2].properties[0].0, "MaxSpawnedDecals");
    let storage = world.get(world.replicated_storage()).unwrap();
    assert!(super::sections(storage).is_empty());
}

#[test]
fn parts_can_be_renamed_here_scripts_only_in_the_explorer_and_services_never() {
    let mut world = World::new();
    let part = world.create(ClassName::Part).unwrap();
    let script = world.create(ClassName::Script).unwrap();
    assert!(can_rename_here(world.get(part).unwrap()));
    assert!(can_rename(world.get(script).unwrap()));
    assert!(!can_rename_here(world.get(script).unwrap()));
    assert!(!can_rename(world.get(world.workspace()).unwrap()));
    assert!(!can_rename(world.get(world.root()).unwrap()));
}

mod attribute_section_tests {
    use super::*;

    /// A Folder with an attribute of every kind and some tags draws its
    /// Attributes section and Tags row inside a 260-point column, and
    /// clicking nothing makes no edit. With `AXCENITY_SNAPSHOTS` set it's
    /// saved as `properties-attributes.png`.
    #[test]
    fn attributes_and_tags_draw_in_a_narrow_column() {
        let mut world = World::new();
        let folder = world.create(ClassName::Folder).unwrap();
        world.set_parent(folder, Some(world.workspace())).unwrap();
        for (name, make) in ATTRIBUTE_TYPES {
            world.set_attribute(folder, name, Some(make())).unwrap();
        }
        world.add_tag(folder, "Lava").unwrap();
        world.add_tag(folder, "Hazard").unwrap();
        let size = egui::vec2(260.0, 1100.0);
        let mut fit = None;
        let mut edit = None;
        let mut draw = |ui: &mut egui::Ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let room = ui.max_rect();
                edit = show(
                    ui,
                    &world,
                    &Assets::default(),
                    Some(folder),
                    false,
                    &[],
                    |_| {},
                );
                fit = Some((ui.min_rect(), room));
            });
        };
        let ctx = theme::test_context();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let _ = crate::theme::run(&ctx, input, |ui| draw(ui));
        }
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            crate::snapshot::snapshot(
                &std::path::PathBuf::from(folder).join("properties-attributes.png"),
                size,
                vec![Vec::new(); 3],
                &mut draw,
            );
        }
        let (used, room) = fit.unwrap();
        assert!(
            used.width() <= room.width() + 0.5,
            "{} in {}",
            used.width(),
            room.width()
        );
        assert_eq!(edit, None);
    }
}

mod physics_section_tests {
    use super::*;

    /// A Rubber Part with its own physical properties draws the Physics
    /// section (Custom on, five numbers, Massless and both velocities)
    /// inside a 260-point column. With `AXCENITY_SNAPSHOTS` set it's saved
    /// as `properties-physics.png`.
    #[test]
    fn a_parts_physics_section_draws_in_a_narrow_column() {
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        world
            .set_property(part, "Material", Value::Material(Material::Rubber))
            .unwrap();
        let custom = PhysicalProperties {
            friction: 0.2,
            ..Material::Rubber.physical()
        };
        world
            .set_property(
                part,
                "CustomPhysicalProperties",
                Value::PhysicalProperties(Some(custom)),
            )
            .unwrap();
        let titles: Vec<&str> = sections(world.get(part).unwrap())
            .iter()
            .map(|section| section.title)
            .collect();
        assert!(titles.contains(&"Physics"), "{titles:?}");
        let size = egui::vec2(260.0, 1300.0);
        let mut fit = None;
        let mut edit = None;
        let mut draw = |ui: &mut egui::Ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let room = ui.max_rect();
                edit = show(
                    ui,
                    &world,
                    &Assets::default(),
                    Some(part),
                    false,
                    &[],
                    |_| {},
                );
                fit = Some((ui.min_rect(), room));
            });
        };
        let ctx = theme::test_context();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let _ = crate::theme::run(&ctx, input, |ui| draw(ui));
        }
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            crate::snapshot::snapshot(
                &std::path::PathBuf::from(folder).join("properties-physics.png"),
                size,
                vec![Vec::new(); 3],
                &mut draw,
            );
        }
        let (used, room) = fit.unwrap();
        assert!(
            used.width() <= room.width() + 0.5,
            "{} in {}",
            used.width(),
            room.width()
        );
        assert_eq!(edit, None);
    }
}

mod prefab_override_tests {
    use std::sync::Arc;

    use axcenity_core::prefab::{Overrides, PrefabLink, PrefabSource, sync};

    use super::*;

    /// A placed copy of a one-Part prefab whose Color it overrides draws
    /// Color bold with a ↺ in a 260-point column, and other properties
    /// plainly. With `AXCENITY_SNAPSHOTS` set it's saved as
    /// `properties-prefab-override.png`.
    #[test]
    fn an_overridden_property_is_bold_with_a_revert_button() {
        let mut source = World::new();
        let original = source.create(ClassName::Part).unwrap();
        source
            .set_parent(original, Some(source.workspace()))
            .unwrap();
        let source = Arc::new(PrefabSource {
            world: source,
            roots: vec![original],
        });
        let mut world = World::new();
        let part = world.copy_from(&source.world, original).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        world
            .set_prefab(
                part,
                Some(PrefabLink::new("assets/prefabs/Crate.prefab.json", 0)),
            )
            .unwrap();
        sync(&mut world, part, &source, 0, &Overrides::default());
        world
            .set_property(part, "Color", Value::Color3(Color3::new(1.0, 0.0, 0.0)))
            .unwrap();

        let size = egui::vec2(260.0, 700.0);
        let mut fit = None;
        let mut edit = None;
        let mut draw = |ui: &mut egui::Ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let room = ui.max_rect();
                edit = show(
                    ui,
                    &world,
                    &Assets::default(),
                    Some(part),
                    false,
                    &[],
                    |_| {},
                );
                fit = Some((ui.min_rect(), room));
            });
        };
        let ctx = theme::test_context();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let _ = crate::theme::run(&ctx, input, |ui| draw(ui));
        }
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            crate::snapshot::snapshot(
                &std::path::PathBuf::from(folder).join("properties-prefab-override.png"),
                size,
                vec![Vec::new(); 3],
                &mut draw,
            );
        }
        let (used, room) = fit.unwrap();
        assert!(used.width() <= room.width() + 0.5);
        assert_eq!(edit, None);
    }
}

mod decal_section_tests {
    use super::*;

    fn titles(instance: &Instance) -> Vec<&'static str> {
        sections(instance)
            .iter()
            .map(|section| section.title)
            .collect()
    }

    /// Phase 75: a Decal's and a ProjectedDecal's picture settings are one
    /// section, and a ProjectedDecal's box another; nothing is left over.
    #[test]
    fn decals_show_their_picture_and_box_sections() {
        let mut world = World::new();
        let decal = world.create(ClassName::Decal).unwrap();
        let projected = world.create(ClassName::ProjectedDecal).unwrap();
        assert_eq!(titles(world.get(decal).unwrap()), ["Appearance", "Decal"]);
        assert_eq!(
            titles(world.get(projected).unwrap()),
            ["Appearance", "Decal", "Decal Surface", "Box"]
        );
    }

    /// Every property the panel shows for the classes beginners meet first
    /// says on hover what it does, from the script API's descriptions.
    #[test]
    fn common_properties_say_what_they_do() {
        let mut world = World::new();
        let mut missing = Vec::new();
        for class in [
            ClassName::Part,
            ClassName::MeshPart,
            ClassName::Model,
            ClassName::PointLight,
            ClassName::SpotLight,
            ClassName::Sound,
            ClassName::ParticleEmitter,
            ClassName::Decal,
            ClassName::Animation,
            ClassName::Animator,
        ] {
            let id = world.create(class).unwrap();
            let instance = world.get(id).unwrap();
            for section in sections(instance) {
                for (name, _) in section.properties {
                    if description(class, name).is_none_or(str::is_empty) {
                        missing.push(format!("{class:?}.{name}"));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "no description: {missing:?}");
        assert!(description(ClassName::Part, "Name").is_some());
        assert!(
            description(ClassName::Part, "Anchored")
                .unwrap()
                .contains("stays where it is")
        );
    }

    #[test]
    fn the_filter_ignores_case_and_spaces() {
        assert!(matches_filter("WalkSpeed", "walk speed"));
        assert!(matches_filter("CanCollide", "COLL"));
        assert!(matches_filter("Anchored", ""));
        assert!(!matches_filter("Anchored", "color"));
    }

    /// Text drawn by the Properties panel for `id` with `filter` typed in
    /// its filter box.
    pub(super) fn shown_with_filter(world: &World, id: InstanceId, filter: &str) -> Vec<String> {
        fn walk(shape: &egui::Shape, found: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(text) => found.push(text.galley.text().to_owned()),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, found)),
                _ => {}
            }
        }
        let ctx = crate::theme::test_context();
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("properties filter"), filter.to_owned()));
        let mut found = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 2000.0),
                )),
                ..Default::default()
            };
            let output = crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = show(ui, world, &Assets::default(), Some(id), false, &[], |_| {});
                });
            });
            found.clear();
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut found);
            }
        }
        found
    }

    /// Draws the Properties panel for `id` with `filter` typed, clicks the
    /// first ↺ it shows, and returns the edit made, or `None` when there's
    /// no ↺.
    fn click_reset(world: &World, id: InstanceId, filter: &str, playing: bool) -> Option<Edit> {
        click_reset_at(world, id, filter, playing, false)
    }

    /// [`click_reset`] on the last ↺ drawn (with `last`): a section
    /// header's, which is drawn after its rows.
    fn click_reset_at(
        world: &World,
        id: InstanceId,
        filter: &str,
        playing: bool,
        last: bool,
    ) -> Option<Edit> {
        let find = |shape: &egui::Shape, at: &mut Option<egui::Pos2>| {
            fn walk(shape: &egui::Shape, last: bool, at: &mut Option<egui::Pos2>) {
                match shape {
                    egui::Shape::Text(text)
                        if (last || at.is_none())
                            && text.galley.text() == icons::ARROW_COUNTER_CLOCKWISE =>
                    {
                        *at = Some(text.visual_bounding_rect().center());
                    }
                    egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, last, at)),
                    _ => {}
                }
            }
            walk(shape, last, at)
        };
        let ctx = crate::theme::test_context();
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("properties filter"), filter.to_owned()));
        let frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 2000.0),
                )),
                events,
                ..Default::default()
            };
            let mut edit = None;
            let output = crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    edit = show(
                        ui,
                        world,
                        &Assets::default(),
                        Some(id),
                        playing,
                        &[],
                        |_| {},
                    );
                });
            });
            let mut at = None;
            for clipped in &output.shapes {
                find(&clipped.shape, &mut at);
            }
            (at, edit)
        };
        frame(Vec::new());
        let (at, _) = frame(Vec::new());
        let at = at?;
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(at)]);
        frame(vec![press(true)]);
        frame(vec![press(false)]).1
    }

    /// A new project's Lighting reads as unchanged: ↺ sets what a new
    /// project starts with (Auto Exposure on), not the class's default, and
    /// a section's header ↺ sets its changed settings back as one step
    /// (Paul 2026-12-25: "go back to normal").
    #[test]
    fn lighting_resets_to_how_a_new_project_starts_and_sections_reset_whole() {
        let mut world = World::new();
        let lighting = world.lighting();
        for (name, value) in axcenity_project::new_project_values(ClassName::Lighting, false) {
            world.set_property(lighting, name, value.clone()).unwrap();
        }
        assert_eq!(click_reset(&world, lighting, "auto exposure", false), None);
        world
            .set_property(lighting, "AutoExposure", Value::Bool(false))
            .unwrap();
        assert_eq!(
            click_reset(&world, lighting, "auto exposure", false),
            Some(Edit::Property("AutoExposure", Value::Bool(true)))
        );
        assert_eq!(
            click_reset_at(&world, lighting, "auto exposure", false, true),
            Some(Edit::Properties {
                label: "Reset Section",
                values: vec![("AutoExposure", Value::Bool(true))],
                whole: true,
            })
        );
        // A range row's ↺ sets back whichever end changed.
        world
            .set_property(lighting, "AutoExposure", Value::Bool(true))
            .unwrap();
        let normal =
            super::normal_value(&world, world.get(lighting).unwrap(), "MaxExposure").unwrap();
        world
            .set_property(lighting, "MaxExposure", Value::Number(12.0))
            .unwrap();
        assert_eq!(
            click_reset(&world, lighting, "ev range", false),
            Some(Edit::Property("MaxExposure", normal))
        );
    }

    /// A property that differs from its class's default gets ↺, which sets
    /// the default back; one that doesn't, a locked one and one during Play
    /// get none.
    #[test]
    fn a_changed_property_resets_to_its_default_with_one_click() {
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        let default = ClassName::Part
            .default_properties()
            .into_iter()
            .find(|(name, _)| *name == "Transparency")
            .unwrap()
            .1;
        assert_eq!(click_reset(&world, part, "transparency", false), None);

        world
            .set_property(part, "Transparency", Value::Number(0.5))
            .unwrap();
        assert_eq!(
            click_reset(&world, part, "transparency", false),
            Some(Edit::Property("Transparency", default))
        );
        // Play's changes are kept or dropped at Stop, not reset.
        assert_eq!(click_reset(&world, part, "transparency", true), None);
        // Only Locked can be changed on something locked.
        world
            .set_property(part, "Locked", Value::Bool(true))
            .unwrap();
        assert_eq!(click_reset(&world, part, "transparency", false), None);
        assert_eq!(
            click_reset(&world, part, "locked", false),
            Some(Edit::Property("Locked", Value::Bool(false)))
        );

        // With AXCENITY_SNAPSHOTS: a moved, half-clear part with the mouse
        // over Transparency's ↺.
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            world
                .set_property(part, "Locked", Value::Bool(false))
                .unwrap();
            world
                .set_property(
                    part,
                    "Position",
                    Value::Vector3(Vector3::new(4.0, 2.0, 0.0)),
                )
                .unwrap();
            let mut frames = vec![Vec::new(); 6];
            frames[0].push(egui::Event::PointerMoved(egui::pos2(21.0, 427.0)));
            crate::snapshot::snapshot(
                &std::path::PathBuf::from(folder).join("properties-reset.png"),
                egui::vec2(300.0, 560.0),
                frames,
                |ui| {
                    ui.data_mut(|d| {
                        d.insert_temp(egui::Id::new("properties filter"), String::new())
                    });
                    egui::CentralPanel::default().show(ui, |ui| {
                        let _ = show(
                            ui,
                            &world,
                            &Assets::default(),
                            Some(part),
                            false,
                            &[],
                            |_| {},
                        );
                    });
                },
            );
        }
    }

    #[test]
    fn defaults_are_said_briefly() {
        assert_eq!(default_text(&Value::Number(0.25)).as_deref(), Some("0.25"));
        assert_eq!(default_text(&Value::Number(16.0)).as_deref(), Some("16"));
        assert_eq!(default_text(&Value::Bool(true)).as_deref(), Some("on"));
        assert_eq!(
            default_text(&Value::Vector3(Vector3::new(4.0, 1.0, 2.0))).as_deref(),
            Some("4, 1, 2")
        );
        assert_eq!(
            default_text(&Value::String(String::new())).as_deref(),
            Some("empty")
        );
    }

    /// Rare settings start folded under each section's own "Advanced (N)",
    /// whose header counts the ones changed; the filter finds them and
    /// opens it.
    #[test]
    fn rare_settings_fold_under_advanced_and_say_how_many_changed() {
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        let has = |shown: &[String], text: &str| shown.iter().any(|t| t == text);

        let shown = shown_with_filter(&world, part, "");
        let fold = |shown: &[String]| shown.iter().any(|t| t.starts_with("Advanced ("));
        assert!(fold(&shown), "{shown:?}");
        for rare in ["Massless", "Collision Group", "Material Variant"] {
            assert!(!has(&shown, rare), "{rare} is folded: {shown:?}");
        }
        for common in ["Color", "Anchored", "Can Collide", "Size"] {
            assert!(has(&shown, common), "{common} stays: {shown:?}");
        }

        world
            .set_property(part, "Massless", Value::Bool(true))
            .unwrap();
        let shown = shown_with_filter(&world, part, "");
        assert!(
            shown
                .iter()
                .any(|t| t.starts_with("Advanced (") && t.ends_with(" · 1 changed")),
            "{shown:?}"
        );

        let shown = shown_with_filter(&world, part, "mass");
        assert!(has(&shown, "Massless"), "{shown:?}");

        // With AXCENITY_SNAPSHOTS: the part's panel, Advanced closed.
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            crate::snapshot::snapshot(
                &std::path::PathBuf::from(folder).join("properties-advanced.png"),
                egui::vec2(300.0, 1100.0),
                vec![Vec::new(); 3],
                |ui| {
                    ui.data_mut(|d| {
                        d.insert_temp(egui::Id::new("properties filter"), String::new())
                    });
                    egui::CentralPanel::default().show(ui, |ui| {
                        let _ = show(
                            ui,
                            &world,
                            &Assets::default(),
                            Some(part),
                            false,
                            &[],
                            |_| {},
                        );
                    });
                },
            );
        }

        // Lights keep Brightness in view; an emitter's is rare.
        assert!(!is_advanced(ClassName::PointLight, "Brightness"));
        assert!(is_advanced(ClassName::ParticleEmitter, "Brightness"));
        assert!(is_advanced(
            ClassName::ThirdPersonController,
            "MaxStepHeight"
        ));
        assert!(!is_advanced(ClassName::ThirdPersonController, "WalkSpeed"));
        assert!(is_advanced(ClassName::TextLabel, "RichText"));
        assert!(!is_advanced(ClassName::TextLabel, "Text"));
    }

    /// Typing in Filter properties leaves only the rows whose names match
    /// (and whole sections whose titles do), and says so when none do.
    #[test]
    fn filter_properties_shows_only_matching_rows() {
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        world
            .set_attribute(part, "Health", Some(Value::Number(100.0)))
            .unwrap();
        let has = |shown: &[String], text: &str| shown.iter().any(|t| t == text);

        let all = shown_with_filter(&world, part, "");
        for name in ["Name", "Color", "Anchored", "Can Collide", "Size", "Health"] {
            assert!(has(&all, name), "{name} shows unfiltered: {all:?}");
        }

        // The header says the class; its own row is only for the filter.
        assert!(!has(&all, "Class Name"), "{all:?}");
        assert!(has(&shown_with_filter(&world, part, "class"), "Class Name"));

        let shown = shown_with_filter(&world, part, "can coll");
        assert!(has(&shown, "Can Collide"), "{shown:?}");
        for hidden in ["Name", "Color", "Anchored", "Size", "Health"] {
            assert!(!has(&shown, hidden), "{hidden} is filtered out: {shown:?}");
        }

        // A section's title shows all of it.
        let shown = shown_with_filter(&world, part, "appearance");
        assert!(
            has(&shown, "Color") && has(&shown, "Roughness"),
            "{shown:?}"
        );
        assert!(!has(&shown, "Anchored"), "{shown:?}");

        // Attributes match by name too.
        let shown = shown_with_filter(&world, part, "health");
        assert!(has(&shown, "Health"), "{shown:?}");

        let shown = shown_with_filter(&world, part, "zzz");
        assert!(
            shown.iter().any(|t| t.contains("No properties match")),
            "{shown:?}"
        );

        // With AXCENITY_SNAPSHOTS: the panel filtered to "can", and
        // unfiltered with the mouse over Anchored, showing what it does.
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            let folder = std::path::PathBuf::from(folder);
            for (file, filter, hover) in [
                ("properties-filter.png", "can", None),
                (
                    "properties-description.png",
                    "",
                    Some(egui::pos2(40.0, 427.0)),
                ),
            ] {
                let mut draw = |ui: &mut egui::Ui| {
                    ui.data_mut(|d| {
                        d.insert_temp(egui::Id::new("properties filter"), filter.to_owned())
                    });
                    egui::CentralPanel::default().show(ui, |ui| {
                        let _ = show(
                            ui,
                            &world,
                            &Assets::default(),
                            Some(part),
                            false,
                            &[],
                            |_| {},
                        );
                    });
                };
                let frames = match hover {
                    Some(at) => {
                        let mut frames = vec![Vec::new(); 6];
                        frames[0].push(egui::Event::PointerMoved(at));
                        frames
                    }
                    None => vec![Vec::new(); 3],
                };
                crate::snapshot::snapshot(
                    &folder.join(file),
                    egui::vec2(300.0, 620.0),
                    frames,
                    &mut draw,
                );
            }
        }
    }

    /// PlayerSetup's character switches read as plain words, the fighting
    /// one off until turned on; scripts still use the code names.
    #[test]
    fn player_setup_says_players_fight_hand_to_hand() {
        let world = World::new();
        let instance = world.get(world.starter_player()).unwrap();
        let sections = sections(instance);
        assert_eq!(sections.len(), 1, "{sections:?}");
        let names: Vec<String> = sections[0]
            .properties
            .iter()
            .map(|(name, _)| shown_name(ClassName::StarterPlayer, sections[0].title, name))
            .collect();
        assert_eq!(
            names,
            [
                "Character",
                "Plant feet",
                "React to surroundings",
                "Players fight hand to hand"
            ]
        );
        assert_eq!(
            instance.property("CharacterFighting"),
            Some(&Value::Bool(false))
        );
    }

    /// The building tools' objects (floor plans and sketches) each have
    /// sections of their own: nothing is left in Other, every setting shows
    /// once, and each goes by a plain name. Before, their Height, Width,
    /// Thickness, Shape and Size matched other classes' sections and
    /// showed nowhere.
    #[test]
    fn building_settings_have_their_own_sections_and_plain_names() {
        let mut world = World::new();
        for layout in labels::LAYOUTS {
            let id = world
                .service(layout.class)
                .unwrap_or_else(|| world.create(layout.class).unwrap());
            let instance = world.get(id).unwrap();
            let sections = sections(instance);
            let names: Vec<&str> = sections
                .iter()
                .flat_map(|section| section.properties.iter().map(|(name, _)| *name))
                .collect();
            assert!(
                !sections.iter().any(|section| section.title == "Other"),
                "{:?} still has an Other section: {sections:?}",
                layout.class
            );
            assert_eq!(
                names.len(),
                instance.properties().count(),
                "{:?} shows each setting once: {names:?}",
                layout.class
            );
            for (name, _) in instance.properties() {
                assert!(names.contains(&name), "{:?}.{name} shows", layout.class);
                assert!(
                    labels::label(layout.class, name).is_some(),
                    "{:?}.{name} has a plain name",
                    layout.class
                );
            }
        }
        assert!(is_advanced(ClassName::PlanStair, "StepHeight"));
        assert!(!is_advanced(ClassName::PlanStair, "Width"));
        assert!(is_advanced(ClassName::FloorPlan, "TrimSheet"));
        assert!(!is_advanced(ClassName::FloorPlan, "WallHeight"));
    }

    /// A door or window shows its settings by plain names, its rare ones
    /// folded; the filter finds them by either name.
    #[test]
    fn an_opening_shows_plain_names_and_the_filter_finds_either_name() {
        let mut world = World::new();
        let opening = world.create(ClassName::PlanOpening).unwrap();
        let has = |shown: &[String], text: &str| shown.iter().any(|t| t == text);

        let shown = shown_with_filter(&world, opening, "");
        for plain in ["Above floor", "Door leaves", "Panes across"] {
            assert!(has(&shown, plain), "{plain} shows: {shown:?}");
        }
        for code in ["Sill", "Leaves", "PanesAcross"] {
            assert!(
                !has(&shown, code),
                "{code} goes by its plain name: {shown:?}"
            );
        }
        // One leaf is a single door, not "1".
        assert!(has(&shown, "Single door"), "{shown:?}");
        // The model file waits under Advanced.
        assert!(!has(&shown, "Model file"), "{shown:?}");

        // Typing the code name a script uses still finds it, and so does
        // the plain one.
        assert!(has(
            &shown_with_filter(&world, opening, "sill"),
            "Above floor"
        ));
        assert!(has(
            &shown_with_filter(&world, opening, "above floor"),
            "Above floor"
        ));
    }

    /// A stair says how many steps its settings make, how tall and how deep.
    #[test]
    fn a_stair_shows_its_steps() {
        let mut world = World::new();
        let plan = world.create(ClassName::FloorPlan).unwrap();
        let workspace = world.workspace();
        world.set_parent(plan, Some(workspace)).unwrap();
        let stair = world.create(ClassName::PlanStair).unwrap();
        world.set_parent(stair, Some(plan)).unwrap();
        let has = |shown: &[String], text: &str| shown.iter().any(|t| t == text);

        let shown = shown_with_filter(&world, stair, "");
        for text in [
            "Steps",
            "Step height",
            "Tread depth",
            "15",
            "Climb",
            "Turns",
        ] {
            assert!(has(&shown, text), "{text} shows: {shown:?}");
        }
        assert!(
            !has(&shown, "Max step height"),
            "it's under Advanced: {shown:?}"
        );
        let tread = shown_with_filter(&world, stair, "tread");
        assert!(
            has(&tread, "Tread depth") && !has(&tread, "Climb"),
            "{tread:?}"
        );

        // With AXCENITY_SNAPSHOTS: a stair's and a door's panels.
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            let opening = world.create(ClassName::PlanOpening).unwrap();
            world.set_parent(opening, Some(plan)).unwrap();
            for (id, file) in [
                (stair, "properties-plan-stair.png"),
                (opening, "properties-plan-opening.png"),
                (plan, "properties-floor-plan.png"),
            ] {
                crate::snapshot::snapshot(
                    &std::path::PathBuf::from(&folder).join(file),
                    egui::vec2(300.0, 700.0),
                    vec![Vec::new(); 3],
                    |ui| {
                        ui.data_mut(|d| {
                            d.insert_temp(egui::Id::new("properties filter"), String::new())
                        });
                        egui::CentralPanel::default().show(ui, |ui| {
                            let _ =
                                show(ui, &world, &Assets::default(), Some(id), false, &[], |_| {});
                        });
                    },
                );
            }
        }
    }

    /// With metres chosen, a part's Size and Position show in metres, a
    /// stair's Rise too, and its Orientation stays in degrees; a bare number
    /// typed into a length box is metres.
    #[test]
    fn lengths_show_in_the_chosen_unit() {
        use axcenity_core::units::LengthUnit;
        use axcenity_editor_kit::lengths::showing;
        let mut world = World::new();
        let part = world.create(ClassName::Part).unwrap();
        world
            .set_property(part, "Size", Value::Vector3(Vector3::new(5.0, 1.0, 2.0)))
            .unwrap();
        let has = |shown: &[String], text: &str| shown.iter().any(|t| t == text);

        let shown = showing(LengthUnit::Metres, || shown_with_filter(&world, part, ""));
        // A box draws its axis ("X ") and its number apart.
        assert!(has(&shown, "1.75 m"), "{shown:?}");
        assert!(has(&shown, "0.35 m"), "{shown:?}");
        // Position's and PivotOffset's axes are "0 m"; Orientation's
        // stay "0" degrees.
        assert_eq!(shown.iter().filter(|t| *t == "0 m").count(), 6, "{shown:?}");
        assert!(has(&shown, "0"), "{shown:?}");
        let shown = showing(LengthUnit::FeetAndInches, || {
            shown_with_filter(&world, part, "size")
        });
        assert!(shown.iter().any(|t| t.starts_with("5' 8")), "{shown:?}");
        // With Units chosen, as before.
        let shown = showing(LengthUnit::Units, || {
            shown_with_filter(&world, part, "size")
        });
        assert!(has(&shown, "5.0") && !has(&shown, "1.75 m"), "{shown:?}");

        assert!(lengths::is_length(ClassName::Part, "Size"));
        assert_eq!(
            axcenity_editor_kit::number_math::parse_length("2", LengthUnit::Metres),
            Some(axcenity_editor_kit::number_math::Change::Set(
                2.0 * axcenity_core::units::UNITS_PER_METRE
            ))
        );

        // With AXCENITY_SNAPSHOTS: the part's panel in metres.
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            showing(LengthUnit::Metres, || {
                crate::snapshot::snapshot(
                    &std::path::PathBuf::from(folder).join("properties-lengths-metres.png"),
                    egui::vec2(300.0, 900.0),
                    vec![Vec::new(); 3],
                    |ui| {
                        ui.data_mut(|d| {
                            d.insert_temp(egui::Id::new("properties filter"), String::new())
                        });
                        egui::CentralPanel::default().show(ui, |ui| {
                            let _ = show(
                                ui,
                                &world,
                                &Assets::default(),
                                Some(part),
                                false,
                                &[],
                                |_| {},
                            );
                        });
                    },
                );
            });
        }
    }
}

/// A part's Material row lists the built-in materials and the project's
/// material files together (ease-of-use M5): picking a file there asks for
/// it, a part drawn with one shows the file, and its MaterialVariant row
/// is gone. With `AXCENITY_SNAPSHOTS`, `properties-material-row.png`.
#[test]
fn the_material_row_offers_built_ins_and_the_projects_files_together() {
    const FILE: &str = "assets/materials/Red Brick.material.json";
    let mut world = World::new();
    let part = world.create(ClassName::Part).unwrap();
    let ctx = crate::theme::test_context();
    offer_material_files(&ctx, vec![FILE.to_owned()]);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("properties filter"), String::new()));
    // One frame: the texts drawn, where, and the edit made.
    let frame = |world: &World, events: Vec<egui::Event>| {
        fn walk(shape: &egui::Shape, found: &mut Vec<(String, egui::Pos2)>) {
            match shape {
                egui::Shape::Text(text) => {
                    let rect = text.galley.rect.translate(text.pos.to_vec2());
                    found.push((text.galley.text().to_owned(), rect.center()));
                }
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, found)),
                _ => {}
            }
        }
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 2000.0),
            )),
            events,
            ..Default::default()
        };
        let mut edit = None;
        let output = crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                edit = show(
                    ui,
                    world,
                    &Assets::default(),
                    Some(part),
                    false,
                    &[],
                    |_| {},
                );
            });
        });
        let mut found = Vec::new();
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut found);
        }
        (found, edit)
    };
    let click = |at: egui::Pos2| {
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ]
    };
    let at = |found: &[(String, egui::Pos2)], text: &str| {
        found
            .iter()
            .find(|(t, _)| t.ends_with(text))
            .map(|(_, at)| *at)
            .unwrap_or_else(|| panic!("`{text}` isn't drawn: {found:?}"))
    };
    let _ = frame(&world, Vec::new());
    let (found, _) = frame(&world, Vec::new());
    assert!(
        !found.iter().any(|(t, _)| t == "Material file"),
        "{found:?}"
    );
    // Open the list, then pick the project's file.
    let _ = frame(&world, click(at(&found, "Plastic")));
    let (found, _) = frame(&world, Vec::new());
    assert!(found.iter().any(|(t, _)| t == "Built in"), "{found:?}");
    assert!(found.iter().any(|(t, _)| t == "Wood"), "{found:?}");
    let (_, edit) = frame(&world, click(at(&found, "Red Brick")));
    assert_eq!(edit, Some(Edit::UseMaterialFile(FILE.to_owned())));

    // Drawn with the file: the row names it, and Edit opens it.
    world
        .set_property(part, "MaterialVariant", Value::String(FILE.to_owned()))
        .unwrap();
    let _ = frame(&world, Vec::new());
    let (found, _) = frame(&world, Vec::new());
    assert!(
        found.iter().any(|(t, _)| t.ends_with("Red Brick")),
        "{found:?}"
    );
    assert!(
        !found.iter().any(|(t, _)| t == "Material file"),
        "{found:?}"
    );
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        crate::snapshot::snapshot(
            &std::path::PathBuf::from(folder).join("properties-material-row.png"),
            egui::vec2(300.0, 420.0),
            vec![Vec::new(); 3],
            |ui| {
                offer_material_files(ui.ctx(), vec![FILE.to_owned()]);
                ui.data_mut(|d| d.insert_temp(egui::Id::new("properties filter"), String::new()));
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = show(
                        ui,
                        &world,
                        &Assets::default(),
                        Some(part),
                        false,
                        &[],
                        |_| {},
                    );
                });
            },
        );
    }
}

mod sky_control_tests {
    use super::*;

    /// Lighting's SkyImage row with a long file name, in a Properties form
    /// `width` wide: the hint and the Follow time of day button go under the
    /// file, as wide as the column, so the row stays a few lines tall.
    /// Returns the control's rect and the panel's.
    fn draw_sky_row(width: f32, snapshot: &str) -> (egui::Rect, egui::Rect) {
        let path = "assets/sky/kloofendal_overcast_puresky_2k.hdr";
        let size = egui::vec2(width, 300.0);
        let mut drawn = None;
        let mut draw = |ui: &mut egui::Ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let room = ui.max_rect();
                crate::responsive::form(ui, "sky row", |ui| {
                    ui.label("SkyImage");
                    let control = ui.scope(|ui| sky_control(ui, path, &Assets::default()));
                    assert_eq!(control.inner, None);
                    drawn = Some((control.response.rect, room));
                    ui.end_row();
                });
            });
        };
        let ctx = theme::test_context();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let _ = crate::theme::run(&ctx, input, |ui| draw(ui));
        }
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            crate::snapshot::snapshot(
                &std::path::PathBuf::from(folder).join(snapshot),
                size,
                vec![Vec::new(); 3],
                &mut draw,
            );
        }
        drawn.unwrap()
    }

    #[test]
    fn the_sky_hint_goes_under_the_file_instead_of_wrapping_letter_by_letter() {
        // A grid (wide panel) and a stacked form (narrow panel).
        for (width, snapshot) in [
            (440.0, "properties-sky-image-wide.png"),
            (260.0, "properties-sky-image-narrow.png"),
        ] {
            let (control, room) = draw_sky_row(width, snapshot);
            // The file row, two lines of hint and the button: about 70
            // points. Squeezed beside the file it was hundreds.
            assert!(
                control.height() < 110.0,
                "{width} wide: the row is {} tall",
                control.height()
            );
            assert!(
                control.right() <= room.right() + 0.5,
                "{width} wide: drawn to {} in {room:?}",
                control.right()
            );
        }
    }
}

/// A part's Transparency is 0 (solid) to 1 (invisible): typing 5 or -1
/// gives 1 or 0, not a value the renderer can't show (QA-015).
#[test]
fn transparency_is_limited_to_0_to_1() {
    for name in ["Transparency", "Metalness", "Roughness"] {
        let (_, range) = values::number_limits(name).unwrap();
        assert_eq!(range, 0.0..=1.0, "{name}");
    }
    assert!(values::number_limits("Size").is_none());
}

#[test]
fn a_sequence_shows_its_settings_in_its_own_section() {
    let mut world = World::new();
    let sequence = world.create(ClassName::Sequence).unwrap();
    let sections = sections(world.get(sequence).unwrap());
    let own = sections
        .iter()
        .find(|section| section.title == "Sequence")
        .unwrap();
    let names: Vec<&str> = own.properties.iter().map(|(name, _)| *name).collect();
    // AutoPlay is the Animation group's too, which a Sequence doesn't show.
    assert_eq!(
        names,
        ["SequenceId", "AutoPlay", "Skippable", "LockPlayerInput"]
    );
}

mod number_rule_tests {
    use axcenity_editor_kit::numeric;

    use super::decal_section_tests::shown_with_filter;
    use super::*;

    /// Lighting's sliders follow the editor's one number rule (`numeric`,
    /// ease-of-use M9): each is a track and a value, and a drag of 110
    /// points crosses ShadowSoftness's whole 0 to 1. With
    /// `AXCENITY_SNAPSHOTS` set it's saved as `properties-lighting-sliders.png`.
    #[test]
    fn lighting_sliders_take_their_whole_range_in_110_points() {
        let world = World::new();
        let lighting = world.lighting();
        let size = egui::vec2(300.0, 1400.0);
        let mut edits = Vec::new();
        let ctx = theme::test_context();
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let _ = crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    if let Some(edit) = show(
                        ui,
                        &world,
                        &Assets::default(),
                        Some(lighting),
                        false,
                        &[],
                        |_| {},
                    ) {
                        edits.push(edit);
                    }
                });
            });
        };
        for _ in 0..3 {
            frame(Vec::new());
        }
        let softness =
            numeric::slider_track(&ctx, "ShadowSoftness").expect("ShadowSoftness is a slider");
        let start = softness.left_center() + egui::vec2(1.0, 0.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: start,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(start), button(true)]);
        for step in [10.0, 40.0, 120.0] {
            frame(vec![egui::Event::PointerMoved(
                start + egui::vec2(step, 0.0),
            )]);
        }
        frame(vec![button(false)]);
        let last = edits.iter().rev().find_map(|edit| match edit {
            Edit::Property("ShadowSoftness", Value::Number(number)) => Some(*number),
            _ => None,
        });
        // 0.5 to start, and it stops at 1 while the pointer goes on.
        assert_eq!(last, Some(1.0), "{edits:?}");
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            crate::snapshot::snapshot(
                &std::path::PathBuf::from(folder).join("properties-lighting-sliders.png"),
                size,
                vec![Vec::new(); 3],
                |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        let _ = show(
                            ui,
                            &world,
                            &Assets::default(),
                            Some(lighting),
                            false,
                            &[],
                            |_| {},
                        );
                    });
                },
            );
        }
    }

    /// Lighting's Exposure, the inspector overhaul's reference section: a
    /// preset in its header, Auto Exposure as a switch, Compensation, the
    /// EV Range as one row and the fine-tuning folded under Advanced (4);
    /// with Auto Exposure off only Fixed Exposure shows. Dragging the range
    /// row's low end changes MinExposure alone, as one edit of both ends.
    /// With `AXCENITY_SNAPSHOTS`: `properties-exposure.png` and
    /// `properties-exposure-fixed.png`.
    #[test]
    fn exposure_shows_its_preset_main_rows_and_folds_the_rest() {
        let mut world = World::new();
        let lighting = world.lighting();
        let (values, _) = match super::presets::pick(super::presets::EXPOSURE, "Natural") {
            Some(Edit::Properties { values, whole, .. }) => (values, whole),
            other => panic!("{other:?}"),
        };
        for (name, value) in values {
            world.set_property(lighting, name, value).unwrap();
        }
        let has = |shown: &[String], text: &str| shown.iter().any(|t| t == text);
        let shown = shown_with_filter(&world, lighting, "");
        for row in [
            "Auto Exposure",
            "Compensation",
            "EV Range",
            // Natural is how a new project starts, so nothing reads as
            // changed (2 did while ↺ went to the class's defaults).
            "Advanced (4)",
            "Natural",
            "Tone Mapping",
            "Bloom",
        ] {
            assert!(has(&shown, row), "{row}: {shown:?}");
        }
        for folded in [
            "Adaptation Speed",
            "Dark Keep",
            "Fixed Exposure",
            "Max Exposure",
        ] {
            assert!(!has(&shown, folded), "{folded}: {shown:?}");
        }
        // The filter still finds what's folded or hidden.
        assert!(has(
            &shown_with_filter(&world, lighting, "dark keep"),
            "Dark Keep"
        ));

        let size = egui::vec2(300.0, 1400.0);
        let mut edits = Vec::new();
        let ctx = theme::test_context();
        let mut frame = |events: Vec<egui::Event>, world: &World| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let _ = crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    if let Some(edit) = show(
                        ui,
                        world,
                        &Assets::default(),
                        Some(lighting),
                        false,
                        &[],
                        |_| {},
                    ) {
                        edits.push(edit);
                    }
                });
            });
        };
        for _ in 0..3 {
            frame(Vec::new(), &world);
        }
        let range = axcenity_editor_kit::numeric::slider_track(&ctx, "MinExposure")
            .expect("EV Range is a range row");
        // -2 of -8 to 8: three eighths of the way along.
        let start = egui::pos2(egui::lerp(range.x_range(), 0.375), range.center().y);
        let button = |pressed| egui::Event::PointerButton {
            pos: start,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(start), button(true)], &world);
        for step in [-5.0, -15.0, -13.75] {
            frame(
                vec![egui::Event::PointerMoved(start + egui::vec2(step, 0.0))],
                &world,
            );
        }
        frame(vec![button(false)], &world);
        let last = edits.iter().rev().find_map(|edit| match edit {
            Edit::Properties { values, .. } => Some(values.clone()),
            _ => None,
        });
        // 13.75 points of 110 for 16 stops: two stops lower.
        let values = last.expect("the range row sent an edit");
        let low = values.iter().find(|(name, _)| *name == "MinExposure");
        let high = values.iter().find(|(name, _)| *name == "MaxExposure");
        match (low, high) {
            (Some((_, Value::Number(low))), Some((_, Value::Number(high)))) => {
                assert!((low + 4.0).abs() < 0.01, "{low}");
                assert_eq!(*high, 6.0);
            }
            other => panic!("{other:?}"),
        }

        let snap = |world: &World, file: &str| {
            if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
                crate::snapshot::snapshot(
                    &std::path::PathBuf::from(folder).join(file),
                    egui::vec2(300.0, 1400.0),
                    vec![Vec::new(); 3],
                    |ui| {
                        egui::CentralPanel::default().show(ui, |ui| {
                            let _ = show(
                                ui,
                                world,
                                &Assets::default(),
                                Some(lighting),
                                false,
                                &[],
                                |_| {},
                            );
                        });
                    },
                );
            }
        };
        snap(&world, "properties-exposure.png");

        // Off: only the fixed exposure.
        world
            .set_property(lighting, "AutoExposure", Value::Bool(false))
            .unwrap();
        let shown = shown_with_filter(&world, lighting, "");
        assert!(has(&shown, "Fixed Exposure"), "{shown:?}");
        assert!(has(&shown, "Fixed"), "the preset says Fixed: {shown:?}");
        for hidden in ["Compensation", "EV Range"] {
            assert!(!has(&shown, hidden), "{hidden}: {shown:?}");
        }
        // In stops, as Compensation is: a multiplier of 1 is 0 EV.
        assert!(has(&shown, "0"), "{shown:?}");
        assert!(has(&shown, "EV"), "{shown:?}");
        snap(&world, "properties-exposure-fixed.png");
    }

    /// Paul's polish (2026-12-24): every number in Lighting is a scrub box
    /// with its unit inside, the fog's start and end are one Distance
    /// range spread by orders of size, settings that do nothing are hidden
    /// (the sun's lux in artistic units, the shadows' distance and
    /// softness with shadows off), and the header names Lighting once.
    #[test]
    fn lighting_numbers_are_scrub_boxes_and_the_fog_is_one_range() {
        let mut world = World::new();
        let lighting = world.lighting();
        let has = |shown: &[String], text: &str| shown.iter().any(|t| t == text);
        let shown = shown_with_filter(&world, lighting, "");
        assert!(has(&shown, "Distance"), "{shown:?}");
        assert!(
            has(&shown, "units"),
            "fog and shadow distances say their unit: {shown:?}"
        );
        for gone in ["End", "Fog End", "Sun Illuminance", "lux"] {
            assert!(!has(&shown, gone), "{gone}: {shown:?}");
        }
        assert_eq!(
            shown.iter().filter(|text| *text == "Lighting").count(),
            1,
            "the header names it once, and a service has no Name box: {shown:?}"
        );
        world
            .set_property(
                lighting,
                "LightUnits",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "LightUnits".to_owned(),
                    item: "Physical".to_owned(),
                }),
            )
            .unwrap();
        world
            .set_property(lighting, "ShadowsEnabled", Value::Bool(false))
            .unwrap();
        let shown = shown_with_filter(&world, lighting, "");
        assert!(
            has(&shown, "Sun Illuminance") && has(&shown, "lux"),
            "{shown:?}"
        );
        assert!(!has(&shown, "Softness"), "{shown:?}");

        // The far end, dragged a tenth of the box to the left: by orders of
        // size, from 100,000 to about 40,000 units; the start stays.
        let ctx = theme::test_context();
        let mut edits = Vec::new();
        let mut frame = |events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 1400.0),
                )),
                events,
                ..Default::default()
            };
            let _ = crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    if let Some(edit) = show(
                        ui,
                        &world,
                        &Assets::default(),
                        Some(lighting),
                        false,
                        &[],
                        |_| {},
                    ) {
                        edits.push(edit);
                    }
                });
            });
        };
        for _ in 0..3 {
            frame(Vec::new());
        }
        let range = axcenity_editor_kit::numeric::slider_track(&ctx, "FogStart")
            .expect("the fog's distance is a range row");
        let start = egui::pos2(range.right() - 2.0, range.center().y);
        let button = |pressed| egui::Event::PointerButton {
            pos: start,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![egui::Event::PointerMoved(start), button(true)]);
        for step in [-5.0, -11.0] {
            frame(vec![egui::Event::PointerMoved(
                start + egui::vec2(step, 0.0),
            )]);
        }
        frame(vec![button(false)]);
        let values = edits
            .iter()
            .rev()
            .find_map(|edit| match edit {
                Edit::Properties { values, .. } => Some(values.clone()),
                _ => None,
            })
            .expect("the range row sent an edit");
        match values[..] {
            [
                ("FogStart", Value::Number(near)),
                ("FogEnd", Value::Number(far)),
            ] => {
                assert_eq!(near, 0.0);
                assert!((30_000.0..50_000.0).contains(&far), "{far}");
            }
            ref other => panic!("{other:?}"),
        }
    }

    /// Batch (a) of the inspector overhaul: the sky and weather objects
    /// show a preset and a few main rows per section, fold the fine-tuning
    /// under Advanced (N) and hide what does nothing.
    #[test]
    fn sky_and_weather_objects_show_their_main_rows_and_fold_the_rest() {
        // A section's title follows its icon.
        let has = |shown: &[String], text: &str| {
            shown
                .iter()
                .any(|t| t == text || t.ends_with(&format!("  {text}")))
        };
        let mut world = World::new();
        let lighting = world.lighting();
        let make = |world: &mut World, class| {
            let id = world.create(class).unwrap();
            world.set_parent(id, Some(lighting)).unwrap();
            id
        };

        let air = make(&mut world, ClassName::Atmosphere);
        let shown = shown_with_filter(&world, air, "");
        for row in [
            "Clear",
            "Density",
            "Haze",
            "Glare",
            "Aerial Perspective",
            "Advanced (4)",
            "Height Fog",
            "Height",
            "Advanced (2)",
        ] {
            assert!(has(&shown, row), "Atmosphere {row}: {shown:?}");
        }
        for folded in ["Sky Tint", "Night Glow", "Falloff", "Appearance"] {
            assert!(!has(&shown, folded), "Atmosphere {folded}: {shown:?}");
        }

        let clouds = make(&mut world, ClassName::Clouds);
        assert!(has(&shown_with_filter(&world, clouds, ""), "Partly Cloudy"));

        let weather = make(&mut world, ClassName::Weather);
        let shown = shown_with_filter(&world, weather, "");
        for row in [
            "Custom",
            "Precipitation",
            "Intensity",
            "Wetness",
            "Advanced (3)",
            "Snow",
            "Cover",
            "Depth",
            "Footprints",
            "Advanced (5)",
        ] {
            assert!(has(&shown, row), "Weather {row}: {shown:?}");
        }
        for (name, value) in super::presets::weather_values("Wet After Rain").unwrap() {
            world.set_property(weather, name, value).unwrap();
        }
        let shown = shown_with_filter(&world, weather, "");
        assert!(has(&shown, "Wet After Rain"), "{shown:?}");
        assert!(!has(&shown, "Intensity"), "nothing falls: {shown:?}");

        let grade = make(&mut world, ClassName::ColorCorrectionEffect);
        let shown = shown_with_filter(&world, grade, "");
        for row in ["Neutral", "Brightness", "Tint", "Look File", "Advanced (7)"] {
            assert!(has(&shown, row), "Color Correction {row}: {shown:?}");
        }
        assert!(!has(&shown, "Shadow Tint"), "{shown:?}");

        let lens = make(&mut world, ClassName::DepthOfFieldEffect);
        assert!(has(&shown_with_filter(&world, lens, ""), "Focus Distance"));
        world
            .set_property(lens, "AutoFocus", Value::Bool(true))
            .unwrap();
        let shown = shown_with_filter(&world, lens, "");
        assert!(!has(&shown, "Focus Distance"), "{shown:?}");
        assert!(
            has(&shown, "Near Blur") && has(&shown, "Advanced (2)"),
            "{shown:?}"
        );

        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            for (id, file) in [
                (air, "properties-atmosphere.png"),
                (weather, "properties-weather.png"),
                (grade, "properties-color-correction.png"),
                (lens, "properties-depth-of-field.png"),
            ] {
                crate::snapshot::snapshot(
                    &std::path::PathBuf::from(&folder).join(file),
                    egui::vec2(300.0, 900.0),
                    vec![Vec::new(); 3],
                    |ui| {
                        egui::CentralPanel::default().show(ui, |ui| {
                            let _ =
                                show(ui, &world, &Assets::default(), Some(id), false, &[], |_| {});
                        });
                    },
                );
            }
        }
    }
}

mod climate_section_tests {
    use super::decal_section_tests::shown_with_filter;
    use super::*;

    /// A Climate, a Season, a ClimateSeason and a Weathering show every
    /// property in a section of its own kind, none in Other (Paul
    /// 2026-12-24: the Climate was one alphabetical wall of 38 rows).
    #[test]
    fn climate_and_season_rows_are_in_sections_not_other() {
        let mut world = World::new();
        for class in [
            ClassName::Climate,
            ClassName::Season,
            ClassName::ClimateSeason,
            ClassName::Weathering,
        ] {
            let id = world.create(class).unwrap();
            world.set_parent(id, Some(world.workspace())).unwrap();
            let instance = world.get(id).unwrap();
            let shown = sections(instance);
            let titles: Vec<&str> = shown.iter().map(|section| section.title).collect();
            assert!(!titles.contains(&groups::OTHER), "{class:?}: {titles:?}");
            for (name, _) in class.default_properties() {
                assert!(
                    shown
                        .iter()
                        .any(|section| section.properties.iter().any(|(n, _)| *n == name)),
                    "{class:?}'s {name} has no section: {titles:?}"
                );
            }
        }
        let climate = world.create(ClassName::Climate).unwrap();
        world.set_parent(climate, Some(world.workspace())).unwrap();
        let titles: Vec<&str> = sections(world.get(climate).unwrap())
            .iter()
            .map(|section| section.title)
            .collect();
        for title in [
            "Climate",
            "Drives",
            "Temperature",
            "Snow and Melt",
            "Leaves",
            "Now",
        ] {
            assert!(titles.contains(&title), "{title}: {titles:?}");
        }
        let text = shown_with_filter(&world, climate, "");
        assert!(text.iter().any(|t| t == "°C"), "{text:?}");
        assert!(text.iter().any(|t| t == "Snow Below"), "{text:?}");

        // A Season's leaves are set by hand only off the calendar.
        let season = world.create(ClassName::Season).unwrap();
        world.set_parent(season, Some(world.workspace())).unwrap();
        let text = shown_with_filter(&world, season, "");
        assert!(!text.iter().any(|t| t == "Dryness"), "{text:?}");
        world
            .set_property(season, "FollowsCalendar", Value::Bool(false))
            .unwrap();
        let text = shown_with_filter(&world, season, "");
        assert!(text.iter().any(|t| t == "Dryness"), "{text:?}");

        // A ClimateSeason's low and high are one Temperature row.
        let spring = world.create(ClassName::ClimateSeason).unwrap();
        world.set_parent(spring, Some(world.workspace())).unwrap();
        let text = shown_with_filter(&world, spring, "");
        assert!(text.iter().any(|t| t == "Temperature"), "{text:?}");
        assert!(!text.iter().any(|t| t == "Max Temperature"), "{text:?}");
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            for (id, file) in [
                (climate, "properties-climate.png"),
                (season, "properties-season.png"),
                (spring, "properties-climate-season.png"),
            ] {
                crate::snapshot::snapshot(
                    &std::path::PathBuf::from(&folder).join(file),
                    egui::vec2(300.0, 1100.0),
                    vec![Vec::new(); 3],
                    &mut |ui: &mut egui::Ui| {
                        egui::CentralPanel::default().show(ui, |ui| {
                            let _ =
                                show(ui, &world, &Assets::default(), Some(id), false, &[], |_| {});
                        });
                    },
                );
            }
        }
    }
}

mod layout_fix_tests {
    use super::*;

    /// Text drawn for `id` in a 300-point column, with where each was drawn.
    fn texts(world: &World, id: InstanceId) -> Vec<(String, egui::Rect)> {
        fn walk(shape: &egui::Shape, found: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Text(text) => {
                    found.push((text.galley.text().to_owned(), text.visual_bounding_rect()))
                }
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, found)),
                _ => {}
            }
        }
        let ctx = theme::test_context();
        let mut found = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 2000.0),
                )),
                ..Default::default()
            };
            let output = crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = show(ui, world, &Assets::default(), Some(id), false, &[], |_| {});
                });
            });
            found.clear();
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut found);
            }
        }
        found
    }

    /// A gear's two joint lists don't share one widget ID (egui painted a
    /// red clash warning over them, Paul 2026-12-24), and a light's X, Y
    /// and Z boxes sit on one line instead of Z wrapping over the next row.
    #[test]
    fn a_gear_and_a_spot_light_draw_without_clashes_or_wrapped_axes() {
        let mut world = World::new();
        let gear = world.create(ClassName::GearConstraint).unwrap();
        world.set_parent(gear, Some(world.workspace())).unwrap();
        let shown = texts(&world, gear);
        assert!(
            !shown.iter().any(|(text, _)| text.contains("use of widget")),
            "{shown:?}"
        );

        let light = world.create(ClassName::SpotLight).unwrap();
        world.set_parent(light, Some(world.workspace())).unwrap();
        let shown = texts(&world, light);
        let axis = |letter: &str| -> Vec<egui::Rect> {
            shown
                .iter()
                .filter(|(text, _)| text.starts_with(letter))
                .map(|(_, rect)| *rect)
                .collect()
        };
        let (xs, zs) = (axis("X "), axis("Z "));
        assert!(
            zs.len() >= 3,
            "Position, Orientation and Direction: {shown:?}"
        );
        for z in &zs {
            assert!(
                xs.iter().any(|x| (x.center().y - z.center().y).abs() < 1.0),
                "Z at {z:?} has no X beside it: {xs:?}"
            );
            // Inside the panel's 8-point margin.
            assert!(z.right() <= 292.5, "{z:?}");
        }
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            crate::snapshot::snapshot(
                &std::path::PathBuf::from(folder).join("properties-spot-light.png"),
                egui::vec2(300.0, 900.0),
                vec![Vec::new(); 3],
                &mut |ui: &mut egui::Ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        let _ = show(
                            ui,
                            &world,
                            &Assets::default(),
                            Some(light),
                            false,
                            &[],
                            |_| {},
                        );
                    });
                },
            );
        }
    }
}

mod parts_and_lights_tests {
    use super::decal_section_tests::shown_with_filter;
    use super::*;

    /// Every property of every class is in one of its sections: one
    /// named only in other classes' groups (a gear's Enabled, a probe's
    /// BlendDistance, an Attachment's Position) used to be hidden.
    #[test]
    fn no_class_hides_a_property() {
        for class in ClassName::ALL {
            let mut world = World::new();
            let Ok(id) = world.create(class) else {
                continue;
            };
            let instance = world.get(id).unwrap();
            let shown = sections(instance);
            for (name, _) in instance.properties() {
                assert!(
                    shown
                        .iter()
                        .any(|section| section.properties.iter().any(|(n, _)| *n == name)),
                    "{class:?}'s {name} is in no section"
                );
            }
        }
    }

    /// A lamp shows Brightness with artistic light units and Lumens with
    /// physical ones, never both, and its shadow start only with shadows
    /// on; its Color is in its Light section.
    #[test]
    fn a_lamp_shows_the_strength_its_light_units_use() {
        let mut world = World::new();
        let light = world.create(ClassName::SpotLight).unwrap();
        world.set_parent(light, Some(world.workspace())).unwrap();
        let has = |shown: &[String], text: &str| shown.iter().any(|t| t == text);
        let shown = shown_with_filter(&world, light, "");
        assert!(
            has(&shown, "Brightness") && !has(&shown, "Lumens"),
            "{shown:?}"
        );
        assert!(!has(&shown, "Appearance"), "Color is in Light: {shown:?}");
        assert!(has(&shown, "°"), "the angle says its unit: {shown:?}");
        world
            .set_property(
                world.lighting(),
                "LightUnits",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "LightUnits".to_owned(),
                    item: "Physical".to_owned(),
                }),
            )
            .unwrap();
        world
            .set_property(light, "Shadows", Value::Bool(true))
            .unwrap();
        let shown = shown_with_filter(&world, light, "");
        assert!(has(&shown, "Lumens") && has(&shown, "lm"), "{shown:?}");
        assert!(!has(&shown, "Brightness"), "{shown:?}");
    }

    /// The SoundService is three sections, and the weather's volumes hide
    /// while weather sounds are off; a Sound's two fade distances are one
    /// row, shown only while it's placed.
    #[test]
    fn sound_settings_are_grouped_and_hide_what_does_nothing() {
        let mut world = World::new();
        let service = world.sound_service();
        let titles: Vec<&str> = sections(world.get(service).unwrap())
            .iter()
            .map(|section| section.title)
            .collect();
        assert_eq!(titles, ["Acoustics", "Footsteps", "Weather Sounds"]);
        let shown = shown_with_filter(&world, service, "");
        assert!(shown.iter().any(|t| t == "Thunder"), "{shown:?}");
        world
            .set_property(service, "WeatherSounds", Value::Bool(false))
            .unwrap();
        let shown = shown_with_filter(&world, service, "");
        assert!(!shown.iter().any(|t| t == "Thunder"), "{shown:?}");

        let sound = world.create(ClassName::Sound).unwrap();
        world.set_parent(sound, Some(world.workspace())).unwrap();
        world
            .set_property(sound, "Spatial", Value::Bool(true))
            .unwrap();
        let shown = shown_with_filter(&world, sound, "Fade");
        assert!(shown.iter().any(|t| t == "Fade Distance"), "{shown:?}");
        assert!(!shown.iter().any(|t| t.contains("Max")), "{shown:?}");
    }

    /// A light probe volume says it isn't baked yet and offers Bake
    /// Probes instead of a text box for its bake's file.
    #[test]
    fn a_probe_offers_bake_probes() {
        let mut world = World::new();
        let probe = world.create(ClassName::LightProbeVolume).unwrap();
        world.set_parent(probe, Some(world.workspace())).unwrap();
        let shown = shown_with_filter(&world, probe, "");
        for text in ["Not baked yet", "Blend Distance"] {
            assert!(shown.iter().any(|t| t == text), "{text}: {shown:?}");
        }
        assert!(
            shown.iter().any(|t| t.ends_with("Bake Probes")),
            "{shown:?}"
        );
    }
}

mod water_emitter_and_joint_tests {
    use super::decal_section_tests::shown_with_filter;
    use super::*;

    fn placed(world: &mut World, class: ClassName) -> InstanceId {
        let id = world.create(class).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        id
    }

    fn item(enum_name: &str, item: &str) -> Value {
        Value::EnumItem(axcenity_core::EnumItem {
            enum_name: enum_name.to_owned(),
            item: item.to_owned(),
        })
    }

    /// Water, emitters, joints, attachments, spawn points, Health and
    /// prompts have a section for every setting: nothing is left under
    /// Other.
    #[test]
    fn batch_c_classes_leave_nothing_under_other() {
        for class in [
            ClassName::Terrain,
            ClassName::WaterVolume,
            ClassName::ParticleEmitter,
            ClassName::WeldConstraint,
            ClassName::HingeConstraint,
            ClassName::BallSocketConstraint,
            ClassName::PrismaticConstraint,
            ClassName::CylindricalConstraint,
            ClassName::SpringConstraint,
            ClassName::RopeConstraint,
            ClassName::RodConstraint,
            ClassName::Attachment,
            ClassName::SpawnLocation,
            ClassName::Health,
            ClassName::ProximityPrompt,
        ] {
            let mut world = World::new();
            let id = world.create(class).unwrap();
            let titles: Vec<&str> = sections(world.get(id).unwrap())
                .iter()
                .map(|section| section.title)
                .collect();
            assert!(!titles.contains(&"Other"), "{class:?}: {titles:?}");
        }
    }

    /// A Terrain's water is Water, Waves, Swell and Floating; its flood
    /// level shows while it floods, the swell's length while it has a
    /// height, and what floats while the water holds things up.
    #[test]
    fn water_shows_what_its_switches_turn_on() {
        let mut world = World::new();
        let terrain = placed(&mut world, ClassName::Terrain);
        let titles: Vec<&str> = sections(world.get(terrain).unwrap())
            .iter()
            .map(|section| section.title)
            .collect();
        assert_eq!(titles, ["Terrain", "Water", "Waves", "Swell", "Floating"]);
        let has = |world: &World, text: &str| {
            shown_with_filter(world, terrain, "")
                .iter()
                .any(|t| t == text)
        };
        assert!(!has(&world, "Flood Level"));
        world
            .set_property(terrain, "Water", Value::Bool(true))
            .unwrap();
        assert!(has(&world, "Flood Level"));
        let hidden =
            |world: &World, name: &str| groups::hidden_by(world, world.get(terrain).unwrap(), name);
        assert!(hidden(&world, "SwellLength"));
        world
            .set_property(terrain, "SwellHeight", Value::Number(1.0))
            .unwrap();
        assert!(!hidden(&world, "SwellLength") && !hidden(&world, "FluidDrag"));
        world
            .set_property(terrain, "Buoyancy", Value::Bool(false))
            .unwrap();
        assert!(hidden(&world, "FluidDrag") && hidden(&world, "WavePhysics"));
    }

    /// A tree line shows Spacing first, under its own Tree line section,
    /// not far down under Other (the plant walk, 2026-12-29), and Density
    /// only once it fills its inside.
    #[test]
    fn a_tree_line_shows_its_spacing_first() {
        let mut world = World::new();
        let line = placed(&mut world, ClassName::SplineScatter);
        let shown = shown_with_filter(&world, line, "");
        let at = |text: &str| shown.iter().position(|t| t == text);
        // A section's title has its icon before it.
        let section = shown.iter().position(|t| t.ends_with("  Tree line"));
        let (Some(section), Some(spacing)) = (section, at("Spacing")) else {
            panic!("{shown:?}");
        };
        let other = shown.iter().any(|t| t.ends_with("  Other"));
        assert!(spacing > section && !other, "{shown:?}");
        for later in ["Models", "Size range", "Can collide"] {
            assert!(
                at(later).is_some_and(|row| row > spacing),
                "{later}: {shown:?}"
            );
        }
        assert!(at("Per 100 square units").is_none() && at("Trees moved").is_none());
        world
            .set_property(line, "FillInside", Value::Bool(true))
            .unwrap();
        let shown = shown_with_filter(&world, line, "");
        assert!(
            shown.iter().any(|t| t == "Per 100 square units"),
            "{shown:?}"
        );
    }

    /// An emitter's size, color and transparency at birth and death are
    /// one row each; its Rate gives way to its Count as a sub-emitter, and
    /// bouncing shows while it collides.
    #[test]
    fn an_emitter_pairs_its_start_and_end_and_hides_what_does_nothing() {
        let mut world = World::new();
        let emitter = placed(&mut world, ClassName::ParticleEmitter);
        let shown = shown_with_filter(&world, emitter, "");
        let has = |shown: &[String], text: &str| shown.iter().any(|t| t == text);
        assert!(has(&shown, "Size") && !has(&shown, "Size End"), "{shown:?}");
        assert!(
            !has(&shown, "Transparency End") && !has(&shown, "Bounce"),
            "{shown:?}"
        );
        let hidden =
            |world: &World, name: &str| groups::hidden_by(world, world.get(emitter).unwrap(), name);
        assert!(!hidden(&world, "Rate") && hidden(&world, "EmitCount"));
        world
            .set_property(emitter, "EmitOn", item("ParticleEmitterEmitOn", "Birth"))
            .unwrap();
        assert!(hidden(&world, "Rate") && !hidden(&world, "EmitCount"));
        world
            .set_property(emitter, "Collides", Value::Bool(true))
            .unwrap();
        assert!(has(&shown_with_filter(&world, emitter, ""), "Bounce"));
    }

    /// A hinge's angle limits are one range row while they're on, and its
    /// drive shows only what a servo uses; a cylindrical joint drives its
    /// slide and its turn in two sections.
    #[test]
    fn a_hinge_shows_its_limits_and_the_drive_it_has() {
        let mut world = World::new();
        let hinge = placed(&mut world, ClassName::HingeConstraint);
        let has = |world: &World, text: &str| {
            shown_with_filter(world, hinge, "")
                .iter()
                .any(|t| t == text)
        };
        assert!(!has(&world, "Angle") && has(&world, "Friction"));
        world
            .set_property(hinge, "LimitsEnabled", Value::Bool(true))
            .unwrap();
        world
            .set_property(hinge, "ActuatorType", item("ActuatorType", "Servo"))
            .unwrap();
        let shown = shown_with_filter(&world, hinge, "");
        for text in ["Angle", "Target Angle", "Turn Speed", "Max Torque"] {
            assert!(shown.iter().any(|t| t == text), "{text}: {shown:?}");
        }
        for text in ["Upper Angle", "Spin Speed", "Friction", "Stiffness"] {
            assert!(!shown.iter().any(|t| t == text), "{text}: {shown:?}");
        }
        let cylinder = world.create(ClassName::CylindricalConstraint).unwrap();
        let titles: Vec<&str> = sections(world.get(cylinder).unwrap())
            .iter()
            .map(|section| section.title)
            .collect();
        assert_eq!(
            titles,
            ["Joint", "Limits", "Slide Motor", "Turn Motor", "Display"]
        );
    }
}
mod vehicle_controller_and_ui_tests {
    use super::decal_section_tests::shown_with_filter;
    use super::*;

    fn placed(world: &mut World, class: ClassName) -> InstanceId {
        let id = world.create(class).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        id
    }

    /// Seats, controllers, UI elements, movers, wheels, Clickables and
    /// Mechanisms have a section for every setting: nothing is left under
    /// Other.
    #[test]
    fn batch_d_classes_leave_nothing_under_other() {
        for class in [
            ClassName::VehicleSeat,
            ClassName::Seat,
            ClassName::ThirdPersonController,
            ClassName::TextLabel,
            ClassName::TextButton,
            ClassName::Frame,
            ClassName::LinearVelocity,
            ClassName::AngularVelocity,
            ClassName::VectorForce,
            ClassName::Torque,
            ClassName::AlignPosition,
            ClassName::AlignOrientation,
            ClassName::ClickDetector,
            ClassName::VehicleWheel,
            ClassName::Mechanism,
        ] {
            let mut world = World::new();
            let id = world.create(class).unwrap();
            let titles: Vec<&str> = sections(world.get(id).unwrap())
                .iter()
                .map(|section| section.title)
                .collect();
            assert!(!titles.contains(&"Other"), "{class:?}: {titles:?}");
        }
    }

    /// A VehicleSeat's engine speeds are one row and what it's told while
    /// driven is folded; a controller is five sections, and turns to face
    /// its way at a speed only while it auto-rotates.
    #[test]
    fn a_car_and_a_controller_show_their_main_rows() {
        let mut world = World::new();
        let seat = placed(&mut world, ClassName::VehicleSeat);
        let shown = shown_with_filter(&world, seat, "");
        let has = |shown: &[String], text: &str| shown.iter().any(|t| t == text);
        assert!(
            has(&shown, "Engine Speed") && !has(&shown, "Redline Rpm"),
            "{shown:?}"
        );
        assert!(!has(&shown, "Throttle"), "{shown:?}");
        assert!(is_advanced(ClassName::VehicleSeat, "Throttle"));

        let controller = placed(&mut world, ClassName::ThirdPersonController);
        let titles: Vec<&str> = sections(world.get(controller).unwrap())
            .iter()
            .map(|section| section.title)
            .collect();
        assert_eq!(
            titles,
            [
                "Movement",
                "Jumping",
                "Crouch and Swim",
                "Climbing",
                "Camera"
            ]
        );
        let hidden = |world: &World, name: &str| {
            groups::hidden_by(world, world.get(controller).unwrap(), name)
        };
        assert!(!hidden(&world, "TurnSpeed") && hidden(&world, "CameraMaxZoomDistance"));
        world
            .set_property(controller, "AutoRotate", Value::Bool(false))
            .unwrap();
        assert!(hidden(&world, "TurnSpeed"));
        // A slide's friction shows once it slides from a run.
        assert!(hidden(&world, "SlideFriction") && !hidden(&world, "RunSlide"));
        world
            .set_property(controller, "RunSlide", Value::Bool(true))
            .unwrap();
        assert!(!hidden(&world, "SlideFriction"));
        // A landing roll shows once it lands hard.
        assert!(hidden(&world, "LandingRoll") && !hidden(&world, "HardLandingHeight"));
        world
            .set_property(controller, "HardLandingHeight", Value::Number(6.0))
            .unwrap();
        assert!(!hidden(&world, "LandingRoll"));
        // How fast a hang goes along shows once it hangs from ledges.
        assert!(hidden(&world, "ShimmySpeed"));
        assert!(hidden(&world, "PullUpSpeed"));
        world
            .set_property(controller, "LedgeGrab", Value::Bool(true))
            .unwrap();
        assert!(!hidden(&world, "ShimmySpeed"));
        assert!(!hidden(&world, "PullUpSpeed"));
    }

    /// A UI element's transparencies are scrub boxes in percent (no
    /// round-thumb slider), its colors under Look and its words under
    /// Text; a one-attachment mover shows its world target, a
    /// two-attachment one its Attachment B.
    #[test]
    fn ui_and_movers_show_what_they_use() {
        let mut world = World::new();
        let label = placed(&mut world, ClassName::TextLabel);
        let titles: Vec<&str> = sections(world.get(label).unwrap())
            .iter()
            .map(|section| section.title)
            .collect();
        assert_eq!(titles, ["Layout", "Look", "Text", "Interaction"]);
        let shown = shown_with_filter(&world, label, "");
        assert!(shown.iter().any(|t| t == "%"), "{shown:?}");

        let align = placed(&mut world, ClassName::AlignPosition);
        let has = |world: &World, text: &str| {
            shown_with_filter(world, align, "")
                .iter()
                .any(|t| t == text)
        };
        assert!(has(&world, "Attachment B") && !has(&world, "Target"));
        world
            .set_property(
                align,
                "Mode",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "PositionAlignmentMode".to_owned(),
                    item: "OneAttachment".to_owned(),
                }),
            )
            .unwrap();
        assert!(!has(&world, "Attachment B") && has(&world, "Target"));
    }
}

mod review_tests {
    use super::decal_section_tests::shown_with_filter;
    use super::*;
    use axcenity_editor_kit::numeric;

    fn placed(world: &mut World, class: ClassName) -> InstanceId {
        let id = world.create(class).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        id
    }

    /// No box pads a number with zeros (Paul's 2026-12-24 review: Gears
    /// 0.00, Max Jumps 1.00, Z Index 1.0 and "0" beside "0.00"), and a
    /// button's X and Y rows sit under Scale and Offset headers.
    #[test]
    fn numbers_read_without_padded_zeros() {
        let mut world = World::new();
        let part = placed(&mut world, ClassName::Part);
        let emitter = world.create(ClassName::ParticleEmitter).unwrap();
        world.set_parent(emitter, Some(part)).unwrap();
        let gui = world.create(ClassName::ScreenGui).unwrap();
        world.set_parent(gui, Some(world.workspace())).unwrap();
        let button = world.create(ClassName::TextButton).unwrap();
        world.set_parent(button, Some(gui)).unwrap();
        for id in [
            placed(&mut world, ClassName::VehicleSeat),
            placed(&mut world, ClassName::ThirdPersonController),
            placed(&mut world, ClassName::WaterVolume),
            placed(&mut world, ClassName::SpotLight),
            part,
            emitter,
            button,
            world.sound_service(),
        ] {
            let shown = shown_with_filter(&world, id, "");
            assert!(
                !shown
                    .iter()
                    .any(|t| t.ends_with(".00") || t.ends_with(".00°")),
                "{:?}: {shown:?}",
                world.get(id).unwrap().class()
            );
        }
        let shown = shown_with_filter(&world, button, "");
        for text in ["Scale", "Offset", "X "] {
            assert!(shown.iter().any(|t| t == text), "{text}: {shown:?}");
        }
    }

    /// Every 0 to 1 share reads in percent like Transparency; open-ended
    /// strengths have no fill to read as "nearly full"; whole counts step
    /// by one.
    #[test]
    fn shares_read_in_percent_and_open_values_have_no_fill() {
        for (class, name) in [
            (ClassName::ClimateSeason, "StormChance"),
            (ClassName::Climate, "SeasonProgress"),
        ] {
            if let Some(rule) = values::scrub_rule(class, name) {
                assert_eq!(values::shown_as(&rule).2, "%", "{class:?} {name}");
            }
        }
        for (class, name) in [
            (ClassName::SpotLight, "Brightness"),
            (ClassName::ParticleEmitter, "Brightness"),
            (ClassName::ParticleEmitter, "Rate"),
            (ClassName::Climate, "MeltRate"),
            (ClassName::Climate, "SnowfallRate"),
        ] {
            let rule = values::scrub_rule(class, name).unwrap();
            assert_eq!(rule.scale, numeric::Scale::Open, "{class:?} {name}");
        }
        for (class, name) in [
            (ClassName::VehicleSeat, "Gears"),
            (ClassName::ThirdPersonController, "MaxJumps"),
            (ClassName::WaterVolume, "Priority"),
        ] {
            let rule = values::scrub_rule(class, name).unwrap();
            assert_eq!(rule.scale, numeric::Scale::Whole, "{class:?} {name}");
        }
        assert_eq!(values::season_length(false).unit, "days");
        assert_eq!(values::season_length(true).unit, "min");
    }

    /// A climate's Now rows are plain text (worked out while playing, not
    /// set); a sound service's weather sounds are percent; a service
    /// that can't be renamed has no Data section.
    #[test]
    fn readouts_and_services_look_like_what_they_are() {
        let mut world = World::new();
        let climate = placed(&mut world, ClassName::Climate);
        assert!(groups::is_readout(ClassName::Climate, "Temperature"));
        assert!(!groups::is_readout(ClassName::Climate, "MeltRate"));
        let shown = shown_with_filter(&world, climate, "");
        assert!(shown.iter().any(|t| t == "No"), "{shown:?}");

        let service = world.sound_service();
        let shown = shown_with_filter(&world, service, "");
        assert!(!shown.iter().any(|t| t.ends_with(" Data")), "{shown:?}");
        assert!(shown.iter().filter(|t| *t == "%").count() >= 6, "{shown:?}");
        let part = placed(&mut world, ClassName::Part);
        let shown = shown_with_filter(&world, part, "");
        assert!(shown.iter().any(|t| t.ends_with(" Data")), "{shown:?}");
    }

    /// A water volume's own color is its Water Color plus a Tint, with no
    /// Appearance section of settings water doesn't use; a seat says
    /// Enabled like every other switch; a controller's gait is its Mode.
    #[test]
    fn water_seat_and_controller_use_plain_labels() {
        let mut world = World::new();
        let water = placed(&mut world, ClassName::WaterVolume);
        let titles: Vec<&str> = sections(world.get(water).unwrap())
            .iter()
            .map(|section| section.title)
            .collect();
        assert!(!titles.contains(&"Appearance"), "{titles:?}");
        let shown = shown_with_filter(&world, water, "");
        assert!(shown.iter().any(|t| t == "Tint"), "{shown:?}");
        assert!(!shown.iter().any(|t| t == "Metalness"), "{shown:?}");

        let seat = placed(&mut world, ClassName::VehicleSeat);
        let shown = shown_with_filter(&world, seat, "");
        assert!(
            shown.iter().any(|t| t == "Enabled") && !shown.iter().any(|t| t == "Disabled"),
            "{shown:?}"
        );

        let controller = placed(&mut world, ClassName::ThirdPersonController);
        let shown = shown_with_filter(&world, controller, "");
        assert!(shown.iter().any(|t| t == "Mode"), "{shown:?}");
    }
}

/// During Play, Properties opens with a line that says so and a Stop
/// button (Paul 2026-12-25: Lighting's Day and Night section looked empty
/// in Play, and nothing said why).
mod play_notice_tests {
    use super::*;

    #[test]
    fn playing_shows_the_play_line_and_its_stop_button_asks_to_stop() {
        fn find(shape: &egui::Shape, wanted: &str, at: &mut Option<egui::Pos2>) {
            match shape {
                egui::Shape::Text(text) if at.is_none() && text.galley.text().contains(wanted) => {
                    *at = Some(text.visual_bounding_rect().center());
                }
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| find(s, wanted, at)),
                _ => {}
            }
        }
        let world = World::new();
        let lighting = world.lighting();
        let ctx = crate::theme::test_context();
        let frame = |playing: bool, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(320.0, 1200.0),
                )),
                events,
                ..Default::default()
            };
            let output = crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let _ = show(
                        ui,
                        &world,
                        &Assets::default(),
                        Some(lighting),
                        playing,
                        &[],
                        |_| {},
                    );
                });
            });
            let (mut line, mut stop) = (None, None);
            for clipped in &output.shapes {
                find(&clipped.shape, "You're playing", &mut line);
                find(&clipped.shape, "Stop", &mut stop);
            }
            (line, stop)
        };
        // While editing there's no Play line.
        frame(false, Vec::new());
        assert_eq!(frame(false, Vec::new()).0, None);
        frame(true, Vec::new());
        let (line, stop) = frame(true, Vec::new());
        assert!(line.is_some(), "no Play line");
        let at = stop.expect("no Stop button");
        assert!(!take_stop(&ctx));
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(true, vec![egui::Event::PointerMoved(at)]);
        frame(true, vec![press(true)]);
        frame(true, vec![press(false)]);
        assert!(take_stop(&ctx), "Stop didn't ask to stop");
        // Asked once: taken, it's gone.
        assert!(!take_stop(&ctx));
    }
}

#[test]
fn win_or_lose_shows_only_what_counts_and_counts_are_whole_numbers() {
    let mut world = World::new();
    let screen = axcenity_editor_tools::tree::game_result(&mut world, "CounterGoal");
    let result = world.find_first_child(screen, "GameResult").unwrap();
    let instance = world.get(result).unwrap();
    // The Counter's goal wins: no enemies to count, no part to touch.
    for hidden in ["KnockOuts", "WinPart"] {
        assert!(groups::hidden_by(&world, instance, hidden), "{hidden}");
    }
    assert!(!groups::hidden_by(&world, instance, "ButtonText"));
    // Lives only count when running out of them loses.
    assert!(groups::hidden_by(&world, instance, "Lives"));
    world
        .set_property(
            result,
            "LoseWhen",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "GameLoseWhen".to_owned(),
                item: "LivesRunOut".to_owned(),
            }),
        )
        .unwrap();
    let instance = world.get(result).unwrap();
    assert!(!groups::hidden_by(&world, instance, "Lives"));
    // A Checkpoint's own Position counts only out of a pad.
    let pad = axcenity_editor_tools::tree::checkpoint_pad(&mut world, Default::default());
    let checkpoint = world.get(pad).unwrap().children()[0];
    let instance = world.get(checkpoint).unwrap();
    assert!(groups::hidden_by(&world, instance, "Position"));
    assert!(!groups::hidden_by(&world, instance, "ReachedColor"));
    // Knocking out enemies: how many, and no part.
    let mut world = World::new();
    let screen = axcenity_editor_tools::tree::game_result(&mut world, "KnockOutEnemies");
    let result = world.find_first_child(screen, "GameResult").unwrap();
    let instance = world.get(result).unwrap();
    assert!(!groups::hidden_by(&world, instance, "KnockOuts"));
    assert!(groups::hidden_by(&world, instance, "WinPart"));
    // A Counter's number only for a number goal.
    let counter = world.create(ClassName::Counter).unwrap();
    let instance = world.get(counter).unwrap();
    assert!(
        groups::hidden_by(&world, instance, "GoalNumber"),
        "every coin"
    );
    assert!(
        !groups::hidden_by(&world, instance, "Message"),
        "it shows one"
    );
    // What the game is doing now only shows during Play.
    for name in ["Winner", "Round", "IsShowing"] {
        assert!(groups::only_in_play(ClassName::GameResult, name), "{name}");
    }
    assert!(!groups::only_in_play(ClassName::GameResult, "WinWhen"));
    for (class, name) in [
        (ClassName::GameResult, "KnockOuts"),
        (ClassName::GameResult, "Lives"),
        (ClassName::Counter, "GoalNumber"),
        (ClassName::Pickup, "Amount"),
    ] {
        let rule = values::scrub_rule(class, name).expect(name);
        assert_eq!(rule.scale.text(3.0, [0.0, 50.0]), "3", "{name} is a count");
    }
}
