//! The renderer's side of the upscaling settings that isn't a pass of its
//! own: the texture mip bias while the scene is drawn smaller than the
//! output. The passes are FSR 1's in `post.rs` (`upscale.wgsl`) and TAA's
//! in `temporal.rs`; behavior in `docs/rendering/upscaling.md`.

use std::sync::OnceLock;

/// The mip bias surface textures are read with this frame (`Frame::noise.z`,
/// shader.wgsl's `mip_bias`): `render_types::texture_mip_bias` for the
/// scene's width against the output's, or 0 when it isn't smaller.
/// `AXCENITY_MIP_BIAS_EXTRA` (a number) replaces what a temporal upscaler
/// adds and adds it to FSR 1's too, and `AXCENITY_NO_MIP_BIAS` leaves the
/// bias out, for measuring.
pub(super) fn mip_bias(scene: (u32, u32), output: (u32, u32), temporal: bool) -> f32 {
    #[cfg(test)]
    if NO_MIP_BIAS.with(std::cell::Cell::get) {
        return 0.0;
    }
    if scene.0 >= output.0 || output.0 == 0 || measured_off() {
        return 0.0;
    }
    let scale = scene.0 as f32 / output.0 as f32;
    match measured_extra() {
        Some(extra) => crate::texture_mip_bias(scale, false) + extra,
        None => crate::texture_mip_bias(scale, temporal),
    }
}

#[cfg(test)]
thread_local! {
    /// Draws on this thread without the mip bias, as before it, so a test
    /// can compare the two.
    pub(super) static NO_MIP_BIAS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `AXCENITY_NO_MIP_BIAS` (set to anything) draws without the bias, as
/// before it, for measuring.
fn measured_off() -> bool {
    static OFF: OnceLock<bool> = OnceLock::new();
    *OFF.get_or_init(|| std::env::var_os("AXCENITY_NO_MIP_BIAS").is_some())
}

fn measured_extra() -> Option<f32> {
    static EXTRA: OnceLock<Option<f32>> = OnceLock::new();
    *EXTRA.get_or_init(|| {
        std::env::var("AXCENITY_MIP_BIAS_EXTRA")
            .ok()
            .and_then(|value| value.trim().parse::<f32>().ok())
            .filter(|extra| extra.is_finite())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mip_bias_is_the_scale_below_full_size_and_nothing_at_it() {
        assert_eq!(mip_bias((1920, 1080), (1920, 1080), true), 0.0);
        assert_eq!(mip_bias((2880, 1620), (1920, 1080), false), 0.0);
        if measured_extra().is_none() {
            assert_eq!(mip_bias((960, 540), (1920, 1080), false), -1.0);
            assert_eq!(
                mip_bias((960, 540), (1920, 1080), true),
                -1.0 + axcenity_render_types::TEMPORAL_EXTRA_MIP_BIAS
            );
        }
    }
}
