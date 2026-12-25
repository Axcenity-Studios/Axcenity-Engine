//! Google's face models: where they come from, how they are checked, and
//! where they are kept on the user's computer.
//!
//! The models are never part of the engine's repository or its downloads.
//! The first time someone turns face capture on, [`install`] fetches
//! Google's published bundle, checks its size and SHA-256 against the ones
//! pinned here, and unpacks it into a folder of the editor's own data.

use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::Error;

/// Google's MediaPipe Face Landmarker bundle, version 1, half-size weights.
/// Apache-2.0 (its model cards); ~3.7 MB.
pub const BUNDLE_URL: &str = "https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task";

/// The bundle's size in bytes.
pub const BUNDLE_SIZE: u64 = 3_758_596;

/// The bundle's SHA-256, as lowercase hex.
pub const BUNDLE_SHA256: &str = "64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff";

/// The bundle as saved in the models folder.
pub const BUNDLE_FILE: &str = "face_landmarker.task";

/// Finds faces in a whole picture (128 × 128 input).
pub const DETECTOR_FILE: &str = "face_detector.tflite";

/// Reads 478 face points from a crop around one face (256 × 256 input).
pub const LANDMARKS_FILE: &str = "face_landmarks_detector.tflite";

/// Turns 146 of the face points into 52 face weights.
pub const BLENDSHAPES_FILE: &str = "face_blendshapes.tflite";

/// The average face Google's head pose is measured against.
pub const GEOMETRY_FILE: &str = "geometry_pipeline_metadata_landmarks.binarypb";

/// Every file the tracker reads, as unpacked from the bundle.
pub const FILES: [&str; 4] = [
    DETECTOR_FILE,
    LANDMARKS_FILE,
    BLENDSHAPES_FILE,
    GEOMETRY_FILE,
];

/// The name of the folder the models go in, inside the editor's data folder.
pub const FOLDER_NAME: &str = "FaceCapture";

/// The models folder `dir`, once every file the tracker reads is there.
pub fn installed(dir: &Path) -> bool {
    FILES.iter().all(|f| dir.join(f).is_file())
}

/// Downloads the bundle into `dir` (made if missing), checks it and unpacks
/// it. Does nothing when [`installed`] already. Blocks: call it off the
/// frame thread.
pub fn install(dir: &Path) -> Result<PathBuf, Error> {
    if installed(dir) {
        return Ok(dir.to_path_buf());
    }
    std::fs::create_dir_all(dir)?;
    let bundle = dir.join(BUNDLE_FILE);
    let bytes = match std::fs::read(&bundle) {
        Ok(bytes) if check(&bytes).is_ok() => bytes,
        _ => {
            let bytes = download(BUNDLE_URL, BUNDLE_SIZE)?;
            check(&bytes)?;
            let part = dir.join(format!("{BUNDLE_FILE}.part"));
            std::fs::write(&part, &bytes)?;
            std::fs::rename(&part, &bundle)?;
            bytes
        }
    };
    unpack(&bytes, dir)?;
    Ok(dir.to_path_buf())
}

/// Refuses bytes that aren't exactly the pinned bundle.
pub fn check(bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() as u64 != BUNDLE_SIZE {
        return Err(Error::Model(format!(
            "the face models download is {} bytes, expected {BUNDLE_SIZE}",
            bytes.len()
        )));
    }
    let sum = hex(&Sha256::digest(bytes));
    if sum != BUNDLE_SHA256 {
        return Err(Error::Model(format!(
            "the face models download has checksum {sum}, expected {BUNDLE_SHA256}"
        )));
    }
    Ok(())
}

/// Writes the bundle's files into `dir`. The bundle is a zip; only the
/// four names in [`FILES`] are taken, so nothing in it can write elsewhere.
pub fn unpack(bundle: &[u8], dir: &Path) -> Result<(), Error> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bundle))
        .map_err(|e| Error::Model(format!("the face models bundle won't open: {e}")))?;
    for name in FILES {
        let mut entry = zip
            .by_name(name)
            .map_err(|_| Error::Model(format!("the face models bundle has no {name}")))?;
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut bytes)?;
        std::fs::write(dir.join(name), bytes)?;
    }
    Ok(())
}

fn download(url: &str, size: u64) -> Result<Vec<u8>, Error> {
    let mut response = ureq::get(url)
        .call()
        .map_err(|e| Error::Model(format!("couldn't download the face models: {e}")))?;
    let mut bytes = Vec::with_capacity(size as usize);
    response
        .body_mut()
        .as_reader()
        .take(size + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
