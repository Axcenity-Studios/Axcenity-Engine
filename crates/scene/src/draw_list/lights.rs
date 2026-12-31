//! The Lighting service's settings for the draw list, and the lights,
//! reflection probes and light markers placed from Instances.

use super::*;

/// Everything the Lighting service's properties (and its Atmosphere) set,
/// with the graphics volumes around the camera blended into its look.
pub(super) struct LightingSettings {
    pub(super) look: Look,
    pub(super) shadows: Shadows,
    pub(super) clouds: Clouds,
    pub(super) ambient: AmbientLight,
}

pub(super) fn lighting_settings(
    world: &World,
    assets: &Assets,
    camera: &Camera,
) -> LightingSettings {
    let mut settings = LightingSettings {
        look: Look {
            sun: crate::time_of_day::default_sun(),
            sky: Sky::default(),
            fog: Fog::default(),
            post: PostProcessing::default(),
            grading: None,
        },
        shadows: Shadows::default(),
        clouds: Clouds::default(),
        ambient: AMBIENT,
    };
    let Some(lighting) = world.get(world.lighting()) else {
        return settings;
    };
    let bool_of = |name, default| match lighting.property(name) {
        Some(Value::Bool(value)) => *value,
        _ => default,
    };
    let number_of = |name, default: f32| match lighting.property(name) {
        Some(Value::Number(value)) => *value as f32,
        _ => default,
    };
    let color_of = |name, default| match lighting.property(name).and_then(Value::as_color3) {
        Some(color) => [color.r, color.g, color.b],
        None => default,
    };
    let look = &mut settings.look;
    let (shadows, sky, post) = (&mut settings.shadows, &mut look.sky, &mut look.post);
    shadows.enabled = bool_of("ShadowsEnabled", shadows.enabled);
    shadows.distance = number_of("ShadowDistance", shadows.distance);
    shadows.softness = number_of("ShadowSoftness", shadows.softness);
    let ambient = &mut settings.ambient;
    ambient.occlusion = number_of("AmbientOcclusionIntensity", ambient.occlusion).clamp(0.0, 2.0);
    ambient.sky_occlusion = if bool_of("SkyOcclusion", true) {
        1.0
    } else {
        0.0
    };
    sky.top_color = color_of("SkyTopColor", sky.top_color);
    sky.horizon_color = color_of("SkyHorizonColor", sky.horizon_color);
    sky.ground_color = color_of("GroundColor", sky.ground_color);
    sky.environment_intensity = number_of("EnvironmentIntensity", sky.environment_intensity);
    if let Some(Value::String(path)) = lighting.property("SkyImage") {
        sky.image = assets.sky_image(path).map(|image| SkyImage {
            key: image.key(),
            width: image.width,
            height: image.height,
            rgb: image.rgb.clone(),
        });
    }
    post.enabled = bool_of("PostProcessingEnabled", post.enabled);
    post.exposure = number_of("Exposure", post.exposure);
    // Automatic exposure (render/src/renderer/auto_exposure.rs): limits kept
    // on their side of 0 and in order, a speed that can't run backwards.
    post.auto_exposure = bool_of("AutoExposure", false).then(|| {
        let defaults = axcenity_render::AutoExposure::default();
        let finite = |value: f32, default: f32| if value.is_finite() { value } else { default };
        let min_stops = finite(
            number_of("MinExposure", defaults.min_stops),
            defaults.min_stops,
        )
        .min(0.0);
        let max_stops = finite(
            number_of("MaxExposure", defaults.max_stops),
            defaults.max_stops,
        )
        .max(0.0);
        axcenity_render::AutoExposure {
            compensation: finite(number_of("ExposureCompensation", 0.0), 0.0).clamp(-10.0, 10.0),
            min_stops: min_stops.max(-16.0),
            max_stops: max_stops.min(16.0),
            speed: finite(
                number_of("ExposureAdaptationSpeed", defaults.speed),
                defaults.speed,
            )
            .clamp(0.0, 100.0),
            brighten_speed: finite(
                number_of("ExposureBrightenSpeed", defaults.brighten_speed),
                defaults.brighten_speed,
            )
            .clamp(0.0, 100.0),
            dark_keep: finite(
                number_of("ExposureDarkKeep", defaults.dark_keep),
                defaults.dark_keep,
            )
            .clamp(0.0, 1.0),
            local: finite(number_of("LocalExposure", defaults.local), defaults.local)
                .clamp(0.0, 1.0),
            white_balance: if bool_of("AutoWhiteBalance", false) {
                finite(number_of("WhiteBalanceStrength", 0.5), 0.5).clamp(0.0, 1.0)
            } else {
                0.0
            },
        }
    });
    if let Some(curve) = lighting
        .property("ToneMapping")
        .and_then(Value::as_tone_mapping)
    {
        post.tone_mapping = tone_mapping(curve);
    }
    post.bloom_enabled = bool_of("BloomEnabled", post.bloom_enabled);
    post.bloom_intensity = number_of("BloomIntensity", post.bloom_intensity);
    post.bloom_threshold = number_of("BloomThreshold", post.bloom_threshold);
    look.sun = crate::time_of_day::sun_and_sky(world, lighting, &mut look.sky);
    settings.ambient.intensity *= crate::time_of_day::ambient_share(lighting);
    if let Some(auto) = &mut look.post.auto_exposure {
        auto.dark_keep = crate::time_of_day::dark_keep_at(lighting, auto.dark_keep);
    }
    look.fog = crate::fog::fog_of(world, lighting);
    look.grading = crate::color_grading::grading_of(world, assets);
    settings.clouds = crate::clouds::clouds_of(world, lighting);
    settings.look =
        crate::graphics_volumes::blend(world, assets, lighting, camera.position, settings.look);
    settings
}

pub(super) fn tone_mapping(curve: axcenity_core::ToneMapping) -> axcenity_render::ToneMapping {
    use axcenity_core::ToneMapping as Curve;
    match curve {
        Curve::Classic => axcenity_render::ToneMapping::Classic,
        Curve::Neutral => axcenity_render::ToneMapping::Neutral,
        Curve::Filmic => axcenity_render::ToneMapping::Filmic,
        Curve::AgX => axcenity_render::ToneMapping::AgX,
    }
}

/// Where a light or ParticleEmitter works from: inside a part, the part
/// (placed by the transform that stretches the 1×1×1 cube to fill it);
/// anywhere else, its own `Position` and `Orientation`, as a light needs
/// no mesh in Unreal.
///
/// A light whose `SitsOnPart` is off is [`Mount::Offset`]: on its part, at
/// its own Position and Orientation taken in the part's frame (as an
/// Attachment is), so it keeps its place there and moves with the part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mount {
    Part {
        id: InstanceId,
        transform: Mat4,
    },
    Free {
        position: Vec3,
        rotation: Quat,
    },
    /// On the part `id`, where its offset puts it in the world.
    Offset {
        id: InstanceId,
        position: Vec3,
        rotation: Quat,
    },
}

impl Mount {
    /// Its turn in the world.
    pub fn rotation(&self) -> Quat {
        match *self {
            Mount::Part { transform, .. } => transform.to_scale_rotation_translation().1,
            Mount::Free { rotation, .. } | Mount::Offset { rotation, .. } => rotation,
        }
    }

    /// The part it's in, if it's in one.
    pub fn part(&self) -> Option<InstanceId> {
        match *self {
            Mount::Part { id, .. } | Mount::Offset { id, .. } => Some(id),
            Mount::Free { .. } => None,
        }
    }

    /// Where it is in the world and how it's turned, when that's its own
    /// (free, or at its offset on a part): `None` for one sitting on its
    /// part.
    pub fn own_pose(&self) -> Option<(Vec3, Quat)> {
        match *self {
            Mount::Free { position, rotation }
            | Mount::Offset {
                position, rotation, ..
            } => Some((position, rotation)),
            Mount::Part { .. } => None,
        }
    }
}

/// True for a light whose `SitsOnPart` is off: inside a part it shines
/// from its own offset on the part ([`Mount::Offset`]), not from on top.
pub fn keeps_its_place(instance: &Instance) -> bool {
    instance.class().is_light()
        && instance.property("SitsOnPart").and_then(Value::as_bool) == Some(false)
}

/// Where the light or ParticleEmitter `instance` works from (see
/// [`Mount`]). `None` for one whose Position or Orientation isn't a
/// finite Vector3, or with no parent.
pub fn mount_of(world: &World, instance: &Instance) -> Option<Mount> {
    let parent_id = instance.parent()?;
    let parent = world.get(parent_id)?;
    // A Camera's Position is in the world wherever it is: that's where
    // camera cuts and `workspace.CurrentCamera` look from.
    let vector = |name| instance.property(name).and_then(Value::as_vector3);
    if !matches!(instance.class(), ClassName::Camera | ClassName::Annotation)
        && let Some((_, transform)) = part_placement(parent)
    {
        if keeps_its_place(instance) {
            let offset = vector("Position")?;
            let offset = Vec3::new(offset.x, offset.y, offset.z);
            let turn = rotation_from_orientation(vector("Orientation")?);
            let (_, part_turn, part_at) = transform.to_scale_rotation_translation();
            let (position, rotation) = (part_at + part_turn * offset, part_turn * turn);
            return (position.is_finite() && rotation.is_finite()).then_some(Mount::Offset {
                id: parent_id,
                position,
                rotation,
            });
        }
        return Some(Mount::Part {
            id: parent_id,
            transform,
        });
    }
    let position = vector("Position")?;
    let position = Vec3::new(position.x, position.y, position.z);
    let rotation = rotation_from_orientation(vector("Orientation")?);
    (position.is_finite() && rotation.is_finite()).then_some(Mount::Free { position, rotation })
}

/// Where a light shines from, and the way a SpotLight points or a
/// RectLight faces (turned with what it's on), with a RectLight's right.
pub(super) struct Placed {
    position: Vec3,
    direction: Vec3,
    right: Vec3,
}

/// Where `instance` (a light) shines from on `mount`: just above its part,
/// so the part's own top and the things around it are lit (a RectLight on
/// the side of its part it faces), or at its own Position.
pub(super) fn place_light(instance: &Instance, mount: Mount) -> Placed {
    let rotation = mount.rotation();
    let local = instance
        .property("Direction")
        .and_then(Value::as_vector3)
        .map_or(Vec3::NEG_Y, |d| Vec3::new(d.x, d.y, d.z))
        .normalize_or(Vec3::NEG_Y);
    // A rect's width runs along X, or along Z when it faces along X.
    let across = if local.x.abs() > 0.9 {
        Vec3::Z
    } else {
        Vec3::X
    };
    let direction = rotation * local;
    let right = rotation * across;
    let position = match mount {
        Mount::Free { position, .. } | Mount::Offset { position, .. } => position,
        Mount::Part { transform, .. } if instance.class() == ClassName::RectLight => {
            // On the face it looks out of, a hair off it.
            // How far the box reaches from its middle along `local`: to
            // the first of its faces that way.
            let (scale, _, center) = transform.to_scale_rotation_translation();
            let half = scale.abs() * 0.5;
            let reach = (0..3)
                .filter(|&axis| local[axis].abs() > 1e-6)
                .map(|axis| half[axis] / local[axis].abs())
                .fold(f32::INFINITY, f32::min);
            let reach = if reach.is_finite() { reach } else { 0.0 };
            center + direction * (reach + 0.05)
        }
        Mount::Part { transform, .. } => light_origin(transform),
    };
    Placed {
        position,
        direction,
        right,
    }
}

/// The light a PointLight, SpotLight or RectLight gives off (see
/// [`place_light`]), or `None` if it's switched off or has nowhere to be.
pub(super) fn light_of(world: &World, instance: &Instance) -> Option<Light> {
    if instance.property("Enabled").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let mount = mount_of(world, instance)?;
    let placed = place_light(instance, mount);
    let position = placed.position;
    // Its Color tinted by its Temperature.
    let color = axcenity_core::photometry::lamp_color(instance)?;
    let number = |name| instance.property(name).and_then(Value::as_number);
    // Units from the light before anything casts its shadows, every way
    // (`ShadowStart`): a fixture it sits inside, as a lamp in a lantern
    // that's part of a larger model, doesn't shadow its light.
    let start = number("ShadowStart")
        .filter(|start| start.is_finite())
        .map_or(0.0, |start| start.max(0.0) as f32);
    // How far along `direction` its own part reaches: shadows start there,
    // or at `start` if that's farther. A free-standing light has no part
    // to keep out of its shadows.
    let near = |direction: Vec3| {
        let part = match mount {
            Mount::Part { transform, .. } => shadow_near(transform, position, direction),
            Mount::Free { .. } | Mount::Offset { .. } => 0.0,
        };
        part.max(start)
    };
    let shadows = instance.property("Shadows").and_then(Value::as_bool) == Some(true);
    let cone = match instance.class() {
        ClassName::SpotLight => Some(Cone {
            direction: placed.direction,
            angle_degrees: number("Angle")? as f32,
            softness: number("ConeSoftness").map_or(0.2, |softness| softness as f32),
            shadows: shadows.then(|| SpotShadows {
                near: near(placed.direction),
            }),
        }),
        _ => None,
    };
    let rect = match instance.class() {
        ClassName::RectLight => Some(RectArea {
            direction: placed.direction,
            right: placed.right,
            width: number("Width")?.max(0.0) as f32,
            height: number("Height")?.max(0.0) as f32,
        }),
        _ => None,
    };
    // Each way along each world axis, as the point light's shadow faces are.
    let point_shadows = (shadows && cone.is_none()).then(|| PointShadows {
        near: [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::NEG_Z,
        ]
        .map(near),
    });
    Some(Light {
        position,
        color: [color.r, color.g, color.b],
        // Its Brightness, or its Lumens' in physical light units.
        brightness: axcenity_core::photometry::lamp_brightness(
            axcenity_core::photometry::LightUnits::of(world),
            instance,
        )? as f32,
        range: number("Range")? as f32,
        cone,
        rect,
        point_shadows,
        highlights: Default::default(),
        radius: number("SourceRadius").map_or(0.0, |radius| radius.max(0.0) as f32),
        room: None,
        id: 0,
        carried: false,
    })
}

/// Whether the light `id` is carried or driven by a player: inside a
/// character (a Model holding a Humanoid or a character controller), a
/// Tool, or a Model holding a VehicleSeat.
pub(crate) fn carried(world: &World, id: InstanceId) -> bool {
    let mut at = world.get(id).and_then(Instance::parent);
    while let Some(ancestor) = at {
        if ancestor == world.workspace() {
            return false;
        }
        let Some(instance) = world.get(ancestor) else {
            return false;
        };
        if instance.class() == ClassName::Tool {
            return true;
        }
        let carries = instance.children().iter().any(|&child| {
            world.get(child).is_some_and(|child| {
                let class = child.class();
                class == ClassName::Humanoid
                    || class.is_character_controller()
                    || class == ClassName::VehicleSeat
            })
        });
        if carries {
            return true;
        }
        at = instance.parent();
    }
    false
}

/// The box a ReflectionProbe reflects in: its parent part's, with the bake
/// its `Bake` names. `None` if it isn't inside a part, or has no bake that
/// can be read (a missing file is reported once by `assets`), so the sky
/// is reflected there instead.
pub(super) fn reflection_probe_of(
    world: &World,
    instance: &Instance,
    assets: &Assets,
) -> Option<ReflectionProbe> {
    let (_, transform) = part_placement(world.get(instance.parent()?)?)?;
    let Some(Value::String(path)) = instance.property("Bake") else {
        return None;
    };
    let image = assets.reflection_probe(path)?;
    let (size, rotation, center) = transform.to_scale_rotation_translation();
    let blend_distance = instance
        .property("BlendDistance")
        .and_then(Value::as_number)
        .unwrap_or(0.0) as f32;
    Some(ReflectionProbe {
        center,
        rotation,
        half_size: size.abs() * 0.5,
        blend_distance: blend_distance.max(0.0),
        image: ProbeImage {
            key: image.key(),
            size: image.size,
            rgb: image.rgb.clone(),
        },
    })
}

/// What a [`LightMarker`] stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerKind {
    Point,
    Spot,
    Rect,
    Emitter,
    /// A Camera viewpoint.
    Camera,
    /// A review pin (an Annotation).
    Pin,
}

/// Where a light, ParticleEmitter or Camera in the Workspace is, for the
/// editor to show it: none has a shape of its own, so one standing free is
/// drawn as an icon, a light's reach as rings, a cone or a rectangle, and a
/// Camera's view as its frustum.
#[derive(Clone, Debug, PartialEq)]
pub struct LightMarker {
    pub id: InstanceId,
    pub kind: MarkerKind,
    /// The part it's in, or `None` when it stands free (and has an icon).
    pub part: Option<InstanceId>,
    /// A light on a part that keeps its own place there (`SitsOnPart`
    /// off, [`Mount::Offset`]): it has an icon too, as one standing free.
    pub offset: bool,
    pub enabled: bool,
    /// Where the light shines from (just above its part, or its own
    /// Position), or an emitter's middle.
    pub position: Vec3,
    pub color: [f32; 3],
    pub range: f32,
    /// For a SpotLight: the way it points (one unit long), and its cone's
    /// whole angle in degrees.
    pub cone: Option<(Vec3, f32)>,
    /// For a RectLight: the way it faces and its right (each one unit
    /// long), and its width and height.
    pub rect: Option<(Vec3, Vec3, f32, f32)>,
    /// For a Camera: which way it's turned (it looks along its -Z, up its
    /// +Y), and its vertical field of view in degrees.
    pub view: Option<(Quat, f32)>,
}

/// Every light, ParticleEmitter and Camera in the Workspace, switched on
/// or not, that has somewhere to be.
pub fn light_markers(world: &World) -> Vec<LightMarker> {
    let mut markers = Vec::new();
    for id in world.descendants(world.workspace()) {
        if axcenity_core::csg::out_of_world(world, id) {
            continue;
        }
        let Some(instance) = world.get(id) else {
            continue;
        };
        let kind = match instance.class() {
            ClassName::PointLight => MarkerKind::Point,
            ClassName::SpotLight => MarkerKind::Spot,
            ClassName::RectLight => MarkerKind::Rect,
            ClassName::ParticleEmitter => MarkerKind::Emitter,
            ClassName::Camera => MarkerKind::Camera,
            ClassName::Annotation => MarkerKind::Pin,
            _ => continue,
        };
        let Some(mount) = mount_of(world, instance) else {
            continue;
        };
        let number = |name| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .unwrap_or(0.0) as f32
        };
        let color = axcenity_core::photometry::lamp_color(instance)
            .or_else(|| instance.property("Color").and_then(Value::as_color3))
            .map_or([1.0; 3], |color| [color.r, color.g, color.b]);
        let enabled = instance.property("Enabled").and_then(Value::as_bool) == Some(true);
        if let (MarkerKind::Camera, Mount::Free { position, rotation }) = (kind, mount) {
            markers.push(LightMarker {
                id,
                kind,
                part: None,
                offset: false,
                enabled: true,
                position,
                color: [1.0; 3],
                range: 0.0,
                cone: None,
                rect: None,
                view: Some((rotation, axcenity_core::optics::field_of_view_of(instance))),
            });
            continue;
        }
        if let (MarkerKind::Pin, Mount::Free { position, .. }) = (kind, mount) {
            markers.push(LightMarker {
                id,
                kind,
                part: None,
                offset: false,
                enabled: true,
                position,
                color,
                range: 0.0,
                cone: None,
                rect: None,
                view: None,
            });
            continue;
        }
        if kind == MarkerKind::Emitter {
            let position = match mount {
                Mount::Part { transform, .. } => transform.transform_point3(Vec3::ZERO),
                Mount::Free { position, .. } | Mount::Offset { position, .. } => position,
            };
            markers.push(LightMarker {
                id,
                kind,
                part: mount.part(),
                offset: false,
                enabled,
                position,
                color,
                range: 0.0,
                cone: None,
                rect: None,
                view: None,
            });
            continue;
        }
        let placed = place_light(instance, mount);
        let direction = placed.direction.normalize_or(Vec3::NEG_Y);
        let right = (placed.right - direction * placed.right.dot(direction))
            .normalize_or(direction.any_orthogonal_vector());
        markers.push(LightMarker {
            id,
            kind,
            part: mount.part(),
            offset: matches!(mount, Mount::Offset { .. }),
            enabled,
            position: placed.position,
            color,
            range: number("Range"),
            cone: (kind == MarkerKind::Spot).then(|| (direction, number("Angle"))),
            rect: (kind == MarkerKind::Rect)
                .then(|| (direction, right, number("Width"), number("Height"))),
            view: None,
        });
    }
    markers
}
