//! Printing a floor plan: each level of a building laid out on a sheet
//! of paper at a drawing scale (1:100, 1/4" = 1'-0"), with a north arrow,
//! a scale bar, every room's name and area, a tag on each door and
//! window, the door and window schedule, the rooms and a title block,
//! then saved as a PDF (a page a level) or SVG (a file a level). File >
//! Export > Print Floor Plan… and the Floor Plan panel's drawing open it
//! (`docs/editor/floor-plans.md`, Printing a drawing). The drawing is
//! the panel's own ([`Sheet`]); the pages are [`crate::sheets`].

use std::path::Path;

use super::plan_elevations::{self, CutLine, Draw, Kind, View};
use super::plan_sheet::{Dimension, Ink, Sheet};
use super::*;
use crate::sheets::{self, Align, MIN_TEXT, Page, Paper, Text, font, pen, rectangle};
use crate::widgets::Tip;
use axcenity_core::units::{LengthUnit, METRES_PER_UNIT, format_area, format_length};
use axcenity_editor_kit::lengths;
use axcenity_locale::tr;
use axcenity_procedural::floor_plan::{OpeningKind, Plan};
use axcenity_procedural::quantities::{OpeningTakeoff, PlanQuantities};
use axcenity_render::glam::Vec2;

/// How big the building is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub(crate) enum Scale {
    /// The most detailed of the usual scales that fits the paper.
    #[default]
    Fit,
    /// 1 to this many.
    Ratio(u32),
}

/// The usual scales, most detailed first: metric 1:N, and imperial
/// inches to the foot written as 1:N (1/4" = 1'-0" is 1:48).
pub(crate) const METRIC_SCALES: [u32; 9] = [20, 25, 50, 75, 100, 200, 250, 500, 1000];
pub(crate) const IMPERIAL_SCALES: [u32; 9] = [12, 16, 24, 32, 48, 64, 96, 192, 384];

/// What the person picked in the Print Floor Plan window, kept with the
/// editor's window state.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub(crate) struct PrintSettings {
    /// `None`: A3, or Tabloid when lengths are shown in feet or inches.
    pub paper: Option<Paper>,
    pub scale: Scale,
    pub hide_dimensions: bool,
    pub hide_schedules: bool,
    pub hide_elevations: bool,
    pub hide_sections: bool,
    /// Empty: the building's name.
    pub title: String,
    pub drawn_by: String,
    /// Sheets of the set left out of the PDF or SVGs, by name ("Level
    /// 2", "Sections"). Every sheet prints unless it's here.
    pub skip_sheets: Vec<String>,
}

impl PrintSettings {
    pub(crate) fn paper(&self, imperial: bool) -> Paper {
        self.paper
            .unwrap_or(if imperial { Paper::Tabloid } else { Paper::A3 })
    }
}

/// True when lengths are shown in feet or inches.
pub(crate) fn imperial(unit: LengthUnit) -> bool {
    matches!(
        unit,
        LengthUnit::Feet | LengthUnit::FeetAndInches | LengthUnit::Inches
    )
}

/// The unit a printed drawing measures in: the one lengths are shown in,
/// or metres when that's the engine's own units, which mean nothing on
/// paper.
pub(crate) fn print_unit(shown: LengthUnit) -> LengthUnit {
    match shown {
        LengthUnit::Units => LengthUnit::Metres,
        unit => unit,
    }
}

/// A scale as an architect writes it.
pub(crate) fn scale_label(ratio: u32, imperial: bool) -> String {
    let inch = match ratio {
        12 => "1\"",
        16 => "3/4\"",
        24 => "1/2\"",
        32 => "3/8\"",
        48 => "1/4\"",
        64 => "3/16\"",
        96 => "1/8\"",
        192 => "1/16\"",
        384 => "1/32\"",
        _ => return format!("1:{ratio}"),
    };
    if imperial {
        format!("{inch} = 1'-0\"")
    } else {
        format!("1:{ratio}")
    }
}

/// A door, window or opening type: alike ones share a mark (D1, W2).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mark {
    pub label: String,
    pub kind: OpeningKind,
    /// Its preset and how it opens, in words.
    pub kind_text: String,
    pub width: f64,
    pub height: f64,
    pub sill: f64,
    pub ids: Vec<InstanceId>,
}

/// One level to print.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Level {
    pub id: InstanceId,
    pub name: String,
    pub sheet: Sheet,
}

/// Everything a printout needs, read from the world once.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Job {
    pub title: String,
    pub drawn_by: String,
    /// As printed in the title block.
    pub date: String,
    pub paper: Paper,
    pub scale: Scale,
    pub dimensions: bool,
    pub schedules: bool,
    pub unit: LengthUnit,
    /// Which way north is on the plan, as a unit direction in its
    /// drawing (y down the page).
    pub north: Vec2,
    pub levels: Vec<Level>,
    pub marks: Vec<Mark>,
    /// The elevations and sections ([`plan_elevations`]).
    pub views: Vec<View>,
    /// Where the sections cut the plans.
    pub cut_lines: Vec<CutLine>,
}

/// The pages of a printout, and the scale they're drawn at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Printed {
    pub pages: Vec<Page>,
    /// Each page's name: its level, or Elevations or Sections.
    pub names: Vec<String>,
    /// The plans' scale.
    pub ratio: u32,
    /// The elevations' and sections' scale.
    pub view_ratio: u32,
    /// False when the scale picked draws the building bigger than the
    /// paper.
    pub fits: bool,
}

impl Printed {
    /// Only the sheets not in `skip`; each keeps its number in the set.
    pub(crate) fn without(&self, skip: &[String]) -> Printed {
        let (pages, names) = self
            .pages
            .iter()
            .zip(&self.names)
            .filter(|(_, name)| !skip.contains(name))
            .map(|(page, name)| (page.clone(), name.clone()))
            .unzip();
        Printed {
            pages,
            names,
            ..self.clone()
        }
    }
}

/// Millimetres round the paper's edge.
const MARGIN: f32 = 10.0;
/// The drawing's title, scale bar and north arrow under it.
const TITLE_BAND: f32 = 20.0;
/// The title block at the foot of the right-hand strip.
const TITLE_BLOCK: f32 = 64.0;
/// The schedule tables' text and rows.
const TABLE_TEXT: f32 = MIN_TEXT;
const TABLE_ROW: f32 = 5.0;
/// Dimension text, a mark's tag.
const DIMENSION_TEXT: f32 = MIN_TEXT;
const TAG_RADIUS: f32 = 3.0;
/// Small notes: level heights, scale bar steps, the title block's
/// labels.
const NOTE_TEXT: f32 = MIN_TEXT;
/// The grey a wall or slab is filled where it's cut, on plans and
/// sections alike.
const POCHE: f32 = 0.45;

impl Job {
    /// The building `plan` belongs to, every level of it, as `settings`
    /// asks; `None` if `plan` isn't in a FloorPlan.
    pub(crate) fn of(
        world: &World,
        assets: &axcenity_assets::Assets,
        plan: InstanceId,
        settings: &PrintSettings,
        shown: LengthUnit,
        date: String,
    ) -> Option<Job> {
        let root = building_of(world, plan)?;
        let ids: Vec<InstanceId> = std::iter::once(root)
            .chain(world.descendants(root))
            .filter(|&id| {
                world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::FloorPlan)
            })
            .collect();
        let several = ids.len() > 1;
        let levels: Vec<Level> = ids
            .iter()
            .filter_map(|&id| {
                let instance = world.get(id)?;
                let mut sheet = Sheet::of(world, id)?;
                // The level below shows on screen to line levels up; on
                // paper each sheet lines up with the others already.
                sheet.below.clear();
                if settings.hide_dimensions {
                    sheet.dimensions.clear();
                }
                // The bottom plan's name is the building's: its level is
                // the ground floor.
                let name = if id != root {
                    instance.name().to_owned()
                } else if several {
                    "Ground Floor".to_owned()
                } else {
                    "Floor Plan".to_owned()
                };
                Some(Level { id, name, sheet })
            })
            .collect();
        let openings: Vec<OpeningTakeoff> = levels
            .iter()
            .filter_map(|level| PlanQuantities::of(world, level.id))
            .flat_map(|quantities| quantities.openings)
            .collect();
        let name = world.get(root).map_or("", |i| i.name()).to_owned();
        let unit = print_unit(shown);
        let north = north_on(world, root);
        let named: Vec<(InstanceId, String)> =
            levels.iter().map(|l| (l.id, l.name.clone())).collect();
        let (views, cut_lines) = if settings.hide_elevations && settings.hide_sections {
            (Vec::new(), Vec::new())
        } else {
            plan_elevations::views(
                world,
                assets,
                root,
                north,
                &named,
                !settings.hide_elevations,
                !settings.hide_sections,
            )
        };
        Some(Job {
            title: if settings.title.trim().is_empty() {
                name
            } else {
                settings.title.trim().to_owned()
            },
            drawn_by: settings.drawn_by.trim().to_owned(),
            date,
            paper: settings.paper(imperial(unit)),
            scale: settings.scale,
            dimensions: !settings.hide_dimensions,
            schedules: !settings.hide_schedules,
            unit,
            north,
            levels,
            marks: marks(&openings),
            views,
            cut_lines,
        })
    }

    fn imperial(&self) -> bool {
        imperial(self.unit)
    }

    /// The pages: one a level, then the elevations and sections two to a
    /// page.
    pub(crate) fn print(&self) -> Printed {
        let layout = Layout::of(self.paper.size());
        let low_high = self
            .levels
            .iter()
            .filter_map(|level| level.sheet.bounds())
            .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)));
        let (mid, span) = match low_high {
            Some((low, high)) => ((low + high) / 2.0, (high - low).max(Vec2::splat(1.0))),
            None => (Vec2::ZERO, Vec2::splat(1.0)),
        };
        // Dimension text stands past its line; tags past the walls.
        let pad = if self.dimensions { 5.0 } else { 3.0 }
            + TAG_RADIUS
            + if self.cut_lines.is_empty() { 0.0 } else { 9.0 };
        let room = (layout.area_high - layout.area_low - Vec2::splat(pad * 2.0)).max(Vec2::ONE);
        // Millimetres on paper a plan unit can be.
        let most = (room.x / span.x).min(room.y / span.y);
        let real = METRES_PER_UNIT as f32 * 1000.0;
        let scales = if self.imperial() {
            &IMPERIAL_SCALES
        } else {
            &METRIC_SCALES
        };
        let ratio = match self.scale {
            Scale::Ratio(ratio) => ratio.max(1),
            Scale::Fit => scales
                .iter()
                .copied()
                .find(|&ratio| real / ratio as f32 <= most)
                .unwrap_or_else(|| {
                    // Bigger than any usual scale fits: the next round one.
                    let needed = (real / most).ceil() as u32;
                    needed.div_ceil(500) * 500
                }),
        };
        let k = real / ratio as f32;
        let mut fits = k <= most * 1.0001;
        let map = Map {
            mid,
            centre: (layout.area_low + layout.area_high) / 2.0,
            k,
        };
        // The views, two to a page, one under the other.
        let (view_ratio, view_fits) = self.view_scale(&layout, scales);
        fits &= view_fits;
        let groups = view_pages(&self.views);
        let count = self.levels.len().max(1) + groups.len();
        let mut names = Vec::new();
        let mut pages: Vec<Page> = self
            .levels
            .iter()
            .enumerate()
            .map(|(index, level)| {
                names.push(level.name.clone());
                self.page(&layout, &map, ratio, level, index, count)
            })
            .collect();
        if pages.is_empty() {
            let mut page = Page::new(layout.size.x, layout.size.y);
            page.frame(layout.border_low, layout.border_high, pen::BORDER);
            pages.push(page);
            names.push("Floor Plan".to_owned());
        }
        let first = pages.len();
        for (offset, (name, views)) in groups.iter().enumerate() {
            pages.push(self.view_page(&layout, view_ratio, name, views, first + offset, count));
            names.push(name.clone());
        }
        Printed {
            pages,
            names,
            ratio,
            view_ratio,
            fits,
        }
    }

    /// The scale every elevation and section is drawn at, and whether
    /// they fit their half of the page at it.
    fn view_scale(&self, layout: &Layout, scales: &[u32]) -> (u32, bool) {
        let real = METRES_PER_UNIT as f32 * 1000.0;
        let room = view_room(layout);
        let most = self
            .views
            .iter()
            .map(|view| {
                let span = (view.high - view.low).max(Vec2::splat(1.0));
                (room.x / span.x).min(room.y / span.y)
            })
            .fold(f32::INFINITY, f32::min);
        if !most.is_finite() {
            return (100, true);
        }
        let ratio = match self.scale {
            Scale::Ratio(ratio) => ratio.max(1),
            Scale::Fit => scales
                .iter()
                .copied()
                .find(|&ratio| real / ratio as f32 <= most)
                .unwrap_or_else(|| ((real / most).ceil() as u32).div_ceil(500) * 500),
        };
        (ratio, real / ratio as f32 <= most * 1.0001)
    }

    /// A page of up to two elevations or sections.
    fn view_page(
        &self,
        layout: &Layout,
        ratio: u32,
        name: &str,
        views: &[&View],
        index: usize,
        count: usize,
    ) -> Page {
        let mut page = Page::new(layout.size.x, layout.size.y);
        let k = METRES_PER_UNIT as f32 * 1000.0 / ratio as f32;
        let height = (layout.area_high.y - layout.area_low.y) / 2.0;
        for (slot, view) in views.iter().enumerate() {
            let top = layout.area_low.y + height * slot as f32;
            draw_view(
                &mut page,
                view,
                Vec2::new(layout.area_low.x, top),
                Vec2::new(layout.strip_left, top + height),
                k,
                ratio,
                self.unit,
                self.imperial(),
            );
        }
        page.frame(layout.border_low, layout.border_high, pen::BORDER);
        page.line(
            Vec2::new(layout.strip_left, layout.border_low.y),
            Vec2::new(layout.strip_left, layout.border_high.y),
            pen::SEEN,
            0.0,
        );
        self.drawing_title(&mut page, layout, k, ratio, name, None);
        self.title_block(&mut page, layout, ratio, name, index, count);
        page.break_lines_behind_text();
        page
    }

    fn page(
        &self,
        layout: &Layout,
        map: &Map,
        ratio: u32,
        level: &Level,
        index: usize,
        count: usize,
    ) -> Page {
        let mut page = Page::new(layout.size.x, layout.size.y);
        // The level first, so the frame and tables lie over anything
        // that spills.
        let sheet = &level.sheet;
        if sheet.bounds().is_some() {
            draw_level(
                &mut page,
                sheet,
                map,
                self.unit,
                self.dimensions,
                &self.marks,
            );
        } else {
            page.text(
                map.centre,
                "Nothing is drawn on this level yet.",
                3.0,
                Align::Centre,
            );
        }
        page.frame(layout.border_low, layout.border_high, pen::BORDER);
        page.line(
            Vec2::new(layout.strip_left, layout.border_low.y),
            Vec2::new(layout.strip_left, layout.border_high.y),
            pen::SEEN,
            0.0,
        );
        if let Some(bounds) = sheet.bounds() {
            for cut in &self.cut_lines {
                draw_cut_line(&mut page, map, cut, bounds);
            }
        }
        self.drawing_title(
            &mut page,
            layout,
            map.k,
            ratio,
            &level.name,
            Some(self.north),
        );
        self.strip(&mut page, layout, ratio, level, index, count);
        page.break_lines_behind_text();
        page
    }

    /// Under the drawing: its name and scale, the scale bar and, for a
    /// plan, the north arrow.
    fn drawing_title(
        &self,
        page: &mut Page,
        layout: &Layout,
        k: f32,
        ratio: u32,
        name: &str,
        north: Option<Vec2>,
    ) {
        let top = layout.area_high.y;
        let left = layout.area_low.x + 5.0;
        page.line(
            Vec2::new(layout.border_low.x, top),
            Vec2::new(layout.strip_left, top),
            pen::SEEN_LIGHT,
            0.0,
        );
        let name = name.to_uppercase();
        page.bold(Vec2::new(left, top + 8.0), name.as_str(), 4.0, Align::Left);
        let title_width = font::width(&name, 4.0, true);
        page.line(
            Vec2::new(left, top + 9.6),
            Vec2::new(left + title_width, top + 9.6),
            pen::SEEN,
            0.0,
        );
        page.text(
            Vec2::new(left, top + 14.5),
            format!("Scale {}", scale_label(ratio, self.imperial())),
            2.6,
            Align::Left,
        );
        let bar_left = left + title_width.max(40.0) + 12.0;
        scale_bar(page, Vec2::new(bar_left, top + 13.5), k, self.imperial());
        if let Some(north) = north {
            north_arrow(
                page,
                Vec2::new(layout.strip_left - 12.0, top + TITLE_BAND / 2.0 + 1.5),
                north,
            );
        }
    }

    /// The right-hand strip: the schedules, then the title block.
    fn strip(
        &self,
        page: &mut Page,
        layout: &Layout,
        ratio: u32,
        level: &Level,
        index: usize,
        count: usize,
    ) {
        let left = layout.strip_left + 4.0;
        let right = layout.border_high.x - 4.0;
        let block_top = layout.border_high.y - TITLE_BLOCK;
        if self.schedules {
            let mut y = layout.border_low.y + 8.0;
            let here: Vec<InstanceId> = level.sheet.gaps.iter().map(|(id, _)| *id).collect();
            let rows: Vec<(&Mark, usize)> = self
                .marks
                .iter()
                .map(|mark| (mark, mark.ids.iter().filter(|id| here.contains(id)).count()))
                .filter(|&(_, n)| n > 0)
                .collect();
            // Room for both tables above the title block, rooms last.
            let room_rows = level.sheet.rooms.len() + 1;
            let rows_fit = ((block_top - y - 26.0) / TABLE_ROW).floor().max(0.0) as usize;
            let opening_rows = rows.len().min(rows_fit.saturating_sub(room_rows.min(4)));
            if !rows.is_empty() {
                y = self.opening_table(page, left, right, y, &rows, opening_rows);
                y += 7.0;
            }
            let left_rows = ((block_top - y - 8.0) / TABLE_ROW).floor().max(0.0) as usize;
            if !level.sheet.rooms.is_empty() && left_rows > 1 {
                self.room_table(page, left, right, y, level, left_rows);
            }
        }
        self.title_block(page, layout, ratio, &level.name, index, count);
    }

    /// The door and window schedule; returns where it ends.
    fn opening_table(
        &self,
        page: &mut Page,
        left: f32,
        right: f32,
        top: f32,
        rows: &[(&Mark, usize)],
        fit: usize,
    ) -> f32 {
        page.bold(
            Vec2::new(left, top),
            "DOOR AND WINDOW SCHEDULE",
            2.8,
            Align::Left,
        );
        let width = right - left;
        // Mark, Type, Width, Height, Sill, No.
        let shares = [0.11, 0.36, 0.15, 0.15, 0.15, 0.08];
        let mut edges = vec![left];
        for share in shares {
            edges.push(edges.last().copied().unwrap_or(left) + share * width);
        }
        let mut y = top + 2.5;
        page.line(Vec2::new(left, y), Vec2::new(right, y), pen::SEEN, 0.0);
        let heads = ["Mark", "Type", "Width", "Height", "Sill", "No."];
        y += TABLE_ROW - 1.2;
        for (i, head) in heads.iter().enumerate() {
            cell(page, &edges, i, y, head, true);
        }
        y += 1.2;
        page.line(
            Vec2::new(left, y),
            Vec2::new(right, y),
            pen::SEEN_LIGHT,
            0.0,
        );
        let shown = if fit < rows.len() {
            fit.saturating_sub(1)
        } else {
            rows.len()
        };
        for &(mark, count) in &rows[..shown] {
            y += TABLE_ROW;
            let sill = if mark.kind == OpeningKind::Window {
                format_length(mark.sill, self.unit)
            } else {
                "–".to_owned()
            };
            let texts = [
                mark.label.clone(),
                mark.kind_text.clone(),
                format_length(mark.width, self.unit),
                format_length(mark.height, self.unit),
                sill,
                count.to_string(),
            ];
            for (i, text) in texts.iter().enumerate() {
                cell(page, &edges, i, y - 1.2, text, false);
            }
            page.line(Vec2::new(left, y), Vec2::new(right, y), pen::FINEST, 0.6);
        }
        if shown < rows.len() {
            y += TABLE_ROW;
            page.push_text(Text {
                at: Vec2::new(left + 1.0, y - 1.2),
                text: format!("and {} more types", rows.len() - shown),
                size: TABLE_TEXT,
                align: Align::Left,
                angle: 0.0,
                bold: false,
                grey: 0.4,
            });
        }
        y
    }

    /// The level's rooms and their areas, with the total.
    fn room_table(
        &self,
        page: &mut Page,
        left: f32,
        right: f32,
        top: f32,
        level: &Level,
        fit: usize,
    ) {
        page.bold(Vec2::new(left, top), "ROOMS", 2.8, Align::Left);
        let mut y = top + 2.5;
        page.line(Vec2::new(left, y), Vec2::new(right, y), pen::SEEN, 0.0);
        let rooms = &level.sheet.rooms;
        let shown = rooms.len().min(fit.saturating_sub(1));
        for room in &rooms[..shown] {
            y += TABLE_ROW;
            let area = format_area(room.area, self.unit);
            let room_for_name = right - left - font::width(&area, TABLE_TEXT, false) - 4.0;
            page.text(
                Vec2::new(left + 1.0, y - 1.2),
                font::fitted(&room.name, TABLE_TEXT, false, room_for_name),
                TABLE_TEXT,
                Align::Left,
            );
            page.text(
                Vec2::new(right - 1.0, y - 1.2),
                area,
                TABLE_TEXT,
                Align::Right,
            );
            page.line(Vec2::new(left, y), Vec2::new(right, y), pen::FINEST, 0.6);
        }
        if shown < rooms.len() {
            y += TABLE_ROW;
            page.push_text(Text {
                at: Vec2::new(left + 1.0, y - 1.2),
                text: format!("and {} more rooms", rooms.len() - shown),
                size: TABLE_TEXT,
                align: Align::Left,
                angle: 0.0,
                bold: false,
                grey: 0.4,
            });
        }
        y += TABLE_ROW;
        let total: f64 = rooms.iter().map(|room| room.area).sum();
        page.bold(
            Vec2::new(left + 1.0, y - 1.2),
            "Total",
            TABLE_TEXT,
            Align::Left,
        );
        page.bold(
            Vec2::new(right - 1.0, y - 1.2),
            format_area(total, self.unit),
            TABLE_TEXT,
            Align::Right,
        );
        page.line(
            Vec2::new(left, y + 0.6),
            Vec2::new(right, y + 0.6),
            pen::SEEN,
            0.0,
        );
    }

    /// The building, level, scale, paper, who drew it, when and which
    /// sheet, in boxes at the foot of the strip.
    fn title_block(
        &self,
        page: &mut Page,
        layout: &Layout,
        ratio: u32,
        name: &str,
        index: usize,
        count: usize,
    ) {
        let left = layout.strip_left;
        let right = layout.border_high.x;
        let top = layout.border_high.y - TITLE_BLOCK;
        let pad = 3.0;
        page.line(
            Vec2::new(left, top),
            Vec2::new(right, top),
            pen::BORDER,
            0.0,
        );
        let width = right - left - pad * 2.0;
        let title = if self.title.is_empty() {
            "Untitled building".to_owned()
        } else {
            self.title.clone()
        };
        page.bold(
            Vec2::new(left + pad, top + 8.0),
            font::fitted(&title, 4.5, true, width),
            4.5,
            Align::Left,
        );
        page.text(
            Vec2::new(left + pad, top + 14.0),
            font::fitted(name, 3.0, false, width),
            3.0,
            Align::Left,
        );
        // Three rows of two boxes, a label over each value.
        let middle = (left + right) / 2.0;
        let rows = [
            [
                ("Scale", scale_label(ratio, self.imperial())),
                ("Paper", self.paper.label().to_owned()),
            ],
            [
                ("Drawn by", self.drawn_by.clone()),
                ("Date", self.date.clone()),
            ],
            [
                ("Sheet", format!("A-{}", 101 + index)),
                ("Page", format!("{} of {count}", index + 1)),
            ],
        ];
        let mut y = top + 18.0;
        for row in rows {
            page.line(
                Vec2::new(left, y),
                Vec2::new(right, y),
                pen::SEEN_LIGHT,
                0.0,
            );
            for (column, (label, value)) in row.iter().enumerate() {
                let x = if column == 0 { left } else { middle } + pad;
                page.push_text(Text {
                    at: Vec2::new(x, y + 3.4),
                    text: label.to_string(),
                    size: NOTE_TEXT,
                    align: Align::Left,
                    angle: 0.0,
                    bold: false,
                    grey: 0.4,
                });
                page.text(
                    Vec2::new(x, y + 9.0),
                    font::fitted(value, 3.0, false, middle - left - pad * 2.0),
                    3.0,
                    Align::Left,
                );
            }
            y += 12.0;
        }
        page.line(
            Vec2::new(middle, top + 18.0),
            Vec2::new(middle, y),
            pen::SEEN_LIGHT,
            0.0,
        );
        page.line(
            Vec2::new(left, y),
            Vec2::new(right, y),
            pen::SEEN_LIGHT,
            0.0,
        );
        page.push_text(Text {
            at: Vec2::new(right - pad, layout.border_high.y - 2.0),
            text: "Drawn with Axcenity Engine".into(),
            size: MIN_TEXT,
            align: Align::Right,
            angle: 0.0,
            bold: false,
            grey: 0.55,
        });
    }

    /// The PDF of every page.
    pub(crate) fn pdf(&self, printed: &Printed, created: String) -> Vec<u8> {
        sheets::pdf::write(
            &printed.pages,
            &sheets::pdf::Info {
                title: self.title.clone(),
                author: self.drawn_by.clone(),
                created,
            },
        )
    }

    /// An SVG for each page, with the page's name.
    pub(crate) fn svgs(&self, printed: &Printed) -> Vec<(String, String)> {
        printed
            .names
            .iter()
            .zip(&printed.pages)
            .map(|(name, page)| {
                let title = format!("{} – {name}", self.title);
                (name.clone(), sheets::svg::write(page, &title))
            })
            .collect()
    }
}

/// Where things go on the paper, in millimetres.
struct Layout {
    size: Vec2,
    border_low: Vec2,
    border_high: Vec2,
    /// The right-hand strip's left edge.
    strip_left: f32,
    /// The room the drawing has.
    area_low: Vec2,
    area_high: Vec2,
}

impl Layout {
    fn of(size: Vec2) -> Layout {
        let border_low = Vec2::splat(MARGIN);
        let border_high = size - Vec2::splat(MARGIN);
        let strip = (size.x * 0.2).clamp(72.0, 96.0);
        let strip_left = border_high.x - strip;
        Layout {
            size,
            border_low,
            border_high,
            strip_left,
            area_low: border_low,
            area_high: Vec2::new(strip_left, border_high.y - TITLE_BAND),
        }
    }
}

/// From the plan to the paper: plan point `mid` at `centre`, `k`
/// millimetres a plan unit.
#[derive(Clone, Copy, Debug)]
struct Map {
    mid: Vec2,
    centre: Vec2,
    k: f32,
}

impl Map {
    fn at(&self, p: Vec2) -> Vec2 {
        self.centre + (p - self.mid) * self.k
    }
}

/// The FloorPlan at the bottom of the building `id` is in.
fn building_of(world: &World, id: InstanceId) -> Option<InstanceId> {
    let mut root = axcenity_procedural::floor_plan::plan_of(world, id)?;
    while let Some(below) = world
        .get(root)
        .and_then(|i| i.parent())
        .filter(|&p| world.get(p).map(|p| p.class()) == Some(ClassName::FloorPlan))
    {
        root = below;
    }
    Some(root)
}

/// The building to print when nothing in one is selected: the first
/// floor plan in the world.
pub(crate) fn first_building(world: &World) -> Option<InstanceId> {
    world
        .descendants(world.workspace())
        .into_iter()
        .find(|&id| {
            world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::FloorPlan)
        })
        .and_then(|id| building_of(world, id))
}

/// North as a direction in `plan`'s drawing: Lighting's NorthOffset
/// turned into the plan's own turn.
fn north_on(world: &World, plan: InstanceId) -> Vec2 {
    let offset = world
        .service(ClassName::Lighting)
        .and_then(|id| world.get(id))
        .map_or(0.0, |lighting| {
            axcenity_core::sun::lighting_place(lighting).north_offset
        });
    let angle = offset.to_radians() as f32;
    let north = axcenity_render::glam::Vec3::new(angle.sin(), 0.0, -angle.cos());
    let Some(read) = Plan::of(world, plan) else {
        return Vec2::NEG_Y;
    };
    let origin = read.settings.origin;
    let on_plan = read.to_plan(origin + north) - read.to_plan(origin);
    on_plan.try_normalize().unwrap_or(Vec2::NEG_Y)
}

/// Alike doors, windows and openings counted together and marked D1,
/// D2…, W1…, O1…, doors first, each by preset and size.
pub(crate) fn marks(openings: &[OpeningTakeoff]) -> Vec<Mark> {
    let rank = |kind: OpeningKind| match kind {
        OpeningKind::Door => 0,
        OpeningKind::Window => 1,
        OpeningKind::Opening => 2,
    };
    let close = |a: f64, b: f64| (a - b).abs() < 1e-3;
    let mut sorted: Vec<&OpeningTakeoff> = openings.iter().collect();
    sorted.sort_by(|a, b| {
        rank(a.kind)
            .cmp(&rank(b.kind))
            .then_with(|| a.preset.cmp(&b.preset))
            .then_with(|| a.width.total_cmp(&b.width))
            .then_with(|| a.height.total_cmp(&b.height))
            .then_with(|| a.sill.total_cmp(&b.sill))
    });
    let mut groups: Vec<(&OpeningTakeoff, Vec<InstanceId>)> = Vec::new();
    for opening in sorted {
        let same = |(first, _): &&mut (&OpeningTakeoff, Vec<InstanceId>)| {
            first.kind == opening.kind
                && first.preset == opening.preset
                && close(first.width, opening.width)
                && close(first.height, opening.height)
                && close(first.sill, opening.sill)
                && first.leaves == opening.leaves
                && first.operation == opening.operation
        };
        match groups.iter_mut().find(same) {
            Some((_, ids)) => ids.push(opening.id),
            None => groups.push((opening, vec![opening.id])),
        }
    }
    let mut numbers = [0usize; 3];
    groups
        .into_iter()
        .map(|(first, ids)| {
            let n = &mut numbers[rank(first.kind)];
            *n += 1;
            let letter = match first.kind {
                OpeningKind::Door => "D",
                OpeningKind::Window => "W",
                OpeningKind::Opening => "O",
            };
            let preset = if first.preset == "Custom" {
                match first.kind {
                    OpeningKind::Door => "Door",
                    OpeningKind::Window => "Window",
                    OpeningKind::Opening => "Opening",
                }
            } else {
                first.preset.as_str()
            };
            let kind_text = if first.operation.is_empty()
                || preset
                    .to_lowercase()
                    .contains(&first.operation.to_lowercase())
            {
                preset.to_owned()
            } else {
                format!("{preset}, {}", first.operation.to_lowercase())
            };
            Mark {
                label: format!("{letter}{n}"),
                kind: first.kind,
                kind_text,
                width: first.width,
                height: first.height,
                sill: first.sill,
                ids,
            }
        })
        .collect()
}

/// A schedule cell: column `i` between `edges`, on baseline `y`.
fn cell(page: &mut Page, edges: &[f32], i: usize, y: f32, text: &str, bold: bool) {
    let room = edges[i + 1] - edges[i] - 1.5;
    page.push_text(Text {
        at: Vec2::new(edges[i] + 0.8, y),
        text: font::fitted(text, TABLE_TEXT, bold, room),
        size: TABLE_TEXT,
        align: Align::Left,
        angle: 0.0,
        bold,
        grey: 0.0,
    });
}

/// The level's drawing: walls cut through, doors, windows, stairs, the
/// dimensions, room names and areas, and each opening's tag.
fn draw_level(
    page: &mut Page,
    sheet: &Sheet,
    map: &Map,
    unit: LengthUnit,
    dimensions: bool,
    marks: &[Mark],
) {
    let at = |p: Vec2| map.at(p);
    let k = map.k;
    // Stairs, ramps and the like, under the walls.
    for shape in &sheet.shapes {
        let points: Vec<Vec2> = shape.corners.iter().map(|&p| at(p)).collect();
        let (width, dash) = if shape.ink == Ink::Above {
            (pen::FINE, Some([1.5, 1.0]))
        } else {
            (pen::SEEN_LIGHT, None)
        };
        page.polyline(points, true, width, 0.0, dash);
    }
    // Walls, cut through: a heavy outline round grey. Every piece's
    // outline goes down first at twice the pen, then every fill over
    // them, so the outline's inner half and the seams where pieces meet
    // are covered and only the outer edge shows, at the cut pen.
    let walls: Vec<Vec<Vec2>> = sheet
        .walls
        .iter()
        .map(|(_, corners)| corners.iter().map(|&p| at(p)).collect())
        .collect();
    for points in &walls {
        page.polyline(points.clone(), true, pen::CUT * 2.0, 0.0, None);
    }
    for points in walls {
        page.fill(points.clone(), POCHE);
        page.polyline(points, true, 0.1, POCHE, None);
    }
    // Where doors and windows cut them: paper past the outlines, with
    // the jambs drawn as cut.
    for (_, c) in &sheet.gaps {
        let [a, b, d, e] = c.map(at);
        let grow = (e - a).try_normalize().unwrap_or(Vec2::ZERO) * (pen::CUT + 0.1);
        page.fill(vec![a - grow, b - grow, d + grow, e + grow], 1.0);
        page.line(a, e, pen::CUT, 0.0);
        page.line(b, d, pen::CUT, 0.0);
    }
    for line in &sheet.lines {
        let (a, b) = (at(line.a), at(line.b));
        match line.ink {
            Ink::Leaf => page.line(a, b, pen::SEEN, 0.0),
            Ink::Thin => page.line(a, b, pen::FINE, 0.3),
            Ink::Railing => page.line(a, b, pen::SEEN, 0.0),
            Ink::Above | Ink::Roof => {
                page.polyline(vec![a, b], false, pen::FINE, 0.0, Some([1.5, 1.0]))
            }
        }
    }
    for swing in &sheet.swings {
        let start = swing.from.y.atan2(swing.from.x);
        let mut turn = swing.to.y.atan2(swing.to.x) - start;
        while turn > std::f32::consts::PI {
            turn -= std::f32::consts::TAU;
        }
        while turn < -std::f32::consts::PI {
            turn += std::f32::consts::TAU;
        }
        let points: Vec<Vec2> = (0..=24)
            .map(|i| {
                let angle = start + turn * i as f32 / 24.0;
                at(swing.centre + Vec2::new(angle.cos(), angle.sin()) * swing.radius)
            })
            .collect();
        page.polyline(points, false, pen::FINE, 0.35, None);
    }
    for &(_, centre, radius) in &sheet.circles {
        page.polyline(
            circle(at(centre), radius * k, 24),
            true,
            pen::SEEN,
            0.0,
            None,
        );
    }
    for &(_, foot, top) in &sheet.arrows {
        let (a, b) = (at(foot), at(top));
        page.line(a, b, pen::FINE, 0.0);
        let d = (b - a).try_normalize().unwrap_or(Vec2::X);
        let side = d.perp();
        page.line(b, b - d * 2.2 + side * 1.2, pen::FINE, 0.0);
        page.line(b, b - d * 2.2 - side * 1.2, pen::FINE, 0.0);
        page.fill(circle(a, 0.5, 10), 0.0);
        page.text(
            a - d * 3.4 + Vec2::new(0.0, MIN_TEXT * 0.36),
            "UP",
            MIN_TEXT,
            Align::Centre,
        );
    }
    if dimensions {
        for dimension in &sheet.dimensions {
            draw_dimension(page, map, dimension, unit);
        }
    }
    // Tags on the doors and windows.
    let middle = sheet
        .bounds()
        .map_or(Vec2::ZERO, |(low, high)| (low + high) / 2.0);
    let dimension_room = if dimensions { 2.5 * k } else { f32::INFINITY };
    for (id, c) in &sheet.gaps {
        let Some(mark) = marks.iter().find(|m| m.ids.contains(id)) else {
            continue;
        };
        let centre = (c[0] + c[1] + c[2] + c[3]) / 4.0;
        let across = (c[0] - c[3]).try_normalize().unwrap_or(Vec2::Y);
        let half = c[0].distance(c[3]) / 2.0;
        let outward = if across.dot(centre - middle) >= 0.0 {
            across
        } else {
            -across
        };
        let side = match mark.kind {
            // Doors: away from the side they swing to.
            OpeningKind::Door => sheet
                .swings
                .iter()
                .find(|s| s.id == *id)
                .map_or(-outward, |s| {
                    let swing = s.centre + (s.from + s.to) * 0.5 * s.radius - centre;
                    if swing.dot(across) > 0.0 {
                        -across
                    } else {
                        across
                    }
                }),
            // Windows: outside when the dimensions leave room.
            _ if dimension_room >= 3.0 * TAG_RADIUS + 2.0 => outward,
            _ => -outward,
        };
        // The other side when that one would sit on stairs or a ramp.
        let place = |side: Vec2| at(centre) + side * (half * k + 1.0 + TAG_RADIUS);
        let on_shape = |tag: Vec2| {
            sheet.shapes.iter().any(|shape| {
                let points = shape.corners.iter().map(|&p| at(p));
                let (low, high) = points.fold(
                    (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
                    |(lo, hi), p| (lo.min(p), hi.max(p)),
                );
                tag.cmpge(low - TAG_RADIUS).all() && tag.cmple(high + TAG_RADIUS).all()
            })
        };
        let tag = if on_shape(place(side)) && !on_shape(place(-side)) {
            place(-side)
        } else {
            place(side)
        };
        draw_tag(page, tag, mark);
    }
    // Names and areas over everything.
    for room in &sheet.rooms {
        let centre = at(room.at);
        page.bold(
            centre - Vec2::new(0.0, 0.6),
            room.name.as_str(),
            2.8,
            Align::Centre,
        );
        if room.area > 0.0 {
            page.text(
                centre + Vec2::new(0.0, 3.2),
                format_area(room.area, unit),
                MIN_TEXT,
                Align::Centre,
            );
        }
    }
}

/// The views grouped two to a page, elevations then sections, with each
/// page's name.
fn view_pages(views: &[View]) -> Vec<(String, Vec<&View>)> {
    let mut pages = Vec::new();
    for (kind, name) in [(Kind::Elevation, "Elevations"), (Kind::Section, "Sections")] {
        let of_kind: Vec<&View> = views.iter().filter(|v| v.kind == kind).collect();
        let several = of_kind.len() > 2;
        for (index, pair) in of_kind.chunks(2).enumerate() {
            let name = if several {
                format!("{name} {}", index + 1)
            } else {
                name.to_owned()
            };
            pages.push((name, pair.to_vec()));
        }
    }
    pages
}

/// Millimetres left of a view's half page for the levels' names on its
/// right.
const LEVEL_ROOM: f32 = 34.0;
/// And under it for its title.
const VIEW_TITLE: f32 = 14.0;

/// The room a view has in its half of the page.
fn view_room(layout: &Layout) -> Vec2 {
    let width = layout.strip_left - layout.area_low.x - LEVEL_ROOM - 12.0;
    let height = (layout.area_high.y - layout.area_low.y) / 2.0 - VIEW_TITLE - 8.0;
    Vec2::new(width, height).max(Vec2::ONE)
}

/// An elevation or section in the box `low`..`high`: its faces and edges
/// far to near, a section's cut heavy, the ground, each level's floor
/// with its name and height, and its title and scale under it.
#[allow(clippy::too_many_arguments)]
fn draw_view(
    page: &mut Page,
    view: &View,
    low: Vec2,
    high: Vec2,
    k: f32,
    ratio: u32,
    unit: LengthUnit,
    imperial: bool,
) {
    let region_low = low + Vec2::new(6.0, 6.0);
    let region_high = high - Vec2::new(LEVEL_ROOM, VIEW_TITLE);
    let span = view.high - view.low;
    let left = region_low.x + ((region_high.x - region_low.x) - span.x * k).max(0.0) / 2.0;
    let at = |p: Vec2| {
        Vec2::new(
            left + (p.x - view.low.x) * k,
            region_high.y - (view.high.y - p.y) * k,
        )
    };
    for draw in &view.draws {
        match draw {
            Draw::Face { points, grey } => {
                let points: Vec<Vec2> = points.iter().map(|&p| at(p)).collect();
                page.fill(points.clone(), *grey);
                page.polyline(points, true, FACE_SEAM, *grey, None);
            }
            Draw::Edge { a, b } => page.line(at(*a), at(*b), pen::SEEN_LIGHT, 0.0),
        }
    }
    // A section's cut: grey where it goes through walls and floors,
    // outlined heavy.
    for outline in &view.cut_areas {
        let points: Vec<Vec2> = outline.iter().map(|&p| at(p)).collect();
        page.fill(points.clone(), POCHE);
        page.polyline(points, true, FACE_SEAM, POCHE, None);
    }
    for [a, b] in &view.cuts {
        page.line(at(*a), at(*b), pen::CUT, 0.0);
    }
    let ground = at(Vec2::new(view.low.x, view.ground)).y;
    let (x0, x1) = (at(view.low).x, at(view.high).x);
    page.line(
        Vec2::new(x0 - 6.0, ground),
        Vec2::new(x1 + 6.0, ground),
        pen::CUT,
        0.0,
    );
    // Each level's floor, out to the right, with its name and height,
    // and the top of the building (its ridge) the same way.
    for (name, y) in view.levels.iter().chain(&view.top) {
        let y = at(Vec2::new(view.low.x, *y)).y;
        let end = x1 + LEVEL_ROOM - 4.0;
        page.polyline(
            vec![Vec2::new(x1 + 2.0, y), Vec2::new(end, y)],
            false,
            pen::FINE,
            0.35,
            Some([2.0, 1.0]),
        );
        page.fill(
            vec![
                Vec2::new(end, y),
                Vec2::new(end - 1.2, y - 1.6),
                Vec2::new(end + 1.2, y - 1.6),
            ],
            0.0,
        );
        page.text(
            Vec2::new(end - 1.8, y - 1.4),
            name.as_str(),
            NOTE_TEXT,
            Align::Right,
        );
        let height = datum_text(f64::from((ground - y) / k), unit);
        page.push_text(Text {
            at: Vec2::new(end - 1.8, y + 3.4),
            text: height,
            size: NOTE_TEXT,
            align: Align::Right,
            angle: 0.0,
            bold: false,
            grey: 0.3,
        });
    }
    let title = view.title.to_uppercase();
    let baseline = high.y - 6.5;
    page.bold(
        Vec2::new(low.x + 6.0, baseline),
        title.as_str(),
        3.2,
        Align::Left,
    );
    let width = font::width(&title, 3.2, true);
    page.line(
        Vec2::new(low.x + 6.0, baseline + 1.5),
        Vec2::new(low.x + 6.0 + width, baseline + 1.5),
        pen::SEEN,
        0.0,
    );
    page.text(
        Vec2::new(low.x + 6.0, baseline + 5.2),
        format!("Scale {}", scale_label(ratio, imperial)),
        MIN_TEXT,
        Align::Left,
    );
}

/// Where a section cuts, on a plan: a long dashed line with the
/// section's letter in a circle at each end and an arrow the way it
/// looks.
fn draw_cut_line(page: &mut Page, map: &Map, cut: &CutLine, (low, high): (Vec2, Vec2)) {
    // Out past everything drawn, dimensions too, by 9 mm each end.
    let past = Vec2::splat(9.0 / map.k);
    let (low, high) = (low - past, high + past);
    let (a, b) = if (cut.b - cut.a).x.abs() > (cut.b - cut.a).y.abs() {
        let towards = (cut.b.x - cut.a.x).signum();
        let (from, to) = if towards > 0.0 {
            (low.x, high.x)
        } else {
            (high.x, low.x)
        };
        (Vec2::new(from, cut.a.y), Vec2::new(to, cut.a.y))
    } else {
        let towards = (cut.b.y - cut.a.y).signum();
        let (from, to) = if towards > 0.0 {
            (low.y, high.y)
        } else {
            (high.y, low.y)
        };
        (Vec2::new(cut.a.x, from), Vec2::new(cut.a.x, to))
    };
    let (a, b) = (map.at(a), map.at(b));
    page.polyline(vec![a, b], false, pen::CUT, 0.0, Some([6.0, 1.5]));
    let radius = 3.0;
    let side = cut.look.perp();
    for end in [a, b] {
        let circle_points = circle(end, radius, 24);
        page.fill(circle_points.clone(), 1.0);
        page.polyline(circle_points, true, pen::SEEN, 0.0, None);
        let base = end + cut.look * radius;
        page.fill(
            vec![base + cut.look * 2.6, base + side * 1.6, base - side * 1.6],
            0.0,
        );
        page.bold(
            end + Vec2::new(0.0, 0.95),
            cut.letter.to_string(),
            2.6,
            Align::Centre,
        );
    }
}

/// A mark's tag: a circle for a door, a hexagon for a window, a square
/// for a plain opening, with its mark inside.
fn draw_tag(page: &mut Page, at: Vec2, mark: &Mark) {
    let outline = match mark.kind {
        OpeningKind::Door => circle(at, TAG_RADIUS, 24),
        OpeningKind::Window => (0..6)
            .map(|i| {
                let angle = std::f32::consts::FRAC_PI_3 * i as f32;
                at + Vec2::new(angle.cos(), angle.sin()) * TAG_RADIUS * 1.1
            })
            .collect(),
        OpeningKind::Opening => rectangle(at - TAG_RADIUS * 0.9, at + TAG_RADIUS * 0.9),
    };
    page.fill(outline.clone(), 1.0);
    page.polyline(outline, true, pen::SEEN_LIGHT, 0.0, None);
    let size = MIN_TEXT;
    page.text(
        at + Vec2::new(0.0, size * 0.36),
        mark.label.as_str(),
        size,
        Align::Centre,
    );
}

/// Millimetres between what's measured and the start of its extension
/// line, and how far the extension line runs past the dimension line.
const EXTENSION_GAP: f32 = 1.5;
const EXTENSION_PAST: f32 = 1.5;

/// A dimension: extension lines, the line with a slash at each end, and
/// its length along it, reading left to right or bottom to top.
fn draw_dimension(page: &mut Page, map: &Map, dimension: &Dimension, unit: LengthUnit) {
    let out = dimension.out;
    let k = map.k;
    let (a, b) = (
        dimension.a + out * dimension.offset,
        dimension.b + out * dimension.offset,
    );
    let (pa, pb) = (map.at(a), map.at(b));
    // Extension lines from a gap off the wall to a little past the line.
    for (from, to) in [(dimension.a, a), (dimension.b, b)] {
        page.line(
            map.at(from + out * (EXTENSION_GAP / k)),
            map.at(to + out * (EXTENSION_PAST / k)),
            pen::FINEST,
            0.2,
        );
    }
    page.line(pa, pb, pen::FINE, 0.0);
    let along = (pb - pa).try_normalize().unwrap_or(Vec2::X);
    let tick = (along + along.perp()).normalize() * 0.9;
    for p in [pa, pb] {
        page.line(p - tick, p + tick, pen::SEEN, 0.0);
    }
    let text = format_length(f64::from(dimension.length()), unit);
    let length = pa.distance(pb);
    if font::width(&text, DIMENSION_TEXT, false) + 2.0 > length {
        return;
    }
    let mut angle = along.y.atan2(along.x);
    if angle > std::f32::consts::FRAC_PI_2 - 0.01 {
        angle -= std::f32::consts::PI;
    } else if angle < -std::f32::consts::FRAC_PI_2 - 0.01 {
        angle += std::f32::consts::PI;
    }
    let outward = (map.at(a + out) - pa)
        .try_normalize()
        .unwrap_or(Vec2::NEG_Y);
    // The text's up, on the page.
    let up = Vec2::new(angle.sin(), -angle.cos());
    let middle = (pa + pb) / 2.0;
    // Clear of the line, so breaking lines behind text leaves it whole.
    let baseline = if up.dot(outward) > 0.0 {
        middle + outward * 1.3
    } else {
        middle + outward * (1.3 + DIMENSION_TEXT * 0.74)
    };
    page.push_text(Text {
        at: baseline,
        text,
        size: DIMENSION_TEXT,
        align: Align::Centre,
        angle,
        bold: false,
        grey: 0.0,
    });
}

/// A bar of four steps, black and white, measured in metres or feet.
fn scale_bar(page: &mut Page, start: Vec2, k: f32, imperial: bool) {
    let unit = if imperial {
        LengthUnit::Feet
    } else {
        LengthUnit::Metres
    };
    let per = unit.in_units() as f32 * k;
    let steps: &[f32] = if imperial {
        &[1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 500.0]
    } else {
        &[0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0]
    };
    let step = steps
        .iter()
        .copied()
        .find(|&s| s * per * 4.0 >= 24.0)
        .unwrap_or(steps[steps.len() - 1]);
    let segment = step * per;
    let height = 1.6;
    for i in 0..4 {
        let low = start + Vec2::new(segment * i as f32, -height);
        let high = low + Vec2::new(segment, height);
        if i % 2 == 0 {
            page.fill(rectangle(low, high), 0.0);
        }
    }
    page.polyline(
        rectangle(
            start - Vec2::new(0.0, height),
            start + Vec2::new(segment * 4.0, 0.0),
        ),
        true,
        pen::FINE,
        0.0,
        None,
    );
    let label = |n: f32| -> String {
        let value = f64::from(n) * unit.in_units();
        format_length(value, unit)
    };
    page.text(
        start - Vec2::new(0.0, height + 1.0),
        "0",
        NOTE_TEXT,
        Align::Centre,
    );
    page.text(
        start + Vec2::new(segment * 2.0, -height - 1.0),
        label(step * 2.0),
        NOTE_TEXT,
        Align::Centre,
    );
    page.text(
        start + Vec2::new(segment * 4.0, -height - 1.0),
        label(step * 4.0),
        NOTE_TEXT,
        Align::Centre,
    );
}

/// A north arrow at `at`, pointing `north` on the page.
fn north_arrow(page: &mut Page, at: Vec2, north: Vec2) {
    let radius = 4.6;
    page.polyline(circle(at, radius, 32), true, pen::SEEN_LIGHT, 0.0, None);
    let side = north.perp();
    let tip = at + north * (radius - 0.5);
    let tail = at - north * (radius * 0.6);
    // Half filled, half outlined.
    page.fill(
        vec![tip, tail, at - north * (radius * 0.35) + side * 2.0],
        0.0,
    );
    page.polyline(
        vec![tip, at - north * (radius * 0.35) - side * 2.0, tail],
        false,
        pen::SEEN_LIGHT,
        0.0,
        None,
    );
    let letter = at + north * (radius + 2.4);
    page.bold(letter + Vec2::new(0.0, 0.9), "N", 2.6, Align::Centre);
}

fn circle(at: Vec2, radius: f32, sides: usize) -> Vec<Vec2> {
    (0..sides)
        .map(|i| {
            let angle = std::f32::consts::TAU * i as f32 / sides as f32;
            at + Vec2::new(angle.cos(), angle.sin()) * radius
        })
        .collect()
}

/// Which building the Print Floor Plan window is printing, while it's
/// open.
fn open_id() -> egui::Id {
    egui::Id::new("print floor plan")
}

fn settings_id() -> egui::Id {
    egui::Id::new("print floor plan settings")
}

pub(crate) fn print_settings(ctx: &egui::Context) -> PrintSettings {
    ctx.data_mut(|d| d.get_persisted(settings_id()))
        .unwrap_or_default()
}

fn set_print_settings(ctx: &egui::Context, settings: PrintSettings) {
    ctx.data_mut(|d| d.insert_persisted(settings_id(), settings));
}

/// The window's preview, worked out again only when the world or the
/// settings change.
#[derive(Clone, Default)]
struct Preview {
    key: Option<(u64, InstanceId, PrintSettings, LengthUnit)>,
    job: Option<Job>,
    printed: Option<Printed>,
}

/// Which sheet the print window's picture shows.
fn looked_id() -> egui::Id {
    egui::Id::new("print floor plan looked at")
}

fn preview_id() -> egui::Id {
    egui::Id::new("print floor plan preview")
}

impl EditorApp {
    /// The building File > Export > Print Floor Plan… prints: the one
    /// being edited, else the first in the world.
    pub(crate) fn building_to_print(&self) -> Option<InstanceId> {
        self.floor_plan_editing()
            .and_then(|plan| building_of(&self.world, plan))
            .or_else(|| first_building(&self.world))
    }

    /// Opens the Print Floor Plan window for the building in use.
    pub(crate) fn open_print_window(&mut self, ctx: &egui::Context) {
        match self.building_to_print() {
            Some(plan) => ctx.data_mut(|d| {
                d.insert_temp(open_id(), plan);
            }),
            None => self.toasts.error(tr(
                "There's no floor plan to print. Insert one with Create > Floor Plan.",
            )),
        }
    }

    /// The Print Floor Plan window, while it's open.
    pub(super) fn print_window(&mut self, ctx: &egui::Context) {
        let Some(plan) = ctx.data(|d| d.get_temp::<InstanceId>(open_id())) else {
            return;
        };
        if self.world.get(plan).is_none() {
            ctx.data_mut(|d| d.remove::<InstanceId>(open_id()));
            return;
        }
        let mut settings = print_settings(ctx);
        let unit = print_unit(lengths::shown());
        // Ticking sheets on and off changes what's saved, not the drawing.
        let drawn = PrintSettings {
            skip_sheets: Vec::new(),
            ..settings.clone()
        };
        let key = (self.world.revision_version(), plan, drawn, unit);
        let mut preview: Preview = ctx.data(|d| d.get_temp(preview_id())).unwrap_or_default();
        if preview.key.as_ref() != Some(&key) {
            let job = Job::of(&self.world, &self.assets, plan, &settings, unit, today());
            preview.printed = job.as_ref().map(Job::print);
            preview.job = job;
            preview.key = Some(key);
            ctx.data_mut(|d| d.insert_temp(preview_id(), preview.clone()));
        }
        let palette = theme::palette(ctx);
        let mut open = true;
        let mut save = None;
        widgets::tool_window(icons::PRINTER, tr("Print Floor Plan"))
            .fit(340.0)
            .show(ctx, &mut open, |ui| {
                let (Some(job), Some(printed)) = (&preview.job, &preview.printed) else {
                    return;
                };
                let imperial = imperial(unit);
                egui::Grid::new("print floor plan grid")
                    .num_columns(2)
                    .spacing([theme::space::M, theme::space::S])
                    .show(ui, |ui| {
                        ui.label(tr("Paper"));
                        let paper = settings.paper(imperial);
                        egui::ComboBox::from_id_salt("print paper")
                            .selected_text(paper.label())
                            .show_ui(ui, |ui| {
                                for choice in Paper::ALL {
                                    if ui.selectable_label(choice == paper, choice.label()).clicked() {
                                        settings.paper = Some(choice);
                                    }
                                }
                            })
                            .response
                            .tip("The sheet each level is printed on, laid landscape.");
                        ui.end_row();

                        ui.label(tr("Scale"));
                        let scales = if imperial {
                            IMPERIAL_SCALES
                        } else {
                            METRIC_SCALES
                        };
                        let shown = match settings.scale {
                            Scale::Fit => format!(
                                "Fit ({})",
                                scale_label(printed.ratio, imperial)
                            ),
                            Scale::Ratio(ratio) => scale_label(ratio, imperial),
                        };
                        egui::ComboBox::from_id_salt("print scale")
                            .selected_text(shown)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(settings.scale == Scale::Fit, "Fit the paper")
                                    .clicked()
                                {
                                    settings.scale = Scale::Fit;
                                }
                                for ratio in scales {
                                    let picked = settings.scale == Scale::Ratio(ratio);
                                    if ui
                                        .selectable_label(picked, scale_label(ratio, imperial))
                                        .clicked()
                                    {
                                        settings.scale = Scale::Ratio(ratio);
                                    }
                                }
                            })
                            .response
                            .tip("How big the building is drawn: 1:100 is a hundredth of its real size. Fit the paper picks the most detailed usual scale the building fits at.");
                        ui.end_row();

                        ui.label(tr("Title"));
                        let mut title = settings.title.clone();
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut title)
                                    .hint_text(job.levels.first().map_or("", |_| job.title.as_str()))
                                    .desired_width(180.0),
                            )
                            .tip("The building's name in the title block. Empty: the floor plan's name.")
                            .changed()
                        {
                            settings.title = title;
                        }
                        ui.end_row();

                        ui.label(tr("Drawn by"));
                        ui.add(
                            egui::TextEdit::singleline(&mut settings.drawn_by)
                                .desired_width(180.0),
                        )
                        .tip("Who drew it, in the title block.");
                        ui.end_row();
                    });
                ui.horizontal_wrapped(|ui| {
                    let mut dimensions = !settings.hide_dimensions;
                    if ui
                        .checkbox(&mut dimensions, tr("Dimensions"))
                        .tip("Lengths along the outside faces of the walls and the whole width and depth.")
                        .changed()
                    {
                        settings.hide_dimensions = !dimensions;
                    }
                    let mut schedules = !settings.hide_schedules;
                    if ui
                        .checkbox(&mut schedules, tr("Schedules"))
                        .tip("The door and window schedule and the list of rooms beside the drawing.")
                        .changed()
                    {
                        settings.hide_schedules = !schedules;
                    }
                    let mut elevations = !settings.hide_elevations;
                    if ui
                        .checkbox(&mut elevations, tr("Elevations"))
                        .tip("The building seen straight on from each side, named by the compass, with the ground and each level's floor marked.")
                        .changed()
                    {
                        settings.hide_elevations = !elevations;
                    }
                    let mut sections = !settings.hide_sections;
                    if ui
                        .checkbox(&mut sections, tr("Sections"))
                        .tip("The building cut through the middle both ways (A-A and B-B), the cut drawn heavy and marked on the plans.")
                        .changed()
                    {
                        settings.hide_sections = !sections;
                    }
                });
                ui.add_space(theme::space::S);
                // The whole set, each sheet ticked to print; the picture
                // shows the one picked.
                let total = printed.pages.len();
                let mut looked = ctx
                    .data(|d| d.get_temp::<usize>(looked_id()))
                    .unwrap_or(0)
                    .min(total.saturating_sub(1));
                ui.horizontal(|ui| {
                    ui.strong(tr("Sheets"));
                    let all = printed.names.iter().all(|n| !settings.skip_sheets.contains(n));
                    if ui
                        .add_enabled(!all, egui::Button::new(tr("All")).small())
                        .tip("Print every sheet of the set: each level, the elevations and the sections.")
                        .clicked()
                    {
                        settings.skip_sheets.clear();
                    }
                });
                for (index, name) in printed.names.iter().enumerate() {
                    ui.horizontal(|ui| {
                        let mut on = !settings.skip_sheets.contains(name);
                        if ui
                            .checkbox(&mut on, "")
                            .tip("Print this sheet.")
                            .changed()
                        {
                            if on {
                                settings.skip_sheets.retain(|n| n != name);
                            } else {
                                settings.skip_sheets.push(name.clone());
                            }
                        }
                        if ui
                            .selectable_label(looked == index, format!("A-{}  {name}", 101 + index))
                            .tip("Show this sheet below.")
                            .clicked()
                        {
                            looked = index;
                        }
                    });
                }
                ctx.data_mut(|d| d.insert_temp(looked_id(), looked));
                if let Some(page) = printed.pages.get(looked) {
                    let width = ui.available_width().min(340.0);
                    paint_page(ui, page, width);
                }
                let pages = printed.without(&settings.skip_sheets).pages.len();
                let note = match pages {
                    0 => "No sheets ticked: tick one or more to print.".to_owned(),
                    1 => "One sheet.".to_owned(),
                    _ if pages == total => {
                        format!("The whole set, {pages} sheets: one PDF, or an SVG for each sheet.")
                    }
                    _ => format!("{pages} of {total} sheets: one PDF, or an SVG for each sheet."),
                };
                ui.label(egui::RichText::new(note).small().color(palette.text_weak));
                if !printed.fits {
                    ui.label(
                        egui::RichText::new(tr(
                            "The building is bigger than the paper at this scale. Pick a larger paper or Fit the paper.",
                        ))
                        .small()
                        .color(palette.warning),
                    );
                }
                ui.add_space(theme::space::S);
                ui.add_enabled_ui(pages > 0, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .button(theme::with_icon(icons::FILE_PDF, tr("Save PDF…")))
                            .tip("Every sheet ticked as a page of one PDF, to print or send.")
                            .clicked()
                        {
                            save = Some(false);
                        }
                        if ui
                            .button(theme::with_icon(icons::FILE_SVG, tr("Save SVG…")))
                            .tip("Each sheet ticked as an SVG drawing, to open in a vector drawing program.")
                            .clicked()
                        {
                            save = Some(true);
                        }
                    });
                });
            });
        if settings != print_settings(ctx) {
            set_print_settings(ctx, settings);
        }
        if !open {
            ctx.data_mut(|d| d.remove::<InstanceId>(open_id()));
        }
        if let (Some(svg), Some(job), Some(printed)) = (save, &preview.job, &preview.printed) {
            let printed = printed.without(&print_settings(ctx).skip_sheets);
            self.save_printout(job, &printed, svg);
        }
    }

    /// Asks where, then writes the PDF, or an SVG a level.
    fn save_printout(&mut self, job: &Job, printed: &Printed, svg: bool) {
        let extension = if svg { "svg" } else { "pdf" };
        let name = if job.title.is_empty() {
            "Floor plan".to_owned()
        } else {
            format!("{} floor plan", job.title)
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title(tr("Save the floor plan drawing"))
            .set_file_name(format!("{}.{extension}", safe_file_name(&name)))
            .add_filter(extension.to_uppercase(), &[extension])
            .save_file()
        else {
            return;
        };
        self.write_printout(job, printed, svg, &path);
    }

    /// Writes the printout to `path` (an SVG a level beside it when
    /// there are several), and says how it went.
    pub(crate) fn write_printout(&mut self, job: &Job, printed: &Printed, svg: bool, path: &Path) {
        let files: Vec<(std::path::PathBuf, Vec<u8>)> = if svg {
            let svgs = job.svgs(printed);
            let several = svgs.len() > 1;
            svgs.into_iter()
                .map(|(level, text)| {
                    let file = if several {
                        let stem = path
                            .file_stem()
                            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                        path.with_file_name(format!("{stem} - {}.svg", safe_file_name(&level)))
                    } else {
                        path.to_owned()
                    };
                    (file, text.into_bytes())
                })
                .collect()
        } else {
            vec![(path.to_owned(), job.pdf(printed, created_now()))]
        };
        for (file, bytes) in &files {
            if let Err(err) = std::fs::write(file, bytes) {
                self.output.error(format!(
                    "Could not write the floor plan drawing to {}: {err}",
                    file.display()
                ));
                self.toasts
                    .error(tr("Could not save the drawing. Output says why."));
                return;
            }
            self.output.info(format!(
                "Wrote the floor plan drawing to {}.",
                file.display()
            ));
        }
        self.toasts.success(tr("Saved the floor plan drawing"));
    }
}

/// `name` with the characters file systems refuse taken out.
fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let cleaned = cleaned.trim().trim_end_matches('.').to_owned();
    if cleaned.is_empty() {
        "Floor plan".to_owned()
    } else {
        cleaned
    }
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn created_now() -> String {
    chrono::Local::now().format("%Y%m%d%H%M%S").to_string()
}

/// A page drawn small in the window, as it will print.
fn paint_page(ui: &mut egui::Ui, page: &Page, width: f32) {
    let scale = width / page.size.x;
    let size = egui::vec2(width, page.size.y * scale);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    // The paper is white whatever the editor's theme: it's the drawing,
    // not the editor.
    painter.rect_filled(rect, 2.0, egui::Color32::WHITE);
    let at = |p: Vec2| rect.min + egui::vec2(p.x, p.y) * scale;
    let grey = |g: f32| {
        let level = (g.clamp(0.0, 1.0) * 255.0) as u8;
        egui::Color32::from_gray(level)
    };
    for item in &page.items {
        match item {
            sheets::Item::Fill { points, grey: g } => {
                let mut mesh = egui::Mesh::default();
                let color = grey(*g);
                let base = mesh.vertices.len() as u32;
                for &p in points {
                    mesh.colored_vertex(at(p), color);
                }
                for i in 1..points.len() as u32 - 1 {
                    mesh.add_triangle(base, base + i, base + i + 1);
                }
                painter.add(egui::Shape::mesh(mesh));
            }
            sheets::Item::Stroke {
                points,
                closed,
                width,
                grey: g,
                ..
            } => {
                let points: Vec<egui::Pos2> = points.iter().map(|&p| at(p)).collect();
                let stroke = egui::Stroke::new((width * scale).max(0.5), grey(*g));
                painter.add(if *closed {
                    egui::Shape::closed_line(points, stroke)
                } else {
                    egui::Shape::line(points, stroke)
                });
            }
            sheets::Item::Text(text) => {
                let size = text.size * scale;
                if size < 3.0 {
                    continue;
                }
                let galley = painter.layout_no_wrap(
                    text.text.clone(),
                    egui::FontId::proportional(size * 1.1),
                    grey(text.grey),
                );
                let shift = match text.align {
                    Align::Left => 0.0,
                    Align::Centre => galley.size().x / 2.0,
                    Align::Right => galley.size().x,
                };
                let (sin, cos) = text.angle.sin_cos();
                // From the baseline point to the galley's top left corner.
                let rise = galley.size().y * 0.8;
                let corner =
                    at(text.at) + egui::vec2(-shift * cos + rise * sin, -shift * sin - rise * cos);
                painter.add(
                    egui::epaint::TextShape::new(corner, galley, grey(text.grey))
                        .with_angle(text.angle),
                );
            }
        }
    }
}

/// A level mark's height above the ground floor, as drafting gives
/// datums: "±0" at the ground, else rounded to the centimetre (2 decimals
/// of a metre), or to 2 decimals of a foot or the inch, so the same
/// height reads the same on every sheet however finely it was measured.
pub(super) fn datum_text(height: f64, unit: LengthUnit) -> String {
    let per = unit.in_units();
    let text = match unit {
        LengthUnit::Metres | LengthUnit::Feet | LengthUnit::Units => {
            let shown = height / per;
            if shown.abs() < 0.005 {
                return "±0".to_owned();
            }
            let suffix = match unit {
                LengthUnit::Metres => " m",
                LengthUnit::Feet => "'",
                _ => "",
            };
            format!("{shown:.2}{suffix}")
        }
        LengthUnit::Millimetres | LengthUnit::Centimetres => {
            let cm = LengthUnit::Centimetres.in_units();
            let rounded = (height / cm).round() * cm;
            if rounded.abs() < cm / 2.0 {
                return "±0".to_owned();
            }
            format_length(rounded, unit)
        }
        LengthUnit::Inches | LengthUnit::FeetAndInches => {
            let inch = LengthUnit::Inches.in_units();
            let rounded = (height / inch).round() * inch;
            if rounded.abs() < inch / 2.0 {
                return "±0".to_owned();
            }
            format_length(rounded, unit)
        }
    };
    // Below the ground floor (a basement) it reads -2.40 m.
    if text.starts_with('-') {
        text
    } else {
        format!("+{text}")
    }
}

/// Millimetres: each face of a view is outlined in its own grey this
/// wide, so faces that meet overlap a little. Without it a PDF viewer
/// smooths both edges of a join against the white page and leaves a
/// pale hairline seam, worst on screen at low zoom.
const FACE_SEAM: f32 = 0.25;
