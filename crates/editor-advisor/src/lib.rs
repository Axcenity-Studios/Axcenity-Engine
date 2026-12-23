//! The Performance Advisor (performance initiative PI-5): what makes the
//! open world slow, each finding with its evidence, how sure it is, how
//! much it matters, where to read more, and a fix where one is safe.
//!
//! Findings come in two kinds, kept apart everywhere they're shown:
//!
//! - **Measured**: from a measurement taken on this computer: the
//!   viewport's last frame (`RenderStats`), the last Play test (which parts
//!   moved, [`PlayWatch`]) and the Profiler's script recording.
//! - **Rules of thumb**: from what's in the world and its models, counted
//!   but not timed: lamps casting shadows, meshes without simpler copies, a
//!   big world without streaming.
//!
//! Nothing here promises a gain it hasn't measured. A fix is a list of
//! property changes ([`Fix::changes`]), each with the value it replaces,
//! that the editor previews, applies only when confirmed, as one undo
//! step, and checks against the world again first: a value that changed
//! since the advice was made is left alone. How each rule decides:
//! `docs/editor/performance-advisor.md`.

mod look;
mod panel;
mod rules;
mod watch;

#[cfg(test)]
mod tests;

use std::sync::Arc;
use std::time::Duration;

use axcenity_assets::{LodReport, LookReport, SkyImage};
use axcenity_core::{InstanceId, Value, World};
use axcenity_locale::{tr, tr_args, tr_key};
use axcenity_render::RenderStats;

pub use look::{
    ALBEDO_BRIGHTEST, ALBEDO_DARKEST, ALBEDO_SATURATION, FLAT_ROUGHNESS_MATERIALS, SUN_SKY_DEGREES,
};
pub use panel::{Advisor, AdvisorAction};
pub use rules::{
    DRAW_CALLS_HIGH, DRAW_CALLS_MANY, HITCH_MS, LOD_TRIANGLES, SHADOW_LAMPS, SHORT_REACH,
    STREAMING_PARTS,
};
pub use watch::{MIN_SECONDS, PlayWatch, StillReport};

/// The page of the editor's documentation (`documentation/`) every finding
/// links to, at the heading named for its rule ([`Rule::heading`]).
pub const DOC_PAGE: &str = "reference/performance-advisor.md";

/// Where a finding comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Basis {
    /// Measured on this computer: a frame, a Play test, a script recording.
    Measured,
    /// Counted from the world and its models: a rule of thumb, not timed.
    Heuristic,
    /// About how real the world looks, not its speed: its content and
    /// setup (colours, roughness, sun and sky, exposure, grading). Rules
    /// of thumb that cost nothing to fix.
    Look,
}

impl Basis {
    pub fn label(self) -> &'static str {
        match self {
            Basis::Measured => "Measured",
            Basis::Heuristic => "Rule of thumb",
            Basis::Look => "Look",
        }
    }
}

/// How much a finding is likely to matter, the most first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    High,
    Medium,
    Low,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::High => "High",
            Severity::Medium => "Medium",
            Severity::Low => "Low",
        }
    }
}

/// Which rule made a finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    DrawCalls,
    ShadowDraws,
    TextureMemory,
    MeshMemory,
    ScriptHitch,
    CostlyScripts,
    StillParts,
    MissingLods,
    ShadowLamps,
    StreamingOff,
    LargeUnit,
    LookAlbedo,
    LookRoughness,
    LookSunSky,
    LookExposure,
    LookGrading,
}

impl Rule {
    pub const ALL: [Rule; 16] = [
        Rule::DrawCalls,
        Rule::ShadowDraws,
        Rule::TextureMemory,
        Rule::MeshMemory,
        Rule::ScriptHitch,
        Rule::CostlyScripts,
        Rule::StillParts,
        Rule::MissingLods,
        Rule::ShadowLamps,
        Rule::StreamingOff,
        Rule::LargeUnit,
        Rule::LookAlbedo,
        Rule::LookRoughness,
        Rule::LookSunSky,
        Rule::LookExposure,
        Rule::LookGrading,
    ];

    /// Its heading on [`DOC_PAGE`].
    pub fn heading(self) -> &'static str {
        match self {
            Rule::DrawCalls => "Many draw calls",
            Rule::ShadowDraws => "Shadows take most draw calls",
            Rule::TextureMemory => "Textures over their memory budget",
            Rule::MeshMemory => "Meshes over their memory budget",
            Rule::ScriptHitch => "A script held up a frame",
            Rule::CostlyScripts => "Scripts that take the most time",
            Rule::StillParts => "Unanchored parts that never moved",
            Rule::MissingLods => "Detailed meshes without simpler copies",
            Rule::ShadowLamps => "Many lamps cast shadows",
            Rule::StreamingOff => "A big world without streaming",
            Rule::LargeUnit => "A Model that streams all at once",
            Rule::LookAlbedo => "Colours too bright, dark or saturated",
            Rule::LookRoughness => "Materials with one roughness everywhere",
            Rule::LookSunSky => "The sun is away from the sky picture's sun",
            Rule::LookExposure => "Exposure set by hand",
            Rule::LookGrading => "No colour grading",
        }
    }

    /// The heading's anchor on [`DOC_PAGE`], as the documentation viewer
    /// makes them: lower case, spaces as dashes, other punctuation left out.
    pub fn anchor(self) -> String {
        self.heading()
            .to_lowercase()
            .chars()
            .filter_map(|c| match c {
                ' ' => Some('-'),
                c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
                _ => None,
            })
            .collect()
    }
}

/// One thing the Advisor found.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub rule: Rule,
    pub basis: Basis,
    pub severity: Severity,
    /// One line, such as "4,812 draw calls in the last frame".
    pub title: String,
    /// What it's based on, one fact a line, with its numbers.
    pub evidence: Vec<String>,
    /// What to do about it.
    pub advice: String,
    /// What a change might gain, when there's a fair way to say. Always
    /// shown as an estimate: nothing the Advisor says is measured after a
    /// fix until a Profiler report is recorded again.
    pub estimate: Option<String>,
    /// The Instances it's about, for Select.
    pub instances: Vec<InstanceId>,
    pub fix: Option<Fix>,
}

/// A change the Advisor can make for a finding, previewed before it's made.
#[derive(Clone, Debug, PartialEq)]
pub struct Fix {
    /// What it does, also the undo step's name: "Anchor 120 parts".
    pub label: String,
    /// What it changes besides the speed, shown before it's applied.
    pub caution: String,
    pub changes: Vec<Change>,
}

/// One property set by a [`Fix`].
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub id: InstanceId,
    pub property: &'static str,
    /// The value it replaces: a change whose property no longer holds it
    /// is skipped ([`Change::still_applies`]).
    pub before: Value,
    pub after: Value,
}

impl Change {
    /// Whether `world` still holds what the change was made against.
    pub fn still_applies(&self, world: &World) -> bool {
        world
            .get(self.id)
            .and_then(|instance| instance.property(self.property))
            == Some(&self.before)
    }
}

/// The viewport's last drawn frame, as the Advisor reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub stats: RenderStats,
    /// The graphics settings' memory budgets for textures and for meshes,
    /// in bytes (`EffectiveGraphics::texture_budget` and `mesh_budget`).
    pub texture_budget: u64,
    pub mesh_budget: u64,
    /// The viewport's size in pixels.
    pub size: (u32, u32),
    /// Whether it was a Play frame (else the edited world).
    pub playing: bool,
}

/// One row of the Profiler's script recording (`axcenity_script::WorkCost`).
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptCost {
    /// What started it: `Door.Touched`, `task.delay`, a script's name.
    pub what: String,
    /// The script it's in and the line, for opening it.
    pub path: String,
    pub line: u32,
    pub calls: u32,
    /// Its own time while recording, and its longest single run.
    pub time: Duration,
    pub longest: Duration,
    pub client: bool,
}

/// The Profiler's script recording, the costliest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scripts {
    pub rows: Vec<ScriptCost>,
    /// All the scripts' time while recording.
    pub total: Duration,
}

/// What the Advisor looks at.
pub struct Inputs<'a> {
    /// The edited world.
    pub world: &'a World,
    /// The viewport's last frame, if one was drawn.
    pub frame: Option<Frame>,
    /// A loaded model's levels of detail, by `MeshId`; `None` while it
    /// isn't loaded (it's checked once it is).
    pub models: &'a dyn Fn(&str) -> Option<LodReport>,
    /// The Profiler's last script recording, if any rows were recorded.
    pub scripts: Option<&'a Scripts>,
    /// Which parts didn't move in the last Play test.
    pub still: Option<&'a StillReport>,
    /// A loaded model's materials at a glance, by `MeshId`; `None` while
    /// it isn't loaded.
    pub looks: &'a dyn Fn(&str) -> Option<LookReport>,
    /// A loaded sky image, by Lighting's `SkyImage`; `None` while it isn't
    /// loaded (or can't be).
    pub sky_image: &'a dyn Fn(&str) -> Option<Arc<SkyImage>>,
}

/// Everything the Advisor found, measured findings first, then the most
/// severe; and notes on what it couldn't look at (no frame drawn yet,
/// models still loading, no script recording).
pub fn advise(inputs: &Inputs) -> (Vec<Finding>, Vec<String>) {
    let mut findings = Vec::new();
    let mut notes = Vec::new();
    match inputs.frame {
        Some(frame) => {
            findings.extend(rules::draw_calls(&frame));
            findings.extend(rules::memory(&frame));
        }
        None => notes.push(
            tr("No frame measured yet: open the Scene so the viewport draws, then Analyze again.")
                .to_owned(),
        ),
    }
    match inputs.scripts {
        Some(scripts) if !scripts.rows.is_empty() => findings.extend(rules::scripts(scripts)),
        _ => notes.push(
            tr(
                "No script recording: press Record in the Profiler's Scripts tab while playing \
                 to include scripts.",
            )
            .to_owned(),
        ),
    }
    match inputs.still {
        Some(still) if still.seconds >= MIN_SECONDS => {
            findings.extend(rules::still_parts(inputs.world, still));
        }
        Some(still) => notes.push(tr_args(
            "The last Play test ran {seconds} s: play at least {least} s to check which \
             unanchored parts never move.",
            &[
                ("seconds", &format!("{:.0}", still.seconds)),
                ("least", &format!("{MIN_SECONDS:.0}")),
            ],
        )),
        None => notes.push(
            tr(
                "No Play test since the project opened: play it to check which unanchored \
                 parts never move.",
            )
            .to_owned(),
        ),
    }
    let (lods, loading) = rules::missing_lods(inputs.world, inputs.models);
    findings.extend(lods);
    if loading > 0 {
        notes.push(tr_args(
            "Not loaded yet, so not checked for levels of detail: {models}. Analyze again \
             once the world has finished loading.",
            &[(
                "models",
                &count(loading, tr_key("1 model"), tr_key("{count} models")),
            )],
        ));
    }
    findings.extend(rules::shadow_lamps(inputs.world, inputs.frame.as_ref()));
    findings.extend(rules::streaming(inputs.world));
    let (look, unlooked) = look::look(&look::LookInputs {
        world: inputs.world,
        looks: inputs.looks,
        sky_image: inputs.sky_image,
    });
    findings.extend(look);
    if unlooked > 0 && loading == 0 {
        notes.push(tr_args(
            "Not loaded yet, so not checked for how its colours look: {models}. Analyze \
             again once the world has finished loading.",
            &[(
                "models",
                &count(unlooked, tr_key("1 model"), tr_key("{count} models")),
            )],
        ));
    }
    findings.sort_by_key(|finding| (finding.basis, finding.severity, finding.rule));
    (findings, notes)
}

/// "1 part" or "12,345 parts", in the interface's language: `one` is the
/// whole phrase for one ("1 part"), `many` the phrase for any other number
/// with `{count}` where the number goes ("{count} parts"). Both are catalog
/// keys, marked with `tr_key` where they're written.
pub(crate) fn count(n: usize, one: &'static str, many: &'static str) -> String {
    if n == 1 {
        tr(one).to_owned()
    } else {
        tr_args(many, &[("count", &thousands(n as u64))])
    }
}

/// 12345 as "12,345".
pub(crate) fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

pub(crate) fn millis(duration: Duration) -> String {
    format!("{:.2} ms", duration.as_secs_f64() * 1000.0)
}

pub(crate) fn megabytes(bytes: u64) -> u64 {
    bytes.div_ceil(1024 * 1024)
}
