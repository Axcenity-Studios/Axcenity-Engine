//! Sun and spot light shadows: what the shadow quality allocates and draws,
//! and which spot lights get shadow layers.

use super::*;

#[test]
fn shadows_off_in_the_settings_draw_none_and_allocate_no_map() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = shadowed_wall();
    assert!(list.shadows.enabled, "the world asks for shadows");
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let shaded = middle_of(&mut renderer, &list);
    assert_eq!(renderer.scene.shadow_maps_alive(), 1);

    renderer.set_graphics(&with_shadows(ShadowQuality::Off));
    let off = middle_of(&mut renderer, &list);
    assert!(renderer.scene.shadow_map.is_none());
    assert_eq!(renderer.scene.shadow_maps_alive(), 0);

    list.items[1].casts_shadow = false;
    let lit = middle_of(&mut renderer, &list);
    assert!(lit[0] > shaded[0] + 40, "{shaded:?} vs {lit:?}");
    assert_eq!(off, lit, "no shadow is drawn");
}

#[test]
fn low_shadows_use_a_1024_map_with_two_cascades() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = shadowed_wall();
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let map = |renderer: &TextureRenderer| {
        let map = renderer.scene.shadow_map.as_ref().unwrap();
        (map.size, map.layers.len())
    };
    middle_of(&mut renderer, &list);
    let high = ShadowMapSize {
        size: 2048,
        cascades: 3,
    };
    assert_eq!(map(&renderer), (high, 3), "High is today's map");

    renderer.set_graphics(&with_shadows(ShadowQuality::Low));
    let shaded = middle_of(&mut renderer, &list);
    let low = ShadowMapSize {
        size: 1024,
        cascades: 2,
    };
    assert_eq!(map(&renderer), (low, 2));
    list.items[1].casts_shadow = false;
    let lit = middle_of(&mut renderer, &list);
    assert!(
        lit[0] > shaded[0] + 40,
        "Low still shadows: {shaded:?} vs {lit:?}"
    );
}

#[test]
fn a_shadow_distance_ceiling_below_the_worlds_cuts_shadows_there() {
    let world = Shadows {
        distance: 150.0,
        ..Shadows::default()
    };
    let ceiling = |distance| {
        GraphicsSettings {
            shadow_distance: Some(distance),
            ..msaa_default()
        }
        .effective(&Capabilities::default())
    };
    let drawn = |graphics| shadows_drawn(world, &graphics).map(|(shadows, _)| shadows.distance);
    assert_eq!(drawn(ceiling(5.0)), Some(5.0));
    assert_eq!(
        drawn(ceiling(500.0)),
        Some(150.0),
        "the ceiling never raises it"
    );
    assert_eq!(drawn(ceiling(0.0)), None);
    let world_off = Shadows {
        enabled: false,
        ..world
    };
    assert!(shadows_drawn(world_off, &ceiling(500.0)).is_none());

    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = shadowed_wall();
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let shaded = middle_of(&mut renderer, &list);
    renderer.set_graphics(&GraphicsSettings {
        shadow_distance: Some(5.0),
        ..msaa_default()
    });
    let cut = middle_of(&mut renderer, &list);
    list.items[1].casts_shadow = false;
    let lit = middle_of(&mut renderer, &list);
    assert!(lit[0] > shaded[0] + 40, "{shaded:?} vs {lit:?}");
    assert_eq!(cut, lit, "the wall is past the ceiling, so unshadowed");
}

#[test]
fn switching_shadow_quality_fifty_times_leaves_one_shadow_map() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = shadowed_wall();
    let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
    let qualities = [
        ShadowQuality::Low,
        ShadowQuality::Medium,
        ShadowQuality::High,
        ShadowQuality::Off,
        ShadowQuality::Ultra,
    ];
    for quality in qualities.iter().cycle().take(50) {
        renderer.set_graphics(&with_shadows(*quality));
        renderer.render(&list).unwrap();
        let expected = usize::from(*quality != ShadowQuality::Off);
        assert_eq!(renderer.scene.shadow_maps_alive(), expected, "{quality:?}");
        let size = renderer.scene.shadow_map.as_ref().map(|map| map.size);
        assert_eq!(size, quality.map());
    }
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    assert_eq!(renderer.scene.shadow_maps_alive(), 1);
}

/// A wall facing the camera, lit only by a spot light to the right that
/// shines on its middle, with a small block halfway between them.
fn spot_lit_wall() -> DrawList {
    let block = |size: Vec3, position: Vec3| DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        ..big_block()
    };
    let wall = block(Vec3::new(30.0, 30.0, 1.0), Vec3::new(0.0, 0.0, -10.0));
    let blocker = block(Vec3::splat(2.0), Vec3::new(3.0, 0.0, -5.5));
    let mut list = list_of(vec![wall, blocker]);
    list.sun.intensity = 0.0;
    let light = Vec3::new(6.0, 0.0, -1.5);
    let wall_middle = Vec3::new(0.0, 0.0, -9.5);
    list.lights
        .push(spot_light(light, wall_middle - light, 30.0, true));
    list
}

#[test]
fn a_part_in_a_shadow_casting_spot_lights_beam_shadows_the_wall_and_moves_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = spot_lit_wall();
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let middle = Vec3::new(0.0, 0.0, -9.5);
    // Where the shadow falls once the block is moved up 2 units: twice as
    // far from the light, so 4 units up the wall.
    let higher = Vec3::new(0.0, 4.0, -9.5);

    let shaded = pixel_at(&mut renderer, &list, middle);
    let higher_before = pixel_at(&mut renderer, &list, higher);
    list.items[1].casts_shadow = false;
    let lit = pixel_at(&mut renderer, &list, middle);
    assert!(
        lit[0] > shaded[0] + 40,
        "the block shadows the wall: {shaded:?} vs {lit:?}"
    );

    // Moved, the shadow moves with it.
    list.items[1].casts_shadow = true;
    list.items[1].transform.w_axis.y = 2.0;
    let middle_after = pixel_at(&mut renderer, &list, middle);
    let higher_after = pixel_at(&mut renderer, &list, higher);
    assert!(
        middle_after[0] > shaded[0] + 40,
        "the middle is lit again: {shaded:?} vs {middle_after:?}"
    );
    assert!(
        higher_before[0] > higher_after[0] + 40,
        "the shadow is higher up: {higher_before:?} vs {higher_after:?}"
    );

    // With `Shadows` false there's none, and no spot shadow map.
    list.items[1].transform.w_axis.y = 0.0;
    list.lights[0].cone.as_mut().unwrap().shadows = None;
    let unshadowed = pixel_at(&mut renderer, &list, middle);
    // A part that casts no shadow still throws a faint contact shadow on
    // the wall 3 units behind it (the screen's depth can't tell it doesn't
    // cast, and contact shadows reach 4 units since RP1), which a light
    // without shadows doesn't draw: a few levels, not the shadow's 40.
    assert!(
        unshadowed[0].abs_diff(lit[0]) <= 6,
        "{unshadowed:?} vs {lit:?}"
    );
    assert!(renderer.scene.spot_shadow_map.is_none());
    assert_eq!(renderer.scene.spot_shadow_maps_alive(), 0);
}

#[test]
fn only_the_nearest_shadow_casting_spots_get_shadow_layers() {
    let mut list = list_of(vec![]);
    let spot = |z: f32, shadows| spot_light(Vec3::new(0.0, 0.0, z), Vec3::NEG_Z, 5.0, shadows);
    // Farthest first, so the order they're listed in doesn't decide.
    list.lights = vec![
        spot(-15.0, true),
        spot(-10.0, true),
        spot(-5.0, true),
        spot(-3.0, false),
    ];
    let planned = plan_lights(&list, 1.0, (64, 64), ShadowQuality::Medium);
    let layers: Vec<(f32, f32)> = planned
        .lights
        .iter()
        .map(|light| (light.position_range[2], light.shadow[0]))
        .collect();
    // Every light still lights; only the two nearest that cast shadows do.
    assert_eq!(
        layers,
        [(-3.0, -1.0), (-5.0, 0.0), (-10.0, 1.0), (-15.0, -1.0)]
    );
    assert_eq!(planned.spot_shadows.len(), 2);
    assert!(planned.lights[1].shadow[1] > 0.0, "texel width per unit");

    let none = plan_lights(&list, 1.0, (64, 64), ShadowQuality::Off);
    assert!(none.spot_shadows.is_empty());
    assert!(none.lights.iter().all(|light| light.shadow[0] == -1.0));
}

#[test]
fn a_spot_light_past_the_settings_limit_lights_without_a_shadow() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = spot_lit_wall();
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let middle = Vec3::new(0.0, 0.0, -9.5);
    let shaded = pixel_at(&mut renderer, &list, middle);
    // Two shadow-casting spots nearer the camera, pointing away from the
    // wall, take Medium's two layers.
    for x in [-1.0, 1.0] {
        list.lights.push(spot_light(
            Vec3::new(x, 0.0, -1.0),
            Vec3::new(x, 0.0, 0.0),
            3.0,
            true,
        ));
    }
    renderer.set_graphics(&with_shadows(ShadowQuality::Medium));
    let unshadowed = pixel_at(&mut renderer, &list, middle);
    assert!(
        unshadowed[0] > shaded[0] + 40,
        "still lit, without a shadow: {shaded:?} vs {unshadowed:?}"
    );
    // High has four layers, so the wall's light casts its shadow again.
    renderer.set_graphics(&with_shadows(ShadowQuality::High));
    let again = pixel_at(&mut renderer, &list, middle);
    assert!(again[0].abs_diff(shaded[0]) <= 2, "{shaded:?} vs {again:?}");
}

#[test]
fn low_shadows_allocate_no_spot_shadow_map() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = spot_lit_wall();
    let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
    let spot_map = |renderer: &TextureRenderer| {
        let map = renderer.scene.spot_shadow_map.as_ref()?;
        Some((map.size, map.layers.len()))
    };
    renderer.render(&list).unwrap();
    let high = crate::SpotShadowMapSize {
        size: 1024,
        lights: 4,
    };
    assert_eq!(spot_map(&renderer), Some((high, 4)));

    renderer.set_graphics(&msaa_preset(crate::Quality::Low));
    renderer.render(&list).unwrap();
    assert_eq!(spot_map(&renderer), None);
    assert_eq!(renderer.scene.spot_shadow_maps_alive(), 0);

    for quality in ShadowQuality::ALL.iter().cycle().take(20) {
        renderer.set_graphics(&with_shadows(*quality));
        renderer.render(&list).unwrap();
        let expected = quality.spot_map();
        assert_eq!(spot_map(&renderer).map(|(size, _)| size), expected);
        assert_eq!(
            renderer.scene.spot_shadow_maps_alive(),
            usize::from(expected.is_some())
        );
    }
}

#[test]
fn a_cones_bounds_hold_its_whole_beam() {
    for angle in [10.0, 60.0, 90.0, 120.0, 179.0] {
        let (apex, direction, range) = (Vec3::new(1.0, 2.0, 3.0), Vec3::NEG_Y, 10.0);
        let (center, radius) = lighting::cone_bounds(apex, direction, angle, range);
        let half = (angle * 0.5_f32).to_radians();
        let inside = |point: Vec3| point.distance(center) <= radius + 1e-3;
        assert!(inside(apex), "{angle}: apex");
        assert!(inside(apex + direction * range), "{angle}: tip");
        for step in 0..8 {
            let turn = step as f32 * std::f32::consts::FRAC_PI_4;
            let across = Vec3::new(turn.cos(), 0.0, turn.sin());
            let rim = apex + (direction * half.cos() + across * half.sin()) * range;
            assert!(inside(rim), "{angle}: rim");
        }
        assert!(
            radius <= range * 1.0001,
            "{angle}: no bigger than its reach"
        );
    }
}

#[test]
fn spot_shadows_skip_casters_outside_the_beams_bounds() {
    let near = item(Shape::Block, Vec3::new(0.0, 0.0, -3.0), 1.0);
    let far = item(Shape::Block, Vec3::new(0.0, 0.0, -40.0), 1.0);
    let glass = item(Shape::Block, Vec3::new(0.0, 0.0, -2.0), 0.5);
    let mut list = list_of(vec![near, far, glass]);
    list.items.push(DrawItem {
        casts_shadow: false,
        ..item(Shape::Sphere, Vec3::new(0.0, 0.0, -4.0), 1.0)
    });
    let DrawPlan { casters, .. } = plan(&list);
    let beam = (Vec3::new(0.0, 0.0, -5.0), 4.0);
    // A view that sees everywhere, so only the lamp's reach decides.
    let everywhere = Frustum::of(Mat4::ZERO);
    let views = lighting::casters_in_views(
        &casters,
        &[ShadowView::Lamp(beam, everywhere)],
        0,
        lighting::Movers::default(),
        (None, None),
    );
    // Only the near solid block: the far one is out of reach, the glass is
    // see-through and the sphere casts no shadow.
    assert_eq!(views[0].groups, [((MeshKey::Block, None), 0..1)]);
    assert_eq!(views[0].left_out, 1);
    let instances: Vec<_> = views[0].instances.iter().flatten().collect();
    assert_eq!(instances.len(), 1);
    assert_eq!(instances[0].model[3][2], -3.0);
}

#[test]
fn a_shadow_view_draws_each_mesh_once_whatever_distance_its_casters_are_at() {
    // Blocks and spheres near the camera and far from it: the scene sorts
    // them by distance band first, so its casters alternate by mesh.
    let at = |shape, z| item(shape, Vec3::new(0.0, 0.0, z), 1.0);
    let mut list = list_of(vec![
        at(Shape::Block, -3.0),
        at(Shape::Sphere, -4.0),
        at(Shape::Block, -40.0),
        at(Shape::Sphere, -45.0),
        at(Shape::Block, -200.0),
    ]);
    // A cut-out, drawn through its holes in the near cascades only.
    list.items.push(DrawItem {
        material: Material {
            alpha_cutoff: 0.5,
            ..Material::default()
        },
        ..at(Shape::Block, -5.0)
    });
    let DrawPlan { casters, .. } = plan(&list);
    let order: Vec<MeshKey> = casters.iter().flatten().map(|caster| caster.mesh).collect();
    assert_ne!(
        order[..2],
        [MeshKey::Block, MeshKey::Block],
        "the scene's order"
    );
    let everywhere = Frustum::of(Mat4::ZERO);
    let sun = ShadowView::Sun(everywhere);
    let views = lighting::casters_in_views(
        &casters,
        &[sun, sun],
        1,
        lighting::Movers::default(),
        (None, None),
    );
    let material = casters
        .iter()
        .flatten()
        .find_map(|caster| caster.cut_out)
        .expect("a cut-out caster")
        .material;
    // Whole casters first, a draw per mesh, then the cut-out.
    let groups: Vec<_> = views[0]
        .groups
        .iter()
        .map(|(group, range)| (*group, range.len()))
        .collect();
    assert_eq!(
        groups,
        [
            ((MeshKey::Block, None), 3),
            ((MeshKey::Sphere, None), 2),
            ((MeshKey::Block, Some(material)), 1),
        ]
    );
    // Past the near cascades the cut-out casts whole, with the other blocks.
    let groups: Vec<_> = views[1]
        .groups
        .iter()
        .map(|(group, range)| (*group, range.len()))
        .collect();
    assert_eq!(
        groups,
        [((MeshKey::Block, None), 4), ((MeshKey::Sphere, None), 2)]
    );
    // Each group's instances are its own casters.
    let instances: Vec<f32> = views[1]
        .instances
        .iter()
        .flatten()
        .map(|raw| raw.model[3][2])
        .collect();
    assert_eq!(instances[4..], [-4.0, -45.0]);
}

#[test]
fn the_farthest_cascade_draws_casters_at_the_level_their_size_in_its_map_calls_for() {
    use super::level_of_detail::Detailed;
    // Two copies of a mesh with two simpler levels, both near the camera,
    // so the camera draws them at full detail.
    let near = |x: f32| DrawItem {
        shape: Shape::Mesh(Arc::new(Detailed { level: 0 })),
        ..item(Shape::Block, Vec3::new(x, 0.0, -3.0), 1.0)
    };
    let list = list_of(vec![near(-1.0), near(1.0)]);
    let DrawPlan { casters, .. } = plan(&list);
    let full = MeshKey::Custom(900);
    assert!(casters.iter().flatten().all(|caster| caster.mesh == full));
    let radius = casters[0][0].sphere.1;
    let sun = ShadowView::Sun(Frustum::of(Mat4::ZERO));
    let meshes_in = |extent: f32, uploaded: &(dyn Fn(MeshKey) -> bool + Sync)| {
        let lods = lighting::FarCascadeLods {
            view: 1,
            extent,
            cascades: &[extent, extent],
            uploaded,
        };
        let views = lighting::casters_in_views(
            &casters,
            &[sun, sun],
            0,
            lighting::Movers::default(),
            (Some(lods), None),
        );
        let near: Vec<MeshKey> = views[0].groups.iter().map(|((mesh, _), _)| *mesh).collect();
        let far: Vec<MeshKey> = views[1].groups.iter().map(|((mesh, _), _)| *mesh).collect();
        (near, far)
    };
    let everything: &(dyn Fn(MeshKey) -> bool + Sync) = &|_| true;
    // Half the map across: full detail, as the camera draws it.
    let (near, far) = meshes_in(4.0 * radius, everything);
    assert_eq!((near, far), (vec![full], vec![full]));
    // A fifth of it: the first simpler copy, in the farthest cascade only.
    let (near, far) = meshes_in(10.0 * radius, everything);
    assert_eq!((near, far), (vec![full], vec![MeshKey::Custom(901)]));
    // A twentieth: the simplest.
    let (_, far) = meshes_in(40.0 * radius, everything);
    assert_eq!(far, vec![MeshKey::Custom(902)]);
    // A copy not on the GPU yet isn't drawn: the next one that is, or the
    // camera's.
    let (_, far) = meshes_in(40.0 * radius, &|mesh| mesh != MeshKey::Custom(902));
    assert_eq!(far, vec![MeshKey::Custom(901)]);
    let (_, far) = meshes_in(40.0 * radius, &|mesh| mesh == full);
    assert_eq!(far, vec![full]);
    assert_eq!(lighting::shadow_level(0.5), 0);
    assert_eq!(lighting::shadow_level(0.2), 1);
    assert_eq!(lighting::shadow_level(0.05), 2);
}

/// The detailed square (keys 900 to 902) as a plant's: it sways by its
/// corners (`MeshSource::foliage`).
struct Plant(super::level_of_detail::Detailed);

impl MeshSource for Plant {
    fn key(&self) -> u64 {
        self.0.key()
    }
    fn positions(&self) -> &[[f32; 3]] {
        self.0.positions()
    }
    fn normals(&self) -> &[[f32; 3]] {
        self.0.normals()
    }
    fn uvs(&self) -> &[[f32; 2]] {
        self.0.uvs()
    }
    fn indices(&self) -> &[u32] {
        self.0.indices()
    }
    fn lod_count(&self) -> usize {
        self.0.lod_count()
    }
    fn lod(&self, level: usize) -> Option<&Arc<dyn MeshSource>> {
        self.0.lod(level)
    }
    fn foliage(&self) -> &[[f32; 4]] {
        &[[1.0, 0.5, 0.5, 0.0]; 4]
    }
}

#[test]
fn a_plant_casts_its_first_copy_near_and_its_second_farther() {
    use super::level_of_detail::Detailed;
    // A plant and a block-like mesh, side by side near the camera, both
    // drawn at full detail, big in every cascade's map.
    let near = |x: f32, plant: bool| DrawItem {
        shape: if plant {
            Shape::Mesh(Arc::new(Plant(Detailed { level: 0 })))
        } else {
            Shape::Mesh(Arc::new(Detailed { level: 0 }))
        },
        ..item(Shape::Block, Vec3::new(x, 0.0, -3.0), 1.0)
    };
    let list = list_of(vec![near(-1.0, true)]);
    let DrawPlan { casters, .. } = plan(&list);
    let full = MeshKey::Custom(900);
    assert!(
        casters
            .iter()
            .flatten()
            .all(|caster| caster.mesh == full && caster.plant)
    );
    let radius = casters[0][0].sphere.1;
    let sun = ShadowView::Sun(Frustum::of(Mat4::ZERO));
    let everything: &(dyn Fn(MeshKey) -> bool + Sync) = &|_| true;
    // Each view's meshes, and whether each instance casts its leaves fuller.
    let meshes_in = |casters: &[Vec<lighting::Caster>]| -> Vec<(Vec<MeshKey>, Vec<bool>)> {
        let extent = 2.0 * radius;
        let lods = lighting::FarCascadeLods {
            view: 2,
            extent,
            cascades: &[extent; 3],
            uploaded: everything,
        };
        let views = lighting::casters_in_views(
            casters,
            &[sun, sun, sun],
            3,
            lighting::Movers::default(),
            (Some(lods), None),
        );
        views
            .iter()
            .map(|view| {
                let meshes = view.groups.iter().map(|((mesh, _), _)| *mesh).collect();
                let fuller = view
                    .instances
                    .iter()
                    .flatten()
                    .map(|raw| raw.emissive_fade[0] == 1.0)
                    .collect();
                (meshes, fuller)
            })
            .collect()
    };
    // Its first copy in the nearest cascade and its second past it, though
    // it fills each map, its leaves cast fuller.
    let (first, second) = (MeshKey::Custom(901), MeshKey::Custom(902));
    assert_eq!(
        meshes_in(&casters),
        vec![
            (vec![first], vec![true]),
            (vec![second], vec![true]),
            (vec![second], vec![true]),
        ]
    );
    // Something else is cast as the camera draws it, but in the farthest,
    // and as it is.
    let list = list_of(vec![near(1.0, false)]);
    let DrawPlan { casters, .. } = plan(&list);
    assert!(casters.iter().flatten().all(|caster| !caster.plant));
    assert_eq!(meshes_in(&casters), vec![(vec![full], vec![false]); 3]);
}

/// A tree's piece with two simpler copies (the detailed square's, keys 901
/// and 902) and a stand-in (`MeshSource::stand_in`): its own (key 960), or
/// covered by that one.
struct StandingIn {
    key: u64,
    covered: bool,
}

const SQUARE_CORNERS: [[f32; 3]; 4] = [
    [-0.5, -0.5, 0.5],
    [0.5, -0.5, 0.5],
    [0.5, 0.5, 0.5],
    [-0.5, 0.5, 0.5],
];

impl MeshSource for StandingIn {
    fn key(&self) -> u64 {
        self.key
    }
    fn positions(&self) -> &[[f32; 3]] {
        &SQUARE_CORNERS
    }
    fn normals(&self) -> &[[f32; 3]] {
        &[[0.0, 0.0, 1.0]; 4]
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[]
    }
    fn indices(&self) -> &[u32] {
        &[0, 1, 2, 0, 2, 3]
    }
    fn lod_count(&self) -> usize {
        if self.key == 960 { 0 } else { 2 }
    }
    fn lod(&self, level: usize) -> Option<&Arc<dyn MeshSource>> {
        use super::level_of_detail::Detailed;
        static COPIES: std::sync::OnceLock<[Arc<dyn MeshSource>; 2]> = std::sync::OnceLock::new();
        let copies = COPIES.get_or_init(|| {
            [1, 2].map(|level| Arc::new(Detailed { level }) as Arc<dyn MeshSource>)
        });
        copies
            .get(level.checked_sub(1)?)
            .filter(|_| self.key != 960)
    }
    fn stand_in(&self) -> crate::StandIn<'_> {
        static STAND_IN: std::sync::OnceLock<Arc<dyn MeshSource>> = std::sync::OnceLock::new();
        if self.key == 960 {
            return crate::StandIn::Own;
        }
        let stand_in = STAND_IN.get_or_init(|| {
            Arc::new(StandingIn {
                key: 960,
                covered: false,
            })
        });
        if self.covered {
            crate::StandIn::Covered(stand_in)
        } else {
            crate::StandIn::Mesh(stand_in)
        }
    }
}

#[test]
fn the_farthest_cascade_casts_a_far_items_stand_in_and_leaves_out_what_it_covers() {
    // A tree's two pieces near the camera, so it draws them at full detail:
    // one with a stand-in, one the stand-in covers. The first is a cut-out.
    let piece = |covered: bool, x: f32| DrawItem {
        shape: Shape::Mesh(Arc::new(StandingIn {
            key: if covered { 951 } else { 950 },
            covered,
        })),
        material: Material {
            alpha_cutoff: if covered { 0.0 } else { 0.5 },
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::new(x, 0.0, -3.0), 1.0)
    };
    let list = list_of(vec![piece(false, -1.0), piece(true, 1.0)]);
    let DrawPlan { casters, .. } = plan(&list);
    let radius = casters[0][0].sphere.1;
    let sun = ShadowView::Sun(Frustum::of(Mat4::ZERO));
    let groups_in = |extent: f32, uploaded: &(dyn Fn(MeshKey) -> bool + Sync)| {
        let lods = lighting::FarCascadeLods {
            view: 1,
            extent,
            cascades: &[extent, extent],
            uploaded,
        };
        let views = lighting::casters_in_views(
            &casters,
            &[sun, sun],
            1,
            lighting::Movers::default(),
            (Some(lods), None),
        );
        let groups = |at: usize| -> Vec<(MeshKey, bool)> {
            views[at]
                .groups
                .iter()
                .map(|((mesh, material), _)| (*mesh, material.is_some()))
                .collect()
        };
        (groups(0), groups(1))
    };
    let everything: &(dyn Fn(MeshKey) -> bool + Sync) = &|_| true;
    // The nearer cascade draws both as the camera does, the cut-out
    // through its holes.
    let (near, far) = groups_in(10.0 * radius, everything);
    let (own, covered) = (MeshKey::Custom(950), MeshKey::Custom(951));
    let mut sorted = near.clone();
    sorted.sort();
    assert_eq!(sorted, [(own, true), (covered, false)]);
    // At the first simpler level the stand-in isn't used yet: past the
    // near cascades the cut-out casts whole, with the other piece.
    assert_eq!(far, [(MeshKey::Custom(901), false)]);
    // From `STAND_IN_LEVEL`, the stand-in casts in the first piece's place,
    // through its holes, and the covered piece is left out.
    assert_eq!(lighting::shadow_level(2.0 / 40.0), crate::STAND_IN_LEVEL);
    let (_, far) = groups_in(40.0 * radius, everything);
    assert_eq!(far, [(MeshKey::Custom(960), true)]);
    // Until the stand-in is on the GPU, both cast their simplest copy.
    let (_, far) = groups_in(40.0 * radius, &|mesh| mesh != MeshKey::Custom(960));
    assert_eq!(far, [(MeshKey::Custom(902), false)]);
}

#[test]
fn a_still_sun_keeps_its_cascades_and_draws_again_only_around_what_moves() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = shadowed_wall();
    // Without screen-space GI, whose bounce builds up over the first frames
    // (`GI_SETTLES`), so a frame is the same whenever it's drawn.
    let settings = GraphicsSettings {
        screen_space_gi: Some(false),
        ..msaa_default()
    };
    let new_renderer = || {
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&settings);
        renderer
    };
    let frame = |renderer: &mut TextureRenderer, list: &DrawList| {
        renderer.render(list).unwrap();
        (renderer.stats().sun_cascades_kept, renderer.read_pixels())
    };
    let in_part = |renderer: &TextureRenderer| renderer.stats().sun_cascades_in_part;
    let afresh = |list: &DrawList| frame(&mut new_renderer(), list).1;
    let mut renderer = new_renderer();
    let (kept, drawn) = frame(&mut renderer, &list);
    assert_eq!(kept, 0, "a new map draws every cascade");
    // Nothing changed: High's three cascades kept, and the same picture.
    let (kept, again) = frame(&mut renderer, &list);
    assert_eq!(kept, 3);
    assert!(
        again == drawn,
        "a kept cascade draws what drawing it again would"
    );

    // The block moves out of the way: the cascades it's in are drawn
    // again, and its shadow leaves the wall.
    list.items[1].transform.w_axis.x += 6.0;
    let (kept, moved) = frame(&mut renderer, &list);
    assert!(kept < 3, "{kept} kept");
    assert!(moved != drawn, "the moved block's shadow went with it");
    assert!(moved == afresh(&list), "as a renderer drawing it afresh");
    assert_eq!(frame(&mut renderer, &list).0, 3, "then kept again");

    // The camera moves: the cascades fitted round its view are drawn
    // again.
    list.camera.position.x += 3.0;
    let (kept, turned) = frame(&mut renderer, &list);
    assert!(kept < 3, "{kept} kept");
    assert!(turned == afresh(&list), "as a renderer drawing it afresh");
    assert_eq!(frame(&mut renderer, &list).0, 3, "then kept again");
    // A camera moving a hair (a character's idle sway under a following
    // one) keeps its views: their places are snapped, along the sun too.
    let nudge = Vec3::new(0.0004, 0.0003, -0.0005);
    list.camera.position += nudge;
    list.camera.look_at += nudge;
    let (kept, nudged) = frame(&mut renderer, &list);
    assert_eq!(
        (kept, renderer.stats().sun_cascades_moved),
        (3, 0),
        "a hair's move keeps them"
    );
    assert!(nudged == afresh(&list), "as a renderer drawing it afresh");

    // A plant swaying in the wind moves every frame, so the cascades it's
    // in are drawn again every frame, but only around it: where its
    // shadow is and was. The picture is the same as drawing them whole.
    list.wind = Vec3::new(8.0, 0.0, 0.0);
    list.items[1].transform.w_axis.x -= 6.0;
    list.items[1].sway = Some(crate::Sway {
        base: -1.0,
        height: 2.0,
        strength: 1.0,
        flutter: 0.0,
    });
    frame(&mut renderer, &list);
    for _ in 0..3 {
        list.time += 0.4;
        let (kept, swaying) = frame(&mut renderer, &list);
        assert!(kept < 3, "{kept} kept while it sways");
        assert!(in_part(&renderer) > 0, "drawn again around the plant only");
        let stats = renderer.stats();
        assert_eq!(stats.sun_cascades_too_wide, 0);
        assert!(
            stats.sun_moving_percent.iter().any(|&p| p > 0 && p <= 40),
            "{:?} of each layer",
            stats.sun_moving_percent
        );
        assert!(swaying == afresh(&list), "as drawing them all");
    }
    // It jumps away: its old shadow goes and its new one shows, drawn in
    // the part holding both.
    list.items[1].transform.w_axis.x += 6.0;
    let (_, jumped) = frame(&mut renderer, &list);
    assert!(in_part(&renderer) > 0);
    assert!(jumped == afresh(&list), "its old shadow is gone");
    // Without wind it stays still: it counts among the still casters
    // again, so the cascades it's in are drawn once more, then kept.
    list.wind = Vec3::ZERO;
    let (kept, calm) = frame(&mut renderer, &list);
    assert!(kept < 3, "{kept} kept");
    assert_eq!(frame(&mut renderer, &list).0, 3);
    assert!(calm == afresh(&list), "as a renderer drawing it afresh");
}

/// A box of cloth `size` across around `center`, its top corners blown
/// `blow` along x: a garment simulated as cloth is drawn as such a mesh,
/// in the world, with a new version each frame (scene `garment_cloth`).
struct Flapping {
    version: u64,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl Flapping {
    fn new(version: u64, center: Vec3, size: f32, blow: f32) -> Self {
        let corner = |at: u32| {
            let side = |bit: u32| if at & bit == 0 { -0.5 } else { 0.5 };
            let local = Vec3::new(side(1), side(2), side(4));
            let top = if at & 2 == 0 { 0.0 } else { blow };
            center + local * size + Vec3::new(top, 0.0, 0.0)
        };
        let corners: Vec<Vec3> = (0..8).map(corner).collect();
        let middle = corners.iter().copied().sum::<Vec3>() / 8.0;
        // Each face's two triangles, turned to face outward.
        let faces = [
            [0, 1, 3, 2],
            [4, 6, 7, 5],
            [0, 4, 5, 1],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 5, 7, 3],
        ];
        let mut indices = Vec::new();
        for face in faces {
            for [a, b, c] in [[face[0], face[1], face[2]], [face[0], face[2], face[3]]] {
                let normal = (corners[b] - corners[a]).cross(corners[c] - corners[a]);
                let out = normal.dot(corners[a] - middle) > 0.0;
                indices.extend(if out { [a, b, c] } else { [a, c, b] }.map(|i| i as u32));
            }
        }
        Flapping {
            version,
            normals: corners
                .iter()
                .map(|&c| (c - middle).normalize().to_array())
                .collect(),
            positions: corners.iter().map(|c| c.to_array()).collect(),
            indices,
        }
    }
}

impl MeshSource for Flapping {
    fn key(&self) -> u64 {
        990
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[]
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
    fn version(&self) -> u64 {
        self.version
    }
}

#[test]
fn in_play_cloth_a_driving_car_and_plants_in_the_wind_are_drawn_again_in_part() {
    // In Play no sun cascade was ever kept or drawn in part: a garment
    // simulated as cloth, a new mesh every frame, and anything placed
    // elsewhere every frame (a car), counted as still casters, so every
    // cascade's still casters changed every frame (PR 2068). Now they
    // count as moving, so the cascades are drawn again only around them,
    // and the picture is the same as drawing them whole: no shadow left
    // behind.
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = shadowed_wall();
    let settings = GraphicsSettings {
        screen_space_gi: Some(false),
        ..msaa_default()
    };
    let new_renderer = || {
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&settings);
        renderer
    };
    let afresh = |list: &DrawList| {
        let mut renderer = new_renderer();
        renderer.render(list).unwrap();
        renderer.read_pixels()
    };
    // The car (the blocker, with an ID as every part has in a game), the
    // cloth, and a plant.
    list.items[1].id = 4242;
    let cloth_at = Vec3::new(-3.0, 0.0, -6.0);
    let cloth = |version: u64, blow: f32| DrawItem {
        shape: Shape::Mesh(Arc::new(Flapping::new(version, cloth_at, 1.5, blow))),
        id: 4343,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    list.items.push(cloth(1, 0.0));
    let mut plant = item(Shape::Block, Vec3::new(0.0, 3.0, -6.0), 1.0);
    plant.id = 4444;
    plant.sway = Some(crate::Sway {
        base: 2.5,
        height: 1.0,
        strength: 1.0,
        flutter: 0.0,
    });
    list.items.push(plant);
    let mut renderer = new_renderer();
    let mut frame = |list: &DrawList| {
        renderer.render(list).unwrap();
        (renderer.stats(), renderer.read_pixels())
    };
    frame(&list);
    let (stats, still) = frame(&list);
    assert_eq!(stats.sun_cascades_kept, 3, "nothing moves: all kept");

    // All three move, frame after frame, with the wind blowing.
    list.wind = Vec3::new(8.0, 0.0, 0.0);
    let mut last = still;
    for step in 1..=6u64 {
        list.time += 0.4;
        list.items[1].transform.w_axis.x += 0.3;
        list.items[2] = cloth(1 + step, 0.3 * (step as f32).sin());
        let (stats, now) = frame(&list);
        assert!(now != last, "step {step}: the car's shadow moved");
        assert!(now == afresh(&list), "step {step}: no shadow left behind");
        // The first steps draw them whole while they turn from still to
        // moving; after that, only around them.
        if step >= 3 {
            assert!(stats.sun_cascades_kept < 3, "step {step}");
            assert!(
                stats.sun_cascades_in_part > 0,
                "step {step}: drawn again in part ({} kept, {} too wide, {:?} moving)",
                stats.sun_cascades_kept,
                stats.sun_cascades_too_wide,
                stats.sun_moving_percent
            );
        }
        last = now;
    }

    // They stop: for a while they still count as moving (a cloth that
    // settles, a car that waits at a light), then the cascades are kept.
    list.wind = Vec3::ZERO;
    let (_, stopped) = frame(&list);
    assert!(stopped == afresh(&list), "stopped: as drawing it afresh");
    let kept_after = (0..lamp_shadows::BENT_FOR + 4)
        .find(|_| frame(&list).0.sun_cascades_kept == 3)
        .expect("kept again once they're still");
    assert!(kept_after + 1 >= lamp_shadows::BENT_FOR - 2, "{kept_after}");
    assert!(
        frame(&list).1 == afresh(&list),
        "kept: as drawing it afresh"
    );
}

#[test]
fn something_pushing_through_a_tall_plant_draws_the_sun_again_only_round_it() {
    // A character standing among trees made every tree it reached count as
    // a moving caster, its whole bounding sphere (as far as a push or the
    // wind could bend it): in Play that was most of the two nearest
    // cascades, drawn whole every frame (PR 2068). A push bends only what's
    // within a few units of it, so the plant stays still and the cascade
    // is drawn again round the push, and the picture is the same as
    // drawing it afresh, the plant's shadow bending and springing back.
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = shadowed_wall();
    let settings = GraphicsSettings {
        screen_space_gi: Some(false),
        ..msaa_default()
    };
    let new_renderer = || {
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&settings);
        renderer
    };
    let afresh = |list: &DrawList| {
        let mut renderer = new_renderer();
        renderer.render(list).unwrap();
        renderer.read_pixels()
    };
    let mut plant = item(Shape::Block, Vec3::ZERO, 1.0);
    plant.transform = Mat4::from_scale_rotation_translation(
        Vec3::new(1.0, 6.0, 1.0),
        glam::Quat::IDENTITY,
        Vec3::new(-4.0, 3.0, -6.0),
    );
    plant.sway = Some(crate::Sway {
        base: 0.0,
        height: 6.0,
        strength: 1.0,
        flutter: 0.0,
    });
    list.items.push(plant);
    let push = |x: f32| crate::PlantTouch {
        from: glam::Vec2::new(x, -6.0),
        to: glam::Vec2::new(x, -6.0),
        bottom: 0.0,
        top: 8.0,
        radius: 0.5,
        strength: 1.0,
        trodden: false,
    };
    let mut renderer = new_renderer();
    let mut frame = |list: &DrawList| {
        renderer.render(list).unwrap();
        (renderer.stats(), renderer.read_pixels())
    };
    frame(&list);
    let (stats, untouched) = frame(&list);
    assert_eq!(stats.sun_cascades_kept, 3, "nothing moves: all kept");

    let mut bent_any = false;
    for step in 0..5 {
        list.plant_touches = vec![push(-5.2 + 0.15 * step as f32)];
        let (stats, now) = frame(&list);
        bent_any |= now != untouched;
        assert!(now == afresh(&list), "step {step}: as drawing it afresh");
        assert!(
            stats.sun_cascades_in_part > 0 && stats.sun_cascades_too_wide == 0,
            "step {step}: drawn again round the push ({} kept, {} in part, {} too wide, {:?} moving)",
            stats.sun_cascades_kept,
            stats.sun_cascades_in_part,
            stats.sun_cascades_too_wide,
            stats.sun_moving_percent
        );
    }
    assert!(bent_any, "the push bent the plant's shadow");

    // It goes: the plant springs back, where it was drawn last.
    list.plant_touches.clear();
    let (_, gone) = frame(&list);
    assert!(gone == afresh(&list), "gone: as drawing it afresh");
    assert!(gone == untouched, "gone: the plant stands as before");
    assert_eq!(frame(&list).0.sun_cascades_kept, 3, "kept again");

    // Two players: one stands in the plant, the other walks through it.
    for step in 0..5 {
        list.plant_touches = vec![push(-4.7), push(-2.6 - 0.35 * step as f32)];
        let (stats, now) = frame(&list);
        assert!(
            now == afresh(&list),
            "two, step {step}: as drawing it afresh"
        );
        assert!(stats.sun_cascades_too_wide == 0, "two, step {step}");
    }
    // A gale while they're in it: the plant sways, so it moves whole.
    list.wind = Vec3::new(40.0, 0.0, 10.0);
    for step in 0..4 {
        list.time += 0.3;
        list.plant_touches = vec![push(-4.7), push(-4.2 + 0.2 * step as f32)];
        let (_, now) = frame(&list);
        assert!(
            now == afresh(&list),
            "gale, step {step}: as drawing it afresh"
        );
    }
    // The wind drops and they leave.
    list.wind = Vec3::ZERO;
    list.plant_touches.clear();
    for step in 0..3 {
        let (_, now) = frame(&list);
        assert!(
            now == afresh(&list),
            "calm, step {step}: as drawing it afresh"
        );
    }
}
