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
    const ALL: [Self; LIT_SLOTS] = [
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

/// Each kind's lit pipelines that have been built, and those asked for
/// that haven't.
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
        }
    }

    /// The pipeline of `kind` and `slot`, if it's built. If not, it's
    /// noted, to be built before the next frame, and the batch is skipped
    /// this one (only a pass [`LitPipelines::want`] didn't look ahead for:
    /// the scene pass asks for what it will draw first).
    pub(super) fn get(&self, kind: ShadingKind, slot: LitSlot) -> Option<&wgpu::RenderPipeline> {
        let built = self.built[kind as usize][slot.index()].as_ref();
        if built.is_none() {
            self.wanted.fetch_or(bit(kind, slot), Ordering::Relaxed);
        }
        built
    }

    /// Notes that `kind`'s `slot` will be drawn with, if it isn't built.
    pub(super) fn want(&self, kind: ShadingKind, slot: LitSlot) {
        let _ = self.get(kind, slot);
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

    /// Builds every pipeline asked for since the last call, all at once
    /// (`gpu::each_in_parallel`), each kind's shader first if it's the
    /// kind's first, with `layouts` the frame's, the material's and the
    /// skin's bindings. `source` gives the scene shader with every kind in
    /// it, asked only when a kind's shader is made.
    pub(super) fn build_wanted(
        &mut self,
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        source: impl Fn() -> std::borrow::Cow<'static, str>,
    ) {
        let wanted = self.wanted.swap(0, Ordering::Relaxed);
        if wanted == 0 {
            return;
        }
        let mut jobs = Vec::new();
        let mut every_kind = None;
        for kind in ShadingKind::ALL {
            let slots: Vec<LitSlot> = LitSlot::ALL
                .into_iter()
                .filter(|&slot| wanted & bit(kind, slot) != 0)
                .filter(|&slot| self.built[kind as usize][slot.index()].is_none())
                .collect();
            if slots.is_empty() {
                continue;
            }
            if self.shaders[kind as usize].is_none() {
                let every_kind = every_kind.get_or_insert_with(&source);
                let source = gpu::kind_version(every_kind, Some(kind.name()));
                let label = format!("scene ({})", kind.name());
                self.shaders[kind as usize] =
                    Some(device.create_shader_module(wgpu::ShaderModuleDescriptor {
                        label: Some(&label),
                        source: wgpu::ShaderSource::Wgsl(gpu::for_this_device(&source)),
                    }));
            }
            jobs.extend(slots.into_iter().map(|slot| (kind, slot)));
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

    /// Whether any were built since this was last asked.
    pub(super) fn take_built(&mut self) -> bool {
        std::mem::take(&mut self.built_new)
    }

    /// Lets every pipeline go, for drawing with `samples` per pixel from
    /// now on: those still drawn with are asked for again and built anew.
    pub(super) fn set_samples(&mut self, samples: u32) {
        self.samples = samples;
        self.built = Default::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use wgpu::naga;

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
