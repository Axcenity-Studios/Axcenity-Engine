//! A graphics device a VR headset shows pictures from (VR play, VR1).
//!
//! A headset's OpenXR runtime only shows pictures drawn on a Vulkan
//! device it helped make: it picks the graphics card, and adds what it
//! needs to the instance and the device (`XR_KHR_vulkan_enable2`). So
//! here the runtime makes both, from what wgpu would have asked for
//! itself, and wgpu is handed the result. The session is made on that
//! device, and each picture of its swapchains is wrapped as a wgpu
//! texture, so the scene is drawn straight into what the runtime shows.
//!
//! This is the crate's one module that handles raw Vulkan and OpenXR
//! handles (decision VD4 of the VR play plan): nothing checks them but
//! the rules written at each `unsafe` block.
#![allow(unsafe_code)]

use std::ffi::CStr;

use anyhow::{Context, Result, anyhow, bail};
use ash::vk::{self, Handle};
use openxr as oxr;
use wgpu::hal;
use wgpu::hal::api::Vulkan;

/// What a headset session is driven through, for the host's XR code:
/// made on the renderer's device, which it keeps alive until the session
/// is gone.
pub struct HeadsetLink {
    pub session: oxr::Session<oxr::Vulkan>,
    pub waiter: oxr::FrameWaiter,
    pub stream: oxr::FrameStream<oxr::Vulkan>,
    /// The Vulkan format to make each eye's swapchain with: the one the
    /// renderer's pipelines were made for.
    pub format: u32,
}

/// The device the runtime made, as wgpu's, and the session on it.
pub(crate) struct HeadsetGraphics {
    pub(crate) instance: wgpu::Instance,
    pub(crate) adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    pub(crate) link: HeadsetLink,
    /// `link.format` as wgpu names it.
    pub(crate) format: wgpu::TextureFormat,
}

/// The eye picture formats the scene can be drawn into, best first, as
/// Vulkan and wgpu name them. Both are sRGB, as a window's surface is: the
/// last pass writes linear light and the GPU encodes it.
const EYE_FORMATS: [(vk::Format, wgpu::TextureFormat); 2] = [
    (
        vk::Format::R8G8B8A8_SRGB,
        wgpu::TextureFormat::Rgba8UnormSrgb,
    ),
    (
        vk::Format::B8G8R8A8_SRGB,
        wgpu::TextureFormat::Bgra8UnormSrgb,
    ),
];

/// The first of [`EYE_FORMATS`] among `offered` (Vulkan format numbers, as
/// a session lists them).
pub(crate) fn eye_format(offered: &[u32]) -> Option<(vk::Format, wgpu::TextureFormat)> {
    EYE_FORMATS
        .into_iter()
        .find(|(format, _)| offered.contains(&(format.as_raw() as u32)))
}

/// The Vulkan version the instance is made for: the newest wgpu-hal works
/// with (1.3), or the runtime's newest if that's older.
fn api_version(max: oxr::Version) -> u32 {
    let wgpu_newest = vk::API_VERSION_1_3;
    let runtime_newest = vk::make_api_version(0, max.major().into(), max.minor().into(), 0);
    wgpu_newest.min(runtime_newest)
}

/// Opens the graphics device `xr`'s runtime wants for `system` (a
/// headset), with the features `descriptor` picks for its card, and makes
/// a session on it.
pub(crate) fn open(
    xr: &oxr::Instance,
    system: oxr::SystemId,
    descriptor: impl FnOnce(&wgpu::Adapter) -> wgpu::DeviceDescriptor<'static>,
) -> Result<HeadsetGraphics> {
    if !xr.exts().khr_vulkan_enable2.is_some() {
        bail!("the headset's runtime can't share a Vulkan device (no XR_KHR_vulkan_enable2)");
    }
    let requirements = xr
        .graphics_requirements::<oxr::Vulkan>(system)
        .context("the headset's runtime didn't say which Vulkan it needs")?;
    let flags = wgpu::InstanceFlags::empty();

    // SAFETY: the system's Vulkan loader conforms to the Vulkan
    // specification.
    let entry = unsafe { ash::Entry::load() }.context("no Vulkan on this computer")?;
    // SAFETY: `entry` is a loaded Vulkan library.
    let driver_version = match unsafe { entry.try_enumerate_instance_version() } {
        Ok(Some(version)) => version,
        _ => vk::API_VERSION_1_0,
    };
    if driver_version < vk::API_VERSION_1_1 {
        bail!("VR needs Vulkan 1.1 or newer on this computer");
    }
    let api = api_version(requirements.max_api_version_supported);
    let least = requirements.min_api_version_supported;
    if api < vk::make_api_version(0, least.major().into(), least.minor().into(), 0) {
        bail!("the headset's runtime needs Vulkan {least} or newer");
    }
    let instance_version = driver_version.min(api);

    // The instance: what wgpu would enable, plus what the runtime adds.
    let extensions = hal::vulkan::Instance::desired_extensions(&entry, instance_version, flags)
        .map_err(|err| anyhow!("Vulkan's extensions: {err}"))?;
    let extension_names: Vec<_> = extensions.iter().map(|name| name.as_ptr()).collect();
    let application = vk::ApplicationInfo::default()
        .application_name(c"Axcenity")
        .application_version(1)
        .engine_name(c"Axcenity")
        .engine_version(1)
        .api_version(api);
    let instance_info = vk::InstanceCreateInfo::default()
        .application_info(&application)
        .enabled_extension_names(&extension_names);
    let get_instance_proc_addr = entry.static_fn().get_instance_proc_addr;
    // SAFETY: `instance_info` is a valid `VkInstanceCreateInfo` that lives
    // through the call, and the function pointer is the loader's own
    // `vkGetInstanceProcAddr`; ash's and OpenXR's types for both have the
    // same layout (they are the C types). The runtime returns an instance
    // made from them with its own extensions added.
    let raw_instance = unsafe {
        xr.create_vulkan_instance(
            system,
            std::mem::transmute::<
                vk::PFN_vkGetInstanceProcAddr,
                oxr::sys::platform::VkGetInstanceProcAddr,
            >(get_instance_proc_addr),
            (&raw const instance_info).cast(),
        )
    }
    .context("the headset's runtime couldn't make a Vulkan instance")?
    .map_err(|err| anyhow!("Vulkan instance: {}", vk::Result::from_raw(err)))?;
    // SAFETY: `raw_instance` is the live instance just made, from `entry`.
    let vk_instance = unsafe {
        ash::Instance::load(
            entry.static_fn(),
            vk::Instance::from_raw(raw_instance as u64),
        )
    };
    // SAFETY: the instance was made from `entry` for `instance_version`
    // with every one of `extensions` enabled (the runtime only adds to
    // them) and `flags`. With no drop callback wgpu-hal owns the instance
    // from here and destroys it after everything made from it.
    let hal_instance = unsafe {
        hal::vulkan::Instance::from_raw(
            entry.clone(),
            vk_instance.clone(),
            instance_version,
            0,
            None,
            extensions,
            flags,
            wgpu::MemoryBudgetThresholds::default(),
            false,
            None,
        )
    }
    .map_err(|err| anyhow!("wgpu couldn't use the headset's Vulkan instance: {err}"))?;

    // The card the headset is plugged into (or streams from).
    // SAFETY: `raw_instance` is live, and was made by this runtime.
    let raw_card = unsafe { xr.vulkan_graphics_device(system, raw_instance) }
        .context("the headset's runtime didn't pick a graphics card")?;
    let card = vk::PhysicalDevice::from_raw(raw_card as u64);
    let exposed = hal_instance
        .expose_adapter(card)
        .context("wgpu can't draw on the headset's graphics card")?;
    // SAFETY: `hal_instance` and `exposed` are wgpu-hal's own, made above.
    let instance = unsafe { wgpu::Instance::from_hal::<Vulkan>(hal_instance) };
    // SAFETY: as above; the adapter is of that instance.
    let adapter = unsafe { instance.create_adapter_from_hal(exposed) };
    let descriptor = descriptor(&adapter);

    // The device: what wgpu would enable for these features, plus what
    // the runtime adds. wgpu-hal uses the first queue family, as it does
    // when it opens a device itself.
    let family = 0;
    // SAFETY: `vk_instance` and `card` are live.
    let families = unsafe { vk_instance.get_physical_device_queue_family_properties(card) };
    if !families
        .first()
        .is_some_and(|family| family.queue_flags.contains(vk::QueueFlags::GRAPHICS))
    {
        bail!("the headset's graphics card has no drawing queue wgpu can use");
    }
    let (raw_device, opened) = {
        // SAFETY: the adapter was made by the Vulkan backend just above.
        let hal_adapter = unsafe { adapter.as_hal::<Vulkan>() }
            .context("the headset's adapter isn't a Vulkan one")?;
        let extensions: Vec<&'static CStr> =
            hal_adapter.required_device_extensions(descriptor.required_features);
        let mut features =
            hal_adapter.physical_device_features(&extensions, descriptor.required_features);
        let extension_names: Vec<_> = extensions.iter().map(|name| name.as_ptr()).collect();
        let priorities = [1.0];
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&priorities)];
        let device_info = features.add_to_device_create(
            vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_extension_names(&extension_names),
        );
        // SAFETY: `device_info` is a valid `VkDeviceCreateInfo` that lives
        // through the call; `card` is the runtime's pick on the instance
        // it made; the pointer types match as for the instance.
        let raw_device = unsafe {
            xr.create_vulkan_device(
                system,
                std::mem::transmute::<
                    vk::PFN_vkGetInstanceProcAddr,
                    oxr::sys::platform::VkGetInstanceProcAddr,
                >(get_instance_proc_addr),
                raw_card,
                (&raw const device_info).cast(),
            )
        }
        .context("the headset's runtime couldn't make a Vulkan device")?
        .map_err(|err| anyhow!("Vulkan device: {}", vk::Result::from_raw(err)))?;
        // SAFETY: `raw_device` is the live device just made on `vk_instance`.
        let vk_device = unsafe {
            ash::Device::load(
                vk_instance.fp_v1_0(),
                vk::Device::from_raw(raw_device as u64),
            )
        };
        // SAFETY: the device was made on this adapter's card with queue
        // family `family`, every one of `extensions` and the features of
        // `physical_device_features` (the runtime only adds to them).
        // With no drop callback wgpu-hal owns the device from here.
        let opened = unsafe {
            hal_adapter.device_from_raw(
                vk_device,
                None,
                &extensions,
                descriptor.required_features,
                &descriptor.required_limits,
                &descriptor.memory_hints,
                family,
                0,
            )
        }
        .map_err(|err| anyhow!("wgpu couldn't use the headset's Vulkan device: {err}"))?;
        (raw_device, opened)
    };
    // SAFETY: `opened` is the device and queue made on `adapter` above,
    // with the descriptor's features and limits.
    let (device, queue) = unsafe { adapter.create_device_from_hal(opened, &descriptor) }
        .context("could not open the headset's graphics device")?;

    // The session, on that device. It keeps the device and instance alive
    // (the guard is dropped once the session is destroyed), as OpenXR
    // requires: a session's graphics device must outlive it.
    let binding = oxr::vulkan::SessionCreateInfo {
        instance: raw_instance,
        physical_device: raw_card,
        device: raw_device,
        queue_family_index: family,
        queue_index: 0,
    };
    // SAFETY: the handles are the live instance, card and device made
    // above by this runtime for `system`; the guard keeps them alive for
    // as long as the session.
    let (session, waiter, stream) = unsafe {
        xr.create_session_with_guard::<oxr::Vulkan>(
            system,
            &binding,
            Box::new((device.clone(), instance.clone())),
        )
    }
    .context("the headset's runtime couldn't start a session")?;
    let offered = session
        .enumerate_swapchain_formats()
        .context("the headset's runtime didn't list its picture formats")?;
    let (vk_format, format) = eye_format(&offered)
        .with_context(|| format!("the headset offers no sRGB picture format ({offered:?})"))?;
    Ok(HeadsetGraphics {
        instance,
        adapter,
        device,
        queue,
        link: HeadsetLink {
            session,
            waiter,
            stream,
            format: vk_format.as_raw() as u32,
        },
        format,
    })
}

/// Each picture of `swapchain` (made on `device`'s session, `format`,
/// `width` × `height`, one layer, usable as a colour target and sampled)
/// as a wgpu texture. The textures don't own the pictures: drop them
/// before the swapchain.
pub(crate) fn eye_textures(
    device: &wgpu::Device,
    swapchain: &oxr::Swapchain<oxr::Vulkan>,
    format: wgpu::TextureFormat,
    (width, height): (u32, u32),
) -> Result<Vec<wgpu::Texture>> {
    let images = swapchain
        .enumerate_images()
        .context("the headset's runtime didn't hand over an eye's pictures")?;
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let hal_textures: Vec<_> = {
        // SAFETY: only used to wrap images below; the device is Vulkan's
        // when it came from [`open`].
        let hal_device = unsafe { device.as_hal::<Vulkan>() }
            .context("the headset's device isn't a Vulkan one")?;
        images
            .into_iter()
            .map(|image| {
                let descriptor = hal::TextureDescriptor {
                    label: Some("eye picture"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUses::COLOR_TARGET | wgpu::TextureUses::RESOURCE,
                    memory_flags: hal::MemoryFlags::empty(),
                    view_formats: Vec::new(),
                };
                // SAFETY: the image is a swapchain's, made by the runtime
                // as `descriptor` says (the caller's promise). The drop
                // callback and `External` say wgpu owns neither the image
                // nor its memory: the swapchain does.
                unsafe {
                    hal_device.texture_from_raw(
                        vk::Image::from_raw(image),
                        &descriptor,
                        Some(Box::new(|| {})),
                        hal::vulkan::TextureMemory::External,
                    )
                }
            })
            .collect()
    };
    Ok(hal_textures
        .into_iter()
        .map(|texture| {
            let descriptor = wgpu::TextureDescriptor {
                label: Some("eye picture"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            };
            // SAFETY: `texture` was made on this device just above, as
            // `descriptor` says. Its contents are unknown until drawn.
            unsafe {
                device.create_texture_from_hal::<Vulkan>(
                    texture,
                    &descriptor,
                    wgpu::TextureUses::UNINITIALIZED,
                )
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_srgb_eye_format_is_picked_rgba_first() {
        let rgba = vk::Format::R8G8B8A8_SRGB.as_raw() as u32;
        let bgra = vk::Format::B8G8R8A8_SRGB.as_raw() as u32;
        let linear = vk::Format::R8G8B8A8_UNORM.as_raw() as u32;
        assert_eq!(
            eye_format(&[linear, bgra, rgba]).map(|(_, format)| format),
            Some(wgpu::TextureFormat::Rgba8UnormSrgb)
        );
        assert_eq!(
            eye_format(&[bgra, linear]).map(|(_, format)| format),
            Some(wgpu::TextureFormat::Bgra8UnormSrgb)
        );
        assert_eq!(eye_format(&[linear]), None);
    }

    #[test]
    fn the_instance_is_made_for_vulkan_1_3_or_the_runtimes_newest() {
        assert_eq!(api_version(oxr::Version::new(1, 2, 0)), vk::API_VERSION_1_2);
        assert_eq!(api_version(oxr::Version::new(1, 4, 0)), vk::API_VERSION_1_3);
        // Monado says "any": 1023.1023.
        assert_eq!(
            api_version(oxr::Version::new(1023, 1023, 0)),
            vk::API_VERSION_1_3
        );
    }
}
