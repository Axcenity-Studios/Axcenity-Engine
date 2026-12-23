//! The Advisor's look checks (`Basis::Look`): what in a world's content
//! and setup most often makes it read as less real, none of which costs
//! the renderer anything to fix. Each is a rule of thumb with its numbers;
//! thresholds are the constants below, also listed in
//! `docs/editor/performance-advisor.md`.

use std::collections::BTreeMap;
use std::sync::Arc;

use axcenity_assets::{LookReport, SkyImage};
use axcenity_core::{ClassName, Color3, InstanceId, Material, Value, World};

use axcenity_locale::{tr, tr_args, tr_key};

use crate::{Basis, Change, Finding, Fix, Rule, Severity, count, thousands};

/// The darkest and brightest average albedo, as sRGB levels (0 to 255) of
/// its brightness, that a non-metal surface has in nature: fresh snow is
/// about 240, charcoal about 30 (the usual PBR charts' range).
pub const ALBEDO_DARKEST: f32 = 30.0;
pub const ALBEDO_BRIGHTEST: f32 = 240.0;
/// An albedo this saturated (HSV saturation, 0 to 1) and this bright (HSV
/// value) is a painted toy's or a sign's colour, not a natural surface's.
pub const ALBEDO_SATURATION: f32 = 0.9;
const ALBEDO_SATURATED_VALUE: f32 = 0.6;
/// The roughness check needs at least this many textured materials whose
/// roughness no map varies, and at least half of them all.
pub const FLAT_ROUGHNESS_MATERIALS: usize = 3;
/// How far apart, in degrees, the sun and a sky picture's own sun may be
/// before the shadows visibly fall the wrong way for the sky.
pub const SUN_SKY_DEGREES: f64 = 10.0;

/// How many models and parts a look finding lists at most.
const MOST_LISTED: usize = 8;

/// What the look checks read besides the world.
pub(crate) struct LookInputs<'a> {
    pub world: &'a World,
    /// A loaded model's materials, by `MeshId` (`None` while loading).
    pub looks: &'a dyn Fn(&str) -> Option<LookReport>,
    /// A loaded sky image, by Lighting's `SkyImage` (`None` while loading).
    pub sky_image: &'a dyn Fn(&str) -> Option<Arc<SkyImage>>,
}

/// Every look finding, and how many models weren't loaded to check.
pub(crate) fn look(inputs: &LookInputs) -> (Vec<Finding>, usize) {
    let (materials, loading) = model_materials(inputs);
    let mut findings = Vec::new();
    findings.extend(albedo(inputs.world, &materials));
    findings.extend(roughness(&materials));
    findings.extend(sun_and_sky(inputs));
    findings.extend(exposure(inputs.world));
    findings.extend(grading(inputs.world));
    (findings, loading)
}

/// One model in the world with what its materials look like.
struct Placed {
    name: String,
    parts: Vec<InstanceId>,
    report: LookReport,
}

fn model_materials(inputs: &LookInputs) -> (Vec<Placed>, usize) {
    let world = inputs.world;
    let mut uses: BTreeMap<String, Vec<InstanceId>> = BTreeMap::new();
    for id in world.all_below(world.workspace(), |class| class == ClassName::MeshPart) {
        if axcenity_core::csg::out_of_world(world, id) {
            continue;
        }
        let Some(mesh) = world
            .get(id)
            .and_then(|part| part.property("MeshId"))
            .and_then(Value::as_str)
            .filter(|mesh| !mesh.is_empty())
        else {
            continue;
        };
        uses.entry(mesh.to_owned()).or_default().push(id);
    }
    let mut loading = 0;
    let mut placed = Vec::new();
    for (mesh, parts) in uses {
        let Some(report) = (inputs.looks)(&mesh) else {
            loading += 1;
            continue;
        };
        let file = mesh.split('#').next().unwrap_or(&mesh);
        let name = file.rsplit('/').next().unwrap_or(file).to_owned();
        placed.push(Placed {
            name,
            parts,
            report,
        });
    }
    (placed, loading)
}

/// An sRGB colour (0 to 1) as HSV saturation and value.
fn saturation_and_value(rgb: [f32; 3]) -> (f32, f32) {
    let max = rgb.into_iter().fold(0.0f32, f32::max);
    let min = rgb.into_iter().fold(1.0f32, f32::min);
    let saturation = if max > 0.0 { (max - min) / max } else { 0.0 };
    (saturation, max)
}

/// A linear colour's brightness as an sRGB level, 0 to 255.
fn brightness_level(linear: [f32; 3]) -> f32 {
    let luminance = 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
    linear_to_srgb(luminance) * 255.0
}

fn linear_to_srgb(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

/// What's wrong with a non-metal albedo, if anything: "too dark (12)".
fn albedo_problem(linear: [f32; 3]) -> Option<String> {
    let level = brightness_level(linear);
    if level < ALBEDO_DARKEST {
        return Some(tr_args(
            "too dark ({level} of 255)",
            &[("level", &format!("{level:.0}"))],
        ));
    }
    if level > ALBEDO_BRIGHTEST {
        return Some(tr_args(
            "too bright ({level} of 255)",
            &[("level", &format!("{level:.0}"))],
        ));
    }
    let (saturation, value) = saturation_and_value(linear.map(linear_to_srgb));
    (saturation > ALBEDO_SATURATION && value > ALBEDO_SATURATED_VALUE).then(|| {
        tr_args(
            "very saturated ({percent}%)",
            &[("percent", &format!("{:.0}", saturation * 100.0))],
        )
    })
}

fn albedo(world: &World, placed: &[Placed]) -> Vec<Finding> {
    let mut evidence = Vec::new();
    let mut instances = Vec::new();
    let mut models = 0;
    for model in placed {
        let problems: Vec<String> = model
            .report
            .materials
            .iter()
            .filter(|material| {
                material.metalness < 0.5
                    && !material.see_through
                    && !material.special
                    && !material.glowing
            })
            .filter_map(|material| {
                let problem = albedo_problem(material.albedo)?;
                let name = if material.name.is_empty() {
                    tr("its material")
                } else {
                    &material.name
                };
                Some(format!("{name} {problem}"))
            })
            .collect();
        if problems.is_empty() {
            continue;
        }
        models += 1;
        if evidence.len() < MOST_LISTED {
            evidence.push(format!("{}: {}.", model.name, problems.join(", ")));
        }
        instances.extend(&model.parts);
    }
    // Parts whose own colour is the surface's (not glowing or see-through).
    let mut parts = 0;
    let mut example = None;
    for id in world.all_below(world.workspace(), ClassName::is_base_part) {
        if axcenity_core::csg::out_of_world(world, id) {
            continue;
        }
        let Some(part) = world.get(id) else { continue };
        if part.class() == ClassName::MeshPart {
            continue;
        }
        // A SurfaceAppearance's maps or a material file draw it, with the
        // colour only tinting them (so it's often white).
        let dressed = part.children().iter().any(|&child| {
            world
                .get(child)
                .is_some_and(|child| child.class() == ClassName::SurfaceAppearance)
        }) || part
            .property("MaterialVariant")
            .and_then(Value::as_str)
            .is_some_and(|variant| !variant.is_empty())
            || part.property("Water") == Some(&Value::Bool(true));
        if dressed {
            continue;
        }
        let material = part.property("Material").and_then(Value::as_material);
        if matches!(
            material,
            Some(Material::Neon | Material::Glass | Material::Metal)
        ) {
            continue;
        }
        if part
            .property("Transparency")
            .and_then(Value::as_number)
            .is_some_and(|t| t >= 0.5)
        {
            continue;
        }
        let Some(color) = part.property("Color").and_then(Value::as_color3) else {
            continue;
        };
        let Color3 { r, g, b } = color;
        let linear = [r, g, b].map(axcenity_assets::srgb_to_linear);
        if let Some(problem) = albedo_problem(linear) {
            parts += 1;
            example.get_or_insert_with(|| {
                tr_args(
                    "{part} is {problem}.",
                    &[
                        (
                            "part",
                            &world
                                .full_name(id)
                                .unwrap_or_else(|| tr("A part").to_owned()),
                        ),
                        ("problem", &problem),
                    ],
                )
            });
            if instances.len() < 5_000 {
                instances.push(id);
            }
        }
    }
    if models == 0 && parts == 0 {
        return Vec::new();
    }
    if parts > 0 {
        evidence.push(tr_args(
            "With a colour outside what natural surfaces have: {parts}. {example}",
            &[
                (
                    "parts",
                    &count(parts, tr_key("1 part"), tr_key("{count} parts")),
                ),
                ("example", &example.unwrap_or_default()),
            ],
        ));
    }
    let mut what = Vec::new();
    if models > 0 {
        what.push(count(models, tr_key("1 model"), tr_key("{count} models")));
    }
    if parts > 0 {
        what.push(count(parts, tr_key("1 part"), tr_key("{count} parts")));
    }
    vec![Finding {
        rule: Rule::LookAlbedo,
        basis: Basis::Look,
        severity: Severity::Medium,
        title: tr_args(
            "{what} with colours too bright, dark or saturated",
            &[("what", &what.join(tr(" and ")))],
        ),
        evidence,
        advice: tr_args(
            "Real non-metal surfaces reflect between about {darkest} and {brightest} of 255 \
             of the light (sRGB brightness), and few are fully saturated. Outside that, light \
             bounces and shades wrongly, so a surface looks painted or glows. Tone the base \
             colour (or its texture) into that range; for a glow, use emission instead.",
            &[
                ("darkest", &format!("{ALBEDO_DARKEST:.0}")),
                ("brightest", &format!("{ALBEDO_BRIGHTEST:.0}")),
            ],
        ),
        estimate: None,
        instances,
        fix: None,
    }]
}

fn roughness(placed: &[Placed]) -> Vec<Finding> {
    let mut textured = 0;
    let mut flat: Vec<(&Placed, Vec<&str>)> = Vec::new();
    for model in placed {
        let mut names = Vec::new();
        for material in &model.report.materials {
            if !material.textured || material.see_through || material.special {
                continue;
            }
            textured += 1;
            if !material.roughness_map {
                names.push(material.name.as_str());
            }
        }
        if !names.is_empty() {
            flat.push((model, names));
        }
    }
    let flat_count: usize = flat.iter().map(|(_, names)| names.len()).sum();
    if flat_count < FLAT_ROUGHNESS_MATERIALS || flat_count * 2 < textured {
        return Vec::new();
    }
    let evidence = std::iter::once(tr_args(
        "{flat} of the {textured} textured materials in the world have no roughness map: \
         each is equally shiny all over.",
        &[
            ("flat", &thousands(flat_count as u64)),
            ("textured", &thousands(textured as u64)),
        ],
    ))
    .chain(flat.iter().take(MOST_LISTED).map(|(model, names)| {
        let names: Vec<&str> = names
            .iter()
            .map(|name| {
                if name.is_empty() {
                    tr("its material")
                } else {
                    name
                }
            })
            .collect();
        format!("{}: {}.", model.name, names.join(", "))
    }))
    .collect();
    vec![Finding {
        rule: Rule::LookRoughness,
        basis: Basis::Look,
        severity: Severity::Low,
        title: tr_args(
            "{materials} with one roughness everywhere",
            &[(
                "materials",
                &count(
                    flat_count,
                    tr_key("1 material"),
                    tr_key("{count} materials"),
                ),
            )],
        ),
        evidence,
        advice: tr(
            "Real surfaces are rougher in some places than others (worn edges, dust, wet \
             patches), and that variation is much of what makes them read as real up close. \
             Give these materials a roughness map, or pack one into the texture set.",
        )
        .to_owned(),
        estimate: None,
        instances: flat
            .iter()
            .flat_map(|(model, _)| model.parts.iter().copied())
            .collect(),
        fix: None,
    }]
}

fn number(world: &World, id: InstanceId, name: &str) -> Option<f64> {
    world
        .get(id)?
        .property(name)
        .and_then(Value::as_number)
        .filter(|value| value.is_finite())
}

fn sun_and_sky(inputs: &LookInputs) -> Vec<Finding> {
    let world = inputs.world;
    let lighting_id = world.lighting();
    let Some(lighting) = world.get(lighting_id) else {
        return Vec::new();
    };
    // A Geographic sun is set by its date and place, which a sky picture's
    // sun can't give back: only the Simple one is checked and moved.
    if matches!(lighting.property("SunMode"), Some(Value::EnumItem(item)) if item.item != "Simple")
    {
        return Vec::new();
    }
    let Some(path) = lighting
        .property("SkyImage")
        .and_then(Value::as_str)
        .filter(|path| !path.is_empty())
    else {
        return Vec::new();
    };
    let Some(sky_sun) = (inputs.sky_image)(path).and_then(|sky| sky.sun_direction()) else {
        return Vec::new();
    };
    let time = number(world, lighting_id, "ClockTime").unwrap_or(axcenity_core::DEFAULT_CLOCK_TIME);
    let latitude =
        number(world, lighting_id, "GeographicLatitude").unwrap_or(axcenity_core::DEFAULT_LATITUDE);
    let sun = axcenity_core::sun::sun_direction(time, latitude);
    let sky_sun = sky_sun.map(f64::from);
    let cos: f64 = sun.iter().zip(sky_sun).map(|(a, b)| a * b).sum();
    let degrees = cos.clamp(-1.0, 1.0).acos().to_degrees();
    if degrees <= SUN_SKY_DEGREES {
        return Vec::new();
    }
    let up = |direction: [f64; 3]| direction[1].clamp(-1.0, 1.0).asin().to_degrees();
    let mut evidence = vec![
        tr_args(
            "The sky picture's sun is {sky}° up; ClockTime {time} and GeographicLatitude \
             {latitude} put the world's sun (which casts the shadows) {sun}° up.",
            &[
                ("sky", &format!("{:.0}", up(sky_sun))),
                ("time", &format!("{time:.2}")),
                ("latitude", &format!("{latitude:.1}")),
                ("sun", &format!("{:.0}", up(sun))),
            ],
        ),
        tr_args(
            "They are {degrees}° apart.",
            &[("degrees", &format!("{degrees:.0}"))],
        ),
    ];
    let fix = axcenity_core::sun::time_of_day_for(sky_sun).map(|(new_time, new_latitude)| {
        let new_time = (new_time * 100.0).round() / 100.0;
        let new_latitude = (new_latitude * 100.0).round() / 100.0;
        evidence.push(tr_args(
            "ClockTime {time} and GeographicLatitude {latitude} put it where the picture's \
             sun is.",
            &[
                ("time", &format!("{new_time:.2}")),
                ("latitude", &format!("{new_latitude:.2}")),
            ],
        ));
        Fix {
            label: tr("Move the sun to the sky picture's sun").to_owned(),
            caution: tr(
                "Changes the look: shadows and sunlight turn to where the picture's sun is. A \
                 script that sets ClockTime will move it again.",
            )
            .to_owned(),
            changes: [
                ("ClockTime", time, new_time),
                ("GeographicLatitude", latitude, new_latitude),
            ]
            .into_iter()
            .filter_map(|(property, _, after)| {
                let before = lighting.property(property)?.clone();
                Some(Change {
                    id: lighting_id,
                    property,
                    before,
                    after: Value::Number(after),
                })
            })
            .collect(),
        }
    });
    vec![Finding {
        rule: Rule::LookSunSky,
        basis: Basis::Look,
        severity: Severity::High,
        title: tr_args(
            "The sun is {degrees}° from the sky picture's sun",
            &[("degrees", &format!("{degrees:.0}"))],
        ),
        evidence,
        advice: tr(
            "With a sky picture, the sun that lights the world and casts its shadows is still \
             set by ClockTime and GeographicLatitude. Put it where the picture's sun is, or \
             the light comes from one way and the bright sky from another.",
        )
        .to_owned(),
        estimate: None,
        instances: vec![lighting_id],
        fix,
    }]
}

fn exposure(world: &World) -> Vec<Finding> {
    let id = world.lighting();
    let Some(lighting) = world.get(id) else {
        return Vec::new();
    };
    let on = |name| lighting.property(name) == Some(&Value::Bool(true));
    if on("AutoExposure") || !on("PostProcessingEnabled") {
        return Vec::new();
    }
    let exposure = number(world, id, "Exposure").unwrap_or(1.0);
    let volumes = world
        .all_below(world.workspace(), |class| {
            class == ClassName::ExposureEffect
        })
        .len();
    let mut caution = tr(
        "Changes the look: the picture brightens in the dark and darkens in bright light, as \
         a camera does. Set ExposureCompensation, MinExposure and MaxExposure on Lighting to \
         keep a dark scene dark.",
    )
    .to_owned();
    if volumes > 0 {
        caution.push(' ');
        caution.push_str(&tr_args(
            "ExposureEffects in GraphicsVolumes stop applying while it's on: {count}.",
            &[("count", &thousands(volumes as u64))],
        ));
    }
    vec![Finding {
        rule: Rule::LookExposure,
        basis: Basis::Look,
        severity: Severity::Low,
        title: tr("Exposure is set by hand").to_owned(),
        evidence: vec![tr_args(
            "Lighting's AutoExposure is off, so the picture keeps Exposure {exposure} \
             everywhere: as bright in a dark room as in the open sun.",
            &[("exposure", &format!("{exposure:.2}"))],
        )],
        advice: tr(
            "Turn on AutoExposure, so moving between bright and dark places adapts as an eye \
             or a camera does. Its limits keep the look within a range.",
        )
        .to_owned(),
        estimate: None,
        instances: vec![id],
        fix: Some(Fix {
            label: tr("Turn on AutoExposure").to_owned(),
            caution,
            changes: vec![Change {
                id,
                property: "AutoExposure",
                before: Value::Bool(false),
                after: Value::Bool(true),
            }],
        }),
    }]
}

fn grading(world: &World) -> Vec<Finding> {
    let graded = |class: ClassName| class == ClassName::ColorCorrectionEffect;
    let lighting = world.lighting();
    if !world.all_below(lighting, graded).is_empty()
        || !world
            .all_below(world.workspace(), |class| {
                class == ClassName::GraphicsVolume
            })
            .is_empty()
    {
        return Vec::new();
    }
    vec![Finding {
        rule: Rule::LookGrading,
        basis: Basis::Look,
        severity: Severity::Low,
        title: tr("No colour grading").to_owned(),
        evidence: vec![
            tr("Lighting has no ColorCorrectionEffect and the world has no GraphicsVolume.")
                .to_owned(),
        ],
        advice: tr(
            "A ColorCorrectionEffect in Lighting sets the picture's overall tint, contrast and \
             saturation (a film's grade), and GraphicsVolumes change them by area: cooler in \
             shade, warmer by a fire, hazier in a valley. Keep it subtle.",
        )
        .to_owned(),
        estimate: None,
        instances: vec![lighting],
        fix: None,
    }]
}
