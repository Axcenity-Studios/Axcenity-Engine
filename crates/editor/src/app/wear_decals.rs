//! Insert ▸ Decals: the built-in wear decals (cracks, potholes and
//! patches, worn paint, rubber, oil, drifts, debris and litter, a dirt
//! trail; `procedural::wear_decals` names and makes them) and a "Road
//! Wear" scatter palette of them.
//!
//! Each is made by a seeded generator, as the rocks and trees are: every
//! Insert picks a new seed, so no two look alike, and New Look gives a
//! placed one another. Its four maps are made from ground photographs the
//! editor already carries (the road's asphalt, the built-in Concrete, the
//! terrain's gravel, dirt, mud and sand) and written into the project's
//! `assets/decals/` as `<Name>-<seed>_*`, so the project carries its own
//! copy and a built game finds them. A file already there is kept.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use axcenity_core::{ClassName, InstanceId, Material, Value, Vector3};
use axcenity_locale::{tr, tr_args};
use axcenity_procedural::debris::Picture;
use axcenity_procedural::wear_decals::{
    GroundKind, GroundPacking, GroundPhoto, Grounds, WearDecal, WearGroup, WearMaps, curb_foot,
    keep_off_props, marking_look, marking_wear, orientation_on, prop_parts,
};
use axcenity_project::{ScatterDecal, ScatterPalette};
use axcenity_render::glam::Vec3;

use crate::app::EditorApp;
use crate::scatter_pane::{PaletteEntry, unique_name};
use crate::tree::Insertable;

/// The icon beside `decal` in Insert ▸ Decals.
pub(crate) fn icon(decal: WearDecal) -> &'static str {
    use crate::theme::icons;
    match decal {
        WearDecal::AsphaltCracks => icons::LIGHTNING,
        WearDecal::LengthwiseCracks => icons::WAVE_SAWTOOTH,
        WearDecal::AlligatorCracks => icons::GRID_FOUR,
        WearDecal::SealedCracks => icons::PAINT_BRUSH,
        WearDecal::ConcreteCracks => icons::SQUARES_FOUR,
        WearDecal::OpenPothole => icons::CIRCLE_DASHED,
        WearDecal::SealedPatch => icons::BANDAIDS,
        WearDecal::ColdPatch => icons::SHOVEL,
        WearDecal::TrenchPatch => icons::WRENCH,
        WearDecal::CrumbledEdge => icons::BARRICADE,
        WearDecal::WhiteLine => icons::ROAD_HORIZON,
        WearDecal::YellowLine => icons::LINE_SEGMENTS,
        WearDecal::Crosswalk => icons::PERSON_SIMPLE_WALK,
        WearDecal::GhostLine => icons::ERASER,
        WearDecal::PaintWear => icons::PAINT_ROLLER,
        WearDecal::SkidMarks => icons::TIRE,
        WearDecal::WheelRuts => icons::STEERING_WHEEL,
        WearDecal::BendSkids => icons::ARROW_BEND_UP_RIGHT,
        WearDecal::Burnout => icons::SPIRAL,
        WearDecal::OilStain => icons::DROP,
        WearDecal::GravelDrift => icons::GRAINS,
        WearDecal::GravelFan => icons::TRACTOR,
        WearDecal::DownspoutStain => icons::DROP_HALF_BOTTOM,
        WearDecal::VehicleDebris => icons::CAR,
        WearDecal::CurbGravel => icons::HEXAGON,
        WearDecal::CurbLeaves => icons::LEAF,
        WearDecal::CurbLitter => icons::TRASH,
        WearDecal::DirtTrail => icons::FOOTPRINTS,
        WearDecal::ThroughArrow => icons::ARROW_UP,
        WearDecal::LeftArrow => icons::ARROW_BEND_UP_LEFT,
        WearDecal::RightArrow => icons::ARROW_BEND_UP_RIGHT,
        WearDecal::ThroughLeftArrow => icons::ARROW_ELBOW_UP_LEFT,
        WearDecal::ThroughRightArrow => icons::ARROW_ELBOW_RIGHT_UP,
        WearDecal::LeftRightArrow => icons::ARROWS_SPLIT,
        WearDecal::UTurnArrow => icons::ARROW_U_LEFT_DOWN,
        WearDecal::MergeLeftArrow | WearDecal::MergeRightArrow => icons::ARROWS_MERGE,
        WearDecal::OnlyWord => icons::TEXT_AA,
        WearDecal::StopWord => icons::OCTAGON,
        WearDecal::SchoolWord => icons::STUDENT,
        WearDecal::RailroadCrossing => icons::TRAIN_SIMPLE,
        WearDecal::Sharrow => icons::BICYCLE,
        WearDecal::YieldTeeth => icons::TRIANGLE,
        WearDecal::LaneDiamond => icons::DIAMOND,
    }
}

/// The name the Road Wear scatter palette starts with.
pub(crate) const ROAD_WEAR_PALETTE: &str = "Road Wear";

/// A photo's three maps decoded, from the embedded files.
fn decoded(color: &[u8], normal: &[u8], packed: &[u8]) -> Option<(Picture, Picture, Picture)> {
    let picture = |bytes: &[u8]| {
        let rgb = image::load_from_memory(bytes).ok()?.to_rgb8();
        Some(Picture {
            width: rgb.width(),
            height: rgb.height(),
            pixels: rgb.pixels().map(|pixel| pixel.0).collect(),
        })
    };
    Some((picture(color)?, picture(normal)?, picture(packed)?))
}

/// The ground photo `kind`, from the files the editor carries.
fn ground_photo(kind: GroundKind) -> Option<Arc<GroundPhoto>> {
    let terrain = |name: &str| {
        let [color, normal, packed] = crate::terrain_studio::ground_texture_files(name)
            .map(|file| super::terrain::ground_texture_bytes(&file));
        let (color, normal, packed) = decoded(color?, normal?, packed?)?;
        Some(GroundPhoto {
            color,
            normal,
            packed,
            packing: GroundPacking::HeightRoughAo,
            metres: 2.0,
        })
    };
    let photo = match kind {
        GroundKind::Asphalt => {
            let [color, normal, packed] = super::roads::asphalt_map_bytes();
            let (color, normal, packed) = decoded(color, normal, packed)?;
            GroundPhoto {
                color,
                normal,
                packed,
                packing: GroundPacking::RoughAo,
                // As the road lays it (`roads.rs`).
                metres: super::roads::ASPHALT_COVERS * 0.35,
            }
        }
        GroundKind::Concrete => {
            let maps = axcenity_scene::built_in_maps(Material::Concrete)?;
            let rgb = |rgba: &[u8]| Picture {
                width: maps.width,
                height: maps.height,
                pixels: rgba.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect(),
            };
            // Roughness in red, occlusion in green, as the road's.
            let packed: Vec<u8> = maps
                .metal_rough
                .chunks_exact(4)
                .zip(maps.occlusion.chunks_exact(4))
                .flat_map(|(rough, occlusion)| [rough[1], occlusion[0], 0, 255])
                .collect();
            GroundPhoto {
                color: rgb(&maps.color),
                normal: rgb(&maps.normal),
                packed: rgb(&packed),
                packing: GroundPacking::RoughAo,
                // One copy of a built-in material is 8 units.
                metres: 8.0 * 0.35,
            }
        }
        GroundKind::Gravel => terrain("gravel")?,
        GroundKind::Dirt => terrain("dirt")?,
        GroundKind::Mud => terrain("mud")?,
        GroundKind::Sand => terrain("sand")?,
    };
    Some(Arc::new(photo))
}

/// The ground photos, decoded once a run and shared by every decal made.
fn grounds() -> &'static Grounds {
    static GROUNDS: OnceLock<Grounds> = OnceLock::new();
    GROUNDS.get_or_init(|| Grounds::new(ground_photo))
}

/// `maps`' four files, encoded: the colour as a PNG with its alpha, the
/// height as a PNG too (a JPEG's blocks step the parallax at a crack's
/// edge), the normal and roughness as JPEGs.
fn encoded(maps: &WearMaps) -> Result<[Vec<u8>; 4], String> {
    use image::ImageEncoder;
    let (w, h) = (maps.width, maps.height);
    let png = |raw: &[u8], kind: image::ExtendedColorType| {
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(raw, w, h, kind)
            .map_err(|err| err.to_string())?;
        Ok::<_, String>(out)
    };
    let jpeg = |raw: &[u8], kind: image::ExtendedColorType| {
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92)
            .encode(raw, w, h, kind)
            .map_err(|err| err.to_string())?;
        Ok::<_, String>(out)
    };
    Ok([
        png(&maps.color.concat(), image::ExtendedColorType::Rgba8)?,
        jpeg(&maps.normal.concat(), image::ExtendedColorType::Rgb8)?,
        jpeg(&maps.roughness, image::ExtendedColorType::L8)?,
        png(&maps.height_map, image::ExtendedColorType::L8)?,
    ])
}

/// Makes `decal`'s look `seed` and writes its four maps (and its bank of
/// dirt, for one that has one) into `project`, unless they're all there
/// already (a project's own edit is kept).
pub(crate) fn write_wear_decal_files(
    project: &Path,
    decal: WearDecal,
    seed: u32,
) -> Result<(), String> {
    let files = decal.files(seed);
    let paths = files.all();
    let bank = files.bank.as_deref();
    if paths
        .iter()
        .chain(bank.iter())
        .all(|path| project.join(path).is_file())
    {
        return write_shared_maps(project, decal);
    }
    write_shared_maps(project, decal)?;
    let maps = decal.generate(seed, grounds());
    let mut bytes: Vec<(&str, Vec<u8>)> = paths.into_iter().zip(encoded(&maps)?).collect();
    if let (Some(path), Some(glb)) = (bank, maps.bank_glb(&files)) {
        bytes.push((path, glb));
    }
    for (path, bytes) in bytes {
        let file = project.join(path);
        if file.is_file() {
            continue;
        }
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|err| format!("{}: {err}", folder.display()))?;
        }
        std::fs::write(&file, bytes).map_err(|err| format!("{}: {err}", file.display()))?;
    }
    Ok(())
}

/// Writes the pictures every look of `decal` shares, if it uses them and
/// they aren't there: the curled leaves' picture on a bank of silt, the
/// damp band up a curb's foot.
fn write_shared_maps(project: &Path, decal: WearDecal) -> Result<(), String> {
    use axcenity_procedural::wear_decals::{
        CURB_FOOT_COLOR, CURB_FOOT_NORMAL, CURB_FOOT_ROUGHNESS, LEAF_CARD_COLOR, LEAF_CARD_NORMAL,
        curb_foot_maps, leaf_card_maps,
    };
    // Each set's maker and files, by their place in `encoded`'s four.
    type Set = (fn() -> WearMaps, Vec<(&'static str, usize)>);
    let mut sets: Vec<Set> = Vec::new();
    if decal.has_leaf_cards() {
        sets.push((
            leaf_card_maps,
            vec![(LEAF_CARD_COLOR, 0), (LEAF_CARD_NORMAL, 1)],
        ));
    }
    if decal.has_curb_foot() {
        sets.push((
            curb_foot_maps,
            vec![
                (CURB_FOOT_COLOR, 0),
                (CURB_FOOT_NORMAL, 1),
                (CURB_FOOT_ROUGHNESS, 2),
            ],
        ));
    }
    for (make, files) in sets {
        if files.iter().all(|(path, _)| project.join(path).is_file()) {
            continue;
        }
        let bytes = encoded(&make())?;
        for (path, index) in files {
            let file = project.join(path);
            if file.is_file() {
                continue;
            }
            if let Some(folder) = file.parent() {
                std::fs::create_dir_all(folder)
                    .map_err(|err| format!("{}: {err}", folder.display()))?;
            }
            std::fs::write(&file, &bytes[index])
                .map_err(|err| format!("{}: {err}", file.display()))?;
        }
    }
    Ok(())
}

/// Writes each `(decal, seed)` look's files at once, one thread each, so
/// a palette or a road of them takes about as long as one.
pub(crate) fn write_wear_decal_looks(
    project: &Path,
    looks: &[(WearDecal, u32)],
) -> Result<(), String> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = looks
            .iter()
            .map(|&(decal, seed)| scope.spawn(move || write_wear_decal_files(project, decal, seed)))
            .collect();
        handles
            .into_iter()
            .try_for_each(|handle| handle.join().unwrap_or_else(|_| Err("it failed".into())))
    })
}

/// A seed no Insert has used yet (in all likelihood): from the clock and
/// a count, mixed.
pub(crate) fn fresh_seed() -> u32 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos() as u64);
    let mut z = now
        ^ COUNT
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)) as u32
}

/// The `Orientation` of `decal` lying on a surface facing `normal`, seen
/// by a camera looking along `forward`: its picture faces up off the
/// surface, and its width runs the way the camera looks for lines, tracks
/// and trails, across the view for the rest. A curb's gravel or leaves
/// lies across the view with its top edge (the box's +Y) away from the
/// camera, against the curb it looks at.
pub(crate) fn lying_orientation(normal: Vec3, forward: Vec3, decal: WearDecal) -> Vector3 {
    orientation_on(normal, lying_axis(normal, forward, decal))
}

/// The way a wear decal's width runs as [`lying_orientation`] lays it.
fn lying_axis(normal: Vec3, forward: Vec3, decal: WearDecal) -> Vec3 {
    let normal = normal.normalize_or(Vec3::Y);
    // The way the camera looks, flattened onto the surface.
    let along = (forward - normal * forward.dot(normal))
        .try_normalize()
        .unwrap_or_else(|| normal.any_orthonormal_vector());
    let right = along.cross(normal);
    // The picture's right-hand side is its box's -X (seen from the front,
    // +X is on the left), so -right reads it the right way round.
    if decal.runs_along() && !decal.against_curb() {
        along
    } else {
        -right
    }
}

/// The wear decals the Road Wear palette scatters, each with its weight:
/// mostly cracks, now and then a patch, skid marks, a stain or a drift.
const ROAD_WEAR: [(WearDecal, f32); 8] = [
    (WearDecal::AsphaltCracks, 3.0),
    (WearDecal::AlligatorCracks, 2.0),
    (WearDecal::SealedCracks, 1.5),
    (WearDecal::SealedPatch, 1.0),
    (WearDecal::ColdPatch, 0.6),
    (WearDecal::SkidMarks, 0.8),
    (WearDecal::OilStain, 1.2),
    (WearDecal::GravelDrift, 0.5),
];

/// A "Road Wear" scatter palette named `name`, of new looks of its decals
/// (`seed` and those after it), their maps written into `project` first.
pub(crate) fn road_wear_palette(
    project: &Path,
    name: &str,
    seed: u32,
) -> Result<ScatterPalette, String> {
    let looks: Vec<(WearDecal, u32)> = ROAD_WEAR
        .iter()
        .enumerate()
        .map(|(k, (decal, _))| (*decal, seed.wrapping_add(k as u32)))
        .collect();
    write_wear_decal_looks(project, &looks)?;
    let decals = looks
        .iter()
        .zip(ROAD_WEAR)
        .map(|(&(decal, seed), (_, weight))| {
            let [width, height] = decal.size();
            let longer = width.max(height);
            ScatterDecal {
                weight,
                // From 80% to 120% of its real size.
                min_size: longer * 0.8,
                max_size: longer * 1.2,
                aspect: width / height,
                min_opacity: 0.7,
                max_opacity: 1.0,
                // Tracks keep roughly to the way the road was painted.
                rotation: if decal.runs_along() { 30.0 } else { 360.0 },
                ..ScatterDecal::new(&decal.files(seed).color)
            }
        })
        .collect();
    Ok(ScatterPalette {
        // About one every 25 square units, kept apart.
        decal_density: 4.0,
        decal_spacing: 2.0,
        decals,
        ..ScatterPalette::new(name)
    })
}

/// The surface maps and `Depth` a scattered decal of the picture at
/// `texture` takes, when it's one of the wear decals' pictures: its maps,
/// and its depth for `longer` units along its longer side.
pub(crate) fn scattered_surface(texture: &str, longer: f32) -> Vec<(&'static str, Value)> {
    let Some((decal, seed)) = WearDecal::from_picture(texture) else {
        return Vec::new();
    };
    let [width, height] = decal.size();
    let scale = longer / width.max(height);
    decal
        .properties(seed, scale)
        .into_iter()
        .filter(|(name, _)| matches!(*name, "NormalMap" | "RoughnessMap" | "HeightMap" | "Depth"))
        .collect()
}

impl EditorApp {
    /// Inserts `decal` as a ProjectedDecal lying on what the middle of the
    /// view looks at (its maps written into the project first).
    pub(in crate::app) fn insert_wear_decal(&mut self, decal: WearDecal, near: Option<InstanceId>) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output.warning(
                "A wear decal's pictures are written into the project: save the project first, \
                 then insert it again.",
            );
            return;
        };
        // A pavement marking starts fresh, as on a newly painted road.
        let seed = if decal.group() == WearGroup::PavementMarkings {
            marking_look(fresh_seed(), 0.0)
        } else {
            fresh_seed()
        };
        if let Err(err) = write_wear_decal_files(&project, decal, seed) {
            self.output.error(format!(
                "Could not write the {}'s pictures: {err}",
                decal.label()
            ));
            return;
        }
        let spot = self.viewport.spawn_spot(&self.world);
        let camera = self.viewport.render_camera();
        let normal = if spot.floating { Vec3::Y } else { spot.normal };
        let mut properties = decal.properties(seed, 1.0);
        properties.push((
            "Position",
            Value::Vector3(Vector3::new(spot.point.x, spot.point.y, spot.point.z)),
        ));
        properties.push((
            "Orientation",
            Value::Vector3(lying_orientation(
                normal,
                camera.look_at - camera.position,
                decal,
            )),
        ));
        let props = decal.props(seed, 1.0);
        if props.is_empty() {
            self.insert_named(Insertable::ProjectedDecal, near, decal.name(), properties);
            return;
        }
        keep_off_props(&mut properties, normal);
        // A decal with 3D pieces over it goes in a Model with them, so
        // they move, copy and delete as one.
        for prop in &props {
            if let Err(err) = super::terrain::plants::write_plant(&project, &prop.model) {
                self.output
                    .error(format!("Could not write `{}`: {err}", prop.model));
                return;
            }
        }
        let width_along = lying_axis(normal, camera.look_at - camera.position, decal);
        let assets = &self.assets;
        let pieces = prop_parts(&props, spot.point, normal, width_along, |model| {
            assets.model_blocking(model).map(|model| model.size)
        });
        let before = self.world.clone();
        let parent = crate::tree::insert_parent(&self.world, near, Insertable::Model);
        let name = crate::tree::unique_name(&self.world, parent, decal.label());
        let Ok(group) = self.world.create(ClassName::Model) else {
            return;
        };
        let _ = self.world.set_name(group, &name);
        let _ = self.world.set_parent(group, Some(parent));
        let Ok(id) = self.world.create(ClassName::ProjectedDecal) else {
            return;
        };
        let _ = self.world.set_name(id, decal.name());
        for (property, value) in properties {
            let _ = self.world.set_property(id, property, value);
        }
        let _ = self.world.set_parent(id, Some(group));
        if let Some(foot) = curb_foot(decal, 1.0, spot.point, normal, width_along)
            && let Ok(id) = self.world.create(ClassName::ProjectedDecal)
        {
            let _ = self.world.set_name(id, "CurbFoot");
            for (property, value) in foot {
                let _ = self.world.set_property(id, property, value);
            }
            let _ = self.world.set_parent(id, Some(group));
        }
        for (model, piece) in props.iter().zip(pieces) {
            let Ok(part) = self.world.create(ClassName::MeshPart) else {
                continue;
            };
            let _ = self.world.set_name(part, model.name());
            for (property, value) in piece {
                let _ = self.world.set_property(part, property, value);
            }
            let _ = self.world.set_parent(part, Some(group));
        }
        self.history
            .record_world(&mut self.world, format!("Insert {name}"), before);
        self.history.seal();
        self.select_from_viewport(Some(group));
    }

    /// Gives each selected wear decal a new look of the same kind: new
    /// maps made and written, its pictures pointed at them, as one step
    /// that undoes. Its place, size and tint stay.
    pub(in crate::app) fn new_wear_decal_look(&mut self) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        // A selected group (a curb's leaves, say) brings the decals in it.
        let mut picked: Vec<InstanceId> = Vec::new();
        for &id in &self.selection {
            picked.push(id);
            if let Some(instance) = self.world.get(id)
                && instance.class() == ClassName::Model
            {
                picked.extend(instance.children().iter().copied());
            }
        }
        let chosen: Vec<(InstanceId, WearDecal, u32, u32)> = picked
            .iter()
            .filter_map(|&id| {
                let instance = self.world.get(id)?;
                if instance.class() != ClassName::ProjectedDecal {
                    return None;
                }
                let texture = instance.property("Texture")?.as_str()?;
                let (decal, old) = WearDecal::from_picture(texture)?;
                // A pavement marking keeps its age: only its look changes.
                let seed = if decal.group() == WearGroup::PavementMarkings {
                    marking_look(fresh_seed(), marking_wear(old))
                } else {
                    fresh_seed()
                };
                Some((id, decal, old, seed))
            })
            .collect();
        if chosen.is_empty() {
            self.output.warning(tr(
                "Select a wear decal first (one inserted from Insert › Decals): New Look makes \
                 it again with a different random look.",
            ));
            return;
        }
        let looks: Vec<(WearDecal, u32)> = chosen
            .iter()
            .map(|&(_, decal, _, seed)| (decal, seed))
            .collect();
        if let Err(err) = write_wear_decal_looks(&project, &looks) {
            self.output
                .error(format!("Could not write the wear decals' pictures: {err}"));
            return;
        }
        let before = self.world.clone();
        for &(id, decal, old, seed) in &chosen {
            let files = decal.files(seed);
            // Its bank of dirt beside it is its look's own: the new one
            // fits where the old one was.
            if let (Some(old_bank), Some(bank)) = (decal.files(old).bank, &files.bank) {
                let siblings = self
                    .world
                    .get(id)
                    .and_then(|decal| decal.parent())
                    .and_then(|group| self.world.get(group))
                    .map(|group| group.children().to_vec())
                    .unwrap_or_default();
                for sibling in siblings {
                    let is_old = self.world.get(sibling).is_some_and(|part| {
                        part.property("MeshId").and_then(Value::as_str) == Some(old_bank.as_str())
                    });
                    if is_old {
                        let _ =
                            self.world
                                .set_property(sibling, "MeshId", Value::String(bank.clone()));
                    }
                }
            }
            for (name, path) in [
                ("Texture", files.color),
                ("NormalMap", files.normal),
                ("RoughnessMap", files.roughness),
                ("HeightMap", files.height),
            ] {
                let _ = self.world.set_property(id, name, Value::String(path));
            }
        }
        let label = if chosen.len() == 1 {
            tr("New look for a wear decal").to_string()
        } else {
            tr_args(
                "New looks for {count} wear decals",
                &[("count", &chosen.len().to_string())],
            )
        };
        self.history.record_world(&mut self.world, label, before);
        self.history.seal();
    }

    /// Makes a "Road Wear" scatter palette of the wear decals and shows it
    /// in the Scatter panel, ready for its Paint decals brush.
    pub(in crate::app) fn new_road_wear_palette(&mut self) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output
                .warning("A palette is saved in the project: save the project first.");
            return;
        };
        self.refresh_scatter_palettes();
        self.save_scatter_palette();
        let name = unique_name(&self.scatter.palettes, ROAD_WEAR_PALETTE, None);
        let palette = match road_wear_palette(&project, &name, fresh_seed()) {
            Ok(palette) => palette,
            Err(err) => {
                self.output
                    .error(format!("Could not write the wear decals' pictures: {err}"));
                return;
            }
        };
        self.output.info(format!(
            "Made the palette `{name}`. Paint it onto the terrain with the Scatter panel's Paint \
             decals brush."
        ));
        // A project with no palettes yet shows one empty, unsaved one: the
        // new palette takes its place.
        if self.scatter.palettes.len() == 1
            && self.scatter.palettes[0].file.is_none()
            && self.scatter.palettes[0].palette.items.is_empty()
            && self.scatter.palettes[0].palette.decals.is_empty()
        {
            self.scatter.palettes.clear();
        }
        self.scatter.palettes.push(PaletteEntry {
            file: None,
            palette,
        });
        self.scatter.current = self.scatter.palettes.len() - 1;
        self.scatter.dirty = true;
        self.save_scatter_palette();
        self.open_scatter();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rotation `Orientation` (degrees) stands for, as the engine reads it.
    fn rotation_of(orientation: Vector3) -> axcenity_render::glam::Mat3 {
        let degrees = Vec3::new(orientation.x, orientation.y, orientation.z);
        axcenity_render::glam::Mat3::from_quat(axcenity_procedural::rotation_from_orientation(
            degrees,
        ))
    }

    /// An empty folder of its own for one test.
    fn scratch(test: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-wear-decals-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn every_ground_photo_the_wear_decals_are_made_of_is_in_the_editor() {
        for kind in GroundKind::ALL {
            let photo = ground_photo(kind).unwrap_or_else(|| panic!("{kind:?}"));
            assert!(photo.color.width >= 512 && photo.metres > 1.0, "{kind:?}");
        }
    }

    #[test]
    fn writing_a_wear_decal_makes_its_look_and_keeps_a_map_the_project_already_has() {
        let project = scratch("keeps");
        let files = WearDecal::OilStain.files(9);
        let own = project.join(&files.normal);
        std::fs::create_dir_all(own.parent().unwrap()).unwrap();
        std::fs::write(&own, b"mine").unwrap();
        write_wear_decal_files(&project, WearDecal::OilStain, 9).unwrap();
        assert_eq!(std::fs::read(&own).unwrap(), b"mine");
        for path in files.all() {
            assert!(project.join(path).is_file(), "{path}");
        }
        // 1.8 m at 2.5 mm a pixel, with where it shows in alpha.
        let color = image::open(project.join(&files.color)).unwrap();
        assert_eq!((color.width(), color.height()), (720, 720));
        assert!(color.color().has_alpha());
        let height = image::open(project.join(&files.height)).unwrap();
        assert_eq!(height.width(), 720);
        // Another seed is another look, in files of its own.
        write_wear_decal_files(&project, WearDecal::OilStain, 10).unwrap();
        let other = std::fs::read(project.join(WearDecal::OilStain.files(10).color)).unwrap();
        assert_ne!(other, std::fs::read(project.join(&files.color)).unwrap());
    }

    #[test]
    fn a_wear_decal_faces_up_off_the_ground_and_lines_run_the_way_you_look() {
        let forward = Vec3::new(0.0, -0.5, -1.0);
        let lane = rotation_of(lying_orientation(Vec3::Y, forward, WearDecal::WhiteLine));
        // The box's front (-Z) is the ground's normal, its width (X) the
        // way the camera looks.
        assert!((-lane.z_axis).distance(Vec3::Y) < 1e-3, "{lane:?}");
        assert!(lane.x_axis.distance(Vec3::NEG_Z) < 1e-3, "{lane:?}");
        // Curb gravel lies across the view (the picture's right, -X, on
        // the camera's right), its top edge (+Y) away from the camera,
        // against the curb it looks at.
        let gravel = rotation_of(lying_orientation(Vec3::Y, forward, WearDecal::CurbGravel));
        assert!(gravel.x_axis.distance(Vec3::NEG_X) < 1e-3, "{gravel:?}");
        assert!(gravel.y_axis.distance(Vec3::NEG_Z) < 1e-3, "{gravel:?}");
        // Looking straight down still gives a decal lying flat.
        let down = rotation_of(lying_orientation(Vec3::Y, Vec3::NEG_Y, WearDecal::OilStain));
        assert!((-down.z_axis).distance(Vec3::Y) < 1e-3, "{down:?}");
    }

    #[test]
    fn curb_leaves_lie_on_the_ground_in_the_decal_against_the_curb() {
        let decal = WearDecal::CurbLeaves;
        let props = decal.props(3, 1.0);
        let forward = Vec3::new(0.0, -0.5, -1.0);
        let centre = Vec3::new(10.0, 2.0, -4.0);
        let along = lying_axis(Vec3::Y, forward, decal);
        // Its bank of dirt is written with its pictures.
        let project = scratch("curb-leaves");
        write_wear_decal_files(&project, decal, 3).unwrap();
        let pieces = prop_parts(&props, centre, Vec3::Y, along, |model| {
            // Every built-in plant is in the editor, so its size can be read.
            let Some((_, bytes)) = super::super::terrain::plants::built_in_plant(model) else {
                return axcenity_assets::load_model_file(&project.join(model))
                    .ok()
                    .map(|model| model.size);
            };
            axcenity_assets::load_model(bytes, Path::new("."), axcenity_assets::ModelFormat::Gltf)
                .ok()
                .map(|model| model.size)
        });
        assert_eq!(pieces.len(), props.len());
        // The bank first: as wide as the decal, out from the curb's edge
        // (away from the camera), a few centimetres high, a little sunk.
        let bank = &pieces[0];
        assert!(bank.contains(&("MeshId", Value::String(decal.files(3).bank.unwrap()))));
        let (Some((_, Value::Vector3(size))), Some((_, Value::Vector3(at)))) = (
            bank.iter().find(|(n, _)| *n == "Size"),
            bank.iter().find(|(n, _)| *n == "Position"),
        ) else {
            panic!("{bank:?}")
        };
        let [length, depth] = decal.size();
        assert!((size.x - length).abs() < 1e-3, "{size:?}");
        assert!(size.y > 0.2 && size.y < 0.3, "{size:?}");
        assert!(size.z > depth * 0.4 && size.z < depth * 0.8, "{size:?}");
        assert!(
            (at.z - size.z / 2.0 - (centre.z - depth / 2.0)).abs() < 1e-3,
            "{at:?}"
        );
        assert!(at.y + size.y / 2.0 > centre.y + 0.1, "{at:?}");
        for piece in &pieces {
            let get = |name: &str| {
                piece
                    .iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, v)| v.clone())
            };
            let Some(Value::Vector3(size)) = get("Size") else {
                panic!("{piece:?}")
            };
            let Some(Value::Vector3(at)) = get("Position") else {
                panic!("{piece:?}")
            };
            let Some(Value::Vector3(turn)) = get("Orientation") else {
                panic!("{piece:?}")
            };
            // Standing on the ground (a little sunk), upright and low:
            // fallen leaves lie nearly flat.
            let bottom = at.y - size.y / 2.0;
            assert!(
                bottom < centre.y && bottom > centre.y - size.y * 0.2,
                "{piece:?}"
            );
            assert!(
                rotation_of(turn).y_axis.distance(Vec3::Y) < 1e-3,
                "{piece:?}"
            );
            assert!(size.y < 0.4, "{piece:?}");
            // Within the decal: it runs across the view (along X here),
            // its top edge (the curb) away from the camera (-Z).
            assert!((at.x - centre.x).abs() <= length / 2.0, "{piece:?}");
            assert!((at.z - centre.z).abs() < depth, "{piece:?}");
        }
        assert!(
            pieces
                .iter()
                .filter(|p| {
                    let at = p.iter().find(|(n, _)| *n == "Position");
                    matches!(at, Some((_, Value::Vector3(at))) if at.z < centre.z)
                })
                .count()
                * 2
                > pieces.len()
        );
        // The decal under them reaches only just above the ground, so it
        // doesn't paint over them.
        let mut properties = decal.properties(3, 1.0);
        properties.push((
            "Position",
            Value::Vector3(Vector3::new(centre.x, centre.y, centre.z)),
        ));
        keep_off_props(&mut properties, Vec3::Y);
        let value = |name: &str| {
            properties
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.clone())
        };
        let (Some(Value::Vector3(at)), Some(Value::Vector3(size))) =
            (value("Position"), value("Size"))
        else {
            panic!("{properties:?}")
        };
        let top = at.y + size.z / 2.0;
        assert!(
            (top - (centre.y + axcenity_procedural::wear_decals::ABOVE_PROPS)).abs() < 1e-4,
            "{at:?} {size:?}"
        );
        assert!(at.y - size.z / 2.0 < centre.y - 0.3);
    }

    #[test]
    fn inserted_curb_leaves_bring_their_bank_of_dirt_and_a_new_look_brings_a_new_one() {
        let parent = scratch("insert-curb-leaves");
        let folder = axcenity_project::create_project(&parent, "Curb").unwrap();
        let mut app = EditorApp::new(Some(&folder));
        app.insert_wear_decal(WearDecal::CurbLeaves, None);
        let group = *app.selection.first().expect("the group is selected");
        let bank_of = |app: &EditorApp| {
            let children = app.world.get(group).unwrap().children().to_vec();
            children
                .into_iter()
                .find(|&id| app.world.get(id).unwrap().name() == "DirtBank")
                .and_then(|id| {
                    app.world
                        .get(id)?
                        .property("MeshId")?
                        .as_str()
                        .map(str::to_owned)
                })
                .expect("a DirtBank")
        };
        let bank = bank_of(&app);
        assert!(folder.join(&bank).is_file(), "{bank}");
        // It loads with its silt and its curled leaves, the leaves' shared
        // picture written beside it.
        let model = axcenity_assets::load_model_file(&folder.join(&bank)).unwrap();
        assert!(model.size[1] > 0.2, "{:?}", model.size);
        let materials: Vec<&str> = model
            .primitives
            .iter()
            .map(|primitive| primitive.material.name.as_str())
            .collect();
        assert!(
            materials.contains(&"Silt") && materials.contains(&"Leaves"),
            "{materials:?}"
        );
        // Its leaves flutter, a corner at a time (loose ones by their tips),
        // still lit as dry leaves on the ground.
        let leaves = model
            .primitives
            .iter()
            .find(|primitive| primitive.material.name == "Leaves")
            .unwrap();
        assert!(leaves.material.flutter > 0.0 && leaves.material.foliage_data);
        assert_eq!(leaves.material.translucency, 0.0);
        assert!(leaves.material.evergreen, "the Season leaves them be");
        assert_eq!(leaves.colors.len(), leaves.positions.len());
        let stirring = leaves.colors.iter().filter(|c| c[2] > 0.0).count();
        assert!(
            stirring > 0 && stirring < leaves.colors.len() / 2,
            "{stirring}"
        );
        use axcenity_procedural::wear_decals::{CURB_FOOT_COLOR, LEAF_CARD_COLOR};
        assert!(folder.join(LEAF_CARD_COLOR).is_file());
        // The damp band up the curb's foot comes too, its picture written.
        let children = app.world.get(group).unwrap().children().to_vec();
        let foot = children
            .iter()
            .find(|&&id| app.world.get(id).unwrap().name() == "CurbFoot")
            .expect("a CurbFoot");
        assert_eq!(
            app.world
                .get(*foot)
                .unwrap()
                .property("Texture")
                .and_then(Value::as_str),
            Some(CURB_FOOT_COLOR)
        );
        assert!(folder.join(CURB_FOOT_COLOR).is_file());
        app.new_wear_decal_look();
        let new = bank_of(&app);
        assert_ne!(new, bank);
        assert!(folder.join(&new).is_file(), "{new}");
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn an_inserted_patch_stands_proud_of_the_road_and_a_new_look_brings_a_new_one() {
        let parent = scratch("insert-patch");
        let folder = axcenity_project::create_project(&parent, "Patch").unwrap();
        let mut app = EditorApp::new(Some(&folder));
        app.insert_wear_decal(WearDecal::TrenchPatch, None);
        let group = *app.selection.first().expect("the group is selected");
        let raised = |app: &EditorApp| {
            let children = app.world.get(group).unwrap().children().to_vec();
            let id = children
                .into_iter()
                .find(|&id| app.world.get(id).unwrap().name() == "RaisedPatch")
                .expect("a RaisedPatch");
            let part = app.world.get(id).unwrap();
            let mesh = part
                .property("MeshId")
                .and_then(Value::as_str)
                .unwrap()
                .to_owned();
            let size = match part.property("Size") {
                Some(Value::Vector3(size)) => *size,
                other => panic!("{other:?}"),
            };
            (mesh, size)
        };
        let (mesh, size) = raised(&app);
        assert!(folder.join(&mesh).is_file(), "{mesh}");
        // As big as the decal's picture, a couple of centimetres high.
        let [w, h] = WearDecal::TrenchPatch.size();
        assert!(
            (size.x - w).abs() < 0.01 && (size.z - h).abs() < 0.01,
            "{size:?}"
        );
        assert!(size.y > 0.05 && size.y < 0.15, "{size:?}");
        let model = axcenity_assets::load_model_file(&folder.join(&mesh)).unwrap();
        let surface = &model.primitives[0].material;
        assert_eq!(surface.name, "Patch");
        assert!(
            surface.base_color_texture.is_some(),
            "textured as its decal is"
        );
        app.new_wear_decal_look();
        let (new, _) = raised(&app);
        assert_ne!(new, mesh);
        assert!(folder.join(&new).is_file(), "{new}");
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn the_road_wear_palette_scatters_wear_decals_at_their_real_size() {
        let project = scratch("palette");
        let palette = road_wear_palette(&project, ROAD_WEAR_PALETTE, 5).unwrap();
        assert_eq!(palette.decals.len(), ROAD_WEAR.len());
        for (entry, (decal, _)) in palette.decals.iter().zip(ROAD_WEAR) {
            assert!(project.join(&entry.texture).is_file());
            let [width, height] = decal.size();
            assert!(entry.min_size < width.max(height) && width.max(height) < entry.max_size);
            assert!((entry.aspect - width / height).abs() < 1e-4);
        }
        assert!(palette.decal_density > 0.0);
    }

    #[test]
    fn a_scattered_wear_decal_takes_its_maps_and_a_depth_for_its_size() {
        let cracks = WearDecal::AsphaltCracks;
        let [width, _] = cracks.size();
        let surface = scattered_surface(&cracks.files(3).color, width * 2.0);
        let value = |name: &str| {
            surface
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(
            value("NormalMap"),
            Some(Value::String(cracks.files(3).normal))
        );
        let depth = value("Depth").and_then(|v| v.as_number()).unwrap() as f32;
        assert!((depth - cracks.depth() * 2.0).abs() < 1e-4);
        assert!(scattered_surface("assets/textures/stain.png", 3.0).is_empty());
    }
}
