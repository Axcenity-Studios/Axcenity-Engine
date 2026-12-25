//! What hangs on a sign gantry ([`gantries`](super::gantries)): a lane
//! control signal over each lane, and a message board over each way's
//! lanes, from [`gantry_mounts`](super::gantry_mounts). Sizes are real
//! ones, in millimetres ([`MM`]).
//!
//! A lane control signal is a black aluminium box with a 760 mm (30 in)
//! square face, its visor round the top and sides, hung under the
//! truss's bottom chord on two pipe hangers, its LEDs showing a green
//! arrow pointing down at the lane (the lane is open). A message board is
//! a front-access cabinet in front of the truss, centred on its depth,
//! its black face carrying an amber LED matrix: three lines of 5 × 7 dot
//! characters 350 mm tall, on 50 mm pitch, showing `GantryMessage` (each
//! "/" starts a new line; letters, digits and a little punctuation, the
//! rest left blank). Each lit LED is a little square of Neon; the dark
//! ones aren't drawn, the face behind them is black.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::steel::{self, MM};
use super::{GantryMount, PropSettings, add, gantry_mounts, piece, put};
use crate::junctions::Cuts;
use crate::paths::PathSettings;
use crate::roads::Piece;

/// The bottom chord's radius (114 mm tubes, as the truss's).
const CHORD: f64 = 57.0;
/// The truss's outside depth: a board is centred on it.
const TRUSS: f64 = 1500.0;
/// A lane signal's face (square), its box's depth, its visor's reach and
/// thickness, and the gap from the chord's underside to its top.
const HEAD: f64 = 760.0;
const HEAD_DEEP: f64 = 280.0;
const VISOR: [f64; 2] = [220.0, 4.0];
const HANG: f64 = 120.0;
/// How far an LED stands proud of its panel, mm.
const LED_DEEP: f64 = 3.0;
/// The arrow's LEDs: their pitch and size, inside a circle this wide.
const ARROW_PITCH: f64 = 26.0;
const ARROW_DOT: f64 = 17.0;
const ARROW_ROUND: f64 = 330.0;
/// A message board: its LEDs' pitch and size, the border round the
/// matrix, its cabinet's depth and how far in front of the truss it
/// stands, the most characters a line holds, and the narrowest and widest
/// it's made.
const PITCH: f64 = 50.0;
const DOT: f64 = 36.0;
const BORDER: f64 = 260.0;
const BOARD_DEEP: f64 = 620.0;
const BOARD_OFF: f64 = 60.0;
const BOARD_WIDE: [f64; 2] = [4500.0, 8800.0];
/// Lines a board shows.
const LINES: usize = 3;

const BLACK: Color3 = Color3::new(0.04, 0.04, 0.045);
const CABINET: Color3 = Color3::new(0.5, 0.51, 0.52);
const STEEL_TINT: Color3 = Color3::new(0.8, 0.81, 0.82);
const GREEN: Color3 = Color3::new(0.25, 1.0, 0.55);
const AMBER: Color3 = Color3::new(1.0, 0.66, 0.12);

/// The message a board shows when `GantryMessage` isn't set.
pub const DEFAULT_MESSAGE: &str = "ROAD WORK AHEAD/EXPECT DELAYS";

/// A 5 × 7 dot character, top row first (`#` lit), or `None` for one the
/// boards can't show.
fn glyph(c: char) -> Option<[&'static str; 7]> {
    Some(match c.to_ascii_uppercase() {
        'A' => [
            " ### ", "#   #", "#   #", "#####", "#   #", "#   #", "#   #",
        ],
        'B' => [
            "#### ", "#   #", "#   #", "#### ", "#   #", "#   #", "#### ",
        ],
        'C' => [
            " ### ", "#   #", "#    ", "#    ", "#    ", "#   #", " ### ",
        ],
        'D' => [
            "#### ", "#   #", "#   #", "#   #", "#   #", "#   #", "#### ",
        ],
        'E' => [
            "#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#####",
        ],
        'F' => [
            "#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#    ",
        ],
        'G' => [
            " ### ", "#   #", "#    ", "# ###", "#   #", "#   #", " ####",
        ],
        'H' => [
            "#   #", "#   #", "#   #", "#####", "#   #", "#   #", "#   #",
        ],
        'I' => [
            " ### ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### ",
        ],
        'J' => [
            "  ###", "   # ", "   # ", "   # ", "   # ", "#  # ", " ##  ",
        ],
        'K' => [
            "#   #", "#  # ", "# #  ", "##   ", "# #  ", "#  # ", "#   #",
        ],
        'L' => [
            "#    ", "#    ", "#    ", "#    ", "#    ", "#    ", "#####",
        ],
        'M' => [
            "#   #", "## ##", "# # #", "# # #", "#   #", "#   #", "#   #",
        ],
        'N' => [
            "#   #", "#   #", "##  #", "# # #", "#  ##", "#   #", "#   #",
        ],
        'O' => [
            " ### ", "#   #", "#   #", "#   #", "#   #", "#   #", " ### ",
        ],
        'P' => [
            "#### ", "#   #", "#   #", "#### ", "#    ", "#    ", "#    ",
        ],
        'Q' => [
            " ### ", "#   #", "#   #", "#   #", "# # #", "#  # ", " ## #",
        ],
        'R' => [
            "#### ", "#   #", "#   #", "#### ", "# #  ", "#  # ", "#   #",
        ],
        'S' => [
            " ####", "#    ", "#    ", " ### ", "    #", "    #", "#### ",
        ],
        'T' => [
            "#####", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", "  #  ",
        ],
        'U' => [
            "#   #", "#   #", "#   #", "#   #", "#   #", "#   #", " ### ",
        ],
        'V' => [
            "#   #", "#   #", "#   #", "#   #", "#   #", " # # ", "  #  ",
        ],
        'W' => [
            "#   #", "#   #", "#   #", "# # #", "# # #", "# # #", " # # ",
        ],
        'X' => [
            "#   #", "#   #", " # # ", "  #  ", " # # ", "#   #", "#   #",
        ],
        'Y' => [
            "#   #", "#   #", " # # ", "  #  ", "  #  ", "  #  ", "  #  ",
        ],
        'Z' => [
            "#####", "    #", "   # ", "  #  ", " #   ", "#    ", "#####",
        ],
        '0' => [
            " ### ", "#   #", "#  ##", "# # #", "##  #", "#   #", " ### ",
        ],
        '1' => [
            "  #  ", " ##  ", "  #  ", "  #  ", "  #  ", "  #  ", " ### ",
        ],
        '2' => [
            " ### ", "#   #", "    #", "   # ", "  #  ", " #   ", "#####",
        ],
        '3' => [
            "#####", "   # ", "  #  ", "   # ", "    #", "#   #", " ### ",
        ],
        '4' => [
            "   # ", "  ## ", " # # ", "#  # ", "#####", "   # ", "   # ",
        ],
        '5' => [
            "#####", "#    ", "#### ", "    #", "    #", "#   #", " ### ",
        ],
        '6' => [
            "  ## ", " #   ", "#    ", "#### ", "#   #", "#   #", " ### ",
        ],
        '7' => [
            "#####", "    #", "   # ", "  #  ", " #   ", " #   ", " #   ",
        ],
        '8' => [
            " ### ", "#   #", "#   #", " ### ", "#   #", "#   #", " ### ",
        ],
        '9' => [
            " ### ", "#   #", "#   #", " ####", "    #", "   # ", " ##  ",
        ],
        '-' => [
            "     ", "     ", "     ", "#####", "     ", "     ", "     ",
        ],
        '.' => [
            "     ", "     ", "     ", "     ", "     ", " ##  ", " ##  ",
        ],
        ',' => [
            "     ", "     ", "     ", "     ", " ##  ", "  #  ", " #   ",
        ],
        ':' => [
            "     ", " ##  ", " ##  ", "     ", " ##  ", " ##  ", "     ",
        ],
        '\'' => [
            "  #  ", "  #  ", " #   ", "     ", "     ", "     ", "     ",
        ],
        '!' => [
            "  #  ", "  #  ", "  #  ", "  #  ", "  #  ", "     ", "  #  ",
        ],
        '?' => [
            " ### ", "#   #", "    #", "   # ", "  #  ", "     ", "  #  ",
        ],
        '&' => [
            " ##  ", "#  # ", "# #  ", " #   ", "# # #", "#  # ", " ## #",
        ],
        '+' => [
            "     ", "  #  ", "  #  ", "#####", "  #  ", "  #  ", "     ",
        ],
        '%' => [
            "##   ", "##  #", "   # ", "  #  ", " #   ", "#  ##", "   ##",
        ],
        _ => return None,
    })
}

/// A box centred on `centre`, `half` mm along `x`, `y` (squared to
/// `x`) and their cross, its edges bevelled `bevel` mm.
fn block(centre: DVec3, x: DVec3, y: DVec3, half: [f64; 3], bevel: f64) -> Body {
    let z = x.cross(y).normalize_or_zero();
    steel::bar(
        centre - z * (half[2] * MM),
        centre + z * (half[2] * MM),
        x,
        [half[0] * MM, half[1] * MM],
        [half[0] * MM, half[1] * MM],
        bevel * MM,
        0.0,
    )
}

/// A square LED `size` mm across with its lit face at `centre`, facing
/// `out`, standing [`LED_DEEP`] proud of the panel behind it. It has
/// sides so the lights have some depth: a part that is quite flat on a
/// world axis isn't drawn.
fn dot(body: &mut Body, centre: DVec3, right: DVec3, out: DVec3, size: f64) {
    let up = out.cross(right);
    let h = size / 2.0 * MM;
    let back = -out * (LED_DEEP * MM);
    let front = [
        centre - right * h - up * h,
        centre + right * h - up * h,
        centre + right * h + up * h,
        centre - right * h + up * h,
    ];
    let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    steel::face(body, &front, out, &uv);
    for k in 0..4 {
        let (a, b) = (front[k], front[(k + 1) % 4]);
        let side = ((a + b) / 2.0 - centre).normalize_or_zero();
        steel::face(body, &[a, b, b + back, a + back], side, &uv);
    }
}

/// Whether the point (`x`, `y` mm from a lane signal's middle, `y` up)
/// is in its arrow pointing down.
fn in_arrow(x: f64, y: f64) -> bool {
    let shaft = x.abs() <= 60.0 && (-40.0..=250.0).contains(&y);
    let head = (-270.0..=-20.0).contains(&y) && x.abs() <= (y + 270.0) * 0.9;
    shaft || head
}

/// The lines of `message` a board shows: at most [`LINES`], each at most
/// `wide` characters (longer ones cut), upper case.
pub fn board_lines(message: &str, wide: usize) -> Vec<String> {
    message
        .split('/')
        .take(LINES)
        .map(|line| {
            line.trim()
                .to_ascii_uppercase()
                .chars()
                .take(wide)
                .collect()
        })
        .collect()
}

/// `path`'s gantry signs: with `GantryLaneSignals`, GantrySignalHeads (the
/// boxes and visors, colliding), GantrySignalHangers and
/// GantrySignalLights (each arrow's LEDs); with `GantryMessageBoard`,
/// GantryBoards (the cabinets, colliding), GantryBoardFaces (their black
/// faces), GantryBoardBrackets and GantryBoardLights (the message's
/// LEDs).
pub(super) fn pieces(
    path: &PathSettings,
    props: &PropSettings,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
    out: &mut Vec<Piece>,
) {
    if !props.gantry_lane_signals && !props.gantry_message_board {
        return;
    }
    let mounts = gantry_mounts(path, props, line, ring, cuts);
    if props.gantry_lane_signals {
        for mount in &mounts {
            lane_signal(mount, out);
        }
    }
    if props.gantry_message_board {
        // Each way's mounts on a gantry run from its lane 0 out.
        let mut group: Vec<&GantryMount> = Vec::new();
        for mount in &mounts {
            if mount.lane.index == 0 && !group.is_empty() {
                board(&group, &props.gantry_message, out);
                group.clear();
            }
            group.push(mount);
        }
        if !group.is_empty() {
            board(&group, &props.gantry_message, out);
        }
    }
}

/// The bottom chord's underside under `mount`, and the chord's middle
/// (behind the face `mount.at` is on).
fn chord(mount: &GantryMount) -> (f64, DVec3) {
    let middle = mount.at - mount.facing * (CHORD * MM);
    (mount.at.y - CHORD * MM, middle)
}

fn lane_signal(mount: &GantryMount, out: &mut Vec<Piece>) {
    let (underside, middle) = chord(mount);
    let (right, facing) = (mount.along, mount.facing);
    // Seen by the driver, right is the truss's `along` for the way going
    // along the line and its opposite for the way coming back; the box is
    // square, so only the arrow cares, and it's symmetric.
    let top = underside - HANG * MM;
    let centre = DVec3::new(middle.x, top - HEAD / 2.0 * MM, middle.z);
    let mut head = block(
        centre,
        right,
        DVec3::Y,
        [HEAD / 2.0, HEAD / 2.0, HEAD_DEEP / 2.0],
        12.0,
    );
    // The visor: a top and two sides reaching forward off the face.
    let front = centre + facing * (HEAD_DEEP / 2.0 * MM);
    let reach = facing * (VISOR[0] / 2.0 * MM);
    add(
        &mut head,
        block(
            front + reach + DVec3::Y * ((HEAD / 2.0 - VISOR[1] / 2.0) * MM),
            right,
            facing,
            [HEAD / 2.0, VISOR[0] / 2.0, VISOR[1] / 2.0],
            0.0,
        ),
    );
    for side in [-1.0, 1.0] {
        add(
            &mut head,
            block(
                front + reach + right * (side * (HEAD / 2.0 - VISOR[1] / 2.0) * MM),
                facing,
                DVec3::Y,
                [VISOR[0] / 2.0, HEAD / 2.0, VISOR[1] / 2.0],
                0.0,
            ),
        );
    }
    put(
        out,
        piece("GantrySignalHeads", head, Material::Plastic, BLACK, true),
    );
    // Two pipe hangers up round the chord.
    let mut hangers = Body::default();
    for side in [-1.0, 1.0] {
        let x = right * (side * 220.0 * MM);
        add(
            &mut hangers,
            steel::bar(
                DVec3::new(middle.x, top, middle.z) + x,
                middle + x + DVec3::Y * (CHORD * MM),
                facing,
                [24.0 * MM, 24.0 * MM],
                [24.0 * MM, 24.0 * MM],
                4.0 * MM,
                0.0,
            ),
        );
    }
    put(
        out,
        piece(
            "GantrySignalHangers",
            hangers,
            Material::Metal,
            STEEL_TINT,
            false,
        ),
    );
    // The arrow's LEDs, just proud of the face.
    let mut lights = Body::default();
    let face = front + facing * (1.5 * MM);
    let n = (ARROW_ROUND / ARROW_PITCH) as i32;
    for row in -n..=n {
        for col in -n..=n {
            let (x, y) = (col as f64 * ARROW_PITCH, row as f64 * ARROW_PITCH);
            if x.hypot(y) <= ARROW_ROUND && in_arrow(x, y) {
                dot(
                    &mut lights,
                    face + right * (x * MM) + DVec3::Y * (y * MM),
                    right,
                    facing,
                    ARROW_DOT,
                );
            }
        }
    }
    put(
        out,
        piece("GantrySignalLights", lights, Material::Neon, GREEN, false),
    );
}

/// One message board over the lanes of `mounts` (one way's, on one
/// gantry), showing `message`.
fn board(mounts: &[&GantryMount], message: &str, out: &mut Vec<Piece>) {
    let Some(first) = mounts.first() else {
        return;
    };
    let (underside, _) = chord(first);
    let (right, facing) = (first.along, first.facing);
    let middle = mounts.iter().map(|m| m.at).sum::<DVec3>() / mounts.len() as f64;
    let span = mounts
        .iter()
        .map(|m| (m.at - middle).dot(right).abs())
        .fold(0.0, f64::max)
        * 2.0
        / MM;
    let wide = (span + 3000.0).clamp(BOARD_WIDE[0], BOARD_WIDE[1]);
    // The matrix: as many characters as fit, each 6 dots wide with its gap.
    let chars = ((wide - 2.0 * BORDER) / (6.0 * PITCH)).floor() as usize;
    let rows = LINES * 7 + (LINES - 1) * 3;
    let tall = rows as f64 * PITCH + 2.0 * BORDER;
    let centre_y = underside + (TRUSS / 2.0) * MM;
    let back = middle + facing * (BOARD_OFF * MM);
    let centre =
        DVec3::new(middle.x, centre_y, middle.z) + facing * ((BOARD_OFF + BOARD_DEEP / 2.0) * MM);
    let cabinet = block(
        centre,
        right,
        DVec3::Y,
        [wide / 2.0, tall / 2.0, BOARD_DEEP / 2.0],
        20.0,
    );
    put(
        out,
        piece("GantryBoards", cabinet, Material::Plastic, CABINET, true),
    );
    let front = centre + facing * (BOARD_DEEP / 2.0 * MM);
    put(
        out,
        piece(
            "GantryBoardFaces",
            block(
                front + facing * (2.0 * MM),
                right,
                DVec3::Y,
                [wide / 2.0 - 110.0, tall / 2.0 - 110.0, 2.0],
                0.0,
            ),
            Material::Plastic,
            BLACK,
            false,
        ),
    );
    // Its brackets: channels up the back, from under the bottom chord to
    // over the top one.
    let mut brackets = Body::default();
    for k in [-1.0, 0.0, 1.0] {
        let x = right * (k * (wide / 2.0 - 700.0) * MM);
        let at = DVec3::new(back.x, 0.0, back.z) + x - facing * (BOARD_OFF / 2.0 * MM);
        add(
            &mut brackets,
            steel::bar(
                at + DVec3::Y * (underside - 150.0 * MM),
                at + DVec3::Y * (underside + (TRUSS + 150.0) * MM),
                right,
                [50.0 * MM, BOARD_OFF / 2.0 * MM],
                [50.0 * MM, BOARD_OFF / 2.0 * MM],
                0.0,
                0.0,
            ),
        );
    }
    put(
        out,
        piece(
            "GantryBoardBrackets",
            brackets,
            Material::Metal,
            STEEL_TINT,
            false,
        ),
    );
    // The message, each line centred, the lines centred up and down,
    // running to the right of a driver looking at it (back along
    // `facing`).
    let reader_right = DVec3::Y.cross(facing).normalize_or_zero();
    let lines = board_lines(message, chars);
    let mut lights = Body::default();
    let face = front + facing * (4.5 * MM);
    let shown = lines.len();
    for (l, text) in lines.iter().enumerate() {
        // The line's top row, from the matrix's middle.
        let slot = l as f64 + (LINES - shown) as f64 / 2.0;
        let top = (rows as f64 - 1.0) / 2.0 - slot * 10.0;
        let count = text.chars().count();
        let first_col = -((count * 6) as f64 - 1.0 - 1.0) / 2.0;
        for (c, ch) in text.chars().enumerate() {
            let Some(rows7) = glyph(ch) else {
                continue;
            };
            for (r, row) in rows7.iter().enumerate() {
                for (k, bit) in row.chars().enumerate() {
                    if bit != '#' {
                        continue;
                    }
                    let x = (first_col + (c * 6 + k) as f64) * PITCH;
                    let y = (top - r as f64) * PITCH;
                    dot(
                        &mut lights,
                        face + reader_right * (x * MM) + DVec3::Y * (y * MM),
                        reader_right,
                        facing,
                        DOT,
                    );
                }
            }
        }
    }
    put(
        out,
        piece("GantryBoardLights", lights, Material::Neon, AMBER, false),
    );
}
