//! Sculpt mode (Phase 60): brushes that push the active object's surface
//! about in the 3D view, its mask, and more detail to sculpt.
//!
//! The active object's mesh is copied into a [`Sculpt`] (kept until the
//! mesh changes some other way), which the brushes move. The view draws
//! the sculpt's chunks as meshes of their own, in place of the object: a
//! dab marks the chunks it touched, and only those are made again, with
//! the same key and a new version, so the renderer writes their corners
//! over the old ones on the GPU. Masked triangles are drawn darker.
//!
//! Each stroke is one undo step ("Sculpt Stroke"); the moved vertices go
//! back into the mesh when it ends. Ctrl does the brush's other way and
//! Shift smooths; `[` and `]` change the radius; a pen's pressure (where
//! the platform reports it) changes the radius or strength. Grab and Snake
//! Hook drag on the plane facing the camera through where they took hold.
//! The mask isn't an undo step; it's kept on the object and saved in the
//! sidecar (R15.1b), so it's there again after reopening. Hide Masked
//! hides the masked triangles until Show All. Voxel Remesh and Subdivide replace the
//! mesh, as an undo step each (carrying its Vertex Paint across).
//!
//! Vertex Paint (`vertex_paint.rs`): the same strokes paint color,
//! roughness and metalness onto the vertices, and the chunks are drawn
//! with it.

use axcenity_locale::{tr, tr_args};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axcenity_mesh_edit::paint::BrushFalloff;
use axcenity_mesh_edit::sculpt::{
    MeshFilter, Sculpt, SculptBrush, SculptDab, SculptTool, regions_at_level, triangle_regions,
};
use axcenity_mesh_edit::{subdivide, voxel_remesh};
use axcenity_render::glam::{Mat4, Vec3};
use axcenity_render::{
    Channel, ChannelMap, DrawItem, Material, MeshSource, Shape, TextureMaps, TextureSource,
};
use eframe::egui;

use super::curve_brush::CurveTool;
use super::cut_lines::CutLineTool;
use super::live_detail::{LiveDetail, LiveStroke};
use super::projector::ProjectorState;
use super::regions::AreaTool;
use super::sculpt_layers::{drop_layers, merged_note, take_into_layers};
use super::stamps::{StampThumbs, stroke_ui};
use super::vertex_paint::{PaintChannels, chunk_textures, new_paint};
use super::{Mode, ModelStudio, Snapshot, StudioAction, StudioDoc};
use crate::screen::Screen;
use crate::theme::{self, icons};
use crate::{responsive, widgets};
use axcenity_editor_tools::brush_stroke::{BrushStroke, StrokeDab, StrokeGuide, StrokeStyle};

/// Sculpt chunks' mesh keys, apart from the models' own.
static NEXT_KEY: AtomicU64 = AtomicU64::new(1 << 62);
/// Versions start at 1: a mesh at version 0 is never rewritten.
static NEXT_VERSION: AtomicU64 = AtomicU64::new(1);

/// Clay, and the darker grey masked parts are drawn in.
const CLAY: [f32; 3] = [0.72, 0.68, 0.62];
const MASKED: [f32; 3] = [0.22, 0.22, 0.25];

/// Sculpt mode's state.
pub struct SculptState {
    pub brush: SculptBrush,
    /// How strokes lay their dabs (Freehand, Spray, Drag a stamp, Line,
    /// Steady).
    pub stroke_style: StrokeStyle,
    /// The stamps' buttons' pictures.
    thumbs: StampThumbs,
    /// What strokes change: the shape, and Vertex Paint's channels.
    pub paint: PaintChannels,
    /// Voxel Remesh's voxel size, in units.
    pub voxel_size: f32,
    /// About how many quads Quad Remesh makes.
    pub quad_faces: usize,
    /// The Mesh Filter picked, and how much it does (R15.1).
    pub filter: MeshFilter,
    pub filter_amount: f32,
    /// Live detail: strokes split and merge the triangles under the brush.
    pub live: LiveDetail,
    /// Each region drawn in a color of its own.
    pub show_regions: bool,
    /// Draw areas: dragging draws a box or lasso to mask or hide.
    pub area: AreaTool,
    /// Cut lines: Trim, Split or Hide Side along a line on the view.
    pub cut: CutLineTool,
    /// The curve brush: a tube or copies laid along a curve drawn on the
    /// model.
    pub curve: CurveTool,
    /// The Projector: an image over the view that strokes go through.
    pub projector: ProjectorState,
    pub(super) cache: Option<SculptCache>,
    pub(super) stroke: Option<Stroke>,
    /// The pen's pressure while it's down, if the platform reports it.
    pressure: Option<f32>,
    /// What the last action did or why it didn't, for the hint.
    pub status: Option<String>,
}

impl Default for SculptState {
    fn default() -> Self {
        Self {
            brush: SculptBrush::default(),
            stroke_style: StrokeStyle::default(),
            thumbs: StampThumbs::default(),
            paint: PaintChannels::default(),
            voxel_size: 0.05,
            quad_faces: 2000,
            filter: MeshFilter::Smooth,
            filter_amount: 0.5,
            live: LiveDetail::default(),
            show_regions: false,
            area: AreaTool::default(),
            cut: CutLineTool::default(),
            curve: CurveTool::default(),
            projector: ProjectorState::default(),
            cache: None,
            stroke: None,
            pressure: None,
            status: None,
        }
    }
}

/// The active object's mesh being sculpted, and the meshes drawn for it.
pub(super) struct SculptCache {
    pub(super) object: usize,
    /// The document's revision the sculpt matches.
    pub(super) revision: u64,
    pub(super) sculpt: Sculpt,
    /// Each chunk's meshes: its triangles not masked, and masked.
    pub(super) meshes: Vec<[Option<Arc<ChunkMesh>>; 2]>,
    /// Each chunk's Vertex Paint textures (color, roughness and
    /// metalness), while the object has Vertex Paint.
    pub(super) textures: Vec<Option<[Arc<dyn TextureSource>; 2]>>,
}

/// A stroke under way.
pub(super) struct Stroke {
    /// The undo step's state (none for the Mask brush, which isn't one).
    before: Option<Snapshot>,
    pub(super) tool: SculptTool,
    invert: bool,
    /// Where the last dab was on the view, and in the object.
    last: Option<(egui::Pos2, Vec3)>,
    /// How far the mouse has gone since the last dab, in points.
    travelled: f32,
    /// Grab and Snake Hook: the plane they drag on (a point and its
    /// normal), and the radius they took hold with.
    plane: Option<(Vec3, Vec3, f32)>,
    /// Where the dabs go on the view (not for the brushes that drag).
    path: Option<BrushStroke>,
    /// The places Live detail has still to refine.
    pub(super) live: LiveStroke,
}

/// One chunk's triangles, drawn as a mesh.
pub(super) struct ChunkMesh {
    key: u64,
    version: u64,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    /// Into the chunk's Vertex Paint textures (empty without).
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl MeshSource for ChunkMesh {
    fn key(&self) -> u64 {
        self.key
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &self.uvs
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
    fn version(&self) -> u64 {
        self.version
    }
}

impl SculptState {
    /// True while a stroke is under way.
    pub fn busy(&self) -> bool {
        self.stroke.is_some()
    }

    /// Forgets the sculpt, for another model.
    pub(super) fn forget(&mut self) {
        self.cache = None;
        self.stroke = None;
        self.status = None;
    }

    /// The radius and strength a dab has now, with the pen's pressure.
    fn radius_and_strength(&self) -> (f32, f32) {
        let pressure = self.pressure.unwrap_or(1.0);
        let brush = &self.brush;
        let radius = brush.radius * if brush.pressure_radius { pressure } else { 1.0 };
        let strength = brush.strength
            * if brush.pressure_strength {
                pressure
            } else {
                1.0
            };
        (radius.max(0.5), strength)
    }

    /// The pen's pressure from this frame's touches (kept while it's down).
    fn read_pressure(&mut self, ui: &egui::Ui) {
        ui.input(|input| {
            for event in &input.events {
                if let egui::Event::Touch { phase, force, .. } = event {
                    self.pressure = match phase {
                        egui::TouchPhase::End | egui::TouchPhase::Cancel => None,
                        _ => force.map(|force| force.clamp(0.05, 1.0)),
                    };
                }
            }
        });
    }

    /// The meshes of the chunks a dab (or the mask, or paint) changed,
    /// made again.
    fn refresh_meshes(cache: &mut SculptCache) {
        for chunk in cache.sculpt.take_dirty_chunks() {
            let (positions, normals, uvs, lists) = match cache.sculpt.painted_chunk(chunk) {
                Some(mut painted) => {
                    cache.textures[chunk] = Some(chunk_textures(&mut painted));
                    (
                        painted.positions,
                        painted.normals,
                        painted.uvs,
                        [painted.clay, painted.masked],
                    )
                }
                None => {
                    cache.textures[chunk] = None;
                    let (positions, normals) = cache.sculpt.chunk_corners(chunk);
                    let chunk = &cache.sculpt.chunks()[chunk];
                    (
                        positions,
                        normals,
                        Vec::new(),
                        [chunk.clay.clone(), chunk.masked.clone()],
                    )
                }
            };
            for (kind, indices) in lists.into_iter().enumerate() {
                let old = &cache.meshes[chunk][kind];
                cache.meshes[chunk][kind] = (!indices.is_empty()).then(|| {
                    // The GPU's copy keeps its triangles and takes new
                    // corners; different triangles need a new key.
                    let key = match old {
                        Some(old) if old.indices == indices && old.uvs.len() == uvs.len() => {
                            old.key
                        }
                        _ => NEXT_KEY.fetch_add(1, Ordering::Relaxed),
                    };
                    Arc::new(ChunkMesh {
                        key,
                        version: NEXT_VERSION.fetch_add(1, Ordering::Relaxed),
                        positions: positions.clone(),
                        normals: normals.clone(),
                        uvs: uvs.clone(),
                        indices,
                    })
                });
            }
        }
    }
}

/// The sculpt of `doc`'s active object in `cache`, made again if the mesh
/// changed some other way since (an undo, an operation). The mask is the
/// object's, if it still fits the vertices.
pub(super) fn sculpt_of<'a>(
    cache: &'a mut Option<SculptCache>,
    doc: &StudioDoc,
) -> Option<&'a mut SculptCache> {
    let mesh = doc.mesh()?;
    let fresh = cache
        .as_ref()
        .is_some_and(|cache| cache.object == doc.active && cache.revision == doc.revision);
    if !fresh {
        let mut sculpt = Sculpt::new(mesh);
        if let Some(object) = doc.model.objects.get(doc.active) {
            if let Some(mask) = object.mask() {
                sculpt.set_mask(mask);
            }
            sculpt.set_vertex_paint(object.vertex_paint().map(|paint| (**paint).clone()));
            sculpt.set_regions(&triangle_regions(mesh, object.regions()));
        }
        *cache = Some(SculptCache {
            object: doc.active,
            revision: doc.revision,
            meshes: vec![[None, None]; sculpt.chunks().len()],
            textures: vec![None; sculpt.chunks().len()],
            sculpt,
        });
    }
    cache.as_mut()
}

impl StudioDoc {
    /// Puts `mesh` in place of the active object's, as one undo step.
    /// `subdivided`: `mesh` is the old one subdivided once, so each face's
    /// region goes to its quads (otherwise the regions go). True if the
    /// object's sculpt layers were merged into the shape (new vertices).
    fn replace_mesh(
        &mut self,
        label: &str,
        mesh: axcenity_mesh_edit::EditMesh,
        subdivided: bool,
    ) -> bool {
        let Some(object) = self.model.objects.get(self.active) else {
            return false;
        };
        let regions = object
            .regions()
            .zip(object.mesh.as_ref())
            .filter(|_| subdivided)
            .and_then(|(regions, old)| regions_at_level(old, regions, 0, 1))
            .filter(|regions| regions.len() == mesh.face_count())
            .unwrap_or_default();
        self.put_mesh(label, mesh, regions)
    }

    /// Puts `mesh` in place of the active object's, its faces in
    /// `regions` (or none), as one undo step. True if the object's sculpt
    /// layers were merged into the shape.
    pub(super) fn put_mesh(
        &mut self,
        label: &str,
        mesh: axcenity_mesh_edit::EditMesh,
        regions: Vec<u32>,
    ) -> bool {
        let before = self.snapshot();
        let Some(object) = self.model.objects.get_mut(self.active) else {
            return false;
        };
        let merged = drop_layers(object);
        // New vertices: the paint is carried over by where they are, and
        // the old mask doesn't fit them.
        object.vertex_paint = object
            .vertex_paint()
            .zip(object.mesh.as_ref())
            .and_then(|(paint, old)| paint.carried(old, &mesh))
            .map(Arc::new);
        object.regions = if regions.len() == mesh.face_count() && regions.iter().any(|&r| r > 0) {
            regions
        } else {
            Vec::new()
        };
        object.mesh = Some(mesh);
        object.mask.clear();
        // Not a level of the old ones: they go (and come back with undo).
        object.detail = None;
        self.selection.clear();
        self.record(label, before);
        merged
    }
}

impl ModelStudio {
    /// What the view draws in place of the active object while sculpting:
    /// its chunks. `None` outside Sculpt mode.
    pub(super) fn sculpt_items(&mut self) -> Option<Vec<DrawItem>> {
        let doc = self.doc.as_ref()?;
        if doc.mode != Mode::Sculpt {
            return None;
        }
        let show_regions = self.sculpt.show_regions;
        let cache = sculpt_of(&mut self.sculpt.cache, doc)?;
        cache.sculpt.set_show_regions(show_regions);
        SculptState::refresh_meshes(cache);
        let plain = |color| Material {
            base_color: color,
            roughness: 0.55,
            ..Material::default()
        };
        // Painted: white (or the masked grey) under the paint's color,
        // with its roughness and metalness.
        let painted = |textures: &[Arc<dyn TextureSource>; 2], masked: bool| Material {
            base_color: if masked { [0.45; 3] } else { [1.0; 3] },
            base_color_texture: Some(textures[0].clone()),
            roughness: 1.0,
            metalness: 1.0,
            maps: TextureMaps {
                roughness: Some(ChannelMap {
                    texture: textures[1].clone(),
                    channel: Channel::Red,
                    invert: false,
                }),
                metalness: Some(ChannelMap {
                    texture: textures[1].clone(),
                    channel: Channel::Green,
                    invert: false,
                }),
                ..TextureMaps::default()
            },
            ..Material::default()
        };
        let items = cache
            .meshes
            .iter()
            .zip(&cache.textures)
            .flat_map(|(meshes, textures)| {
                meshes
                    .iter()
                    .enumerate()
                    .map(move |(kind, mesh)| (mesh, textures, kind))
            })
            .filter_map(|(mesh, textures, kind)| {
                let mesh: Arc<dyn MeshSource> = mesh.clone()?;
                let material = match textures {
                    Some(textures) => painted(textures, kind == 1),
                    None => plain([CLAY, MASKED][kind]),
                };
                Some(DrawItem {
                    lod_bias: 1.0,
                    shape: Shape::Mesh(mesh),
                    // The corners are in the object's own space already.
                    transform: Mat4::IDENTITY,
                    material,
                    uv_tile: 0.0,
                    casts_shadow: true,
                    id: 0,
                    cull_distance: 0.0,
                    skin: None,
                    sway: None,
                    decal_role: Default::default(),
                    weather: Default::default(),
                })
            })
            .collect();
        Some(items)
    }

    /// Starts a stroke at `at` on the view, if the active object has a
    /// mesh, and lays its first dabs. `invert` is the brush's other way;
    /// `smooth` smooths whatever the brush is.
    fn begin_sculpt(
        &mut self,
        screen: &Screen,
        at: egui::Pos2,
        invert: bool,
        smooth: bool,
    ) -> bool {
        let Some(doc) = &self.doc else {
            return false;
        };
        if doc.mode != Mode::Sculpt {
            return false;
        }
        let tool = if smooth {
            SculptTool::Smooth
        } else {
            self.sculpt.brush.tool
        };
        // What changed since goes into the sculpt layers first, and the
        // stroke goes into the picked one.
        let restore = match self.layers_before_stroke(tool) {
            Ok(restore) => restore,
            Err(why) => {
                self.sculpt.status = Some(why);
                return false;
            }
        };
        let Some(doc) = &self.doc else {
            return false;
        };
        let before = (tool != SculptTool::Mask).then(|| doc.snapshot());
        let projector = self.sculpt.projector.for_sculpt(screen);
        let Some(cache) = sculpt_of(&mut self.sculpt.cache, doc) else {
            return false;
        };
        cache.sculpt.begin_stroke();
        cache.sculpt.set_projector(projector);
        cache.sculpt.set_restore(restore);
        cache.sculpt.set_stamp(&self.sculpt.brush.stamp);
        let paint = self.sculpt.paint.brush();
        cache.sculpt.set_vertex_brush(&paint);
        // The first stroke that paints starts the object's Vertex Paint
        // (part of its undo step).
        if paint.paints()
            && cache.sculpt.vertex_paint().is_none()
            && let (Some(object), Some(mesh)) = (doc.model.objects.get(cache.object), doc.mesh())
        {
            cache.sculpt.set_vertex_paint(Some(new_paint(object, mesh)));
        }
        self.sculpt.status = None;
        let (radius, _) = self.sculpt.radius_and_strength();
        let (path, dabs) = if tool.drags() {
            (None, vec![plain_dab(at)])
        } else {
            let (path, dabs) = BrushStroke::begin(self.sculpt.stroke_style, at, radius);
            (Some(path), dabs)
        };
        self.sculpt.stroke = Some(Stroke {
            before,
            tool,
            invert,
            last: None,
            travelled: 0.0,
            plane: None,
            path,
            live: LiveStroke::default(),
        });
        for dab in dabs {
            self.sculpt_dab(screen, dab);
        }
        true
    }

    /// The mouse moved to `at` with the button down: the dabs on the way.
    fn sculpt_move(&mut self, screen: &Screen, at: egui::Pos2) {
        let (radius, _) = self.sculpt.radius_and_strength();
        let step = (self.sculpt.brush.spacing * radius).max(1.0);
        let Some(stroke) = &mut self.sculpt.stroke else {
            return;
        };
        let Some(path) = &mut stroke.path else {
            self.sculpt_drag_to(screen, at);
            return;
        };
        for dab in path.move_to(at, step, radius) {
            self.sculpt_dab(screen, dab);
        }
    }

    /// The button came up: the last dabs (a dragged stamp, a line), then
    /// the stroke ends.
    fn sculpt_release(&mut self, screen: &Screen) {
        let (radius, _) = self.sculpt.radius_and_strength();
        let step = (self.sculpt.brush.spacing * radius).max(1.0);
        let dabs = self
            .sculpt
            .stroke
            .as_mut()
            .and_then(|stroke| stroke.path.as_mut())
            .map(|path| path.finish(step, radius))
            .unwrap_or_default();
        for dab in dabs {
            self.sculpt_dab(screen, dab);
        }
        self.end_sculpt();
    }

    /// A dab on the view, and its mirrored copies.
    fn sculpt_dab(&mut self, screen: &Screen, dab: StrokeDab) {
        let Some(doc) = &self.doc else {
            return;
        };
        let at = dab.at;
        let (radius_points, strength) = self.sculpt.radius_and_strength();
        let (radius_points, strength) = (radius_points * dab.size, strength * dab.strength);
        let turn = self.sculpt.brush.stamp.turn_for(dab.heading, dab.spin);
        let (falloff, symmetry): (BrushFalloff, [bool; 3]) =
            (self.sculpt.brush.falloff, self.sculpt.brush.symmetry);
        let Some(cache) = sculpt_of(&mut self.sculpt.cache, doc) else {
            return;
        };
        let Some(stroke) = &mut self.sculpt.stroke else {
            return;
        };
        let ray = screen.ray(at);
        let drags = stroke.tool.drags();
        let (center, normal, radius) = match stroke.plane {
            Some((point, normal, radius)) if drags => {
                let across = ray.direction.dot(normal);
                if across.abs() < 1e-6 {
                    return;
                }
                let t = (point - ray.origin).dot(normal) / across;
                (ray.origin + ray.direction * t, normal, radius)
            }
            _ => {
                let Some((triangle, t)) = cache.sculpt.ray(ray.origin, ray.direction) else {
                    return;
                };
                let center = ray.origin + ray.direction * t;
                let mut normal = cache.sculpt.triangle_normal(triangle);
                if normal.dot(ray.direction) > 0.0 {
                    normal = -normal;
                }
                let radius = radius_points * screen.studs_per_point(center);
                if drags {
                    stroke.plane = Some((center, -ray.direction, radius));
                }
                (center, normal, radius)
            }
        };
        let dab = SculptDab {
            center,
            normal,
            radius,
            strength,
            motion: stroke.last.map_or(Vec3::ZERO, |(_, last)| center - last),
            invert: stroke.invert,
            up: stamp_up(screen, at, radius_points, turn, center, normal),
        };
        let tool = stroke.tool;
        self.live_detail_before(&dab, symmetry);
        let (Some(cache), Some(stroke)) = (&mut self.sculpt.cache, &mut self.sculpt.stroke) else {
            return;
        };
        cache.sculpt.dab(tool, falloff, symmetry, &dab);
        stroke.last = Some((at, center));
    }

    /// Dabs from the last one toward `at`, one each spacing along the way
    /// (Grab and Snake Hook follow the mouse).
    fn sculpt_drag_to(&mut self, screen: &Screen, at: egui::Pos2) {
        let Some(stroke) = &self.sculpt.stroke else {
            return;
        };
        let Some((from, _)) = stroke.last else {
            self.sculpt_dab(screen, plain_dab(at));
            return;
        };
        if stroke.tool.drags() {
            if from != at {
                self.sculpt_dab(screen, plain_dab(at));
            }
            return;
        }
        let step = (self.sculpt.brush.spacing * self.sculpt.radius_and_strength().0).max(1.0);
        let distance = from.distance(at);
        let travelled = stroke.travelled;
        let mut along = step - travelled;
        while along <= distance {
            self.sculpt_dab(screen, plain_dab(from + (at - from) * (along / distance)));
            along += step;
        }
        if let Some(stroke) = &mut self.sculpt.stroke {
            stroke.travelled = (travelled + distance) % step;
            // Later dabs measure from where the mouse is.
            if let Some(last) = &mut stroke.last {
                last.0 = at;
            }
        }
    }

    /// Ends the stroke: the moved vertices go into the mesh, as one undo
    /// step.
    fn end_sculpt(&mut self) {
        // The places since the last refine, even on a big model.
        self.refine_live();
        let Some(stroke) = self.sculpt.stroke.take() else {
            return;
        };
        self.sculpt.pressure = None;
        let (Some(doc), Some(cache)) = (&mut self.doc, &mut self.sculpt.cache) else {
            return;
        };
        let Some(before) = stroke.before else {
            // A Mask stroke: the object keeps the mask, to be saved.
            doc.set_mask(cache.object, cache.sculpt.mask());
            return;
        };
        let Some(object) = doc.model.objects.get_mut(cache.object) else {
            return;
        };
        let moved = object
            .mesh
            .as_mut()
            .is_some_and(|mesh| cache.sculpt.write_back(mesh));
        let painted = cache.sculpt.take_painted();
        if painted {
            object.vertex_paint = cache.sculpt.vertex_paint().cloned().map(Arc::new);
        }
        cache.sculpt.set_restore(None);
        // The stroke goes into the picked sculpt layer (part of its step).
        take_into_layers(object);
        if moved || painted || stroke.live.refined {
            let label = if moved || stroke.live.refined {
                tr("Sculpt Stroke")
            } else {
                tr("Vertex Paint Stroke")
            };
            doc.record(label, before);
            // The sculpt is the mesh as it is now.
            cache.revision = doc.revision;
        }
    }

    /// The document and the active object's sculpt, made if need be.
    pub(super) fn sculpt_and_doc(&mut self) -> Option<(&mut StudioDoc, &mut SculptCache)> {
        let doc = self.doc.as_mut()?;
        let cache = sculpt_of(&mut self.sculpt.cache, doc)?;
        Some((doc, cache))
    }

    /// A whole stroke through `points` in the 3D view, as dragging the
    /// mouse along them sculpts it.
    #[cfg(any(test, feature = "test-support"))]
    pub fn sculpt_stroke(&mut self, screen: &Screen, points: &[egui::Pos2], invert: bool) -> bool {
        let Some((&first, rest)) = points.split_first() else {
            return false;
        };
        if !self.begin_sculpt(screen, first, invert, false) {
            return false;
        }
        for &at in rest {
            self.sculpt_move(screen, at);
        }
        self.sculpt_release(screen);
        true
    }

    /// The active object's sculpt, for tests.
    #[cfg(any(test, feature = "test-support"))]
    pub fn sculpt_of(&mut self) -> Option<&Sculpt> {
        let doc = self.doc.as_ref()?;
        Some(&sculpt_of(&mut self.sculpt.cache, doc)?.sculpt)
    }

    /// What the mouse does in the 3D view in Sculpt mode: strokes (Ctrl
    /// the other way, Shift smooths). Draws the brush.
    pub(super) fn sculpt_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
    ) {
        // Alt-drag moves the Projector; it's drawn under the brush.
        let placing = self.projector_in_view(ui, response);
        if self.sculpt.stroke.is_none()
            && (placing
                || self.area_in_view(ui, response, screen)
                || self.cut_line_in_view(ui, response, screen)
                || self.curve_in_view(ui, response, screen))
        {
            return;
        }
        self.sculpt.read_pressure(ui);
        let (pointer, modifiers, pressed, down) = ui.input(|input| {
            (
                input.pointer.latest_pos(),
                input.modifiers,
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
            )
        });
        let over =
            pointer.is_some_and(|at| response.rect.contains(at)) && response.contains_pointer();
        if pressed && over && self.sculpt.stroke.is_none() {
            if let Some(at) = pointer {
                self.begin_sculpt(screen, at, modifiers.command, modifiers.shift);
            }
        } else if self.sculpt.stroke.is_some() {
            if let Some(at) = pointer.filter(|_| down) {
                self.sculpt_move(screen, at);
            }
            if !down {
                self.sculpt_release(screen);
            }
        }
        if let Some(at) = pointer.filter(|_| over) {
            let (radius, _) = self.sculpt.radius_and_strength();
            let guide = self
                .sculpt
                .stroke
                .as_ref()
                .and_then(|stroke| stroke.path.as_ref())
                .map_or(StrokeGuide::None, |path| path.guide(radius));
            draw_brush(ui, response.rect, at, radius, guide);
        }
    }

    /// `[` and `]` change the brush's radius.
    pub(super) fn sculpt_keys(&mut self, ui: &mut egui::Ui) {
        let (smaller, bigger) = ui.input_mut(|input| {
            use crate::shortcuts::{Action, consume};
            (
                consume(input, Action::BrushSmaller),
                consume(input, Action::BrushBigger),
            )
        });
        let brush = &mut self.sculpt.brush;
        if smaller {
            brush.radius = (brush.radius / 1.15).max(1.0);
        }
        if bigger {
            brush.radius = (brush.radius * 1.15).min(1000.0);
        }
    }

    /// Voxel Remesh (`remesh`) or Subdivide on the active object, as one
    /// undo step.
    pub fn sculpt_detail(&mut self, remesh: bool) {
        let Some(doc) = &mut self.doc else {
            return;
        };
        let Some(mesh) = doc.mesh() else {
            return;
        };
        let (label, result) = if remesh {
            (
                tr("Voxel Remesh"),
                voxel_remesh(mesh, self.sculpt.voxel_size),
            )
        } else {
            (tr("Subdivide"), subdivide(mesh))
        };
        self.sculpt.status = Some(match result {
            Ok(mesh) => {
                let faces = mesh.face_count();
                let done = tr_args(
                    "{label}: {faces} faces",
                    &[("label", &label), ("faces", &faces)],
                );
                if doc.replace_mesh(label, mesh, !remesh) {
                    format!("{done}. {}", merged_note(label))
                } else {
                    done
                }
            }
            Err(why) => why,
        });
    }

    /// Runs `filter` over the active object's whole mesh by `amount` (masks
    /// hold it back), as one undo step ("Mesh Filter: Smooth"). R15.1.
    pub fn mesh_filter(&mut self, filter: MeshFilter, amount: f32) -> bool {
        let Some(doc) = &mut self.doc else {
            return false;
        };
        let before = doc.snapshot();
        if let Some(why) = self.layer_blocks_strokes() {
            self.sculpt.status = Some(why);
            return false;
        }
        let Some(doc) = &mut self.doc else {
            return false;
        };
        let Some(cache) = sculpt_of(&mut self.sculpt.cache, doc) else {
            return false;
        };
        if !cache.sculpt.filter(filter, amount) {
            self.sculpt.status = Some(tr_args(
                "{filter}: nothing moved",
                &[("filter", &filter.label())],
            ));
            return false;
        }
        let Some(object) = doc.model.objects.get_mut(cache.object) else {
            return false;
        };
        let Some(mesh) = object.mesh.as_mut() else {
            return false;
        };
        if !cache.sculpt.write_back(mesh) {
            return false;
        }
        take_into_layers(object);
        doc.record(
            &tr_args("Mesh Filter: {filter}", &[("filter", &filter.label())]),
            before,
        );
        // The sculpt is the mesh as it is now.
        cache.revision = doc.revision;
        self.sculpt.status = None;
        true
    }

    /// A mask action (not an undo step): `change` on the sculpt.
    pub fn change_mask(&mut self, change: impl FnOnce(&mut Sculpt)) {
        let Some(doc) = &mut self.doc else {
            return;
        };
        if let Some(cache) = sculpt_of(&mut self.sculpt.cache, doc) {
            change(&mut cache.sculpt);
            doc.set_mask(cache.object, cache.sculpt.mask());
        }
    }

    /// The Sculpt panel: the brush, the mask and the detail.
    pub(super) fn sculpt_panel(
        &mut self,
        ui: &mut egui::Ui,
        editable: bool,
        actions: &mut Vec<StudioAction>,
    ) {
        widgets::section_label(ui, tr("Sculpt"));
        let Some(doc) = &self.doc else {
            return;
        };
        let Some(mesh) = doc.mesh() else {
            ui.weak(tr("Pick an object with a mesh to sculpt."));
            return;
        };
        let (vertices, faces) = (mesh.vertex_count(), mesh.face_count());
        let hidden = self
            .sculpt
            .cache
            .as_ref()
            .map_or(0, |cache| cache.sculpt.hidden_count());
        ui.weak(tr_args(
            "{vertices} vertices, {faces} faces",
            &[("vertices", &vertices), ("faces", &faces)],
        ));
        ui.add_enabled_ui(editable, |ui| {
            brush_ui(ui, &mut self.sculpt.brush);
            ui.add_space(8.0);
            let takes_stamp = self.sculpt.brush.tool.takes_stamp();
            stroke_ui(
                ui,
                "studio sculpt",
                &mut self.sculpt.brush.stamp,
                &mut self.sculpt.stroke_style,
                &mut self.sculpt.thumbs,
                true,
                takes_stamp,
                &self.images,
                actions,
            );
            ui.add_space(8.0);
            self.projector_ui(ui, actions);
            ui.add_space(8.0);
            self.vertex_paint_ui(ui);
            ui.add_space(8.0);
            self.sculpt_layers_ui(ui);
            ui.add_space(8.0);
            widgets::section_label(ui, tr("Mask"));
            let mut mask_action: Option<fn(&mut Sculpt)> = None;
            responsive::toolbar(ui, |ui| {
                if ui
                    .button(theme::with_icon(icons::SWAP, tr("Invert")))
                    .on_hover_text(tr("Masked parts are free, and free parts masked"))
                    .clicked()
                {
                    mask_action = Some(Sculpt::invert_mask);
                }
                if ui
                    .button(theme::with_icon(icons::ERASER, tr("Clear")))
                    .on_hover_text(tr("Nothing is masked"))
                    .clicked()
                {
                    mask_action = Some(Sculpt::clear_mask);
                }
                if ui
                    .button(theme::with_icon(icons::EYE_SLASH, tr("Hide Masked")))
                    .on_hover_text(tr(
                        "Hide the masked parts: brushes and the view pass them over",
                    ))
                    .clicked()
                {
                    mask_action = Some(|sculpt| {
                        sculpt.hide_masked();
                    });
                }
                if ui
                    .add_enabled(
                        hidden > 0,
                        egui::Button::new(theme::with_icon(icons::EYE, tr("Show All"))),
                    )
                    .clicked()
                {
                    mask_action = Some(Sculpt::reveal);
                }
            });
            if let Some(action) = mask_action {
                self.change_mask(action);
            }
            self.mask_more_ui(ui);
            ui.add_space(8.0);
            self.regions_ui(ui);
            ui.add_space(8.0);
            self.cut_lines_ui(ui);
            ui.add_space(8.0);
            self.curves_ui(ui);
            ui.add_space(8.0);
            widgets::section_label(ui, tr("Mesh Filter"));
            responsive::form(ui, "studio sculpt filter", |ui| {
                ui.label(tr("Filter"));
                egui::ComboBox::from_id_salt("studio sculpt filter kind")
                    .selected_text(self.sculpt.filter.label())
                    .show_ui(ui, |ui| {
                        for filter in MeshFilter::ALL {
                            ui.selectable_value(&mut self.sculpt.filter, filter, filter.label())
                                .on_hover_text(filter.tip());
                        }
                    });
                ui.end_row();
                ui.label(tr("Amount"));
                ui.add(egui::Slider::new(
                    &mut self.sculpt.filter_amount,
                    -1.0..=1.0,
                ));
                ui.end_row();
            });
            if ui
                .button(theme::with_icon(icons::SPARKLE, tr("Apply Filter")))
                .on_hover_text(tr_args(
                    "{filter} over the whole object; the mask holds it back",
                    &[("filter", &self.sculpt.filter.tip())],
                ))
                .clicked()
            {
                let (filter, amount) = (self.sculpt.filter, self.sculpt.filter_amount);
                self.mesh_filter(filter, amount);
            }
            ui.add_space(8.0);
            widgets::section_label(ui, tr("Detail"));
            responsive::form(ui, "studio sculpt detail", |ui| {
                ui.label(tr("Voxel size"));
                ui.add(
                    egui::DragValue::new(&mut self.sculpt.voxel_size)
                        .speed(0.002)
                        .range(0.001..=100.0)
                        .suffix(tr(" units")),
                );
                ui.end_row();
            });
            let mut detail = None;
            responsive::toolbar(ui, |ui| {
                if ui
                    .button(theme::with_icon(icons::GRID_NINE, tr("Voxel Remesh")))
                    .on_hover_text(tr(
                        "Rebuild the surface as even quads a voxel apart (closed; uvs go)",
                    ))
                    .clicked()
                {
                    detail = Some(true);
                }
                if ui
                    .button(theme::with_icon(icons::SQUARES_FOUR, tr("Subdivide")))
                    .on_hover_text(tr(
                        "Split every face into four, smoothing the surface (for good: Add Level \
                         keeps the level below to step back to)",
                    ))
                    .clicked()
                {
                    detail = Some(false);
                }
            });
            if let Some(remesh) = detail {
                self.sculpt_detail(remesh);
            }
            self.quad_remesh_ui(ui);
            self.detail_levels_ui(ui);
            self.live_detail_ui(ui);
        });
        if let Some(status) = &self.sculpt.status {
            ui.weak(status);
        }
    }
}

/// The brush, its settings and its keys.
fn brush_ui(ui: &mut egui::Ui, brush: &mut SculptBrush) {
    widgets::section_label(ui, tr("Brush"));
    ui.horizontal_wrapped(|ui| {
        for tool in SculptTool::ALL {
            if ui
                .selectable_label(brush.tool == tool, tool.label())
                .on_hover_text(tool.tip())
                .clicked()
            {
                brush.tool = tool;
            }
        }
    });
    responsive::form(ui, "studio sculpt brush", |ui| {
        ui.label(tr("Radius"));
        ui.add(
            egui::Slider::new(&mut brush.radius, 1.0..=400.0)
                .logarithmic(true)
                .suffix(" pt"),
        );
        ui.end_row();
        ui.label(tr("Strength"));
        ui.add(egui::Slider::new(&mut brush.strength, 0.0..=1.0));
        ui.end_row();
        ui.label(tr("Falloff"));
        egui::ComboBox::from_id_salt("studio sculpt falloff")
            .selected_text(brush.falloff.label())
            .show_ui(ui, |ui| {
                for falloff in BrushFalloff::ALL {
                    ui.selectable_value(&mut brush.falloff, falloff, falloff.label());
                }
            });
        ui.end_row();
        ui.label(tr("Spacing"));
        ui.add(egui::Slider::new(&mut brush.spacing, 0.02..=2.0).logarithmic(true));
        ui.end_row();
        ui.label(tr("Symmetry"));
        ui.horizontal(|ui| {
            for (axis, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                ui.toggle_value(&mut brush.symmetry[axis], name);
            }
        });
        ui.end_row();
        ui.label(tr("Pressure"));
        ui.horizontal(|ui| {
            ui.toggle_value(&mut brush.pressure_radius, tr("Radius"))
                .on_hover_text(tr(
                    "A pen's pressure changes the radius (where the platform reports it)",
                ));
            ui.toggle_value(&mut brush.pressure_strength, tr("Strength"))
                .on_hover_text(tr("A pen's pressure changes the strength"));
        });
        ui.end_row();
    });
    if brush.tool.drags() {
        ui.weak(tr(
            "Drags what's under the brush with the mouse; strength doesn't change it.",
        ));
    }
    ui.weak(tr("Ctrl: the other way · Shift: Smooth · [ ]: radius"));
}

/// A dab of the brush's own size and strength at `at`.
fn plain_dab(at: egui::Pos2) -> StrokeDab {
    StrokeDab {
        at,
        heading: 0.0,
        spin: 0.0,
        size: 1.0,
        strength: 1.0,
    }
}

/// The way a dab's stamp points along the surface at `center` (facing
/// `normal`): its top turned `turn` radians anticlockwise on the view,
/// found where the view's way up from `at` (a radius off) meets the
/// surface's plane. Zero if the plane is side-on.
pub(super) fn stamp_up(
    screen: &Screen,
    at: egui::Pos2,
    radius: f32,
    turn: f32,
    center: Vec3,
    normal: Vec3,
) -> Vec3 {
    let (sin, cos) = turn.sin_cos();
    let probe = at + egui::vec2(-sin, -cos) * radius.max(1.0);
    let ray = screen.ray(probe);
    let across = ray.direction.dot(normal);
    if across.abs() < 1e-6 {
        return Vec3::ZERO;
    }
    let t = (center - ray.origin).dot(normal) / across;
    let hit = ray.origin + ray.direction * t;
    (hit - center).try_normalize().unwrap_or(Vec3::ZERO)
}

/// The brush's circle at `at`, and the stroke's guide (Steady's string,
/// a Line's line, a dragged stamp's circle and its way up).
pub(super) fn draw_brush(
    ui: &egui::Ui,
    rect: egui::Rect,
    at: egui::Pos2,
    radius: f32,
    guide: StrokeGuide,
) {
    let accent = theme::palette(ui.ctx()).accent;
    let painter = ui.painter_at(rect);
    let ring = |center: egui::Pos2, radius: f32| {
        painter.circle_stroke(
            center,
            radius,
            egui::Stroke::new(1.5_f32, egui::Color32::WHITE),
        );
        painter.circle_stroke(center, radius, egui::Stroke::new(1.0_f32, accent));
    };
    let line = |from: egui::Pos2, to: egui::Pos2| {
        painter.line_segment([from, to], egui::Stroke::new(2.0_f32, egui::Color32::WHITE));
        painter.line_segment([from, to], egui::Stroke::new(1.0_f32, accent));
    };
    match guide {
        StrokeGuide::None => ring(at, radius),
        StrokeGuide::String { brush, mouse } => {
            line(brush, mouse);
            ring(brush, radius);
            painter.circle_filled(mouse, 3.0, accent);
        }
        StrokeGuide::Line { from, to } => {
            line(from, to);
            ring(from, radius);
            ring(to, radius);
        }
        StrokeGuide::Stamp {
            center,
            radius,
            heading,
        } => {
            ring(center, radius);
            let tip = center + egui::Vec2::angled(-heading) * radius;
            line(center, tip);
        }
    }
}
