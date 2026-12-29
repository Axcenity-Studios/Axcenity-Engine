//! Wall finishes in the editor (Paul's "inside and outside walls"): the
//! Floor Plan panel's Walls rows of finish tiles (`quick_tiles.rs`), which
//! pick the finish on the house's outside and inside, a room's side of its
//! walls or the selected walls' own; and the finishes' maps, built in (`assets/finishes/`), written into
//! the project with a material file the first time one is used
//! (`built_in_materials.rs`). The finishes themselves are the procedural
//! crate's `floor_plan::WallFinish`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use axcenity_core::{EnumItem, Value};
use axcenity_procedural::floor_plan::{Plan, WallFinish};

use super::built_in_materials::{self, BuiltInMaterial};
use super::material_picker::TilePicture;
use super::quick_tiles::{self, Clicked, QuickTile};
use super::*;
use crate::widgets::Tip;

/// Each finish's three maps, by its stem.
macro_rules! finish_maps {
    ($($stem:literal),*) => {
        [$(
            ($stem, [
                include_bytes!(concat!("../../../../assets/finishes/", $stem, "_color.jpg")).as_slice(),
                include_bytes!(concat!("../../../../assets/finishes/", $stem, "_normal.jpg")).as_slice(),
                include_bytes!(concat!("../../../../assets/finishes/", $stem, "_rough_ao.jpg")).as_slice(),
            ]),
        )*]
    };
}

const FINISH_MAPS: [(&str, [&[u8]; 3]); 27] = finish_maps!(
    "brick",
    "lap_siding",
    "board_and_batten",
    "fieldstone",
    "stucco",
    "wood_shingles",
    "concrete",
    "metal_cladding",
    "drywall",
    "floral_wallpaper",
    "geometric_wallpaper",
    "wainscoting",
    "old_brick",
    "wood_paneling",
    "subway_tile",
    "venetian_plaster",
    "ashlar",
    "ledgestone",
    "concrete_block",
    "painted_brick",
    "limewashed_brick",
    "adobe",
    "half_timber",
    "shiplap",
    "tongue_and_groove",
    "fish_scale_shingles",
    "logs"
);

/// `finish` as a built-in material, or `None` for Default and Plain.
pub(crate) fn built_in(finish: WallFinish) -> Option<BuiltInMaterial> {
    let stem = finish.stem()?;
    let (_, [color, normal, rough_ao]) = FINISH_MAPS.iter().find(|(s, _)| *s == stem)?;
    Some(BuiltInMaterial {
        material_file: finish.material_file()?,
        color: (finish.map_file("color")?, color),
        normal: (finish.map_file("normal")?, normal),
        rough_ao_metal: (finish.map_file("rough_ao")?, rough_ao),
        // The pine boards' seams are faint in the photo.
        normal_strength: if finish == WallFinish::WoodPaneling {
            2.0
        } else {
            1.0
        },
        tint: [1.0; 3],
    })
}

/// The properties a Walls row choice sets: a finish and its tint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// The house's outside or inside (on the FloorPlan).
    House { outside: bool },
    /// The selected rooms' side of their walls.
    Rooms,
    /// The selected walls' own outside or inside.
    Walls { outside: bool },
}

impl Target {
    fn keys(self) -> (&'static str, &'static str) {
        match self {
            Target::House { outside: true } | Target::Walls { outside: true } => {
                ("OutsideFinish", "OutsideFinishColor")
            }
            Target::House { outside: false } | Target::Walls { outside: false } => {
                ("InsideFinish", "InsideFinishColor")
            }
            Target::Rooms => ("WallFinish", "WallFinishColor"),
        }
    }

    /// Outside finishes are listed first for an outside, inside ones for
    /// an inside.
    fn outside(self) -> bool {
        matches!(
            self,
            Target::House { outside: true } | Target::Walls { outside: true }
        )
    }
}

/// What the Walls row asked for.
enum Pick {
    Finish(Target, WallFinish),
    Tint(Target, Color3),
}

/// A small picture of each finish for the menus, made once.
pub(super) fn thumbnail(ctx: &egui::Context, finish: WallFinish) -> Option<egui::TextureHandle> {
    static THUMBS: OnceLock<Mutex<HashMap<WallFinish, Option<egui::TextureHandle>>>> =
        OnceLock::new();
    let thumbs = THUMBS.get_or_init(Default::default);
    let mut thumbs = thumbs.lock().unwrap_or_else(|p| p.into_inner());
    thumbs
        .entry(finish)
        .or_insert_with(|| {
            let material = built_in(finish)?;
            let image = image::load_from_memory(material.color.1).ok()?;
            // A third of a map: about a metre of the finish, from the
            // floor up (a map's bottom rows are the wall's foot).
            let (width, height) = (image.width() / 3, image.height() / 3);
            let crop = image.crop_imm(0, image.height() - height, width, height);
            let small = crop
                .resize_exact(48, 48, image::imageops::FilterType::Triangle)
                .to_rgba8();
            let picture = egui::ColorImage::from_rgba_unmultiplied([48, 48], small.as_raw());
            Some(ctx.load_texture(
                format!("wall-finish-{}", finish.name()),
                picture,
                egui::TextureOptions::LINEAR,
            ))
        })
        .clone()
}

/// The finishes a side's row shows before More: the everyday ones for an
/// outside, or for an inside.
const OUTSIDE_BASICS: [WallFinish; 5] = [
    WallFinish::Brick,
    WallFinish::LapSiding,
    WallFinish::BoardAndBatten,
    WallFinish::Stucco,
    WallFinish::Fieldstone,
];
const INSIDE_BASICS: [WallFinish; 5] = [
    WallFinish::Drywall,
    WallFinish::WoodPaneling,
    WallFinish::Wainscoting,
    WallFinish::SubwayTile,
    WallFinish::VenetianPlaster,
];

/// The tiles for `target` with `current` on it: Match house or Match room
/// (not for the house itself) and Plain wall, the everyday finishes for
/// its side, and `current` if it isn't one of them. `plain` is what a
/// plain wall is drawn in.
fn finish_tiles(
    ctx: &egui::Context,
    target: Target,
    current: Option<WallFinish>,
    plain: Color3,
) -> Vec<QuickTile<WallFinish>> {
    let mut tiles = Vec::new();
    if !matches!(target, Target::House { .. }) {
        // A wall's own inside takes its room's finish first.
        let (name, icon) = match target {
            Target::Walls { outside: false } => ("Match room", icons::ARMCHAIR),
            _ => ("Match house", icons::HOUSE),
        };
        tiles.push(QuickTile {
            key: WallFinish::Default,
            name: name.to_owned(),
            hover: WallFinish::Default.tip().to_owned(),
            picture: TilePicture::Icon(icon),
        });
    }
    tiles.push(QuickTile {
        key: WallFinish::Plain,
        name: WallFinish::Plain.label().to_owned(),
        hover: WallFinish::Plain.tip().to_owned(),
        picture: quick_tiles::swatch(plain),
    });
    let basics = if target.outside() {
        OUTSIDE_BASICS
    } else {
        INSIDE_BASICS
    };
    let mut shown = basics.to_vec();
    if let Some(current) = current
        && !matches!(current, WallFinish::Default | WallFinish::Plain)
        && !shown.contains(&current)
    {
        shown.insert(0, current);
    }
    tiles.extend(
        shown
            .into_iter()
            .map(|finish| quick_tiles::finish_tile(ctx, finish, finish)),
    );
    tiles
}

/// One side's row: its tiles and More, which opens every other finish
/// under them, the side's own sheet first. Gives the finish picked.
fn finish_row(
    ui: &mut egui::Ui,
    target: Target,
    current: Option<WallFinish>,
    plain: Color3,
) -> Option<WallFinish> {
    let ctx = ui.ctx().clone();
    let salt = format!("walls {target:?}");
    let open = quick_tiles::is_open(&ctx, &salt);
    let tiles = finish_tiles(&ctx, target, current, plain);
    let mut picked = None;
    match quick_tiles::tile_row(ui, &tiles, current.as_ref(), Some(open)) {
        Some(Clicked::Pick(finish)) => picked = Some(finish),
        Some(Clicked::More) => quick_tiles::set_open(&ctx, &salt, !open),
        None => {}
    }
    if open {
        let shown: Vec<WallFinish> = tiles.iter().map(|tile| tile.key).collect();
        let sheet = |outside: bool| -> Vec<QuickTile<WallFinish>> {
            WallFinish::looks()
                .filter(|f| f.is_outside() == outside && !shown.contains(f))
                .map(|finish| quick_tiles::finish_tile(&ctx, finish, finish))
                .collect()
        };
        let own = target.outside();
        for (outside, title) in [
            (
                own,
                if own {
                    "Outside finishes"
                } else {
                    "Inside finishes"
                },
            ),
            (
                !own,
                if own {
                    "Also for insides"
                } else {
                    "Also for outsides"
                },
            ),
        ] {
            let tiles = sheet(outside);
            if tiles.is_empty() {
                continue;
            }
            ui.label(egui::RichText::new(title).small().strong());
            if let Some(Clicked::Pick(finish)) =
                quick_tiles::tile_row(ui, &tiles, current.as_ref(), None)
            {
                picked = Some(finish);
            }
        }
    }
    picked
}

/// The one value all of `values` share, if they do.
fn shared<T: PartialEq + Copy>(values: impl IntoIterator<Item = T>) -> Option<T> {
    let mut values = values.into_iter();
    let first = values.next()?;
    values.all(|v| v == first).then_some(first)
}

impl EditorApp {
    /// The Floor Plan panel's Walls row: the finish (and its tint) on the
    /// selected walls' outsides and insides, else on the selected rooms'
    /// side of their walls, else on the whole house's outside and inside.
    pub(super) fn wall_finish_row(&mut self, ui: &mut egui::Ui, plan: InstanceId) {
        let Some(read) = Plan::of(&self.world, plan) else {
            return;
        };
        let walls: Vec<_> = read
            .walls
            .iter()
            .filter(|wall| self.selection.contains(&wall.id))
            .collect();
        let rooms: Vec<_> = read
            .rooms
            .iter()
            .filter(|room| self.selection.contains(&room.id))
            .collect();
        // Each choice the row offers: its label, its target and what it
        // shows now.
        let choices: Vec<(
            &str,
            Target,
            Option<axcenity_procedural::floor_plan::WallSide>,
        )> = if !walls.is_empty() {
            vec![
                (
                    "Outside",
                    Target::Walls { outside: true },
                    shared(walls.iter().map(|w| w.outside_finish)),
                ),
                (
                    "Inside",
                    Target::Walls { outside: false },
                    shared(walls.iter().map(|w| w.inside_finish)),
                ),
            ]
        } else if !rooms.is_empty() {
            vec![(
                "Room walls",
                Target::Rooms,
                shared(rooms.iter().map(|r| r.wall_finish)),
            )]
        } else {
            vec![
                (
                    "House outside",
                    Target::House { outside: true },
                    Some(read.settings.outside_finish),
                ),
                (
                    "House inside",
                    Target::House { outside: false },
                    Some(read.settings.inside_finish),
                ),
            ]
        };
        let mut pick = None;
        ui.label(theme::with_icon(icons::WALL, "Walls"))
            .on_hover_text("Each side of a wall has its own finish: pick one for the whole house, a selected room's side of its walls, or the selected walls. The nearest one wins: a wall's own, then its room's, then the house's.");
        for (label, target, side) in choices {
            let current = side.map(|side| side.finish);
            let shown = match current {
                Some(WallFinish::Default) if matches!(target, Target::House { .. }) => {
                    WallFinish::Plain.label()
                }
                // A wall's own Default takes its room's finish first.
                Some(WallFinish::Default) if target == (Target::Walls { outside: false }) => {
                    "Match room"
                }
                Some(finish) => finish.label(),
                None => "Mixed",
            };
            ui.horizontal(|ui| {
                ui.label(label).tip(match target {
                    Target::House { outside: true } => "The finish on the outside of the house's outside walls.",
                    Target::House { outside: false } => "The finish on the inside of every wall, unless a room or a wall has its own.",
                    Target::Rooms => "The finish on the selected rooms' side of the walls round them, so each side of a wall can differ.",
                    Target::Walls { outside: true } => "The selected walls' own outside finish, over the house's.",
                    Target::Walls { outside: false } => "The selected walls' own inside finish, over their rooms' and the house's.",
                });
                ui.label(egui::RichText::new(shown).strong());
                if let Some(side) = side
                    && !matches!(side.finish, WallFinish::Default | WallFinish::Plain)
                {
                    let mut rgb = color_to_srgb(side.tint);
                    if color_palette::edit_srgb(ui, &mut rgb)
                        .tip("Tint the finish: white shows it as pictured.")
                        .changed()
                    {
                        pick = Some(Pick::Tint(target, srgb_to_color(rgb)));
                    }
                }
            });
            // A house's Default is drawn plain.
            let marked = match current {
                Some(WallFinish::Default) if matches!(target, Target::House { .. }) => {
                    Some(WallFinish::Plain)
                }
                other => other,
            };
            if let Some(finish) = finish_row(ui, target, marked, read.settings.wall_color) {
                pick = Some(Pick::Finish(target, finish));
            }
        }
        if let Some(pick) = pick {
            self.apply_wall_finish(plan, &walls_ids(&walls), &rooms_ids(&rooms), pick);
        }
    }

    /// The top of Properties with only walls selected (coordinator
    /// 2026-12-29): their finish tiles, so a wall's look is changed where
    /// it's picked, not found under the floor plan's Finishes step. Left
    /// out while that step's options already show them above.
    pub(super) fn selected_walls_finish(&mut self, ui: &mut egui::Ui) {
        let Some(&first) = self.selection.first() else {
            return;
        };
        let walls_only = self.selection.iter().all(|id| {
            self.world
                .get(*id)
                .is_some_and(|i| i.class() == ClassName::PlanWall)
        });
        if !walls_only {
            return;
        }
        let ctx = ui.ctx().clone();
        if self.tool_options_now(&ctx) == Some(Pane::FloorPlan)
            && super::floor_plan_panel::shown_step(&ctx) == super::floor_plan_panel::Step::Finishes
        {
            return;
        }
        let Some(plan) = axcenity_procedural::floor_plan::plan_of(&self.world, first) else {
            return;
        };
        self.wall_finish_row(ui, plan);
        ui.separator();
    }

    /// Sets what the Walls row picked, as one step, writing the finish's
    /// files into the project first.
    fn apply_wall_finish(
        &mut self,
        plan: InstanceId,
        walls: &[InstanceId],
        rooms: &[InstanceId],
        pick: Pick,
    ) {
        let (target, edit, label) = match pick {
            Pick::Finish(target, finish) => {
                self.install_wall_finish(finish);
                let (key, _) = target.keys();
                let value = Value::EnumItem(EnumItem {
                    enum_name: "PlanWallFinish".to_owned(),
                    item: finish.name().to_owned(),
                });
                (
                    target,
                    Edit::Property(key, value),
                    finish.label().to_owned(),
                )
            }
            Pick::Tint(target, color) => {
                let (_, key) = target.keys();
                (
                    target,
                    Edit::Property(key, Value::Color3(color)),
                    "Tint".to_owned(),
                )
            }
        };
        let ids: Vec<InstanceId> = match target {
            Target::House { .. } => vec![plan],
            Target::Rooms => rooms.to_vec(),
            Target::Walls { .. } => walls.to_vec(),
        };
        let field = match &edit {
            Edit::Property(key, _) => Field::Property(key),
            _ => return,
        };
        let edits = ids.iter().map(|&id| (id, vec![edit.clone()])).collect();
        let where_ = match target {
            Target::House { outside: true } => "House Outside",
            Target::House { outside: false } => "House Inside",
            Target::Rooms => "Room Walls",
            Target::Walls { .. } => "Walls",
        };
        self.change_many(field, format!("{where_} {label}"), edits);
        self.generate_frame();
    }

    /// Writes `finish`'s maps and material file into the open project if
    /// they aren't there, and has them read afresh.
    pub(super) fn install_wall_finish(&mut self, finish: WallFinish) {
        let (Some(folder), Some(material)) = (self.project_folder_path(), built_in(finish)) else {
            return;
        };
        match built_in_materials::install(&folder, &material) {
            Ok(true) => {
                for path in material.paths() {
                    self.assets.forget(path);
                }
                self.asset_browser.refresh();
            }
            Ok(false) => {}
            Err(err) => self.output.error(format!(
                "Could not add the {} finish to the project: {err}",
                finish.label()
            )),
        }
    }

    /// Writes into the project the files of any finish a floor plan uses
    /// that isn't there yet (set by a script, pasted, or from an older
    /// copy of the project), at most once a second.
    pub(super) fn install_used_wall_finishes(&mut self) {
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        {
            let mut last = LAST.lock().unwrap_or_else(|p| p.into_inner());
            if last.is_some_and(|at| at.elapsed() < Duration::from_secs(1)) {
                return;
            }
            *last = Some(Instant::now());
        }
        let Some(folder) = self.project_folder_path() else {
            return;
        };
        let mut used = HashSet::new();
        for id in self.world.descendants_iter(self.world.root()) {
            let Some(instance) = self.world.get(id) else {
                continue;
            };
            let keys: &[&str] = match instance.class() {
                ClassName::FloorPlan | ClassName::PlanWall => &["OutsideFinish", "InsideFinish"],
                ClassName::PlanRoom => &["WallFinish"],
                _ => continue,
            };
            for key in keys {
                let finish = WallFinish::of(instance.property(key));
                if finish.stem().is_some() {
                    used.insert(finish);
                }
            }
        }
        for finish in used {
            let missing = finish
                .material_file()
                .is_some_and(|file| !folder.join(file).exists());
            if missing {
                self.install_wall_finish(finish);
            }
        }
    }

    fn project_folder_path(&self) -> Option<PathBuf> {
        self.project.as_ref().map(|project| project.folder.clone())
    }
}

fn walls_ids(walls: &[&axcenity_procedural::floor_plan::Wall]) -> Vec<InstanceId> {
    walls.iter().map(|wall| wall.id).collect()
}

fn rooms_ids(rooms: &[&axcenity_procedural::floor_plan::Room]) -> Vec<InstanceId> {
    rooms.iter().map(|room| room.id).collect()
}

fn color_to_srgb(color: Color3) -> [u8; 3] {
    [color.r, color.g, color.b].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn srgb_to_color(rgb: [u8; 3]) -> Color3 {
    let [r, g, b] = rgb.map(|c| c as f32 / 255.0);
    Color3::new(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_finish_with_a_look_has_its_maps_built_in() {
        for finish in WallFinish::looks() {
            let material = built_in(finish).unwrap_or_else(|| panic!("{finish:?}"));
            for (_, bytes) in [&material.color, &material.normal, &material.rough_ao_metal] {
                let image = image::load_from_memory(bytes).unwrap();
                assert_eq!((image.width(), image.height()), (1024, 1024), "{finish:?}");
            }
        }
        assert!(built_in(WallFinish::Default).is_none());
        assert!(built_in(WallFinish::Plain).is_none());
    }
}
