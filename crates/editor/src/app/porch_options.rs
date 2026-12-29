//! The Floor Plan panel's porch options, in its Porch & Beams step (Paul
//! 2026-12-25: "make it something basic like laying down pavement or
//! other floor types and roof types/materials and no roof area at all").
//!
//! With the Porch tool picked, cards pick the kind of porch it draws:
//! a **Patio** (paving on the ground, nothing over it), a **Deck** (a
//! raised wood floor on piers with a railing round it), a **Covered
//! Porch** (a concrete slab on the ground, posts and a shed roof) or a
//! **Porch** (today's: a raised deck closed in by a skirt, steps down,
//! posts and a roof). With porches selected, the same cards turn them into
//! another kind, and each part changes on its own: the floor's material
//! (the material picker: pavers, flagstone, concrete, gravel, boards...),
//! switches for the floor, a raised floor, its steps, skirt, posts and
//! railings, the roof's shape by picture (none, shed, flat, gable or hip)
//! and its covering (the house's, or one of its own). The PlanPorch
//! properties are in `procedural/src/floor_plan/porches.rs`.

use axcenity_core::{Color3, EnumItem, Material};
use axcenity_procedural::floor_plan::{Plan, Porch, PorchRoof, RoofCovering};
use axcenity_render::glam::Vec3;
use egui::{Color32, Painter, Rect, Stroke};

use super::floor_plan_panel::{options, selection_title, toggle_pill};
use super::material_picker::PickedMaterial;
use super::option_pictures::{
    CARD_WIDTH, HOUSE, PICTURE, RAIL, ROOF, Scene, TRIM, WOOD, WOOD_DARK, WOOD_LIGHT, card,
};
use super::plan_materials::{Finish, Row, material_row};
use super::*;
use crate::viewport::floor_plan::PlanTool;
use crate::widgets::Tip;

const PAVING: Color32 = Color32::from_rgb(178, 122, 104);
const JOINT: Color32 = Color32::from_rgb(214, 206, 196);
const CONCRETE: Color32 = Color32::from_rgb(196, 200, 206);

/// A kind of porch: what the Porch tool draws, and what selected porches
/// can be turned into.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PorchKind {
    #[default]
    Patio,
    Deck,
    Covered,
    Porch,
}

/// What the floor of a kind is made of.
enum Floor {
    /// One of the architectural materials (its stem), else a built-in.
    Library(&'static str, Material, Color3),
    BuiltIn(Material, Color3),
}

impl PorchKind {
    pub(crate) const ALL: [PorchKind; 4] = [
        PorchKind::Patio,
        PorchKind::Deck,
        PorchKind::Covered,
        PorchKind::Porch,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            PorchKind::Patio => "Patio",
            PorchKind::Deck => "Deck",
            PorchKind::Covered => "Covered Porch",
            PorchKind::Porch => "Porch",
        }
    }

    pub(crate) fn tip(self) -> &'static str {
        match self {
            PorchKind::Patio => {
                "Paving laid on the ground along the wall: brick pavers to start with, nothing over it. Change the floor, or add posts and a roof, below."
            }
            PorchKind::Deck => {
                "A wooden floor at the rooms' floor on piers, a railing round its open sides and steps down where it stands high. No roof."
            }
            PorchKind::Covered => {
                "A concrete slab on the ground with posts along its front carrying a shed roof from under the house's eaves."
            }
            PorchKind::Porch => {
                "A raised wooden deck closed in down to the ground, steps down from its middle, posts and a beam, and a shed roof with its own gutter."
            }
        }
    }

    /// Its floor is raised (a deck or porch), so a railing can go round
    /// it.
    pub(super) fn raised(self) -> bool {
        self.switches()
            .iter()
            .any(|&(key, on)| key == "Raised" && on)
    }

    /// The railing it comes with: Porch style round a deck, none round a
    /// porch (whose posts and roof make it), nothing on the ground.
    pub(super) fn railing(self) -> Option<axcenity_procedural::floor_plan::RailingStyle> {
        self.switches()
            .iter()
            .any(|&(key, on)| key == "Railings" && on)
            .then_some(axcenity_procedural::floor_plan::RailingStyle::Porch)
    }

    /// The PlanPorch switches it sets.
    fn switches(self) -> [(&'static str, bool); 7] {
        // Floor, raised, skirt, steps, posts, railings, roof.
        let [deck, raised, skirt, steps, posts, railings, roof] = match self {
            PorchKind::Patio => [true, false, false, false, false, false, false],
            PorchKind::Deck => [true, true, false, true, false, true, false],
            PorchKind::Covered => [true, false, false, false, true, false, true],
            PorchKind::Porch => [true, true, true, true, true, false, true],
        };
        [
            ("Deck", deck),
            ("Raised", raised),
            ("Skirt", skirt),
            ("Steps", steps),
            ("Posts", posts),
            ("Railings", railings),
            ("Roof", roof),
        ]
    }

    fn floor(self) -> Floor {
        match self {
            PorchKind::Patio => Floor::Library(
                "brick_pavers",
                Material::Concrete,
                Color3::new(0.7, 0.7, 0.68),
            ),
            PorchKind::Deck => Floor::Library(
                "deck_boards",
                Material::WoodPlanks,
                Color3::new(0.55, 0.42, 0.3),
            ),
            PorchKind::Covered => Floor::BuiltIn(Material::Concrete, Color3::new(0.72, 0.72, 0.7)),
            PorchKind::Porch => Floor::BuiltIn(Material::WoodPlanks, Color3::new(0.55, 0.42, 0.3)),
        }
    }

    /// The kind `porch` is, if it's one of them.
    fn of(porch: &Porch) -> Option<PorchKind> {
        let on = |key: &str| match key {
            "Deck" => porch.deck,
            "Raised" => porch.raised,
            "Posts" => porch.posts,
            "Roof" => porch.roof,
            _ => true,
        };
        PorchKind::ALL.into_iter().find(|kind| {
            kind.switches()
                .iter()
                .filter(|(key, _)| matches!(*key, "Deck" | "Raised" | "Posts" | "Roof"))
                .all(|&(key, value)| on(key) == value)
        })
    }
}

/// What the porch options asked for, done after the panel is drawn.
pub(super) enum PorchAsk {
    Kind(PorchKind),
    Switch(&'static str, bool),
    Floor(PickedMaterial),
    /// What its posts and beam are made of.
    Posts(Finish),
    /// The roof's shape, `None` for no roof.
    Roof(Option<PorchRoof>),
    /// Its own covering, `None` for the house's.
    Covering(Option<RoofCovering>),
}

/// The porch Floor row's tiles' name (keeps its More apart).
const FLOOR_ROW: &str = "floor plan porch floors";

/// The materials a porch's Floor row offers after the most used.
const FLOOR_BASICS: [&str; 6] = [
    "brick_pavers",
    "bluestone_flagstone",
    "stamped_concrete",
    "poured_concrete",
    "pea_gravel",
    "deck_boards",
];

/// The materials a porch's Posts row offers after the most used.
const POST_BASICS: [&str; 4] = [
    "painted_satin_wood",
    "stained_oak",
    "dark_walnut",
    "matte_black_metal",
];

impl EditorApp {
    /// The Porch & Beams step's porch options for `plan`: the kind the
    /// Porch tool draws while it's picked, and the selected porches'
    /// kind, floor, parts and roof.
    pub(super) fn porch_options(
        &mut self,
        ui: &mut egui::Ui,
        plan: InstanceId,
    ) -> Option<PorchAsk> {
        let mut ask = None;
        if self.viewport.plan.tool == PlanTool::Porch {
            let input = &mut self.viewport.plan;
            options(ui, "New porch", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (index, kind) in PorchKind::ALL.into_iter().enumerate() {
                        if kind_button(ui, input.porch_kind == index, kind)
                            .tip(kind.tip())
                            .clicked()
                        {
                            input.porch_kind = index;
                            // Stair handles and railings at creation: the
                            // kind's own railing until another is picked.
                            input.porch_railing = None;
                        }
                    }
                });
                // A railing goes round a raised floor only.
                let kind = PorchKind::ALL[input.porch_kind.min(PorchKind::ALL.len() - 1)];
                if kind.raised() {
                    let mut railing = input.porch_railing.unwrap_or(kind.railing());
                    if super::new_railings::railing_row(
                        ui,
                        &mut railing,
                        "New porches get no railing round their raised floor.",
                    ) {
                        input.porch_railing = Some(railing);
                    }
                }
            });
        }
        let read = Plan::of(&self.world, plan)?;
        let porches: Vec<&Porch> = read
            .porches
            .iter()
            .filter(|porch| self.selection.contains(&porch.id))
            .collect();
        let Some(&first) = porches.first() else {
            return ask;
        };
        let ids: Vec<InstanceId> = porches.iter().map(|porch| porch.id).collect();
        let title = selection_title("Porch", &ids, &self.world);
        let all = |on: fn(&Porch) -> bool| porches.iter().all(|&porch| on(porch));
        options(ui, &title, |ui| {
            ui.horizontal_wrapped(|ui| {
                for kind in PorchKind::ALL {
                    let on = porches.iter().all(|&p| PorchKind::of(p) == Some(kind));
                    if kind_button(ui, on, kind).tip(kind.tip()).clicked() {
                        ask = Some(PorchAsk::Kind(kind));
                    }
                }
            });
            // Its parts, each on its own.
            ui.horizontal_wrapped(|ui| {
                let mut switch = |ui: &mut egui::Ui, key, label, tip, on: bool| {
                    if toggle_pill(ui, label, on).tip(tip).clicked() {
                        ask = Some(PorchAsk::Switch(key, !on));
                    }
                };
                switch(ui, "Deck", "Floor", "A floor along the wall: paving on the ground, or a deck at the rooms' floor.", all(|p| p.deck));
                switch(ui, "Raised", "Raised", "The floor up at the rooms' floor, a deck or porch, instead of on the ground as a patio.", all(|p| p.raised));
                if all(|p| p.raised) {
                    switch(ui, "Steps", "Steps", "Steps down from the middle of the front, where the floor stands higher than one step over the ground.", all(|p| p.steps));
                    switch(ui, "Skirt", "Skirt", "Closes in under the floor's edges down to the ground; off, it stands on piers.", all(|p| p.skirt));
                    switch(ui, "Railings", "Railings", "A railing round the raised floor's open sides, open where the steps go down.", all(|p| p.railings));
                }
                switch(ui, "Posts", "Posts", "Posts along the front carrying a beam. Off, a roof is held out from the wall.", all(|p| p.posts));
            });
            if all(|p| p.deck)
                && let Some(pick) = self.porch_floor_row(ui, &porches)
            {
                ask = Some(PorchAsk::Floor(pick));
            }
            // (A pergola is built of the posts' wood, with them or not.)
            if all(|p| p.posts || (p.roof && p.roof_shape == PorchRoof::Pergola))
                && let Some(finish) = self.porch_post_row(ui, &porches)
            {
                ask = Some(PorchAsk::Posts(finish));
            }
            // The roof: none or a shape, by picture.
            ui.horizontal_wrapped(|ui| {
                let shown = |porch: &Porch| porch.roof.then_some(porch.roof_shape);
                let current = shown(first);
                let same = porches.iter().all(|&p| shown(p) == current);
                let choices = std::iter::once(None).chain(PorchRoof::ALL.into_iter().map(Some));
                for choice in choices {
                    if roof_button(ui, same && current == choice, choice)
                        .tip(roof_tip(choice))
                        .clicked()
                    {
                        ask = Some(PorchAsk::Roof(choice));
                    }
                }
            });
            // (A pergola is open: nothing covers it.)
            if all(|p| p.roof && p.roof_shape != PorchRoof::Pergola) {
                ui.horizontal_wrapped(|ui| {
                    let matched = all(|p| p.covering.is_none());
                    if toggle_pill(ui, "Same as house", matched)
                        .tip("Cover the porch roof as the house's roof is covered. Off, pick its own covering beside it.")
                        .clicked()
                    {
                        ask = Some(PorchAsk::Covering(if matched {
                            Some(RoofCovering::AsphaltShingles)
                        } else {
                            None
                        }));
                    }
                    let current = first.covering.unwrap_or_else(|| {
                        read.roofs.first().map_or(RoofCovering::Plain, |r| r.covering)
                    });
                    if let Some(covering) = super::roof_coverings::covering_menu(ui, current) {
                        ask = Some(PorchAsk::Covering(Some(covering)));
                    }
                });
            }
        });
        ask
    }

    /// The selected porches' floor material: its name, and a Change button
    /// that opens the material picker under it.
    fn porch_floor_row(&mut self, ui: &mut egui::Ui, porches: &[&Porch]) -> Option<PickedMaterial> {
        use super::quick_tiles::{self, Clicked};
        let floor = |porch: &Porch| match &porch.deck_variant {
            Some(path) => PickedMaterial::File(path.clone()),
            None => PickedMaterial::BuiltIn(porch.deck_material),
        };
        let current = floor(porches[0]);
        let same = porches.iter().all(|&porch| floor(porch) == current);
        let ctx = ui.ctx().clone();
        let open = quick_tiles::is_open(&ctx, FLOOR_ROW);
        ui.horizontal(|ui| {
            ui.label("Floor").tip("Pick what the floor is made of: one of these, or under More a built-in material, one of the project's material files, or a new one from your own pictures.");
            let name = if same {
                current.name()
            } else {
                "Mixed".to_owned()
            };
            ui.label(egui::RichText::new(name).strong());
        });
        // What the project's porches use most, then pavers, stone,
        // concrete, gravel and deck boards.
        let basic: Vec<String> = FLOOR_BASICS
            .iter()
            .filter_map(|stem| super::architectural_materials::entry(stem))
            .map(|entry| entry.material_file())
            .collect();
        let files = quick_tiles::first_then(
            quick_tiles::most_used(&self.world, "DeckMaterialVariant", quick_tiles::MOST_USED),
            basic,
        );
        let mut picks: Vec<PickedMaterial> = files.into_iter().map(PickedMaterial::File).collect();
        if same && !picks.contains(&current) {
            picks.insert(0, current.clone());
        }
        let tiles: Vec<_> = picks
            .into_iter()
            .map(|pick| match pick.clone() {
                PickedMaterial::File(path) => self.file_tile(&ctx, &path, pick),
                PickedMaterial::BuiltIn(material) => quick_tiles::QuickTile {
                    name: pick.name(),
                    hover: "Built in: the floor's color tints it.".to_owned(),
                    picture: super::material_picker::built_in_tile_picture(&ctx, material),
                    key: pick,
                },
            })
            .collect();
        let mut picked = None;
        match quick_tiles::tile_row(ui, &tiles, same.then_some(&current), Some(open)) {
            Some(Clicked::Pick(pick)) => picked = Some(pick),
            Some(Clicked::More) => quick_tiles::set_open(&ctx, FLOOR_ROW, !open),
            None => {}
        }
        if open
            && let Some(pick) = self.material_picker(ui, FLOOR_ROW, same.then_some(&current), 300.0)
        {
            picked = Some(pick);
        }
        picked
    }

    /// The Posts row for porches with posts: painted, what the project's
    /// porches use most, a basic set and More.
    fn porch_post_row(&mut self, ui: &mut egui::Ui, porches: &[&Porch]) -> Option<Finish> {
        let first = porches[0].post_variant.clone();
        let same = porches.iter().all(|porch| porch.post_variant == first);
        let row = Row {
            label: "Posts",
            salt: "plan porch posts",
            key: "PostMaterialVariant",
            paint: porches[0].post_color,
            basic: &POST_BASICS,
            tip: "What the posts and beam are made of: painted, or a wood or metal material.",
        };
        material_row(self, ui, &row, same.then_some(first))
    }

    /// The PlanPorch properties a porch of `kind` has: its switches and
    /// its floor (an architectural material written into the project, or
    /// a built-in material when there's no project).
    pub(super) fn porch_kind_settings(&mut self, kind: PorchKind) -> Vec<(&'static str, Value)> {
        let mut settings: Vec<(&'static str, Value)> = kind
            .switches()
            .into_iter()
            .map(|(key, on)| (key, Value::Bool(on)))
            .collect();
        let (library, material, color) = match kind.floor() {
            Floor::Library(stem, material, color) => (Some(stem), material, color),
            Floor::BuiltIn(material, color) => (None, material, color),
        };
        let file = library
            .and_then(super::architectural_materials::entry)
            .and_then(|entry| self.install_architectural_material(entry));
        match file {
            Some(path) => settings.extend([
                ("DeckMaterialVariant", Value::String(path)),
                ("DeckColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
            ]),
            None => settings.extend([
                ("DeckMaterial", Value::Material(material)),
                ("DeckMaterialVariant", Value::String(String::new())),
                ("DeckColor", Value::Color3(color)),
            ]),
        }
        settings
    }

    /// Does what the porch options asked for to the porches selected in
    /// `plan`, as one undo step.
    pub(super) fn do_porch_ask(&mut self, plan: InstanceId, ask: PorchAsk) {
        let Some(read) = Plan::of(&self.world, plan) else {
            return;
        };
        let ids: Vec<InstanceId> = read
            .porches
            .iter()
            .map(|porch| porch.id)
            .filter(|id| self.selection.contains(id))
            .collect();
        if ids.is_empty() {
            return;
        }
        let item = |name: &str, item: &str| {
            Value::EnumItem(EnumItem {
                enum_name: name.to_owned(),
                item: item.to_owned(),
            })
        };
        let (key, label, settings): (&'static str, String, Vec<(&'static str, Value)>) = match ask {
            PorchAsk::Kind(kind) => (
                "Raised",
                format!("Make {}", kind.label()),
                self.porch_kind_settings(kind),
            ),
            PorchAsk::Switch(key, on) => (
                key,
                format!("{} {key}", if on { "Add" } else { "Remove" }),
                vec![(key, Value::Bool(on))],
            ),
            PorchAsk::Floor(pick) => {
                if let PickedMaterial::File(path) = &pick {
                    self.install_library_file(path);
                }
                let settings = match &pick {
                    PickedMaterial::File(path) => vec![
                        ("DeckMaterialVariant", Value::String(path.clone())),
                        ("DeckColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                    ],
                    PickedMaterial::BuiltIn(material) => vec![
                        ("DeckMaterial", Value::Material(*material)),
                        ("DeckMaterialVariant", Value::String(String::new())),
                    ],
                };
                (
                    "DeckMaterial",
                    format!("{} Porch Floor", pick.name()),
                    settings,
                )
            }
            PorchAsk::Posts(finish) => {
                let settings = match &finish {
                    Finish::File(path) => {
                        self.install_library_file(path);
                        vec![
                            ("PostMaterialVariant", Value::String(path.clone())),
                            ("PostColor", Value::Color3(Color3::new(1.0, 1.0, 1.0))),
                        ]
                    }
                    Finish::Painted => vec![("PostMaterialVariant", Value::String(String::new()))],
                };
                let name = match &finish {
                    Finish::File(path) => PickedMaterial::File(path.clone()).name(),
                    Finish::Painted => "Painted".to_owned(),
                };
                (
                    "PostMaterialVariant",
                    format!("{name} Porch Posts"),
                    settings,
                )
            }
            PorchAsk::Roof(None) => (
                "Roof",
                "Remove Porch Roof".to_owned(),
                vec![("Roof", Value::Bool(false))],
            ),
            PorchAsk::Roof(Some(shape)) => (
                "RoofShape",
                format!("{} Porch Roof", shape.name()),
                vec![
                    ("Roof", Value::Bool(true)),
                    ("RoofShape", item("PlanPorchRoof", shape.name())),
                ],
            ),
            PorchAsk::Covering(None) => (
                "MatchHouseRoof",
                "Porch Roof Like the House's".to_owned(),
                vec![("MatchHouseRoof", Value::Bool(true))],
            ),
            PorchAsk::Covering(Some(covering)) => {
                self.install_roof_covering(covering);
                (
                    "RoofCovering",
                    format!("Cover Porch Roof in {}", covering.name()),
                    vec![
                        ("MatchHouseRoof", Value::Bool(false)),
                        ("RoofCovering", item("PlanRoofCovering", covering.name())),
                    ],
                )
            }
        };
        let edits: Vec<(InstanceId, Vec<Edit>)> = ids
            .iter()
            .map(|&id| {
                let edits = settings
                    .iter()
                    .map(|(name, value)| Edit::Property(name, value.clone()))
                    .collect();
                (id, edits)
            })
            .collect();
        self.change_many(Field::Property(key), label, edits);
        self.history.seal();
        self.generate_frame();
    }
}

/// A kind's card: a small 3D picture of it against a wall.
fn kind_button(ui: &mut egui::Ui, on: bool, kind: PorchKind) -> egui::Response {
    card(
        ui,
        on,
        kind.label(),
        PICTURE,
        CARD_WIDTH,
        |painter, rect, _| {
            draw_kind(painter, rect, kind);
        },
    )
}

/// A roof choice's card (`None`: no roof).
fn roof_button(ui: &mut egui::Ui, on: bool, roof: Option<PorchRoof>) -> egui::Response {
    let label = roof.map_or("No Roof", PorchRoof::name);
    card(ui, on, label, PICTURE, CARD_WIDTH, |painter, rect, _| {
        draw_roof(painter, rect, roof);
    })
}

fn roof_tip(roof: Option<PorchRoof>) -> &'static str {
    match roof {
        None => "Open to the sky: nothing over the floor.",
        Some(PorchRoof::Shed) => {
            "One slope from under the house's eaves out over the posts, with a gutter along its front."
        }
        Some(PorchRoof::Flat) => {
            "Nearly level, falling just enough to drain to the gutter along its front."
        }
        Some(PorchRoof::Gable) => {
            "Two slopes falling to the porch's ends from a ridge running out from the wall, a gable over the posts."
        }
        Some(PorchRoof::Hip) => {
            "Slopes falling to the front and to both ends, a gutter round all three."
        }
        Some(PorchRoof::Pergola) => {
            "Open: rafters from a board on the wall out over the beam, slats across their tops."
        }
    }
}

// ------------------------------------------------------------- pictures

/// How long and deep the pictures' porches are.
const W: f32 = 1.6;
const D: f32 = 1.0;

fn scene() -> Scene {
    let mut scene = Scene::new(Vec3::new(0.72, 0.62, 1.0), Vec3::new(-0.35, 1.0, 0.6));
    // The house's wall behind.
    scene.cuboid(Vec3::new(0.0, 0.0, -0.12), Vec3::new(W, 1.1, 0.0), HOUSE);
    scene
}

/// Paving on the ground, its joints drawn.
fn paving(scene: &mut Scene) {
    scene.cuboid(Vec3::ZERO, Vec3::new(W, 0.04, D), PAVING);
    scene.layer = 0.5;
    let joint = Stroke::new(0.6, JOINT);
    for k in 1..4 {
        let z = D * k as f32 / 4.0;
        scene.line(
            vec![Vec3::new(0.0, 0.045, z), Vec3::new(W, 0.045, z)],
            joint,
        );
    }
    for k in 1..6 {
        let x = W * k as f32 / 6.0;
        scene.line(
            vec![Vec3::new(x, 0.045, 0.0), Vec3::new(x, 0.045, D)],
            joint,
        );
    }
    scene.layer = 0.0;
}

/// A raised wooden deck, its boards drawn, and a step down at its middle.
fn deck(scene: &mut Scene, high: f32) {
    scene.cuboid(Vec3::ZERO, Vec3::new(W, high, D), WOOD_LIGHT);
    scene.cuboid(
        Vec3::new(0.6, 0.0, D),
        Vec3::new(1.0, high / 2.0, D + 0.18),
        WOOD,
    );
    scene.layer = 0.5;
    for k in 1..8 {
        let x = W * k as f32 / 8.0;
        scene.line(
            vec![
                Vec3::new(x, high + 0.005, 0.0),
                Vec3::new(x, high + 0.005, D),
            ],
            Stroke::new(0.5, WOOD_DARK),
        );
    }
    scene.layer = 0.0;
}

/// Two white posts along the front, up to `top`.
fn posts(scene: &mut Scene, floor: f32, top: f32) {
    scene.layer = 1.0;
    for x in [0.04, W - 0.12] {
        scene.cuboid(
            Vec3::new(x, floor, D - 0.12),
            Vec3::new(x + 0.08, top, D - 0.04),
            TRIM,
        );
    }
}

/// A railing round a deck's open sides at `floor`, open at its steps.
fn railing(scene: &mut Scene, floor: f32) {
    scene.layer = 1.5;
    let top = floor + 0.32;
    let (x0, x1, z) = (0.04, W - 0.04, D - 0.04);
    let rail = Stroke::new(1.4, WOOD_DARK);
    let post = Stroke::new(1.0, RAIL);
    for path in [
        vec![
            Vec3::new(x0, top, 0.0),
            Vec3::new(x0, top, z),
            Vec3::new(0.58, top, z),
        ],
        vec![
            Vec3::new(1.02, top, z),
            Vec3::new(x1, top, z),
            Vec3::new(x1, top, 0.0),
        ],
    ] {
        for p in &path {
            scene.line(vec![Vec3::new(p.x, floor, p.z), *p], post);
        }
        scene.line(path, rail);
    }
}

/// A roof of `shape` over the porch, its eaves at `eave`.
fn roof(scene: &mut Scene, shape: PorchRoof, eave: f32) {
    scene.layer = 2.0;
    let (x0, x1, z0, z1) = (-0.08, W + 0.08, -0.12, D + 0.08);
    let under = Vec3::new(W / 2.0, eave - 0.3, D / 2.0);
    match shape {
        PorchRoof::Flat => scene.cuboid(
            Vec3::new(x0, eave, z0),
            Vec3::new(x1, eave + 0.06, z1),
            ROOF,
        ),
        PorchRoof::Shed => scene.face(
            vec![
                Vec3::new(x0, eave + 0.18, z0),
                Vec3::new(x1, eave + 0.18, z0),
                Vec3::new(x1, eave, z1),
                Vec3::new(x0, eave, z1),
            ],
            under,
            ROOF,
        ),
        PorchRoof::Gable => {
            let ridge = eave + 0.32;
            let xm = W / 2.0;
            for x in [x0, x1] {
                scene.face(
                    vec![
                        Vec3::new(x, eave, z0),
                        Vec3::new(xm, ridge, z0),
                        Vec3::new(xm, ridge, z1),
                        Vec3::new(x, eave, z1),
                    ],
                    under,
                    ROOF,
                );
            }
            scene.layer = 1.8;
            scene.face(
                vec![
                    Vec3::new(0.0, eave, D - 0.08),
                    Vec3::new(W, eave, D - 0.08),
                    Vec3::new(xm, ridge - 0.04, D - 0.08),
                ],
                Vec3::new(xm, eave, D / 2.0),
                TRIM,
            );
        }
        PorchRoof::Hip => {
            let top = eave + 0.22;
            let run = 0.55;
            scene.face(
                vec![
                    Vec3::new(x0, eave, z1),
                    Vec3::new(x1, eave, z1),
                    Vec3::new(x1 - run, top, z0),
                    Vec3::new(x0 + run, top, z0),
                ],
                under,
                ROOF,
            );
            for (x, inner) in [(x0, x0 + run), (x1, x1 - run)] {
                scene.face(
                    vec![
                        Vec3::new(x, eave, z0),
                        Vec3::new(x, eave, z1),
                        Vec3::new(inner, top, z0),
                    ],
                    under,
                    ROOF,
                );
            }
        }
        PorchRoof::Pergola => {
            // Rafters out from the wall past the posts, slats across them.
            let low = eave - 0.06;
            for k in 0..6 {
                let x = 0.02 + (W - 0.08) * k as f32 / 5.0;
                scene.cuboid(
                    Vec3::new(x, low, z0),
                    Vec3::new(x + 0.04, eave, z1 + 0.06),
                    WOOD,
                );
            }
            scene.layer = 2.2;
            for k in 0..5 {
                let z = 0.06 + (D + 0.04) * k as f32 / 4.0;
                scene.cuboid(
                    Vec3::new(x0, eave, z),
                    Vec3::new(x1, eave + 0.03, z + 0.03),
                    WOOD_LIGHT,
                );
            }
        }
    }
}

/// `kind`'s picture, fitted into `rect`.
pub(crate) fn draw_kind(painter: &Painter, rect: Rect, kind: PorchKind) {
    let mut scene = scene();
    match kind {
        PorchKind::Patio => paving(&mut scene),
        PorchKind::Deck => {
            deck(&mut scene, 0.16);
            railing(&mut scene, 0.16);
        }
        PorchKind::Covered => {
            scene.cuboid(Vec3::ZERO, Vec3::new(W, 0.05, D), CONCRETE);
            posts(&mut scene, 0.05, 0.86);
            roof(&mut scene, PorchRoof::Shed, 0.86);
        }
        PorchKind::Porch => {
            deck(&mut scene, 0.16);
            posts(&mut scene, 0.16, 0.86);
            roof(&mut scene, PorchRoof::Shed, 0.86);
        }
    }
    scene.paint(painter, rect);
}

/// A roof choice's picture: paving, posts and that roof, or a patio open
/// to the sky.
fn draw_roof(painter: &Painter, rect: Rect, shape: Option<PorchRoof>) {
    let mut scene = scene();
    paving(&mut scene);
    if let Some(shape) = shape {
        posts(&mut scene, 0.04, 0.8);
        roof(&mut scene, shape, 0.8);
    }
    scene.paint(painter, rect);
}
