//! The Floor Plan panel's Roof step: the pieces on a roof's downspouts
//! (Paul 2026-12-25, "Where were my gutter ornaments"), picked from
//! pictures beside the gutter choices. A head where each downspout's run
//! down the wall starts (none, the built-in plain one, or a head model)
//! and the straps holding it to the wall (plain bands or a strap model),
//! as one style for the whole roof; a downspout placed by hand that's
//! selected can have a head of its own.
//!
//! The models come from the project and from its asset libraries
//! (Settings ▸ Asset libraries): any model in a folder named for gutters
//! or downspouts, a head by a name with "head", "hopper" or "scupper" in
//! it, a strap by one with "strap" or "clamp". Picking a library's model
//! copies it into the project first. With no library connected and no
//! such model in the project, the row says where they come from and
//! offers to connect one.

use axcenity_core::{EnumItem, Value};
use axcenity_procedural::floor_plan::{DownspoutHead, GutterLayout, Roof};
use egui::{Color32, Painter, Rect, Stroke, pos2};

use super::option_pictures::{CARD_WIDTH, PICTURE, card, fit};
use super::*;
use crate::asset_browser::AssetKind;
use crate::widgets::Tip;

/// What a model in the project or a library is, as a downspout piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PieceKind {
    Head,
    Strap,
}

/// Which kind of downspout piece the model at `path` is, if it's one: in
/// a folder named for gutters or downspouts, by its file's name.
pub(super) fn piece_kind(path: &str) -> Option<PieceKind> {
    let path = path.to_lowercase();
    let (folder, file) = path.rsplit_once('/').unwrap_or(("", &path));
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let in_gutters = folder
        .split('/')
        .any(|part| part.contains("gutter") || part.contains("downspout"));
    let has = |words: &[&str]| words.iter().any(|word| stem.contains(word));
    if has(&["hopper"]) || (in_gutters && has(&["head", "scupper"])) {
        Some(PieceKind::Head)
    } else if in_gutters && has(&["strap", "clamp"]) {
        Some(PieceKind::Strap)
    } else {
        None
    }
}

/// A model's name for its card: its file's name, words split where a
/// capital starts one ("OrnateHopperHead" is "Ornate Hopper Head").
pub(super) fn card_name(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let mut name = String::new();
    let mut last: Option<char> = None;
    for c in stem.chars() {
        let c = if c == '_' || c == '-' { ' ' } else { c };
        if c.is_uppercase() && last.is_some_and(|l| l.is_lowercase() || l.is_ascii_digit()) {
            name.push(' ');
        }
        name.push(c);
        last = Some(c);
    }
    name
}

/// A head picked on a card.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum HeadPick {
    /// A downspout placed by hand: its roof's head.
    AsRoof,
    None,
    Plain,
    Model(String),
}

/// What the downspout pieces' rows asked for.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum PieceAsk {
    /// The roof's head for all its downspouts.
    RoofHead(HeadPick),
    /// The roof's strap model (`None` for plain bands).
    Strap(Option<String>),
    /// The selected downspouts' own head.
    SpoutHead(Vec<InstanceId>, HeadPick),
    /// Open Settings ▸ Asset libraries to connect one.
    ConnectLibrary,
}

/// What the downspout pieces' rows read: the Assets panel's lists (and
/// its pictures), the world and the selection.
pub(super) struct Pieces<'a> {
    pub browser: &'a mut crate::asset_browser::AssetBrowser,
    pub world: &'a World,
    pub selection: &'a [InstanceId],
}

impl Pieces<'_> {
    /// The Roof step's downspout pieces rows for `roof`: what was picked.
    pub(super) fn rows(&mut self, ui: &mut egui::Ui, roof: &Roof) -> Option<PieceAsk> {
        if !roof.gutters && roof.parapet <= 0.0 {
            return None;
        }
        let (heads, straps) = self.gutter_piece_models();
        let mut ask = None;
        let current = match &roof.downspouts.head {
            DownspoutHead::None => HeadPick::None,
            DownspoutHead::Plain => HeadPick::Plain,
            DownspoutHead::Model(piece) => HeadPick::Model(piece.model.clone()),
        };
        ui.label("Downspout heads");
        ui.horizontal_wrapped(|ui| {
            if let Some(pick) = self.head_cards(ui, &heads, &current, false) {
                ask = Some(PieceAsk::RoofHead(pick));
            }
        });
        if !straps.is_empty() {
            let strap = roof
                .downspouts
                .strap
                .as_ref()
                .map(|piece| piece.model.clone());
            ui.label("Downspout straps");
            ui.horizontal_wrapped(|ui| {
                if card(
                    ui,
                    strap.is_none(),
                    "Plain Bands",
                    PICTURE,
                    CARD_WIDTH,
                    |p, r, _| draw_strap(p, r),
                )
                .tip("A plain painted band round the pipe, screwed to the wall either side.")
                .clicked()
                    && strap.is_some()
                {
                    ask = Some(PieceAsk::Strap(None));
                }
                for path in &straps {
                    let on = strap.as_deref() == Some(path.as_str());
                    if self.model_card(ui, path, on).clicked() && !on {
                        ask = Some(PieceAsk::Strap(Some(path.clone())));
                    }
                }
            });
        }
        if heads.is_empty()
            && straps.is_empty()
            && let Some(connect) = self.no_pieces_note(ui)
        {
            ask = Some(connect);
        }
        // A downspout placed by hand that's selected: its own head.
        if roof.gutter_layout == GutterLayout::ByHand {
            let spouts: Vec<InstanceId> = self
                .selection
                .iter()
                .copied()
                .filter(|&id| {
                    self.world
                        .get(id)
                        .is_some_and(|i| i.class() == ClassName::PlanDownspout)
                })
                .collect();
            if let Some(&first) = spouts.first() {
                let own = self.world.get(first).map_or(HeadPick::AsRoof, own_pick);
                let title = if spouts.len() == 1 {
                    "This downspout's head".to_owned()
                } else {
                    format!("These {} downspouts' heads", spouts.len())
                };
                ui.label(title);
                ui.horizontal_wrapped(|ui| {
                    if let Some(pick) = self.head_cards(ui, &heads, &own, true) {
                        ask = Some(PieceAsk::SpoutHead(spouts.clone(), pick));
                    }
                });
            }
        }
        ask
    }

    /// The head models and strap models in the project and its asset
    /// libraries, each list in path order.
    fn gutter_piece_models(&self) -> (Vec<String>, Vec<String>) {
        let mut heads = Vec::new();
        let mut straps = Vec::new();
        for entry in self.browser.listed() {
            if entry.kind != AssetKind::Model {
                continue;
            }
            match piece_kind(&entry.path) {
                Some(PieceKind::Head) => heads.push(entry.path.clone()),
                Some(PieceKind::Strap) => straps.push(entry.path.clone()),
                None => {}
            }
        }
        for list in [&mut heads, &mut straps] {
            list.sort();
            list.dedup();
        }
        (heads, straps)
    }

    /// A row of head cards: (As Roof,) None, Plain and each head model,
    /// `current` lit. What was picked, if it changed.
    fn head_cards(
        &mut self,
        ui: &mut egui::Ui,
        heads: &[String],
        current: &HeadPick,
        own: bool,
    ) -> Option<HeadPick> {
        let mut picked = None;
        let mut offer = |pick: HeadPick, response: egui::Response| {
            if response.clicked() && *current != pick {
                picked = Some(pick);
            }
        };
        if own {
            let response = card(
                ui,
                *current == HeadPick::AsRoof,
                "As Roof",
                PICTURE,
                CARD_WIDTH,
                draw_as_roof,
            )
            .tip("The head the roof gives all its downspouts.");
            offer(HeadPick::AsRoof, response);
        }
        let response = card(ui, *current == HeadPick::None, "None", PICTURE, CARD_WIDTH, |p, r, _| {
            draw_pipe(p, r)
        })
        .tip("No head: the pipe runs straight on down from the gutter's outlet. A parapet's scupper still spills into a plain head.");
        offer(HeadPick::None, response);
        let response = card(ui, *current == HeadPick::Plain, "Plain Head", PICTURE, CARD_WIDTH, |p, r, _| {
            draw_plain_head(p, r)
        })
        .tip("A plain sheet-metal hopper head at the top of each downspout's run down the wall, catching what comes down from the gutter, in the gutters' colour.");
        offer(HeadPick::Plain, response);
        for path in heads {
            let on = *current == HeadPick::Model(path.clone());
            let response = self.model_card(ui, path, on);
            offer(HeadPick::Model(path.clone()), response);
        }
        picked
    }

    /// A model's card: its picture as it looks once drawn, its name.
    fn model_card(&mut self, ui: &mut egui::Ui, path: &str, on: bool) -> egui::Response {
        let picture = self.browser.model_picture(ui.ctx(), path);
        let name = card_name(path);
        let library = self.browser.library_of(path).map(str::to_owned);
        let response = card(
            ui,
            on,
            &name,
            PICTURE,
            CARD_WIDTH,
            |painter, rect, _| match &picture {
                Some(texture) => {
                    let size = texture.size_vec2();
                    let shown = fit(rect, size.x, size.y, false);
                    painter.image(
                        texture.id(),
                        shown,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                None => {
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        icons::CUBE,
                        egui::FontId::proportional(theme::size::ICON_XL),
                        super::option_pictures::ARROW,
                    );
                }
            },
        );
        match library {
            Some(library) => response.tip(format!(
                "{path}\nFrom the asset library {library}: picking it copies it into this project."
            )),
            None => response.tip(path),
        }
    }

    /// Where gutter piece models come from, when none are to be had: an
    /// asset library to connect, or a folder to put them in. Whether the
    /// person asked to connect one.
    fn no_pieces_note(&self, ui: &mut egui::Ui) -> Option<PieceAsk> {
        let mut ask = None;
        if self.browser.library_folders().next().is_none() {
            ui.horizontal_wrapped(|ui| {
                ui.weak("Head and strap models come from an asset library, and none is connected.");
                if ui
                    .button(theme::with_icon(icons::BOOKS, "Connect an Asset Library"))
                    .tip("Opens Settings ▸ Asset libraries, where you paste the address of a Git repository of assets, such as your own architecture pieces. Its gutter pieces then show here.")
                    .clicked()
                {
                    ask = Some(PieceAsk::ConnectLibrary);
                }
            });
        } else {
            ui.weak("No head or strap models in this project or its asset libraries: put them in a folder named gutters (a head's name with Head or Hopper in it, a strap's with Strap).");
        }
        ask
    }
}

impl EditorApp {
    /// Does what the downspout pieces' rows asked for, on `roof`.
    pub(super) fn do_piece_ask(&mut self, roof: InstanceId, ask: PieceAsk) {
        if self.playing() {
            return;
        }
        if let PieceAsk::ConnectLibrary = ask {
            self.settings.open = true;
            self.settings.page = super::settings::SettingsPage::Libraries;
            return;
        }
        // A library's model is copied into the project before it's used.
        let model = match &ask {
            PieceAsk::RoofHead(HeadPick::Model(path))
            | PieceAsk::SpoutHead(_, HeadPick::Model(path))
            | PieceAsk::Strap(Some(path)) => Some(path.clone()),
            _ => None,
        };
        if let Some(path) = &model
            && !self.use_global_asset(path)
        {
            return;
        }
        let name = |id: InstanceId, world: &World| {
            world.get(id).map_or(String::new(), |i| i.name().to_owned())
        };
        let (field, label, edits) = match ask {
            PieceAsk::RoofHead(pick) => {
                let (head, model) = match pick {
                    HeadPick::Model(path) => (None, path),
                    HeadPick::Plain => (Some("Plain"), String::new()),
                    _ => (Some("None"), String::new()),
                };
                let mut edits = vec![Edit::Property("DownspoutHeadModel", Value::String(model))];
                if let Some(head) = head {
                    edits.push(Edit::Property(
                        "DownspoutHead",
                        enum_value("PlanRoofDownspoutHead", head),
                    ));
                }
                (
                    "DownspoutHead",
                    format!("Downspout Heads on {}", name(roof, &self.world)),
                    vec![(roof, edits)],
                )
            }
            PieceAsk::Strap(model) => (
                "DownspoutStrapModel",
                format!("Downspout Straps on {}", name(roof, &self.world)),
                vec![(
                    roof,
                    vec![Edit::Property(
                        "DownspoutStrapModel",
                        Value::String(model.unwrap_or_default()),
                    )],
                )],
            ),
            PieceAsk::SpoutHead(spouts, pick) => {
                let (head, model) = match pick {
                    HeadPick::AsRoof => ("AsRoof", String::new()),
                    HeadPick::None => ("None", String::new()),
                    HeadPick::Plain => ("Plain", String::new()),
                    HeadPick::Model(path) => ("AsRoof", path),
                };
                let edits = vec![
                    Edit::Property("Head", enum_value("PlanDownspoutHead", head)),
                    Edit::Property("HeadModel", Value::String(model)),
                ];
                let label = if spouts.len() == 1 {
                    format!("Head of {}", name(spouts[0], &self.world))
                } else {
                    format!("Heads of {} Downspouts", spouts.len())
                };
                (
                    "Head",
                    label,
                    spouts.into_iter().map(|id| (id, edits.clone())).collect(),
                )
            }
            PieceAsk::ConnectLibrary => return,
        };
        self.change_many(Field::Property(field), label, edits);
        self.generate_frame();
    }
}

/// A selected PlanDownspout's own head, as a card shows it.
fn own_pick(spout: &axcenity_core::Instance) -> HeadPick {
    if let Some(Value::String(path)) = spout.property("HeadModel")
        && !path.trim().is_empty()
    {
        return HeadPick::Model(path.trim().to_owned());
    }
    match spout.property("Head") {
        Some(Value::EnumItem(e)) if e.item == "None" => HeadPick::None,
        Some(Value::EnumItem(e)) if e.item == "Plain" => HeadPick::Plain,
        _ => HeadPick::AsRoof,
    }
}

fn enum_value(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

const PIPE: Color32 = Color32::from_rgb(226, 230, 235);
const PIPE_SHADE: Color32 = Color32::from_rgb(170, 178, 188);

/// The wall behind a piece, and a pipe down it from the top of `rect`
/// (or from `from`, a share of its height down).
fn wall_and_pipe(painter: &Painter, rect: Rect, from: f32) -> Rect {
    painter.rect_filled(rect, 3.0, super::option_pictures::WALL);
    let pipe = Rect::from_min_max(
        pos2(rect.center().x - 5.0, rect.min.y + rect.height() * from),
        pos2(rect.center().x + 5.0, rect.max.y),
    );
    painter.rect_filled(pipe, 1.0, PIPE);
    painter.line_segment(
        [pipe.right_top(), pipe.right_bottom()],
        Stroke::new(1.5, PIPE_SHADE),
    );
    pipe
}

fn draw_pipe(painter: &Painter, rect: Rect) {
    wall_and_pipe(painter, rect, 0.0);
}

/// A plain hopper head: a box wider at its top, a band round its rim,
/// tapering in to the pipe.
fn draw_plain_head(painter: &Painter, rect: Rect) {
    let pipe = wall_and_pipe(painter, rect, 0.45);
    let c = rect.center().x;
    let top = rect.min.y + 6.0;
    let band = top + 5.0;
    let foot = pipe.min.y + 2.0;
    let outline = super::option_pictures::outline();
    painter.add(egui::Shape::convex_polygon(
        vec![
            pos2(c - 15.0, band),
            pos2(c + 15.0, band),
            pos2(c + 6.0, foot),
            pos2(c - 6.0, foot),
        ],
        PIPE,
        outline,
    ));
    painter.rect(
        Rect::from_min_max(pos2(c - 17.0, top), pos2(c + 17.0, band)),
        1.0,
        PIPE,
        outline,
        egui::StrokeKind::Middle,
    );
    // A drop falling into it.
    painter.circle_filled(
        pos2(c + 6.0, rect.min.y + 2.5),
        2.0,
        super::option_pictures::GLASS_BOTTOM,
    );
}

/// A plain band round the pipe, screwed either side.
fn draw_strap(painter: &Painter, rect: Rect) {
    let pipe = wall_and_pipe(painter, rect, 0.0);
    let y = rect.center().y;
    let band = Rect::from_min_max(
        pos2(pipe.min.x - 7.0, y - 3.0),
        pos2(pipe.max.x + 7.0, y + 3.0),
    );
    painter.rect(
        band,
        1.0,
        PIPE_SHADE,
        super::option_pictures::outline(),
        egui::StrokeKind::Middle,
    );
    for x in [band.min.x + 3.0, band.max.x - 3.0] {
        painter.circle_filled(pos2(x, y), 1.3, super::option_pictures::INK);
    }
}

/// The roof's choice: a little roof over an arrow down to the pipe.
fn draw_as_roof(painter: &Painter, rect: Rect, accent: Color32) {
    let pipe = wall_and_pipe(painter, rect, 0.55);
    let c = rect.center().x;
    let eave = rect.min.y + 12.0;
    painter.add(egui::Shape::convex_polygon(
        vec![
            pos2(c - 20.0, eave),
            pos2(c, rect.min.y + 2.0),
            pos2(c + 20.0, eave),
        ],
        super::option_pictures::ROOF,
        Stroke::NONE,
    ));
    super::option_pictures::arrow(
        painter,
        pos2(c, eave + 2.0),
        pos2(c, pipe.min.y - 1.0),
        Stroke::new(2.0, accent),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gutter_pieces_are_known_by_their_folder_and_name() {
        let gutters = "assets/models/architecture/gutters/";
        for (file, kind) in [
            ("OrnateHopperHead.glb", Some(PieceKind::Head)),
            ("RoseHopperHead.glb", Some(PieceKind::Head)),
            ("CopperScupperBox.glb", Some(PieceKind::Head)),
            ("ScrollPipeClamp.glb", Some(PieceKind::Strap)),
            ("IronPipeStrap.glb", Some(PieceKind::Strap)),
            // Holds a gutter, not a downspout.
            ("RoseGutterBracket.glb", None),
        ] {
            assert_eq!(piece_kind(&format!("{gutters}{file}")), kind, "{file}");
        }
        // A hopper anywhere; heads and straps elsewhere aren't gutter pieces.
        assert_eq!(
            piece_kind("assets/models/HopperHead.fbx"),
            Some(PieceKind::Head)
        );
        assert_eq!(piece_kind("assets/models/characters/Head.glb"), None);
        assert_eq!(piece_kind("assets/models/props/WatchStrap.glb"), None);
        assert_eq!(card_name("a/b/OrnateHopperHead.glb"), "Ornate Hopper Head");
        assert_eq!(card_name("iron_pipe-strap.glb"), "iron pipe strap");
    }

    fn roofed_plan() -> (EditorApp, InstanceId, InstanceId) {
        use crate::viewport::floor_plan::PlanAction;
        let mut app = EditorApp::new(None);
        let plan = super::super::tests::inserted(&mut app, Insertable::FloorPlan, None);
        app.plan_action(PlanAction::AddWalls {
            plan,
            corners: [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)]
                .map(|(x, y)| axcenity_render::glam::Vec2::new(x, y))
                .to_vec(),
            closed: true,
        });
        app.history.seal();
        app.add_plan_roof(plan);
        app.history.seal();
        let roof = app.selected.unwrap();
        (app, plan, roof)
    }

    #[test]
    fn picking_a_head_sets_the_roofs_head_in_one_undo_step_and_a_spout_can_have_its_own() {
        let (mut app, plan, roof) = roofed_plan();
        let head = |app: &EditorApp, id| {
            app.world
                .get(id)
                .unwrap()
                .property("DownspoutHead")
                .cloned()
        };
        assert_eq!(
            head(&app, roof),
            Some(enum_value("PlanRoofDownspoutHead", "None"))
        );
        app.do_piece_ask(roof, PieceAsk::RoofHead(HeadPick::Plain));
        app.history.seal();
        assert_eq!(
            head(&app, roof),
            Some(enum_value("PlanRoofDownspoutHead", "Plain"))
        );
        let name = app.world.get(roof).unwrap().name().to_owned();
        assert_eq!(
            app.history.undo_label(),
            Some(format!("Downspout Heads on {name}").as_str())
        );
        // The house gets them.
        let made: Vec<String> = app
            .world
            .get(roof)
            .unwrap()
            .children()
            .iter()
            .map(|&id| app.world.get(id).unwrap().name().to_owned())
            .collect();
        assert!(made.iter().any(|n| n == "DownspoutHead"), "{made:?}");
        app.undo();
        assert_eq!(
            head(&app, roof),
            Some(enum_value("PlanRoofDownspoutHead", "None"))
        );
        // A downspout placed by hand: its own head.
        let spout = app.world.create(ClassName::PlanDownspout).unwrap();
        app.world.set_parent(spout, Some(plan)).unwrap();
        app.do_piece_ask(roof, PieceAsk::SpoutHead(vec![spout], HeadPick::Plain));
        app.history.seal();
        let own = app.world.get(spout).unwrap();
        assert_eq!(own_pick(own), HeadPick::Plain);
        // Connect an Asset Library opens its Settings page.
        app.do_piece_ask(roof, PieceAsk::ConnectLibrary);
        assert!(app.settings.open);
        assert!(app.settings.page == super::super::settings::SettingsPage::Libraries);
    }

    #[test]
    fn with_no_library_connected_the_rows_offer_to_connect_one() {
        let (mut app, plan, roof) = roofed_plan();
        let read = axcenity_procedural::floor_plan::Plan::of(&app.world, plan).unwrap();
        let roofed = read.roofs.iter().find(|r| r.id == roof).unwrap().clone();
        assert!(app.asset_browser.library_folders().next().is_none());
        let ctx = theme::test_context();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let ask = Pieces {
                browser: &mut app.asset_browser,
                world: &app.world,
                selection: &app.selection,
            }
            .rows(ui, &roofed);
            assert!(ask.is_none());
        });
        out.textures_delta.clear();
        let texts: Vec<String> = super::super::tests::drawn_texts(&out)
            .into_iter()
            .map(|(text, _)| text)
            .collect();
        for shown in ["None", "Plain Head", "Connect an Asset Library"] {
            assert!(
                texts.iter().any(|t| t.contains(shown)),
                "{shown}: {texts:?}"
            );
        }
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
            crate::snapshot::snapshot(
                &std::path::PathBuf::from(folder).join("floor-plan-downspout-pieces.png"),
                egui::vec2(420.0, 220.0),
                vec![Vec::new(); 2],
                |ui| {
                    let _ = Pieces {
                        browser: &mut app.asset_browser,
                        world: &app.world,
                        selection: &app.selection,
                    }
                    .rows(ui, &roofed);
                },
            );
        }
    }
}
