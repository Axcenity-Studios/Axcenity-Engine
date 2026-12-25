//! The material picker: picture tiles of every material a project can use
//! (the built-in ones, the wall finishes and roof coverings, the project's
//! own material files and Kenney's prototype grids), with a search box,
//! Favorites and Recent, and Add your own. The Material tool's dropper
//! (`material_dropper.rs`) loads its brush from it, and the Floor Plan
//! panel picks floors, ceilings and trims with it.
//!
//! A tile that's built in but has no material file yet (a wall finish, a
//! roof covering, a prototype grid) is written into the project when it's
//! picked, so a pick is always a built-in [`Material`] or a material file
//! the project has.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use axcenity_core::Material;
use axcenity_locale::{tr, tr_args};

use super::architectural_materials::{self, Shelf};
use axcenity_procedural::floor_plan::{RoofCovering, WallFinish};
use eframe::egui;

use super::EditorApp;
use crate::asset_browser::{AssetPayload, display_name};
use crate::prototype;
use crate::theme::{self, icons};

/// A tile's narrowest width, in points: as many tiles as fit side by side
/// share a row's width evenly.
pub(crate) const TILE: f32 = 52.0;
/// The space between tiles, in points. A long name may reach a quarter of
/// it on each side, so two names still keep half of it between them.
const GAP: f32 = 8.0;
/// The height kept under every picture for its name: two lines, so every
/// row lines up whether a name takes one line or two.
const LABEL_HEIGHT: f32 = 28.0;
/// How many picks Recent keeps.
const RECENT: usize = 10;
/// Picture files a material can be made from (Add your own).
pub(crate) const PICTURE_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "tga", "bmp", "exr", "hdr"];

/// A material picked: a built-in one, or a material file in the project.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PickedMaterial {
    BuiltIn(Material),
    /// The project path of a material file (`assets/materials/…`).
    File(String),
}

impl PickedMaterial {
    /// What tiles and undo steps call it.
    pub(crate) fn name(&self) -> String {
        match self {
            PickedMaterial::BuiltIn(material) => spaced(material.as_str()),
            PickedMaterial::File(path) => RoofCovering::ALL
                .into_iter()
                .find(|covering| covering.material_file().as_ref() == Some(path))
                .map(|covering| sentence_case(super::roof_coverings::words(covering).0))
                .unwrap_or_else(|| display_name(path)),
        }
    }
}

/// `Name` in sentence case, a space before each capital after the first
/// (`SmoothPlastic` → `Smooth plastic`), as the wall finishes are named.
fn spaced(name: &str) -> String {
    let mut label = String::new();
    for (i, letter) in name.char_indices() {
        if i > 0 && letter.is_uppercase() {
            label.push(' ');
            label.extend(letter.to_lowercase());
        } else {
            label.push(letter);
        }
    }
    label
}

/// A roof covering's name in sentence case (`Asphalt Shingles` →
/// `Asphalt shingles`), as the wall finishes are named.
pub(crate) fn sentence_case(name: &str) -> String {
    let mut words = name.split(' ');
    let first = words.next().unwrap_or_default().to_owned();
    words.fold(first, |mut label, word| {
        label.push(' ');
        label.push_str(&word.to_lowercase());
        label
    })
}

/// What the picker keeps while the editor runs: each picker's search,
/// and the Favorites and Recent every picker shares.
#[derive(Default)]
pub(crate) struct MaterialShelf {
    pub favorites: Vec<PickedMaterial>,
    /// Newest first.
    pub recent: Vec<PickedMaterial>,
    searches: HashMap<String, String>,
    /// The prototype grids' colour family shown.
    prototype_palette: usize,
    /// What the world it was read from (by its versions) is drawn in, most
    /// used first.
    in_world: Option<((u64, u64), Vec<PickedMaterial>)>,
}

impl MaterialShelf {
    /// Puts `pick` first in Recent.
    pub(crate) fn used(&mut self, pick: &PickedMaterial) {
        self.recent.retain(|old| old != pick);
        self.recent.insert(0, pick.clone());
        self.recent.truncate(RECENT);
    }

    /// What `world` is drawn in, most used first (then by name): parts,
    /// floor plan items and paint layers with a material of their own.
    pub(crate) fn in_world(&mut self, world: &axcenity_core::World) -> &[PickedMaterial] {
        let versions = (world.structure_version(), world.revision_version());
        if self.in_world.as_ref().is_none_or(|(at, _)| *at != versions) {
            let mut counts: HashMap<PickedMaterial, usize> = HashMap::new();
            for (_, pick) in super::material_reach::materials_kept(world) {
                *counts.entry(pick).or_default() += 1;
            }
            let mut used: Vec<(PickedMaterial, usize)> = counts.into_iter().collect();
            used.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.name().cmp(&b.0.name())));
            self.in_world = Some((versions, used.into_iter().map(|(pick, _)| pick).collect()));
        }
        self.in_world
            .as_ref()
            .map_or(&[], |(_, used)| used.as_slice())
    }

    /// Adds `pick` to Favorites, or takes it out.
    pub(crate) fn toggle_favorite(&mut self, pick: &PickedMaterial) {
        if let Some(at) = self.favorites.iter().position(|old| old == pick) {
            self.favorites.remove(at);
        } else {
            self.favorites.push(pick.clone());
        }
    }
}

/// What a tile gives once it's picked.
#[derive(Clone, Debug, PartialEq)]
enum TileKind {
    Ready(PickedMaterial),
    /// Written into the project first.
    Finish(WallFinish),
    Covering(RoofCovering),
    /// An architectural material (`architectural_materials.rs`), by stem.
    Library(&'static str),
    Prototype {
        palette: usize,
        number: usize,
    },
}

/// One tile: what it picks, its name and picture.
#[derive(Clone)]
struct Tile {
    kind: TileKind,
    name: String,
    hover: String,
    picture: Option<egui::TextureId>,
    /// The project's material file, which can be dragged onto a part.
    entry: Option<crate::asset_browser::AssetEntry>,
}

/// The picker's groups of tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    /// What the world already uses (SketchUp's In Model), first.
    InWorld,
    BuiltIn,
    Library(Shelf),
    WallFinishes,
    RoofCoverings,
    Project,
    Prototype,
}

impl Group {
    const ALL: [Group; 9] = [
        Group::Project,
        Group::BuiltIn,
        Group::Library(Shelf::Floors),
        Group::Library(Shelf::Trim),
        Group::Library(Shelf::Counters),
        Group::Library(Shelf::Site),
        Group::WallFinishes,
        Group::RoofCoverings,
        Group::Prototype,
    ];

    fn title(self) -> &'static str {
        match self {
            Group::InWorld => tr("In this world"),
            Group::BuiltIn => tr("Built-in"),
            Group::Library(shelf) => shelf.title(),
            Group::WallFinishes => tr("Wall finishes"),
            Group::RoofCoverings => tr("Roof coverings"),
            Group::Project => tr("This project"),
            Group::Prototype => tr("Prototype grids"),
        }
    }

    /// Prototype grids are many and plain, so they start folded.
    fn open_at_first(self) -> bool {
        self != Group::Prototype
    }
}

/// A grey swatch for a built-in material drawn flat (Plastic, Glass, …):
/// a soft top light, as a sample card would look.
fn flat_swatch(material: Material) -> egui::ColorImage {
    let (base, shine): ([f32; 3], f32) = match material {
        Material::Glass => ([0.70, 0.82, 0.88], 0.45),
        Material::Neon => ([0.95, 0.95, 0.80], 0.0),
        Material::SmoothPlastic => ([0.62, 0.62, 0.62], 0.35),
        _ => ([0.62, 0.62, 0.62], 0.15),
    };
    let size = 48;
    let mut pixels = Vec::with_capacity(size * size);
    for y in 0..size {
        for x in 0..size {
            let (u, v) = (x as f32 / size as f32, y as f32 / size as f32);
            let light = 1.0 - 0.25 * v
                + shine * (1.0 - ((u - 0.3).powi(2) + (v - 0.25).powi(2)) * 8.0).max(0.0);
            let [r, g, b] = base.map(|channel| ((channel * light).clamp(0.0, 1.0) * 255.0) as u8);
            pixels.push(egui::Color32::from_rgb(r, g, b));
        }
    }
    egui::ColorImage {
        size: [size, size],
        pixels,
        source_size: egui::vec2(size as f32, size as f32),
    }
}

/// The built-in materials' pictures, kept in the egui context they were
/// made for.
#[derive(Clone, Default)]
struct BuiltInPictures(HashMap<Material, egui::TextureHandle>);

/// A picture of the built-in `material`: a corner of its pattern in the
/// material's usual color (a part's Color tints it), or a swatch for a
/// flat one. Made once.
fn built_in_picture(ctx: &egui::Context, material: Material) -> Option<egui::TextureId> {
    let memory = egui::Id::new("built-in material pictures");
    if let Some(id) = ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<BuiltInPictures>(memory)
            .0
            .get(&material)
            .map(egui::TextureHandle::id)
    }) {
        return Some(id);
    }
    let picture = axcenity_scene::built_in_maps(material)
        .and_then(|maps| {
            let image = image::RgbaImage::from_raw(maps.width, maps.height, maps.color)?;
            // A quarter of a copy: two units of the pattern.
            let (width, height) = (image.width() / 4, image.height() / 4);
            let crop = image::imageops::crop_imm(&image, 0, 0, width, height).to_image();
            let small =
                image::imageops::resize(&crop, 48, 48, image::imageops::FilterType::Triangle);
            Some(egui::ColorImage::from_rgba_unmultiplied(
                [48, 48],
                small.as_raw(),
            ))
        })
        .unwrap_or_else(|| flat_swatch(material));
    let handle = ctx.load_texture(
        format!("built-in material {}", material.as_str()),
        picture,
        egui::TextureOptions::LINEAR,
    );
    let id = handle.id();
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<BuiltInPictures>(memory)
            .0
            .insert(material, handle);
    });
    Some(id)
}

/// The built-in `material`'s picture, for a tile.
pub(crate) fn built_in_tile_picture(ctx: &egui::Context, material: Material) -> TilePicture {
    built_in_picture(ctx, material).map_or(TilePicture::Blank, TilePicture::Texture)
}

/// Whether `tile` matches what's typed in the search box.
fn matches(tile: &Tile, search: &str) -> bool {
    let search = search.trim().to_lowercase();
    search.is_empty() || tile.name.to_lowercase().contains(&search)
}

/// How wide each tile is in a row `width` points wide: as many as fit at
/// [`TILE`] or wider, sharing the row evenly.
pub(crate) fn tile_width(width: f32) -> f32 {
    let columns = columns(width) as f32;
    ((width - GAP * (columns - 1.0)) / columns)
        .floor()
        .max(TILE)
}

/// How many tiles fit side by side in `width` points (one at least).
fn columns(width: f32) -> usize {
    ((width + GAP) / (TILE + GAP)).floor().max(1.0) as usize
}

/// Draws one tile `width` points wide (its picture square, a little
/// narrower), `chosen` outlined; returns its response.
fn tile_button(
    ui: &mut egui::Ui,
    tile: &Tile,
    width: f32,
    chosen: bool,
    favorite: bool,
) -> egui::Response {
    let picture = match tile.picture {
        Some(id) => TilePicture::Texture(id),
        None => TilePicture::Blank,
    };
    picture_tile(ui, &tile.name, picture, width, chosen, favorite)
}

/// What fills a tile's square.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TilePicture {
    /// A material's picture.
    Texture(egui::TextureId),
    /// A paint colour: what painted pieces are drawn in.
    Swatch(egui::Color32),
    /// An icon on the panel's own colour, for a tile that isn't a material
    /// (Match house, More).
    Icon(&'static str),
    Blank,
}

/// Draws a tile `width` points wide: `fill` in a square a little
/// narrower, `name` under it on two lines at most, `chosen` outlined in
/// the accent colour (and a star in its corner when it's a `favorite`).
/// The material picker's tiles and the panel rows' tiles
/// (`quick_tiles.rs`) are all drawn by it, so they look alike.
pub(crate) fn picture_tile(
    ui: &mut egui::Ui,
    name: &str,
    fill: TilePicture,
    width: f32,
    chosen: bool,
    favorite: bool,
) -> egui::Response {
    let side = width - 6.0;
    let size = egui::vec2(width, side + LABEL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let palette = theme::palette(ui.ctx());
    let picture = egui::Rect::from_min_size(
        egui::pos2(rect.center().x - side / 2.0, rect.min.y),
        egui::vec2(side, side),
    );
    let painter = ui.painter_at(rect.expand2(egui::vec2(GAP / 4.0, 0.0)));
    match fill {
        TilePicture::Texture(id) => {
            painter.image(
                id,
                picture,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
        }
        TilePicture::Swatch(color) => {
            painter.rect_filled(picture, 0.0, color);
        }
        TilePicture::Icon(icon) => {
            painter.rect_filled(picture, 0.0, ui.visuals().faint_bg_color);
            painter.text(
                picture.center(),
                egui::Align2::CENTER_CENTER,
                icon,
                egui::FontId::proportional(side * 0.45),
                ui.visuals().text_color(),
            );
        }
        TilePicture::Blank => {
            painter.rect_filled(picture, 0.0, ui.visuals().faint_bg_color);
        }
    }
    let outline = if chosen {
        egui::Stroke::new(2.0, palette.accent)
    } else if response.hovered() {
        egui::Stroke::new(1.0, ui.visuals().strong_text_color())
    } else {
        // Light enough that a dark material (black metal, slate) still
        // stands apart from a dark panel.
        egui::Stroke::new(1.0, ui.visuals().weak_text_color())
    };
    painter.rect_stroke(picture, 0.0, outline, egui::StrokeKind::Inside);
    if favorite {
        painter.text(
            picture.right_top() + egui::vec2(-3.0, 2.0),
            egui::Align2::RIGHT_TOP,
            icons::STAR,
            egui::FontId::proportional(theme::type_scale::SMALL),
            palette.accent,
        );
    }
    // The name under the picture, on two lines at most (the hover has it
    // whole), a little smaller where one word wouldn't fit the width, so
    // no word is broken in two.
    let galley = name_galley(ui, name, width + GAP / 2.0, ui.visuals().text_color());
    painter.galley(
        egui::pos2(rect.center().x, picture.bottom() + 1.0),
        galley,
        ui.visuals().text_color(),
    );
    response
}

/// `name` laid out centered in two lines `width` points wide, in the small
/// type size, or smaller (down to [`SMALLEST_NAME`]) until it fits in two
/// lines with no word broken.
fn name_galley(
    ui: &egui::Ui,
    name: &str,
    width: f32,
    color: egui::Color32,
) -> std::sync::Arc<egui::Galley> {
    let layout = |size: f32, max_rows: usize| {
        let font = egui::FontId::proportional(size);
        let mut job = egui::text::LayoutJob::simple(name.to_owned(), font, color, width);
        job.wrap = egui::text::TextWrapping {
            max_width: width,
            max_rows,
            break_anywhere: false,
            overflow_character: Some('…'),
        };
        job.halign = egui::Align::Center;
        ui.painter().layout_job(job)
    };
    let fits = |size: f32| {
        let widest = name
            .split_whitespace()
            .map(|word| {
                let font = egui::FontId::proportional(size);
                ui.painter()
                    .layout_no_wrap(word.to_owned(), font, color)
                    .size()
                    .x
            })
            .fold(0.0, f32::max);
        widest <= width && layout(size, usize::MAX).rows.len() <= 2
    };
    let mut size = theme::type_scale::SMALL;
    while size > SMALLEST_NAME && !fits(size) {
        size -= 0.5;
    }
    layout(size, 2)
}

/// Fades the bottom of `view` into `color`, to show it scrolls on.
fn fade_bottom(ui: &egui::Ui, view: egui::Rect, color: egui::Color32) {
    let fade = egui::Rect::from_min_max(egui::pos2(view.left(), view.bottom() - 18.0), view.max);
    let mut mesh = egui::Mesh::default();
    let clear = egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0);
    for (corner, tint) in [
        (fade.left_top(), clear),
        (fade.right_top(), clear),
        (fade.right_bottom(), color),
        (fade.left_bottom(), color),
    ] {
        mesh.colored_vertex(corner, tint);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// The smallest type a tile's name shrinks to, in points.
const SMALLEST_NAME: f32 = 9.0;

/// Reads the pictures of `files` (the project's material files) from the
/// Assets panel, keyed by path.
fn file_tiles(app: &mut EditorApp, ctx: &egui::Context) -> Vec<Tile> {
    let built: Vec<String> = WallFinish::looks()
        .filter_map(WallFinish::material_file)
        .chain(
            RoofCovering::ALL
                .into_iter()
                .filter_map(RoofCovering::material_file),
        )
        .collect();
    app.asset_browser
        .materials(ctx)
        .into_iter()
        // Finishes, coverings and grids are in their own groups.
        .filter(|pick| {
            !built.contains(&pick.entry.path)
                && !pick.entry.path.contains("/prototype/")
                && !architectural_materials::is_library_file(&pick.entry.path)
        })
        .map(|pick| Tile {
            kind: TileKind::Ready(PickedMaterial::File(pick.entry.path.clone())),
            name: pick.entry.name.clone(),
            hover: pick.entry.path.clone(),
            picture: pick.thumbnail.as_ref().map(egui::TextureHandle::id),
            entry: Some(pick.entry),
        })
        .collect()
}

/// Every tile of `group`.
fn tiles(app: &mut EditorApp, ctx: &egui::Context, group: Group, budget: &mut u32) -> Vec<Tile> {
    match group {
        Group::BuiltIn => Material::ALL
            .into_iter()
            .map(|material| Tile {
                kind: TileKind::Ready(PickedMaterial::BuiltIn(material)),
                name: spaced(material.as_str()),
                hover: tr("Built in: the part's Color tints it.").to_owned(),
                picture: built_in_picture(ctx, material),
                entry: None,
            })
            .collect(),
        Group::WallFinishes => WallFinish::looks()
            .map(|finish| Tile {
                kind: TileKind::Finish(finish),
                name: finish.label().to_owned(),
                hover: finish.tip().to_owned(),
                picture: super::wall_finishes::thumbnail(ctx, finish).map(|t| t.id()),
                entry: None,
            })
            .collect(),
        Group::RoofCoverings => RoofCovering::ALL
            .into_iter()
            .filter(|&covering| covering != RoofCovering::Plain)
            .map(|covering| {
                let (name, hover) = super::roof_coverings::words(covering);
                Tile {
                    kind: TileKind::Covering(covering),
                    name: sentence_case(name),
                    hover: hover.to_owned(),
                    picture: super::roof_coverings::thumbnail(ctx, covering).map(|t| t.id()),
                    entry: None,
                }
            })
            .collect(),
        Group::Library(shelf) => architectural_materials::on(shelf)
            .map(|entry| Tile {
                kind: TileKind::Library(entry.stem),
                name: entry.name.to_owned(),
                hover: entry.tip.to_owned(),
                picture: architectural_materials::thumbnail(ctx, entry).map(|t| t.id()),
                entry: None,
            })
            .collect(),
        Group::Project => file_tiles(app, ctx),
        // Made from the other groups' tiles (`in_world_tiles`).
        Group::InWorld => Vec::new(),
        Group::Prototype => {
            let palette = app.material_shelf.prototype_palette;
            (1..=prototype::COUNT)
                .map(|number| Tile {
                    kind: TileKind::Prototype { palette, number },
                    name: prototype::name(palette, number),
                    hover: tr("Kenney's prototype textures (CC0).").to_owned(),
                    picture: prototype::thumbnail(ctx, palette, number, budget),
                    entry: None,
                })
                .collect()
        }
    }
}

/// The tile for an earlier pick (Favorites, Recent), if it's still there.
fn tile_of(ctx: &egui::Context, pick: &PickedMaterial, files: &[Tile]) -> Option<Tile> {
    match pick {
        PickedMaterial::BuiltIn(material) => Some(Tile {
            kind: TileKind::Ready(pick.clone()),
            name: pick.name(),
            hover: tr("Built in: the part's Color tints it.").to_owned(),
            picture: built_in_picture(ctx, *material),
            entry: None,
        }),
        PickedMaterial::File(path) => {
            if let Some(entry) = architectural_materials::LIBRARY
                .iter()
                .find(|entry| entry.material_file() == *path)
            {
                return Some(Tile {
                    kind: TileKind::Library(entry.stem),
                    name: entry.name.to_owned(),
                    hover: entry.tip.to_owned(),
                    picture: architectural_materials::thumbnail(ctx, entry).map(|t| t.id()),
                    entry: None,
                });
            }
            let file = files
                .iter()
                .find(|tile| tile.kind == TileKind::Ready(pick.clone()));
            Some(Tile {
                kind: TileKind::Ready(pick.clone()),
                name: pick.name(),
                hover: path.clone(),
                picture: file.and_then(|tile| tile.picture),
                entry: file.and_then(|tile| tile.entry.clone()),
            })
        }
    }
}

/// The material file a finish, covering or grid tile writes.
fn file_of(kind: &TileKind) -> Option<String> {
    match kind {
        TileKind::Ready(PickedMaterial::File(path)) => Some(path.clone()),
        TileKind::Ready(PickedMaterial::BuiltIn(_)) => None,
        TileKind::Finish(finish) => finish.material_file(),
        TileKind::Covering(covering) => covering.material_file(),
        TileKind::Library(stem) => architectural_materials::entry(stem).map(|e| e.material_file()),
        TileKind::Prototype { palette, number } => {
            Some(prototype::material_path(*palette, *number))
        }
    }
}

/// The tiles of what the world uses (`used`), each as its tile in
/// `groups` shows it (its picture and name), picking it as it is.
fn in_world_tiles(
    ctx: &egui::Context,
    used: &[PickedMaterial],
    groups: &[(Group, Vec<Tile>)],
) -> Vec<Tile> {
    let files: &[Tile] = groups
        .iter()
        .find(|(group, _)| *group == Group::Project)
        .map_or(&[], |(_, tiles)| tiles.as_slice());
    used.iter()
        .filter_map(|pick| {
            let path = match pick {
                PickedMaterial::File(path) => Some(path),
                PickedMaterial::BuiltIn(_) => None,
            };
            let shown = groups.iter().flat_map(|(_, tiles)| tiles).find(|tile| {
                tile.kind == TileKind::Ready(pick.clone())
                    || path.is_some_and(|path| file_of(&tile.kind).as_ref() == Some(path))
            });
            match shown {
                Some(tile) => Some(Tile {
                    kind: TileKind::Ready(pick.clone()),
                    ..tile.clone()
                }),
                None => tile_of(ctx, pick, files),
            }
        })
        .collect()
}

/// What a click in the picker asked for.
enum Clicked {
    Tile(TileKind),
    Favorite(PickedMaterial),
    AddOwn,
    FromMaps,
}

impl EditorApp {
    /// The material picker, `max_height` points tall at most (it scrolls
    /// inside), as wide as `ui` has room for. `id_salt` keeps this picker's
    /// search apart from other pickers'; `current` is outlined. Gives the
    /// pick on the frame a tile is clicked (Add your own gives the material
    /// it made), and puts it first in Recent.
    pub(in crate::app) fn material_picker(
        &mut self,
        ui: &mut egui::Ui,
        id_salt: &str,
        current: Option<&PickedMaterial>,
        max_height: f32,
    ) -> Option<PickedMaterial> {
        let ctx = ui.ctx().clone();
        let mut search = self
            .material_shelf
            .searches
            .get(id_salt)
            .cloned()
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut search)
                    .id_salt(("material picker search", id_salt))
                    .hint_text(tr("Search materials"))
                    .desired_width(ui.available_width() - 28.0),
            );
            if !search.is_empty()
                && ui
                    .small_button(icons::X)
                    .on_hover_text(tr("Clear the search"))
                    .clicked()
            {
                search.clear();
            }
        });
        self.material_shelf
            .searches
            .insert(id_salt.to_owned(), search.clone());
        let mut budget = 2;
        let mut groups: Vec<(Group, Vec<Tile>)> = Group::ALL
            .into_iter()
            .map(|group| (group, tiles(self, &ctx, group, &mut budget)))
            .collect();
        let used = self.material_shelf.in_world(&self.world).to_vec();
        let in_world = in_world_tiles(&ctx, &used, &groups);
        groups.insert(0, (Group::InWorld, in_world));
        let files: &[Tile] = groups
            .iter()
            .find(|(group, _)| *group == Group::Project)
            .map_or(&[], |(_, tiles)| tiles.as_slice());
        let shelf = |picks: &[PickedMaterial]| -> Vec<Tile> {
            picks
                .iter()
                .filter_map(|pick| tile_of(&ctx, pick, files))
                .collect()
        };
        let favorites = shelf(&self.material_shelf.favorites);
        let recent = shelf(&self.material_shelf.recent);
        let mut clicked = None;
        let favorite_picks = self.material_shelf.favorites.clone();
        let mut palette = self.material_shelf.prototype_palette;
        let current_kind = current.cloned().map(TileKind::Ready);
        let row = |ui: &mut egui::Ui, tiles: &[Tile], clicked: &mut Option<Clicked>| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(GAP, GAP);
                let width = tile_width(ui.available_width());
                for tile in tiles.iter().filter(|tile| matches(tile, &search)) {
                    let ready = match &tile.kind {
                        TileKind::Ready(pick) => Some(pick.clone()),
                        _ => None,
                    };
                    let chosen = current_kind.as_ref() == Some(&tile.kind)
                        || current.is_some_and(|current| {
                            file_of(&tile.kind)
                                .is_some_and(|file| *current == PickedMaterial::File(file))
                        });
                    let favorite = ready
                        .as_ref()
                        .or(current.filter(|_| chosen))
                        .is_some_and(|pick| favorite_picks.contains(pick));
                    let mut response = tile_button(ui, tile, width, chosen, favorite);
                    if let Some(entry) = &tile.entry {
                        // Dragged onto a part, the Scene view draws it in it.
                        response.dnd_set_drag_payload(AssetPayload(entry.clone()));
                    }
                    response = response.on_hover_text(format!(
                        "{}\n{}\n{}",
                        tile.name,
                        tile.hover,
                        tr("Right-click to add it to Favorites.")
                    ));
                    if response.clicked() {
                        *clicked = Some(Clicked::Tile(tile.kind.clone()));
                    }
                    response.context_menu(|ui| {
                        let words = if favorite {
                            tr("Take out of Favorites")
                        } else {
                            tr("Add to Favorites")
                        };
                        if ui.button(theme::with_icon(icons::STAR, words)).clicked() {
                            match &ready {
                                Some(pick) => *clicked = Some(Clicked::Favorite(pick.clone())),
                                // A built-in tile is written in first.
                                None => *clicked = Some(Clicked::Tile(tile.kind.clone())),
                            }
                            ui.close();
                        }
                    });
                }
            });
        };
        // A box of its own with a solid scroll bar, so a row cut off at its
        // bottom reads as more to scroll to, not as clipped.
        let well = ui.visuals().extreme_bg_color;
        let frame = egui::Frame::new()
            .fill(well)
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
            .inner_margin(egui::Margin::same(4));
        frame.show(ui, |ui| {
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        let scrolled = egui::ScrollArea::vertical()
            .id_salt(("material picker", id_salt))
            .max_height(max_height - 8.0)
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                let searching = !search.trim().is_empty();
                // Recent keeps to one row, so picking a tile (which puts it
                // first there) never moves the tiles below.
                let one_row = columns(ui.available_width());
                let recent: Vec<Tile> = recent
                    .iter()
                    .filter(|tile| matches(tile, &search))
                    .take(one_row)
                    .cloned()
                    .collect();
                for (title, tiles) in [(tr("Favorites"), &favorites), (tr("Recent"), &recent)] {
                    if tiles.iter().any(|tile| matches(tile, &search)) {
                        ui.label(egui::RichText::new(title).strong());
                        row(ui, tiles, &mut clicked);
                    }
                }
                for (group, tiles) in &groups {
                    let shown = tiles.iter().filter(|tile| matches(tile, &search)).count();
                    if shown == 0 && (searching || *group != Group::Project) {
                        continue;
                    }
                    let header = egui::CollapsingHeader::new(format!("{} ({shown})", group.title()))
                        .id_salt(("material picker group", id_salt, group.title()))
                        .default_open(group.open_at_first());
                    let header = if searching { header.open(Some(true)) } else { header };
                    header.show(ui, |ui| {
                        if *group == Group::Prototype {
                            ui.horizontal_wrapped(|ui| {
                                for (i, name) in prototype::PALETTES.iter().enumerate() {
                                    if ui
                                        .selectable_label(palette == i, *name)
                                        .clicked()
                                    {
                                        palette = i;
                                    }
                                }
                            });
                        }
                        if *group == Group::Project && tiles.is_empty() {
                            ui.weak(tr(
                                "No custom project materials yet. Click Add your own to import an image.",
                            ));
                        }
                        row(ui, tiles, &mut clicked);
                    });
                }
            });
            // More below: the bottom fades out, over the tiles still to come.
            let view = scrolled.inner_rect;
            if scrolled.state.offset.y + view.height() < scrolled.content_size.y - 1.0 {
                fade_bottom(ui, view, well);
            }
        });
        self.material_shelf.prototype_palette = palette;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui
                .button(theme::with_icon(icons::PLUS, tr("Add your own…")))
                .on_hover_text(tr(
                    "Pick pictures or a material file from this computer. A picture becomes a material by itself; pictures named like Brick_Color, Brick_Normal and Brick_Roughness become one material.",
                ))
                .clicked()
            {
                clicked = Some(Clicked::AddOwn);
            }
            if ui
                .small_button(tr("From maps…"))
                .on_hover_text(tr(
                    "Make a material from albedo, normal and roughness images.",
                ))
                .clicked()
            {
                clicked = Some(Clicked::FromMaps);
            }
        });
        let pick = match clicked? {
            Clicked::Tile(kind) => self.ready_tile(kind),
            Clicked::Favorite(pick) => {
                self.material_shelf.toggle_favorite(&pick);
                None
            }
            Clicked::AddOwn => self.add_own_material_dialog(),
            Clicked::FromMaps => {
                self.custom_material = Some(Default::default());
                None
            }
        }?;
        self.material_shelf.used(&pick);
        Some(pick)
    }

    /// The pick a tile gives, writing a finish, covering or grid into the
    /// project first.
    fn ready_tile(&mut self, kind: TileKind) -> Option<PickedMaterial> {
        match kind {
            TileKind::Ready(pick) => Some(pick),
            TileKind::Finish(finish) => {
                self.install_wall_finish(finish);
                Some(PickedMaterial::File(finish.material_file()?))
            }
            TileKind::Covering(covering) => {
                self.install_roof_covering(covering);
                Some(PickedMaterial::File(covering.material_file()?))
            }
            TileKind::Library(stem) => self
                .install_architectural_material(architectural_materials::entry(stem)?)
                .map(PickedMaterial::File),
            TileKind::Prototype { palette, number } => self
                .install_prototype(palette, number)
                .map(PickedMaterial::File),
        }
    }

    /// Add your own: asks for pictures or material files and brings them
    /// in; gives the last material made.
    fn add_own_material_dialog(&mut self) -> Option<PickedMaterial> {
        let files = rfd::FileDialog::new()
            .set_title(tr("Add your own materials"))
            .add_filter(tr("Pictures and material files"), &{
                let mut all = PICTURE_EXTENSIONS.to_vec();
                all.push("json");
                all
            })
            .pick_files()?;
        let path = self.add_own_materials(&files)?;
        self.toasts.success(tr_args(
            "Added the material {name}",
            &[("name", &display_name(&path))],
        ));
        Some(PickedMaterial::File(path))
    }
}

/// Whether `path` is a picture a material can be made from.
pub(crate) fn is_picture(path: &Path) -> bool {
    path.extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .is_some_and(|extension| PICTURE_EXTENSIONS.contains(&extension.as_str()))
}

/// `files` (pictures) sorted into materials: each material's name and its
/// pictures. Pictures whose names say they're maps of one material
/// (`Brick_Color.jpg`, `Brick_Normal.jpg`) go together; any other picture
/// is a material of its own, named after the file.
pub(crate) fn picture_groups(files: &[PathBuf]) -> Vec<(String, Vec<PathBuf>)> {
    let mut groups: Vec<(String, Vec<PathBuf>)> = Vec::new();
    for file in files.iter().filter(|file| is_picture(file)) {
        let name = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let material = axcenity_assets::texture_pack_name(&name).unwrap_or_else(|| {
            file.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        match groups.iter_mut().find(|(known, _)| *known == material) {
            Some((_, pictures)) => pictures.push(file.clone()),
            None => groups.push((material, vec![file.clone()])),
        }
    }
    groups
}

#[cfg(test)]
#[path = "material_picker_tests.rs"]
mod tests;
