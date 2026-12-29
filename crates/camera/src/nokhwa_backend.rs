//! Cameras on Windows (Media Foundation) and macOS (AVFoundation), through
//! the `nokhwa` crate. Its own picture decoding is off: pictures come raw
//! and [`crate::convert`] turns them into RGB, as on Linux.
//!
//! macOS asks the person once whether this program may use the camera;
//! [`cameras`] asks first, and lists nothing until they say yes.

use std::time::{Duration, Instant};

use nokhwa::pixel_format::RgbFormat;
use nokhwa::utils::{
    ApiBackend, CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType,
    Resolution,
};

use crate::{CameraInfo, Error, Frame, Request, convert};

/// Whether this program may use cameras (macOS asks the person once).
fn allowed() -> bool {
    #[cfg(target_os = "macos")]
    {
        if !nokhwa::nokhwa_check() {
            nokhwa::nokhwa_initialize(|_| {});
        }
        nokhwa::nokhwa_check()
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

pub fn cameras() -> Vec<CameraInfo> {
    if !allowed() {
        return Vec::new();
    }
    nokhwa::query(ApiBackend::Auto)
        .unwrap_or_default()
        .into_iter()
        .map(|info| CameraInfo {
            id: info.index().as_string(),
            name: info.human_name(),
        })
        .collect()
}

pub struct Camera {
    inner: nokhwa::Camera,
    opened: Instant,
}

impl Camera {
    pub fn open(id: &str, want: Request) -> Result<Camera, Error> {
        if !allowed() {
            return Err(Error::Busy(
                "this program isn't allowed to use the camera".into(),
            ));
        }
        let index = match id.parse::<u32>() {
            Ok(n) => CameraIndex::Index(n),
            Err(_) => CameraIndex::String(id.into()),
        };
        let format =
            RequestedFormat::new::<RgbFormat>(RequestedFormatType::Closest(CameraFormat::new(
                Resolution::new(want.width, want.height),
                FrameFormat::MJPEG,
                want.frame_rate,
            )));
        let mut inner = nokhwa::Camera::new(index, format).map_err(|e| match e {
            nokhwa::NokhwaError::OpenDeviceError(..) => Error::Busy(e.to_string()),
            _ => Error::NotFound(format!("{id}: {e}")),
        })?;
        inner
            .open_stream()
            .map_err(|e| Error::Busy(e.to_string()))?;
        Ok(Camera {
            inner,
            opened: Instant::now(),
        })
    }

    pub fn size(&self) -> (u32, u32) {
        let r = self.inner.resolution();
        (r.width(), r.height())
    }

    pub fn describe(&self) -> String {
        let (w, h) = self.size();
        format!(
            "{} {w} × {h} at {}",
            self.inner.frame_format(),
            self.inner.frame_rate()
        )
    }

    /// `nokhwa` waits for the next picture itself, so `timeout` isn't used.
    pub fn next(&mut self, _timeout: Duration) -> Result<Option<Frame>, Error> {
        let buffer = self
            .inner
            .frame()
            .map_err(|e| Error::Stopped(e.to_string()))?;
        let time = self.opened.elapsed().as_secs_f64();
        let (w, h) = (buffer.resolution().width(), buffer.resolution().height());
        let bytes = buffer.buffer();
        let picture = match buffer.source_frame_format() {
            FrameFormat::MJPEG => convert::mjpeg_to_rgb(bytes),
            FrameFormat::YUYV => convert::yuyv_to_rgb(bytes, w, h).map(|rgb| (w, h, rgb)),
            FrameFormat::NV12 => convert::nv12_to_rgb(bytes, w, h).map(|rgb| (w, h, rgb)),
            FrameFormat::RAWRGB => (bytes.len() >= (w * h * 3) as usize)
                .then(|| (w, h, bytes[..(w * h * 3) as usize].to_vec())),
            FrameFormat::RAWBGR => (bytes.len() >= (w * h * 3) as usize).then(|| {
                let rgb = bytes[..(w * h * 3) as usize]
                    .chunks_exact(3)
                    .flat_map(|p| [p[2], p[1], p[0]])
                    .collect();
                (w, h, rgb)
            }),
            FrameFormat::GRAY => (bytes.len() >= (w * h) as usize).then(|| {
                (
                    w,
                    h,
                    bytes[..(w * h) as usize]
                        .iter()
                        .flat_map(|&g| [g, g, g])
                        .collect(),
                )
            }),
        };
        Ok(picture.map(|(width, height, rgb)| Frame {
            width,
            height,
            rgb,
            time,
        }))
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        let _ = self.inner.stop_stream();
    }
}
