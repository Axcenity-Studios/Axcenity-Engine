//! Systems with no camera support yet: no cameras, and opening says so.

use std::time::Duration;

use crate::{CameraInfo, Error, Frame, Request};

pub fn cameras() -> Vec<CameraInfo> {
    Vec::new()
}

pub struct Camera;

impl Camera {
    pub fn open(_id: &str, _request: Request) -> Result<Camera, Error> {
        Err(Error::Unsupported)
    }

    pub fn size(&self) -> (u32, u32) {
        (0, 0)
    }

    pub fn describe(&self) -> String {
        String::new()
    }

    pub fn next(&mut self, _timeout: Duration) -> Result<Option<Frame>, Error> {
        Err(Error::Unsupported)
    }
}
