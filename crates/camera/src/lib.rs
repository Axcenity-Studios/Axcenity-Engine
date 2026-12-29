//! Axcenity camera: pictures from a webcam (or a phone used as one), for
//! face capture (`docs/research/face-capture.md`, stage C3).
//!
//! [`cameras`] lists what is plugged in, and [`Camera::open`] starts one;
//! [`Camera::next`] then gives each new picture as RGB. On Linux it talks
//! to the kernel's video devices (V4L2) directly, so building it needs no
//! C headers or tools; on Windows (Media Foundation) and macOS
//! (AVFoundation) it goes through the `nokhwa` crate.
//!
//! Pictures never leave this computer: nothing here saves or sends them.

#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
mod linux;
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
use linux as backend;

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod nokhwa_backend;
#[cfg(any(target_os = "windows", target_os = "macos"))]
use nokhwa_backend as backend;

#[cfg(not(any(
    all(target_os = "linux", target_pointer_width = "64"),
    target_os = "windows",
    target_os = "macos"
)))]
mod unsupported;
#[cfg(not(any(
    all(target_os = "linux", target_pointer_width = "64"),
    target_os = "windows",
    target_os = "macos"
)))]
use unsupported as backend;

pub mod convert;

use std::time::Duration;

/// Something went wrong with a camera.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no camera called {0}")]
    NotFound(String),
    #[error("the camera is in use by another program, or can't be opened: {0}")]
    Busy(String),
    #[error("the camera gives no picture format this can read ({0})")]
    NoFormat(String),
    #[error("the camera stopped: {0}")]
    Stopped(String),
    #[error("cameras aren't supported on this system yet")]
    Unsupported,
}

/// A camera that's plugged in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraInfo {
    /// What to pass to [`Camera::open`]: on Linux the device's path
    /// (`/dev/video0`), elsewhere the system's own index.
    pub id: String,
    /// Its name, as the system gives it.
    pub name: String,
}

/// What to ask a camera for. It gives the nearest it can.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
}

impl Default for Request {
    /// 1280 × 720 at 30 a second: what most webcams give, and enough for
    /// the face tracker (it reads a 256 × 256 crop of the face).
    fn default() -> Request {
        Request {
            width: 1280,
            height: 720,
            frame_rate: 30,
        }
    }
}

/// One picture, as RGB rows top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
    /// Seconds since the camera was opened, when the picture was taken
    /// (as near as the system says).
    pub time: f64,
}

/// Every camera plugged in.
pub fn cameras() -> Vec<CameraInfo> {
    backend::cameras()
}

/// An open camera, giving pictures until it is dropped.
pub struct Camera {
    inner: backend::Camera,
}

impl Camera {
    /// Opens the camera `id` (from [`cameras`]) and starts it.
    pub fn open(id: &str, request: Request) -> Result<Camera, Error> {
        Ok(Camera {
            inner: backend::Camera::open(id, request)?,
        })
    }

    /// The picture size the camera gives.
    pub fn size(&self) -> (u32, u32) {
        self.inner.size()
    }

    /// How the camera sends its pictures, for showing (such as
    /// `MJPG 1280 × 720 at 30`).
    pub fn describe(&self) -> String {
        self.inner.describe()
    }

    /// Waits up to `timeout` for the next picture. `Ok(None)` when none
    /// came in time.
    pub fn next(&mut self, timeout: Duration) -> Result<Option<Frame>, Error> {
        self.inner.next(timeout)
    }
}
