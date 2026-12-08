//! The in-headset panel's own small Vulkan device: OpenXR picks the GPU
//! and makes the instance and device (`XR_KHR_vulkan_enable2`), and the
//! panel's pictures are copied into the runtime's swapchain images. No
//! drawing on the GPU: the pictures are drawn on the CPU (`hud`).

use ash::vk::{self, Handle};
use openxr as oxr;

/// Vulkan, enough to copy pictures into swapchain images.
pub(super) struct Gpu {
    _entry: ash::Entry,
    instance: ash::Instance,
    physical: vk::PhysicalDevice,
    device: ash::Device,
    family: u32,
    queue: vk::Queue,
    pool: vk::CommandPool,
    command: vk::CommandBuffer,
    fence: vk::Fence,
    staging: Option<Staging>,
}

/// A buffer the CPU writes pictures into, mapped for good.
struct Staging {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    size: u64,
    mapped: *mut u8,
}

fn vk_error(what: &str) -> impl Fn(vk::Result) -> String + '_ {
    move |err| format!("{what}: {err}")
}

impl Gpu {
    /// Makes the device the runtime wants for `system`.
    pub(super) fn create(instance: &oxr::Instance, system: oxr::SystemId) -> Result<Self, String> {
        let requirements = instance
            .graphics_requirements::<oxr::Vulkan>(system)
            .map_err(|err| format!("Vulkan requirements: {err}"))?;
        let wanted = oxr::Version::new(1, 1, 0).max(requirements.min_api_version_supported);
        if wanted.major() > requirements.max_api_version_supported.major() {
            return Err(format!(
                "the runtime wants Vulkan {} to {}",
                requirements.min_api_version_supported, requirements.max_api_version_supported
            ));
        }
        let api = vk::make_api_version(0, wanted.major().into(), wanted.minor().into(), 0);
        // SAFETY: loads the system's Vulkan loader, which conforms to the
        // Vulkan specification. Every handle made below comes from the
        // runtime for this system, is used on this thread only, and is
        // destroyed in `Drop` after the session that uses it.
        unsafe {
            let entry = ash::Entry::load().map_err(|err| format!("no Vulkan: {err}"))?;
            let app = vk::ApplicationInfo::default()
                .application_name(c"Axcenity XR")
                .api_version(api);
            let create = vk::InstanceCreateInfo::default().application_info(&app);
            let get_proc = entry.static_fn().get_instance_proc_addr;
            let raw = instance
                .create_vulkan_instance(
                    system,
                    std::mem::transmute::<
                        vk::PFN_vkGetInstanceProcAddr,
                        oxr::sys::platform::VkGetInstanceProcAddr,
                    >(get_proc),
                    &create as *const _ as *const _,
                )
                .map_err(|err| format!("Vulkan instance: {err}"))?
                .map_err(|err| format!("Vulkan instance: {}", vk::Result::from_raw(err)))?;
            let vk_instance =
                ash::Instance::load(entry.static_fn(), vk::Instance::from_raw(raw as _));
            let made = Self::device(instance, system, &entry, vk_instance.clone(), get_proc);
            match made {
                Ok((physical, device, family)) => {
                    let queue = device.get_device_queue(family, 0);
                    let mut gpu = Self {
                        _entry: entry,
                        instance: vk_instance,
                        physical,
                        device,
                        family,
                        queue,
                        pool: vk::CommandPool::null(),
                        command: vk::CommandBuffer::null(),
                        fence: vk::Fence::null(),
                        staging: None,
                    };
                    gpu.commands()?;
                    Ok(gpu)
                }
                Err(err) => {
                    vk_instance.destroy_instance(None);
                    Err(err)
                }
            }
        }
    }

    /// The runtime's GPU, and a device with one graphics queue on it.
    ///
    /// # Safety
    /// `vk_instance` was made by the runtime for `system`.
    unsafe fn device(
        instance: &oxr::Instance,
        system: oxr::SystemId,
        _entry: &ash::Entry,
        vk_instance: ash::Instance,
        get_proc: vk::PFN_vkGetInstanceProcAddr,
    ) -> Result<(vk::PhysicalDevice, ash::Device, u32), String> {
        unsafe {
            let physical = vk::PhysicalDevice::from_raw(
                instance
                    .vulkan_graphics_device(system, vk_instance.handle().as_raw() as _)
                    .map_err(|err| format!("Vulkan GPU: {err}"))? as _,
            );
            let family = vk_instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|family| family.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .ok_or("the GPU has no graphics queue")? as u32;
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&[1.0])];
            let create = vk::DeviceCreateInfo::default().queue_create_infos(&queues);
            let raw = instance
                .create_vulkan_device(
                    system,
                    std::mem::transmute::<
                        vk::PFN_vkGetInstanceProcAddr,
                        oxr::sys::platform::VkGetInstanceProcAddr,
                    >(get_proc),
                    physical.as_raw() as _,
                    &create as *const _ as *const _,
                )
                .map_err(|err| format!("Vulkan device: {err}"))?
                .map_err(|err| format!("Vulkan device: {}", vk::Result::from_raw(err)))?;
            let device = ash::Device::load(vk_instance.fp_v1_0(), vk::Device::from_raw(raw as _));
            Ok((physical, device, family))
        }
    }

    fn commands(&mut self) -> Result<(), String> {
        // SAFETY: the device is live; what's made here is destroyed in Drop.
        unsafe {
            self.pool = self
                .device
                .create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .queue_family_index(self.family)
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                    None,
                )
                .map_err(vk_error("command pool"))?;
            self.command = self
                .device
                .allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(self.pool)
                        .command_buffer_count(1),
                )
                .map_err(vk_error("command buffer"))?[0];
            self.fence = self
                .device
                .create_fence(&vk::FenceCreateInfo::default(), None)
                .map_err(vk_error("fence"))?;
        }
        Ok(())
    }

    /// What `session` needs to be made on this device.
    pub(super) fn session_info(&self) -> oxr::vulkan::SessionCreateInfo {
        oxr::vulkan::SessionCreateInfo {
            instance: self.instance.handle().as_raw() as _,
            physical_device: self.physical.as_raw() as _,
            device: self.device.handle().as_raw() as _,
            queue_family_index: self.family,
            queue_index: 0,
        }
    }

    /// A staging buffer of at least `size` bytes.
    fn staging(&mut self, size: u64) -> Result<&Staging, String> {
        if self.staging.as_ref().is_some_and(|s| s.size >= size) {
            return Ok(self.staging.as_ref().expect("checked"));
        }
        self.free_staging();
        // SAFETY: the device is live; the buffer is freed in Drop or when
        // a bigger one replaces it, after the queue is idle.
        unsafe {
            let buffer = self
                .device
                .create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(size)
                        .usage(vk::BufferUsageFlags::TRANSFER_SRC)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE),
                    None,
                )
                .map_err(vk_error("staging buffer"))?;
            let needs = self.device.get_buffer_memory_requirements(buffer);
            let types = self
                .instance
                .get_physical_device_memory_properties(self.physical);
            let wanted =
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let Some(kind) = (0..types.memory_type_count).find(|&i| {
                needs.memory_type_bits & (1 << i) != 0
                    && types.memory_types[i as usize]
                        .property_flags
                        .contains(wanted)
            }) else {
                self.device.destroy_buffer(buffer, None);
                return Err("no memory the CPU can write for the panel".to_owned());
            };
            let memory = match self.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(needs.size)
                    .memory_type_index(kind),
                None,
            ) {
                Ok(memory) => memory,
                Err(err) => {
                    self.device.destroy_buffer(buffer, None);
                    return Err(format!("staging memory: {err}"));
                }
            };
            let mapped = self
                .device
                .bind_buffer_memory(buffer, memory, 0)
                .and_then(|()| {
                    self.device
                        .map_memory(memory, 0, size, vk::MemoryMapFlags::empty())
                });
            match mapped {
                Ok(mapped) => {
                    self.staging = Some(Staging {
                        buffer,
                        memory,
                        size,
                        mapped: mapped.cast(),
                    });
                    Ok(self.staging.as_ref().expect("just made"))
                }
                Err(err) => {
                    self.device.destroy_buffer(buffer, None);
                    self.device.free_memory(memory, None);
                    Err(format!("staging map: {err}"))
                }
            }
        }
    }

    fn free_staging(&mut self) {
        if let Some(staging) = self.staging.take() {
            // SAFETY: nothing on the queue uses it once it's idle.
            unsafe {
                let _ = self.device.queue_wait_idle(self.queue);
                self.device.unmap_memory(staging.memory);
                self.device.destroy_buffer(staging.buffer, None);
                self.device.free_memory(staging.memory, None);
            }
        }
    }

    /// Copies `pixels` (`width × height`, 4 bytes each) into `image` (a
    /// swapchain image the runtime handed out and waited for), leaving it
    /// as OpenXR wants it back: ready for colour attachment.
    pub(super) fn upload(
        &mut self,
        image: u64,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<(), String> {
        let size = (width * height * 4) as u64;
        if pixels.len() as u64 != size {
            return Err("the picture is the wrong size".to_owned());
        }
        let buffer = {
            let staging = self.staging(size)?;
            // SAFETY: the mapping is at least `size` bytes, and the GPU
            // isn't reading it (each upload waits for the last).
            unsafe {
                std::ptr::copy_nonoverlapping(pixels.as_ptr(), staging.mapped, pixels.len());
            }
            staging.buffer
        };
        let image = vk::Image::from_raw(image);
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);
        // SAFETY: every handle is live; the command buffer is idle (the last
        // upload was waited for) and is waited for again below.
        unsafe {
            let d = &self.device;
            d.reset_command_buffer(self.command, vk::CommandBufferResetFlags::empty())
                .map_err(vk_error("reset"))?;
            d.begin_command_buffer(
                self.command,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )
            .map_err(vk_error("begin"))?;
            d.cmd_pipeline_barrier(
                self.command,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[vk::ImageMemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::empty())
                    .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(image)
                    .subresource_range(range)],
            );
            d.cmd_copy_buffer_to_image(
                self.command,
                buffer,
                image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[vk::BufferImageCopy::default()
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .layer_count(1),
                    )
                    .image_extent(vk::Extent3D {
                        width,
                        height,
                        depth: 1,
                    })],
            );
            d.cmd_pipeline_barrier(
                self.command,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[vk::ImageMemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
                    .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(image)
                    .subresource_range(range)],
            );
            d.end_command_buffer(self.command)
                .map_err(vk_error("end"))?;
            let commands = [self.command];
            d.queue_submit(
                self.queue,
                &[vk::SubmitInfo::default().command_buffers(&commands)],
                self.fence,
            )
            .map_err(vk_error("submit"))?;
            d.wait_for_fences(&[self.fence], true, 1_000_000_000)
                .map_err(vk_error("wait"))?;
            d.reset_fences(&[self.fence]).map_err(vk_error("fence"))?;
        }
        Ok(())
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.free_staging();
        // SAFETY: the session that used the device is gone (`Link` drops
        // this last) and the queue is idle.
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_fence(self.fence, None);
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}
