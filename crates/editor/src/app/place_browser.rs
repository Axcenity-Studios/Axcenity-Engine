//! The Place panel: every piece that can be placed, as pictures of what
//! it is. A search box on top; the groups down the left when the panel is
//! wide, a row of chips when it's narrow, with the pieces used lately
//! first; a grid of tiles, each a picture drawn once in the background
//! and saved (the Assets panel's `asset_browser/pictures.rs`, never while
//! nothing asks), its name under it. Hovering a tile shows the piece
//! larger and turning; a click arms it, its blue ghost under the mouse in
//! the Scene view until a click there places it (`piece_place.rs` in the
//! viewport, [`EditorApp::update_place_ghost`]); dragging it into the
//! Scene drops one where it's let go.
//!
//! It's an ordinary dock tab ([`Pane::Place`]), so any layout can put it
//! anywhere; a tool opens it on its own group ([`EditorApp::open_place`]).
//! Its first group is the street kit (`procedural::street_kit::KIT`).

use axcenity_core::PartType;
use axcenity_locale::{tr, tr_args, tr_key};
use axcenity_procedural::street_kit::{self, KIT};
use axcenity_render::DrawItem;
use axcenity_render::glam::{DVec3, Mat4, Vec3};

use super::place_building::PlanPick;
use super::*;
use crate::viewport::floor_plan::PlanTool;
use crate::viewport::ghost::{Ghost, Scratch, Verdict};

/// The groups of pieces, each with the sections it's listed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Category {
    /// Doors, windows, stairs, porches and the other pieces of a house the
    /// Floor Plan tools place (`place_building.rs`).
    Building,
    /// Block, Sphere, Cylinder, Wedge, Corner Wedge and Capsule parts
    /// (`place_parts.rs`).
    Parts,
    /// Point, Spot and Rect lights, on their own (`place_lights.rs`).
    Lights,
    /// The built-in drivable vehicles (`place_vehicles.rs`).
    Vehicles,
    /// The project's own prefabs and models (`place_furniture.rs`).
    Furniture,
    /// Boulders to pebbles, sticks to stumps (`place_debris.rs`).
    Debris,
    /// Trees, shrubs and palms, each species Insert ▸ Nature grows
    /// (`place_plants.rs`).
    Plants,
    /// The street kit beside a road: utilities, hydrants, parking,
    /// curbside, rural access and streetlights.
    Roads,
    /// Railroad crossings.
    Trains,
    /// Transit stops.
    Buses,
}

impl Category {
    pub(in crate::app) const ALL: [Category; 10] = [
        Category::Building,
        Category::Parts,
        Category::Lights,
        Category::Vehicles,
        Category::Furniture,
        Category::Debris,
        Category::Plants,
        Category::Roads,
        Category::Trains,
        Category::Buses,
    ];

    pub(in crate::app) fn label(self) -> &'static str {
        match self {
            Category::Building => tr("Building"),
            Category::Parts => tr("Parts"),
            Category::Lights => tr("Lights"),
            Category::Vehicles => tr("Vehicles"),
            Category::Furniture => tr("Furniture"),
            Category::Debris => tr("Rocks and wood"),
            Category::Plants => tr("Plants"),
            Category::Roads => tr("Roads"),
            Category::Trains => tr("Trains"),
            Category::Buses => tr("Buses"),
        }
    }

    /// The category a street kit group is listed in: the editor's
    /// Transport tabs open one each.
    fn of_street_group(group: &str) -> Category {
        match group {
            "Railroad crossing" => Category::Trains,
            "Transit stop" => Category::Buses,
            _ => Category::Roads,
        }
    }

    /// Its sections, in the order its pieces are listed.
    fn sections(self) -> Vec<&'static str> {
        let mut sections: Vec<&'static str> = Vec::new();
        for item in items().filter(|item| item.category == self) {
            if !sections.contains(&item.section) {
                sections.push(item.section);
            }
        }
        sections
    }

    /// The sections the side list shows under it while it's open: none
    /// for a group of one (Vehicles), whose name says it all.
    pub(in crate::app) fn listed_sections(self) -> Vec<&'static str> {
        let sections = self.sections();
        if sections.len() > 1 {
            sections
        } else {
            Vec::new()
        }
    }
}

/// What the grid shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum Shelf {
    /// Everything, by group.
    #[default]
    All,
    /// The pieces used lately, the last first.
    Recent,
    Category(Category),
    /// One section of a group (Utilities, Parking...).
    Section(&'static str),
}

impl Shelf {
    /// The group it's in: a group's own, or the one a section is of.
    pub(in crate::app) fn category(self) -> Option<Category> {
        match self {
            Shelf::Category(category) => Some(category),
            Shelf::Section(section) => Category::ALL
                .into_iter()
                .find(|category| category.sections().contains(&section)),
            Shelf::All | Shelf::Recent => None,
        }
    }
}

/// One piece that can be placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct Item {
    /// The street kit piece's name (`FireHydrant`), or a Building tile's
    /// id (`plan:Panel Door`).
    pub piece: &'static str,
    pub category: Category,
    /// The section it's listed under (`Hydrants and lids`).
    pub section: &'static str,
    /// Its name in English.
    pub label: &'static str,
    pub about: &'static str,
    /// The Floor Plan tool and choice a Building tile picks; `None` for a
    /// street piece.
    pub plan: Option<PlanPick>,
    /// The part shape a Parts tile places.
    pub part: Option<PartType>,
    /// The light class a Lights tile picks the Lighting tool for.
    pub light: Option<ClassName>,
    /// The built-in vehicle a Vehicles tile places, by name.
    pub vehicle: Option<&'static str>,
}

impl Item {
    /// Whether it's one of the street kit's lamps the Lights group lists
    /// above its plain lights ([`super::place_lights::LAMPS`]).
    pub(in crate::app) fn is_lamp(self) -> bool {
        self.category == Category::Lights && self.light.is_none()
    }

    /// Its name as its tile says it.
    pub(in crate::app) fn name(self) -> &'static str {
        match self.plan {
            // "Slider" is a window here, not a control.
            Some(_) => super::place_building::building_name(self.label),
            None => tr(self.label),
        }
    }
}

/// Every piece the panel lists, in its order: by category, the Building
/// tiles in theirs, the street pieces in the kit's.
pub(in crate::app) fn items() -> impl Iterator<Item = Item> {
    let building = super::place_building::tiles().iter().map(|tile| Item {
        piece: tile.id,
        category: Category::Building,
        section: tile.section,
        label: tile.name,
        about: tile.about,
        plan: Some(tile.pick),
        part: None,
        light: None,
        vehicle: None,
    });
    let parts = super::place_parts::PARTS
        .iter()
        .map(|&(shape, id, label, about)| Item {
            piece: id,
            category: Category::Parts,
            section: tr_key("Shapes"),
            label,
            about,
            plan: None,
            part: Some(shape),
            light: None,
            vehicle: None,
        });
    let lamps = super::place_lights::LAMPS.iter().filter_map(|&name| {
        let piece = KIT.iter().find(|piece| piece.name == name)?;
        Some(Item {
            piece: piece.name,
            category: Category::Lights,
            section: tr_key("Lamps"),
            label: super::street_kit::label(piece.name),
            about: piece.about,
            plan: None,
            part: None,
            light: None,
            vehicle: None,
        })
    });
    let lights = super::place_lights::LIGHTS
        .iter()
        .map(|&(class, id, label, about)| Item {
            piece: id,
            category: Category::Lights,
            section: tr_key("Plain lights"),
            label,
            about,
            plan: None,
            part: None,
            light: Some(class),
            vehicle: None,
        });
    let street = Category::ALL.into_iter().flat_map(|category| {
        KIT.iter()
            .map(|piece| Item {
                piece: piece.name,
                category: Category::of_street_group(piece.group),
                section: piece.group,
                label: super::street_kit::label(piece.name),
                about: piece.about,
                plan: None,
                part: None,
                light: None,
                vehicle: None,
            })
            .filter(move |item| item.category == category)
    });
    let vehicles = super::place_vehicles::vehicles()
        .iter()
        .map(|&(id, kind)| Item {
            piece: id,
            category: Category::Vehicles,
            section: tr_key("Drivable vehicles"),
            label: kind.name,
            about: kind.about,
            plan: None,
            part: None,
            light: None,
            vehicle: Some(kind.name),
        });
    let debris = super::place_debris::kinds().iter().map(|&(id, kind)| Item {
        piece: id,
        category: Category::Debris,
        section: if kind.is_wood() {
            tr_key("Wood")
        } else {
            tr_key("Rocks")
        },
        label: kind.name(),
        about: kind.description(),
        plan: None,
        part: None,
        light: None,
        vehicle: None,
    });
    // By section, each in the species' order.
    let plants = [
        tr_key("Trees"),
        tr_key("Shrubs"),
        tr_key("Palms and desert"),
    ]
    .into_iter()
    .flat_map(|section| {
        super::place_plants::species()
            .iter()
            .filter(move |(_, preset)| super::place_plants::section_of(*preset) == section)
            .map(move |&(id, preset)| Item {
                piece: id,
                category: Category::Plants,
                section,
                label: preset.name(),
                about: preset.description(),
                plan: None,
                part: None,
                light: None,
                vehicle: None,
            })
    });
    // The bed plants, after the shrubs and palms.
    let garden = super::place_plants::GARDEN_PLANTS.iter().map(|plant| Item {
        piece: plant.id,
        category: Category::Plants,
        section: tr_key("Garden plants"),
        label: plant.name,
        about: plant.about,
        plan: None,
        part: None,
        light: None,
        vehicle: None,
    });
    building
        .chain(parts)
        .chain(lamps)
        .chain(lights)
        .chain(vehicles)
        .chain(debris)
        .chain(plants)
        .chain(garden)
        .chain(street)
}

/// Every piece once: [`items`] without the Lights group's lamps, which
/// are street pieces Roads lists too (All and a search show each once,
/// in Roads).
fn each_once() -> impl Iterator<Item = Item> {
    items().filter(|item| !item.is_lamp())
}

/// The piece named `piece`, if the panel lists it.
pub(in crate::app) fn item(piece: &str) -> Option<Item> {
    each_once().find(|item| item.piece == piece)
}

/// Whether `item` is one a search for `text` finds: every word of it in
/// its name, section, group or what it is, whatever the case.
pub(in crate::app) fn matches(item: Item, text: &str) -> bool {
    let hay = format!(
        "{} {} {} {} {}",
        item.name(),
        tr(item.section),
        item.category.label(),
        tr(item.about),
        item.piece
    )
    .to_lowercase();
    text.split_whitespace()
        .all(|word| hay.contains(&word.to_lowercase()))
}

/// How many pieces Recent keeps.
pub(in crate::app) const RECENT: usize = 12;
/// The narrowest a tile is, points; the grid has as many columns as fit,
/// at least two.
const TILE_MIN: f32 = 112.0;
/// The room under a tile's picture for its name, two lines.
const NAME_ROOM: f32 = 34.0;
/// The panel is this wide before its groups go down the side.
pub(in crate::app) const SIDE_LIST_FROM: f32 = 420.0;
/// The side list's width.
const SIDE_LIST: f32 = 150.0;
/// The largest picture a tile's tooltip shows while its live view starts.
const HOVER_PICTURE: f32 = 220.0;
/// How far `,` and `.` turn the armed piece, degrees.
pub(in crate::app) const TURN_STEP: f64 = 15.0;

/// The panel's own state.
#[derive(Default)]
pub(in crate::app) struct PlaceBrowser {
    pub search: String,
    pub shelf: Shelf,
    /// The pieces used lately, the last first: kept between sessions in
    /// the editor's saved memory.
    pub recent: Vec<String>,
    recent_read: bool,
    /// The project's own prefabs and models (`place_furniture.rs`).
    pub(in crate::app) furniture: Vec<Item>,
    /// The Assets panel's list it was made from.
    pub(in crate::app) furniture_generation: Option<u64>,
}

impl PlaceBrowser {
    /// The piece named `piece`, if the panel lists it: built in, or one of
    /// the project's Furniture.
    pub(in crate::app) fn item(&self, piece: &str) -> Option<Item> {
        item(piece).or_else(|| {
            self.furniture
                .iter()
                .copied()
                .find(|item| item.piece == piece)
        })
    }

    /// Every piece once, by group: [`each_once`] with the Furniture in
    /// its place.
    fn every(&self) -> impl Iterator<Item = Item> + '_ {
        Category::ALL.into_iter().flat_map(move |category| {
            let listed: Vec<Item> = if category == Category::Furniture {
                self.furniture.clone()
            } else {
                each_once()
                    .filter(|item| item.category == category)
                    .collect()
            };
            listed
        })
    }

    /// `piece` was just placed: first in Recent.
    pub(in crate::app) fn used(&mut self, ctx: &egui::Context, piece: &str) {
        self.read_recent(ctx);
        self.recent.retain(|have| have != piece);
        self.recent.insert(0, piece.to_owned());
        self.recent.truncate(RECENT);
        ctx.data_mut(|data| data.insert_persisted(recent_id(), self.recent.clone()));
    }

    fn read_recent(&mut self, ctx: &egui::Context) {
        if self.recent_read {
            return;
        }
        self.recent_read = true;
        if let Some(recent) = ctx.data_mut(|data| data.get_persisted::<Vec<String>>(recent_id())) {
            self.recent = recent;
        }
    }

    /// The pieces the grid shows now, by section: the search's across
    /// every group when something is typed, else the shelf's.
    pub(in crate::app) fn shown(&self) -> Vec<(String, Vec<Item>)> {
        let search = self.search.trim();
        if !search.is_empty() {
            return by_section(self.every().filter(|item| matches(*item, search)));
        }
        match self.shelf {
            Shelf::Recent => {
                let recent: Vec<Item> = self.recent.iter().filter_map(|p| self.item(p)).collect();
                if recent.is_empty() {
                    Vec::new()
                } else {
                    vec![(tr("Recent").to_owned(), recent)]
                }
            }
            Shelf::All => by_section(self.every()),
            Shelf::Category(Category::Furniture) => by_section(self.furniture.iter().copied()),
            Shelf::Category(category) => {
                by_section(items().filter(|item| item.category == category))
            }
            Shelf::Section(section) => by_section(items().filter(|item| item.section == section)),
        }
    }
}

fn recent_id() -> egui::Id {
    egui::Id::new("place panel recent pieces")
}

/// `items` in runs of one section each, in their order.
fn by_section(items: impl Iterator<Item = Item>) -> Vec<(String, Vec<Item>)> {
    let mut sections: Vec<(String, Vec<Item>)> = Vec::new();
    for item in items {
        match sections.last_mut() {
            Some((section, list)) if section == tr(item.section) => list.push(item),
            _ => sections.push((tr(item.section).to_owned(), vec![item])),
        }
    }
    sections
}

/// How many tiles a row of a grid `width` points wide holds: as many as
/// fit at [`TILE_MIN`] each, never fewer than two.
pub(in crate::app) fn columns(width: f32, spacing: f32) -> usize {
    (((width + spacing) / (TILE_MIN + spacing)).floor() as usize).max(2)
}

/// A piece dragged out of the Place panel, to drop in the Scene.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct PiecePayload(pub &'static str);

/// The piece armed for placing, and how it's turned.
pub(in crate::app) struct Placing {
    pub piece: &'static str,
    /// Degrees it's turned by `,` and `.` from where it would face.
    pub turn: f64,
    /// Where it would go now and how: `None` with the mouse off the
    /// ground.
    pub at: Option<Pose>,
    /// Its look at its own origin, made once (its models stay in the
    /// assets while it's kept).
    pub(in crate::app) look: Option<Look>,
    /// Where it waits with the mouse still (a house picked from a menu:
    /// on open ground near the middle of the view), until the mouse moves
    /// over the Scene view.
    pub(in crate::app) waits_at: Option<Vec3>,
    /// Which way the mouse pointed into the Scene view first while it
    /// waits.
    pub(in crate::app) first_ray: Option<Vec3>,
    /// A Furniture piece's own space, made with its look.
    pub(in crate::app) standing: Option<super::place_furniture::Standing>,
    /// A Furniture piece's pose, and the mouse and turn it was worked out
    /// for.
    settled: Option<(String, Option<Pose>)>,
}

/// An armed piece's look at its own origin ([`piece_look`]).
pub(in crate::app) type Look = (Vec<DrawItem>, Scratch, f32);

/// Where an armed piece would stand, how it's turned and what a click
/// there does.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) struct Pose {
    /// Its foot (the origin of its own space), in the world.
    pub foot: DVec3,
    /// Its turn about the vertical, degrees (its `Orientation`'s Y).
    pub yaw: f64,
    /// The pole its lines would be strung back to.
    pub lines_to: Option<InstanceId>,
    pub verdict: Verdict,
}

impl Placing {
    pub(in crate::app) fn new(piece: &'static str) -> Self {
        Self {
            piece,
            turn: 0.0,
            at: None,
            look: None,
            waits_at: None,
            first_ray: None,
            standing: None,
            settled: None,
        }
    }
}

/// What `piece` is called where it's shown: its Place panel name, or a
/// house's.
pub(in crate::app) fn piece_name<'a>(place: &PlaceBrowser, piece: &'a str) -> &'a str {
    if let Some(item) = place.item(piece) {
        return item.name();
    }
    match super::place_houses::house_of(piece) {
        Some(index) => super::place_houses::house_name(index),
        None => piece,
    }
}

/// How far back the selected pole may be for a new one to be strung on
/// from it: a little more than the longest span a road strings.
fn longest_span() -> f64 {
    super::street_kit::POLE_SPAN * axcenity_procedural::road_poles::LONGEST_SPAN
}

/// The yaw (degrees, `Orientation` Y) that turns a piece's front (its
/// -Z) toward `toward`, on the level.
pub(in crate::app) fn yaw_facing(toward: DVec3) -> f64 {
    let way = toward.with_y(0.0).normalize_or(DVec3::NEG_Z);
    (-way.x).atan2(-way.z).to_degrees()
}

/// `yaw` to the nearest [`TURN_STEP`], kept between 0 and 360.
pub(in crate::app) fn tidy_yaw(yaw: f64) -> f64 {
    ((yaw / TURN_STEP).round() * TURN_STEP).rem_euclid(360.0)
}

impl EditorApp {
    /// Opens the Place panel, on `shelf` when one is given.
    pub(in crate::app) fn open_place(&mut self, shelf: Option<Shelf>) {
        if let Some(shelf) = shelf {
            self.place.shelf = shelf;
            self.place.search.clear();
        }
        if !self.layout.is_open(Pane::Place) {
            self.layout.open(Pane::Place);
        }
    }

    /// Arms `piece` for placing (or puts it down when it's armed already).
    pub(in crate::app) fn arm_piece(&mut self, piece: &'static str) {
        if self.placing.as_ref().is_some_and(|p| p.piece == piece) {
            self.put_piece_down();
            return;
        }
        self.put_left_button_tools_away();
        if self.tool == Tool::Lighting {
            self.tool = Tool::Select;
        }
        // A click in the Scene view places the piece, not a door.
        if self.viewport.plan.tool != PlanTool::Select {
            self.viewport.plan.stop();
            self.viewport.plan.tool = PlanTool::Select;
        }
        self.placing = Some(Placing::new(piece));
        let message = if super::place_houses::house_of(piece).is_some() {
            tr_args(
                "Place {name}: click in the Scene view to put it there, or press Enter to put \
                 it where its ghost is. , and . turn it. Esc stops.",
                &[("name", &piece_name(&self.place, piece))],
            )
        } else {
            tr_args(
                "Place {name}: click in the Scene view to place one; the tool stays on for the \
                 next. , and . turn it. Esc stops.",
                &[("name", &piece_name(&self.place, piece))],
            )
        };
        self.output.info(message);
    }

    /// The piece armed for placing, if one is: it becomes `Some` the
    /// moment a tile is clicked ([`Self::arm_piece`], or a Building tile's
    /// [`Self::arm_plan`]: its id), so the shell can tuck an unpinned
    /// drawer away while pieces are placed.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::app) fn armed_piece(&self) -> Option<&'static str> {
        if let Some(placing) = &self.placing {
            return Some(placing.piece);
        }
        if let Some(id) = self.armed_light() {
            return Some(id);
        }
        super::place_building::tiles()
            .iter()
            .find(|tile| self.plan_armed(tile.pick))
            .map(|tile| tile.id)
    }

    /// No piece armed any more.
    pub(in crate::app) fn put_piece_down(&mut self) {
        if self.placing.take().is_some() {
            self.viewport.ghost.clear();
        }
    }

    /// Where the armed piece would stand with the mouse where it is over
    /// the Scene view: on the ground under it (not on a street piece's
    /// top), facing the camera, or strung on from the selected pole.
    fn place_pose(&self, piece: &str, turn: f64) -> Option<Pose> {
        if let Some(index) = super::place_houses::house_of(piece) {
            let waits_at = self.placing.as_ref().and_then(|p| p.waits_at);
            return self.house_pose(index, turn, waits_at);
        }
        let ray = self.viewport.pointer_ray?;
        let world = &self.world;
        let hit = axcenity_scene::pick_hit_where(world, ray, |id| {
            super::street_kit::fixture_of(world, id).is_some()
        })?;
        if hit.normal.y < 0.5 {
            return None;
        }
        let foot = ray.at(hit.distance).as_dvec3();
        if super::place_parts::shape_of(piece).is_some() {
            // Square to the world, its middle on the move grid, as it's
            // put down (`put_part`).
            let snap = |v: f64| f64::from(self.snap.units(v as f32));
            return Some(Pose {
                foot: DVec3::new(snap(foot.x), foot.y, snap(foot.z)),
                yaw: tidy_yaw(turn),
                lines_to: None,
                verdict: Verdict::Fits,
            });
        }
        let camera = self.viewport.render_camera();
        if super::place_vehicles::vehicle_of(piece).is_some()
            || super::place_debris::kind_of(piece).is_some()
            || super::place_plants::species_of(piece).is_some()
            || super::place_plants::garden_plant_of(piece).is_some()
        {
            // Its front toward the camera, as a street piece's.
            return Some(Pose {
                foot,
                yaw: tidy_yaw(yaw_facing(camera.position.as_dvec3() - foot) + turn),
                lines_to: None,
                verdict: Verdict::Fits,
            });
        }
        let from = self.pole_strung_from(piece, foot);
        let yaw = match from {
            // Its Z along the line, as a pole strung on is.
            Some((_, back)) => yaw_facing(back - foot) + 180.0,
            None => yaw_facing(camera.position.as_dvec3() - foot),
        };
        let yaw = tidy_yaw(yaw + turn);
        let verdict = super::street_kit::blocked_by(world, piece, foot, yaw)
            .map_or(Verdict::Fits, |name| {
                Verdict::Blocked(tr_args("Overlaps {name}", &[("name", &name)]))
            });
        Some(Pose {
            foot,
            yaw,
            lines_to: from.map(|(id, _)| id),
            verdict,
        })
    }

    /// The selected pole a new `piece` at `foot` would be strung on from,
    /// and its foot: when both have lines and it's no further than a long
    /// span.
    fn pole_strung_from(&self, piece: &str, foot: DVec3) -> Option<(InstanceId, DVec3)> {
        if !super::street_kit::has_lines(piece) {
            return None;
        }
        let [selected] = self.selection[..] else {
            return None;
        };
        let id = super::street_kit::fixture_of(&self.world, selected)?;
        let standing = self
            .world
            .get(id)
            .and_then(axcenity_procedural::street_kit::standing::Standing::of)?;
        if !super::street_kit::has_lines(&standing.piece) {
            return None;
        }
        let back = super::street_kit::foot(&standing)?;
        let span = (foot - back).with_y(0.0).length();
        (span > 1.0 && span <= longest_span()).then_some((id, back))
    }

    /// The armed piece's ghost under the mouse, each frame, after the
    /// other tools' (which clear it when they have none); `,` and `.` turn
    /// it.
    pub(in crate::app) fn update_place_ghost(&mut self) {
        if self.playing() {
            self.put_piece_down();
        }
        let Some(placing) = self.placing.as_ref() else {
            return;
        };
        let (piece, turn) = (placing.piece, placing.turn);
        if let Some(path) = super::place_furniture::path_of(piece)
            && placing.look.is_none()
        {
            // One that can't be made (the Output says why) is put down.
            let Some((look, standing)) = self.furniture_look(path) else {
                self.put_piece_down();
                return;
            };
            if let Some(placing) = self.placing.as_mut() {
                placing.look = Some(look);
                placing.standing = Some(standing);
            }
        }
        // A waiting piece follows the mouse once it moves over the Scene
        // view.
        if let Some(placing) = self.placing.as_mut()
            && placing.waits_at.is_some()
            && let Some(ray) = self.viewport.pointer_ray
        {
            match placing.first_ray {
                None => placing.first_ray = Some(ray.direction),
                Some(first) if first.angle_between(ray.direction) > 1e-3 => placing.waits_at = None,
                Some(_) => {}
            }
        }
        let pose = match self.placing.as_ref().and_then(|p| p.standing.as_ref()) {
            // Worked out again only when the mouse or the turn changes: it
            // casts rays round the piece for walls.
            Some(standing) => {
                let key = format!("{:?} {turn}", self.viewport.pointer_ray);
                match self.placing.as_ref().and_then(|p| p.settled.as_ref()) {
                    Some((was, pose)) if *was == key => pose.clone(),
                    _ => {
                        let pose = self.furniture_pose(standing, turn);
                        if let Some(placing) = self.placing.as_mut() {
                            placing.settled = Some((key, pose.clone()));
                        }
                        pose
                    }
                }
            }
            None => self.place_pose(piece, turn),
        };
        if self.placing.as_ref().is_some_and(|p| p.look.is_none())
            && super::place_furniture::path_of(piece).is_none()
        {
            let camera = self.viewport.render_camera();
            let look = match (
                super::place_parts::shape_of(piece),
                super::place_vehicles::vehicle_of(piece),
            ) {
                (Some(shape), _) => part_look(&self.assets, shape, camera),
                (_, Some(kind)) => vehicle_look(&self.assets, kind, camera),
                _ if let Some(kind) = super::place_debris::kind_of(piece) => {
                    debris_look(&self.assets, kind, self.debris_environment(), camera)
                }
                _ if let Some(species) = super::place_plants::species_of(piece) => {
                    tree_look(&self.assets, species, camera)
                }
                _ if let Some(index) = super::place_houses::house_of(piece) => {
                    let folder = self.project.as_ref().map(|p| p.folder.as_path());
                    super::place_houses::house_look(&self.assets, folder, index, camera)
                }
                _ if super::place_plants::garden_plant_of(piece).is_some() => {
                    garden_look(&self.assets, piece, camera)
                }
                _ => piece_look(&self.assets, piece, camera),
            };
            if let Some(placing) = self.placing.as_mut() {
                placing.look = look;
            }
        }
        let Some(placing) = self.placing.as_mut() else {
            return;
        };
        placing.at = pose.clone();
        let Some(pose) = pose else {
            self.viewport.ghost.clear();
            return;
        };
        let Some((items, _, height)) = &placing.look else {
            return;
        };
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        use std::hash::{Hash, Hasher};
        format!("{piece}{pose:?}").hash(&mut hasher);
        let key = hasher.finish();
        let world = &self.world;
        let name = piece_name(&self.place, piece);
        self.viewport.ghost.update(key, || {
            Some((ghost_at(items, *height, world, &pose, name), None))
        });
    }

    /// The armed piece placed where the mouse is (a click in the Scene
    /// view), as one undo step; or why it can't be, in the Console.
    pub(in crate::app) fn place_armed_piece(&mut self, ctx: &egui::Context) {
        let Some(placing) = self.placing.as_ref() else {
            return;
        };
        let piece = placing.piece;
        let Some(pose) = placing.at.clone() else {
            self.output.info(tr(
                "Point at the ground in the Scene view to place it there.",
            ));
            return;
        };
        if let Some(reason) = pose.verdict.reason() {
            self.output
                .info(format!("{}: {reason}", tr("Can't place it there")));
            return;
        }
        let put = match (
            super::place_parts::shape_of(piece),
            super::place_vehicles::vehicle_of(piece),
        ) {
            _ if let Some(path) = super::place_furniture::path_of(piece) => {
                self.put_furniture(path, &pose)
            }
            (Some(shape), _) => self.put_part(shape, pose.foot, pose.yaw),
            (_, Some(kind)) => self.put_vehicle(kind, pose.foot, pose.yaw),
            _ if let Some(kind) = super::place_debris::kind_of(piece) => {
                self.put_debris(kind, pose.foot, pose.yaw)
            }
            _ if let Some(species) = super::place_plants::species_of(piece) => {
                self.put_tree(species, pose.foot, pose.yaw)
            }
            _ if let Some(index) = super::place_houses::house_of(piece) => {
                let put = self.put_house(index, pose.foot, pose.yaw);
                if put {
                    // One house a pick: it's selected for the Floor Plan
                    // tools.
                    self.put_piece_down();
                    return;
                }
                put
            }
            _ if let Some(plant) = super::place_plants::garden_plant_of(piece) => {
                self.put_garden_plant(plant, pose.foot, pose.yaw)
            }
            _ => self.put_street_piece(piece, pose.foot, pose.yaw, pose.lines_to, None),
        };
        if put {
            self.place.used(ctx, piece);
            // The next one's ghost, from the new selection (a pole strings
            // on from the one just placed).
            self.viewport.ghost.clear();
        }
    }

    /// `piece` dropped from the Place panel at `point` in the Scene view.
    pub(in crate::app) fn drop_piece(&mut self, ctx: &egui::Context, piece: &str, point: Vec3) {
        if self.playing() {
            return;
        }
        if let Some(path) = super::place_furniture::path_of(piece) {
            self.drop_furniture(path, point);
            self.place.used(ctx, piece);
            return;
        }
        let foot = point.as_dvec3();
        let camera = self.viewport.render_camera();
        let facing = tidy_yaw(yaw_facing(camera.position.as_dvec3() - foot));
        let put = match (
            super::place_parts::shape_of(piece),
            super::place_vehicles::vehicle_of(piece),
        ) {
            (Some(shape), _) => self.put_part(shape, foot, 0.0),
            (_, Some(kind)) => self.put_vehicle(kind, foot, facing),
            _ if let Some(kind) = super::place_debris::kind_of(piece) => {
                self.put_debris(kind, foot, facing)
            }
            _ if let Some(species) = super::place_plants::species_of(piece) => {
                self.put_tree(species, foot, facing)
            }
            _ if let Some(plant) = super::place_plants::garden_plant_of(piece) => {
                self.put_garden_plant(plant, foot, facing)
            }
            _ => self.put_street_piece(piece, foot, facing, None, None),
        };
        if put {
            self.place.used(ctx, piece);
        }
    }

    /// The Place panel ([`Pane::Place`]).
    pub(in crate::app) fn place_pane(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.place.read_recent(&ctx);
        self.refresh_furniture();
        self.asset_browser.poll_pictures(&ctx);
        // The Plants tiles' pictures: the Tree Studio gallery's, drawn
        // (each tree grown once, then cached) only once they're asked for.
        if self.place.shelf.category() == Some(Category::Plants)
            || !self.place.search.trim().is_empty()
        {
            let render_state = self.asset_browser.render_state.clone();
            self.tree_gallery_frame(render_state.as_ref());
        }
        self.tree_studio.gallery.poll(&ctx);
        ui.add_space(4.0);
        let width = ui.available_width();
        crate::widgets::search_field(
            ui,
            &mut self.place.search,
            tr("Search pieces"),
            (width - crate::widgets::SEARCH_FIELD_MARGINS).max(60.0),
        );
        ui.add_space(4.0);
        let can_place = !self.playing() && self.project.is_some();
        if width >= SIDE_LIST_FROM {
            // The side list and the grid, side by side in the room left.
            let full = ui.available_rect_before_wrap();
            let side = egui::Rect::from_min_size(full.min, egui::vec2(SIDE_LIST, full.height()));
            let grid =
                egui::Rect::from_min_max(egui::pos2(side.max.x + 10.0, full.min.y), full.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(side), |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("place side list")
                    .show(ui, |ui| self.place_side_list(ui));
            });
            ui.painter().vline(
                side.max.x + 5.0,
                full.y_range(),
                ui.visuals().widgets.noninteractive.bg_stroke,
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(grid), |ui| {
                self.place_grid(ui, can_place);
            });
            ui.allocate_rect(full, egui::Sense::hover());
        } else {
            ui.horizontal_wrapped(|ui| self.place_chips(ui));
            ui.add_space(2.0);
            self.place_grid(ui, can_place);
        }
    }

    /// The shelves down the side: Recent, All, then each group and its
    /// sections.
    fn place_side_list(&mut self, ui: &mut egui::Ui) {
        // Only the open group lists its sections, so every group's name
        // shows without scrolling.
        let open = self.place.shelf.category();
        let searching = !self.place.search.trim().is_empty();
        let mut row = |ui: &mut egui::Ui, shelf: Shelf, label: &str, indent: bool| {
            let picked = !searching && self.place.shelf == shelf;
            ui.horizontal(|ui| {
                if indent {
                    ui.add_space(12.0);
                }
                // A long name (other languages run longer) wraps inside
                // the list rather than running into the tiles.
                if ui
                    .add(egui::Button::selectable(picked, label).wrap())
                    .clicked()
                {
                    self.place.shelf = shelf;
                    self.place.search.clear();
                }
            });
        };
        row(ui, Shelf::Recent, tr("Recent"), false);
        row(ui, Shelf::All, tr("All"), false);
        for category in Category::ALL {
            ui.add_space(4.0);
            row(ui, Shelf::Category(category), category.label(), false);
            if open == Some(category) {
                for section in category.listed_sections() {
                    row(ui, Shelf::Section(section), tr(section), true);
                }
            }
        }
    }

    /// The shelves as chips, for a narrow panel: Recent, All, each group.
    fn place_chips(&mut self, ui: &mut egui::Ui) {
        let searching = !self.place.search.trim().is_empty();
        let mut shelves = vec![(Shelf::Recent, tr("Recent")), (Shelf::All, tr("All"))];
        shelves.extend(
            Category::ALL
                .into_iter()
                .map(|category| (Shelf::Category(category), category.label())),
        );
        for (shelf, label) in shelves {
            let picked = !searching
                && (self.place.shelf == shelf
                    || matches!(
                        (self.place.shelf, shelf),
                        (Shelf::Section(_), Shelf::Category(category))
                            if self.place.shelf.category() == Some(category)
                    ));
            if crate::widgets::chip(ui, label, picked).clicked() {
                self.place.shelf = shelf;
                self.place.search.clear();
            }
        }
    }

    /// The tiles, by section, and the line on how to use them.
    fn place_grid(&mut self, ui: &mut egui::Ui, can_place: bool) {
        let sections = self.place.shown();
        let hint = if !can_place {
            tr("Open a project, out of Play, to place pieces.")
        } else if self.placing.is_some() {
            tr("Click in the Scene view to place it; , and . turn it. Esc stops.")
        } else if self.armed_piece().is_some() {
            tr("Click in the Scene view, as the Floor Plan panel says. Esc stops.")
        } else {
            tr("Click a piece, then click in the Scene view to place it. Or drag it there.")
        };
        ui.add(egui::Label::new(egui::RichText::new(hint).weak()).wrap());
        ui.add_space(2.0);
        if sections.is_empty()
            && self.place.search.trim().is_empty()
            && self.place.shelf == Shelf::Category(Category::Furniture)
        {
            self.no_furniture_yet(ui, can_place);
            return;
        }
        if sections.is_empty() {
            let empty = if self.place.search.trim().is_empty() {
                tr("Pieces you place show here.").to_owned()
            } else {
                tr_args(
                    "No piece matches \u{201c}{text}\u{201d}.",
                    &[("text", &self.place.search.trim())],
                )
            };
            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(empty).weak()).wrap())
            });
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("place grid")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let spacing = ui.spacing().item_spacing.x;
                let width = ui.available_width();
                let columns = columns(width, spacing);
                let tile = ((width - spacing * (columns as f32 - 1.0)) / columns as f32).floor();
                // The picked Building tile's styles under its row, once.
                let mut styled = false;
                for (section, list) in &sections {
                    crate::widgets::section_label(ui, section);
                    for row in list.chunks(columns) {
                        ui.horizontal(|ui| {
                            for item in row {
                                self.place_tile(ui, *item, tile, can_place);
                            }
                        });
                        let picked = row
                            .iter()
                            .any(|item| item.plan.is_some_and(|pick| self.plan_armed(pick)));
                        if picked && !styled {
                            styled = true;
                            ui.add_space(4.0);
                            self.place_style_row(ui);
                        }
                        let debris = row.iter().any(|item| {
                            super::place_debris::kind_of(item.piece).is_some()
                                && self
                                    .placing
                                    .as_ref()
                                    .is_some_and(|placing| placing.piece == item.piece)
                        });
                        if debris && !styled {
                            styled = true;
                            ui.add_space(4.0);
                            self.place_debris_row(ui);
                        }
                    }
                    ui.add_space(6.0);
                }
            });
    }

    /// One piece's tile: its picture (its icon while it's drawn) and its
    /// name; hovered, it turns larger in the tooltip.
    fn place_tile(&mut self, ui: &mut egui::Ui, item: Item, side: f32, can_place: bool) {
        let size = egui::vec2(side, side * 0.82 + NAME_ROOM);
        let sense = if can_place && (item.plan.is_some() || item.light.is_some()) {
            // A Floor Plan tool is picked, not dragged.
            egui::Sense::click()
        } else if can_place {
            egui::Sense::click_and_drag()
        } else {
            egui::Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let name = item.name();
        crate::widgets::describe(&response, egui::WidgetType::Button, None, name.to_owned());
        let visible = ui.is_rect_visible(rect);
        // A Building tile's picture is the Floor Plan panel's drawing, not
        // a rendered one.
        let tree = super::place_plants::species_of(item.piece);
        let rendered =
            item.plan.is_none() && item.part.is_none() && item.light.is_none() && tree.is_none();
        let picture = match tree {
            // The Tree Studio gallery's picture of it.
            Some(species) => self
                .tree_studio
                .gallery
                .picture(&crate::tree_studio::Subject::Species(species))
                .cloned(),
            None => match super::place_furniture::path_of(item.piece) {
                Some(path) => visible
                    .then(|| self.asset_browser.model_picture(ui.ctx(), path))
                    .flatten(),
                None => (visible && rendered)
                    .then(|| self.asset_browser.piece_picture(ui.ctx(), item.piece))
                    .flatten(),
            },
        };
        let furniture = super::place_furniture::path_of(item.piece);
        let failed = (rendered && furniture.is_none())
            .then(|| self.asset_browser.piece_picture_failed(item.piece))
            .flatten()
            .map(str::to_owned);
        let armed = match (item.plan, item.light) {
            (Some(pick), _) => self.plan_armed(pick),
            (_, Some(_)) => self.armed_light() == Some(item.piece),
            _ => self.placing.as_ref().is_some_and(|p| p.piece == item.piece),
        };
        let palette = theme::palette(ui.ctx());
        let hover = theme::ease(
            ui.ctx(),
            response.id.with("hover"),
            response.hovered() || response.dragged(),
        );
        let painter = ui.painter();
        painter.rect_filled(rect, 6.0, palette.control_hover.gamma_multiply(hover));
        if armed {
            painter.rect_filled(rect, 6.0, palette.control_active);
            painter.rect_stroke(
                rect,
                6.0,
                egui::Stroke::new(1.5_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
        }
        let frame = egui::Rect::from_min_size(
            rect.min + egui::vec2(4.0, 4.0),
            egui::vec2(side - 8.0, side * 0.82 - 6.0),
        );
        match (&picture, item.plan) {
            (_, Some(pick)) => {
                painter.rect_filled(frame, 4.0, palette.control_hover.gamma_multiply(0.5));
                if armed {
                    pick.draw_as(painter, frame.shrink(4.0), palette.accent, &self.new_looks);
                } else {
                    pick.draw(painter, frame.shrink(4.0), palette.accent);
                }
            }
            (_, None) if let Some(class) = item.light => {
                painter.rect_filled(frame, 4.0, palette.control_hover.gamma_multiply(0.5));
                super::lights::draw_light_kind(painter, frame.shrink(frame.height() * 0.12), class);
            }
            // A vehicle's drawing while its picture is made.
            (None, None) if let Some(name) = item.vehicle => {
                painter.rect_filled(frame, 4.0, palette.control_hover.gamma_multiply(0.5));
                super::place_vehicles::draw_vehicle(
                    painter,
                    frame.shrink(frame.height() * 0.12),
                    name,
                );
            }
            (_, None) if let Some(shape) = item.part => {
                painter.rect_filled(frame, 4.0, palette.control_hover.gamma_multiply(0.5));
                super::ribbon_pictures::draw_part(
                    painter,
                    frame.shrink(frame.height() * 0.12),
                    shape,
                );
            }
            (Some(texture), None) => {
                let fit = egui::Vec2::splat(frame.width().min(frame.height()));
                let at = egui::Rect::from_center_size(frame.center(), fit);
                painter.image(
                    texture.id(),
                    at,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            (None, None) => {
                painter.rect_filled(frame, 4.0, palette.control_hover.gamma_multiply(0.5));
                let icon = if failed.is_some() {
                    icons::WARNING
                } else {
                    icons::SHAPES
                };
                painter.text(
                    frame.center(),
                    egui::Align2::CENTER_CENTER,
                    icon,
                    egui::FontId::proportional(theme::size::ICON_LARGE),
                    palette.text_weak,
                );
            }
        }
        // A Rocks and wood piece's usual size on its picture: framed to
        // fit, a pebble would look as big as a boulder.
        if let Some(kind) = super::place_debris::kind_of(item.piece) {
            let square = egui::Rect::from_center_size(
                frame.center(),
                egui::Vec2::splat(frame.width().min(frame.height())),
            );
            let galley = painter.layout_no_wrap(
                super::place_debris::size_label(kind),
                egui::FontId::proportional(theme::type_scale::SMALL),
                egui::Color32::WHITE,
            );
            let pad = egui::vec2(4.0, 1.0);
            let badge = egui::Rect::from_min_size(
                square.right_bottom() - galley.size() - pad * 2.0 - egui::vec2(3.0, 3.0),
                galley.size() + pad * 2.0,
            );
            painter.rect_filled(badge, 3.0, egui::Color32::from_black_alpha(150));
            painter.galley(badge.min + pad, galley, egui::Color32::WHITE);
        }
        let text = egui::Rect::from_min_max(
            egui::pos2(rect.min.x + 4.0, frame.max.y + 2.0),
            egui::pos2(rect.max.x - 4.0, rect.max.y - 2.0),
        );
        // Two lines at most, a longer name cut short with "…" (the
        // tooltip has all of it).
        let mut job = egui::text::LayoutJob::simple(
            name.to_owned(),
            egui::FontId::proportional(theme::type_scale::SMALL),
            if response.hovered() || armed {
                palette.text_strong
            } else {
                palette.text
            },
            text.width(),
        );
        job.wrap.max_rows = 2;
        let galley = painter.layout_job(job);
        let at = egui::pos2(text.center().x - galley.size().x / 2.0, text.min.y);
        painter
            .with_clip_rect(text)
            .galley(at, galley, palette.text);
        let mut about = tr(item.about).to_owned();
        if let Some(why) = &failed {
            about.push('\n');
            about.push_str(&tr_args(
                "Its picture couldn't be drawn: {why}",
                &[("why", why)],
            ));
        }
        let browser = &mut self.asset_browser;
        let accent = palette.accent;
        let response = response.on_hover_ui(|ui| {
            if let Some(pick) = item.plan {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(HOVER_PICTURE, HOVER_PICTURE * 0.75),
                    egui::Sense::hover(),
                );
                pick.draw(ui.painter(), rect, accent);
            } else if let Some(class) = item.light {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(HOVER_PICTURE, HOVER_PICTURE * 0.75),
                    egui::Sense::hover(),
                );
                super::lights::draw_light_kind(ui.painter(), rect, class);
            } else if tree.is_some() {
                if let Some(texture) = &picture {
                    ui.add(egui::Image::new(texture).max_size(egui::Vec2::splat(HOVER_PICTURE)));
                }
            } else if let Some(vehicle) = item.vehicle {
                // Live and turning, else its picture, else its drawing.
                if !browser.piece_hover_view(ui, item.piece, name) {
                    if let Some(texture) = &picture {
                        ui.add(
                            egui::Image::new(texture).max_size(egui::Vec2::splat(HOVER_PICTURE)),
                        );
                    } else {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(HOVER_PICTURE, HOVER_PICTURE * 0.75),
                            egui::Sense::hover(),
                        );
                        super::place_vehicles::draw_vehicle(ui.painter(), rect, vehicle);
                    }
                }
            } else if let Some(shape) = item.part {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(HOVER_PICTURE, HOVER_PICTURE * 0.75),
                    egui::Sense::hover(),
                );
                super::ribbon_pictures::draw_part(ui.painter(), rect, shape);
            } else if let Some(path) = furniture {
                if !browser.asset_hover_view(ui, path)
                    && let Some(texture) = &picture
                {
                    ui.add(egui::Image::new(texture).max_size(egui::Vec2::splat(HOVER_PICTURE)));
                }
            } else if !browser.piece_hover_view(ui, item.piece, name)
                && let Some(texture) = &picture
            {
                ui.add(egui::Image::new(texture).max_size(egui::Vec2::splat(HOVER_PICTURE)));
            }
            ui.strong(name);
            ui.label(&about);
            if can_place {
                match item.plan {
                    Some(pick) => ui.weak(tr_args(
                        "Click to pick the Floor Plan's {tool} tool with this, then click in \
                         the Scene view.",
                        &[(
                            "tool",
                            &super::place_building::building_name(pick.tool().label()),
                        )],
                    )),
                    None if item.light.is_some() => ui.weak(tr(
                        "Click, then click in the Scene view to place one. It stays on to place \
                         more; Escape puts it down.",
                    )),
                    None => ui.weak(tr("Click to place it in the Scene view, or drag it there.")),
                };
            }
        });
        if response.drag_started() && item.plan.is_none() && item.light.is_none() {
            egui::DragAndDrop::set_payload(ui.ctx(), PiecePayload(item.piece));
        }
        if response.clicked() {
            match item.plan {
                Some(pick) => {
                    let ctx = ui.ctx().clone();
                    self.arm_plan(pick);
                    if self.plan_armed(pick) {
                        self.place.used(&ctx, item.piece);
                    }
                }
                None if let Some(class) = item.light => {
                    let ctx = ui.ctx().clone();
                    self.arm_light(class);
                    if self.armed_light().is_some() {
                        self.place.used(&ctx, item.piece);
                    }
                }
                None => self.arm_piece(item.piece),
            }
        }
    }
}

/// `piece`'s look standing at its own origin, unturned, made in a world of
/// its own with `assets`: its drawn items, the world that keeps their
/// models, and how tall it is.
fn piece_look(
    assets: &axcenity_assets::Assets,
    piece: &str,
    camera: axcenity_render::Camera,
) -> Option<Look> {
    let model = street_kit::make(piece)?.model()?;
    let mut scratch = Scratch::of(&World::new(), &[]);
    let workspace = scratch.world.workspace();
    let id = scratch.world.create(ClassName::StreetFixture).ok()?;
    let [x, y, z] = model.center;
    let [w, h, d] = model.size;
    for (property, value) in [
        ("Piece", Value::String(piece.to_owned())),
        ("Position", Value::Vector3(Vector3::new(x, y, z))),
        ("Size", Value::Vector3(Vector3::new(w, h, d))),
    ] {
        let _ = scratch.world.set_property(id, property, value);
    }
    scratch.world.set_parent(id, Some(workspace)).ok()?;
    scratch.make(assets, &[id]);
    let items = scratch.draw_items(assets, camera, &[id]);
    (!items.is_empty()).then_some((items, scratch, model.center[1] + model.size[1] / 2.0))
}

/// A Rocks and wood piece's ghost look lying at its own origin: the
/// piece itself for `environment`, made quickly in memory
/// (`place_debris::ghost_model`).
fn debris_look(
    assets: &axcenity_assets::Assets,
    kind: axcenity_procedural::debris::Kind,
    environment: axcenity_procedural::debris::Environment,
    camera: axcenity_render::Camera,
) -> Option<Look> {
    let (mesh_id, size) = super::place_debris::ghost_model(assets, kind, environment)?;
    let mut scratch = Scratch::of(&World::new(), &[]);
    let workspace = scratch.world.workspace();
    let id = scratch.world.create(ClassName::MeshPart).ok()?;
    for (property, value) in [
        ("MeshId", Value::String(mesh_id)),
        ("Size", Value::Vector3(size)),
        (
            "Position",
            Value::Vector3(Vector3::new(0.0, size.y / 2.0, 0.0)),
        ),
    ] {
        let _ = scratch.world.set_property(id, property, value);
    }
    scratch.world.set_parent(id, Some(workspace)).ok()?;
    let items = scratch.draw_items(assets, camera, &[id]);
    (!items.is_empty()).then_some((items, scratch, size.y))
}

/// A garden plant's ghost look standing at its own origin: the plant
/// itself, read from the editor's copy and kept in `assets` in memory under
/// a name of its own (`place_plants::garden_plant_model`).
fn garden_look(
    assets: &axcenity_assets::Assets,
    piece: &str,
    camera: axcenity_render::Camera,
) -> Option<Look> {
    let name = piece.strip_prefix(super::place_plants::GARDEN)?;
    let mesh_id = format!(":runtime/place-garden/{name}.glb");
    let model = match assets.model_slot(&mesh_id) {
        axcenity_assets::Slot::Ready(model) => model,
        _ => assets.insert(
            &mesh_id,
            super::place_plants::garden_plant_model(piece).ok()?,
        ),
    };
    let [x, y, z] = model.size;
    let [cx, cy, cz] = model.center;
    let mut scratch = Scratch::of(&World::new(), &[]);
    let workspace = scratch.world.workspace();
    let id = scratch.world.create(ClassName::MeshPart).ok()?;
    for (property, value) in [
        ("MeshId", Value::String(mesh_id)),
        ("Size", Value::Vector3(Vector3::new(x, y, z))),
        ("Position", Value::Vector3(Vector3::new(cx, cy, cz))),
    ] {
        let _ = scratch.world.set_property(id, property, value);
    }
    scratch.world.set_parent(id, Some(workspace)).ok()?;
    let items = scratch.draw_items(assets, camera, &[id]);
    (!items.is_empty()).then_some((items, scratch, y))
}

/// A tree's ghost look standing at its own origin: a blueprint stand-in
/// (a trunk under a crown) about its size class's height, since the tree
/// is only grown when it's placed.
fn tree_look(
    assets: &axcenity_assets::Assets,
    species: axcenity_procedural::tree::Preset,
    camera: axcenity_render::Camera,
) -> Option<Look> {
    let height = super::place_plants::stand_in_height(species);
    let mut scratch = Scratch::of(&World::new(), &[]);
    let workspace = scratch.world.workspace();
    let trunk = height * 0.45;
    let crown = height * 0.6;
    let mut ids = Vec::new();
    for (shape, size, middle) in [
        (
            PartType::Cylinder,
            Vector3::new(trunk, height * 0.06, height * 0.06),
            Vector3::new(0.0, trunk / 2.0, 0.0),
        ),
        (
            PartType::Ball,
            Vector3::new(crown, crown, crown),
            Vector3::new(0.0, height - crown / 2.0, 0.0),
        ),
    ] {
        let id = tree::create(&mut scratch.world, Insertable::Part(shape), middle);
        let _ = scratch.world.set_property(id, "Size", Value::Vector3(size));
        if shape == PartType::Cylinder {
            // Upright: a cylinder lies along its length (X).
            let _ = scratch.world.set_property(
                id,
                "Orientation",
                Value::Vector3(Vector3::new(0.0, 0.0, 90.0)),
            );
        }
        let _ = scratch
            .world
            .set_property(id, "BlueprintTexture", Value::Bool(true));
        scratch.world.set_parent(id, Some(workspace)).ok()?;
        ids.push(id);
    }
    let items = scratch.draw_items(assets, camera, &ids);
    (!items.is_empty()).then_some((items, scratch, height))
}

/// A vehicle's ghost look standing at its own origin: the vehicle itself,
/// its models kept in memory (the project's copy is only written when
/// it's placed, `look::vehicle_in_memory`).
fn vehicle_look(
    assets: &axcenity_assets::Assets,
    kind: &axcenity_procedural::vehicles::VehicleKind,
    camera: axcenity_render::Camera,
) -> Option<Look> {
    let vehicle = (kind.build)();
    let folder = crate::asset_browser::look::vehicle_in_memory(&vehicle, assets);
    let mut scratch = Scratch::of(&World::new(), &[]);
    let workspace = scratch.world.workspace();
    let id = axcenity_procedural::vehicles::place::build(
        &mut scratch.world,
        &vehicle,
        &folder,
        Vector3::new(0.0, 0.0, 0.0),
    );
    scratch.world.set_parent(id, Some(workspace)).ok()?;
    let items = scratch.draw_items(assets, camera, &[id]);
    let (middle, size) = super::place_vehicles::body_box(kind);
    (!items.is_empty()).then_some((items, scratch, middle.y + size.y / 2.0))
}

/// The ghost of a piece whose look at its origin is `items`, standing at
/// `pose`: see-through, its name over it, a line to the pole it strings
/// back to.
/// A `shape` part's look standing at its own origin, as `put_part` makes
/// it: its drawn items, the world it's in, and how tall it is.
fn part_look(
    assets: &axcenity_assets::Assets,
    shape: PartType,
    camera: axcenity_render::Camera,
) -> Option<Look> {
    let mut scratch = Scratch::of(&World::new(), &[]);
    let workspace = scratch.world.workspace();
    let size = super::place_parts::part_size(shape);
    let id = tree::create(
        &mut scratch.world,
        Insertable::Part(shape),
        Vector3::new(0.0, size.y / 2.0, 0.0),
    );
    let _ = scratch
        .world
        .set_property(id, "BlueprintTexture", Value::Bool(true));
    scratch.world.set_parent(id, Some(workspace)).ok()?;
    let items = scratch.draw_items(assets, camera, &[id]);
    (!items.is_empty()).then_some((items, scratch, size.y))
}

fn ghost_at(items: &[DrawItem], height: f32, world: &World, pose: &Pose, name: &str) -> Ghost {
    let turn = axcenity_procedural::rotation_from_orientation(Vec3::new(0.0, pose.yaw as f32, 0.0));
    let place = Mat4::from_rotation_translation(turn, pose.foot.as_vec3());
    let pieces: Vec<DrawItem> = items
        .iter()
        .map(|item| {
            let mut item = item.clone();
            item.transform = place * item.transform;
            item
        })
        .collect();
    let mut lines = Vec::new();
    if let Some(from) = pose
        .lines_to
        .and_then(|id| world.get(id))
        .and_then(axcenity_procedural::street_kit::standing::Standing::of)
        .and_then(|standing| super::street_kit::foot(&standing))
    {
        let up = Vec3::Y * 0.2;
        lines.push(vec![from.as_vec3() + up, pose.foot.as_vec3() + up]);
    }
    let foot = pose.foot.as_vec3();
    Ghost {
        pieces,
        verdict: pose.verdict.clone(),
        label: Some((foot + Vec3::Y * (height.max(1.0) + 1.0), name.to_owned())),
        lines,
        anchor: Some(foot),
        ..Ghost::default()
    }
}

#[cfg(test)]
#[path = "place_browser_tests.rs"]
mod tests;
