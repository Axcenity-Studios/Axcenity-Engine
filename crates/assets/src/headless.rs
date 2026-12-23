//! Models without their images, for a process that draws nothing: the
//! dedicated server and the bots (production readiness P5). A server
//! loads every character's body, clothes and hair to place and animate
//! them, and with their images the Arena's server went from 60 MB to
//! 577 MB at its first join. With [`leave_out_model_images`] each image a
//! model uses is a 1 × 1 stand-in instead, so nothing is decoded or kept,
//! and no cooked model is written (it would keep the stand-ins for the
//! editor and the player to read back).
//!
//! Texture files asked for on their own ([`crate::Assets::texture`]) are
//! read as before: a trim sheet's size shapes floor plans on every device.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::Image;

static LEFT_OUT: AtomicBool = AtomicBool::new(false);

/// From now on, models loaded in this process have stand-ins for their
/// images. For processes that never draw; it can't be turned off again.
pub fn leave_out_model_images() {
    LEFT_OUT.store(true, Ordering::Relaxed);
}

/// Whether [`leave_out_model_images`] was called.
pub fn model_images_left_out() -> bool {
    LEFT_OUT.load(Ordering::Relaxed)
}

/// A white pixel in place of a model's image, keeping its `file`.
pub(crate) fn stand_in(file: Option<String>) -> Image {
    let mut image = Image::new(1, 1, vec![255; 4]);
    image.file = file;
    image
}

/// [`stand_in`], shared like a decoded image.
pub(crate) fn shared_stand_in(file: Option<String>) -> Arc<Image> {
    Arc::new(stand_in(file))
}
