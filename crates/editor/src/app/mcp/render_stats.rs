//! `render_stats`: what drawing the editor's viewport costs, from its last
//! frame: CPU and GPU time, each GPU pass, draws, triangles, culling,
//! levels of detail and GPU memory, and the Profiler's readings of the
//! game playing (or the last Play). Only the open editor draws frames;
//! without the window there's nothing to measure (`docs/editor/mcp.md`).
//! With `ids`, also each MeshPart's level of detail: the one drawn, the one
//! its size picks, and each level's triangles (weapons POC E7), which work
//! without the window too.

use std::time::Instant;

use axcenity_assets::LodReport;
use axcenity_core::{ClassName, InstanceId};
use axcenity_mcp::{Args, Class, Code, Outcome, Profile, ToolError, ToolSpec};
use axcenity_render::LOD_SCREEN_SIZES;

use super::refs::{path, resolve};
use super::{Host, IDS};
use crate::profiler::RenderCost;

pub const SPEC: ToolSpec = ToolSpec {
    name: "render_stats",
    title: "Rendering stats",
    summary: "Frame, GPU pass and draw numbers and GPU memory from the open editor's viewport; \
              with ids, each MeshPart's level of detail and triangles.",
    profile: Profile::Full,
    class: Class::Read,
    idempotent: true,
    params: &[IDS],
};

/// The most MeshParts one call lists.
const MAX_PARTS: usize = 50;

/// The viewport's last frame, as the editor keeps it for this tool.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LastDrawn {
    pub cost: RenderCost,
    pub at: Instant,
    /// The viewport's size in pixels.
    pub size: (u32, u32),
    pub playing: bool,
}

pub fn call(host: &mut Host, args: &Args) -> Outcome {
    let parts = match args.strings("ids") {
        Some(names) if !names.is_empty() => Some(levels(host, &names)?),
        _ => None,
    };
    let app = &host.app;
    let Some(drawn) = app.last_drawn else {
        if let Some(parts) = parts {
            return Ok(format!(
                "{parts}\n(no frames are drawn without the editor window, so the drawn \
                 levels aren't known; the levels sizes pick are)"
            ));
        }
        return Err(ToolError::new(
            Code::Unsupported,
            "no frames are drawn: this server runs without the editor window",
        )
        .with_fix(
            "turn on Settings > AI connections in the editor and restart this server; \
             game_run reports script frame times",
        ));
    };
    let ms = |time: std::time::Duration| time.as_secs_f64() * 1000.0;
    let age = drawn.at.elapsed().as_secs_f64();
    let mut text = format!(
        "viewport {}×{} · {} · last frame {} ago · CPU {:.2} ms · GPU {} · {} lights",
        drawn.size.0,
        drawn.size.1,
        if drawn.playing { "playing" } else { "editing" },
        if age < 1.0 {
            format!("{:.0} ms", age * 1000.0)
        } else {
            format!("{age:.0} s")
        },
        ms(drawn.cost.cpu),
        drawn.cost.stats.gpu_time.map_or_else(
            || "not timed".to_owned(),
            |gpu| format!("{:.2} ms", ms(gpu))
        ),
        drawn.cost.lights
    );
    text.push_str(&format!(
        "\ngraphics {}{}",
        app.graphics.quality.label(),
        app.adapter
            .as_deref()
            .map_or_else(String::new, |gpu| format!(" · {gpu}"))
    ));
    for line in axcenity_ui::render_lines(&drawn.cost.stats) {
        text.push('\n');
        text.push_str(&line);
    }
    if let Some(readout) = app.profiler.readout() {
        text.push_str(&format!(
            "\n{}: 1% low {:.0} fps · CPU {:.2} ms · GPU {} · {}",
            if app.profiler.is_live() {
                "Play"
            } else {
                "last Play"
            },
            readout.low_fps,
            readout.cpu_ms,
            readout
                .gpu_ms
                .map_or_else(|| "not timed".to_owned(), |gpu| format!("{gpu:.2} ms")),
            readout.bound
        ));
    }
    if age > 2.0 {
        text.push_str(
            "\n(the window is idle, so this is an older frame; an idle editor doesn't redraw)",
        );
    }
    if let Some(parts) = parts {
        text.push('\n');
        text.push_str(&parts);
    }
    Ok(text)
}

/// One line per MeshPart of `names` (a Model or folder stands for the
/// MeshParts in it): its level of detail seen from the viewport's camera.
fn levels(host: &Host, names: &[&str]) -> Result<String, ToolError> {
    let app = &host.app;
    let world = crate::app::shown(&app.world, &app.play);
    let mut parts: Vec<InstanceId> = Vec::new();
    let mut lines = Vec::new();
    for name in names {
        let id = resolve(world, name)?;
        let before = parts.len();
        parts.extend(
            std::iter::once(id)
                .chain(world.descendants_iter(id))
                .filter(|&each| {
                    world
                        .get(each)
                        .is_some_and(|instance| instance.class() == ClassName::MeshPart)
                }),
        );
        if parts.len() == before {
            lines.push(format!("{}: no MeshParts", path(world, id)));
        }
    }
    parts.dedup();
    if parts.len() > MAX_PARTS {
        return Err(ToolError::new(
            Code::TooLarge,
            format!(
                "{} MeshParts asked for; at most {MAX_PARTS} at a time",
                parts.len()
            ),
        )
        .with_fix("name the MeshParts, or a smaller Model"));
    }
    let camera = app.viewport.render_camera();
    for id in parts {
        let Some(seen) = crate::lod_inspector::inspect(world, &app.assets, id, camera, |item| {
            app.viewport.lod_level_of(item)
        }) else {
            continue;
        };
        // The inspector only reads loaded models; this tool waits for one.
        let report = seen.report.clone().or_else(|| {
            app.assets
                .model_blocking(&seen.mesh_id)
                .map(|model| LodReport::of(&model))
        });
        let size = if seen.screen_size.is_finite() {
            format!("{:.1}% of the view's height", seen.screen_size * 100.0)
        } else {
            "fills the view".to_owned()
        };
        let levels = report.as_ref().map_or(0, LodReport::level_count);
        // As the inspector picks it, with the levels of the model loaded here.
        let expected = LOD_SCREEN_SIZES[..levels.saturating_sub(1).min(LOD_SCREEN_SIZES.len())]
            .iter()
            .filter(|&&threshold| seen.screen_size < threshold)
            .count();
        let drawn = match seen.drawn_level {
            Some(level) => format!("drawn LOD{level}"),
            None if app.last_drawn.is_some() => "not drawn with levels".to_owned(),
            None => "drawn level unknown".to_owned(),
        };
        let triangles = match &report {
            Some(report) => (0..levels.max(1))
                .map(|level| format!("LOD{level} {}", report.triangles_at(level)))
                .collect::<Vec<_>>()
                .join(", "),
            None => "model not loaded".to_owned(),
        };
        lines.push(format!(
            "{}: {drawn} · its size picks LOD{expected} · {size} · {:.1} units away · \
             triangles {triangles}",
            path(world, id),
            seen.distance,
        ));
    }
    Ok(lines.join("\n"))
}
