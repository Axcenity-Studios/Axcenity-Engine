//! The Transport mode's tabs (Paul 2026-12-29: "go to a tab and find the
//! items pertaining to that transportation type"): Roads, Trains, Metro,
//! Buses, Ferries, Planes and Vehicles, each one group of picture buttons with only
//! that kind's tools. Drawing a road or railway goes through
//! `toggle_road_tool` (the Roads panel's thread ends a road being laid
//! there), lines through `insert_transit_line` (the Lines panel), and the
//! street pieces open the Place panel on that kind's shelf.

use super::ribbon_menus::{insert_hint, insert_menu};
use super::*;
use crate::app::place_browser::{Category, Shelf};
use crate::app::ribbon_pictures;
use crate::ribbon::{self, RibbonButton};
use crate::widgets::Tip;
use axcenity_locale::{tr, tr_key};
use axcenity_procedural::PathPreset;
use axcenity_procedural::transit::Mode;

type Picture = fn(&egui::Painter, egui::Rect);

/// Roads, signs and signals: the Roads tab's Signs & signals menu.
const SIGNS: [Insertable; 5] = [
    Insertable::RoadSign,
    Insertable::TrafficSignal,
    Insertable::PedestrianSignal,
    Insertable::SignalCabinet,
    Insertable::WorkZoneDevice,
];

impl EditorApp {
    /// Whether the Place panel is open on `shelf`.
    fn place_shows(&self, shelf: Shelf) -> bool {
        self.layout.is_open(Pane::Place) && self.place.shelf == shelf
    }

    /// One of the Transport mode's groups.
    pub(super) fn transport_group(
        &mut self,
        ui: &mut egui::Ui,
        group: RibbonGroup,
        clicks: &mut RibbonClicks,
    ) {
        let playing = self.playing();
        let can = self.project.is_some() && !playing;
        let not = why(playing);
        // A transit page leads with what makes it run, a line (a ferry's
        // route), in a group of its own, then the single pieces (the
        // layout thread, 2026-12-30): built one by one, a train isn't on
        // any line.
        let lines = match group {
            RibbonGroup::Trains | RibbonGroup::Metro | RibbonGroup::Buses => Some(tr("Lines")),
            RibbonGroup::Ferries => Some(tr("Routes")),
            _ => None,
        };
        if let Some(caption) = lines {
            ribbon::group_tinted(ui, caption, Some(group.hue()), |ui| match group {
                RibbonGroup::Trains => line_button(ui, Mode::Train, (can, not), clicks),
                RibbonGroup::Metro => line_button(ui, Mode::Metro, (can, not), clicks),
                RibbonGroup::Buses => line_button(ui, Mode::Bus, (can, not), clicks),
                _ => {
                    let route = RibbonButton::new(icons::MAP_PIN_LINE, tr("Ferry route"))
                        .picture(ribbon_pictures::draw_line);
                    if ui
                        .add_enabled(can, route)
                        .tip(tr(
                            "Make a ferry route: click the ferry, click the slip across the water, \
                            press Play. It opens in the Transit panel.",
                        ))
                        .on_disabled_hover_text(not)
                        .clicked()
                    {
                        clicks.ferry_route = true;
                    }
                }
            });
            ui.add(egui::Separator::default().vertical().spacing(6.0));
        }
        let caption = if lines.is_some() {
            tr("Single pieces")
        } else {
            group.label()
        };
        ribbon::group_tinted(ui, caption, Some(group.hue()), |ui| match group {
            RibbonGroup::Roads => {
                let roads: Vec<PathPreset> = PathPreset::ALL
                    .into_iter()
                    .filter(|preset| !preset.rail())
                    .collect();
                self.road_kinds(
                    ui,
                    tr("Road"),
                    tr(
                        "Draw a road, street, path or trail: click points on the ground, then \
                        press Enter. The ground is shaped and painted under it. It starts with \
                        the kind drawn last; pick another in its options in Properties.",
                    ),
                    &roads,
                    can,
                    clicks,
                );
                pieces(
                    ui,
                    (tr("Street pieces"), ribbon_pictures::draw_street_kit),
                    tr(
                        "Place streetlights, poles, hydrants, curbside and parking pieces at \
                        their real size.",
                    ),
                    Shelf::Category(Category::Roads),
                    (playing, self.place_shows(Shelf::Category(Category::Roads))),
                    clicks,
                );
                insert_menu(
                    ui,
                    (
                        icons::TRAFFIC_SIGNAL,
                        tr_key("Signs & signals"),
                        ribbon_pictures::draw_signal,
                    ),
                    tr(
                        "Insert a road sign, a traffic or pedestrian signal, a signal cabinet \
                        or a work zone device.",
                    ),
                    &[&SIGNS],
                    playing,
                    &mut clicks.insert,
                );
            }
            RibbonGroup::Trains => {
                let rails: Vec<PathPreset> = PathPreset::ALL
                    .into_iter()
                    .filter(|preset| preset.rail())
                    .collect();
                self.road_kinds(
                    ui,
                    tr("Railway"),
                    tr(
                        "Draw a railway, branch line, siding or double track: click points on \
                        the ground, then press Enter. It starts with the kind drawn last; pick \
                        another in its options in Properties.",
                    ),
                    &rails,
                    can,
                    clicks,
                );
                insert_button(
                    ui,
                    Insertable::Station,
                    ribbon_pictures::draw_station,
                    (can, not),
                    clicks,
                );
                insert_button(
                    ui,
                    Insertable::Train,
                    ribbon_pictures::draw_train,
                    (can, not),
                    clicks,
                );
                pieces(
                    ui,
                    (tr("Level crossing"), ribbon_pictures::draw_crossing),
                    tr("Place a level crossing's crossbuck, lights and gates."),
                    Shelf::Category(Category::Trains),
                    (playing, self.place_shows(Shelf::Category(Category::Trains))),
                    clicks,
                );
            }
            RibbonGroup::Metro => {
                let track = PathPreset::DoubleTrack;
                let lit = self.road_tool == Some(track);
                let button = RibbonButton::new(icons::PATH, tr("Metro track"))
                    .picture(|painter, rect| {
                        crate::app::road_pictures::draw_kind(painter, rect, PathPreset::DoubleTrack)
                    })
                    .selected(lit);
                if ui
                    .add_enabled(can, button)
                    .tip(tr(
                        "Draw double track for a metro: click points on the ground, then \
                             press Enter.",
                    ))
                    .on_disabled_hover_text(not)
                    .clicked()
                {
                    clicks.road = Some(track);
                }
                // Placed with a click, with double track of its own away
                // from every track (`app/station_place.rs`).
                let station = RibbonButton::new(
                    crate::theme::insert_icon(Insertable::Station),
                    tr(Insertable::Station.label()),
                )
                .picture(ribbon_pictures::draw_metro_station);
                if ui
                    .add_enabled(can, station)
                    .tip(insert_hint(Insertable::Station))
                    .on_disabled_hover_text(not)
                    .clicked()
                {
                    clicks.metro_station = true;
                }
                let train = RibbonButton::new(icons::TRAIN_SIMPLE, tr("Metro train"))
                    .picture(ribbon_pictures::draw_metro);
                if ui
                    .add_enabled(can, train)
                    .tip(tr(
                        "Insert a metro train, on the railway selected if one is.",
                    ))
                    .on_disabled_hover_text(not)
                    .clicked()
                {
                    clicks.metro_train = true;
                }
            }
            RibbonGroup::Buses => {
                let bus = RibbonButton::new(icons::BUS, tr("City Bus"))
                    .picture(ribbon_pictures::draw_bus);
                if ui
                    .add_enabled(can, bus)
                    .tip(tr("Insert a city bus, ready to drive."))
                    .on_disabled_hover_text(not)
                    .clicked()
                {
                    clicks.vehicle_kind = Some("City Bus");
                }
                pieces(
                    ui,
                    (tr("Bus stop"), ribbon_pictures::draw_bus_stop),
                    tr("Place a bus shelter, stop sign, arrival sign or stop pad."),
                    Shelf::Category(Category::Buses),
                    (playing, self.place_shows(Shelf::Category(Category::Buses))),
                    clicks,
                );
            }
            RibbonGroup::Ferries => {
                insert_button(
                    ui,
                    Insertable::Ferry,
                    ribbon_pictures::draw_ferry,
                    (can, not),
                    clicks,
                );
                insert_button(
                    ui,
                    Insertable::FerrySlip,
                    ribbon_pictures::draw_slip,
                    (can, not),
                    clicks,
                );
            }
            RibbonGroup::Planes => {
                // Its name says it's parked, so nobody inserts one
                // expecting to fly it.
                let what = Insertable::Airliner;
                let button =
                    RibbonButton::new(crate::theme::insert_icon(what), tr("Parked airliner"))
                        .picture(ribbon_pictures::draw_airliner);
                if ui
                    .add_enabled(can, button)
                    .tip(insert_hint(what))
                    .on_disabled_hover_text(not)
                    .clicked()
                {
                    clicks.insert = Some(what);
                }
            }
            RibbonGroup::Vehicles => {
                insert_button(
                    ui,
                    Insertable::Vehicle,
                    ribbon_pictures::draw_vehicle,
                    (can, not),
                    clicks,
                );
                let target = self
                    .selected
                    .filter(|&id| crate::explorer::can_make_drivable(&self.world, id));
                let make = RibbonButton::new(icons::STEERING_WHEEL, tr("Make Drivable"))
                    .picture(ribbon_pictures::draw_vehicle);
                if ui
                    .add_enabled(can && target.is_some(), make)
                    .tip(tr(
                        "Turns the selected car or truck Model (with separate Wheel parts \
                             such as Wheel_FL, Wheel_FR, Wheel_RL, Wheel_RR) into a \
                             ready-to-drive vehicle in one undo step.",
                    ))
                    .on_disabled_hover_text(if can {
                        tr("Select a Model (without a VehicleSeat yet) in the Explorer first.")
                    } else {
                        not
                    })
                    .clicked()
                {
                    clicks.make_drivable = target;
                }
                let seat = RibbonButton::new(icons::ARMCHAIR, tr("Seat"));
                if ui
                    .add_enabled(can, seat)
                    .tip(insert_hint(Insertable::VehicleSeat))
                    .on_disabled_hover_text(not)
                    .clicked()
                {
                    clicks.insert = Some(Insertable::VehicleSeat);
                }
                insert_button(
                    ui,
                    Insertable::VehicleWheel,
                    ribbon_pictures::draw_wheel,
                    (can, not),
                    clicks,
                );
            }
            _ => {}
        });
    }

    /// A picture button lit while one of `kinds` is being drawn, whose
    /// menu picks the kind to draw.
    fn road_kinds(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        tip: &str,
        kinds: &[PathPreset],
        can: bool,
        clicks: &mut RibbonClicks,
    ) {
        // One button: it starts the kind drawn last, and the kinds are
        // the tiles in the tool's options (coordinator 2026-12-29: the
        // kind was picked in two places).
        let rail = kinds.first().is_some_and(|kind| kind.rail());
        let last = self.last_path_kinds[usize::from(rail)];
        let armed = self.road_tool.filter(|tool| kinds.contains(tool));
        let shown = armed.unwrap_or(last);
        let button = RibbonButton::new(icons::PATH, label)
            .picture(move |painter, rect| {
                crate::app::road_pictures::draw_kind(painter, rect, shown)
            })
            .selected(armed.is_some());
        if ui
            .add_enabled(can, button)
            .tip(tip)
            .on_disabled_hover_text(why(self.playing()))
            .clicked()
        {
            clicks.road = Some(shown);
        }
    }
}

/// Why a Transport button is greyed out.
fn why(playing: bool) -> &'static str {
    if playing {
        tr("Press Stop to edit.")
    } else {
        tr("Open a project first.")
    }
}

/// A picture button inserting `what`, its hint the Insert menu's.
fn insert_button(
    ui: &mut egui::Ui,
    what: Insertable,
    picture: Picture,
    (can, not): (bool, &str),
    clicks: &mut RibbonClicks,
) {
    let button =
        RibbonButton::new(crate::theme::insert_icon(what), tr(what.label())).picture(picture);
    if ui
        .add_enabled(can, button)
        .tip(insert_hint(what))
        .on_disabled_hover_text(not)
        .clicked()
    {
        clicks.insert = Some(what);
    }
}

/// A new line of `mode`, opened in the Transit panel at its first step
/// not done (the track or roads, or adding stations).
fn line_button(ui: &mut egui::Ui, mode: Mode, (can, not): (bool, &str), clicks: &mut RibbonClicks) {
    let (label, tip) = match mode {
        Mode::Metro => (
            tr("Metro line"),
            tr(
                "Make a metro line: draw its track, click it to add stations, press Play. \
                It opens in the Transit panel.",
            ),
        ),
        Mode::Train => (
            tr("Train line"),
            tr(
                "Make a train line: draw its track, click it to add stations, press Play. \
                It opens in the Transit panel.",
            ),
        ),
        Mode::Bus => (
            tr("Bus line"),
            tr(
                "Make a bus line: draw its roads, click them to add stops, press Play. It \
                opens in the Transit panel.",
            ),
        ),
    };
    let button = RibbonButton::new(icons::MAP_PIN_LINE, label).picture(ribbon_pictures::draw_line);
    if ui
        .add_enabled(can, button)
        .tip(tip)
        .on_disabled_hover_text(not)
        .clicked()
    {
        clicks.transit_line = Some(mode);
    }
}

/// A picture button that opens the Place panel on `shelf`, the street
/// kit's pictures of this kind's pieces; lit while it shows them.
fn pieces(
    ui: &mut egui::Ui,
    (label, picture): (&str, Picture),
    tip: &str,
    shelf: Shelf,
    (playing, showing): (bool, bool),
    clicks: &mut RibbonClicks,
) {
    if ui
        .add_enabled(
            !playing,
            RibbonButton::new(icons::LIGHTNING, label)
                .picture(picture)
                .selected(showing),
        )
        .tip(tip)
        .on_disabled_hover_text(tr("Press Stop to edit."))
        .clicked()
    {
        clicks.place = Some(shelf);
    }
}
