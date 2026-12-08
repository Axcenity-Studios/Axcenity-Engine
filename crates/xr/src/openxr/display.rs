//! What the session shows in the headset: the status panel and the wrist
//! menu as quad layers over passthrough (when the runtime blends layers
//! over the room) or black.

use std::sync::Arc;

use openxr as oxr;

use super::gpu::Gpu;
use crate::frame::{HandSide, Pose, TrackedFrame};
use crate::hud::{self, Image, PanelFollow};

/// Vulkan formats the pictures can go into, best first: RGBA as drawn, or
/// BGRA with red and blue swapped.
const R8G8B8A8_SRGB: u32 = 43;
const B8G8R8A8_SRGB: u32 = 50;
const R8G8B8A8_UNORM: u32 = 37;
const B8G8R8A8_UNORM: u32 = 44;

/// What the editor wants shown now.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    /// The status panel, floating ahead of the wearer.
    pub panel: Option<Arc<Image>>,
    /// The wrist menu, over that hand's palm.
    pub menu: Option<(HandSide, Arc<Image>)>,
    /// A lock badge over each hand (`[left, right]`, the wearer's own),
    /// while it's locked or being locked.
    pub badges: [Option<Arc<Image>>; 2],
}

/// One picture shown as a quad: its swapchain and what's in it.
struct Quad {
    swapchain: oxr::Swapchain<oxr::Vulkan>,
    images: Vec<u64>,
    width: u32,
    height: u32,
    /// Red and blue swapped (a BGRA swapchain).
    bgra: bool,
    /// The picture in the swapchain now, if any was released.
    holds: Option<Arc<Image>>,
}

impl Quad {
    fn new(
        session: &oxr::Session<oxr::Vulkan>,
        [width, height]: [u32; 2],
        format: u32,
    ) -> Result<Self, String> {
        let swapchain = session
            .create_swapchain(&oxr::SwapchainCreateInfo {
                create_flags: oxr::SwapchainCreateFlags::EMPTY,
                usage_flags: oxr::SwapchainUsageFlags::COLOR_ATTACHMENT
                    | oxr::SwapchainUsageFlags::TRANSFER_DST,
                format,
                sample_count: 1,
                width,
                height,
                face_count: 1,
                array_size: 1,
                mip_count: 1,
            })
            .map_err(|err| format!("swapchain: {err}"))?;
        let images = swapchain
            .enumerate_images()
            .map_err(|err| format!("swapchain images: {err}"))?;
        Ok(Self {
            swapchain,
            images,
            width,
            height,
            bgra: matches!(format, B8G8R8A8_SRGB | B8G8R8A8_UNORM),
            holds: None,
        })
    }

    /// Puts `picture` in the swapchain unless it's there already.
    fn show(&mut self, gpu: &mut Gpu, picture: &Arc<Image>) -> Result<(), String> {
        if self
            .holds
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, picture))
        {
            return Ok(());
        }
        if picture.width != self.width || picture.height != self.height {
            return Err("a picture of the wrong size for the headset".to_owned());
        }
        let index = self
            .swapchain
            .acquire_image()
            .map_err(|err| format!("acquire: {err}"))?;
        self.swapchain
            .wait_image(oxr::Duration::INFINITE)
            .map_err(|err| format!("wait: {err}"))?;
        let swapped;
        let pixels = if self.bgra {
            let mut bytes = picture.pixels.clone();
            for px in bytes.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            swapped = bytes;
            &swapped
        } else {
            &picture.pixels
        };
        let uploaded = gpu.upload(self.images[index as usize], self.width, self.height, pixels);
        // Released whatever happened: an acquired image must go back.
        self.swapchain
            .release_image()
            .map_err(|err| format!("release: {err}"))?;
        uploaded?;
        self.holds = Some(picture.clone());
        Ok(())
    }

    fn layer<'a>(
        &'a self,
        space: &'a oxr::Space,
        pose: &Pose,
        size: glam::Vec2,
    ) -> oxr::CompositionLayerQuad<'a, oxr::Vulkan> {
        oxr::CompositionLayerQuad::new()
            .layer_flags(
                oxr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA
                    | oxr::CompositionLayerFlags::UNPREMULTIPLIED_ALPHA,
            )
            .space(space)
            .eye_visibility(oxr::EyeVisibility::BOTH)
            .sub_image(
                oxr::SwapchainSubImage::new()
                    .swapchain(&self.swapchain)
                    .image_rect(oxr::Rect2Di {
                        offset: oxr::Offset2Di { x: 0, y: 0 },
                        extent: oxr::Extent2Di {
                            width: self.width as i32,
                            height: self.height as i32,
                        },
                    }),
            )
            .pose(posef(pose))
            .size(oxr::Extent2Df {
                width: size.x,
                height: size.y,
            })
    }
}

fn posef(pose: &Pose) -> oxr::Posef {
    let (p, q) = (pose.position, pose.orientation);
    oxr::Posef {
        position: oxr::Vector3f {
            x: p.x,
            y: p.y,
            z: p.z,
        },
        orientation: oxr::Quaternionf {
            x: q.x,
            y: q.y,
            z: q.z,
            w: q.w,
        },
    }
}

/// The panel, menu and lock badges, and the frame loop's ends.
pub(super) struct Display {
    panel: Quad,
    menu: Quad,
    badges: [Quad; 2],
    stream: oxr::FrameStream<oxr::Vulkan>,
    waiter: oxr::FrameWaiter,
    blend: oxr::EnvironmentBlendMode,
    follow: PanelFollow,
}

/// What a frame showed: whether the panel and menu went up.
pub(super) struct Frame {
    pub state: oxr::FrameState,
}

impl Display {
    /// Swapchains for the panel and menu on `session`, blending as
    /// `blend`.
    pub(super) fn new(
        session: &oxr::Session<oxr::Vulkan>,
        waiter: oxr::FrameWaiter,
        stream: oxr::FrameStream<oxr::Vulkan>,
        blend: oxr::EnvironmentBlendMode,
    ) -> Result<Self, String> {
        let formats = session
            .enumerate_swapchain_formats()
            .map_err(|err| format!("swapchain formats: {err}"))?;
        let format = [R8G8B8A8_SRGB, B8G8R8A8_SRGB, R8G8B8A8_UNORM, B8G8R8A8_UNORM]
            .into_iter()
            .find(|f| formats.contains(f))
            .ok_or("the runtime offers no 8-bit RGBA swapchain")?;
        Ok(Self {
            panel: Quad::new(session, hud::PANEL_PIXELS, format)?,
            menu: Quad::new(session, hud::MENU_PIXELS, format)?,
            badges: [
                Quad::new(session, hud::BADGE_PIXELS, format)?,
                Quad::new(session, hud::BADGE_PIXELS, format)?,
            ],
            stream,
            waiter,
            blend,
            follow: PanelFollow::default(),
        })
    }

    /// Waits until the runtime wants the next frame and begins it.
    pub(super) fn begin(&mut self) -> Result<Frame, oxr::sys::Result> {
        let state = self.waiter.wait()?;
        self.stream.begin()?;
        Ok(Frame { state })
    }

    /// Ends `frame` showing `shown`, placed by `tracked` (stage space).
    /// A picture that can't be shown is left out and said why.
    pub(super) fn end(
        &mut self,
        frame: Frame,
        gpu: &mut Gpu,
        stage: &oxr::Space,
        tracked: Option<&TrackedFrame>,
        shown: &Shown,
    ) -> Result<Option<String>, oxr::sys::Result> {
        let mut problem = None;
        let head = tracked.and_then(|frame| frame.head);
        let mut panel_at = None;
        let mut menu_at = None;
        let mut badges_at = [None; 2];
        if frame.state.should_render
            && let Some(head) = head
        {
            if let Some(picture) = &shown.panel {
                match self.panel.show(gpu, picture) {
                    Ok(()) => panel_at = Some(self.follow.update(&head)),
                    Err(why) => problem = Some(why),
                }
            }
            if let Some((side, picture)) = &shown.menu
                && let Some(hand) = tracked.and_then(|f| f.hands[side.index()])
            {
                match self.menu.show(gpu, picture) {
                    Ok(()) => menu_at = Some(hud::menu_pose(&hand, &head)),
                    Err(why) => problem = Some(why),
                }
            }
            for side in HandSide::BOTH {
                let s = side.index();
                if let Some(picture) = &shown.badges[s]
                    && let Some(hand) = tracked.and_then(|f| f.hands[s])
                {
                    match self.badges[s].show(gpu, picture) {
                        Ok(()) => badges_at[s] = Some(hud::badge_pose(&hand, &head)),
                        Err(why) => problem = Some(why),
                    }
                }
            }
        }
        let panel = panel_at.map(|pose| self.panel.layer(stage, &pose, hud::PANEL_SIZE));
        let menu = menu_at.map(|pose| self.menu.layer(stage, &pose, hud::MENU_SIZE));
        let badges: Vec<_> = self
            .badges
            .iter()
            .zip(badges_at)
            .filter_map(|(quad, at)| Some(quad.layer(stage, &at?, hud::BADGE_SIZE)))
            .collect();
        // Later layers draw over earlier ones: the menu and badges over
        // the panel.
        let layers: Vec<&oxr::CompositionLayerBase<'_, oxr::Vulkan>> = panel
            .iter()
            .chain(badges.iter())
            .chain(menu.iter())
            .map(|layer| &**layer)
            .collect();
        self.stream
            .end(frame.state.predicted_display_time, self.blend, &layers)?;
        Ok(problem)
    }
}
