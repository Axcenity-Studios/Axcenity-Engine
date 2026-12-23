//! The cluster cache (virtualized geometry, VG1): a project model's
//! cluster meshes ([`super::clusters`]), kept in
//! `.axcenity/imported/meshes/` beside its simpler copies
//! ([`super::lod_cache`]) so the next load reads them instead of building
//! them again. Named and stamped as those are; Build Game ships the
//! current ones with them (`lod_cache::cached_meshes`).

use axcenity_platform::fs;
use std::path::{Path, PathBuf};

use axcenity_render_types::clusters::ClusterMesh;

use super::InProject;
use super::lod_cache::MESH_CACHE_FOLDER;
use super::stamped::Cache;
use crate::cooked::{self, SourceStamp};

const CACHE: Cache = Cache {
    folder: MESH_CACHE_FOLDER,
    extension: "axclusters",
    magic: b"AXCLUST\x01",
};

fn path(at: InProject<'_>, key: u64) -> PathBuf {
    CACHE.path(at.project, at.relative, &format!("{key:016x}"))
}

/// The cached cluster meshes for `key`, one per primitive with `corners`
/// corners each (`None` for one that had nothing to cut). A missing,
/// damaged or mismatched file is `None`.
pub(super) fn read(
    at: InProject<'_>,
    key: u64,
    corners: &[usize],
) -> Option<Vec<Option<ClusterMesh>>> {
    let bytes = fs::read(path(at, key)).ok()?;
    decode(&bytes, key, corners)
}

/// Keeps `meshes` for `key`, and deletes the model's cluster files made
/// from an older version of it. Failing only means building them again.
pub(super) fn write(at: InProject<'_>, key: u64, meshes: &[Option<ClusterMesh>]) {
    let path = path(at, key);
    let source = at.project.join(at.relative);
    let stamp = SourceStamp::of(&source, at.bytes);
    if cooked::write_whole(&path, &encode(stamp, key, meshes)).is_ok() {
        CACHE.clear_stale(at.project, at.relative, &path);
    }
}

/// The model `relative`'s current cluster files, as project paths.
pub(super) fn cached(project: &Path, relative: &str) -> Vec<String> {
    CACHE.current(project, relative)
}

/// The header, the key, the mesh count, then each mesh's length in bytes
/// (0 for none) and its bytes (`ClusterMesh::to_bytes`).
fn encode(stamp: SourceStamp, key: u64, meshes: &[Option<ClusterMesh>]) -> Vec<u8> {
    let mut out = CACHE.header(stamp);
    out.extend_from_slice(&key.to_le_bytes());
    out.extend_from_slice(&(meshes.len() as u32).to_le_bytes());
    for mesh in meshes {
        let bytes = mesh.as_ref().map(ClusterMesh::to_bytes).unwrap_or_default();
        out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        out.extend_from_slice(&bytes);
    }
    out
}

/// [`encode`]'s meshes back, if they're whole, for `key`, and each one
/// names only corners its primitive has (`corners`).
fn decode(bytes: &[u8], key: u64, corners: &[usize]) -> Option<Vec<Option<ClusterMesh>>> {
    CACHE.stamp(bytes)?;
    let mut rest = bytes.get(CACHE.header_len()..)?;
    let mut take = |count: usize| {
        let (taken, after) = rest.split_at_checked(count)?;
        rest = after;
        Some(taken)
    };
    if take(8)? != key.to_le_bytes() {
        return None;
    }
    let count = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
    if count != corners.len() {
        return None;
    }
    let mut meshes = Vec::with_capacity(count);
    for &corners in corners {
        let len = usize::try_from(u64::from_le_bytes(take(8)?.try_into().ok()?)).ok()?;
        if len == 0 {
            meshes.push(None);
            continue;
        }
        let mesh = ClusterMesh::from_bytes(take(len)?)?;
        if mesh.vertex_count as usize != corners {
            return None;
        }
        meshes.push(Some(mesh));
    }
    rest.is_empty().then_some(meshes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamp() -> SourceStamp {
        SourceStamp {
            len: 3,
            modified: 4,
            hash: 5,
        }
    }

    fn mesh() -> ClusterMesh {
        let positions: Vec<[f32; 3]> = (0..4096)
            .map(|index| {
                let (x, z) = ((index % 64) as f32, (index / 64) as f32);
                [x, (x * 0.3).sin() * (z * 0.2).cos(), z]
            })
            .collect();
        let mut indices = Vec::new();
        for z in 0..63 {
            for x in 0..63 {
                let a = z * 64 + x;
                indices.extend([a, a + 64, a + 1, a + 1, a + 64, a + 65]);
            }
        }
        super::super::clusters::build(&positions, &[], &[], &indices).expect("clusters")
    }

    #[test]
    fn cached_clusters_read_back_only_for_their_key_and_corners() {
        let meshes = vec![Some(mesh()), None];
        let bytes = encode(stamp(), 7, &meshes);
        assert_eq!(decode(&bytes, 7, &[4096, 10]), Some(meshes.clone()));
        assert_eq!(decode(&bytes, 8, &[4096, 10]), None, "another key");
        assert_eq!(decode(&bytes, 7, &[4000, 10]), None, "other corners");
        assert_eq!(decode(&bytes, 7, &[4096]), None, "another primitive count");
        for cut in [0, 10, CACHE.header_len() + 8, bytes.len() - 1] {
            assert_eq!(decode(&bytes[..cut], 7, &[4096, 10]), None, "cut at {cut}");
        }
    }
}
