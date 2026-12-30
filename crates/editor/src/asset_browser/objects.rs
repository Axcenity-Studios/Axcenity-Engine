//! The objects of a model file that holds several (a set of vases, three
//! baskets): its tile shows how many on a badge, and a click on the badge
//! unfolds a tile for each after it. An object's tile drags and places on
//! its own, as `file.glb#Object` (the `MeshId` that loads one object of a
//! file); the file's own tile still places the whole set.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;

use axcenity_assets::{ModelFormat, ModelObject, is_collision_piece, list_objects, lod_level};

/// One object of a model file, as its tile shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileObject {
    /// What its tile places: the file's path, `#`, the object's path in it.
    pub path: String,
    /// Its name in the file.
    pub name: String,
}

/// The file a path names: all of it, or what's before an object's `#`.
pub fn file_of(path: &str) -> &str {
    path.split_once('#').map_or(path, |(file, _)| file)
}

/// The objects of the model file `file` (at `path` in the project) that
/// can be placed on their own: those at its top, or inside the one group
/// at its top, when there are at least two. Empty for a file of one object,
/// one that can't be read, or one that isn't glTF (an FBX is read whole to
/// list it, too slow for a tile). A destruction model's pieces
/// (`.fracture.glb`) aren't offered: they're one thing broken up.
pub fn objects_of(file: &Path, path: &str) -> Vec<FileObject> {
    if !path.to_ascii_lowercase().ends_with(".glb") && !path.to_ascii_lowercase().ends_with(".gltf")
    {
        return Vec::new();
    }
    if path.to_ascii_lowercase().ends_with(".fracture.glb") {
        return Vec::new();
    }
    let Some(bytes) = document_of(file) else {
        return Vec::new();
    };
    let Ok(listed) = list_objects(&bytes, ModelFormat::Gltf) else {
        return Vec::new();
    };
    placeable(&listed)
        .into_iter()
        .map(|object| FileObject {
            path: format!("{path}#{}", object.path),
            name: object.name.clone(),
        })
        .collect()
}

/// Which of `listed` (parents first) a tile is shown for. An object's
/// `_LOD1`, `_LOD2` and `_PROXY` copies and its `_COL` collision pieces come
/// with it, so they're not objects of their own.
fn placeable(listed: &[ModelObject]) -> Vec<&ModelObject> {
    let own =
        |object: &&ModelObject| lod_level(&object.name) == 0 && !is_collision_piece(&object.name);
    let at = |depth| -> Vec<&ModelObject> {
        listed
            .iter()
            .filter(|object| object.depth == depth)
            .filter(own)
            .collect()
    };
    let top = at(0);
    // One group at the top (an exporter's root, "Scene" or "Sketchfab_model"):
    // what's inside it.
    let shown = match top.as_slice() {
        [group] if !group.has_mesh() => at(1),
        _ => top,
    };
    if shown.len() < 2 { Vec::new() } else { shown }
}

/// A glTF file's document without its meshes' data: a `.gltf` whole (its
/// data is in other files), a `.glb` cut to its JSON chunk, so listing a
/// 30 MB file reads a few kilobytes.
fn document_of(file: &Path) -> Option<Vec<u8>> {
    let mut reader = std::fs::File::open(file).ok()?;
    let mut header = [0_u8; 20];
    if reader.read_exact(&mut header).is_err() || &header[..4] != b"glTF" {
        // Not a binary glTF: a `.gltf`'s JSON (or nothing that lists).
        return std::fs::read(file).ok();
    }
    let json_length = u32::from_le_bytes(header[12..16].try_into().ok()?) as usize;
    if &header[16..20] != b"JSON" || json_length > 64 << 20 {
        return None;
    }
    let mut json = vec![0_u8; json_length];
    reader.read_exact(&mut json).ok()?;
    // The same file with only its first chunk: a header saying so, then it.
    let total = u32::try_from(20 + json_length).ok()?;
    let mut bytes = Vec::with_capacity(20 + json_length);
    bytes.extend_from_slice(&header[..8]);
    bytes.extend_from_slice(&total.to_le_bytes());
    bytes.extend_from_slice(&header[12..20]);
    bytes.extend_from_slice(&json);
    Some(bytes)
}

/// The listed objects of each model file seen, and which files' objects
/// are unfolded.
#[derive(Default)]
pub struct Objects {
    /// By the file's path; worked out again when the files change.
    listed: HashMap<String, Vec<FileObject>>,
    /// The `generation` of the browser's files `listed` was read for.
    generation: u64,
    /// The files whose objects are shown, by path.
    unfolded: HashSet<String>,
}

impl Objects {
    /// The objects of the model at `path` (read from `file` the first
    /// time), with the browser's files at `generation`.
    pub fn of(&mut self, generation: u64, file: &Path, path: &str) -> &[FileObject] {
        if generation != self.generation {
            self.listed.clear();
            self.generation = generation;
        }
        self.listed
            .entry(path.to_owned())
            .or_insert_with(|| objects_of(file, path))
    }

    /// Forgets what was read, for another project.
    pub fn clear(&mut self) {
        self.listed.clear();
        self.unfolded.clear();
    }

    /// Forgets the objects of `path`, which changed.
    pub fn changed(&mut self, path: &str) {
        self.listed.remove(file_of(path));
    }

    pub fn is_unfolded(&self, path: &str) -> bool {
        self.unfolded.contains(path)
    }

    /// Shows `path`'s objects, or folds them away again.
    pub fn toggle(&mut self, path: &str) {
        if !self.unfolded.remove(path) {
            self.unfolded.insert(path.to_owned());
        }
    }
}

/// Model files for tests: a set of objects, each a triangle.
#[cfg(test)]
pub(crate) mod test_files {
    /// A GLB file of glTF `json` and the binary chunk `bin`.
    pub(crate) fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
        let mut json = json.as_bytes().to_vec();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let mut bin = bin.to_vec();
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let total = 12 + 8 + json.len() + 8 + bin.len();
        let mut out = Vec::new();
        out.extend(b"glTF");
        out.extend(2_u32.to_le_bytes());
        out.extend((total as u32).to_le_bytes());
        out.extend((json.len() as u32).to_le_bytes());
        out.extend(b"JSON");
        out.extend(json);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(bin);
        out
    }

    /// A model file whose `nodes` (glTF node JSON, each a triangle with
    /// `"mesh": 0` or a group with `"children"`) are in a scene of the nodes at
    /// `top`.
    pub(crate) fn set_file(nodes: &[String], top: &[usize]) -> Vec<u8> {
        let corners: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let bin: Vec<u8> = corners.iter().flat_map(|v| v.to_le_bytes()).collect();
        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":{top:?}}}],"nodes":[{}],
            "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],
            "accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}}],
            "bufferViews":[{{"buffer":0,"byteLength":36}}],"buffers":[{{"byteLength":36}}]}}"#,
            nodes.join(",")
        );
        glb(&json, &bin)
    }

    /// A node of one triangle, called `name`.
    pub(crate) fn mesh(name: &str) -> String {
        format!(r#"{{"name":"{name}","mesh":0}}"#)
    }
}
