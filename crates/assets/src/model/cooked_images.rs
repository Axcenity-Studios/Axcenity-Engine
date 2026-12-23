//! Models whose embedded images ship only as their cooked copies
//! (production readiness P2.3, like G12's cooked-only textures): a built
//! game's `.glb` names each such image by the hash of its bytes
//! (`axcenity-cooked:<hash>`, its own cooked copy's name,
//! `cooked::embedded_cooked_path`) in place of carrying them, so an image
//! isn't in the game twice. The loader takes the cooked copy by that hash;
//! anything that reads its pixels decodes the cooked copy.

use crate::cooked;

/// The URI scheme of an image left out for its cooked copy.
pub const COOKED_IMAGE_SCHEME: &str = "axcenity-cooked:";

/// Glb chunk types.
const JSON_CHUNK: u32 = 0x4E4F_534A;
const BIN_CHUNK: u32 = 0x004E_4942;

/// The hash an image's URI names, if it's one left out for its cooked
/// copy.
pub(crate) fn cooked_image_hash(uri: &str) -> Option<u64> {
    u64::from_str_radix(uri.strip_prefix(COOKED_IMAGE_SCHEME)?, 16).ok()
}

/// `glb` without the embedded images whose bytes hash to a value `shipped`
/// says has a cooked copy in the game: each image names its hash instead,
/// and the binary chunk keeps only the rest, in its order. `None` when
/// none is left out, or the file isn't a `.glb` this can rewrite (another
/// version, a chunk it doesn't know, or compressed meshes that address the
/// buffer directly).
pub fn without_cooked_images(glb: &[u8], shipped: &dyn Fn(u64) -> bool) -> Option<Vec<u8>> {
    let (mut json, bin) = split(glb)?;
    let used = |name: &str| {
        json.get("extensionsUsed")
            .and_then(|used| used.as_array())
            .is_some_and(|used| used.iter().any(|e| e.as_str() == Some(name)))
    };
    if used("EXT_meshopt_compression") || used("KHR_meshopt_compression") {
        return None;
    }
    let views = json.get("bufferViews")?.as_array()?.clone();
    let view_bytes = |index: usize| -> Option<&[u8]> {
        let view = views.get(index)?;
        if view.get("buffer")?.as_u64()? != 0 {
            return None;
        }
        let offset = view.get("byteOffset").and_then(|o| o.as_u64()).unwrap_or(0) as usize;
        let length = view.get("byteLength")?.as_u64()? as usize;
        bin.get(offset..offset.checked_add(length)?)
    };
    let mut gone = vec![false; views.len()];
    let mut any = false;
    for image in json.get_mut("images")?.as_array_mut()? {
        let Some(index) = image.get("bufferView").and_then(|v| v.as_u64()) else {
            continue;
        };
        let index = index as usize;
        let Some(bytes) = view_bytes(index) else {
            continue;
        };
        let hash = cooked::content_hash(bytes);
        if !shipped(hash) {
            continue;
        }
        let image = image.as_object_mut()?;
        image.remove("bufferView");
        image.insert(
            "uri".to_owned(),
            format!("{COOKED_IMAGE_SCHEME}{hash:016x}").into(),
        );
        gone[index] = true;
        any = true;
    }
    if !any {
        return None;
    }
    // A view that only a left-out image used stays, a byte long (glTF
    // wants one), so no index changes.
    let still_used = |index: usize| {
        let images = json.get("images").and_then(|images| images.as_array());
        let by_an_image = images.into_iter().flatten().any(|image| {
            image.get("bufferView").and_then(|view| view.as_u64()) == Some(index as u64)
        });
        by_an_image || referenced_elsewhere(&json, index)
    };
    let mut out_bin: Vec<u8> = Vec::with_capacity(bin.len());
    let mut new_views = views.clone();
    for (index, view) in new_views.iter_mut().enumerate() {
        if view.get("buffer").and_then(|b| b.as_u64()) != Some(0) {
            continue;
        }
        let view = view.as_object_mut()?;
        if gone[index] && !still_used(index) {
            view.insert("byteOffset".to_owned(), 0.into());
            view.insert("byteLength".to_owned(), 1.into());
            view.remove("byteStride");
            continue;
        }
        let bytes = view_bytes(index)?;
        while !out_bin.len().is_multiple_of(16) {
            out_bin.push(0);
        }
        view.insert("byteOffset".to_owned(), out_bin.len().into());
        out_bin.extend_from_slice(bytes);
    }
    if out_bin.is_empty() {
        out_bin.push(0);
    }
    while !out_bin.len().is_multiple_of(4) {
        out_bin.push(0);
    }
    json["bufferViews"] = serde_json::Value::Array(new_views);
    json.get_mut("buffers")?.as_array_mut()?.first_mut()?["byteLength"] = out_bin.len().into();
    Some(join(&json, &out_bin))
}

/// Whether anything but an image names buffer view `index`: an accessor
/// (or its sparse parts) or an extension. Only images are looked for by
/// name elsewhere, so anything else counts.
fn referenced_elsewhere(json: &serde_json::Value, index: usize) -> bool {
    let mut found = false;
    for (key, value) in json.as_object().into_iter().flatten() {
        if key == "images" || key == "bufferViews" {
            continue;
        }
        visit(value, &mut |key, value| {
            if key == "bufferView" && value.as_u64() == Some(index as u64) {
                found = true;
            }
        });
    }
    found
}

fn visit(value: &serde_json::Value, found: &mut dyn FnMut(&str, &serde_json::Value)) {
    match value {
        serde_json::Value::Object(object) => {
            for (key, child) in object {
                found(key, child);
                visit(child, found);
            }
        }
        serde_json::Value::Array(list) => {
            for child in list {
                visit(child, found);
            }
        }
        _ => {}
    }
}

/// A glb's JSON and binary chunk.
fn split(glb: &[u8]) -> Option<(serde_json::Value, &[u8])> {
    let word = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(glb.get(at..at + 4)?.try_into().ok()?))
    };
    if glb.get(0..4)? != b"glTF" || word(4)? != 2 {
        return None;
    }
    let total = (word(8)? as usize).min(glb.len());
    let mut at = 12;
    let mut json = None;
    let mut bin: &[u8] = &[];
    while at + 8 <= total {
        let length = word(at)? as usize;
        let kind = word(at + 4)?;
        let data = glb.get(at + 8..at + 8 + length)?;
        match kind {
            JSON_CHUNK => json = Some(serde_json::from_slice(data).ok()?),
            BIN_CHUNK => bin = data,
            _ => return None,
        }
        at += 8 + length;
    }
    Some((json?, bin))
}

/// A glb of `json` and `bin`, each padded to 4 bytes as glTF asks.
fn join(json: &serde_json::Value, bin: &[u8]) -> Vec<u8> {
    let mut text = serde_json::to_vec(json).unwrap_or_default();
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut glb = Vec::with_capacity(total);
    glb.extend(b"glTF");
    glb.extend(2u32.to_le_bytes());
    glb.extend((total as u32).to_le_bytes());
    glb.extend((text.len() as u32).to_le_bytes());
    glb.extend(JSON_CHUNK.to_le_bytes());
    glb.extend(text);
    glb.extend((bin.len() as u32).to_le_bytes());
    glb.extend(BIN_CHUNK.to_le_bytes());
    glb.extend(bin);
    glb
}
