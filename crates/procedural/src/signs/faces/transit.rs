//! The faces of a transit line's signs (`transit::signs`): its badge, the
//! pylon that names a station and the lines calling there, the
//! platform's arrival board, a bus's headsigns and a bus stop's flag.
//!
//! The look is Axcenity's own: a coloured disc with the line's letter, a
//! charcoal pylon topped by a train-front pictogram on a white tile, and
//! a black board with amber words. Sizes follow common station practice:
//! a pylon about 2.7 m tall, a board about 1.5 m wide, words big enough to
//! read from a few car lengths away.

use super::super::canvas::{Rgb, circle, rect, rounded, text_width};
use super::{Drawn, Face, WHITE, canvas, kept, rect_of};
use glam::Vec2;
use std::sync::Arc;

/// The pylon's charcoal.
const CHARCOAL: Rgb = [0.1, 0.105, 0.115];
/// The board's screen, its frame and its words.
const SCREEN: Rgb = [0.015, 0.015, 0.018];
const FRAME: Rgb = [0.16, 0.16, 0.17];
const AMBER: Rgb = [1.0, 0.66, 0.12];
const DIM_AMBER: Rgb = [0.62, 0.42, 0.1];

/// A line as its signs show it: its badge's letters and colour, and its
/// name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Badge {
    pub letters: String,
    pub color: Rgb,
    pub name: String,
}

impl Badge {
    fn key(&self) -> String {
        format!("{}:{:?}:{}", self.letters, self.color, self.name)
    }
}

/// One row of an arrival board: the line, where its trains go, and when.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BoardRow {
    pub badge: Badge,
    pub destination: String,
    pub when: String,
}

/// Inches across a pylon and a board.
pub(crate) const PYLON: Vec2 = Vec2::new(30.0, 100.0);
pub(crate) const BOARD: Vec2 = Vec2::new(60.0, 20.0);
/// The most rows a board shows.
pub(crate) const BOARD_ROWS: usize = 3;

/// White or black, whichever reads better on `color`.
fn ink_on(color: Rgb) -> Rgb {
    let light = 0.299 * color[0] + 0.587 * color[1] + 0.114 * color[2];
    if light > 0.62 {
        [0.04, 0.04, 0.045]
    } else {
        WHITE
    }
}

/// Paints `badge` as a disc `radius` inches round `middle` on `c`: the
/// line's colour with a thin white ring inside its edge and its letters
/// in the middle.
fn disc(c: &mut super::Canvas, badge: &Badge, middle: Vec2, radius: f32) {
    let ink = ink_on(badge.color);
    c.fill(&[circle(middle, radius)], &[], badge.color);
    c.fill(
        &[circle(middle, radius * 0.9)],
        &[circle(middle, radius * 0.84)],
        ink,
    );
    let letters: String = badge.letters.trim().chars().take(2).collect();
    let cap = radius
        * if letters.chars().count() > 1 {
            0.78
        } else {
            0.98
        };
    c.text(
        &letters,
        middle - Vec2::new(0.0, cap / 2.0),
        cap,
        radius * 1.3,
        ink,
    );
}

/// A train's front, the pictogram on a pylon's tile, `size` inches tall
/// round `middle`: its body, windscreen and lamps, on two rails.
fn train_front(c: &mut super::Canvas, middle: Vec2, size: f32, ink: Rgb, ground: Rgb) {
    let w = size * 0.62;
    let body = rounded(
        &rect(
            middle + Vec2::new(-w / 2.0, -size * 0.36),
            middle + Vec2::new(w / 2.0, size * 0.5),
        ),
        size * 0.12,
    );
    c.fill(&[body], &[], ink);
    let screen = rounded(
        &rect(
            middle + Vec2::new(-w * 0.36, size * 0.08),
            middle + Vec2::new(w * 0.36, size * 0.38),
        ),
        size * 0.04,
    );
    c.fill(&[screen], &[], ground);
    for x in [-w * 0.27, w * 0.27] {
        c.fill(
            &[circle(middle + Vec2::new(x, -size * 0.16), size * 0.06)],
            &[],
            ground,
        );
    }
    // The skirt's feet, and the rails under them.
    for x in [-w * 0.3, w * 0.3] {
        let foot = rect(
            middle + Vec2::new(x - size * 0.05, -size * 0.44),
            middle + Vec2::new(x + size * 0.05, -size * 0.36),
        );
        c.fill(&[foot], &[], ink);
    }
    let rail = rect(
        middle + Vec2::new(-size * 0.48, -size * 0.5),
        middle + Vec2::new(size * 0.48, -size * 0.46),
    );
    c.fill(&[rail], &[], ink);
}

/// `text` broken into lines no wider than `widest` inches at `cap`, at
/// most `most` of them (the last holding the rest).
fn wrap(text: &str, cap: f32, widest: f32, most: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let full = lines.len() >= most;
        match lines.last_mut() {
            Some(line) if full || text_width(&format!("{line} {word}"), cap) <= widest => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

/// The most lines a pylon lists.
pub(crate) const PYLON_LINES: usize = 7;

/// A station's pylon, 30 by 100 in, two-faced: the pictogram on a white
/// tile at its top, the station's `name` under it in white, then each
/// line calling there, its disc and its name.
pub(crate) fn station_pylon(name: &str, badges: &[Badge]) -> Arc<Face> {
    let name = name.trim().to_owned();
    let badges = badges.to_vec();
    let key = badges.iter().map(Badge::key).collect::<Vec<_>>().join(",");
    kept(format!("station pylon|{name}|{key}"), move || {
        let size = PYLON;
        let top = size.y / 2.0;
        let mut c = canvas(size, CHARCOAL);
        // The tile, 24 in square, 3 in down from the top.
        let tile = 24.0;
        let tile_middle = Vec2::new(0.0, top - 3.0 - tile / 2.0);
        c.fill(
            &[rounded(
                &rect(
                    tile_middle - Vec2::splat(tile / 2.0),
                    tile_middle + Vec2::splat(tile / 2.0),
                ),
                2.5,
            )],
            &[],
            WHITE,
        );
        train_front(&mut c, tile_middle, tile * 0.72, CHARCOAL, WHITE);
        // The name, up to three lines.
        let cap = 3.6;
        let widest = size.x - 5.0;
        let lines = wrap(&name, cap, widest, 3);
        let mut foot = top - 3.0 - tile - 4.0 - cap;
        for line in &lines {
            c.text(line, Vec2::new(0.0, foot), cap, widest, WHITE);
            foot -= cap * 1.5;
        }
        // A rule, then each line's disc and name, one under another.
        let rule_y = foot + cap * 0.3 - 1.5;
        c.fill(
            &[rect(
                Vec2::new(-size.x / 2.0 + 3.0, rule_y - 0.15),
                Vec2::new(size.x / 2.0 - 3.0, rule_y + 0.15),
            )],
            &[],
            [0.5, 0.5, 0.52],
        );
        let r = 3.2;
        let pitch = 2.0 * r + 1.6;
        let left = -size.x / 2.0 + 2.5;
        let name_cap = 2.4;
        for (row, badge) in badges.iter().take(PYLON_LINES).enumerate() {
            let y = rule_y - 2.5 - r - row as f32 * pitch;
            disc(&mut c, badge, Vec2::new(left + r, y), r);
            let from = left + 2.0 * r + 1.2;
            let widest = size.x / 2.0 - 2.0 - from;
            let wide = text_width(&badge.name, name_cap).min(widest);
            c.text(
                &badge.name,
                Vec2::new(from + wide / 2.0, y - name_cap / 2.0),
                name_cap,
                widest,
                WHITE,
            );
        }
        let mut drawn = Drawn::new(rect_of(size), size, c, Vec::new());
        drawn.two_faced = true;
        drawn
    })
}

/// A platform's arrival board, 60 by 20 in: up to [`BOARD_ROWS`] rows on
/// a black screen in a grey frame, each the line's disc, where it goes in
/// amber, and when on the right. With no rows it says there's no service.
pub(crate) fn arrival_board(rows: &[BoardRow]) -> Arc<Face> {
    let rows: Vec<BoardRow> = rows.iter().take(BOARD_ROWS).cloned().collect();
    let key = rows
        .iter()
        .map(|r| format!("{}>{}>{}", r.badge.key(), r.destination, r.when))
        .collect::<Vec<_>>()
        .join(";");
    kept(format!("arrival board|{key}"), move || {
        let size = BOARD;
        let mut c = canvas(size, FRAME);
        let inner = 1.2;
        c.fill(
            &[rect(
                -size / 2.0 + Vec2::splat(inner),
                size / 2.0 - Vec2::splat(inner),
            )],
            &[],
            SCREEN,
        );
        let left = -size.x / 2.0 + inner;
        let right = size.x / 2.0 - inner;
        if rows.is_empty() {
            let cap = 2.6;
            c.text(
                "No service",
                Vec2::new(0.0, -cap / 2.0),
                cap,
                size.x - 8.0,
                DIM_AMBER,
            );
        }
        let pitch = (size.y - 2.0 * inner) / BOARD_ROWS as f32;
        for (k, row) in rows.iter().enumerate() {
            let middle_y = size.y / 2.0 - inner - pitch * (k as f32 + 0.5);
            let r = pitch * 0.36;
            disc(&mut c, &row.badge, Vec2::new(left + 1.2 + r, middle_y), r);
            let cap = pitch * 0.4;
            // When, on the right; where, from after the disc to it.
            let when_wide = text_width(&row.when, cap).min(14.0);
            c.text(
                &row.when,
                Vec2::new(right - 1.2 - when_wide / 2.0, middle_y - cap / 2.0),
                cap,
                14.0,
                AMBER,
            );
            let from = left + 2.4 + 2.0 * r + 1.0;
            let widest = (right - 1.2 - when_wide - 2.0) - from;
            let wide = text_width(&row.destination, cap).min(widest);
            c.text(
                &row.destination,
                Vec2::new(from + wide / 2.0, middle_y - cap / 2.0),
                cap,
                widest,
                AMBER,
            );
        }
        let mut drawn = Drawn::new(rect_of(size), size, c, Vec::new());
        drawn.two_faced = true;
        drawn
    })
}

/// A bus's front, the pictogram on a bus stop's flag, `size` inches tall
/// round `middle`: its body with a deep windscreen, the destination sign
/// over it, lamps and wheels.
fn bus_front(c: &mut super::Canvas, middle: Vec2, size: f32, ink: Rgb, ground: Rgb) {
    let w = size * 0.72;
    let body = rounded(
        &rect(
            middle + Vec2::new(-w / 2.0, -size * 0.34),
            middle + Vec2::new(w / 2.0, size * 0.5),
        ),
        size * 0.1,
    );
    c.fill(&[body], &[], ink);
    // Its destination sign, then the windscreen under it.
    let sign = rect(
        middle + Vec2::new(-w * 0.38, size * 0.36),
        middle + Vec2::new(w * 0.38, size * 0.44),
    );
    c.fill(&[sign], &[], ground);
    let screen = rounded(
        &rect(
            middle + Vec2::new(-w * 0.42, -size * 0.02),
            middle + Vec2::new(w * 0.42, size * 0.31),
        ),
        size * 0.04,
    );
    c.fill(&[screen], &[], ground);
    for x in [-w * 0.32, w * 0.32] {
        c.fill(
            &[circle(middle + Vec2::new(x, -size * 0.18), size * 0.055)],
            &[],
            ground,
        );
        // A wheel under each corner.
        let wheel = rounded(
            &rect(
                middle + Vec2::new(x - size * 0.07, -size * 0.5),
                middle + Vec2::new(x + size * 0.07, -size * 0.3),
            ),
            size * 0.03,
        );
        c.fill(&[wheel], &[], ink);
    }
}

/// Inches across a bus stop's flag.
pub(crate) const BUS_FLAG: Vec2 = Vec2::new(18.0, 30.0);
/// The most lines a bus stop's flag lists.
pub(crate) const BUS_FLAG_LINES: usize = 4;

/// A bus stop's flag, 18 by 30 in, two-faced: a charcoal head with the
/// bus pictogram on a white tile and BUS STOP, then on white the stop's
/// `name` and each line calling there, its badge on a tile of its colour
/// and its name.
pub(crate) fn bus_stop_flag(name: &str, badges: &[Badge]) -> Arc<Face> {
    let name = name.trim().to_owned();
    let badges = badges.to_vec();
    let key = badges.iter().map(Badge::key).collect::<Vec<_>>().join(",");
    kept(format!("bus stop flag|{name}|{key}"), move || {
        let size = BUS_FLAG;
        let (top, left) = (size.y / 2.0, -size.x / 2.0);
        let mut c = canvas(size, WHITE);
        // The head: a third of the flag.
        let head = 10.5;
        c.fill(
            &[rect(Vec2::new(left, top - head), Vec2::new(-left, top))],
            &[],
            CHARCOAL,
        );
        let tile = 6.4;
        let tile_middle = Vec2::new(0.0, top - 1.0 - tile / 2.0);
        c.fill(
            &[rounded(
                &rect(
                    tile_middle - Vec2::splat(tile / 2.0),
                    tile_middle + Vec2::splat(tile / 2.0),
                ),
                1.0,
            )],
            &[],
            WHITE,
        );
        bus_front(&mut c, tile_middle, tile * 0.74, CHARCOAL, WHITE);
        let cap = 2.0;
        c.text(
            "BUS STOP",
            Vec2::new(0.0, top - head + 0.9),
            cap,
            size.x - 2.0,
            WHITE,
        );
        // The stop's name, up to two lines.
        let cap = 1.9;
        let widest = size.x - 2.4;
        let mut foot = top - head - 1.4 - cap;
        for line in wrap(&name, cap, widest, 2) {
            c.text(&line, Vec2::new(0.0, foot), cap, widest, CHARCOAL);
            foot -= cap * 1.45;
        }
        c.fill(
            &[rect(
                Vec2::new(left + 1.2, foot + cap * 0.55 - 0.12),
                Vec2::new(-left - 1.2, foot + cap * 0.55 + 0.12),
            )],
            &[],
            [0.62, 0.62, 0.64],
        );
        // Each line: its badge on a tile, its name beside it.
        let tall = 2.6;
        let pitch = tall + 0.9;
        let name_cap = 1.4;
        for (row, badge) in badges.iter().take(BUS_FLAG_LINES).enumerate() {
            let y = foot - 0.2 - tall / 2.0 - row as f32 * pitch;
            let letters: String = badge.letters.trim().chars().take(3).collect();
            let wide = tall
                * if letters.chars().count() > 1 {
                    1.5
                } else {
                    1.0
                };
            let x0 = left + 1.2;
            c.fill(
                &[rounded(
                    &rect(
                        Vec2::new(x0, y - tall / 2.0),
                        Vec2::new(x0 + wide, y + tall / 2.0),
                    ),
                    0.4,
                )],
                &[],
                badge.color,
            );
            let cap = tall * 0.62;
            c.text(
                &letters,
                Vec2::new(x0 + wide / 2.0, y - cap / 2.0),
                cap,
                wide * 0.9,
                ink_on(badge.color),
            );
            let from = x0 + wide + 0.8;
            let widest = -left - 1.0 - from;
            let shown = text_width(&badge.name, name_cap).min(widest);
            c.text(
                &badge.name,
                Vec2::new(from + shown / 2.0, y - name_cap / 2.0),
                name_cap,
                widest,
                CHARCOAL,
            );
        }
        let mut drawn = Drawn::new(rect_of(size), size, c, Vec::new());
        drawn.two_faced = true;
        drawn
    })
}

/// A bus's headsign, `size` inches: amber words on black, lit, with the
/// line's badge on a tile of its colour at the left; with no `words`
/// (the back sign) only the badge, larger, in amber.
pub(crate) fn headsign(badge: &Badge, words: &str, size: Vec2) -> Arc<Face> {
    let key = format!(
        "headsign|{}|{words}|{:.1}x{:.1}",
        badge.key(),
        size.x,
        size.y
    );
    let (badge, words) = (badge.clone(), words.to_owned());
    kept(key, move || {
        let mut c = canvas(size, SCREEN);
        let pad = size.y * 0.12;
        let tall = size.y - 2.0 * pad;
        let letters: String = badge.letters.trim().chars().take(3).collect();
        if words.trim().is_empty() {
            let cap = tall * 0.8;
            c.text(
                &letters,
                Vec2::new(0.0, -cap / 2.0),
                cap,
                size.x - 2.0 * pad,
                AMBER,
            );
        } else {
            let left = -size.x / 2.0 + pad;
            let wide = tall
                * if letters.chars().count() > 1 {
                    1.6
                } else {
                    1.0
                };
            let tile = rounded(
                &rect(
                    Vec2::new(left, -tall / 2.0),
                    Vec2::new(left + wide, tall / 2.0),
                ),
                tall * 0.12,
            );
            c.fill(&[tile], &[], badge.color);
            let cap = tall * 0.7;
            c.text(
                &letters,
                Vec2::new(left + wide / 2.0, -cap / 2.0),
                cap,
                wide * 0.9,
                ink_on(badge.color),
            );
            let from = left + wide + pad * 1.5;
            let widest = size.x / 2.0 - pad - from;
            let cap = tall * 0.62;
            let shown = text_width(&words, cap).min(widest);
            c.text(
                &words,
                Vec2::new(from + shown / 2.0, -cap / 2.0),
                cap,
                widest,
                AMBER,
            );
        }
        Drawn::new(rect_of(size), size, c, Vec::new())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copper() -> Badge {
        Badge {
            letters: "C".into(),
            color: [0.72, 0.42, 0.2],
            name: "Copper Line".into(),
        }
    }

    #[test]
    fn faces_are_kept_by_what_they_show() {
        let a = station_pylon("Elm Park", &[copper()]);
        let b = station_pylon("Elm Park", &[copper()]);
        assert!(Arc::ptr_eq(&a, &b));
        let teal = Badge {
            letters: "T".into(),
            color: [0.1, 0.5, 0.5],
            name: "Teal Line".into(),
        };
        let c = station_pylon("Elm Park", &[copper(), teal]);
        assert!(!Arc::ptr_eq(&a, &c));
        assert_eq!(a.size, PYLON);
        assert!(a.two_faced);
    }

    #[test]
    fn a_board_shows_at_most_three_rows() {
        let row = |d: &str| BoardRow {
            badge: copper(),
            destination: d.into(),
            when: "6 min".into(),
        };
        let rows: Vec<BoardRow> = ["A", "B", "C", "D"].iter().map(|d| row(d)).collect();
        let three = arrival_board(&rows[..3]);
        let four = arrival_board(&rows);
        assert!(Arc::ptr_eq(&three, &four));
        assert_eq!(three.size, BOARD);
    }

    #[test]
    fn long_names_wrap_and_short_ones_dont() {
        assert_eq!(wrap("Elm Park", 3.4, 25.0, 3).len(), 1);
        let long = wrap("Harbor Point and Old Mill Street", 3.4, 25.0, 3);
        assert!(long.len() > 1 && long.len() <= 3, "{long:?}");
        assert_eq!(long.join(" "), "Harbor Point and Old Mill Street");
    }

    #[test]
    fn a_bus_stop_flag_is_kept_by_its_stop_and_lines() {
        let a = bus_stop_flag("Mill Lane", &[copper()]);
        assert!(Arc::ptr_eq(&a, &bus_stop_flag("Mill Lane", &[copper()])));
        assert!(!Arc::ptr_eq(&a, &bus_stop_flag("Quarry Road", &[copper()])));
        assert_eq!(a.size, BUS_FLAG);
        assert!(a.two_faced);
    }

    #[test]
    fn letters_read_on_light_and_dark_lines() {
        assert_eq!(ink_on([0.1, 0.2, 0.5]), WHITE);
        assert_ne!(ink_on([0.98, 0.85, 0.2]), WHITE);
    }
}
