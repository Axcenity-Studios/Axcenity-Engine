//! The scene pass's lit pipelines for parts and models: one set for each
//! kind of lighting a material takes ([`ShadingKind`]), each pipeline
//! built the first time a frame draws with it.
//!
//! The scene shader lights every kind of material in one `lit_pixel`
//! (shader.wgsl), and a GPU's compiler copies every function into each
//! place that calls it. Toon, skin, hair, cloth and the leaf and thin
//! cloth lighting each weather and shade the surface their own way, so
//! together they were three quarters of what `fs_main` compiled to: 386,000
//! expressions with all of them, 100,000 with only the standard lighting
//! (2026-12-29). Built from one shader with every kind, a single 64x64
//! picture of a block took 11.7 GB and 349 s on a software GPU (lavapipe)
//! with nothing cached, and its nine lit pipelines were all built though it
//! drew with one. Each kind's pipelines are now built from a shader with
//! only that kind's lighting beside the standard one ([`gpu::kind_version`]),
//! and only those that a frame draws with.

use std::sync::atomic::{AtomicU64, Ordering};

use super::gpu::{self, DepthUse};
use super::types::{
    Batch, HDR_FORMAT, SHADING_CLOTH, SHADING_HAIR, SHADING_SKIN, SHADING_TOON, SHADING_UNLIT,
};

/// The kinds of lighting the scene shader's `lit_pixel` picks between by a
/// material's [`MapsUniform::shading`](super::types::MapsUniform::shading).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShadingKind {
    /// The standard lighting, and the unlit, which every kind keeps.
    Standard,
    Toon,
    Skin,
    Hair,
    Cloth,
    /// Leaves and thin cloth: a translucent standard material. Which of
    /// the two lights a pixel depends on whether its item hangs, which only
    /// the shader knows, so they're one kind.
    Foliage,
}

pub(super) const SHADING_KINDS: usize = 6;

impl ShadingKind {
    pub(super) const ALL: [Self; SHADING_KINDS] = [
        Self::Standard,
        Self::Toon,
        Self::Skin,
        Self::Hair,
        Self::Cloth,
        Self::Foliage,
    ];

    /// Which of the kinds waiting for their own pipelines the background
    /// builds first (lowest first). Leaves come first: lit as standard
    /// they lose the light through them, and a forest of them is most of a
    /// view. Then skin, which is in every character's face.
    pub(super) fn build_rank(self) -> u8 {
        match self {
            Self::Standard => 0,
            Self::Foliage => 1,
            Self::Skin => 2,
            Self::Hair => 3,
            Self::Cloth => 4,
            Self::Toon => 5,
        }
    }

    /// The kind `lit_pixel` lights a material of `shading` as: the same
    /// tests in the same order. On a phone every kind is lit as standard
    /// (`gpu::PHONE_SHADERS` cuts the rest out), so there's one.
    pub(super) fn of(shading: [f32; 4]) -> Self {
        let [model, translucency, ..] = shading;
        if gpu::PHONE_SHADERS || model == SHADING_UNLIT {
            Self::Standard
        } else if model == SHADING_TOON {
            Self::Toon
        } else if model == SHADING_SKIN {
            Self::Skin
        } else if model == SHADING_HAIR {
            Self::Hair
        } else if model == SHADING_CLOTH {
            Self::Cloth
        } else if translucency > 0.0 {
            Self::Foliage
        } else {
            Self::Standard
        }
    }

    /// Its name on the `// KIND` lines in shader.wgsl; the standard kind has
    /// none, as it's what's left with every other kind taken out.
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Toon => "toon",
            Self::Skin => "skin",
            Self::Hair => "hair",
            Self::Cloth => "cloth",
            Self::Foliage => "foliage",
        }
    }
}

/// Which of a kind's lit pipelines a batch draws with: solid or see-through,
/// one-sided or double-sided, cut by a section, or lit after its depth was
/// drawn (`fs_prefilled`, see [`PrefillPipelines`](super::types::PrefillPipelines)).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LitSlot {
    Opaque,
    Transparent,
    DoubleSided,
    DoubleSidedTransparent,
    /// Solid one-sided items while a section cuts the scene open: drawn
    /// from both sides, their back faces filled flat where the cut shows
    /// their inside (shader.wgsl's `fs_capped`).
    Capped,
    /// A cut-out's, lit only where the depth drawn first is its own, by
    /// `double_sided`.
    Prefilled(bool),
    /// Solid items with nothing left out, with the plain depth test, by
    /// `double_sided`.
    Whole(bool),
}

const LIT_SLOTS: usize = 9;

impl LitSlot {
    pub(super) const ALL: [Self; LIT_SLOTS] = [
        Self::Opaque,
        Self::Transparent,
        Self::DoubleSided,
        Self::DoubleSidedTransparent,
        Self::Capped,
        Self::Prefilled(false),
        Self::Prefilled(true),
        Self::Whole(false),
        Self::Whole(true),
    ];

    fn index(self) -> usize {
        match self {
            Self::Opaque => 0,
            Self::Transparent => 1,
            Self::DoubleSided => 2,
            Self::DoubleSidedTransparent => 3,
            Self::Capped => 4,
            Self::Prefilled(double_sided) => 5 + usize::from(double_sided),
            Self::Whole(double_sided) => 7 + usize::from(double_sided),
        }
    }

    /// The slot `batch` is lit in, with a section cutting the scene open or
    /// not (`sectioned`), and solid items with nothing left out lit with no
    /// `discard` or not (`whole_solids`).
    pub(super) fn of(batch: &Batch, sectioned: bool, whole_solids: bool) -> Self {
        if batch.prefilled {
            return Self::Prefilled(batch.double_sided);
        }
        // A section cuts with `discard` (`fs_capped`, which also fills what
        // it opens), so solids aren't lit without one.
        if !batch.transparent && !batch.fading && whole_solids && !sectioned {
            return Self::Whole(batch.double_sided);
        }
        match (batch.transparent, batch.double_sided) {
            (false, false) if sectioned => Self::Capped,
            (false, false) => Self::Opaque,
            (true, false) => Self::Transparent,
            (false, true) => Self::DoubleSided,
            (true, true) => Self::DoubleSidedTransparent,
        }
    }

    /// Builds this slot's pipeline from `shader`.
    fn build(
        self,
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layouts: &[&wgpu::BindGroupLayout; 3],
        samples: u32,
    ) -> wgpu::RenderPipeline {
        let target = (HDR_FORMAT, samples);
        let item = |fragment, transparent, double_sided| {
            gpu::create_pipeline(
                device,
                shader,
                ("vs_main", fragment),
                layouts,
                target,
                (transparent, double_sided),
            )
        };
        let prefilled = |double_sided, depth| {
            gpu::create_pipeline_for(
                device,
                shader,
                ("vs_main", "fs_prefilled"),
                layouts,
                target,
                (false, double_sided),
                depth,
            )
        };
        match self {
            Self::Opaque => item("fs_main", false, false),
            Self::Transparent => item("fs_see_through", true, false),
            Self::DoubleSided => item("fs_main", false, true),
            Self::DoubleSidedTransparent => item("fs_see_through", true, true),
            // Drawn from both sides, so the cut shows the back faces inside.
            Self::Capped => item("fs_capped", false, true),
            Self::Prefilled(double_sided) => prefilled(double_sided, DepthUse::Filled),
            Self::Whole(double_sided) => prefilled(double_sided, DepthUse::Plain),
        }
    }
}

/// The bit of a kind's slot in [`LitPipelines::wanted`].
fn bit(kind: ShadingKind, slot: LitSlot) -> u64 {
    1 << (kind as usize * LIT_SLOTS + slot.index())
}

const _: () = assert!(SHADING_KINDS * LIT_SLOTS <= 64);

/// The standard kind's pipelines built before the first frame where asked
/// ([`LitPipelines::prepare`]): all but the section's, which only a
/// section draws with.
const PREPARED: [LitSlot; 8] = [
    LitSlot::Whole(false),
    LitSlot::Whole(true),
    LitSlot::Prefilled(false),
    LitSlot::Prefilled(true),
    LitSlot::Opaque,
    LitSlot::DoubleSided,
    LitSlot::Transparent,
    LitSlot::DoubleSidedTransparent,
];

/// What a shown view builds for each other kind in the background once
/// it's drawing (after the standard kind's section pipeline), so a kind
/// that first appears later is usually ready: the slots solid and cut-out
/// items are lit in.
const QUIET: [LitSlot; 4] = [
    LitSlot::Whole(false),
    LitSlot::Whole(true),
    LitSlot::Prefilled(true),
    LitSlot::Opaque,
];

/// The order a shown view builds the quiet slots in: the standard kind's
/// first (its section pipeline, then its `QUIET` slots), so every kind has
/// a stand-in for them, then each other kind's. Until 2026-12-29 the
/// standard kind's double-sided slots weren't among them, so the first
/// Play, whose character is the first double-sided thing drawn, built
/// three pipelines in its click's frame (standard `Whole(true)`, then the
/// skin's and the hair's, for want of that stand-in): about 3 s on the
/// reference PC's first launch, the terrain tools' timing.
fn quiet_order() -> impl Iterator<Item = (ShadingKind, LitSlot)> {
    let standard_section = (ShadingKind::Standard, LitSlot::Capped);
    std::iter::once(standard_section).chain(
        ShadingKind::ALL
            .into_iter()
            .flat_map(|kind| QUIET.map(|slot| (kind, slot))),
    )
}

/// Each kind's lit pipelines that have been built, and those asked for
/// that haven't.
///
/// In a renderer whose frames are shown on a real GPU (the window's, the
/// editor's Scene View), a kind first drawn after the standard one is
/// built on a thread of its own ([`Background`]) while its batches are lit
/// by the standard kind's pipeline ([`LitPipelines::stand_in`]), so a
/// character or a tree appearing never holds a frame up; and once the view
/// is drawing, the other kinds' usual pipelines are built there too, one
/// at a time and only while nothing else is building. A renderer drawing
/// pictures (and every renderer on a software GPU, for tests that must
/// come out the same) builds what a frame needs before drawing it.
pub(super) struct LitPipelines {
    /// Pixels' samples, which every pipeline is built for.
    samples: u32,
    /// Each kind's shader, made with the first of its pipelines.
    shaders: [Option<wgpu::ShaderModule>; SHADING_KINDS],
    built: [[Option<wgpu::RenderPipeline>; LIT_SLOTS]; SHADING_KINDS],
    /// What a frame drew with but wasn't built, by [`bit`]: built before
    /// the next one ([`LitPipelines::build_wanted`]). An atomic, as it's
    /// noted while drawing, from a shared reference.
    wanted: AtomicU64,
    /// Whether any were built since [`LitPipelines::take_built`] last
    /// asked, for saving the pipeline cache.
    built_new: bool,
    /// The thread building in the background, once a shown view started it.
    background: Option<Background>,
    /// Whether the other kinds' usual pipelines were queued in the
    /// background (again after the samples change).
    quiet_queued: bool,
    /// What the background did, logged each time it runs out of work.
    report: Report,
}

/// What a shown view's background building did since it last ran out of
/// work: one log line then, so a check on a real GPU can see every kind
/// got its own pipelines and nothing was left undrawn.
#[derive(Default)]
struct Report {
    /// When the background last got work after having none.
    since: Option<std::time::Instant>,
    /// Pipelines it built since then.
    built: u32,
    /// Batches lit by a stand-in since then (counted while drawing).
    stand_ins: AtomicU64,
    /// Batches a frame skipped as no pipeline, nor a stand-in, was built.
    skipped: AtomicU64,
    /// Whether it ran out of work since [`LitPipelines::take_finished`]
    /// last asked.
    finished: bool,
    /// Whether a stand-in lit something since
    /// [`LitPipelines::take_stood_in`] last asked.
    stood_in: std::sync::atomic::AtomicBool,
}

/// What the background thread sends back.
enum Built {
    Shader(ShadingKind, wgpu::ShaderModule),
    Pipeline {
        kind: ShadingKind,
        slot: LitSlot,
        samples: u32,
        pipeline: wgpu::RenderPipeline,
    },
}

/// The background thread's work: what a frame drew with first, then the
/// quiet ones, for drawing with `samples` per pixel.
#[derive(Default)]
struct Queue {
    urgent: std::collections::VecDeque<(ShadingKind, LitSlot)>,
    quiet: std::collections::VecDeque<(ShadingKind, LitSlot)>,
    samples: u32,
    closed: bool,
}

impl Queue {
    /// The next to build: the urgent before the quiet, and of those the
    /// kind that shows most first ([`ShadingKind::build_rank`]), in the
    /// order they came.
    fn next(&mut self) -> Option<(ShadingKind, LitSlot)> {
        let first = |queue: &mut std::collections::VecDeque<(ShadingKind, LitSlot)>| {
            let at = (0..queue.len()).min_by_key(|&at| queue[at].0.build_rank())?;
            queue.remove(at)
        };
        first(&mut self.urgent).or_else(|| first(&mut self.quiet))
    }
}

type SharedQueue = std::sync::Arc<(std::sync::Mutex<Queue>, std::sync::Condvar)>;

/// The thread that builds pipelines in the background, and what's queued
/// or building there, by [`bit`].
struct Background {
    queue: SharedQueue,
    results: std::sync::mpsc::Receiver<Built>,
    on_its_way: u64,
}

impl Background {
    /// Starts the thread, with the kinds' shaders made so far, for drawing
    /// with `samples` per pixel. `None` where threads can't be started (a
    /// web page) or it fails to start.
    fn start(
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        source: std::sync::Arc<str>,
        shaders: &[Option<wgpu::ShaderModule>; SHADING_KINDS],
        samples: u32,
    ) -> Option<Self> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (device, layouts, source, shaders, samples);
            None
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let queue: SharedQueue = Default::default();
            queue
                .0
                .lock()
                .unwrap_or_else(|poison| poison.into_inner())
                .samples = samples;
            let (sender, results) = std::sync::mpsc::channel();
            let (device, layouts, shaders, work) = (
                device.clone(),
                layouts.map(|layout| layout.clone()),
                shaders.clone(),
                queue.clone(),
            );
            std::thread::Builder::new()
                .name("lit pipelines".to_owned())
                .spawn(move || {
                    build_in_background(&device, &layouts, &source, shaders, &work, &sender)
                })
                .ok()?;
            Some(Self {
                queue,
                results,
                on_its_way: 0,
            })
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.queue
            .0
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }

    /// Queues `kind`'s `slot` (`urgent`: ahead of the quiet ones), unless
    /// it's on its way already.
    fn queue(&mut self, kind: ShadingKind, slot: LitSlot, urgent: bool) {
        if self.on_its_way & bit(kind, slot) != 0 {
            return;
        }
        self.on_its_way |= bit(kind, slot);
        let mut queue = self.lock();
        if urgent {
            queue.urgent.push_back((kind, slot));
        } else {
            queue.quiet.push_back((kind, slot));
        }
        drop(queue);
        self.queue.1.notify_all();
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        self.lock().closed = true;
        self.queue.1.notify_all();
    }
}

/// The background thread: builds what's queued, the urgent first, each
/// only while no other pipeline is building anywhere in the program
/// (`gpu::build_quietly`), until its [`LitPipelines`] is dropped.
#[cfg(not(target_arch = "wasm32"))]
fn build_in_background(
    device: &wgpu::Device,
    layouts: &[wgpu::BindGroupLayout; 3],
    source: &str,
    mut shaders: [Option<wgpu::ShaderModule>; SHADING_KINDS],
    queue: &SharedQueue,
    sender: &std::sync::mpsc::Sender<Built>,
) {
    let layouts = [&layouts[0], &layouts[1], &layouts[2]];
    loop {
        let (kind, slot, samples) = {
            let mut waiting = queue.0.lock().unwrap_or_else(|poison| poison.into_inner());
            loop {
                if waiting.closed {
                    return;
                }
                if let Some(next) = waiting.next() {
                    break (next.0, next.1, waiting.samples);
                }
                waiting = queue
                    .1
                    .wait(waiting)
                    .unwrap_or_else(|poison| poison.into_inner());
            }
        };
        let shader = match &shaders[kind as usize] {
            Some(shader) => shader.clone(),
            None => {
                let shader = make_shader(device, source, kind);
                shaders[kind as usize] = Some(shader.clone());
                if sender.send(Built::Shader(kind, shader.clone())).is_err() {
                    return;
                }
                shader
            }
        };
        let started = web_time::Instant::now();
        let pipeline = gpu::build_quietly(|| slot.build(device, &shader, &layouts, samples));
        log::debug!(
            "lit pipelines: {} {slot:?} built in the background, {:.2} s with its wait",
            kind.name(),
            started.elapsed().as_secs_f64()
        );
        let built = Built::Pipeline {
            kind,
            slot,
            samples,
            pipeline,
        };
        if sender.send(built).is_err() {
            return;
        }
    }
}

/// Asks for the scene shader of before kinds were split, built up front:
/// one shader with every kind's lighting, every lit pipeline built while
/// loading, none in the background. A way back if a driver draws a kind
/// wrongly or a stand-in shows (`AXCENITY_ONE_SCENE_SHADER=1`).
pub const ONE_SHADER_ENV: &str = "AXCENITY_ONE_SCENE_SHADER";

/// Whether [`ONE_SHADER_ENV`] is set (to anything but `0`), read once.
pub(super) fn one_shader() -> bool {
    static ONE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ONE.get_or_init(|| std::env::var(ONE_SHADER_ENV).is_ok_and(|value| value != "0"))
}

/// The kind whose pipelines light `kind`'s batches: itself, or the
/// standard kind, holding every kind, with [`ONE_SHADER_ENV`].
fn lit_by(kind: ShadingKind) -> ShadingKind {
    if one_shader() {
        ShadingKind::Standard
    } else {
        kind
    }
}

/// `kind`'s shader, from `source`, the scene shader with every kind (all
/// of it with [`ONE_SHADER_ENV`]).
fn make_shader(device: &wgpu::Device, source: &str, kind: ShadingKind) -> wgpu::ShaderModule {
    let source = gpu::kind_version(source, (!one_shader()).then(|| kind.name()));
    let label = format!("scene ({})", kind.name());
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(&label),
        source: wgpu::ShaderSource::Wgsl(gpu::for_this_device(&source)),
    })
}

impl LitPipelines {
    /// None built yet, for drawing with `samples` per pixel.
    pub(super) fn new(samples: u32) -> Self {
        Self {
            samples,
            shaders: Default::default(),
            built: Default::default(),
            wanted: AtomicU64::new(0),
            built_new: false,
            background: None,
            quiet_queued: false,
            report: Report::default(),
        }
    }

    /// The pipeline of `kind` and `slot`, if it's built. If not, it's
    /// noted, to be built before the next frame or in the background
    /// ([`LitPipelines::build_wanted`]), and the batch is drawn with
    /// [`LitPipelines::stand_in`] or skipped.
    pub(super) fn get(&self, kind: ShadingKind, slot: LitSlot) -> Option<&wgpu::RenderPipeline> {
        let kind = lit_by(kind);
        let built = self.built[kind as usize][slot.index()].as_ref();
        if built.is_none() {
            self.wanted.fetch_or(bit(kind, slot), Ordering::Relaxed);
        }
        built
    }

    /// What lights `kind`'s batches in `slot` while its own pipeline is
    /// being built in the background: the standard kind's (without the
    /// section's cut while that's being built). A few frames lit as a
    /// standard material, not a frame held up. `None` where nothing is
    /// built in the background: those renderers build before drawing.
    pub(super) fn stand_in(
        &self,
        kind: ShadingKind,
        slot: LitSlot,
    ) -> Option<&wgpu::RenderPipeline> {
        let background = self.background.as_ref()?;
        let standard = &self.built[ShadingKind::Standard as usize];
        let own = (background.on_its_way & bit(kind, slot) != 0)
            .then(|| standard[slot.index()].as_ref())
            .flatten();
        let stand_in = own.or_else(|| match slot {
            LitSlot::Capped => standard[LitSlot::Opaque.index()].as_ref(),
            _ => None,
        });
        let count = match stand_in {
            Some(_) => {
                self.report.stood_in.store(true, Ordering::Relaxed);
                &self.report.stand_ins
            }
            None => &self.report.skipped,
        };
        count.fetch_add(1, Ordering::Relaxed);
        stand_in
    }

    /// Notes that `kind`'s `slot` will be drawn with, if it isn't built.
    pub(super) fn want(&self, kind: ShadingKind, slot: LitSlot) {
        let _ = self.get(kind, slot);
    }

    /// Whether `kind`'s `slot` is built, for tests.
    #[cfg(test)]
    pub(super) fn is_built(&self, kind: ShadingKind, slot: LitSlot) -> bool {
        self.built[kind as usize][slot.index()].is_some()
    }

    /// How many are built, for tests.
    #[cfg(test)]
    pub(super) fn built_count(&self) -> usize {
        self.built
            .iter()
            .flatten()
            .filter(|built| built.is_some())
            .count()
    }

    /// Builds the standard kind's pipelines but the section's now, as a
    /// shown view will draw with them from its first frame: called while
    /// a game or a project loads, so that first frame needn't wait. With
    /// [`ONE_SHADER_ENV`], every one, as nothing is built in the background.
    pub(super) fn prepare(
        &mut self,
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        source: impl Fn() -> std::borrow::Cow<'static, str>,
    ) {
        let slots: &[LitSlot] = if one_shader() {
            &LitSlot::ALL
        } else {
            &PREPARED
        };
        let jobs: Vec<_> = slots
            .iter()
            .copied()
            .map(|slot| (ShadingKind::Standard, slot))
            .collect();
        self.build_now(device, layouts, &source, jobs);
    }

    /// Takes in what the background thread has built.
    fn collect(&mut self) {
        let Some(background) = &mut self.background else {
            return;
        };
        while let Ok(built) = background.results.try_recv() {
            match built {
                Built::Shader(kind, shader) => {
                    self.shaders[kind as usize].get_or_insert(shader);
                }
                Built::Pipeline {
                    kind,
                    slot,
                    samples,
                    pipeline,
                } => {
                    background.on_its_way &= !bit(kind, slot);
                    let place = &mut self.built[kind as usize][slot.index()];
                    if samples == self.samples && place.is_none() {
                        *place = Some(pipeline);
                        self.built_new = true;
                        self.report.built += 1;
                    }
                }
            }
        }
    }

    /// Builds every pipeline asked for since the last call, with `layouts`
    /// the frame's, the material's and the skin's bindings; `source` gives
    /// the scene shader with every kind in it, asked only when a kind's
    /// shader is made. With `shown` (a renderer whose frames are shown, on
    /// a real GPU, where threads can be started) what has a stand-in
    /// ([`LitPipelines::stand_in`]) is built in the background, with the
    /// other kinds' usual pipelines after it; everything else is built now,
    /// all at once (`gpu::each_in_parallel`).
    pub(super) fn build_wanted(
        &mut self,
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        source: impl Fn() -> std::borrow::Cow<'static, str>,
        shown: bool,
    ) {
        self.collect();
        let wanted = self.wanted.swap(0, Ordering::Relaxed);
        let missing = |pipelines: &Self, kind: ShadingKind, slot: LitSlot| {
            wanted & bit(kind, slot) != 0 && pipelines.built[kind as usize][slot.index()].is_none()
        };
        let standard = |pipelines: &Self, slot: LitSlot| {
            pipelines.built[ShadingKind::Standard as usize][slot.index()].is_some()
        };
        let shown = shown && !one_shader();
        // Started once the view is drawing with any of the standard kind's
        // pipelines, so the thread has its shader. Until 2026-12-30 only
        // once its plain `Opaque` one was, which a scene of solid items
        // never draws with: a view made without `prepare`, or whose samples
        // changed before its first frame, never built in the background.
        let drawing = LitSlot::ALL.into_iter().any(|slot| standard(self, slot));
        if shown && self.background.is_none() && drawing {
            self.background = Background::start(
                device,
                layouts,
                std::sync::Arc::from(source()),
                &self.shaders,
                self.samples,
            );
        }
        let mut now = Vec::new();
        for kind in ShadingKind::ALL {
            for slot in LitSlot::ALL {
                if !missing(self, kind, slot) {
                    continue;
                }
                // Lit by the standard kind meanwhile, or, for the standard
                // kind's section pipeline, by its plain one.
                let stand_in = match (kind, slot) {
                    (ShadingKind::Standard, LitSlot::Capped) => standard(self, LitSlot::Opaque),
                    (ShadingKind::Standard, _) => false,
                    (_, LitSlot::Capped) => {
                        standard(self, LitSlot::Capped) || standard(self, LitSlot::Opaque)
                    }
                    _ => standard(self, slot),
                };
                match &mut self.background {
                    Some(background) if shown && stand_in => background.queue(kind, slot, true),
                    _ => now.push((kind, slot)),
                }
            }
        }
        if !now.is_empty() {
            self.build_now(device, layouts, &source, now);
        }
        // Not on a software GPU, whose every build takes a minute or more.
        if let Some(background) = &mut self.background
            && shown
            && !self.quiet_queued
            && !gpu::is_software(device)
        {
            self.quiet_queued = true;
            for (kind, slot) in quiet_order() {
                if self.built[kind as usize][slot.index()].is_none() {
                    background.queue(kind, slot, false);
                }
            }
        }
        self.report_when_idle();
    }

    /// Logs what the background built once it has nothing left to build,
    /// and starts timing when it gets work again.
    fn report_when_idle(&mut self) {
        let Some(background) = &self.background else {
            return;
        };
        let report = &mut self.report;
        match (background.on_its_way != 0, report.since) {
            (true, None) => report.since = Some(std::time::Instant::now()),
            (false, Some(since)) => {
                let kinds: Vec<String> = ShadingKind::ALL
                    .into_iter()
                    .map(|kind| {
                        let count = self.built[kind as usize].iter().flatten().count();
                        format!("{} {count}", kind.name())
                    })
                    .collect();
                log::info!(
                    "lit pipelines: background builds done, {} in {:.1} s; batches lit as standard meanwhile {}, skipped for want of a pipeline {}; built by kind: {}",
                    report.built,
                    since.elapsed().as_secs_f32(),
                    report.stand_ins.swap(0, Ordering::Relaxed),
                    report.skipped.swap(0, Ordering::Relaxed),
                    kinds.join(", ")
                );
                report.since = None;
                report.built = 0;
                report.finished = true;
            }
            _ => {}
        }
    }

    /// Builds `jobs` now, all at once (`gpu::each_in_parallel`), each
    /// kind's shader first if it's the kind's first.
    fn build_now(
        &mut self,
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        source: &dyn Fn() -> std::borrow::Cow<'static, str>,
        jobs: Vec<(ShadingKind, LitSlot)>,
    ) {
        let jobs: Vec<_> = jobs
            .into_iter()
            .filter(|&(kind, slot)| self.built[kind as usize][slot.index()].is_none())
            .collect();
        if jobs.is_empty() {
            return;
        }
        let mut every_kind = None;
        for &(kind, _) in &jobs {
            if self.shaders[kind as usize].is_none() {
                let every_kind = every_kind.get_or_insert_with(source);
                self.shaders[kind as usize] = Some(make_shader(device, every_kind, kind));
            }
        }
        let (shaders, samples) = (&self.shaders, self.samples);
        let builds: Vec<_> = jobs
            .iter()
            .map(|&(kind, slot)| {
                let shader = shaders[kind as usize].as_ref().expect("made above");
                move || slot.build(device, shader, &layouts, samples)
            })
            .collect();
        let builds: Vec<&(dyn Fn() -> wgpu::RenderPipeline + Sync)> =
            builds.iter().map(|build| build as _).collect();
        let pipelines = gpu::each_in_parallel(gpu::is_software(device), &builds);
        for ((kind, slot), pipeline) in jobs.into_iter().zip(pipelines) {
            self.built[kind as usize][slot.index()] = Some(pipeline);
        }
        self.built_new = true;
    }

    /// Whether a stand-in lit anything since this was last asked.
    pub(super) fn take_stood_in(&mut self) -> bool {
        self.report.stood_in.swap(false, Ordering::Relaxed)
    }

    /// Whether the background ran out of work since this was last asked.
    pub(super) fn take_finished(&mut self) -> bool {
        std::mem::take(&mut self.report.finished)
    }

    /// Whether any were built since this was last asked.
    pub(super) fn take_built(&mut self) -> bool {
        std::mem::take(&mut self.built_new)
    }

    /// Lets every pipeline go, for drawing with `samples` per pixel from
    /// now on: those still drawn with are asked for again and built anew,
    /// and what the background thread had queued is dropped (what it was
    /// building for the old samples is thrown away when it comes).
    pub(super) fn set_samples(&mut self, samples: u32) {
        self.samples = samples;
        self.built = Default::default();
        self.quiet_queued = false;
        if let Some(background) = &mut self.background {
            let mut queue = background.lock();
            queue.urgent.clear();
            queue.quiet.clear();
            queue.samples = samples;
            drop(queue);
            background.on_its_way = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use wgpu::naga;

    #[test]
    fn the_background_builds_the_urgent_first_and_leaves_then_skin_before_the_rest() {
        let mut queue = Queue::default();
        let opaque = LitSlot::Opaque;
        queue
            .quiet
            .push_back((ShadingKind::Foliage, LitSlot::Capped));
        for kind in [
            ShadingKind::Toon,
            ShadingKind::Cloth,
            ShadingKind::Skin,
            ShadingKind::Hair,
            ShadingKind::Foliage,
        ] {
            queue.urgent.push_back((kind, opaque));
        }
        queue.urgent.push_back((ShadingKind::Skin, LitSlot::Capped));
        let order: Vec<_> = std::iter::from_fn(|| queue.next()).collect();
        assert_eq!(
            order,
            [
                (ShadingKind::Foliage, opaque),
                (ShadingKind::Skin, opaque),
                (ShadingKind::Skin, LitSlot::Capped),
                (ShadingKind::Hair, opaque),
                (ShadingKind::Cloth, opaque),
                (ShadingKind::Toon, opaque),
                // A quiet one only once nothing urgent waits.
                (ShadingKind::Foliage, LitSlot::Capped),
            ]
        );
    }

    #[test]
    fn the_standard_kinds_quiet_slots_come_before_any_other_kinds() {
        let order: Vec<_> = quiet_order().collect();
        let standard_last = order
            .iter()
            .rposition(|&(kind, _)| kind == ShadingKind::Standard)
            .unwrap();
        let other_first = order
            .iter()
            .position(|&(kind, _)| kind != ShadingKind::Standard)
            .unwrap();
        assert!(standard_last < other_first, "{order:?}");
        // The slots a character's double-sided clothes, skin and hair are
        // lit in at the first Play.
        for slot in [LitSlot::Whole(true), LitSlot::Prefilled(true)] {
            assert!(order.contains(&(ShadingKind::Standard, slot)), "{slot:?}");
            assert!(order.contains(&(ShadingKind::Skin, slot)), "{slot:?}");
            assert!(order.contains(&(ShadingKind::Hair, slot)), "{slot:?}");
        }
    }

    /// The expressions `function` comes to once every function it calls
    /// is copied in where it's called, as a GPU's compiler does (`memo`
    /// keeps each function's count).
    fn inlined(
        module: &naga::Module,
        function: &naga::Function,
        memo: &mut HashMap<naga::Handle<naga::Function>, u64>,
    ) -> u64 {
        fn calls(block: &naga::Block, out: &mut Vec<naga::Handle<naga::Function>>) {
            for statement in block.iter() {
                match statement {
                    naga::Statement::Call { function, .. } => out.push(*function),
                    naga::Statement::Block(block) => calls(block, out),
                    naga::Statement::If { accept, reject, .. } => {
                        calls(accept, out);
                        calls(reject, out);
                    }
                    naga::Statement::Switch { cases, .. } => {
                        for case in cases {
                            calls(&case.body, out);
                        }
                    }
                    naga::Statement::Loop {
                        body, continuing, ..
                    } => {
                        calls(body, out);
                        calls(continuing, out);
                    }
                    _ => {}
                }
            }
        }
        let mut called = Vec::new();
        calls(&function.body, &mut called);
        let mut total = function.expressions.len() as u64;
        for callee in called {
            let size = match memo.get(&callee) {
                Some(&size) => size,
                None => {
                    let size = inlined(module, &module.functions[callee], memo);
                    memo.insert(callee, size);
                    size
                }
            };
            total += size;
        }
        total
    }

    /// The largest of the lit entry points (`fs_main`, `fs_see_through`,
    /// `fs_capped`, `fs_prefilled`) in the scene shader with `kind`'s
    /// lighting, inlined.
    fn lit_size(kind: Option<ShadingKind>) -> u64 {
        let source = gpu::kind_version(gpu::SCENE_SHADER, kind.map(ShadingKind::name));
        let module = naga::front::wgsl::parse_str(&source).expect("the scene shader parses");
        let mut memo = HashMap::new();
        module
            .entry_points
            .iter()
            .filter(|entry| {
                ["fs_main", "fs_see_through", "fs_capped", "fs_prefilled"]
                    .contains(&entry.name.as_str())
            })
            .map(|entry| inlined(&module, &entry.function, &mut memo))
            .max()
            .expect("the lit entry points")
    }

    #[test]
    fn each_kind_keeps_only_its_own_lighting_beside_the_standard() {
        let call = |source: &str, name: &str| source.contains(&format!("color = {name}("));
        let all = gpu::SCENE_SHADER;
        let models = [
            (ShadingKind::Toon, "toon_surface"),
            (ShadingKind::Skin, "skin_surface"),
            (ShadingKind::Hair, "hair_surface"),
            (ShadingKind::Cloth, "cloth_surface"),
            (ShadingKind::Foliage, "lit_thin_cloth"),
            (ShadingKind::Foliage, "lit_leaf"),
        ];
        for (_, name) in models {
            assert!(call(all, name), "the whole shader lights with {name}");
        }
        for kind in ShadingKind::ALL {
            let source = gpu::kind_version(all, Some(kind.name()));
            for (model, name) in models {
                assert_eq!(
                    call(&source, name),
                    model == kind,
                    "{kind:?}'s shader and {name}"
                );
            }
            assert!(
                call(&source, "light_surface_low"),
                "{kind:?} keeps the standard"
            );
        }
    }

    #[test]
    fn each_kinds_scene_shader_is_valid() {
        for kind in ShadingKind::ALL {
            let source = gpu::kind_version(gpu::SCENE_SHADER, Some(kind.name()));
            let module = naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|error| panic!("{kind:?}: {}", error.emit_to_string(&source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|error| panic!("{kind:?}: {error:?}"));
        }
    }

    #[test]
    fn a_materials_kind_is_the_lighting_lit_pixel_picks() {
        use super::super::types::SHADING_STANDARD;
        let kind = |model, translucency| ShadingKind::of([model, translucency, 0.0, 0.0]);
        assert_eq!(kind(SHADING_STANDARD, 0.0), ShadingKind::Standard);
        assert_eq!(kind(SHADING_UNLIT, 0.5), ShadingKind::Standard);
        assert_eq!(kind(SHADING_STANDARD, 0.5), ShadingKind::Foliage);
        assert_eq!(kind(SHADING_TOON, 0.0), ShadingKind::Toon);
        assert_eq!(kind(SHADING_SKIN, 0.3), ShadingKind::Skin);
        assert_eq!(kind(SHADING_HAIR, 1.0), ShadingKind::Hair);
        assert_eq!(kind(SHADING_CLOTH, 0.2), ShadingKind::Cloth);
    }

    /// The most a kind's lit shader may come to, inlined ([`lit_size`]),
    /// and the standard kind's, which every scene builds. On a software
    /// GPU (lavapipe) memory grows with it: the shader with every kind,
    /// 386,000, built one 64x64 picture in 11.7 GB with nothing cached,
    /// and 1826's thin glass took it past 12.5 GB; the standard kind's,
    /// 101,000, in 2.3 GB (2026-12-29). Foliage's is the largest, 232,000.
    const LIT_SHADER_MOST: u64 = 260_000;
    const STANDARD_SHADER_MOST: u64 = 120_000;

    #[test]
    fn each_kinds_lit_shader_stays_small_enough_to_build() {
        for kind in ShadingKind::ALL {
            let size = lit_size(Some(kind));
            let most = if kind == ShadingKind::Standard {
                STANDARD_SHADER_MOST
            } else {
                LIT_SHADER_MOST
            };
            assert!(
                size <= most,
                "the scene shader's {kind:?} lighting comes to {size} expressions with every \
                 call copied in, past {most}: a software GPU may run out of memory building it, \
                 and every GPU takes longer. A function called from several places is copied \
                 into each: call it once with its inputs chosen (`select`), or put new lighting \
                 in a kind of its own (a `// KIND` part of `lit_pixel`, ShadingKind)"
            );
        }
    }
}
