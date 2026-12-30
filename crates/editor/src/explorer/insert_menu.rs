//! A row's Insert ▸ menu: only what goes inside that row (the rules are
//! `tree::FITS`), then All Objects ▸ with everything, in the full menu's
//! layout.
//!
//! [`plan`] turns the layout and a filter into lines, a pure function the
//! tests read; [`draw`] shows them.

use axcenity_core::ClassName;
use eframe::egui;

use super::{
    REMOTE_EVENT_HOVER, RowCommand, SCRIPT_CLASSES, insert_hint, insert_item, messenger_hover,
    script_hover,
};
use crate::theme::{self, icons};
use crate::tree::{Insertable, Place};

/// One part of the Insert menu's layout.
enum Entry {
    /// Objects, in this order.
    Objects(&'static [Insertable]),
    /// The kinds of script.
    Scripts,
    /// A submenu: its icon, its name and its sections.
    Sub(
        Option<&'static str>,
        &'static str,
        &'static [&'static [Entry]],
    ),
}

use Entry::{Objects, Scripts, Sub};

/// The whole Insert menu, by sections, with a line between each. Parts
/// and groups are used most, so they're first and one click away;
/// everything else is in a submenu by kind.
const MENU: &[&[Entry]] = &[
    &[Objects(&Insertable::PARTS)],
    &[
        Objects(&Insertable::GROUPS),
        Objects(&Insertable::CONSTRAINTS),
    ],
    &[
        Sub(
            Some(icons::SUN),
            "Lighting & Sky",
            &[
                &[
                    Objects(&Insertable::LIGHTS),
                    Objects(&Insertable::PROBES),
                    Objects(&Insertable::SKY),
                ],
                &[Objects(&Insertable::LENS)],
                &[Objects(&Insertable::VOLUMES)],
            ],
        ),
        Sub(
            Some(icons::SPARKLE),
            "Effects",
            &[&[
                Objects(&Insertable::EFFECTS),
                Objects(&Insertable::BREAKING),
                Objects(&Insertable::ANIMATION),
            ]],
        ),
        Sub(
            Some(icons::SPEAKER_HIGH),
            "Audio",
            &[&[
                Objects(&Insertable::AUDIO),
                Sub(
                    None,
                    "Sound effect",
                    &[&[Objects(&Insertable::SOUND_EFFECTS)]],
                ),
            ]],
        ),
        Sub(
            Some(icons::GAME_CONTROLLER),
            "Gameplay",
            &[
                &[
                    Objects(&Insertable::HUMANOIDS),
                    Objects(&Insertable::CHARACTERS),
                    Objects(&Insertable::HEALTH),
                    Objects(&Insertable::INTERACTION),
                    Objects(&Insertable::SEATS),
                    Objects(&[Insertable::Coin]),
                ],
                &[
                    Objects(&Insertable::SPAWNING),
                    Objects(&Insertable::TOOLS),
                    Objects(&Insertable::VEHICLES),
                    Objects(&Insertable::NATURE),
                    Objects(&Insertable::AGENTS),
                    Objects(&Insertable::SPLINES),
                    Objects(&Insertable::CHECKPOINTS),
                    Objects(&Insertable::CAMERAS),
                ],
            ],
        ),
        Sub(Some(icons::LAYOUT), "UI", &[&[Objects(&Insertable::UI)]]),
        Sub(
            Some(icons::HASH),
            "Value",
            &[&[Objects(&Insertable::VALUES)]],
        ),
    ],
    &[
        Scripts,
        Sub(
            Some(icons::BROADCAST),
            "Events",
            &[&[
                Objects(&[Insertable::RemoteEvent]),
                Objects(&Insertable::MESSENGERS),
            ]],
        ),
    ],
];

/// A filtered menu of this many items or fewer has no submenus.
const FLAT_ITEMS: usize = 12;

/// A line of a planned menu.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Line {
    Object(Insertable),
    Script(ClassName),
    Separator,
    Sub(Option<&'static str>, &'static str, Vec<Line>),
}

/// Which items a menu shows.
pub(super) enum Filter {
    /// Everything: All Objects ▸.
    All,
    /// What goes inside a row of this kind.
    In(Place),
}

impl Filter {
    fn object(&self, what: Insertable) -> bool {
        match self {
            Filter::All => true,
            Filter::In(place) => place.takes(what),
        }
    }

    fn script(&self, class: ClassName) -> bool {
        match self {
            Filter::All => true,
            Filter::In(place) => place.takes_script(class),
        }
    }
}

/// The menu's lines for `filter`. A submenu left with one item shows the
/// item instead; a menu of [`FLAT_ITEMS`] or fewer has no submenus; and a
/// submenu holding at least half the items opens at the top, so a
/// Frame's menu starts with its UI, one click away.
pub(super) fn plan(filter: &Filter) -> Vec<Line> {
    let total: usize = MENU
        .iter()
        .flat_map(|section| section.iter())
        .map(|entry| count(entry, filter))
        .sum();
    if total <= FLAT_ITEMS {
        return lines(&leaf_sections(MENU), filter);
    }
    let sections: Vec<Vec<&Entry>> = MENU
        .iter()
        .map(|section| section.iter().collect())
        .collect();
    let mut out = lines(&sections, filter);
    let biggest = out
        .iter()
        .enumerate()
        .filter_map(|(index, line)| match line {
            Line::Sub(_, _, inner) => Some((index, items(inner))),
            _ => None,
        })
        .max_by_key(|&(_, count)| count);
    if let Some((index, count)) = biggest
        && count * 2 >= total
        && let Line::Sub(_, _, inner) = out.remove(index)
    {
        // The rest follows it, without a separator first, last or twice.
        let mut rest = Vec::new();
        for line in out {
            if line == Line::Separator && rest.last().is_none_or(|last| *last == Line::Separator) {
                continue;
            }
            rest.push(line);
        }
        if rest.last() == Some(&Line::Separator) {
            rest.pop();
        }
        let mut opened = inner;
        if !rest.is_empty() {
            opened.push(Line::Separator);
            opened.extend(rest);
        }
        return opened;
    }
    out
}

/// How many items `lines` holds, in submenus too.
pub(super) fn items(lines: &[Line]) -> usize {
    lines
        .iter()
        .map(|line| match line {
            Line::Object(_) | Line::Script(_) => 1,
            Line::Separator => 0,
            Line::Sub(_, _, inner) => items(inner),
        })
        .sum()
}

/// How many of `entry`'s items `filter` shows.
fn count(entry: &Entry, filter: &Filter) -> usize {
    match entry {
        Objects(list) => list.iter().filter(|&&what| filter.object(what)).count(),
        Scripts => SCRIPT_CLASSES
            .iter()
            .filter(|&&class| filter.script(class))
            .count(),
        Sub(_, _, sections) => sections
            .iter()
            .flat_map(|section| section.iter())
            .map(|entry| count(entry, filter))
            .sum(),
    }
}

/// `sections` with every submenu's sections in its place, so nothing is
/// left in a submenu.
fn leaf_sections(sections: &'static [&'static [Entry]]) -> Vec<Vec<&'static Entry>> {
    let mut out = Vec::new();
    for section in sections {
        let mut current = Vec::new();
        for entry in section.iter() {
            if let Sub(_, _, inner) = entry {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
                out.extend(leaf_sections(inner));
            } else {
                current.push(entry);
            }
        }
        if !current.is_empty() {
            out.push(current);
        }
    }
    out
}

/// The lines of `sections`, with a separator between those that show
/// anything.
fn lines(sections: &[Vec<&Entry>], filter: &Filter) -> Vec<Line> {
    let mut out = Vec::new();
    for section in sections {
        let mut part = Vec::new();
        for entry in section {
            entry_lines(entry, filter, &mut part);
        }
        if part.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(Line::Separator);
        }
        out.extend(part);
    }
    out
}

fn entry_lines(entry: &Entry, filter: &Filter, out: &mut Vec<Line>) {
    match entry {
        Objects(list) => out.extend(
            list.iter()
                .copied()
                .filter(|&what| filter.object(what))
                .map(Line::Object),
        ),
        Scripts => out.extend(
            SCRIPT_CLASSES
                .iter()
                .copied()
                .filter(|&class| filter.script(class))
                .map(Line::Script),
        ),
        Sub(icon, label, sections) => {
            let sections: Vec<Vec<&Entry>> = sections
                .iter()
                .map(|section| section.iter().collect())
                .collect();
            let inner = lines(&sections, filter);
            match items(&inner) {
                0 => {}
                1 => out.extend(inner),
                _ => out.push(Line::Sub(*icon, label, inner)),
            }
        }
    }
}

/// Shows `lines`, noting the item clicked in `chosen`.
pub(super) fn draw(ui: &mut egui::Ui, lines: &[Line], chosen: &mut Option<RowCommand>) {
    for line in lines {
        match line {
            Line::Object(what) => {
                let hover = match what {
                    Insertable::RemoteEvent => REMOTE_EVENT_HOVER.to_string(),
                    Insertable::Messenger(class) => messenger_hover(*class).to_string(),
                    _ => insert_hint(*what),
                };
                if ui
                    .button(insert_item(ui, *what))
                    .on_hover_text(hover)
                    .clicked()
                {
                    *chosen = Some(RowCommand::Insert(*what));
                }
            }
            Line::Script(class) => {
                let icon = egui::RichText::new(theme::class_icon(*class))
                    .color(theme::class_color(*class, ui.visuals()));
                if ui
                    .button((icon, class.as_str()))
                    .on_hover_text(script_hover(*class))
                    .clicked()
                {
                    *chosen = Some(RowCommand::InsertScript(*class));
                }
            }
            Line::Separator => {
                ui.separator();
            }
            Line::Sub(icon, label, inner) => {
                crate::widgets::menu_button(ui, *icon, label, |ui| draw(ui, inner, chosen));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::PartType;

    /// Every item in `lines`, in submenus too.
    fn flatten(lines: &[Line]) -> Vec<Line> {
        lines
            .iter()
            .flat_map(|line| match line {
                Line::Sub(_, _, inner) => flatten(inner),
                Line::Separator => Vec::new(),
                item => vec![item.clone()],
            })
            .collect()
    }

    fn submenus(lines: &[Line]) -> Vec<&'static str> {
        lines
            .iter()
            .filter_map(|line| match line {
                Line::Sub(_, label, _) => Some(*label),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn all_objects_keeps_the_whole_menu_and_its_submenus() {
        let all = plan(&Filter::All);
        let items = flatten(&all);
        assert!(items.contains(&Line::Object(Insertable::Part(PartType::Block))));
        assert!(items.contains(&Line::Object(Insertable::Team)));
        assert!(items.contains(&Line::Script(ClassName::LocalScript)));
        assert!(items.contains(&Line::Object(Insertable::RemoteEvent)));
        // Nothing twice.
        for item in &items {
            assert_eq!(
                items.iter().filter(|other| *other == item).count(),
                1,
                "{item:?}"
            );
        }
        assert_eq!(
            submenus(&all),
            [
                "Lighting & Sky",
                "Effects",
                "Audio",
                "Gameplay",
                "UI",
                "Value",
                "Events"
            ]
        );
        assert_eq!(all[0], Line::Object(Insertable::Part(PartType::Block)));
    }

    #[test]
    fn starter_player_offers_only_a_local_script() {
        assert_eq!(
            plan(&Filter::In(Place::PlayerScripts)),
            [Line::Script(ClassName::LocalScript)]
        );
        assert_eq!(
            plan(&Filter::In(Place::ServerScripts)),
            [Line::Script(ClassName::Script)]
        );
        assert!(plan(&Filter::In(Place::Unsaved)).is_empty());
    }

    #[test]
    fn a_small_menu_has_no_submenus() {
        let lighting = plan(&Filter::In(Place::Lighting));
        assert!(submenus(&lighting).is_empty());
        // The sky objects (Weathering among them) and the lens effects.
        assert_eq!(items(&lighting), 16);
        assert_eq!(lighting[0], Line::Object(Insertable::Atmosphere));
        assert!(lighting.contains(&Line::Separator));
        assert_ne!(lighting.last(), Some(&Line::Separator));
    }

    #[test]
    fn a_frame_shows_its_ui_one_click_away() {
        let ui = plan(&Filter::In(Place::Ui));
        assert_eq!(ui[0], Line::Object(Insertable::Frame));
        assert!(ui.contains(&Line::Object(Insertable::TextButton)));
        assert_eq!(submenus(&ui), ["Value"]);
        assert!(!flatten(&ui).contains(&Line::Object(Insertable::Part(PartType::Block))));
    }

    #[test]
    fn a_part_offers_what_goes_on_a_part() {
        let part = plan(&Filter::In(Place::Part));
        let items = flatten(&part);
        assert!(!items.contains(&Line::Object(Insertable::Part(PartType::Block))));
        assert!(!items.contains(&Line::Object(Insertable::Frame)));
        assert!(!items.contains(&Line::Object(Insertable::Atmosphere)));
        // The Attachment is one click away, as it was.
        assert!(part.contains(&Line::Object(Insertable::Attachment)));
        // A submenu with one item left shows the item instead (Audio's Sound).
        assert!(part.contains(&Line::Object(Insertable::Sound)));
        assert!(!submenus(&part).contains(&"Audio"));
        // No separator first, last or twice in a row.
        assert_ne!(part.first(), Some(&Line::Separator));
        assert_ne!(part.last(), Some(&Line::Separator));
        assert!(
            part.windows(2)
                .all(|pair| pair != [Line::Separator, Line::Separator])
        );
    }

    #[test]
    fn snapshot_of_menus_by_place() {
        let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") else {
            return;
        };
        let places = [
            ("Part", Place::Part),
            ("Panel", Place::Ui),
            ("Lighting", Place::Lighting),
            ("StarterPlayer", Place::PlayerSetup),
            ("Workspace", Place::Workspace),
        ];
        crate::snapshot::snapshot(
            &std::path::PathBuf::from(folder).join("explorer-insert-by-place.png"),
            egui::vec2(1100.0, 640.0),
            vec![Vec::new(); 3],
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        for (name, place) in places {
                            ui.vertical(|ui| {
                                ui.set_width(200.0);
                                ui.strong(name);
                                let mut chosen = None;
                                draw(ui, &plan(&Filter::In(place)), &mut chosen);
                            });
                        }
                    });
                });
            },
        );
    }
}
