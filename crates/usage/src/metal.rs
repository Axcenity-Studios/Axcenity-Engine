//! The video memory the process's Metal device holds (macOS): Metal hands
//! every caller the same device object for a GPU, so the system default
//! device's `currentAllocatedSize` counts wgpu's buffers and textures too.
//! Apple's GPUs share memory with the processor: there's no card total.

use objc2_metal::{MTLCreateSystemDefaultDevice, MTLDevice};

pub struct Device(Option<objc2::rc::Retained<objc2::runtime::ProtocolObject<dyn MTLDevice>>>);

impl Device {
    pub fn new() -> Self {
        Self(MTLCreateSystemDefaultDevice())
    }

    /// Bytes allocated through the device, or `None` without Metal.
    pub fn allocated(&self) -> Option<u64> {
        self.0
            .as_ref()
            .map(|device| device.currentAllocatedSize() as u64)
            .filter(|&bytes| bytes > 0)
    }
}
