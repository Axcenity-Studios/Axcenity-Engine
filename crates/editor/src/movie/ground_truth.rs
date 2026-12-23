//! Ground-truth passes beside a movie's frames (engineering toolkit M8):
//! each frame's depth, world normals and item labels from the renderer's
//! capture ([`axcenity_render::Capture`]), and a `frame_NNNN.json` with the
//! camera's intrinsics and pose and every item seen, with its 2D and 3D
//! boxes. For synthetic training data and for checking a shot by numbers.
//!
//! The files go in the passes folder ([`passes_folder`]), one set a frame:
//! `frame_0001_depth.png` (16-bit, millimetres, 0 for the sky, at most
//! 65.535 m) or `.exr` (32-bit float metres, the value in all three
//! channels, 0 for the sky); `frame_0001_normals.png` (16-bit RGB, each
//! axis from -1 at 0 to 1 at 65535) or `.exr` (the axes themselves);
//! `frame_0001_ids.png` (16-bit grey: each pixel's label, 0 for none);
//! and `frame_0001.json`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use axcenity_core::units::METRES_PER_UNIT;
use axcenity_core::{InstanceId, World};
use axcenity_render::glam::{Mat4, Vec3};
use axcenity_render::{Camera, Capture};

/// Which passes a movie writes beside its frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Passes {
    pub depth: bool,
    pub normals: bool,
    pub ids: bool,
    /// Depth and normals as 32-bit float EXR, not 16-bit PNG.
    pub exr: bool,
}

impl Passes {
    /// Whether any pass is written (the frame's JSON is written with any).
    pub fn any(self) -> bool {
        self.depth || self.normals || self.ids
    }

    /// The passes a list names: `depth,normals,ids`, with `exr` for float
    /// files. Unknown names are an error naming them.
    pub fn parse(list: &str) -> Result<Passes, String> {
        let mut passes = Passes::default();
        for name in list
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            match name {
                "depth" => passes.depth = true,
                "normals" => passes.normals = true,
                "ids" => passes.ids = true,
                "exr" => passes.exr = true,
                other => {
                    return Err(format!(
                        "unknown pass {other:?}: use depth, normals, ids and exr"
                    ));
                }
            }
        }
        Ok(passes)
    }
}

/// The folder the passes of a movie written to `output` go in: the PNG
/// sequence's own folder, or `<file stem>_passes` beside a video file.
pub fn passes_folder(output: &Path, sequence: bool) -> PathBuf {
    if sequence {
        return output.to_path_buf();
    }
    let stem = output.file_stem().map_or_else(
        || "movie".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    output.with_file_name(format!("{stem}_passes"))
}

/// The camera's numbers for a frame `size` pixels across: pinhole
/// intrinsics in pixels, and its pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraFrame {
    pub fx: f64,
    pub fy: f64,
    pub cx: f64,
    pub cy: f64,
    /// Camera to world, the OpenCV way (x right, y down, z ahead), in
    /// units; columns as glam stores them.
    pub camera_to_world: Mat4,
}

impl CameraFrame {
    /// `camera`'s, with `up` (its roll; world up when `None`).
    pub fn of(camera: &Camera, up: Option<Vec3>, (width, height): (u32, u32)) -> Self {
        let fy =
            f64::from(height) / 2.0 / (f64::from(camera.fov_y_degrees).to_radians() / 2.0).tan();
        let ahead = (camera.look_at - camera.position).normalize_or(Vec3::NEG_Z);
        let up_hint = up.unwrap_or(Vec3::Y);
        let right = ahead.cross(up_hint).normalize_or(Vec3::X);
        let up = right.cross(ahead);
        let camera_to_world = Mat4::from_cols(
            right.extend(0.0),
            (-up).extend(0.0),
            ahead.extend(0.0),
            camera.position.extend(1.0),
        );
        CameraFrame {
            fx: fy,
            fy,
            cx: f64::from(width) / 2.0,
            cy: f64::from(height) / 2.0,
            camera_to_world,
        }
    }

    /// Where a world point lands in the picture, in pixels, and how far
    /// ahead it is; `None` behind the camera.
    pub fn project(&self, point: Vec3) -> Option<(f64, f64, f64)> {
        let local = self.camera_to_world.inverse().transform_point3(point);
        if local.z <= 1e-4 {
            return None;
        }
        let z = f64::from(local.z);
        Some((
            self.fx * f64::from(local.x) / z + self.cx,
            self.fy * f64::from(local.y) / z + self.cy,
            z,
        ))
    }
}

/// One item the frame shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub label: u32,
    /// The Instance it's of, if the world has it (terrain has none).
    pub instance: Option<InstanceId>,
    pub pixels: u32,
    /// The pixels it covers: left, top, right, bottom, inclusive.
    pub box_2d: [u32; 4],
}

/// Every label the capture shows, by label, with its pixels and box, and
/// the Instance it's of in `world`.
pub fn seen(capture: &Capture, world: &World) -> Vec<Seen> {
    let by_id: BTreeMap<u64, InstanceId> = world
        .descendants_iter(world.workspace())
        // Each piece of a part (a capsule's ball ends) is drawn with its own.
        .flat_map(|id| axcenity_scene::item_ids(id).map(|item| (item, id)))
        .collect();
    let mut found: BTreeMap<u32, Seen> = BTreeMap::new();
    for (at, &label) in capture.labels.iter().enumerate() {
        if label == 0 {
            continue;
        }
        let (x, y) = (at as u32 % capture.width, at as u32 / capture.width);
        let entry = found.entry(label).or_insert_with(|| Seen {
            label,
            instance: capture
                .ids
                .get(label as usize - 1)
                .and_then(|id| by_id.get(id).copied()),
            pixels: 0,
            box_2d: [x, y, x, y],
        });
        entry.pixels += 1;
        let b = &mut entry.box_2d;
        *b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    found.into_values().collect()
}

fn vector(v: Vec3) -> serde_json::Value {
    serde_json::json!([v.x, v.y, v.z])
}

/// The frame's JSON: the camera, and each item seen with its Instance's
/// path, class and tags, its pixels and 2D box, and its 3D box (the
/// Instance's, `axcenity_scene::instance_box`: middle, size, rotation as
/// a quaternion x y z w, and its 8 corners in pixels where in front).
pub fn frame_json(
    world: &World,
    capture: &Capture,
    camera: &CameraFrame,
    (index, seconds): (u32, f64),
) -> serde_json::Value {
    let matrix: Vec<f32> = camera.camera_to_world.to_cols_array().to_vec();
    let objects: Vec<serde_json::Value> = seen(capture, world)
        .into_iter()
        .map(|item| {
            let instance = item.instance.and_then(|id| world.get(id).map(|i| (id, i)));
            let box_3d = item
                .instance
                .and_then(|id| axcenity_scene::instance_box(world, id))
                .map(|transform| {
                    let (size, rotation, middle) = transform.to_scale_rotation_translation();
                    let corners: Vec<serde_json::Value> = (0..8)
                        .map(|corner| {
                            let half = |bit: i32| if corner & bit == 0 { -0.5 } else { 0.5 };
                            let point =
                                transform.transform_point3(Vec3::new(half(1), half(2), half(4)));
                            camera
                                .project(point)
                                .map_or(serde_json::Value::Null, |(x, y, _)| {
                                    serde_json::json!([x, y])
                                })
                        })
                        .collect();
                    serde_json::json!({
                        "center": vector(middle),
                        "size": vector(size),
                        "rotation": [rotation.x, rotation.y, rotation.z, rotation.w],
                        "corners_px": corners,
                    })
                });
            serde_json::json!({
                "label": item.label,
                "path": instance.and_then(|(id, _)| world.full_name(id)),
                "class": instance.map(|(_, i)| i.class().as_str()),
                "name": instance.map(|(_, i)| i.name().to_owned()),
                "tags": instance.map(|(_, i)| i.tags().to_vec()),
                "pixels": item.pixels,
                "box_2d": item.box_2d,
                "box_3d": box_3d,
            })
        })
        .collect();
    serde_json::json!({
        "frame": index + 1,
        "seconds": seconds,
        "width": capture.width,
        "height": capture.height,
        "units_per_metre": 1.0 / METRES_PER_UNIT,
        "camera": {
            "fx": camera.fx,
            "fy": camera.fy,
            "cx": camera.cx,
            "cy": camera.cy,
            "convention": "OpenCV: x right, y down, z ahead; world units",
            "camera_to_world": matrix,
        },
        "depth": "units along z ahead; files hold metres (PNG millimetres), 0 for the sky",
        "objects": objects,
    })
}

/// Writes frame `index`'s passes and JSON into `folder`.
pub fn write_frame(
    folder: &Path,
    passes: Passes,
    world: &World,
    capture: &Capture,
    camera: &CameraFrame,
    (index, seconds): (u32, f64),
) -> Result<(), String> {
    std::fs::create_dir_all(folder)
        .map_err(|err| format!("could not make {}: {err}", folder.display()))?;
    let name = |pass: &str, extension: &str| {
        folder.join(format!("frame_{:04}{pass}.{extension}", index + 1))
    };
    let size = (capture.width, capture.height);
    let metres: Vec<f32> = capture
        .depth
        .iter()
        .map(|&depth| {
            if depth.is_finite() {
                depth * METRES_PER_UNIT as f32
            } else {
                0.0
            }
        })
        .collect();
    if passes.depth {
        if passes.exr {
            write_exr(&name("_depth", "exr"), size, metres.iter().map(|&m| [m; 3]))?;
        } else {
            let millimetres = metres
                .iter()
                .map(|&m| (m * 1000.0).round().clamp(0.0, 65535.0) as u16);
            write_png16(&name("_depth", "png"), size, 1, millimetres)?;
        }
    }
    if passes.normals {
        if passes.exr {
            write_exr(
                &name("_normals", "exr"),
                size,
                capture.normals.iter().copied(),
            )?;
        } else {
            let packed = capture.normals.iter().flat_map(|n| {
                n.map(|axis| ((axis.clamp(-1.0, 1.0) * 0.5 + 0.5) * 65535.0).round() as u16)
            });
            write_png16(&name("_normals", "png"), size, 3, packed)?;
        }
    }
    if passes.ids {
        let labels = capture.labels.iter().map(|&label| label.min(65535) as u16);
        write_png16(&name("_ids", "png"), size, 1, labels)?;
    }
    let json = frame_json(world, capture, camera, (index, seconds));
    let text = serde_json::to_string_pretty(&json).map_err(|err| err.to_string())?;
    std::fs::write(name("", "json"), text)
        .map_err(|err| format!("could not write frame {}'s JSON: {err}", index + 1))
}

/// A 16-bit PNG, grey for 1 channel, RGB for 3.
fn write_png16(
    path: &Path,
    (width, height): (u32, u32),
    channels: u32,
    values: impl Iterator<Item = u16>,
) -> Result<(), String> {
    let file = std::fs::File::create(path)
        .map_err(|err| format!("could not write {}: {err}", path.display()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(if channels == 3 {
        png::ColorType::Rgb
    } else {
        png::ColorType::Grayscale
    });
    encoder.set_depth(png::BitDepth::Sixteen);
    encoder.set_compression(png::Compression::Fast);
    let bytes: Vec<u8> = values.flat_map(u16::to_be_bytes).collect();
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&bytes))
        .map_err(|err| format!("could not write {}: {err}", path.display()))
}

/// A 32-bit float RGB EXR.
fn write_exr(
    path: &Path,
    (width, height): (u32, u32),
    values: impl Iterator<Item = [f32; 3]>,
) -> Result<(), String> {
    let floats: Vec<f32> = values.flatten().collect();
    let image = image::Rgb32FImage::from_raw(width, height, floats)
        .ok_or_else(|| format!("{} has the wrong number of pixels", path.display()))?;
    image
        .save_with_format(path, image::ImageFormat::OpenExr)
        .map_err(|err| format!("could not write {}: {err}", path.display()))
}

#[cfg(test)]
#[path = "ground_truth_tests.rs"]
mod tests;
