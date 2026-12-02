//! ItemGrid (feature expansion AE-01.2 PR 9): the cells of the
//! ItemContainer a grid shows on this device (`core::items::ItemView`,
//! which `gameplay` keeps), drawn from this device's records, so nothing is
//! added to the tree or sent. Each cell is a `::slot` part holding the
//! record's icon (or its name), its count (`::count`) when more than one,
//! and a durability bar (`::fill`) for an item that has durability. An
//! equipment container's cells are its named slots, an empty one showing
//! its slot's name. A slot's border takes the `--rarity-<rarity>` colour
//! (lower case, such as `--rarity-rare`), else a built-in one for Uncommon,
//! Rare, Epic and Legendary.
//!
//! Cells wrap in rows across the grid's box, inside its `padding`, `gap`
//! apart (the grid's own CSS); a cell is `::slot`'s `width` and `height`.
//! Where each cell is, relative to the grid's box in design pixels, goes
//! in [`UiLayout::item_grids`] for `UiInteraction` to drag items between.

use super::*;
use crate::hud_look as look;
use crate::prompt::text_item;
use crate::style::{PseudoElement, resolve_part_styles};
use crate::widget::{paint_part, px, with_defaults};
use axcenity_core::items::{ItemId, grid_cells};

/// Where an ItemGrid's cells were laid out: each cell's box relative to
/// the grid's top-left corner in design pixels (multiply by the element's
/// `pixels_per_unit` for screen pixels), and the record in it.
#[derive(Clone, Debug, PartialEq)]
pub struct GridCells {
    pub grid: InstanceId,
    pub cells: Vec<(UiRect, Option<ItemId>)>,
}

impl GridCells {
    /// The cell at `point`, relative to the grid's corner in design pixels.
    pub fn cell_at(&self, point: [f32; 2]) -> Option<usize> {
        self.cells
            .iter()
            .position(|(rect, _)| rect.contains(point[0], point[1]))
    }
}

/// Built-in rarity colours, for a rarity with no `--rarity-<name>`.
const RARITIES: [(&str, &str); 4] = [
    ("uncommon", "#22c55e"),
    ("rare", "#3b82f6"),
    ("epic", "#a855f7"),
    ("legendary", "#f59e0b"),
];

fn pixels(styles: &ResolvedStyles, name: &str, default: f32) -> f32 {
    css_length_property(styles, name)
        .unwrap_or(default)
        .max(0.0)
}

/// Lays out (and, unless `pseudo` is unpainted, draws) the ItemGrid `id`
/// in `rect`, over its own box.
#[allow(clippy::too_many_arguments)] // The element's box and how it's drawn.
pub(crate) fn lay_out_item_grid(
    world: &World,
    id: InstanceId,
    rect: UiRect,
    styles: &ResolvedStyles,
    opacity: f32,
    stylesheets: &[Stylesheet],
    pseudo: PseudoClasses<'_>,
    out: &mut UiLayout,
) {
    let store = world.items();
    let Some(container) = store.view().container_of(id) else {
        out.item_grids.push(GridCells {
            grid: id,
            cells: Vec::new(),
        });
        return;
    };
    let slot_styles = with_defaults(
        resolve_part_styles(world, id, stylesheets, pseudo, PseudoElement::Slot),
        &[
            ("width", px(56.0)),
            ("height", px(56.0)),
            ("background-color", "rgba(255, 255, 255, 0.06)".to_owned()),
            ("border", "1px solid rgba(255, 255, 255, 0.16)".to_owned()),
            ("border-radius", px(look::RADIUS)),
            ("color", look::TEXT.to_owned()),
            ("font-family", look::FONT.to_owned()),
        ],
    );
    let size = [
        pixels(&slot_styles, "width", 56.0).max(1.0),
        pixels(&slot_styles, "height", 56.0).max(1.0),
    ];
    let padding = padding_pixels(styles, [0.0; 4], rect.width);
    let gap = pixels(styles, "gap", 6.0);
    let inner_width = (rect.width - padding[1] - padding[3]).max(size[0]);
    let columns = (((inner_width + gap) / (size[0] + gap)).floor() as usize).max(1);
    let cells = grid_cells(world, container);
    let mut laid = GridCells {
        grid: id,
        cells: Vec::with_capacity(cells.len()),
    };
    let paint = !pseudo.unpainted;
    let scale = world.ui_settings().text_scale as f32;
    for (index, cell) in cells.iter().enumerate() {
        let (row, column) = (index / columns, index % columns);
        let local = UiRect {
            x: padding[3] + column as f32 * (size[0] + gap),
            y: padding[0] + row as f32 * (size[1] + gap),
            width: size[0],
            height: size[1],
        };
        laid.cells.push((local, cell.record));
        if !paint {
            continue;
        }
        let slot = UiRect {
            x: rect.x + local.x,
            y: rect.y + local.y,
            ..local
        };
        let record = cell
            .record
            .and_then(|record| store.records(container).iter().find(|r| r.id == record));
        let item_look = record.and_then(|r| store.view().look(&r.item));
        let mut cell_styles = slot_styles.clone();
        if let Some(rarity) = item_look
            .map(|l| l.rarity.trim().to_lowercase())
            .filter(|r| !r.is_empty())
        {
            let variable = format!("--rarity-{rarity}");
            let colour = if cell_styles.variables.contains_key(&variable) {
                Some(format!("var({variable})"))
            } else {
                RARITIES
                    .iter()
                    .find(|(name, _)| *name == rarity)
                    .map(|(_, colour)| (*colour).to_owned())
            };
            if let Some(colour) = colour {
                cell_styles.values.insert("border-color".to_owned(), colour);
            }
        }
        paint_part(slot, &cell_styles, opacity, &mut out.draw_items);
        let inset = slot.width.min(slot.height) * 0.12;
        let inner = UiRect {
            x: slot.x + inset,
            y: slot.y + inset,
            width: (slot.width - inset * 2.0).max(1.0),
            height: (slot.height - inset * 2.0).max(1.0),
        };
        let font_size = pixels(&cell_styles, "font-size", 11.0).max(1.0) * scale;
        let Some(record) = record else {
            // An empty equipment slot shows its name, faintly.
            if let Some(name) = &cell.slot {
                out.draw_items.push(text_item(
                    name.clone(),
                    inner,
                    font_size,
                    &cell_styles,
                    opacity * 0.45,
                    TextAlign::Center,
                ));
            }
            continue;
        };
        let icon = item_look.map_or("", |l| l.icon.trim());
        if icon.is_empty() {
            let name = item_look
                .map(|l| l.name.trim())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| record.item.split(':').next_back().unwrap_or(&record.item));
            out.draw_items.push(text_item(
                name.to_owned(),
                inner,
                font_size,
                &cell_styles,
                opacity,
                TextAlign::Center,
            ));
        } else {
            out.draw_items.push(UiDrawItem::Image(UiImage {
                position: [inner.x, inner.y],
                size: [inner.width, inner.height],
                tint: [1.0, 1.0, 1.0, opacity],
                border_radius: 0.0,
                path: icon.to_owned(),
                texture: None,
                slice: None,
                clip: None,
                rotation_degrees: 0.0,
            }));
        }
        if let (Some(full), Some(now)) = (item_look.and_then(|l| l.durability), record.durability)
            && full > 0.0
        {
            let fill = with_defaults(
                resolve_part_styles(world, id, stylesheets, pseudo, PseudoElement::Fill),
                &[
                    ("background-color", "#22c55e".to_owned()),
                    ("height", px(3.0)),
                ],
            );
            let height = pixels(&fill, "height", 3.0);
            let fraction = (now / full).clamp(0.0, 1.0) as f32;
            let bar = UiRect {
                x: inner.x,
                y: slot.y + slot.height - inset * 0.5 - height,
                width: inner.width * fraction,
                height,
            };
            if bar.width > 0.0 {
                paint_part(bar, &fill, opacity, &mut out.draw_items);
            }
        }
        if record.count > 1 {
            let count = with_defaults(
                resolve_part_styles(world, id, stylesheets, pseudo, PseudoElement::Count),
                &[
                    ("font-weight", "700".to_owned()),
                    ("font-family", look::FONT.to_owned()),
                    (
                        "color",
                        css_property(&cell_styles, "color")
                            .unwrap_or_else(|| look::TEXT.to_owned()),
                    ),
                ],
            );
            let count_size = pixels(&count, "font-size", 12.0).max(1.0) * scale;
            out.draw_items.push(text_item(
                record.count.to_string(),
                UiRect {
                    x: slot.x + 3.0,
                    y: slot.y + slot.height - count_size * 1.35,
                    width: (slot.width - 7.0).max(1.0),
                    height: count_size * 1.3,
                },
                count_size,
                &count,
                opacity,
                TextAlign::Right,
            ));
        }
    }
    out.item_grids.push(laid);
}

/// The item being dragged, drawn at `pointer`: its icon, else its name.
pub(crate) fn drag_ghost(
    world: &World,
    item: ItemId,
    pointer: [f32; 2],
    stylesheets: &[Stylesheet],
    grid: InstanceId,
) -> Vec<UiDrawItem> {
    let store = world.items();
    let Some((_, record)) = store.find(item) else {
        return Vec::new();
    };
    let item_look = store.view().look(&record.item);
    let size = 44.0;
    let rect = UiRect {
        x: pointer[0] - size * 0.5,
        y: pointer[1] - size * 0.5,
        width: size,
        height: size,
    };
    let icon = item_look.map_or("", |l| l.icon.trim());
    if !icon.is_empty() {
        return vec![UiDrawItem::Image(UiImage {
            position: [rect.x, rect.y],
            size: [rect.width, rect.height],
            tint: [1.0, 1.0, 1.0, 0.85],
            border_radius: 0.0,
            path: icon.to_owned(),
            texture: None,
            slice: None,
            clip: None,
            rotation_degrees: 0.0,
        })];
    }
    let styles = with_defaults(
        resolve_part_styles(
            world,
            grid,
            stylesheets,
            PseudoClasses::default(),
            PseudoElement::Slot,
        ),
        &[
            ("background-color", look::SURFACE.to_owned()),
            ("border", look::EDGE.to_owned()),
            ("border-radius", px(look::RADIUS)),
            ("color", look::TEXT.to_owned()),
            ("font-family", look::FONT.to_owned()),
        ],
    );
    let mut items = Vec::new();
    paint_part(rect, &styles, 0.85, &mut items);
    let name = item_look
        .map(|l| l.name.trim())
        .filter(|n| !n.is_empty())
        .unwrap_or(&record.item);
    items.push(text_item(
        name.to_owned(),
        rect,
        11.0,
        &styles,
        0.85,
        TextAlign::Center,
    ));
    items
}
