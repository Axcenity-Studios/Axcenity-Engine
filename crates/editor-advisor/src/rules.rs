//! The Advisor's rules, one function each. A rule reports what it saw with
//! its numbers and never a gain it didn't measure; its thresholds are the
//! constants below, also listed in `docs/editor/performance-advisor.md`.

use std::collections::BTreeMap;
use std::time::Duration;

use axcenity_assets::{LodReport, LodWarning};
use axcenity_core::streaming::{LARGE_UNIT, Partition, Settings};
use axcenity_core::{ClassName, InstanceId, Value, World};

use axcenity_locale::{tr, tr_args, tr_key};

use crate::watch::StillReport;
use crate::{
    Basis, Change, Finding, Fix, Frame, Rule, Scripts, Severity, count, megabytes, millis,
    thousands,
};

/// Draw calls in one frame above which recording them shows on the CPU on
/// most computers, and above which it's usually the CPU's biggest cost.
pub const DRAW_CALLS_MANY: u32 = 2_000;
pub const DRAW_CALLS_HIGH: u32 = 5_000;
/// A script's single run this long holds up a frame at 60 frames a second
/// by half or more.
pub const HITCH_MS: f64 = 8.0;
/// A run this long misses two frames at 60 frames a second.
const HITCH_HIGH_MS: f64 = 33.0;
/// A model whose pieces without simpler copies add up to this many
/// triangles (or whose simplest level still has this many) is listed.
pub const LOD_TRIANGLES: usize = 10_000;
/// More lamps casting shadows than this are worth a look.
pub const SHADOW_LAMPS: usize = 8;
/// A lamp reaching this far or less, in units, lights a small space, where
/// its shadows are the least seen.
pub const SHORT_REACH: f64 = 8.0;
/// A world with more BaseParts than this in the Workspace is big enough
/// for streaming to matter.
pub const STREAMING_PARTS: usize = 20_000;

/// How many models, scripts and units a rule lists at most.
const MOST_LISTED: usize = 8;

pub(crate) fn draw_calls(frame: &Frame) -> Vec<Finding> {
    let stats = &frame.stats;
    let mut findings = Vec::new();
    let shadow_draws = stats.cascade_draws.iter().sum::<u32>() + stats.lamp_shadow_draws;
    let cpu: Duration = stats.cpu_times.iter().sum();
    let when = tr(if frame.playing {
        tr_key("in Play")
    } else {
        tr_key("while editing")
    });
    if stats.draw_calls > DRAW_CALLS_MANY {
        let mut evidence = vec![
            tr_args(
                "The viewport's last frame {when} ({width}×{height}) made {draws} draw calls.",
                &[
                    ("when", &when),
                    ("width", &frame.size.0),
                    ("height", &frame.size.1),
                    ("draws", &thousands(u64::from(stats.draw_calls))),
                ],
            ),
            tr_args(
                "Of them: {scene} for the scene ({items} items in view), {prepass} for the \
                 depth prepass, {shadows} for shadows.",
                &[
                    ("scene", &thousands(u64::from(stats.batches))),
                    ("items", &thousands(u64::from(stats.items_drawn))),
                    ("prepass", &thousands(u64::from(stats.prepass_draws))),
                    ("shadows", &thousands(u64::from(shadow_draws))),
                ],
            ),
            tr_args(
                "Recording the frame took {time} on the CPU.",
                &[("time", &millis(cpu))],
            ),
        ];
        if let Some(gpu) = stats.gpu_time {
            evidence.push(tr_args("The GPU took {time}.", &[("time", &millis(gpu))]));
        }
        findings.push(Finding {
            rule: Rule::DrawCalls,
            basis: Basis::Measured,
            severity: if stats.draw_calls > DRAW_CALLS_HIGH {
                Severity::High
            } else {
                Severity::Medium
            },
            title: tr_args(
                "{draws} draw calls in the last frame",
                &[("draws", &thousands(u64::from(stats.draw_calls)))],
            ),
            evidence,
            advice: tr(
                "Objects that share a mesh and a material draw together, so reuse meshes \
                 and materials, group small parts that never move as one mesh (Group as \
                 Mesh), and let far objects use levels of detail.",
            )
            .to_owned(),
            estimate: None,
            instances: Vec::new(),
            fix: None,
        });
    }
    if stats.draw_calls > DRAW_CALLS_MANY / 2 && shadow_draws * 2 > stats.draw_calls {
        let cascades = stats
            .cascade_draws
            .iter()
            .map(|draws| thousands(u64::from(*draws)))
            .collect::<Vec<_>>()
            .join(", ");
        findings.push(Finding {
            rule: Rule::ShadowDraws,
            basis: Basis::Measured,
            severity: Severity::Medium,
            title: tr_args(
                "Shadows made {shadows} of the last frame's {draws} draw calls",
                &[
                    ("shadows", &thousands(u64::from(shadow_draws))),
                    ("draws", &thousands(u64::from(stats.draw_calls))),
                ],
            ),
            evidence: vec![
                tr_args(
                    "The sun's cascades, nearest first: {cascades}.",
                    &[("cascades", &cascades)],
                ),
                tr_args(
                    "Lamps' shadow views: {draws} draws, {kept} views kept from earlier frames.",
                    &[
                        ("draws", &thousands(u64::from(stats.lamp_shadow_draws))),
                        ("kept", &thousands(u64::from(stats.lamp_views_kept))),
                    ],
                ),
            ],
            advice: tr(
                "Turn off CastShadow on small or far objects whose shadows aren't seen, \
                 turn off Shadows on lamps that don't need them, or try a lower Shadow \
                 quality in the graphics settings.",
            )
            .to_owned(),
            estimate: None,
            instances: Vec::new(),
            fix: None,
        });
    }
    findings
}

pub(crate) fn memory(frame: &Frame) -> Vec<Finding> {
    let stats = &frame.stats;
    let mut findings = Vec::new();
    let freed = (stats.freed_for_budget > 0).then(|| {
        tr_args(
            "Sent away from the graphics card to fit the budgets since the settings last \
             changed: {things}. Each is sent again when next seen, which can stall a frame.",
            &[(
                "things",
                &count(
                    stats.freed_for_budget as usize,
                    tr_key("1 mesh or texture"),
                    tr_key("{count} meshes and textures"),
                ),
            )],
        )
    });
    if frame.texture_budget > 0 && stats.texture_bytes_wanted > frame.texture_budget {
        let mut evidence = vec![
            tr_args(
                "Textures in the last frame take {wanted} MB at full size; the texture memory \
                 budget is {budget} MB.",
                &[
                    ("wanted", &megabytes(stats.texture_bytes_wanted)),
                    ("budget", &megabytes(frame.texture_budget)),
                ],
            ),
            tr_args(
                "{held} MB are on the graphics card now, the least recently seen at lower \
                 detail.",
                &[("held", &megabytes(stats.texture_bytes))],
            ),
        ];
        evidence.extend(freed.clone());
        findings.push(Finding {
            rule: Rule::TextureMemory,
            basis: Basis::Measured,
            severity: if stats.texture_bytes_wanted > frame.texture_budget * 3 / 2 {
                Severity::High
            } else {
                Severity::Medium
            },
            title: tr("Textures don't fit their memory budget").to_owned(),
            evidence,
            advice: tr(
                "Use textures no bigger than they're seen at (2048 pixels is plenty for \
                 most props), share texture sets between materials, or raise Texture \
                 memory in the graphics settings if the card has room.",
            )
            .to_owned(),
            estimate: None,
            instances: Vec::new(),
            fix: None,
        });
    }
    if frame.mesh_budget > 0 && stats.mesh_bytes > frame.mesh_budget {
        let mut evidence = vec![tr_args(
            "Meshes in the last frame take {used} MB; their budget is {budget} MB (half of \
             Texture memory).",
            &[
                ("used", &megabytes(stats.mesh_bytes)),
                ("budget", &megabytes(frame.mesh_budget)),
            ],
        )];
        evidence.extend(freed);
        findings.push(Finding {
            rule: Rule::MeshMemory,
            basis: Basis::Measured,
            severity: Severity::Medium,
            title: tr("Meshes don't fit their memory budget").to_owned(),
            evidence,
            advice: tr(
                "Simplify the densest models, or raise Texture memory in the graphics \
                 settings if the card has room.",
            )
            .to_owned(),
            estimate: None,
            instances: Vec::new(),
            fix: None,
        });
    }
    findings
}

pub(crate) fn scripts(scripts: &Scripts) -> Vec<Finding> {
    let mut findings = Vec::new();
    let side = |client: bool| {
        tr(if client {
            tr_key("client")
        } else {
            tr_key("server")
        })
    };
    let hitches: Vec<_> = scripts
        .rows
        .iter()
        .filter(|row| row.longest.as_secs_f64() * 1000.0 >= HITCH_MS)
        .take(MOST_LISTED)
        .collect();
    if let Some(worst) = hitches.iter().map(|row| row.longest).max() {
        let evidence = hitches
            .iter()
            .map(|row| {
                tr_args(
                    "{what} ({calls}, {path}:{line}) ran for up to {longest} at once, {time} \
                     on the {side}.",
                    &[
                        ("what", &row.what),
                        (
                            "calls",
                            &count(
                                row.calls as usize,
                                tr_key("1 call"),
                                tr_key("{count} calls"),
                            ),
                        ),
                        ("path", &row.path),
                        ("line", &row.line),
                        ("longest", &millis(row.longest)),
                        ("time", &millis(row.time)),
                        ("side", &side(row.client)),
                    ],
                )
            })
            .collect();
        findings.push(Finding {
            rule: Rule::ScriptHitch,
            basis: Basis::Measured,
            severity: if worst.as_secs_f64() * 1000.0 >= HITCH_HIGH_MS {
                Severity::High
            } else {
                Severity::Medium
            },
            title: tr_args(
                "A script ran for {time} without yielding in the last recording",
                &[("time", &millis(worst))],
            ),
            evidence,
            advice: tr(
                "Split long work over frames with task.wait(), keep loops out of event \
                 handlers that fire often, and do heavy setup once before Play needs it.",
            )
            .to_owned(),
            estimate: None,
            instances: Vec::new(),
            fix: None,
        });
    }
    let total = scripts.total.as_secs_f64();
    let costly: Vec<_> = scripts
        .rows
        .iter()
        .filter(|row| total > 0.0 && row.time.as_secs_f64() / total >= 0.25)
        .filter(|row| row.time >= Duration::from_millis(50))
        .take(3)
        .collect();
    if !costly.is_empty() {
        let evidence = costly
            .iter()
            .map(|row| {
                tr_args(
                    "{what} ({path}:{line}): {time} of the {total} scripts took while \
                     recording ({share}%), {calls}.",
                    &[
                        ("what", &row.what),
                        ("path", &row.path),
                        ("line", &row.line),
                        ("time", &millis(row.time)),
                        ("total", &millis(scripts.total)),
                        (
                            "share",
                            &format!("{:.0}", row.time.as_secs_f64() / total * 100.0),
                        ),
                        (
                            "calls",
                            &count(
                                row.calls as usize,
                                tr_key("1 call"),
                                tr_key("{count} calls"),
                            ),
                        ),
                    ],
                )
            })
            .collect();
        findings.push(Finding {
            rule: Rule::CostlyScripts,
            basis: Basis::Measured,
            severity: Severity::Low,
            title: tr_args(
                "{what} take most of the scripts' time",
                &[("what", &costly[0].what)],
            ),
            evidence,
            advice: tr(
                "Open the Profiler's Scripts tab, Functions view, to see which lines of \
                 them take the time.",
            )
            .to_owned(),
            estimate: None,
            instances: Vec::new(),
            fix: None,
        });
    }
    findings
}

pub(crate) fn still_parts(world: &World, still: &StillReport) -> Vec<Finding> {
    // Only what's still unanchored and unchanged in the edited world.
    let anchored = Value::Bool(false);
    let assemblies: Vec<&Vec<InstanceId>> = still
        .assemblies
        .iter()
        .filter(|members| {
            members.iter().all(|&id| {
                world
                    .get(id)
                    .is_some_and(|part| part.property("Anchored") == Some(&anchored))
            })
        })
        .collect();
    let parts: Vec<InstanceId> = assemblies.iter().flat_map(|m| m.iter().copied()).collect();
    if parts.is_empty() {
        return Vec::new();
    }
    let changes = parts
        .iter()
        .map(|&id| Change {
            id,
            property: "Anchored",
            before: Value::Bool(false),
            after: Value::Bool(true),
        })
        .collect();
    vec![Finding {
        rule: Rule::StillParts,
        basis: Basis::Measured,
        severity: if parts.len() >= 500 {
            Severity::Medium
        } else {
            Severity::Low
        },
        title: tr_args(
            "Never moved in the last Play test: {parts}",
            &[(
                "parts",
                &count(
                    parts.len(),
                    tr_key("1 unanchored part"),
                    tr_key("{count} unanchored parts"),
                ),
            )],
        ),
        evidence: vec![
            tr_args(
                "Watched {parts} for {seconds} s of Play. Moved less than 0.05 units and 1 \
                 degree the whole time: {assemblies}.",
                &[
                    (
                        "parts",
                        &count(
                            still.watched,
                            tr_key("1 unanchored part"),
                            tr_key("{count} unanchored parts"),
                        ),
                    ),
                    ("seconds", &format!("{:.0}", still.seconds)),
                    (
                        "assemblies",
                        &count(
                            assemblies.len(),
                            tr_key("1 assembly"),
                            tr_key("{count} assemblies"),
                        ),
                    ),
                ],
            ),
            tr(
                "Left out: characters, Tools, seats, and parts with scripts, prompts, click \
                 detectors, joints or movers.",
            )
            .to_owned(),
        ],
        advice: tr(
            "Anchor what should never fall, roll or be pushed: physics then never wakes or \
             moves it.",
        )
        .to_owned(),
        estimate: None,
        instances: parts.clone(),
        fix: Some(Fix {
            label: tr_args(
                "Anchor {parts}",
                &[(
                    "parts",
                    &count(parts.len(), tr_key("1 part"), tr_key("{count} parts")),
                )],
            ),
            caution: tr(
                "Anchored parts never fall, roll or get pushed. Check that nothing in the \
                 game should move them later: an explosion, a script, a player bumping into \
                 them.",
            )
            .to_owned(),
            changes,
        }),
    }]
}

/// The models without simpler copies, and how many used models aren't
/// loaded yet.
pub(crate) fn missing_lods(
    world: &World,
    models: &dyn Fn(&str) -> Option<LodReport>,
) -> (Vec<Finding>, usize) {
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
    let mut heavy = Vec::new();
    for (mesh, parts) in uses {
        let Some(report) = models(&mesh) else {
            loading += 1;
            continue;
        };
        let mut without = 0;
        let mut at_distance = 0;
        for warning in &report.warnings {
            match warning {
                LodWarning::Missing { triangles, .. } => without += triangles,
                LodWarning::HeavyAtDistance { triangles } => at_distance = *triangles,
                _ => {}
            }
        }
        if without >= LOD_TRIANGLES || at_distance >= LOD_TRIANGLES {
            let full = report.triangles_at(0);
            heavy.push((mesh, parts, full, without, at_distance));
        }
    }
    // The most triangles drawn in all first.
    heavy.sort_by_key(|(_, parts, full, ..)| std::cmp::Reverse(full * parts.len()));
    let findings = heavy
        .into_iter()
        .take(MOST_LISTED)
        .map(|(mesh, parts, full, without, at_distance)| {
            let name = mesh.rsplit('/').next().unwrap_or(&mesh).to_owned();
            let copies = parts.len();
            let mut evidence = vec![tr_args(
                "{name} has {triangles} triangles and is placed {times} ({all} triangles in \
                 all).",
                &[
                    ("name", &name),
                    ("triangles", &thousands(full as u64)),
                    (
                        "times",
                        &count(copies, tr_key("once"), tr_key("{count} times")),
                    ),
                    ("all", &thousands((full * copies) as u64)),
                ],
            )];
            if without > 0 {
                evidence.push(tr_args(
                    "{triangles} of its triangles have no simpler copy, so they're drawn \
                     whole however far away (often leaf cards, which can't be simplified by \
                     collapsing edges).",
                    &[("triangles", &thousands(without as u64))],
                ));
            }
            if at_distance > 0 {
                evidence.push(tr_args(
                    "Its simplest level still has {triangles} triangles, drawn and shadowed \
                     far away.",
                    &[("triangles", &thousands(at_distance as u64))],
                ));
            }
            Finding {
                rule: Rule::MissingLods,
                basis: Basis::Heuristic,
                severity: if full * copies >= 1_000_000 {
                    Severity::High
                } else {
                    Severity::Medium
                },
                title: tr_args(
                    "{name}: {triangles} triangles without simpler copies",
                    &[
                        ("name", &name),
                        ("triangles", &thousands(without.max(at_distance) as u64)),
                    ],
                ),
                evidence,
                advice: tr(
                    "Open it in the LOD Inspector to see its levels. Add simpler copies \
                     (_LOD1, _LOD2 meshes) or a far stand-in (_PROXY) in the model, or lower \
                     the triangle count of its leaves.",
                )
                .to_owned(),
                estimate: None,
                instances: parts,
                fix: None,
            }
        })
        .collect();
    (findings, loading)
}

pub(crate) fn shadow_lamps(world: &World, frame: Option<&Frame>) -> Vec<Finding> {
    let on = Value::Bool(true);
    let lamps: Vec<(InstanceId, f64)> = world
        .all_below(world.workspace(), ClassName::is_light)
        .into_iter()
        .filter(|&id| !axcenity_core::csg::out_of_world(world, id))
        .filter_map(|id| {
            let lamp = world.get(id)?;
            let lit =
                lamp.property("Enabled") == Some(&on) && lamp.property("Shadows") == Some(&on);
            lit.then(|| (id, lamp.property("Range").and_then(Value::as_number)))
                .map(|(id, range)| (id, range.unwrap_or(f64::MAX)))
        })
        .collect();
    if lamps.len() <= SHADOW_LAMPS {
        return Vec::new();
    }
    let short: Vec<InstanceId> = lamps
        .iter()
        .filter(|(_, range)| *range <= SHORT_REACH)
        .map(|(id, _)| *id)
        .collect();
    let mut evidence = vec![
        tr_args(
            "Lamps casting shadows: {lamps}. Each draws the objects around it again into its \
             own shadow views when anything near it moves.",
            &[("lamps", &thousands(lamps.len() as u64))],
        ),
        tr_args(
            "{short} of them reach {reach} units or less.",
            &[
                ("short", &thousands(short.len() as u64)),
                ("reach", &format!("{SHORT_REACH:.0}")),
            ],
        ),
    ];
    if let Some(frame) = frame {
        evidence.push(tr_args(
            "The last frame drew {draws} lamp shadow draws and kept {kept} lamp shadow views \
             from earlier frames.",
            &[
                (
                    "draws",
                    &thousands(u64::from(frame.stats.lamp_shadow_draws)),
                ),
                ("kept", &thousands(u64::from(frame.stats.lamp_views_kept))),
            ],
        ));
    }
    let fix = (!short.is_empty()).then(|| Fix {
        label: tr_args(
            "Turn off shadows on {lamps}",
            &[(
                "lamps",
                &count(
                    short.len(),
                    tr_key("1 short-reach lamp"),
                    tr_key("{count} short-reach lamps"),
                ),
            )],
        ),
        caution: tr(
            "Changes the look: light from these lamps will pass through walls and objects \
             nearby.",
        )
        .to_owned(),
        changes: short
            .iter()
            .map(|&id| Change {
                id,
                property: "Shadows",
                before: Value::Bool(true),
                after: Value::Bool(false),
            })
            .collect(),
    });
    vec![Finding {
        rule: Rule::ShadowLamps,
        basis: Basis::Heuristic,
        severity: if lamps.len() > SHADOW_LAMPS * 3 {
            Severity::High
        } else {
            Severity::Medium
        },
        title: tr_args(
            "{lamps} lamps cast shadows",
            &[("lamps", &thousands(lamps.len() as u64))],
        ),
        evidence,
        advice: tr(
            "Keep shadows for the lamps the player sees them from: a few big ones. Small fill \
             lamps rarely need them.",
        )
        .to_owned(),
        estimate: None,
        instances: lamps.iter().map(|(id, _)| *id).collect(),
        fix,
    }]
}

pub(crate) fn streaming(world: &World) -> Vec<Finding> {
    if Settings::of(world).is_none() {
        let parts = world
            .all_below(world.workspace(), ClassName::is_base_part)
            .len();
        if parts <= STREAMING_PARTS {
            return Vec::new();
        }
        return vec![Finding {
            rule: Rule::StreamingOff,
            basis: Basis::Heuristic,
            severity: Severity::Medium,
            title: tr_args(
                "{parts} parts in the World and streaming is off",
                &[("parts", &thousands(parts as u64))],
            ),
            evidence: vec![tr_args(
                "With StreamingEnabled off, every player loads all {parts} parts when they \
                 join, and the server sends each one.",
                &[("parts", &thousands(parts as u64))],
            )],
            advice: tr(
                "Turn on StreamingEnabled on the World, so players get only what's near them. \
                 Scripts on clients then wait for parts with WaitForChild.",
            )
            .to_owned(),
            estimate: None,
            instances: vec![world.workspace()],
            fix: None,
        }];
    }
    let partition = Partition::new(world);
    let mut large: Vec<_> = partition
        .units()
        .iter()
        .filter(|unit| unit.members.len() > LARGE_UNIT)
        .collect();
    large.sort_by_key(|unit| std::cmp::Reverse(unit.members.len()));
    large
        .into_iter()
        .take(MOST_LISTED)
        .map(|unit| {
            let name = world
                .full_name(unit.root)
                .unwrap_or_else(|| tr("A Model").to_owned());
            Finding {
                rule: Rule::LargeUnit,
                basis: Basis::Heuristic,
                severity: Severity::Medium,
                title: tr_args(
                    "{name} streams as one piece of {count} Instances",
                    &[
                        ("name", &name),
                        ("count", &thousands(unit.members.len() as u64)),
                    ],
                ),
                evidence: vec![tr_args(
                    "Streaming loads and unloads it all at once: {count} Instances in one go \
                     when a player comes near (more than {most} is worth splitting).",
                    &[
                        ("count", &thousands(unit.members.len() as u64)),
                        ("most", &thousands(LARGE_UNIT as u64)),
                    ],
                )],
                advice: tr(
                    "Put its parts in Models or Folders by area, so each streams on its own.",
                )
                .to_owned(),
                estimate: None,
                instances: vec![unit.root],
                fix: None,
            }
        })
        .collect()
}
