//! The block editor: snap-together blocks on a canvas, in Axcenity's own
//! look (see "The look" below).
//!
//! On the left are the categories (Events, Control, Motion, ...) and a
//! palette of their blocks, with a search box and each category's Luau
//! blocks folded under "Lua blocks"; on the right, the script's canvas. Drag a block
//! from the palette onto the canvas, or next to a stack, where it snaps
//! into place. Dragging a block takes the blocks under it along, as in
//! Scratch, and dropping blocks on the palette deletes them. Reporters (the
//! round and pointed blocks) drop into slots: a pointed one (true or false)
//! fits any slot, a round one only round slots. Right-click a block to
//! duplicate or delete it, and a value slot to change what kind of value
//! it holds. "View as Lua" shows the Lua the blocks become.
//!
//! Blocks are painted here, piece by piece. egui only fills convex shapes,
//! so a block is filled as convex pieces (rectangles, the rounded tab
//! under it) and then outlined as one path.
//!
//! The look (usability brief §5): a category's colour is one deep hue its
//! white labels read on (`Category::hue`, the kit's `theme::Hue`), with a darker shade of it
//! as the block's edge and the shadow it casts, so stacks read as raised
//! pieces. Labels are Inter Medium. Blocks join with a rounded tab and
//! notch; an event block (a hat) has a flat top with a lighter band and
//! its category's icon, and the category list shows the same icons on
//! rounded swatches. Typed values sit in light rounded fields with dark
//! text, menus in darker ones; values that report are rounded rectangles
//! and true-or-false ones pointed. Sizes keep to a 4-point grid.
//!
//! Where to change behavior:
//! - `Category` (`categories.rs`), `sections` and `reporter_parts` (`sections.rs`) — which pieces a block has
//! - `BlockPainter` — convex fills and the outline path
//! - `palette`, `show`, `show_canvas` and `finish_drag` — dragging, snapping and the toolbar

use axcenity_locale::{tr, tr_args, tr_ctx, tr_key};
use std::collections::BTreeSet;

use axcenity_blocks::{
    Block, BlockKind, BlockScript, BlockShape, Comparison, Expression, LogicOp, MathFunction,
    MathOp, ObjectRef, TableField, VariableDef, clone_identifiers, translate, valid_identifier,
};
use axcenity_core::{ClassName, KeyCode};
use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2, pos2,
    vec2,
};

use crate::lua_syntax;
use crate::theme::{self, icons};

mod canvas;
mod categories;
mod graph;
mod menus;
mod painter;
mod palette;
mod sections;

use canvas::*;
use categories::*;
use menus::*;
use painter::*;
use palette::*;
use sections::*;

pub use graph::show_graph;
#[cfg(test)]
pub(crate) use graph::view_of;

/// An object a block can name: its path below the Workspace, such as
/// `Pad.Chime`, and its class.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectInfo {
    pub path: String,
    pub class: ClassName,
    /// For an Animator, the names its controller has, and for anything
    /// with attributes, their names, to offer in its blocks' menus.
    pub names: Vec<(NameKind, String)>,
}

/// What a name typed into an animation block names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameKind {
    Bool,
    Number,
    Trigger,
    State,
    Event,
    /// A state machine layer (Phase 78).
    Layer,
    /// A child's name, suggested from what's in the object.
    Child,
    /// A BindableEvent's path in ReplicatedStorage, suggested from the
    /// ReplicatedStorage entry of the objects (see [`STORAGE_PATH`]).
    Bindable,
    /// A data table's name, suggested from the same entry.
    DataTable,
    /// A column of a data table, suggested from the same entry.
    Column,
    /// An attribute's name, suggested from the attributes the object has
    /// in the editor.
    Attribute,
    /// One of an object's events, such as `Touched`, suggested from its
    /// class.
    Signal,
}

/// The objects' entry for ReplicatedStorage: the empty path, which no
/// Workspace object has. Its `names` are the BindableEvents in it, and the
/// project's data tables and their columns. It's a service, so object
/// menus leave it out.
pub const STORAGE_PATH: &str = "";

impl NameKind {
    /// What the menu offers for a block with nothing to suggest.
    fn example(self) -> &'static str {
        match self {
            NameKind::Bool => "IsGrounded",
            NameKind::Number => "Speed",
            NameKind::Trigger => "Jump",
            NameKind::State => "Idle",
            NameKind::Event => "Footstep",
            NameKind::Layer => "UpperBody",
            NameKind::Child => "Door",
            NameKind::Bindable => "Scored",
            NameKind::DataTable => "weapons",
            NameKind::Column => "Damage",
            NameKind::Attribute => "Health",
            NameKind::Signal => "Touched",
        }
    }

    fn what(self) -> &'static str {
        match self {
            NameKind::Bool => tr("Bool parameter"),
            NameKind::Number => tr("Number parameter"),
            NameKind::Trigger => tr("Trigger"),
            NameKind::State => tr("state"),
            NameKind::Event => tr("animation event"),
            NameKind::Layer => tr("layer"),
            NameKind::Child => tr("child"),
            NameKind::Bindable => "BindableEvent",
            NameKind::DataTable => tr("data table"),
            NameKind::Column => tr("column"),
            NameKind::Attribute => tr("attribute"),
            NameKind::Signal => tr("event"),
        }
    }
}

/// What the block editor needs besides the script.
pub struct BlockContext<'a> {
    /// Tells this script's canvas (its scroll and zoom) apart from others'.
    pub key: &'a str,
    /// True for a client block script (a LocalScript).
    pub client: bool,
    /// The block a runtime error came from, outlined in red.
    pub highlighted: Option<u64>,
    /// What the blocks' object menus offer.
    pub objects: &'a [ObjectInfo],
}

// Sizes at zoom 1, in points, on a 4-point grid.
const FONT_SIZE: f32 = theme::type_scale::BODY;
const ROW_HEIGHT: f32 = 40.0;
const PAD: f32 = 12.0;
const GAP: f32 = 8.0;
const MIN_WIDTH: f32 = 96.0;
const ARM: f32 = 16.0;
const MOUTH_MIN: f32 = 24.0;
const FOOT: f32 = 20.0;
const CORNER: f32 = 8.0;
const INNER_CORNER: f32 = 4.0;
/// A hat's top band, above its row.
const CAP: f32 = 8.0;
/// A hat's top corners, rounder than a block's.
const HAT_CORNER: f32 = 14.0;
const TAB_LEFT: f32 = 16.0;
const TAB_WIDTH: f32 = 28.0;
const TAB_DEPTH: f32 = 6.0;
/// How far below a block its shadow shows.
const DROP: f32 = 2.0;
const INPUT_HEIGHT: f32 = 24.0;
/// The corners of typed fields, menus and reporters.
const FIELD_CORNER: f32 = 6.0;
const REPORTER_MIN_HEIGHT: f32 = 32.0;
/// How near a dragged stack has to be to a place to snap into it.
const SNAP: f32 = 34.0;
const STACK_GAP: f32 = 32.0;
const CATEGORY_WIDTH: f32 = 74.0;
const PALETTE_WIDTH: f32 = 360.0;
const PALETTE_MIN_WIDTH: f32 = 180.0;
const PALETTE_MAX_WIDTH: f32 = 760.0;
const PALETTE_SPLITTER_WIDTH: f32 = 8.0;
const TOOLBAR_HEIGHT: f32 = 40.0;

/// Typed values: dark ink on a light field, 4.5:1 or more.
const INPUT_TEXT: Color32 = Color32::from_rgb(34, 38, 52);
const INPUT_FIELD: Color32 = Color32::from_rgb(250, 250, 252);
const ERROR_OUTLINE: Color32 = Color32::from_rgb(255, 72, 72);

/// Where a value slot is: the block it's in, then which slot at each level
/// down through the reporters in it.
#[derive(Clone, Debug, PartialEq)]
struct SlotAddress {
    block: u64,
    path: Vec<usize>,
}

impl SlotAddress {
    fn child(&self, index: usize) -> SlotAddress {
        let mut path = self.path.clone();
        path.push(index);
        SlotAddress {
            block: self.block,
            path,
        }
    }

    fn resolve<'a>(&self, script: &'a mut BlockScript) -> Option<&'a mut Expression> {
        let block = script.find_mut(self.block)?;
        let (first, rest) = self.path.split_first()?;
        let mut slot = block.kind.expressions_mut().into_iter().nth(*first)?;
        for &index in rest {
            slot = slot.children_mut().into_iter().nth(index)?;
        }
        Some(slot)
    }
}

/// Where dragged stacks can snap, at the point their top-left corner goes.
type StackSpots = Vec<(Pos2, StackSpot)>;
/// Value slots a dragged reporter can drop into.
type SlotSpots = Vec<(Rect, SlotAddress, SlotKind)>;

/// Somewhere a dragged stack can snap to.
#[derive(Clone, Debug, PartialEq)]
enum StackSpot {
    /// Under this block.
    After { block: u64, last: bool },
    /// At the top of this mouth of a C-shaped block, or under an event.
    Mouth {
        block: u64,
        mouth: usize,
        empty: bool,
    },
    /// Above the loose stack at this index of the script's top level.
    Above(usize),
}

/// What's being dragged.
#[derive(Clone, Debug)]
enum Dragged {
    Stack(Vec<Block>),
    Reporter(Expression),
}

#[derive(Clone, Debug)]
struct Drag {
    item: Dragged,
    /// From the dragged item's top-left corner to the pointer.
    grab: Vec2,
    /// Its size as last drawn, for snapping it above a stack.
    size: Vec2,
}

/// What the editor remembers between frames for one script.
#[derive(Clone, Debug)]
struct State {
    pan: Vec2,
    zoom: f32,
    category: Category,
    /// A category clicked, for the palette to scroll to.
    scroll_to: Option<Category>,
    show_lua: bool,
    drag: Option<Drag>,
    /// The name being typed for a new variable, while the box is open.
    new_variable: Option<String>,
    /// Initial value typed for a new variable (parsed as number, bool, or text).
    new_variable_initial: String,
    /// Whether a new variable is Global / Shared (`_G`) instead of This Script.
    new_variable_global: bool,
    /// Focus the new-variable text box on the frame it opens.
    focus_new_variable: bool,
    /// Variables made with "Make a Variable" that no block uses yet.
    variables: Vec<String>,
    /// Typed in the palette's search box: only matching blocks are shown.
    search: String,
    /// Categories whose "Lua blocks" are opened in the palette.
    luau_open: Vec<Category>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
            category: Category::Events,
            scroll_to: None,
            show_lua: false,
            drag: None,
            new_variable: None,
            new_variable_initial: "0".to_owned(),
            new_variable_global: false,
            focus_new_variable: false,
            variables: Vec::new(),
            search: String::new(),
            luau_open: Vec::new(),
        }
    }
}

/// Something done to a block from its right-click menu.
enum Action {
    Duplicate(u64),
    Delete(u64),
    /// One more of a call's arguments, or a local's values.
    AddInput(u64),
    RemoveInput(u64),
}

/// Every variable the script uses, and those just made, sorted.
fn known_variables(script: &BlockScript, made: &[String]) -> Vec<String> {
    let mut names: BTreeSet<String> = made.iter().cloned().collect();
    for def in &script.variables {
        names.insert(def.name.clone());
    }
    fn visit(expression: &Expression, names: &mut BTreeSet<String>) {
        if let Expression::Variable { name } = expression {
            names.insert(name.clone());
        }
        for child in expression.children() {
            visit(child, names);
        }
    }
    script.for_each_block(&mut |block| {
        if let BlockKind::SetVariable { name, .. }
        | BlockKind::ChangeVariable { name, .. }
        | BlockKind::ListCreate { name, .. } = &block.kind
        {
            names.insert(name.clone());
        }
        for expression in block.kind.expressions() {
            visit(expression, &mut names);
        }
    });
    names.into_iter().collect()
}

/// Draws the block editor for `script`. Returns true if the script changed.
pub fn show(ui: &mut egui::Ui, script: &mut BlockScript, context: BlockContext) -> bool {
    let before = script.clone();
    let state_id = egui::Id::new(("block editor", context.key));
    let mut state: State = ui
        .data_mut(|data| data.get_temp(state_id))
        .unwrap_or_default();
    let variables = known_variables(script, &state.variables);

    let full = ui.available_rect_before_wrap();
    let toolbar = Rect::from_min_size(full.min, vec2(full.width(), TOOLBAR_HEIGHT));
    let body = Rect::from_min_max(pos2(full.left(), toolbar.bottom()), full.max);
    let categories = Rect::from_min_size(body.min, vec2(CATEGORY_WIDTH, body.height()));
    let lua_width = if state.show_lua {
        (body.width() * 0.3).clamp(260.0, 460.0)
    } else {
        0.0
    };
    let palette_width_id = egui::Id::new("block_editor_palette_width");
    let max_palette = PALETTE_MAX_WIDTH
        .min((body.width() - CATEGORY_WIDTH - lua_width - 140.0).max(PALETTE_MIN_WIDTH));
    let mut palette_width = ui
        .data_mut(|data| data.get_persisted::<f32>(palette_width_id))
        .unwrap_or(PALETTE_WIDTH)
        .clamp(PALETTE_MIN_WIDTH, max_palette);
    // Dedicated non-overlapping strip between the palette and the canvas so
    // neither the palette scrollbar nor the canvas steals hover/drag events.
    let splitter_rect = Rect::from_min_max(
        pos2(
            categories.right() + palette_width - PALETTE_SPLITTER_WIDTH,
            body.top(),
        ),
        pos2(categories.right() + palette_width, body.bottom()),
    );
    let splitter = ui
        .interact(
            splitter_rect,
            egui::Id::new(("block palette splitter", context.key)),
            Sense::drag(),
        )
        .on_hover_cursor(CursorIcon::ResizeHorizontal)
        .on_hover_text(tr("Drag to resize the blocks sidebar"));
    if splitter.dragged() {
        palette_width =
            (palette_width + splitter.drag_delta().x).clamp(PALETTE_MIN_WIDTH, max_palette);
        ui.data_mut(|data| data.insert_persisted(palette_width_id, palette_width));
    }
    let splitter_rect = Rect::from_min_max(
        pos2(
            categories.right() + palette_width - PALETTE_SPLITTER_WIDTH,
            body.top(),
        ),
        pos2(categories.right() + palette_width, body.bottom()),
    );
    let palette_rect = Rect::from_min_max(
        pos2(categories.right(), body.top()),
        pos2(splitter_rect.left(), body.bottom()),
    );
    let canvas = Rect::from_min_max(
        pos2(splitter_rect.right(), body.top()),
        pos2(body.right() - lua_width, body.bottom()),
    );
    let lua_rect = Rect::from_min_max(pos2(canvas.right(), body.top()), body.max);

    show_toolbar(ui, toolbar, &mut state, &context, script);
    show_categories(ui, categories, &mut state);
    show_palette(ui, palette_rect, script, &mut state, &context, &variables);
    let (stack_spots, slot_spots) =
        show_canvas(ui, canvas, script, &mut state, &context, &variables);
    // Paint the resize handle between palette and canvas so it is always visible.
    {
        let painter = ui.painter();
        let active = splitter.hovered() || splitter.dragged();
        let bg = if active {
            theme::palette(ui.ctx()).accent.gamma_multiply(0.18)
        } else {
            ui.visuals().faint_bg_color
        };
        painter.rect_filled(splitter_rect, 0, bg);
        let line_color = if active {
            theme::palette(ui.ctx()).accent
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke.color
        };
        painter.vline(
            splitter_rect.right() - 0.5,
            splitter_rect.y_range(),
            Stroke::new(if active { 2.0 } else { 1.0 }, line_color),
        );
        let grip = Rect::from_center_size(splitter_rect.center(), vec2(3.0, 36.0));
        painter.rect_filled(
            grip,
            1.5,
            if active {
                theme::palette(ui.ctx()).accent
            } else {
                ui.visuals().weak_text_color().gamma_multiply(0.55)
            },
        );
    }
    if state.show_lua {
        show_lua(ui, lua_rect, script);
    }
    finish_drag(
        ui,
        &mut state,
        script,
        &context,
        &variables,
        canvas,
        palette_rect.union(categories).union(splitter_rect),
        &stack_spots,
        &slot_spots,
    );
    ui.advance_cursor_after_rect(full);
    ui.data_mut(|data| data.insert_temp(state_id, state));
    *script != before
}

fn show_toolbar(
    ui: &mut egui::Ui,
    rect: Rect,
    state: &mut State,
    context: &BlockContext,
    script: &mut BlockScript,
) {
    ui.painter().rect_filled(rect, 0, ui.visuals().panel_fill);
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        ui.visuals().widgets.noninteractive.bg_stroke,
    );
    let mut bar = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(10.0, 6.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let palette = theme::palette(ui.ctx());
    let (icon, side, color, tip) = if context.client {
        (
            icons::USER,
            tr("Client blocks"),
            palette.success,
            tr(
                "Runs on each player's side, like a ClientScript: it can use the keyboard and UI clicks.",
            ),
        )
    } else {
        (
            icons::CLOUD,
            tr("Server blocks"),
            palette.accent,
            tr(
                "Runs on the server, like a Script. Keyboard and UI click blocks need a client block script.",
            ),
        )
    };
    egui::Frame::new()
        .fill(color.gamma_multiply(0.18))
        .stroke(Stroke::new(1.0_f32, color))
        .corner_radius(10)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(&mut bar, |ui| {
            ui.label(
                egui::RichText::new(theme::with_icon(icon, side))
                    .color(color)
                    .strong(),
            );
        })
        .response
        .on_hover_text(tip);
    // The buttons go on the right first; the hint gets whatever room is left
    // and shortens itself (full text on hover) instead of running under them.
    let narrow = rect.width() < TOOLBAR_WORDS_FROM;
    let worded = |icon: &str, text: &str| {
        if narrow {
            icon.to_owned()
        } else {
            theme::with_icon(icon, text)
        }
    };
    bar.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let lua = egui::Button::new(worded(icons::CODE, tr("View as Lua"))).selected(state.show_lua);
        if ui
            .add(lua)
            .on_hover_text(
                tr("View as Lua: shows the Lua these blocks become. It runs exactly like a typed script."),
            )
            .clicked()
        {
            state.show_lua = !state.show_lua;
        }
        ui.separator();
        if ui
            .button(icons::MAGNIFYING_GLASS_PLUS)
            .on_hover_text(tr("Zoom in"))
            .clicked()
        {
            state.zoom = (state.zoom * 1.2).min(2.0);
        }
        if ui
            .button(format!("{:.0}%", state.zoom * 100.0))
            .on_hover_text(tr("Back to 100%"))
            .clicked()
        {
            state.zoom = 1.0;
        }
        if ui
            .button(icons::MAGNIFYING_GLASS_MINUS)
            .on_hover_text(tr("Zoom out"))
            .clicked()
        {
            state.zoom = (state.zoom / 1.2).max(0.5);
        }
        if ui
            .button(worded(icons::BROOM, tr("Clean up")))
            .on_hover_text(tr("Clean up: lines the scripts up down the left side"))
            .clicked()
        {
            for block in &mut script.blocks {
                block.position = None;
            }
            state.pan = Vec2::ZERO;
        }
        ui.allocate_ui_with_layout(
            ui.available_size(),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.add(egui::Label::new(egui::RichText::new(tr(TOOLBAR_HINT)).weak()).truncate())
                    .on_hover_text(tr(TOOLBAR_HINT));
            },
        );
    });
}

/// What the Blocks toolbar says between the side chip and its buttons.
pub(crate) const TOOLBAR_HINT: &str =
    tr_key("Drag blocks onto the canvas. Drop them back on the palette to delete.");

/// Below this width the toolbar's buttons show only their icons.
const TOOLBAR_WORDS_FROM: f32 = 560.0;

fn show_categories(ui: &mut egui::Ui, rect: Rect, state: &mut State) {
    let visuals = ui.visuals().clone();
    ui.painter().rect_filled(rect, 0, visuals.panel_fill);
    ui.painter().vline(
        rect.right() - 0.5,
        rect.y_range(),
        visuals.widgets.noninteractive.bg_stroke,
    );
    let mut rail = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    rail.set_clip_rect(rect);
    egui::ScrollArea::vertical()
        .id_salt("block category rail")
        .auto_shrink(false)
        .show(&mut rail, |ui| {
            ui.add_space(6.0);
            for category in Category::ALL {
                let (item, response) =
                    ui.allocate_exact_size(vec2(rect.width(), 52.0), Sense::click());
                crate::widgets::describe(
                    &response,
                    egui::WidgetType::SelectableLabel,
                    Some(category == state.category && state.search.is_empty()),
                    category.name(),
                );
                let response = response
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(category.name());
                if category == state.category && state.search.is_empty() {
                    ui.painter().rect_filled(
                        item.shrink(3.0),
                        6,
                        visuals.selection.bg_fill.gamma_multiply(0.4),
                    );
                } else if response.hovered() {
                    ui.painter().rect_filled(
                        item.shrink(3.0),
                        6,
                        visuals.widgets.hovered.weak_bg_fill,
                    );
                }
                let palette = theme::palette(ui.ctx());
                let swatch = Rect::from_center_size(
                    pos2(item.center().x, item.top() + 18.0),
                    vec2(26.0, 26.0),
                );
                ui.painter().rect_filled(
                    swatch.translate(vec2(0.0, DROP)),
                    8,
                    category.edge(&palette),
                );
                ui.painter().rect_filled(swatch, 8, category.fill(&palette));
                ui.painter().text(
                    swatch.center(),
                    egui::Align2::CENTER_CENTER,
                    category.icon(),
                    FontId::proportional(theme::size::ICON_MEDIUM),
                    Color32::WHITE,
                );
                ui.painter().text(
                    pos2(item.center().x, item.top() + 41.0),
                    egui::Align2::CENTER_CENTER,
                    category.short_name(),
                    FontId::new(theme::type_scale::CAPTION, theme::medium_family()),
                    visuals.text_color(),
                );
                if response.clicked() {
                    state.category = category;
                    state.scroll_to = Some(category);
                    state.search.clear();
                }
            }
            ui.add_space(6.0);
        });
}

#[cfg(test)]
mod tests;
